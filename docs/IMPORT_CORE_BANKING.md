# Canevas d'import core banking — VIGIE-Coop

Ce document décrit le format d'échange entre le système d'information d'une caisse (SFD / COOPEC) et VIGIE-Coop. Il couvre les exigences CIF :

- **S06 — Intégration au SI des SFD** : format d'échange documenté avec le SI d'une caisse ; preuve : fichier d'import démontré ;
- **A06 — Import CSV selon un canevas documenté**.

Tout ce qui suit est tiré du code source. Les références de la forme `network.rs:NNN` renvoient à `desktop/src-tauri/src/network.rs` ; `schema:NNN` renvoie à `desktop/src-tauri/migrations/001_network_schema.sql`. Ce qui n'a pas pu être confirmé sans exécuter le code est marqué **À vérifier**.

Fichiers d'exemple fournis (données entièrement **fictives**) :

| Fichier | Contenu |
|---|---|
| `docs/exemples/comptes.csv` | 11 comptes (8 personnes physiques, 2 personnes morales, un titulaire avec 2 comptes, un compte fermé) |
| `docs/exemples/transactions.csv` | 12 transactions entre ces comptes (dont une annulée) |
| `docs/exemples/transactions_avec_erreurs.csv` | 4 lignes volontairement invalides (voir § 7) |

---

## 1. Chaîne d'import en bref

1. Écran **Conformité → Import core banking** (`desktop/src/views/conformite/imports.ts`). Deux emplacements : « Nouveaux comptes » (`accounts`) et « Transactions de la journée » (`transactions`). Le sélecteur accepte `.csv,.xlsx,.xls` (imports.ts:78).
2. Le fichier est lu en entier côté interface et envoyé en octets à la commande Tauri `import_core_banking_file` (`desktop/src/import-api.ts:29-36`, `lib.rs:67-75`), avec le nom et le rôle de l'agent connecté.
3. **Contrôle du rôle** : seul le rôle `conformite` peut importer, sinon erreur `Import réservé aux agents de conformité` (network.rs:191-193).
4. Lecture du fichier (`parse_import_file`, network.rs:495) → tableau `en-têtes + lignes`.
5. Traitement ligne par ligne dans **une seule transaction SQLite** (network.rs:421-424), puis enregistrement du lot dans `core_import_batches` et des rejets dans `core_import_errors` (network.rs:436-468).
6. Recalcul de la projection réseau (liens A, B, E) après validation (network.rs:471, `rebuild_projection`).
7. Retour à l'écran : lignes lues, créées, mises à jour, rejetées, nombre de liens réseau, et au plus **30** erreurs détaillées (network.rs:474-478 ; imports.ts:39-66).

## 2. Format de fichier

| Aspect | Règle constatée | Source |
|---|---|---|
| Formats acceptés | `.csv`, `.xlsx`, `.xls`, détectés **uniquement par l'extension** du nom de fichier (insensible à la casse). Toute autre extension : `Format non supporté. Utilisez CSV, XLSX ou XLS.` | network.rs:495-506 |
| Séparateur CSV | Détecté sur la **première ligne** : `;` si elle contient plus de `;` que de `,`, sinon `,`. Tabulation et `|` non gérés. | network.rs:509-515 |
| Ligne d'en-tête | Obligatoire : la 1re ligne est toujours l'en-tête (CSV et Excel). | network.rs:519-524, 557-563 |
| Nombre de colonnes | Variable toléré (`flexible(true)`) : une colonne manquante en fin de ligne vaut « vide ». | network.rs:518, 624-629 |
| Ordre des colonnes | Libre : les colonnes sont retrouvées par leur nom. | network.rs:617-622 |
| Colonnes en trop | Ignorées. | (aucune lecture) |
| Espaces | Chaque valeur est rognée (début/fin). | network.rs:572-577, 627 |
| Encodage CSV | **UTF-8 obligatoire en pratique.** La détection du séparateur tolère tout encodage (`from_utf8_lossy`), mais la lecture des enregistrements passe par `StringRecord`, qui exige de l'UTF-8 valide : un fichier Windows-1252/Latin-1 contenant des accents devrait provoquer `Ligne CSV illisible : …` ou `En-tête CSV illisible : …` et **l'abandon du fichier entier**. | network.rs:509, 519-530 — **À vérifier** par exécution |
| BOM UTF-8 | Non traité explicitement par le code. Si la bibliothèque `csv` ne le retire pas, la première colonne ne serait pas reconnue (toutes les lignes rejetées pour champ obligatoire absent). **Recommandation : UTF-8 sans BOM.** | **À vérifier** (comportement de la crate `csv` 1.3) |
| Excel | Seule la **première feuille** est lue ; les lignes entièrement vides sont ignorées. | network.rs:553-568 |
| Cellules Excel | Texte rogné ; nombres entiers écrits sans décimale (`250000`), nombres décimaux en notation à point (`1500.5`) ; dates converties par `to_string()`. | network.rs:579-597 |

