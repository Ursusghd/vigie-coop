-- VIGIE-Coop · base centrale : séparation des données entre réseaux.
--
-- Une base commune à plusieurs réseaux (FECECAM, FUCEC, FCPB…) ne doit
-- jamais laisser l'agent d'un réseau voir les clients, alertes ou dossiers
-- d'un autre. Chaque compte porte déjà son réseau, sa Coopec et son agence
-- (vigie_profils) ; ce script rattache aussi chaque client, alerte et
-- dossier à un réseau, puis l'impose :
--   1. en lecture directe (PostgREST) par des règles d'accès RESTRICTIVES,
--      qui s'ajoutent aux règles par rôle de schema.sql ;
--   2. en écriture par des déclencheurs, qui s'appliquent même à l'intérieur
--      des fonctions « security definer » ;
--   3. dans les fonctions de lecture (fiche client, liste, pièces, PPE,
--      export vers le moteur du poste), enveloppées pour ne rendre que le
--      réseau de l'appelant.
-- Le robot et le moteur, qui n'agissent pas au nom d'une personne
-- (auth.uid() nul), ne sont pas filtrés.
--
-- À jouer EN DERNIER, après tous les autres scripts ; à rejouer après tout
-- nouveau passage de liaison.sql, ppe.sql ou ppe-listes.sql. Rejouable.

-- ---------------------------------------------------------------------------
-- 1. Réseau de l'appelant
-- ---------------------------------------------------------------------------

create or replace function public.vigie__mon_reseau()
returns text
language sql stable security definer set search_path = ''
as $$
  select p.reseau from public.vigie_profils p where p.id = (select auth.uid())
$$;

-- Vrai si la ligne est du réseau de l'appelant, ou si l'appelant n'est pas
-- une personne (robot, moteur, administration de la base).
create or replace function public.vigie__meme_reseau(p_reseau text)
returns boolean
language sql stable security definer set search_path = ''
as $$
  select (select auth.uid()) is null or p_reseau = public.vigie__mon_reseau()
$$;

revoke all on function public.vigie__mon_reseau(), public.vigie__meme_reseau(text) from public, anon;
grant execute on function public.vigie__mon_reseau(), public.vigie__meme_reseau(text) to authenticated;

-- ---------------------------------------------------------------------------
-- 2. Rattachement des clients, alertes et dossiers
-- ---------------------------------------------------------------------------

-- Table à part : les tables bancaires d'origine ne sont pas modifiées.
create table if not exists public.vigie_clients_reseau (
  company_id  bigint primary key references public.companies (id) on delete cascade,
  reseau      text not null,
  coopec      text not null
);
alter table public.vigie_clients_reseau enable row level security;
revoke all on public.vigie_clients_reseau from anon, authenticated;

insert into public.vigie_clients_reseau (company_id, reseau, coopec)
select c.id, 'Réseau de démonstration', 'Coopec de démonstration'
  from public.companies c
 where not exists (select 1 from public.vigie_clients_reseau r where r.company_id = c.id);

-- Unicité des numéros PAR RÉSEAU : deux réseaux peuvent utiliser le même
-- numéro de client sans collision, un même réseau jamais deux fois.
create or replace function public.vigie__reseau_client(p_client bigint)
returns text
language sql stable security definer set search_path = ''
as $$
  select r.reseau from public.vigie_clients_reseau r where r.company_id = p_client
$$;
revoke all on function public.vigie__reseau_client(bigint) from public, anon, authenticated;

alter table public.vigie_alertes add column if not exists reseau text;
alter table public.vigie_alertes add column if not exists coopec text;
update public.vigie_alertes v
   set reseau = coalesce((select r.reseau from public.vigie_clients_reseau r where r.company_id = v.company_id), 'Réseau de démonstration'),
       coopec = coalesce((select r.coopec from public.vigie_clients_reseau r where r.company_id = v.company_id), 'Coopec de démonstration')
 where v.reseau is null;
alter table public.vigie_alertes alter column reseau set default 'Réseau de démonstration';
alter table public.vigie_alertes alter column reseau set not null;

