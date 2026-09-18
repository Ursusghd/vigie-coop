-- Référentiel des fonctions PPE, repris tel quel du prototype
-- IdentificationPPE_Sanction/src/referentiel_ppe.py (audit du 18/09/2026),
-- déjà sourcé article par article. Catégories x à xii (famille, désignation
-- interne) ne passent pas par ce référentiel : voir la propagation familiale
-- dans ppe.rs.
INSERT OR IGNORE INTO fonction_ppe_reference (
    id, libelle, motifs_fonction, motifs_organisme, exige_organisme,
    categorie, intitule_categorie, reference_legale
) VALUES
    (1, 'Chef de l''État, de gouvernement, ministre',
     'president republique|chef etat|premier ministre|ministre|ministre delegue|secretaire etat',
     NULL, 0, 'i', 'Chefs d''État ou de Gouvernement, Ministres, Secrétaires d''État',
     'Loi 2024-01 art. 2 pt 41 a) ; Loi uniforme art. 2 pt 50 a) i'),

    (2, 'Membre de famille royale',
     'roi|reine|prince|princesse|famille royale|chef traditionnel couronne',
     NULL, 0, 'ii', 'Membres de familles royales',
     'Loi 2024-01 art. 2 pt 41 b) ; Loi uniforme art. 2 pt 50 a) ii'),

    (3, 'Secrétaire général de la Présidence, du gouvernement ou d''un ministère',
     'secretaire general',
     'presidence|gouvernement|ministere|primature', 1,
     'iii', 'Secrétaires généraux de la Présidence, du gouvernement ou des ministères',
     'Loi 2024-01 art. 2 pt 41 c) ; Loi uniforme art. 2 pt 50 a) iii'),

    (4, 'Directeur général de ministère',
     'directeur general|directeur general adjoint|directeur cabinet',
     'ministere|presidence|gouvernement|primature', 1,
     'iii', 'Directeurs généraux des ministères',
     'Loi 2024-01 art. 2 pt 41 c) ; Loi uniforme art. 2 pt 50 a) iii'),

    (5, 'Parlementaire',
     'depute|parlementaire|senateur|president assemblee nationale',
     NULL, 0, 'iv', 'Parlementaires',
     'Loi 2024-01 art. 2 pt 41 d) ; Loi uniforme art. 2 pt 50 a) iv'),

    (6, 'Membre d''une haute juridiction',
     'juge|magistrat|conseiller|president|procureur general|premier president',
     'cour supreme|cour constitutionnelle|haute cour justice', 1,
     'v', 'Membres des cours suprêmes, constitutionnelles et hautes juridictions',
     'Loi 2024-01 art. 2 pt 41 e) ; Loi uniforme art. 2 pt 50 a) v'),

    (7, 'Membre d''une cour des comptes ou d''une banque centrale',
     'membre|president|conseiller|gouverneur|vice gouverneur|directeur|administrateur',
     'cour comptes|chambre comptes|banque centrale|bceao', 1,
     'vi', 'Membres des cours des comptes ou directoires des banques centrales',
     'Loi 2024-01 art. 2 pt 41 f) ; Loi uniforme art. 2 pt 50 a) vi'),

    (8, 'Ambassadeur, chargé d''affaires, consul général',
     'ambassadeur|charge affaires|consul general|haut commissaire',
     NULL, 0, 'vii', 'Ambassadeurs, chargés d''affaires',
     'Loi 2024-01 art. 2 pt 41 g) ; Loi uniforme art. 2 pt 50 a) vii'),

    (9, 'Officier supérieur des forces armées',
     'general|colonel|lieutenant colonel|commandant|contre amiral|vice amiral|chef etat major',
     'forces armees|armee|gendarmerie|police republicaine|etat major|marine nationale', 1,
     'vii', 'Officiers supérieurs des forces armées',
     'Loi 2024-01 art. 2 pt 41 g) ; Loi uniforme art. 2 pt 50 a) vii'),

    (10, 'Dirigeant d''entreprise publique',
     'directeur general|directeur general adjoint|president conseil administration|administrateur|directeur|president directeur general',
     'societe nationale|office national|agence nationale|port autonome|societe beninoise|loterie nationale|caisse nationale|entreprise publique|societe etat|office beninois',
     1, 'viii', 'Membres des organes de direction des entreprises publiques',
     'Loi 2024-01 art. 2 pt 41 h) ; Loi uniforme art. 2 pt 50 a) viii'),

    (11, 'Haut responsable de parti politique',
     'president|secretaire general|secretaire executif|tresorier|vice president|porte parole|premier secretaire',
     'parti politique|parti|mouvement politique|union politique', 1,
     'ix', 'Hauts responsables des partis politiques',
     'Loi 2024-01 art. 2 pt 41 i) ; Loi uniforme art. 2 pt 50 a) ix');

