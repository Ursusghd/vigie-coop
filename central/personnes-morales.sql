-- VIGIE-Coop · base centrale : dossier d'ouverture d'une personne morale
-- (association, GIE, société, coopérative) et ses bénéficiaires effectifs.
--
-- Loi uniforme LBC/FT/FP 2024-01, art. 2 (bénéficiaire effectif : personne
-- physique qui détient plus de 25 % du capital ou des droits de vote, ou qui
-- exerce le contrôle) et art. 26 à 28 (identification des personnes morales
-- et de leurs bénéficiaires effectifs).
--
-- À jouer APRÈS schema.sql, liaison.sql et ppe.sql. Rejouable.
-- Données fictives uniquement (exigence S08).

-- ---------------------------------------------------------------------------
-- 1. Champs du dossier
-- ---------------------------------------------------------------------------

alter table public.vigie_dossiers add column if not exists type_membre text not null default 'physique';
alter table public.vigie_dossiers drop constraint if exists vigie_dossiers_type_membre;
alter table public.vigie_dossiers add constraint vigie_dossiers_type_membre
  check (type_membre in ('physique', 'morale'));
alter table public.vigie_dossiers add column if not exists raison_sociale text;
alter table public.vigie_dossiers add column if not exists forme_juridique text;
alter table public.vigie_dossiers add column if not exists rccm text;
alter table public.vigie_dossiers add column if not exists ifu text;
alter table public.vigie_dossiers add column if not exists siege_social text;
alter table public.vigie_dossiers add column if not exists representant_nom text;
alter table public.vigie_dossiers add column if not exists representant_fonction text;
alter table public.vigie_dossiers add column if not exists statuts_vus boolean not null default false;
-- Bénéficiaires effectifs : tableau JSON de
--   { "nom", "npi", "nationalite", "part" (0 à 100), "controle" (texte), "ppe" (booléen) }.
alter table public.vigie_dossiers add column if not exists beneficiaires jsonb not null default '[]'::jsonb;
alter table public.vigie_dossiers drop constraint if exists vigie_dossiers_beneficiaires_tableau;
alter table public.vigie_dossiers add constraint vigie_dossiers_beneficiaires_tableau
  check (jsonb_typeof(beneficiaires) = 'array' and jsonb_array_length(beneficiaires) <= 20);

-- ---------------------------------------------------------------------------
-- 2. Éléments manquants : ceux d'une personne physique, ou ceux d'une
--    personne morale (le reste du dossier, PPE et mandataire, est commun).
-- ---------------------------------------------------------------------------

create or replace function public.vigie__manquants_morale(d public.vigie_dossiers)
returns text[]
language sql stable set search_path = ''
as $$
  select array_remove(array[
    case when coalesce(btrim(d.raison_sociale), '') = '' then 'Raison sociale' end,
    case when coalesce(btrim(d.forme_juridique), '') = '' then 'Forme juridique (association, GIE, SARL…)' end,
    case when coalesce(btrim(d.rccm), '') = '' then 'Numéro RCCM ou de récépissé' end,
    case when coalesce(btrim(d.siege_social), '') = '' then 'Siège social' end,
    case when coalesce(btrim(d.representant_nom), '') = '' or coalesce(btrim(d.representant_fonction), '') = ''
         then 'Représentant légal (nom et fonction)' end,
    case when not d.statuts_vus then 'Statuts et pièce d''immatriculation vus' end,
    case when jsonb_array_length(d.beneficiaires) = 0
         then 'Au moins un bénéficiaire effectif (art. 2 : plus de 25 % ou contrôle)' end,
    case when exists (select 1 from jsonb_array_elements(d.beneficiaires) b
                      where coalesce(btrim(b ->> 'nom'), '') = '' or coalesce(btrim(b ->> 'npi'), '') = '')
         then 'Bénéficiaires effectifs : nom et NPI de chacun' end,
    case when (select coalesce(sum((b ->> 'part')::numeric), 0) from jsonb_array_elements(d.beneficiaires) b
               where (b ->> 'part') ~ '^\d+(\.\d+)?$') > 100
         then 'Bénéficiaires effectifs : parts supérieures à 100 %' end,
    case when coalesce(btrim(d.telephone), '') = '' then 'Téléphone' end,
    case when coalesce(btrim(d.adresse), '') = '' then 'Adresse' end,
    case when d.revenu_mensuel_declare is null then 'Chiffre d''affaires mensuel déclaré' end,
    case when d.ppe_reponse is null then 'Question PPE (pour le représentant ou un bénéficiaire effectif)' end
  ], null)
