use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

use crate::identity::{
    depouiller_accents, rapprocher_noms, ModuleSourceAval, SignalModuleAval, TypeSignalAval,
};

// Module PPE : chemin B (détection par la fonction déclarée) et propagation
// familiale (art. 2 pt 41 j) de la loi 2024-01). Porté depuis l'audit du
// 18/09/2026 du prototype `IdentificationPPE_Sanction/`
// (chemin_b.py, propagation_familiale.py, orchestration.py).
//
// Règle non négociable, distincte du module sanctions : une PPE ne bloque
// JAMAIS (art. 29). Elle déclenche un circuit d'autorisation hiérarchique
// (statut_validation), l'établissement de l'origine du patrimoine, une
// surveillance renforcée, et une réévaluation à 3 ans. Confondre ceci avec
// une correspondance de sanctions serait la faute la plus grave du
// dispositif : bloquer un ministre parce qu'il est ministre. Voir
// project_decisions_tranchees (mémoire) pour le bug trouvé dans le prototype
// et corrigé ici dès la conception.
//
// Cette base partage son fichier SQLite avec le module identité
// (`client_identities` est lu par les deux) mais gère ses propres tables
// (`fonction_ppe_reference`, `ppe_statuts`) via sa propre connexion.

const PPE_SCHEMA: &str = include_str!("../migrations/006_ppe_schema.sql");
const PPE_SEED: &str = include_str!("../migrations/007_ppe_seed.sql");
/// 007_ppe_seed.sql réunit deux parties de nature différente : le
/// référentiel des fonctions PPE (toujours chargé) puis des clients fictifs
/// (chargés seulement si la démonstration est active). Le fichier n'est pas
/// scindé, pour ne pas dupliquer le référentiel ni renuméroter les
/// migrations : il est découpé ici sur le commentaire qui ouvre la partie
/// démonstration. Un test garantit que ce marqueur reste présent.
const MARQUEUR_DEMO_PPE: &str = "-- Clients de démonstration";

const SEUIL_COMPOSANT: f64 = 0.85; // garde-fou : tous les composants du nom le plus court doivent s'apparier
const SEUIL_FORT_MIN: f64 = 0.97;
const SEUIL_FORT_GLOBAL: f64 = 0.90;
const ANS_REEVALUATION: i32 = 3;
/// Années : en deçà, la filiation déclarée n'est pas plausible (probable homonyme).
const ECART_AGE_PARENT_MIN: i32 = 15;

// --- Normalisation de libellé (profession, employeur) -----------------------
// Distincte de la normalisation des noms de identity.rs : mots-outils retirés,
// abréviations développées, formes féminines ramenées au masculin. Jamais
// appliquée à un nom de personne.

const MOTS_OUTILS: &[&str] = &[
    "de", "du", "des", "d", "le", "la", "les", "l", "et", "en", "au", "aux", "a", "pour", "par",
    "sur", "chez", "un", "une", "the", "of",
];

fn abreviation(mot: &str) -> Option<&'static str> {
    Some(match mot {
        "min" | "mre" => "ministere",
        "dg" => "directeur general",
        "dga" => "directeur general adjoint",
        "sg" => "secretaire general",
        "sga" => "secretaire general adjoint",
        "pdg" => "president directeur general",
        "dir" => "directeur",
        "sec" => "secretaire",
        "gal" | "gen" => "general",
        "adj" => "adjoint",
        "rep" => "republique",
        "nat" => "nationale",
        "an" => "assemblee nationale",
        "pr" => "president",
        "amb" => "ambassadeur",
        "col" => "colonel",
        "lt" => "lieutenant",
        "cdt" => "commandant",
        "ste" | "soc" => "societe",
        "ets" => "etablissement",
        "ent" => "entreprise",
        _ => return None,
    })
}

fn feminin_vers_masculin(mot: &str) -> &str {
    match mot {
        "deputee" => "depute",
        "senatrice" => "senateur",
        "directrice" => "directeur",
        "ambassadrice" => "ambassadeur",
        "conseillere" => "conseiller",
        "presidente" => "president",
        "administratrice" => "administrateur",
        "tresoriere" => "tresorier",
        "generale" => "general",
        "colonelle" => "colonel",
        "consule" => "consul",
        "gouvernante" => "gouverneur",
        "procureure" => "procureur",
        "magistrate" => "magistrat",
        "deleguee" => "delegue",
        "adjointe" => "adjoint",
        "chargee" => "charge",
        autre => autre,
    }
}

/// Découpe un libellé (profession, employeur) en jetons normalisés.
/// « Ministère de l'Économie et des Finances » -> {ministere, economie, finances}
fn jetons_libelle(texte: Option<&str>) -> HashSet<String> {
    let Some(texte) = texte else {
        return HashSet::new();
    };
    let sans_accents: String = texte.chars().map(depouiller_accents).collect();
    let mut nettoye = String::with_capacity(sans_accents.len());
    for c in sans_accents.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            nettoye.push(c);
        } else {
            nettoye.push(' ');
        }
    }

    let mut jetons = HashSet::new();
    for mot in nettoye.split_whitespace() {
        if MOTS_OUTILS.contains(&mot) {
            continue;
        }
        let developpe = abreviation(mot).unwrap_or(mot);
        for part in developpe.split_whitespace() {
            if MOTS_OUTILS.contains(&part) {
                continue;
            }
            jetons.insert(feminin_vers_masculin(part).to_string());
        }
    }
    jetons
}

/// Un motif correspond si TOUS ses jetons sont présents dans le libellé
/// déclaré. « secretaire general » ne correspond donc pas à « secretaire »
/// seul — une secrétaire de ministère n'est pas une PPE.
fn motif_present(motif: &str, jetons: &HashSet<String>) -> bool {
    let jetons_motif: Vec<&str> = motif.split_whitespace().collect();
    !jetons_motif.is_empty() && jetons_motif.iter().all(|j| jetons.contains(*j))
}

