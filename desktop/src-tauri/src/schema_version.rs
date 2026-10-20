use rusqlite::Connection;

// Point d'extension pour la portabilité vers un autre moteur (Postgres,
// MySQL) : le seul endroit du projet qui lit ou écrit `PRAGMA user_version`,
// l'idiome SQLite qui sert de garde-fou de migration. Un backend Postgres ou
// MySQL n'a pas de PRAGMA : il stockerait la même information dans une table
// `schema_migrations(version INTEGER)` à une seule ligne. Faire porter tout
// le projet vers un autre moteur suppose donc de réécrire uniquement ces
// deux fonctions, pas chaque module qui les appelle.
//
// Second idiome SQLite présent dans le projet, hors du périmètre de ce
// fichier parce qu'il n'a pas d'état à centraliser : `INSERT OR IGNORE`,
// utilisé dans `network.rs`, `identity.rs`, `ppe.rs`, `profilage.rs` et
// `regles.rs` pour ré-appliquer un jeu de données sans dupliquer les lignes
// déjà présentes. Équivalent direct sous Postgres :
// `INSERT ... ON CONFLICT DO NOTHING` ; sous MySQL : `INSERT IGNORE ...`.
// Changement mécanique, statement par statement, sans logique à repenser.

pub fn version_courante(connection: &Connection) -> Result<i64, String> {
    connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| format!("Lecture de la version du schéma impossible : {error}"))
}

pub fn definir_version(connection: &Connection, version: i64) -> Result<(), String> {
    connection
        .execute_batch(&format!("PRAGMA user_version = {version}"))
        .map_err(|error| format!("Écriture de la version du schéma impossible : {error}"))
}

/// Colonnes d'une table : sert aux migrations qui ajoutent une colonne à
/// une base existante (`ALTER TABLE ... ADD COLUMN` n'est pas idempotent
/// sous SQLite). Équivalent Postgres : `information_schema.columns`.
pub fn colonnes(connection: &Connection, table: &str) -> Result<Vec<String>, String> {
    let mut requete = connection
        .prepare("SELECT name FROM pragma_table_info(?1)")
        .map_err(|error| format!("Lecture des colonnes de {table} impossible : {error}"))?;
    let noms = requete
        .query_map([table], |row| row.get(0))
        .map_err(|error| format!("Lecture des colonnes de {table} impossible : {error}"))?;
    noms.collect::<Result<Vec<String>, _>>()
        .map_err(|error| format!("Lecture des colonnes de {table} impossible : {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_version_par_defaut_dune_base_neuve_est_zero() {
        let connection = Connection::open_in_memory().expect("connexion en mémoire");
        assert_eq!(version_courante(&connection).expect("lecture"), 0);
    }

    #[test]
    fn la_version_ecrite_est_bien_celle_relue() {
        let connection = Connection::open_in_memory().expect("connexion en mémoire");
        definir_version(&connection, 4).expect("écriture");
        assert_eq!(version_courante(&connection).expect("lecture"), 4);
    }
}
