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
| `docs/exemples/medji_comptes.csv` | 1 compte (MEDJI Constant, `CF-914900`), avec les colonnes facultatives du profilage (ville, profession, activité, revenu mensuel) |
| `docs/exemples/medji_transactions.csv` | 25 opérations de MEDJI Constant : 15 mois d'historique, puis sept dépôts en espèces le 18/09/2026 (voir § 6.1) |

---

## 1. Chaîne d'import en bref

1. Écran **Conformité → Import core banking** (`desktop/src/views/conformite/imports.ts`). Deux emplacements : « Nouveaux comptes » (`accounts`) et « Transactions de la journée » (`transactions`). Le sélecteur accepte `.csv,.xlsx,.xls` (imports.ts:78).
2. Le fichier est lu en entier côté interface et envoyé en octets à la commande Tauri `import_core_banking_file` (`desktop/src/import-api.ts:29-36`, `lib.rs:67-75`), avec le nom et le rôle de l'agent connecté.
3. **Contrôle du rôle** : seul le rôle `conformite` peut importer, sinon erreur `Import réservé aux agents de conformité` (network.rs:191-193).
4. Lecture du fichier (`parse_import_file`, network.rs:495) → tableau `en-têtes + lignes`.
5. Traitement ligne par ligne dans **une seule transaction SQLite** (network.rs:421-424), puis enregistrement du lot dans `core_import_batches` et des rejets dans `core_import_errors` (network.rs:436-468).
6. Recalcul de la projection réseau (liens A, B, E) après validation (network.rs:471, `rebuild_projection`).
7. **Passerelle vers le profilage** (`desktop/src-tauri/src/passerelle_profilage.rs`, appelée par la commande `import_core_banking_file` dans `lib.rs`) : les lignes acceptées du lot sont versées dans la base de profilage (`ProfilageState::ingerer_import`), la détection de profil est relancée (`detecter_tout`), puis les règles locales sont réévaluées sur toutes les transactions du profilage (voir § 9).
8. Retour à l'écran : lignes lues, créées, mises à jour, rejetées, nombre de liens réseau, au plus **30** erreurs détaillées, puis opérations transmises au profilage, opérations écartées, nouvelles alertes de profil et nouvelles alertes de règles locales (`imports.ts`, `renderResult`).
9. Journal d'audit : une entrée `import_core_banking` par lot (objet `lot:<batch_id>`), qui reprend ces compteurs. Si le profilage échoue alors que le lot réseau est validé, l'entrée le dit et l'écran affiche une erreur ; réimporter le même fichier est sans risque (§ 5.2).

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

Colonnes **facultatives**, lues uniquement pour le profilage comportemental (la base réseau ne les conserve pas) :

| Nom canonique | Alias acceptés | Usage dans le profilage | Exemple |
|---|---|---|---|
| `city` | `ville`, `ville_domicile`, `localite` | Ville de domicile du dossier ; ville par défaut des opérations sans ville | `Cotonou` |
| `profession` | `metier` | Informatif (fiche du dossier) | `Vendeur ambulant` |
| `activity` | `activite`, `secteur_activite` | Informatif | `Vente de recharges téléphoniques` |
| `monthly_income` | `revenu_mensuel`, `revenu_mensuel_declare`, `revenu` | Revenu mensuel déclaré, en FCFA entiers (même lecture que les montants, § 4.2). Sert à la catégorie de rattachement. Illisible → ligne rejetée `Revenu mensuel invalide : …` | `95000` |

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

Colonnes **facultatives**, lues uniquement pour le profilage comportemental (la base réseau ne les conserve pas). Elles sont contrôlées **avant** la création d'office des comptes inconnus : une ligne rejetée ne crée aucun compte.

| Nom canonique | Alias acceptés | Valeurs | Absente ou vide | Valeur non reconnue |
|---|---|---|---|---|
| `operation_type` | `type_operation`, `nature_operation`, `type_op` | contient `depot` ou `versement` → dépôt ; `retrait` → retrait ; `virement` ou `transfert` → virement (accents ignorés : `dépôt espèces` est lu) | virement | ligne rejetée : `Type d'opération inconnu : …` |
| `channel` | `canal` | contient `guichet` ou `agence` → guichet ; `mobile` → mobile ; `agent` ou `collecte` → agent | guichet | ligne rejetée : `Canal inconnu : …` |
| `city` | `ville`, `lieu_operation` | texte libre | ville de domicile du dossier, sinon `Non renseignée` | — |
| `counterparty_country` | `pays_contrepartie`, `pays_beneficiaire` | nom du pays (comparé aux listes GAFI sans tenir compte des accents ni de la casse) | aucun pays | — |

