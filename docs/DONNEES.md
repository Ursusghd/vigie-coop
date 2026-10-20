# Données de VIGIE-Coop : origine, contenu et part fabriquée

Ce document répond à l'exigence CIF « S08 Données » : jeu de démonstration
synthétique documenté (origine, part fabriquée), aucune donnée personnelle
réelle. Il recense toutes les sources de données présentes dans le dépôt, dit
d'où elles viennent, ce qu'elles contiennent, quel module les lit, et comment
elles reviennent en base.

Chaque affirmation renvoie au fichier et à la ligne qui la justifient
(`chemin:ligne`). Ce qui n'a pas pu être confirmé par la lecture du code est
marqué **À vérifier**. Les chiffres ont été obtenus par lecture et comptage
(`grep`), sans exécuter l'application ni ses tests.

---

## 1. En résumé

- **Une seule source réelle** : la liste récapitulative des sanctions du
  Conseil de sécurité de l'ONU, publique, embarquée telle quelle (736
  personnes, 275 entités). Les listes GAFI sont aussi des données publiques,
  recopiées à la main dans le code.
- **Tout le reste est fabriqué** : clients, comptes, numéros NPI, pièces,
  téléphones, mandats, transactions, alertes, entrées de liste « PPE » et
  « sanction » de démonstration. Une partie est écrite à la main (seeds SQL,
  fichiers TypeScript). Le reste est produit par du code (`profilage/demo.rs`),
  de façon **déterministe** : aucun tirage aléatoire.
- **Aucun fichier de données client réel** (`.csv`, `.xlsx`, `.sqlite`, `.db`)
  n'est versionné : `git ls-files` n'en renvoie aucun.

---

## 2. Tableau récapitulatif

| # | Source | Origine | Volume | Consommateur | Réamorçage |
|---|---|---|---|---|---|
| 1 | `desktop/src-tauri/assets/liste-onu-consolidee.xml` | **Réelle, publique** (ONU) | 736 `INDIVIDUAL`, 275 `ENTITY`, 2 767 `ALIAS_NAME` ; ~2,1 Mo | `watchlist_onu.rs` → `identity.rs` | Chargée si aucune entrée ONU en base |
| 2 | `migrations/002_demo_seed.sql` | Fabriquée à la main | 8 parties, 8 comptes, 7 mandats, 6 rôles sociaux, 7 transactions | `network.rs` | Si table `parties` vide |
| 3 | `migrations/005_identity_matching_seed.sql` | Fabriquée à la main | 1 Coopec, 11 identités clients, 2 entrées de liste **fictives** | `identity.rs` (et tests `ppe.rs`) | Si table `client_identities` vide |
| 4 | `migrations/007_ppe_seed.sql` | Référentiel tiré des textes de loi + 6 clients fabriqués | 11 fonctions PPE, 6 identités clients | `ppe.rs` | **À chaque démarrage** (`INSERT OR IGNORE`) |
| 5 | `src/profilage/demo.rs` | Générée par code, déterministe | 5 catégories, 6 dossiers (5 personnes), 89 transactions | `profilage.rs` | Si table `profil_clients` vide |
| 6 | Listes GAFI dans `src/profilage.rs` | **Réelle, publique**, recopiée à la main | 22 pays (liste grise), 3 pays (liste noire), datées du 19 juin 2026 | `profilage.rs` | Constantes compilées |
| 7 | `desktop/src/data/mock.ts` | Fabriquée à la main | 5 alertes, 5 dossiers d'adhésion, 2 correspondances, 2 rapprochements | 14 vues du frontend desktop | Statique (code) |
| 8 | `desktop/src/data/clients.ts` | Fabriquée à la main | 6 fiches clients, réseaux, transactions | 8 vues/composants desktop | Statique (code) |
| 9 | `mobile/src/data.ts` | Fabriquée à la main | 4 alertes, 8 actions | `main.ts`, `network-api.ts`, `fiche-analyse.ts`, `declaration.ts` (mobile) | Statique (code) |
| 10 | Fixtures des tests Rust | Fabriquées (sauf extrait ONU réel) | Voir §8 | Tests `#[cfg(test)]` | Base en mémoire |
| 11 | `demo-exports/*.pdf` | Produits par l'app à partir des fixtures | 2 PDF (7 et 2 pages) | Démonstration | Régénérés par deux tests |
| 12 | `DECLARATION_D_OPERATION_SUSPECTE.docx`, `assets/logo-centif.jpg`, `assets/entete-republique-benin.png` | Réels, institutionnels (CENTIF) | 1 gabarit, 2 images | `declaration_soupcon.rs` | Compilés dans le binaire |

