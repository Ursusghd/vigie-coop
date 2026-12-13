// Copie locale de la base centrale, pour que le poste continue de travailler
// sans réseau (docs/superpowers/specs/2026-12-13-hors-ligne-design.md) :
//   - `lectures` : dernière réponse de chaque lecture de la base centrale ;
//   - `file` : écritures faites sans réseau, envoyées dans l'ordre au retour ;
//   - `identites` : de quoi reconnaître un agent sans réseau (empreinte du
//     mot de passe, jeton de renouvellement, profil), gardé après chaque
//     connexion complète avec code.
// Base ouverte par `base::ouvrir` : chiffrée dans l'installateur.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS lectures (
    cle    TEXT PRIMARY KEY,
    valeur TEXT NOT NULL,
    le     TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS file (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    identifiant TEXT NOT NULL,
    fonction    TEXT NOT NULL,
    parametres  TEXT NOT NULL,
    libelle     TEXT NOT NULL,
    le          TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS identites (
    identifiant      TEXT PRIMARY KEY,
    email            TEXT NOT NULL,
    empreinte        TEXT NOT NULL,
    rafraichissement TEXT,
    profil           TEXT NOT NULL,
    code_valide_le   TEXT NOT NULL
);
";

/// Ce que le poste garde d'un agent après une connexion complète.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentiteHorsLigne {
    pub identifiant: String,
    pub email: String,
    /// Empreinte PBKDF2 du mot de passe (même format que auth.rs).
    pub empreinte: String,
    pub rafraichissement: Option<String>,
    /// Profil de session (SessionView sérialisée).
    pub profil: serde_json::Value,
    /// Dernière connexion avec code à 6 chiffres, RFC 3339.
    pub code_valide_le: String,
}

pub struct CacheCentral {
    connection: Mutex<Connection>,
}

fn erreur<E: std::fmt::Display>(e: E) -> String {
    format!("Copie locale de la base centrale : {e}")
}

fn maintenant() -> String {
    chrono::Utc::now().to_rfc3339()
}

