use crate::import_fichier::{convertir, Correspondance, LotConverti};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use uuid::Uuid;

const SCHEMA: &str = include_str!("../migrations/001_network_schema.sql");
const DEMO_SEED: &str = include_str!("../migrations/002_demo_seed.sql");
const REFRESH_PROJECTION: &str = include_str!("../migrations/003_refresh_network_edges.sql");

const REACHABLE_CTE: &str = r#"
WITH RECURSIVE
adjacency(a, b) AS (
    SELECT source_party_id, target_party_id
    FROM network_edges
    GROUP BY source_party_id, target_party_id
),
reachable(party_id, depth, path) AS (
    SELECT ?1, 0, '|' || ?1 || '|'
    UNION ALL
    SELECT
        CASE WHEN r.party_id = adjacency.a THEN adjacency.b ELSE adjacency.a END,
        r.depth + 1,
        r.path || CASE WHEN r.party_id = adjacency.a THEN adjacency.b ELSE adjacency.a END || '|'
    FROM reachable r
    JOIN adjacency ON r.party_id = adjacency.a OR r.party_id = adjacency.b
    WHERE r.depth < ?2
      AND instr(
          r.path,
          '|' || CASE WHEN r.party_id = adjacency.a THEN adjacency.b ELSE adjacency.a END || '|'
      ) = 0
),
min_depth AS (
    SELECT party_id, MIN(depth) AS depth
    FROM reachable
    GROUP BY party_id
)
"#;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkPartySummary {
    pub id: String,
    pub party_type: String,
    pub display_name: String,
    pub national_identifier: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkNode {
    pub id: String,
    pub party_type: String,
    pub display_name: String,
    pub national_identifier: String,
    pub depth: u8,
    pub is_root: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkEdge {
    pub source_party_id: String,
    pub target_party_id: String,
    pub family: String,
    pub relation_code: String,
    pub label: String,
    pub directed: bool,
    pub evidence_count: u32,
    pub evidence_refs: Vec<String>,
    pub context_party_id: Option<String>,
    pub total_amount: i64,
    pub first_seen_at: Option<String>,
    pub last_seen_at: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkStats {
    pub node_count: usize,
    pub edge_count: usize,
    pub mandate_edge_count: usize,
    pub corporate_edge_count: usize,
    pub transactional_edge_count: usize,
    pub projection_rebuilt_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkGraph {
    pub root_party_id: String,
    pub max_depth: u8,
    pub nodes: Vec<NetworkNode>,
    pub edges: Vec<NetworkEdge>,
    pub stats: NetworkStats,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreImportActor {
    pub nom: String,
    pub role: String,
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreImportKind {
    Accounts,
    Transactions,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreImportErrorView {
    pub row_number: usize,
    pub message: String,
    pub raw_row: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreImportResult {
    pub batch_id: String,
    pub file_name: String,
    pub file_type: String,
    pub total_rows: usize,
    pub inserted_rows: usize,
    pub updated_rows: usize,
    pub rejected_rows: usize,
    pub projection_edge_count: usize,
    pub errors: Vec<CoreImportErrorView>,
    /// Colonnes du fichier retenues pour chaque information (journal d'audit).
    pub correspondance: String,
    /// Opérations versées au profilage comportemental par la passerelle
    /// (passerelle_profilage.rs). Renseigné par la commande Tauri, 0 ici :
    /// ce module ne connaît pas le profilage.
    pub profilage_transactions_transmises: usize,
    /// Opérations du lot non versées au profilage (annulées, date ou type
    /// illisibles).
    pub profilage_transactions_ecartees: usize,
    pub profilage_transactions_retirees: usize,
    /// Alertes de profil apparues après la détection relancée sur le lot.
    pub alertes_profilage: usize,
    /// Alertes de règles locales apparues après l'évaluation relancée.
    pub alertes_regles_locales: usize,
    /// Lignes acceptées du lot, relues pour la passerelle vers le profilage.
    /// Jamais sérialisé vers l'écran.
    #[serde(skip)]
    pub lot: LotImporte,
}

/// Compte et titulaire tels qu'enregistrés par un import, avec les champs
/// facultatifs du canevas que la base réseau ne conserve pas (ville,
/// profession, activité, revenu) : ils ne servent qu'au profilage.
#[derive(Debug, Clone, Default)]
pub struct CompteImporte {
    pub numero: String,
    pub identifiant_titulaire: String,
    pub nom_titulaire: String,
    /// 'natural_person' | 'legal_entity'
    pub type_personne: String,
    pub date_ouverture: String,
    /// Vrai pour un compte créé d'office par `ensure_account` (titulaire
    /// « Titulaire inconnu ») : aucun fichier de comptes ne l'a décrit.
    pub titulaire_inconnu: bool,
    pub ville: Option<String>,
    pub profession: Option<String>,
    pub activite: Option<String>,
    pub revenu_mensuel: Option<i64>,
}

/// Opération acceptée par un import de transactions.
#[derive(Debug, Clone, Default)]
pub struct OperationImportee {
    pub reference: String,
    pub compte_source: String,
    pub compte_destination: String,
    /// Entier en unités de la devise (FCFA), voir `parse_amount`.
    pub montant: i64,
    pub devise: String,
    /// Tel que lu dans le fichier : non validé par ce module (§ 4.4 du canevas).
    pub date_operation: String,
    /// 'posted' | 'reversed'
    pub statut: String,
    /// 'depot' | 'retrait' | 'virement', `None` si la colonne est absente.
    pub type_operation: Option<String>,
    /// 'guichet' | 'mobile' | 'agent', `None` si la colonne est absente.
    pub canal: Option<String>,
    pub ville: Option<String>,
    pub pays_contrepartie: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LotImporte {
    /// Import de comptes : les comptes du fichier. Import de transactions :
    /// les comptes cités par les opérations acceptées, relus en base.
    pub comptes: Vec<CompteImporte>,
    pub operations: Vec<OperationImportee>,
}

pub struct NetworkState {
    connection: Mutex<Connection>,
    comptes_centraux: Mutex<ComptesCentraux>,
}

/// Comptes connus de la base centrale. Une opération importée sur un compte
/// qu'elle ignore est rejetée : son alerte ne pourrait pas y être déposée et
/// resterait invisible des autres postes et des téléphones.
#[derive(Debug, Clone, Default)]
pub enum ComptesCentraux {
    /// Pas de base centrale configurée (tests, poste autonome) : aucun contrôle.
    #[default]
    SansControle,
    /// Base centrale configurée, liste jamais reçue sur ce poste.
    Inconnus,
    Connus(std::collections::HashSet<String>),
}

pub const LISTE_COMPTES_ABSENTE: &str =
    "Liste des comptes de la base centrale pas encore reçue sur ce poste : l'import d'opérations nécessite Internet une première fois.";

impl NetworkState {
    /// `donnees_demo` : amorce le jeu fictif (002_demo_seed.sql) dans une
    /// base vide. L'application passe toujours `false` pour les jeux fictifs.
    pub fn open(path: &Path, donnees_demo: bool) -> Result<Self, String> {
        let mut connection = crate::base::ouvrir(path).map_err(db_error)?;
        initialize(&mut connection, donnees_demo)?;
        Ok(Self {
            connection: Mutex::new(connection),
            comptes_centraux: Mutex::new(ComptesCentraux::SansControle),
        })
    }

    #[cfg(test)]
    fn in_memory() -> Result<Self, String> {
        let mut connection = Connection::open_in_memory().map_err(db_error)?;
        initialize(&mut connection, true)?;
        // Les opérations de démonstration ont des dates fixes, alors que la
        // projection ne garde que les 90 derniers jours : elles sont
        // ramenées à hier pour que les tests ne dépendent pas de la date.
        connection
            .execute_batch(
                "UPDATE transactions SET occurred_at = datetime(occurred_at,
                    printf('%+d days', CAST(julianday('now', '-1 day') - (SELECT julianday(MAX(occurred_at)) FROM transactions) AS INTEGER)));",
            )
            .map_err(db_error)?;
        rebuild_projection(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
            comptes_centraux: Mutex::new(ComptesCentraux::SansControle),
        })
    }

    pub fn graph(&self, party_id: &str, max_depth: u8) -> Result<NetworkGraph, String> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| "La base réseau est indisponible".to_string())?;
        graph_for_party(&connection, party_id, max_depth.clamp(1, 3))
    }

    pub fn parties(&self) -> Result<Vec<NetworkPartySummary>, String> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| "La base réseau est indisponible".to_string())?;
        list_parties(&connection)
    }

    pub fn refresh(&self) -> Result<usize, String> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| "La base réseau est indisponible".to_string())?;
        rebuild_projection(&mut connection)
    }

    pub fn import_core_file(
        &self,
        actor: &CoreImportActor,
        kind: CoreImportKind,
        file_name: &str,
        bytes: &[u8],
        correspondance: Option<&Correspondance>,
    ) -> Result<CoreImportResult, String> {
        if actor.role != "conformite" {
            return Err("Import réservé aux agents de conformité".to_string());
        }
        let comptes = self.comptes_centraux.lock().map(|c| c.clone()).unwrap_or_default();
        if matches!(kind, CoreImportKind::Transactions) && matches!(comptes, ComptesCentraux::Inconnus) {
            return Err(LISTE_COMPTES_ABSENTE.to_string());
        }
        let connus = match &comptes {
            ComptesCentraux::Connus(liste) => Some(liste),
            _ => None,
        };
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| "La base réseau est indisponible".to_string())?;
        import_core_file(&mut connection, actor, kind, file_name, bytes, correspondance, connus)
    }

    /// Fixe le référentiel des comptes de la base centrale (au démarrage,
    /// depuis la copie du poste, puis à chaque liste reçue du serveur).
    pub fn definir_comptes_centraux(&self, comptes: ComptesCentraux) {
        if let Ok(mut garde) = self.comptes_centraux.lock() {
            *garde = comptes;
        }
    }
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Erreur SQLite réseau : {error}")
}