---

## 3. Liste récapitulative des sanctions de l'ONU (donnée réelle)

**Fichier** : `desktop/src-tauri/assets/liste-onu-consolidee.xml` (2 176 957 octets).

**Origine** : publication officielle du Conseil de sécurité des Nations unies,
`https://scsanctions.un.org/resources/xml/en/consolidated.xml`
(`desktop/src-tauri/src/watchlist_onu.rs:5` et `:25`). C'est une donnée
publique : elle contient des noms de personnes réelles, mais il s'agit de
personnes inscrites sur une liste officielle de sanctions publiée pour être
criblée.

**Date** : l'en-tête du XML porte `dateGenerated="2026-09-18T23:00:04.802Z"`
(`liste-onu-consolidee.xml:2`). Le test `watchlist_onu.rs` attend une version
nommée `ONU-2026-09-18` (`watchlist_onu.rs:393`, extrait de test).

**Volume** (comptage `grep`) :

| Élément | Nombre |
|---|---|
| `<INDIVIDUAL>` | 736 |
| `<ENTITY>` | 275 |
| `<ALIAS_NAME>` | 2 767 |

Répartition par régime (`UN_LIST_TYPE`) : Al-Qaida 336, RPDC 155, Taliban 140,
Iran 121, Irak 75, RDC 61, Libye 31, Somalie 24, RCA 15, Soudan 13, Yémen 11,
Haïti 11, Guinée-Bissau 10, Soudan du Sud 8 (total 1 011 = 736 + 275).

Le README annonce « 3 820 noms et alias indexés » (`README.md:999`). Ce
chiffre dépend de l'indexation faite à l'exécution
(`identity.rs:1386-1388`) : **À vérifier** en lançant l'application.

**Chargement** :

1. Le fichier est compilé dans le binaire :
   `const LISTE_ONU_EMBARQUEE: &str = include_str!("../assets/liste-onu-consolidee.xml")`
   (`identity.rs:1176`).
2. À l'ouverture de la base identité, `amorcer_liste_onu` est appelée
   (`identity.rs:776`). Elle ne fait rien si des entrées de source ONU
   existent déjà (`identity.rs:1182-1192`). Sinon, elle analyse le XML
   (`watchlist_onu::analyser`, `watchlist_onu.rs:230`) et l'insère
   (`identity.rs:1193-1194`). Un échec n'empêche pas le démarrage
   (`identity.rs:776-778`).
3. L'agent peut recharger le fichier du jour depuis l'écran de filtrage
   (`identity.rs:824-828`). Les entrées absentes du nouveau fichier sont
   désactivées (`actif = 0`), pas effacées (`identity.rs:1288-1289`).
4. La source et son URL sont enregistrées dans `watchlist_sources`
   (`identity.rs:1363-1377`).

**Vérification Bénin** : aucun champ `NATIONALITY` ne vaut « Benin ». Le seul
mot « Benin » du fichier se trouve dans le commentaire d'une entité nord-coréenne
(`liste-onu-consolidee.xml:50083`). Aucun nom de démonstration (KOFFI, ADJOVI,
MEDJI, KOUASSI, TOSSOU, DOSSOU) n'apparaît dans le fichier.

**Risques** :

- L'instantané se périme. Aucun téléchargement automatique n'est prévu
  (`identity.rs:1170-1175`, `README.md:1004-1006`).
- Ces noms sont réels : ils ne doivent pas être recopiés dans des jeux de
  démonstration présentés comme fictifs.

---

## 4. Seeds SQL (données fabriquées à la main)

Les trois seeds sont compilés dans le binaire avec `include_str!`
(`network.rs:12`, `identity.rs:24`, `ppe.rs:30`).

### 4.1 `002_demo_seed.sql` : graphe réseau

| Table | Lignes | Référence |
|---|---|---|
| `parties` | 8 (6 personnes, 2 sociétés) | `002_demo_seed.sql:1-9` |
| `accounts` | 8 | `002_demo_seed.sql:11-19` |
| `mandates` | 7 | `002_demo_seed.sql:22-29` |
| `corporate_roles` | 6 | `002_demo_seed.sql:32-41` |
| `transactions` | 7 (14 au 17/09/2026, 125 000 à 620 000 FCFA) | `002_demo_seed.sql:44-53` |

