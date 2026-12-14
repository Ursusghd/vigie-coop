// Ouverture des bases SQLite du poste, en un seul endroit.
//
// Construction avec la fonction `chiffrement` (installateur, voir
// Cargo.toml et docs/SECURITE_CHIFFREMENT.md) : chaque base est chiffrée par
// SQLCipher (AES-256, page par page, y compris le journal WAL). La clé, 32
// octets aléatoires tirés au premier lancement, est rangée dans le
// répertoire de données de l'application :
//   - sous Windows, protégée par DPAPI : seul le compte Windows qui l'a créée
//     peut la relire, une copie du disque ou du dossier ne suffit pas ;
//   - ailleurs, fichier lisible par le seul utilisateur (droits 0600).
// Une base encore en clair (poste installé avant le chiffrement) est
// convertie au premier démarrage, sans perte de données.
//
// Construction sans cette fonction (développement) : bases en clair, comme
// avant ; `chiffrement_actif()` le dit à l'écran « À propos ».

use rusqlite::Connection;
use std::path::{Path, PathBuf};
#[cfg(feature = "chiffrement")]
use std::sync::OnceLock;

#[cfg(feature = "chiffrement")]
static CLE: OnceLock<String> = OnceLock::new();

/// Les bases du poste sont-elles chiffrées dans cette construction ?
pub fn chiffrement_actif() -> bool {
    cfg!(feature = "chiffrement")
}

/// Bases du poste, dans le répertoire de données.
pub const FICHIERS_BASES: [&str; 7] = [
    "vigie-coop-auth.sqlite",
    "vigie-coop-journal.sqlite",
    "vigie-coop-network.sqlite",
    "vigie-coop-identity.sqlite",
    "vigie-coop-profilage.sqlite",
    "vigie-coop-regles.sqlite",
    "vigie-coop-central-cache.sqlite",
];

/// Fichier témoin : la rotation de la clé a été demandée, elle se fait au
/// prochain démarrage, avant qu'aucune base ne soit ouverte (une base ne
/// change pas de clé pendant que d'autres connexions l'utilisent).
const ROTATION_DEMANDEE: &str = "rotation-cle.demandee";

/// À appeler une fois au démarrage, AVANT toute ouverture de base.
#[allow(unused_variables)]
pub fn preparer_cle(repertoire: &Path) -> Result<(), String> {
    #[cfg(feature = "chiffrement")]
    {
        let mut cle = cle::lire_ou_creer(repertoire)?;
        if repertoire.join(ROTATION_DEMANDEE).exists() {
            cle = cle::tourner(repertoire, &cle)?;
            let _ = std::fs::remove_file(repertoire.join(ROTATION_DEMANDEE));
            eprintln!("Clé des bases renouvelée");
        }
        let _ = CLE.set(cle);
    }
    Ok(())
}

/// Demande le renouvellement de la clé au prochain démarrage.
pub fn demander_rotation(repertoire: &Path) -> Result<(), String> {
    if !chiffrement_actif() {
        return Err("Les bases de cette installation ne sont pas chiffrées : aucune clé à renouveler.".to_string());
    }
    std::fs::write(repertoire.join(ROTATION_DEMANDEE), b"1").map_err(|e| format!("Demande impossible : {e}"))
}

/// Copie cohérente de toutes les bases dans
/// `<données>/Sauvegardes/<date>/`. Chaque copie garde le chiffrement de
/// l'original : la sauvegarde ne se relit qu'avec la clé de ce poste.
/// Restauration : application fermée, recopier les fichiers du dossier de
/// sauvegarde dans le répertoire de données (docs/SECURITE_CHIFFREMENT.md).
pub fn sauvegarder_tout(repertoire: &Path) -> Result<PathBuf, String> {
    let dossier = repertoire
        .join("Sauvegardes")
        .join(chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string());
    std::fs::create_dir_all(&dossier).map_err(|e| format!("Sauvegarde impossible : {e}"))?;
    for nom in FICHIERS_BASES {
        let source = repertoire.join(nom);
        if !source.exists() {
            continue;
        }
        let connexion = ouvrir(&source).map_err(|e| format!("{nom} : {e}"))?;
        sauvegarder(&connexion, &dossier.join(nom))?;
    }
    Ok(dossier)
}

/// Ouvre (ou crée) une base du poste.
pub fn ouvrir(chemin: &Path) -> rusqlite::Result<Connection> {
    #[cfg(feature = "chiffrement")]
    {
        let cle = CLE
            .get()
            .ok_or_else(|| rusqlite::Error::InvalidParameterName("clé des bases non préparée".into()))?;
        if base_en_clair(chemin) {
            convertir_en_chiffree(chemin, cle)?;
        }
        let connection = Connection::open(chemin)?;
        appliquer_cle(&connection, cle)?;
        // Lecture immédiate : une mauvaise clé échoue ici, avec un message
        // clair, et non au premier écran.
        connection.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
        Ok(connection)
    }
    #[cfg(not(feature = "chiffrement"))]
    {
        Connection::open(chemin)
    }
}

