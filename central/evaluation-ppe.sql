-- VIGIE-Coop : mesure de la comparaison des noms clients / listes de PPE
-- (précision, rappel, F1), sur des cas fictifs étiquetés à la main.
-- Lecture seule : ne modifie rien. À exécuter après ppe-listes.sql, dans
-- l'éditeur SQL de Supabase (deux résultats : le détail, puis le bilan).
--
-- Deux règles comparées :
--   - « exacte » : la première version (tous les mots du nom le plus court
--     présents dans l'autre, à l'identique) ;
--   - « actuelle » : à une faute de frappe près pour les mots de cinq
--     lettres ou plus, autres noms connus (alias), et date de naissance :
--     une année différente écarte l'homonyme.
--
-- « meme_personne » dit la vérité du cas : vrai, le client est bien la PPE
-- de la liste (le système doit alerter) ; faux, c'est une autre personne.
-- Les cas que la règle actuelle rate encore sont gardés exprès (initiales,
-- noms collés, homonymes sans date de naissance) : ils disent ses limites.

drop table if exists pg_temp.vigie_eval_ppe;
create temporary table vigie_eval_ppe as
with cas (numero, nom_client, naissance_client, nom_liste, alias_liste, naissance_liste, meme_personne, situation) as (values
  -- Même personne : le système doit alerter.
  ( 1, 'Jean-Marc DUPONT',              null::date,   'Dupont Jean Marc',                     '{}'::text[], null::text, true,  'ordre des mots, trait d''union'),
  ( 2, 'Jean Marc DUPON',               null,         'Jean-Marc DUPONT',                     '{}',         null,       true,  'faute de frappe dans le nom'),
  ( 3, 'HOUNKPATIN Benjamin',           null,         'Benjamin Ignace Bodounrin HOUNKPATIN', '{}',         null,       true,  'prénoms en partie seulement'),
  ( 4, 'AGOSSOU Senan Aziz',            null,         'Sènan Aziz AGOSSOU',                   '{}',         null,       true,  'accents'),
  ( 5, 'Hugues LOKOSOU',                null,         'Hugues Oscar LOKOSSOU',                '{}',         null,       true,  'faute de frappe et prénom manquant'),
  ( 6, 'ZOUMAROU Aurelie',              null,         'Aurelie Adam SOULE épouse ZOUMAROU',   '{}',         null,       true,  'nom d''épouse'),
  ( 7, 'Romauld WADAGNI',               '1976-06-20', 'Romuald Wadagni',                      '{Romauld WADAGNI}', '1976-06-20', true, 'prénom mal orthographié, connu comme autre nom'),
  ( 8, 'Eleonore LADEKAN',              null,         'Eléonore Yayi',                        '{Eleonore Yayi LADEKAN}', null, true, 'nom de jeune fille connu comme autre nom'),
  ( 9, 'KOUCHADE Adeyemi Clement',      null,         'Adéyèmi Clément KOUCHADE',             '{}',         null,       true,  'nom en tête, accents'),
  (10, 'Mahuna AKPLOGAN',               '1980-03-02', 'Mahuna AKPLOGAN',                      '{}',         '1980',     true,  'même année de naissance'),
  (11, 'DOSSOU-YOVO Serge',             null,         'Serge Oscar DOSSOU-YOVO',              '{}',         null,       true,  'nom composé'),
  (12, 'TIDJANI SERPOS Olushegun',      null,         'Olushégun Romaric Abdel Salim TIDJANI SERPOS', '{}', null,       true,  'nom double, prénoms en partie'),
  (13, 'Gilles AHOUANMENOU',            null,         'Gilles AHOUANMÈNOU',                   '{}',         null,       true,  'accent dans le nom'),
  (14, 'Fructueux GBAGIDI',             null,         'Fructueux Candide Ahodègnon GBAGUIDI', '{}',         null,       true,  'lettre oubliée'),
  (15, 'Jean-Baptiste KPOSSOU',         null,         'J.-B. KPOSSOU',                        '{}',         null,       true,  'initiales (limite connue)'),
  (16, 'Abdoulaye BIOTCHANE',           null,         'Abdoulaye BIO TCHANE',                 '{}',         null,       true,  'nom collé (limite connue)'),
  -- Autre personne : le système ne doit pas alerter.
  (17, 'Paul MARTIN',                   null,         'Jean-Marc DUPONT',                     '{}',         null,       false, 'rien en commun'),
  (18, 'Jean DUPONT',                   '1990-01-01', 'Jean DUPONT',                          '{}',         '1955',     false, 'homonyme né une autre année'),
  (19, 'Jean DUPUIS',                   null,         'Jean DUPONT',                          '{}',         null,       false, 'noms voisins'),
  (20, 'Marie AGOSSOU',                 null,         'Sènan Aziz AGOSSOU',                   '{}',         null,       false, 'même nom de famille seulement'),
  (21, 'Paul HOUNKPE',                  null,         'Paul HOUNKPATIN',                      '{}',         null,       false, 'noms qui commencent pareil'),
  (22, 'Alain DOSSOU',                  null,         'Alain DOSSA',                          '{}',         null,       false, 'deux lettres de différence'),
  (23, 'Eric SOSSA',                    null,         'Eric SOSSOU',                          '{}',         null,       false, 'deux lettres de différence'),
  (24, 'Benoit DATO',                   '1990-01-01', 'Benoît K. M. DATO',                    '{}',         '1971',     false, 'homonyme né une autre année'),
  (25, 'Moussa ISSA',                   null,         'Abou ISSA',                            '{}',         null,       false, 'même nom de famille seulement'),
  (26, 'Marc LOKO',                     null,         'Lambert LOKO TONOUDJI',                '{}',         null,       false, 'même nom de famille seulement'),
  (27, 'Awa BACO',                      null,         'Awaou BACO',                           '{}',         null,       false, 'prénoms proches mais courts'),
  (28, 'Koffi MENSAH',                  '1985-05-05', 'Koffi MENSAH',                         '{}',         null,       false, 'homonyme, date inconnue sur la liste (limite connue)'),
  (29, 'Jean DUPONTE',                  '1962-01-01', 'Jean DUPONT',                          '{}',         '1990-02-02', false, 'nom voisin, né une autre année'),
  (30, 'Yvon DETCHENOU',                '1980-01-01', 'Yvon DETCHENOU',                       '{}',         '1980-01-01', true, 'identique')
)
select c.*,
       cardinality(m.a) >= 2 and cardinality(m.b) >= 2
         and (m.a operator(pg_catalog.<@) m.b or m.b operator(pg_catalog.<@) m.a) as exacte,
       (public.vigie__noms_concordent(m.b, m.a)
        or exists (select 1 from unnest(c.alias_liste) al where public.vigie__noms_concordent(public.vigie__mots_nom(al), m.a)))
         and public.vigie__naissances_compatibles(c.naissance_client, c.naissance_liste) as actuelle
  from cas c, lateral (select public.vigie__mots_nom(c.nom_client) a, public.vigie__mots_nom(c.nom_liste) b) m;

