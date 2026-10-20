# API réseau de VIGIE-Coop

Ce document accompagne le contrat [`openapi.yaml`](openapi.yaml) (OpenAPI 3.1),
qui fait foi pour les formats. Il répond à l'exigence CIF S05 (« API
documentée »). Chaque affirmation renvoie au code (`fichier:ligne`, chemins
relatifs à la racine du dépôt). Les données d'exemple sont fictives.

## 1. Rôle

Le poste desktop (Tauri 2) démarre en tâche de fond un petit serveur HTTP
(Axum) qui donne à l'application mobile de l'agent de conformité un accès en
**lecture seule** aux correspondances de sanctions détectées sur le poste
(`desktop/src-tauri/src/api.rs:16-21`, démarrage dans
`desktop/src-tauri/src/lib.rs:519-536`). Le serveur n'a pas de logique
métier propre : la route appelle `IdentityState::list_sanctions_matches`,
la même fonction que la commande Tauri du même nom (`api.rs:161`,
`lib.rs:110-115`).

Un échec de démarrage (port occupé, par exemple) est seulement journalisé
et n'empêche pas l'application desktop de fonctionner (`api.rs:106-108`,
`lib.rs:531-535`).

| Élément | Valeur | Source |
|---|---|---|
| Protocole | HTTP (pas de TLS) | `api.rs:141-146` |
| Adresse d'écoute | `0.0.0.0:4737` | `api.rs:51`, `api.rs:141` |
| Méthodes | `GET` uniquement | `api.rs:126`, `api.rs:130`, `api.rs:136` |
| Format | JSON (`application/json`) | `api.rs:7`, `api.rs:152`, `api.rs:167` |
| Authentification | en-tête `x-vigie-token` | `api.rs:53`, `api.rs:83-95` |

## 2. Portée volontairement limitée aux sanctions

Seules les correspondances de **sanctions** encore **sans décision** sont
exposées : la route filtre `typeListe == "sanction"` et `decision` vide
(`api.rs:163-166`). Sont exclus par choix :

- le profilage comportemental et les règles locales : l'état est transmis
  au serveur mais marqué « réservé aux futures routes », aucune route ne
  l'utilise (`api.rs:56-63`, `api.rs:23-28`) ;
- les statuts PPE (art. 29, jamais bloquants ni « sans délai »)
  (`api.rs:155-159`) ;
- toute écriture : les décisions restent des commandes Tauri prises depuis
  le desktop (`api.rs:48-49`, commande `decide_sanctions_match`,
  `lib.rs:134-158`).

Justification portée par le code : le gel « sans délai » est la seule
catégorie dont le délai justifie de suivre l'agent hors de l'agence, et
chaque route supplémentaire fait sortir davantage d'informations de
conformité (`api.rs:23-28`). Côté mobile, le délai de traitement est fixé
à 24 h (`mobile/src/network-api.ts:23-25`).

## 3. Routes

| Route | Authentification | Réponses | Source |
|---|---|---|---|
| `GET /api/sante` | aucune | `200` | `api.rs:133-136`, `api.rs:151-153` |
| `GET /api/sanctions` | `x-vigie-token` | `200`, `401`, `500` | `api.rs:129-131`, `api.rs:160-171` |

Une route inconnue reçoit la réponse par défaut d'Axum (`404`, corps vide) ;
aucun gestionnaire de repli n'est déclaré (`api.rs:135-139`, « À vérifier »
sur le comportement exact d'Axum, non exécuté).

### 3.1 `GET /api/sante`

Publique, pour que le mobile vérifie que le poste répond avant même de
connaître le jeton (`api.rs:133-134`). Réponse constante (`api.rs:152`) :

```json
{ "statut": "ok", "application": "VIGIE-Coop" }
```

### 3.2 `GET /api/sanctions`

Sans paramètre ni pagination. Renvoie un tableau de `SanctionsMatchView`
(`desktop/src-tauri/src/identity.rs:705-725`) dont les clés sont en
camelCase (`#[serde(rename_all = "camelCase")]`, `identity.rs:706`).
Chaque élément contient un tableau `champs` de `ChampComparaison`
(camelCase, `identity.rs:239-248`) dont le `verdict` est en minuscules :
`exact`, `proche`, `absent`, `different` (`identity.rs:230-237`).

Points à connaître :

- `decision`, `decisionMotif`, `decidePar`, `decideLe` sont toujours
  présents, à `null` (pas de `skip_serializing_if`) ; `decision` est
  toujours `null` sur cette route à cause du filtre (`api.rs:165`).
