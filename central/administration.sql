-- VIGIE-Coop : administration de la base centrale depuis l'application.
--
-- À exécuter après schema.sql et liaison.sql. Rejouable.
--
--   1. Une seule session par compte et par type d'appareil (un poste, un
--      téléphone) : la dernière connexion ferme la précédente.
--   2. Gestion des comptes par le superadmin : créer, suspendre, réactiver,
--      supprimer, réinitialiser le mot de passe ou la double authentification.
--   3. Rapport d'activité de toutes les agences, pour le superadmin.
--   4. Famille de chaque alerte (compte mule, réseau, mandataires…).
--
-- Le superadmin administre les comptes et lit l'activité ; il ne voit
-- toujours ni le nom d'un client, ni le contenu d'une alerte, ni un dossier.

-- ---------------------------------------------------------------------------
-- 1. Une session par compte et par type d'appareil
-- ---------------------------------------------------------------------------

create table if not exists public.vigie_sessions (
  profil_id   uuid not null references public.vigie_profils (id) on delete cascade,
  appareil    text not null check (appareil in ('poste', 'telephone')),
  session_id  uuid not null,
  ouverte_le  timestamptz not null default now(),
  primary key (profil_id, appareil)
);
alter table public.vigie_sessions enable row level security;
revoke all on public.vigie_sessions from anon, authenticated;

