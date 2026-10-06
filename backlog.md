# VIGIE-Coop : backlog

État au 6 octobre 2026. Établi à partir du code du dépôt (dernier commit du
19 septembre 2026), de `README.md` et de `README_PITCH_DEMO.md`. Chaque point
« fait » a été vérifié dans le code, pas seulement dans la documentation.

Légende : `[x]` fait, `[~]` partiel, `[ ]` à faire.

---

## 1. Ce qui est fait

### 1.1 Moteurs backend (Rust, `desktop/src-tauri/src/`)


| Module                   | Rôle                                                                                                                                                                                                                                               | État |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| `network.rs`             | Graphe personnes, comptes, mandats, flux ; voisinage par `WITH RECURSIVE` ; import core banking (Excel/CSV) avec rapport d'erreurs ligne par ligne                                                                                                 | [x]  |
| `identity.rs`            | Filtrage sanctions/PPE et rapprochement de dossiers : blocage puis confrontation pondérée, noms multi-composants, normalisation phonétique fon/yoruba, groupes d'identité par union-find                                                           | [x]  |
| `watchlist_onu.rs`       | Import de la liste consolidée ONU (XML), instantané embarqué (736 personnes, 275 entités, 3 820 noms et alias), mise à jour manuelle depuis l'écran, radiations désactivées et non effacées                                                        | [x]  |
| `ppe.rs`                 | Détection PPE par fonction déclarée (9 catégories UMOA), propagation familiale (rangs 3 à 5), validation humaine obligatoire avec origine du patrimoine                                                                                            | [x]  |
| `profilage.rs`           | Baseline par client, clôture de Tukey, seuils réglementaires absolus (9 M, 15 M, 20 M FCFA), catégorisation des nouveaux clients, réévaluation de seuil sur la médiane, consolidation par personne, virements internes/externes, juridictions GAFI | [x]  |
| `regles.rs`              | Règles locales de la Coopec (montant et période), phrase générée par gabarit, versionnage complet, jamais de blocage                                                                                                                               | [x]  |
| `catalogue.rs`           | 54 règles et 8 scénarios, distinction obligation légale / indicateur de risque imposée par un test                                                                                                                                                 | [x]  |
| `reports.rs`             | Rapport d'alerte PDF, pagination automatique                                                                                                                                                                                                       | [x]  |
| `fiche_analyse.rs`       | Fiche d'Analyse de Soupçon (gabarit FECECAM-Bénin), pré-remplie, export PDF                                                                                                                                                                        | [x]  |
| `declaration_soupcon.rs` | Déclaration de Soupçon CENTIF complète (20 indices GAFI, personnes physique et morale, comptes impliqués), en-tête officiel, export PDF, jamais transmise automatiquement                                                                          | [x]  |
| `assistant/`             | Assistant IA local via Ollama (`gemma3:4b`, repli `llama3.2:3b`), boucle locale uniquement, préchargement, contexte métier limité à ce que le backend fournit                                                                                      | [x]  |
| `api.rs`                 | API Axum port 4737, lecture seule, sanctions en attente uniquement, jeton d'appairage `x-vigie-token`                                                                                                                                              | [x]  |
| `schema_version.rs`      | Garde-fou de migration (13 migrations SQL), portable vers un autre moteur                                                                                                                                                                          | [x]  |




### 1.2 Bases de données

- [x] Quatre bases SQLite séparées (réseau, identité + PPE, profilage, règles),
  aucune jointure entre fichiers, échanges uniquement via `lib.rs`.
- [x] Réamorçage automatique des données de démonstration si une base est vide.
- [x] Migrations numérotées appliquées une seule fois.



### 1.3 Application desktop (Tauri 2 + TypeScript)

- [x] Authentification par rôle (front officer, agent de conformité),
  vérifiée côté Rust sur chaque commande sensible.
- [x] Écrans conformité branchés sur le backend : Sanctions, Rapprochements,
  Profilage, Règles Coopec, Catalogue, Assistant, Imports, Fiche d'analyse,
  Déclaration CENTIF.
- [x] File des alertes qui agrège les alertes de profilage et de règles locales
  calculées par le backend.
- [x] Graphe de réseau en SVG, disposition radiale déterministe, portion en
  cause en rouge, analyse textuelle par gabarit.
- [x] Parcours de démonstration complet : alerte MEDJI Constant (`al-011`),
  fiche d'analyse, déclaration CENTIF, export PDF (exemples dans
  `demo-exports/`).



### 1.4 Application mobile (PWA)

- [x] File des alertes sans nom de client avant ouverture, ré-authentification
  avant le détail et avant toute disposition à effet réel.
- [x] Synchronisation continue (toutes les 20 s) avec l'API sanctions du poste,
  statut « Données en direct » / « Données locales » affiché.
- [x] Fiche d'analyse et déclaration CENTIF condensées, export PDF par
  `window.print()`.



### 1.5 Qualité et documentation