- `similarite` est dans ]0 ; 1[ (fonction logistique, `identity.rs:47-49`,
  `identity.rs:563`) ; seuil d'enregistrement 0,35 (`identity.rs:38`,
  `identity.rs:1754`).
- `detecteLe` vient de SQLite `CURRENT_TIMESTAMP` (`identity.rs:1763`) :
  format `AAAA-MM-JJ HH:MM:SS`, UTC, sans fuseau. Le mobile remplace
  l'espace par `T` avant de parser (`network-api.ts:78-82`) ; il interprète
  alors l'heure comme locale, d'où un décalage possible d'une heure au
  Bénin (UTC+1) (« À vérifier » sur poste réel).
- Ordre : similarité décroissante (`identity.rs:1899`).

Exemple de réponse `200` (fictif, abrégé à deux champs) :

```json
[
  {
    "id": "sm_ci-demo-0042_wl-demo-0007",
    "clientIdentityId": "ci-demo-0042",
    "clientNomComplet": "HOUNKPATIN-FICTIF Codjo Aristide",
    "watchlistEntryId": "wl-demo-0007",
    "typeListe": "sanction",
    "source": "Liste de démonstration (fictive)",
    "versionListe": "DEMO-2026-10-15",
    "motif": "Entrée fictive créée pour la documentation de l'API.",
    "similarite": 0.788,
    "champs": [
      { "libelle": "Nom et prénoms", "valeurA": "HOUNKPATIN-FICTIF Codjo Aristide",
        "valeurB": "Codjo Aristide HOUNKPATEN-FICTIF", "verdict": "proche",
        "jaroWinkler": 0.94, "levenshtein": 1 },
      { "libelle": "Lieu de naissance", "valeurA": "Abomey",
        "valeurB": "Non renseigné", "verdict": "absent",
        "jaroWinkler": null, "levenshtein": null }
    ],
    "decision": null,
    "decisionMotif": null,
    "decidePar": null,
    "decideLe": null,
    "detecteLe": "2026-10-20 07:42:05"
  }
]
```

Réponse `401` (jeton absent ou faux, message constant, `api.rs:92`) :

```json
{ "erreur": "Jeton d'appairage manquant ou invalide." }
```

Réponse `500` (erreur de lecture de la base, message interne renvoyé tel
quel, `api.rs:102-104`, `api.rs:169`) :

```json
{ "erreur": "database is locked" }
```

## 4. Authentification et appairage

- **En-tête** : `x-vigie-token: <JETON>` (`api.rs:53`). Le middleware
  compare la valeur reçue au jeton du poste, à l'identique
  (`api.rs:83-95`) ; il n'est appliqué qu'à `/api/sanctions`
  (`route_layer`, `api.rs:129-131`).
- **Génération** : au premier démarrage, 64 caractères hexadécimaux (deux
  UUID v4 concaténés, `api.rs:77`), écrits dans un fichier ; réutilisé tel
  quel aux démarrages suivants (`api.rs:69-81`). Pas de rotation ni
  d'expiration automatiques : pour révoquer, supprimer le fichier et
  redémarrer le desktop, puis ressaisir le nouveau jeton sur le mobile
  (déduit de `api.rs:71-80`, « À vérifier » en pratique).
- **Emplacement du fichier** : `api-token.txt` (`api.rs:52`) dans le
  répertoire de données de l'application, `app.path().app_data_dir()`
  (`lib.rs:485-490`, `lib.rs:530`). L'identifiant Tauri est
  `com.cif.vigiecoop` (`desktop/src-tauri/tauri.conf.json:5`) ; selon la
  convention Tauri 2, cela donne typiquement
  `%APPDATA%\com.cif.vigiecoop\api-token.txt` sous Windows et
  `~/.local/share/com.cif.vigiecoop/api-token.txt` sous Linux (« À
  vérifier » sur un poste installé). Au démarrage, le desktop écrit sur la
  sortie d'erreur le **chemin** du fichier, pas sa valeur (`api.rs:116-119`).
- **Côté mobile** : l'adresse du poste et le jeton sont saisis une fois
  (bouton « Poste de conformité ») et conservés dans le `localStorage` du
  navigateur sous `vigiecoop.mobile.adresse_poste` et
  `vigiecoop.mobile.jeton_poste` (`network-api.ts:33-66`). Le mobile
  n'appelle que `GET <adresse>/api/sanctions` avec l'en-tête
  `x-vigie-token` (`network-api.ts:96-99`), délai 4 s
  (`network-api.ts:21`, `93-94`), toutes les 20 s tant que la file
  d'attente est affichée (`network-api.ts:22`, `143-150`). Il n'utilise que
  `id`, `clientIdentityId`, `clientNomComplet`, `typeListe`, `source`,
  `motif`, `detecteLe` (`network-api.ts:68-76`). Il n'appelle pas
  `/api/sante`. Toute erreur (réseau, 401, 500) est silencieuse : la file
  locale reste inchangée (`network-api.ts:100`, `128-131`).

