PRAGMA foreign_keys = ON;

-- Métadonnées des sources. Le moteur conserve l'autorité, la juridiction et
-- la fraîcheur séparément des personnes/entités listées. Une liste nationale
-- notifiée par la CENTIF et la liste consolidée du CSNU ne sont pas
-- interchangeables, même si elles alimentent le même filtre.
CREATE TABLE IF NOT EXISTS watchlist_sources (
    id              TEXT PRIMARY KEY,
    libelle         TEXT NOT NULL,
    autorite        TEXT NOT NULL,
    juridiction     TEXT NOT NULL,
    type_liste      TEXT NOT NULL CHECK (type_liste IN ('sanction', 'ppe')),
    url_source      TEXT,
    version_liste   TEXT NOT NULL,
    genere_le       TEXT,
    synchronise_le  TEXT NOT NULL,
    empreinte_sha256 TEXT,
    nb_entrees      INTEGER NOT NULL DEFAULT 0,
    statut          TEXT NOT NULL DEFAULT 'succes' CHECK (statut IN ('succes', 'echec'))
);

-- Tous les noms d'une entrée sont dépliés. Cela évite de traiter les alias
-- comme une chaîne décorative et permet de conserver la qualité ONU.
CREATE TABLE IF NOT EXISTS watchlist_names (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id        TEXT NOT NULL REFERENCES watchlist_entries(id) ON DELETE CASCADE,
    nom             TEXT NOT NULL,
    est_principal   INTEGER NOT NULL DEFAULT 0,
    qualite         TEXT,
    UNIQUE (entry_id, nom)
);

-- Index inversé utilisé pour produire un petit ensemble de candidats avant
-- toute comparaison coûteuse. Un composant partagé ouvre une revue, il ne
-- constitue jamais une confirmation.
CREATE TABLE IF NOT EXISTS watchlist_name_components (
    name_id         INTEGER NOT NULL REFERENCES watchlist_names(id) ON DELETE CASCADE,
    composant       TEXT NOT NULL,
    PRIMARY KEY (name_id, composant)
);

CREATE INDEX IF NOT EXISTS idx_watchlist_entries_type_actif
    ON watchlist_entries (type_liste, type_entite, actif);
CREATE INDEX IF NOT EXISTS idx_watchlist_names_entry
    ON watchlist_names (entry_id);
CREATE INDEX IF NOT EXISTS idx_watchlist_components_component
    ON watchlist_name_components (composant, name_id);
