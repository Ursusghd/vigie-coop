use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

use crate::profilage::TransactionExport;

// Module de règles locales : donne à la Coopec la possibilité de définir
// elle-même des seuils d'alerte supplémentaires (montant, période), sans
// toucher au code. Voir 010_regles_locales_schema.sql pour le garde-fou de
// conception : une règle locale ne produit jamais de blocage, seulement une
// alerte, et ne remplace jamais un seuil légal.
//
// Indépendant du module de profilage par conception : il évalue une liste
// de transactions qu'on lui fournit ([`TransactionExport`]), il ne lit
// jamais la base de profilage lui-même. C'est la commande Tauri (lib.rs)
// qui relie les deux.

const SCHEMA: &str = include_str!("../migrations/010_regles_locales_schema.sql");

// --- Calendrier, sans dépendance externe ------------------------------------

/// Jours écoulés depuis 1970-01-01 (calendrier grégorien proleptique).
/// Algorithme standard (Howard Hinnant, "days_from_civil"), correct pour
/// toute date raisonnable, sans dépendance externe.
fn jours_depuis_epoque(annee: i64, mois: i64, jour: i64) -> i64 {
    let y = if mois <= 2 { annee - 1 } else { annee };
    let ere = if y >= 0 { y } else { y - 399 } / 400;
    let annee_ere = y - ere * 400;
    let mois_pos = (mois + 9) % 12;
    let jour_annee = (153 * mois_pos + 2) / 5 + jour - 1;
    let jour_ere = annee_ere * 365 + annee_ere / 4 - annee_ere / 100 + jour_annee;
    ere * 146_097 + jour_ere - 719_468
}

fn decomposer(horodatage: &str) -> (i64, i64, i64, i64, i64) {
    let annee: i64 = horodatage[0..4].parse().unwrap_or(2000);
    let mois: i64 = horodatage[5..7].parse().unwrap_or(1);
    let jour: i64 = horodatage[8..10].parse().unwrap_or(1);
    let heure: i64 = horodatage.get(11..13).and_then(|s| s.parse().ok()).unwrap_or(0);
    let minute: i64 = horodatage.get(14..16).and_then(|s| s.parse().ok()).unwrap_or(0);
    (annee, mois, jour, heure, minute)
}

fn epoch_minutes(horodatage: &str) -> i64 {
    let (annee, mois, jour, heure, minute) = decomposer(horodatage);
    jours_depuis_epoque(annee, mois, jour) * 24 * 60 + heure * 60 + minute
}

fn cle_jour(horodatage: &str) -> String {
    horodatage[0..10].to_string()
}

fn cle_mois(horodatage: &str) -> String {
    horodatage[0..7].to_string()
}

fn cle_semaine(horodatage: &str) -> i64 {
    let (annee, mois, jour, _, _) = decomposer(horodatage);
    jours_depuis_epoque(annee, mois, jour).div_euclid(7)
}

// --- Modèle -----------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegleLocaleInput {
    pub libelle: String,
    pub champ: String,       // 'montant_operation' | 'cumul_periode'
    pub comparateur: String, // 'superieur' | 'superieur_egal' | 'inferieur' | 'inferieur_egal' | 'entre'
    pub valeur: f64,
    pub valeur_max: Option<f64>,
    pub periode: String, // 'instantanee' | 'heures_glissantes' | 'jour_calendaire' | 'semaine_calendaire' | 'mois_calendaire'
    pub periode_heures: Option<i64>,
    pub severite: String, // 'informative' | 'a_verifier' | 'grave'
    pub motif: String,
}