## 5. Limites de sécurité actuelles

1. **HTTP non chiffré.** Le serveur est lancé par `axum::serve` sur un
   `TcpListener` brut, sans TLS (`api.rs:141-148`). Le jeton et les
   correspondances de sanctions circulent en clair : quiconque capture le
   trafic les lit. Toute exposition hors de l'agence doit passer par un
   tunnel chiffré, un VPN ou un reverse proxy TLS mis en place par
   l'institution (`api.rs:30-38`).
2. **Écoute sur toutes les interfaces.** `SocketAddr::from(([0, 0, 0, 0],
   PORT))` (`api.rs:141`) : le port 4737 est joignable depuis tout réseau
   auquel le poste est connecté, dès le lancement de l'application, sans
   action de l'agent (`lib.rs:530-536`).
3. **CORS permissif.** `allow_origin(Any)`, méthode `GET`, en-têtes
   `content-type` et `x-vigie-token` (`api.rs:122-127`). N'importe quelle
   page web ouverte sur un appareil du réseau peut donc tenter des appels ;
   seul le jeton protège les données.
4. **Jeton unique et statique**, partagé par tous les mobiles appairés,
   sans expiration ni journal d'accès (`api.rs:69-81`, aucun journal dans
   `api.rs`). La comparaison utilise `==`, non à temps constant
   (`api.rs:89`).
5. **Jeton stocké en clair** dans `api-token.txt` sur le poste
   (`api.rs:78`) et dans le `localStorage` du mobile
   (`network-api.ts:60-63`).
6. **Pas de limitation de débit** ni de blocage après échecs : aucune
   couche de ce type dans `api.rs:124-139`.
7. **Message d'erreur interne exposé** en `500` (`api.rs:102-104`).
8. **Contenu mixte** : une PWA servie en HTTPS ne peut pas appeler cette API
   en HTTP (constat du `README.md:766-779`, non vérifié ici par exécution).

## 6. Exemples de requêtes

Remplacer `192.168.1.20` par l'adresse du poste et `<JETON>` par le contenu
de `api-token.txt` (ne jamais coller le jeton dans un document, un ticket
ou un dépôt).

### curl (Linux, macOS, Git Bash)

```bash
# Disponibilité (public)
curl -i http://192.168.1.20:4737/api/sante

# Correspondances de sanctions (jeton requis)
curl -i -H "x-vigie-token: <JETON>" http://192.168.1.20:4737/api/sanctions

# Sans jeton : 401 attendu
curl -i http://192.168.1.20:4737/api/sanctions
```

### PowerShell (Windows)

Utiliser `curl.exe` et non l'alias `curl` (qui pointe vers
`Invoke-WebRequest` dans Windows PowerShell 5.1).

```powershell
# Disponibilité (public)
curl.exe -i http://192.168.1.20:4737/api/sante

# Lire le jeton depuis le fichier du poste, sans l'afficher
$jeton = (Get-Content "$env:APPDATA\com.cif.vigiecoop\api-token.txt" -Raw).Trim()
curl.exe -i -H "x-vigie-token: $jeton" http://192.168.1.20:4737/api/sanctions

# Sans jeton : 401 attendu
curl.exe -i http://192.168.1.20:4737/api/sanctions
```

Le chemin `%APPDATA%\com.cif.vigiecoop` est « À vérifier » (voir §4).

## 7. Annexe : commandes Tauri internes (pas une API réseau)

Les commandes ci-dessous sont enregistrées par `tauri::generate_handler!`
(`lib.rs:964`). Elles ne sont **pas** exposées sur le réseau : elles ne
sont appelables que par le frontend de la fenêtre desktop via le pont IPC
de Tauri (`invoke`), depuis les fichiers `desktop/src/*-api.ts`. Les noms de
paramètres sont ceux attendus côté JavaScript : les commandes déclarées avec
`rename_all = "camelCase"` reçoivent par exemple `coopecId` pour
`coopec_id`. Les paramètres `State`/`AppHandle` injectés par Tauri sont
omis. « `Option` » signifie paramètre facultatif.

