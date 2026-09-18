-- Pays de la contrepartie d'un virement — appliquée une seule fois
-- (PRAGMA user_version = 3).
--
-- Comble exactement le manque documenté par la règle P02 du catalogue
-- (« Exposition à une juridiction sous mesures »), jusqu'ici marquée
-- Planifiée faute de cette donnée : sans le pays de la contrepartie, aucune
-- vigilance renforcée article 29 ne peut être automatisée sur les virements
-- transfrontaliers.

ALTER TABLE profil_transactions ADD COLUMN pays_contrepartie TEXT;

CREATE INDEX IF NOT EXISTS idx_profil_tx_pays
    ON profil_transactions (pays_contrepartie) WHERE pays_contrepartie IS NOT NULL;

-- SQLite ne sait pas modifier une contrainte CHECK : la table est reconstruite
-- pour accueillir les deux nouveaux types d'alerte, sans perdre les alertes
-- déjà enregistrées (art. 23, conservation dix ans).
CREATE TABLE profil_alertes_v3 (
    id                  TEXT PRIMARY KEY,
    client_id           TEXT NOT NULL REFERENCES profil_clients(id),
    transaction_id      TEXT REFERENCES profil_transactions(id),
    type_alerte         TEXT NOT NULL CHECK (type_alerte IN (
        'depassement_montant', 'depassement_cumul_jour', 'horaire_inhabituel',
        'ville_inhabituelle', 'canal_inhabituel', 'seuil_reglementaire_especes',
        'seuil_reglementaire_fractionnement',
        'cumul_consolide_declaration', 'cumul_consolide_identification_renforcee',
        'juridiction_surveillance_renforcee', 'juridiction_haut_risque'
    )),
    etage               TEXT NOT NULL CHECK (etage IN ('comportemental', 'reglementaire')),
    motif                TEXT NOT NULL,
    reference_legale     TEXT,
    detecte_le           TEXT NOT NULL,
    statut               TEXT NOT NULL DEFAULT 'ouverte' CHECK (statut IN ('ouverte', 'traitee'))
);

INSERT INTO profil_alertes_v3
    (id, client_id, transaction_id, type_alerte, etage, motif, reference_legale, detecte_le, statut)
SELECT id, client_id, transaction_id, type_alerte, etage, motif, reference_legale, detecte_le, statut
  FROM profil_alertes;

DROP TABLE profil_alertes;
ALTER TABLE profil_alertes_v3 RENAME TO profil_alertes;

CREATE INDEX IF NOT EXISTS idx_profil_alertes_client ON profil_alertes (client_id, statut);
