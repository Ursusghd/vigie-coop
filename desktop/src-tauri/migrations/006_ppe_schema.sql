PRAGMA foreign_keys = ON;

-- Module PPE (chemin B : fonction déclarée : fondement : propagation familiale).
-- Séparé du module sanctions par conception : effets, tables et seuils
-- différents (art. 29 de la loi 2024-01 : une PPE ne bloque jamais, elle
-- déclenche une autorisation hiérarchique). Voir ppe.rs et
-- 004_identity_matching_schema.sql pour la note sur watchlist_entries.type_liste
-- (chemin A : le nom du client lui-même sur une liste PPE, déjà couvert par
-- le module sanctions).

-- ---------------------------------------------------------------------------
-- Référentiel des fonctions qui CRÉENT le statut de PPE.
-- Source : Loi uniforme UMOA art. 2 pt 50 a) i à ix, transposée par la loi
-- béninoise 2024-01 art. 2 pt 41 a) à i). Les points x à xii (famille,
-- proches) ne passent pas par ce référentiel, voir la propagation familiale.
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS fonction_ppe_reference (
    id                  INTEGER PRIMARY KEY,
    libelle             TEXT    NOT NULL,
    motifs_fonction     TEXT    NOT NULL,      -- motifs séparés par « | », déjà normalisés
    motifs_organisme    TEXT,                  -- NULL si la fonction suffit à elle seule
    exige_organisme     INTEGER NOT NULL DEFAULT 0,
    categorie           TEXT    NOT NULL,      -- i .. ix
    intitule_categorie  TEXT    NOT NULL,
    reference_legale    TEXT    NOT NULL,
    actif               INTEGER NOT NULL DEFAULT 1
);

-- ---------------------------------------------------------------------------
-- Statut PPE constaté pour un client. Une seule ligne par client (upsert) :
-- une nouvelle détection ne dégrade jamais un statut déjà validé ou rejeté,
-- et ne rétrograde jamais un titulaire (chemin B) en PPE par famille.
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS ppe_statuts (
    id                      TEXT PRIMARY KEY,
    client_identity_id      TEXT NOT NULL UNIQUE REFERENCES client_identities(id),
    est_ppe                 INTEGER NOT NULL DEFAULT 0,
    categorie               TEXT,               -- i..ix (titulaire) ou 'x' (famille)
    type_ppe                TEXT NOT NULL DEFAULT 'nationale'
        CHECK (type_ppe IN ('nationale', 'etrangere', 'organisation_internationale')),
    chemin_detection        TEXT
        CHECK (chemin_detection IN (
            'fonction_declaree', 'liste_ppe', 'famille_parent', 'famille_ascendant',
            'famille_fratrie', 'associe_verifie', 'designation_interne'
        )),
    fonction_ref_id         INTEGER REFERENCES fonction_ppe_reference(id),

    -- Propagation familiale : quel lien, avec quel autre client, quel score.
    lien_familial           TEXT,               -- 'pere','mere','conjoint','fratrie','demi_fratrie'
    client_identity_liee_id TEXT REFERENCES client_identities(id),
    score_rapprochement     REAL,

    motif                   TEXT NOT NULL,      -- explication lisible par l'agent
    reference_legale        TEXT,

    -- Art. 29 b) : autorisation de la haute direction AVANT d'entrer en
    -- relation. Une PPE n'est jamais bloquée : elle est mise en attente
    -- d'approbation. 'rejete' = l'agent a écarté un faux positif.
    statut_validation       TEXT NOT NULL DEFAULT 'a_valider'
        CHECK (statut_validation IN ('a_valider', 'approuve_direction', 'rejete')),
    valide_par              TEXT,
    date_validation         TEXT,
    motif_decision          TEXT,

    -- Art. 29 c) : les deux origines sont documentées séparément.
    origine_patrimoine      TEXT,
    origine_fonds           TEXT,

    -- Art. 29, dernier alinéa : réévaluation tous les 3 ans.
    date_detection           TEXT NOT NULL,
    date_reevaluation        TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ppe_statuts_validation ON ppe_statuts (statut_validation);
CREATE INDEX IF NOT EXISTS idx_ppe_statuts_reevaluation ON ppe_statuts (date_reevaluation);

CREATE TABLE IF NOT EXISTS ppe_decision_log (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    ppe_statut_id   TEXT NOT NULL REFERENCES ppe_statuts(id),
    decision        TEXT NOT NULL CHECK (decision IN ('approuve_direction', 'rejete')),
    motif           TEXT NOT NULL,
    acteur          TEXT NOT NULL,
    decide_le       TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_ppe_decision_log_statut
    ON ppe_decision_log (ppe_statut_id, decide_le);
