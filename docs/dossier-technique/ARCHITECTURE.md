# Architecture de VIGIE-Coop

Pièce du dossier technique S12. Conventions **[Vérifié code]**, **[Affirmé doc]**,
**[Écart]** : voir [README.md](README.md). Les références `chemin:ligne` sont
relatives à la racine du dépôt.

## 1. Vue d'ensemble

VIGIE-Coop se compose de trois éléments :

1. **Application desktop** (Tauri 2, version `0.1.0`, `desktop/src-tauri/tauri.conf.json:3-5`) installée sur le poste de l'agent de conformité :
   - frontend TypeScript sans framework, routeur maison sur `location.hash` (`desktop/src/router.ts`) ;
   - backend Rust (édition 2021, `desktop/src-tauri/Cargo.toml:6`) qui expose **49 commandes Tauri** (`desktop/src-tauri/src/lib.rs:553-603`) ;
   - **4 bases SQLite** locales, ouvertes au démarrage (`lib.rs:491-518`) ;
   - un **serveur HTTP Axum** sur le port **4737**, lancé en tâche de fond (`lib.rs:527-537`, `api.rs:51`).
2. **Assistant IA local** : un processus Ollama séparé, que l'application appelle en HTTP sur une adresse de boucle locale uniquement (`desktop/src-tauri/src/assistant/ollama.rs:189-203`). Modèles configurés : `gemma3:4b`, avec repli sur `llama3.2:3b` (`config/assistant.yaml:6-9`).
3. **PWA mobile** (`mobile/`) : TypeScript et Vite, sans dépendance de production. Elle interroge l'API 4737 toutes les 20 s (`mobile/src/network-api.ts:22`) avec l'en-tête `x-vigie-token` (`mobile/src/network-api.ts:98`).

Les deux utilisateurs prévus sont le **front officer** (rôle `front`) et l'**agent de conformité** (rôle `conformite`) (`desktop/src/auth.ts:4`).

## 2. Diagramme des composants

```mermaid
flowchart TB
    subgraph Poste["Poste de conformité (Windows) - application Tauri 2"]
        FE["Frontend TypeScript (WebView)<br/>desktop/src/<br/>auth.ts : copie d'affichage de la session<br/>data/mock.ts, data/clients.ts : données factices"]
        subgraph BE["Backend Rust - desktop/src-tauri/src/"]
            LIB["lib.rs<br/>49 commandes Tauri<br/>orchestration inter-modules"]
            NET["network.rs<br/>graphe + import core banking"]
            ID["identity.rs + watchlist_onu.rs<br/>criblage sanctions, rapprochements"]
            PPE["ppe.rs<br/>PPE + propagation familiale"]
            PROF["profilage.rs + profilage/demo.rs<br/>baseline, Tukey, seuils légaux"]
            REG["regles.rs<br/>règles locales Coopec"]
            CAT["catalogue.rs<br/>54 règles, 8 scénarios (statique)"]
            PDF["reports.rs, fiche_analyse.rs,<br/>declaration_soupcon.rs<br/>export PDF (printpdf)"]
            AST["assistant/<br/>mod.rs, ollama.rs, prompt.rs, tools.rs"]
            API["api.rs (Axum)<br/>0.0.0.0:4737, HTTP clair<br/>GET /api/sante (public)<br/>GET /api/sanctions (jeton)"]
        end
        DBN[("vigie-coop-network.sqlite")]
        DBI[("vigie-coop-identity.sqlite<br/>(partagée identity + ppe)")]
        DBP[("vigie-coop-profilage.sqlite")]
        DBR[("vigie-coop-regles.sqlite")]
        FILES["Fichiers : api-token.txt,<br/>assistant.yaml, PDF exportés"]
        FE <-- "invoke() IPC<br/>session et rôle tenus par Rust (auth.rs)" --> LIB
        LIB --> NET & ID & PPE & PROF & REG & CAT & PDF & AST
        NET --> DBN
        ID --> DBI
        PPE --> DBI
        PROF --> DBP
        REG --> DBR
        API --> ID
        AST -- "lit le contexte via NetworkState" --> NET
        API -.-> FILES
        PDF -.-> FILES
    end
    OLL["Ollama (processus local séparé)<br/>localhost:11434<br/>gemma3:4b / repli llama3.2:3b"]
    AST -- "HTTP boucle locale uniquement" --> OLL
    subgraph Mobile["Téléphone de l'agent (PWA)"]
        PWA["mobile/src/<br/>network-api.ts : polling 20 s<br/>data.ts : données de démo<br/>actions locales seulement"]
    end
    PWA -- "HTTP + x-vigie-token<br/>lecture seule" --> API
    CORE["Exports du core banking<br/>(CSV / Excel)"] -- "import manuel (écran /imports)" --> FE
```

