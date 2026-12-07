-- VIGIE-Coop : circuit des personnes politiquement exposées (PPE) dans la
-- base commune. À exécuter après administration.sql. Rejouable.
--
-- Règle non négociable : une PPE n'est JAMAIS bloquée. Elle passe en
-- vigilance renforcée : un agent de conformité autorise la relation en
-- établissant l'origine du patrimoine et des fonds, ou écarte la
-- qualification avec un motif ; réévaluation à 3 ans.
--
-- Trois chemins de détection :
--   - la réponse du membre à la question PPE du dossier d'ouverture
--     (lui-même, un membre de sa famille, un proche associé) ;
--   - sa fonction déclarée (profession et employeur), comparée au même
--     référentiel de 11 fonctions que le poste (loi 2024-01, art. 2 pt 41) ;
--   - les données déjà connues : membre marqué PPE, entreprise liée à une
--     PPE ou bénéficiaire effectif PPE.
-- Chaque cas détecté crée une ligne dans vigie_ppe et une alerte de la
-- famille « identification » dans la file commune (poste et téléphones).

-- ---------------------------------------------------------------------------
-- 1. Question PPE du dossier d'ouverture
-- ---------------------------------------------------------------------------

alter table public.vigie_dossiers add column if not exists ppe_reponse text;
alter table public.vigie_dossiers drop constraint if exists vigie_dossiers_ppe_reponse;
alter table public.vigie_dossiers add constraint vigie_dossiers_ppe_reponse
  check (ppe_reponse in ('non', 'lui_meme', 'famille', 'proche'));
-- Fonction exercée (par le membre ou par la PPE dont il est proche), organisme,
-- et pour un proche : nom de la PPE et lien.
alter table public.vigie_dossiers add column if not exists ppe_fonction text;
alter table public.vigie_dossiers add column if not exists ppe_organisme text;
alter table public.vigie_dossiers add column if not exists ppe_personne text;
alter table public.vigie_dossiers add column if not exists ppe_lien text;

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
         then 'Mandataire (nom, NPI, lien) ou mention « sans mandataire »' end,
    case when d.ppe_reponse is null then 'Question PPE (fonction publique importante, pour le membre ou un proche)' end,
    case when d.ppe_reponse in ('lui_meme', 'famille', 'proche') and coalesce(btrim(d.ppe_fonction), '') = ''
         then 'PPE : fonction exercée' end,
    case when d.ppe_reponse in ('famille', 'proche')
              and (coalesce(btrim(d.ppe_personne), '') = '' or coalesce(btrim(d.ppe_lien), '') = '')
         then 'PPE : nom de la personne exposée et lien avec le membre' end
  ], null)
$$;

-- Même fonction que schema.sql, avec les champs PPE en plus.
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
  if p_champs ? 'ppe_reponse' and p_champs ->> 'ppe_reponse' is not null
     and p_champs ->> 'ppe_reponse' not in ('non', 'lui_meme', 'famille', 'proche') then
    raise exception 'Réponse PPE inconnue.' using errcode = '22023';
  end if;
  n := jsonb_populate_record(v, p_champs - array[
    'id', 'reference', 'agence', 'statut', 'nom', 'prenoms', 'date_naissance', 'npi',
    'modifie_par_nom', 'modifie_le', 'transmis_par_nom', 'transmis_le',
    'decide_par_nom', 'decide_le', 'motif_renvoi', 'cree_le', 'company_id']);
  update public.vigie_dossiers set
    type_piece = n.type_piece, numero_piece = n.numero_piece,
    piece_identite_vue = coalesce(n.piece_identite_vue, false),
    justificatif_domicile_vu = coalesce(n.justificatif_domicile_vu, false),
    telephone = n.telephone, adresse = n.adresse, profession = n.profession,
    employeur = n.employeur, revenu_mensuel_declare = n.revenu_mensuel_declare,
    sans_mandataire = coalesce(n.sans_mandataire, false),
    mandataire_nom = n.mandataire_nom, mandataire_npi = n.mandataire_npi,
    mandataire_lien = n.mandataire_lien,
    ppe_reponse = n.ppe_reponse,
    ppe_fonction = case when n.ppe_reponse = 'non' then null else n.ppe_fonction end,
    ppe_organisme = case when n.ppe_reponse = 'non' then null else n.ppe_organisme end,
    ppe_personne = case when n.ppe_reponse in ('famille', 'proche') then n.ppe_personne end,
    ppe_lien = case when n.ppe_reponse in ('famille', 'proche') then n.ppe_lien end,
    modifie_par_nom = v_profil.nom, modifie_le = now()
  where id = p_dossier
  returning * into v;
  perform public.vigie__journaliser(v_profil, 'dossier_complete', v.reference,
    jsonb_build_object('champs', (select coalesce(jsonb_agg(k), '[]'::jsonb) from jsonb_object_keys(p_champs) k)));
  return v;
