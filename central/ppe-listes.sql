-- VIGIE-Coop : listes officielles de personnes politiquement exposées (PPE),
-- lues chaque jour sur les sites officiels par le robot (robot-ppe/), et
-- comparées aux membres et aux bénéficiaires effectifs. À exécuter après
-- ppe.sql. Rejouable.
--
-- Principes :
--   - la conformité choisit les pays à surveiller (onglet PPE du poste) ;
--   - le robot tourne une fois par jour hors des appareils, sans IA ni API
--     externe : il lit les pages officielles, les documents scannés (OCR),
--     les nominations publiées (règles d'extraction), la base libre
--     Wikidata (PPE et leur famille) et, si la conformité l'active, la base
--     ouverte OpenSanctions ; il dépose les listes ici ;
--   - zone couverte : les huit pays de l'UEMOA (sources officielles lues
--     directement pour le Bénin, le Sénégal, la Côte d'Ivoire et le Togo) et
--     les institutions régionales (BCEAO, BOAD, UEMOA) ;
--     les postes les lisent à leur connexion ;
--   - un nom trouvé sur une liste n'est qu'un indice (homonymes) : il crée un
--     cas « À examiner » du circuit PPE, jamais une qualification
--     automatique ; la décision reste celle d'un agent de conformité ;
--   - les noms sont comparés à une faute de frappe près, et une date de
--     naissance connue des deux côtés écarte les homonymes nés une autre
--     année (evaluation-ppe.sql mesure précision et rappel) ;
--   - les données des membres ne quittent jamais la base : la comparaison se
--     fait ici ;
--   - une personne qui disparaît d'une liste reste connue (« ancienne PPE ») :
--     la durée pendant laquelle elle reste PPE après la fin de ses fonctions
--     est à apprécier par la conformité.

-- ---------------------------------------------------------------------------
-- 1. Pays, sources, personnes trouvées
-- ---------------------------------------------------------------------------

-- Distance de Levenshtein (fautes de frappe), extension fournie avec
-- PostgreSQL.
create extension if not exists fuzzystrmatch with schema extensions;

create table if not exists public.vigie_ppe_pays (
  code             text primary key check (code ~ '^[A-Z]{2}$'),
  nom              text not null,
  surveille        boolean not null default false,
  modifie_par_nom  text,
  modifie_le       timestamptz
);
alter table public.vigie_ppe_pays enable row level security;
revoke all on public.vigie_ppe_pays from anon, authenticated;

-- Les huit pays de l'UEMOA et les institutions régionales (XU : BCEAO,
-- BOAD, UEMOA, AMF-UMOA) sont surveillés d'office ; le Nigeria et le Ghana à
-- la demande. Un pays déjà présent garde le choix de la conformité.
insert into public.vigie_ppe_pays (code, nom, surveille) values
  ('BJ', 'Bénin', true), ('BF', 'Burkina Faso', true), ('CI', 'Côte d''Ivoire', true),
  ('GW', 'Guinée-Bissau', true), ('ML', 'Mali', true), ('NE', 'Niger', true),
  ('SN', 'Sénégal', true), ('TG', 'Togo', true), ('NG', 'Nigeria', false), ('GH', 'Ghana', false),
  ('XU', 'Institutions régionales (BCEAO, BOAD, UEMOA)', true)
on conflict (code) do update set nom = excluded.nom;

