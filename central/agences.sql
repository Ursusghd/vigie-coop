-- VIGIE-Coop · base centrale : rattachement des comptes à une agence.
--
-- Règle métier (équipe, 14 décembre 2026) :
--   - le superadmin choisit l'agence de chaque compte (front officer ou
--     agent de conformité) dans la liste des agences de la table bancaire
--     `branches` ;
--   - un agent de conformité ne voit et ne traite (valide, renvoie) que les
--     dossiers d'ouverture de SON agence, c'est-à-dire ceux des front
--     officers de son agence ; un front officer ne voit que les dossiers de
--     son agence ;
--   - les alertes, le profilage, la détection et les PPE restent visibles
--     par toute la conformité du réseau (inchangé).
-- Les fonctions de l'application (security definer) sont couvertes par un
-- déclencheur : un dossier d'une autre agence est refusé même par appel
-- direct.
--
-- À jouer APRÈS reseaux.sql. Rejouable.

-- ---------------------------------------------------------------------------
-- 1. Nom d'agence comparable (casse, accents, « Agence » en tête ignorés)
-- ---------------------------------------------------------------------------

create or replace function public.vigie__agence_norme(p text)
returns text
language sql immutable set search_path = ''
as $$
  select btrim(regexp_replace(regexp_replace(lower(translate(coalesce(p, ''),
           'àâäáãåéèêëíìîïóòôöõúùûüçñÿýÀÂÄÁÃÅÉÈÊËÍÌÎÏÓÒÔÖÕÚÙÛÜÇÑŸÝ',
           'aaaaaaeeeeiiiiooooouuuucnyyaaaaaaeeeeiiiiooooouuuucnyy')),
         '^\s*agence\s+(de\s+|d''\s*)?', ''), '[^a-z0-9]+', ' ', 'g'))
$$;

create or replace function public.vigie__mon_agence()
returns text
language sql stable security definer set search_path = ''
as $$
  select p.agence from public.vigie_profils p where p.id = (select auth.uid())
$$;

-- Vrai si le dossier est de l'agence de l'appelant. Le superadmin, le
-- robot et le moteur (pas de personne connectée) ne sont pas filtrés ici :
-- les règles par rôle de schema.sql s'appliquent déjà.
create or replace function public.vigie__meme_agence(p_agence text)
returns boolean
language sql stable security definer set search_path = ''
as $$
  select (select auth.uid()) is null
      or coalesce((select p.role from public.vigie_profils p where p.id = (select auth.uid())), '') = 'superadmin'
      or public.vigie__agence_norme(p_agence) = public.vigie__agence_norme(public.vigie__mon_agence())
$$;

revoke all on function public.vigie__agence_norme(text), public.vigie__mon_agence(), public.vigie__meme_agence(text) from public, anon;
grant execute on function public.vigie__agence_norme(text), public.vigie__mon_agence(), public.vigie__meme_agence(text) to authenticated;

-- ---------------------------------------------------------------------------
-- 2. Liste des agences : table bancaire `branches`
-- ---------------------------------------------------------------------------
-- La colonne du nom n'est pas la même selon les bases : la première
-- trouvée parmi name, branch_name, label, libelle, nom, city est retenue.

create or replace function public.vigie__agences()
returns text[]
language plpgsql stable security definer set search_path = ''
as $$
declare
  v text[] := '{}';
begin
  if to_regclass('public.branches') is not null then
    execute $q$
      select coalesce(array_agg(distinct n order by n), '{}')
        from (select btrim(coalesce(j ->> 'name', j ->> 'branch_name', j ->> 'label', j ->> 'libelle',
                                    j ->> 'nom', j ->> 'city')) n
                from (select to_jsonb(b) j from public.branches b) x) y
       where coalesce(n, '') <> ''
    $q$ into v;
  end if;
  -- Sans table `branches` (ou vide) : les agences déjà connues.
  if cardinality(v) = 0 then
    select coalesce(array_agg(distinct a order by a), '{}') into v
      from (select agence a from public.vigie_profils union select agence from public.vigie_dossiers) s
     where coalesce(btrim(a), '') <> '';
  end if;
  return v;
end
$$;
revoke all on function public.vigie__agences() from public, anon, authenticated;

-- Pour le formulaire de création de compte du superadmin.
create or replace function public.vigie_sa_agences()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__exiger_role('superadmin');
  return to_jsonb(public.vigie__agences());
end
$$;

-- L'agence saisie doit être l'une des agences connues ; renvoie son nom
-- tel qu'écrit dans la liste.
create or replace function public.vigie__agence_valide(p_agence text)
returns text
language plpgsql stable security definer set search_path = ''
as $$
declare
  v_liste text[] := public.vigie__agences();
  v text;
