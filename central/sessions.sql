-- VIGIE-Coop · base centrale : un compte ne peut être ouvert que sur un seul
-- appareil de chaque type, y compris quand cet appareil est hors ligne.
--
-- Règle (équipe, 14 décembre 2026) : tant qu'un poste (ou un téléphone) n'a
-- pas fermé sa session (« Se déconnecter »), le même compte est REFUSÉ sur
-- tout autre poste (ou téléphone) : « compte déjà ouvert sur un autre
-- poste ». La place se libère :
--   - quand l'appareil se déconnecte (vigie_fermer_session) ;
--   - quand le superadmin la libère (poste en panne, perdu) ;
--   - après 12 h sans aucune nouvelle de l'appareil (dernière preuve de vie,
--     envoyée toutes les 5 secondes quand il est en ligne).
-- Le même appareil (même installation) peut toujours se reconnecter, par
-- exemple après un plantage. Un appareil hors ligne ne peut se connecter
-- sans réseau que s'il détient encore la place (vérifié par l'application).
--
-- À jouer APRÈS administration.sql (et après agences.sql). Rejouable.

alter table public.vigie_sessions add column if not exists appareil_id text;
alter table public.vigie_sessions add column if not exists vue_le timestamptz not null default now();

-- Délai au-delà duquel une session sans nouvelles ne bloque plus le compte.
create or replace function public.vigie__delai_session()
returns interval
language sql immutable set search_path = ''
as $$
  select interval '12 hours'
$$;

-- Ancienne signature (sans identifiant d'appareil) : retirée, l'application
-- de cette version envoie toujours l'identifiant de son installation.
drop function if exists public.vigie_ouvrir_session(text);

create or replace function public.vigie_ouvrir_session(p_appareil text, p_appareil_id text default null)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils;
  v_session uuid := public.vigie__session_jeton();
  v_ancienne public.vigie_sessions;
  v_appareil_id text := nullif(btrim(coalesce(p_appareil_id, '')), '');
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

  -- Compte déjà ouvert sur un AUTRE appareil, qui n'a ni fermé sa session
  -- ni été libéré, et qui a donné des nouvelles depuis moins de 12 h.
  if v_ancienne.session_id is not null
     and v_ancienne.session_id <> v_session
     and (v_appareil_id is null or v_ancienne.appareil_id is distinct from v_appareil_id)
     and v_ancienne.vue_le > now() - public.vigie__delai_session() then
    -- (Le refus annule tout ce que la fonction a fait ; l'application trace
    -- le refus dans son journal.)
    raise exception 'COMPTE_DEJA_OUVERT : ce compte est déjà ouvert sur un autre % (peut-être sans réseau). Déconnectez-le d''abord, ou demandez au superadmin de libérer le compte.',
      case when p_appareil = 'poste' then 'poste' else 'téléphone' end
      using errcode = '42501';
  end if;

  insert into public.vigie_sessions as s (profil_id, appareil, session_id, appareil_id, vue_le)
  values (v_profil.id, p_appareil, v_session, v_appareil_id, now())
  on conflict (profil_id, appareil) do update
    set session_id = excluded.session_id, ouverte_le = now(), appareil_id = excluded.appareil_id, vue_le = now();
  if v_ancienne.session_id is not null and v_ancienne.session_id <> v_session then
    -- Même appareil (reconnexion après plantage) ou place expirée : l'ancienne
    -- session ne servira plus.
    delete from auth.sessions where id = v_ancienne.session_id;
    perform public.vigie__journaliser(v_profil, 'session_remplacee', p_appareil,
      jsonb_build_object('ouverte_le', v_ancienne.ouverte_le, 'vue_le', v_ancienne.vue_le,
                         'meme_appareil', v_ancienne.appareil_id is not distinct from v_appareil_id));
    return jsonb_build_object('remplacee', v_ancienne.appareil_id is distinct from v_appareil_id, 'depuis', v_ancienne.ouverte_le);
  end if;
  return jsonb_build_object('remplacee', false);
end
$$;
revoke all on function public.vigie_ouvrir_session(text, text) from public, anon;
grant execute on function public.vigie_ouvrir_session(text, text) to authenticated;

-- Preuve de vie : appelée toutes les 5 secondes par le poste et le téléphone
-- en ligne. Tient la place de l'appareil, et lève SESSION_REMPLACEE si sa
-- session n'est plus la session en cours (vigie_aal2).
create or replace function public.vigie_session_valide()
returns boolean
language plpgsql volatile security definer set search_path = ''
as $$
declare
  v_valide boolean := public.vigie_aal2();
begin
  if v_valide then
    update public.vigie_sessions set vue_le = now()
     where profil_id = (select auth.uid()) and session_id = public.vigie__session_jeton()
       and vue_le < now() - interval '1 minute';
  end if;
  return v_valide;
end
$$;
revoke all on function public.vigie_session_valide() from public, anon;
grant execute on function public.vigie_session_valide() to authenticated;

-- Superadmin : libérer un compte resté ouvert (poste en panne, perdu,
-- téléphone volé). Ferme ses sessions ; la personne pourra se connecter
-- ailleurs, avec son mot de passe et son code.
create or replace function public.vigie_sa_liberer(p_identifiant text, p_motif text)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_admin public.vigie_profils := public.vigie__exiger_role('superadmin');
  v_cible public.vigie_profils;
begin
  if coalesce(btrim(p_motif), '') = '' then
    raise exception 'Indiquez le motif.' using errcode = '22023';
  end if;
  select * into v_cible from public.vigie_profils
   where identifiant = lower(btrim(p_identifiant)) and reseau = v_admin.reseau;
  if not found then
    raise exception 'Compte introuvable.' using errcode = 'P0002';
  end if;
  delete from auth.sessions where id in (select session_id from public.vigie_sessions where profil_id = v_cible.id);
  delete from public.vigie_sessions where profil_id = v_cible.id;
  perform public.vigie__journaliser(v_admin, 'compte_libere', v_cible.identifiant, jsonb_build_object('motif', btrim(p_motif)));
end
$$;
revoke all on function public.vigie_sa_liberer(text, text) from public, anon;
grant execute on function public.vigie_sa_liberer(text, text) to authenticated;