- [x] 75 tests Rust (`cargo test`) : rapprochement de noms, PPE, profilage,
  règles, catalogue, migrations, génération réelle des trois PDF.
- [x] `README.md` : documentation technique et fonctionnelle complète, relue
  le 19 septembre 2026.
- [x] `README_PITCH_DEMO.md` : script de présentation, ordre de démo court
  (5 à 7 min) et long (15 à 20 min), questions probables du jury.
- [x] Dépôt Git initialisé.

---



## 2. Ce qui reste à faire



### 2.1 Priorité haute : avant tout déploiement réel

- [ ] **Sécuriser l'API réseau** : écouter par défaut sur `127.0.0.1`, ouvrir le
  réseau local seulement sur action explicite de l'agent (bascule visible),
  imposer TLS dès qu'une exposition hors agence est configurée. Aujourd'hui :
  HTTP en clair, `0.0.0.0:4737` dès le démarrage.
- [ ] **Sauvegarde des bases** : aucune sauvegarde automatisée, alors que la
  conservation porte sur dix ans (art. 23). Une panne de disque efface tout.
- [ ] **Chiffrement des bases** (SQLCipher) ou sessions Windows séparées
  imposées : un front officer sur la même session peut ouvrir les `.sqlite`.
- [ ] **Validation juridique des références** : faire relire par un juriste
  l'articulation entre la loi n°2018-17 (citée par la déclaration CENTIF) et
  la loi n°2024-01 (citée partout ailleurs), puis harmoniser le code.



### 2.2 Brancher les écrans encore sur données factices

Ces écrans lisent encore `desktop/src/data/mock.ts` ou `data/clients.ts` et
perdent leur état au rechargement :

- [ ] Tableau de bord conformité (`views/conformite/tableau-bord.ts`).

- [~] File des alertes (`views/alertes.ts`) : alertes de profilage et de règles
réelles, alertes de démonstration (dont `al-011`) encore factices.

- [ ] Dossier d'alerte, fiche client, rapports, déclaration art. 21
  (`dossier-alerte.ts`, `fiche-client.ts`, `rapports.ts`, `declaration.ts`).
- [ ] Validation des dossiers (`validation-liste.ts`, `validation-detail.ts`).
- [ ] Tous les écrans front officer (`views/front/*`).
- [ ] Données mobiles hors API (`mobile/src/data.ts`).



### 2.3 Intégrations manquantes

- [ ] **Liaison avec le système d'inscription existant** de la Coopec : le front
  officer devrait recevoir une fiche déjà saisie, aujourd'hui elle est factice.
- [ ] **Colonnes de l'import core banking** documentées de façon autonome
  (aujourd'hui, seul le code de `import_core_file` fait foi).
- [ ] **Mise à jour automatisée des listes** : ONU (téléchargement planifié),
  PPE nationale (aucune liste réelle intégrée), GAFI (figée au 19 juin 2026,
  plénière d'octobre 2026 à reporter).
- [ ] **Pont vers** `identification-module` : `signaux_module_aval` traduit déjà
  les décisions au format `RetourModuleAvalDto`, mais aucun transport n'est
  écrit et l'identifiant de dossier reste le NPI faute de clé partagée.



### 2.4 Mobile

- [ ] **Trancher HTTPS / hors ligne** : Service Worker et installation PWA
  exigent HTTPS, l'appel à l'API locale exige HTTP. Deux pistes : certificat
  local reconnu par le téléphone, ou empaquetage Android natif via Tauri 2.
- [ ] **Remontée des actions mobiles vers le poste** : l'API est en lecture
  seule, une prise en charge ou un gel fait sur mobile n'apparaît pas sur le
  desktop. Ajouter les routes d'écriture et une vue consolidée de la
  traçabilité.
- [ ] Section personne morale détaillée champ par champ (aujourd'hui un champ
  libre unique).



### 2.5 Moteur de détection

- [~] **Catalogue** : 9 règles implémentées, 17 partielles, 27 planifiées,
1 hors périmètre. Compléter les partielles en priorité.

- [ ] **Clôture de Tukey** : gérer l'IQR nul (dépôts identiques) et les
  distributions asymétriques (clôture sur l'échelle logarithmique).
- [ ] **Juridictions GAFI** : étiqueter la liste grise comme indicateur de
  risque interne dans le catalogue, et non comme obligation identique à la
  liste noire.
- [ ] Vérifier l'ambiguïté de parenté en propagation PPE (plusieurs clients
  portant le nom déclaré comme parent).
- [ ] Propagation PPE au conjoint déclaré (rang 2), non couverte.



### 2.6 Architecture

- [ ] **Accès concurrents** : chaque base est sous `Mutex<Connection>`, pensé
  pour un seul agent à la fois.
- [ ] **Migration vers Postgres/MySQL** si plusieurs agences partagent une base
  (remplacement de `rusqlite` par `sqlx`, idiomes SQLite déjà répertoriés).
- [ ] **Extension UEMOA** : isoler en configuration l'identifiant national, les
  gabarits propres à chaque CENTIF et les textes nationaux.