$$;

-- vigie_manquants (ppe.sql) est renommée une fois en vigie__manquants_physique,
-- puis vigie_manquants aiguille selon le type de membre.
do $$
begin
  if not exists (select 1 from pg_proc p join pg_namespace n on n.oid = p.pronamespace
                 where n.nspname = 'public' and p.proname = 'vigie__manquants_physique') then
    alter function public.vigie_manquants(public.vigie_dossiers) rename to vigie__manquants_physique;
  end if;
end
$$;

create or replace function public.vigie_manquants(d public.vigie_dossiers)
returns text[]
language sql stable set search_path = ''
as $$
  select case when d.type_membre = 'morale'
              then public.vigie__manquants_morale(d)
              else public.vigie__manquants_physique(d) end
$$;
grant execute on function public.vigie_manquants(public.vigie_dossiers) to authenticated;

-- ---------------------------------------------------------------------------
-- 3. Enregistrement : celui de ppe.sql, avec les champs de la personne morale
-- ---------------------------------------------------------------------------

create or replace function public.vigie__beneficiaires_valides(p jsonb)
returns jsonb
language plpgsql immutable set search_path = ''
as $$
declare
  b jsonb;
  resultat jsonb := '[]'::jsonb;
begin
  if p is null or jsonb_typeof(p) <> 'array' then
    raise exception 'Bénéficiaires effectifs : liste attendue.' using errcode = '22023';
  end if;
  if jsonb_array_length(p) > 20 then
    raise exception 'Bénéficiaires effectifs : 20 au plus.' using errcode = '22023';
  end if;
  for b in select * from jsonb_array_elements(p) loop
    if jsonb_typeof(b) <> 'object' then
      raise exception 'Bénéficiaire effectif illisible.' using errcode = '22023';
    end if;
    if b ? 'part' and b ->> 'part' is not null and not ((b ->> 'part') ~ '^\d+(\.\d+)?$' and (b ->> 'part')::numeric <= 100) then
      raise exception 'Part d''un bénéficiaire effectif : nombre entre 0 et 100.' using errcode = '22023';
    end if;
    resultat := resultat || jsonb_build_array(jsonb_build_object(
      'nom', left(btrim(coalesce(b ->> 'nom', '')), 200),
      'npi', left(btrim(coalesce(b ->> 'npi', '')), 50),
      'nationalite', left(btrim(coalesce(b ->> 'nationalite', '')), 80),
      'part', case when (b ->> 'part') ~ '^\d+(\.\d+)?$' then (b ->> 'part')::numeric end,
      'controle', left(btrim(coalesce(b ->> 'controle', '')), 200),
      'ppe', coalesce((b ->> 'ppe')::boolean, false)));
  end loop;
  return resultat;
end
$$;

create or replace function public.vigie_enregistrer_dossier(p_dossier uuid, p_champs jsonb)
returns public.vigie_dossiers
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('front');
  v public.vigie_dossiers;
  n public.vigie_dossiers;
  v_benef jsonb;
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
  v_benef := case when p_champs ? 'beneficiaires'
                  then public.vigie__beneficiaires_valides(p_champs -> 'beneficiaires')
                  else v.beneficiaires end;
  -- Le type de membre est fixé à l'ouverture : il ne se change pas ici.
  n := jsonb_populate_record(v, p_champs - array[
    'id', 'reference', 'agence', 'statut', 'nom', 'prenoms', 'date_naissance', 'npi',
    'modifie_par_nom', 'modifie_le', 'transmis_par_nom', 'transmis_le',
    'decide_par_nom', 'decide_le', 'motif_renvoi', 'cree_le', 'company_id',
    'type_membre', 'beneficiaires', 'reseau', 'coopec']);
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
    raison_sociale = n.raison_sociale, forme_juridique = n.forme_juridique, rccm = n.rccm,
    ifu = n.ifu, siege_social = n.siege_social,
    representant_nom = n.representant_nom, representant_fonction = n.representant_fonction,
    statuts_vus = coalesce(n.statuts_vus, false),
    beneficiaires = v_benef,
    modifie_par_nom = v_profil.nom, modifie_le = now()
  where id = p_dossier
  returning * into v;
  perform public.vigie__journaliser(v_profil, 'dossier_complete', v.reference,
    jsonb_build_object('champs', (select coalesce(jsonb_agg(k), '[]'::jsonb) from jsonb_object_keys(p_champs) k)));
  return v;
