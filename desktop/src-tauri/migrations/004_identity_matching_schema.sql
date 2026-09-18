PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;

-- Module identité : filtrage PPE/sanctions (REFERENCE_CODAGE.md §3, prédicat
-- "correspondance sur liste de sanctions") et rapprochement d'identité entre
-- comptes d'une même Coopec (REFERENCE_CODAGE.md §2.4, vecteur d'attributs a_i).
-- Base séparée de celle du réseau : ce module n'a pas encore de lien avec le
-- système d'inscription existant, voir project_vigie_coop (mémoire).

CREATE TABLE IF NOT EXISTS coopecs (
    id           TEXT PRIMARY KEY,
    display_name TEXT NOT NULL
);

-- Une ligne par dossier client tel que reçu à l'adhésion. Deux lignes
-- distinctes peuvent décrire la même personne réelle sous deux dossiers
-- séparés : c'est précisément ce que le rapprochement doit détecter.
CREATE TABLE IF NOT EXISTS client_identities (
    id              TEXT PRIMARY KEY,
    coopec_id       TEXT NOT NULL REFERENCES coopecs(id),
    nom             TEXT NOT NULL,
    prenoms         TEXT NOT NULL,
    date_naissance  TEXT,   -- ISO AAAA-MM-JJ, NULL si non renseigné
    lieu_naissance  TEXT,
    nationalite     TEXT,
    npi             TEXT,   -- numéro personnel d'identification, stable
    type_piece      TEXT,
    numero_piece    TEXT,   -- numéro de la pièce physique, change à chaque renouvellement
    telephone       TEXT,
    adresse         TEXT,
    compte_numero   TEXT,
    -- Chemin B (PPE par fonction déclarée) et propagation familiale (art. 2
    -- pt 41 j) de la loi 2024-01) : PERE, MERE, CONJOINT(E) sont des NOMS
    -- SAISIS sur le formulaire, pas des identifiants — le formulaire papier
    -- ne demande pas le NPI du père. Voir ppe.rs.
    profession      TEXT,
    employeur       TEXT,
    pere            TEXT,
    mere            TEXT,
    conjoint        TEXT,
    status          TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive')),
    created_at      TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_client_identities_coopec
    ON client_identities (coopec_id, status);
CREATE INDEX IF NOT EXISTS idx_client_identities_npi
    ON client_identities (npi) WHERE npi IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_client_identities_piece
    ON client_identities (numero_piece) WHERE numero_piece IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_client_identities_telephone
    ON client_identities (telephone) WHERE telephone IS NOT NULL;

-- Entrées des listes réglementaires (sanctions ONU/UEMOA, PPE nationale...),
-- synchronisées depuis les sources externes. Le moteur ne les modifie jamais,
-- il les compare au client.
CREATE TABLE IF NOT EXISTS watchlist_entries (
    id              TEXT PRIMARY KEY,
    -- Une correspondance de sanction reste un candidat tant qu'un agent ne
    -- l'a pas confirmée. Vigie Coop ne gèle jamais automatiquement un compte.
    -- Une PPE relève d'un autre circuit : vigilance renforcée (art. 29).
    type_liste      TEXT NOT NULL DEFAULT 'sanction' CHECK (type_liste IN ('sanction', 'ppe')),
    type_entite     TEXT NOT NULL DEFAULT 'personne' CHECK (type_entite IN ('personne', 'personne_morale')),
    source          TEXT NOT NULL,
    version_liste   TEXT NOT NULL,
    reference_externe TEXT,
    regime          TEXT,
    nom_complet     TEXT NOT NULL,
    alias           TEXT,
    qualite_alias   TEXT,
    type_date_naissance TEXT,
    date_naissance  TEXT,
    annee_naissance INTEGER,
    annee_naissance_debut INTEGER,
    annee_naissance_fin INTEGER,
    lieu_naissance  TEXT,
    nationalite     TEXT,
    identifiants_json TEXT NOT NULL DEFAULT '[]',
    adresses_json   TEXT NOT NULL DEFAULT '[]',
    motif           TEXT NOT NULL,
    liste_le        TEXT,
    actif           INTEGER NOT NULL DEFAULT 1,
    synced_at       TEXT NOT NULL
);

-- Correspondances candidates entre un client et une entrée de liste.
-- champs_json fige la confrontation champ par champ calculée à la détection :
-- une fois la décision prise, elle ne doit plus varier (art. 23, conservation
-- dix ans), même si la liste ou le dossier changent ensuite.
CREATE TABLE IF NOT EXISTS sanctions_matches (
    id                  TEXT PRIMARY KEY,
    client_identity_id  TEXT NOT NULL REFERENCES client_identities(id),
    watchlist_entry_id  TEXT NOT NULL REFERENCES watchlist_entries(id),
    similarite          REAL NOT NULL,
    champs_json         TEXT NOT NULL,
    decision            TEXT CHECK (decision IN ('confirmee', 'ecartee')),
    decision_motif      TEXT,
    decide_par          TEXT,
    decide_le           TEXT,
    detecte_le          TEXT NOT NULL,
    UNIQUE (client_identity_id, watchlist_entry_id)
);

CREATE INDEX IF NOT EXISTS idx_sanctions_matches_decision
    ON sanctions_matches (decision, similarite DESC);

-- Rapprochements candidats entre deux dossiers clients d'une même Coopec.
-- a_id < b_id par construction pour que la paire soit unique quel que soit
-- l'ordre de découverte.
CREATE TABLE IF NOT EXISTS identity_reconciliations (
    id                    TEXT PRIMARY KEY,
    client_identity_a_id  TEXT NOT NULL REFERENCES client_identities(id),
    client_identity_b_id  TEXT NOT NULL REFERENCES client_identities(id),
    fiabilite             REAL NOT NULL,
    champs_json           TEXT NOT NULL,
    decision              TEXT CHECK (decision IN ('fusion', 'distinctes', 'reporte')),
    decide_par            TEXT,
    decide_le             TEXT,
    detecte_le            TEXT NOT NULL,
    UNIQUE (client_identity_a_id, client_identity_b_id),
    CHECK (client_identity_a_id < client_identity_b_id)
);

CREATE INDEX IF NOT EXISTS idx_identity_reconciliations_decision
    ON identity_reconciliations (decision, fiabilite DESC);