-- Clients de démonstration pour le chemin B et la propagation familiale.
-- HOUNSOU Théophile est PPE titulaire (ministre, catégorie i). Son père
-- (HOUNSOU Marcel, client) est PPE par ascendance ; sa fille (AHOUANSOU
-- Alice, nom d'épouse différent) par filiation directe ; sa demi-soeur
-- (HOUNSOU Solange, même père déclaré) par fratrie. TCHIBOZO Angèle est
-- PPE titulaire par organisme qualifiant (DG de ministère) ; ZOSSOU Michel
-- est un témoin négatif : DG d'une entreprise privée, l'organisme ne
-- qualifie pas.
INSERT OR IGNORE INTO client_identities (
    id, coopec_id, nom, prenoms, date_naissance, lieu_naissance, nationalite,
    npi, type_piece, numero_piece, telephone, adresse, compte_numero,
    profession, employeur, pere, mere, conjoint
) VALUES
    ('ci_hounsou', 'coopec-dantokpa', 'HOUNSOU', 'Théophile', '1968-02-10', 'Cotonou', 'Béninoise',
     '196802100511234', 'Carte nationale d''identité', '0511234', '97 60 11 22', 'Cotonou', 'CP-21001',
     'Ministre', NULL, 'HOUNSOU Marcel', NULL, NULL),
    ('ci_hounsou_pere', 'coopec-dantokpa', 'HOUNSOU', 'Marcel', '1940-05-03', 'Cotonou', 'Béninoise',
     '194005030422001', 'Carte nationale d''identité', '0422001', '97 60 33 44', 'Cotonou', 'CP-21002',
     'Retraité', NULL, NULL, NULL, NULL),
    ('ci_hounsou_soeur', 'coopec-dantokpa', 'HOUNSOU', 'Solange', '1971-09-18', 'Cotonou', 'Béninoise',
     NULL, 'Carte nationale d''identité', '0511267', '97 60 55 66', 'Cotonou', 'CP-21003',
     'Commerçante', NULL, 'HOUNSOU Marcel', NULL, NULL),
    ('ci_hounsou_fille', 'coopec-dantokpa', 'AHOUANSOU', 'Alice', '1994-11-30', 'Cotonou', 'Béninoise',
     NULL, 'Carte nationale d''identité', '0623456', '97 60 77 88', 'Cotonou', 'CP-21004',
     'Enseignante', NULL, 'HOUNSOU Théophile', NULL, NULL),
    ('ci_dg_ministere', 'coopec-dantokpa', 'TCHIBOZO', 'Angèle', '1975-03-22', 'Porto-Novo', 'Béninoise',
     '197503220433221', 'Carte nationale d''identité', '0433221', '97 61 10 20', 'Porto-Novo', 'CP-21005',
     'Directeur général', 'Ministère de la Santé', NULL, NULL, NULL),
    ('ci_directeur_prive', 'coopec-dantokpa', 'ZOSSOU', 'Michel', '1980-01-15', 'Cotonou', 'Béninoise',
     '198001150455332', 'Carte nationale d''identité', '0455332', '97 61 30 40', 'Cotonou', 'CP-21006',
     'Directeur général', 'Boulangerie du Coin', NULL, NULL, NULL);