fn premier_motif_correspondant<'a>(
    motifs: Option<&'a str>,
    jetons: &HashSet<String>,
) -> Option<&'a str> {
    motifs?
        .split('|')
        .map(str::trim)
        .find(|motif| !motif.is_empty() && motif_present(motif, jetons))
}

// --- Chemin B : détection par la fonction déclarée --------------------------

struct FonctionReference {
    id: i64,
    motifs_fonction: String,
    motifs_organisme: Option<String>,
    exige_organisme: bool,
    categorie: String,
    intitule_categorie: String,
    reference_legale: String,
}

struct DetectionFonction {
    categorie: String,
    fonction_ref_id: i64,
    motif: String,
    reference_legale: String,
}

/// Analyse une profession et un employeur déclarés. Les deux libellés sont
/// fusionnés en un seul ensemble de jetons : sur les formulaires réels,
/// l'information passe indifféremment de l'un à l'autre.
fn detecter_fonction(
    connection: &Connection,
    profession: Option<&str>,
    employeur: Option<&str>,
) -> Result<Option<DetectionFonction>, String> {
    let mut jetons = jetons_libelle(profession);
    jetons.extend(jetons_libelle(employeur));
    if jetons.is_empty() {
        return Ok(None);
    }

    let mut statement = connection
        .prepare(
            "SELECT id, motifs_fonction, motifs_organisme, exige_organisme,
                    categorie, intitule_categorie, reference_legale
               FROM fonction_ppe_reference
              WHERE actif = 1
              ORDER BY id",
        )
        .map_err(db_error)?;
    let references = statement
        .query_map([], |row| {
            Ok(FonctionReference {
                id: row.get(0)?,
                motifs_fonction: row.get(1)?,
                motifs_organisme: row.get(2)?,
                exige_organisme: row.get::<_, i64>(3)? == 1,
                categorie: row.get(4)?,
                intitule_categorie: row.get(5)?,
                reference_legale: row.get(6)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    for reference in &references {
        let Some(motif_fonction) =
            premier_motif_correspondant(Some(&reference.motifs_fonction), &jetons)
        else {
            continue;
        };

        let motif = if reference.exige_organisme {
            let Some(motif_organisme) =
                premier_motif_correspondant(reference.motifs_organisme.as_deref(), &jetons)
            else {
                // Fonction reconnue mais organisme non qualifiant : un
                // directeur général de société privée n'est pas une PPE.
                continue;
            };
            format!(
                "Fonction déclarée « {motif_fonction} » au sein de « {motif_organisme} » — {}",
                reference.intitule_categorie
            )
        } else {
            format!(
                "Fonction déclarée « {motif_fonction} » — {}",
                reference.intitule_categorie
            )
        };

        return Ok(Some(DetectionFonction {
            categorie: reference.categorie.clone(),
            fonction_ref_id: reference.id,
            motif,
            reference_legale: reference.reference_legale.clone(),
        }));
    }

    Ok(None)
}

// --- Client léger pour la propagation familiale ------------------------------

#[derive(Debug, Clone)]
struct ClientPpe {
    id: String,
    coopec_id: String,
    nom: String,
    prenoms: String,
    date_naissance: Option<String>,
    profession: Option<String>,
    employeur: Option<String>,
    pere: Option<String>,
    mere: Option<String>,
    conjoint: Option<String>,
}

impl ClientPpe {
    fn nom_complet(&self) -> String {
        format!("{} {}", self.nom, self.prenoms)
    }
}

fn fetch_clients(connection: &Connection) -> Result<Vec<ClientPpe>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, coopec_id, nom, prenoms, date_naissance,
                    profession, employeur, pere, mere, conjoint
               FROM client_identities
              WHERE status = 'active'
              ORDER BY id",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok(ClientPpe {
                id: row.get(0)?,
                coopec_id: row.get(1)?,
                nom: row.get(2)?,
                prenoms: row.get(3)?,
                date_naissance: row.get(4)?,
                profession: row.get(5)?,
                employeur: row.get(6)?,
                pere: row.get(7)?,
                mere: row.get(8)?,
                conjoint: row.get(9)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

struct Titulaire {
    id: String,
    coopec_id: String,
    nom_complet: String,
    categorie: String,
    date_naissance: Option<String>,
    pere: Option<String>,
    mere: Option<String>,
    conjoint: Option<String>,
}

/// Les PPE titulaires (catégories i à ix, chemin B uniquement) — seules elles
/// peuvent propager. Un seul saut : on ne propage jamais depuis quelqu'un qui
/// est lui-même PPE par famille, sans quoi le cousin du beau-frère d'un
/// ministre deviendrait PPE.
fn titulaires(connection: &Connection) -> Result<Vec<Titulaire>, String> {
    let mut statement = connection
        .prepare(
            "SELECT c.id, c.coopec_id, c.nom, c.prenoms, s.categorie, c.date_naissance,
                    c.pere, c.mere, c.conjoint
               FROM ppe_statuts s
               JOIN client_identities c ON c.id = s.client_identity_id
              WHERE s.est_ppe = 1 AND s.chemin_detection = 'fonction_declaree'",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map([], |row| {
            let nom: String = row.get(2)?;
            let prenoms: String = row.get(3)?;
            Ok(Titulaire {
                id: row.get(0)?,
                coopec_id: row.get(1)?,
                nom_complet: format!("{nom} {prenoms}"),
                categorie: row.get(4)?,
                date_naissance: row.get(5)?,
                pere: row.get(6)?,
                mere: row.get(7)?,
                conjoint: row.get(8)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

struct DetectionFamille {
    rang: u8, // 2 = conjoint, 3 = parent déclaré du client, 4 = ascendant du PPE, 5 = fratrie
    lien: &'static str,
    titulaire_id: String,
    titulaire_categorie: String,
    forte: bool,
    motif: String,
    reference_legale: String,
    score: f64,
}

fn ecart_age(date_ainee: Option<&str>, date_cadette: Option<&str>) -> Option<i32> {
    let a = date_ainee?.get(0..4)?.parse::<i32>().ok()?;
    let b = date_cadette?.get(0..4)?.parse::<i32>().ok()?;
    Some(b - a)
}

/// Cherche, pour un client, si un lien familial déclaré (père/mère/conjoint)
/// correspond à un PPE titulaire (rang 3), ou si le client lui-même est le
/// père/mère/conjoint déclaré par un PPE titulaire (rang 4, garde-fou d'âge
/// pour un parent), ou s'il partage un parent déclaré avec un titulaire
/// (rang 5, fratrie ou demi-fratrie selon qu'un ou deux parents concordent).
fn detecter_famille(client: &ClientPpe, titulaires: &[Titulaire]) -> Option<DetectionFamille> {
    let nom_client = client.nom_complet();
    let mut trouvees: Vec<DetectionFamille> = Vec::new();

    for titulaire in titulaires {
        if titulaire.id == client.id || titulaire.coopec_id != client.coopec_id {
            continue;
        }

        // Rang 3 : le client déclare ce titulaire comme père, mère ou conjoint.
        for (champ, lien) in [
            (client.pere.as_deref(), "pere"),
            (client.mere.as_deref(), "mere"),
            (client.conjoint.as_deref(), "conjoint"),
        ] {
            let Some(nom_declare) = champ.map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let (score, score_min) = rapprocher_noms(nom_declare, &titulaire.nom_complet);
            if score_min < SEUIL_COMPOSANT {
                continue;
            }
            let forte = score_min >= SEUIL_FORT_MIN && score >= SEUIL_FORT_GLOBAL;
            trouvees.push(DetectionFamille {
                rang: if lien == "conjoint" { 2 } else { 3 },
                lien,
                titulaire_id: titulaire.id.clone(),
                titulaire_categorie: titulaire.categorie.clone(),
                forte,
                motif: format!(
                    "{} déclaré « {nom_declare} » rapproché de la PPE « {} » — correspondance {} (score {score:.2}, composant le plus faible {score_min:.2})",
                    libelle_lien(lien), titulaire.nom_complet, if forte { "forte" } else { "à examiner" }
                ),
                reference_legale: "Loi 2024-01 art. 2 pt 41 j) ; Loi uniforme art. 2 pt 50 a) x".to_string(),
                score: score_min,
            });
        }

        // Rang 4 : le titulaire a déclaré CE client comme père, mère ou conjoint.
        for (champ, lien, age_gardee) in [
            (titulaire.pere.as_deref(), "pere_de_ppe", true),
            (titulaire.mere.as_deref(), "mere_de_ppe", true),
            (titulaire.conjoint.as_deref(), "conjoint_de_ppe", false),
        ] {
            let (Some(nom_declare), true) = (
                champ.map(str::trim).filter(|s| !s.is_empty()),
                age_gardee || champ.is_some(),
            ) else {
                continue;
            };
            let (score, score_min) = rapprocher_noms(&nom_client, nom_declare);
            if score_min < SEUIL_COMPOSANT {
                continue;
            }
            let ecart = if age_gardee {
                ecart_age(
                    client.date_naissance.as_deref(),
                    titulaire.date_naissance.as_deref(),
                )
            } else {
                None
            };
            if age_gardee && ecart.is_some_and(|e| e < ECART_AGE_PARENT_MIN) {
                // Un « père » plus jeune que sa fille, ou trop peu son aîné : un homonyme, pas un parent.
                continue;
            }
            let forte = score_min >= SEUIL_FORT_MIN
                && (!age_gardee || ecart.is_some_and(|e| e >= ECART_AGE_PARENT_MIN));
            trouvees.push(DetectionFamille {
                rang: if lien == "conjoint_de_ppe" { 2 } else { 4 },
                lien,
                titulaire_id: titulaire.id.clone(),
                titulaire_categorie: titulaire.categorie.clone(),
                forte,
                motif: format!(
                    "Identifié comme {} de la PPE « {} », déclaré « {nom_declare} » sur son formulaire — correspondance {} (score {score:.2}, composant le plus faible {score_min:.2}{})",
                    libelle_role_ascendant(lien), titulaire.nom_complet,
                    if forte { "forte" } else { "à examiner" },
                    ecart.map(|e| format!(", écart d'âge {e} ans")).unwrap_or_default(),
                ),
                reference_legale: "Loi 2024-01 art. 2 pt 41 j) ; Loi uniforme art. 2 pt 50 a) x".to_string(),
                score: score_min,
            });
        }

        // Rang 5 : fratrie — parents déclarés en commun.
        let mut parents_communs: Vec<&str> = Vec::new();
        let mut score_min_fratrie = f64::INFINITY;
        for (a, b, libelle) in [
            (client.pere.as_deref(), titulaire.pere.as_deref(), "père"),
            (client.mere.as_deref(), titulaire.mere.as_deref(), "mère"),
        ] {
            let (Some(a), Some(b)) = (
                a.map(str::trim).filter(|s| !s.is_empty()),
                b.map(str::trim).filter(|s| !s.is_empty()),
            ) else {
                continue;
            };
            let (_, score_min) = rapprocher_noms(a, b);
            if score_min >= SEUIL_COMPOSANT {
                parents_communs.push(libelle);
                score_min_fratrie = score_min_fratrie.min(score_min);
            }
        }
        if !parents_communs.is_empty() {
            let germaine = parents_communs.len() == 2;
            // Une fratrie n'est jamais « forte » sur un seul parent : le
            // risque de coïncidence est trop élevé pour un patronyme courant.
            let forte = germaine && score_min_fratrie >= SEUIL_FORT_MIN;
            trouvees.push(DetectionFamille {
                rang: 5,
                lien: if germaine { "fratrie" } else { "demi_fratrie" },
                titulaire_id: titulaire.id.clone(),
                titulaire_categorie: titulaire.categorie.clone(),
                forte,
                motif: format!(
                    "{} de la PPE « {} » — {} en commun. Correspondance {} (composant le plus faible {score_min_fratrie:.2})",
                    if germaine { "Frère ou soeur germain(e)" } else { "Demi-frère ou demi-soeur" },
                    titulaire.nom_complet,
                    parents_communs.join(" et "),
                    if forte { "forte" } else { "à examiner" },
                ),
                reference_legale: "Loi 2024-01 art. 2 pt 41 j) iii) « les autres parents » ; Loi uniforme art. 2 pt 50 a) x".to_string(),
                score: score_min_fratrie,
            });
        }
    }

    // Le rang le plus faible l'emporte (3 bat 5) ; à rang égal, une
    // correspondance forte bat une correspondance à examiner, puis le score.
    trouvees.into_iter().min_by(|a, b| {
        (a.rang, !a.forte, -a.score)
            .partial_cmp(&(b.rang, !b.forte, -b.score))
            .unwrap()
    })
}

fn libelle_lien(lien: &str) -> &'static str {
    match lien {
        "pere" => "Père",
        "mere" => "Mère",
        "conjoint" => "Conjoint(e)",
        _ => "Lien",
    }
}

fn libelle_role_ascendant(lien: &str) -> &'static str {
    match lien {
        "pere_de_ppe" => "père",
        "mere_de_ppe" => "mère",
        "conjoint_de_ppe" => "conjoint(e)",
        _ => "proche",
    }
}

// --- Vue exposée au frontend --------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PpeStatutView {
    pub id: String,
    pub client_identity_id: String,
    pub client_nom_complet: String,
    pub categorie: String,
    pub type_ppe: String,
    pub chemin_detection: String,
    pub motif: String,
    pub reference_legale: Option<String>,
    pub statut_validation: String,
    pub valide_par: Option<String>,
    pub date_validation: Option<String>,
    pub motif_decision: Option<String>,
    pub origine_patrimoine: Option<String>,
    pub origine_fonds: Option<String>,
    pub date_detection: String,
    pub date_reevaluation: String,
}

// --- État partagé et opérations ----------------------------------------------

pub struct PpeState {
    connection: Mutex<Connection>,
}

impl PpeState {
    /// `donnees_demo` : rejoue les clients fictifs de 007_ppe_seed.sql. Le
    /// référentiel des fonctions PPE est toujours chargé. Voir
    /// `crate::demo_mode::donnees_demo_actives`.
    pub fn open(path: &Path, donnees_demo: bool) -> Result<Self, String> {
        let connection = crate::base::ouvrir(path).map_err(db_error)?;
        initialize(&connection, donnees_demo)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    #[cfg(test)]
    fn in_memory() -> Result<Self, String> {
        let connection = Connection::open_in_memory().map_err(db_error)?;
        // En mémoire, ce module a besoin des tables client_identities et
        // coopecs posées par le schéma identité, en plus des siennes.
        connection
            .execute_batch(include_str!(
                "../migrations/004_identity_matching_schema.sql"
            ))
            .map_err(db_error)?;
        connection
            .execute_batch(include_str!("../migrations/005_identity_matching_seed.sql"))
            .map_err(db_error)?;
        initialize(&connection, true)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub fn detect(&self) -> Result<usize, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        detect_inner(&connection)
    }

    pub fn list(&self, coopec_id: Option<&str>) -> Result<Vec<PpeStatutView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        list_inner(&connection, coopec_id)
    }

    pub fn approuver(
        &self,
        id: &str,
        valide_par: &str,
        origine_patrimoine: &str,
        origine_fonds: &str,
    ) -> Result<(), String> {
        if origine_patrimoine.trim().is_empty() {
            return Err(
                "L'origine du patrimoine est obligatoire pour approuver une PPE (loi 2024-01, art. 29 c)."
                    .to_string(),
            );
        }
        if origine_fonds.trim().is_empty() {
            return Err(
                "L'origine des fonds est obligatoire pour approuver une PPE (loi 2024-01, art. 29 c)."
                    .to_string(),
            );
        }
        let connection = self.connection.lock().map_err(lock_error)?;
        let affected = connection
            .execute(
                "UPDATE ppe_statuts
                 SET statut_validation = 'approuve_direction', valide_par = ?2,
                     date_validation = CURRENT_TIMESTAMP, origine_patrimoine = ?3,
                     origine_fonds = ?4,
                     motif_decision = 'Autorisation de la haute direction après revue'
                 WHERE id = ?1 AND statut_validation = 'a_valider'",
                params![
                    id,
                    valide_par,
                    origine_patrimoine.trim(),
                    origine_fonds.trim()
                ],
            )
            .map_err(db_error)?;
        if affected == 0 {
            return Err(deja_tranche_ou_inconnu(&connection, id)?);
        }
        connection
            .execute(
                "INSERT INTO ppe_decision_log (ppe_statut_id, decision, motif, acteur)
                 VALUES (?1, 'approuve_direction', ?2, ?3)",
                params![
                    id,
                    "Autorisation après vérification de l'origine du patrimoine et des fonds",
                    valide_par
                ],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn rejeter(&self, id: &str, valide_par: &str, motif: &str) -> Result<(), String> {
        if motif.trim().len() < 8 {
            return Err("Le motif de rejet doit comporter au moins 8 caractères".to_string());
        }
        let connection = self.connection.lock().map_err(lock_error)?;
        let affected = connection
            .execute(
                "UPDATE ppe_statuts
                 SET statut_validation = 'rejete', valide_par = ?2,
                     date_validation = CURRENT_TIMESTAMP, motif_decision = ?3
                 WHERE id = ?1 AND statut_validation = 'a_valider'",
                params![id, valide_par, motif.trim()],
            )
            .map_err(db_error)?;
        if affected == 0 {
            return Err(deja_tranche_ou_inconnu(&connection, id)?);
        }
        connection
            .execute(
                "INSERT INTO ppe_decision_log (ppe_statut_id, decision, motif, acteur)
                 VALUES (?1, 'rejete', ?2, ?3)",
                params![id, motif.trim(), valide_par],
            )
            .map_err(db_error)?;
        Ok(())
    }

    /// Une correspondance confirmée avec une liste PPE rejoint le même
    /// circuit de validation que les détections par fonction ou par lien.
    /// Elle ne devient donc jamais un signal de gel.
    pub fn enregistrer_correspondance_liste(
        &self,
        client_identity_id: &str,
        motif: &str,
        reference_legale: Option<&str>,
    ) -> Result<(), String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        upsert_statut(
            &connection,
            NouveauStatut {
                client_id: client_identity_id,
                est_ppe: true,
                categorie: Some("liste"),
                type_ppe: "nationale",
                chemin_detection: Some("liste_ppe"),
                fonction_ref_id: None,
                lien_familial: None,
                client_identity_liee_id: None,
                score_rapprochement: None,
                motif,
                reference_legale,
            },
        )
    }

    /// Statuts approuvés par la haute direction, mis en forme dans le
    /// vocabulaire `RetourModuleAvalDto` attendu par `identification-module`.
    /// Toujours SURVEILLANCE, jamais BLOQUANT (art. 29) : voir identity.rs,
    /// section « Pont vers le contrat des modules avals ».
    pub fn signaux_module_aval(&self) -> Result<Vec<SignalModuleAval>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let sql = "SELECT s.motif, s.reference_legale, s.date_validation, s.valide_par,
                          c.npi, c.numero_piece, c.id
                     FROM ppe_statuts s
                     JOIN client_identities c ON c.id = s.client_identity_id
                    WHERE s.statut_validation = 'approuve_direction'";
        let mut statement = connection.prepare(sql).map_err(db_error)?;
        let signaux = statement
            .query_map([], |row| {
                let motif: String = row.get(0)?;
                let reference_legale: Option<String> = row.get(1)?;
                let date_validation: String = row.get(2)?;
                let valide_par: Option<String> = row.get(3)?;
                let npi: Option<String> = row.get(4)?;
                let numero_piece: Option<String> = row.get(5)?;
                let id: String = row.get(6)?;
                Ok(SignalModuleAval {
                    identifiant_dossier: npi
                        .filter(|s| !s.trim().is_empty())
                        .or_else(|| numero_piece.filter(|s| !s.trim().is_empty()))
                        .unwrap_or(id),
                    module_source: ModuleSourceAval::Ppe,
                    type_signal: TypeSignalAval::Surveillance,
                    motif: serde_json::json!({
                        "motif": motif,
                        "referenceLegale": reference_legale,
                        "valideParHauteDirection": valide_par,
                    }),
                    horodatage: format!("{}Z", date_validation.replace(' ', "T")),
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok(signaux)
    }
}

fn deja_tranche_ou_inconnu(connection: &Connection, id: &str) -> Result<String, String> {
    let statut: Option<String> = connection
        .query_row(
            "SELECT statut_validation FROM ppe_statuts WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)?;
    match statut {
        Some(existant) if existant != "a_valider" => Ok(format!(
            "Ce statut PPE a déjà été tranché ({existant}) ; la décision est conservée et ne peut plus être modifiée."
        )),
        _ => Ok(format!("Identifiant inconnu : {id}")),
    }
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Erreur SQLite PPE : {error}")
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> String {
    "La base PPE est indisponible".to_string()
}

/// Sépare 007_ppe_seed.sql en (référentiel des fonctions PPE, clients de
/// démonstration).
fn decouper_seed_ppe() -> Result<(&'static str, &'static str), String> {
    PPE_SEED
        .find(MARQUEUR_DEMO_PPE)
        .map(|position| PPE_SEED.split_at(position))
        .ok_or_else(|| {
            "Seed PPE : partie démonstration introuvable dans 007_ppe_seed.sql".to_string()
        })
}

fn initialize(connection: &Connection, donnees_demo: bool) -> Result<(), String> {
    connection.execute_batch(PPE_SCHEMA).map_err(db_error)?;
    migrate_ppe_statuts_check(connection)?;
    ensure_ppe_column(connection, "type_ppe", "TEXT NOT NULL DEFAULT 'nationale'")?;
    ensure_ppe_column(connection, "origine_fonds", "TEXT")?;
    ensure_ppe_column(connection, "motif_decision", "TEXT")?;
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS ppe_decision_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            ppe_statut_id TEXT NOT NULL REFERENCES ppe_statuts(id),
            decision TEXT NOT NULL CHECK (decision IN ('approuve_direction','rejete')),
            motif TEXT NOT NULL,
            acteur TEXT NOT NULL,
            decide_le TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );
         CREATE INDEX IF NOT EXISTS idx_ppe_decision_log_statut
            ON ppe_decision_log (ppe_statut_id, decide_le);",
        )
        .map_err(db_error)?;
    // Toutes les lignes du jeu local utilisent INSERT OR IGNORE. Le rejouer
    // répare aussi une ancienne initialisation interrompue après le
    // référentiel mais avant les clients de démonstration. Le référentiel
    // est toujours chargé ; les clients fictifs seulement en démonstration.
    let (referentiel, clients_demo) = decouper_seed_ppe()?;
    connection.execute_batch(referentiel).map_err(db_error)?;
    if donnees_demo {
        connection.execute_batch(clients_demo).map_err(db_error)?;
    }
    Ok(())
}

fn migrate_ppe_statuts_check(connection: &Connection) -> Result<(), String> {
    let create_sql: Option<String> = connection
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'ppe_statuts'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)?;
    if create_sql
        .as_deref()
        .is_some_and(|sql| sql.contains("'liste_ppe'"))
    {
        return Ok(());
    }

    connection
        .execute_batch(
            "PRAGMA foreign_keys = OFF;
             CREATE TABLE ppe_statuts_v2 (
                id TEXT PRIMARY KEY,
                client_identity_id TEXT NOT NULL UNIQUE REFERENCES client_identities(id),
                est_ppe INTEGER NOT NULL DEFAULT 0,
                categorie TEXT,
                type_ppe TEXT NOT NULL DEFAULT 'nationale'
                    CHECK (type_ppe IN ('nationale','etrangere','organisation_internationale')),
                chemin_detection TEXT CHECK (chemin_detection IN (
                    'fonction_declaree','liste_ppe','famille_parent','famille_ascendant',
                    'famille_fratrie','associe_verifie','designation_interne'
                )),
                fonction_ref_id INTEGER REFERENCES fonction_ppe_reference(id),
                lien_familial TEXT,
                client_identity_liee_id TEXT REFERENCES client_identities(id),
                score_rapprochement REAL,
                motif TEXT NOT NULL,
                reference_legale TEXT,
                statut_validation TEXT NOT NULL DEFAULT 'a_valider'
                    CHECK (statut_validation IN ('a_valider','approuve_direction','rejete')),
                valide_par TEXT,
                date_validation TEXT,
                motif_decision TEXT,
                origine_patrimoine TEXT,
                origine_fonds TEXT,
                date_detection TEXT NOT NULL,
                date_reevaluation TEXT NOT NULL
             );
             INSERT INTO ppe_statuts_v2 (
                id, client_identity_id, est_ppe, categorie, type_ppe,
                chemin_detection, fonction_ref_id, lien_familial,
                client_identity_liee_id, score_rapprochement, motif,
                reference_legale, statut_validation, valide_par,
                date_validation, origine_patrimoine, date_detection,
                date_reevaluation
             )
             SELECT id, client_identity_id, est_ppe, categorie, 'nationale',
                    chemin_detection, fonction_ref_id, lien_familial,
                    client_identity_liee_id, score_rapprochement, motif,
                    reference_legale, statut_validation, valide_par,
                    date_validation, origine_patrimoine, date_detection,
                    date_reevaluation
               FROM ppe_statuts;
             DROP TABLE ppe_statuts;
             ALTER TABLE ppe_statuts_v2 RENAME TO ppe_statuts;
             CREATE INDEX IF NOT EXISTS idx_ppe_statuts_validation
                 ON ppe_statuts (statut_validation);
             CREATE INDEX IF NOT EXISTS idx_ppe_statuts_reevaluation
                 ON ppe_statuts (date_reevaluation);
             PRAGMA foreign_keys = ON;",
        )
        .map_err(db_error)
}

fn ensure_ppe_column(
    connection: &Connection,
    column: &str,
    definition: &str,
) -> Result<(), String> {
    let mut statement = connection
        .prepare("PRAGMA table_info(ppe_statuts)")
        .map_err(db_error)?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    if !columns.iter().any(|existing| existing == column) {
        connection
            .execute_batch(&format!(
                "ALTER TABLE ppe_statuts ADD COLUMN {column} {definition};"
            ))
            .map_err(db_error)?;
    }
    Ok(())
}

struct NouveauStatut<'a> {
    client_id: &'a str,
    est_ppe: bool,
    categorie: Option<&'a str>,
    type_ppe: &'a str,
    chemin_detection: Option<&'a str>,
    fonction_ref_id: Option<i64>,
    lien_familial: Option<&'a str>,
    client_identity_liee_id: Option<&'a str>,
    score_rapprochement: Option<f64>,
    motif: &'a str,
    reference_legale: Option<&'a str>,
}

fn upsert_statut(connection: &Connection, statut: NouveauStatut<'_>) -> Result<(), String> {
    let id = format!("ppe_{}", statut.client_id);
    let reevaluation_dans = format!("+{ANS_REEVALUATION} years");
    connection
        .execute(
            "INSERT INTO ppe_statuts (
                id, client_identity_id, est_ppe, categorie, type_ppe, chemin_detection, fonction_ref_id,
                lien_familial, client_identity_liee_id, score_rapprochement,
                motif, reference_legale, date_detection, date_reevaluation
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                     CURRENT_TIMESTAMP, datetime(CURRENT_TIMESTAMP, ?13))
             ON CONFLICT(client_identity_id) DO UPDATE SET
                est_ppe             = excluded.est_ppe,
                categorie           = excluded.categorie,
                type_ppe            = excluded.type_ppe,
                chemin_detection    = excluded.chemin_detection,
                fonction_ref_id     = excluded.fonction_ref_id,
                lien_familial       = excluded.lien_familial,
                client_identity_liee_id = excluded.client_identity_liee_id,
                score_rapprochement = excluded.score_rapprochement,
                motif               = excluded.motif,
                reference_legale    = excluded.reference_legale,
                date_detection      = excluded.date_detection,
                date_reevaluation   = excluded.date_reevaluation
             WHERE ppe_statuts.statut_validation = 'a_valider'",
            params![
                id,
                statut.client_id,
                statut.est_ppe as i64,
                statut.categorie,
                statut.type_ppe,
                statut.chemin_detection,
                statut.fonction_ref_id,
                statut.lien_familial,
                statut.client_identity_liee_id,
                statut.score_rapprochement,
                statut.motif,
                statut.reference_legale,
                reevaluation_dans,
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

fn detect_inner(connection: &Connection) -> Result<usize, String> {
    let clients = fetch_clients(connection)?;
    let mut signales = 0;

    // Passe 1 : chemin B établit les titulaires (fonction déclarée). Une
    // détection PPE titulaire ne dégrade jamais un statut déjà validé ou
    // rejeté (garde WHERE statut_validation = 'a_valider' dans upsert_statut,
    // combinée à ON CONFLICT qui ne s'applique qu'aux lignes déjà existantes ;
    // pour une ligne inexistante l'INSERT s'exécute normalement).
    for client in &clients {
        if let Some(detection) = detecter_fonction(
            connection,
            client.profession.as_deref(),
            client.employeur.as_deref(),
        )? {
            upsert_statut(
                connection,
                NouveauStatut {
                    client_id: &client.id,
                    est_ppe: true,
                    categorie: Some(&detection.categorie),
                    type_ppe: "nationale",
                    chemin_detection: Some("fonction_declaree"),
                    fonction_ref_id: Some(detection.fonction_ref_id),
                    lien_familial: None,
                    client_identity_liee_id: None,
                    score_rapprochement: None,
                    motif: &detection.motif,
                    reference_legale: Some(&detection.reference_legale),
                },
            )?;
            signales += 1;
        }
    }

    // Passe 2 : propagation familiale, seulement pour qui n'est pas déjà
    // titulaire par sa propre fonction (règle « ne jamais dégrader »).
    let titulaires_actuels = titulaires(connection)?;
    let ids_titulaires: HashSet<&str> = titulaires_actuels.iter().map(|t| t.id.as_str()).collect();

    for client in &clients {
        if ids_titulaires.contains(client.id.as_str()) {
            continue;
        }
        let Some(detection) = detecter_famille(client, &titulaires_actuels) else {
            continue;
        };
        let chemin = match detection.rang {
            2 if detection.lien == "conjoint_de_ppe" => "famille_ascendant",
            2 | 3 => "famille_parent",
            4 => "famille_ascendant",
            _ => "famille_fratrie",
        };
        let motif = format!(
            "{} (rang {} · PPE point {})",
            detection.motif, detection.rang, detection.titulaire_categorie
        );
        upsert_statut(
            connection,
            NouveauStatut {
                client_id: &client.id,
                est_ppe: true,
                categorie: Some("x"),
                type_ppe: "nationale",
                chemin_detection: Some(chemin),
                fonction_ref_id: None,
                lien_familial: Some(detection.lien),
                client_identity_liee_id: Some(&detection.titulaire_id),
                score_rapprochement: Some(detection.score),
                motif: &motif,
                reference_legale: Some(&detection.reference_legale),
            },
        )?;
        signales += 1;
    }

    Ok(signales)
}

fn list_inner(
    connection: &Connection,
    coopec_id: Option<&str>,
) -> Result<Vec<PpeStatutView>, String> {
    let sql = "SELECT s.id, s.client_identity_id, c.nom, c.prenoms, s.categorie,
                      s.type_ppe, s.chemin_detection, s.motif, s.reference_legale, s.statut_validation,
                      s.valide_par, s.date_validation, s.motif_decision,
                      s.origine_patrimoine, s.origine_fonds,
                      s.date_detection, s.date_reevaluation
                 FROM ppe_statuts s
                 JOIN client_identities c ON c.id = s.client_identity_id
                WHERE s.est_ppe = 1 AND (?1 IS NULL OR c.coopec_id = ?1)
                ORDER BY s.statut_validation <> 'a_valider', s.date_detection DESC";
    let mut statement = connection.prepare(sql).map_err(db_error)?;
    let rows = statement
        .query_map([coopec_id], |row| {
            let nom: String = row.get(2)?;
            let prenoms: String = row.get(3)?;
            Ok(PpeStatutView {
                id: row.get(0)?,
                client_identity_id: row.get(1)?,
                client_nom_complet: format!("{nom} {prenoms}"),
                categorie: row.get(4)?,
                type_ppe: row.get(5)?,
                chemin_detection: row.get(6)?,
                motif: row.get(7)?,
                reference_legale: row.get(8)?,
                statut_validation: row.get(9)?,
                valide_par: row.get(10)?,
                date_validation: row.get(11)?,
                motif_decision: row.get(12)?,
                origine_patrimoine: row.get(13)?,
                origine_fonds: row.get(14)?,
                date_detection: row.get(15)?,
                date_reevaluation: row.get(16)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conjoint_declare_dans_les_deux_sens() {
        let mut client = ClientPpe {
            id:"A".into(), coopec_id:"1".into(), nom:"KOSSOU".into(), prenoms:"Anne".into(),
            date_naissance:None, profession:None, employeur:None, pere:None, mere:None,
            conjoint:Some("HOUNSOU Paul".into()),
        };
        let mut titulaire = Titulaire {
            id:"B".into(), coopec_id:"1".into(), nom_complet:"HOUNSOU Paul".into(),
            categorie:"i".into(), date_naissance:None, pere:None, mere:None, conjoint:None,
        };
        assert_eq!(detecter_famille(&client, std::slice::from_ref(&titulaire)).unwrap().rang, 2);
        client.conjoint = None;
        titulaire.conjoint = Some(client.nom_complet());
        assert_eq!(detecter_famille(&client, &[titulaire]).unwrap().rang, 2);
    }

    #[test]
    fn chemin_b_reconnait_le_ministre_et_le_dg_qualifie() {
        let state = PpeState::in_memory().expect("base PPE");
        state.detect().expect("détection");
        let statuts = state.list(None).expect("liste");

        let ministre = statuts
            .iter()
            .find(|s| s.client_identity_id == "ci_hounsou")
            .expect("ministre détecté");
        assert_eq!(ministre.categorie, "i");
        assert_eq!(ministre.chemin_detection, "fonction_declaree");
        assert_eq!(ministre.statut_validation, "a_valider");

        let dg = statuts
            .iter()
            .find(|s| s.client_identity_id == "ci_dg_ministere")
            .expect("DG de ministère détecté");
        assert_eq!(dg.categorie, "iii");
    }

    #[test]
    fn chemin_b_rejette_le_dg_dentreprise_privee() {
        let state = PpeState::in_memory().expect("base PPE");
        state.detect().expect("détection");
        let statuts = state.list(None).expect("liste");
        assert!(
            !statuts
                .iter()
                .any(|s| s.client_identity_id == "ci_directeur_prive"),
            "un DG d'entreprise privée ne doit jamais être qualifié PPE"
        );
    }

    #[test]
    fn propagation_familiale_trouve_pere_enfant_et_fratrie() {
        let state = PpeState::in_memory().expect("base PPE");
        state.detect().expect("détection");
        let statuts = state.list(None).expect("liste");

        let fille = statuts
            .iter()
            .find(|s| s.client_identity_id == "ci_hounsou_fille")
            .expect("fille détectée");
        assert_eq!(fille.chemin_detection, "famille_parent");
        assert_eq!(fille.categorie, "x");

        let pere = statuts
            .iter()
            .find(|s| s.client_identity_id == "ci_hounsou_pere")
            .expect("père détecté");
        assert_eq!(pere.chemin_detection, "famille_ascendant");

        let soeur = statuts
            .iter()
            .find(|s| s.client_identity_id == "ci_hounsou_soeur")
            .expect("soeur détectée");
        assert_eq!(soeur.chemin_detection, "famille_fratrie");
    }

    #[test]
    fn approbation_exige_lorigine_du_patrimoine() {
        let state = PpeState::in_memory().expect("base PPE");
        state.detect().expect("détection");
        let statuts = state.list(None).expect("liste");
        let ministre = statuts
            .iter()
            .find(|s| s.client_identity_id == "ci_hounsou")
            .unwrap();

        let refus = state.approuver(&ministre.id, "KOSSOU A.", "   ", "Salaire");
        assert!(
            refus.is_err(),
            "l'origine du patrimoine est obligatoire (art. 29 c)"
        );

        state
            .approuver(
                &ministre.id,
                "KOSSOU A.",
                "Épargne constituée sur salaire",
                "Salaire de fonction publique, déclaré",
            )
            .expect("approbation acceptée");

        let apres = state.list(None).expect("liste après approbation");
        let ministre_approuve = apres.iter().find(|s| s.id == ministre.id).unwrap();
        assert_eq!(ministre_approuve.statut_validation, "approuve_direction");
    }

    #[test]
    fn signal_module_aval_est_toujours_surveillance_jamais_bloquant() {
        let state = PpeState::in_memory().expect("base PPE");
        state.detect().expect("détection");

        assert!(state
            .signaux_module_aval()
            .expect("signaux vides")
            .is_empty());

        let statuts = state.list(None).expect("liste");
        let ministre = statuts
            .iter()
            .find(|s| s.client_identity_id == "ci_hounsou")
            .unwrap();
        state
            .approuver(
                &ministre.id,
                "KOSSOU A.",
                "Épargne constituée sur salaire",
                "Salaire de fonction publique",
            )
            .expect("approbation");

        let signaux = state
            .signaux_module_aval()
            .expect("signaux après approbation");
        assert_eq!(signaux.len(), 1);
        assert!(matches!(signaux[0].module_source, ModuleSourceAval::Ppe));
        assert!(
            matches!(signaux[0].type_signal, TypeSignalAval::Surveillance),
            "une PPE ne doit jamais produire BLOQUANT (art. 29)"
        );
        assert_eq!(signaux[0].identifiant_dossier, "196802100511234");
    }

    /// Le découpage de 007_ppe_seed.sql doit laisser tout le référentiel d'un
    /// côté et tous les clients fictifs de l'autre.
    #[test]
    fn le_seed_ppe_se_decoupe_entre_referentiel_et_demonstration() {
        let (referentiel, clients_demo) = decouper_seed_ppe().expect("marqueur présent");
        assert!(referentiel.contains("fonction_ppe_reference"));
        assert!(!referentiel.contains("client_identities"));
        assert!(clients_demo.contains("client_identities"));
        assert!(!clients_demo.contains("fonction_ppe_reference"));
    }

    /// Installation de production (VIGIE_DONNEES_DEMO=0) : le référentiel des
    /// fonctions PPE est chargé, aucun client fictif n'est inséré.
    #[test]
    fn sans_demo_la_base_ppe_ne_garde_que_le_referentiel_des_fonctions() {
        let connection = Connection::open_in_memory().expect("connexion en mémoire");
        // Base identité telle qu'ouverte sans démo : schéma seul.
        connection
            .execute_batch(include_str!(
                "../migrations/004_identity_matching_schema.sql"
            ))
            .expect("schéma identité");
        initialize(&connection, false).expect("initialisation sans démo");

        let compter = |sql: &str| -> i64 {
            connection.query_row(sql, [], |row| row.get(0)).expect("comptage")
        };
        assert_eq!(compter("SELECT COUNT(*) FROM fonction_ppe_reference"), 11);
        assert_eq!(compter("SELECT COUNT(*) FROM client_identities"), 0);

        let state = PpeState {
            connection: Mutex::new(connection),
        };
        assert_eq!(state.detect().expect("détection sur base vide"), 0);
        assert!(state.list(None).expect("liste").is_empty());
    }
}