impl CacheCentral {
    pub fn open(path: &Path) -> Result<Self, String> {
        let connection = crate::base::ouvrir(path).map_err(erreur)?;
        connection.execute_batch(SCHEMA).map_err(erreur)?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    fn c(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.connection.lock().map_err(|_| "Copie locale indisponible".to_string())
    }

    pub fn garder(&self, cle: &str, valeur: &serde_json::Value) -> Result<(), String> {
        self.c()?
            .execute(
                "INSERT INTO lectures (cle, valeur, le) VALUES (?1, ?2, ?3)
                 ON CONFLICT(cle) DO UPDATE SET valeur = excluded.valeur, le = excluded.le",
                params![cle, valeur.to_string(), maintenant()],
            )
            .map_err(erreur)?;
        Ok(())
    }

    /// Dernière copie et son heure (RFC 3339).
    pub fn copie(&self, cle: &str) -> Result<Option<(serde_json::Value, String)>, String> {
        let ligne: Option<(String, String)> = self
            .c()?
            .query_row("SELECT valeur, le FROM lectures WHERE cle = ?1", [cle], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(erreur)?;
        Ok(ligne.and_then(|(v, le)| serde_json::from_str(&v).ok().map(|v| (v, le))))
    }

    /// Modifie la copie sans changer son heure : l'écran montre tout de suite
    /// un acte mis en file.
    pub fn modifier_copie(&self, cle: &str, f: impl FnOnce(&mut serde_json::Value)) -> Result<(), String> {
        let connection = self.c()?;
        let ligne: Option<String> = connection
            .query_row("SELECT valeur FROM lectures WHERE cle = ?1", [cle], |r| r.get(0))
            .optional()
            .map_err(erreur)?;
        if let Some(mut valeur) = ligne.and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok()) {
            f(&mut valeur);
            connection
                .execute("UPDATE lectures SET valeur = ?2 WHERE cle = ?1", params![cle, valeur.to_string()])
                .map_err(erreur)?;
        }
        Ok(())
    }

    pub fn mettre_en_file(&self, identifiant: &str, fonction: &str, parametres: &serde_json::Value, libelle: &str) -> Result<(), String> {
        self.c()?
            .execute(
                "INSERT INTO file (identifiant, fonction, parametres, libelle, le) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![identifiant, fonction, parametres.to_string(), libelle, maintenant()],
            )
            .map_err(erreur)?;
        Ok(())
    }

    /// File d'un agent, dans l'ordre : (id, fonction, paramètres, libellé, heure).
    pub fn file(&self, identifiant: &str) -> Result<Vec<(i64, String, serde_json::Value, String, String)>, String> {
        let connection = self.c()?;
        let mut requete = connection
            .prepare("SELECT id, fonction, parametres, libelle, le FROM file WHERE identifiant = ?1 ORDER BY id")
            .map_err(erreur)?;
        let lignes = requete
            .query_map([identifiant], |r| {
                let p: String = r.get(2)?;
                Ok((r.get(0)?, r.get(1)?, serde_json::from_str(&p).unwrap_or(serde_json::Value::Null), r.get(3)?, r.get(4)?))
            })
            .map_err(erreur)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(erreur)?;
        Ok(lignes)
    }

    pub fn retirer(&self, id: i64) -> Result<(), String> {
        self.c()?.execute("DELETE FROM file WHERE id = ?1", [id]).map_err(erreur)?;
        Ok(())
    }

    pub fn nombre_en_file(&self) -> Result<usize, String> {
        let n: i64 = self.c()?.query_row("SELECT count(*) FROM file", [], |r| r.get(0)).map_err(erreur)?;
        Ok(n as usize)
    }

    pub fn garder_identite(&self, id: &IdentiteHorsLigne) -> Result<(), String> {
        self.c()?
            .execute(
                "INSERT INTO identites (identifiant, email, empreinte, rafraichissement, profil, code_valide_le)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(identifiant) DO UPDATE SET email = excluded.email, empreinte = excluded.empreinte,
                   rafraichissement = excluded.rafraichissement, profil = excluded.profil,
                   code_valide_le = excluded.code_valide_le",
                params![id.identifiant, id.email, id.empreinte, id.rafraichissement, id.profil.to_string(), id.code_valide_le],
            )
            .map_err(erreur)?;
        Ok(())
    }

    pub fn identite(&self, identifiant: &str) -> Result<Option<IdentiteHorsLigne>, String> {
        self.c()?
            .query_row(
                "SELECT identifiant, email, empreinte, rafraichissement, profil, code_valide_le FROM identites WHERE identifiant = ?1",
                [identifiant],
                |r| {
                    let profil: String = r.get(4)?;
                    Ok(IdentiteHorsLigne {
                        identifiant: r.get(0)?,
                        email: r.get(1)?,
                        empreinte: r.get(2)?,
                        rafraichissement: r.get(3)?,
                        profil: serde_json::from_str(&profil).unwrap_or(serde_json::Value::Null),
                        code_valide_le: r.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(erreur)
    }

    /// Identité retrouvée par l'adresse technique de la session centrale.
    pub fn identite_par_email(&self, email: &str) -> Result<Option<IdentiteHorsLigne>, String> {
        let identifiant: Option<String> = self
            .c()?
            .query_row("SELECT identifiant FROM identites WHERE email = ?1", [email], |r| r.get(0))
            .optional()
            .map_err(erreur)?;
        match identifiant {
            Some(i) => self.identite(&i),
            None => Ok(None),
        }
    }

    pub fn changer_rafraichissement(&self, email: &str, rafraichissement: Option<&str>) -> Result<(), String> {
        self.c()?
            .execute("UPDATE identites SET rafraichissement = ?2 WHERE email = ?1", params![email, rafraichissement])
            .map_err(erreur)?;
        Ok(())
    }
}