impl RegleLocaleInput {
    fn valider(&self) -> Result<(), String> {
        if self.libelle.trim().is_empty() {
            return Err("Le libellé de la règle est obligatoire.".to_string());
        }
        if !["montant_operation", "cumul_periode"].contains(&self.champ.as_str()) {
            return Err(format!("Champ inconnu : {}", self.champ));
        }
        if !["superieur", "superieur_egal", "inferieur", "inferieur_egal", "entre"]
            .contains(&self.comparateur.as_str())
        {
            return Err(format!("Comparateur inconnu : {}", self.comparateur));
        }
        if self.comparateur == "entre" && self.valeur_max.is_none() {
            return Err("Le comparateur « entre » exige une valeur maximale.".to_string());
        }
        if !["instantanee", "heures_glissantes", "jour_calendaire", "semaine_calendaire", "mois_calendaire"]
            .contains(&self.periode.as_str())
        {
            return Err(format!("Période inconnue : {}", self.periode));
        }
        if self.champ == "montant_operation" && self.periode != "instantanee" {
            return Err(
                "Un contrôle sur le montant d'une opération porte sur cette seule opération : \
                 choisissez la période « instantanée »."
                    .to_string(),
            );
        }
        if self.champ == "cumul_periode" && self.periode == "instantanee" {
            return Err(
                "Un contrôle sur un cumul exige une période autre qu'« instantanée »."
                    .to_string(),
            );
        }
        if self.periode == "heures_glissantes" && self.periode_heures.unwrap_or(0) <= 0 {
            return Err("La période glissante exige un nombre d'heures strictement positif.".to_string());
        }
        if !["informative", "a_verifier", "grave"].contains(&self.severite.as_str()) {
            return Err(format!("Sévérité inconnue : {}", self.severite));
        }
        if self.motif.trim().is_empty() {
            return Err("Le motif (justification interne) est obligatoire, pour l'audit de la règle.".to_string());
        }
        Ok(())
    }
}

/// Montant en francs CFA avec séparateur de milliers, pour que la phrase de
/// la règle se lise comme une phrase et non comme une ligne de log.
/// L'aperçu affiché à la saisie (regles-api.ts) applique exactement le même
/// format, pour que l'agent voie avant enregistrement la phrase qui sera
/// réellement conservée.
fn formater_fcfa(montant: f64) -> String {
    let entier = format!("{:.0}", montant.abs());
    let mut avec_separateurs = String::with_capacity(entier.len() + entier.len() / 3);
    for (i, c) in entier.chars().enumerate() {
        if i > 0 && (entier.len() - i) % 3 == 0 {
            avec_separateurs.push(' ');
        }
        avec_separateurs.push(c);
    }
    if montant < 0.0 {
        format!("-{avec_separateurs} FCFA")
    } else {
        format!("{avec_separateurs} FCFA")
    }
}

