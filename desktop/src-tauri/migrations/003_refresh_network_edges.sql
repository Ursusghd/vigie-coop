DELETE FROM network_edges;

-- A1 : une personne est mandataire du compte détenu par une autre partie.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, occurred_at
)
SELECT
    m.mandatary_party_id, a.owner_party_id, 'A', 'A1', 1,
    'mandate', m.id, m.valid_from
FROM mandates m
JOIN accounts a ON a.id = m.account_id
WHERE m.status = 'active'
  AND a.status = 'active'
  AND m.mandatary_party_id <> a.owner_party_id;

-- A2 : deux titulaires de comptes ont un mandataire commun.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, context_party_id, occurred_at
)
SELECT
    CASE WHEN a1.owner_party_id < a2.owner_party_id THEN a1.owner_party_id ELSE a2.owner_party_id END,
    CASE WHEN a1.owner_party_id < a2.owner_party_id THEN a2.owner_party_id ELSE a1.owner_party_id END,
    'A', 'A2', 0,
    'shared_mandatary', m1.id || '+' || m2.id, m1.mandatary_party_id,
    CASE WHEN m1.valid_from > m2.valid_from THEN m1.valid_from ELSE m2.valid_from END
FROM mandates m1
JOIN mandates m2
  ON m2.mandatary_party_id = m1.mandatary_party_id
 AND m1.id < m2.id
JOIN accounts a1 ON a1.id = m1.account_id
JOIN accounts a2 ON a2.id = m2.account_id
WHERE m1.status = 'active'
  AND m2.status = 'active'
  AND a1.status = 'active'
  AND a2.status = 'active'
  AND a1.owner_party_id <> a2.owner_party_id;

-- A3 : deux personnes sont mandataires du même compte.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, context_party_id, occurred_at
)
SELECT
    CASE WHEN m1.mandatary_party_id < m2.mandatary_party_id THEN m1.mandatary_party_id ELSE m2.mandatary_party_id END,
    CASE WHEN m1.mandatary_party_id < m2.mandatary_party_id THEN m2.mandatary_party_id ELSE m1.mandatary_party_id END,
    'A', 'A3', 0,
    'shared_account', m1.id || '+' || m2.id, a.owner_party_id,
    CASE WHEN m1.valid_from > m2.valid_from THEN m1.valid_from ELSE m2.valid_from END
FROM mandates m1
JOIN mandates m2
  ON m2.account_id = m1.account_id
 AND m1.id < m2.id
JOIN accounts a ON a.id = m1.account_id
WHERE m1.status = 'active'
  AND m2.status = 'active'
  AND a.status = 'active'
  AND m1.mandatary_party_id <> m2.mandatary_party_id;

-- A4 : deux parties sont mandataires l'une de l'autre.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, occurred_at
)
WITH direct_mandates AS (
    SELECT m.id, m.mandatary_party_id AS source_id, a.owner_party_id AS target_id, m.valid_from
    FROM mandates m
    JOIN accounts a ON a.id = m.account_id
    WHERE m.status = 'active' AND a.status = 'active'
)
SELECT
    d1.source_id, d1.target_id, 'A', 'A4', 0,
    'reciprocal_mandates', d1.id || '+' || d2.id,
    CASE WHEN d1.valid_from > d2.valid_from THEN d1.valid_from ELSE d2.valid_from END
FROM direct_mandates d1
JOIN direct_mandates d2
  ON d2.source_id = d1.target_id
 AND d2.target_id = d1.source_id
WHERE d1.source_id < d1.target_id;

-- A5 : chaîne A mandataire de B, B mandataire de C.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, context_party_id, occurred_at
)
WITH direct_mandates AS (
    SELECT m.id, m.mandatary_party_id AS source_id, a.owner_party_id AS target_id, m.valid_from
    FROM mandates m
    JOIN accounts a ON a.id = m.account_id
    WHERE m.status = 'active' AND a.status = 'active'
)
SELECT
    d1.source_id, d2.target_id, 'A', 'A5', 1,
    'mandate_chain', d1.id || '+' || d2.id, d1.target_id,
    CASE WHEN d1.valid_from > d2.valid_from THEN d1.valid_from ELSE d2.valid_from END
FROM direct_mandates d1
JOIN direct_mandates d2 ON d2.source_id = d1.target_id
WHERE d1.source_id <> d2.target_id;

-- B1 : bénéficiaire effectif (> 25 % du capital ou des droits de vote).
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, occurred_at
)
SELECT
    person_party_id, legal_entity_id, 'B', 'B1', 1,
    'corporate_role', id, valid_from
FROM corporate_roles
WHERE status = 'active'
  AND role_type = 'beneficial_owner'
  AND (COALESCE(ownership_percent, 0) > 25 OR COALESCE(voting_percent, 0) > 25);

-- B2 : deux bénéficiaires effectifs de la même personne morale.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, context_party_id, occurred_at
)
SELECT
    CASE WHEN r1.person_party_id < r2.person_party_id THEN r1.person_party_id ELSE r2.person_party_id END,
    CASE WHEN r1.person_party_id < r2.person_party_id THEN r2.person_party_id ELSE r1.person_party_id END,
    'B', 'B2', 0,
    'shared_legal_entity', r1.id || '+' || r2.id, r1.legal_entity_id,
    CASE WHEN r1.valid_from > r2.valid_from THEN r1.valid_from ELSE r2.valid_from END
