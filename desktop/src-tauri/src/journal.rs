use chrono::{SecondsFormat, Utc};
use ring::digest::{digest, SHA256};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

use crate::auth::Acteur;

// Journal d'audit en ajout seul (exigence CIF S11), dans
// `vigie-coop-journal.sqlite` (migration 015). Les commandes de lib.rs y
// inscrivent chaque action après l'avoir réussie, avec l'agent de la
// session (auth.rs). Le chaînage par empreinte SHA-256 rend détectable
// toute ligne modifiée ou retirée directement dans le fichier.

const SCHEMA: &str = include_str!("../migrations/015_journal_audit.sql");

/// Empreinte « précédente » de la toute première ligne.
const ORIGINE: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Une connexion refusée n'a pas d'acteur authentifié : on trace
/// l'identifiant tenté sous ce rôle.
pub const ROLE_NON_AUTHENTIFIE: &str = "non_authentifie";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntreeJournal {
    pub seq: i64,
    pub horodatage: String,
    pub identifiant: String,
    pub nom: String,
    pub role: String,
    pub action: String,
    pub objet: String,
    pub details: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationJournal {
    pub entrees: i64,
    pub intact: bool,
    /// Première ligne dont l'empreinte ne correspond plus.
    pub premiere_rupture: Option<i64>,
}

pub struct JournalState {
    connection: Mutex<Connection>,
}

impl JournalState {
    pub fn open(path: &Path) -> Result<Self, String> {
        let connection = Connection::open(path).map_err(db_error)?;
        connection.execute_batch(SCHEMA).map_err(db_error)?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    #[cfg(test)]
    fn in_memory() -> Result<Self, String> {
        let connection = Connection::open_in_memory().map_err(db_error)?;
        connection.execute_batch(SCHEMA).map_err(db_error)?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    pub fn tracer(&self, acteur: &Acteur, action: &str, objet: &str, details: &str) -> Result<(), String> {
        self.inscrire(&acteur.identifiant, &acteur.nom, acteur.role.code(), action, objet, details)
    }

    /// Pour les événements sans session valide (connexion refusée).
    pub fn tracer_sans_session(&self, identifiant: &str, action: &str, details: &str) -> Result<(), String> {
        self.inscrire(identifiant, "", ROLE_NON_AUTHENTIFIE, action, "session", details)
    }

    fn inscrire(
        &self,
        identifiant: &str,
        nom: &str,
        role: &str,
        action: &str,
        objet: &str,
        details: &str,
    ) -> Result<(), String> {
        let mut connection = self.connection.lock().map_err(lock_error)?;
        // Lecture de la dernière empreinte et insertion dans la même
        // transaction : deux inscriptions ne peuvent pas se chaîner au même
        // prédécesseur.
        let transaction = connection.transaction().map_err(db_error)?;
        let (seq, precedente): (i64, String) = transaction
            .query_row("SELECT seq, empreinte FROM journal_audit ORDER BY seq DESC LIMIT 1", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()
            .map_err(db_error)?
            .map(|(seq, empreinte): (i64, String)| (seq + 1, empreinte))
            .unwrap_or((1, ORIGINE.to_string()));
        let horodatage = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        let entree = EntreeJournal {
            seq,
            horodatage,
            identifiant: identifiant.to_string(),
            nom: nom.to_string(),
            role: role.to_string(),
            action: action.to_string(),
            objet: objet.to_string(),
            details: details.to_string(),
        };
        let empreinte = calculer_empreinte(&precedente, &entree);
        transaction
            .execute(
                "INSERT INTO journal_audit (
                    seq, horodatage, identifiant, nom, role, action, objet, details,
                    empreinte_precedente, empreinte
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    entree.seq, entree.horodatage, entree.identifiant, entree.nom, entree.role,
                    entree.action, entree.objet, entree.details, precedente, empreinte
                ],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)
    }

    /// Entrées les plus récentes d'abord ; `objet` filtre sur un dossier.
    pub fn lister(&self, limite: usize, objet: Option<&str>) -> Result<Vec<EntreeJournal>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let mut requete = connection
            .prepare(
                "SELECT seq, horodatage, identifiant, nom, role, action, objet, details
                 FROM journal_audit WHERE ?1 IS NULL OR objet = ?1
                 ORDER BY seq DESC LIMIT ?2",
            )
            .map_err(db_error)?;
        let lignes = requete
            .query_map(params![objet, limite.min(1000) as i64], |row| {
                Ok(EntreeJournal {
                    seq: row.get(0)?,
                    horodatage: row.get(1)?,
                    identifiant: row.get(2)?,
                    nom: row.get(3)?,
                    role: row.get(4)?,
                    action: row.get(5)?,
                    objet: row.get(6)?,
                    details: row.get(7)?,
                })
            })
            .map_err(db_error)?;
        lignes.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    /// Recalcule toute la chaîne depuis la première ligne.
    pub fn verifier(&self) -> Result<VerificationJournal, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let mut requete = connection
            .prepare(
                "SELECT seq, horodatage, identifiant, nom, role, action, objet, details,
                        empreinte_precedente, empreinte
                 FROM journal_audit ORDER BY seq ASC",
            )
            .map_err(db_error)?;
        let mut lignes = requete.query([]).map_err(db_error)?;
        let mut attendue_precedente = ORIGINE.to_string();
        let mut seq_attendu = 1;
        let mut entrees = 0;
        while let Some(row) = lignes.next().map_err(db_error)? {
            entrees += 1;
            let entree = EntreeJournal {
                seq: row.get(0).map_err(db_error)?,
                horodatage: row.get(1).map_err(db_error)?,
                identifiant: row.get(2).map_err(db_error)?,
                nom: row.get(3).map_err(db_error)?,
                role: row.get(4).map_err(db_error)?,
                action: row.get(5).map_err(db_error)?,
                objet: row.get(6).map_err(db_error)?,
                details: row.get(7).map_err(db_error)?,
            };
            let precedente: String = row.get(8).map_err(db_error)?;
            let empreinte: String = row.get(9).map_err(db_error)?;
            // Un numéro manquant signale une ligne retirée.
            if entree.seq != seq_attendu
                || precedente != attendue_precedente
                || empreinte != calculer_empreinte(&precedente, &entree)
            {
                return Ok(VerificationJournal { entrees, intact: false, premiere_rupture: Some(entree.seq) });
            }
            attendue_precedente = empreinte;
            seq_attendu += 1;
        }
        Ok(VerificationJournal { entrees, intact: true, premiere_rupture: None })
    }
}

/// Champs séparés par un octet nul, qui ne peut figurer dans aucun texte
/// saisi : deux contenus différents ne produisent pas la même suite d'octets.
fn calculer_empreinte(precedente: &str, entree: &EntreeJournal) -> String {
    let seq = entree.seq.to_string();
    let contenu = [
        precedente,
        &seq,
        &entree.horodatage,
        &entree.identifiant,
        &entree.nom,
        &entree.role,
        &entree.action,
        &entree.objet,
        &entree.details,
    ]
    .join("\0");
    digest(&SHA256, contenu.as_bytes())
        .as_ref()
        .iter()
        .map(|octet| format!("{octet:02x}"))
        .collect()
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Journal d'audit : {error}")
}

fn lock_error<T>(_: T) -> String {
    "Le journal d'audit est indisponible".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Role;

    fn kossou() -> Acteur {
        Acteur { identifiant: "conformite.dantokpa".to_string(), nom: "KOSSOU A.".to_string(), role: Role::Conformite }
    }

    fn journal_avec_trois_lignes() -> JournalState {
        let journal = JournalState::in_memory().unwrap();
        journal.tracer(&kossou(), "connexion", "session", "").unwrap();
        journal.tracer(&kossou(), "lecture_alerte", "alerte:al-011", "Accusé de lecture").unwrap();
        journal.tracer(&kossou(), "decision_sanctions", "sanctions:m1", "ecartee").unwrap();
        journal
    }

    #[test]
    fn les_entrees_sont_listees_de_la_plus_recente_a_la_plus_ancienne() {
        let journal = journal_avec_trois_lignes();
        let entrees = journal.lister(10, None).unwrap();
        assert_eq!(entrees.iter().map(|e| e.seq).collect::<Vec<_>>(), vec![3, 2, 1]);
        assert_eq!(entrees[0].nom, "KOSSOU A.");
        assert_eq!(entrees[0].role, "conformite");
        assert_eq!(journal.lister(10, Some("alerte:al-011")).unwrap().len(), 1);
    }

    #[test]
    fn un_journal_intact_est_reconnu() {
        let verification = journal_avec_trois_lignes().verifier().unwrap();
        assert!(verification.intact);
        assert_eq!(verification.entrees, 3);
    }

    #[test]
    fn modifier_ou_supprimer_une_ligne_est_refuse() {
        let journal = journal_avec_trois_lignes();
        let connection = journal.connection.lock().unwrap();
        let modification = connection.execute("UPDATE journal_audit SET details = 'confirmee' WHERE seq = 3", []);
        assert!(modification.unwrap_err().to_string().contains("ajout seul"));
        let suppression = connection.execute("DELETE FROM journal_audit WHERE seq = 2", []);
        assert!(suppression.unwrap_err().to_string().contains("ajout seul"));
    }

    #[test]
    fn une_ligne_alteree_hors_application_casse_la_chaine() {
        let journal = journal_avec_trois_lignes();
        {
            let connection = journal.connection.lock().unwrap();
            // Contournement d'un attaquant qui a accès au fichier.
            connection.execute_batch("DROP TRIGGER journal_audit_sans_modification").unwrap();
            connection.execute("UPDATE journal_audit SET details = 'confirmee' WHERE seq = 3", []).unwrap();
        }
        let verification = journal.verifier().unwrap();
        assert!(!verification.intact);
        assert_eq!(verification.premiere_rupture, Some(3));
    }

    #[test]
    fn une_ligne_retiree_hors_application_est_detectee() {
        let journal = journal_avec_trois_lignes();
        {
            let connection = journal.connection.lock().unwrap();
            connection.execute_batch("DROP TRIGGER journal_audit_sans_suppression").unwrap();
            connection.execute("DELETE FROM journal_audit WHERE seq = 2", []).unwrap();
        }
        let verification = journal.verifier().unwrap();
        assert!(!verification.intact);
        assert_eq!(verification.premiere_rupture, Some(3));
    }

    #[test]
    fn une_connexion_refusee_est_tracee_sans_acteur() {
        let journal = JournalState::in_memory().unwrap();
        journal.tracer_sans_session("inconnu", "connexion_refusee", "Identifiant ou mot de passe incorrect").unwrap();
        let entree = &journal.lister(1, None).unwrap()[0];
        assert_eq!(entree.role, ROLE_NON_AUTHENTIFIE);
        assert_eq!(entree.identifiant, "inconnu");
        assert!(journal.verifier().unwrap().intact);
    }
}