**Ce que le seed illustre** : les motifs de réseau A1 à A5
(« A1, A2, A3, A4 et A5 sont tous représentés », `002_demo_seed.sql:21`).
Il contient aussi des bénéficiaires effectifs au-dessus du seuil de 25 %
(`:31`) et les flux E1 à E3 (`:43`).

**Mention « fictif »** : aucune dans le fichier. Les sociétés « KARITÉ DU BÉNIN
SARL » et « ATLANTIQUE DISTRIBUTION SA » ont des numéros RCCM au format réel
(`:8-9`). Leur caractère fictif n'est pas confirmé : **À vérifier** au registre
du commerce.

**Consommateur et réamorçage** : `network.rs:206-213`. Le seed est rejoué si
la table `parties` est vide (`seed_demo` vaut `true` à l'ouverture,
`network.rs:145`).

### 4.2 `005_identity_matching_seed.sql` : rapprochement d'identité et criblage

| Table | Lignes | Référence |
|---|---|---|
| `coopecs` | 1 (« Coopec Cotonou-Dantokpa ») | `005_identity_matching_seed.sql:1-2` |
| `client_identities` | 11 | `:10-42` |
| `watchlist_entries` | 2, toutes deux **fictives** | `:45-55` |

**Ce que le seed illustre** (commentaires `:4-9`, `:24-25`, `:30-31`, `:36-38`) :

- `ci_koffi` et `ci_adjovi` rejouent les cas écrits à la main dans `mock.ts` ;
- deux paires de doublons (`HOUNGBÉDJI`/`HUNGBEDJI`, `DOSSOU Paul`/`DOSSOU Paulin`) ;
- un même client avec deux dossiers (`ci_kouassi_1`/`_2`, même NPI), pour montrer le cumul par personne ;
- trois témoins négatifs (`SOGLO`, `AGOSSOU`, `TOSSOU`).

**Mention « fictif »** : l'entrée `wl-onu-2253-01` (« KOFI Jean ») porte la
source « Jeu de démonstration Vigie Coop (fictif) » et un motif « Cas fictif
de démonstration » (`:48-53`). L'entrée `wl-ppe-bj-01` porte la source « Jeu
de démonstration PPE (fictif) » (`:54`). Les bases créées avant cette
correction sont renommées au démarrage (`identity.rs:1143-1156`).

**Consommateur et réamorçage** : `identity.rs:1130-1142`. Le seed est rejoué
si `client_identities` est vide. Le test en mémoire de `ppe.rs` le charge
aussi (`ppe.rs:569`).

### 4.3 `007_ppe_seed.sql` : référentiel PPE et cas familiaux

| Table | Lignes | Origine | Référence |
|---|---|---|---|
| `fonction_ppe_reference` | 11 | Tirée des textes : Loi 2024-01 art. 2 pt 41 et Loi uniforme art. 2 pt 50, catégories i à ix. Reprise du prototype `IdentificationPPE_Sanction/src/referentiel_ppe.py` | `007_ppe_seed.sql:1-70` |
| `client_identities` | 6, fabriqués | Cas de démonstration | `:72-102` |

**Ce que le seed illustre** (`:72-79`) :