end
$$;

-- ---------------------------------------------------------------------------
-- 2. Référentiel des fonctions (identique à desktop/src-tauri/migrations/007)
-- ---------------------------------------------------------------------------

create table if not exists public.vigie_ppe_fonctions (
  id                  int primary key,
  libelle             text not null,
  motifs_fonction     text not null,
  motifs_organisme    text,
  categorie           text not null,
  reference_legale    text not null
);
alter table public.vigie_ppe_fonctions enable row level security;
revoke all on public.vigie_ppe_fonctions from anon, authenticated;

insert into public.vigie_ppe_fonctions values
  (1, 'Chef de l''État, de gouvernement, ministre',
   'president republique|chef etat|premier ministre|ministre|ministre delegue|secretaire etat', null, 'i',
   'Loi 2024-01 art. 2 pt 41 a)'),
  (2, 'Membre de famille royale', 'roi|reine|prince|princesse|famille royale|chef traditionnel couronne', null, 'ii',
   'Loi 2024-01 art. 2 pt 41 b)'),
  (3, 'Secrétaire général de la Présidence, du gouvernement ou d''un ministère', 'secretaire general',
   'presidence|gouvernement|ministere|primature', 'iii', 'Loi 2024-01 art. 2 pt 41 c)'),
  (4, 'Directeur général de ministère', 'directeur general|directeur general adjoint|directeur cabinet',
   'ministere|presidence|gouvernement|primature', 'iii', 'Loi 2024-01 art. 2 pt 41 c)'),
  (5, 'Parlementaire', 'depute|parlementaire|senateur|president assemblee nationale', null, 'iv',
   'Loi 2024-01 art. 2 pt 41 d)'),
  (6, 'Membre d''une haute juridiction', 'juge|magistrat|conseiller|president|procureur general|premier president',
   'cour supreme|cour constitutionnelle|haute cour justice', 'v', 'Loi 2024-01 art. 2 pt 41 e)'),
  (7, 'Membre d''une cour des comptes ou d''une banque centrale',
   'membre|president|conseiller|gouverneur|vice gouverneur|directeur|administrateur',
   'cour comptes|chambre comptes|banque centrale|bceao', 'vi', 'Loi 2024-01 art. 2 pt 41 f)'),
  (8, 'Ambassadeur, chargé d''affaires, consul général', 'ambassadeur|charge affaires|consul general|haut commissaire',
   null, 'vii', 'Loi 2024-01 art. 2 pt 41 g)'),
  (9, 'Officier supérieur des forces armées',
   'general|colonel|lieutenant colonel|commandant|contre amiral|vice amiral|chef etat major',
   'forces armees|armee|gendarmerie|police republicaine|etat major|marine nationale', 'vii', 'Loi 2024-01 art. 2 pt 41 g)'),
  (10, 'Dirigeant d''entreprise publique',
   'directeur general|directeur general adjoint|president conseil administration|administrateur|directeur|president directeur general',
   'societe nationale|office national|agence nationale|port autonome|societe beninoise|loterie nationale|caisse nationale|entreprise publique|societe etat|office beninois',
   'viii', 'Loi 2024-01 art. 2 pt 41 h)'),
  (11, 'Haut responsable de parti politique',
   'president|secretaire general|secretaire executif|tresorier|vice president|porte parole|premier secretaire',
   'parti politique|parti|mouvement politique|union politique', 'ix', 'Loi 2024-01 art. 2 pt 41 i)')
