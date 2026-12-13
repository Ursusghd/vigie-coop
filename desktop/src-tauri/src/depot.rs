// Dossier de dépôt du core banking : le moyen d'intégration le plus simple
// pour une caisse. Le core banking (ou un script planifié de la caisse)
// dépose ses exports dans un dossier ; VIGIE-Coop les importe tout seul,
// exactement comme un import fait à l'écran, puis range chaque fichier.
//
//   <dossier>/comptes/         exports des comptes (CSV, XLSX) — traités d'abord
//   <dossier>/transactions/    exports des opérations
//   <dossier>/traites/         fichiers importés (préfixés par la date)
//   <dossier>/rejetes/         fichiers illisibles, avec un rapport .txt
//   <dossier>/correspondance-comptes.json        (facultatif) colonnes
//   <dossier>/correspondance-transactions.json   (facultatif) colonnes
//
// Correspondance facultative : `{ "account_number": 0, "owner_name": 2, … }`
// (code de l'information → numéro de colonne, à partir de 0), pour un
// export dont les en-têtes ne sont pas reconnus automatiquement.
//
// Un fichier modifié il y a moins de 10 secondes est laissé pour le passage
// suivant : le core banking est peut-être encore en train de l'écrire. Un
// fichier « .tmp » ou « .part » n'est jamais lu.
//
// Exécuté par le poste dans sa boucle de fond (lib.rs, surveiller_depot),
// avec le connecteur direct (connecteur.rs).

use crate::import_fichier::Correspondance;
use crate::network::{CoreImportActor, CoreImportKind, NetworkState};
use crate::profilage::ProfilageState;
use crate::regles::ReglesState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Variable d'environnement qui remplace le dossier par défaut.
pub const VARIABLE_DOSSIER: &str = "VIGIE_DOSSIER_DEPOT";
const ATTENTE_ECRITURE: Duration = Duration::from_secs(10);

/// Résultat du traitement d'un fichier déposé.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatDepot {
    pub fichier: String,
    pub nature: String,
    pub reussi: bool,
    pub message: String,
    pub lignes: usize,
    pub rejetees: usize,
    pub alertes: usize,
    pub le: String,
}

/// Dossier de dépôt : `VIGIE_DOSSIER_DEPOT`, sinon `<données>/Depot core banking`.
pub fn dossier(donnees: &Path) -> PathBuf {
    std::env::var(VARIABLE_DOSSIER)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| donnees.join("Depot core banking"))
}

/// Crée l'arborescence du dossier de dépôt si elle manque.
pub fn preparer(dossier: &Path) -> Result<(), String> {
    for sous in ["comptes", "transactions", "traites", "rejetes"] {
        std::fs::create_dir_all(dossier.join(sous)).map_err(|e| format!("Dossier de dépôt {} : {e}", dossier.display()))?;
    }
    Ok(())
}

fn fichiers_prets(dossier: &Path) -> Vec<PathBuf> {
    let Ok(lecture) = std::fs::read_dir(dossier) else { return Vec::new() };
    let mut fichiers: Vec<PathBuf> = lecture
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            let nom = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_lowercase();
            (nom.ends_with(".csv") || nom.ends_with(".xlsx") || nom.ends_with(".xls")) && !nom.starts_with('~')
        })
        .filter(|p| {
            std::fs::metadata(p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| SystemTime::now().duration_since(m).ok())
                .is_some_and(|age| age >= ATTENTE_ECRITURE)
        })
        .collect();
    fichiers.sort();
    fichiers
}

fn correspondance(dossier: &Path, nature: &str) -> Option<Correspondance> {
    let texte = std::fs::read_to_string(dossier.join(format!("correspondance-{nature}.json"))).ok()?;
    serde_json::from_str(&texte).ok()
}

fn ranger(fichier: &Path, vers: &Path, rapport: Option<&str>) {
    let horodatage = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let nom = fichier.file_name().and_then(|n| n.to_str()).unwrap_or("fichier");
    let cible = vers.join(format!("{horodatage}-{nom}"));
    if std::fs::rename(fichier, &cible).is_err() {
        // Autre disque : copie puis suppression.
        if std::fs::copy(fichier, &cible).is_ok() {
            let _ = std::fs::remove_file(fichier);
        }
    }
    if let Some(texte) = rapport {
        let _ = std::fs::write(cible.with_extension("rapport.txt"), texte);
    }
}

/// Importe un lot déjà lu (fichier déposé ou extraction du connecteur) :
/// base réseau, puis profilage et règles locales. Renvoie le résultat
/// d'import et le nombre d'alertes nouvelles.
pub fn importer_lot(
    network: &NetworkState,
    profilage: &ProfilageState,
    regles: &ReglesState,
    nature: CoreImportKind,
    nom: &str,
    octets: &[u8],
    correspondance: Option<&Correspondance>,
) -> Result<(crate::network::CoreImportResult, usize), String> {
    let acteur = CoreImportActor { nom: "Import automatique".to_string(), role: "conformite".to_string() };
    let resultat = network.import_core_file(&acteur, nature, nom, octets, correspondance)?;
    let bilan = crate::passerelle_profilage::alimenter_profilage(&resultat.lot, profilage, regles)?;
    Ok((resultat, bilan.alertes_profilage + bilan.alertes_regles_locales))
}

