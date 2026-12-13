// Connecteur direct vers la base d'un core banking.
//
// VIGIE-Coop lit lui-même les comptes et les opérations dans la base du
// logiciel de gestion de la caisse, à intervalle régulier, avec deux
// requêtes SQL écrites une fois pour ce logiciel (c'est tout le « connecteur
// par logiciel » : deux requêtes, pas de code). Les colonnes renvoyées
// portent les noms du format d'import de VIGIE-Coop (docs/IMPORT_CORE_BANKING.md)
// grâce à des alias SQL (`SELECT num_cpte AS account_number, …`) : le résultat
// suit ensuite exactement le chemin d'un import de fichier (contrôles ligne
// par ligne, base réseau, profilage, règles, pas de doublon).
//
// Fichier `connecteur.json` (répertoire de données du poste, à côté des
// bases) ; le poste l'exécute dans sa boucle de fond (lib.rs,
// surveiller_depot) :
// {
//   "pilote": "sqlite" | "odbc",
//   "connexion": "C:/cbs/base.db"   ou   "Driver={ODBC Driver 18 for SQL Server};Server=…;Database=…;UID=…;PWD=…",
//   "intervalleMinutes": 15,
//   "comptes": "SELECT … AS account_number, … FROM …",
//   "transactions": "SELECT … AS reference, … FROM … WHERE date_op >= ':depuis'"
// }
// `:depuis` est remplacé par l'heure de la dernière extraction réussie
// moins un jour (AAAA-MM-JJ HH:MM:SS), ou 1900-01-01 la première fois : les
// opérations déjà lues reviennent sans créer de doublon.
//
// Lecture seule : le connecteur n'écrit jamais dans la base du core banking.
// Pilotes : SQLite (intégré), ODBC (option de compilation `odbc` : SQL
// Server, Oracle, MySQL, PostgreSQL… via le pilote ODBC de l'éditeur).

use crate::depot::ResultatDepot;
use crate::network::{CoreImportKind, NetworkState};
use crate::profilage::ProfilageState;
use crate::regles::ReglesState;

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigConnecteur {
    pub pilote: String,
    pub connexion: String,
    #[serde(default = "quinze")]
    pub intervalle_minutes: u64,
    pub comptes: Option<String>,
    pub transactions: Option<String>,
}