## 3. Modules Rust et responsabilités

Liste vérifiée dans `desktop/src-tauri/src/lib.rs:1-13` (13 modules déclarés) ; nombre de lignes et de tests mesurés dans les fichiers.

| Module | Lignes | Tests `#[test]` | Responsabilité (vérifiée) | Base |
|---|---|---|---|---|
| `lib.rs` | 606 | 0 | Point d'entrée : ouvre les bases (`lib.rs:491-518`), démarre l'API (`lib.rs:527-537`), charge l'assistant avec un repli « désactivé » (`lib.rs:539-549`), déclare 49 commandes. C'est le seul endroit où deux modules échangent des données : `decide_sanctions_match` vers PPE (`lib.rs:134-155`), `consolider_identites` (`lib.rs:303-314`), `evaluer_regles_locales` (`lib.rs:404-411`) | - |
| `network.rs` | 1 077 | 5 | Graphe personnes/comptes/mandats/flux, voisinage `WITH RECURSIVE` (`network.rs:16`, `network.rs:160`), projection `network_edges` (`network.rs:220`), import CSV/Excel des comptes et transactions (`network.rs:409-470`, `network.rs:644`, `network.rs:751`) | network |
| `identity.rs` | 2 758 | 18 | Criblage sanctions/PPE, rapprochement de dossiers, groupes d'identité, traduction vers le contrat `RetourModuleAvalDto` sans transport (`lib.rs:216-230`) | identity |
| `watchlist_onu.rs` | 443 | 3 | Import de la liste consolidée ONU (XML) ; instantané embarqué `desktop/src-tauri/assets/liste-onu-consolidee.xml` | identity |
| `ppe.rs` | 1 195 | 5 | Détection PPE par fonction déclarée, propagation familiale, validation humaine (`ppe_decision_log`, `migrations/006_ppe_schema.sql:77-84`) | identity (partagée, `lib.rs:502`) |
| `profilage.rs` (+ `profilage/demo.rs`, 292 l.) | 2 097 | 13 | Baseline par client, clôture de Tukey Q3 + 3×IQR (`profilage.rs:140`), seuils légaux 20 M / 15 M / 9 M FCFA (`profilage.rs:151-160`), consolidation par groupe d'identité (`profilage.rs:1085`), réévaluations | profilage |
| `regles.rs` | 874 | 7 | Règles locales (montant et période), versions (`migrations/010_regles_locales_schema.sql:52-59`), alertes | regles |
| `catalogue.rs` | 1 154 | 5 | Référentiel statique : 9 règles implémentées, 17 partielles, 27 planifiées, 1 hors périmètre (décompte des `statut:` dans le fichier) ; test `un_fondement_legal_nest_cite_que_pour_une_obligation` (`catalogue.rs:1105`) | aucune |
| `reports.rs` | 360 | 1 | PDF « rapport d'alerte » ; contrôle `actor.role == "conformite"` (`reports.rs:59`) | fichiers |
| `fiche_analyse.rs` | 452 | 4 | PDF « Fiche d'analyse de soupçon » (gabarit FECECAM) ; contrôle de rôle (`fiche_analyse.rs:74`) | fichiers |
| `declaration_soupcon.rs` | 1 728 | 3 | PDF « Déclaration de soupçon CENTIF » ; contrôle de rôle (`declaration_soupcon.rs:422`) | fichiers |
| `assistant/` (mod, ollama, prompt, tools) | 1 420 | 9 | Conversation avec Ollama ; URL limitée à la boucle locale (`ollama.rs:189-203`) ; contexte construit depuis `NetworkState` (`tools.rs:1`, `tools.rs:255-258`) ; rôle `conformite` exigé (`assistant/mod.rs:495`) | `assistant.yaml` |
| `api.rs` | 171 | 0 | Serveur Axum `0.0.0.0:4737` (`api.rs:141`), CORS toutes origines en GET (`api.rs:124-127`), jeton d'appairage stocké en clair dans `api-token.txt` (`api.rs:69-81`), deux routes (`api.rs:129-139`) | identity (lecture) |
| `schema_version.rs` | 47 | 2 | Garde-fou de migration (`PRAGMA user_version`) | toutes |