-- Une source = une page ou un document officiel. Le robot la décrit à chaque
-- passage (robot-ppe/sources.py) ; son état dit si la lecture a réussi.
create table if not exists public.vigie_ppe_sources (
  id                text primary key check (id ~ '^[a-z0-9-]{3,60}$'),
  pays              text not null references public.vigie_ppe_pays (code),
  nom               text not null,
  url               text not null,
  methode           text not null,
  fonction_id       int references public.vigie_ppe_fonctions (id),
  derniere_lecture  timestamptz,
  dernier_succes    timestamptz,
  etat              text not null default 'attente' check (etat in ('attente', 'ok', 'erreur')),
  message           text,
  nb_personnes      int not null default 0
);
alter table public.vigie_ppe_sources enable row level security;
revoke all on public.vigie_ppe_sources from anon, authenticated;
-- page : page HTML lue directement ; ocr : document scanné lu par
-- reconnaissance de caractères ; nominations : nominations lues dans les
-- textes officiels (liste cumulative) ; base_ouverte : OpenSanctions ;
-- wikidata : base libre Wikidata (CC0), PPE et membres de leur famille.
alter table public.vigie_ppe_sources drop constraint if exists vigie_ppe_sources_methode_check;
update public.vigie_ppe_sources set methode = 'ocr' where methode = 'ia';
alter table public.vigie_ppe_sources add constraint vigie_ppe_sources_methode_check
  check (methode in ('page', 'ocr', 'nominations', 'base_ouverte', 'wikidata'));