begin
  select a into v from unnest(v_liste) a
   where public.vigie__agence_norme(a) = public.vigie__agence_norme(p_agence) limit 1;
  if v is null then
    raise exception 'Agence inconnue : choisissez-la dans la liste des agences.' using errcode = '22023';
  end if;
  return v;
end
$$;
revoke all on function public.vigie__agence_valide(text) from public, anon, authenticated;

-- ---------------------------------------------------------------------------
-- 3. Création d'un compte : agence choisie dans la liste
-- ---------------------------------------------------------------------------

create or replace function public.vigie_sa_creer_compte(
  p_identifiant text, p_nom text, p_role text, p_agence text, p_mot_de_passe text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v_identifiant text := lower(btrim(coalesce(p_identifiant, '')));
  v_agence text;
  v_id uuid;
begin
  if v_identifiant !~ '^[a-z][a-z0-9._-]{2,39}$' then
    raise exception 'Identifiant : 3 à 40 caractères, lettres minuscules, chiffres, point, tiret.' using errcode = '22023';
  end if;
  if p_role not in ('front', 'conformite', 'superadmin') then
    raise exception 'Rôle inconnu.' using errcode = '22023';
  end if;
  if length(btrim(coalesce(p_nom, ''))) < 3 then
    raise exception 'Nom obligatoire.' using errcode = '22023';
  end if;
  -- Front officer et agent de conformité : agence de la liste, obligatoire.
  v_agence := case when p_role = 'superadmin' and coalesce(btrim(p_agence), '') = ''
                   then v_admin.agence else public.vigie__agence_valide(p_agence) end;
  if exists (select 1 from public.vigie_profils where identifiant = v_identifiant)
     or exists (select 1 from auth.users where email = v_identifiant || '@vigiecoop.test') then
    raise exception 'Cet identifiant existe déjà (un compte supprimé garde le sien).' using errcode = '23505';
  end if;
  if length(coalesce(p_mot_de_passe, '')) < 10 then
    raise exception 'Mot de passe trop court (10 caractères au moins).' using errcode = '22023';
  end if;
  v_id := public.vigie_admin_creer_compte(v_identifiant, btrim(p_nom), p_role, v_agence, p_mot_de_passe);
  update public.vigie_profils
     set reseau = v_admin.reseau, coopec = v_admin.coopec, statut = 'actif', statut_le = now(),
         statut_par = v_admin.nom, statut_motif = 'Création'
   where id = v_id;
  perform public.vigie__journaliser(v_admin, 'compte_cree', v_identifiant,
    jsonb_build_object('role', p_role, 'agence', v_agence));
end
$$;

-- Changer l'agence d'un compte existant (mutation d'un agent).
create or replace function public.vigie_sa_changer_agence(p_identifiant text, p_agence text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v_agence text := public.vigie__agence_valide(p_agence);
  v_ancienne text;
begin
  select agence into v_ancienne from public.vigie_profils
   where identifiant = lower(btrim(p_identifiant)) and reseau = v_admin.reseau;
  if not found then
    raise exception 'Compte introuvable.' using errcode = 'P0002';
  end if;
  update public.vigie_profils set agence = v_agence where identifiant = lower(btrim(p_identifiant));
  perform public.vigie__journaliser(v_admin, 'compte_agence_changee', lower(btrim(p_identifiant)),
    jsonb_build_object('avant', v_ancienne, 'apres', v_agence));
end
$$;

revoke all on function public.vigie_sa_agences(), public.vigie_sa_creer_compte(text, text, text, text, text),
  public.vigie_sa_changer_agence(text, text) from public, anon;
grant execute on function public.vigie_sa_agences(), public.vigie_sa_creer_compte(text, text, text, text, text),
  public.vigie_sa_changer_agence(text, text) to authenticated;

-- ---------------------------------------------------------------------------
-- 4. Dossiers : lecture et traitement limités à l'agence
-- ---------------------------------------------------------------------------

drop policy if exists vigie_dossiers_agence on public.vigie_dossiers;
create policy vigie_dossiers_agence on public.vigie_dossiers
  as restrictive for all to authenticated
  using (public.vigie__meme_agence(agence));

-- Actif même dans les fonctions de l'application (validation, renvoi,
-- saisie, transmission) : un dossier d'une autre agence est refusé.
create or replace function public.vigie__garde_agence()
returns trigger
language plpgsql security definer set search_path = ''
as $$
begin
  if not public.vigie__meme_agence(old.agence) then
    raise exception 'Ce dossier relève d''une autre agence : seuls ses agents peuvent le traiter.' using errcode = '42501';
  end if;
  if (select auth.uid()) is not null and new.agence is distinct from old.agence then
    raise exception 'L''agence d''un dossier ne se modifie pas.' using errcode = '42501';
  end if;
  return new;
end
$$;
drop trigger if exists vigie_garde_agence on public.vigie_dossiers;
create trigger vigie_garde_agence before update on public.vigie_dossiers
  for each row execute function public.vigie__garde_agence();