Total : **75 fonctions `#[test]`** dans `desktop/src-tauri/src/` (décompte des fichiers). Le README en annonce 66 (`README.md:965`) et le backlog 75 (`backlog.md:74`) : c'est le backlog qui est à jour. Ces tests n'ont pas été exécutés pour ce dossier.

### Les 4 bases SQLite

| Fichier (`lib.rs`) | Modules | Tables principales (migrations) |
|---|---|---|
| `vigie-coop-network.sqlite` (`lib.rs:491`) | `network.rs` | `parties`, `accounts`, `mandates`, `corporate_roles`, `transactions`, `network_edges`, `core_import_batches`, `core_import_errors` (`migrations/001_network_schema.sql`) |
| `vigie-coop-identity.sqlite` (`lib.rs:496`, `lib.rs:502`) | `identity.rs`, `ppe.rs` | `client_identities`, `watchlist_entries`, `sanctions_matches`, `identity_reconciliations` (`004`), `ppe_statuts`, `ppe_decision_log` (`006`), `watchlist_sources/names/name_components` (`008`) |
| `vigie-coop-profilage.sqlite` (`lib.rs:506`) | `profilage.rs` | `profil_categories`, `profil_clients`, `profil_transactions`, `profil_baseline`, `profil_alertes(_v2,_v3)`, `profil_reevaluations` (`009`, `011`-`013`) |
| `vigie-coop-regles.sqlite` (`lib.rs:514`) | `regles.rs` | `regles_locales`, `regles_locales_historique`, `regles_locales_alertes` (`010`) |

Chaque base est protégée par un `Mutex<Connection>` (`network.rs:139`, `identity.rs:769`, `ppe.rs:546`, `profilage.rs:745`, `regles.rs:240`). Le modèle est donc mono-poste et mono-utilisateur. Les données de démonstration sont réinjectées automatiquement si une base est vide (`network.rs:212`, `identity.rs:1141`, `profilage.rs:1770`). Il y a 13 migrations numérotées (`desktop/src-tauri/migrations/`).

## 4. API réseau (port 4737)

| Route | Auth | Réponse | Source |
|---|---|---|---|
| `GET /api/sante` | aucune | `{"statut":"ok","application":"VIGIE-Coop"}` | `api.rs:136`, `api.rs:151-153` |
| `GET /api/sanctions` | en-tête `x-vigie-token` égal au contenu de `api-token.txt`, sinon `401` | Correspondances `type_liste == "sanction"` sans décision | `api.rs:83-95`, `api.rs:160-171` |

**[Vérifié code]** L'API est en lecture seule et se limite aux sanctions. `ApiState` contient bien `profilage` et `regles`, mais ces champs sont marqués `#[allow(dead_code)]` (`api.rs:58-61`).
**[Vérifié code]** Limites de sécurité :
- l'API écoute sur `0.0.0.0` dès le démarrage, sans action de l'agent (`api.rs:141`) ;
- le trafic passe en HTTP sans TLS ;
- CORS accepte toutes les origines (`api.rs:124-127`) ;
- le jeton est comparé par un `==` simple, sans comparaison en temps constant (`api.rs:89`) ;
- aucune limite de tentatives ;
- le jeton ne tourne jamais (il est réutilisé indéfiniment, `api.rs:71-76`).