-- Liste cumulative : personne n'en est retiré. Lecture en plusieurs lots :
-- début de la lecture en cours et nombre de personnes avant elle.
alter table public.vigie_ppe_sources add column if not exists cumulatif boolean not null default false;
alter table public.vigie_ppe_sources add column if not exists lecture_debut timestamptz;
alter table public.vigie_ppe_sources add column if not exists lecture_avant int;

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
-- Page où figure la personne (si ce n'est pas celle de la source), date de
-- naissance si la source la donne (« 1958 », « 1958-05-01 », plusieurs
-- séparées par « ; »), autres noms connus ; mots_tous : mots du nom et des
-- autres noms, pour trouver vite les candidats.
alter table public.vigie_ppe_officiels add column if not exists url text;
alter table public.vigie_ppe_officiels add column if not exists naissance text;
alter table public.vigie_ppe_officiels add column if not exists alias text[] not null default '{}';
alter table public.vigie_ppe_officiels add column if not exists mots_tous text[];
update public.vigie_ppe_officiels set mots_tous = mots where mots_tous is null;
alter table public.vigie_ppe_officiels alter column mots_tous set not null;
create index if not exists vigie_ppe_officiels_mots_tous on public.vigie_ppe_officiels using gin (mots_tous);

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

-- Réglages de la conformité. OpenSanctions : base ouverte sous licence
-- CC BY-NC 4.0, gratuite pour le test ; licence à prendre avant l'usage réel
-- (le contrôle des clients est un usage commercial selon OpenSanctions).
create table if not exists public.vigie_ppe_reglages (
  cle              text primary key check (cle in ('opensanctions')),
  actif            boolean not null,
  modifie_par_nom  text,
  modifie_le       timestamptz
);
alter table public.vigie_ppe_reglages enable row level security;
revoke all on public.vigie_ppe_reglages from anon, authenticated;
insert into public.vigie_ppe_reglages (cle, actif) values ('opensanctions', true) on conflict (cle) do nothing;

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

-- Deux mots se valent s'ils sont identiques, ou, à partir de cinq lettres,
-- à une lettre près (« dupon » / « dupont », « hounkpatin » / « hounkpatine »).
create or replace function public.vigie__mots_proches(a text, b text)
returns boolean
language sql immutable set search_path = ''
as $$
  select a = b or (least(length(a), length(b)) >= 5 and extensions.levenshtein(a, b) <= 1)
$$;

-- Deux noms concordent quand chaque mot du plus court (deux au moins) se
-- retrouve dans l'autre, à une faute de frappe près, avec au moins un mot
-- identique. Les homonymes passent : c'est voulu, l'agent tranche.
create or replace function public.vigie__noms_concordent(a text[], b text[])
returns boolean
language sql immutable set search_path = ''
as $$
  select cardinality(a) >= 2 and cardinality(b) >= 2 and a operator(pg_catalog.&&) b
     and not exists (
       select 1 from unnest(case when cardinality(a) <= cardinality(b) then a else b end) x
        where not exists (select 1 from unnest(case when cardinality(a) <= cardinality(b) then b else a end) y
                           where public.vigie__mots_proches(x, y)))
$$;

-- Mots retrouvés seulement à une lettre près : « dupon ≈ dupont ».
create or replace function public.vigie__ecarts_noms(a text[], b text[])
returns text
language sql immutable set search_path = ''
as $$
  select string_agg(x || ' ≈ ' || (select y from unnest(case when cardinality(a) <= cardinality(b) then b else a end) y
                                     where public.vigie__mots_proches(x, y) order by y limit 1), ', ' order by x)
    from unnest(case when cardinality(a) <= cardinality(b) then a else b end) x
   where not x = any(case when cardinality(a) <= cardinality(b) then b else a end)
$$;

-- Une date de naissance connue des deux côtés doit tomber la même année
-- (la source peut ne donner que l'année, ou plusieurs dates).
create or replace function public.vigie__naissances_compatibles(p_client date, p_source text)
returns boolean
language sql immutable set search_path = ''
as $$
  select p_client is null or coalesce(p_source, '') = ''
      or exists (select 1 from unnest(string_to_array(p_source, ';')) d where left(d, 4) = to_char(p_client, 'YYYY'))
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
  v_ecarts text;
  v_opensanctions boolean := coalesce((select actif from public.vigie_ppe_reglages where cle = 'opensanctions'), false);
  v_client bigint;
  v_indices int := 0;
  n int := 0;
begin
  for r in
    with personnes as (
      select m.company_id, 'membre'::text qui, btrim(m.nom || ' ' || m.prenoms) nom_client,
             public.vigie__mots_nom(m.nom || ' ' || m.prenoms) mots, m.date_naissance naissance
        from public.vigie_membres m
       where p_company is null or m.company_id = p_company
      union all
      select b.company_id, 'bénéficiaire effectif', b.full_name, public.vigie__mots_nom(b.full_name), b.birth_date
        from public.beneficial_owners b
       where p_company is null or b.company_id = p_company
    )
    select p.company_id, p.qui, p.nom_client, p.mots, p.naissance naissance_client,
           o.id officiel_id, o.nom officiel_nom, o.fonction, o.fonction_id, o.retire_le, o.naissance,
           coalesce(o.url, s.url) url, s.nom source_nom, s.methode, pa.nom pays_nom, t.nom_trouve, t.mots_trouves
      from personnes p
      join public.vigie_ppe_officiels o on o.mots_tous operator(pg_catalog.&&) p.mots
      join public.vigie_ppe_sources s on s.id = o.source_id and (s.methode <> 'base_ouverte' or v_opensanctions)
      join public.vigie_ppe_pays pa on pa.code = o.pays and pa.surveille
      cross join lateral (
        select x.nom nom_trouve, x.mots mots_trouves
          from (select o.nom, o.mots, 0::bigint rang
                union all
                select a, public.vigie__mots_nom(a), k from unnest(o.alias) with ordinality u(a, k)) x
         where public.vigie__noms_concordent(x.mots, p.mots)
         order by x.rang
         limit 1) t
     where public.vigie__naissances_compatibles(p.naissance, o.naissance)
     order by p.company_id, o.id
  loop
    insert into public.vigie_ppe_correspondances (company_id, officiel_id, qui, nom_client)
    values (r.company_id, r.officiel_id, r.qui, r.nom_client)
    on conflict (company_id, officiel_id, qui) do nothing
    returning id into v_id;
    continue when v_id is null and exists (select 1 from public.vigie_ppe where company_id = r.company_id);

    -- Au plus cinq indices détaillés par client et par passage : un nom très
    -- courant ne noie pas le motif ; tous restent dans « Trouvé sur les
    -- listes officielles ».
    if v_client is distinct from r.company_id then
      v_client := r.company_id;
      v_indices := 0;
    end if;
    v_indices := v_indices + 1;
    if v_indices > 5 then
      if v_indices = 6 then
        update public.vigie_ppe set motif = motif || E'\nD''autres noms des listes concordent : voir « Trouvé sur les listes officielles ».'
         where company_id = r.company_id;
      end if;
      continue;
    end if;

    v_ecarts := public.vigie__ecarts_noms(r.mots, r.mots_trouves);
    v_motif := case when r.qui = 'membre' then 'Le nom du membre « ' else 'Le nom du bénéficiaire effectif « ' end
      || r.nom_client || ' » correspond à « ' || r.officiel_nom || ' »'
      || case when r.nom_trouve <> r.officiel_nom then ' (autre nom connu : « ' || r.nom_trouve || ' »)' else '' end
      || case when v_ecarts is not null then ' à une lettre près (' || v_ecarts || ')' else '' end
      || ', ' || r.fonction || ' (' || r.source_nom || ', ' || r.pays_nom || ')'
      || case when r.naissance is null then ''
              when r.naissance_client is not null then ', même année de naissance (' || r.naissance || ' selon la source)'
              else ', né(e) le ou en ' || r.naissance || ' selon la source : comparer avec la pièce du client' end
      || case when r.retire_le is not null
              then ', qui n''apparaît plus sur cette liste depuis le ' || to_char(r.retire_le, 'DD/MM/YYYY') else '' end
      || case r.methode when 'ocr' then '. Liste lue par reconnaissance de texte (OCR) dans un document scanné'
                        when 'nominations' then '. Nomination lue dans un texte officiel publié'
                        when 'base_ouverte' then '. Donnée de la base ouverte OpenSanctions (licence CC BY-NC 4.0)'
                        when 'wikidata' then '. Donnée de la base libre Wikidata (licence CC0)'
                        else '' end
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

-- Pays à lire ce jour, et OpenSanctions si la conformité l'a activée.
create or replace function public.vigie_robot_programme(p_jeton text)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__robot(p_jeton);
  return jsonb_build_object(
    'pays', coalesce((select jsonb_agg(code order by code) from public.vigie_ppe_pays where surveille), '[]'),
    'opensanctions', coalesce((select actif from public.vigie_ppe_reglages where cle = 'opensanctions'), false));
end
$$;

-- Dépôt de la lecture d'une source : la liste complète des personnes qu'elle
-- nomme aujourd'hui, ou l'erreur rencontrée. Une longue liste arrive en
-- plusieurs lots (p_lot : {numero, dernier}), chaque appel restant court.
-- Au dernier lot, les absents sont marqués « retirés », sauf pour une liste
-- cumulative et sauf si la liste est anormalement courte (page cassée).
drop function if exists public.vigie_robot_deposer(text, jsonb, jsonb, text);
create or replace function public.vigie_robot_deposer(
  p_jeton text, p_source jsonb, p_personnes jsonb, p_erreur text default null, p_lot jsonb default null)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_id text := p_source ->> 'id';
  v_pays text := p_source ->> 'pays';
  v_methode text := p_source ->> 'methode';
  v_fonction int;
  v_cumulatif boolean := coalesce(p_source ->> 'cumulatif', '') = 'true';
  v_numero int;
  v_dernier boolean := coalesce(p_lot ->> 'dernier', 'true') = 'true';
  s public.vigie_ppe_sources;
  e jsonb;
  v_nom text;
  v_mots text[];
  v_alias text[];
  v_fonction_personne int;
  v_lus int;
  v_nouveaux int;
  v_retires int := 0;
  v_correspondances int := 0;
  v_anormal boolean;
  v_message text;
begin
  perform public.vigie__robot(p_jeton);
  if v_id is null or v_id !~ '^[a-z0-9-]{3,60}$' then
    raise exception 'Source : identifiant invalide.' using errcode = '22023';
  end if;
  if not exists (select 1 from public.vigie_ppe_pays where code = v_pays) then
    raise exception 'Source : pays inconnu.' using errcode = '22023';
  end if;
  if coalesce(p_source ->> 'fonction_id', '') !~ '^([0-9]{1,2})?$' or coalesce(p_lot ->> 'numero', '1') !~ '^[0-9]{1,4}$' then
    raise exception 'Source : description invalide.' using errcode = '22023';
  end if;
  v_fonction := nullif(p_source ->> 'fonction_id', '')::int;
  v_numero := coalesce(p_lot ->> 'numero', '1')::int;
  if coalesce(p_source ->> 'url', '') !~ '^https?://' or length(p_source ->> 'url') > 500
     or coalesce(v_methode, '') not in ('page', 'ocr', 'nominations', 'base_ouverte', 'wikidata')
     or length(coalesce(p_source ->> 'nom', '')) not between 3 and 200
     or (v_fonction is not null and not exists (select 1 from public.vigie_ppe_fonctions where id = v_fonction)) then
    raise exception 'Source : description invalide.' using errcode = '22023';
  end if;
  if v_methode = 'base_ouverte'
     and not coalesce((select actif from public.vigie_ppe_reglages where cle = 'opensanctions'), false) then
    raise exception 'OpenSanctions est désactivée par la conformité.' using errcode = '42501';
  end if;

  insert into public.vigie_ppe_sources (id, pays, nom, url, methode, fonction_id, cumulatif, derniere_lecture)
  values (v_id, v_pays, p_source ->> 'nom', p_source ->> 'url', v_methode, v_fonction, v_cumulatif, now())
  on conflict (id) do update set pays = excluded.pays, nom = excluded.nom, url = excluded.url,
    methode = excluded.methode, fonction_id = excluded.fonction_id, cumulatif = excluded.cumulatif, derniere_lecture = now();

  if p_erreur is not null then
    update public.vigie_ppe_sources set etat = 'erreur', message = left(p_erreur, 500), lecture_debut = null where id = v_id;
    return jsonb_build_object('etat', 'erreur');
  end if;
  if jsonb_typeof(p_personnes) <> 'array' or jsonb_array_length(p_personnes) > 3000 then
    raise exception 'Liste des personnes invalide.' using errcode = '22023';
  end if;

  if v_numero = 1 then
    update public.vigie_ppe_sources set lecture_debut = now(),
      lecture_avant = (select count(*) from public.vigie_ppe_officiels where source_id = v_id and retire_le is null)
    where id = v_id;
  end if;
  select * into s from public.vigie_ppe_sources where id = v_id;
  if s.lecture_debut is null then
    raise exception 'Lot reçu sans le premier lot de la lecture.' using errcode = '22023';
  end if;

  for e in select * from jsonb_array_elements(p_personnes) loop
    v_nom := btrim(left(e ->> 'nom', 200));
    v_mots := public.vigie__mots_nom(v_nom);
    continue when cardinality(v_mots) < 2 or length(coalesce(e ->> 'fonction', '')) not between 2 and 300;
    v_alias := case when jsonb_typeof(e -> 'alias') = 'array' then
        (select coalesce(array_agg(btrim(left(a, 200))), '{}')
           from (select a from jsonb_array_elements_text(e -> 'alias') a where btrim(a) <> '' limit 10) x)
      else '{}' end;
    v_fonction_personne := case when coalesce(e ->> 'fonction_id', '') ~ '^[0-9]{1,2}$' then (e ->> 'fonction_id')::int end;
    if not exists (select 1 from public.vigie_ppe_fonctions where id = v_fonction_personne) then
      v_fonction_personne := v_fonction;
    end if;
    insert into public.vigie_ppe_officiels (source_id, pays, nom, mots, mots_tous, cle, fonction, fonction_id, extrait,
                                            url, naissance, alias)
    values (v_id, v_pays, v_nom, v_mots,
            (select coalesce(array_agg(distinct w order by w), '{}')
               from (select unnest(v_mots) w union select unnest(public.vigie__mots_nom(a)) from unnest(v_alias) a) m),
            array_to_string(v_mots, ' '), btrim(left(e ->> 'fonction', 300)), v_fonction_personne, left(e ->> 'extrait', 500),
            case when coalesce(e ->> 'url', '') ~ '^https?://' and length(e ->> 'url') <= 500 then e ->> 'url' end,
            case when coalesce(e ->> 'naissance', '') ~ '^[0-9]{4}(-[0-9]{2}(-[0-9]{2})?)?(;[0-9]{4}(-[0-9]{2}(-[0-9]{2})?)?)*$'
                      and length(e ->> 'naissance') <= 60 then e ->> 'naissance' end,
            v_alias)
    on conflict (source_id, cle) do update set nom = excluded.nom, mots_tous = excluded.mots_tous,
      fonction = excluded.fonction, fonction_id = excluded.fonction_id, extrait = excluded.extrait, url = excluded.url,
      naissance = excluded.naissance, alias = excluded.alias, derniere_vue = now(), retire_le = null;
  end loop;

  if not v_dernier then
    return jsonb_build_object('etat', 'lot', 'numero', v_numero);
  end if;

  select count(*) filter (where derniere_vue >= s.lecture_debut), count(*) filter (where premiere_vue >= s.lecture_debut)
    into v_lus, v_nouveaux
    from public.vigie_ppe_officiels where source_id = v_id;
  -- Page cassée ou vidée : on ne retire personne sur la foi d'une liste vide
  -- ou deux fois plus courte que la précédente.
  v_anormal := v_lus = 0 or (not v_cumulatif and s.lecture_avant >= 6 and v_lus * 2 < s.lecture_avant);
  if not v_anormal and not v_cumulatif then
    update public.vigie_ppe_officiels set retire_le = now()
     where source_id = v_id and retire_le is null and derniere_vue < s.lecture_debut;
    get diagnostics v_retires = row_count;
  end if;

  v_message := v_lus || ' personne' || case when v_lus > 1 then 's' else '' end || ' lue' || case when v_lus > 1 then 's' else '' end
    || case when v_nouveaux > 0 then ', ' || v_nouveaux || ' nouvelle' || case when v_nouveaux > 1 then 's' else '' end else '' end
    || case when v_retires > 0 then ', ' || v_retires || ' retirée' || case when v_retires > 1 then 's' else '' end else '' end
    || case when v_anormal then '. Liste anormalement courte (' || coalesce(s.lecture_avant, 0) || ' personnes la fois précédente) : '
                                || 'personne n''a été retiré, la page est peut-être cassée.' else '' end;
  update public.vigie_ppe_sources set
    etat = case when v_anormal then 'erreur' else 'ok' end,
    dernier_succes = case when v_anormal then dernier_succes else now() end,
    nb_personnes = (select count(*) from public.vigie_ppe_officiels where source_id = v_id and retire_le is null),
    message = v_message,
    lecture_debut = null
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
            'id', s.id, 'nom', s.nom, 'url', s.url, 'methode', s.methode, 'cumulatif', s.cumulatif,
            'etat', s.etat, 'message', s.message,
            'derniereLecture', s.derniere_lecture, 'dernierSucces', s.dernier_succes, 'nbPersonnes', s.nb_personnes)
            order by s.nom) from public.vigie_ppe_sources s where s.pays = pa.code), '[]'::jsonb))
      order by pa.surveille desc, pa.nom)
    from public.vigie_ppe_pays pa), '[]'::jsonb);