**Contrôle d'accès (S03).** Le rôle n'est plus un paramètre : chaque
commande lit l'agent connecté dans la session tenue par Rust
(`auth.rs`, `AuthState::exiger`). Sans session ouverte et non verrouillée,
ou avec un rôle insuffisant, la commande est refusée avant tout accès aux
données. Les champs d'auteur enregistrés (`decide_par`, `valide_par`,
`cree_par`, `imported_by`) reçoivent le nom de cet agent. Les colonnes
« Rôle exigé » et « Source » sont générées depuis `lib.rs`.

### Session de l'agent (S03)

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `se_connecter` | `identifiant: String`, `motDePasse: String` | `SessionView` | tout agent connecté | `lib.rs:667-684` |
| `se_deconnecter` | aucun | `()` | tout agent connecté | `lib.rs:686-692` |
| `session_courante` | aucun | `Option<SessionView>` | aucun (ouverture de session) | `lib.rs:694-697` |
| `verrouiller_session` | aucun | `()` | tout agent connecté | `lib.rs:699-705` |
| `deverrouiller_session` | `motDePasse: String` | `SessionView` | tout agent connecté | `lib.rs:707-725` |
| `comptes_existent` | aucun | `bool` | aucun (ouverture de session) | `lib.rs:727-730` |
| `creer_premier_compte` | `identifiant: String`, `nom: String`, `reseau: String`, `coopec: String`, `agence: String`, `motDePasse: String` | `SessionView` | tout agent connecté | `lib.rs:732-747` |

### Journal d'audit (S11)

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `accuser_lecture_alerte` | `alerteId: String` | `EntreeJournal` | conformité | `lib.rs:753-767` |
| `lister_journal` | `limite: Option<usize>`, `objet: Option<String>` | `Vec<EntreeJournal>` | conformité | `lib.rs:769-778` |
| `verifier_journal` | aucun | `VerificationJournal` | conformité | `lib.rs:780-787` |

### Réseau de relations et import

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `get_network` | `partyId: String`, `maxDepth: Option<u8>` | `NetworkGraph` | conformité | `lib.rs:51-60` |
| `list_network_parties` | aucun | `Vec<NetworkPartySummary>` | conformité | `lib.rs:62-69` |
| `refresh_network_projection` | aucun | `usize` | conformité | `lib.rs:71-81` |
| `import_core_banking_file` | `kind: CoreImportKind`, `fileName: String`, `bytes: Vec<u8>` | `CoreImportResult` | conformité | `lib.rs:89-144` |

### Exports PDF

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `export_alert_report_pdf` | `report: AlertReportInput` | `AlertReportExport` | conformité | `lib.rs:146-158` |
| `export_fiche_analyse_pdf` | `fiche: FicheAnalyseInput` | `FicheAnalyseExport` | conformité | `lib.rs:160-172` |
| `export_declaration_soupcon_pdf` | `declaration: DeclarationSoupconInput` | `DeclarationSoupconExport` | conformité | `lib.rs:174-186` |

### Sanctions et listes réglementaires

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `detect_sanctions_matches` | aucun | `usize` | conformité | `lib.rs:188-198` |
| `list_sanctions_matches` | `coopecId: Option<String>` | `Vec<SanctionsMatchView>` | conformité | `lib.rs:200-208` |
| `cribler_identite` | `saisie: IdentiteSaisie` | `Vec<SanctionsMatchView>` | tout agent connecté | `lib.rs:216-227` |
| `decide_sanctions_match` | `id: String`, `decision: String`, `decisionMotif: String` | `()` | conformité | `lib.rs:242-272` |
| `importer_liste_onu` | `xml: String` | `ResultatImportOnu` | conformité | `lib.rs:277-293` |
| `get_watchlist_health` | aucun | `Vec<WatchlistHealthView>` | tout agent connecté | `lib.rs:295-302` |

### Rapprochement d'identités

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `rechercher_identite_doublons` | `saisie: IdentiteSaisie` | `Vec<ReconciliationView>` | tout agent connecté | `lib.rs:229-240` |
| `detect_identity_reconciliations` | aucun | `usize` | conformité | `lib.rs:304-314` |
| `list_identity_reconciliations` | `coopecId: Option<String>` | `Vec<ReconciliationView>` | conformité | `lib.rs:316-324` |
| `decide_identity_reconciliation` | `id: String`, `decision: String` | `()` | conformité | `lib.rs:326-351` |
| `consolider_identites` | aucun | `usize` | conformité | `lib.rs:487-503` |
| `list_groupes_identite` | aucun | `Vec<GroupeIdentite>` | conformité | `lib.rs:505-512` |
| `list_signaux_module_aval` | aucun | `Vec<SignalModuleAval>` | conformité | `lib.rs:359-369` |