end
$$;
grant execute on function public.vigie_enregistrer_dossier(uuid, jsonb) to authenticated;

-- ---------------------------------------------------------------------------
-- 4. Dossier validé : une personne morale devient un client avec ses
--    bénéficiaires effectifs (relus chaque jour contre les listes PPE par
--    le déclencheur de ppe-listes.sql).
-- ---------------------------------------------------------------------------

create or replace function public.vigie__ouvrir_client()
returns trigger
language plpgsql security definer set search_path = ''
as $$
declare
  v_id bigint;
  v_numero text := 'MBR-' || new.reference;
  b jsonb;
begin
  if new.statut <> 'valide' or old.statut = 'valide' or new.company_id is not null then
    return new;
  end if;
  if new.type_membre = 'morale' then
    insert into public.companies (client_number, legal_name, legal_form, registration_number, city, address, phone, sector,
                                  kyc_status, kyc_last_review, kyc_next_review, aml_risk_level, onboarding_date)
    values (v_numero, coalesce(nullif(btrim(new.raison_sociale), ''), new.nom), coalesce(new.forme_juridique, 'Personne morale'),
            new.rccm, replace(new.agence, 'Agence ', ''), coalesce(new.siege_social, new.adresse), new.telephone, new.profession,
            'approved', current_date, current_date + 365, 'medium', current_date)
    returning id into v_id;
    for b in select * from jsonb_array_elements(new.beneficiaires) loop
      begin
        insert into public.beneficial_owners (company_id, full_name, nationality, ownership_pct, is_pep)
        values (v_id, b ->> 'nom', nullif(b ->> 'nationalite', ''), (b ->> 'part')::numeric, coalesce((b ->> 'ppe')::boolean, false));
      exception when others then
        -- Table bancaire d'un autre schéma que prévu : l'ouverture du client
        -- ne doit pas échouer pour autant ; la liste reste dans le dossier.
        raise notice 'Bénéficiaire effectif non recopié : %', sqlerrm;
      end;
    end loop;
    insert into public.kyc_documents (company_id, doc_type, issued_date, expiry_date, status)
    values (v_id, 'Statuts', current_date, current_date + 3650, 'valid'),
           (v_id, 'Immatriculation (RCCM ou récépissé)', current_date, current_date + 365, 'valid');
  else
    insert into public.companies (client_number, legal_name, legal_form, city, address, phone, sector,
                                  kyc_status, kyc_last_review, kyc_next_review, aml_risk_level, onboarding_date)
    values (v_numero, new.nom || ' ' || new.prenoms, 'Particulier', replace(new.agence, 'Agence ', ''), new.adresse,
            new.telephone, new.profession, 'approved', current_date, current_date + 365, 'low', current_date)
    returning id into v_id;
    insert into public.vigie_membres (company_id, nom, prenoms, npi, date_naissance, profession, revenu_mensuel_declare)
    values (v_id, new.nom, new.prenoms, new.npi, new.date_naissance, new.profession, new.revenu_mensuel_declare);
    insert into public.kyc_documents (company_id, doc_type, issued_date, expiry_date, status)
    values (v_id, 'Pièce d''identité', current_date, current_date + 1825, 'valid'),
           (v_id, 'Justificatif de domicile', current_date, current_date + 365, 'valid');
  end if;
  insert into public.accounts (company_id, account_number, account_type, label)
  values (v_id, 'CPT-' || new.reference, 'current', 'Compte courant');
  new.company_id := v_id;
  return new;
end
$$;

-- ---------------------------------------------------------------------------
-- 5. Exemple fictif : un groupement d'intérêt économique à compléter
-- ---------------------------------------------------------------------------

insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, type_membre, raison_sociale, forme_juridique,
                                   siege_social, representant_nom, representant_fonction, beneficiaires)
select 'DM-PM-001', 'Agence Dantokpa', 'a_completer', 'GIE LES TRANSFORMATRICES DE GBEGAMEY', '', 'morale',
       'GIE Les Transformatrices de Gbégamey', 'GIE', 'Gbégamey, Cotonou', 'HOUNKPATIN Afiavi', 'Présidente',
       '[{"nom": "HOUNKPATIN Afiavi", "npi": "", "nationalite": "Béninoise", "part": 40, "controle": "Présidente", "ppe": false}]'::jsonb
where not exists (select 1 from public.vigie_dossiers where reference = 'DM-PM-001');