-- Détail : où chaque règle se trompe.
select numero, nom_client, nom_liste, situation, meme_personne,
       case when exacte = meme_personne then 'juste' when exacte then 'fausse alerte' else 'PPE manquée' end exacte,
       case when actuelle = meme_personne then 'juste' when actuelle then 'fausse alerte' else 'PPE manquée' end actuelle
  from vigie_eval_ppe order by numero;

-- Bilan : précision (alertes justes / alertes), rappel (PPE trouvées / PPE),
-- F1 (moyenne harmonique des deux).
select regle, vrais_positifs, fausses_alertes, ppe_manquees, vrais_negatifs,
       round(vrais_positifs::numeric / nullif(vrais_positifs + fausses_alertes, 0), 2) as "précision",
       round(vrais_positifs::numeric / nullif(vrais_positifs + ppe_manquees, 0), 2) as rappel,
       round(2 * vrais_positifs::numeric / nullif(2 * vrais_positifs + fausses_alertes + ppe_manquees, 0), 2) as f1
  from (select r.regle,
               count(*) filter (where r.alerte and e.meme_personne) vrais_positifs,
               count(*) filter (where r.alerte and not e.meme_personne) fausses_alertes,
               count(*) filter (where not r.alerte and e.meme_personne) ppe_manquees,
               count(*) filter (where not r.alerte and not e.meme_personne) vrais_negatifs
          from vigie_eval_ppe e
          cross join lateral (values ('1. exacte', e.exacte), ('2. actuelle', e.actuelle)) r(regle, alerte)
         group by r.regle) t
 order by regle;
