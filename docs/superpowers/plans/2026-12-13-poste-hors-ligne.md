# Poste sans réseau : plan de réalisation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** le poste continue de fonctionner sans réseau avec un compte de la base centrale (connexion, lectures, écritures en file), et se resynchronise seul au retour du réseau.

**Architecture:** une nouvelle base locale `vigie-coop-central-cache.sqlite` (module `cache_central.rs`) garde la dernière copie de chaque lecture centrale, la file des écritures et l'identité hors ligne. `central_lire` / `central_appeler` (lib.rs) passent par elle ; `suivre_centrale` reprend la session et vide la file au retour du réseau. Les écrans changent peu.

**Tech Stack:** Rust (Tauri 2, rusqlite via `base::ouvrir`, reqwest), TypeScript sans framework.

**Spec:** `docs/superpowers/specs/2026-12-13-hors-ligne-design.md`

## Global Constraints

- Aucun nouveau test automatisé (demande de l'équipe) ; vérification par `cargo check`, `npm run build` (desktop) et essai manuel.
- Connexion hors ligne seulement si la dernière connexion avec code sur ce poste date de **moins de 7 jours**.
- Mention de copie : **« données du JJ/MM à HHhMM »**, en gris ; jamais « injoignable » ni « connexion coupée ».
- Fonctions grisées hors ligne : libellé **« nécessite Internet »**.
- Barre d'état hors ligne : au plus **« N action(s) en attente d'envoi »**.
- Les dispositions à effet réel sont mises en file comme les autres (décision de l'équipe).
- Toute base nouvelle s'ouvre par `crate::base::ouvrir` (chiffrée dans l'installateur).

## Review Focus

1. Mot de passe changé sur le serveur pendant que le poste était hors ligne : à la reprise, le jeton de renouvellement est refusé → session centrale fermée proprement, file conservée, retour à l'écran de connexion au prochain appel (pas de boucle).
2. Deux agents sur le même poste : la file ne part qu'avec une session du compte qui l'a remplie (`identifiant`), comme `actes_en_attente`.
3. Acte refusé à l'envoi (dossier déjà validé, disposition déjà prise) : retiré de la file, refus inscrit au journal local, compteur « refusés » visible une fois dans la barre d'état.
4. Lecture jamais faite en ligne (cache vide) et réseau absent : l'écran reçoit une erreur claire « Pas encore de copie sur ce poste : nécessite Internet une première fois », pas un écran blanc.
5. Erreur serveur non réseau (403, règle d'accès) en ligne : ne doit PAS être mise en file ni masquée par la copie ; renvoyée telle quelle.

---

### Task 1: Base locale du cache central

**Files:**
- Create: `desktop/src-tauri/src/cache_central.rs`
- Modify: `desktop/src-tauri/src/lib.rs` (mod, ouverture au démarrage, `app.manage`)
- Modify: `desktop/src-tauri/src/base.rs` (`FICHIERS_BASES` : ajouter `vigie-coop-central-cache.sqlite`)

**Interfaces:**
- Produces:
  - `pub struct CacheCentral` ; `CacheCentral::open(path: &Path) -> Result<Self, String>`
  - `garder(&self, cle: &str, valeur: &serde_json::Value) -> Result<(), String>`
  - `copie(&self, cle: &str) -> Result<Option<(serde_json::Value, String /*le, RFC3339*/)>, String>`
  - `modifier_copie(&self, cle: &str, f: impl FnOnce(&mut serde_json::Value)) -> Result<(), String>`
  - `mettre_en_file(&self, identifiant: &str, fonction: &str, parametres: &serde_json::Value, libelle: &str) -> Result<(), String>`
  - `file(&self, identifiant: &str) -> Result<Vec<(i64, String /*fonction*/, serde_json::Value, String /*le*/)>, String>`
  - `retirer(&self, id: i64) -> Result<(), String>` ; `nombre_en_file(&self) -> Result<usize, String>`
  - `garder_identite(&self, id: &IdentiteHorsLigne) -> Result<(), String>` ; `identite(&self, identifiant: &str) -> Result<Option<IdentiteHorsLigne>, String>` ; `oublier_identite(&self, identifiant: &str)`
  - `pub struct IdentiteHorsLigne { identifiant, email, empreinte /*PBKDF2 comme auth.rs*/, rafraichissement, profil: serde_json::Value /*SessionView*/, code_valide_le: String }`

- [ ] **Step 1:** Tables `lectures(cle TEXT PK, valeur TEXT, le TEXT)`, `file(id INTEGER PK AUTOINCREMENT, identifiant, fonction, parametres, libelle, le)`, `identites(identifiant PK, email, empreinte, rafraichissement, profil, code_valide_le)` ; une `Mutex<Connection>` comme les autres états.
- [ ] **Step 2:** Rendre `auth::calculer_empreinte` et `auth::verifier_empreinte` `pub(crate)` pour les réutiliser.
- [ ] **Step 3:** Ouvrir `app_data_dir/vigie-coop-central-cache.sqlite` après `preparer_cle`, `app.manage(cache)`.
- [ ] **Step 4:** `cargo check` sans erreur.
- [ ] **Step 5:** Commit `feat(poste): base locale du cache central`.

### Task 2: Lectures servies depuis la copie

**Files:**
- Modify: `desktop/src-tauri/src/lib.rs` (`central_lire`, `central_appeler`, nouvelle commande `etat_hors_ligne`)
- Modify: `desktop/src-tauri/src/central.rs` (`ERREUR_RESEAU` : texte neutre « Base centrale non joignable pour le moment. » ; `pub const FONCTIONS_LECTURE: &[&str]`)

**Interfaces:**
- Consumes: `CacheCentral::garder`, `copie`.
- Produces:
  - `FONCTIONS_LECTURE = ["vigie_liste_clients", "vigie_client", "vigie_pieces", "vigie_ppe_liste", "vigie_ppe_listes", "vigie_ppe_reglages", "vigie_reseau"]` ; toute autre fonction de `FONCTIONS` est une écriture.
  - Clé de cache : `"lire:" + ressource` ou `"fn:" + fonction + ":" + parametres (JSON trié)`.
  - Commande `etat_hors_ligne() -> { horsLigne: bool, copieDu: Option<String>, enAttente: usize, refuses: usize }` (état mémoire `EtatHorsLigne` mis à jour par chaque lecture et par `suivre_centrale`).
  - Lecture : en ligne → garder puis renvoyer ; `Err(ERREUR_RESEAU)` → copie si elle existe (et `horsLigne = true`, `copieDu = le`), sinon `Err("Pas encore de copie sur ce poste : nécessite Internet une première fois.")`. Toute autre erreur est renvoyée telle quelle (Review Focus 5).

- [ ] **Step 1:** Implémenter le chemin lecture dans `central_lire` et pour `FONCTIONS_LECTURE` dans `central_appeler`.
- [ ] **Step 2:** `exiger_session_centrale` doit accepter une session centrale ouverte hors ligne (Task 4) : session auth centrale présente suffit, sans session réseau.
- [ ] **Step 3:** `cargo check`.
- [ ] **Step 4:** Commit `feat(poste): lectures centrales servies depuis la copie hors ligne`.

### Task 3: Écritures en file

**Files:**
- Modify: `desktop/src-tauri/src/lib.rs` (`central_appeler`)

**Interfaces:**
- Consumes: `CacheCentral::mettre_en_file`, `modifier_copie`.
- Produces: réponse d'une écriture mise en file : `serde_json::Value::Null` ; `EtatHorsLigne.en_attente` mis à jour.

- [ ] **Step 1:** Écriture : si la session réseau est absente ou si l'appel renvoie `ERREUR_RESEAU`, mettre en file (rôle déjà vérifié par `exiger_agent`) et tracer au journal local `"acte_en_attente"` ; libellé lisible (`vigie_agir` → libellé de la disposition, `vigie_enregistrer_dossier` → « compléments du dossier », etc.).
- [ ] **Step 2:** Copie optimiste pour que l'écran montre l'acte : `vigie_enregistrer_dossier` fusionne `p_champs` dans le dossier de `"lire:dossiers"` ; `vigie_transmettre_dossier` → `statut = "transmis"` ; `vigie_agir` ajoute `{code, libelle, motif, auteur_nom, horodatage, enAttente: true}` à `vigie_actions` de l'alerte dans `"lire:alertes"` ; `vigie_ouvrir_alerte` → `lue_par_nom` = agent.
- [ ] **Step 3:** `cargo check`.
- [ ] **Step 4:** Commit `feat(poste): écritures centrales mises en file sans réseau`.

### Task 4: Connexion automatique

**Files:**
- Modify: `desktop/src-tauri/src/central.rs` (garder l'empreinte entre les deux étapes ; exposer le jeton de renouvellement ; `reprendre(&self, rafraichissement: &str, email: &str) -> Result<(), String>`)
- Modify: `desktop/src-tauri/src/lib.rs` (`se_connecter_central` → renvoie `ResultatConnexion` ; `valider_code_central` garde l'identité)
- Modify: `desktop/src/auth.ts`, `desktop/src/views/login.ts`

**Interfaces:**
- Produces:
  - `#[serde(rename_all = "camelCase")] struct ResultatConnexion { etape: Option<EtapeCode>, session: Option<SessionView> }`
  - TS : `seConnecterCentral(identifiant, motDePasse): Promise<{ etape: EtapeCode | null; session: Session | null }>`
  - `CentralState::rafraichissement_courant(&self) -> Option<String>`

- [ ] **Step 1:** Étape mot de passe : en ligne comme aujourd'hui (`etape`) ; sur `ERREUR_RESEAU` seulement, chercher `identite(identifiant)`, vérifier l'empreinte et `code_valide_le` < 7 jours, puis `auth.ouvrir_session_centrale(profil, email)` et renvoyer `session` ; sinon message « Connexion impossible sans Internet : première connexion, ou dernière connexion avec code il y a plus de 7 jours. ». Journal : `"connexion"` avec détail `"hors ligne, mot de passe vérifié sur le poste"`.
- [ ] **Step 2:** Après `valider_code` réussi : `garder_identite` (empreinte calculée à l'étape 1 et gardée en mémoire dans `CentralState`, rafraîchissement, profil, maintenant).
- [ ] **Step 3:** Login : le mode « local / central » ne se choisit plus quand la base centrale est configurée ; si `session` revient directement, `onSuccess(session)` sans écran de code ; lien « compte local » retiré (comptes locaux encore acceptés par le même formulaire si l'identifiant n'est pas central : essayer `seConnecter` local en dernier recours).
- [ ] **Step 4:** `cargo check`, `npm run build`.
- [ ] **Step 5:** Commit `feat(poste): connexion automatique, en ligne ou non`.

### Task 5: Reprise au retour du réseau

**Files:**
- Modify: `desktop/src-tauri/src/lib.rs` (`suivre_centrale`, `central_verifier_session`)

**Interfaces:**
- Consumes: `CentralState::reprendre`, `CacheCentral::file`, `retirer`, `identite`.

- [ ] **Step 1:** Dans la boucle : en ligne, session auth centrale ouverte mais `!central.session_ouverte()` → `reprendre` avec le rafraîchissement gardé ; refus → `oublier` le rafraîchissement, fermer la session auth (Review Focus 1), garder la file.
- [ ] **Step 2:** Puis vider la file de l'agent connecté, dans l'ordre, via `central.fonction` ; `ERREUR_RESEAU` → arrêter ; autre refus → retirer, tracer `"acte_refuse"` avec le message, `refuses += 1` (Review Focus 2 et 3). Garder le rafraîchissement à jour après chaque renouvellement.
- [ ] **Step 3:** `central_verifier_session` : sans session réseau, renvoyer `Ok(true)` (pas de décompte de déconnexion hors ligne).
- [ ] **Step 4:** `cargo check`.
- [ ] **Step 5:** Commit `feat(poste): reprise de session et envoi de la file au retour du réseau`.

### Task 6: Écrans

**Files:**
- Modify: `desktop/src/main.ts` (`majBarreEtat` : texte neutre ; mention grise depuis `etat_hors_ligne`)
- Modify: `desktop/src/views/central/ppe.ts`, `desktop/src/views/central/administration.ts`, `desktop/src/views/conformite/sanctions.ts` (boutons Internet)
- Modify: `desktop/src/erreurs.ts` (règle réseau : message neutre)

- [ ] **Step 1:** Barre d'état : plus de « Base centrale injoignable » ; en ligne « Base centrale : en ligne » ; hors ligne rien d'alarmant, seulement « N action(s) en attente d'envoi » si N > 0, et « données du JJ/MM à HHhMM » en gris si une copie a été servie ; « N acte(s) refusé(s) à l'envoi, voir le journal » une fois.
- [ ] **Step 2:** Boutons robot/listes PPE, mise à jour ONU depuis Internet, comptes et rapport d'activité : `disabled` + `title="nécessite Internet"` quand `horsLigne`.
- [ ] **Step 3:** `npm run build`.
- [ ] **Step 4:** Essai manuel : connexion en ligne, couper le Wi-Fi, naviguer Alertes/Dossiers/Clients, compléter un dossier, prendre une disposition, importer un fichier ; se déconnecter puis se reconnecter hors ligne ; rétablir le Wi-Fi et constater l'envoi.
- [ ] **Step 5:** Commit `feat(poste): écrans sans message d'erreur réseau`.