/// Traduit une règle structurée en phrase française, générée et figée à
/// chaque enregistrement — jamais interprétée depuis du texte libre par un
/// modèle de langage (voir la note en tête de fichier).
fn generer_phrase(regle: &RegleLocaleInput) -> String {
    let sujet = match regle.champ.as_str() {
        "montant_operation" => "le montant d'une opération",
        "cumul_periode" => "le cumul des opérations d'un même client",
        _ => "la valeur observée",
    };
    let comparaison = match regle.comparateur.as_str() {
        "superieur" => format!("est supérieur à {}", formater_fcfa(regle.valeur)),
        "superieur_egal" => format!("est supérieur ou égal à {}", formater_fcfa(regle.valeur)),
        "inferieur" => format!("est inférieur à {}", formater_fcfa(regle.valeur)),
        "inferieur_egal" => format!("est inférieur ou égal à {}", formater_fcfa(regle.valeur)),
        "entre" => format!(
            "est compris entre {} et {}",
            formater_fcfa(regle.valeur),
            formater_fcfa(regle.valeur_max.unwrap_or(regle.valeur))
        ),
        _ => String::new(),
    };
    let periode_txt = match regle.periode.as_str() {
        "instantanee" => "sur cette seule opération".to_string(),
        "heures_glissantes" => format!(
            "sur une fenêtre glissante de {} heures",
            regle.periode_heures.unwrap_or(24)
        ),
        "jour_calendaire" => "sur la journée calendaire".to_string(),
        "semaine_calendaire" => "sur la semaine calendaire".to_string(),
        "mois_calendaire" => "sur le mois calendaire".to_string(),
        _ => String::new(),
    };
    let severite_txt = match regle.severite.as_str() {
        "informative" => "une alerte informative",
        "a_verifier" => "une alerte à vérifier par l'agent de conformité",
        "grave" => "une alerte grave, à traiter en priorité par l'agent de conformité",
        _ => "une alerte",
    };
    format!(
        "Si {sujet} {comparaison}, {periode_txt}, alors : générer {severite_txt}. \
         Le système n'exécute jamais de blocage automatique."
    )
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegleLocaleView {
    pub id: String,
    pub libelle: String,
    pub champ: String,
    pub comparateur: String,
    pub valeur: f64,
    pub valeur_max: Option<f64>,
    pub periode: String,
    pub periode_heures: Option<i64>,
    pub severite: String,
    pub motif: String,
    pub phrase: String,
    pub statut: String,
    pub cree_par: String,
    pub cree_le: String,
    pub modifie_par: Option<String>,
    pub modifie_le: Option<String>,
    pub version: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoriqueRegleView {
    pub version: i64,
    pub snapshot: RegleLocaleInput,
    pub acteur: String,
    pub horodatage: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlerteRegleView {
    pub id: String,
    pub regle_id: String,
    pub regle_libelle: String,
    pub severite: String,
    pub client_reference: String,
    pub client_nom_complet: String,
    pub montant_constate: f64,
    pub periode_debut: Option<String>,
    pub periode_fin: Option<String>,
    pub motif: String,
    pub detecte_le: String,
    pub statut: String,
}

pub struct ReglesState {
    connection: Mutex<Connection>,
}

impl ReglesState {
    pub fn open(path: &Path) -> Result<Self, String> {
        let connection = crate::base::ouvrir(path).map_err(db_error)?;
        connection.execute_batch(SCHEMA).map_err(db_error)?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    #[cfg(test)]
    fn in_memory() -> Result<Self, String> {
        let connection = Connection::open_in_memory().map_err(db_error)?;
        connection.execute_batch(SCHEMA).map_err(db_error)?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    pub fn creer(&self, entree: RegleLocaleInput, acteur: &str) -> Result<RegleLocaleView, String> {
        entree.valider()?;
        let connection = self.connection.lock().map_err(lock_error)?;
        let id = format!("rl_{}", horodatage_id(&connection)?);
        let phrase = generer_phrase(&entree);
        connection
            .execute(
                "INSERT INTO regles_locales (
                    id, libelle, champ, comparateur, valeur, valeur_max, periode, periode_heures,
                    severite, motif, phrase, cree_par, cree_le, version
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, CURRENT_TIMESTAMP, 1)",
                params![
                    id, entree.libelle, entree.champ, entree.comparateur, entree.valeur, entree.valeur_max,
                    entree.periode, entree.periode_heures, entree.severite, entree.motif, phrase, acteur
                ],
            )
            .map_err(db_error)?;
        journaliser(&connection, &id, 1, &entree, acteur)?;
        lire_regle(&connection, &id)
    }

    /// Crée une nouvelle version de la règle (le seuil, la période ou toute
    /// autre caractéristique change) : la version précédente reste dans
    /// l'historique, jamais écrasée sans trace (art. 23, conservation dix
    /// ans des analyses).
    pub fn modifier(&self, id: &str, entree: RegleLocaleInput, acteur: &str) -> Result<RegleLocaleView, String> {
        entree.valider()?;
        let connection = self.connection.lock().map_err(lock_error)?;
        let version_actuelle: i64 = connection
            .query_row("SELECT version FROM regles_locales WHERE id = ?1", [id], |row| row.get(0))
            .map_err(db_error)?;
        let nouvelle_version = version_actuelle + 1;
        let phrase = generer_phrase(&entree);
        connection
            .execute(
                "UPDATE regles_locales SET
                    libelle = ?2, champ = ?3, comparateur = ?4, valeur = ?5, valeur_max = ?6,
                    periode = ?7, periode_heures = ?8, severite = ?9, motif = ?10, phrase = ?11,
                    modifie_par = ?12, modifie_le = CURRENT_TIMESTAMP, version = ?13
                 WHERE id = ?1",
                params![
                    id, entree.libelle, entree.champ, entree.comparateur, entree.valeur, entree.valeur_max,
                    entree.periode, entree.periode_heures, entree.severite, entree.motif, phrase,
                    acteur, nouvelle_version
                ],
            )
            .map_err(db_error)?;
        journaliser(&connection, id, nouvelle_version, &entree, acteur)?;
        lire_regle(&connection, id)
    }

    pub fn changer_statut(&self, id: &str, statut: &str, acteur: &str) -> Result<(), String> {
        if statut != "active" && statut != "suspendue" {
            return Err(format!("Statut invalide : {statut}"));
        }
        let connection = self.connection.lock().map_err(lock_error)?;
        let affected = connection
            .execute(
                "UPDATE regles_locales SET statut = ?2, modifie_par = ?3, modifie_le = CURRENT_TIMESTAMP WHERE id = ?1",
                params![id, statut, acteur],
            )
            .map_err(db_error)?;
        if affected == 0 {
            return Err(format!("Règle inconnue : {id}"));
        }
        Ok(())
    }

    pub fn lister(&self) -> Result<Vec<RegleLocaleView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let mut statement = connection
            .prepare(
                "SELECT id, libelle, champ, comparateur, valeur, valeur_max, periode, periode_heures,
                        severite, motif, phrase, statut, cree_par, cree_le, modifie_par, modifie_le, version
                   FROM regles_locales
                  ORDER BY cree_le DESC",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([], mapper_regle)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok(rows)
    }

    pub fn historique(&self, regle_id: &str) -> Result<Vec<HistoriqueRegleView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let mut statement = connection
            .prepare(
                "SELECT version, snapshot_json, acteur, horodatage
                   FROM regles_locales_historique
                  WHERE regle_id = ?1
                  ORDER BY version DESC",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([regle_id], |row| {
                let snapshot_json: String = row.get(1)?;
                Ok((row.get::<_, i64>(0)?, snapshot_json, row.get::<_, String>(2)?, row.get::<_, String>(3)?))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        rows.into_iter()
            .map(|(version, snapshot_json, acteur, horodatage)| {
                let snapshot: RegleLocaleInput = serde_json::from_str(&snapshot_json).map_err(|e| e.to_string())?;
                Ok(HistoriqueRegleView { version, snapshot, acteur, horodatage })
            })
            .collect()
    }

    /// Évalue toutes les règles actives contre la liste de transactions
    /// fournie. N'écrit jamais dans la base d'où viennent ces transactions :
    /// ce module ne connaît que ce qu'on lui donne.
    pub fn evaluer(&self, transactions: &[TransactionExport]) -> Result<usize, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let mut statement = connection
            .prepare(
                "SELECT id, version, champ, comparateur, valeur, valeur_max, periode, periode_heures,
                        severite, phrase
                   FROM regles_locales
                  WHERE statut = 'active'",
            )
            .map_err(db_error)?;
        let regles: Vec<(String, i64, String, String, f64, Option<f64>, String, Option<i64>, String, String)> =
            statement
                .query_map([], |row| {
                    Ok((
                        row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?,
                        row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?, row.get(9)?,
                    ))
                })
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?;

        let mut signales = 0;
        for (regle_id, version, champ, comparateur, valeur, valeur_max, periode, periode_heures, _severite, _phrase) in &regles {
            let declenchements = evaluer_une_regle(
                transactions, champ, comparateur, *valeur, *valeur_max, periode, *periode_heures,
            );
            for d in declenchements {
                let id = format!(
                    "ra_{regle_id}_{}_{}",
                    d.client_id,
                    d.periode_fin.as_deref().unwrap_or("na")
                );
                let affected = connection
                    .execute(
                        "INSERT OR IGNORE INTO regles_locales_alertes
                            (id, regle_id, regle_version, client_reference, client_nom_complet,
                             montant_constate, periode_debut, periode_fin, motif, detecte_le)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, CURRENT_TIMESTAMP)",
                        params![
                            id, regle_id, version, d.client_id, d.client_nom_complet,
                            d.montant, d.periode_debut, d.periode_fin, d.motif
                        ],
                    )
                    .map_err(db_error)?;
                signales += affected;
            }
        }
        Ok(signales)
    }

    pub fn alertes(&self) -> Result<Vec<AlerteRegleView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let sql = "SELECT a.id, a.regle_id, r.libelle, r.severite, a.client_reference, a.client_nom_complet,
                          a.montant_constate, a.periode_debut, a.periode_fin, a.motif, a.detecte_le, a.statut
                     FROM regles_locales_alertes a
                     JOIN regles_locales r ON r.id = a.regle_id
                    ORDER BY a.detecte_le DESC";
        let mut statement = connection.prepare(sql).map_err(db_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok(AlerteRegleView {
                    id: row.get(0)?,
                    regle_id: row.get(1)?,
                    regle_libelle: row.get(2)?,
                    severite: row.get(3)?,
                    client_reference: row.get(4)?,
                    client_nom_complet: row.get(5)?,
                    montant_constate: row.get(6)?,
                    periode_debut: row.get(7)?,
                    periode_fin: row.get(8)?,
                    motif: row.get(9)?,
                    detecte_le: row.get(10)?,
                    statut: row.get(11)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok(rows)
    }
}

fn horodatage_id(connection: &Connection) -> Result<String, String> {
    // Identifiant lisible et trié chronologiquement, suffisant à cette
    // échelle (pas de concurrence d'écriture à haute fréquence sur ce
    // module) : horodatage + nombre de règles déjà créées.
    let compte: i64 = connection
        .query_row("SELECT COUNT(*) FROM regles_locales", [], |row| row.get(0))
        .map_err(db_error)?;
    Ok(format!("{compte}"))
}

fn journaliser(
    connection: &Connection,
    regle_id: &str,
    version: i64,
    entree: &RegleLocaleInput,
    acteur: &str,
) -> Result<(), String> {
    let snapshot_json = serde_json::to_string(entree).map_err(|e| e.to_string())?;
    connection
        .execute(
            "INSERT INTO regles_locales_historique (regle_id, version, snapshot_json, acteur, horodatage)
             VALUES (?1, ?2, ?3, ?4, CURRENT_TIMESTAMP)",
            params![regle_id, version, snapshot_json, acteur],
        )
        .map_err(db_error)?;
    Ok(())
}

fn mapper_regle(row: &rusqlite::Row) -> rusqlite::Result<RegleLocaleView> {
    Ok(RegleLocaleView {
        id: row.get(0)?,
        libelle: row.get(1)?,
        champ: row.get(2)?,
        comparateur: row.get(3)?,
        valeur: row.get(4)?,
        valeur_max: row.get(5)?,
        periode: row.get(6)?,
        periode_heures: row.get(7)?,
        severite: row.get(8)?,
        motif: row.get(9)?,
        phrase: row.get(10)?,
        statut: row.get(11)?,
        cree_par: row.get(12)?,
        cree_le: row.get(13)?,
        modifie_par: row.get(14)?,
        modifie_le: row.get(15)?,
        version: row.get(16)?,
    })
}

fn lire_regle(connection: &Connection, id: &str) -> Result<RegleLocaleView, String> {
    connection
        .query_row(
            "SELECT id, libelle, champ, comparateur, valeur, valeur_max, periode, periode_heures,
                    severite, motif, phrase, statut, cree_par, cree_le, modifie_par, modifie_le, version
               FROM regles_locales WHERE id = ?1",
            [id],
            mapper_regle,
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| format!("Règle inconnue : {id}"))
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Erreur SQLite règles locales : {error}")
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> String {
    "La base des règles locales est indisponible".to_string()
}

// --- Évaluation ---------------------------------------------------------

struct Declenchement {
    client_id: String,
    client_nom_complet: String,
    montant: f64,
    periode_debut: Option<String>,
    periode_fin: Option<String>,
    motif: String,
}

fn compare(valeur: f64, comparateur: &str, seuil: f64, seuil_max: Option<f64>) -> bool {
    match comparateur {
        "superieur" => valeur > seuil,
        "superieur_egal" => valeur >= seuil,
        "inferieur" => valeur < seuil,
        "inferieur_egal" => valeur <= seuil,
        "entre" => seuil_max.is_some_and(|max| valeur >= seuil && valeur <= max),
        _ => false,
    }
}

fn libelle_comparateur(comparateur: &str, seuil: f64, seuil_max: Option<f64>) -> String {
    match comparateur {
        "superieur" => format!("seuil de la règle : plus de {}", formater_fcfa(seuil)),
        "superieur_egal" => format!("seuil de la règle : {} ou plus", formater_fcfa(seuil)),
        "inferieur" => format!("seuil de la règle : moins de {}", formater_fcfa(seuil)),
        "inferieur_egal" => format!("seuil de la règle : {} ou moins", formater_fcfa(seuil)),
        "entre" => format!(
            "seuil de la règle : entre {} et {}",
            formater_fcfa(seuil),
            formater_fcfa(seuil_max.unwrap_or(seuil))
        ),
        _ => String::new(),
    }
}

fn evaluer_une_regle(
    transactions: &[TransactionExport],
    champ: &str,
    comparateur: &str,
    seuil: f64,
    seuil_max: Option<f64>,
    periode: &str,
    periode_heures: Option<i64>,
) -> Vec<Declenchement> {
    match champ {
        "montant_operation" => transactions
            .iter()
            .filter(|t| compare(t.montant, comparateur, seuil, seuil_max))
            .map(|t| Declenchement {
                client_id: t.client_id.clone(),
                client_nom_complet: t.client_nom_complet.clone(),
                montant: t.montant,
                periode_debut: None,
                periode_fin: Some(t.horodatage.clone()),
                motif: format!(
                    "Opération de {} le {} — {}",
                    formater_fcfa(t.montant),
                    t.horodatage,
                    libelle_comparateur(comparateur, seuil, seuil_max)
                ),
            })
            .collect(),
        "cumul_periode" => match periode {
            "heures_glissantes" => evaluer_cumul_glissant(
                transactions, comparateur, seuil, seuil_max, periode_heures.unwrap_or(24),
            ),
            "jour_calendaire" => evaluer_cumul_bucket(
                transactions, comparateur, seuil, seuil_max, cle_jour, "la journée calendaire",
            ),
            "semaine_calendaire" => evaluer_cumul_bucket(
                transactions, comparateur, seuil, seuil_max,
                |h| cle_semaine(h).to_string(), "la semaine calendaire",
            ),
            "mois_calendaire" => evaluer_cumul_bucket(
                transactions, comparateur, seuil, seuil_max, cle_mois, "le mois calendaire",
            ),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn evaluer_cumul_bucket(
    transactions: &[TransactionExport],
    comparateur: &str,
    seuil: f64,
    seuil_max: Option<f64>,
    cle: impl Fn(&str) -> String,
    libelle_periode: &str,
) -> Vec<Declenchement> {
    let mut groupes: std::collections::BTreeMap<(String, String), (f64, String, String, String)> =
        std::collections::BTreeMap::new();
    for t in transactions {
        let bucket = cle(&t.horodatage);
        let entree = groupes
            .entry((t.client_id.clone(), bucket))
            .or_insert((0.0, t.client_nom_complet.clone(), t.horodatage.clone(), t.horodatage.clone()));
        entree.0 += t.montant;
        if t.horodatage < entree.2 {
            entree.2 = t.horodatage.clone();
        }
        if t.horodatage > entree.3 {
            entree.3 = t.horodatage.clone();
        }
    }
    groupes
        .into_iter()
        .filter(|(_, (cumul, ..))| compare(*cumul, comparateur, seuil, seuil_max))
        .map(|((client_id, _bucket), (cumul, nom, debut, fin))| Declenchement {
            client_id,
            client_nom_complet: nom,
            montant: cumul,
            periode_debut: Some(debut),
            periode_fin: Some(fin),
            motif: format!(
                "Cumul de {} sur {libelle_periode} — {}",
                formater_fcfa(cumul),
                libelle_comparateur(comparateur, seuil, seuil_max)
            ),
        })
        .collect()
}

/// Fenêtre glissante de N heures : pour chaque transaction (triée par
/// client puis par date), on somme les transactions du même client dont
/// l'horodatage tombe dans les N heures précédentes, elle incluse. Pour ne
/// signaler qu'une fois le franchissement d'un seuil (et non une fois par
/// transaction tant que la fenêtre reste au dessus), on ne retient que les
/// transactions qui FONT franchir le seuil : sans elles, la fenêtre
/// resterait en dessous.
fn evaluer_cumul_glissant(
    transactions: &[TransactionExport],
    comparateur: &str,
    seuil: f64,
    seuil_max: Option<f64>,
    heures: i64,
) -> Vec<Declenchement> {
    let mut par_client: std::collections::BTreeMap<&str, Vec<&TransactionExport>> = std::collections::BTreeMap::new();
    for t in transactions {
        par_client.entry(t.client_id.as_str()).or_default().push(t);
    }

    let mut declenchements = Vec::new();
    for (_, mut liste) in par_client {
        liste.sort_by(|a, b| a.horodatage.cmp(&b.horodatage));
        let minutes: Vec<i64> = liste.iter().map(|t| epoch_minutes(&t.horodatage)).collect();
        let fenetre_minutes = heures * 60;

        for i in 0..liste.len() {
            let fin = minutes[i];
            let debut_fenetre = fin - fenetre_minutes;
            let mut cumul_avec = 0.0;
            let mut cumul_sans_dernier = 0.0;
            let mut premiere_dans_fenetre: Option<usize> = None;
            for j in 0..=i {
                if minutes[j] > debut_fenetre {
                    cumul_avec += liste[j].montant;
                    if j < i {
                        cumul_sans_dernier += liste[j].montant;
                    }
                    if premiere_dans_fenetre.is_none() {
                        premiere_dans_fenetre = Some(j);
                    }
                }
            }
            let franchit_maintenant = compare(cumul_avec, comparateur, seuil, seuil_max)
                && !compare(cumul_sans_dernier, comparateur, seuil, seuil_max);
            if franchit_maintenant {
                let debut_idx = premiere_dans_fenetre.unwrap_or(i);
                declenchements.push(Declenchement {
                    client_id: liste[i].client_id.clone(),
                    client_nom_complet: liste[i].client_nom_complet.clone(),
                    montant: cumul_avec,
                    periode_debut: Some(liste[debut_idx].horodatage.clone()),
                    periode_fin: Some(liste[i].horodatage.clone()),
                    motif: format!(
                        "Cumul de {} sur une fenêtre glissante de {heures} heures (jusqu'au {}) — {}",
                        formater_fcfa(cumul_avec),
                        liste[i].horodatage,
                        libelle_comparateur(comparateur, seuil, seuil_max)
                    ),
                });
            }
        }
    }
    declenchements
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tx(client: &str, nom: &str, horodatage: &str, montant: f64) -> TransactionExport {
        TransactionExport {
            client_id: client.to_string(),
            client_nom_complet: nom.to_string(),
            horodatage: horodatage.to_string(),
            montant,
        }
    }

    fn regle_montant() -> RegleLocaleInput {
        RegleLocaleInput {
            libelle: "Dépôt exceptionnel".to_string(),
            champ: "montant_operation".to_string(),
            comparateur: "superieur".to_string(),
            valeur: 5_000_000.0,
            valeur_max: None,
            periode: "instantanee".to_string(),
            periode_heures: None,
            severite: "a_verifier".to_string(),
            motif: "Politique interne, seuil abaissé en attente du texte réglementaire à venir.".to_string(),
        }
    }

    #[test]
    fn refuse_une_regle_mal_formee() {
        let mut invalide = regle_montant();
        invalide.periode = "jour_calendaire".to_string();
        assert!(invalide.valider().is_err(), "montant_operation exige la période instantanée");

        let mut sans_max = regle_montant();
        sans_max.comparateur = "entre".to_string();
        assert!(sans_max.valider().is_err(), "le comparateur « entre » exige une valeur maximale");
    }

    #[test]
    fn phrase_generee_rappelle_labsence_de_blocage_automatique() {
        let phrase = generer_phrase(&regle_montant());
        assert!(phrase.contains("5 000 000 FCFA"), "la phrase doit citer le seuil lisible : {phrase}");
        assert!(
            phrase.contains("n'exécute jamais de blocage automatique"),
            "chaque phrase doit rappeler l'absence de blocage automatique : {phrase}"
        );
    }

    #[test]
    fn creer_et_lister_une_regle() {
        let state = ReglesState::in_memory().expect("base règles");
        let vue = state.creer(regle_montant(), "KOSSOU A.").expect("création");
        assert_eq!(vue.version, 1);
        assert_eq!(vue.statut, "active");
        assert!(vue.phrase.contains("supérieur à 5 000 000 FCFA"), "phrase : {}", vue.phrase);

        let toutes = state.lister().expect("liste");
        assert_eq!(toutes.len(), 1);
    }

    #[test]
    fn modification_incremente_la_version_et_garde_lhistorique() {
        let state = ReglesState::in_memory().expect("base règles");
        let vue = state.creer(regle_montant(), "KOSSOU A.").expect("création");

        let mut modifiee = regle_montant();
        modifiee.valeur = 4_000_000.0;
        let vue2 = state.modifier(&vue.id, modifiee, "ZINSOU M.").expect("modification");
        assert_eq!(vue2.version, 2);
        assert_eq!(vue2.valeur, 4_000_000.0);

        let historique = state.historique(&vue.id).expect("historique");
        assert_eq!(historique.len(), 2);
        assert_eq!(historique[0].version, 2);
        assert_eq!(historique[1].version, 1);
        assert_eq!(historique[1].snapshot.valeur, 5_000_000.0);
    }

    #[test]
    fn regle_montant_declenche_sur_une_operation_isolee() {
        let state = ReglesState::in_memory().expect("base règles");
        state.creer(regle_montant(), "KOSSOU A.").expect("création");

        let transactions = vec![
            tx("cl-1", "KOFFI Jean", "2026-09-10T09:00:00", 3_000_000.0),
            tx("cl-1", "KOFFI Jean", "2026-09-11T09:00:00", 6_500_000.0),
        ];
        let signales = state.evaluer(&transactions).expect("évaluation");
        assert_eq!(signales, 1);

        let alertes = state.alertes().expect("alertes");
        assert_eq!(alertes.len(), 1);
        assert_eq!(alertes[0].montant_constate, 6_500_000.0);
        assert_eq!(alertes[0].severite, "a_verifier");
    }

    #[test]
    fn regle_cumul_jour_declenche_sur_plusieurs_petites_operations() {
        let state = ReglesState::in_memory().expect("base règles");
        state
            .creer(
                RegleLocaleInput {
                    libelle: "Cumul journalier interne".to_string(),
                    champ: "cumul_periode".to_string(),
                    comparateur: "superieur_egal".to_string(),
                    valeur: 1_000_000.0,
                    valeur_max: None,
                    periode: "jour_calendaire".to_string(),
                    periode_heures: None,
                    severite: "grave".to_string(),
                    motif: "Politique interne de vigilance renforcée sur le fractionnement.".to_string(),
                },
                "KOSSOU A.",
            )
            .expect("création");

        let transactions = vec![
            tx("cl-2", "ADJOVI Marie", "2026-09-10T08:00:00", 400_000.0),
            tx("cl-2", "ADJOVI Marie", "2026-09-10T11:00:00", 350_000.0),
            tx("cl-2", "ADJOVI Marie", "2026-09-10T16:00:00", 300_000.0),
            tx("cl-2", "ADJOVI Marie", "2026-09-11T08:00:00", 100_000.0),
        ];
        let signales = state.evaluer(&transactions).expect("évaluation");
        assert_eq!(signales, 1, "seul le 10/09 cumule >= 1 000 000 FCFA");
    }

    #[test]
    fn regle_glissante_ne_declenche_quune_fois_par_franchissement() {
        let state = ReglesState::in_memory().expect("base règles");
        state
            .creer(
                RegleLocaleInput {
                    libelle: "Cumul 24h glissant".to_string(),
                    champ: "cumul_periode".to_string(),
                    comparateur: "superieur".to_string(),
                    valeur: 2_000_000.0,
                    valeur_max: None,
                    periode: "heures_glissantes".to_string(),
                    periode_heures: Some(24),
                    severite: "a_verifier".to_string(),
                    motif: "Politique interne, cumul mobile.".to_string(),
                },
                "KOSSOU A.",
            )
            .expect("création");

        let transactions = vec![
            tx("cl-3", "SOGLO Bernard", "2026-09-10T08:00:00", 900_000.0),
            tx("cl-3", "SOGLO Bernard", "2026-09-10T12:00:00", 900_000.0),
            // Franchit ici (2 700 000 > 2 000 000) : une seule alerte attendue.
            tx("cl-3", "SOGLO Bernard", "2026-09-10T18:00:00", 900_000.0),
            // Toujours au dessus mais ne "fait" pas franchir : pas de nouvelle alerte.
            tx("cl-3", "SOGLO Bernard", "2026-09-11T07:00:00", 100_000.0),
        ];
        let signales = state.evaluer(&transactions).expect("évaluation");
        assert_eq!(signales, 1);
    }
}