fn initialize(connection: &mut Connection, seed_demo: bool) -> Result<(), String> {
    connection.execute_batch(SCHEMA).map_err(db_error)?;
    let party_count: i64 = connection
        .query_row("SELECT COUNT(*) FROM parties", [], |row| row.get(0))
        .map_err(db_error)?;

    if seed_demo && party_count == 0 {
        connection.execute_batch(DEMO_SEED).map_err(db_error)?;
    }

    rebuild_projection(connection)?;
    Ok(())
}

fn rebuild_projection(connection: &mut Connection) -> Result<usize, String> {
    let transaction = connection.transaction().map_err(db_error)?;
    transaction
        .execute_batch(REFRESH_PROJECTION)
        .map_err(db_error)?;
    let edge_count: usize = transaction
        .query_row("SELECT COUNT(*) FROM network_edges", [], |row| row.get(0))
        .map_err(db_error)?;
    transaction.commit().map_err(db_error)?;
    Ok(edge_count)
}

fn list_parties(connection: &Connection) -> Result<Vec<NetworkPartySummary>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, party_type, display_name, national_identifier
             FROM parties
             WHERE status = 'active'
             ORDER BY party_type, display_name",
        )
        .map_err(db_error)?;

    let parties = statement
        .query_map([], |row| {
            Ok(NetworkPartySummary {
                id: row.get(0)?,
                party_type: row.get(1)?,
                display_name: row.get(2)?,
                national_identifier: row.get(3)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    Ok(parties)
}

fn graph_for_party(
    connection: &Connection,
    party_id: &str,
    max_depth: u8,
) -> Result<NetworkGraph, String> {
    let exists = connection
        .query_row(
            "SELECT 1 FROM parties WHERE id = ?1 AND status = 'active'",
            [party_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(db_error)?
        .is_some();

    if !exists {
        return Err(format!("Partie réseau inconnue : {party_id}"));
    }

    let node_sql = format!(
        "{REACHABLE_CTE}
         SELECT p.id, p.party_type, p.display_name, p.national_identifier, d.depth
         FROM min_depth d
         JOIN parties p ON p.id = d.party_id
         WHERE p.status = 'active'
         ORDER BY d.depth, p.party_type, p.display_name"
    );
    let mut node_statement = connection.prepare(&node_sql).map_err(db_error)?;
    let nodes = node_statement
        .query_map(params![party_id, max_depth], |row| {
            let id: String = row.get(0)?;
            Ok(NetworkNode {
                is_root: id == party_id,
                id,
                party_type: row.get(1)?,
                display_name: row.get(2)?,
                national_identifier: row.get(3)?,
                depth: row.get(4)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let edge_sql = format!(
        "{REACHABLE_CTE}
         SELECT
            e.source_party_id,
            e.target_party_id,
            e.family,
            e.relation_code,
            MAX(e.directed),
            COUNT(*),
            GROUP_CONCAT(DISTINCT e.evidence_type || ':' || e.evidence_id),
            e.context_party_id,
            COALESCE(SUM(e.amount), 0),
            MIN(e.occurred_at),
            MAX(e.occurred_at)
         FROM network_edges e
         JOIN min_depth source_depth ON source_depth.party_id = e.source_party_id
         JOIN min_depth target_depth ON target_depth.party_id = e.target_party_id
         GROUP BY
            e.source_party_id,
            e.target_party_id,
            e.family,
            e.relation_code,
            e.context_party_id
         ORDER BY e.family, e.relation_code, e.source_party_id, e.target_party_id"
    );
    let mut edge_statement = connection.prepare(&edge_sql).map_err(db_error)?;
    let edges = edge_statement
        .query_map(params![party_id, max_depth], |row| {
            let relation_code: String = row.get(3)?;
            let evidence: String = row.get(6)?;
            Ok(NetworkEdge {
                source_party_id: row.get(0)?,
                target_party_id: row.get(1)?,
                family: row.get(2)?,
                label: relation_label(&relation_code).to_string(),
                relation_code,
                directed: row.get::<_, i64>(4)? == 1,
                evidence_count: row.get(5)?,
                evidence_refs: evidence.split(',').map(str::to_string).collect(),
                context_party_id: row.get(7)?,
                total_amount: row.get(8)?,
                first_seen_at: row.get(9)?,
                last_seen_at: row.get(10)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let projection_rebuilt_at = connection
        .query_row(
            "SELECT rebuilt_at FROM network_projection_meta WHERE singleton_id = 1",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)?;

    let stats = NetworkStats {
        node_count: nodes.len(),
        edge_count: edges.len(),
        mandate_edge_count: edges.iter().filter(|edge| edge.family == "A").count(),
        corporate_edge_count: edges.iter().filter(|edge| edge.family == "B").count(),
        transactional_edge_count: edges.iter().filter(|edge| edge.family == "E").count(),
        projection_rebuilt_at,
    };

    Ok(NetworkGraph {
        root_party_id: party_id.to_string(),
        max_depth,
        nodes,
        edges,
        stats,
    })
}

fn relation_label(code: &str) -> &'static str {
    match code {
        "A1" => "Mandataire du compte",
        "A2" => "Mandataire commun",
        "A3" => "Mandataires du même compte",
        "A4" => "Mandats réciproques",
        "A5" => "Chaîne de mandats",
        "B1" => "Bénéficiaire effectif",
        "B2" => "Bénéficiaires effectifs communs",
        "B3" => "Dirigeant ou représentant légal",
        "B4" => "Signataire autorisé",
        "E1" => "Transfert de fonds",
        "E2" => "Bénéficiaire commun",
        "E3" => "Source commune",
        _ => "Relation réseau",
    }
}

#[derive(Debug)]
struct ImportCounters {
    total_rows: usize,
    inserted_rows: usize,
    updated_rows: usize,
    errors: Vec<CoreImportErrorView>,
    lot: LotImporte,
}

fn import_core_file(
    connection: &mut Connection,
    actor: &CoreImportActor,
    kind: CoreImportKind,
    file_name: &str,
    bytes: &[u8],
    correspondance: Option<&Correspondance>,
    comptes_centraux: Option<&std::collections::HashSet<String>>,
) -> Result<CoreImportResult, String> {
    let sheet = convertir(kind, file_name, bytes, correspondance)?;
    let batch_id = format!("batch_{}", Uuid::new_v4().simple());
    let file_type = match kind {
        CoreImportKind::Accounts => "accounts",
        CoreImportKind::Transactions => "transactions",
    };

    let transaction = connection.transaction().map_err(db_error)?;
    let mut counters = match kind {
        CoreImportKind::Accounts => import_accounts(&transaction, &sheet)?,
        CoreImportKind::Transactions => import_transactions(&transaction, &sheet, comptes_centraux)?,
    };
    let status = if counters.errors.is_empty() {
        "completed"
    } else if counters.inserted_rows + counters.updated_rows > 0 {
        "completed_with_errors"
    } else {
        "failed"
    };

    transaction
        .execute(
            "INSERT INTO core_import_batches (
                id, file_name, file_type, imported_by, imported_at,
                total_rows, inserted_rows, updated_rows, rejected_rows, status
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                &batch_id,
                file_name,
                file_type,
                &actor.nom,
                Utc::now().to_rfc3339(),
                counters.total_rows as i64,
                counters.inserted_rows as i64,
                counters.updated_rows as i64,
                counters.errors.len() as i64,
                status
            ],
        )
        .map_err(db_error)?;

    for error in &counters.errors {
        transaction
            .execute(
                "INSERT INTO core_import_errors (batch_id, row_number, message, raw_row)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    &batch_id,
                    error.row_number as i64,
                    error.message,
                    error.raw_row
                ],
            )
            .map_err(db_error)?;
    }
    transaction.commit().map_err(db_error)?;

    let mut lot = std::mem::take(&mut counters.lot);
    if matches!(kind, CoreImportKind::Transactions) {
        lot.comptes = comptes_des_operations(connection, &lot.operations)?;
    }

    let projection_edge_count = rebuild_projection(connection)?;
    let rejected_rows = counters.errors.len();
    let errors = if counters.errors.len() > 30 {
        counters.errors.truncate(30);
        counters.errors
    } else {
        counters.errors
    };

    Ok(CoreImportResult {
        batch_id,
        file_name: file_name.to_string(),
        file_type: file_type.to_string(),
        total_rows: sheet.lignes.len(),
        inserted_rows: counters.inserted_rows,
        updated_rows: counters.updated_rows,
        rejected_rows,
        projection_edge_count,
        errors,
        correspondance: sheet.description,
        profilage_transactions_transmises: 0,
        profilage_transactions_ecartees: 0,
        profilage_transactions_retirees: 0,
        alertes_profilage: 0,
        alertes_regles_locales: 0,
        lot,
    })
}

/// Comptes cités par les opérations d'un lot, avec leur titulaire, relus en
/// base après validation de l'import.
fn comptes_des_operations(
    connection: &Connection,
    operations: &[OperationImportee],
) -> Result<Vec<CompteImporte>, String> {
    let mut numeros: Vec<&str> = operations
        .iter()
        .flat_map(|o| [o.compte_source.as_str(), o.compte_destination.as_str()])
        .collect();
    numeros.sort_unstable();
    numeros.dedup();

    let mut statement = connection
        .prepare(
            "SELECT a.account_number, p.national_identifier, p.display_name, p.party_type, a.opened_at
               FROM accounts a
               JOIN parties p ON p.id = a.owner_party_id
              WHERE a.account_number = ?1",
        )
        .map_err(db_error)?;
    let mut comptes = Vec::with_capacity(numeros.len());
    for numero in numeros {
        let compte = statement
            .query_row([numero], |row| {
                let identifiant: String = row.get(1)?;
                Ok(CompteImporte {
                    numero: row.get(0)?,
                    titulaire_inconnu: identifiant.starts_with("UNKNOWN-"),
                    identifiant_titulaire: identifiant,
                    nom_titulaire: row.get(2)?,
                    type_personne: row.get(3)?,
                    date_ouverture: row.get(4)?,
                    ..CompteImporte::default()
                })
            })
            .optional()
            .map_err(db_error)?;
        comptes.extend(compte);
    }
    Ok(comptes)
}

pub(crate) fn normalize_header(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .replace([' ', '-', '.', '/', '\\'], "_")
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

fn header_index(headers: &[String], aliases: &[&str]) -> Option<usize> {
    aliases
        .iter()
        .map(|alias| normalize_header(alias))
        .find_map(|alias| headers.iter().position(|header| header == &alias))
}

fn row_value(row: &[String], index: Option<usize>) -> &str {
    index
        .and_then(|i| row.get(i))
        .map(|value| value.trim())
        .unwrap_or_default()
}

fn required_value(row: &[String], index: Option<usize>, label: &str) -> Result<String, String> {
    let value = row_value(row, index);
    if value.is_empty() {
        Err(format!("Champ obligatoire absent : {label}"))
    } else {
        Ok(value.to_string())
    }
}

fn import_accounts(connection: &Connection, sheet: &LotConverti) -> Result<ImportCounters, String> {
    let account_idx = header_index(
        &sheet.en_tetes,
        &[
            "account_number",
            "numero_compte",
            "num_compte",
            "compte",
            "n_compte",
        ],
    );
    let owner_id_idx = header_index(
        &sheet.en_tetes,
        &[
            "owner_identifier",
            "identifiant_client",
            "numero_client",
            "npi",
            "piece",
            "rccm",
        ],
    );
    let owner_name_idx = header_index(
        &sheet.en_tetes,
        &[
            "owner_name",
            "nom_client",
            "client",
            "titulaire",
            "raison_sociale",
        ],
    );
    let party_type_idx = header_index(
        &sheet.en_tetes,
        &[
            "party_type",
            "type_client",
            "type_personne",
            "personne_type",
        ],
    );
    let opened_at_idx = header_index(
        &sheet.en_tetes,
        &["opened_at", "date_ouverture", "ouverture"],
    );
    let status_idx = header_index(&sheet.en_tetes, &["status", "statut"]);
    // Colonnes facultatives, lues pour le seul profilage comportemental (la
    // base réseau ne les conserve pas) : voir docs/IMPORT_CORE_BANKING.md § 3.
    let city_idx = header_index(&sheet.en_tetes, &["city", "ville", "ville_domicile", "localite"]);
    let profession_idx = header_index(&sheet.en_tetes, &["profession", "metier"]);
    let activity_idx = header_index(&sheet.en_tetes, &["activity", "activite", "secteur_activite"]);
    let income_idx = header_index(
        &sheet.en_tetes,
        &["monthly_income", "revenu_mensuel", "revenu_mensuel_declare", "revenu"],
    );

    let mut counters = ImportCounters {
        total_rows: sheet.lignes.len(),
        inserted_rows: 0,
        updated_rows: 0,
        errors: Vec::new(),
        lot: LotImporte::default(),
    };

    for ligne in &sheet.lignes {
        let result = (|| {
            let row = ligne.valeurs.as_ref().map_err(Clone::clone)?;
            let account_number = required_value(row, account_idx, "numero_compte")?;
            let owner_identifier =
                required_value(row, owner_id_idx, "identifiant_client / NPI / RCCM")?;
            let owner_name = required_value(row, owner_name_idx, "nom_client / titulaire")?;
            let party_type = normalize_party_type(row_value(row, party_type_idx));
            let opened_at = normalized_date_or_today(row_value(row, opened_at_idx));
            let status = normalize_account_status(row_value(row, status_idx));
            let monthly_income = match row_value(row, income_idx) {
                "" => None,
                value => Some(
                    parse_amount(value).map_err(|_| format!("Revenu mensuel invalide : {value}"))?,
                ),
            };
            let optional = |index: Option<usize>| {
                Some(row_value(row, index).to_string()).filter(|value| !value.is_empty())
            };
            let compte = CompteImporte {
                numero: account_number.clone(),
                identifiant_titulaire: owner_identifier.clone(),
                nom_titulaire: owner_name.clone(),
                type_personne: party_type.to_string(),
                date_ouverture: opened_at.clone(),
                titulaire_inconnu: false,
                ville: optional(city_idx),
                profession: optional(profession_idx),
                activite: optional(activity_idx),
                revenu_mensuel: monthly_income,
            };
            let party_id = stable_id("imp_party", &owner_identifier);
            let account_id = stable_id("imp_acc", &account_number);
            let existed = account_exists(connection, &account_number)?;

            connection
                .execute(
                    "INSERT INTO parties (id, party_type, display_name, national_identifier, status)
                     VALUES (?1, ?2, ?3, ?4, 'active')
                     ON CONFLICT(national_identifier) DO UPDATE SET
                        party_type = excluded.party_type,
                        display_name = excluded.display_name,
                        status = 'active'",
                    params![party_id, party_type, owner_name, owner_identifier],
                )
                .map_err(db_error)?;
            connection
                .execute(
                    "INSERT INTO accounts (id, account_number, owner_party_id, status, opened_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(account_number) DO UPDATE SET
                        owner_party_id = excluded.owner_party_id,
                        status = excluded.status,
                        opened_at = excluded.opened_at",
                    params![account_id, account_number, party_id, status, opened_at],
                )
                .map_err(db_error)?;
            Ok::<(bool, CompteImporte), String>((existed, compte))
        })();

        match result {
            Ok((existed, compte)) => {
                if existed {
                    counters.updated_rows += 1;
                } else {
                    counters.inserted_rows += 1;
                }
                counters.lot.comptes.push(compte);
            }
            Err(message) => counters.errors.push(CoreImportErrorView {
                row_number: ligne.numero,
                message,
                raw_row: ligne.brute.clone(),
            }),
        }
    }

    Ok(counters)
}

fn import_transactions(
    connection: &Connection,
    sheet: &LotConverti,
    comptes_centraux: Option<&std::collections::HashSet<String>>,
) -> Result<ImportCounters, String> {
    let reference_idx = header_index(
        &sheet.en_tetes,
        &["reference", "ref", "id_transaction", "transaction_id"],
    );
    let source_idx = header_index(
        &sheet.en_tetes,
        &[
            "source_account_number",
            "compte_source",
            "compte_debit",
            "debit",
            "emetteur",
        ],
    );
    let destination_idx = header_index(
        &sheet.en_tetes,
        &[
            "destination_account_number",
            "compte_destination",
            "compte_credit",
            "credit",
            "beneficiaire_compte",
        ],
    );
    let amount_idx = header_index(&sheet.en_tetes, &["amount", "montant", "somme"]);
    let currency_idx = header_index(&sheet.en_tetes, &["currency", "devise"]);
    let occurred_at_idx = header_index(
        &sheet.en_tetes,
        &["occurred_at", "date_operation", "date_transaction", "date"],
    );
    let status_idx = header_index(&sheet.en_tetes, &["status", "statut"]);
    // Colonnes facultatives, lues pour le seul profilage comportemental (la
    // base réseau ne les conserve pas) : voir docs/IMPORT_CORE_BANKING.md § 4.
    let operation_type_idx = header_index(
        &sheet.en_tetes,
        &["operation_type", "type_operation", "nature_operation", "type_op"],
    );
    let channel_idx = header_index(&sheet.en_tetes, &["channel", "canal"]);
    let city_idx = header_index(&sheet.en_tetes, &["city", "ville", "lieu_operation"]);
    let country_idx = header_index(
        &sheet.en_tetes,
        &["counterparty_country", "pays_contrepartie", "pays_beneficiaire"],
    );

    let mut counters = ImportCounters {
        total_rows: sheet.lignes.len(),
        inserted_rows: 0,
        updated_rows: 0,
        errors: Vec::new(),
        lot: LotImporte::default(),
    };

    for ligne in &sheet.lignes {
        let result = (|| {
            let row = ligne.valeurs.as_ref().map_err(Clone::clone)?;
            let reference = required_value(row, reference_idx, "reference")?;
            let source_account = required_value(row, source_idx, "compte_source")?;
            let destination_account = required_value(row, destination_idx, "compte_destination")?;
            let amount = parse_amount(required_value(row, amount_idx, "montant")?.as_str())?;
            let occurred_at = required_value(row, occurred_at_idx, "date_operation")?;
            let currency = {
                let value = row_value(row, currency_idx);
                if value.is_empty() {
                    "XOF"
                } else {
                    value
                }
            };
            let status = normalize_transaction_status(row_value(row, status_idx));
            // Contrôlés avant `ensure_account` : une ligne rejetée ne doit
            // créer aucun compte d'office.
            let operation_type = normalize_operation_type(row_value(row, operation_type_idx))?;
            let channel = normalize_channel(row_value(row, channel_idx))?;
            // Compte qui porte l'opération (le même que dans la passerelle de
            // profilage) : il doit exister dans la base centrale. La
            // contrepartie, souvent externe, n'est pas contrôlée.
            if let Some(connus) = comptes_centraux {
                let compte = match operation_type {
                    Some("depot") => &destination_account,
                    _ => &source_account,
                };
                if !connus.contains(compte.trim()) {
                    return Err(format!(
                        "Compte {compte} absent de la base centrale : opération rejetée (son alerte n'y serait pas suivie)"
                    ));
                }
            }
            let optional = |index: Option<usize>| {
                Some(row_value(row, index).to_string()).filter(|value| !value.is_empty())
            };
            let operation = OperationImportee {
                reference: reference.clone(),
                compte_source: source_account.clone(),
                compte_destination: destination_account.clone(),
                montant: amount,
                devise: currency.to_string(),
                date_operation: occurred_at.clone(),
                statut: status.to_string(),
                type_operation: operation_type.map(str::to_string),
                canal: channel.map(str::to_string),
                ville: optional(city_idx),
                pays_contrepartie: optional(country_idx),
            };
            let source_account_id = ensure_account(connection, &source_account)?;
            let destination_account_id = ensure_account(connection, &destination_account)?;
            let transaction_id = stable_id("imp_tx", &reference);
            let existed = transaction_exists(connection, &reference)?;

            connection
                .execute(
                    "INSERT INTO transactions (
                        id, source_account_id, destination_account_id,
                        amount, currency, occurred_at, status, reference
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT(reference) DO UPDATE SET
                        source_account_id = excluded.source_account_id,
                        destination_account_id = excluded.destination_account_id,
                        amount = excluded.amount,
                        currency = excluded.currency,
                        occurred_at = excluded.occurred_at,
                        status = excluded.status",
                    params![
                        transaction_id,
                        source_account_id,
                        destination_account_id,
                        amount,
                        currency,
                        occurred_at,
                        status,
                        reference
                    ],
                )
                .map_err(db_error)?;
            Ok::<(bool, OperationImportee), String>((existed, operation))
        })();

        match result {
            Ok((existed, operation)) => {
                if existed {
                    counters.updated_rows += 1;
                } else {
                    counters.inserted_rows += 1;
                }
                counters.lot.operations.push(operation);
            }
            Err(message) => counters.errors.push(CoreImportErrorView {
                row_number: ligne.numero,
                message,
                raw_row: ligne.brute.clone(),
            }),
        }
    }

    Ok(counters)
}

pub(crate) fn normalize_party_type(value: &str) -> &'static str {
    let normalized = normalize_header(value);
    if normalized.contains("morale")
        || normalized.contains("societe")
        || normalized.contains("entreprise")
        || normalized.contains("legal")
        || normalized == "pm"
    {
        "legal_entity"
    } else {
        "natural_person"
    }
}

/// Type d'opération pour le profilage. Colonne absente ou vide : `None`
/// (la passerelle retient alors un virement, seul sens connu du canevas
/// historique). Valeur non reconnue : la ligne est rejetée plutôt que
/// devinée, car un dépôt lu comme un virement échapperait au seuil espèces.
pub(crate) fn normalize_operation_type(value: &str) -> Result<Option<&'static str>, String> {
    let normalized = normalize_header(value);
    if normalized.is_empty() {
        Ok(None)
    } else if normalized.contains("depot") || normalized.contains("versement") || normalized.contains("deposit") {
        Ok(Some("depot"))
    } else if normalized.contains("retrait") || normalized.contains("withdraw") {
        Ok(Some("retrait"))
    } else if normalized.contains("virement") || normalized.contains("transfer") {
        Ok(Some("virement"))
    } else {
        Err(format!(
            "Type d'opération inconnu : {value} (attendu depot, retrait ou virement)"
        ))
    }
}

/// Canal de l'opération pour le profilage, même logique que le type.
pub(crate) fn normalize_channel(value: &str) -> Result<Option<&'static str>, String> {
    let normalized = normalize_header(value);
    if normalized.is_empty() {
        Ok(None)
    } else if normalized.contains("guichet") || normalized.contains("agence") {
        Ok(Some("guichet"))
    } else if normalized.contains("mobile") {
        Ok(Some("mobile"))
    } else if normalized.contains("agent") || normalized.contains("collecte") {
        Ok(Some("agent"))
    } else {
        Err(format!("Canal inconnu : {value} (attendu guichet, mobile ou agent)"))
    }
}

pub(crate) fn normalize_account_status(value: &str) -> &'static str {
    let normalized = normalize_header(value);
    if normalized.contains("clos") || normalized.contains("clotur") || normalized.contains("ferme") || normalized == "closed" {
        "closed"
    } else {
        "active"
    }
}

pub(crate) fn normalize_transaction_status(value: &str) -> &'static str {
    let normalized = normalize_header(value);
    if normalized.contains("annul") || normalized.contains("revers") || normalized.contains("extourn") {
        "reversed"
    } else {
        "posted"
    }
}

fn normalized_date_or_today(value: &str) -> String {
    if value.trim().is_empty() {
        Utc::now().date_naive().to_string()
    } else {
        value.trim().to_string()
    }
}

/// Montant maximal accepté à l'import (10^15 unités), largement sous `i64::MAX`.
const MONTANT_MAXIMAL: u64 = 1_000_000_000_000_000;

/// Convertit un montant issu d'un export (CSV, XLS, XLSX) en unités entières.
///
/// Formats acceptés : "1500", "1 500 000" (espaces, y compris insécables
/// U+00A0 et U+202F), "1.500.000", "1,500,000", "1500,50", "1 500,50",
/// "1500.50", "1.500,50" et "1,500.50". Un signe "+" initial est toléré.
///
/// Règles de lecture des séparateurs "." et "," :
/// - les deux sont présents : le DERNIER est le séparateur décimal, l'autre
///   celui des milliers ;
/// - un seul type, répété ("1.500.000") : séparateur de milliers ;
/// - un seul type, présent une seule fois : c'est le cas ambigu ("1.500").
///   Heuristique retenue : milliers s'il est suivi d'exactement 3 chiffres,
///   décimal sinon (1 ou 2 chiffres, ou plus de 3 chiffres, qui ne peuvent
///   pas être un groupe de milliers). Ainsi "1.500" vaut 1500 et "1.50" vaut 2.
///
/// Les groupes de milliers séparés par "." ou "," sont contrôlés (premier
/// groupe de 1 à 3 chiffres sans zéro initial, puis groupes de 3 chiffres) :
/// "1500.000" ou "1.50.000" sont rejetés plutôt que mal interprétés. Les
/// espaces, eux, sont simplement retirés.
///
/// Le calcul se fait en entiers (pas de `f64`), ce qui exclut d'office NaN et
/// l'infini. Arrondi à l'unité la plus proche, demi vers le haut. Un montant
/// nul après arrondi est rejeté comme un montant négatif.
pub(crate) fn parse_amount(value: &str) -> Result<i64, String> {
    let invalid = || format!("Montant invalide : {value}");
    let too_large = || format!("Montant trop élevé (maximum 10^15) : {value}");

    // `char::is_whitespace` couvre aussi U+00A0 et U+202F.
    let compact: String = value.chars().filter(|c| !c.is_whitespace()).collect();
    let (negative, body) = match compact.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, compact.strip_prefix('+').unwrap_or(compact.as_str())),
    };

    // Uniquement des chiffres et des séparateurs, avec un chiffre en tête et
    // en fin : rejette le vide, les signes multiples, les lettres (NaN, inf,
    // "FCFA", notation 1e6...) et les séparateurs en bordure.
    let bytes = body.as_bytes();
    let starts_with_digit = matches!(bytes.first(), Some(b) if b.is_ascii_digit());
    let ends_with_digit = matches!(bytes.last(), Some(b) if b.is_ascii_digit());
    if !starts_with_digit
        || !ends_with_digit
        || !bytes
            .iter()
            .all(|b| b.is_ascii_digit() || *b == b'.' || *b == b',')
    {
        return Err(invalid());
    }

    let dots = body.matches('.').count();
    let commas = body.matches(',').count();
    let decimal_separator = match (dots, commas) {
        (0, 0) => None,
        (_, 0) | (0, _) => {
            let (separator, count) = if dots > 0 { ('.', dots) } else { (',', commas) };
            if count > 1 {
                None
            } else {
                let position = body.rfind(separator).ok_or_else(invalid)?;
                let digits_after = body.len() - position - 1;
                if digits_after == 3 {
                    None
                } else {
                    Some(separator)
                }
            }
        }
        _ => {
            let position = body
                .rfind(|c: char| c == '.' || c == ',')
                .ok_or_else(invalid)?;
            body[position..].chars().next()
        }
    };
    let thousands_separator = match decimal_separator {
        Some('.') => ',',
        Some(_) => '.',
        None if commas > 0 => ',',
        None => '.',
    };

    let (integer_part, fraction_part) = match decimal_separator {
        Some(separator) => {
            let position = body.rfind(separator).ok_or_else(invalid)?;
            (&body[..position], &body[position + 1..])
        }
        None => (body, ""),
    };
    if !fraction_part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid());
    }

    // Contrôle des groupes de milliers ; un séparateur décimal répété se
    // retrouve ici dans un groupe et le fait rejeter.
    let groups: Vec<&str> = integer_part.split(thousands_separator).collect();
    if groups
        .iter()
        .any(|group| group.is_empty() || !group.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(invalid());
    }
    if groups.len() > 1 {
        let first = groups[0];
        let first_ok = first.len() <= 3 && !first.starts_with('0');
        let others_ok = groups[1..].iter().all(|group| group.len() == 3);
        if !first_ok || !others_ok {
            return Err(invalid());
        }
    }

    if negative {
        return Err("Le montant doit être strictement positif".to_string());
    }

    let digits = groups.concat();
    let significant = digits.trim_start_matches('0');
    // 10^15 compte 16 chiffres : au-delà, inutile de convertir.
    if significant.len() > 16 {
        return Err(too_large());
    }
    let mut units: u64 = if significant.is_empty() {
        0
    } else {
        significant.parse().map_err(|_| invalid())?
    };
    if matches!(fraction_part.bytes().next(), Some(b'5'..=b'9')) {
        units += 1;
    }

    if units == 0 {
        Err("Le montant doit être strictement positif".to_string())
    } else if units > MONTANT_MAXIMAL {
        Err(too_large())
    } else {
        i64::try_from(units).map_err(|_| too_large())
    }
}

fn stable_id(prefix: &str, value: &str) -> String {
    let slug = normalize_header(value)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .chars()
        .take(48)
        .collect::<String>();
    format!("{prefix}_{slug}")
}

fn account_exists(connection: &Connection, account_number: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT 1 FROM accounts WHERE account_number = ?1",
            [account_number],
            |_| Ok(()),
        )
        .optional()
        .map(|value| value.is_some())
        .map_err(db_error)
}

fn transaction_exists(connection: &Connection, reference: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT 1 FROM transactions WHERE reference = ?1",
            [reference],
            |_| Ok(()),
        )
        .optional()
        .map(|value| value.is_some())
        .map_err(db_error)
}