/// Un passage sur le dossier : comptes d'abord, puis opérations. `tracer`
/// reçoit (action, objet, détail) pour le journal d'audit.
pub fn traiter(
    dossier: &Path,
    network: &NetworkState,
    profilage: &ProfilageState,
    regles: &ReglesState,
    tracer: &dyn Fn(&str, &str, &str),
) -> Vec<ResultatDepot> {
    let mut resultats = Vec::new();
    for (sous, nature, code) in [
        ("comptes", CoreImportKind::Accounts, "comptes"),
        ("transactions", CoreImportKind::Transactions, "transactions"),
    ] {
        let choix = correspondance(dossier, code);
        for fichier in fichiers_prets(&dossier.join(sous)) {
            let nom = fichier.file_name().and_then(|n| n.to_str()).unwrap_or("fichier").to_string();
            let le = chrono::Utc::now().to_rfc3339();
            let issue = std::fs::read(&fichier)
                .map_err(|e| format!("lecture impossible : {e}"))
                .and_then(|octets| importer_lot(network, profilage, regles, nature, &nom, &octets, choix.as_ref()));
            match issue {
                Ok((r, alertes)) => {
                    let detail = format!(
                        "{} lignes, {} insérées, {} mises à jour, {} rejetées, {} alerte(s) nouvelle(s)",
                        r.total_rows, r.inserted_rows, r.updated_rows, r.rejected_rows, alertes
                    );
                    let rapport = (!r.errors.is_empty()).then(|| {
                        r.errors
                            .iter()
                            .map(|e| format!("ligne {} : {} | {}", e.row_number, e.message, e.raw_row))
                            .collect::<Vec<_>>()
                            .join("\n")
                    });
                    ranger(&fichier, &dossier.join("traites"), rapport.as_deref());
                    tracer("import_depot_automatique", &format!("lot:{}", r.batch_id), &format!("{nom} ({code}) : {detail}"));
                    resultats.push(ResultatDepot {
                        fichier: nom,
                        nature: code.to_string(),
                        reussi: true,
                        message: detail,
                        lignes: r.total_rows,
                        rejetees: r.rejected_rows,
                        alertes,
                        le,
                    });
                }
                Err(erreur) => {
                    ranger(&fichier, &dossier.join("rejetes"), Some(&erreur));
                    tracer("import_depot_refuse", &nom, &erreur);
                    resultats.push(ResultatDepot {
                        fichier: nom,
                        nature: code.to_string(),
                        reussi: false,
                        message: erreur,
                        lignes: 0,
                        rejetees: 0,
                        alertes: 0,
                        le,
                    });
                }
            }
        }
    }
    resultats
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connecteur::{self, ConfigConnecteur};

    fn temporaire(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vigie-depot-{nom}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn moteurs() -> (NetworkState, ProfilageState, ReglesState) {
        (
            NetworkState::open(Path::new(":memory:"), false).unwrap(),
            ProfilageState::open(Path::new(":memory:"), false).unwrap(),
            ReglesState::open(Path::new(":memory:")).unwrap(),
        )
    }

    fn recette(nom: &str) -> Vec<u8> {
        std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/recette/donnees").join(nom)).unwrap()
    }

    /// Dépose un fichier « ancien » (écriture terminée depuis plus de 10 s).
    fn deposer(chemin: &Path, octets: &[u8]) {
        std::fs::write(chemin, octets).unwrap();
        let fichier = std::fs::File::options().write(true).open(chemin).unwrap();
        fichier.set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
    }

    #[test]
    fn le_dossier_de_depot_importe_puis_range_les_fichiers() {
        let dossier = temporaire("dossier");
        preparer(&dossier).unwrap();
        let (n, p, r) = moteurs();
        deposer(&dossier.join("comptes/comptes_recette.csv"), &recette("comptes_recette.csv"));
        deposer(&dossier.join("transactions/transactions_recette.csv"), &recette("transactions_recette.csv"));
        // En cours d'écriture : laissé pour le passage suivant.
        std::fs::write(dossier.join("transactions/en_cours.csv"), b"reference;").unwrap();
        deposer(&dossier.join("transactions/illisible.csv"), b"\xff\xfe pas un export");

        let traces = std::cell::RefCell::new(Vec::new());
        let resultats = traiter(&dossier, &n, &p, &r, &|a, _, _| traces.borrow_mut().push(a.to_string()));

        let comptes = resultats.iter().find(|x| x.fichier == "comptes_recette.csv").unwrap();
        assert!(comptes.reussi && comptes.lignes == 15, "{comptes:?}");
        let ops = resultats.iter().find(|x| x.fichier == "transactions_recette.csv").unwrap();
        assert!(ops.reussi && ops.lignes == 436 && ops.rejetees == 0, "{ops:?}");
        assert!(ops.alertes >= 15, "scénarios de recette : {ops:?}");
        assert!(!resultats.iter().find(|x| x.fichier == "illisible.csv").unwrap().reussi);
        assert!(resultats.iter().all(|x| x.fichier != "en_cours.csv"), "fichier récent laissé en place");
        assert!(dossier.join("transactions/en_cours.csv").exists());

        let ranges = |sous: &str| std::fs::read_dir(dossier.join(sous)).unwrap().count();
        assert_eq!(ranges("traites"), 2);
        assert!(ranges("rejetes") >= 2, "fichier illisible et son rapport");
        assert!(traces.borrow().iter().any(|a| a == "import_depot_automatique"));
        assert!(traces.borrow().iter().any(|a| a == "import_depot_refuse"));
        std::fs::remove_dir_all(dossier).ok();
    }

    /// Une base qui imite un core banking, avec ses propres noms : les deux
    /// requêtes du connecteur la traduisent dans le format d'import.
    #[test]
    fn le_connecteur_lit_la_base_du_core_banking_sans_doublon() {
        let repertoire = temporaire("connecteur");
        let base = repertoire.join("cbs.db");
        let cbs = rusqlite::Connection::open(&base).unwrap();
        cbs.execute_batch(
            "CREATE TABLE CLIENT (NUM_CPTE TEXT, NPI TEXT, NOM_COMPLET TEXT, DATE_OUV TEXT, VILLE TEXT);
             CREATE TABLE MOUVEMENT (NUM_PIECE TEXT, CPTE TEXT, MONTANT INTEGER, DATE_OP TEXT, NATURE TEXT);
             INSERT INTO CLIENT VALUES ('CB-01', '1980020201001', 'AKPAKI Joël', '2025-01-10', 'Parakou');",
        )
        .unwrap();
        for i in 0..20 {
            cbs.execute(
                "INSERT INTO MOUVEMENT VALUES (?1, 'CB-01', ?2, ?3, 'DEPOT')",
                rusqlite::params![format!("P-{i:03}"), 50_000 + 1_000 * (i % 5), format!("2025-{:02}-{:02} 10:00:00", 5 + i % 8, 3 + i)],
            )
            .unwrap();
        }
        cbs.execute("INSERT INTO MOUVEMENT VALUES ('P-900', 'CB-01', 2500000, '2026-12-02 10:00:00', 'DEPOT')", []).unwrap();
        drop(cbs);

        let config = ConfigConnecteur {
            pilote: "sqlite".into(),
            connexion: base.display().to_string(),
            intervalle_minutes: 15,
            comptes: Some(
                "SELECT NUM_CPTE AS account_number, NPI AS owner_identifier, NOM_COMPLET AS owner_name,
                        'personne physique' AS party_type, DATE_OUV AS opened_at, 'actif' AS status, VILLE AS city
                   FROM CLIENT".into(),
            ),
            transactions: Some(
                "SELECT NUM_PIECE AS reference, CPTE AS source_account_number, CPTE AS destination_account_number,
                        MONTANT AS amount, 'XOF' AS currency, DATE_OP AS occurred_at, 'posted' AS status,
                        lower(NATURE) AS operation_type
                   FROM MOUVEMENT WHERE DATE_OP >= ':depuis'".into(),
            ),
        };
        let (n, p, r) = moteurs();
        let premiers = connecteur::extraire(&config, &repertoire, &n, &p, &r, &|_, _, _| {});
        assert_eq!(premiers.len(), 2, "{premiers:?}");
        assert!(premiers.iter().all(|x| x.reussi), "{premiers:?}");
        let ops = premiers.iter().find(|x| x.nature == "transactions").unwrap();
        assert_eq!((ops.lignes, ops.rejetees), (21, 0), "{ops:?}");
        assert!(ops.alertes >= 1, "dépôt de 2,5 M très au-dessus du profil : {ops:?}");
        assert!(repertoire.join("connecteur-etat.json").exists(), "heure de la dernière extraction retenue");

        // Seconde extraction : lecture incrémentale, aucun doublon.
        let alertes_avant = p.alertes().unwrap().len();
        let seconds = connecteur::extraire(&config, &repertoire, &n, &p, &r, &|_, _, _| {});
        assert!(seconds.iter().all(|x| x.reussi), "{seconds:?}");
        assert_eq!(p.alertes().unwrap().len(), alertes_avant, "pas d'alerte en double");
        std::fs::remove_dir_all(repertoire).ok();
    }
}
