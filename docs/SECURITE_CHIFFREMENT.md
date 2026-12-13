# VIGIE-Coop : chiffrement des flux et des données au repos (exigence CIF S04)

> **Exigence S04** : « TLS entre les composants ; données personnelles
> chiffrées au repos, ou justification écrite. Preuve : configuration et
> démonstration. »
>
> Ce document est la justification écrite et le plan de mise en conformité.
> Il décrit l'état **réel** du code de la branche `sprint1/s04-chiffrement`
> au 2026-10-20, sans rien supposer de plus. Chaque constat cite
> `fichier:ligne` (chemins relatifs à la racine du dépôt). Les points non
> vérifiables par simple lecture du code sont marqués **À vérifier**.

## Mise à jour du 13 décembre 2026 : ce qui est maintenant en place

Cette section prime sur la synthèse historique qui suit.

| Flux / stockage | État | Où |
|---|---|---|
| 4 bases SQLite (et auth, journal) | **Chiffrées par SQLCipher (AES-256)** dans l'installateur Windows et le paquet Linux (`--features chiffrement`). Clé de 32 octets aléatoires, protégée par **DPAPI** sous Windows (seul le compte Windows qui l'a créée la relit), fichier 0600 ailleurs. Base en clair d'une installation antérieure convertie au premier démarrage. Construction de développement : bases en clair, signalé à l'écran « Poste ». | `desktop/src-tauri/src/base.rs`, `Cargo.toml` (`[features]`) |
| Sauvegarde | Copie de toutes les bases (`VACUUM INTO`), **chiffrée avec la même clé** ; restauration : application fermée, recopier les fichiers. Réservée au superadmin. | écran « Poste : sauvegarde », `base::sauvegarder_tout` |
| Rotation de la clé | Demandée par le superadmin, appliquée au démarrage suivant avant toute ouverture (`PRAGMA rekey` de chaque base, puis remplacement de la clé). | `base::demander_rotation`, `cle::tourner` |
| Téléphone ↔ API 4737 | **HTTPS obligatoire dès que l'API est ouverte au réseau** (`VIGIE_API_RESEAU=1`) : certificat auto-signé créé au premier lancement, empreinte SHA-256 affichée sur le poste (écran Import données) et à vérifier sur le téléphone. Le téléphone refuse une adresse `http://` hors boucle locale. Boucle locale seule : HTTP. | `api.rs` (`certificat_tls`, `demarrer`), `mobile/src/main.ts` |
| Jetons d'accès à l'API | Deux jetons, deux périmètres (appairage du téléphone en lecture ; intégration du SI). Renouvelables sans redémarrage. | `api.rs` |
| Jeton du téléphone | Dans l'APK : **chiffré par le Keystore Android** (AES-256-GCM, clé non exportable). Navigateur : stockage local (démonstration). | `CoffrePlugin.java`, `mobile/src/coffre.ts` |
| PDF exportés | Enregistrés dans le dossier **privé** de l'application (`<données>/Exports/`), plus dans Documents (souvent synchronisé vers OneDrive). Chaque page porte la mention « CONFIDENTIEL - art. 25 », l'auteur, la date et le numéro de page. Chaque export est inscrit au journal. | `reports.rs` (`dossier_exports`, `apposer_mention`) |