fn ensure_account(connection: &Connection, account_number: &str) -> Result<String, String> {
    if let Some(account_id) = connection
        .query_row(
            "SELECT id FROM accounts WHERE account_number = ?1",
            [account_number],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(db_error)?
    {
        return Ok(account_id);
    }

    let party_id = stable_id("imp_unknown_party", account_number);
    let account_id = stable_id("imp_unknown_acc", account_number);
    let national_identifier = format!("UNKNOWN-{account_number}");
    let display_name = format!("Titulaire inconnu {account_number}");
    connection
        .execute(
            "INSERT OR IGNORE INTO parties (id, party_type, display_name, national_identifier, status)
             VALUES (?1, 'natural_person', ?2, ?3, 'active')",
            params![party_id, display_name, national_identifier],
        )
        .map_err(db_error)?;
    connection
        .execute(
            "INSERT OR IGNORE INTO accounts (id, account_number, owner_party_id, status, opened_at)
             VALUES (?1, ?2, ?3, 'active', ?4)",
            params![
                account_id,
                account_number,
                party_id,
                Utc::now().date_naive().to_string()
            ],
        )
        .map_err(db_error)?;
    Ok(account_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(graph: &NetworkGraph) -> Vec<&str> {
        graph
            .edges
            .iter()
            .map(|edge| edge.relation_code.as_str())
            .collect()
    }

    fn importer_operations(etat: &NetworkState, contenu: &str) -> Result<CoreImportResult, String> {
        let acteur = CoreImportActor { nom: "Test".into(), role: "conformite".into() };
        etat.import_core_file(&acteur, CoreImportKind::Transactions, "t.csv", contenu.as_bytes(), None)
    }

    #[test]
    fn une_operation_sur_un_compte_absent_de_la_base_centrale_est_rejetee() {
        let etat = NetworkState::in_memory().unwrap();
        etat.definir_comptes_centraux(ComptesCentraux::Connus(["CF-CONNU".to_string()].into_iter().collect()));
        let contenu = "reference;compte_source;compte_destination;montant;date_operation;type_operation\n\
                       T-1;CF-CONNU;CF-CONNU;10 000 000;2026-10-02 10:00:00;dépôt espèces\n\
                       T-2;CF-INCONNU;CF-INCONNU;10 000 000;2026-10-02 11:00:00;dépôt espèces\n\
                       T-3;CF-CONNU;EXTERNE-1;50 000;2026-10-02 12:00:00;virement\n";
        let resultat = importer_operations(&etat, contenu).unwrap();
        assert_eq!(resultat.inserted_rows, 2);
        assert_eq!(resultat.rejected_rows, 1);
        assert!(resultat.errors[0].message.contains("CF-INCONNU absent de la base centrale"), "{}", resultat.errors[0].message);
        assert_eq!(resultat.lot.operations.len(), 2);
    }

    #[test]
    fn sans_liste_des_comptes_centraux_limport_doperations_attend_internet() {
        let etat = NetworkState::in_memory().unwrap();
        etat.definir_comptes_centraux(ComptesCentraux::Inconnus);
        let contenu = "reference;compte_source;compte_destination;montant;date_operation;type_operation\n\
                       T-1;CF-1;CF-1;1000;2026-10-02 10:00:00;dépôt espèces\n";
        assert_eq!(importer_operations(&etat, contenu).unwrap_err(), LISTE_COMPTES_ABSENTE);
    }

    #[test]
    fn physical_person_network_contains_all_relation_families() {
        let state = NetworkState::in_memory().expect("demo database");
        let graph = state.graph("p_jean", 2).expect("Jean network");
        let relation_codes = codes(&graph);

        assert!(graph.nodes.iter().any(|node| node.id == "org_karite"));
        assert!(relation_codes.contains(&"A1"));
        assert!(relation_codes.contains(&"A4"));
        assert!(relation_codes.contains(&"A5"));
        assert!(relation_codes.contains(&"B1"));
        assert!(relation_codes.contains(&"E1"));
    }

    #[test]
    fn legal_entity_network_includes_natural_person_representatives() {
        let state = NetworkState::in_memory().expect("demo database");
        let graph = state.graph("org_karite", 1).expect("company network");

        for expected_person in ["p_jean", "p_fatou", "p_paul", "p_eric"] {
            assert!(
                graph.nodes.iter().any(|node| node.id == expected_person),
                "missing representative {expected_person}"
            );
        }
        assert!(codes(&graph).contains(&"B1"));
        assert!(codes(&graph).contains(&"B3"));
        assert!(codes(&graph).contains(&"B4"));
    }

    #[test]
    fn transactional_patterns_are_materialized_with_evidence() {
        let state = NetworkState::in_memory().expect("demo database");
        let graph = state.graph("p_paul", 2).expect("Paul network");

        let e2 = graph
            .edges
            .iter()
            .find(|edge| edge.relation_code == "E2")
            .expect("common beneficiary relation");
        assert!(e2.evidence_count >= 1);
        assert!(e2.total_amount > 0);
        assert!(e2
            .evidence_refs
            .iter()
            .any(|reference| reference.starts_with("common_beneficiary:")));
    }

    #[test]
    fn traversal_respects_requested_depth() {
        let state = NetworkState::in_memory().expect("demo database");
        let graph = state.graph("org_atlantique", 1).expect("company network");

        assert!(graph.nodes.iter().all(|node| node.depth <= 1));
        assert!(graph.nodes.iter().any(|node| node.is_root));
    }

    #[test]
    fn projection_covers_every_defined_relation_code() {
        let state = NetworkState::in_memory().expect("demo database");
        let connection = state.connection.lock().expect("database lock");
        let mut statement = connection
            .prepare("SELECT DISTINCT relation_code FROM network_edges ORDER BY relation_code")
            .expect("relation query");
        let actual = statement
            .query_map([], |row| row.get::<_, String>(0))
            .expect("relation rows")
            .collect::<Result<Vec<_>, _>>()
            .expect("relation codes");

        assert_eq!(
            actual,
            vec!["A1", "A2", "A3", "A4", "A5", "B1", "B2", "B3", "B4", "E1", "E2", "E3"]
        );
    }

    #[test]
    fn parse_amount_accepte_les_entiers_et_les_espaces() {
        assert_eq!(parse_amount("1500"), Ok(1500));
        assert_eq!(parse_amount("  1500  "), Ok(1500));
        assert_eq!(parse_amount("+1500"), Ok(1500));
        assert_eq!(parse_amount("1 500 000"), Ok(1_500_000));
        // Espace insécable (U+00A0) et espace fine insécable (U+202F).
        assert_eq!(parse_amount("1\u{a0}500\u{a0}000"), Ok(1_500_000));
        assert_eq!(parse_amount("1\u{202f}500\u{202f}000"), Ok(1_500_000));
    }

    #[test]
    fn parse_amount_accepte_les_separateurs_de_milliers() {
        assert_eq!(parse_amount("1.500.000"), Ok(1_500_000));
        assert_eq!(parse_amount("1,500,000"), Ok(1_500_000));
        // Cas ambigu : séparateur unique suivi de 3 chiffres = milliers.
        assert_eq!(parse_amount("1.500"), Ok(1500));
        assert_eq!(parse_amount("1,500"), Ok(1500));
    }

    #[test]
    fn parse_amount_accepte_les_decimales() {
        assert_eq!(parse_amount("1500,50"), Ok(1501));
        assert_eq!(parse_amount("1500,49"), Ok(1500));
        assert_eq!(parse_amount("1 500,50"), Ok(1501));
        assert_eq!(parse_amount("1\u{a0}500,25"), Ok(1500));
        assert_eq!(parse_amount("1500.50"), Ok(1501));
        assert_eq!(parse_amount("1500.4"), Ok(1500));
        assert_eq!(parse_amount("1.50"), Ok(2));
        assert_eq!(parse_amount("0,5"), Ok(1));
        // Plus de 3 chiffres après un séparateur unique : forcément décimal.
        assert_eq!(parse_amount("1500.1234"), Ok(1500));
    }

    #[test]
    fn parse_amount_le_dernier_separateur_est_decimal() {
        assert_eq!(parse_amount("1.500,50"), Ok(1501));
        assert_eq!(parse_amount("1,500.50"), Ok(1501));
        assert_eq!(parse_amount("1.500.000,25"), Ok(1_500_000));
        assert_eq!(parse_amount("1,500,000.75"), Ok(1_500_001));
    }

    #[test]
    fn parse_amount_rejette_les_saisies_invalides() {
        for value in [
            "",
            "   ",
            "+",
            "--1500",
            "+-1500",
            "-+1500",
            "1500-",
            "NaN",
            "nan",
            "inf",
            "-inf",
            "infinity",
            "1e6",
            "150000 FCFA",
            "FCFA 150000",
            "abc",
            ".50",
            "1500.",
            "1..500",
            "1.50.000",
            "1500.000",
            "0.500",
            "1,500.000.50",
            "1.500,000,50",
        ] {
            assert_eq!(
                parse_amount(value),
                Err(format!("Montant invalide : {value}")),
                "valeur {value:?}"
            );
        }
    }

    #[test]
    fn parse_amount_rejette_les_montants_non_positifs() {
        for value in ["0", "0,00", "0.4", "-1500", "-1 500,50", "-0"] {
            assert_eq!(
                parse_amount(value),
                Err("Le montant doit être strictement positif".to_string()),
                "valeur {value:?}"
            );
        }
    }

    #[test]
    fn parse_amount_borne_les_montants_a_10_puissance_15() {
        assert_eq!(
            parse_amount("1 000 000 000 000 000"),
            Ok(1_000_000_000_000_000)
        );
        assert_eq!(
            parse_amount("999 999 999 999 999,6"),
            Ok(1_000_000_000_000_000)
        );
        for value in [
            "1 000 000 000 000 001",
            "1 000 000 000 000 000,5",
            "9223372036854775807",
            "99999999999999999999999999999999999999999",
        ] {
            assert_eq!(
                parse_amount(value),
                Err(format!("Montant trop élevé (maximum 10^15) : {value}")),
                "valeur {value:?}"
            );
        }
    }

    /// Installation sans jeux fictifs : le schéma est posé
    /// mais aucune personne, aucun compte ni aucune transaction fictifs.
    /// Ce module n'a pas de référentiel : seule la projection (vide) existe.
    #[test]
    fn sans_demo_la_base_reseau_ne_contient_aucune_donnee_fictive() {
        let state = NetworkState::open(Path::new(":memory:"), false).expect("base sans démo");
        assert!(state.parties().expect("parties").is_empty());
        let connection = state.connection.lock().expect("database lock");
        for table in [
            "parties",
            "accounts",
            "mandates",
            "corporate_roles",
            "transactions",
            "network_edges",
        ] {
            let nombre: i64 = connection
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0))
                .expect("comptage");
            assert_eq!(nombre, 0, "{table} doit être vide sans démo");
        }
    }
}