on conflict (id) do update set libelle = excluded.libelle, motifs_fonction = excluded.motifs_fonction,
  motifs_organisme = excluded.motifs_organisme, categorie = excluded.categorie, reference_legale = excluded.reference_legale;

-- Libellé -> mots normalisés : sans accents, minuscules, mots-outils retirés,
-- abréviations développées, féminin ramené au masculin (comme ppe.rs).
create or replace function public.vigie__mots(p text)
returns text[]
language sql immutable set search_path = ''
as $$
  select coalesce(array_agg(m), '{}') from (
    select case w
        when 'dg' then 'directeur general' when 'dga' then 'directeur general adjoint'
        when 'sg' then 'secretaire general' when 'sga' then 'secretaire general adjoint'
        when 'pdg' then 'president directeur general' when 'dir' then 'directeur'
        when 'gal' then 'general' when 'gen' then 'general' when 'adj' then 'adjoint'
        when 'amb' then 'ambassadeur' when 'col' then 'colonel' when 'cdt' then 'commandant'
        when 'deputee' then 'depute' when 'senatrice' then 'senateur' when 'directrice' then 'directeur'
        when 'ambassadrice' then 'ambassadeur' when 'conseillere' then 'conseiller' when 'presidente' then 'president'
        when 'administratrice' then 'administrateur' when 'tresoriere' then 'tresorier' when 'generale' then 'general'
        when 'procureure' then 'procureur' when 'magistrate' then 'magistrat' when 'deleguee' then 'delegue'
        when 'adjointe' then 'adjoint' when 'chargee' then 'charge' when 'consule' then 'consul'
        else w end as e
    from unnest(regexp_split_to_array(
      btrim(regexp_replace(lower(translate(coalesce(p, ''),
        'àâäáãéèêëíìîïóòôöõúùûüçñÀÂÄÁÃÉÈÊËÍÌÎÏÓÒÔÖÕÚÙÛÜÇÑ',
        'aaaaaeeeeiiiiooooouuuucnaaaaaeeeeiiiiooooouuuucn')), '[^a-z0-9]+', ' ', 'g')), ' ')) w
    where w <> '' and w not in ('de','du','des','d','le','la','les','l','et','en','au','aux','a','pour','par','sur','chez','un','une','the','of')
  ) s, unnest(string_to_array(s.e, ' ')) m
$$;

-- Fonction du référentiel reconnue dans (fonction, organisme), ou null. Un
-- motif est reconnu quand tous ses mots sont présents ; l'organisme est
-- exigé pour les fonctions qui ne suffisent pas seules (« directeur »).
create or replace function public.vigie__fonction_ppe(p_fonction text, p_organisme text)
returns public.vigie_ppe_fonctions
language sql stable set search_path = ''
as $$
  select f.* from public.vigie_ppe_fonctions f
   where exists (select 1 from unnest(string_to_array(f.motifs_fonction, '|')) mf
                  where public.vigie__mots(mf) <@ public.vigie__mots(p_fonction))
     and (f.motifs_organisme is null
          or exists (select 1 from unnest(string_to_array(f.motifs_organisme, '|')) mo
                      where public.vigie__mots(mo) <@ public.vigie__mots(coalesce(p_organisme, '') || ' ' || coalesce(p_fonction, ''))))
   order by (f.motifs_organisme is null), f.id
   limit 1
$$;

-- ---------------------------------------------------------------------------
-- 3. Statuts PPE des clients
-- ---------------------------------------------------------------------------

create table if not exists public.vigie_ppe (
  id                  uuid primary key default gen_random_uuid(),
  company_id          bigint not null unique references public.companies (id) on delete cascade,
  chemin              text not null check (chemin in ('declaration', 'fonction_declaree', 'famille', 'proche', 'donnees_existantes', 'beneficiaire')),
  categorie           text,
  fonction            text,
  motif               text not null,
  reference_legale    text,
  statut              text not null default 'a_examiner' check (statut in ('a_examiner', 'autorisee', 'ecartee')),
  origine_patrimoine  text,
  origine_fonds       text,
  motif_decision      text,
  decide_par_nom      text,
  decide_le           timestamptz,
  reevaluation        date,
  detecte_le          timestamptz not null default now(),
  alerte_id           uuid references public.vigie_alertes (id) on delete set null
);
alter table public.vigie_ppe enable row level security;
revoke all on public.vigie_ppe from anon, authenticated;

