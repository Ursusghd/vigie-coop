PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

-- Journal d'audit en ajout seul (exigence CIF S11). Une ligne par action
-- d'un agent : connexion, consultation d'un dossier, accusé de lecture
-- (art. 19), décision, import, export PDF, modification de règle ou de
-- configuration. L'auteur est toujours celui de la session Rust (auth.rs),
-- jamais un nom fourni par le frontend.
--
-- Deux protections complémentaires :
-- 1. les déclencheurs ci-dessous refusent toute modification et toute
--    suppression depuis l'application ;
-- 2. chaque ligne porte l'empreinte SHA-256 de son contenu et de la ligne
--    précédente (chaînage, voir journal.rs). Une ligne modifiée ou retirée
--    hors de l'application, directement dans le fichier, casse la chaîne et
--    `verifier_journal` le signale.
-- Limite assumée : quelqu'un qui a accès au fichier peut réécrire toute la
-- chaîne depuis la ligne altérée. Seul un ancrage externe de la dernière
-- empreinte (export signé, copie hors poste) l'empêcherait.
CREATE TABLE IF NOT EXISTS journal_audit (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    horodatage TEXT NOT NULL,
    identifiant TEXT NOT NULL,
    nom TEXT NOT NULL,
    role TEXT NOT NULL,
    action TEXT NOT NULL,
    objet TEXT NOT NULL,
    details TEXT NOT NULL,
    empreinte_precedente TEXT NOT NULL,
    empreinte TEXT NOT NULL UNIQUE
);

CREATE INDEX IF NOT EXISTS idx_journal_audit_objet ON journal_audit (objet);

CREATE TRIGGER IF NOT EXISTS journal_audit_sans_modification
BEFORE UPDATE ON journal_audit
BEGIN
    SELECT RAISE(ABORT, 'Journal d''audit en ajout seul : modification refusée');
END;

CREATE TRIGGER IF NOT EXISTS journal_audit_sans_suppression
BEFORE DELETE ON journal_audit
BEGIN
    SELECT RAISE(ABORT, 'Journal d''audit en ajout seul : suppression refusée');
END;