FROM corporate_roles r1
JOIN corporate_roles r2
  ON r2.legal_entity_id = r1.legal_entity_id
 AND r1.id < r2.id
WHERE r1.status = 'active'
  AND r2.status = 'active'
  AND r1.role_type = 'beneficial_owner'
  AND r2.role_type = 'beneficial_owner'
  AND (COALESCE(r1.ownership_percent, 0) > 25 OR COALESCE(r1.voting_percent, 0) > 25)
  AND (COALESCE(r2.ownership_percent, 0) > 25 OR COALESCE(r2.voting_percent, 0) > 25)
  AND r1.person_party_id <> r2.person_party_id;

-- B3 : dirigeant ou représentant légal de la personne morale.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, occurred_at
)
SELECT
    person_party_id, legal_entity_id, 'B', 'B3', 1,
    'corporate_role', id, valid_from
FROM corporate_roles
WHERE status = 'active'
  AND role_type IN ('director', 'legal_representative');

-- B4 : signataire autorisé du compte de la personne morale.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, occurred_at
)
SELECT
    person_party_id, legal_entity_id, 'B', 'B4', 1,
    'corporate_role', id, valid_from
FROM corporate_roles
WHERE status = 'active'
  AND role_type = 'authorized_signatory';

-- E1 : transfert direct entre deux titulaires. La projection conserve les 90 derniers jours.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, amount, occurred_at
)
SELECT
    source.owner_party_id, destination.owner_party_id, 'E', 'E1', 1,
    'transaction', t.id, t.amount, t.occurred_at
FROM transactions t
JOIN accounts source ON source.id = t.source_account_id
JOIN accounts destination ON destination.id = t.destination_account_id
WHERE t.status = 'posted'
  AND t.occurred_at >= datetime('now', '-90 days')
  AND source.owner_party_id <> destination.owner_party_id;

-- E2 : deux émetteurs distincts vers le même bénéficiaire dans une fenêtre de 48 h.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, context_party_id, amount, occurred_at
)
SELECT
    CASE WHEN s1.owner_party_id < s2.owner_party_id THEN s1.owner_party_id ELSE s2.owner_party_id END,
    CASE WHEN s1.owner_party_id < s2.owner_party_id THEN s2.owner_party_id ELSE s1.owner_party_id END,
    'E', 'E2', 0,
    'common_beneficiary', t1.id || '+' || t2.id, d1.owner_party_id,
    t1.amount + t2.amount,
    CASE WHEN t1.occurred_at > t2.occurred_at THEN t1.occurred_at ELSE t2.occurred_at END
FROM transactions t1
JOIN transactions t2
  ON t2.destination_account_id = t1.destination_account_id
 AND t1.id < t2.id
JOIN accounts s1 ON s1.id = t1.source_account_id
JOIN accounts s2 ON s2.id = t2.source_account_id
JOIN accounts d1 ON d1.id = t1.destination_account_id
WHERE t1.status = 'posted'
  AND t2.status = 'posted'
  AND t1.occurred_at >= datetime('now', '-90 days')
  AND t2.occurred_at >= datetime('now', '-90 days')
  AND ABS(julianday(t1.occurred_at) - julianday(t2.occurred_at)) <= 2
  AND s1.owner_party_id <> s2.owner_party_id;

-- E3 : deux bénéficiaires distincts reçoivent de la même source dans une fenêtre de 48 h.
INSERT INTO network_edges (
    source_party_id, target_party_id, family, relation_code, directed,
    evidence_type, evidence_id, context_party_id, amount, occurred_at
)
SELECT
    CASE WHEN d1.owner_party_id < d2.owner_party_id THEN d1.owner_party_id ELSE d2.owner_party_id END,
    CASE WHEN d1.owner_party_id < d2.owner_party_id THEN d2.owner_party_id ELSE d1.owner_party_id END,
    'E', 'E3', 0,
    'common_source', t1.id || '+' || t2.id, s1.owner_party_id,
    t1.amount + t2.amount,
    CASE WHEN t1.occurred_at > t2.occurred_at THEN t1.occurred_at ELSE t2.occurred_at END
FROM transactions t1
JOIN transactions t2
  ON t2.source_account_id = t1.source_account_id
 AND t1.id < t2.id
JOIN accounts s1 ON s1.id = t1.source_account_id
JOIN accounts d1 ON d1.id = t1.destination_account_id
JOIN accounts d2 ON d2.id = t2.destination_account_id
WHERE t1.status = 'posted'
  AND t2.status = 'posted'
  AND t1.occurred_at >= datetime('now', '-90 days')
  AND t2.occurred_at >= datetime('now', '-90 days')
  AND ABS(julianday(t1.occurred_at) - julianday(t2.occurred_at)) <= 2
  AND d1.owner_party_id <> d2.owner_party_id;

INSERT INTO network_projection_meta (singleton_id, rebuilt_at, edge_count)
VALUES (1, CURRENT_TIMESTAMP, (SELECT COUNT(*) FROM network_edges))
ON CONFLICT(singleton_id) DO UPDATE SET
    rebuilt_at = excluded.rebuilt_at,
    edge_count = excluded.edge_count;
