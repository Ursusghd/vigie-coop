-- VIGIE-Coop · base centrale : recherche rapide et tolérante dans les listes
-- officielles de PPE (plus de 5 000 personnes).
--
-- La première version comparait chaque mot tapé à chaque mot de chaque nom
-- avec une fonction SQL coûteuse : au-delà du délai du serveur, la recherche
-- était coupée (« statement timeout »). Ici :
--   - la forme phonétique des mots de chaque nom est calculée une fois et
--     gardée (colonne mots_phon, tenue à jour par un déclencheur) ;
--   - la comparaison utilise levenshtein_less_equal, en C, qui s'arrête dès
--     que la tolérance est dépassée ;
--   - les mots de longueur trop différente sont écartés avant tout calcul.
-- Mêmes règles qu'avant : aucune faute jusqu'à 3 lettres, 1 jusqu'à 5, 2
-- jusqu'à 8, 3 au-delà ; un début de mot (3 lettres au moins) suffit ;
-- correspondances complètes d'abord, puis celles où un mot manque.
--
-- À jouer APRÈS ppe-listes.sql. Rejouable.

alter table public.vigie_ppe_officiels add column if not exists mots_phon text[];

create or replace function public.vigie__mots_phon(p text[])
returns text[]
language sql immutable set search_path = ''
as $$
  select coalesce(array_agg(distinct public.vigie__mot_phonetique(w)), '{}') from unnest(coalesce(p, '{}')) w
$$;

update public.vigie_ppe_officiels
   set mots_phon = public.vigie__mots_phon(mots_tous)
 where mots_phon is null or mots_phon is distinct from public.vigie__mots_phon(mots_tous);

create or replace function public.vigie__sur_officiel_phon()
returns trigger
language plpgsql set search_path = ''
as $$
begin
  new.mots_phon := public.vigie__mots_phon(new.mots_tous);
  return new;
end
$$;
drop trigger if exists vigie_officiel_phon on public.vigie_ppe_officiels;
create trigger vigie_officiel_phon before insert or update of mots_tous on public.vigie_ppe_officiels
  for each row execute function public.vigie__sur_officiel_phon();

create or replace function public.vigie_ppe_officiels(p_pays text default null, p_recherche text default null)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_mots text[] := public.vigie__mots_nom(p_recherche);
  n integer := cardinality(public.vigie__mots_nom(p_recherche));
begin
  perform public.vigie__exiger_role('conformite');
  if n = 0 then
    return coalesce((
      select jsonb_agg(x.j order by x.retire, x.nom)
        from (select (o.retire_le is not null) retire, o.nom,
                     jsonb_build_object('nom', o.nom, 'fonction', o.fonction, 'pays', o.pays, 'source', s.nom,
                       'url', coalesce(o.url, s.url), 'methode', s.methode, 'naissance', o.naissance, 'alias', o.alias,
                       'premiereVue', o.premiere_vue, 'derniereVue', o.derniere_vue, 'retireLe', o.retire_le,
                       'proximite', 'exact') j
                from public.vigie_ppe_officiels o join public.vigie_ppe_sources s on s.id = o.source_id
               where p_pays is null or o.pays = p_pays
               order by (o.retire_le is not null), o.nom limit 200) x), '[]'::jsonb);
  end if;
  return coalesce((
    with q as (
      select t.mot, public.vigie__mot_phonetique(t.mot) ph,
             case when length(t.mot) <= 3 then 0 when length(t.mot) <= 5 then 1
                  when length(t.mot) <= 8 then 2 else 3 end tol
        from unnest(v_mots) t(mot)
    ),
    paires as (
      -- Pour chaque nom et chaque mot tapé : le plus petit écart trouvé.
      select o.id, q.mot, q.tol,
             min(case when w = q.ph then 0
                      when length(q.ph) >= 3 and left(w, length(q.ph)) = q.ph then 0
                      else extensions.levenshtein_less_equal(q.ph, w, q.tol) end) ecart
        from public.vigie_ppe_officiels o
        cross join q
        cross join lateral unnest(o.mots_phon) w
       where (p_pays is null or o.pays = p_pays)
         and (length(w) between length(q.ph) - q.tol and length(q.ph) + q.tol
              or (length(q.ph) >= 3 and length(w) > length(q.ph)))
       group by o.id, q.mot, q.tol
    ),
    notes as (
      select id, count(*) filter (where ecart <= tol)::int trouves,
             coalesce(sum(ecart) filter (where ecart <= tol), 0)::int ecart
        from paires group by id
    ),
    retenus as (
      select o.*, nt.trouves, nt.ecart
        from notes nt join public.vigie_ppe_officiels o on o.id = nt.id
       where nt.trouves >= greatest(1, n - 1)
       order by nt.trouves desc, nt.ecart, (o.retire_le is not null), o.nom
       limit 200
    ),
    -- Recherche par fonction (« ministre », « directeur général ») : inchangée.
    par_fonction as (
      select o.*, 0 trouves, 0 ecart from public.vigie_ppe_officiels o
       where (p_pays is null or o.pays = p_pays)
         and public.vigie__mots(o.fonction) operator(pg_catalog.@>) public.vigie__mots(p_recherche)
         and o.id not in (select id from retenus)
       limit 200
    )
    select jsonb_agg(jsonb_build_object('nom', r.nom, 'fonction', r.fonction, 'pays', r.pays, 'source', s.nom,
             'url', coalesce(r.url, s.url), 'methode', s.methode, 'naissance', r.naissance, 'alias', r.alias,
             'premiereVue', r.premiere_vue, 'derniereVue', r.derniere_vue, 'retireLe', r.retire_le,
             'proximite', case when r.trouves = n and r.ecart = 0 then 'exact'
                               when r.trouves = n then 'approchant'
                               when r.trouves = 0 then 'exact' else 'partiel' end)
             order by r.trouves desc, r.ecart, (r.retire_le is not null), r.nom)
      from (select * from retenus union all select * from par_fonction) r
      join public.vigie_ppe_sources s on s.id = r.source_id), '[]'::jsonb);
end
$$;
revoke all on function public.vigie_ppe_officiels(text, text) from public, anon;
grant execute on function public.vigie_ppe_officiels(text, text) to authenticated;
revoke all on function public.vigie__mots_phon(text[]) from public, anon, authenticated;
