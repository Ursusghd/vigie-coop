use chrono::{SecondsFormat, Utc};
use ring::digest::{digest, SHA256};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use uuid::Uuid;

use crate::auth::Acteur;

// Journal d'audit en ajout seul (exigence CIF S11), dans
// `vigie-coop-journal.sqlite` (migration 015). Les commandes de lib.rs y
// inscrivent chaque action après l'avoir réussie, avec l'agent de la
// session (auth.rs). Le chaînage par empreinte SHA-256 rend détectable
// toute ligne modifiée ou retirée directement dans le fichier.

const SCHEMA: &str = include_str!("../migrations/015_journal_audit.sql");

/// Actes d'une session de la base centrale qui n'ont pas pu y être recopiés
/// faute de réseau. Ils restent aussi, dès leur inscription, dans le journal
/// local chaîné : cette table n'est qu'une file d'envoi.
const SCHEMA_ATTENTE: &str = "CREATE TABLE IF NOT EXISTS actes_a_transmettre (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    identifiant TEXT NOT NULL,
    action TEXT NOT NULL,
    objet TEXT NOT NULL,
    details TEXT NOT NULL,
    cree_le TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);";

/// Empreinte « précédente » de la toute première ligne.
const ORIGINE: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Une connexion refusée n'a pas d'acteur authentifié : on trace
/// l'identifiant tenté sous ce rôle.
pub const ROLE_NON_AUTHENTIFIE: &str = "non_authentifie";

/// Format 1 (S11) : empreinte sur le contenu de base. Format 2 (A05, A08) :
/// ajoute l'identifiant UUID de la ligne et le rattachement de l'auteur
/// (réseau, Coopec, agence). Chaque ligne garde son format : les lignes
/// écrites avant la migration restent vérifiables telles quelles.
const FORMAT_COURANT: i64 = 2;