Un dépôt ou un retrait en espèces n'a pas de second compte : **renseigner le compte du client à la fois en source et en destination** (c'est ce que fait `medji_transactions.csv`). Une telle ligne ne crée aucun lien réseau (E1 exclut les transferts d'un titulaire vers lui-même ; E2 et E3 exigent deux titulaires distincts).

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

### 6.1 Démonstration du profilage avec le vrai moteur : MEDJI Constant

1. Importer `docs/exemples/medji_comptes.csv` dans « Nouveaux comptes ». Attendu : 1 ligne lue, 1 créée ; profilage : 0 opération transmise, 0 alerte (le dossier `imp-CF-914900` est créé et rattaché à la catégorie « Commerce, collecte quotidienne », la plus proche du revenu déclaré de 95 000 FCFA).
2. Importer `docs/exemples/medji_transactions.csv` dans « Transactions de la journée ». Attendu : 25 lignes lues, 25 créées ; profilage : **25 opérations transmises, 0 écartée, 6 nouvelles alertes de profil** ; règles locales : selon les règles actives.
3. Ouvrir **Profilage** : MEDJI Constant apparaît avec une baseline établie (17 opérations de mai 2025 à juillet 2026, seuil d'opération Q3 + 3 × IQR = 140 000 + 3 × 75 000 = 365 000 FCFA). Les alertes `depassement_cumul_jour` portent sur les dépôts du 18/09/2026 : aucun dépôt pris isolément (160 000 à 295 000 FCFA) ne dépasse 365 000 FCFA, mais le cumul du jour franchit ce seuil dès le deuxième dépôt (425 000 FCFA) et atteint 1 595 000 FCFA au septième.

Pourquoi ce cas déclenche : le compte est ouvert le 10/02/2025, donc mai 2025 à juillet 2026 forment les mois 4 à 18 (fenêtre de baseline) et août-septembre 2026 les mois 19-20 (fenêtre évaluée) ; les montants de l'historique sont dispersés (IQR de 75 000 FCFA, non nul), sinon le moteur désactive la règle. Ce que ce jeu ne reproduit **pas** de l'alerte scénarisée `al-011` de l'écran Alertes (`desktop/src/data/mock.ts`) : les mandataires (le canevas ne les importe pas, § 8), et donc le motif « dépôts de mandataires distincts ». Le moteur produit une alerte comportementale de cumul journalier, pas une alerte « compte mule ».

Test automatisé correspondant : `passerelle_profilage::tests::import_medji_produit_une_alerte_de_profil_par_le_moteur`, qui charge ces deux fichiers, les passe par le même chemin que la commande (import réseau → ingestion → détection → règles locales) sur des bases vides et vérifie les six alertes, puis qu'une réimportation n'en ajoute aucune.

Les numéros (`CF-9000xx`, `CF-914900`), NPI (`99900000xx`) et RCCM (`RCCM-FICTIF-000x`) ont été choisis pour ne pas entrer en collision avec les données de démonstration (`002_demo_seed.sql`, comptes `CP-…`, NPI `NPI-…`).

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
11. **Champs absents du canevas** : mandataires, bénéficiaires effectifs et dirigeants ; les tables `mandates` et `corporate_roles` (schema:28-63) ne sont alimentées par aucun import. Le canal, le type d'opération, la ville et le pays de la contrepartie sont désormais des colonnes facultatives (§ 4.1), lues pour le profilage seulement.

---

## 9. Alimentation du profilage et des règles locales

Depuis le sprint 2 (exigence S06), chaque import réussi alimente aussi le profilage comportemental et les règles locales. Les modules restent indépendants : le module réseau ne connaît pas le profilage, le profilage ne lit pas la base réseau. La seule couture est `passerelle_profilage.rs`, appelée par la commande `import_core_banking_file`.

### 9.1 Traduction d'un lot

| Donnée importée | Dans le profilage |
|---|---|
| Un compte (fichier de comptes, ou compte cité par une opération) | Un **dossier** `imp-<numéro de compte>` dans `profil_clients`, comme les deux dossiers de KOUASSI dans la démonstration. Nom : les mots en capitales en tête (`MEDJI`), prénoms : le reste (`Constant`) ; personne morale : raison sociale entière. L'identifiant du titulaire (NPI, pièce, RCCM) est enregistré pour le rapprochement d'identité, sauf pour un « Titulaire inconnu ». |
| Date d'ouverture | `AAAA-MM-JJ` ou `JJ/MM/AAAA` ; illisible ou vide : date du jour. Détermine le mois relatif de chaque opération (baseline = mois 4 à 18, évaluation = mois 19 et suivants). Recalculé pour tout le dossier à chaque import : une date d'ouverture corrigée plus tard déplace aussi les opérations déjà reçues. |
| Opération `depot` | Rattachée au compte **crédité** (destination), sans contrepartie. |
| Opération `retrait` | Rattachée au compte **débité** (source), sans contrepartie. |
| Opération `virement`, ou type absent | Rattachée au compte **débité** ; le compte crédité devient la contrepartie (bénéficiaire). Le versant crédit n'est pas profilé. |
| Statut `reversed`, ou devise autre que `XOF`/`FCFA` | Non transmise (« écartée »). |
| Date d'opération | Doit être ISO (`AAAA-MM-JJ HH:MM:SS`, `AAAA-MM-JJTHH:MM:SS`, sans secondes, ou date seule = minuit). Sinon l'opération est écartée du profilage (elle reste dans la base réseau). |
| Montant | Entier FCFA issu de `parse_amount`, converti tel quel. |

Une simple contrepartie (le compte d'un tiers qui reçoit un virement) n'ouvre pas de dossier. Un import de comptes crée un dossier pour chaque compte du fichier, même sans opération.

### 9.2 Catégorie de rattachement

- Revenu mensuel déclaré présent : catégorie de référence dont le montant médian est le plus proche (règle existante `categoriser_par_inscription`, la même que pour DIALLO dans la démonstration) ; un revenu importé plus tard remplace la catégorie.
- Revenu absent : catégorie **provisoire** par type de personne, faute d'autre critère dans le canevas : personne physique → « Artisanat, volume modeste » (`cat-artisanat`), personne morale → « Commerce, volume moyen » (`cat-commerce-moyen`).
- La catégorie n'entre dans aucun calcul de seuil : c'est un repère d'affichage tant que la baseline propre du client n'existe pas. **Règle à faire valider par la conformité.**

### 9.3 Après l'ingestion

1. `detecter_tout` recalcule baselines et alertes de **tous** les dossiers (démonstration comprise). Les seuils légaux absolus (espèces 20 M FCFA, juridictions GAFI) s'appliquent désormais dès la première opération, même sans baseline : un dossier tout juste importé n'y échappe plus.
2. Les règles locales actives sont évaluées sur toutes les transactions du profilage.
3. L'écran affiche le nombre de **nouvelles** alertes (différence avant/après) ; les alertes ont des identifiants déterministes, une réimportation n'en duplique aucune.

### 9.4 Limites connues

- **Doublons à la réimportation** : aucun (clé = numéro de compte pour les dossiers, référence pour les opérations ; mise à jour en place). En revanche une opération passée à `reversed` dans un export ultérieur n'est **pas retirée** du profilage, et une alerte déjà levée sur elle reste ouverte : à traiter par l'agent.
- **Consolidation** : deux comptes d'un même titulaire restent deux dossiers jusqu'à ce qu'un agent confirme le rapprochement (`consolider_identites`) ; l'import ne fusionne jamais seul.
- **Versant crédit des virements** : non profilé (un client qui reçoit de nombreux virements n'a pas de baseline sur ces entrées).
- **Performance** : chaque import relance la détection complète et l'évaluation de toutes les règles sur toutes les transactions. Adapté au volume d'une Coopec ; non mesuré au delà de quelques milliers d'opérations.
- Les mandataires ne sont pas importés (§ 8) : les scénarios « compte mule » qui en dépendent restent hors de portée de l'import.
