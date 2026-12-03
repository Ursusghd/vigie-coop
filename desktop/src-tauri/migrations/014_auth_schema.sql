PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

-- Comptes des agents du poste (exigence CIF S03). Le backend Rust est la
-- seule source de vérité sur l'identité et le rôle : le frontend ne fait
-- qu'afficher la session que Rust lui renvoie, il n'envoie plus jamais de
-- nom ni de rôle à faire confiance.
--
-- Le mot de passe n'est jamais stocké : seule son empreinte PBKDF2-HMAC-SHA256
-- (sel aléatoire par compte, nombre d'itérations conservé pour pouvoir le
-- relever plus tard) au format `pbkdf2-sha256$<iterations>$<sel>$<empreinte>`,
-- sel et empreinte en base64.
CREATE TABLE IF NOT EXISTS comptes (
    identifiant TEXT PRIMARY KEY,
    nom TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('front', 'conformite', 'superadmin')),
    empreinte TEXT NOT NULL,
    actif INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    cree_le TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
