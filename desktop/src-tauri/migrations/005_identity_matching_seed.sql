INSERT OR IGNORE INTO coopecs (id, display_name) VALUES
    ('coopec-dantokpa', 'Coopec Cotonou-Dantokpa');

-- Dossiers clients. ci_koffi/ci_adjovi rejouent les cas déjà présents dans les
-- maquettes desktop (data/mock.ts) pour que le moteur retrouve, calculés cette
-- fois, les mêmes cas que ceux écrits à la main. ci_houngbedji_1/2 et
-- ci_dossou_1/2 sont les deux paires de doublons potentiels au sein de la
-- Coopec. ci_soglo/ci_agossou/ci_tossou sont des clients sans doublon ni
-- correspondance : ils vérifient l'absence de faux positif.
INSERT OR IGNORE INTO client_identities (
    id, coopec_id, nom, prenoms, date_naissance, lieu_naissance, nationalite,
    npi, type_piece, numero_piece, telephone, adresse, compte_numero
) VALUES
    ('ci_koffi', 'coopec-dantokpa', 'KOFFI', 'Jean', '1979-03-14', 'Abomey-Calavi', 'Béninoise',
     '197903140184729', 'Carte nationale d''identité', '0184729', '97 55 12 34', 'Abomey-Calavi', 'CP-10245'),
    ('ci_adjovi', 'coopec-dantokpa', 'ADJOVI', 'Marie Chantal', '1984-11-08', 'Porto-Novo', 'Béninoise',
     '198411080297318', 'Carte nationale d''identité', '0297318', '97 12 34 56', 'Lot 214, quartier Dantokpa', 'CP-10891'),
    ('ci_soglo', 'coopec-dantokpa', 'SOGLO', 'Bernard', '1990-06-22', 'Cotonou', 'Béninoise',
     '199006220311492', 'Carte nationale d''identité', '0311492', '96 44 12 08', 'Quartier Gbégamey', 'CP-11002'),
    ('ci_agossou', 'coopec-dantokpa', 'AGOSSOU', 'Bernadette', '1979-09-03', 'Abomey', 'Béninoise',
     '197909030198734', 'Carte nationale d''identité', '0198734', '97 30 21 09', 'Quartier Zongo', 'CP-09873'),
    ('ci_tossou', 'coopec-dantokpa', 'TOSSOU', 'Éric', '1995-01-27', 'Lokossa', 'Béninoise',
     '199501270356982', 'Carte nationale d''identité', '0356982', '96 11 45 67', 'Quartier Missèbo', 'CP-11204'),
    -- Même personne réelle, deux dossiers d'adhésion distincts : orthographe du
    -- nom différente mais date de naissance et téléphone identiques.
    ('ci_houngbedji_1', 'coopec-dantokpa', 'HOUNGBÉDJI', 'Cécile Adjoua', '1987-03-14', 'Abomey-Calavi', 'Béninoise',
     '198703140184730', 'Carte nationale d''identité', '0184730', '70 12 34 56', 'Abomey-Calavi', 'CP-20011'),
    ('ci_houngbedji_2', 'coopec-dantokpa', 'HUNGBEDJI', 'Cecile A.', '1987-03-14', 'Calavi', NULL,
     NULL, 'Carte nationale d''identité', NULL, '70 12 34 56', NULL, 'CP-20077'),
    -- Homonymie plausible mais incertaine : même date de naissance, prénom et
    -- coordonnées différents. Doit ressortir avec une fiabilité plus faible.
    ('ci_dossou_1', 'coopec-dantokpa', 'DOSSOU', 'Paul', '1985-04-22', NULL, 'Béninoise',
     NULL, 'Carte nationale d''identité', '0281142', '97 41 08 22', NULL, 'CP-10502'),
    ('ci_dossou_2', 'coopec-dantokpa', 'DOSSOU', 'Paulin', '1985-04-22', NULL, 'Béninoise',
     NULL, 'Carte nationale d''identité', '0309887', '96 15 77 30', NULL, 'CP-20140'),
    -- Même personne, deux dossiers ouverts à des dates différentes, même NPI.
    -- Sert à démontrer le cumul apprécié par personne : chacun de ses dépôts
    -- reste sous les seuils légaux, leur somme ne l'est pas.
    ('ci_kouassi_1', 'coopec-dantokpa', 'KOUASSI', 'Bernard', '1988-06-14', 'Cotonou', 'Béninoise',
     '198806140352117', 'Carte nationale d''identité', '0352117', '97 22 33 44', 'Quartier Akpakpa', 'CP-10801'),
    ('ci_kouassi_2', 'coopec-dantokpa', 'KOUASSI', 'Bernard', '1988-06-14', 'Cotonou', 'Béninoise',
     '198806140352117', 'Carte nationale d''identité', '0352117', '97 22 33 44', 'Quartier Akpakpa', 'CP-10990');

-- Listes réglementaires, mêmes cas que ceux déjà écrits dans data/mock.ts.
INSERT OR IGNORE INTO watchlist_entries (
    id, type_liste, source, version_liste, nom_complet, alias, date_naissance, lieu_naissance, nationalite, motif, synced_at
) VALUES
    -- Entrée FICTIVE, construite pour la démonstration : aucun nom béninois
    -- ne figure sur la vraie liste de l'ONU, qui est chargée séparément
    -- (watchlist_onu.rs). Sa source la désigne explicitement comme fictive
    -- pour qu'elle ne puisse jamais être prise pour une inscription réelle.
    ('wl-onu-2253-01', 'sanction', 'Jeu de démonstration Vigie Coop (fictif)', 'DEMO-2026-09-12', 'KOFI Jean', NULL, '1979-03-14', NULL, 'Béninoise',
     'Cas fictif de démonstration : profil calqué sur une inscription pour financement du terrorisme', '2026-09-18 09:00:00'),
    ('wl-ppe-bj-01', 'ppe', 'Jeu de démonstration PPE (fictif)', 'DEMO-PPE-2026-09-12', 'ADJOVI Marie', NULL, '1979-07-22', NULL, 'Béninoise',
     'Parente d''un directeur général d''entreprise publique', '2026-09-18 09:00:00');
