# VIGIE-Coop : documentation technique et fonctionnelle

Outil de lutte contre le blanchiment de capitaux et le financement du
terrorisme (LBC/FT) pour les coopératives d'épargne et de crédit (Coopec),
réalisé pour le hackathon CIF DigiCoop-WA+ 2026.

Ce document décrit l'ensemble de la solution : ce qu'elle fait, comment elle
est construite, comment la faire tourner, et comment chaque brique
fonctionne, du plus petit module jusqu'à l'architecture globale. Il
s'adresse à quiconque reprend le projet sans avoir participé à sa
construction, y compris pour l'évaluer.

**Note de lecture.** Ce document a été relu de façon critique le 19
septembre 2026 : plusieurs sections ont été corrigées pour ne plus promettre
ce que l'architecture actuelle ne permet pas encore. Là où un point dépend
du code plutôt que d'un choix déjà tranché, il est formulé comme tel
plutôt que comme un fait acquis. Voir le [§19, points ouverts et travaux
futurs](#19-limites-connues-et-travaux-futurs), qui recense tout ce qui
reste à construire ou à vérifier.

---

## Table des matières

0. [Démarrage rapide](#0-démarrage-rapide)
1. [Vue d'ensemble](#1-vue-densemble)
2. [Principes de conception](#2-principes-de-conception)
3. [Architecture générale](#3-architecture-générale)
4. [Stack technique](#4-stack-technique)
5. [Environnement et installation](#5-environnement-et-installation)
6. [Structure des dossiers](#6-structure-des-dossiers)
7. [Backend desktop (Rust), module par module](#7-backend-desktop-rust-module-par-module)
8. [Bases de données](#8-bases-de-données)
9. [Frontend desktop (TypeScript)](#9-frontend-desktop-typescript)
10. [Application mobile : ce qu'elle permet réellement](#10-application-mobile--ce-quelle-permet-réellement)
11. [Assistant IA local](#11-assistant-ia-local)
12. [Fonctionnement de bout en bout](#12-fonctionnement-de-bout-en-bout)
13. [Sécurité](#13-sécurité)
14. [Références légales citées dans le code](#14-références-légales-citées-dans-le-code)
15. [Tests](#15-tests)
16. [Données d'entrée et jeu de démonstration](#16-données-dentrée-et-jeu-de-démonstration)
17. [Périmètre géographique](#17-périmètre-géographique)
18. [Glossaire, équipe et licences](#18-glossaire-équipe-et-licences)
19. [Limites connues et travaux futurs](#19-limites-connues-et-travaux-futurs)

---

## 0. Démarrage rapide

Ce projet n'a pas encore d'installateur prêt à l'emploi (voir §19) : tester
la solution suppose de compiler depuis les sources. Les étapes ci-dessous
suffisent sur un poste vierge **Windows 10/11** ou **Linux Ubuntu/Debian**
(macOS : mêmes scripts que Linux, non testé par l'équipe). Le détail des
prérequis, des paquets et du dépannage est au §5.

Trois scripts, dans `scripts/`, encadrent le lancement :

| Script | Windows (PowerShell) | Linux / macOS (bash) |
|---|---|---|
| Vérifier les prérequis, **sans rien installer** | `scripts\verifier-prerequis.ps1` | `scripts/verifier-prerequis.sh` |
| Vérifier, puis `npm ci` et `npm run tauri dev` dans `desktop/` | `scripts\demarrer-desktop.ps1` | `scripts/demarrer-desktop.sh` |
| Vérifier, puis `npm ci` et `npm run dev` dans `mobile/` | `scripts\demarrer-mobile.ps1` | `scripts/demarrer-mobile.sh` |

Le script de vérification affiche pour chaque élément `[OK]`, `[MANQUANT]`
(obligatoire, bloque le lancement) ou `[ATTENTION]` (optionnel), et pour
chaque manque **la commande d'installation suggérée, qu'il n'exécute
jamais** : c'est à vous de la lancer.

**Étapes**, depuis la racine du dépôt cloné :

1. Vérifier le poste :

   ```powershell
   # Windows (PowerShell)
   powershell -ExecutionPolicy Bypass -File scripts\verifier-prerequis.ps1
   ```

   ```bash
   # Linux / macOS
   bash scripts/verifier-prerequis.sh
   ```

2. Installer ce qui est signalé `[MANQUANT]` en suivant les commandes
   affichées (liste complète au §5), **rouvrir le terminal** pour que le
   `PATH` soit à jour, puis relancer l'étape 1 jusqu'à n'avoir plus aucun
   `[MANQUANT]`.

3. Lancer le desktop :

   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\demarrer-desktop.ps1
   ```

   ```bash
   bash scripts/demarrer-desktop.sh
   ```

   **La première compilation est longue : compter de l'ordre de 5 à
   15 minutes** sur un poste quatre cœurs / 8 Go (davantage sur un double
   cœur), le temps de télécharger et compiler plusieurs centaines de crates
   Rust. Le terminal défile sans interruption : ce n'est pas un blocage. La
   fenêtre VIGIE-Coop s'ouvre seule à la fin. Les lancements suivants sont
   incrémentaux (quelques secondes à une minute). Laisser ce terminal
   ouvert : le fermer arrête l'application.

4. Se connecter avec un compte de démonstration. Les identifiants et mots
   de passe sont dans [`desktop/IDENTIFIANTS_DEMO.md`](desktop/IDENTIFIANTS_DEMO.md)
   (un compte front officer, un compte agent de conformité).

5. *(Optionnel)* Lancer le mobile, dans un **second** terminal :

   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\demarrer-mobile.ps1
   ```

   ```bash
   bash scripts/demarrer-mobile.sh
   ```

   puis ouvrir `http://localhost:1421`, ou depuis un téléphone sur le même
   Wi-Fi l'adresse `Network:` affichée par Vite.

6. *(Optionnel)* Appairer le mobile au desktop. Par défaut, l'API du
   desktop n'écoute que sur `127.0.0.1` : le téléphone ne peut pas la
   joindre. Pour la démonstration mobile, **démarrer le desktop avec
   `VIGIE_API_RESEAU=1`** (§3) :

   ```bash
   VIGIE_API_RESEAU=1 bash scripts/demarrer-desktop.sh
   ```

   ```powershell
   $env:VIGIE_API_RESEAU = "1"; powershell -ExecutionPolicy Bypass -File scripts\demarrer-desktop.ps1
   ```

   Le terminal affiche alors `API réseau : écoute sur 0.0.0.0:4737 (toutes
   les interfaces, ...)`. Au démarrage, le terminal du desktop affiche aussi
   la ligne
   `API réseau : jeton d'appairage dans <chemin>/api-token.txt`. Le jeton
   est le contenu de ce fichier (le chemin seul est affiché, pas le jeton) :

   | Système | Fichier du jeton |
   |---|---|
   | Windows | `%APPDATA%\com.cif.vigiecoop\api-token.txt` |
   | Linux | `~/.local/share/com.cif.vigiecoop/api-token.txt` |
   | macOS | `~/Library/Application Support/com.cif.vigiecoop/api-token.txt` |

   Dans le mobile, bouton « Poste de conformité » de la file d'attente :
   renseigner `http://<IP du poste desktop>:4737` et ce jeton (§3, §10).

7. *(Optionnel)* Assistant IA : installer Ollama et les deux modèles (§5,
   « Installer l'assistant IA »). Sans lui, tout fonctionne sauf l'écran
   Assistant.

En cas d'erreur (port occupé, version de Node refusée, WebView2 absent,
bibliothèque `webkit2gtk` introuvable...), voir §5, « Dépannage des erreurs
fréquentes ».

Lancement manuel équivalent, sans les scripts (une fois les prérequis en
place) :

```bash
cd desktop
npm ci
npm run tauri dev
```

**Scénario de démonstration en cinq minutes** (dossier MEDJI Constant,
schéma de comptes mules, détaillé au §12) :

1. Se connecter en `conformite.dantokpa`, ouvrir l'onglet **Alertes**.
2. Ouvrir l'alerte MEDJI Constant (`al-011`) : sept dépôts de mandataires
   distincts sur quatre heures, chacun sous le seuil pris isolément.
3. Depuis le dossier, ouvrir **Fiche d'Analyse de Soupçon**, déjà
   pré-remplie ; cocher les indicateurs pertinents, retenir l'avis
   « Déclaration à la CENTIF ».
4. Un bouton propose alors d'établir la **Déclaration de Soupçon CENTIF**,
   pré-remplie à son tour ; exporter en PDF.
5. Sur l'onglet **Profilage**, ouvrir le même client pour voir sa baseline
   comportementale (montants, horaires, villes habituelles) et l'alerte de
   cumul consolidé sur ses deux comptes.

**Démonstration avec le vrai moteur.** L'alerte `al-011` ci-dessus est
scénarisée (écrite dans `desktop/src/data/mock.ts`). Pour montrer une
alerte MEDJI réellement produite par le moteur de profilage :

1. Onglet **Import données** : importer `docs/exemples/medji_comptes.csv`
   dans « Nouveaux comptes », puis `docs/exemples/medji_transactions.csv`
   dans « Transactions de la journée ». Le second import doit indiquer
   25 opérations transmises au profilage et 6 nouvelles alertes de profil.
2. Onglet **Profilage** : ouvrir **MEDJI Constant** (compte `CF-914900`) :
   baseline établie sur 15 mois d'historique, seuil de 365 000 FCFA par
   opération, et alertes « Cumul journalier hors baseline » sur les sept
   dépôts du 18/09/2026, tous sous ce seuil pris isolément (1 595 000 FCFA
   cumulés).
3. Onglet **Alertes** : les mêmes alertes figurent dans la file (source
   profilage), à côté de `al-011`. Différence à annoncer : le moteur ne
   connaît pas les mandataires (non importés), son motif est le cumul du
   jour rapporté à la baseline, pas « dépôts de mandataires distincts ».

Détails et calcul : `docs/IMPORT_CORE_BANKING.md` §6.1.

Note de présentation du projet : `Note_presentation_projet.pdf`, à la
racine du dépôt.

## 1. Vue d'ensemble

VIGIE-Coop détecte, explique et documente les opérations suspectes dans une
Coopec, pour deux utilisateurs :

- **L'agent de conformité**, sur son ordinateur Windows (application
  desktop) et, dans une mesure plus restreinte que ce que les versions
  précédentes de ce document laissaient entendre (voir §10), sur son
  téléphone Android (application mobile). Il consulte les alertes,
  rapproche les identités, instruit les dossiers, établit les fiches
  d'analyse et les déclarations à la CENTIF, discute avec un assistant IA
  local pour mieux comprendre un signal.
- **Le front officer**, sur le même poste desktop (écrans `/front/...`) :
  il n'instruit aucune alerte. Son rôle est en amont, compléter le dossier
  d'un client avant que celui-ci ne soit transmis à la conformité (pièces
  d'identité manquantes, mandataires non renseignés, informations
  incomplètes), jusqu'à ce que le dossier soit assez complet pour être
  validé. Ce rôle n'existe que sur desktop, jamais sur mobile.

Les deux applications (desktop et mobile) fonctionnent chacune de manière
autonome et hors ligne, avec des portées différentes : voir précisément
§3 pour l'architecture et §10 pour ce que le mobile peut et ne peut pas
faire selon qu'il est ou non sur le Wi-Fi du poste.

## 2. Principes de conception

Ces choix reviennent dans tout le code et expliquent pourquoi certaines
décisions ont été prises :

- **Jamais de blocage automatique.** Le système alerte, il ne bloque rien
  seul. Toute mesure à effet réel (geler des avoirs, suspendre une
  opération) exige une confirmation humaine et une ré-authentification.
- **Explicabilité totale.** Chaque alerte cite les faits qui l'ont produite.
  Aucun score opaque, aucun modèle boîte noire dans la détection : les
  seuils reposent sur une règle statistique lisible (clôture de Tukey, voir
  §7.4), pas un réseau de neurones.
- **Séparation stricte obligation légale et indicateur de risque.** Le
  catalogue de détection (§7.6) marque explicitement quelles règles
  transcrivent un article de loi et lesquelles sont des heuristiques
  internes. La confusion entre les deux est une faute de conformité.
  Aujourd'hui, sur 54 règles cataloguées : 9 implémentées, 17 partielles,
  27 planifiées, 1 hors périmètre (détail au §7.6).
- **Un module, une base, aucune lecture croisée directe.** Chaque moteur
  métier (identité, profilage, règles, réseau) possède son propre fichier
  SQLite ; `ppe.rs` fait exception et partage la base d'`identity.rs`, les
  deux moteurs y étant historiquement liés (voir §8). Les échanges entre
  modules passent par des fonctions explicites dans `lib.rs`, jamais par
  une jointure SQL inter-fichiers.
- **Aucune donnée réelle.** Tous les clients, comptes et numéros de pièce
  utilisés dans les jeux de démonstration sont fictifs (détail au §16).
- **Local d'abord.** Aucun appel réseau ne sort de l'agence : l'assistant IA
  reste en boucle locale sur le poste, et l'API décrite au §3 ne quitte pas
  le réseau Wi-Fi de l'institution. Ce dernier point dépend cependant de la
  configuration réseau de l'agence, pas seulement du code : voir §13.

## 3. Architecture générale

```mermaid
flowchart TB
    subgraph Poste["Poste de l'agent de conformité (Windows)"]
        FE["Frontend TypeScript<br/>(WebView Tauri)"]
        BE["Backend Rust<br/>(commandes Tauri)"]
        FE <--> BE
        BE --> DB[("4 bases SQLite<br/>réseau, identité,<br/>profilage, règles")]
        BE --> OLLAMA["Ollama local<br/>gemma3:4b / llama3.2:3b"]
        BE --> API["API réseau<br/>port 4737, jeton requis<br/>sanctions uniquement"]
    end
    API -- "Wi-Fi de l'agence, ou exposition<br/>Internet choisie par l'institution" --> PWA
    subgraph Mobile["Téléphone de l'agent de conformité<br/>(où qu'il se trouve)"]
        PWA["Application web (PWA)<br/>TypeScript, Service Worker"]
    end
```

**L'API réseau** (`desktop/src-tauri/src/api.rs`) est un serveur Axum
lancé automatiquement au démarrage du desktop, sur le port `4737`. Elle
n'ajoute aucune logique propre : chaque route appelle directement les mêmes
fonctions déjà utilisées par les commandes Tauri (`IdentityState`), pour ne
jamais faire vivre deux versions de la même règle métier.

**Portée volontairement restreinte aux sanctions.** Sur les trois familles
d'alertes du projet (sanctions/PPE, profilage comportemental, règles
locales), seules les correspondances de **sanctions** encore en attente de
décision sont exposées. C'est un choix, pas un oubli : c'est la seule
catégorie dont le délai de traitement (gel « sans délai », Instruction
001-03-2025 art. 6 al. 3, défini à 24 h) justifie de suivre l'agent hors de
l'agence. Chaque catégorie supplémentaire exposée fait sortir davantage de
données de conformité de l'agence ; le profilage comportemental et les
règles locales, moins urgents, restent délibérément absents de l'API.

**Portée réseau.** Par défaut, le serveur n'écoute que sur la boucle
locale (`127.0.0.1:4737`) : il n'est joignable que depuis le poste
lui-même, rien ne sort de la machine sans décision explicite. Pour que le
mobile le joigne sur le Wi-Fi de l'agence, démarrer le desktop avec la
variable d'environnement `VIGIE_API_RESEAU` à `1`, `true` ou `oui` : il
écoute alors sur toutes les interfaces (`0.0.0.0:4737`). Le terminal du
desktop indique au démarrage l'adresse d'écoute retenue. Pour que l'agent reçoive ces alertes **où qu'il se
trouve**, tant que les deux appareils ont accès l'un à l'autre, il faut en
plus que l'institution expose ce port au delà de son réseau local : ce
n'est pas quelque chose que le code fait pour vous, c'est un choix
d'infrastructure (tunnel chiffré, VPN vers le poste, ou redirection de port
derrière un reverse proxy TLS), pris et sécurisé par l'institution. Le
mobile, lui, se contente d'appeler l'adresse qu'on lui donne, locale ou
distante (`network-api.ts`) ; voir §10 et §13 pour ce que cela implique en
sécurité.

Que le réseau soit local ou étendu, **toute machine qui atteint le port
peut techniquement essayer d'appeler l'API** : c'est pourquoi chaque
requête doit porter un jeton d'appairage (en-tête `x-vigie-token`), généré
au premier démarrage et conservé dans `<répertoire de données>/api-token.txt`
(mode `0600` sous Linux et macOS). Il se renouvelle sans redémarrage depuis
l'écran Import core banking, encart « Application mobile » (bouton
« Renouveler le jeton », rôle conformité, action inscrite au journal
d'audit sans la valeur du jeton). Le jeton lui-même n'est jamais affiché : les journaux du desktop indiquent
seulement, au démarrage, le chemin du fichier qui le contient. Seule la route
`/api/sanctions` exige ce jeton (sans lui : `401 Unauthorized`) ;
`/api/sante` reste publique, et une route inconnue renvoie `404 Not Found`. Voir §13 pour ce
que ce mécanisme couvre et ne couvre pas, en particulier si l'API est
exposée sur Internet.

Routes actuellement exposées, toutes en lecture seule :

| Route | Authentification | Contenu |
|---|---|---|
| `GET /api/sante` | aucune | Vérification de disponibilité |
| `GET /api/sanctions` | jeton requis | Correspondances de sanctions en attente de décision (PPE exclu, voir plus haut) |

**Ce que cette API n'expose pas** : le profilage comportemental, les règles
locales, la fiche client complète et le graphe réseau. Étendre l'API à ces
modules, ou à l'écriture, suit le même patron pour chaque nouvelle route :
une fonction qui appelle l'état déjà managé par Tauri, rien de plus, mais
chaque extension doit être pesée au regard de ce qu'elle fait sortir de
l'agence.

## 4. Stack technique

### Desktop

| Couche | Techno | Rôle |
|---|---|---|
| Shell natif | **Tauri 2** | Fenêtre native Windows, pont IPC frontend/backend |
| Backend | **Rust** (édition 2021) | Toute la logique métier, l'accès aux données, la génération de PDF |
| API réseau | **Axum** + **Tokio** + **Tower-HTTP** | Sert les correspondances de sanctions au mobile de l'agent, en local ou à distance selon l'exposition choisie, voir §3 |
| Frontend | **TypeScript**, sans framework | Interface, un fichier par écran, routeur maison basé sur `location.hash` |
| Build frontend | **Vite 8** | Serveur de dev et bundler |
| Base de données | **SQLite** via `rusqlite` (mode `bundled`, aucune install système requise) | 4 fichiers indépendants (détail au §8) |
| PDF | `printpdf` (Rust) | Fiche d'analyse, déclaration CENTIF, rapport d'alerte, générés en interne, sans dépendance externe |
| IA locale | **Ollama** (processus externe) via `reqwest` | Explication et discussion sur une alerte, jamais la détection elle-même |
| Import de fichiers | `calamine` (Excel), `csv` | Import des comptes et transactions du core banking |

Dépendances Rust principales (`desktop/src-tauri/Cargo.toml`) : `tauri`,
`rusqlite`, `strsim` (Jaro-Winkler et Levenshtein), `reqwest` (rustls, sans
OpenSSL), `axum`, `tokio`, `tower-http`, `serde`/`serde_json`/`serde_yaml`,
`uuid`, `chrono`, `calamine`, `csv`, `printpdf`.

`tauri-plugin-sql` a été retiré (il figurait dans les dépendances sans
qu'aucun code n'y fasse appel, alors que sa permission par défaut aurait
laissé le frontend exécuter du SQL directement, en contournant les
contrôles de rôle côté Rust). Toute donnée transite désormais uniquement
par les commandes Tauri ou par l'API décrite au §3.

### Mobile

| Couche | Techno | Rôle |
|---|---|---|
| Frontend | **TypeScript**, sans framework | Même philosophie que le desktop : un fichier par écran |
| Build | **Vite 5** | Serveur de dev et bundler |
| Distribution | **PWA** (Progressive Web App) | Voir §10 pour les conditions réelles d'installation et de fonctionnement hors ligne |
| Export de documents | `window.print()` du navigateur | Aucune librairie PDF : la boîte de dialogue d'impression propose « Enregistrer au format PDF » nativement |
| Connexion au poste | `fetch` natif, jeton d'appairage, délai court et repli explicite | Voir §3 et §10 |

Aucune dépendance de production côté mobile : uniquement `typescript` et
`vite` en dépendances de développement. C'est volontaire : l'agent de
conformité en déplacement paie sa connexion, l'application doit rester
légère.

## 5. Environnement et installation

### Prérequis

| Outil | Version requise | Pourquoi |
|---|---|---|
| **Node.js** (avec `npm`) | 20.19+ ou 22.12+ pour le desktop (Vite 8 refuse une version antérieure, **et refuse aussi la 21.x**) ; 18+ suffit pour le mobile seul (Vite 5) | `npm`, Vite, TypeScript |
| **Rust** (rustup) | toolchain stable, 1.77.2 au minimum (exigence de Tauri 2) ; sous Windows, la variante MSVC (`stable-msvc`) | Compilation du backend Tauri |
| **Tauri CLI** | via `@tauri-apps/cli` (installé par `npm ci`) | Lance et empaquette l'application desktop |
| **Dépendances système Tauri 2** | voir ci-dessous, selon le système | WebView et compilation native |
| **Ollama** | dernière version | Assistant IA local (optionnel, le reste de l'app fonctionne sans) |
| **Windows 10/11** ou **Linux** (Ubuntu 22.04+, Debian 12+) | à jour, 64 bits | Systèmes du desktop vérifiés par les scripts ; macOS possible mais non testé |
| **Navigateur Android récent** | Chrome de préférence | Cible de l'application mobile, aucune install native requise |

`scripts/verifier-prerequis.sh` (Linux, macOS) et
`scripts\verifier-prerequis.ps1` (Windows) contrôlent tout ce tableau, plus
les ports et l'espace disque, sans rien installer (§0). Options : `--desktop`
/ `--mobile` en bash, `-Mode desktop` / `-Mode mobile` en PowerShell, pour
ne vérifier que ce qu'exige une seule des deux applications. Code de sortie
non nul si un prérequis obligatoire manque.

#### Windows 10 / 11

À installer, dans cet ordre, puis **rouvrir le terminal** :

1. **Build Tools Visual Studio**, composant « Développement Desktop en
   C++ » (outils de génération C++ MSVC et SDK Windows), norme pour tout
   projet Tauri/Rust sous Windows :

   ```powershell
   winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   ```

2. **WebView2 Runtime** : déjà présent sur un Windows 10/11 à jour. Sinon :
   `winget install Microsoft.EdgeWebView2Runtime`.
3. **Rust** : `winget install Rustlang.Rustup` (ou https://rustup.rs), puis
   `rustup default stable-msvc`.
4. **Node.js** LTS 22 : `winget install OpenJS.NodeJS.LTS` (ou
   https://nodejs.org).

Les scripts `.ps1` se lancent avec
`powershell -ExecutionPolicy Bypass -File scripts\<script>.ps1` : la
politique d'exécution par défaut de Windows bloque sinon les scripts non
signés. Cette option ne vaut que pour la commande lancée et ne modifie pas
la configuration du poste.

#### Linux Ubuntu / Debian

Paquets système exigés par Tauri 2 (WebKitGTK 4.1, présent à partir
d'Ubuntu 22.04 et Debian 12) :

```bash
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev pkg-config
```

Puis Rust et Node.js :

```bash
# Rust (toolchain stable), puis rouvrir le terminal
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Node.js 22 via nvm (le paquet apt « nodejs » est souvent trop ancien)
# installer nvm : https://github.com/nvm-sh/nvm, puis :
nvm install 22
```

Autres distributions (Fedora, Arch, openSUSE) : le script de vérification
détecte la distribution et affiche la commande adaptée ; liste de référence
sur https://v2.tauri.app/start/prerequisites/.

### Capacités minimales du poste

| Usage | CPU | RAM | Disque libre |
|---|---|---|---|
| Faire tourner l'exécutable déjà compilé, sans l'assistant IA | Double cœur, architecture x64 | 4 Go | 500 Mo |
| Compiler le projet depuis les sources (développement) | Quadruple cœur conseillé | 8 Go | 8 Go (mesuré : 7,5 Go pour `target/debug`, 120 Mo pour les `node_modules` des deux applications) |
| Avec l'assistant IA local activé (Ollama) | Identique, la génération reste sur CPU | 8 Go supplémentaires recommandés (16 Go au total conseillés) | 6 Go de plus pour les deux modèles |

Windows 10 ou 11 en 64 bits avec WebView2, ou Linux 64 bits avec
WebKitGTK 4.1. Aucune carte graphique dédiée n'est nécessaire : l'interface
est une simple page web locale, et l'assistant IA tourne sur le CPU.

### Ports utilisés

| Port | Qui l'ouvre | Fichier | Si le port est déjà pris |
|---|---|---|---|
| `1420` | serveur Vite du desktop | `desktop/vite.config.ts` (`strictPort: true`), `desktop/src-tauri/tauri.conf.json` (`devUrl`) | **échec du lancement** du desktop |
| `1421` | serveur Vite du mobile | `mobile/package.json` (`vite --port 1421`), `mobile/vite.config.ts` | Vite prend le port libre suivant (1422...) et l'affiche |
| `1421` | HMR du desktop, **uniquement si la variable `TAURI_DEV_HOST` est définie** | `desktop/vite.config.ts` (`hmr.port`) | conflit avec le mobile, voir ci-dessous |
| `4737` | API réseau du desktop, consommée par le mobile | `desktop/src-tauri/src/api.rs` (`PORT`) | le desktop démarre, mais sans API (message `API réseau locale indisponible` dans le terminal) |

**Conflit possible sur le port 1421.** `desktop/vite.config.ts` ouvre un
canal HMR sur `1421` dès que `TAURI_DEV_HOST` est défini (cas de `tauri
android dev` / `tauri ios dev`, ou d'une variable laissée dans
l'environnement), alors que `mobile/package.json` et `mobile/vite.config.ts`
servent le mobile sur ce même port. Lancés ensemble, le second arrivé ne
démarre pas ou bascule sur un autre port. En usage normal (variable non
définie, cas des scripts), il n'y a pas de conflit ; le script de
vérification signale la situation si la variable est présente. Correction
durable à prévoir : déplacer l'un des deux ports (par exemple le mobile sur
`1430`).

### Installer et lancer le desktop

Par script (recommandé, §0) : `scripts/demarrer-desktop.sh` ou
`scripts\demarrer-desktop.ps1`. À la main :

```bash
cd desktop
npm ci                   # dépendances à l'identique de package-lock.json,
                          # y compris la CLI Tauri
npm run tauri dev        # compile le backend Rust ET lance le frontend Vite,
                          # ouvre automatiquement la fenêtre native
```

Premier lancement : la compilation Rust complète prend de l'ordre de 5 à
15 minutes (plusieurs centaines de crates, davantage sur un double cœur).
Les lancements suivants sont incrémentaux et rapides.

Build de production :

```bash
npm run tauri build      # produit un exécutable installable dans
                          # src-tauri/target/release/bundle/
```

`tauri.conf.json` ne déclare que la cible `nsis` (installateur Windows).
Sous Linux, demander explicitement un format natif, par exemple
`npm run tauri build -- --bundles deb` (ou `appimage`).

### Installer et lancer le mobile

Par script : `scripts/demarrer-mobile.sh` ou `scripts\demarrer-mobile.ps1`.
À la main :

```bash
cd mobile
npm ci
npm run dev               # serveur Vite sur http://localhost:1421
```

Ouvrir cette URL dans un navigateur, ou depuis un téléphone Android sur le
même réseau, via l'adresse IP locale affichée par Vite (ligne `Network:`).
Pour recevoir les correspondances de sanctions du poste de conformité,
démarrer ce poste avec `VIGIE_API_RESEAU=1` (sinon son API n'écoute que sur
`127.0.0.1`, §3), puis renseigner son adresse (`http://<IP du poste>:4737`) et le jeton
d'appairage via le bouton « Poste de conformité » de la file d'attente. Le
terminal du desktop affiche au démarrage **le chemin** du fichier qui
contient ce jeton (`api-token.txt`, emplacements par système au §0, étape
6). L'adresse peut être locale (Wi-Fi de l'agence) ou distante si
l'institution a choisi d'exposer le port au delà de son réseau, voir §3 et
§10. Le pare-feu du poste desktop doit autoriser les connexions entrantes
sur `4737` (Windows le demande au premier lancement).

Build statique déployable sur n'importe quel hébergeur simple :

```bash
npm run build              # produit mobile/dist/, à servir tel quel
```

Servir ce build sur `localhost` ou en HTTPS est nécessaire pour que le
Service Worker et l'installation en PWA fonctionnent réellement, voir §10.

### Comptes individuels sur une base centrale (test)

Par défaut, le mobile démarre en mode démonstration : un seul compte d'agent
de conformité, mot de passe `demo`, données locales. Relié à la base centrale
de test (`central/README.md`), il demande un identifiant et un mot de passe
propres à chaque personne, vérifiés par le serveur, et ouvre les écrans du
rôle du compte :

- **front officer** : dossiers membres à compléter puis à transmettre à la
  conformité (`mobile/src/dossiers.ts`) ; aucune alerte ne lui est visible ;
- **agent de conformité** : file d'alertes commune à tous les agents,
  dispositions attribuées à leur auteur, validation ou renvoi des dossiers
  transmis.

La liaison (`mobile/src/central.ts`) n'utilise que l'adresse du projet et sa
clé publique, saisies sur le téléphone (« Réglages de la base centrale ») ou
fournies à la construction (`mobile/.env.example`). Les droits de chaque rôle
sont imposés par la base (`central/schema.sql`), et chaque acte est inscrit
dans un journal en ajout seul avec son auteur, son rôle et son agence.

Le **desktop** accepte les mêmes comptes (`desktop/src-tauri/src/central.rs`) :
mot de passe puis code à 6 chiffres vérifiés par la base centrale, rôle et
rattachement lus dans la base. La session s'ouvre ensuite au même point de
contrôle que les comptes locaux (`auth.rs`). Les écrans affichent alors les
données communes avec les téléphones (`desktop/src/views/central/`) : alertes,
dossiers, clients, pièces ; et le moteur de profilage analyse les opérations de
la base centrale, puis dépose ses alertes dans la file commune
(`synchro_centrale.rs`, `central/README.md`). Sans Internet, les comptes locaux du poste restent
utilisables (bouton « Pas d'Internet ? Compte local du poste »). Adresse et
clé publique : variables `VIGIE_CENTRAL_URL` et `VIGIE_CENTRAL_CLE`, fichier
`central.json` du répertoire de données (`{"url": "…", "cle": "…"}`), ou
valeurs inscrites à la construction de l'installateur.

### Construire l'APK Android

La même application est empaquetée en APK par Capacitor (`mobile/android/`,
`mobile/capacitor.config.json`). L'APK est construit par GitHub Actions
(`.github/workflows/apk-android.yml`) à chaque push sur `integration/**`,
`release/**` et sur les tags `v*` : il se télécharge dans l'onglet Actions,
exécution « APK Android », rubrique Artifacts. Aucun outil Android n'est
nécessaire sur le poste de développement pour cela.

Pour le construire à la main, il faut en plus le JDK 21 et le SDK Android
(plateforme 36) :

```bash
cd mobile
npm ci
npm run android:sync       # tsc, vite build, copie dans mobile/android
cd android
./gradlew assembleDebug    # app/build/outputs/apk/debug/app-debug.apk
```

Installation sur le téléphone : copier l'APK, l'ouvrir, autoriser
l'installation depuis cette source. C'est une construction « debug », signée
par une clé de test : pour installer une version plus récente, désinstaller
d'abord la précédente.

Dans l'APK, l'export PDF passe par un petit plugin natif
(`ImpressionPlugin.java`, appelé depuis `mobile/src/natif.ts`), parce que
`window.print()` ne fait rien dans la WebView d'une application Android. Le
Service Worker n'y est pas enregistré : les fichiers sont dans le paquet.

### Installer l'assistant IA (optionnel)

```bash
# 1. Installer Ollama : https://ollama.com
#    Windows : winget install Ollama.Ollama
#    Linux   : curl -fsSL https://ollama.com/install.sh | sh
# 2. Télécharger les deux modèles utilisés par l'application
ollama pull gemma3:4b        # modèle principal
ollama pull llama3.2:3b      # modèle de repli, utilisé si le principal échoue
# 3. Vérifier que l'API répond (PowerShell Windows : curl.exe, pas l'alias curl)
curl.exe http://localhost:11434/api/tags
```

Les noms des modèles viennent de `config/assistant.yaml` (`model` et
`fallback_model`) ; le script de vérification les lit dans ce fichier et
signale ceux qui ne sont pas téléchargés.

Sous PowerShell (celui livré avec Windows), `curl` est un alias
d'`Invoke-WebRequest` et n'accepte pas la même syntaxe que le vrai `curl` :
utiliser `curl.exe` explicitement, ou `Invoke-WebRequest`. Sous Linux,
`curl http://localhost:11434/api/tags`.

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

### Dépannage des erreurs fréquentes

| Symptôme | Cause | Solution |
|---|---|---|
| `Port 1420 is already in use` | une session précédente de `tauri dev` (ou un autre Vite) tourne encore | fermer l'ancien terminal ; sinon identifier le processus : Windows `Get-NetTCPConnection -LocalPort 1420 -State Listen` puis `Stop-Process -Id <PID>` ; Linux `ss -tlnp 'sport = :1420'` puis `kill <PID>` |
| `API réseau locale indisponible : ...` dans le terminal du desktop | port `4737` déjà pris (souvent une autre instance de VIGIE-Coop) | même méthode que ci-dessus sur `4737` ; l'application reste utilisable, seul l'appairage mobile est indisponible |
| Le mobile s'ouvre sur `1422` au lieu de `1421` | `1421` occupé (autre Vite, ou HMR du desktop avec `TAURI_DEV_HOST`) | voir « Conflit possible sur le port 1421 » ci-dessus |
| `Vite requires Node.js version 20.19+ or 22.12+` | Node trop ancien, ou Node 21 | installer Node 22 LTS (Windows : `winget install OpenJS.NodeJS.LTS` ; Linux : `nvm install 22`), rouvrir le terminal, vérifier avec `node -v` |
| `npm ci` échoue (`EBADENGINE`, lockfile) | même cause, ou `node_modules` d'une autre version de Node | corriger la version de Node puis relancer le script (`npm ci` repart de zéro) |
| `node`, `npm` ou `cargo` « n'est pas reconnu » / `command not found` | terminal ouvert avant l'installation | fermer et rouvrir le terminal (le `PATH` n'est relu qu'à l'ouverture) |
| Windows : `linker 'link.exe' not found` | Build Tools C++ absents, ou Rust en toolchain GNU | installer les Build Tools (§5, Windows, étape 1), puis `rustup default stable-msvc` |
| Windows : la fenêtre ne s'ouvre pas, erreur mentionnant WebView2 | runtime WebView2 absent ou désinstallé | `winget install Microsoft.EdgeWebView2Runtime`, ou l'installateur Evergreen sur https://developer.microsoft.com/microsoft-edge/webview2/ |
| Windows : `l'exécution de scripts est désactivée sur ce système` | politique d'exécution PowerShell | lancer avec `powershell -ExecutionPolicy Bypass -File scripts\<script>.ps1` |
| Linux : `The system library 'webkit2gtk-4.1' required by crate ... was not found` | paquets de développement Tauri absents | `sudo apt install` de la liste ci-dessus (§5, Linux) ; sur Ubuntu 20.04 / Debian 11, WebKitGTK 4.1 n'existe pas : passer à Ubuntu 22.04+ ou Debian 12+ |
| Linux : fenêtre blanche ou vide au lancement | rendu DMA-BUF de WebKitGTK (pilotes NVIDIA, certaines sessions Wayland) | relancer avec `WEBKIT_DISABLE_DMABUF_RENDERER=1 bash scripts/demarrer-desktop.sh` |
| Première compilation « bloquée » | elle est simplement longue (5 à 15 minutes) | attendre tant que le terminal défile ; vérifier qu'il reste au moins 8 Go de disque |

## 6. Structure des dossiers

```
CIF/
├── README.md                              (ce document)
├── DECLARATION_D_OPERATION_SUSPECTE.docx  (gabarit officiel CENTIF, référence)
├── Note_presentation_projet.pdf           (à ajouter, absent du dépôt)
├── logo.png                               (à ajouter, absent du dépôt)
├── config/
│   └── assistant.yaml                     (config par défaut de l'assistant IA)
├── demo-exports/                          (PDF générés pendant le développement, pour la démo)
│
├── desktop/                               Application Windows (Tauri)
│   ├── IDENTIFIANTS_DEMO.md
│   ├── index.html
│   ├── package.json
│   ├── vite.config.ts
│   ├── src/                               (frontend TypeScript)
│   │   ├── main.ts                        (routeur, navigation, connexion)
│   │   ├── auth.ts, selection.ts, router.ts
│   │   ├── *-api.ts                       (un fichier par pont vers le backend Rust)
│   │   ├── data/                          (données de démonstration front)
│   │   ├── components/                    (graphe réseau, sévérité, markdown...)
│   │   ├── styles/
│   │   └── views/
│   │       ├── front/                     (écrans front officer)
│   │       └── conformite/                (écrans agent de conformité)
│   │
│   └── src-tauri/                         (backend Rust)
│       ├── Cargo.toml
│       ├── tauri.conf.json
│       ├── capabilities/                  (permissions IPC Tauri)
│       ├── migrations/                    (schémas SQL, un fichier par étape)
│       └── src/
│           ├── lib.rs                     (point d'entrée, déclare les commandes Tauri)
│           ├── main.rs
│           ├── api.rs                     (API HTTP locale, voir §3)
│           ├── schema_version.rs          (garde-fou de migration, voir §8)
│           ├── network.rs
│           ├── identity.rs
│           ├── ppe.rs
│           ├── profilage.rs / profilage/demo.rs
│           ├── regles.rs
│           ├── catalogue.rs
│           ├── reports.rs
│           ├── fiche_analyse.rs
│           ├── declaration_soupcon.rs
│           └── assistant/
│               └── mod.rs, ollama.rs, prompt.rs, tools.rs
│
└── mobile/                                Application Android (PWA)
    ├── index.html
    ├── package.json
    ├── vite.config.ts
    ├── public/                            (manifest.webmanifest, sw.js, icônes)
    └── src/
        ├── main.ts                        (écrans, navigation par fonctions)
        ├── auth.ts
        ├── data.ts                        (données de démonstration et catalogue d'actions)
        ├── network-api.ts                 (connexion au poste, voir §3 et §10)
        ├── fiche-analyse.ts
        ├── declaration.ts
        └── styles/app.css
```

Chaque module métier du backend Rust est **autonome** : il possède son
propre fichier SQLite (sauf `ppe.rs`, voir §8), ses propres tests, et ne
dépend d'aucun autre module pour fonctionner seul. `lib.rs` est le seul
endroit qui orchestre des flux entre modules (par exemple un groupe
d'identité confirmé qui doit consolider les seuils de profilage).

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
  Colonnes attendues et format exact : voir §16.

### 7.2 `identity.rs` : rapprochement d'identité et sanctions/PPE

Ce module correspond, dans le vocabulaire du prototype Python audité en
amont, au « chemin A » (filtrage contre les listes de sanctions) ; le
« chemin B » (détection PPE par la fonction déclarée) vit séparément dans
`ppe.rs` (§7.3). Deux moteurs qui partagent la même mécanique de
comparaison pondérée :

- **Screening sanctions/PPE** : compare un client à une liste
  (Jaro-Winkler et Levenshtein, tolérance aux initiales, normalisation
  phonétique fon/yoruba, par exemple `ou` devient `u`, `dj` devient `j`,
  `ph` devient `f`), avec passage humain obligatoire avant toute décision.
- **Rapprochement de dossiers** : détecte quand deux dossiers d'une même
  Coopec pourraient être la même personne inscrite deux fois. Les
  identifiants réellement forts sont le NPI et le numéro de pièce ; le
  téléphone n'est qu'un signal secondaire, pondéré modestement dans le
  score (un numéro partagé en famille ou réattribué par l'opérateur ne
  suffit jamais, seul, à rapprocher deux dossiers), confirmé ensuite par la
  distance des noms. Les fusions confirmées par un agent forment des
  **groupes d'identité** (union-find recalculé à chaque appel à partir des
  seules décisions encore marquées « fusion » en base) : annuler une fusion
  par erreur se fait donc en changeant cette décision, le groupe se
  reconstruit alors automatiquement à partir des liens restants, sans
  opération de « défusion » dédiée.

Régime légal explicite dans le code : sanctions, article 25 (Loi 2024-01),
blocage possible après confirmation humaine uniquement ; PPE, article 29,
vigilance renforcée, ne bloque jamais.

### 7.3 `ppe.rs` : détection PPE et propagation familiale

Porté d'un prototype Python audité en début de projet (« chemin B » dans ce
prototype, voir §7.2). Deux mécanismes :

- **Détection primaire** : par la fonction déclarée du client, contre les 9
  catégories UMOA de personnes politiquement exposées.
- **Propagation familiale** (art. 2 pt 41 j, Loi 2024-01) : un parent
  déclaré (rang 3), un ascendant (rang 4, avec garde-fou d'écart d'âge de
  15 ans ou plus) ou une fratrie (rang 5) d'une PPE hérite d'un statut de
  vigilance renforcée. Les rangs 1 et 2 (le PPE lui-même, son conjoint
  déclaré) ne sont pas peuplés par cette propagation : seule la
  propagation aux tiers au sens large est couverte, pas le conjoint.

La vigilance renforcée s'applique **dès la détection**, jamais après coup :
ce qui est différé, c'est la validation du dossier (sa clôture par un
agent), qui exige que l'origine du patrimoine ait été renseignée au
préalable. Le dossier reste donc sous vigilance tant qu'il n'est pas
validé, jamais l'inverse.

### 7.4 `profilage.rs` (et `profilage/demo.rs`) : profilage comportemental

Le module le plus dense. Pour chaque client :

1. **Baseline** apprise sur ses transactions passées (médiane, Q1, Q3,
   IQR des montants et du cumul journalier, fréquence, horaires habituels,
   villes, canaux, bénéficiaires habituels). La fenêtre de baseline (mois 4
   à 18 après l'ouverture du compte) est relative à la date d'ouverture de
   chaque compte, fixée une fois calculée : elle ne se recalcule pas au fil
   du temps en production, une réévaluation explicite (point 5 ci-dessous)
   est nécessaire pour la faire évoluer.
2. **Détection d'écarts** par la clôture externe de Tukey (seuil égal à Q3
   plus 3 fois l'IQR), jamais par un modèle opaque. Deux limites
   documentées plutôt que corrigées à ce stade : si l'IQR est nul (des
   dépôts strictement identiques), tout montant au-dessus de Q3 déclenche
   une alerte ; et sur une distribution de montants à forte asymétrie, la
   règle appliquée aux montants bruts peut sur-alerter (une distribution
   log-normale de paramètre σ=1 produirait autour de 3 % de faux positifs
   avec cette règle sur l'échelle brute). Une clôture calculée sur
   l'échelle logarithmique des montants réduirait ce risque mais n'est pas
   implémentée.
3. **Seuils réglementaires absolus**, indépendants de la baseline, avec
   leur base légale exacte (détail au §14) : espèces à partir de 20 M FCFA
   interdites, cumul à partir de 15 M déclaratif, à partir de 9 M
   identification renforcée.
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
   dans un pays des listes grise ou noire du GAFI (recopiées telles quelles
   dans le code, datées du 19 juin 2026, non automatiquement mises à jour à
   la prochaine plénière du GAFI en octobre). Traitées avec la même
   vigilance renforcée pour les deux listes, alors que le GAFI ne demande
   formellement cette vigilance que pour la liste noire et une approche
   fondée sur les risques pour la liste grise : ce traitement uniforme est
   donc à considérer comme un indicateur de risque interne à l'institution
   plutôt que comme une obligation identique sur les deux listes, et devrait
   être étiqueté comme tel dans le catalogue.

`profilage/demo.rs` fournit 5 profils de démonstration, chacun choisi pour
illustrer un mécanisme différent (baseline mûre avec pic isolé, alerte
horaire, baseline trop mince, nouveau client sans historique, dérive
organique justifiant une réévaluation), plus un second dossier partagé par
une des personnes pour démontrer la consolidation.

### 7.5 `regles.rs` : règles locales définies par la Coopec

Donne à l'institution la possibilité de définir elle-même des seuils
d'alerte supplémentaires, sans toucher au code : **montant et période
uniquement**, saisis via un formulaire structuré (listes déroulantes, pas
de texte libre), décision prise pour anticiper un changement réglementaire,
pas pour improviser une politique de blocage. Aucun modèle de langage
n'intervient dans cette saisie ni dans son évaluation : le module produit
seulement une phrase en français à partir du formulaire rempli
(`generer_phrase()`), pour que l'agent relise ce qu'il vient de définir
avant de l'enregistrer. Une règle locale **ne bloque jamais**, elle ne fait
qu'ajouter une alerte à ce que la loi impose déjà. Chaque modification crée
une nouvelle version, l'historique complet reste consultable.

### 7.6 `catalogue.rs` : catalogue de détection

Référence statique de 54 règles et 8 scénarios combinés, lisible par
l'agent comme par un auditeur. Chaque règle documente sa détection, les
données qu'elle nécessite, sa fenêtre d'observation, son niveau de risque,
son **fondement** (obligation légale avec référence d'article, ou simple
indicateur de risque interne), ses faux positifs connus, et son statut
réel :

| Statut | Nombre |
|---|---|
| Implémentée | 9 |
| Partielle | 17 |
| Planifiée | 27 |
| Hors périmètre | 1 |

Un test (`un_fondement_legal_nest_cite_que_pour_une_obligation`) empêche
structurellement de citer un article de loi sur une règle qui n'en
transcrit pas un.

### 7.7 `reports.rs` : rapport d'alerte (PDF)

Export PDF du dossier d'une alerte (synthèse, explication, signaux
retenus, transactions, base légale, note interne), via `printpdf`. Comme
`fiche_analyse.rs` et `declaration_soupcon.rs`, il crée désormais une page
supplémentaire quand le contenu dépasse la première (corrigé : la version
précédente réécrivait par-dessus le haut de la page 1 au-delà d'une
certaine longueur).

### 7.8 `fiche_analyse.rs` : Fiche d'Analyse de Soupçon LBC/FT

Reproduit le formulaire papier FECECAM-BENIN (DGRC, Service Conformité et
LBC/FT). Pré-remplie depuis le dossier d'alerte, entièrement modifiable
avant export. Export PDF fidèle au gabarit, avec pagination automatique.

### 7.9 `declaration_soupcon.rs` : Déclaration de Soupçon (CENTIF)

Reproduit le formulaire officiel CENTIF-Bénin (article 79, loi n°2018-17 du
25 juillet 2018). Proposée en projet dès qu'une fiche d'analyse retient
« Déclaration à la CENTIF ». Couvre l'intégralité du formulaire papier :
organisme déclarant, personne physique déclarante, informations générales,
détails de l'opération, les **20 indices de soupçon GAFI**, identification
complète (personne physique et morale, dirigeant), relations d'affaires,
personnes et comptes impliqués, description et analyse, signature. Jamais
transmise automatiquement : seul l'export PDF matérialise le document, à
charge pour l'agent de le déposer lui-même.

À noter : cette déclaration cite la loi n°2018-17 du 25 juillet 2018,
tandis que le reste du backend (profilage, PPE, catalogue) cite « Loi
2024-01 ». Le projet n'a pas confirmé si ces deux textes coexistent (par
exemple une loi plus récente ayant modifié certains articles sans abroger
le formulaire de déclaration) ou s'il s'agit d'une même loi référencée sous
deux formes différentes selon les sources utilisées pendant le
développement. Voir §14.

### 7.10 `assistant/` : assistant IA local

Voir §11, section dédiée.

### 7.11 `api.rs` : API réseau locale

Voir §3, section dédiée.

### 7.12 `schema_version.rs` : portabilité du garde-fou de migration

Voir §8, section dédiée.

### 7.13 `lib.rs` : point d'entrée et orchestration

Déclare l'état de chaque module (`app.manage(...)`), ouvre les bases de
données au démarrage, démarre l'API réseau locale en tâche de fond, et
expose une cinquantaine de commandes Tauri, le pont principal entre le
frontend et le backend. C'est aussi le seul endroit où deux modules se
parlent explicitement, par exemple `consolider_identites` qui lit les
groupes confirmés d'`identity.rs` pour les appliquer dans `profilage.rs`.

## 8. Bases de données

Quatre fichiers **SQLite** (`rusqlite`, mode bundled, aucune installation
système requise), stockés dans le répertoire de données de l'application
(`%APPDATA%\com.cif.vigiecoop\` sur Windows) :

| Fichier | Module(s) | Contenu principal |
|---|---|---|
| `vigie-coop-network.sqlite` | `network.rs` | Personnes, comptes, mandats, flux, imports core banking |
| `vigie-coop-identity.sqlite` | `identity.rs` et `ppe.rs` (partagé) | Listes de sanctions/PPE, rapprochements de dossiers, groupes d'identité confirmés, détections PPE et propagation familiale |
| `vigie-coop-profilage.sqlite` | `profilage.rs` | Clients, transactions, baselines, catégories, alertes, réévaluations |
| `vigie-coop-regles.sqlite` | `regles.rs` | Règles locales définies par la Coopec, historique des versions, alertes produites |

`ppe.rs` partage la base d'`identity.rs` plutôt que d'avoir la sienne : les
deux moteurs ont été développés ensemble à partir du même prototype et
restent fortement couplés (le statut PPE dépend directement d'une
correspondance d'identité). C'est une exception assumée au principe « un
module, une base » du §2, pas un oubli.

Le schéma de chaque base est décrit par des migrations SQL numérotées
(`desktop/src-tauri/migrations/001_...sql` à `013_...sql`). Seule la base de
profilage (`profilage.rs`) utilise aujourd'hui le garde-fou de version de
schéma (`schema_version.rs`, `PRAGMA user_version`) : ses migrations 011 à
013 ne s'appliquent qu'une fois, si bien qu'une migration qui reconstruit
une table ne s'exécute jamais deux fois et n'efface pas les données déjà
enregistrées. Les autres modules (`network.rs`, `identity.rs`, `ppe.rs`,
`regles.rs`) rejouent leurs scripts à chaque ouverture et reposent sur des
instructions idempotentes (`CREATE TABLE IF NOT EXISTS`, `INSERT OR IGNORE`),
sans numéro de version : l'étendre à ces bases reste à faire.

### Portabilité vers un autre moteur (Postgres, MySQL)

La question se pose naturellement le jour où plusieurs agences doivent
partager une même base au lieu d'un fichier par poste. À formuler
honnêtement : ce n'est pas un chantier de « huit lignes plus un fichier »,
comme une version antérieure de ce document le laissait entendre. `rusqlite`
ne parle qu'à SQLite ; toute la couche d'accès (ouverture de connexion,
`params!`, mapping des lignes) devrait être remplacée par un client
compatible Postgres/MySQL (par exemple `sqlx`, qui gère les trois moteurs
avec une API proche), module par module. PostgreSQL est en outre plus
strict que SQLite sur certains points qui devront être vérifiés dans les
requêtes existantes (typage, colonnes hors `GROUP BY`).

Ce qui est vrai, en revanche, et qui reste utile pour chiffrer cet effort :
la dépendance aux **idiomes propres à SQLite**, par opposition au SQL
standard qu'ils entourent, est étroite et identifiée :

1. **Le garde-fou de version de schéma**, `PRAGMA user_version`, centralisé
   dans `schema_version.rs`. Sous Postgres ou MySQL, la même information
   vivrait dans une table `schema_migrations` à une seule ligne.
2. `INSERT OR IGNORE`, utilisé à 8 endroits (`network.rs`, `identity.rs`,
   `ppe.rs`, `profilage.rs`, `regles.rs`). Équivalent sous Postgres :
   `INSERT ... ON CONFLICT DO NOTHING` ; sous MySQL : `INSERT IGNORE ...`.

Le reste des quelque 4 500 lignes de SQL du projet (`SELECT`, `JOIN`,
`WHERE`, `GROUP BY`, `WITH RECURSIVE`) est écrit en SQL standard. Résumé
honnête : **effort de migration réel et non trivial, porté par le
changement de driver, mais avec un périmètre d'idiomes non standard
borné et déjà répertorié.**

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

| Route | Écran |
|---|---|
| `/conformite/tableau-bord` | Tableau de bord |
| `/alertes` | File des alertes (toutes sources : démo, profilage, règles) |
| `/alerte` | Dossier d'une alerte, instruction, réseau, actions |
| `/fiche-analyse` | Fiche d'Analyse de Soupçon |
| `/declaration-centif` | Déclaration de Soupçon CENTIF |
| `/declaration` | Rapport écrit motivé (article 21), distinct de la déclaration CENTIF |
| `/validation`, `/validation/dossier` | Validation des nouveaux dossiers |
| `/clients`, `/client` | Répertoire clients, fiche détaillée |
| `/sanctions` | Écran de screening sanctions/PPE |
| `/rapprochements` | Rapprochements d'identité |
| `/profilage` | Liste des profils, alertes comportementales, profil détaillé |
| `/regles` | Règles Coopec |
| `/catalogue` | Catalogue de détection |
| `/assistant` | Assistant IA local |
| `/imports` | Import de fichiers core banking |
| `/rapports` | Rapports |

Routes côté front officer : `/front/tableau-bord`, `/front/membres`,
`/front/membre`, `/front/historique`. Front officer et agent de conformité
sont deux rôles distincts (voir §1) ; « agent de crédit » n'est pas un
terme utilisé ailleurs dans le projet et ne devrait pas être confondu avec
l'un ou l'autre.

## 10. Application mobile : ce qu'elle permet réellement

Cette section a été réécrite pour ne plus laisser croire à des capacités
que l'architecture actuelle ne fournit pas. Points à retenir :

**Le mobile reçoit les correspondances de sanctions dès qu'il peut joindre
le poste, pas seulement sur son Wi-Fi.** Une synchronisation tourne en
continu (toutes les 20 secondes) tant que la file d'attente reste affichée,
et pas une seule fois au chargement : dès que l'adresse enregistrée répond,
l'alerte apparaît. « Depuis n'importe où » dépend cependant de ce que
l'institution a mis en place pour que cette adresse soit atteignable hors
du Wi-Fi de l'agence (§3, §13) : le code ne fait pas apparaître un accès
Internet qui n'existe pas. Sans connexion à l'adresse enregistrée, l'agent
ne voit que les données déjà présentes localement sur son téléphone.
L'écran affiche explicitement **« Données en direct »** ou **« Données
locales »**, jamais une supposition silencieuse.

**Ce ne sont que les alertes de sanctions, pas « toutes les alertes » du
poste.** C'est un choix assumé (détaillé au §3), pas un oubli : le
profilage comportemental et les règles locales, moins urgents, restent
délibérément hors de l'API. Un statut PPE, jamais bloquant et jamais «
sans délai », en est également exclu.

**Une action faite sur mobile reste sur le mobile.** L'API étant en lecture
seule (§3, §19), une prise en charge, un gel ou une instruction faits
depuis le téléphone ne remontent pas au poste : les deux gardent chacun
leur propre trace. La traçabilité décrite au §13 couvre chaque appareil
séparément, pas une vue consolidée des deux.

### Hors ligne et alertes en direct : deux modes qui s'excluent techniquement

Le Service Worker, l'installation en PWA et les notifications push
n'existent, dans un navigateur, que sur une page servie en HTTPS ou en
`localhost`. Servie en `http://<ip-du-poste>:1421` comme le permet
`npm run dev` sur un téléphone du même réseau, aucun des trois ne
fonctionne : c'est une règle des navigateurs, pas un réglage à activer côté
projet. À l'inverse, une page chargée en HTTPS n'a pas le droit d'appeler
une API en `http://<ip>:4737` (le navigateur bloque ce contenu mixte).
Dans un navigateur, le projet n'a pas tranché cette tension : le mode hors
ligne (HTTPS/localhost) et l'appairage en direct (HTTP local) ne sont pas
prouvés fonctionner simultanément sur un déploiement réel. Deux pistes :

- servir l'application et l'API depuis le poste en HTTPS, avec un
  certificat local que le téléphone reconnaît (non implémenté) ;
- empaqueter le mobile en application Android native, ce qui supprime la
  contrainte du navigateur. C'est l'objet de l'APK (§5, « Construire l'APK
  Android ») : les fichiers sont dans le paquet, donc l'application s'ouvre
  hors ligne, et elle est autorisée à appeler l'API du poste en HTTP local.
  Cette combinaison reste à constater sur un téléphone réel.

Un vrai « push » (notification reçue même application fermée) transite en
outre par un service externe au fabricant du navigateur (Google, pour
Chrome), ce qui contredit le principe « local d'abord » du §2 si cette
fonctionnalité est réellement utilisée en production.

### Ce que fait chaque fichier

- `main.ts` : file d'attente des alertes (aucun nom de client visible
  avant ouverture), détail d'une alerte après ré-authentification,
  dispositions à effet réel (geler des avoirs, suspendre une opération,
  avec confirmation et code) et dispositions de conduite de dossier
  (prendre en charge, escalader, demander un complément).
- `network-api.ts` : connexion à l'API sanctions du poste de conformité
  (§3), en continu (toutes les 20 secondes) tant que la file d'attente
  reste affichée, arrêtée dès qu'on la quitte. Jeton d'appairage
  obligatoire, statut affiché à l'écran plutôt qu'un repli silencieux.
  Adresse et jeton se règlent depuis le bouton « Poste de conformité » de
  la file d'attente, locale ou distante selon ce que l'institution a mis en
  place (§3).
- `fiche-analyse.ts` : même Fiche d'Analyse que sur le poste, condensée
  pour un écran de téléphone, pré-remplie, modifiable.
- `declaration.ts` : même Déclaration CENTIF, apparaît comme option dès
  que la fiche retient « Déclaration à la CENTIF ». La section personne
  morale y est un champ libre unique plutôt que détaillée champ par champ
  comme sur le poste, par souci de place à l'écran.
- **Export PDF sans dépendance** : `window.print()` avec une feuille de
  style dédiée (`@media print`) qui masque le formulaire et n'affiche que
  le document mis en forme.

L'assistant IA n'existe pas côté mobile : Ollama tourne sur le poste, pas
sur un téléphone, et aucune donnée de conformité ne doit en sortir.

## 11. Assistant IA local

Objectif : aider l'agent de conformité à **comprendre** une alerte déjà
détectée par les moteurs déterministes ci-dessus, jamais à décider, jamais
à produire lui-même le texte d'une déclaration officielle. Aucune règle du
catalogue de détection (§7.6) ni du moteur de profilage (§7.4) ne fait
appel à un modèle de langage : la détection reste entièrement
déterministe, l'IA n'intervient qu'en aval, sur des faits déjà établis.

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
- `mod.rs` : orchestration. Modèle principal `gemma3:4b`, modèle de repli
  `llama3.2:3b` utilisé automatiquement si le principal échoue (non
  installé, en panne, délai dépassé), un seul niveau de repli, jamais en
  cascade. Préchargement en tâche de fond dès l'ouverture de l'écran
  (`warm_up`), pour masquer la latence de chargement du modèle en mémoire
  (mesurée à environ 114 secondes à froid sur un poste de démonstration).

Configuration par défaut dans `config/assistant.yaml`, copiée dans le
répertoire de données au premier lancement.

## 12. Fonctionnement de bout en bout

Exemple représentatif, utilisé pour la démonstration (dossier MEDJI
Constant, alerte `al-011`, schéma de comptes mules). **Ce cas est
scénarisé** : l'alerte `al-011` et ses transactions sont des données
statiques et fictives écrites dans `desktop/src/data/mock.ts`, pas le
résultat d'un calcul du moteur. Elles servent à illustrer le parcours de
l'agent (étapes 2 à 5), qui, lui, est réellement fonctionnel.

1. **Détection (scénarisée).** L'alerte présente sept dépôts en espèces de
   mandataires distincts sur une fenêtre de quatre heures, tous sous le
   seuil réglementaire pris isolément, avec son motif et sa base légale.
   Le cas réellement calculé par le moteur de profilage sur deux comptes
   d'une même personne est celui de KOUASSI Bernard
   (`desktop/src-tauri/src/profilage/demo.rs`) : deux dossiers de même NPI
   (`CP-10801` et `CP-10990`) qui reçoivent chacun, le 15/09/2026, un dépôt
   sous le seuil de 9 M FCFA (8,5 M et 8,2 M), dont le cumul n'apparaît
   qu'une fois les identités consolidées.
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

Les étapes 3 et 4 sont possibles depuis le mobile dans les mêmes termes
(saisie et export identiques), mais l'étape 1 (la détection elle-même) n'y
apparaît que si le téléphone est sur le Wi-Fi du poste au moment considéré
: voir §10 pour ce que cela implique concrètement.

## 13. Sécurité

- Authentification par rôle (`front` ou `conformite`), vérifiée côté
  backend sur chaque commande (`desktop/src-tauri/src/auth.rs`) : comptes
  hachés en base, session tenue par Rust, rôle exigé par commande listé
  dans `docs/API.md` §7. Le frontend ne transmet ni nom ni rôle.
- Ré-authentification obligatoire côté mobile avant d'ouvrir le détail
  d'une alerte (elle nomme un client) et avant toute disposition à effet
  réel.
- Traçabilité : sur le desktop, connexions, accusés de lecture, décisions,
  imports et exports sont inscrits au journal d'audit en ajout seul
  (`desktop/src-tauri/src/journal.rs`, écran « Journal d'audit »), au nom
  de l'agent de la session, avec un chaînage SHA-256 vérifiable. Les
  actions faites sur le mobile ne sont pas encore remontées (§10).
- Export PDF réservé au rôle conformité, vérifié côté Rust, pas seulement
  côté interface.
- **API réseau (§3)**, limitée aux sanctions, protégée par un jeton
  d'appairage (en-tête `x-vigie-token`, 32 octets aléatoires générés au
  premier démarrage, conservés dans `<répertoire de données>/api-token.txt`,
  fichier en mode `0600` sous Linux et macOS ; sous Windows, droits hérités
  du répertoire `%APPDATA%` de l'utilisateur). Le jeton est comparé en
  temps constant (HMAC-SHA-256 de `ring`) et se renouvelle sans redémarrage
  (commande `renouveler_jeton_api`, rôle conformité, journalisée sans la
  valeur du jeton). Par défaut, l'API n'écoute que sur `127.0.0.1` ;
  l'exposition au réseau local exige `VIGIE_API_RESEAU=1` au démarrage.
  CORS : `GET` et en-tête `x-vigie-token` seulement, origine ouverte car la
  PWA n'a pas d'adresse fixe (détail dans `docs/API.md` §4). Ce que ce
  mécanisme couvre : empêcher un appareil quelconque qui atteint le port de
  lire des correspondances de sanctions sans connaître le jeton, et ne rien
  exposer au réseau sans décision explicite. Ce qu'il ne couvre pas : le
  trafic reste en HTTP non chiffré (un tiers qui capture le trafic verrait
  le jeton et les données en clair), et une fois `VIGIE_API_RESEAU=1`
  positionné, le port écoute sur toutes les interfaces de la machine. Si
  l'institution choisit d'exposer ce port au delà de son réseau local pour
  que le mobile le joigne « de n'importe où » (§3), **ce chiffrement
  devient indispensable, pas optionnel** : des correspondances de sanctions
  en clair sur Internet, même protégées par un jeton, sont interceptables
  par quiconque se trouve sur le chemin réseau. Une version plus aboutie
  remplacerait la variable d'environnement par une bascule visible à
  l'écran et imposerait TLS dès qu'une exposition au delà du réseau local
  est configurée. Non fait à ce stade : la responsabilité de chiffrer le
  transport dès qu'il sort de l'agence revient entièrement à la personne
  qui met en place l'exposition (tunnel TLS, VPN, reverse proxy).
- **Front officer et agent de conformité sur le même poste** : s'ils
  partagent la même session Windows, rien n'empêche techniquement le front
  officer d'ouvrir les fichiers `.sqlite` (non chiffrés) avec un outil
  tiers ; les rôles ne protègent alors que l'interface de l'application,
  pas les fichiers eux-mêmes. S'ils ont chacun leur propre poste, aucune
  donnée n'est de toute façon transmise entre les deux, puisque chaque
  poste a ses propres bases (§8). Ce circuit (sessions Windows séparées
  recommandées, ou chiffrement des bases via SQLCipher) n'est pas imposé
  par le code aujourd'hui, seulement recommandé ici.
- **Aucune sauvegarde automatisée** n'est mise en place, alors que les
  obligations de conservation (§14) portent sur plusieurs années et que ces
  données vivent sur un seul poste par agence. Une panne de disque suffit à
  tout perdre. Non traité à ce stade.

## 14. Références légales citées dans le code

Ces citations sont reprises telles qu'elles apparaissent dans le code
source, pas reconstituées après coup pour ce document. Elles doivent être
vérifiées par un juriste avant tout déploiement réel, en particulier le
point de coexistence des deux lois relevé ci-dessous.

| Référence | Où, dans le code | Objet |
|---|---|---|
| Loi 2024-01 (Bénin, LBC/FT), art. 12 | `catalogue.rs` | Bénéficiaire effectif |
| Loi 2024-01, art. 17 i) | `profilage.rs`, `catalogue.rs` | Cumul apprécié par personne, pas par compte |
| Loi 2024-01, art. 19 | `dossier-alerte.ts`, `rapports.ts` (front) | Diligence démontrable, accusé de lecture |
| Loi 2024-01, art. 21, 23 | `catalogue.rs`, `identity.rs`, `regles.rs` | Rapport écrit motivé, conservation dix ans |
| Loi 2024-01, art. 25 | `identity.rs`, `catalogue.rs` | Sanctions : blocage possible après confirmation humaine |
| Loi 2024-01, art. 29 | `identity.rs`, `ppe.rs`, `profilage.rs` | PPE et juridictions à risque : vigilance renforcée, jamais de blocage |
| Loi 2024-01, art. 2 pt 41 j) | `ppe.rs` | Définition des liens familiaux propagés |
| Décision n°003/28-03-2024/CM/UMOA, art. 4 | `profilage.rs` | Seuil espèces réglementé (20 M FCFA) |
| Décision 021/2023, art. 3 | `profilage.rs` | Seuil d'identification renforcée (9 M FCFA) |
| Décision 021/2023, art. 8 | `profilage.rs` | Seuil de cumul déclaratif (15 M FCFA) |
| Instruction 001-03-2025, art. 6 al. 3 | `catalogue.rs` | Fraîcheur des listes de sanctions (24 h) |
| Instruction 003-03-2025, art. 2 pt 5 | `catalogue.rs` | (voir la règle correspondante dans le catalogue) |
| Loi n°2018-17 du 25 juillet 2018, art. 79 | `declaration_soupcon.rs` | Déclaration de soupçon à la CENTIF |
| Loi n°2018-17 du 25 juillet 2018, art. 82 | `declaration_soupcon.rs`, gabarit CENTIF | Confidentialité de la déclaration |
| Loi uniforme UMOA LBC/FT/FP, art. 29 | `lib.rs` | Vigilance renforcée (formulation UMOA) |

**Point à trancher avant tout déploiement réel** : le module de déclaration
CENTIF cite la loi n°2018-17 du 25 juillet 2018, tandis que le reste du
projet cite « Loi 2024-01 ». Ni l'un ni l'autre numéro n'a été vérifié
auprès d'un texte officiel complet (titre exact, date de promulgation,
état de vigueur) au moment de la rédaction de ce document. Il est possible
que ces deux références désignent la même loi sous deux formes de citation
différentes selon les sources utilisées pendant le développement, ou qu'il
s'agisse de deux textes distincts dont l'articulation reste à clarifier.
Le sigle **LBC/FT/FP** (blanchiment, financement du terrorisme, financement
de la prolifération) est celui employé par la CIF ; le vocabulaire du
projet devrait s'y aligner partout où le filtrage sanctions couvre
effectivement les listes de prolifération.

## 15. Tests

Suite de tests Rust (`cargo test`, exécutée depuis `desktop/src-tauri`) :
**122 tests**, dont 2 ignorés par défaut (voir ci-dessous), couvrant
notamment l'authentification et les rôles (S03), le journal d'audit (S11),
le jeton de l'API mobile (comparaison, rotation sans redémarrage, droits du
fichier, écoute locale par défaut : S02/S04), la passerelle import →
profilage → règles locales (S06, dont le jeu d'exemple MEDJI qui produit
une alerte réelle, S13), l'analyse des montants importés, le démarrage sans données de
démonstration, le rapprochement de noms, la détection PPE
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

Deux de ces tests (`genere_un_exemplaire_de_demonstration`, dans
`fiche_analyse.rs` et `declaration_soupcon.rs`) sont marqués `#[ignore]` :
ils ne tournent pas avec `cargo test` et servent à régénérer les PDF
d'exemple du dossier `demo-exports/` à la racine du dépôt, sur n'importe
quel poste, avec `cargo test -- --ignored genere_un_exemplaire`.

Côté frontend, `npx tsc --noEmit` (depuis `desktop/` ou `mobile/`) vérifie
la cohérence des types TypeScript.

## 16. Données d'entrée et jeu de démonstration

**Import core banking** (`network.rs`, écran `/imports`) : fichier Excel
(`.xlsx`/`.xls`) ou CSV, un import pour les comptes, un pour les
transactions (`CoreImportKind::Accounts` / `Transactions`). Les colonnes
exactes attendues par ligne ne sont pas encore documentées ici de façon
autonome ; se référer à `network.rs` (fonction `import_core_file`) et au
rapport d'erreurs ligne par ligne produit par l'écran d'import, qui nomme
chaque colonne manquante ou mal formée au moment de l'essai.

**Liste de sanctions de l'ONU** (`watchlist_onu.rs`) : le criblage porte sur
la liste récapitulative du Conseil de sécurité des Nations unies, dans sa
version officielle publiée en XML à l'adresse
`https://scsanctions.un.org/resources/xml/en/consolidated.xml`. Un instantané
de ce fichier est embarqué dans l'application
(`desktop/src-tauri/assets/liste-onu-consolidee.xml`) et chargé à la première
ouverture, pour que le criblage ne démarre jamais sur un référentiel vide :
736 personnes, 275 entités, 3 820 noms et alias indexés. L'écran de filtrage
permet de recharger à tout moment le fichier du jour, bouton « Mettre à jour
la liste ONU (XML) ». Chaque import remplace le contenu de la liste, sauf les
inscriptions absentes du nouveau fichier, qui sont désactivées et non
effacées : une radiation doit rester lisible dans les décisions déjà prises.
Aucun téléchargement automatique n'est fait par l'application, qui reste
utilisable sans réseau ; la fraîcheur affichée à l'agent signale un
instantané périmé.

**Listes PPE et jeu de démonstration** : les clients PPE de
`007_ppe_seed.sql` (seconde partie du fichier, la première étant le
référentiel légal des fonctions PPE) et deux entrées de
`005_identity_matching_seed.sql` sont **fictifs**, et leur source le dit explicitement (« Jeu de démonstration Vigie
Coop (fictif) »). Ils servent à rejouer un cas de correspondance sur des noms
béninois, qui ne figurent évidemment pas sur la liste de l'ONU. Aucune liste
PPE nationale réelle n'est intégrée à ce stade. Les listes GAFI de
`profilage.rs` portent leur date du 19 juin 2026 et ne se rafraîchissent pas
automatiquement non plus.

**Désactiver les données de démonstration** : par défaut, les bases réseau,
identité (et PPE, qui partage son fichier) et profilage s'amorcent avec un
jeu fictif lorsqu'elles sont vides, et les clients PPE fictifs sont même
réinsérés à chaque démarrage. Supprimer un `.sqlite` ne suffit donc pas : la
démo revient au lancement suivant. Une installation de production se démarre
avec la variable d'environnement `VIGIE_DONNEES_DEMO` à `0` (`false` et
`non` sont aussi acceptés ; absente ou toute autre valeur, la démo reste
active). Elle est lue à chaque démarrage (`src/demo_mode.rs`) : elle doit
donc rester définie de façon permanente, pas seulement au premier lancement.

1. Fermer l'application.
2. Définir la variable de façon permanente pour l'utilisateur qui lance
   l'application :
   - Windows (PowerShell), puis fermer la session ou rouvrir l'explorateur
     pour que les nouveaux processus en héritent :
     ```powershell
     [Environment]::SetEnvironmentVariable("VIGIE_DONNEES_DEMO", "0", "User")
     ```
   - Linux : ajouter `export VIGIE_DONNEES_DEMO=0` au profil de session
     (`~/.profile`), ou préfixer la commande de lancement
     (`VIGIE_DONNEES_DEMO=0 <exécutable>`) ; en
     développement, `VIGIE_DONNEES_DEMO=0 npm run tauri dev`.
3. Supprimer les bases déjà amorcées (la variable n'efface rien : elle
   empêche seulement l'amorçage) :
   - Windows (PowerShell) :
     ```powershell
     Remove-Item "$env:APPDATA\com.cif.vigiecoop\vigie-coop-network.sqlite",
                 "$env:APPDATA\com.cif.vigiecoop\vigie-coop-identity.sqlite",
                 "$env:APPDATA\com.cif.vigiecoop\vigie-coop-profilage.sqlite"
     ```
   - Linux :
     ```bash
     rm ~/.local/share/com.cif.vigiecoop/vigie-coop-{network,identity,profilage}.sqlite
     ```
   `vigie-coop-regles.sqlite` ne contient aucune donnée de démonstration et
   peut être conservé (il contient les règles locales déjà saisies).
4. Relancer l'application ; la console affiche « Données de démonstration
   désactivées (VIGIE_DONNEES_DEMO) ». Importer ensuite les données réelles
   via les écrans dédiés.

Ce qui reste chargé sans démonstration, car c'est du référentiel : la liste
récapitulative de l'ONU embarquée et son entrée dans l'état des sources, le
référentiel des fonctions PPE (`fonction_ppe_reference`, onze fonctions,
première partie de `007_ppe_seed.sql`), et les cinq catégories de
rattachement du profilage (`profil_categories`), dont les valeurs de
référence, issues du jeu de démonstration, sont à recalibrer sur l'activité
réelle. Rien d'autre : ni Coopec, ni client, ni compte, ni transaction, ni
inscription fictive. Rappel du §2 : aucune donnée personnelle réelle ne doit
être chargée dans un contexte de démonstration ou de test partagé.

## 17. Périmètre géographique

Le projet est aujourd'hui construit et paramétré pour le **Bénin** :
identifiant national (NPI), formulaires FECECAM-Bénin et CENTIF-Bénin,
citations de la loi n°2018-17 et de « Loi 2024-01 » (voir §14). C'est un
choix assumé plutôt qu'une limite à cacher : le fondement légal de chaque
règle du catalogue (§7.6) est directement vérifiable par un auditeur
béninois, ce qui est rarement le cas d'un outil « générique UMOA ».

Pour une extension aux autres pays de l'UEMOA (Bénin, Burkina Faso,
Côte d'Ivoire, Guinée-Bissau, Mali, Niger, Sénégal, Togo), les points à
paramétrer explicitement, non encore isolés dans une configuration dédiée :

- l'identifiant national équivalent au NPI dans chaque pays ;
- les gabarits de fiche d'analyse et de déclaration de soupçon propres à
  chaque cellule de renseignement financier nationale (la CENTIF est
  propre au Bénin, chaque pays UMOA a la sienne) ;
- les décisions UMOA elles-mêmes (§14) sont communes à l'espace UMOA et ne
  nécessitent probablement pas d'adaptation, à vérifier néanmoins pays par
  pays pour les textes nationaux qui les complètent (comme la loi
  n°2018-17 pour le Bénin).

## 18. Glossaire, équipe et licences

**Glossaire**

- **CENTIF** : Cellule Nationale de Traitement des Informations
  Financières (cellule de renseignement financier du Bénin).
- **PPE** : Personne Politiquement Exposée.
- **GAFI** : Groupe d'Action Financière, organisme intergouvernemental
  fixant les normes internationales de lutte contre le blanchiment de
  capitaux.
- **NPI** : Numéro Personnel d'Identification (identifiant national
  béninois).
- **DGRC** : Direction Générale des Risques et de la Conformité
  (FECECAM-Bénin).
- **UMOA / UEMOA** : Union Monétaire Ouest Africaine / Union Économique et
  Monétaire Ouest Africaine.
- **Coopec** : Coopérative d'Épargne et de Crédit.
- **LBC/FT/FP** : Lutte contre le Blanchiment de Capitaux, le Financement
  du Terrorisme et de la Prolifération.

**Équipe** : à compléter avant la remise finale.

**Licence du code** : non définie à ce stade. À choisir avant toute
publication du dépôt hors du cadre du hackathon.

**Modèles d'IA locale** : `gemma3:4b` (conditions d'utilisation Gemma) et
`llama3.2:3b` (licence communautaire Llama 3.2) sont chacun soumis aux
conditions d'utilisation fixées par leurs éditeurs respectifs, distinctes
de la licence du code de ce projet. À consulter avant toute redistribution
qui inclurait les poids des modèles eux-mêmes (ce dépôt ne les contient
pas : ils sont téléchargés séparément via Ollama, voir §5).

## 19. Limites connues et travaux futurs

Priorité haute :

- **Reachabilité du mobile hors du Wi-Fi de l'agence** : le code interroge
  en continu l'adresse enregistrée d'où qu'il se trouve (§10), mais rien
  n'expose automatiquement le poste à Internet ; sans exposition mise en
  place par l'institution, le mobile hors du Wi-Fi de l'agence reste sur
  ses données locales. Cette mise en place (tunnel, VPN, reverse proxy TLS)
  n'est pas fournie par ce projet.
- **API réseau non chiffrée et ouverte par défaut sur toutes les
  interfaces** (§3, §13) : le jeton d'appairage ajouté à cette version
  réduit le risque sur un réseau local, mais devient insuffisant seul dès
  que l'API est exposée au delà de l'agence sans TLS (§13). L'écoute
  n'est pas non plus restreinte à `127.0.0.1` par défaut. À corriger avant
  tout déploiement hors d'un environnement de démonstration contrôlé.
- **Aucune sauvegarde des bases** (§13), alors que les obligations de
  conservation portent sur plusieurs années.

Priorité normale :

- **API réseau en lecture seule** : les actions qui engagent l'institution
  (prise en charge, gel d'avoirs, export de documents) restent des
  commandes Tauri sur le poste de conformité. Les étendre à l'API réseau
  suit le patron déjà en place (§3, §7.11), mais n'est pas fait.
- **Aucune vue consolidée** entre les actions faites sur mobile et sur
  desktop (§10, §13).
- **Modèle mono-utilisateur** : chaque base est protégée par un verrou
  (`Mutex<Connection>`) pensé pour un seul agent à la fois, pas pour des
  accès concurrents.
- **Migration vers un autre moteur SQL** : effort réel, borné mais non
  trivial (détail au §8).
- **Listes de sanctions, PPE et GAFI** : pas de mécanisme de mise à jour
  automatisée depuis une source officielle (§16).
- **Deux références légales distinctes** (loi n°2018-17 et « Loi 2024-01 »)
  dont l'articulation exacte n'a pas été vérifiée par un juriste (§14).
- **Clôture statistique du profilage** : sensibilité à l'IQR nul et aux
  distributions asymétriques, non corrigée (§7.4).
- **Code non versionné au moment de la première rédaction de ce document**
  (pas de dépôt Git) : corrigé depuis, le dépôt existe désormais.
- **Personne morale simplifiée côté mobile** (§10) : un champ libre unique
  au lieu du détail champ par champ du poste.
- **Pas d'installateur ni de captures d'écran** pour un évaluateur pressé
  (§0) : à préparer avant la remise finale (GitLab Releases, captures
  d'écran, lien vers la note de présentation).

---

*Document rédigé pour accompagner la remise du projet VIGIE-Coop,
hackathon CIF DigiCoop-WA+ 2026.*