/// Copie de sauvegarde cohérente d'une base ouverte, chiffrée avec la même
/// clé que l'original (`VACUUM INTO` copie les pages telles quelles).
fn sauvegarder(connection: &Connection, destination: &Path) -> Result<(), String> {
    if destination.exists() {
        std::fs::remove_file(destination).map_err(|e| format!("Sauvegarde impossible : {e}"))?;
    }
    connection
        .execute("VACUUM INTO ?1", [destination.to_string_lossy().as_ref()])
        .map_err(|e| format!("Sauvegarde impossible : {e}"))?;
    Ok(())
}

#[cfg(feature = "chiffrement")]
fn appliquer_cle(connection: &Connection, cle: &str) -> rusqlite::Result<()> {
    // Clé brute en hexadécimal : pas de dérivation PBKDF2 à chaque ouverture.
    connection.execute_batch(&format!("PRAGMA key = \"x'{cle}'\";"))
}

/// Une base SQLite en clair commence par « SQLite format 3\0 » ; une base
/// SQLCipher commence par des octets aléatoires.
#[cfg(feature = "chiffrement")]
fn base_en_clair(chemin: &Path) -> bool {
    use std::io::Read;
    let Ok(mut fichier) = std::fs::File::open(chemin) else {
        return false;
    };
    let mut entete = [0u8; 16];
    fichier.read_exact(&mut entete).is_ok() && &entete == b"SQLite format 3\0"
}

#[cfg(feature = "chiffrement")]
fn convertir_en_chiffree(chemin: &Path, cle: &str) -> rusqlite::Result<()> {
    let temporaire = chemin.with_extension("chiffrement-en-cours");
    let _ = std::fs::remove_file(&temporaire);
    {
        let clair = Connection::open(chemin)?;
        // Tout ce qui est encore dans le journal WAL rejoint la base.
        clair.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        clair.execute(
            &format!("ATTACH DATABASE ?1 AS chiffree KEY \"x'{cle}'\""),
            [temporaire.to_string_lossy().as_ref()],
        )?;
        clair.query_row("SELECT sqlcipher_export('chiffree')", [], |_| Ok(()))?;
        let version: i64 = clair.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        clair.execute_batch(&format!("PRAGMA chiffree.user_version = {version}; DETACH DATABASE chiffree;"))?;
    }
    let sauvegarde_claire = chemin.with_extension("avant-chiffrement");
    std::fs::rename(chemin, &sauvegarde_claire).map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;
    std::fs::rename(&temporaire, chemin).map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;
    for suffixe in ["-wal", "-shm"] {
        let mut annexe = chemin.as_os_str().to_owned();
        annexe.push(suffixe);
        let _ = std::fs::remove_file(annexe);
    }
    // La copie en clair ne doit pas rester sur le disque.
    let _ = std::fs::remove_file(&sauvegarde_claire);
    eprintln!("Base convertie en base chiffrée : {}", chemin.display());
    Ok(())
}

#[cfg(feature = "chiffrement")]
pub(crate) mod cle {
    use std::path::Path;

    const FICHIER: &str = "cle-bases.bin";