> **Recommandation canevas** : CSV, UTF-8 sans BOM, séparateur `;`, en-têtes canoniques (anglais, tels que dans les exemples), dates au format `AAAA-MM-JJ HH:MM:SS`, montants entiers en XOF sans séparateur.

### 2.1 Normalisation des en-têtes

Chaque en-tête (et chaque alias attendu) passe par `normalize_header` (network.rs:599-615) :

- espaces de début/fin supprimés ;
- passage en **minuscules** (donc `NUMERO_COMPTE` = `numero_compte`) ;
- les caractères espace, `-`, `.`, `/`, `\` deviennent `_` (un pour un : deux espaces donnent `__`) ;
- accents retirés pour `à á â ä ç è é ê ë ì í î ï ò ó ô ö ù ú û ü` (donc `Numéro compte` → `numero_compte`).

Ne sont **pas** gérés : `°`, apostrophes, `ñ`, `œ`, etc. Exemples : `N° compte` → `n°_compte` (**non reconnu**), `Numéro de compte` → `numero_de_compte` (**non reconnu**), `Date d'opération` → `date_d'operation` (**non reconnu**).

Si plusieurs alias sont présents, c'est le **premier alias de la liste** (ordre du tableau ci-dessous) trouvé dans le fichier qui l'emporte ; si deux colonnes portent le même nom, la première (la plus à gauche) est lue (network.rs:617-622).

---

## 3. Import des comptes (`accounts`)

Fonction : `import_accounts` (network.rs:644-749).

### 3.1 Colonnes

| Nom canonique | Alias acceptés | Obligatoire | Type | Format exact | Valeurs autorisées / interprétation | Exemple |
|---|---|---|---|---|---|---|
| `account_number` | `numero_compte`, `num_compte`, `compte`, `n_compte` (network.rs:645-654) | **Oui** — sinon `Champ obligatoire absent : numero_compte` | Texte | Libre, non vide. Clé d'unicité du compte (`UNIQUE`, schema:19). | Tout texte | `CF-900001` |
| `owner_identifier` | `identifiant_client`, `numero_client`, `npi`, `piece`, `rccm` (network.rs:655-665) | **Oui** — sinon `Champ obligatoire absent : identifiant_client / NPI / RCCM` | Texte | Libre, non vide. Clé d'unicité du titulaire (`parties.national_identifier UNIQUE`, schema:9). | NPI, n° de pièce, RCCM… | `9990000001` |
| `owner_name` | `nom_client`, `client`, `titulaire`, `raison_sociale` (network.rs:666-675) | **Oui** — sinon `Champ obligatoire absent : nom_client / titulaire` | Texte | Libre, non vide | Tout texte | `HOUNKPATIN Comlan` |
| `party_type` | `type_client`, `type_personne`, `personne_type` (network.rs:676-684) | Non | Texte | Libre ; normalisé comme un en-tête puis recherche de sous-chaîne (network.rs:858-869) | Contient `morale`, `societe`, `entreprise` ou `legal` → **personne morale** (`legal_entity`). **Tout le reste, y compris vide, `PM` ou `M`** → personne physique (`natural_person`). | `personne morale` |
| `opened_at` | `date_ouverture`, `ouverture` (network.rs:685-688) | Non | Texte (date) | **Aucune validation** : la valeur est stockée telle quelle. Vide → date du jour UTC `AAAA-MM-JJ` (network.rs:889-895). Format recommandé : `AAAA-MM-JJ`. | Tout texte | `2023-03-14` |
| `status` | `statut` (network.rs:689) | Non | Texte | Normalisé puis sous-chaîne (network.rs:871-878) | Contient `clos` ou `ferme` (ex. `Fermé`, `clos`, `closed`) → `closed`. **Tout le reste** (vide, `actif`, `inactif`, `bloqué`, **`Clôturé`**) → `active`. | `actif`, `fermé` |

> Attention : `Clôturé` est normalisé en `cloture`, qui ne contient pas `clos` → le compte est enregistré **actif**. Utiliser `fermé` ou `closed`.
> L'écran (imports.ts:16-22) n'affiche pas la colonne `status`, qui est pourtant lue.

### 3.2 Ce que fait chaque ligne valide

1. Calcul d'identifiants internes stables : `imp_party_<slug(owner_identifier)>` et `imp_acc_<slug(account_number)>` (network.rs:708-709, 915-925 ; slug = en-tête normalisé, caractères non alphanumériques ASCII → `_`, 48 caractères max).
2. **Titulaire** (`parties`) : insertion, ou **mise à jour** si `owner_identifier` existe déjà (`ON CONFLICT(national_identifier)` → mise à jour du type, du nom, statut `active`) (network.rs:712-722).
3. **Compte** (`accounts`) : insertion, ou **mise à jour** si `account_number` existe déjà (titulaire, statut, date d'ouverture) (network.rs:723-734).
4. Comptage : `Mises à jour` si le numéro de compte existait avant la ligne, sinon `Créées` (network.rs:710, 739-741).

Un même titulaire peut avoir plusieurs comptes (voir `CF-900001` et `CF-900011` dans l'exemple). Si le même identifiant apparaît avec des noms différents, **le dernier lu l'emporte**.

---

## 4. Import des transactions (`transactions`)

Fonction : `import_transactions` (network.rs:751-856). Les contrôles d'une ligne s'exécutent **dans cet ordre** et s'arrêtent à la première erreur : référence → compte source → compte destination → montant → date (network.rs:797-801).

### 4.1 Colonnes

| Nom canonique | Alias acceptés | Obligatoire | Type | Format exact | Valeurs autorisées / interprétation | Exemple |
|---|---|---|---|---|---|---|
| `reference` | `ref`, `id_transaction`, `transaction_id` (network.rs:755-758) | **Oui** — `Champ obligatoire absent : reference` | Texte | Libre, non vide. Clé d'unicité (`UNIQUE`, schema:78). | Identifiant unique de l'opération dans le SI de la caisse | `VCF-TX-0001` |
| `source_account_number` | `compte_source`, `compte_debit`, `debit`, `emetteur` (network.rs:759-768) | **Oui** — `Champ obligatoire absent : compte_source` | Texte | Numéro de compte tel qu'importé dans les comptes | Tout texte (voir § 4.3 si inconnu) | `CF-900001` |
| `destination_account_number` | `compte_destination`, `compte_credit`, `credit`, `beneficiaire_compte` (network.rs:769-778) | **Oui** — `Champ obligatoire absent : compte_destination` | Texte | Idem | Tout texte ; peut être égal à la source (aucun contrôle) | `CF-900009` |
| `amount` | `montant`, `somme` (network.rs:779) | **Oui** — `Champ obligatoire absent : montant` | Entier (XOF) | Voir § 4.2 | Strictement positif | `250000` |
| `currency` | `devise` (network.rs:780) | Non | Texte | **Aucune validation** ; vide → `XOF` (network.rs:802-809) | Tout texte (`XOF` recommandé) | `XOF` |
| `occurred_at` | `date_operation`, `date_transaction`, `date` (network.rs:781-784) | **Oui** — `Champ obligatoire absent : date_operation` | Texte (date-heure) | **Aucune validation à l'import** : stocké tel quel (network.rs:801). **Format requis en pratique : `AAAA-MM-JJ HH:MM:SS`** (voir § 4.4). | — | `2026-10-01 09:15:00` |
| `status` | `statut` (network.rs:785) | Non | Texte | Normalisé puis sous-chaîne (network.rs:880-887) | Contient `annul` ou `revers` (ex. `annulée`, `reversed`) → `reversed`. **Tout le reste** (vide, `posted`, `validée`, `rejetée`…) → `posted`. | `posted`, `reversed` |

### 4.2 Montants (`parse_amount`, network.rs:897-913)

Algorithme exact :

1. suppression de tous les blancs (espaces, insécables, tabulations) ;
2. **suppression de tous les points `.`** (considérés comme séparateurs de milliers) ;
3. remplacement de la virgule `,` par un point (virgule = séparateur décimal) ;
4. conversion en nombre ; échec → `Montant invalide : <valeur>` ;
5. montant `<= 0` → `Le montant doit être strictement positif` ;
6. arrondi à l'entier le plus proche (stocké en `INTEGER`, `CHECK (amount > 0)`, schema:74).

| Valeur saisie | Résultat |
|---|---|
| `250000` | 250 000 |
| `1 250 000` | 1 250 000 |
| `1.250.000` | 1 250 000 |
| `1500,50` | 1 501 (arrondi) |
| `1,500,000` | rejet `Montant invalide : 1,500,000` |
| `1500.50` | **150 050 — piège** (le point est supprimé) |
| `150000 FCFA` | rejet `Montant invalide : 150000 FCFA` |
| `-15000` ou `0` | rejet `Le montant doit être strictement positif` |

> **Piège Excel** : une cellule numérique décimale (ex. `1500.5`) est convertie en texte `1500.5` (network.rs:583-588) puis le point est supprimé → **15 005**. Les montants XOF doivent être des entiers.
> Cas limites non testés (**À vérifier**) : `NaN` donnerait 0 puis un rejet SQLite `CHECK constraint failed` ; `1e6` serait accepté comme 1 000 000.

### 4.3 Comptes inconnus : création automatique, pas de rejet

Si un numéro de compte source ou destination n'existe pas, **la ligne n'est pas rejetée** : `ensure_account` (network.rs:951-990) crée silencieusement un titulaire fictif `Titulaire inconnu <numéro>` (identifiant `UNKNOWN-<numéro>`, personne physique) et un compte actif ouvert à la date du jour. Un import ultérieur des comptes rattache ensuite ce compte au vrai titulaire (mise à jour du compte), mais le titulaire `Titulaire inconnu …` reste dans la base. La clé étrangère `transactions → accounts` (schema:72-73) ne peut donc pas échouer pour un compte absent.

### 4.4 Dates des transactions

Le code n'analyse pas la date. Elle est utilisée ensuite par la projection réseau (`migrations/003_refresh_network_edges.sql`) :

- filtre des 90 derniers jours par **comparaison de chaînes** : `occurred_at >= datetime('now', '-90 days')` (003:173, 197-198, 223-224), où `datetime()` produit `AAAA-MM-JJ HH:MM:SS` ;
- fenêtre de 48 h par `julianday(...)` (003:199, 225), qui ne comprend que les formats ISO.

Conséquences : une date `16/10/2026` est **acceptée à l'import** mais la transaction n'alimentera jamais correctement les liens E1/E2/E3 (comparaison texte faussée, `julianday` = NULL). Seul le format `AAAA-MM-JJ HH:MM:SS` (ou `AAAA-MM-JJTHH:MM:SS`) est fiable. Les dates des exemples (octobre 2026) sortiront de la fenêtre de 90 jours vers mi-janvier 2027.

Pour Excel, une cellule de type date est convertie par `to_string()` (network.rs:592) : la représentation obtenue n'est pas garantie ISO — **À vérifier** (calamine 0.24) ; saisir les dates comme **texte** au format ISO.

---

## 5. Règles communes

### 5.1 Ordre d'import

**Importer les comptes avant les transactions.** Ce n'est pas imposé par le code (§ 4.3), mais sinon chaque compte cité crée un « Titulaire inconnu » qui pollue le graphe et la liste des personnes.

### 5.2 Idempotence et insertion / mise à jour

- Comptes : clé = `account_number` ; titulaire : clé = `owner_identifier`. Transactions : clé = `reference`.
- Réimporter le même fichier ne crée **aucun doublon** : les lignes sont comptées en `Mises à jour` (network.rs:710, 814, 846-848) et les valeurs écrasées par celles du fichier.
- Une même clé deux fois dans un fichier : la 2e ligne compte comme mise à jour et **la dernière valeur gagne**.
- Aucune suppression : un compte ou une transaction absent du fichier reste en base.
- Chaque import crée un nouveau lot `batch_<uuid>` dans `core_import_batches` (network.rs:418, 436-454), avec l'auteur (`imported_by` = nom de l'agent), l'heure UTC et les compteurs.

### 5.3 Atomicité et statut du lot

- Tout l'import se fait dans une transaction SQLite (network.rs:421, 468). Une ligne rejetée n'annule pas les autres.
- Statut du lot (network.rs:428-434) : `completed` (aucun rejet), `completed_with_errors` (au moins une ligne acceptée et au moins un rejet), `failed` (aucune ligne acceptée).
- Erreurs **bloquantes pour tout le fichier** (rien n'est écrit, aucun lot enregistré, message affiché en rouge) : extension non supportée, en-tête ou ligne CSV illisible (encodage, guillemets mal fermés), fichier Excel illisible ou sans feuille, rôle non autorisé.

### 5.4 Rapport d'erreurs ligne par ligne

- Numéro de ligne = rang de la ligne de données + 2 (l'en-tête est la ligne 1) (network.rs:699, 795). En CSV simple, il correspond à la ligne du fichier. **En Excel**, les lignes vides sont retirées avant numérotation (network.rs:567) : le numéro peut être décalé par rapport à la feuille. En CSV, la bibliothèque `csv` ignore probablement les lignes vides, avec le même effet — **À vérifier**.
- Chaque rejet est stocké dans `core_import_errors` avec le message et la ligne brute (valeurs jointes par ` | `, network.rs:640-642).
- L'écran affiche au plus 30 erreurs (« Erreurs affichées : 30 sur N ») ; toutes sont conservées en base (network.rs:456-467, 474-478 ; imports.ts:52).

### 5.5 Messages d'erreur possibles par ligne

| Message | Cause |
|---|---|
| `Champ obligatoire absent : numero_compte` | comptes : colonne absente/non reconnue ou cellule vide |
| `Champ obligatoire absent : identifiant_client / NPI / RCCM` | idem |
| `Champ obligatoire absent : nom_client / titulaire` | idem |
| `Champ obligatoire absent : reference` / `compte_source` / `compte_destination` / `montant` / `date_operation` | transactions : idem |
| `Montant invalide : <valeur>` | montant non numérique après nettoyage |
| `Le montant doit être strictement positif` | montant nul ou négatif |
| `Erreur SQLite réseau : …` | violation de contrainte en base (voir § 8) |

> Une colonne dont l'en-tête n'est pas reconnu produit la même erreur « Champ obligatoire absent » sur **toutes** les lignes : vérifier d'abord les en-têtes si tout est rejeté.

---

## 6. Démonstration avec les fichiers d'exemple

1. Se connecter avec un compte de rôle `conformite`.
2. Importer `docs/exemples/comptes.csv` dans « Nouveaux comptes ». Résultat attendu au premier import : 11 lignes lues, 11 créées, 0 rejet. Au second import du même fichier : 11 mises à jour.
3. Importer `docs/exemples/transactions.csv` dans « Transactions de la journée ». Attendu : 12 lues, 12 créées, 0 rejet.
4. Ouvrir le graphe réseau d'un titulaire (ex. `ETS TCHIBOZO ET FILS`). Liens attendus tant que les dates sont dans les 90 derniers jours :
   - **E1** (transfert direct) pour chaque transaction `posted` entre titulaires différents, soit 10 transactions (exclues : `VCF-TX-0008`, virement entre deux comptes du même titulaire, et `VCF-TX-0010`, annulée) ;
   - **E2** (bénéficiaire commun sous 48 h) : `VCF-TX-0001` + `VCF-TX-0002` vers `CF-900009` ;
   - **E3** (source commune sous 48 h) : `VCF-TX-0003` + `VCF-TX-0004` depuis `CF-900009`.

   Ces liens découlent de la lecture de `003_refresh_network_edges.sql:161-226` ; le compteur « Liens réseau » inclut aussi les liens des données de démonstration — **À vérifier par exécution**.

Les numéros (`CF-9000xx`), NPI (`99900000xx`) et RCCM (`RCCM-FICTIF-000x`) ont été choisis pour ne pas entrer en collision avec les données de démonstration (`002_demo_seed.sql`, comptes `CP-…`, NPI `NPI-…`).

## 7. Fichier d'erreurs volontaires

`docs/exemples/transactions_avec_erreurs.csv` (à importer **après** `comptes.csv`) :

| Ligne | Référence | Défaut introduit | Message attendu |
|---|---|---|---|
| 2 | `VCF-ERR-0001` | montant `-15000` | `Le montant doit être strictement positif` |
| 3 | `VCF-ERR-0002` | montant `150000 FCFA` (unité dans la cellule) | `Montant invalide : 150000 FCFA` |
| 4 | *(vide)* | référence absente | `Champ obligatoire absent : reference` |
| 5 | `VCF-ERR-0004` | date d'opération vide | `Champ obligatoire absent : date_operation` |

Résultat attendu : 4 lignes lues, 0 créée, 0 mise à jour, 4 rejetées, lot au statut `failed`. Comme les contrôles précèdent `ensure_account`, aucun compte n'est créé par ces lignes.

---

## 8. Limites et pièges connus

1. **Dates non validées** (comptes et transactions) : toute chaîne est acceptée ; seules les dates ISO sont exploitées correctement en aval (§ 4.4).
2. **Devise non validée** et sans conversion : un montant en `EUR` est stocké tel quel et additionné comme du XOF dans les liens réseau.
3. **Montants décimaux à point** mal interprétés (§ 4.2).
4. **Comptes inconnus créés silencieusement** au lieu d'être rejetés (§ 4.3).
5. **Statuts** : toute valeur non reconnue devient `active` / `posted` sans avertissement ; `Clôturé` → actif.
6. **Type de personne** : sans mot `morale`/`societe`/`entreprise`/`legal`, tout est personne physique (`PM` → physique).
7. **Collision d'identifiant titulaire** : si `owner_identifier` existe déjà en base sous un autre identifiant interne (par exemple un titulaire de la démonstration, ou deux identifiants qui ne diffèrent que par la casse ou la ponctuation, comme `AB-12` et `ab_12`), l'insertion du compte pointe vers un titulaire inexistant et la ligne est rejetée avec `Erreur SQLite réseau : FOREIGN KEY constraint failed` ou `UNIQUE constraint failed: parties.id` (network.rs:708, 712-734 ; `PRAGMA foreign_keys = ON`, schema:1). Déduit de la lecture — **À vérifier**.
8. **Pas de suppression ni de clôture implicite** : un compte absent d'un nouvel export n'est pas fermé.
9. **Pas de contrôle source ≠ destination** ni de contrôle sur l'état du compte (un compte fermé peut recevoir une transaction importée).
10. **Taille** : le fichier entier est chargé en mémoire et transmis en tableau JSON d'octets (import-api.ts:29-30) ; aucune limite n'est codée. Performance sur de gros fichiers — **À vérifier**.
11. **Champs absents du canevas** : pas de canal, type d'opération (dépôt/retrait/virement), ville, mandataires, bénéficiaires effectifs ni dirigeants ; les tables `mandates` et `corporate_roles` (schema:28-63) ne sont alimentées par aucun import.

---

## 9. Limite actuelle importante : les transactions importées n'alimentent ni le profilage ni les règles locales

Constat à la lecture du code :

- L'import écrit **uniquement** dans la base réseau `vigie-coop-network.sqlite` (lib.rs:491-494), tables `parties`, `accounts`, `transactions`, `core_import_*`, puis recalcule `network_edges` (network.rs:471).
- Le moteur de profilage utilise une **base SQLite séparée**, `vigie-coop-profilage.sqlite` (lib.rs:506-512), dont le commentaire d'en-tête précise : « Base entièrement séparée des autres modules (identity, ppe, network) » (profilage.rs:38-40). Ses tables `profil_clients`, `profil_transactions`, etc. (`migrations/009_profilage_schema.sql`) n'ont pas les mêmes colonnes (`client_id`, `horodatage`, `canal`, `type_operation`, `ville`, `mois_relatif`).
- La seule écriture dans `profil_transactions` trouvée dans le code est le **jeu de démonstration** `desktop/src-tauri/src/profilage/demo.rs:78`. Aucun appel de `network.rs` vers le profilage, et aucune passerelle `transactions` → `profil_transactions`.
- La commande `evaluer_regles_locales` (lib.rs:401-411) évalue les règles locales sur `profilage.toutes_transactions()` (profilage.rs:1097-1120), qui lit `profil_transactions` : **les transactions importées ne sont donc pas évaluées par les règles locales**.

Conclusion : à ce jour, un fichier de transactions importé alimente **seulement le graphe réseau** (liens E1, E2, E3). Il ne déclenche ni profilage comportemental, ni alerte de profil, ni règle locale. Le texte de l'écran « Les contrôles et graphes sont recalculés après import local » (imports.ts:105) est donc vrai pour les graphes, mais trompeur pour les « contrôles ». Pour satisfaire pleinement S06/A06 en démonstration, il faudrait soit une passerelle vers `profil_transactions` (en complétant les champs manquants : canal, type d'opération, ville), soit reformuler ce texte. Constat fait par lecture statique ; il n'a pas été vérifié par exécution.