Reste ouvert : séquestre de la clé (perte du compte Windows = perte des
bases ; d'où la sauvegarde régulière et une procédure de séquestre à écrire
avec l'institution), signature des PDF.

## Synthèse

| Flux / stockage | Données personnelles | Chiffré aujourd'hui ? | Sort du poste ? | Verdict |
|---|---|---|---|---|
| Frontend ↔ backend (IPC Tauri) | Oui (tout) | Non, et inutile | Non | **Acceptable** (justifié §3.1) |
| Desktop ↔ Ollama (boucle locale) | Oui (profil, transactions) | Non (HTTP imposé) | Non | **Acceptable** (justifié §3.2) |
| Mobile ↔ API 4737 | Oui (identité + correspondances de sanctions) | **Non (HTTP en clair ; écoute 127.0.0.1 par défaut, 0.0.0.0 si `VIGIE_API_RESEAU=1`)** | **Oui** dès l'ouverture réseau | **Non conforme : P0** (TLS) |
| 4 bases SQLite (+ WAL) | Oui (identités, pièces, transactions) | **Non** | Non (sauf copie/vol) | **Non conforme : P1** |
| `api-token.txt` | Non (secret d'accès) | Non (mode 0600 sous Unix) | Non | À améliorer (P1) |
| `localStorage` / cache du Service Worker mobile | Jeton + **réponses de l'API possiblement en cache** | Non | Téléphone (mobile, perdable) | **Non conforme : P0/P2** |
| PDF exportés (rapport, fiche, DS CENTIF) | Oui (très sensibles) | **Non** | **Possiblement (dossier Documents synchronisé)** | **Non conforme : P1** |

État Sprint 2 (branche `sprint2/s02-s04-api`) : M1 fait en version
minimale (variable d'environnement au lieu d'une bascule à l'écran), M2
fait (jeton en temps constant, CORS restreint, en-tête
`Cache-Control: no-store` sur toutes les réponses de l'API, Service Worker
qui exclut `/api/` du cache depuis le Sprint 1, `mobile/public/sw.js:34`), M5 fait pour la rotation (pas pour le
coffre de l'OS). Détail : `docs/API.md` §4 et §5.

Les trois mesures les plus urgentes : (1) écoute de l'API restreinte à
`127.0.0.1` par défaut avec bascule explicite ; (2) TLS sur l'API 4737
(avec arrêt de la mise en cache des réponses `/api/` par le Service Worker
et comparaison du jeton en temps constant, deux corrections de quelques
lignes) ; (3) chiffrement des bases SQLite via SQLCipher avec clé dans le
coffre de l'OS et procédure de séquestre de clé compatible avec la
conservation 10 ans.

---

## 1. Inventaire des flux et des stockages

### 1.1 Frontend ↔ backend : IPC Tauri

- **Mécanisme** : le frontend TypeScript appelle les commandes Rust par
  `invoke(...)` (ex. `desktop/src/assistant-api.ts:101`), enregistrées dans
  `desktop/src-tauri/src/lib.rs:553-603`. En production, l'interface est
  servie depuis `frontendDist` (`desktop/src-tauri/tauri.conf.json:10`) par
  le protocole personnalisé de Tauri dans la WebView2 du même processus :
  aucun socket réseau n'est ouvert pour ce flux. **À vérifier** sur build
  Windows : l'origine réelle (`http://tauri.localhost` sous WebView2) est
  un nom résolu en interne par la WebView, pas une connexion TCP.
- **En développement uniquement** : `devUrl` = `http://localhost:1420`
  (`tauri.conf.json:8`) ; Vite n'écoute que sur la boucle locale sauf si
  `TAURI_DEV_HOST` est défini (`desktop/vite.config.ts:4,17`).
- **Données concernées** : toutes (fiches client, transactions,
  correspondances, contenu des déclarations de soupçon).
- **Chiffré** : non. **Exposition réelle** : mémoire du processus de
  l'application uniquement.
- **Durcissements déjà présents** : CSP `default-src 'self'`
  (`tauri.conf.json:25`) : faute de `connect-src` explicite, le frontend ne
  peut joindre aucun hôte externe ; permissions minimales
  `core:default`, `opener:default` (`desktop/src-tauri/capabilities/default.json:8-11`).
  Point d'attention : `withGlobalTauri: true` (`tauri.conf.json:13`) expose
  `window.__TAURI__` à tout script de la page ; sans risque tant que la CSP
  interdit tout script tiers.

### 1.2 Desktop ↔ Ollama : boucle locale

- **Mécanisme** : client `reqwest` vers `ollama_url`
  (`config/assistant.yaml:11` : `http://localhost:11434`), routes
  `api/generate`, `api/tags`, `api/chat`
  (`desktop/src-tauri/src/assistant/ollama.rs:86,108,157`).
- **Garde-fou** : `validate_local_url` (`ollama.rs:189-212`) refuse tout
  schéma autre que `http` (`ollama.rs:191`) et tout hôte qui n'est ni
  `localhost` ni une adresse de boucle locale (`ollama.rs:199-206`). Appelée
  avant chaque requête (`ollama.rs:81,105,143`), au chargement de la
  configuration (`desktop/src-tauri/src/assistant/mod.rs:38`) et à sa
  modification (`assistant/mod.rs:225`). Testée par
  `only_loopback_ollama_urls_are_allowed` (`ollama.rs:228-235`). Le client
  est construit avec `.no_proxy()` (`ollama.rs:66-68`) : un proxy système
  ne peut pas détourner ce trafic hors de la machine.
- **Données concernées** : profil client, comptes, transactions bornées
  (`desktop/src-tauri/src/assistant/tools.rs:10-12,44,68,80-81,255-295`,
  `max_transactions_per_tool: 50` dans `config/assistant.yaml:18`).
- **Chiffré** : non, et le code l'interdit explicitement (HTTP obligatoire,
  `ollama.rs:191-193`, test `ollama.rs:233`).
- **Exposition réelle** : interface de boucle locale du poste. **À
  vérifier** sur chaque poste : qu'Ollama lui-même n'écoute pas sur
  `0.0.0.0` (variable `OLLAMA_HOST`, hors du contrôle de l'application) et
  qu'il ne journalise pas les invites (mode debug d'Ollama).

### 1.3 Mobile (PWA) ↔ API HTTP, port 4737

- **Écoute** : `127.0.0.1:4737` par défaut (`desktop/src-tauri/src/api.rs:209-222`),
  `PORT = 4737` (`api.rs:68`) ; toutes les interfaces (`0.0.0.0`)
  seulement si le desktop est démarré avec `VIGIE_API_RESEAU=1`
  (`api.rs:288-301`, message d'écoute dans la console).
- **Protocole** : `axum::serve` sur un `TcpListener` brut
  (`api.rs:290-305`) : **HTTP en clair**, aucune dépendance TLS côté serveur
  dans `desktop/src-tauri/Cargo.toml:35-37` (axum, tokio, tower-http
  uniquement ; `rustls-tls` ligne 27 ne concerne que le client `reqwest`).
- **Authentification** : en-tête `x-vigie-token` (`api.rs:70`) comparé en
  temps constant (HMAC-SHA-256 de `ring`, `api.rs:84-107`, `api.rs:224-239`).
  `/api/sante` est publique (`api.rs:280-283`) et ne renvoie aucune donnée
  personnelle (`api.rs:308-310`).
- **CORS** : `AllowOrigin::any()`, méthode `GET` et en-tête
  `x-vigie-token` seuls (`api.rs:262-274`). Pas de cookie, donc pas d'abus de session par un site
  tiers ; mais toute page web peut tenter des appels si elle connaît le
  jeton.
- **Données concernées** (`/api/sanctions`, `api.rs:317-328`) : la vue
  `SanctionsMatchView` (`desktop/src-tauri/src/identity.rs:707-726`) contient
  le **nom complet du client**, la source et le motif de la liste, et le
  tableau `champs` qui, pour une correspondance de sanctions
  (`confronter_sanctions`, `identity.rs:463`), porte les valeurs comparées
  « Nom et prénoms », « Date de naissance », « Nationalité », « Numéro de
  pièce » (`identity.rs:472,486,496,530`) côté client et côté liste.
- **Côté mobile** : `fetch(\`${base}/api/sanctions\`, { headers: { "x-vigie-token": jeton } })`
  (`mobile/src/network-api.ts:96-99`), toutes les 20 s
  (`network-api.ts:22,149`), vers l'adresse saisie quelle qu'elle soit,
  `http://` compris (`network-api.ts:89`).
- **Chiffré** : **non**. **Exposition réelle** (avec `VIGIE_API_RESEAU=1`) : tout appareil du même
  réseau (Wi-Fi de l'agence, souvent partagé ou mal segmenté), et Internet
  entier si l'institution redirige le port sans TLS (README §3,
  `README.md:175-185` ; README §13, `README.md:890-909`). Le jeton et les
  données transitent en clair à chaque synchronisation.

### 1.4 Bases SQLite dans le répertoire de données

- **Fichiers** : `vigie-coop-network.sqlite`, `vigie-coop-identity.sqlite`
  (partagée avec `ppe.rs`), `vigie-coop-profilage.sqlite`,
  `vigie-coop-regles.sqlite` dans `app_data_dir`
  (`desktop/src-tauri/src/lib.rs:486-518`), soit
  `%APPDATA%\com.cif.vigiecoop\` (`README.md:641-650`).
- **Ouverture** : `Connection::open(path)` sans clé
  (`desktop/src-tauri/src/network.rs:144`, `identity.rs:774`,
  `ppe.rs:551`, `profilage.rs:750`, `regles.rs:245`). Moteur
  `rusqlite` feature `bundled` (`Cargo.toml:25`) : SQLite standard, sans
  codec de chiffrement.
- **PRAGMA des migrations** : uniquement `foreign_keys`, `journal_mode =
  WAL`, `synchronous = NORMAL`
  (`desktop/src-tauri/migrations/001_network_schema.sql:1-3`,
  `004_identity_matching_schema.sql:1-3`, `006_ppe_schema.sql:1`,
  `008_watchlist_uemoa_schema.sql:1`, `010_regles_locales_schema.sql:1-2`).
  Aucun `PRAGMA key` / `cipher_*` dans tout le dépôt. Le mode WAL implique
  en outre des fichiers `-wal` et `-shm` également en clair.
- **Données concernées** : identités complètes (date de naissance, numéro
  de pièce, téléphone, adresse : `004_identity_matching_schema.sql:24-31`),
  comptes, mandats, flux (`README.md:647`), transactions et alertes
  (`README.md:649`), décisions sur les correspondances.
- **Chiffré** : **non**. **Exposition réelle** : tout compte ayant accès au
  profil Windows (dont un front officer partageant la session,
  `README.md:910-918`), tout administrateur, toute personne qui prend le
  disque (vol du poste, mise au rebut, réparation). Aucune sauvegarde n'existe
  (`README.md:919-922`) : une future sauvegarde copierait ces fichiers en clair.

### 1.5 Fichier du jeton d'appairage

- `<app_data_dir>/api-token.txt` (`api.rs:69`), écrit par `ecrire_jeton`
  (`api.rs:160-191`) : mode `0600` sous Unix (droits resserrés aussi pour un
  fichier existant) ; sous Windows, rien de particulier, le fichier hérite
  des droits du profil utilisateur (**À vérifier**).
- Le chemin, pas la valeur, est écrit dans la console (`api.rs:259`).
- Jeton = 32 octets de `ring::rand::SystemRandom` (`api.rs:152-158`), soit 64
  caractères hexadécimaux (256 bits d'aléa). Les jetons des versions
  antérieures (deux UUID v4) restent acceptés jusqu'au renouvellement.
- Renouvelable sans redémarrage par la conformité (commande
  `renouveler_jeton_api`, journalisée sans la valeur) ; pas d'expiration
  automatique ni de révocation par appareil.
- **Chiffré** : non. **Exposition** : mêmes lecteurs que les bases (§1.4).

### 1.6 Stockage local du mobile

- **`localStorage`** : adresse du poste et **jeton d'appairage** en clair
  (`mobile/src/network-api.ts:33-34,46,62`). Lisible par tout script
  s'exécutant sur l'origine de la PWA et par quiconque accède au profil du
  navigateur (téléphone déverrouillé, sauvegarde du téléphone).
- **`sessionStorage`** : session de démonstration, nom de l'agent
  uniquement (`mobile/src/auth.ts:170,181`). Les identifiants de
  démonstration sont en dur dans le code (`auth.ts:168`) : hors sujet S04,
  mais à remplacer avant production.
- **Cache du Service Worker** : le gestionnaire `fetch`
  (`mobile/public/sw.js:23-33`) met en cache **toute** réponse `GET` réussie
  (`sw.js:28-29`), sans filtrer l'origine ni le chemin. Les appels à
  `/api/sanctions` émis par une page contrôlée passent par ce gestionnaire :
  les correspondances de sanctions (noms, dates de naissance, numéros de
  pièce) seraient alors conservées en clair dans le Cache Storage du
  téléphone, sans durée limite. **À vérifier** par démonstration (le Service
  Worker n'est actif qu'en HTTPS ou `localhost`, README §10,
  `README.md:765-771`), mais le code ne contient rien qui l'empêche.
- Les alertes reçues sont gardées en mémoire (`network-api.ts:109`), non
  persistées ; les données « locales » du mobile sont des données
  factices (`mobile/src/data.ts:1-2`).

### 1.7 PDF exportés

- Trois exports, réservés au rôle `conformite`
  (`desktop/src-tauri/src/reports.rs:59`, `fiche_analyse.rs:74`,
  `declaration_soupcon.rs:422`), écrits par `printpdf` en clair dans le
  dossier **Documents** de l'utilisateur, à défaut `app_data_dir` :
  `Documents\Vigie Coop\Rapports alertes` (`reports.rs:81-88`),
  `...\Fiches d'analyse` (`fiche_analyse.rs:96-103`),
  `...\Déclarations CENTIF` (`declaration_soupcon.rs:444-451`).
- **Données concernées** : les plus sensibles du système (identité
  complète, analyse du soupçon, indices GAFI, déclarant). La divulgation
  d'une déclaration de soupçon est pénalement sanctionnée.
- **Chiffré** : non. **Exposition réelle** : le dossier Documents est
  couramment redirigé vers OneDrive sur Windows 10/11 (**À vérifier** sur le
  parc des Coopec) : les PDF quitteraient alors le poste vers un nuage
  tiers sans que l'application le sache. Le dépôt contient aussi
  `demo-exports/*.pdf` (données de démonstration, **À vérifier** qu'elles
  sont bien fictives).

---

## 2. Analyse de risque par flux

Échelle : gravité (impact si compromis) × vraisemblance dans une agence
Coopec réelle (Wi-Fi partagé, postes partagés, connectivité intermittente,
secret professionnel, conservation 10 ans).

| # | Flux / stockage | Qui peut intercepter ou lire | Gravité | Vraisemblance | Risque |
|---|---|---|---|---|---|
| R1 | API 4737 en HTTP sur 0.0.0.0 | Tout appareil du Wi-Fi (clients, visiteurs, téléphone personnel d'un employé) par écoute passive ou ARP spoofing ; tout le chemin Internet si le port est redirigé | **Critique** : révélation d'une correspondance de sanctions = risque de *tipping-off* et violation du secret ; vol du jeton = accès durable (jamais renouvelé) | Élevée (Wi-Fi d'agence rarement isolé ; le port est ouvert par défaut) | **Critique** |
| R2 | Cache SW / `localStorage` mobile | Toute personne disposant du téléphone déverrouillé, d'une sauvegarde, ou d'un script injecté sur l'origine PWA | Élevée (jeton + correspondances persistées) | Moyenne (téléphone perdu/volé hors agence) | **Élevé** |
| R3 | Bases SQLite en clair | Collègue sur la même session Windows, administrateur, prestataire de maintenance, voleur du PC, récupérateur du disque mis au rebut | **Critique** : base nominative complète de la Coopec sur 10 ans | Moyenne (postes partagés fréquents, disques mécaniques revendus) | **Élevé** |
| R4 | PDF exportés | Mêmes lecteurs que R3, plus tout appareil synchronisé si Documents est dans OneDrive, plus tout destinataire d'un envoi par courriel | **Critique** (DS CENTIF) | Moyenne à élevée | **Élevé** |
| R5 | `api-token.txt` | Lecteurs de R3 | Moyenne (donne accès à R1, pas à la base) | Moyenne | Moyen |
| R6 | Comparaison du jeton non constante | Attaquant réseau mesurant des temps de réponse | Moyenne | Très faible (gigue réseau ≫ écart de comparaison sur 64 octets) | Faible |
| R7 | Ollama en boucle locale | Processus local avec privilèges administrateur (capture de l'interface loopback) ; Ollama mal configuré sur 0.0.0.0 | Élevée | Faible (suppose déjà la compromission du poste) | Faible |
| R8 | IPC Tauri | Code malveillant déjà exécuté dans le processus ou injecté dans la WebView | Élevée | Très faible (CSP stricte, pas de contenu distant) | Très faible |

---

## 3. Justification de ce qui n'est pas chiffré

### 3.1 IPC Tauri : non chiffré, **acceptable**

L'IPC Tauri ne transite par aucun réseau : frontend et backend partagent le
même processus applicatif et la même session utilisateur (§1.1). Un
attaquant capable de lire cet échange est déjà en mesure de lire la
mémoire du processus, et donc les clés de chiffrement éventuelles : un TLS
interne n'ajouterait aucune protection, seulement de la latence sur un
poste 2 cœurs. Les contrôles pertinents sont ailleurs et déjà en place :
CSP `default-src 'self'` (`tauri.conf.json:25`), capacités minimales
(`capabilities/default.json:8-11`), contrôle de rôle côté Rust
(`reports.rs:59`, `lib.rs:166`). TLS n'a de sens qu'entre deux machines
ou deux domaines de confiance, ce qui n'est pas le cas ici.

### 3.2 Desktop ↔ Ollama : non chiffré, **acceptable sous conditions**

Le trafic reste sur l'interface de boucle locale, qui n'est jamais émise
sur la carte réseau. Le code **garantit** cette propriété au lieu de la
supposer : `validate_local_url` refuse tout hôte non local
(`ollama.rs:199-206`), à chaque appel et à chaque modification de
configuration (`assistant/mod.rs:38,225`), test à l'appui
(`ollama.rs:228-235`), et `.no_proxy()` empêche un détournement par proxy
(`ollama.rs:66-68`). Exiger HTTPS (`ollama.rs:191`) serait contre-productif :
Ollama ne fournit pas TLS nativement, il faudrait un proxy local
supplémentaire, coûteux en mémoire sur un poste de 4 Go qui porte déjà un
modèle de plusieurs Go (`config/performance.yaml:28-36,247-255`).
**Conditions** (organisationnelles, à inscrire dans la procédure
d'installation) : Ollama installé sur le poste lui-même, `OLLAMA_HOST` non
défini ou égal à `127.0.0.1`, pas de mode debug journalisant les invites.

### 3.3 API mobile 4737 : non chiffrée, **non acceptable**

C'est le seul flux qui quitte réellement le poste. Le jeton empêche un
appareil quelconque de lire l'API, mais pas d'écouter un appareil
légitime : le jeton et les correspondances passent en clair (§1.3), et le
README le reconnaît (`README.md:894-903`, `README.md:1089-1094`). Renvoyer
cette responsabilité à l'institution (`api.rs:30-38`) ne suffit pas pour
S04 : le port est ouvert par défaut sur le Wi-Fi de l'agence, réseau sur
lequel l'application elle-même crée l'exposition. **Aucune justification
n'est recevable en l'état** ; correction en P0 (§4).

### 3.4 Bases SQLite : non chiffrées, **non acceptable à terme**, compensation possible à court terme

Arguments en faveur du statu quo : les fichiers ne quittent pas le poste ;
le profil Windows est protégé par mot de passe. Ils ne tiennent pas pour
des données nominatives soumises au secret et conservées 10 ans : le
partage de session entre front officer et conformité est documenté comme
réaliste (`README.md:910-918`), les disques mécaniques des postes cibles
(`performance.yaml:34`) finissent revendus ou réparés, et la future
sauvegarde (absente aujourd'hui, `README.md:919-922`) dupliquerait les
données en clair. **Mesure compensatoire acceptable pour une phase pilote
uniquement**, à condition qu'elle soit écrite dans la procédure de
déploiement : chiffrement intégral du disque (BitLocker, ou chiffrement de
l'appareil Windows) et session Windows dédiée à l'agent de conformité.
**À vérifier** : BitLocker n'existe pas sur Windows Famille, et le
« chiffrement de l'appareil » exige un TPM et un matériel compatible, deux
choses peu probables sur le parc décrit. La compensation n'est donc pas
garantie partout, d'où le plan SQLCipher (P1).

### 3.5 Jeton d'appairage, stockage mobile, PDF : non acceptables, correctifs simples

Voir les mesures M2, M6, M7 et M8 ci-dessous.

---

## 4. Plan de mise en conformité priorisé

Coûts en jours-personne pour un développeur connaissant le projet, tests
compris. Impacts de performance estimés pour le matériel cible
(`config/performance.yaml:28-36` : 2 cœurs à 2 GHz, 4 Go, disque
mécanique) : **ordres de grandeur à confirmer par mesure** (le fichier
impose de mesurer, `performance.yaml:300-303`).

### P0 : avant tout déploiement hors démonstration

#### M1. API : écoute par défaut sur `127.0.0.1`, bascule explicite vers le réseau local

- **Description** : remplacer `[0, 0, 0, 0]` (`api.rs:141`) par une adresse
  issue d'une configuration persistante (`api.yaml` dans `app_data_dir`,
  même patron que `assistant.yaml`, `lib.rs:539`), valeur par défaut
  `127.0.0.1`. Ajouter une commande Tauri `definir_exposition_api(actif)`,
  réservée au rôle `conformite`, qui redémarre l'écouteur (via un
  `tokio::sync::watch` ou un `oneshot` d'arrêt passé à
  `axum::serve(...).with_graceful_shutdown`). Afficher en permanence dans
  l'interface un indicateur « API mobile ouverte sur le réseau » avec
  l'adresse. Refuser l'ouverture réseau tant que TLS (M3) n'est pas actif,
  une fois M3 livré.
- **Fichiers** : `desktop/src-tauri/src/api.rs` (141-148),
  `desktop/src-tauri/src/lib.rs` (527-537, `invoke_handler` 553-603),
  frontend desktop (écran paramètres, **À vérifier** : fichier exact sous
  `desktop/src/`), `README.md` §3 et §13.
- **Coût** : 1 j. **Performance** : nulle.
- **Dépendance PWA** : aucune ; casse seulement l'appairage tant que
  l'agent n'a pas ouvert l'accès (comportement voulu).

#### M2. Correctifs immédiats : jeton en temps constant, pas de cache des réponses API

- **Description** :
  1. `api.rs:89` : remplacer `fourni == etat.jeton.as_ref()` par une
     comparaison en temps constant (crate `subtle`,
     `fourni.as_bytes().ct_eq(jeton.as_bytes())`, ou boucle XOR manuelle
     sans dépendance, après vérification des longueurs, qui ne sont pas
     secrètes). Ajouter un test unitaire.
  2. `mobile/public/sw.js:23-33` : ne gérer que les requêtes de même
     origine et hors `/api/` (`if (new URL(e.request.url).origin !==
     self.location.origin || url.pathname.startsWith("/api/")) return;`).
     Incrémenter `VERSION` (`sw.js:5`) pour purger les caches existants.
  3. Côté serveur, ajouter `Cache-Control: no-store` sur les réponses de
     `/api/sanctions` (`api.rs:160-171`, couche `tower-http`
     `set-header`).
  4. Restreindre CORS (`api.rs:124-127`) à l'origine connue de la PWA,
     configurable.
- **Fichiers** : `api.rs`, `Cargo.toml` (si `subtle`), `mobile/public/sw.js`.
- **Coût** : 0,5 j. **Performance** : nulle.
- **Dépendance PWA** : aucune.

#### M3. TLS sur l'API 4737

- **Description** : remplacer `axum::serve` (`api.rs:142-148`) par
  `axum_server::bind_rustls(adresse, RustlsConfig)` (crate `axum-server`,
  feature `tls-rustls`, version compatible axum 0.7 : **À vérifier**).
  Au premier démarrage, générer une paire de clés ECDSA P-256 et un
  certificat auto-signé avec la crate `rcgen` (SAN = nom d'hôte du poste et
  adresses IP locales, validité 2 à 3 ans, régénérable), stockés dans
  `app_data_dir` (clé privée protégée par le coffre de l'OS, cf. M4).
  Afficher dans l'interface desktop l'**empreinte SHA-256 du certificat**
  (et un QR code adresse + empreinte + jeton) pour l'appairage. Refuser
  HTTP dès qu'une écoute non locale est activée. Côté mobile,
  `network-api.ts:89-99` : refuser une adresse `http://` qui n'est pas
  `localhost`, afficher l'état « chiffré / non chiffré ».
- **Limite importante** : un navigateur ne permet pas à `fetch` d'épingler
  une empreinte ; avec un certificat auto-signé, le téléphone refusera la
  connexion tant que le certificat n'est pas approuvé. D'où le choix
  d'architecture ci-dessous (dépendance §10 du README).
- **Fichiers** : `Cargo.toml` (`axum-server`, `rcgen`,
  `rustls` ; `tokio` features à compléter : **À vérifier**),
  `api.rs`, `lib.rs` (commande d'affichage de l'empreinte),
  `mobile/src/network-api.ts`, `README.md` §3, §10, §13.
- **Coût** : 2 à 3 j côté desktop, plus la variante PWA retenue
  (ci-dessous).
- **Performance** : une poignée de main ECDHE + ECDSA par connexion
  (quelques ms sur 2 GHz), puis AES-GCM ou ChaCha20 sur quelques Ko toutes
  les 20 s (`network-api.ts:22`) : négligeable. Binaire : +1 à 2 Mo
  (rustls est déjà présent pour `reqwest`, `Cargo.toml:27`, une partie du
  code est partagée).
- **Dépendance avec le conflit PWA HTTPS/HTTP (README §10,
  `README.md:763-785`)** : ce conflit et S04 se résolvent **ensemble**.
  Trois variantes, par ordre de préférence :
  1. **Le poste sert lui-même la PWA et l'API sur la même origine HTTPS**
     (axum sert `mobile/dist` via `tower-http` `ServeDir`), avec une
     **petite autorité de certification locale** propre à la Coopec,
     générée par `rcgen`, dont le certificat racine est installé une fois
     sur chaque téléphone (procédure d'appairage). Avantages : plus de
     contenu mixte, plus de CORS (`api.rs:124` devient inutile), Service
     Worker et installation PWA fonctionnels (contexte sécurisé valide).
     **À vérifier** : Chrome Android fait confiance aux AC installées par
     l'utilisateur pour la navigation ; le comportement exact dépend de la
     version d'Android et doit être démontré sur un téléphone d'entrée de
     gamme représentatif.
  2. **Application Android native via Tauri 2** (piste déjà citée,
     `README.md:779-780`) : épinglage de l'empreinte affichée à
     l'appairage, jeton dans le Keystore Android, aucune contrainte de
     contexte sécurisé. La plus robuste, la plus coûteuse (5 à 10 j).
  3. **Exposition Internet** : reverse proxy TLS avec certificat d'une AC
     publique sur un nom de domaine de l'institution (ACME / Let's
     Encrypt), ou VPN. Reste une décision d'infrastructure
     (`api.rs:30-38`) mais devient **obligatoire** dès que le port sort de
     l'agence ; l'application doit refuser d'être jointe en HTTP depuis une
     adresse non locale.

  Le certificat auto-signé « nu » avec acceptation manuelle de
  l'avertissement est à proscrire : il habitue l'agent à ignorer les
  alertes, et Chrome n'enregistre pas de Service Worker sur une origine en
  erreur de certificat (**À vérifier** par démonstration), ce qui
  reproduirait le conflit §10.

### P1 : avant mise en production avec données réelles

#### M4. Chiffrement des bases SQLite (SQLCipher) et clé dans le coffre de l'OS

- **Description** :
  1. `Cargo.toml:25` : remplacer la feature `bundled` par
     `bundled-sqlcipher-vendored-openssl` (compile SQLCipher et OpenSSL
     sans installation système, cohérent avec « aucune installation
     requise », `README.md:641`). **À vérifier** : la compilation
     d'OpenSSL vendu exige Perl et un compilateur C sur la machine de
     build Windows ; alternative `bundled-sqlcipher` avec une crypto
     fournie par le système.
  2. Créer un module unique d'ouverture, ex.
     `desktop/src-tauri/src/stockage.rs`, exposant
     `ouvrir_base(chemin, &Cle) -> Connection` qui exécute **en premier**
     `PRAGMA key = "x'<64 hex>'"` (clé brute de 256 bits : pas de dérivation
     PBKDF2 à l'ouverture), puis vérifie la clé
     (`SELECT count(*) FROM sqlite_master`), avant `initialize(...)`.
     Remplacer les cinq `Connection::open`
     (`network.rs:144`, `identity.rs:774`, `ppe.rs:551`,
     `profilage.rs:750`, `regles.rs:245`). Les constructeurs
     `open_in_memory` des tests restent inchangés.
  3. Clé : 32 octets aléatoires générés au premier lancement, stockés dans
     le **Gestionnaire d'identification Windows** via la crate `keyring`
     (backend `windows-native`), ce qui revient à une protection DPAPI liée
     au compte Windows. Variante sans dépendance supplémentaire :
     fichier `db.key` chiffré par `CryptProtectData` (DPAPI, crate
     `windows`). Récupération dans `lib.rs:486-490`, avant toute ouverture.
  4. **Migration des bases existantes** : à la première ouverture, si le
     fichier commence par l'en-tête en clair `SQLite format 3`, faire
     `ATTACH DATABASE 'x.chiffre' AS c KEY "x'…'"; SELECT
     sqlcipher_export('c'); DETACH`, vérifier, puis remplacer
     atomiquement et supprimer l'original (le disque mécanique ne garantit
     pas l'effacement : le dire dans la procédure, d'où l'intérêt de M4
     dès l'installation initiale).
  5. **Séquestre de la clé (conservation 10 ans)** : une clé DPAPI est
     perdue avec le profil Windows ou le poste ; or les données doivent
     rester lisibles 10 ans. Ajouter une commande `exporter_cle_secours`
     (rôle `conformite`) qui produit la clé chiffrée par une phrase de
     passe choisie par le responsable conformité (Argon2id + AES-GCM, ou
     simplement la clé imprimée et mise sous pli scellé au coffre de la
     Coopec), et une procédure de restauration. Les sauvegardes futures
     (`README.md:919-922`) copieront alors des fichiers déjà chiffrés.
- **Fichiers** : `Cargo.toml`, nouveau `src/stockage.rs`, `lib.rs`
  (déclaration du module, 486-518), `network.rs`, `identity.rs`, `ppe.rs`,
  `profilage.rs`, `regles.rs`, `README.md` §8 et §13.
- **Coût** : 3 à 5 j (dont build Windows et migration) + 1 j pour le
  séquestre et la procédure.
- **Performance** : surcoût AES-256-CBC + HMAC par page de 4 Ko lue ou
  écrite ; la littérature SQLCipher annonce typiquement 5 à 15 % sur les
  requêtes, davantage sans instructions AES-NI (**À vérifier** : les
  Celeron/Pentium anciens du parc peuvent en être dépourvus). Sur disque
  mécanique, l'E/S domine le coût crypto : impact attendu inférieur aux
  plafonds `recherche_client` 1000 ms et `ouverture_dossier_alerte`
  1000 ms (`performance.yaml:78-84`). Avec une clé brute, pas de KDF à
  l'ouverture : impact nul sur `demarrage_application`
  (`performance.yaml:70-72`) ; avec une phrase de passe et PBKDF2 à
  256 000 itérations, compter plusieurs centaines de ms **par base**
  (4 bases ouvertes au démarrage, `lib.rs:491-518`), ce qui menacerait la
  cible de 2 s : raison de préférer la clé brute. Mémoire : +quelques Mo.
- **Dépendance PWA** : aucune.

#### M5. Jeton d'appairage : stockage et cycle de vie

- **Description** : stocker le jeton (et la clé privée TLS de M3) dans le
  même coffre que la clé de base (M4) au lieu de `api-token.txt`
  (`api.rs:69-81`) ; ajouter une commande « Révoquer et régénérer le
  jeton » ; afficher le jeton (et l'empreinte TLS) dans l'interface,
  réservé au rôle `conformite`, plutôt que de faire lire un fichier.
  Corriger le commentaire `api.rs:65-66` (64 caractères, pas 32).
  Facultatif : limitation du nombre d'essais par adresse IP.
- **Fichiers** : `api.rs`, `lib.rs`, `stockage.rs` (M4).
- **Coût** : 1 j. **Performance** : nulle.
- **Dépendance PWA** : le jeton reste à ressaisir côté mobile ; un QR code
  (M3) simplifie l'opération.

#### M6. PDF exportés

- **Description** :
  1. Ne plus écrire par défaut dans `Documents`
     (`reports.rs:84`, `fiche_analyse.rs:99`, `declaration_soupcon.rs:447`),
     potentiellement synchronisé vers OneDrive, mais dans
     `app_data_dir\exports\…` (non synchronisé par défaut, **À vérifier**),
     avec un bouton « Ouvrir le dossier » et un nettoyage proposé après
     dépôt.
  2. Proposer le **chiffrement du PDF** par mot de passe (AES-256, PDF 2.0)
     au moment de l'export, notamment pour la DS CENTIF transmise hors du
     poste. `printpdf` 0.7 ne chiffre pas (**À vérifier**) : post-traitement
     avec `lopdf` si la version retenue sait chiffrer (**À vérifier**), ou
     archive chiffrée AES-256. Mot de passe transmis par un autre canal.
  3. Inscrire dans la procédure que les PDF sont couverts par M4 seulement
     s'ils restent dans `app_data_dir` sous chiffrement disque ; à défaut,
     le chiffrement par fichier est la seule protection.
- **Fichiers** : `reports.rs` (81-88), `fiche_analyse.rs` (96-103),
  `declaration_soupcon.rs` (444-451), éventuellement `Cargo.toml`, frontend
  desktop (case « Protéger par mot de passe »).
- **Coût** : 0,5 j (déplacement) + 1 à 2 j (chiffrement PDF).
- **Performance** : chiffrement de quelques centaines de Ko : < 50 ms.
- **Dépendance PWA** : l'export mobile passe par `window.print()`
  (`README.md:807-809`) et échappe à cette mesure ; à documenter.

### P2 : consolidation

#### M7. Stockage mobile

- **Description** : avec M2, plus aucune réponse API n'est mise en cache.
  Pour le jeton en `localStorage` (`network-api.ts:60-66`), une PWA n'a pas
  de coffre matériel ; mesures possibles : jeton à durée limitée renouvelé
  par l'API (révocation via M5), effacement à la déconnexion
  (`auth.ts:205-207`), ou, solution complète, application native (M3,
  variante 2) avec Keystore Android.
- **Coût** : 0,5 j (effacement, expiration) ; 5 à 10 j (natif).
- **Dépendance PWA** : directement liée au choix §10.

#### M8. Mesures organisationnelles compensatoires (dès la phase pilote)

- Chiffrement intégral du disque quand le matériel le permet (§3.4).
- Session Windows dédiée à l'agent de conformité (`README.md:910-918`).
- Wi-Fi de l'agence segmenté (réseau invités séparé du réseau métier).
- Configuration Ollama vérifiée (§3.2).
- Désactivation ou exclusion de la synchronisation OneDrive pour le
  dossier d'export.

### Récapitulatif

| Priorité | Mesure | Coût | Impact perf. (2 cœurs / 4 Go) | Lien conflit PWA §10 |
|---|---|---|---|---|
| P0 | M1 Écoute 127.0.0.1 + bascule | 1 j | Nul | Aucun |
| P0 | M2 Jeton temps constant, `no-store`, SW sans `/api/`, CORS restreint | 0,5 j | Nul | Aucun |
| P0 | M3 TLS API (axum-server + rustls + rcgen, empreinte) | 2-3 j + variante | Négligeable | **Résout le conflit** si variante 1 ou 2 |
| P1 | M4 SQLCipher + coffre OS + séquestre | 4-6 j | ~5-15 % requêtes (à mesurer), démarrage inchangé avec clé brute | Aucun |
| P1 | M5 Jeton dans le coffre, révocation | 1 j | Nul | Faible (QR code) |
| P1 | M6 PDF hors Documents + chiffrement | 1,5-2,5 j | < 50 ms par export | Export mobile non couvert |
| P2 | M7 Stockage mobile | 0,5 j à 10 j | Nul | Dépend du choix §10 |
| P2 | M8 Organisationnel | Procédure | Nul (BitLocker : faible) | Aucun |

---

## 5. Ce qui pourra être démontré en revue (preuves attendues par la CIF)

### Démontrable dès aujourd'hui

1. **Boucle locale imposée pour l'IA** : lecture de `validate_local_url`
   (`ollama.rs:189-212`) et exécution du test
   `only_loopback_ollama_urls_are_allowed` (`ollama.rs:228-235`) ; tentative
   dans l'interface de régler une URL Ollama distante, refusée
   (`assistant/mod.rs:225`).
2. **IPC sans réseau** : `netstat -ano` sur le poste montrant qu'aucun port
   n'est ouvert par l'application en dehors de 4737 ; CSP de
   `tauri.conf.json:25`.
3. **Contrôle de rôle sur les exports** : `reports.rs:59`,
   `fiche_analyse.rs:74`, `declaration_soupcon.rs:422` et le test
   `export_refuse_un_acteur_hors_conformite` (`fiche_analyse.rs:422`).
4. **Transparence sur les écarts** : ce document et `README.md:890-918`.

### Démontrable après le plan

| Mesure | Preuve de configuration | Démonstration |
|---|---|---|
| M1 | Fichier `api.yaml` avec `127.0.0.1` par défaut | `netstat -ano \| findstr 4737` affiche `127.0.0.1:4737` ; un téléphone du Wi-Fi n'obtient aucune réponse ; après bascule, l'indicateur s'affiche et l'adresse passe à l'interface réseau |
| M2 | Diff `api.rs:89`, `sw.js` | Test unitaire de comparaison ; dans `chrome://inspect` (Application > Cache Storage), aucune entrée `/api/sanctions` ; en-tête `Cache-Control: no-store` visible |
| M3 | `Cargo.toml` (axum-server, rcgen), certificat dans `app_data_dir` | Capture Wireshark avant/après : HTTP lisible (nom du client, jeton) puis uniquement TLS 1.3 ; `openssl s_client -connect <ip>:4737` affiche une empreinte identique à celle affichée par le desktop ; requête `http://` refusée ; PWA installée et hors ligne **et** appairée simultanément (preuve de résolution du §10) |
| M4 | `Cargo.toml` feature SQLCipher, `stockage.rs` (`PRAGMA key`), entrée dans le Gestionnaire d'identification (montrée sans révéler la valeur) | Ouverture de `vigie-coop-identity.sqlite` dans DB Browser for SQLite ou `sqlite3` : « file is not a database » ; les 16 premiers octets du fichier ne sont plus `SQLite format 3` ; idem pour les fichiers `-wal` ; restauration réussie depuis la clé de secours sur un second poste ; mesure de temps d'ouverture d'un dossier avant/après (journal de performance, `performance.yaml:300-303`) |
| M5 | Plus de `api-token.txt` dans `app_data_dir` | Révocation du jeton : le mobile reçoit 401, puis fonctionne après ré-appairage par QR code |
| M6 | Chemins d'export dans le code | PDF exporté hors de `Documents` ; ouverture du PDF demandant un mot de passe |

---

## Incertitudes (récapitulatif des « À vérifier »)

- Comportement effectif du Service Worker sur les requêtes `/api/sanctions`
  (mise en cache en clair supposée d'après `sw.js:23-33`, à démontrer).
- Confiance de Chrome Android dans une AC locale installée par
  l'utilisateur, et refus du Service Worker sur certificat non approuvé.
- Versions compatibles `axum-server` / `rustls` / `rcgen` avec axum 0.7, et
  faisabilité du build `bundled-sqlcipher-vendored-openssl` sous Windows.
- Capacité de `printpdf` / `lopdf` à produire un PDF chiffré.
- Présence d'AES-NI, de TPM et d'une édition Windows compatible BitLocker
  sur le parc des Coopec ; redirection de `Documents` vers OneDrive.
- Configuration d'Ollama sur les postes (`OLLAMA_HOST`, journalisation).
- ACL effectives sur `app_data_dir` et `api-token.txt`.
- Caractère fictif des PDF de `demo-exports/`.
