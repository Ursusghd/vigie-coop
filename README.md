# VIGIE-Coop : documentation technique et fonctionnelle

Outil de lutte contre le blanchiment de capitaux et le financement du
terrorisme (LBC/FT) pour les coopératives d'épargne et de crédit (Coopec) de
l'espace UEMOA, réalisé pour le hackathon CIF DigiCoop-WA+ 2026.

Ce document décrit l'ensemble de la solution : ce qu'elle fait, comment elle
est construite, comment la faire tourner, et comment chaque brique
fonctionne, du plus petit module jusqu'à l'architecture globale. Il
s'adresse à quiconque reprend le projet sans avoir participé à sa
construction.

---

## Table des matières

1. [Vue d'ensemble](#1-vue-densemble)
2. [Principes de conception](#2-principes-de-conception)
3. [Architecture générale](#3-architecture-générale)
4. [Stack technique](#4-stack-technique)
5. [Environnement et installation](#5-environnement-et-installation)
6. [Structure des dossiers](#6-structure-des-dossiers)
7. [Backend desktop (Rust), module par module](#7-backend-desktop-rust-module-par-module)
8. [Bases de données](#8-bases-de-données)
9. [Frontend desktop (TypeScript)](#9-frontend-desktop-typescript)
10. [Application mobile](#10-application-mobile)
11. [Assistant IA local](#11-assistant-ia-local)
12. [Fonctionnement de bout en bout](#12-fonctionnement-de-bout-en-bout)
13. [Sécurité et conformité](#13-sécurité-et-conformité)
14. [Tests](#14-tests)
15. [Limites connues et travaux futurs](#15-limites-connues-et-travaux-futurs)

---

## 1. Vue d'ensemble

VIGIE-Coop détecte, explique et documente les opérations suspectes dans une
Coopec, pour deux utilisateurs :

- **L'agent de conformité**, sur son ordinateur Windows (application
desktop) et sur son téléphone Android (application mobile), les deux
couvrant le même travail : consulter les alertes, rapprocher les
identités, instruire les dossiers, établir les fiches d'analyse et les
déclarations à la CENTIF, discuter avec un assistant IA local pour mieux
comprendre un signal. Le mobile prend le relais quand il n'est pas à son
poste (en tournée d'agence, en déplacement) : il y reçoit les mêmes
alertes en notification, peut prendre des dispositions immédiates (geler
des avoirs, suspendre une opération) et peut instruire une alerte de bout
en bout, fiche d'analyse et déclaration CENTIF comprises, directement
depuis son écran.
- **Le front officer**, sur le même poste desktop (écrans `/front/...`) :
il n'instruit aucune alerte. Son rôle est en amont, compléter le dossier
d'un client avant que celui-ci ne soit transmis à la conformité, pièces
d'identité manquantes, mandataires non renseignés, informations
incomplètes, jusqu'à ce que le dossier soit assez complet pour être
validé.

Les deux applications (desktop et mobile) fonctionnent chacune de manière autonome et hors ligne. Le mobile reçoit aussi en direct les alertes déjà détectées par le poste, via une petite API locale décrite au §3.

## 2. Principes de conception

Ces choix reviennent dans tout le code et expliquent pourquoi certaines
décisions ont été prises :

- **Jamais de blocage automatique.** Le système alerte, il ne bloque rien
seul. Toute mesure à effet réel (geler des avoirs, suspendre une
opération) exige une confirmation humaine et une ré-authentification.
- **Explicabilité totale.** Chaque alerte cite les faits qui l'ont produite.
Aucun score opaque, aucun modèle boîte noire dans la détection : les
seuils sont des règles IQR/Tukey lisibles, pas un réseau de neurones.
- **Séparation stricte obligation légale et indicateur de risque.** Le
catalogue de détection (§7.6) marque explicitement quelles règles
transcrivent un article de loi et lesquelles sont des heuristiques
internes. La confusion entre les deux est une faute de conformité.
- **Un module, une base, aucune lecture croisée directe.** Chaque moteur
métier (identité, PPE, profilage, règles, réseau) possède son propre
fichier SQLite. Les échanges entre modules passent par des fonctions
explicites dans `lib.rs`, jamais par une jointure SQL inter-fichiers.
- **Aucune donnée réelle.** Tous les clients, comptes et numéros de pièce
utilisés dans les jeux de démonstration sont fictifs.
- **Local d'abord.** Aucun appel réseau ne sort de l'agence : l'assistant IA
reste en boucle locale sur le poste, et l'API décrite au §3 ne quitte pas
le réseau Wi-Fi de l'institution.

## 3. Architecture générale

```
                     +-------------------------------+
                     |   Poste de l'agent de          |
                     |   conformite (Windows)         |
                     |                                |
                     |  +------------+   +---------+  |
                     |  |  Frontend  |   | Backend |  |
                     |  | TypeScript |<->|  Rust   |  |
                     |  | (WebView   |   | (Tauri  |  |
                     |  |  Tauri)    |   | commands|  |
                     |  +------------+   +----+----+  |
                     |                        |       |
                     |     +------------------+----+  |
                     |     |            |           |  |
                     |     v            v           v  |
                     | 4 bases SQLite  Ollama   API HTTP|
                     | (reseau,        local    locale  |
                     |  identite,     (gemma3   (lecture |
                     |  profilage,     :4b,      seule,  |
                     |  regles)        llama3.2  port    |
                     |                 :3b)      4737)   |
                     +-------------------------------+
                                        |
                                        | 
                                        v
                     +-------------------------------+
                     |  Telephone de l'agent de       |
                     |  credit (Android, navigateur)  |
                     |                                |
                     |   Application web (PWA)        |
                     |   TypeScript,   |
                     |   Service Worker pour l'offline |
                     +-------------------------------+
```

**L'API HTTP locale** (`desktop/src-tauri/src/api.rs`) est un serveur Axum
lancé automatiquement au démarrage du desktop, sur le port `4737`. Elle
n'ajoute aucune logique propre : chaque route appelle directement les mêmes
fonctions déjà utilisées par les commandes Tauri (`ProfilageState`,
`ReglesState`), pour ne jamais faire vivre deux versions de la même règle
métier. Elle écoute sur toutes les interfaces réseau de la machine
(`0.0.0.0:4737`), donc joignable depuis un téléphone sur le même Wi-Fi, mais
jamais au delà : ni redirection Internet, ni exposition publique.

Le mobile s'y connecte s'il connaît l'adresse du poste (renseignée une fois
sur l'écran de connexion), et retombe silencieusement sur ses données
locales si le poste n'est pas joignable. C'est la même philosophie que le
reste du projet : le réseau est un confort, jamais une dépendance.

Routes actuellement exposées, toutes en lecture seule :


| Route                  | Contenu                                                                 |
| ---------------------- | ----------------------------------------------------------------------- |
| `GET /api/sante`       | Vérification de disponibilité                                           |
| `GET /api/alertes`     | Alertes de profilage et de règles locales, telles que vues sur le poste |
| `GET /api/clients`     | Liste des clients profilés                                              |
| `GET /api/profils/:id` | Profil détaillé d'un client                                             |


Étendre cette API (à l'écriture, ou à d'autres modules comme l'identité ou
le réseau) suit le même patron pour chaque nouvelle route : une fonction qui
appelle l'état déjà managé par Tauri, rien de plus.

## 4. Stack technique

### Desktop


| Couche             | Techno                                                                     | Rôle                                                                                               |
| ------------------ | -------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| Shell natif        | **Tauri 2**                                                                | Fenêtre native Windows, pont IPC frontend/backend                                                  |
| Backend            | **Rust** (édition 2021)                                                    | Toute la logique métier, l'accès aux données, la génération de PDF                                 |
| API réseau locale  | **Axum** + **Tokio** + **Tower-HTTP**                                      | Sert les mêmes données aux clients du réseau local (mobile inclus)                                 |
| Frontend           | **TypeScript**, sans framework                                             | Interface, un fichier par écran, routeur maison basé sur `location.hash`                           |
| Build frontend     | **Vite 8**                                                                 | Serveur de dev et bundler                                                                          |
| Base de données    | **SQLite** via `rusqlite` (mode `bundled`, aucune install système requise) | 4 fichiers indépendants, un par module                                                             |
| PDF                | `printpdf` (Rust)                                                          | Fiche d'analyse, déclaration CENTIF, rapport d'alerte, générés en interne, sans dépendance externe |
| IA locale          | **Ollama** (processus externe) via `reqwest`                               | Explication et discussion sur une alerte, jamais la détection elle-même                            |
| Import de fichiers | `calamine` (Excel), `csv`                                                  | Import des comptes et transactions du core banking                                                 |


Dépendances Rust principales (`desktop/src-tauri/Cargo.toml`) : `tauri`,
`tauri-plugin-sql`, `rusqlite`, `strsim` (Jaro-Winkler et Levenshtein),
`reqwest` (rustls, sans OpenSSL), `axum`, `tokio`, `tower-http`,
`serde`/`serde_json`/`serde_yaml`, `uuid`, `chrono`, `calamine`, `csv`,
`printpdf`.

### Mobile


| Couche              | Techno                                              | Rôle                                                                                                      |
| ------------------- | --------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| Frontend            | **TypeScript**, sans framework                      | Même philosophie que le desktop : un fichier par écran                                                    |
| Build               | **Vite 5**                                          | Serveur de dev et bundler                                                                                 |
| Distribution        | **PWA** (Progressive Web App)                       | Installable sur l'écran d'accueil Android, Service Worker pour le mode hors ligne                         |
| Export de documents | `window.print()` du navigateur                      | Aucune librairie PDF : la boîte de dialogue d'impression propose « Enregistrer au format PDF » nativement |
| Connexion au poste  | `fetch` natif, avec délai court et repli silencieux | Voir §3 et §10                                                                                            |


Aucune dépendance de production côté mobile : uniquement `typescript` et
`vite` en dépendances de développement. C'est volontaire : l'agent de
conformité en tournée paie sa connexion, l'application doit rester légère.

## 5. Environnement et installation

### Prérequis


| Outil                         | Version conseillée                                 | Pourquoi                                                          |
| ----------------------------- | -------------------------------------------------- | ----------------------------------------------------------------- |
| **Node.js**                   | 18 ou plus                                         | `npm`, Vite, TypeScript                                           |
| **Rust** (rustup)             | édition 2021, toolchain stable                     | Compilation du backend Tauri                                      |
| **Tauri CLI**                 | via `@tauri-apps/cli` (installé par `npm install`) | Lance et empaquette l'application desktop                         |
| **Ollama**                    | dernière version                                   | Assistant IA local (optionnel, le reste de l'app fonctionne sans) |
| **Windows 10 ou 11**          | à jour                                             | Cible principale du desktop (WebView2 déjà présent)               |
| **Navigateur Android récent** | Chrome de préférence                               | Cible de l'application mobile, aucune install native requise      |


Sur Windows, la compilation Rust nécessite les **Build Tools Visual
Studio** (composant « Outils de génération C++ »), norme pour tout projet
Tauri/Rust sur Windows.

### Capacités minimales du poste

| Usage | CPU | RAM | Disque libre |
| --- | --- | --- | --- |
| Faire tourner l'exécutable déjà compilé, sans l'assistant IA | Double cœur, architecture x64 | 4 Go | 500 Mo |
| Compiler le projet depuis les sources (développement) | Quadruple cœur conseillé | 8 Go | 8 Go (mesuré : 7,5 Go pour `target/debug`, 120 Mo pour les `node_modules` des deux applications) |
| Avec l'assistant IA local activé (Ollama) | Identique, la génération reste sur CPU | 8 Go supplémentaires recommandés (16 Go au total conseillés) | 6 Go de plus pour les deux modèles |

Windows 10 ou 11 en 64 bits, avec WebView2 (déjà présent sur une
installation Windows à jour ; sinon, installé automatiquement par
l'installateur Tauri). Aucune carte graphique dédiée n'est nécessaire :
l'interface est une simple page web locale, et l'assistant IA tourne sur le
CPU.

### Installer et lancer le desktop

```bash
cd desktop
npm install              # dépendances frontend et CLI Tauri
npm run tauri dev        # compile le backend Rust ET lance le frontend Vite,
                          # ouvre automatiquement la fenêtre native
```

Premier lancement : la compilation Rust complète prend plusieurs minutes
(plusieurs centaines de crates). Les lancements suivants sont incrémentaux
et rapides.

Build de production :

```bash
npm run tauri build      # produit un exécutable installable dans
                          # src-tauri/target/release/
```

### Installer et lancer le mobile

```bash
cd mobile
npm install
npm run dev               # serveur Vite sur http://localhost:1421
```

Ouvrir cette URL dans un navigateur, ou depuis un téléphone Android sur le
même réseau, via l'adresse IP locale affichée par Vite. Pour recevoir les
alertes du poste de conformité, renseigner son adresse
(`http://<ip-du-poste>:4737`) sur l'écran de connexion mobile.

Build statique déployable sur n'importe quel hébergeur simple :

```bash
npm run build              # produit mobile/dist/, à servir tel quel
```

### Installer l'assistant IA (optionnel)

```bash
# 1. Installer Ollama : https://ollama.com
# 2. Télécharger les deux modèles utilisés par l'application
ollama pull gemma3:4b        # modèle principal
ollama pull llama3.2:3b      # modèle de repli, utilisé si le principal échoue
# 3. Vérifier que l'API répond
curl http://localhost:11434/api/tags
```

Sans Ollama installé, l'application desktop démarre normalement et
désactive uniquement l'écran Assistant (message explicite affiché). Tout le
reste (détection, alertes, fiches, déclarations, exports) continue de
fonctionner.

**Ressources machine nécessaires pour l'IA locale** : environ 6 Go
d'espace disque pour les deux modèles, et suffisamment de RAM pour charger
un modèle de 4 milliards de paramètres en mémoire (8 Go de RAM libres
recommandés). Le premier appel à un modèle après démarrage d'Ollama prend
couramment une à deux minutes (chargement des poids en mémoire) ;
l'application précharge le modèle dès l'ouverture de l'écran Assistant pour
masquer cette latence.

## 6. Structure des dossiers

```
CIF/
|-- README.md                     (ce document)
|-- DECLARATION_D_OPERATION_SUSPECTE.pdf   (gabarit officiel CENTIF, reference)
|-- Note_presentation_projet.pdf
|-- logo.png
|-- config/
|   `-- assistant.yaml            (config par defaut de l'assistant IA)
|-- demo-exports/                 (PDF generes pendant le developpement, pour la demo)
|
|-- desktop/                      Application Windows (Tauri)
|   |-- index.html
|   |-- package.json
|   |-- vite.config.ts
|   |-- src/                      (frontend TypeScript)
|   |   |-- main.ts               (routeur, navigation, connexion)
|   |   |-- auth.ts, selection.ts, router.ts
|   |   |-- *-api.ts              (un fichier par pont vers le backend Rust)
|   |   |-- data/                 (donnees de demonstration front)
|   |   |-- components/           (graphe reseau, severite, markdown...)
|   |   |-- styles/
|   |   `-- views/
|   |       |-- front/            (ecrans agent de credit)
|   |       `-- conformite/       (ecrans agent de conformite)
|   |
|   `-- src-tauri/                (backend Rust)
|       |-- Cargo.toml
|       |-- tauri.conf.json
|       |-- capabilities/         (permissions IPC Tauri)
|       |-- migrations/           (schemas SQL, un fichier par etape)
|       `-- src/
|           |-- lib.rs            (point d'entree, declare les commandes Tauri)
|           |-- main.rs
|           |-- api.rs            (API HTTP locale, voir §3)
|           |-- schema_version.rs (guard de migration, voir §8)
|           |-- network.rs
|           |-- identity.rs
|           |-- ppe.rs
|           |-- profilage.rs / profilage/demo.rs
|           |-- regles.rs
|           |-- catalogue.rs
|           |-- reports.rs
|           |-- fiche_analyse.rs
|           |-- declaration_soupcon.rs
|           `-- assistant/
|               `-- mod.rs, ollama.rs, prompt.rs, tools.rs
|
`-- mobile/                       Application Android (PWA)
    |-- index.html
    |-- package.json
    |-- vite.config.ts
    |-- public/                   (manifest.webmanifest, sw.js, icones)
    `-- src/
        |-- main.ts               (ecrans, navigation par fonctions)
        |-- auth.ts
        |-- data.ts               (donnees de demonstration et catalogue d'actions)
        |-- network-api.ts        (connexion optionnelle au poste, voir §3 et §10)
        |-- fiche-analyse.ts
        |-- declaration.ts
        `-- styles/app.css
```

Chaque module métier du backend Rust est **autonome** : il possède son
propre fichier SQLite, ses propres tests, et ne dépend d'aucun autre module
pour fonctionner seul. `lib.rs` est le seul endroit qui orchestre des flux
entre modules (par exemple un groupe d'identité confirmé qui doit
consolider les seuils de profilage).

## 7. Backend desktop (Rust), module par module

### 7.1 `network.rs` : graphe des relations et flux financiers

Modélise les personnes, comptes, mandats et flux d'argent sous forme de
graphe, avec une recherche de voisinage par requête SQL récursive
(`WITH RECURSIVE`, profondeur bornée). Fournit :

- `get_network` : sous-graphe autour d'une personne, jusqu'à une profondeur
donnée (comptes mules, mandataires pivots, cycles de reversement).
- `import_core_file` : importe des comptes ou des transactions depuis un
fichier Excel/CSV exporté du core banking (`CoreImportKind::Accounts` ou
`Transactions`), avec un rapport ligne par ligne des erreurs rencontrées.

### 7.2 `identity.rs` : rapprochement d'identité et sanctions/PPE

Deux moteurs qui partagent la même mécanique de comparaison pondérée :

- **Screening sanctions/PPE** : compare un client à une liste (Jaro-Winkler
et Levenshtein, tolérance aux initiales, normalisation phonétique
fon/yoruba, par exemple `ou` devient `u`, `dj` devient `j`, `ph` devient
`f`), avec passage humain obligatoire avant toute décision.
- **Rapprochement de dossiers** : détecte quand deux dossiers d'une même
Coopec pourraient être la même personne inscrite deux fois, à partir des
identifiants forts (NPI, numéro de pièce, téléphone) puis confirmation par
la distance des noms. Les fusions confirmées par un agent forment des
**groupes d'identité** (union-find), utilisés ensuite par `profilage.rs`
pour empêcher le fractionnement entre les comptes d'une même personne.

Régime légal explicite dans le code : sanctions, article 25, blocage
possible après confirmation humaine uniquement ; PPE, article 29, vigilance
renforcée, ne bloque jamais.

### 7.3 `ppe.rs` : détection PPE et propagation familiale

Porté d'un prototype Python audité en début de projet. Deux mécanismes :

- **Chemin B** : détection par la fonction déclarée du client contre les 9
catégories UMOA de personnes politiquement exposées.
- **Propagation familiale** (art. 2 pt 41 j) : un parent déclaré (rang 3),
un ascendant (rang 4, avec garde-fou d'écart d'âge de 15 ans ou plus) ou
une fratrie (rang 5) d'une PPE hérite d'un statut de vigilance renforcée,
jamais bloquant, et seulement validé après que l'origine du patrimoine a
été renseignée.

### 7.4 `profilage.rs` (et `profilage/demo.rs`) : profilage comportemental

Le module le plus dense. Pour chaque client :

1. **Baseline** apprise sur ses transactions passées (médiane, Q1, Q3,
  IQR des montants et du cumul journalier, fréquence, horaires habituels,
   villes, canaux, bénéficiaires habituels), fenêtre de baseline du mois 4
   au mois 18, fenêtre de test à partir du mois 19.
2. **Détection d'écarts** par règle de Tukey étendue (seuil égal à Q3 plus
  3 fois l'IQR), jamais par un modèle opaque.
3. **Seuils réglementaires absolus**, indépendants de la baseline (espèces
  à partir de 20 M FCFA interdites, cumul à partir de 15 M déclaratif, à
   partir de 9 M identification renforcée).
4. **Catégorisation** des nouveaux clients sans historique, à partir des
  informations d'inscription (revenu déclaré), avec bascule automatique
   vers la baseline propre dès qu'elle existe.
5. **Réévaluation de seuil** proposée, jamais appliquée seule, quand le
  comportement récent diverge durablement de la baseline d'origine, avec
   garde-fou : une fenêtre récente contenant déjà une alerte ouverte ne
   « justifie » rien.
6. **Consolidation par personne** : les groupes d'identité confirmés
  (venus de `identity.rs`) font que le cumul et le seuil s'apprécient sur
   l'ensemble des comptes d'une personne, pas dossier par dossier. Ferme le
   contournement le plus simple, fractionner ses dépôts entre deux comptes.
7. **Virements internes et externes** : un virement entre deux comptes du
  même titulaire est exclu du cumul légal (ce n'est pas de l'activité
   économique) mais reste visible comme signal comportemental. Un
   bénéficiaire externe jamais vu dans la baseline est un facteur
   contextuel.
8. **Juridictions à risque (GAFI)** : toute opération avec une contrepartie
  dans un pays des listes grise ou noire du GAFI (19 juin 2026, recopiées
   telles quelles dans le code) déclenche une vigilance renforcée, jamais un
   blocage.

`profilage/demo.rs` fournit 5 profils de démonstration, chacun choisi pour
illustrer un mécanisme différent (baseline mûre avec pic isolé, alerte
horaire, baseline trop mince, nouveau client sans historique, dérive
organique justifiant une réévaluation), plus un second dossier partagé par
une des personnes pour démontrer la consolidation.

### 7.5 `regles.rs` : règles locales définies par la Coopec

Donne à l'institution la possibilité de définir elle-même des seuils
d'alerte supplémentaires en langage naturel (« si le montant dépasse X »),
sans toucher au code : montant et période uniquement, décision prise pour
anticiper un changement réglementaire, pas pour improviser une politique de
blocage. Une règle locale **ne bloque jamais**, elle ne fait qu'ajouter une
alerte à ce que la loi impose déjà. Chaque modification crée une nouvelle
version, l'historique complet reste consultable.

### 7.6 `catalogue.rs` : catalogue de détection

Référence statique de 54 règles et 8 scénarios combinés, lisible par
l'agent comme par un auditeur. Chaque règle documente sa détection, les
données qu'elle nécessite, sa fenêtre d'observation, son niveau de risque,
son **fondement** (obligation légale avec référence d'article, ou simple
indicateur de risque interne), ses faux positifs connus, et son statut réel
(implémentée ou planifiée). Un test
(`un_fondement_legal_nest_cite_que_pour_une_obligation`) empêche
structurellement de citer un article de loi sur une règle qui n'en
transcrit pas un.

### 7.7 `reports.rs` : rapport d'alerte (PDF)

Export PDF du dossier d'une alerte (synthèse, explication, signaux
retenus, transactions, base légale, note interne), le premier des trois
générateurs PDF du projet, via `printpdf`.

### 7.8 `fiche_analyse.rs` : Fiche d'Analyse de Soupçon LBC/FT

Reproduit le formulaire papier FECECAM-BENIN (DGRC, Service Conformité et
LBC/FT). Pré-remplie depuis le dossier d'alerte, entièrement modifiable
avant export. Export PDF fidèle au gabarit, avec pagination automatique
(contrairement à `reports.rs`, ce générateur crée une vraie page
supplémentaire quand le contenu dépasse la première).

### 7.9 `declaration_soupcon.rs` : Déclaration de Soupçon (CENTIF)

Reproduit le formulaire officiel CENTIF-BENIN (article 79, loi n°2018-17).
Proposée en projet dès qu'une fiche d'analyse retient « Déclaration à la
CENTIF ». Couvre l'intégralité du formulaire papier : organisme déclarant,
personne physique déclarante, informations générales, détails de
l'opération, les **20 indices de soupçon GAFI**, identification complète
(personne physique et morale, dirigeant), relations d'affaires, personnes
et comptes impliqués, description et analyse, signature. Jamais transmise
automatiquement : seul l'export PDF matérialise le document, à charge pour
l'agent de le déposer lui-même.

### 7.10 `assistant/` : assistant IA local

Voir §11, section dédiée.

### 7.11 `api.rs` : API réseau locale

Voir §3, section dédiée.

### 7.12 `schema_version.rs` : portabilité du guard de migration

Voir §8, section dédiée.

### 7.13 `lib.rs` : point d'entrée et orchestration

Déclare l'état de chaque module (`app.manage(...)`), ouvre les bases de
données au démarrage, démarre l'API réseau locale en tâche de fond, et
expose une cinquantaine de commandes Tauri, le pont principal entre le
frontend et le backend. C'est aussi le seul endroit où deux modules se
parlent explicitement, par exemple `consolider_identites` qui lit les
groupes confirmés d'`identity.rs` pour les appliquer dans `profilage.rs`.

## 8. Bases de données

Quatre fichiers **SQLite** indépendants (`rusqlite`, mode bundled, aucune
installation système requise), stockés dans le répertoire de données de
l'application (`%APPDATA%\com.cif.vigiecoop\` sur Windows) :


| Fichier                       | Module(s)                           | Contenu principal                                                                                                          |
| ----------------------------- | ----------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| `vigie-coop-network.sqlite`   | `network.rs`                        | Personnes, comptes, mandats, flux, imports core banking                                                                    |
| `vigie-coop-identity.sqlite`  | `identity.rs` et `ppe.rs` (partagé) | Listes de sanctions/PPE, rapprochements de dossiers, groupes d'identité confirmés, détections PPE et propagation familiale |
| `vigie-coop-profilage.sqlite` | `profilage.rs`                      | Clients, transactions, baselines, catégories, alertes, réévaluations                                                       |
| `vigie-coop-regles.sqlite`    | `regles.rs`                         | Règles locales définies par la Coopec, historique des versions, alertes produites                                          |


Chaque base est versionnée par migrations SQL numérotées
(`desktop/src-tauri/migrations/001_...sql` à `013_...sql`), appliquées une
seule fois grâce à un garde-fou de version de schéma : une migration qui
reconstruit une table ne s'exécute jamais deux fois et n'efface donc jamais
des données déjà enregistrées.

### Portabilité vers un autre moteur (Postgres, MySQL)

La question se pose naturellement le jour où plusieurs agences doivent
partager une même base au lieu d'un fichier par poste. Elle mérite une
réponse précise plutôt qu'une inquiétude vague : le SQL de ce projet n'est
**pas** massivement propriétaire à SQLite. Deux idiomes concentrent toute la
dépendance réelle :

1. **Le garde-fou de version de schéma**, `PRAGMA user_version`. Centralisé
  dans `schema_version.rs` depuis cette version du projet : c'est le seul
   fichier à réécrire pour changer de moteur (sous Postgres ou MySQL, la
   même information vivrait dans une table `schema_migrations` à une seule
   ligne au lieu d'un PRAGMA).
2. `INSERT OR IGNORE`, utilisé à 8 endroits (`network.rs`,
  `identity.rs`, `ppe.rs`, `profilage.rs`, `regles.rs`) pour rejouer un jeu
   de données sans dupliquer les lignes déjà présentes. Équivalent direct
   sous Postgres : `INSERT ... ON CONFLICT DO NOTHING`. Sous MySQL :
   `INSERT IGNORE ...`. Un changement mécanique, statement par statement,
   sans logique à repenser.

Le reste des quelque 4 500 lignes de SQL du projet (`SELECT`, `JOIN`,
`WHERE`, `GROUP BY`, `WITH RECURSIVE`) est du SQL standard, déjà compatible
avec Postgres et très largement avec MySQL. Migrer reste un travail réel,
module par module, mais borné et identifié : ce n'est plus une couche
entière à deviner, mais une liste connue de huit lignes plus un fichier.

Le fichier `assistant.yaml` (même répertoire) n'est pas une base de
données : c'est la configuration de l'assistant IA (URL Ollama, modèles,
délais), au format YAML.

## 9. Frontend desktop (TypeScript)

Aucun framework : chaque écran est une fonction `render...(container)` qui
construit son HTML et branche ses événements. Navigation par un routeur
maison basé sur `location.hash` (`router.ts`). Un fichier `*-api.ts` par
domaine fait le pont vers les commandes Tauri (`profilage-api.ts`,
`identity-api.ts`, `regles-api.ts`, `assistant-api.ts`, `report-api.ts`,
`fiche-analyse-api.ts`, `declaration-soupcon-api.ts`, et les autres).

Routes principales côté agent de conformité :


| Route                                | Écran                                                                |
| ------------------------------------ | -------------------------------------------------------------------- |
| `/conformite/tableau-bord`           | Tableau de bord                                                      |
| `/alertes`                           | File des alertes (toutes sources : démo, profilage, règles)          |
| `/alerte`                            | Dossier d'une alerte, instruction, réseau, actions                   |
| `/fiche-analyse`                     | Fiche d'Analyse de Soupçon                                           |
| `/declaration-centif`                | Déclaration de Soupçon CENTIF                                        |
| `/declaration`                       | Rapport écrit motivé (article 21), distinct de la déclaration CENTIF |
| `/validation`, `/validation/dossier` | Validation des nouveaux dossiers                                     |
| `/clients`, `/client`                | Répertoire clients, fiche détaillée                                  |
| `/sanctions`                         | Écran de screening sanctions/PPE                                     |
| `/rapprochements`                    | Rapprochements d'identité                                            |
| `/profilage`                         | Liste des profils, alertes comportementales, profil détaillé         |
| `/regles`                            | Règles Coopec (langage naturel)                                      |
| `/catalogue`                         | Catalogue de détection                                               |
| `/assistant`                         | Assistant IA local                                                   |
| `/imports`                           | Import de fichiers core banking                                      |
| `/rapports`                          | Rapports                                                             |


Routes côté agent de crédit (front officer) : `/front/tableau-bord`,
`/front/membres`, `/front/membre`, `/front/historique`.

## 10. Application mobile

Application web (PWA) installable, pensée pour un Android d'entrée de
gamme et une connectivité intermittente :

- `main.ts` : file d'attente des alertes (aucun nom de client visible
avant ouverture), détail d'une alerte après ré-authentification,
dispositions à effet réel (geler des avoirs, suspendre une opération,
avec confirmation et code) et dispositions de conduite de dossier
(prendre en charge, escalader, demander un complément).
- `network-api.ts` : connexion optionnelle à l'API du poste de
conformité (§3). Une seule tentative par entrée dans la file, délai court
(1,5 seconde), et repli silencieux sur les données locales si le poste
n'est pas joignable. L'adresse du poste se renseigne une fois sur l'écran
de connexion et reste mémorisée sur le téléphone.
- `fiche-analyse.ts` : même Fiche d'Analyse que sur le poste, condensée
pour un écran de téléphone, pré-remplie, modifiable.
- `declaration.ts` : même Déclaration CENTIF, apparaît comme option dès
que la fiche retient « Déclaration à la CENTIF ».
- **Export PDF sans dépendance** : `window.print()` avec une feuille de
style dédiée (`@media print`) qui masque le formulaire et n'affiche que
le document mis en forme. La boîte de dialogue d'impression du téléphone
propose nativement « Enregistrer au format PDF ».
- **Mode hors ligne** : un Service Worker (`public/sw.js`) sert le réseau
en priorité et bascule sur le cache local si la requête échoue :
l'application s'ouvre même sans connexion. Un manifeste
(`manifest.webmanifest`) la rend installable sur l'écran d'accueil.
- **Notifications push** : le Service Worker sait afficher une notification
d'alerte sans jamais y faire figurer de nom de client ni de motif.

L'assistant IA n'existe pas côté mobile : Ollama tourne sur le poste de
l'agent de conformité, pas sur un téléphone, et aucune donnée de
conformité ne doit en sortir.

## 11. Assistant IA local

Objectif : aider l'agent de conformité à **comprendre** une alerte déjà
détectée par les moteurs déterministes ci-dessus, jamais à décider, jamais
à produire lui-même le texte d'une déclaration officielle.

- `ollama.rs` : client HTTP minimal vers l'API Ollama (`api/tags`,
`api/chat`, `api/generate` pour le préchargement). N'accepte que des URL
en boucle locale (`localhost`, `127.0.0.1`, `::1`), refus explicite de
toute adresse distante, même en configuration.
- `prompt.rs` : instructions système. Règle numéro un, répondre
précisément à la question posée, sans imposer un plan d'analyse rigide à
un simple message de politesse. N'utiliser que les faits fournis par le
backend, jamais en inventer, jamais qualifier un client de criminel,
jamais décider à la place de l'agent. Markdown autorisé dans les
réponses.
- `tools.rs` : construit le contexte métier envoyé au modèle à partir
des données réelles du dossier (profil, comptes, alerte, transactions,
statistiques, contreparties, signaux détectés, relations réseau), huit
« outils » au sens où le modèle ne voit que ce que le backend choisit de
lui donner, jamais un accès libre à la base.
- `mod.rs` : orchestration. Modèle principal `gemma3:4b`, modèle de
repli `llama3.2:3b` utilisé automatiquement si le principal échoue (non
installé, en panne, délai dépassé), un seul niveau de repli, jamais en
cascade. Préchargement en tâche de fond dès l'ouverture de l'écran
(`warm_up`), pour masquer la latence de chargement du modèle en mémoire
(mesurée à environ 114 secondes à froid sur un poste de démonstration).

Configuration par défaut dans `config/assistant.yaml`, copiée dans le
répertoire de données au premier lancement.

## 12. Fonctionnement de bout en bout

Exemple représentatif, utilisé pour la démonstration (dossier MEDJI
Constant, alerte `al-011`, schéma de comptes mules) :

1. **Détection.** Le moteur de profilage repère sept dépôts en espèces de
  mandataires distincts sur une fenêtre de quatre heures, tous sous le
   seuil réglementaire pris isolément. Une alerte est enregistrée avec son
   motif et sa base légale.
2. **Prise de connaissance.** L'agent de conformité ouvre le dossier
  (accusé de lecture horodaté, article 19). Il peut consulter le graphe
   réseau des mandataires, poser des questions à l'assistant IA local pour
   affiner sa compréhension.
3. **Fiche d'Analyse.** L'agent établit la fiche d'analyse (pré-remplie),
  coche les indicateurs de soupçon pertinents, retient un avis technique.
   S'il retient « Déclaration à la CENTIF »...
4. **Déclaration CENTIF.** ... un bouton propose d'établir la déclaration
  officielle, pré-remplie à son tour depuis le dossier et la fiche.
   L'agent relit, complète, exporte en PDF.
5. **Dépôt.** Le PDF exporté est déposé par l'agent auprès de la CENTIF par
  les moyens habituels de l'institution : rien n'est transmis
   automatiquement par l'application.

Le même parcours (étapes 3 et 4) est possible **intégralement depuis le
mobile**, pour l'agent de conformité qui n'a accès qu'à son téléphone à ce
moment-là (en tournée d'agence, en déplacement). Sur le même Wi-Fi que son
propre poste, il voit aussi apparaître l'alerte détectée à l'étape 1
directement dans sa file, via l'API décrite au §3.

## 13. Sécurité et conformité

- Authentification par rôle (`front` ou `conformite`), vérifiée côté
backend sur chaque commande sensible : le frontend seul ne suffit jamais
à autoriser une action.
- Ré-authentification obligatoire côté mobile avant d'ouvrir le détail
d'une alerte (elle nomme un client) et avant toute disposition à effet
réel.
- Conservation et traçabilité : chaque décision (lecture, prise en charge,
disposition, réévaluation de seuil, fusion d'identité) est horodatée et
attribuée à un acteur nommé.
- Aucune information de conformité ne quitte le réseau de l'institution :
pas d'appel externe, l'assistant IA est strictement local, l'API réseau
ne dépasse jamais le Wi-Fi de l'agence.
- Export PDF réservé au rôle conformité, vérifié côté Rust, pas seulement
côté interface.

## 14. Tests

Suite de tests Rust (`cargo test`, exécutée depuis `desktop/src-tauri`) :
**66 tests**, couvrant notamment le rapprochement de noms, la détection PPE
et la propagation familiale, le profilage comportemental (baselines,
consolidation, virements internes, juridictions à risque, résistance à la
dérive de migration), les règles locales, la cohérence du catalogue de
détection, la portabilité du garde-fou de version de schéma, et la
génération réelle des trois PDF (vérification de l'en-tête `%PDF-` sur un
fichier effectivement écrit sur disque, pas seulement d'une compilation
réussie).

```bash
cd desktop/src-tauri
cargo test
```

Côté frontend, `npx tsc --noEmit` (depuis `desktop/` ou `mobile/`) vérifie
la cohérence des types TypeScript.

## 15. Limites connues et travaux futurs

- **Modèle mono-utilisateur.** Chaque base est protégée par un verrou
(`Mutex<Connection>`) pensé pour un seul agent à la fois, pas pour des
accès concurrents. L'API réseau (§3) lit sans écrire, ce qui limite le
risque de conflit, mais ne remplace pas un vrai serveur multi-agents.
- **API réseau en lecture seule.** Les actions qui engagent l'institution  
(prise en charge, gel d'avoirs, export de documents) restent des  
commandes Tauri sur le poste de conformité. Les étendre à l'API réseau  
suit le patron déjà en place (§3, §7.11), mais n'est pas fait.

---