Une spécification formelle (OpenAPI) n'existe pas encore. Le tableau ci-dessus en tient lieu.

## 5. Trajet d'une donnée : import, détection, alerte, fiche, déclaration PDF

Le tableau décrit ce que le code fait réellement, étape par étape.

| Étape | Ce que fait le code | Preuve |
|---|---|---|
| 1. Import | L'écran `/imports` envoie le fichier en octets à `import_core_banking_file`. Le backend exige une session de conformité (`auth.rs`, `AuthState::exiger`), lit le CSV ou l'Excel, insère dans `parties`/`accounts` ou dans `transactions` de la base **réseau**, puis journalise le lot dans `core_import_batches` (`imported_by`) avec les erreurs ligne par ligne. La commande verse ensuite le lot au profilage (`passerelle_profilage.rs`, `ProfilageState::ingerer_import`), relance `detecter_tout` puis les règles locales, et trace le tout au journal d'audit | `lib.rs:66-75`, `network.rs:184-197`, `network.rs:409-470`, `network.rs:818`, `migrations/001_network_schema.sql:125-138` |
| 2. Détection | `detect_profils` (`lib.rs:266-269`) et `evaluer_regles_locales` (`lib.rs:404-411`) ne lisent que `profil_transactions` (base profilage). Cette table n'est alimentée **que** par `profilage/demo.rs:78`. **[Écart]** Une transaction importée à l'étape 1 n'est donc vue ni par le profilage ni par les règles locales : elle n'alimente que le graphe réseau et le contexte de l'assistant | `grep profil_transactions` : seules écritures dans `profilage/demo.rs:78` |
| 3. Alerte | La file `/alertes` assemble trois sources : les alertes de démonstration codées en dur (`desktop/src/views/alertes.ts:1`, `:54`, données de `desktop/src/data/mock.ts`), les alertes de profilage (`alertes.ts:76`) et celles des règles locales (`alertes.ts:95`). Les correspondances de sanctions n'y figurent pas : elles ont leur écran `/sanctions` | `desktop/src/views/alertes.ts:1-7` |
| 4. Dossier | `dossier-alerte.ts` ne lit que les données factices (`desktop/src/views/conformite/dossier-alerte.ts:1-2`). L'« accusé de lecture art. 19 » modifie l'objet en mémoire avec un nom codé en dur `KOSSOU A.` (`dossier-alerte.ts:32-37`) : rien n'est persisté | idem |
| 5. Fiche d'analyse | L'écran `/fiche-analyse` est pré-rempli côté frontend, puis `export_fiche_analyse_pdf` vérifie le rôle et écrit le PDF | `lib.rs:86-93`, `fiche_analyse.rs:74` |
| 6. Déclaration PDF | `/declaration-centif` puis `export_declaration_soupcon_pdf` (contrôle de rôle, PDF). Aucune transmission automatique. L'export n'est pas journalisé en base (aucun `INSERT` dans les trois modules PDF) | `lib.rs:95-102`, `declaration_soupcon.rs:422` |

**[Vérifié code] Alerte de démonstration `al-011` (MEDJI Constant)** : elle est codée en dur dans `desktop/src/data/mock.ts:26-45`, avec ses motifs, son explication, ses transactions `tx-30` à `tx-36` et une échéance fixe « 9 h 15 ». Le client MEDJI n'existe dans aucune base Rust : on ne le trouve que dans les données de test des PDF (`reports.rs:329`, `fiche_analyse.rs:365`, `declaration_soupcon.rs:1588`). Les profils de démonstration du profilage sont KOUASSI (deux comptes, consolidation), ADEYEMI, BOUKARI, DIALLO, etc. (`profilage/demo.rs:165-292`).

## 6. Choix techniques et justification

### Budgets de `config/performance.yaml`

