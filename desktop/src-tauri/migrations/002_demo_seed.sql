INSERT OR IGNORE INTO parties (id, party_type, display_name, national_identifier) VALUES
    ('p_jean', 'natural_person', 'KOFFI Jean', 'NPI-197903140184729'),
    ('p_paul', 'natural_person', 'DOSSOU Paul', 'NPI-198504220278114'),
    ('p_marie', 'natural_person', 'ADJOVI Marie Chantal', 'NPI-198411080297318'),
    ('p_eric', 'natural_person', 'TOSSOU Éric', 'NPI-199501270356982'),
    ('p_fatou', 'natural_person', 'BIO Fatou', 'NPI-198706120412775'),
    ('p_aminata', 'natural_person', 'SALAMI Aminata', 'NPI-199203170512044'),
    ('org_karite', 'legal_entity', 'KARITÉ DU BÉNIN SARL', 'RCCM-RB/COT/22-B-1042'),
    ('org_atlantique', 'legal_entity', 'ATLANTIQUE DISTRIBUTION SA', 'RCCM-RB/COT/19-B-771');

INSERT OR IGNORE INTO accounts (id, account_number, owner_party_id, opened_at) VALUES
    ('acc_jean_1', 'CP-10245', 'p_jean', '2021-04-12'),
    ('acc_paul_1', 'CP-10644', 'p_paul', '2022-08-03'),
    ('acc_marie_1', 'CP-10891', 'p_marie', '2020-02-18'),
    ('acc_eric_1', 'CP-11562', 'p_eric', '2024-11-05'),
    ('acc_fatou_1', 'CP-11773', 'p_fatou', '2023-07-21'),
    ('acc_aminata_1', 'CP-11902', 'p_aminata', '2025-01-09'),
    ('acc_karite_1', 'PM-20114', 'org_karite', '2022-03-01'),
    ('acc_atlantique_1', 'PM-20308', 'org_atlantique', '2019-09-16');

-- A1, A2, A3, A4 et A5 sont tous représentés dans ce jeu.
INSERT OR IGNORE INTO mandates (id, account_id, mandatary_party_id, valid_from) VALUES
    ('mand_paul_jean', 'acc_jean_1', 'p_paul', '2025-01-06'),
    ('mand_paul_marie', 'acc_marie_1', 'p_paul', '2025-02-14'),
    ('mand_jean_marie', 'acc_marie_1', 'p_jean', '2025-06-10'),
    ('mand_jean_eric', 'acc_eric_1', 'p_jean', '2025-04-12'),
    ('mand_eric_jean', 'acc_jean_1', 'p_eric', '2025-04-15'),
    ('mand_eric_karite', 'acc_karite_1', 'p_eric', '2024-09-01'),
    ('mand_fatou_karite', 'acc_karite_1', 'p_fatou', '2024-09-01');

-- Les bénéficiaires effectifs dépassent ici le seuil métier de 25 %.
INSERT OR IGNORE INTO corporate_roles (
    id, legal_entity_id, person_party_id, role_type,
    ownership_percent, voting_percent, valid_from
) VALUES
    ('role_jean_bo_karite', 'org_karite', 'p_jean', 'beneficial_owner', 40, 40, '2022-03-01'),
    ('role_fatou_bo_karite', 'org_karite', 'p_fatou', 'beneficial_owner', 35, 35, '2022-03-01'),
    ('role_paul_dir_karite', 'org_karite', 'p_paul', 'director', NULL, NULL, '2023-01-12'),
    ('role_eric_sign_karite', 'org_karite', 'p_eric', 'authorized_signatory', NULL, NULL, '2024-09-01'),
    ('role_marie_rep_atlantique', 'org_atlantique', 'p_marie', 'legal_representative', NULL, NULL, '2021-05-17'),
    ('role_aminata_bo_atlantique', 'org_atlantique', 'p_aminata', 'beneficial_owner', 55, 55, '2019-09-16');

-- E1 : Jean -> Marie. E2 : Paul et Éric -> Karité. E3 : Atlantique -> Marie et Fatou.
INSERT OR IGNORE INTO transactions (
    id, source_account_id, destination_account_id, amount, occurred_at, reference
) VALUES
    ('tx_net_001', 'acc_jean_1', 'acc_marie_1', 310000, '2026-09-14 09:12:00', 'VIGIE-TX-001'),
    ('tx_net_002', 'acc_jean_1', 'acc_marie_1', 295000, '2026-09-15 11:47:00', 'VIGIE-TX-002'),
    ('tx_net_003', 'acc_paul_1', 'acc_karite_1', 480000, '2026-09-15 14:02:00', 'VIGIE-TX-003'),
    ('tx_net_004', 'acc_eric_1', 'acc_karite_1', 515000, '2026-09-15 14:18:00', 'VIGIE-TX-004'),
    ('tx_net_005', 'acc_atlantique_1', 'acc_marie_1', 620000, '2026-09-16 08:40:00', 'VIGIE-TX-005'),
    ('tx_net_006', 'acc_atlantique_1', 'acc_fatou_1', 605000, '2026-09-16 08:52:00', 'VIGIE-TX-006'),
    ('tx_net_007', 'acc_aminata_1', 'acc_paul_1', 125000, '2026-09-17 10:30:00', 'VIGIE-TX-007');