    pub fn lire_ou_creer(repertoire: &Path) -> Result<String, String> {
        let chemin = repertoire.join(FICHIER);
        if let Ok(protegee) = std::fs::read(&chemin) {
            let brute = deproteger(&protegee)?;
            return Ok(hex(&brute));
        }
        let mut brute = [0u8; 32];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut brute)
            .map_err(|_| "Générateur aléatoire indisponible".to_string())?;
        let protegee = proteger(&brute)?;
        ecrire_prive(&chemin, &protegee)?;
        Ok(hex(&brute))
    }

    /// Nouvelle clé : chaque base existante est rechiffrée (`PRAGMA rekey`),
    /// puis la nouvelle clé remplace l'ancienne sur le disque. Renvoie la
    /// nouvelle clé.
    pub fn tourner(repertoire: &Path, ancienne: &str) -> Result<String, String> {
        let mut brute = [0u8; 32];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut brute)
            .map_err(|_| "Générateur aléatoire indisponible".to_string())?;
        let nouvelle = hex(&brute);
        for nom in super::FICHIERS_BASES {
            let chemin = repertoire.join(nom);
            if !chemin.exists() {
                continue;
            }
            let connexion = rusqlite::Connection::open(&chemin).map_err(|e| format!("{nom} : {e}"))?;
            connexion
                .execute_batch(&format!("PRAGMA key = \"x'{ancienne}'\"; PRAGMA rekey = \"x'{nouvelle}'\";"))
                .map_err(|e| format!("{nom} : rechiffrement impossible ({e})"))?;
        }
        let protegee = proteger(&brute)?;
        let chemin = repertoire.join(FICHIER);
        let provisoire = repertoire.join("cle-bases.nouvelle");
        let _ = std::fs::remove_file(&provisoire);
        ecrire_prive(&provisoire, &protegee)?;
        std::fs::rename(&provisoire, &chemin).map_err(|e| format!("Clé des bases : remplacement impossible ({e})"))?;
        Ok(nouvelle)
    }

    pub fn hex(octets: &[u8]) -> String {
        octets.iter().map(|o| format!("{o:02x}")).collect()
    }

    #[cfg(windows)]
    fn proteger(donnees: &[u8]) -> Result<Vec<u8>, String> {
        dpapi::proteger(donnees)
    }
    #[cfg(windows)]
    fn deproteger(donnees: &[u8]) -> Result<Vec<u8>, String> {
        dpapi::deproteger(donnees)
    }
    #[cfg(not(windows))]
    fn proteger(donnees: &[u8]) -> Result<Vec<u8>, String> {
        Ok(donnees.to_vec())
    }
    #[cfg(not(windows))]
    fn deproteger(donnees: &[u8]) -> Result<Vec<u8>, String> {
        if donnees.len() != 32 {
            return Err("Clé des bases illisible".to_string());
        }
        Ok(donnees.to_vec())
    }

    fn ecrire_prive(chemin: &Path, octets: &[u8]) -> Result<(), String> {
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(chemin)
                .map_err(|e| format!("Clé des bases : écriture impossible ({e})"))?;
            f.write_all(octets).map_err(|e| format!("Clé des bases : écriture impossible ({e})"))
        }
        #[cfg(not(unix))]
        {
            std::fs::write(chemin, octets).map_err(|e| format!("Clé des bases : écriture impossible ({e})"))
        }
    }

    #[cfg(windows)]
    mod dpapi {
        use windows_sys::Win32::Foundation::LocalFree;
        use windows_sys::Win32::Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };

        fn appel(
            donnees: &[u8],
            proteger: bool,
        ) -> Result<Vec<u8>, String> {
            let entree = CRYPT_INTEGER_BLOB { cbData: donnees.len() as u32, pbData: donnees.as_ptr() as *mut u8 };
            let mut sortie = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
            // SAFETY: entrée et sortie sont des BLOB valides ; la mémoire de
            // sortie, allouée par Windows, est libérée par LocalFree.
            let ok = unsafe {
                if proteger {
                    CryptProtectData(&entree, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut sortie)
                } else {
                    CryptUnprotectData(&entree, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut sortie)
                }
            };
            if ok == 0 {
                return Err(if proteger {
                    "Protection de la clé des bases impossible (DPAPI)".to_string()
                } else {
                    "Clé des bases illisible : elle a été créée par un autre compte Windows".to_string()
                });
            }
            // SAFETY: Windows garantit pbData valide sur cbData octets.
            let octets = unsafe { std::slice::from_raw_parts(sortie.pbData, sortie.cbData as usize).to_vec() };
            unsafe { LocalFree(sortie.pbData as _) };
            Ok(octets)
        }

        pub fn proteger(donnees: &[u8]) -> Result<Vec<u8>, String> {
            appel(donnees, true)
        }
        pub fn deproteger(donnees: &[u8]) -> Result<Vec<u8>, String> {
            appel(donnees, false)
        }
    }
}

/// Bases des moteurs (réseau, identités, profilage, règles) d'un poste qui a
/// tourné en mode démonstration : elles contiennent des clients et des
/// listes fictifs. Au démarrage, si un marqueur connu du jeu de
/// démonstration y est trouvé, ces quatre bases sont mises de côté
/// (renommées « .demo-retiree », rien n'est effacé) et le poste repart avec
/// des bases propres. Comptes, journal d'audit et copie hors ligne ne sont
/// jamais touchés.
pub fn retirer_bases_demo(repertoire: &Path) {
    const MARQUEURS: [(&str, &str); 3] = [
        ("vigie-coop-identity.sqlite", "SELECT 1 FROM watchlist_entries WHERE id IN ('wl-ppe-bj-01', 'wl-onu-2253-01') LIMIT 1"),
        ("vigie-coop-identity.sqlite", "SELECT 1 FROM client_identities WHERE id IN ('ci_kouassi_1', 'ci_koffi') LIMIT 1"),
        ("vigie-coop-profilage.sqlite", "SELECT 1 FROM profil_clients WHERE id IN ('pc-kouassi', 'pc-adeyemi', 'pc-diallo') LIMIT 1"),
    ];
    let demo = MARQUEURS.iter().any(|(fichier, sql)| {
        let chemin = repertoire.join(fichier);
        chemin.exists()
            && ouvrir(&chemin)
                .ok()
                .and_then(|c| c.query_row(sql, [], |_| Ok(())).ok())
                .is_some()
    });
    if !demo {
        return;
    }
    let horodatage = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    for nom in ["vigie-coop-network.sqlite", "vigie-coop-identity.sqlite", "vigie-coop-profilage.sqlite", "vigie-coop-regles.sqlite"] {
        let chemin = repertoire.join(nom);
        if chemin.exists() {
            let _ = std::fs::rename(&chemin, repertoire.join(format!("{nom}.{horodatage}.demo-retiree")));
        }
        for suffixe in ["-wal", "-shm"] {
            let mut annexe = chemin.as_os_str().to_owned();
            annexe.push(suffixe);
            let _ = std::fs::remove_file(annexe);
        }
    }
    eprintln!("Bases du mode démonstration mises de côté : le poste repart avec des bases propres");
}