Le fichier fixe un matériel cible : 2 cœurs à 2 GHz, 4 Go de RAM dont 1 Go alloué à l'application, disque mécanique, pas de GPU, réseau intermittent (`config/performance.yaml:28-36`). Il fixe aussi une volumétrie cible : 15 000 clients en nominal, 50 000 au plafond, 3 000 transactions par jour en pointe, 3 M de transactions d'historique (`:46-54`). Les choix suivants y répondent :

| Choix | Justification (budget) | État dans le code |
|---|---|---|
| Tauri 2 + Rust plutôt qu'Electron | RAM allouée 1 Go, plafond 1,5 Go (`performance.yaml:32-33`), démarrage cible 2 s (`:70-72`) | Choix effectif (`tauri.conf.json`). Budgets **non mesurés** |
| SQLite embarqué (`rusqlite` bundled), une base par module | Poste isolé, réseau intermittent (`:36`), aucune installation système | Effectif (`lib.rs:491-518`) |
| Détection déterministe (Tukey, seuils), pas d'apprentissage en flux | `apprentissage_en_flux: false` (`:227`), scoring unitaire 20 ms (`:109-112`) | Effectif (`profilage.rs:140`, `:151-160`) |
| Blocage (blocking) pour le rapprochement d'identité | Sans blocage, 1,25 milliard de comparaisons à 50 000 clients (`:217-221`) ; bloc de 200 au plus (`:196`) | Mentionné dans le code (`identity.rs:671`) |
| Graphe borné à une profondeur de 2, pas de centralité ni de détection de communautés | `graphe_profondeur_maximum: 2` (`:191`), métriques interdites (`:239-245`) | `get_network` accepte `max_depth`, 2 par défaut (`lib.rs:51`). Le plafond de 40 sommets n'a pas été vérifié |
| LLM local, processus externe Ollama, optionnel | `assistant_redaction.processus_externe: true` (`:247-255`), pas de GPU | Effectif : boucle locale (`ollama.rs:189-203`), assistant désactivé sans bloquer l'application (`lib.rs:544-548`) |
| Traitements coûteux la nuit (22 h-5 h) | `traitements_differes` (`:143-175`) | **Non implémenté** : aucun ordonnanceur. Les détections sont lancées à la demande (bouton « Actualiser moteurs », `alertes.ts:189`) |
| Mode dégradé (mémoire 1 200 Mo, latence 3 s) et journal de performance | `:274-304` | **Non implémenté** |

**[Écart] `config/performance.yaml` n'est lu par aucun code** : `grep performance` dans `desktop/src-tauri/src`, `desktop/src` et `mobile/src` ne trouve qu'une mention en commentaire (`identity.rs:671`). C'est un document de conception, pas une configuration active. Ses budgets n'ont jamais été mesurés sur le matériel cible : la seule mesure citée est un temps de chargement de l'assistant à froid d'environ 114 s, affirmé par `README.md` §11 et non vérifié.

### Autres choix

- **Aucune lecture croisée entre les bases** : les échanges passent par `lib.rs`. **[Vérifié code]**
- **Aucun blocage automatique** : les décisions sur sanctions, PPE, fusions et réévaluations sont des commandes explicites (`lib.rs:133-155`, `:245-264`, `:331-339`). **[Vérifié code]**
- **PDF générés en interne** avec `printpdf` (`Cargo.toml`), sans service externe. **[Vérifié code]**
- **`tauri-plugin-sql` retiré** : les capacités IPC se limitent à `core:default` et `opener:default` (`desktop/src-tauri/capabilities/default.json`). **[Vérifié code]**

## 7. Limites connues

### Constats vérifiés dans le code