create sequence if not exists public.vigie_alertes_ppe_seq;
revoke all on sequence public.vigie_alertes_ppe_seq from anon, authenticated;

-- Enregistre un cas PPE et son alerte, sauf s'il existe déjà pour ce client.
create or replace function public.vigie__signaler_ppe(
  p_company bigint, p_chemin text, p_categorie text, p_fonction text, p_motif text, p_reference text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  c public.companies;
  v_alerte uuid;
  v_comptes text;
begin
  if exists (select 1 from public.vigie_ppe where company_id = p_company) then
    return;
  end if;
  select * into c from public.companies where id = p_company;
  select coalesce(string_agg(account_number, ', ' order by id), '') into v_comptes from public.accounts where company_id = p_company;
  insert into public.vigie_alertes (reference, gravite, categorie, client, comptes, motifs, montant, fondement,
                                    echeance, company_id, source, cle_source)
  values ('AL-P' || lpad(nextval('public.vigie_alertes_ppe_seq')::text, 3, '0'), 'moderee',
          'identification : personne politiquement exposée', c.legal_name, v_comptes, array[p_motif], 0,
          'Personne politiquement exposée (' || coalesce(p_reference, 'loi 2024-01, art. 2 pt 41') || ') : '
          || 'vigilance renforcée, jamais de blocage. Autoriser la relation en établissant l''origine du patrimoine et '
          || 'des fonds, ou écarter la qualification avec un motif (menu PPE du poste). Réévaluation à 3 ans.',
          now() + interval '30 days', p_company, 'base', 'ppe:' || p_company)
  on conflict (cle_source) do nothing
  returning id into v_alerte;
  insert into public.vigie_ppe (company_id, chemin, categorie, fonction, motif, reference_legale, alerte_id)
  values (p_company, p_chemin, p_categorie, p_fonction, p_motif, p_reference, v_alerte)
  on conflict (company_id) do nothing;
end
$$;

-- Examine un dossier validé (ou un membre existant) et signale s'il y a lieu.
create or replace function public.vigie__examiner_ppe(p_company bigint, d public.vigie_dossiers)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  f public.vigie_ppe_fonctions;
  v_qui text := coalesce(d.nom || ' ' || d.prenoms, '');
begin
  if d.ppe_reponse = 'lui_meme' then
    f := public.vigie__fonction_ppe(d.ppe_fonction, d.ppe_organisme);
    perform public.vigie__signaler_ppe(p_company, 'declaration', f.categorie, d.ppe_fonction,
      'Le membre déclare exercer ou avoir exercé une fonction exposée : ' || d.ppe_fonction
        || coalesce(' (' || nullif(btrim(d.ppe_organisme), '') || ')', '')
        || coalesce('. Fonction reconnue : ' || f.libelle, '') || '.',
      f.reference_legale);
  elsif d.ppe_reponse in ('famille', 'proche') then
    f := public.vigie__fonction_ppe(d.ppe_fonction, d.ppe_organisme);
    perform public.vigie__signaler_ppe(p_company, case d.ppe_reponse when 'famille' then 'famille' else 'proche' end,
      'x', d.ppe_fonction,
      'Le membre déclare que ' || d.ppe_personne || ', ' || d.ppe_fonction
        || coalesce(' (' || nullif(btrim(d.ppe_organisme), '') || ')', '')
        || case d.ppe_reponse when 'famille' then ', est de sa famille' else ', est un proche associé' end
        || ' (lien : ' || d.ppe_lien || ').',
      coalesce(f.reference_legale, 'Loi 2024-01 art. 2 pt 41 j)'));
  else
    -- Réponse « non » : la fonction déclarée est quand même comparée au
    -- référentiel (une déclaration peut être fausse ou mal comprise).
    f := public.vigie__fonction_ppe(d.profession, d.employeur);
    if f.id is not null then
      perform public.vigie__signaler_ppe(p_company, 'fonction_declaree', f.categorie, d.profession,
        'Fonction déclarée « ' || d.profession || coalesce(' », employeur « ' || nullif(btrim(d.employeur), ''), '')
          || ' » : correspond à « ' || f.libelle || ' ». Le membre a répondu non à la question PPE : à vérifier.',
        f.reference_legale);
    end if;
  end if;
end
$$;

-- Dossier validé : examen PPE juste après l'ouverture du client.
create or replace function public.vigie__ppe_apres_validation()
returns trigger
language plpgsql security definer set search_path = ''
as $$
begin
  if new.statut = 'valide' and old.statut <> 'valide' and new.company_id is not null then
    update public.vigie_membres set est_ppe = (new.ppe_reponse = 'lui_meme') where company_id = new.company_id;
    perform public.vigie__examiner_ppe(new.company_id, new);
  end if;
  return null;
end
$$;
drop trigger if exists vigie_ppe_validation on public.vigie_dossiers;
create trigger vigie_ppe_validation after update on public.vigie_dossiers
  for each row execute function public.vigie__ppe_apres_validation();

-- Clients déjà en base : PPE connues, ou fonction reconnue dans la profession
-- ou le secteur. Rejouable : un client déjà examiné n'est pas repris.
create or replace function public.vigie__ppe_reprendre()
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  r record;
  f public.vigie_ppe_fonctions;
begin
  -- Cas restés sans alerte (alerte effacée par donnees-demo.sql) : repris.
  delete from public.vigie_ppe where alerte_id is null and statut = 'a_examiner';
  for r in
    select c.id, c.legal_name, c.sector, c.is_pep_related, m.est_ppe, m.profession,
           (select string_agg(b.full_name, ', ') from public.beneficial_owners b where b.company_id = c.id and b.is_pep) pep_beneficiaires
      from public.companies c left join public.vigie_membres m on m.company_id = c.id
     where not exists (select 1 from public.vigie_ppe p where p.company_id = c.id)
     order by c.id
  loop
    f := public.vigie__fonction_ppe(r.profession, null);
    if coalesce(r.est_ppe, false) then
      perform public.vigie__signaler_ppe(r.id, 'donnees_existantes', f.categorie, r.profession,
        'Membre enregistré comme PPE' || coalesce(' (profession déclarée : ' || r.profession || ')', '') || '.', f.reference_legale);
    elsif r.pep_beneficiaires is not null then
      perform public.vigie__signaler_ppe(r.id, 'beneficiaire', null, null,
        'Bénéficiaire effectif politiquement exposé : ' || r.pep_beneficiaires || '.', 'Loi 2024-01 art. 2 pt 41');
    elsif coalesce(r.is_pep_related, false) then
      perform public.vigie__signaler_ppe(r.id, 'donnees_existantes', null, null,
        'Client enregistré comme lié à une PPE dans le système bancaire.', 'Loi 2024-01 art. 2 pt 41');
    elsif f.id is not null then
      perform public.vigie__signaler_ppe(r.id, 'fonction_declaree', f.categorie, r.profession,
        'Profession déclarée « ' || r.profession || ' » : correspond à « ' || f.libelle || ' ».', f.reference_legale);
    end if;
  end loop;
end
$$;
select public.vigie__ppe_reprendre();

-- Fiche client : une décision de la conformité l'emporte sur les données
-- d'origine (qualification écartée = « Non »).
create or replace function public.vigie__client_ppe(p_client bigint)
returns boolean
language sql stable security definer set search_path = ''
as $$
  select case p.statut
           when 'autorisee' then true
           when 'ecartee' then false
           else coalesce(m.est_ppe, false) or coalesce(c.is_pep_related, false)
                or exists (select 1 from public.beneficial_owners b where b.company_id = c.id and b.is_pep)
         end
    from public.companies c
    left join public.vigie_membres m on m.company_id = c.id
    left join public.vigie_ppe p on p.company_id = c.id
   where c.id = p_client
$$;
revoke all on function public.vigie__client_ppe(bigint) from public, anon, authenticated;

-- ---------------------------------------------------------------------------
-- 4. Fonctions appelées par les applications (conformité)
-- ---------------------------------------------------------------------------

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
        'alerte', (select a.reference from public.vigie_alertes a where a.id = p.alerte_id))
      order by (p.statut = 'a_examiner') desc, p.detecte_le desc)
    from public.vigie_ppe p join public.companies c on c.id = p.company_id), '[]'::jsonb);