alter table public.vigie_dossiers add column if not exists reseau text;
alter table public.vigie_dossiers add column if not exists coopec text;
update public.vigie_dossiers set reseau = 'Réseau de démonstration', coopec = 'Coopec de démonstration' where reseau is null;
alter table public.vigie_dossiers alter column reseau set default 'Réseau de démonstration';
alter table public.vigie_dossiers alter column reseau set not null;

-- Nouveau client (import bancaire, ouverture validée) : réseau de la
-- personne qui l'a créé, sinon réseau de démonstration.
create or replace function public.vigie__sur_nouveau_client()
returns trigger
language plpgsql security definer set search_path = ''
as $$
declare
  p public.vigie_profils;
begin
  select * into p from public.vigie_profils where id = (select auth.uid());
  insert into public.vigie_clients_reseau (company_id, reseau, coopec)
  values (new.id, coalesce(p.reseau, 'Réseau de démonstration'), coalesce(p.coopec, 'Coopec de démonstration'))
  on conflict (company_id) do nothing;
  return new;
end
$$;
drop trigger if exists vigie_reseau_client on public.companies;
create trigger vigie_reseau_client after insert on public.companies
  for each row execute function public.vigie__sur_nouveau_client();

-- Dossier validé : le client créé prend le réseau du dossier (et non celui
-- de l'agent de conformité qui valide).
create or replace function public.vigie__sur_dossier_client()
returns trigger
language plpgsql security definer set search_path = ''
as $$
begin
  if new.company_id is not null and old.company_id is distinct from new.company_id then
    insert into public.vigie_clients_reseau (company_id, reseau, coopec)
    values (new.company_id, new.reseau, coalesce(new.coopec, 'Coopec de démonstration'))
    on conflict (company_id) do update set reseau = excluded.reseau, coopec = excluded.coopec;
  end if;
  return new;
end
$$;
drop trigger if exists vigie_reseau_dossier_client on public.vigie_dossiers;
create trigger vigie_reseau_dossier_client after update of company_id on public.vigie_dossiers
  for each row execute function public.vigie__sur_dossier_client();

-- Nouvelle alerte : réseau du client concerné, à défaut celui du déposant.
create or replace function public.vigie__sur_nouvelle_alerte()
returns trigger
language plpgsql security definer set search_path = ''
as $$
begin
  if new.company_id is not null then
    select r.reseau, r.coopec into new.reseau, new.coopec
      from public.vigie_clients_reseau r where r.company_id = new.company_id;
  end if;
  new.reseau := coalesce(new.reseau, public.vigie__mon_reseau(), 'Réseau de démonstration');
  return new;
end
$$;
drop trigger if exists vigie_reseau_alerte on public.vigie_alertes;
create trigger vigie_reseau_alerte before insert on public.vigie_alertes
  for each row execute function public.vigie__sur_nouvelle_alerte();

-- Nouveau dossier : réseau de l'agent qui le crée.
create or replace function public.vigie__sur_nouveau_dossier()
returns trigger
language plpgsql security definer set search_path = ''
as $$
declare
  p public.vigie_profils;
begin
  select * into p from public.vigie_profils where id = (select auth.uid());
  if found then
    new.reseau := p.reseau;
    new.coopec := p.coopec;
  end if;
  return new;
end
$$;
drop trigger if exists vigie_reseau_nouveau_dossier on public.vigie_dossiers;
create trigger vigie_reseau_nouveau_dossier before insert on public.vigie_dossiers
  for each row execute function public.vigie__sur_nouveau_dossier();

-- ---------------------------------------------------------------------------
-- 3. Lecture directe : règles restrictives (s'ajoutent aux règles par rôle)
-- ---------------------------------------------------------------------------

drop policy if exists vigie_alertes_reseau on public.vigie_alertes;
create policy vigie_alertes_reseau on public.vigie_alertes
  as restrictive for all to authenticated
  using (public.vigie__meme_reseau(reseau));

drop policy if exists vigie_dossiers_reseau on public.vigie_dossiers;
create policy vigie_dossiers_reseau on public.vigie_dossiers
  as restrictive for all to authenticated
  using (public.vigie__meme_reseau(reseau));

drop policy if exists vigie_actions_reseau on public.vigie_actions;
create policy vigie_actions_reseau on public.vigie_actions
  as restrictive for all to authenticated
  using (exists (select 1 from public.vigie_alertes a where a.id = alerte_id and public.vigie__meme_reseau(a.reseau)));

-- Journal, en lecture directe : chacun ne lit que les actes de son réseau.
drop policy if exists vigie_journal_reseau on public.vigie_journal;
create policy vigie_journal_reseau on public.vigie_journal
  as restrictive for select to authenticated
  using (public.vigie__meme_reseau(reseau));

-- ---------------------------------------------------------------------------
-- 4. Écriture : déclencheurs, actifs même dans les fonctions de l'application
-- ---------------------------------------------------------------------------

create or replace function public.vigie__garde_reseau()
returns trigger
language plpgsql security definer set search_path = ''
as $$
begin
  if not public.vigie__meme_reseau(old.reseau) then
    raise exception 'Hors de votre réseau : action refusée.' using errcode = '42501';
  end if;
  -- Le réseau d'une ligne ne se change pas par l'application.
  if (select auth.uid()) is not null and new.reseau is distinct from old.reseau then
    raise exception 'Le réseau d''un dossier ou d''une alerte ne se modifie pas.' using errcode = '42501';
  end if;
  return new;
end
$$;
drop trigger if exists vigie_garde_reseau on public.vigie_alertes;
create trigger vigie_garde_reseau before update on public.vigie_alertes
  for each row execute function public.vigie__garde_reseau();
drop trigger if exists vigie_garde_reseau on public.vigie_dossiers;
create trigger vigie_garde_reseau before update on public.vigie_dossiers
  for each row execute function public.vigie__garde_reseau();

create or replace function public.vigie__garde_reseau_action()
returns trigger
language plpgsql security definer set search_path = ''
as $$
begin
  if not exists (select 1 from public.vigie_alertes a where a.id = new.alerte_id and public.vigie__meme_reseau(a.reseau)) then
    raise exception 'Hors de votre réseau : action refusée.' using errcode = '42501';
  end if;
  return new;
end
$$;
drop trigger if exists vigie_garde_reseau_action on public.vigie_actions;
create trigger vigie_garde_reseau_action before insert on public.vigie_actions
  for each row execute function public.vigie__garde_reseau_action();

create or replace function public.vigie__garde_reseau_piece()
returns trigger
language plpgsql security definer set search_path = ''
as $$
begin
  if not public.vigie__meme_reseau(public.vigie__reseau_client(old.company_id)) then
    raise exception 'Hors de votre réseau : action refusée.' using errcode = '42501';
  end if;
  return new;
end
$$;
drop trigger if exists vigie_garde_reseau_piece on public.kyc_documents;
create trigger vigie_garde_reseau_piece before update on public.kyc_documents
  for each row execute function public.vigie__garde_reseau_piece();

-- ---------------------------------------------------------------------------
-- 5. Fonctions de lecture : enveloppes filtrées par réseau
-- ---------------------------------------------------------------------------
-- La fonction d'origine (liaison.sql, ppe-listes.sql) est renommée en
-- « vigie__<nom>_tous », fermée aux applications, et la fonction publique
-- devient une enveloppe. Une enveloppe se reconnaît à son commentaire : au
-- rejeu, seule une fonction d'origine fraîchement recréée est renommée.

create or replace function public.vigie__envelopper(p_nom text, p_signature text)
returns void
language plpgsql set search_path = ''
as $$
declare
  v_fonction regprocedure := to_regprocedure(format('public.%s(%s)', p_nom, p_signature));
  v_comment text;
begin
  if v_fonction is null then
    raise exception 'Fonction public.%(%) absente : jouer d''abord liaison.sql, ppe.sql et ppe-listes.sql.', p_nom, p_signature;
  end if;
  select obj_description(v_fonction, 'pg_proc') into v_comment;
  if v_comment is distinct from 'vigie:enveloppe-reseau' then
    execute format('drop function if exists public.%I(%s)', 'vigie__' || p_nom || '_tous', p_signature);
    execute format('alter function public.%I(%s) rename to %I', p_nom, p_signature, 'vigie__' || p_nom || '_tous');
    execute format('revoke all on function public.%I(%s) from public, anon, authenticated', 'vigie__' || p_nom || '_tous', p_signature);
  end if;
end
$$;

select public.vigie__envelopper('vigie_liste_clients', '');
select public.vigie__envelopper('vigie_client', 'bigint');
select public.vigie__envelopper('vigie_pieces', '');
select public.vigie__envelopper('vigie_ppe_liste', '');
select public.vigie__envelopper('vigie_export_moteur', '');
select public.vigie__envelopper('vigie_reseau', 'uuid');

create or replace function public.vigie_liste_clients()
returns jsonb
language sql security definer set search_path = ''
as $$
  select coalesce(jsonb_agg(e), '[]'::jsonb)
    from jsonb_array_elements(public.vigie__vigie_liste_clients_tous()) e
   where public.vigie__meme_reseau(public.vigie__reseau_client((e ->> 'id')::bigint))
$$;

create or replace function public.vigie_client(p_client bigint)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  if not public.vigie__meme_reseau(public.vigie__reseau_client(p_client)) then
    raise exception 'Client introuvable.' using errcode = 'P0002';
  end if;
  return public.vigie__vigie_client_tous(p_client);
end
$$;

create or replace function public.vigie_pieces()
returns jsonb
language sql security definer set search_path = ''
as $$
  select coalesce(jsonb_agg(e), '[]'::jsonb)
    from jsonb_array_elements(public.vigie__vigie_pieces_tous()) e
   where exists (select 1 from public.kyc_documents k
                  where k.id = (e ->> 'id')::bigint
                    and public.vigie__meme_reseau(public.vigie__reseau_client(k.company_id)))
$$;

create or replace function public.vigie_ppe_liste()
returns jsonb
language sql security definer set search_path = ''
as $$
  select coalesce(jsonb_agg(e), '[]'::jsonb)
    from jsonb_array_elements(public.vigie__vigie_ppe_liste_tous()) e
   where public.vigie__meme_reseau(public.vigie__reseau_client((e ->> 'clientId')::bigint))
$$;

create or replace function public.vigie_reseau(p_alerte uuid)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  if not exists (select 1 from public.vigie_alertes a where a.id = p_alerte and public.vigie__meme_reseau(a.reseau)) then
    return null;
  end if;
  return public.vigie__vigie_reseau_tous(p_alerte);
end
$$;

-- Le moteur du poste ne reçoit que les comptes de son réseau.
create or replace function public.vigie_export_moteur()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_tout jsonb := public.vigie__vigie_export_moteur_tous();
  v_comptes text[];
begin
  select coalesce(array_agg(a.account_number), '{}') into v_comptes
    from public.accounts a
   where public.vigie__meme_reseau(public.vigie__reseau_client(a.company_id));
  return jsonb_build_object(
    'clients', coalesce((select jsonb_agg(e) from jsonb_array_elements(v_tout -> 'clients') e where e ->> 'compte' = any (v_comptes)), '[]'::jsonb),
    'operations', coalesce((select jsonb_agg(e) from jsonb_array_elements(v_tout -> 'operations') e where e ->> 'compte' = any (v_comptes)), '[]'::jsonb),
    'mandats', coalesce((select jsonb_agg(e) from jsonb_array_elements(v_tout -> 'mandats') e where e ->> 'compte' = any (v_comptes)), '[]'::jsonb));
end
$$;

comment on function public.vigie_liste_clients() is 'vigie:enveloppe-reseau';
comment on function public.vigie_client(bigint) is 'vigie:enveloppe-reseau';
comment on function public.vigie_pieces() is 'vigie:enveloppe-reseau';
comment on function public.vigie_ppe_liste() is 'vigie:enveloppe-reseau';
comment on function public.vigie_reseau(uuid) is 'vigie:enveloppe-reseau';
comment on function public.vigie_export_moteur() is 'vigie:enveloppe-reseau';

revoke all on function public.vigie_liste_clients(), public.vigie_client(bigint), public.vigie_pieces(),
  public.vigie_ppe_liste(), public.vigie_reseau(uuid), public.vigie_export_moteur() from public, anon;
grant execute on function public.vigie_liste_clients(), public.vigie_client(bigint), public.vigie_pieces(),
  public.vigie_ppe_liste(), public.vigie_reseau(uuid), public.vigie_export_moteur() to authenticated;
revoke all on function public.vigie__envelopper(text, text) from public, anon, authenticated;

-- ---------------------------------------------------------------------------
-- 6. Réglages par réseau : seuils et délais propres à chaque institution
-- ---------------------------------------------------------------------------

create table if not exists public.vigie_reglages_reseau (
  reseau                      text primary key,
  pays                        text not null default 'BJ',
  -- Seuils réglementaires (FCFA) : loi uniforme, identiques dans l'UEMOA,
  -- mais l'institution peut abaisser ses propres seuils de vigilance.
  seuil_especes               bigint not null default 15000000,
  seuil_vigilance_interne     bigint not null default 5000000,
  delai_traitement_alerte_h   integer not null default 72 check (delai_traitement_alerte_h between 1 and 720),
  reevaluation_ppe_mois       integer not null default 36 check (reevaluation_ppe_mois between 6 and 60),
  modifie_par_nom             text,
  modifie_le                  timestamptz
);
alter table public.vigie_reglages_reseau enable row level security;
revoke all on public.vigie_reglages_reseau from anon, authenticated;
insert into public.vigie_reglages_reseau (reseau) values ('Réseau de démonstration') on conflict do nothing;

create or replace function public.vigie_reglages_mon_reseau()
returns public.vigie_reglages_reseau
language plpgsql security definer set search_path = ''
as $$
declare
  v public.vigie_reglages_reseau;
  v_reseau text := public.vigie__mon_reseau();
begin
  perform public.vigie__exiger_role('conformite');
  insert into public.vigie_reglages_reseau (reseau) values (v_reseau) on conflict do nothing;
  select * into v from public.vigie_reglages_reseau where reseau = v_reseau;
  return v;
end
$$;

create or replace function public.vigie_regler_mon_reseau(p_reglages jsonb)
returns public.vigie_reglages_reseau
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('conformite');
  v public.vigie_reglages_reseau;
  n public.vigie_reglages_reseau;
begin
  select * into v from public.vigie_reglages_mon_reseau();
  n := jsonb_populate_record(v, p_reglages - array['reseau', 'modifie_par_nom', 'modifie_le']);
  if n.seuil_vigilance_interne <= 0 or n.seuil_vigilance_interne > n.seuil_especes then
    raise exception 'Le seuil de vigilance interne doit être positif et ne pas dépasser le seuil réglementaire.' using errcode = '22023';
  end if;
  update public.vigie_reglages_reseau set
    pays = n.pays, seuil_especes = n.seuil_especes, seuil_vigilance_interne = n.seuil_vigilance_interne,
    delai_traitement_alerte_h = n.delai_traitement_alerte_h, reevaluation_ppe_mois = n.reevaluation_ppe_mois,
    modifie_par_nom = v_profil.nom, modifie_le = now()
  where reseau = v.reseau
  returning * into v;
  perform public.vigie__journaliser(v_profil, 'reglages_reseau', v.reseau, p_reglages);
  return v;
end
$$;
revoke all on function public.vigie_reglages_mon_reseau(), public.vigie_regler_mon_reseau(jsonb) from public, anon;
grant execute on function public.vigie_reglages_mon_reseau(), public.vigie_regler_mon_reseau(jsonb) to authenticated;