**(a) Rôles transmis par le frontend, sans session serveur.** **[Vérifié code]**
La connexion est vérifiée par le backend Rust (`desktop/src-tauri/src/auth.rs`, exigence S03). Les comptes sont dans `vigie-coop-auth.sqlite` (migration `014_auth_schema.sql`), avec une empreinte PBKDF2-HMAC-SHA256 du mot de passe (600 000 itérations, sel aléatoire, comparaison en temps constant par `ring`) ; cinq échecs bloquent le compte une minute. La session est tenue en mémoire par Rust : le frontend n'en garde qu'une copie d'affichage (`desktop/src/auth.ts`) et ne transmet plus ni nom ni rôle. Chaque commande métier appelle `AuthState::exiger`, qui refuse l'appel sans session, avec une session verrouillée (écran de veille, `verrouillage.ts`) ou expirée (30 min sans commande), ou avec un rôle insuffisant ; le nom tracé dans `decide_par`, `valide_par`, `cree_par` et `imported_by` est celui de la session. Le rôle exigé par commande est listé dans `docs/API.md` §7. Reste hors de ce contrôle : le mobile, dont la ré-authentification compare encore le mot de passe `demo` côté client (`mobile/src/auth.ts:50-51`).

Chaque action réussie d'un agent est ensuite inscrite au journal d'audit (`desktop/src-tauri/src/journal.rs`, base `vigie-coop-journal.sqlite`, migration `015_journal_audit.sql`, exigence S11) : horodatage UTC, identifiant, nom et rôle tirés de la session, action, objet (`alerte:…`, `client:…`, `sanctions:…`) et détails. Des déclencheurs SQLite refusent toute modification ou suppression, et chaque ligne porte l'empreinte SHA-256 de son contenu et de la précédente ; `verifier_journal` recalcule la chaîne et signale la première rupture. L'écran conformité « Journal d'audit » (`views/conformite/journal.ts`) affiche les entrées et lance la vérification.

**(b) Les transactions importées n'alimentent pas `profil_transactions`.** **[Vérifié code]**
L'import écrit dans `transactions` de la base réseau (`network.rs:818`). `profil_transactions` n'est écrite que par `profilage/demo.rs:78`. Le profilage la lit (`profilage.rs:353`, `:1100`, `:1326`) et les règles locales aussi, via `toutes_transactions` (`profilage.rs:1097`, `lib.rs:409`). En pratique, sur des données réelles importées, le profilage comportemental et les règles locales ne produisent aucune alerte.

**(c) L'alerte de démonstration `al-011` est codée dans `desktop/src/data/mock.ts`.** **[Vérifié code]**
Elle est définie en `desktop/src/data/mock.ts:26-45`, et son client figure dans `desktop/src/data/clients.ts:497`. Le fichier se présente lui-même comme « Données factices […] À remplacer » (`mock.ts:1-2`). Vingt fichiers de vues ou de composants importent `data/mock` ou `data/clients` (tableau de bord, dossier d'alerte, fiche client, rapports, validation, tous les écrans front officer).

### Autres limites

| Limite | Source |
|---|---|
| API en HTTP clair, écoute sur `0.0.0.0` par défaut, CORS ouvert | `api.rs:124-127`, `api.rs:141` |
| Bases SQLite et jeton non chiffrés ; aucune sauvegarde | Aucun code de chiffrement ni de sauvegarde trouvé ; `README.md:919-922` |
| Pas de journal des lectures ni des exports PDF, alors que `performance.yaml:286` le classe « jamais abandonné » | Pas de table de ce type dans les migrations |
| Actions mobiles (prise en charge, gel) seulement en mémoire locale | `mobile/src/main.ts:429-439` |
| `Mutex<Connection>` : un seul utilisateur à la fois | §3 |
| Listes PPE fictives, liste GAFI figée au 19 juin 2026, ONU mise à jour à la main | `README.md` §16, `lib.rs:160-170` |
| Pas d'installateur publié (cible `nsis` configurée mais non livrée), pas de CI | `tauri.conf.json` `bundle.targets`, aucun fichier CI dans le dépôt |
| Fichiers cités par le README absents du dépôt : `Note_presentation_projet.pdf`, `logo.png`, `DECLARATION_D_OPERATION_SUSPECTE.pdf` (seul le `.docx` existe) | `README.md:83`, `:361-363` |
