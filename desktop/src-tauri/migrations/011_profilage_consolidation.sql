-- Consolidation par personne — appliquée une seule fois, via PRAGMA user_version.
--
-- Raison d'être : sans elle, une même personne répartie sur deux dossiers
-- présente deux moitiés d'activité, chacune sous les seuils. L'article 17 i)
-- apprécie pourtant le cumul PAR PERSONNE, pas par compte. Le fractionnement
-- entre ses propres comptes est le contournement le plus simple qui soit, et
-- c'est précisément celui que cette migration ferme.

-- Identifiants forts, pour raccrocher un dossier de profilage au groupe
-- d'identité produit par le module de rapprochement (identity.rs).
ALTER TABLE profil_clients ADD COLUMN npi TEXT;
ALTER TABLE profil_clients ADD COLUMN numero_piece TEXT;
-- Numéro du compte porté par ce dossier : sans lui, l'agent ne peut pas voir
-- de quels comptes se compose un cumul consolidé.
ALTER TABLE profil_clients ADD COLUMN compte_numero TEXT;

-- Identité consolidée : identifiant du groupe quand un agent a confirmé que
-- plusieurs dossiers désignent la même personne. NULL tant qu'aucune fusion
-- n'a été validée : un client seul reste jugé sur son seul dossier.
ALTER TABLE profil_clients ADD COLUMN identite_consolidee TEXT;

CREATE INDEX IF NOT EXISTS idx_profil_clients_consolide
    ON profil_clients (identite_consolidee) WHERE identite_consolidee IS NOT NULL;

-- SQLite ne sait pas modifier une contrainte CHECK : la table est reconstruite
-- pour accueillir les deux nouveaux types d'alerte consolidée, sans perdre les
-- alertes déjà enregistrées (art. 23, conservation dix ans).
CREATE TABLE profil_alertes_v2 (
    id                  TEXT PRIMARY KEY,
    client_id           TEXT NOT NULL REFERENCES profil_clients(id),
    transaction_id      TEXT REFERENCES profil_transactions(id),
    type_alerte         TEXT NOT NULL CHECK (type_alerte IN (
        'depassement_montant', 'depassement_cumul_jour', 'horaire_inhabituel',
        'ville_inhabituelle', 'canal_inhabituel', 'seuil_reglementaire_especes',
        'seuil_reglementaire_fractionnement',
        'cumul_consolide_declaration', 'cumul_consolide_identification_renforcee'
    )),
    etage               TEXT NOT NULL CHECK (etage IN ('comportemental', 'reglementaire')),
    motif                TEXT NOT NULL,
    reference_legale     TEXT,
    detecte_le           TEXT NOT NULL,
    statut               TEXT NOT NULL DEFAULT 'ouverte' CHECK (statut IN ('ouverte', 'traitee'))
);

INSERT INTO profil_alertes_v2
    (id, client_id, transaction_id, type_alerte, etage, motif, reference_legale, detecte_le, statut)
SELECT id, client_id, transaction_id, type_alerte, etage, motif, reference_legale, detecte_le, statut
  FROM profil_alertes;

DROP TABLE profil_alertes;
ALTER TABLE profil_alertes_v2 RENAME TO profil_alertes;

CREATE INDEX IF NOT EXISTS idx_profil_alertes_client ON profil_alertes (client_id, statut);