end
$$;

-- Recherche dans les listes (nom, autre nom connu ou fonction), 200
-- résultats au plus.
-- Recherche tolérante dans les listes officielles : un nom mal écrit doit
-- quand même ressortir (« faure gnassigbe » retrouve « Faure Gnassingbé »).
-- 1. Rapprochement phonétique léger des deux côtés : lettres doublées,
--    ph/f, y/i, ou/u, h muet après une consonne (« dh » → « d »).
create or replace function public.vigie__mot_phonetique(p text)
returns text
language sql immutable set search_path = ''
as $$
  select regexp_replace(
           replace(replace(replace(regexp_replace(coalesce(p, ''), '([bcdfgjklmnpqrstvwxz])h', '\1', 'g'),
                                   'ph', 'f'), 'y', 'i'), 'ou', 'u'),
           '(.)\1+', '\1', 'g')
$$;

-- 2. Écart entre un mot tapé et un mot du nom, ou null s'ils ne se
--    ressemblent pas. Tolérance selon la longueur du mot tapé : aucune
--    faute jusqu'à 3 lettres, 1 jusqu'à 5, 2 jusqu'à 8, 3 au-delà. Un début
--    de mot suffit (« gnass » retrouve « gnassingbe »).
create or replace function public.vigie__ecart_mot(p_saisi text, p_mot text)
returns integer
language sql immutable set search_path = ''
as $$
  with v as (
    select public.vigie__mot_phonetique(p_saisi) s, public.vigie__mot_phonetique(p_mot) m,
           case when length(p_saisi) <= 3 then 0 when length(p_saisi) <= 5 then 1
                when length(p_saisi) <= 8 then 2 else 3 end tolerance
  ), d as (
    select case
             when p_saisi = p_mot or v.s = v.m then 0
             when length(p_saisi) >= 3 and (p_mot like p_saisi || '%' or v.m like v.s || '%') then 0
             else least(extensions.levenshtein(v.s, v.m),
                        extensions.levenshtein(v.s, left(v.m, length(v.s)))
                          + case when length(v.m) > length(v.s) then 0 else 1 end)
           end ecart, v.tolerance
      from v
  )
  select case when ecart <= tolerance then ecart end from d