### Personnes politiquement exposées (PPE)

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `detect_ppe_statuts` | aucun | `usize` | conformité | `lib.rs:371-381` |
| `list_ppe_statuts` | `coopecId: Option<String>` | `Vec<PpeStatutView>` | conformité | `lib.rs:383-391` |
| `approuver_ppe_statut` | `id: String`, `originePatrimoine: String`, `origineFonds: String` | `()` | conformité | `lib.rs:393-410` |
| `rejeter_ppe_statut` | `id: String`, `motif: String` | `()` | conformité | `lib.rs:412-423` |

### Profilage comportemental

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `detect_profils` | aucun | `usize` | conformité | `lib.rs:425-435` |
| `list_profil_categories` | aucun | `Vec<CategorieView>` | conformité | `lib.rs:437-444` |
| `list_profil_clients` | aucun | `Vec<ProfilClientView>` | conformité | `lib.rs:446-453` |
| `list_profil_alertes` | aucun | `Vec<AlerteProfilView>` | conformité | `lib.rs:455-462` |
| `get_profil_detail` | `clientId: String` | `ProfilDetail` | conformité | `lib.rs:464-476` |
| `proposer_reevaluations` | aucun | `usize` | conformité | `lib.rs:514-524` |
| `list_profil_reevaluations` | aucun | `Vec<ReevaluationView>` | conformité | `lib.rs:526-533` |
| `decider_reevaluation` | `id: String`, `decision: String` | `()` | conformité | `lib.rs:535-546` |

### Catalogue réglementaire

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `list_catalogue_regles` | aucun | `Vec<RegleCatalogue>` | tout agent connecté | `lib.rs:551-555` |
| `list_catalogue_scenarios` | aucun | `Vec<ScenarioCatalogue>` | tout agent connecté | `lib.rs:557-561` |
| `get_catalogue_synthese` | aucun | `SyntheseCatalogue` | tout agent connecté | `lib.rs:563-567` |

### Règles locales

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `creer_regle_locale` | `entree: RegleLocaleInput` | `RegleLocaleView` | conformité | `lib.rs:569-580` |
| `modifier_regle_locale` | `id: String`, `entree: RegleLocaleInput` | `RegleLocaleView` | conformité | `lib.rs:582-594` |
| `changer_statut_regle_locale` | `id: String`, `statut: String` | `()` | conformité | `lib.rs:596-607` |
| `list_regles_locales` | aucun | `Vec<RegleLocaleView>` | conformité | `lib.rs:609-616` |
| `historique_regle_locale` | `regleId: String` | `Vec<HistoriqueRegleView>` | conformité | `lib.rs:618-626` |
| `evaluer_regles_locales` | aucun | `usize` | conformité | `lib.rs:631-648` |
| `list_regles_locales_alertes` | aucun | `Vec<AlerteRegleView>` | conformité | `lib.rs:650-657` |

### Assistant IA local

| Commande | Paramètres | Retour | Rôle exigé | Source |
|---|---|---|---|---|
| `ai_health` | aucun | `AiHealth` | tout agent connecté | `lib.rs:789-796` |
| `warm_up_ai` | aucun | `()` | tout agent connecté | `lib.rs:802-810` |
| `get_ai_config` | aucun | `AssistantConfig` | conformité | `lib.rs:812-819` |
| `update_ai_config` | `config: AssistantConfig` | `AssistantConfig` | conformité | `lib.rs:821-832` |
| `start_ai_conversation` | `scope: CaseScope` | `ConversationStarted` | conformité | `lib.rs:834-852` |
| `send_ai_message` | `conversationId: String`, `message: String` | `AssistantReply` | conformité | `lib.rs:854-866` |
| `clear_ai_conversation` | `conversationId: String` | `()` | conformité | `lib.rs:868-876` |

Toutes les commandes faillibles renvoient `Result<_, String>` : en cas
d'échec, la promesse `invoke` est rejetée avec le message texte. Le détail
des types (`IdentiteSaisie`, `RegleLocaleInput`, etc.) est dans les modules
Rust correspondants et n'est pas repris ici (« À vérifier » si un contrat
détaillé de l'IPC est attendu).

## 8. Maintenance du contrat

Toute modification de `api.rs` (routes, en-tête, port, corps d'erreur) ou
des structures `SanctionsMatchView`, `ChampComparaison`, `Verdict`
(`identity.rs`) doit être répercutée dans `docs/openapi.yaml` et dans ce
document, ainsi que dans l'interface `SanctionApi` du mobile
(`network-api.ts:68-76`).
