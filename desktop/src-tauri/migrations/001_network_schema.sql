PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;

CREATE TABLE IF NOT EXISTS parties (
    id                  TEXT PRIMARY KEY,
    party_type          TEXT NOT NULL CHECK (party_type IN ('natural_person', 'legal_entity')),
    display_name        TEXT NOT NULL,
    national_identifier TEXT NOT NULL UNIQUE,
    status              TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive')),
    created_at          TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_parties_type_status
    ON parties (party_type, status);

CREATE TABLE IF NOT EXISTS accounts (
    id              TEXT PRIMARY KEY,
    account_number  TEXT NOT NULL UNIQUE,
    owner_party_id  TEXT NOT NULL REFERENCES parties(id),
    status          TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'closed')),
    opened_at       TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_accounts_owner
    ON accounts (owner_party_id, status);

CREATE TABLE IF NOT EXISTS mandates (
    id                  TEXT PRIMARY KEY,
    account_id          TEXT NOT NULL REFERENCES accounts(id),
    mandatary_party_id  TEXT NOT NULL REFERENCES parties(id),
    valid_from          TEXT NOT NULL,
    valid_to            TEXT,
    status              TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'revoked', 'expired')),
    CHECK (valid_to IS NULL OR valid_to >= valid_from),
    UNIQUE (account_id, mandatary_party_id, valid_from)
);

CREATE INDEX IF NOT EXISTS idx_mandates_account_active
    ON mandates (account_id, status, mandatary_party_id);
CREATE INDEX IF NOT EXISTS idx_mandates_mandatary_active
    ON mandates (mandatary_party_id, status, account_id);

CREATE TABLE IF NOT EXISTS corporate_roles (
    id                  TEXT PRIMARY KEY,
    legal_entity_id     TEXT NOT NULL REFERENCES parties(id),
    person_party_id     TEXT NOT NULL REFERENCES parties(id),
    role_type           TEXT NOT NULL CHECK (role_type IN (
                            'beneficial_owner',
                            'director',
                            'legal_representative',
                            'authorized_signatory'
                        )),
    ownership_percent   REAL,
    voting_percent      REAL,
    valid_from          TEXT NOT NULL,
    valid_to            TEXT,
    status              TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'revoked', 'expired')),
    CHECK (ownership_percent IS NULL OR (ownership_percent >= 0 AND ownership_percent <= 100)),
    CHECK (voting_percent IS NULL OR (voting_percent >= 0 AND voting_percent <= 100)),
    CHECK (valid_to IS NULL OR valid_to >= valid_from),
    UNIQUE (legal_entity_id, person_party_id, role_type, valid_from)
);

CREATE INDEX IF NOT EXISTS idx_corporate_roles_entity
    ON corporate_roles (legal_entity_id, status, role_type, person_party_id);
CREATE INDEX IF NOT EXISTS idx_corporate_roles_person
    ON corporate_roles (person_party_id, status, role_type, legal_entity_id);

CREATE TABLE IF NOT EXISTS transactions (
    id                      TEXT PRIMARY KEY,
    source_account_id       TEXT NOT NULL REFERENCES accounts(id),
    destination_account_id  TEXT NOT NULL REFERENCES accounts(id),
    amount                  INTEGER NOT NULL CHECK (amount > 0),
    currency                TEXT NOT NULL DEFAULT 'XOF',
    occurred_at             TEXT NOT NULL,
    status                  TEXT NOT NULL DEFAULT 'posted' CHECK (status IN ('posted', 'reversed')),
    reference               TEXT NOT NULL UNIQUE
);

CREATE INDEX IF NOT EXISTS idx_transactions_source_date
    ON transactions (source_account_id, occurred_at DESC)
    WHERE status = 'posted';
CREATE INDEX IF NOT EXISTS idx_transactions_destination_date
    ON transactions (destination_account_id, occurred_at DESC)
    WHERE status = 'posted';

-- Projection reconstruite à partir des tables métier. Une ligne représente une
-- preuve élémentaire ; l'API agrège les preuves portant la même relation.
CREATE TABLE IF NOT EXISTS network_edges (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    source_party_id     TEXT NOT NULL REFERENCES parties(id),
    target_party_id     TEXT NOT NULL REFERENCES parties(id),
    family              TEXT NOT NULL CHECK (family IN ('A', 'B', 'E')),
    relation_code       TEXT NOT NULL CHECK (relation_code IN (
                            'A1', 'A2', 'A3', 'A4', 'A5',
                            'B1', 'B2', 'B3', 'B4',
                            'E1', 'E2', 'E3'
                        )),
    directed            INTEGER NOT NULL CHECK (directed IN (0, 1)),
    evidence_type       TEXT NOT NULL,
    evidence_id         TEXT NOT NULL,
    context_party_id    TEXT REFERENCES parties(id),
    amount              INTEGER,
    occurred_at         TEXT,
    UNIQUE (source_party_id, target_party_id, relation_code, evidence_type, evidence_id)
);

CREATE INDEX IF NOT EXISTS idx_network_edges_source
    ON network_edges (source_party_id, relation_code, target_party_id);
CREATE INDEX IF NOT EXISTS idx_network_edges_target
    ON network_edges (target_party_id, relation_code, source_party_id);
CREATE INDEX IF NOT EXISTS idx_network_edges_pair
    ON network_edges (source_party_id, target_party_id, family, relation_code);
CREATE INDEX IF NOT EXISTS idx_network_edges_context
    ON network_edges (context_party_id, relation_code)
    WHERE context_party_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS network_projection_meta (
    singleton_id    INTEGER PRIMARY KEY CHECK (singleton_id = 1),
    rebuilt_at      TEXT NOT NULL,
    edge_count      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS core_import_batches (
    id              TEXT PRIMARY KEY,
    file_name       TEXT NOT NULL,
    file_type       TEXT NOT NULL CHECK (file_type IN ('accounts', 'transactions')),
    imported_by     TEXT NOT NULL,
    imported_at     TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    total_rows      INTEGER NOT NULL DEFAULT 0,
    inserted_rows   INTEGER NOT NULL DEFAULT 0,
    updated_rows    INTEGER NOT NULL DEFAULT 0,
    rejected_rows   INTEGER NOT NULL DEFAULT 0,
    status          TEXT NOT NULL CHECK (status IN ('completed', 'completed_with_errors', 'failed'))
);

CREATE INDEX IF NOT EXISTS idx_core_import_batches_type_date
    ON core_import_batches (file_type, imported_at DESC);

CREATE TABLE IF NOT EXISTS core_import_errors (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    batch_id        TEXT NOT NULL REFERENCES core_import_batches(id) ON DELETE CASCADE,
    row_number      INTEGER NOT NULL,
    message         TEXT NOT NULL,
    raw_row         TEXT NOT NULL
);