/// Colonnes ajoutées après la migration 015, créées si absentes.
const COLONNES_FORMAT_2: [(&str, &str); 5] = [
    ("format", "INTEGER NOT NULL DEFAULT 1"),
    ("uuid", "TEXT"),
    ("reseau", "TEXT NOT NULL DEFAULT ''"),
    ("coopec", "TEXT NOT NULL DEFAULT ''"),
    ("agence", "TEXT NOT NULL DEFAULT ''"),
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntreeJournal {
    pub seq: i64,
    /// Absent pour les lignes au format 1.
    pub uuid: Option<String>,
    pub format: i64,
    pub horodatage: String,
    pub identifiant: String,
    pub nom: String,
    pub role: String,
    pub reseau: String,
    pub coopec: String,
    pub agence: String,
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

/// Acte inscrit sur ce poste, à recopier dans le journal de la base centrale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActeATransmettre {
    pub identifiant: String,
    pub action: String,
    pub objet: String,
    pub details: String,
}

pub struct JournalState {
    connection: Mutex<Connection>,
    /// Branché au démarrage (lib.rs) ; absent dans les tests.
    vers_centrale: Mutex<Option<Box<dyn Fn(ActeATransmettre) + Send>>>,
}

impl JournalState {
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::preparer(crate::base::ouvrir(path).map_err(db_error)?)
    }

    #[cfg(test)]
    fn in_memory() -> Result<Self, String> {
        Self::preparer(Connection::open_in_memory().map_err(db_error)?)
    }

    fn preparer(connection: Connection) -> Result<Self, String> {
        connection.execute_batch(SCHEMA).map_err(db_error)?;
        // ALTER TABLE ADD COLUMN ne déclenche pas les triggers de mise à
        // jour : les lignes existantes ne sont pas modifiées, elles reçoivent
        // seulement les valeurs par défaut (format 1, rattachement vide).
        let existantes = crate::schema_version::colonnes(&connection, "journal_audit")?;
        for (colonne, definition) in COLONNES_FORMAT_2 {
            if !existantes.iter().any(|existante| existante == colonne) {
                connection
                    .execute_batch(&format!("ALTER TABLE journal_audit ADD COLUMN {colonne} {definition}"))
                    .map_err(db_error)?;
            }
        }
        connection.execute_batch(SCHEMA_ATTENTE).map_err(db_error)?;
        Ok(Self { connection: Mutex::new(connection), vers_centrale: Mutex::new(None) })
    }

    /// Acte qui n'a pas pu partir faute de réseau : il attend sur le poste
    /// et repart tout seul au retour du réseau (lib.rs, `suivre_centrale`).
    pub fn mettre_en_attente(&self, acte: &ActeATransmettre) -> Result<(), String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        connection
            .execute(
                "INSERT INTO actes_a_transmettre (identifiant, action, objet, details) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![acte.identifiant, acte.action, acte.objet, acte.details],
            )
            .map_err(db_error)?;
        Ok(())
    }

    /// Actes en attente d'un compte, du plus ancien au plus récent, avec leur
    /// numéro et leur date d'inscription sur le poste.
    pub fn actes_en_attente(&self, identifiant: &str) -> Result<Vec<(i64, String, ActeATransmettre)>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let mut requete = connection
            .prepare("SELECT id, cree_le, identifiant, action, objet, details FROM actes_a_transmettre WHERE identifiant = ?1 ORDER BY id LIMIT 200")
            .map_err(db_error)?;
        let lignes = requete
            .query_map([identifiant], |l| {
                Ok((
                    l.get(0)?,
                    l.get(1)?,
                    ActeATransmettre { identifiant: l.get(2)?, action: l.get(3)?, objet: l.get(4)?, details: l.get(5)? },
                ))
            })
            .map_err(db_error)?;
        lignes.collect::<Result<_, _>>().map_err(db_error)
    }

    pub fn retirer_de_lattente(&self, id: i64) -> Result<(), String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        connection.execute("DELETE FROM actes_a_transmettre WHERE id = ?1", [id]).map_err(db_error)?;
        Ok(())
    }

    pub fn nombre_en_attente(&self) -> Result<i64, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        connection.query_row("SELECT count(*) FROM actes_a_transmettre", [], |l| l.get(0)).map_err(db_error)
    }

    pub fn tracer(&self, acteur: &Acteur, action: &str, objet: &str, details: &str) -> Result<(), String> {
        self.inscrire(
            Auteur {
                identifiant: &acteur.identifiant,
                nom: &acteur.nom,
                role: acteur.role.code(),
                reseau: &acteur.reseau,
                coopec: &acteur.coopec,
                agence: &acteur.agence,
            },
            action,
            objet,
            details,
        )?;
        // Les fonctions « vigie_… » sont déjà inscrites par le serveur.
        if !action.starts_with("vigie_") {
            if let Some(transmettre) = self.vers_centrale.lock().map_err(lock_error)?.as_ref() {
                transmettre(ActeATransmettre {
                    identifiant: acteur.identifiant.clone(),
                    action: action.to_string(),
                    objet: objet.to_string(),
                    details: details.to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn brancher_centrale(&self, transmettre: impl Fn(ActeATransmettre) + Send + 'static) {
        if let Ok(mut garde) = self.vers_centrale.lock() {
            *garde = Some(Box::new(transmettre));
        }
    }

    /// Pour les événements sans session valide (connexion refusée) :
    /// l'auteur n'est pas authentifié, son rattachement est inconnu.
    /// Appel reçu par l'API du poste (api.rs) : l'auteur est le jeton
    /// utilisé (« api:appairage » pour le téléphone, « api:integration » pour
    /// le système d'information de la Coopec), pas une personne.
    pub fn tracer_api(&self, portee: &str, action: &str, objet: &str, details: &str) -> Result<(), String> {
        let identifiant = format!("api:{portee}");
        let auteur = Auteur { identifiant: &identifiant, nom: "API du poste", role: "api", reseau: "", coopec: "", agence: "" };
        self.inscrire(auteur, action, objet, details)
    }

    pub fn tracer_sans_session(&self, identifiant: &str, action: &str, details: &str) -> Result<(), String> {
        let auteur = Auteur { identifiant, nom: "", role: ROLE_NON_AUTHENTIFIE, reseau: "", coopec: "", agence: "" };
        self.inscrire(auteur, action, "session", details)
    }

    fn inscrire(&self, auteur: Auteur<'_>, action: &str, objet: &str, details: &str) -> Result<(), String> {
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
            uuid: Some(Uuid::new_v4().to_string()),
            format: FORMAT_COURANT,
            horodatage,
            identifiant: auteur.identifiant.to_string(),
            nom: auteur.nom.to_string(),
            role: auteur.role.to_string(),
            reseau: auteur.reseau.to_string(),
            coopec: auteur.coopec.to_string(),
            agence: auteur.agence.to_string(),
            action: action.to_string(),
            objet: objet.to_string(),
            details: details.to_string(),
        };
        let empreinte = calculer_empreinte(&precedente, &entree);
        transaction
            .execute(
                "INSERT INTO journal_audit (
                    seq, uuid, format, horodatage, identifiant, nom, role, reseau, coopec, agence,
                    action, objet, details, empreinte_precedente, empreinte
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    entree.seq, entree.uuid, entree.format, entree.horodatage, entree.identifiant,
                    entree.nom, entree.role, entree.reseau, entree.coopec, entree.agence,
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
                &format!("SELECT {COLONNES_ENTREE} FROM journal_audit WHERE ?1 IS NULL OR objet = ?1
                 ORDER BY seq DESC LIMIT ?2"),
            )
            .map_err(db_error)?;
        let lignes = requete
            .query_map(params![objet, limite.min(1000) as i64], lire_entree)
            .map_err(db_error)?;
        lignes.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    /// Recalcule toute la chaîne depuis la première ligne.
    pub fn verifier(&self) -> Result<VerificationJournal, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let mut requete = connection
            .prepare(
                &format!("SELECT {COLONNES_ENTREE}, empreinte_precedente, empreinte
                 FROM journal_audit ORDER BY seq ASC"),
            )
            .map_err(db_error)?;
        let mut lignes = requete.query([]).map_err(db_error)?;
        let mut attendue_precedente = ORIGINE.to_string();
        let mut seq_attendu = 1;
        let mut entrees = 0;
        while let Some(row) = lignes.next().map_err(db_error)? {
            entrees += 1;
            let entree = lire_entree(row).map_err(db_error)?;
            let precedente: String = row.get(NOMBRE_COLONNES_ENTREE).map_err(db_error)?;
            let empreinte: String = row.get(NOMBRE_COLONNES_ENTREE + 1).map_err(db_error)?;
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

struct Auteur<'a> {
    identifiant: &'a str,
    nom: &'a str,
    role: &'a str,
    reseau: &'a str,
    coopec: &'a str,
    agence: &'a str,
}

const COLONNES_ENTREE: &str =
    "seq, uuid, format, horodatage, identifiant, nom, role, reseau, coopec, agence, action, objet, details";
const NOMBRE_COLONNES_ENTREE: usize = 13;

fn lire_entree(row: &rusqlite::Row<'_>) -> rusqlite::Result<EntreeJournal> {
    Ok(EntreeJournal {
        seq: row.get(0)?,
        uuid: row.get(1)?,
        format: row.get(2)?,
        horodatage: row.get(3)?,
        identifiant: row.get(4)?,
        nom: row.get(5)?,
        role: row.get(6)?,
        reseau: row.get(7)?,
        coopec: row.get(8)?,
        agence: row.get(9)?,
        action: row.get(10)?,
        objet: row.get(11)?,
        details: row.get(12)?,
    })
}

/// Champs séparés par un octet nul, qui ne peut figurer dans aucun texte
/// saisi : deux contenus différents ne produisent pas la même suite d'octets.
/// Le contenu haché dépend du format de la ligne (voir [`FORMAT_COURANT`]).
fn calculer_empreinte(precedente: &str, entree: &EntreeJournal) -> String {
    let seq = entree.seq.to_string();
    let mut champs: Vec<&str> = vec![
        precedente,
        &seq,
        &entree.horodatage,
        &entree.identifiant,
        &entree.nom,
        &entree.role,
        &entree.action,
        &entree.objet,
        &entree.details,
    ];
    let format = entree.format.to_string();
    if entree.format >= 2 {
        champs.extend([
            format.as_str(),
            entree.uuid.as_deref().unwrap_or(""),
            &entree.reseau,
            &entree.coopec,
            &entree.agence,
        ]);
    }
    let contenu = champs.join("\0");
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
        Acteur {
            identifiant: "conformite.dantokpa".to_string(),
            nom: "KOSSOU A.".to_string(),
            role: Role::Conformite,
            reseau: "Réseau de démonstration".to_string(),
            coopec: "Coopec Cotonou-Dantokpa".to_string(),
            agence: "Cotonou-Dantokpa".to_string(),
        }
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
    fn chaque_ligne_porte_un_uuid_et_le_rattachement_de_son_auteur() {
        let journal = journal_avec_trois_lignes();
        let entrees = journal.lister(10, None).unwrap();
        assert!(entrees.iter().all(|e| e.format == FORMAT_COURANT));
        assert!(entrees.iter().all(|e| e.agence == "Cotonou-Dantokpa" && e.coopec == "Coopec Cotonou-Dantokpa"));
        let uuid = entrees[0].uuid.as_deref().expect("uuid");
        assert!(Uuid::parse_str(uuid).is_ok());
        assert_ne!(entrees[0].uuid, entrees[1].uuid);
    }

    #[test]
    fn modifier_le_rattachement_hors_application_casse_la_chaine() {
        let journal = journal_avec_trois_lignes();
        {
            let connection = journal.connection.lock().unwrap();
            connection.execute_batch("DROP TRIGGER journal_audit_sans_modification").unwrap();
            connection.execute("UPDATE journal_audit SET agence = 'Autre agence' WHERE seq = 2", []).unwrap();
        }
        assert_eq!(journal.verifier().unwrap().premiere_rupture, Some(2));
    }

    #[test]
    fn un_journal_au_format_1_reste_verifiable_apres_migration() {
        // Base créée par la seule migration 015, avec une ligne au format 1.
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(SCHEMA).unwrap();
        let ancienne = EntreeJournal {
            seq: 1,
            uuid: None,
            format: 1,
            horodatage: "2026-10-20T21:00:00.000Z".to_string(),
            identifiant: "conformite.dantokpa".to_string(),
            nom: "KOSSOU A.".to_string(),
            role: "conformite".to_string(),
            reseau: String::new(),
            coopec: String::new(),
            agence: String::new(),
            action: "connexion".to_string(),
            objet: "session".to_string(),
            details: String::new(),
        };
        connection
            .execute(
                "INSERT INTO journal_audit (seq, horodatage, identifiant, nom, role, action, objet, details,
                    empreinte_precedente, empreinte) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    ancienne.horodatage, ancienne.identifiant, ancienne.nom, ancienne.role, ancienne.action,
                    ancienne.objet, ancienne.details, ORIGINE, calculer_empreinte(ORIGINE, &ancienne)
                ],
            )
            .unwrap();
        let journal = JournalState::preparer(connection).unwrap();
        journal.tracer(&kossou(), "lecture_alerte", "alerte:al-011", "").unwrap();
        let verification = journal.verifier().unwrap();
        assert!(verification.intact, "{verification:?}");
        assert_eq!(verification.entrees, 2);
        let entrees = journal.lister(10, None).unwrap();
        assert_eq!((entrees[1].format, entrees[0].format), (1, 2));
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

    #[test]
    fn un_acte_sans_reseau_attend_puis_quitte_la_file() {
        let journal = JournalState::in_memory().unwrap();
        let acte = |identifiant: &str| ActeATransmettre {
            identifiant: identifiant.into(),
            action: "export_fiche_analyse".into(),
            objet: "alerte:AL-M007".into(),
            details: "".into(),
        };
        journal.mettre_en_attente(&acte("thibaut")).unwrap();
        journal.mettre_en_attente(&acte("ursus")).unwrap();
        assert_eq!(journal.nombre_en_attente().unwrap(), 2);
        let attente = journal.actes_en_attente("thibaut").unwrap();
        assert_eq!(attente.len(), 1, "chacun n'envoie que ses propres actes");
        assert_eq!(attente[0].2, acte("thibaut"));
        assert!(!attente[0].1.is_empty(), "la date de l'acte est gardée");
        journal.retirer_de_lattente(attente[0].0).unwrap();
        assert_eq!(journal.nombre_en_attente().unwrap(), 1);
    }
}
