PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

-- Module de profilage comportemental — porté depuis l'audit du 18/09/2026 du
-- prototype `module de profilage/hack-cif/profiling.py` (LBC/FT UMOA/BCEAO).
-- Base entièrement séparée des autres modules (identity, ppe, network) : elle
-- a son propre fichier SQLite, pour ne pas interférer avec les migrations en
-- cours d'écriture ailleurs au même moment (voir project_vigie_coop, mémoire).
--
-- Périmètre repris du prototype : apprentissage d'une baseline par client
-- (médiane/Q1/Q3/IQR des montants, cumul journalier, fréquence, horaires,
-- villes et canaux habituels), détection par règle de Tukey étendue
-- (Q3 + k×IQR), règle horaire réglementaire, et seuils réglementaires
-- absolus (Décision n°003/28-03-2024/CM/UMOA), indépendants de toute
-- baseline. Le modèle Isolation Forest du prototype n'est volontairement
-- PAS porté : un score composite non décomposable en facteurs lisibles ne
-- respecte pas l'exigence du projet de motiver chaque alerte par ses
-- facteurs (voir CHECKLIST_AGENT_CONFORMITE.md, "explication en langage
-- clair"). Les règles IQR/horaire/ville/canal couvrent le même besoin en
-- restant intégralement explicables.
--
-- Ajout par rapport au prototype (qui ne traite pas ce point) : la
-- catégorisation des clients. Un nouveau client sans historique est rattaché
-- à une catégorie de référence à partir des informations reçues à
-- l'inscription (profession, activité, revenu déclaré), le temps que sa
-- propre baseline se construise. Voir profilage.rs.

CREATE TABLE IF NOT EXISTS profil_categories (
    id                              TEXT PRIMARY KEY,
    libelle                         TEXT NOT NULL,
    description                     TEXT NOT NULL,
    montant_median_reference        REAL NOT NULL,
    frequence_mensuelle_reference   REAL NOT NULL,
    seuil_initial                   REAL NOT NULL, -- seuil d'alerte de départ pour un client tout juste rattaché
    ordre                           INTEGER NOT NULL -- ordre d'affichage, croissant par volume
);

-- Dossier client tel que reçu à l'adhésion, avec les seuls champs utiles au
-- profilage. Base volontairement autonome : pas de FK vers client_identities
-- (module identité), qui vit dans un autre fichier SQLite et évolue en
-- parallèle. Le rattachement des deux sera fait quand les deux modules
-- partageront une clé commune (même limite déjà documentée pour identity.rs).
CREATE TABLE IF NOT EXISTS profil_clients (
    id                      TEXT PRIMARY KEY,
    nom                     TEXT NOT NULL,
    prenoms                 TEXT NOT NULL,
    date_ouverture_compte   TEXT NOT NULL, -- ISO AAAA-MM-JJ
    ville_domicile          TEXT,
    profession              TEXT,
    activite                TEXT,
    revenu_mensuel_declare  REAL,
    categorie_id            TEXT REFERENCES profil_categories(id),
    confiance               TEXT NOT NULL DEFAULT 'en_construction'
        CHECK (confiance IN ('en_construction', 'etabli')),
    date_derniere_maj       TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS profil_transactions (
    id              TEXT PRIMARY KEY,
    client_id       TEXT NOT NULL REFERENCES profil_clients(id),
    horodatage      TEXT NOT NULL, -- ISO AAAA-MM-JJTHH:MM:SS
    canal           TEXT NOT NULL, -- 'guichet' | 'mobile' | 'agent'
    type_operation  TEXT NOT NULL, -- 'depot' | 'retrait' | 'virement'
    montant         REAL NOT NULL,
    ville           TEXT NOT NULL,
    mois_relatif    INTEGER NOT NULL -- mois depuis l'ouverture, 1 = mois d'ouverture
);

CREATE INDEX IF NOT EXISTS idx_profil_tx_client ON profil_transactions (client_id, horodatage);
CREATE INDEX IF NOT EXISTS idx_profil_tx_mois ON profil_transactions (client_id, mois_relatif);

-- Une ligne par client : la baseline courante. Recalculée par détection,
-- jamais à la volée au guichet (même principe que le filtrage sanctions).
CREATE TABLE IF NOT EXISTS profil_baseline (
    client_id                   TEXT PRIMARY KEY REFERENCES profil_clients(id),
    mediane                     REAL NOT NULL,
    q1                          REAL NOT NULL,
    q3                          REAL NOT NULL,
    iqr                         REAL NOT NULL,
    q1_journalier                REAL NOT NULL,
    q3_journalier                REAL NOT NULL,
    iqr_journalier                REAL NOT NULL,
    frequence_mensuelle          REAL NOT NULL,
    heure_mediane                REAL NOT NULL,
    villes_habituelles_json      TEXT NOT NULL,
    canaux_habituels_json        TEXT NOT NULL,
    nb_transactions_baseline     INTEGER NOT NULL,
    seuil_precedent               REAL, -- seuil retenu avant la dernière réévaluation acceptée
    date_calcul                  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS profil_alertes (
    id                  TEXT PRIMARY KEY,
    client_id           TEXT NOT NULL REFERENCES profil_clients(id),
    transaction_id      TEXT REFERENCES profil_transactions(id), -- NULL si alerte de cumul journalier
    type_alerte         TEXT NOT NULL CHECK (type_alerte IN (
        'depassement_montant', 'depassement_cumul_jour', 'horaire_inhabituel',
        'ville_inhabituelle', 'canal_inhabituel', 'seuil_reglementaire_especes',
        'seuil_reglementaire_fractionnement'
    )),
    etage               TEXT NOT NULL CHECK (etage IN ('comportemental', 'reglementaire')),
    motif                TEXT NOT NULL,
    reference_legale     TEXT,
    detecte_le           TEXT NOT NULL,
    statut               TEXT NOT NULL DEFAULT 'ouverte' CHECK (statut IN ('ouverte', 'traitee'))
);

CREATE INDEX IF NOT EXISTS idx_profil_alertes_client ON profil_alertes (client_id, statut);

-- Proposition de réévaluation de seuil. Jamais appliquée automatiquement :
-- l'agent valide ou rejette (même mécanique que les statuts PPE).
CREATE TABLE IF NOT EXISTS profil_reevaluations (
    id                  TEXT PRIMARY KEY,
    client_id           TEXT NOT NULL REFERENCES profil_clients(id),
    ancien_seuil         REAL NOT NULL,
    nouveau_seuil        REAL NOT NULL,
    variation_pct        REAL NOT NULL,
    motif                TEXT NOT NULL,
    statut_validation    TEXT NOT NULL DEFAULT 'a_valider'
        CHECK (statut_validation IN ('a_valider', 'approuve', 'rejete')),
    valide_par           TEXT,
    date_proposition     TEXT NOT NULL,
    date_validation       TEXT,
    UNIQUE (client_id, statut_validation)
);
