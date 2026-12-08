-- VIGIE-Coop : listes officielles de personnes politiquement exposées (PPE),
-- lues chaque jour sur les sites officiels par le robot (robot-ppe/), et
-- comparées aux membres et aux bénéficiaires effectifs. À exécuter après
-- ppe.sql. Rejouable.
--
-- Principes :
--   - la conformité choisit les pays à surveiller (onglet PPE du poste) ;
--   - le robot tourne une fois par jour hors des appareils : il lit les
--     pages officielles (et, par l'IA, les documents scannés) et dépose la
--     liste ici ; les postes la lisent à leur connexion ;
--   - un nom trouvé sur une liste n'est qu'un indice (homonymes) : il crée un
--     cas « À examiner » du circuit PPE, jamais une qualification
--     automatique ; la décision reste celle d'un agent de conformité ;
--   - les données des membres ne quittent jamais la base : la comparaison se
--     fait ici, l'IA ne lit que des pages publiques ;
--   - une personne qui disparaît d'une liste reste connue (« ancienne PPE ») :
--     la durée pendant laquelle elle reste PPE après la fin de ses fonctions
--     est à apprécier par la conformité.

-- ---------------------------------------------------------------------------
-- 1. Pays, sources, personnes trouvées
-- ---------------------------------------------------------------------------

create table if not exists public.vigie_ppe_pays (
  code             text primary key check (code ~ '^[A-Z]{2}$'),
  nom              text not null,
  surveille        boolean not null default false,
  modifie_par_nom  text,
  modifie_le       timestamptz
);
alter table public.vigie_ppe_pays enable row level security;
revoke all on public.vigie_ppe_pays from anon, authenticated;

-- Le Bénin est surveillé d'office ; les autres pays le sont à la demande.
insert into public.vigie_ppe_pays (code, nom, surveille) values
  ('BJ', 'Bénin', true), ('BF', 'Burkina Faso', false), ('CI', 'Côte d''Ivoire', false),
  ('GW', 'Guinée-Bissau', false), ('ML', 'Mali', false), ('NE', 'Niger', false),
  ('SN', 'Sénégal', false), ('TG', 'Togo', false), ('NG', 'Nigeria', false), ('GH', 'Ghana', false)
on conflict (code) do update set nom = excluded.nom;

-- Une source = une page ou un document officiel. Le robot la décrit à chaque
-- passage (robot-ppe/sources.py) ; son état dit si la lecture a réussi.
create table if not exists public.vigie_ppe_sources (
  id                text primary key check (id ~ '^[a-z0-9-]{3,60}$'),
  pays              text not null references public.vigie_ppe_pays (code),
  nom               text not null,
  url               text not null,
  methode           text not null check (methode in ('page', 'ia')),
  fonction_id       int references public.vigie_ppe_fonctions (id),
  derniere_lecture  timestamptz,
  dernier_succes    timestamptz,
  etat              text not null default 'attente' check (etat in ('attente', 'ok', 'erreur')),
  message           text,
  nb_personnes      int not null default 0
);
alter table public.vigie_ppe_sources enable row level security;
revoke all on public.vigie_ppe_sources from anon, authenticated;

create table if not exists public.vigie_ppe_officiels (
  id            bigint generated always as identity primary key,
  source_id     text not null references public.vigie_ppe_sources (id) on delete cascade,
  pays          text not null references public.vigie_ppe_pays (code),
  nom           text not null,
  mots          text[] not null,
  cle           text not null,
  fonction      text not null,
  fonction_id   int references public.vigie_ppe_fonctions (id),
  extrait       text,
  premiere_vue  timestamptz not null default now(),
  derniere_vue  timestamptz not null default now(),
  retire_le     timestamptz,
  unique (source_id, cle)
);
create index if not exists vigie_ppe_officiels_mots on public.vigie_ppe_officiels using gin (mots);
alter table public.vigie_ppe_officiels enable row level security;
revoke all on public.vigie_ppe_officiels from anon, authenticated;

-- Correspondances déjà relevées : un même nom n'est signalé qu'une fois.
create table if not exists public.vigie_ppe_correspondances (
  id           bigint generated always as identity primary key,
  company_id   bigint not null references public.companies (id) on delete cascade,
  officiel_id  bigint not null references public.vigie_ppe_officiels (id) on delete cascade,
  qui          text not null,
  nom_client   text not null,
  trouve_le    timestamptz not null default now(),
  unique (company_id, officiel_id, qui)
);
alter table public.vigie_ppe_correspondances enable row level security;
revoke all on public.vigie_ppe_correspondances from anon, authenticated;

-- Jetons du robot : seule l'empreinte SHA-256 est gardée ici ; le jeton
-- lui-même est un secret du dépôt GitHub (VIGIE_ROBOT_JETON).
create table if not exists public.vigie_robot_jetons (
  empreinte      text primary key check (empreinte ~ '^[0-9a-f]{64}$'),
  nom            text not null,
  cree_le        timestamptz not null default now(),
  dernier_usage  timestamptz
);
alter table public.vigie_robot_jetons enable row level security;
revoke all on public.vigie_robot_jetons from anon, authenticated;

-- Nouveau chemin de détection du circuit PPE.
alter table public.vigie_ppe drop constraint if exists vigie_ppe_chemin_check;
alter table public.vigie_ppe add constraint vigie_ppe_chemin_check check (chemin in (
  'declaration', 'fonction_declaree', 'famille', 'proche', 'donnees_existantes', 'beneficiaire', 'liste_officielle'));

-- ---------------------------------------------------------------------------
-- 2. Comparaison des noms
-- ---------------------------------------------------------------------------

-- Nom -> mots triés, sans accents ni civilités. « TALON Patrice Athanase »
-- et « Patrice TALON » partagent ainsi leurs mots.
create or replace function public.vigie__mots_nom(p text)
returns text[]
language sql immutable set search_path = ''
as $$
  select coalesce(array_agg(distinct w order by w), '{}')
    from unnest(regexp_split_to_array(btrim(regexp_replace(lower(translate(coalesce(p, ''),
      'àâäáãåéèêëíìîïóòôöõúùûüçñÿýÀÂÄÁÃÅÉÈÊËÍÌÎÏÓÒÔÖÕÚÙÛÜÇÑŸÝ',
      'aaaaaaeeeeiiiiooooouuuucnyyaaaaaaeeeeiiiiooooouuuucnyy')), '[^a-z]+', ' ', 'g')), ' ')) w
   where length(w) >= 2
     and w not in ('de', 'du', 'des', 'la', 'le', 'les', 'eps', 'epse', 'epouse', 'nee', 'veuve', 'vve', 'mme', 'mlle',
                   'mr', 'dr', 'pr', 'prof', 'hon', 'honorable', 'monsieur', 'madame', 'mademoiselle', 'sieur', 'dame')
$$;

-- Deux noms concordent quand tous les mots du plus court (deux au moins)
-- figurent dans l'autre. Les homonymes passent : c'est voulu, l'agent tranche.
create or replace function public.vigie__noms_concordent(a text[], b text[])
returns boolean
language sql immutable set search_path = ''
as $$
  select cardinality(a) >= 2 and cardinality(b) >= 2 and (a operator(pg_catalog.<@) b or b operator(pg_catalog.<@) a)
$$;

-- Compare les personnes des listes des pays surveillés aux membres et aux
-- bénéficiaires effectifs (d'un client, ou de tous si p_company est nul).
-- Nouveau nom trouvé : cas « À examiner » du circuit PPE ; si le client a déjà
-- un cas, l'indice y est ajouté, et un cas écarté est rouvert.
create or replace function public.vigie__ppe_comparer(p_company bigint default null)
returns int
language plpgsql security definer set search_path = ''
as $$
declare
  r record;
  f public.vigie_ppe_fonctions;
  v_id bigint;
  v_motif text;
  n int := 0;
begin
  for r in
    with personnes as (
      select m.company_id, 'membre'::text qui, btrim(m.nom || ' ' || m.prenoms) nom_client,
             public.vigie__mots_nom(m.nom || ' ' || m.prenoms) mots
        from public.vigie_membres m
       where p_company is null or m.company_id = p_company
      union all
      select b.company_id, 'bénéficiaire effectif', b.full_name, public.vigie__mots_nom(b.full_name)
        from public.beneficial_owners b
       where p_company is null or b.company_id = p_company
    )
    select p.company_id, p.qui, p.nom_client, o.id officiel_id, o.nom officiel_nom, o.fonction, o.fonction_id,
           o.retire_le, s.nom source_nom, s.url, s.methode, pa.nom pays_nom
      from personnes p
      join public.vigie_ppe_officiels o on public.vigie__noms_concordent(o.mots, p.mots)
      join public.vigie_ppe_sources s on s.id = o.source_id
      join public.vigie_ppe_pays pa on pa.code = o.pays and pa.surveille
     order by p.company_id, o.id
  loop
    insert into public.vigie_ppe_correspondances (company_id, officiel_id, qui, nom_client)
    values (r.company_id, r.officiel_id, r.qui, r.nom_client)
    on conflict (company_id, officiel_id, qui) do nothing
    returning id into v_id;

    v_motif := case when r.qui = 'membre' then 'Le nom du membre « ' else 'Le nom du bénéficiaire effectif « ' end
      || r.nom_client || ' » correspond à « ' || r.officiel_nom || ' », ' || r.fonction
      || ' (' || r.source_nom || ', ' || r.pays_nom || ')'
      || case when r.retire_le is not null
              then ', qui n''apparaît plus sur cette liste depuis le ' || to_char(r.retire_le, 'DD/MM/YYYY') else '' end
      || case when r.methode = 'ia' then '. Liste lue par l''IA dans un document officiel' else '' end
      || '. Homonymie possible : vérifier l''identité (pièce, date de naissance) avant de décider. Source : ' || r.url;

    if not exists (select 1 from public.vigie_ppe where company_id = r.company_id) then
      select * into f from public.vigie_ppe_fonctions where id = r.fonction_id;
      perform public.vigie__signaler_ppe(r.company_id, 'liste_officielle', f.categorie, r.fonction, v_motif,
        coalesce(f.reference_legale, 'Loi 2024-01 art. 2 pt 41'));
      n := n + 1;
    elsif v_id is not null then
      -- Cas existant : l'indice s'ajoute ; une qualification écartée est
      -- rouverte, puisqu'un fait nouveau la remet en cause.
      update public.vigie_ppe set
        motif = motif || E'\n' || v_motif,
        statut = case when statut = 'ecartee' then 'a_examiner' else statut end
      where company_id = r.company_id;
      n := n + 1;
    end if;
  end loop;
  return n;
end
$$;

-- Nouveau membre, nouveau bénéficiaire effectif, nom corrigé : comparaison à
-- la fin de la transaction, après l'examen de la question PPE du dossier.
create or replace function public.vigie__ppe_comparer_ligne()
returns trigger
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__ppe_comparer(new.company_id);
  return null;
end
$$;
drop trigger if exists vigie_ppe_listes_membre on public.vigie_membres;
create constraint trigger vigie_ppe_listes_membre after insert or update of nom, prenoms on public.vigie_membres
  deferrable initially deferred for each row execute function public.vigie__ppe_comparer_ligne();
drop trigger if exists vigie_ppe_listes_beneficiaire on public.beneficial_owners;
create constraint trigger vigie_ppe_listes_beneficiaire after insert or update of full_name on public.beneficial_owners
  deferrable initially deferred for each row execute function public.vigie__ppe_comparer_ligne();

-- ---------------------------------------------------------------------------
-- 3. Fonctions du robot (rôle anon + jeton)
-- ---------------------------------------------------------------------------

create or replace function public.vigie__robot(p_jeton text)
returns void
language plpgsql security definer set search_path = ''
as $$
begin
  update public.vigie_robot_jetons set dernier_usage = now()
   where empreinte = encode(sha256(convert_to(coalesce(p_jeton, ''), 'UTF8')), 'hex');
  if not found then
    raise exception 'Jeton du robot refusé.' using errcode = '42501';
  end if;
end
$$;

-- Pays à lire ce jour.
create or replace function public.vigie_robot_programme(p_jeton text)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__robot(p_jeton);
  return jsonb_build_object('pays', coalesce((select jsonb_agg(code order by code) from public.vigie_ppe_pays where surveille), '[]'));
end
$$;

-- Dépôt de la lecture d'une source : la liste complète des personnes qu'elle
-- nomme aujourd'hui, ou l'erreur rencontrée. Les absents sont marqués
-- « retirés », sauf si la liste est anormalement courte (page cassée).
create or replace function public.vigie_robot_deposer(p_jeton text, p_source jsonb, p_personnes jsonb, p_erreur text default null)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_id text := p_source ->> 'id';
  v_pays text := p_source ->> 'pays';
  v_fonction int := nullif(p_source ->> 'fonction_id', '')::int;
  v_vus bigint[] := '{}';
  v_officiel bigint;
  v_avant int;
  v_lus int := 0;
  v_nouveaux int := 0;
  v_retires int := 0;
  v_correspondances int := 0;
  v_anormal boolean;
  v_message text;
  e jsonb;
  v_mots text[];
  v_insere boolean;
begin
  perform public.vigie__robot(p_jeton);
  if v_id is null or v_id !~ '^[a-z0-9-]{3,60}$' then
    raise exception 'Source : identifiant invalide.' using errcode = '22023';
  end if;
  if not exists (select 1 from public.vigie_ppe_pays where code = v_pays) then
    raise exception 'Source : pays inconnu.' using errcode = '22023';
  end if;
  if coalesce(p_source ->> 'url', '') !~ '^https?://' or length(p_source ->> 'url') > 500
     or coalesce(p_source ->> 'methode', '') not in ('page', 'ia')
     or length(coalesce(p_source ->> 'nom', '')) not between 3 and 200
     or (v_fonction is not null and not exists (select 1 from public.vigie_ppe_fonctions where id = v_fonction)) then
    raise exception 'Source : description invalide.' using errcode = '22023';
  end if;

  insert into public.vigie_ppe_sources (id, pays, nom, url, methode, fonction_id, derniere_lecture)
  values (v_id, v_pays, p_source ->> 'nom', p_source ->> 'url', p_source ->> 'methode', v_fonction, now())
  on conflict (id) do update set pays = excluded.pays, nom = excluded.nom, url = excluded.url,
    methode = excluded.methode, fonction_id = excluded.fonction_id, derniere_lecture = now();

  if p_erreur is not null then
    update public.vigie_ppe_sources set etat = 'erreur', message = left(p_erreur, 500) where id = v_id;
    return jsonb_build_object('etat', 'erreur');
  end if;
  if jsonb_typeof(p_personnes) <> 'array' or jsonb_array_length(p_personnes) > 3000 then
    raise exception 'Liste des personnes invalide.' using errcode = '22023';
  end if;

  select count(*) into v_avant from public.vigie_ppe_officiels where source_id = v_id and retire_le is null;
  for e in select * from jsonb_array_elements(p_personnes) loop
    v_mots := public.vigie__mots_nom(left(e ->> 'nom', 200));
    continue when cardinality(v_mots) < 2 or length(coalesce(e ->> 'fonction', '')) not between 2 and 300;
    insert into public.vigie_ppe_officiels (source_id, pays, nom, mots, cle, fonction, fonction_id, extrait)
    values (v_id, v_pays, btrim(left(e ->> 'nom', 200)), v_mots, array_to_string(v_mots, ' '),
            btrim(left(e ->> 'fonction', 300)), v_fonction, left(e ->> 'extrait', 500))
    on conflict (source_id, cle) do update set nom = excluded.nom, fonction = excluded.fonction,
      extrait = excluded.extrait, derniere_vue = now(), retire_le = null
    returning id, (xmax = 0) into v_officiel, v_insere;
    continue when v_officiel = any(v_vus);
    v_vus := v_vus || v_officiel;
    v_lus := v_lus + 1;
    if v_insere then v_nouveaux := v_nouveaux + 1; end if;
  end loop;

  -- Page cassée ou vidée : on ne retire personne sur la foi d'une liste vide
  -- ou deux fois plus courte que la précédente.
  v_anormal := v_lus = 0 or (v_avant >= 6 and v_lus * 2 < v_avant);
  if not v_anormal then
    update public.vigie_ppe_officiels set retire_le = now()
     where source_id = v_id and retire_le is null and id <> all(v_vus);
    get diagnostics v_retires = row_count;
  end if;

  v_message := v_lus || ' personne' || case when v_lus > 1 then 's' else '' end || ' lue' || case when v_lus > 1 then 's' else '' end
    || case when v_nouveaux > 0 then ', ' || v_nouveaux || ' nouvelle' || case when v_nouveaux > 1 then 's' else '' end else '' end
    || case when v_retires > 0 then ', ' || v_retires || ' retirée' || case when v_retires > 1 then 's' else '' end else '' end
    || case when v_anormal then '. Liste anormalement courte (' || v_avant || ' personnes la fois précédente) : '
                                || 'personne n''a été retiré, la page est peut-être cassée.' else '' end;
  update public.vigie_ppe_sources set
    etat = case when v_anormal then 'erreur' else 'ok' end,
    dernier_succes = case when v_anormal then dernier_succes else now() end,
    nb_personnes = (select count(*) from public.vigie_ppe_officiels where source_id = v_id and retire_le is null),
    message = v_message
  where id = v_id;

  v_correspondances := public.vigie__ppe_comparer(null);
  if v_nouveaux + v_retires + v_correspondances > 0 or v_anormal then
    insert into public.vigie_journal (auteur_id, auteur_nom, role, reseau, coopec, agence, type, objet, detail)
    values ('00000000-0000-0000-0000-000000000000', 'Robot PPE', 'robot', '', '', '', 'ppe_liste_officielle', v_id,
            jsonb_build_object('lus', v_lus, 'nouveaux', v_nouveaux, 'retires', v_retires,
                               'correspondances', v_correspondances, 'anormal', v_anormal));
  end if;
  return jsonb_build_object('etat', case when v_anormal then 'erreur' else 'ok' end, 'lus', v_lus,
    'nouveaux', v_nouveaux, 'retires', v_retires, 'correspondances', v_correspondances);
end
$$;

-- ---------------------------------------------------------------------------
-- 4. Fonctions de la conformité (poste)
-- ---------------------------------------------------------------------------

-- Pays, sources et état des lectures.
create or replace function public.vigie_ppe_listes()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__exiger_role('conformite');
  return coalesce((
    select jsonb_agg(jsonb_build_object(
        'code', pa.code, 'nom', pa.nom, 'surveille', pa.surveille,
        'modifiePar', pa.modifie_par_nom, 'modifieLe', pa.modifie_le,
        'personnes', (select count(*) from public.vigie_ppe_officiels o where o.pays = pa.code and o.retire_le is null),
        'anciens', (select count(*) from public.vigie_ppe_officiels o where o.pays = pa.code and o.retire_le is not null),
        'sources', coalesce((select jsonb_agg(jsonb_build_object(
            'id', s.id, 'nom', s.nom, 'url', s.url, 'methode', s.methode, 'etat', s.etat, 'message', s.message,
            'derniereLecture', s.derniere_lecture, 'dernierSucces', s.dernier_succes, 'nbPersonnes', s.nb_personnes)
            order by s.nom) from public.vigie_ppe_sources s where s.pays = pa.code), '[]'::jsonb))
      order by pa.surveille desc, pa.nom)
    from public.vigie_ppe_pays pa), '[]'::jsonb);
end
$$;

-- Recherche dans les listes (nom ou fonction), 200 résultats au plus.
create or replace function public.vigie_ppe_officiels(p_pays text default null, p_recherche text default null)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_mots text[] := public.vigie__mots_nom(p_recherche);
begin
  perform public.vigie__exiger_role('conformite');
  return coalesce((
    select jsonb_agg(x.j order by x.retire, x.nom)
      from (select (o.retire_le is not null) retire, o.nom,
                   jsonb_build_object('nom', o.nom, 'fonction', o.fonction, 'pays', o.pays, 'source', s.nom, 'url', s.url,
                     'methode', s.methode, 'premiereVue', o.premiere_vue, 'derniereVue', o.derniere_vue, 'retireLe', o.retire_le) j
              from public.vigie_ppe_officiels o join public.vigie_ppe_sources s on s.id = o.source_id
             where (p_pays is null or o.pays = p_pays)
               and (cardinality(v_mots) = 0 or o.mots operator(pg_catalog.@>) v_mots
                    or public.vigie__mots(o.fonction) operator(pg_catalog.@>) public.vigie__mots(p_recherche))
             order by (o.retire_le is not null), o.nom
             limit 200) x), '[]'::jsonb);
end
$$;

-- Choix des pays surveillés. Un pays ajouté est comparé tout de suite aux
-- membres déjà connus (s'il a déjà des listes).
create or replace function public.vigie_ppe_surveiller_pays(p_pays text, p_surveille boolean)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('conformite');
  v_n int := 0;
begin
  update public.vigie_ppe_pays set surveille = coalesce(p_surveille, false), modifie_par_nom = v_profil.nom, modifie_le = now()
   where code = p_pays;
  if not found then
    raise exception 'Pays inconnu.' using errcode = '22023';
  end if;
  if p_surveille then
    v_n := public.vigie__ppe_comparer(null);
  end if;
  perform public.vigie__journaliser(v_profil, case when p_surveille then 'ppe_pays_surveille' else 'ppe_pays_retire' end, p_pays);
  return jsonb_build_object('surveille', coalesce(p_surveille, false), 'correspondances', v_n);
end
$$;

-- Le circuit PPE affiche aussi les noms trouvés sur les listes.
create or replace function public.vigie_ppe_liste()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__exiger_role('conformite');
  return coalesce((
    select jsonb_agg(jsonb_build_object(
        'id', p.id, 'clientId', c.id, 'client', c.legal_name, 'numero', c.client_number,
        'chemin', p.chemin, 'categorie', p.categorie, 'fonction', p.fonction, 'motif', p.motif,
        'referenceLegale', p.reference_legale, 'statut', p.statut,
        'originePatrimoine', p.origine_patrimoine, 'origineFonds', p.origine_fonds,
        'motifDecision', p.motif_decision, 'decidePar', p.decide_par_nom, 'decideLe', p.decide_le,
        'reevaluation', p.reevaluation, 'aReevaluer', p.statut = 'autorisee' and p.reevaluation <= current_date + 90,
        'detecteLe', p.detecte_le,
        'alerte', (select a.reference from public.vigie_alertes a where a.id = p.alerte_id),
        'trouveSur', coalesce((select jsonb_agg(jsonb_build_object(
            'nomClient', k.nom_client, 'qui', k.qui, 'officiel', o.nom, 'fonction', o.fonction,
            'source', s.nom, 'url', s.url, 'methode', s.methode, 'retireLe', o.retire_le, 'trouveLe', k.trouve_le)
            order by k.trouve_le)
          from public.vigie_ppe_correspondances k
          join public.vigie_ppe_officiels o on o.id = k.officiel_id
          join public.vigie_ppe_sources s on s.id = o.source_id
         where k.company_id = p.company_id), '[]'::jsonb))
      order by (p.statut = 'a_examiner') desc, p.detecte_le desc)
    from public.vigie_ppe p join public.companies c on c.id = p.company_id), '[]'::jsonb);
end
$$;

-- ---------------------------------------------------------------------------
-- 5. Droits
-- ---------------------------------------------------------------------------

revoke all on function public.vigie__mots_nom(text), public.vigie__noms_concordent(text[], text[]),
  public.vigie__ppe_comparer(bigint), public.vigie__ppe_comparer_ligne(), public.vigie__robot(text)
  from public, anon, authenticated;
revoke all on function public.vigie_robot_programme(text), public.vigie_robot_deposer(text, jsonb, jsonb, text) from public;
grant execute on function public.vigie_robot_programme(text), public.vigie_robot_deposer(text, jsonb, jsonb, text)
  to anon, authenticated;
revoke all on function public.vigie_ppe_listes(), public.vigie_ppe_officiels(text, text),
  public.vigie_ppe_surveiller_pays(text, boolean), public.vigie_ppe_liste() from public, anon;
grant execute on function public.vigie_ppe_listes(), public.vigie_ppe_officiels(text, text),
  public.vigie_ppe_surveiller_pays(text, boolean), public.vigie_ppe_liste() to authenticated;

-- Clients déjà en base : comparés aux listes déjà déposées.
select public.vigie__ppe_comparer(null);