$$;

create or replace function public.vigie_ppe_officiels(p_pays text default null, p_recherche text default null)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_mots text[] := public.vigie__mots_nom(p_recherche);
  n integer := cardinality(public.vigie__mots_nom(p_recherche));
begin
  perform public.vigie__exiger_role('conformite');
  return coalesce((
    select jsonb_agg(x.j order by x.trouves desc, x.ecart, x.retire, x.nom)
      from (select (o.retire_le is not null) retire, o.nom, c.trouves, c.ecart,
                   jsonb_build_object('nom', o.nom, 'fonction', o.fonction, 'pays', o.pays, 'source', s.nom,
                     'url', coalesce(o.url, s.url), 'methode', s.methode, 'naissance', o.naissance, 'alias', o.alias,
                     'premiereVue', o.premiere_vue, 'derniereVue', o.derniere_vue, 'retireLe', o.retire_le,
                     -- exact : tous les mots tels quels ; approchant : à
                     -- quelques lettres près ; partiel : un mot tapé n'a
                     -- pas été retrouvé.
                     'proximite', case when n = 0 or (c.trouves = n and c.ecart = 0) then 'exact'
                                       when c.trouves = n then 'approchant' else 'partiel' end) j
              from public.vigie_ppe_officiels o
              join public.vigie_ppe_sources s on s.id = o.source_id
              cross join lateral (
                -- Pour chaque mot tapé, le mot du nom le plus proche.
                select count(m.ecart)::integer trouves, coalesce(sum(m.ecart), 0)::integer ecart
                  from unnest(v_mots) t(mot)
                  cross join lateral (
                    select min(public.vigie__ecart_mot(t.mot, w)) ecart from unnest(o.mots_tous) w
                  ) m
              ) c
             where (p_pays is null or o.pays = p_pays)
               and (n = 0
                    -- Tous les mots retrouvés, ou tous sauf un quand on en
                    -- a tapé au moins deux (un mot trop déformé).
                    or c.trouves >= greatest(1, n - 1)
                    or public.vigie__mots(o.fonction) operator(pg_catalog.@>) public.vigie__mots(p_recherche))
             order by c.trouves desc, c.ecart, (o.retire_le is not null), o.nom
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

-- Réglages de la conformité (OpenSanctions).
create or replace function public.vigie_ppe_reglages()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__exiger_role('conformite');
  return jsonb_build_object('opensanctions', (
    select jsonb_build_object('actif', r.actif, 'modifiePar', r.modifie_par_nom, 'modifieLe', r.modifie_le,
             'personnes', (select count(*) from public.vigie_ppe_officiels o join public.vigie_ppe_sources s on s.id = o.source_id
                            where s.methode = 'base_ouverte' and o.retire_le is null))
      from public.vigie_ppe_reglages r where r.cle = 'opensanctions'));
end
$$;

-- Active ou désactive OpenSanctions. Désactivée, ses données sont effacées
-- (licence) : seules restent les listes officielles lues directement. Les
-- cas PPE déjà ouverts sont gardés, avec leur motif.
create or replace function public.vigie_ppe_regler(p_cle text, p_actif boolean)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('conformite');
  v_effaces int := 0;
  v_n int := 0;
begin
  update public.vigie_ppe_reglages set actif = coalesce(p_actif, false), modifie_par_nom = v_profil.nom, modifie_le = now()
   where cle = p_cle;
  if not found then
    raise exception 'Réglage inconnu.' using errcode = '22023';
  end if;
  if coalesce(p_actif, false) then
    v_n := public.vigie__ppe_comparer(null);
  else
    select count(*) into v_effaces from public.vigie_ppe_officiels o join public.vigie_ppe_sources s on s.id = o.source_id
     where s.methode = 'base_ouverte';
    delete from public.vigie_ppe_sources where methode = 'base_ouverte';
  end if;
  perform public.vigie__journaliser(v_profil, case when p_actif then 'ppe_reglage_active' else 'ppe_reglage_desactive' end,
    p_cle, jsonb_build_object('effaces', v_effaces));
  return jsonb_build_object('actif', coalesce(p_actif, false), 'effaces', v_effaces, 'correspondances', v_n);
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
            'source', s.nom, 'url', coalesce(o.url, s.url), 'methode', s.methode, 'naissance', o.naissance,
            'retireLe', o.retire_le, 'trouveLe', k.trouve_le)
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

revoke all on function public.vigie__mot_phonetique(text), public.vigie__ecart_mot(text, text) from public, anon, authenticated;
revoke all on function public.vigie__mots_nom(text), public.vigie__noms_concordent(text[], text[]),
  public.vigie__mots_proches(text, text), public.vigie__ecarts_noms(text[], text[]),
  public.vigie__naissances_compatibles(date, text),
  public.vigie__ppe_comparer(bigint), public.vigie__ppe_comparer_ligne(), public.vigie__robot(text)
  from public, anon, authenticated;
revoke all on function public.vigie_robot_programme(text), public.vigie_robot_deposer(text, jsonb, jsonb, text, jsonb)
  from public;
grant execute on function public.vigie_robot_programme(text), public.vigie_robot_deposer(text, jsonb, jsonb, text, jsonb)
  to anon, authenticated;
revoke all on function public.vigie_ppe_listes(), public.vigie_ppe_officiels(text, text),
  public.vigie_ppe_surveiller_pays(text, boolean), public.vigie_ppe_liste(), public.vigie_ppe_reglages(),
  public.vigie_ppe_regler(text, boolean) from public, anon;
grant execute on function public.vigie_ppe_listes(), public.vigie_ppe_officiels(text, text),
  public.vigie_ppe_surveiller_pays(text, boolean), public.vigie_ppe_liste(), public.vigie_ppe_reglages(),
  public.vigie_ppe_regler(text, boolean) to authenticated;

-- Clients déjà en base : comparés aux listes déjà déposées.
select public.vigie__ppe_comparer(null);