-- Session Supabase de la requête en cours (identifiant inscrit dans le jeton
-- signé par le serveur, donc non falsifiable par l'application).
create or replace function public.vigie__session_jeton()
returns uuid
language sql stable set search_path = ''
as $$
  select nullif((select auth.jwt()) ->> 'session_id', '')::uuid
$$;

-- Double authentification ET session encore reconnue. Une session remplacée
-- par une connexion plus récente sur un appareil du même type reçoit une
-- erreur explicite, plutôt que des listes vides qui feraient croire qu'il n'y
-- a plus rien à traiter.
create or replace function public.vigie_aal2()
returns boolean
language plpgsql stable security definer set search_path = ''
as $$
begin
  if coalesce((select auth.jwt()) ->> 'aal', '') <> 'aal2' then
    return false;
  end if;
  if not exists (
    select 1 from public.vigie_sessions s
     where s.profil_id = (select auth.uid()) and s.session_id = public.vigie__session_jeton()) then
    raise exception 'SESSION_REMPLACEE : ce compte s''est connecté sur un autre appareil du même type. Reconnectez-vous si c''est bien vous ; sinon, prévenez le superadmin.'
      using errcode = '42501';
  end if;
  return true;
end
$$;

-- Vérification légère faite par le poste toutes les 5 secondes : la session
-- est-elle toujours la session en cours de ce compte ? Lève SESSION_REMPLACEE
-- sinon (vigie_aal2), ce qui fait afficher le décompte de déconnexion.
create or replace function public.vigie_session_valide()
returns boolean
language plpgsql stable security definer set search_path = ''
as $$
begin
  return public.vigie_aal2();
end
$$;
revoke all on function public.vigie_session_valide() from public, anon;
grant execute on function public.vigie_session_valide() to authenticated;

-- Appelée par l'application juste après la validation du code à 6 chiffres.
-- Ferme l'éventuelle session du même compte sur un appareil du même type.
create or replace function public.vigie_ouvrir_session(p_appareil text)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils;
  v_session uuid := public.vigie__session_jeton();
  v_ancienne public.vigie_sessions;
begin
  if p_appareil is null or p_appareil not in ('poste', 'telephone') then
    raise exception 'Appareil inconnu.' using errcode = '22023';
  end if;
  select * into v_profil from public.vigie_profils where id = (select auth.uid()) and actif;
  if not found then
    raise exception 'Compte inconnu, suspendu ou supprimé.' using errcode = '42501';
  end if;
  if coalesce((select auth.jwt()) ->> 'aal', '') <> 'aal2' or v_session is null then
    raise exception 'Double authentification requise.' using errcode = '42501';
  end if;
  select * into v_ancienne from public.vigie_sessions
   where profil_id = v_profil.id and appareil = p_appareil for update;
  insert into public.vigie_sessions as s (profil_id, appareil, session_id)
  values (v_profil.id, p_appareil, v_session)
  on conflict (profil_id, appareil) do update set session_id = excluded.session_id, ouverte_le = now();
  if v_ancienne.session_id is not null and v_ancienne.session_id <> v_session then
    -- Le jeton de renouvellement de l'ancienne session ne servira plus.
    delete from auth.sessions where id = v_ancienne.session_id;
    perform public.vigie__journaliser(v_profil, 'session_remplacee', p_appareil,
      jsonb_build_object('ouverte_le', v_ancienne.ouverte_le));
    return jsonb_build_object('remplacee', true, 'depuis', v_ancienne.ouverte_le);
  end if;
  return jsonb_build_object('remplacee', false);
end
$$;

-- Déconnexion volontaire : libère la place (rien n'est fermé si la session
-- a déjà été remplacée).
create or replace function public.vigie_fermer_session(p_appareil text)
returns void
language sql security definer set search_path = ''
as $$
  delete from public.vigie_sessions
   where profil_id = (select auth.uid()) and appareil = p_appareil
     and session_id = public.vigie__session_jeton()
$$;

-- ---------------------------------------------------------------------------
-- 2. Gestion des comptes par le superadmin
-- ---------------------------------------------------------------------------

alter table public.vigie_profils add column if not exists statut text not null default 'actif';
alter table public.vigie_profils drop constraint if exists vigie_profils_statut;
alter table public.vigie_profils add constraint vigie_profils_statut check (statut in ('actif', 'suspendu', 'supprime'));
alter table public.vigie_profils add column if not exists statut_motif text;
alter table public.vigie_profils add column if not exists statut_le timestamptz;
alter table public.vigie_profils add column if not exists statut_par text;
-- Date de fin prévue d'une suspension : rappel affiché au superadmin. La
-- levée reste un acte volontaire (réactiver), inscrit au journal.
alter table public.vigie_profils add column if not exists suspendu_jusqu date;
update public.vigie_profils set statut = 'suspendu' where not actif and statut = 'actif';

-- Ferme toutes les sessions d'un compte (suspension, suppression…).
create or replace function public.vigie__fermer_sessions(p_id uuid)
returns void
language sql security definer set search_path = ''
as $$
  delete from public.vigie_sessions where profil_id = p_id;
  delete from auth.sessions where user_id = p_id;
$$;

-- Compte visé par le superadmin : jamais le sien (il ne peut pas se
-- suspendre ni se supprimer et se retrouver sans administrateur).
create or replace function public.vigie__compte_vise(p_admin public.vigie_profils, p_identifiant text)
returns public.vigie_profils
language plpgsql stable security definer set search_path = ''
as $$
declare
  v public.vigie_profils;
begin
  select * into v from public.vigie_profils where identifiant = lower(btrim(p_identifiant));
  if not found then
    raise exception 'Compte inconnu : %', p_identifiant using errcode = 'P0002';
  end if;
  if v.id = p_admin.id then
    raise exception 'Vous ne pouvez pas modifier votre propre compte.' using errcode = '42501';
  end if;
  return v;
end
$$;

create or replace function public.vigie__motif_obligatoire(p_motif text)
returns text
language plpgsql immutable set search_path = ''
as $$
begin
  if length(btrim(coalesce(p_motif, ''))) < 5 then
    raise exception 'Motif obligatoire (5 caractères au moins).' using errcode = '22023';
  end if;
  return left(btrim(p_motif), 500);
end
$$;

create or replace function public.vigie_sa_comptes()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
begin
  return coalesce((select jsonb_agg(jsonb_build_object(
      'identifiant', p.identifiant, 'nom', p.nom, 'role', p.role, 'agence', p.agence,
      'coopec', p.coopec, 'statut', p.statut, 'motif', p.statut_motif, 'statutLe', p.statut_le,
      'statutPar', p.statut_par, 'suspenduJusqu', p.suspendu_jusqu, 'creeLe', p.cree_le,
      'soi', p.id = v_admin.id,
      'secondFacteur', exists (select 1 from auth.mfa_factors f where f.user_id = p.id and f.status = 'verified'),
      'sessions', coalesce((select jsonb_agg(jsonb_build_object('appareil', s.appareil, 'depuis', s.ouverte_le))
                             from public.vigie_sessions s where s.profil_id = p.id), '[]'::jsonb),
      'derniereConnexion', (select max(u.last_sign_in_at) from auth.users u where u.id = p.id))
    order by p.statut = 'supprime', p.role, p.nom)
    from public.vigie_profils p), '[]'::jsonb);
end
$$;

create or replace function public.vigie_sa_creer_compte(
  p_identifiant text, p_nom text, p_role text, p_agence text, p_mot_de_passe text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v_identifiant text := lower(btrim(coalesce(p_identifiant, '')));
  v_id uuid;
begin
  if v_identifiant !~ '^[a-z][a-z0-9._-]{2,39}$' then
    raise exception 'Identifiant : 3 à 40 caractères, lettres minuscules, chiffres, point, tiret.' using errcode = '22023';
  end if;
  if p_role not in ('front', 'conformite', 'superadmin') then
    raise exception 'Rôle inconnu.' using errcode = '22023';
  end if;
  if length(btrim(coalesce(p_nom, ''))) < 3 or length(btrim(coalesce(p_agence, ''))) < 3 then
    raise exception 'Nom et agence obligatoires.' using errcode = '22023';
  end if;
  if exists (select 1 from public.vigie_profils where identifiant = v_identifiant)
     or exists (select 1 from auth.users where email = v_identifiant || '@vigiecoop.test') then
    raise exception 'Cet identifiant existe déjà (un compte supprimé garde le sien).' using errcode = '23505';
  end if;
  if length(coalesce(p_mot_de_passe, '')) < 10 then
    raise exception 'Mot de passe trop court (10 caractères au moins).' using errcode = '22023';
  end if;
  v_id := public.vigie_admin_creer_compte(v_identifiant, btrim(p_nom), p_role, btrim(p_agence), p_mot_de_passe);
  update public.vigie_profils
     set reseau = v_admin.reseau, coopec = v_admin.coopec, statut = 'actif', statut_le = now(),
         statut_par = v_admin.nom, statut_motif = 'Création'
   where id = v_id;
  perform public.vigie__journaliser(v_admin, 'compte_cree', v_identifiant,
    jsonb_build_object('role', p_role, 'agence', btrim(p_agence)));
end
$$;

create or replace function public.vigie_sa_suspendre(p_identifiant text, p_motif text, p_jusqu date default null)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v public.vigie_profils := public.vigie__compte_vise(v_admin, p_identifiant);
  v_motif text := public.vigie__motif_obligatoire(p_motif);
begin
  if v.statut = 'supprime' then
    raise exception 'Compte supprimé.' using errcode = '22023';
  end if;
  update public.vigie_profils
     set actif = false, statut = 'suspendu', statut_motif = v_motif, statut_le = now(),
         statut_par = v_admin.nom, suspendu_jusqu = p_jusqu
   where id = v.id;
  perform public.vigie__fermer_sessions(v.id);
  perform public.vigie__journaliser(v_admin, 'compte_suspendu', v.identifiant,
    jsonb_build_object('motif', v_motif, 'jusqu', p_jusqu));
end
$$;

create or replace function public.vigie_sa_reactiver(p_identifiant text, p_motif text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v public.vigie_profils := public.vigie__compte_vise(v_admin, p_identifiant);
  v_motif text := public.vigie__motif_obligatoire(p_motif);
begin
  if v.statut <> 'suspendu' then
    raise exception 'Seul un compte suspendu peut être réactivé.' using errcode = '22023';
  end if;
  update public.vigie_profils
     set actif = true, statut = 'actif', statut_motif = v_motif, statut_le = now(),
         statut_par = v_admin.nom, suspendu_jusqu = null
   where id = v.id;
  perform public.vigie__journaliser(v_admin, 'compte_reactive', v.identifiant, jsonb_build_object('motif', v_motif));
end
$$;

-- Suppression : le compte ne peut plus jamais se connecter (mot de passe
-- détruit, connexion bannie), mais son profil reste, car le journal et les
-- dispositions prises le nomment (obligation de conservation, art. 35).
create or replace function public.vigie_sa_supprimer(p_identifiant text, p_motif text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v public.vigie_profils := public.vigie__compte_vise(v_admin, p_identifiant);
  v_motif text := public.vigie__motif_obligatoire(p_motif);
begin
  if v.statut = 'supprime' then
    raise exception 'Compte déjà supprimé.' using errcode = '22023';
  end if;
  update public.vigie_profils
     set actif = false, statut = 'supprime', statut_motif = v_motif, statut_le = now(),
         statut_par = v_admin.nom, suspendu_jusqu = null
   where id = v.id;
  update auth.users
     set encrypted_password = extensions.crypt(gen_random_uuid()::text, extensions.gen_salt('bf')),
         banned_until = 'infinity', updated_at = now()
   where id = v.id;
  delete from auth.mfa_factors where user_id = v.id;
  perform public.vigie__fermer_sessions(v.id);
  perform public.vigie__journaliser(v_admin, 'compte_supprime', v.identifiant, jsonb_build_object('motif', v_motif));
end
$$;

-- Mot de passe oublié : le superadmin en fixe un provisoire et le remet à la
-- personne en main propre. Les sessions ouvertes sont fermées.
create or replace function public.vigie_sa_nouveau_mot_de_passe(p_identifiant text, p_mot_de_passe text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v public.vigie_profils := public.vigie__compte_vise(v_admin, p_identifiant);
begin
  if v.statut = 'supprime' then
    raise exception 'Compte supprimé.' using errcode = '22023';
  end if;
  if length(coalesce(p_mot_de_passe, '')) < 10 then
    raise exception 'Mot de passe trop court (10 caractères au moins).' using errcode = '22023';
  end if;
  update auth.users
     set encrypted_password = extensions.crypt(p_mot_de_passe, extensions.gen_salt('bf')), updated_at = now()
   where id = v.id;
  perform public.vigie__fermer_sessions(v.id);
  perform public.vigie__journaliser(v_admin, 'mot_de_passe_reinitialise', v.identifiant);
end
$$;

-- Téléphone perdu : la personne enregistrera un nouveau QR code.
create or replace function public.vigie_sa_reinitialiser_2fa(p_identifiant text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v public.vigie_profils := public.vigie__compte_vise(v_admin, p_identifiant);
begin
  delete from auth.mfa_factors where user_id = v.id;
  perform public.vigie__fermer_sessions(v.id);
  perform public.vigie__journaliser(v_admin, 'second_facteur_reinitialise', v.identifiant);
end
$$;

-- ---------------------------------------------------------------------------
-- 4. Familles d'alertes (avant le rapport, qui les compte)
-- ---------------------------------------------------------------------------

-- Une catégorie précise (texte du moteur ou de la base) se range dans une
-- famille, que l'agent peut filtrer. Liste identique dans les applications
-- (desktop/src/familles.ts, mobile/src/familles.ts).
create or replace function public.vigie_famille(p_categorie text)
returns text
language sql immutable set search_path = ''
as $$
  select case
    when c like '%mule%' then 'compte_mule'
    when c like '%mandataire%' then 'mandataires'
    when c like '%réseau%' or c like '%convergence%' or c like '%distribution%' or c like '%circuit%'
      then 'reseau'
    when c like '%seuil%' or c like '%espèces%' or c like '%fractionnement%' or c like '%déclar%'
      then 'seuil_legal'
    when c like '%juridiction%' or c like '%pays%' or c like '%gafi%' then 'pays_risque'
    when c like '%kyc%' or c like '%ppe%' or c like '%sanction%' or c like '%pièce%' or c like '%liste%'
      or c like '%identification%' then 'identification'
    else 'comportement'
  end
  from (select lower(coalesce(p_categorie, '')) c) s
$$;

alter table public.vigie_alertes add column if not exists famille text
  generated always as (public.vigie_famille(categorie)) stored;
create index if not exists vigie_alertes_famille on public.vigie_alertes (famille);

-- ---------------------------------------------------------------------------
-- 3. Rapport d'activité de toutes les agences
-- ---------------------------------------------------------------------------

-- Ce que chaque agence a fait sur la période, d'après le journal commun, et
-- l'état de la file d'alertes en chiffres seulement (ni client, ni motif).
create or replace function public.vigie_sa_rapport(p_du date, p_au date)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v_de timestamptz;
  v_a timestamptz;
begin
  if p_du is null or p_au is null or p_au < p_du or p_au - p_du > 366 then
    raise exception 'Période invalide (un an au plus).' using errcode = '22023';
  end if;
  v_de := p_du::timestamp at time zone 'Africa/Porto-Novo';
  v_a := (p_au + 1)::timestamp at time zone 'Africa/Porto-Novo';
  perform public.vigie__journaliser(v_admin, 'rapport_genere', 'activité des agences',
    jsonb_build_object('du', p_du, 'au', p_au));

  return jsonb_build_object(
    'du', p_du, 'au', p_au, 'genereLe', now(), 'generePar', v_admin.nom, 'coopec', v_admin.coopec,
    'agences', coalesce((select jsonb_agg(a order by a ->> 'agence') from (
        select jsonb_build_object(
          'agence', coalesce(nullif(j.agence, ''), 'Administration de la base'),
          'personnes', count(distinct j.auteur_id),
          'actes', count(*),
          'connexions', count(*) filter (where j.type = 'connexion'),
          'alertesConsultees', count(*) filter (where j.type = 'alerte_consultee'),
          'dispositions', count(*) filter (where j.type = 'disposition'),
          'dossiersCompletes', count(*) filter (where j.type = 'dossier_complete'),
          'dossiersTransmis', count(*) filter (where j.type = 'dossier_transmis'),
          'dossiersValides', count(*) filter (where j.type = 'dossier_valide'),
          'dossiersRenvoyes', count(*) filter (where j.type = 'dossier_renvoye'),
          'fichesClients', count(*) filter (where j.type = 'client_consulte'),
          'piecesRenouvelees', count(*) filter (where j.type = 'piece_renouvelee'),
          'verifications', count(*) filter (where j.type like 'verification%'),
          'imports', count(*) filter (where j.type like 'import%'),
          'exports', count(*) filter (where j.type like 'export%'),
          'analyses', count(*) filter (where j.type in ('analyse_operations', 'analyse_base_centrale'))) a
        from public.vigie_journal j
        where j.horodatage >= v_de and j.horodatage < v_a
        group by coalesce(nullif(j.agence, ''), 'Administration de la base')) t), '[]'::jsonb),
    'parPersonne', coalesce((select jsonb_agg(x order by x ->> 'agence', x ->> 'nom') from (
        select jsonb_build_object('nom', j.auteur_nom, 'role', j.role, 'agence', j.agence,
          'actes', count(*), 'premier', min(j.horodatage), 'dernier', max(j.horodatage)) x
        from public.vigie_journal j
        where j.horodatage >= v_de and j.horodatage < v_a and j.role <> 'administration'
        group by j.auteur_nom, j.role, j.agence) t), '[]'::jsonb),
    'dispositions', coalesce((select jsonb_agg(jsonb_build_object('libelle', d.libelle, 'nombre', d.n) order by d.n desc) from (
        select a.libelle, count(*) n from public.vigie_actions a
        where a.horodatage >= v_de and a.horodatage < v_a group by a.libelle) d), '[]'::jsonb),
    'alertes', jsonb_build_object(
      'recues', (select count(*) from public.vigie_alertes a where a.recue_le >= v_de and a.recue_le < v_a),
      'enCours', (select count(*) from public.vigie_alertes a where a.prise_en_charge_le is null),
      'nonLues', (select count(*) from public.vigie_alertes a where a.lue_le is null),
      'delaiMoyenLectureHeures', (select round((avg(extract(epoch from a.lue_le - a.recue_le)) / 3600)::numeric, 1)
                                    from public.vigie_alertes a
                                   where a.lue_le is not null and a.recue_le >= v_de and a.recue_le < v_a),
      'parFamille', coalesce((select jsonb_object_agg(f.famille, f.n) from (
          select a.famille, count(*) n from public.vigie_alertes a group by a.famille) f), '{}'::jsonb),
      'parGravite', coalesce((select jsonb_object_agg(g.gravite, g.n) from (
          select a.gravite, count(*) n from public.vigie_alertes a group by a.gravite) g), '{}'::jsonb)),
    'dossiers', coalesce((select jsonb_object_agg(s.statut, s.n) from (
        select d.statut, count(*) n from public.vigie_dossiers d group by d.statut) s), '{}'::jsonb),
    'comptes', coalesce((select jsonb_object_agg(c.k, c.n) from (
        select p.role || ':' || p.statut k, count(*) n from public.vigie_profils p group by p.role, p.statut) c), '{}'::jsonb),
    'evenementsSensibles', coalesce((select jsonb_agg(jsonb_build_object(
        'horodatage', j.horodatage, 'auteur', j.auteur_nom, 'agence', j.agence, 'type', j.type,
        'objet', j.objet, 'detail', j.detail) order by j.horodatage desc) from (
        select * from public.vigie_journal j
         where j.horodatage >= v_de and j.horodatage < v_a
           and j.type in ('compte_cree', 'compte_suspendu', 'compte_reactive', 'compte_supprime',
                          'compte_enregistre', 'mot_de_passe_reinitialise', 'second_facteur_reinitialise',
                          'session_remplacee', 'connexion_refusee', 'verrouillage')
         order by j.horodatage desc limit 200) j), '[]'::jsonb));
end
$$;

-- ---------------------------------------------------------------------------
-- 5. Qui peut appeler quoi
-- ---------------------------------------------------------------------------

revoke all on function
  public.vigie__session_jeton(), public.vigie_ouvrir_session(text), public.vigie_fermer_session(text),
  public.vigie__fermer_sessions(uuid), public.vigie__compte_vise(public.vigie_profils, text),
  public.vigie__motif_obligatoire(text), public.vigie_sa_comptes(),
  public.vigie_sa_creer_compte(text, text, text, text, text), public.vigie_sa_suspendre(text, text, date),
  public.vigie_sa_reactiver(text, text), public.vigie_sa_supprimer(text, text),
  public.vigie_sa_nouveau_mot_de_passe(text, text), public.vigie_sa_reinitialiser_2fa(text),
  public.vigie_sa_rapport(date, date), public.vigie_famille(text)
from public, anon, authenticated;
grant execute on function
  public.vigie_aal2(), public.vigie_ouvrir_session(text), public.vigie_fermer_session(text),
  public.vigie_sa_comptes(), public.vigie_sa_creer_compte(text, text, text, text, text),
  public.vigie_sa_suspendre(text, text, date), public.vigie_sa_reactiver(text, text),
  public.vigie_sa_supprimer(text, text), public.vigie_sa_nouveau_mot_de_passe(text, text),
  public.vigie_sa_reinitialiser_2fa(text), public.vigie_sa_rapport(date, date), public.vigie_famille(text)
to authenticated;

notify pgrst, 'reload schema';
