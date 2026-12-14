-- VIGIE-Coop : base centrale de test (Supabase / PostgreSQL).
--
-- Ce script crée tout ce dont l'application mobile a besoin pour que
-- plusieurs personnes travaillent en même temps, chacune avec son compte et
-- son rôle : profils, alertes partagées, dispositions, dossiers membres,
-- journal. Il est rejouable sans perte (create ... if not exists, create or
-- replace) et ne touche à AUCUNE table qui ne commence pas par « vigie_ ».
--
-- Principe de sécurité : l'application n'a que la clé publique du projet.
-- Tout ce qu'elle peut lire est filtré ligne par ligne selon le rôle du
-- compte connecté (RLS), et elle ne peut RIEN écrire directement : chaque
-- écriture passe par une fonction ci-dessous, qui vérifie le rôle côté
-- serveur et inscrit l'acte au journal dans la même transaction.
--
-- À exécuter avec le rôle postgres (éditeur SQL de Supabase, ou connexion
-- directe). Voir central/README.md.

-- ---------------------------------------------------------------------------
-- 1. Tables
-- ---------------------------------------------------------------------------

create table if not exists public.vigie_profils (
  id          uuid primary key references auth.users (id) on delete cascade,
  identifiant text not null unique,
  nom         text not null,
  role        text not null check (role in ('front', 'conformite', 'superadmin')),
  reseau      text not null default 'Réseau de démonstration',
  coopec      text not null default 'Coopec de démonstration',
  agence      text not null,
  actif       boolean not null default true,
  cree_le     timestamptz not null default now()
);

