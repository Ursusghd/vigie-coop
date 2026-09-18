PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

-- Module de règles locales : donne à la Coopec la possibilité de définir
-- elle-même des seuils d'alerte supplémentaires, sans toucher au code, pour
-- réagir vite à une politique interne ou à un texte réglementaire qui
-- évolue avant que le système ne soit mis à jour par un développeur.
--
-- Garde-fou de conception, non négociable : une règle locale ne produit
-- JAMAIS de blocage. Le système n'exécute aucun blocage automatique lui-même
-- (voir project_decisions_tranchees, mémoire, correction du 17/09/2026) ;
-- une règle locale ne fait qu'ajouter une alerte à examiner par l'agent de
-- conformité, exactement comme les règles intégrées (profilage,
-- sanctions, PPE). Les prédicats légaux (art. 17, Décision 021/2023 et
-- les seuils de REFERENCE_CODAGE.md) restent une couche séparée, gérée par
-- le code, jamais éditable depuis cet écran : une règle locale s'ajoute,
-- elle ne remplace ni n'affaiblit jamais une obligation légale.
--
-- Chaque règle est définie par un petit formulaire structuré (champ,
-- comparateur, valeur, période, sévérité) qui se traduit en une phrase en
-- français, générée et figée à chaque enregistrement — jamais interprétée
-- depuis du texte libre par un modèle de langage, cohérent avec le choix
-- déjà fait ailleurs dans ce projet (gabarits partout, jamais de LLM).

CREATE TABLE IF NOT EXISTS regles_locales (
    id                      TEXT PRIMARY KEY,
    libelle                 TEXT NOT NULL,
    champ                   TEXT NOT NULL CHECK (champ IN ('montant_operation', 'cumul_periode')),
    comparateur             TEXT NOT NULL CHECK (comparateur IN (
        'superieur', 'superieur_egal', 'inferieur', 'inferieur_egal', 'entre'
    )),
    valeur                  REAL NOT NULL,
    valeur_max              REAL, -- utilisé seulement si comparateur = 'entre'
    periode                 TEXT NOT NULL CHECK (periode IN (
        'instantanee', 'heures_glissantes', 'jour_calendaire', 'semaine_calendaire', 'mois_calendaire'
    )),
    periode_heures          INTEGER, -- utilisé seulement si periode = 'heures_glissantes'
    severite                TEXT NOT NULL CHECK (severite IN ('informative', 'a_verifier', 'grave')),
    motif                   TEXT NOT NULL, -- justification donnée par l'institution
    phrase                  TEXT NOT NULL, -- rendu en langage naturel, figé à chaque version
    statut                  TEXT NOT NULL DEFAULT 'active' CHECK (statut IN ('active', 'suspendue')),
    cree_par                TEXT NOT NULL,
    cree_le                 TEXT NOT NULL,
    modifie_par             TEXT,
    modifie_le              TEXT,
    version                 INTEGER NOT NULL DEFAULT 1
);

-- Historique complet : art. 23, conservation dix ans des analyses, pas
-- seulement des données. Une règle qui change de seuil dans le temps doit
-- pouvoir être reconstituée telle qu'elle était au moment d'une alerte.
CREATE TABLE IF NOT EXISTS regles_locales_historique (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    regle_id                TEXT NOT NULL REFERENCES regles_locales(id),
    version                 INTEGER NOT NULL,
    snapshot_json           TEXT NOT NULL,
    acteur                  TEXT NOT NULL,
    horodatage              TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_regles_historique_regle ON regles_locales_historique (regle_id, version);

CREATE TABLE IF NOT EXISTS regles_locales_alertes (
    id                       TEXT PRIMARY KEY,
    regle_id                 TEXT NOT NULL REFERENCES regles_locales(id),
    regle_version             INTEGER NOT NULL, -- version de la règle au moment de la détection
    client_reference          TEXT NOT NULL,     -- identifiant tel que fourni par l'appelant
    client_nom_complet        TEXT NOT NULL,
    montant_constate          REAL NOT NULL,
    periode_debut             TEXT,
    periode_fin               TEXT,
    motif                     TEXT NOT NULL,
    detecte_le                TEXT NOT NULL,
    statut                    TEXT NOT NULL DEFAULT 'ouverte' CHECK (statut IN ('ouverte', 'traitee')),
    UNIQUE (regle_id, client_reference, periode_debut, periode_fin)
);

CREATE INDEX IF NOT EXISTS idx_regles_alertes_regle ON regles_locales_alertes (regle_id, statut);