- un ministre PPE titulaire (HOUNSOU Théophile) ;
- la propagation familiale : père, fille portant un autre nom, demi-sœur ;
- une PPE par organisme qualifiant (TCHIBOZO Angèle, DG de ministère) ;
- un témoin négatif (ZOSSOU Michel, DG d'une entreprise privée).

**Mention « fictif »** : aucune pour ces 6 clients. Le README dit que « les
statuts PPE (`007_ppe_seed.sql`) » sont fictifs (`README.md:1008-1009`). En
réalité, ce fichier n'insère aucune ligne dans `ppe_statuts` : il insère un
référentiel de fonctions et des clients.

**Réamorçage** : `ppe.rs:782-786`. Le seed est rejoué **à chaque démarrage**,
sans condition. Il ne dépend pas d'une table vide (voir §10).

---

## 5. Profils de démonstration générés par code (`profilage/demo.rs`)

**Origine** : générés par du code Rust, **déterministe**. Toutes les dates,
heures et montants sont écrits en dur, et aucune dépendance `rand` n'est
utilisée dans `profilage.rs` ni dans `profilage/`. Le seul calcul porte sur la
baseline d'ADEYEMI : `montant = 75 000 + (i % 5) × 6 000` sur 30 dates fixes
(`demo.rs:201-207`). Toutes les dates sont calées sur une ouverture de compte
au 18/02/2025 : baseline de mai 2025 à juillet 2026 (mois 4 à 18), période de
test d'août à septembre 2026 (mois 19 et suivants) (`demo.rs:16-19`). Le mois
relatif est calculé par `mois_relatif` (`demo.rs:21-27`).

**Catégories** (5, `demo.rs:94-125`) : collecte quotidienne, artisanat,
salariat, commerce moyen, commerce élevé. Chacune a un montant médian de
référence, une fréquence et un seuil initial écrits à la main.

**Profils** (« au plus 5 profils (consigne explicite) », `demo.rs:5-14`) :

| Profil | Mécanisme illustré | Transactions | Référence |
|---|---|---|---|
| KOUASSI Bernard (`pc-kouassi`) | Baseline mûre et dépôt hors norme de 2,5 M (IQR). Fractionnement : 8,5 M sur ce dossier, plus 8,2 M le même jour sur son second dossier. Virement vers son propre compte. Virement de 750 000 vers l'Iran (liste noire GAFI) | 21 | `demo.rs:137-175` |
| KOUASSI Bernard (`pc-kouassi-2`) | Même NPI, second dossier : ce n'est pas un 6ᵉ profil (`:177-179`) | 3 | `demo.rs:180-190` |
| ADEYEMI Solange (`pc-adeyemi`) | Dépôt à 21 h 10, en dehors de ses horaires habituels. Virement de 120 000 vers le Vietnam (liste grise GAFI) | 34 | `demo.rs:192-220` |
| BOUKARI Amidou (`pc-boukari`) | Baseline trop mince : confiance « en_construction » | 8 | `demo.rs:222-238` |
| DIALLO Fatoumata (`pc-diallo`) | Aucun historique : catégorisée à l'inscription | 0 | `demo.rs:240-249` |
| TOSSOU Rémi (`pc-tossou`) | Activité qui monte durablement de ~250 000 à ~600 000 sans alerte : candidat à la réévaluation de seuil | 23 | `demo.rs:251-289` |

**Total** : 6 lignes `profil_clients` (5 personnes) et 89 lignes
`profil_transactions`. Les identifiants sont de la forme `pt_{client}_{index}`
(`demo.rs:83`).

**Réamorçage** : `profilage.rs:1766-1771`. `seed_demo` est appelé si
`profil_clients` est vide, **sans aucune option pour le désactiver**.

**Biais du jeu pour l'évaluation statistique** :

- **Taille** : 5 personnes et 89 transactions ne suffisent pas pour mesurer
  un taux de faux positifs ou une précision.
- **Construction** : chaque profil a été construit pour déclencher, ou pour ne
  pas déclencher, un mécanisme précis (`demo.rs:5-7` : « plutôt que pour être
  réaliste en volume »). Le moteur passe donc ce jeu par construction : cela
  ne prouve pas qu'il détecte bien en général.
- **Régularité** : les séries sont très régulières (montants presque
  constants, heures fixes). Cela favorise les méthodes par quantiles (IQR) et
  les horaires inhabituels plus que des données réelles ne le feraient.
- **Couverture** : 3 villes seulement (Cotonou, Porto-Novo, Parakou) et
  essentiellement le canal guichet.
- **Fenêtre unique** : tous les comptes sauf DIALLO s'ouvrent le même jour
  (18/02/2025).

---

## 6. Listes GAFI codées en dur (`profilage.rs`)

**Origine** : listes publiques du GAFI « juridictions sous surveillance
renforcée » (liste grise) et « appel à action » (liste noire), datées du
**19 juin 2026** (`profilage.rs:52`, `:122`, `:128`). Elles sont recopiées
« telles que fournies » (`profilage.rs:64-66`). Le code n'indique ni l'URL ni
la publication d'origine : **À vérifier** sur fatf-gafi.org.

| Liste | Nombre | Référence |
|---|---|---|
| Liste grise (`LISTE_GRISE_GAFI`) | 22 pays | `profilage.rs:67-90` |
| Liste noire (`LISTE_NOIRE_GAFI`) | 3 pays (RPDC, Iran, Myanmar) | `profilage.rs:92-96` |

**Nature** : il s'agit de pays, pas de personnes. La comparaison ignore la
casse et les accents (`profilage.rs:98-113`). Une correspondance déclenche une
vigilance renforcée, jamais un blocage automatique (`profilage.rs:54-62`).
Elle s'applique aux virements dont `pays_contrepartie` est renseigné
(`migrations/013_profilage_juridictions_risque.sql:10`).

**Risque** : pas de mise à jour automatique (`README.md:1014-1015`). Toute
révision du GAFI demande de modifier le code et de recompiler.

---

## 7. Données factices du frontend

### 7.1 `desktop/src/data/mock.ts`

L'en-tête dit : « Données factices pour la mise en place visuelle des
interfaces » (`mock.ts:1-2`).

| Export | Contenu | Référence |
|---|---|---|
| `alertes` | 5 alertes : `al-011` (MEDJI Constant, compte mule), `al-010` (AGBODJAN Firmin), `al-001` (KOFFI Jean), `al-002` (ADJOVI Marie Chantal), `al-003` (SOGLO Bernard) | `mock.ts:24-120` |
| `dossiers` | 5 dossiers d'adhésion `mb-001` à `mb-005` (ADJOVI, SOGLO, HOUNKPATIN, AGOSSOU, TOSSOU) | `mock.ts:225-380` |
| `correspondancesSanctions` | 2 (`cs-001` KOFFI/KOFI, `cs-002` ADJOVI) | `mock.ts:382-434` |
| `rapprochements` | 2 (`rp-001`, `rp-002`) | `mock.ts:436-464` |

**Écrans qui l'importent** (`grep` des imports) :

- `desktop/src/main.ts:43` (badge du menu Alertes) ;
- `views/alertes.ts:1` et `components/severity.ts:1` (type seulement) ;
- côté front-office : `views/front/historique.ts:1`, `liste-membres.ts:1`, `fiche-membre.ts:9`, `tableau-bord.ts:1` ;
- côté conformité : `views/conformite/validation-liste.ts:1`, `validation-detail.ts:1`, `declaration-soupcon.ts:1`, `tableau-bord.ts:1`, `rapports.ts:1`, `declaration.ts:1`, `assistant.ts:14`, `dossier-alerte.ts:1`, `fiche-analyse.ts:1`, `fiche-client.ts:2`.

**Risque d'étiquetage** : `cs-001` affiche la source « Liste ONU, résolution
2253 » (`mock.ts:386`, `:389`) et `cs-002` la source « Liste PPE nationale »
(`mock.ts:402`). Le backend a pourtant renommé la même entrée en « Jeu de
démonstration Vigie Coop (fictif) » (`identity.rs:1143-1156`). L'écran
Rapports compte ces correspondances (`views/conformite/rapports.ts:15`). Un
cas inventé peut donc être présenté comme une inscription ONU réelle.

### 7.2 `desktop/src/data/clients.ts`

L'en-tête dit : « Base clients factice pour le poste de l'agent de
conformité » (`clients.ts:1-2`).

**Contenu** : 6 fiches clients.

- `cl-koffi` (`:87`), `cl-adjovi` (`:148`), `cl-soglo` (`:193`), `cl-agossou` (`:227`) ;
- `cl-agbodjan` (`:352`), avec un réseau de collecte de 22 entités (`:283-286`) ;
- `cl-medji` (`:447`) : 7 dépôts de mandataires générés par `DEPOSANTS.map` (`:405-413`, `:485-495`).

Chaque fiche comporte des mandataires, des réseaux et des transactions, avec
des numéros NPI de 15 chiffres et des numéros de CNI.

**Écrans qui l'importent** :

- `components/reseau.ts:1` et `schema-flux.ts:1` (types) ;
- `views/alertes.ts:2` ;
- côté conformité : `views/conformite/declaration-soupcon.ts:2`, `tableau-bord.ts:2`, `rapports.ts:2`, `declaration.ts:2`, `assistant.ts:13`, `dossier-alerte.ts:2`, `fiche-analyse.ts:2`, `repertoire.ts:1`, `fiche-client.ts:1`.

**Incohérence avec le backend** : les liens `profilageId` rattachent des
fiches à des profils backend qui portent un autre nom :

- `cl-koffi` → `pc-kouassi` (`clients.ts:109`) ;
- `cl-adjovi` → `pc-adeyemi` (`:173`) ;
- `cl-soglo` → `pc-boukari` (`:215`) ;
- `cl-agbodjan` → `pc-tossou` (`:378`).

Les seeds réutilisent aussi des numéros d'un module à l'autre :

- le compte `CP-10891` appartient à ADJOVI dans `002`/`005` et à ADEYEMI dans `demo.rs:219` ;
- le compte `CP-11002` appartient à SOGLO (`005:19`) et à BOUKARI (`demo.rs:237`) ;
- la pièce `0623456` et le compte `CP-21004` appartiennent à AHOUANSOU (`007:95`) et à DIALLO (`demo.rs:248`).

Intention à confirmer : **À vérifier**.

### 7.3 `mobile/src/data.ts`

L'en-tête dit : « Données factices alignées sur le poste de travail »
(`data.ts:1-2`).

**Contenu** : 8 actions (`ACTIONS`, `data.ts:25`) et 4 alertes
(`al-010` AGBODJAN, `al-001` KOFFI, `al-011` MEDJI, `al-003` SOGLO,
`data.ts:99-170`).

**Écrans qui l'importent** :

- `mobile/src/main.ts:3-11` : file d'alertes et actions ;
- `fiche-analyse.ts:8,10` et `declaration.ts:7` ;
- `network-api.ts:19` : les alertes de sanctions reçues du poste via
  `/api/sanctions` sont **ajoutées** à cette liste statique
  (`network-api.ts:103-109`). Une fois connecté au poste, l'agent voit donc
  sur le même écran des alertes réelles et des alertes factices.

**Compte de démonstration** : le mobile contient un compte de démonstration
codé en dur (`mobile/src/auth.ts:8`, `seConnecterDemo` `:30`). Ses
identifiants ne sont pas reproduits ici.

---

## 8. Fixtures des tests Rust

Les tests tournent sur des bases en mémoire (`in_memory`, par exemple
`identity.rs:785-791`, `ppe.rs:559-575`) chargées avec les seeds ci-dessus.
Ils ajoutent les fixtures suivantes :

| Module | Noms et données utilisés | Référence |
|---|---|---|
| `declaration_soupcon.rs` | Dossier `al-011`, MEDJI Constant (compte `CP-14900`), mandataires AKPACA, GBAGUIDI, TCHIBOZO, LOKOSSOU, agent « KOSSOU A. ». Organisme déclarant « FECECAM-BENIN — CLCAM Cotonou-Dantokpa », avec des adresses e-mail sur le domaine `fececam.bj` | `declaration_soupcon.rs:1518-1534`, `:1588`, `:1664` |
| `fiche_analyse.rs` | `al-011`, MEDJI Constant, signataire « AGBODJAN R. ». En-tête « FECECAM-BENIN » écrit en dur dans le rendu (`fiche_analyse.rs:124`) | `fiche_analyse.rs:362-365`, `:441` |
| `reports.rs` | `al-011`, MEDJI Constant | `reports.rs:328-329` |
| `identity.rs` | KOFFI Jean, SOGLO Pierre/Bernadette, MARTHA/MARHTA (Jaro-Winkler), acteurs KOSSOU A. et ZINSOU M. | `identity.rs:2235`, `:2251`, `:2509` |
| `regles.rs` | SOGLO Bernard, ADJOVI Marie, KOFFI Jean | tests à partir de `regles.rs:717` |
| `profilage.rs` | Profils KOUASSI, ADEYEMI, TOSSOU de `demo.rs` | tests à partir de `profilage.rs:1803` |
| `watchlist_onu.rs` | Extrait XML : une entrée **réelle** (ERIC BADEGE, `CDi.001`, recopiée de la liste ONU) et deux entrées inventées (« SANS MOTIF » `TAi.999`, « SOCIETE EXEMPLE » `QDe.001`) | `watchlist_onu.rs:346-390` |

---

## 9. Exports PDF de démonstration (`demo-exports/`)

| Fichier | Pages | Créé le | Produit par |
|---|---|---|---|
| `Declaration-soupcon-MEDJI-Constant-demo.pdf` | 7 | 19/09/2026 | test `genere_un_exemplaire_de_demonstration` (`declaration_soupcon.rs:1716`) |
| `Fiche-analyse-MEDJI-Constant-demo.pdf` | 2 | 19/09/2026 | test `genere_un_exemplaire_de_demonstration` (`fiche_analyse.rs:435`) |

Le nombre de pages et la date viennent de `pdfinfo`. Les deux PDF reprennent
les fixtures de test du §8 (dossier MEDJI Constant, entièrement fabriqué). Le
README les mentionne (`README.md:366`), le backlog aussi (`backlog.md:55-57`).

**Risques** :

- **Aucune mention de démonstration** : l'extraction du texte (`pdftotext`)
  ne trouve ni « démo », ni « fictif », ni « spécimen », ni « exemple ». Seul
  le nom du fichier contient « demo ». Une fois imprimé, le PDF ne se
  distingue pas d'une vraie déclaration.
- **Organisme réel** : la déclaration nomme un organisme réel
  (« FECECAM-BENIN — CLCAM Cotonou-Dantokpa ») et une adresse
  `conformite@fececam.bj`. On ne sait pas si cette adresse existe :
  **À vérifier**.
- **En-tête CENTIF** : les coordonnées de la CENTIF (téléphone et fax) sont
  reprises du gabarit officiel `DECLARATION_D_OPERATION_SUSPECTE.docx`
  (`declaration_soupcon.rs:890`). Ce sont des données institutionnelles
  publiques.
- **Chemin en dur** : les deux tests écrivent dans un chemin Windows en dur
  (`C:\Users\VICTUS\...\demo-exports`, `declaration_soupcon.rs:1720`,
  `fiche_analyse.rs:444`). Ce sont des `#[test]` ordinaires : ils réécrivent
  ces fichiers à chaque exécution de la suite de tests.

---

## 10. Réamorçage et procédure pour repartir sans données de démonstration

### Où sont les bases

L'application utilise 4 bases SQLite, rangées dans le répertoire de données
de l'application (`lib.rs:486-515`) :

| Fichier | Module(s) | Seed rejoué | Condition |
|---|---|---|---|
| `vigie-coop-network.sqlite` | `network.rs` | `002_demo_seed.sql` | `parties` vide (`network.rs:212`) |
| `vigie-coop-identity.sqlite` | `identity.rs` | `005_identity_matching_seed.sql` | `client_identities` vide (`identity.rs:1141`) |
| `vigie-coop-identity.sqlite` | `ppe.rs` (même fichier, `lib.rs:502`) | `007_ppe_seed.sql` | **Toujours** (`ppe.rs:782-786`) |
| `vigie-coop-identity.sqlite` | `identity.rs` | Liste ONU embarquée | Aucune entrée ONU (`identity.rs:1182-1192`) |
| `vigie-coop-profilage.sqlite` | `profilage.rs` | `profilage/demo.rs` | `profil_clients` vide (`profilage.rs:1766-1771`) |
| `vigie-coop-regles.sqlite` | `regles.rs` | aucun seed | — |

Le paramètre `seed_demo` vaut `true` en dur à l'ouverture
(`network.rs:145`, `identity.rs:775`). Le profilage n'a pas de paramètre du
tout. Aucun réglage, variable d'environnement ou option de configuration ne
permet de le changer.

### Procédure du README et ses limites

Le README §16 dit : « supprimer le fichier `.sqlite` correspondant dans
`%APPDATA%\com.cif.vigiecoop\` avant de relancer l'application, puis importer
des données réelles » (`README.md:1018-1022`).

D'après le code, **cette procédure ne suffit pas**. Une base supprimée est
vide au redémarrage, et c'est justement la condition qui déclenche le seed
(tableau ci-dessus) : elle revient donc avec les données de démonstration. En
l'état, on ne peut repartir sans données de démonstration que de deux
façons :

1. modifier le code, par exemple passer `seed_demo` à `false` et rendre
   conditionnels `demo::seed_demo` et `PPE_SEED` ;
2. ou purger les lignes de démonstration à la main après le démarrage.

La seconde méthode a deux limites :

- les 6 clients de `007_ppe_seed.sql` reviennent à chaque démarrage ;
- les données `profil_*` reviennent dès que `profil_clients` est vide.

Les données factices du frontend (`mock.ts`, `clients.ts`, `mobile/src/data.ts`)
sont compilées dans l'interface. Elles restent affichées quel que soit le
contenu des bases.

**Procédure recommandée** (à intégrer au code, non implémentée) : ajouter un
réglage « sans démonstration » lu au démarrage, utilisé par
`network.rs:145`, `identity.rs:775`, `ppe.rs:786` et `profilage.rs:1770`. Il
faudrait aussi retirer les imports de `mock.ts` et de `clients.ts` des vues
de production.

---

## 11. Ce qui n'existe pas encore

- **Pas de liste PPE nationale réelle.** Le README le confirme (« Aucune liste
  PPE nationale réelle n'est intégrée à ce stade », `README.md:1012-1013`).
  Les seules entrées PPE sont fictives (`005_identity_matching_seed.sql:54`).
  La détection repose sur le référentiel des fonctions (`007_ppe_seed.sql:6-70`)
  appliqué à la profession et à l'employeur déclarés.
  - `seed_watchlist_sources` classe toute source non-ONU comme « Autorité
    compétente / référentiel interne vérifié », de juridiction « Bénin / UMOA »
    (`identity.rs:1264-1267`). Les deux sources fictives reçoivent donc ce
    libellé à l'écran : **À vérifier** sur l'écran « état des référentiels ».
- **Pas de liste nationale ou UEMOA de gel des avoirs.** Le schéma existe
  (`migrations/008_watchlist_uemoa_schema.sql`) mais aucun fichier de données
  ne l'accompagne. Seule l'ONU est importable (`identity.rs:824`).
- **Les imports core banking ne sont pas reliés au profilage.**
  - L'import Excel/CSV (`network.rs:184`, `:409-426`) écrit uniquement dans
    `parties`, `accounts` et `transactions` de la base réseau
    (`network.rs:714`, `:725`, `:818`).
  - Le profilage a sa propre base, « entièrement séparée des autres modules »
    (`profilage.rs:38-40`, `lib.rs:506`).
  - Dans tout `src/`, aucune instruction n'écrit dans `profil_clients` ou
    `profil_transactions` en dehors de `profilage/demo.rs:62` et `:78`.
  - Conséquence : le profilage comportemental ne travaille que sur les 5
    profils de démonstration.
- **Pas de documentation des colonnes d'import.** Le README le reconnaît
  (`README.md:984-991`).
- **Pas de mise à jour automatique** de la liste ONU ni des listes GAFI
  (`README.md:1004-1006`, `:1014-1015`).

---

## 12. Risques sur les noms et les identifiants

- **Noms courants qui ressemblent à des personnes réelles** : les noms sont
  des patronymes béninois courants. Plusieurs sont aussi portés par des
  personnalités publiques connues : SOGLO, ZINSOU et HOUNGBÉDJI. Un nom comme « SOGLO Bernard » ou « HOUNSOU Théophile, Ministre »
  (`007_ppe_seed.sql:85-87`) pourrait être pris pour une personne réelle.
  Aucune vérification d'homonymie avec des personnes réelles n'a été faite :
  **À vérifier**.
- **Identifiants au format réel** : les numéros NPI (15 chiffres construits à
  partir de la date de naissance), les numéros de CNI, les téléphones au
  format `9X XX XX XX` et les numéros RCCM ont la forme des vrais. Rien ne
  garantit qu'ils ne soient attribués à personne : **À vérifier**,
  notamment pour les téléphones.
- **Organisme réel dans les exemples** : FECECAM-BENIN et le domaine
  `fececam.bj` apparaissent dans les fixtures et les PDF de démonstration
  (§8, §9).
- **Étiquette ONU dans les maquettes** : `mock.ts:386` présente un cas fictif
  comme venant de la « Liste ONU, résolution 2253 » (§7.1).
- **Machine du développeur** : le chemin en dur des tests PDF contient un
  nom de session Windows (`VICTUS`, §9). Ce n'est pas une donnée de client.

---

## 13. Points à vérifier

1. Le nombre réel de noms indexés après chargement de la liste ONU (le README
   annonce 3 820).
2. La source officielle exacte et l'exactitude des listes GAFI du 19 juin 2026.
3. Le caractère fictif des sociétés et numéros RCCM, NPI et téléphones du
   jeu de démonstration.
4. L'intention derrière les correspondances `profilageId` entre noms
   différents et la réutilisation de numéros de compte ou de pièce entre
   modules.
5. L'affichage des sources fictives avec le libellé « référentiel interne
   vérifié ».
6. L'écart entre `README.md:361`, qui cite un gabarit `.pdf`, et le fichier
   versionné, qui est un `.docx`.