end
$$;

-- Décision : autoriser (origines du patrimoine et des fonds obligatoires) ou
-- écarter (motif obligatoire). Une décision déjà prise peut être revue à la
-- réévaluation : chaque décision est inscrite au journal.
create or replace function public.vigie_decider_ppe(
  p_ppe uuid, p_decision text, p_origine_patrimoine text default null, p_origine_fonds text default null, p_motif text default null)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('conformite');
  p public.vigie_ppe;
  c public.companies;
begin
  if p_decision not in ('autorisee', 'ecartee') then
    raise exception 'Décision inconnue.' using errcode = '22023';
  end if;
  if p_decision = 'autorisee' and (length(btrim(coalesce(p_origine_patrimoine, ''))) < 5 or length(btrim(coalesce(p_origine_fonds, ''))) < 5) then
    raise exception 'Pour autoriser la relation, indiquez l''origine du patrimoine et l''origine des fonds.' using errcode = '22023';
  end if;
  if length(btrim(coalesce(p_motif, ''))) < 5 then
    raise exception 'Motif obligatoire (5 caractères au moins).' using errcode = '22023';
  end if;
  select * into p from public.vigie_ppe where id = p_ppe for update;
  if not found then
    raise exception 'Cas PPE introuvable.' using errcode = 'P0002';
  end if;
  select * into c from public.companies where id = p.company_id;
  update public.vigie_ppe set
    statut = p_decision,
    origine_patrimoine = case when p_decision = 'autorisee' then btrim(p_origine_patrimoine) end,
    origine_fonds = case when p_decision = 'autorisee' then btrim(p_origine_fonds) end,
    motif_decision = btrim(p_motif), decide_par_nom = v_profil.nom, decide_le = now(),
    reevaluation = case when p_decision = 'autorisee' then current_date + interval '3 years' end
  where id = p_ppe
  returning * into p;
  -- Le statut PPE affiché dans la fiche client suit la décision.
  update public.vigie_membres set est_ppe = (p_decision = 'autorisee') where company_id = p.company_id;
  if p.alerte_id is not null then
    insert into public.vigie_actions (alerte_id, code, libelle, motif, auteur_id, auteur_nom, agence)
    values (p.alerte_id, case when p_decision = 'autorisee' then 'surveillance_renforcee' else 'consigner' end,
            case when p_decision = 'autorisee' then 'PPE : relation autorisée, vigilance renforcée' else 'PPE : qualification écartée' end,
            btrim(p_motif), v_profil.id, v_profil.nom, v_profil.agence)
    on conflict (alerte_id, code) do nothing;
  end if;
  perform public.vigie__journaliser(v_profil, 'ppe_' || p_decision, c.client_number,
    jsonb_build_object('motif', btrim(p_motif)));
  return jsonb_build_object('statut', p.statut, 'reevaluation', p.reevaluation);
end
$$;

revoke all on function public.vigie__mots(text), public.vigie__fonction_ppe(text, text),
  public.vigie__signaler_ppe(bigint, text, text, text, text, text),
  public.vigie__examiner_ppe(bigint, public.vigie_dossiers), public.vigie__ppe_apres_validation(),
  public.vigie__ppe_reprendre()
  from public, anon, authenticated;
revoke all on function public.vigie_ppe_liste(), public.vigie_decider_ppe(uuid, text, text, text, text) from public, anon;
grant execute on function public.vigie_ppe_liste(), public.vigie_decider_ppe(uuid, text, text, text, text) to authenticated;