fn quinze() -> u64 {
    15
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EtatConnecteur {
    derniere_reussite: Option<String>,
}

const FICHIER_CONFIG: &str = "connecteur.json";
const FICHIER_ETAT: &str = "connecteur-etat.json";

pub fn charger(repertoire: &Path) -> Result<Option<ConfigConnecteur>, String> {
    let chemin = repertoire.join(FICHIER_CONFIG);
    let Ok(texte) = std::fs::read_to_string(&chemin) else { return Ok(None) };
    let config: ConfigConnecteur =
        serde_json::from_str(&texte).map_err(|e| format!("{} illisible : {e}", chemin.display()))?;
    if !matches!(config.pilote.as_str(), "sqlite" | "odbc") {
        return Err(format!("Pilote inconnu : {} (sqlite ou odbc)", config.pilote));
    }
    Ok(Some(config))
}

/// Résultat d'une requête : en-têtes et lignes, en texte.
pub struct Tableau {
    pub entetes: Vec<String>,
    pub lignes: Vec<Vec<String>>,
}

impl Tableau {
    /// Même format qu'un export CSV du core banking (séparateur « ; »).
    pub fn en_csv(&self) -> Result<Vec<u8>, String> {
        let mut ecrivain = csv::WriterBuilder::new().delimiter(b';').from_writer(Vec::new());
        ecrivain.write_record(&self.entetes).map_err(|e| e.to_string())?;
        for ligne in &self.lignes {
            ecrivain.write_record(ligne).map_err(|e| e.to_string())?;
        }
        ecrivain.into_inner().map_err(|e| e.to_string())
    }
}

/// Exécute une requête en lecture seule sur la base du core banking.
pub fn interroger(config: &ConfigConnecteur, requete: &str) -> Result<Tableau, String> {
    match config.pilote.as_str() {
        "sqlite" => interroger_sqlite(&config.connexion, requete),
        "odbc" => interroger_odbc(&config.connexion, requete),
        autre => Err(format!("Pilote inconnu : {autre}")),
    }
}

fn interroger_sqlite(chemin: &str, requete: &str) -> Result<Tableau, String> {
    let connexion = rusqlite::Connection::open_with_flags(chemin, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Base du core banking inaccessible : {e}"))?;
    let mut instruction = connexion.prepare(requete).map_err(|e| format!("Requête refusée : {e}"))?;
    let entetes: Vec<String> = instruction.column_names().iter().map(|c| c.to_string()).collect();
    let n = entetes.len();
    let lignes = instruction
        .query_map([], |ligne| {
            (0..n)
                .map(|i| {
                    Ok(match ligne.get_ref(i)? {
                        rusqlite::types::ValueRef::Null => String::new(),
                        rusqlite::types::ValueRef::Integer(v) => v.to_string(),
                        rusqlite::types::ValueRef::Real(v) => v.to_string(),
                        rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                        rusqlite::types::ValueRef::Blob(_) => String::new(),
                    })
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(|e| format!("Requête refusée : {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Lecture impossible : {e}"))?;
    Ok(Tableau { entetes, lignes })
}

#[cfg(feature = "odbc")]
fn interroger_odbc(chaine: &str, requete: &str) -> Result<Tableau, String> {
    use odbc_api::{buffers::TextRowSet, ConnectionOptions, Cursor, Environment, ResultSetMetadata};
    let environnement = Environment::new().map_err(|e| format!("ODBC indisponible : {e}"))?;
    let connexion = environnement
        .connect_with_connection_string(chaine, ConnectionOptions::default())
        .map_err(|e| format!("Base du core banking inaccessible : {e}"))?;
    let Some(mut curseur) = connexion.execute(requete, (), Some(300)).map_err(|e| format!("Requête refusée : {e}"))? else {
        return Ok(Tableau { entetes: Vec::new(), lignes: Vec::new() });
    };
    let entetes: Vec<String> = curseur
        .column_names()
        .map_err(|e| e.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    let mut tampon = TextRowSet::for_cursor(2000, &mut curseur, Some(4096)).map_err(|e| e.to_string())?;
    let mut lot = curseur.bind_buffer(&mut tampon).map_err(|e| e.to_string())?;
    let mut lignes = Vec::new();
    while let Some(bloc) = lot.fetch().map_err(|e| e.to_string())? {
        for r in 0..bloc.num_rows() {
            lignes.push(
                (0..bloc.num_cols())
                    .map(|c| String::from_utf8_lossy(bloc.at(c, r).unwrap_or(&[])).into_owned())
                    .collect(),
            );
        }
    }
    Ok(Tableau { entetes, lignes })
}

#[cfg(not(feature = "odbc"))]
fn interroger_odbc(_chaine: &str, _requete: &str) -> Result<Tableau, String> {
    Err("Pilote ODBC absent de cette construction : construire avec l'option « odbc ».".to_string())
}

/// Requête avec `:depuis` remplacé, et heure à retenir si l'extraction réussit.
pub fn requete_incrementale(repertoire: &Path, requete: &str) -> (String, String) {
    let etat: EtatConnecteur = std::fs::read_to_string(repertoire.join(FICHIER_ETAT))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let depuis = etat
        .derniere_reussite
        .and_then(|d| chrono::NaiveDateTime::parse_from_str(&d, "%Y-%m-%d %H:%M:%S").ok())
        .map(|d| (d - chrono::Duration::days(1)).format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| "1900-01-01 00:00:00".to_string());
    let maintenant = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    (requete.replace(":depuis", &depuis), maintenant)
}

pub fn retenir_reussite(repertoire: &Path, le: &str) {
    let etat = EtatConnecteur { derniere_reussite: Some(le.to_string()) };
    if let Ok(texte) = serde_json::to_string_pretty(&etat) {
        let _ = std::fs::write(repertoire.join(FICHIER_ETAT), texte);
    }
}

/// Une extraction : comptes puis opérations, importés comme un fichier.
pub fn extraire(
    config: &ConfigConnecteur,
    repertoire: &Path,
    network: &NetworkState,
    profilage: &ProfilageState,
    regles: &ReglesState,
    tracer: &dyn Fn(&str, &str, &str),
) -> Vec<ResultatDepot> {
    let mut resultats = Vec::new();
    let mut reussi = true;
    let mut le_retenu = String::new();
    for (nature, code, requete) in [
        (CoreImportKind::Accounts, "comptes", config.comptes.as_deref()),
        (CoreImportKind::Transactions, "transactions", config.transactions.as_deref()),
    ] {
        let Some(requete) = requete else { continue };
        let (sql, le) = requete_incrementale(repertoire, requete);
        le_retenu = le;
        let issue = interroger(config, &sql).and_then(|t| {
            if t.lignes.is_empty() {
                return Ok(None);
            }
            let octets = t.en_csv()?;
            crate::depot::importer_lot(network, profilage, regles, nature, &format!("connecteur-{code}.csv"), &octets, None).map(Some)
        });
        let maintenant = chrono::Utc::now().to_rfc3339();
        match issue {
            Ok(None) => {}
            Ok(Some((r, alertes))) => {
                let detail = format!(
                    "{} lignes, {} insérées, {} mises à jour, {} rejetées, {} alerte(s) nouvelle(s)",
                    r.total_rows, r.inserted_rows, r.updated_rows, r.rejected_rows, alertes
                );
                tracer("extraction_core_banking", code, &detail);
                resultats.push(ResultatDepot {
                    fichier: format!("connecteur ({})", config.pilote),
                    nature: code.to_string(),
                    reussi: true,
                    message: detail,
                    lignes: r.total_rows,
                    rejetees: r.rejected_rows,
                    alertes,
                    le: maintenant,
                });
            }
            Err(erreur) => {
                reussi = false;
                tracer("extraction_core_banking_echec", code, &erreur);
                resultats.push(ResultatDepot {
                    fichier: format!("connecteur ({})", config.pilote),
                    nature: code.to_string(),
                    reussi: false,
                    message: erreur,
                    lignes: 0,
                    rejetees: 0,
                    alertes: 0,
                    le: maintenant,
                });
            }
        }
    }
    if reussi && !le_retenu.is_empty() {
        retenir_reussite(repertoire, &le_retenu);
    }
    resultats
}