-- Base créée avant le rôle superadmin (lecture du journal, rien d'autre).
alter table public.vigie_profils drop constraint if exists vigie_profils_role_check;
alter table public.vigie_profils add constraint vigie_profils_role_check
  check (role in ('front', 'conformite', 'superadmin'));

create table if not exists public.vigie_alertes (
  id                    uuid primary key default gen_random_uuid(),
  reference             text not null unique,
  gravite               text not null check (gravite in ('critique', 'elevee', 'moderee')),
  categorie             text not null,
  recue_le              timestamptz not null default now(),
  echeance              timestamptz,
  client                text not null,
  comptes               text not null default '',
  motifs                text[] not null default '{}',
  montant               bigint not null default 0,
  fondement             text not null default '',
  lue_par_nom           text,
  lue_le                timestamptz,
  prise_en_charge_nom   text,
  prise_en_charge_le    timestamptz
);

create table if not exists public.vigie_actions (
  id          uuid primary key default gen_random_uuid(),
  alerte_id   uuid not null references public.vigie_alertes (id) on delete cascade,
  code        text not null check (code in (
                'suspendre_operation', 'geler_avoirs', 'surveillance_renforcee',
                'suspendre_mandataire', 'prendre_en_charge', 'escalader',
                'demander_complement', 'consigner')),
  libelle     text not null,
  motif       text not null,
  auteur_id   uuid not null references public.vigie_profils (id),
  auteur_nom  text not null,
  agence      text not null,
  horodatage  timestamptz not null default now(),
  -- Une même disposition ne se prend qu'une fois par alerte : si deux agents
  -- la confirment en même temps, le second reçoit une erreur claire.
  unique (alerte_id, code)
);

create table if not exists public.vigie_dossiers (
  id                        uuid primary key default gen_random_uuid(),
  reference                 text not null unique,
  agence                    text not null,
  statut                    text not null default 'a_completer'
                              check (statut in ('a_completer', 'transmis', 'valide', 'renvoye')),
  -- Identité, reçue à l'ouverture.
  nom                       text not null,
  prenoms                   text not null,
  date_naissance            date,
  npi                       text,
  -- Compléments attendus du front officer.
  type_piece                text,
  numero_piece              text,
  piece_identite_vue        boolean not null default false,
  justificatif_domicile_vu  boolean not null default false,
  telephone                 text,
  adresse                   text,
  profession                text,
  employeur                 text,
  revenu_mensuel_declare    bigint,
  sans_mandataire           boolean not null default false,
  mandataire_nom            text,
  mandataire_npi            text,
  mandataire_lien           text,
  -- Suivi.
  modifie_par_nom           text,
  modifie_le                timestamptz,
  transmis_par_nom          text,
  transmis_le               timestamptz,
  decide_par_nom            text,
  decide_le                 timestamptz,
  motif_renvoi              text,
  cree_le                   timestamptz not null default now()
);

-- Journal en ajout seul : personne, pas même une fonction ci-dessous, ne
-- modifie ni ne supprime une ligne (aucun droit update/delete n'est accordé
-- et aucune fonction n'en fait).
create table if not exists public.vigie_journal (
  id          uuid primary key default gen_random_uuid(),
  horodatage  timestamptz not null default now(),
  auteur_id   uuid not null,
  auteur_nom  text not null,
  role        text not null,
  reseau      text not null,
  coopec      text not null,
  agence      text not null,
  type        text not null,
  objet       text not null,
  detail      jsonb not null default '{}'
);

create index if not exists vigie_actions_alerte on public.vigie_actions (alerte_id);
create index if not exists vigie_journal_horodatage on public.vigie_journal (horodatage desc);
create index if not exists vigie_dossiers_statut on public.vigie_dossiers (statut);

-- ---------------------------------------------------------------------------
-- 2. Droits : lecture filtrée par rôle, aucune écriture directe
-- ---------------------------------------------------------------------------

alter table public.vigie_profils  enable row level security;
alter table public.vigie_alertes  enable row level security;
alter table public.vigie_actions  enable row level security;
alter table public.vigie_dossiers enable row level security;
alter table public.vigie_journal  enable row level security;

-- Supabase accorde par défaut tous les droits aux rôles de l'API sur les
-- nouvelles tables de « public ». On les retire, puis on ne rend que la
-- lecture aux comptes connectés. Un visiteur non connecté (anon) n'a rien.
revoke all on public.vigie_profils, public.vigie_alertes, public.vigie_actions,
              public.vigie_dossiers, public.vigie_journal
  from anon, authenticated;
grant select on public.vigie_profils, public.vigie_alertes, public.vigie_actions,
                public.vigie_dossiers, public.vigie_journal
  to authenticated;

-- Double authentification : vrai si la session en cours a validé son second
-- facteur (code à 6 chiffres d'une application d'authentification). Supabase
-- l'inscrit dans le jeton (« aal2 ») ; il ne peut pas être forgé par
-- l'application, le jeton étant signé par le serveur.
create or replace function public.vigie_aal2()
returns boolean
language sql stable set search_path = ''
as $$
  select coalesce((select auth.jwt()) ->> 'aal', '') = 'aal2'
$$;

-- Rôle du compte connecté (null si compte inconnu ou désactivé).
create or replace function public.vigie_role()
returns text
language sql stable security definer set search_path = ''
as $$
  select p.role from public.vigie_profils p
   where p.id = (select auth.uid()) and p.actif
$$;

drop policy if exists vigie_profils_soi on public.vigie_profils;
create policy vigie_profils_soi on public.vigie_profils
  for select to authenticated
  using (id = (select auth.uid()));

-- Alertes et dispositions : agents de conformité seulement. Un front officer
-- ne doit pas savoir qu'un client fait l'objet d'un soupçon (art. 25).
drop policy if exists vigie_alertes_conformite on public.vigie_alertes;
create policy vigie_alertes_conformite on public.vigie_alertes
  for select to authenticated
  using ((select public.vigie_aal2()) and (select public.vigie_role()) = 'conformite');

drop policy if exists vigie_actions_conformite on public.vigie_actions;
create policy vigie_actions_conformite on public.vigie_actions
  for select to authenticated
  using ((select public.vigie_aal2()) and (select public.vigie_role()) = 'conformite');

-- Toutes les règles ci-dessous, sauf celle du profil, exigent en plus la
-- double authentification (vigie_aal2) : avec le seul mot de passe, un compte
-- ne lit que son propre profil.

-- Dossiers : le front officer voit tous les dossiers ; la conformité ne voit
-- un dossier qu'une fois transmis.
drop policy if exists vigie_dossiers_lecture on public.vigie_dossiers;
create policy vigie_dossiers_lecture on public.vigie_dossiers
  for select to authenticated
  using (
    (select public.vigie_aal2())
    and (
      (select public.vigie_role()) = 'front'
      or ((select public.vigie_role()) = 'conformite' and statut <> 'a_completer')
    )
  );

-- Journal : le superadmin seul. Ceux dont les actes sont tracés ne le lisent
-- pas, pas même leurs propres lignes.
drop policy if exists vigie_journal_lecture on public.vigie_journal;
create policy vigie_journal_lecture on public.vigie_journal
  for select to authenticated
  using ((select public.vigie_aal2()) and (select public.vigie_role()) = 'superadmin');

-- ---------------------------------------------------------------------------
-- 3. Fonctions internes
-- ---------------------------------------------------------------------------

-- Profil du compte connecté, ou erreur si le rôle attendu n'est pas le sien
-- (null : tout rôle).
create or replace function public.vigie__exiger_role(p_role text)
returns public.vigie_profils
language plpgsql stable security definer set search_path = ''
as $$
declare
  v public.vigie_profils;
begin
  select * into v from public.vigie_profils where id = (select auth.uid()) and actif;
  if not found then
    raise exception 'Compte inconnu ou désactivé.' using errcode = '42501';
  end if;
  if not public.vigie_aal2() then
    raise exception 'Double authentification requise.' using errcode = '42501';
  end if;
  if p_role is not null and v.role <> p_role then
    raise exception 'Action réservée au rôle « % ».', p_role using errcode = '42501';
  end if;
  return v;
end
$$;

create or replace function public.vigie__journaliser(
  p public.vigie_profils, p_type text, p_objet text, p_detail jsonb default '{}')
returns void
language sql security definer set search_path = ''
as $$
  insert into public.vigie_journal (auteur_id, auteur_nom, role, reseau, coopec, agence, type, objet, detail)
  values (p.id, p.nom, p.role, p.reseau, p.coopec, p.agence, p_type, p_objet, coalesce(p_detail, '{}'::jsonb))
$$;

-- Éléments encore manquants d'un dossier. Sert à l'affichage (colonne
-- calculée : select=*,vigie_manquants) et au contrôle avant transmission.
create or replace function public.vigie_manquants(d public.vigie_dossiers)
returns text[]
language sql stable set search_path = ''
as $$
  select array_remove(array[
    case when coalesce(btrim(d.numero_piece), '') = '' or coalesce(btrim(d.type_piece), '') = ''
         then 'Pièce d''identité (type et numéro)' end,
    case when not d.piece_identite_vue then 'Original de la pièce d''identité vu' end,
    case when not d.justificatif_domicile_vu then 'Justificatif de domicile vu' end,
    case when coalesce(btrim(d.telephone), '') = '' then 'Téléphone' end,
    case when coalesce(btrim(d.adresse), '') = '' then 'Adresse' end,
    case when coalesce(btrim(d.profession), '') = '' then 'Profession' end,
    case when d.revenu_mensuel_declare is null then 'Revenu mensuel déclaré' end,
    case when not d.sans_mandataire
              and (coalesce(btrim(d.mandataire_nom), '') = ''
                   or coalesce(btrim(d.mandataire_npi), '') = ''
                   or coalesce(btrim(d.mandataire_lien), '') = '')
         then 'Mandataire (nom, NPI, lien) ou mention « sans mandataire »' end
  ], null)
$$;

-- ---------------------------------------------------------------------------
-- 4. Fonctions appelées par l'application (seule voie d'écriture)
-- ---------------------------------------------------------------------------

-- Ouverture du détail d'une alerte : consultation journalisée à chaque fois
-- (secret professionnel), première lecture enregistrée sur l'alerte (art. 19).
create or replace function public.vigie_ouvrir_alerte(p_alerte uuid)
returns public.vigie_alertes
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('conformite');
  v public.vigie_alertes;
begin
  update public.vigie_alertes
     set lue_par_nom = v_profil.nom, lue_le = now()
   where id = p_alerte and lue_le is null;
  select * into v from public.vigie_alertes where id = p_alerte;
  if not found then
    raise exception 'Alerte introuvable.' using errcode = 'P0002';
  end if;
  perform public.vigie__journaliser(v_profil, 'alerte_consultee', v.reference);
  return v;
end
$$;

create or replace function public.vigie_agir(p_alerte uuid, p_code text, p_libelle text, p_motif text)
returns public.vigie_actions
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('conformite');
  v_alerte public.vigie_alertes;
  v public.vigie_actions;
begin
  select * into v_alerte from public.vigie_alertes where id = p_alerte for update;
  if not found then
    raise exception 'Alerte introuvable.' using errcode = 'P0002';
  end if;
  if coalesce(btrim(p_motif), '') = '' then
    raise exception 'Le motif est obligatoire.' using errcode = '22023';
  end if;
  begin
    insert into public.vigie_actions (alerte_id, code, libelle, motif, auteur_id, auteur_nom, agence)
    values (p_alerte, p_code, p_libelle, btrim(p_motif), v_profil.id, v_profil.nom, v_profil.agence)
    returning * into v;
  exception when unique_violation then
    raise exception 'Cette disposition a déjà été prise sur cette alerte.' using errcode = '23505';
  end;
  if p_code = 'prendre_en_charge' then
    update public.vigie_alertes
       set prise_en_charge_nom = v_profil.nom, prise_en_charge_le = now()
     where id = p_alerte;
  end if;
  perform public.vigie__journaliser(v_profil, 'disposition', v_alerte.reference,
    jsonb_build_object('code', p_code, 'motif', btrim(p_motif), 'canal', 'mobile'));
  return v;
end
$$;

-- Enregistrement des compléments d'un dossier par le front officer. Seules
-- les colonnes listées ici sont modifiables ; le journal garde le nom des
-- champs modifiés, pas leur valeur (minimisation).
create or replace function public.vigie_enregistrer_dossier(p_dossier uuid, p_champs jsonb)
returns public.vigie_dossiers
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('front');
  v public.vigie_dossiers;
  n public.vigie_dossiers;
begin
  select * into v from public.vigie_dossiers where id = p_dossier for update;
  if not found then
    raise exception 'Dossier introuvable.' using errcode = 'P0002';
  end if;
  if v.statut not in ('a_completer', 'renvoye') then
    raise exception 'Ce dossier a été transmis : il n''est plus modifiable.' using errcode = '42501';
  end if;
  n := jsonb_populate_record(v, p_champs - array[
    'id', 'reference', 'agence', 'statut', 'nom', 'prenoms', 'date_naissance', 'npi',
    'modifie_par_nom', 'modifie_le', 'transmis_par_nom', 'transmis_le',
    'decide_par_nom', 'decide_le', 'motif_renvoi', 'cree_le']);
  update public.vigie_dossiers set
    type_piece = n.type_piece, numero_piece = n.numero_piece,
    piece_identite_vue = coalesce(n.piece_identite_vue, false),
    justificatif_domicile_vu = coalesce(n.justificatif_domicile_vu, false),
    telephone = n.telephone, adresse = n.adresse, profession = n.profession,
    employeur = n.employeur, revenu_mensuel_declare = n.revenu_mensuel_declare,
    sans_mandataire = coalesce(n.sans_mandataire, false),
    mandataire_nom = n.mandataire_nom, mandataire_npi = n.mandataire_npi,
    mandataire_lien = n.mandataire_lien,
    modifie_par_nom = v_profil.nom, modifie_le = now()
  where id = p_dossier
  returning * into v;
  perform public.vigie__journaliser(v_profil, 'dossier_complete', v.reference,
    jsonb_build_object('champs', (select coalesce(jsonb_agg(k), '[]'::jsonb) from jsonb_object_keys(p_champs) k)));
  return v;
end
$$;

create or replace function public.vigie_transmettre_dossier(p_dossier uuid)
returns public.vigie_dossiers
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('front');
  v public.vigie_dossiers;
  v_manque text[];
begin
  select * into v from public.vigie_dossiers where id = p_dossier for update;
  if not found then
    raise exception 'Dossier introuvable.' using errcode = 'P0002';
  end if;
  if v.statut not in ('a_completer', 'renvoye') then
    raise exception 'Ce dossier a déjà été transmis.' using errcode = '42501';
  end if;
  v_manque := public.vigie_manquants(v);
  if cardinality(v_manque) > 0 then
    raise exception 'Dossier incomplet : %.', array_to_string(v_manque, ' ; ') using errcode = '22023';
  end if;
  update public.vigie_dossiers
     set statut = 'transmis', transmis_par_nom = v_profil.nom, transmis_le = now(),
         decide_par_nom = null, decide_le = null, motif_renvoi = null
   where id = p_dossier
  returning * into v;
  perform public.vigie__journaliser(v_profil, 'dossier_transmis', v.reference);
  return v;
end
$$;

-- Décision de la conformité sur un dossier transmis. Celui qui complète un
-- dossier (front) ne peut pas le valider : séparation des tâches (A02).
create or replace function public.vigie_decider_dossier(p_dossier uuid, p_decision text, p_motif text default null)
returns public.vigie_dossiers
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('conformite');
  v public.vigie_dossiers;
begin
  if p_decision not in ('valide', 'renvoye') then
    raise exception 'Décision inconnue.' using errcode = '22023';
  end if;
  if p_decision = 'renvoye' and coalesce(btrim(p_motif), '') = '' then
    raise exception 'Un renvoi doit être motivé.' using errcode = '22023';
  end if;
  select * into v from public.vigie_dossiers where id = p_dossier for update;
  if not found then
    raise exception 'Dossier introuvable.' using errcode = 'P0002';
  end if;
  if v.statut <> 'transmis' then
    raise exception 'Ce dossier n''est pas en attente de validation.' using errcode = '42501';
  end if;
  update public.vigie_dossiers
     set statut = p_decision, decide_par_nom = v_profil.nom, decide_le = now(),
         motif_renvoi = case when p_decision = 'renvoye' then btrim(p_motif) end
   where id = p_dossier
  returning * into v;
  perform public.vigie__journaliser(v_profil, 'dossier_' || p_decision, v.reference,
    case when p_decision = 'renvoye' then jsonb_build_object('motif', btrim(p_motif)) else '{}'::jsonb end);
  return v;
end
$$;

-- ---------------------------------------------------------------------------
-- Journal des actions : inscription par les applications, lecture
-- ---------------------------------------------------------------------------

-- Actes que seul le téléphone ou le poste connaît : connexion, déconnexion,
-- import d'un fichier, export d'un document… L'auteur est toujours le compte
-- connecté. `p_identifiant` est celui au nom duquel l'application a inscrit
-- l'acte : s'il diffère (changement de session entre-temps), l'acte est refusé
-- plutôt qu'attribué à une autre personne. `origine` distingue ces actes
-- déclarés par une application de ceux que la base a constatés elle-même.
create or replace function public.vigie_tracer(
  p_identifiant text, p_type text, p_objet text, p_detail text, p_origine text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role(null);
begin
  if v_profil.identifiant is distinct from p_identifiant then
    raise exception 'Acte d''un autre compte.' using errcode = '42501';
  end if;
  if p_origine is null or p_origine not in ('poste', 'telephone')
     or p_type is null or p_type !~ '^[a-z0-9_]{3,60}$' then
    raise exception 'Acte mal formé.' using errcode = '22023';
  end if;
  perform public.vigie__journaliser(v_profil, p_type, left(coalesce(p_objet, ''), 300),
    jsonb_build_object('origine', p_origine, 'texte', left(coalesce(p_detail, ''), 2000)));
end
$$;

-- Lecture par pages, du plus récent au plus ancien. La page suivante se
-- demande avec l'horodatage et l'identifiant de la dernière ligne reçue.
create or replace function public.vigie_lire_journal(
  p_avant timestamptz default null, p_avant_id uuid default null, p_limite integer default 100,
  p_auteur text default null, p_type text default null, p_texte text default null,
  p_du date default null, p_au date default null)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('superadmin');
  v_limite integer := least(greatest(coalesce(p_limite, 100), 1), 500);
  v_texte text := nullif(btrim(p_texte), '');
  v_total bigint;
  v_lignes jsonb;
begin
  -- Lire le journal est aussi un acte ; une ligne par séance de lecture.
  if p_avant is null and not exists (
    select 1 from public.vigie_journal j
     where j.auteur_id = v_profil.id and j.type = 'journal_consulte'
       and j.horodatage > now() - interval '10 minutes') then
    perform public.vigie__journaliser(v_profil, 'journal_consulte', 'journal');
  end if;

  with filtre as materialized (
    select j.* from public.vigie_journal j
     where (p_auteur is null or j.auteur_nom = p_auteur)
       and (p_type is null or j.type = p_type)
       and (p_du is null or j.horodatage >= (p_du::timestamp at time zone 'Africa/Porto-Novo'))
       and (p_au is null or j.horodatage < ((p_au + 1)::timestamp at time zone 'Africa/Porto-Novo'))
       and (v_texte is null or strpos(lower(concat_ws(' ', j.auteur_nom, j.objet, j.type, j.detail::text)), lower(v_texte)) > 0)
  ), page as (
    select * from filtre f
     where p_avant is null or (f.horodatage, f.id) < (p_avant, p_avant_id)
     order by f.horodatage desc, f.id desc
     limit v_limite
  )
  select (select count(*) from filtre),
         (select coalesce(jsonb_agg(to_jsonb(page) - 'auteur_id' order by page.horodatage desc, page.id desc), '[]') from page)
    into v_total, v_lignes;

  return jsonb_build_object(
    'total', v_total,
    'lignes', v_lignes,
    'auteurs', (select coalesce(jsonb_agg(distinct j.auteur_nom), '[]') from public.vigie_journal j),
    'types', (select coalesce(jsonb_agg(distinct j.type), '[]') from public.vigie_journal j));
end
$$;

-- Actes faits directement dans la base par son administrateur.
create or replace function public.vigie__journaliser_administration(p_type text, p_objet text, p_detail jsonb)
returns void
language sql security definer set search_path = ''
as $$
  insert into public.vigie_journal (auteur_id, auteur_nom, role, reseau, coopec, agence, type, objet, detail)
  values ('00000000-0000-0000-0000-000000000000', 'Administration de la base', 'administration', '', '', '',
          p_type, p_objet, p_detail)
$$;

-- ---------------------------------------------------------------------------
-- 5. Création d'un compte (administration, jamais depuis l'application)
-- ---------------------------------------------------------------------------

-- select public.vigie_admin_creer_compte('prenom.nom', 'NOM P.', 'front', 'Agence X', 'mot de passe');
-- L'identifiant de connexion est « prenom.nom » ; Supabase le stocke sous la
-- forme d'une adresse technique prenom.nom@vigiecoop.test, jamais utilisée
-- pour envoyer un courriel. Rejouer la fonction sur un identifiant existant
-- remplace son mot de passe, son nom, son rôle et son agence.
-- Règles des mots de passe : 8 caractères au moins, une majuscule, une
-- minuscule, un chiffre et un caractère spécial. Mêmes règles dans les
-- applications (auth.rs, auth.ts, mobile/src/central.ts).
create or replace function public.vigie__exiger_mot_de_passe(p_mot_de_passe text)
returns void
language plpgsql immutable set search_path = ''
as $$
begin
  if char_length(coalesce(p_mot_de_passe, '')) < 8
     or p_mot_de_passe !~ '[[:upper:]]' or p_mot_de_passe !~ '[[:lower:]]'
     or p_mot_de_passe !~ '[0-9]' or p_mot_de_passe !~ '[^[:alnum:]]' then
    raise exception 'Le mot de passe doit contenir au moins 8 caractères, dont une majuscule, une minuscule, un chiffre et un caractère spécial.'
      using errcode = '22023';
  end if;
end
$$;

create or replace function public.vigie_admin_creer_compte(
  p_identifiant text, p_nom text, p_role text, p_agence text, p_mot_de_passe text)
returns uuid
language plpgsql set search_path = ''
as $$
declare
  v_identifiant text := lower(btrim(p_identifiant));
  v_email text := v_identifiant || '@vigiecoop.test';
  v_id uuid;
begin
  perform public.vigie__exiger_mot_de_passe(p_mot_de_passe);
  select id into v_id from auth.users where email = v_email;
  if v_id is null then
    v_id := gen_random_uuid();
    insert into auth.users (
      instance_id, id, aud, role, email, encrypted_password, email_confirmed_at,
      raw_app_meta_data, raw_user_meta_data, created_at, updated_at,
      confirmation_token, recovery_token, email_change_token_new, email_change)
    values (
      '00000000-0000-0000-0000-000000000000', v_id, 'authenticated', 'authenticated', v_email,
      extensions.crypt(p_mot_de_passe, extensions.gen_salt('bf')), now(),
      '{"provider":"email","providers":["email"]}', '{}', now(), now(), '', '', '', '');
    insert into auth.identities (
      id, user_id, provider_id, identity_data, provider, last_sign_in_at, created_at, updated_at)
    values (
      gen_random_uuid(), v_id, v_id::text,
      jsonb_build_object('sub', v_id::text, 'email', v_email, 'email_verified', true),
      'email', now(), now(), now());
  else
    update auth.users
       set encrypted_password = extensions.crypt(p_mot_de_passe, extensions.gen_salt('bf')),
           updated_at = now()
     where id = v_id;
  end if;
  insert into public.vigie_profils (id, identifiant, nom, role, agence)
  values (v_id, v_identifiant, p_nom, p_role, p_agence)
  on conflict (id) do update
    set nom = excluded.nom, role = excluded.role, agence = excluded.agence, actif = true;
  perform public.vigie__journaliser_administration('compte_enregistre', v_identifiant,
    jsonb_build_object('role', p_role, 'agence', p_agence));
  return v_id;
end
$$;

-- Téléphone perdu ou application d'authentification réinstallée : supprime
-- le second facteur du compte et ferme ses sessions. À la connexion suivante,
-- la personne enregistre un nouveau second facteur (QR code).
-- select public.vigie_admin_reinitialiser_2fa('prenom');
create or replace function public.vigie_admin_reinitialiser_2fa(p_identifiant text)
returns integer
language plpgsql set search_path = ''
as $$
declare
  v_id uuid;
  v_n integer;
begin
  select id into v_id from auth.users where email = lower(btrim(p_identifiant)) || '@vigiecoop.test';
  if v_id is null then
    raise exception 'Compte inconnu : %', p_identifiant;
  end if;
  delete from auth.mfa_factors where user_id = v_id;
  get diagnostics v_n = row_count;
  delete from auth.sessions where user_id = v_id;
  perform public.vigie__journaliser_administration('second_facteur_reinitialise', lower(btrim(p_identifiant)), '{}');
  return v_n;
end
$$;

-- ---------------------------------------------------------------------------
-- 6. Qui peut appeler quoi
-- ---------------------------------------------------------------------------

revoke all on function
  public.vigie_aal2(),
  public.vigie_admin_reinitialiser_2fa(text),
  public.vigie_role(),
  public.vigie__exiger_role(text),
  public.vigie__journaliser(public.vigie_profils, text, text, jsonb),
  public.vigie_manquants(public.vigie_dossiers),
  public.vigie_ouvrir_alerte(uuid),
  public.vigie_agir(uuid, text, text, text),
  public.vigie_enregistrer_dossier(uuid, jsonb),
  public.vigie_transmettre_dossier(uuid),
  public.vigie_decider_dossier(uuid, text, text),
  public.vigie_tracer(text, text, text, text, text),
  public.vigie_lire_journal(timestamptz, uuid, integer, text, text, text, date, date),
  public.vigie__journaliser_administration(text, text, jsonb),
  public.vigie_admin_creer_compte(text, text, text, text, text)
from public, anon, authenticated;

grant execute on function
  public.vigie_aal2(),
  public.vigie_role(),
  public.vigie_manquants(public.vigie_dossiers),
  public.vigie_ouvrir_alerte(uuid),
  public.vigie_agir(uuid, text, text, text),
  public.vigie_enregistrer_dossier(uuid, jsonb),
  public.vigie_transmettre_dossier(uuid),
  public.vigie_decider_dossier(uuid, text, text),
  public.vigie_tracer(text, text, text, text, text),
  public.vigie_lire_journal(timestamptz, uuid, integer, text, text, text, date, date)
to authenticated;

-- Fait relire à l'API (PostgREST) les nouvelles tables et fonctions.
notify pgrst, 'reload schema';
