// Liaison du moteur de profilage avec la base centrale : seule couture entre
// les deux, comme `passerelle_profilage.rs` pour l'import de fichiers.
//
//   base centrale --(clients, opérations)--> profilage --(alertes)--> file
//   commune, lue par le téléphone et par le poste.
//
// Un dossier de profilage par compte (identifiant `cen-<numéro>`), une alerte
// déposée par compte, dont les motifs sont ceux du moteur. Les alertes des
// règles locales de la Coopec ne sont pas déposées : elles sont propres au
// poste, et un seuil d'essai trop bas inonderait la file de tout le monde.

use crate::central::CentralState;
use crate::profilage::{AlerteProfilView, ClientImporte, ProfilageState, TransactionImportee};
use crate::reseaux::{self, Lien, Mandat, Nature, Noeud, Operation, ReseauDetecte, Titulaire};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

const PREFIXE: &str = "cen-";
/// Au-delà, les motifs les plus anciens ne sont pas repris.
const MAX_MOTIFS: usize = 10;

#[derive(Debug, Deserialize)]
struct Lot {
    clients: Vec<ClientCentral>,
    operations: Vec<OperationCentrale>,
    /// Procurations. Absentes d'une base dont les scripts datent d'avant la
    /// règle I02 : les graphes sont alors sans mandataires.
    #[serde(default)]
    mandats: Vec<MandatCentral>,
}

#[derive(Debug, Deserialize)]
struct MandatCentral {
    compte: String,
    personne: String,
    nom: String,
}

#[derive(Debug, Deserialize)]
struct ClientCentral {
    compte: String,
    nom: String,
    prenoms: String,
    morale: bool,
    ouverture: Option<String>,
    ville: Option<String>,
    profession: Option<String>,
    activite: Option<String>,
    revenu: Option<f64>,
    identifiant: Option<String>,
    /// Date de naissance (personnes physiques), pour le criblage des listes.
    #[serde(default)]
    naissance: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OperationCentrale {
    reference: String,
    compte: String,
    horodatage: String,
    canal: String,
    #[serde(rename = "type")]
    type_operation: String,
    /// `credit` ou `debit`. Absent d'une base dont les scripts datent d'avant
    /// la détection de réseaux : ses virements n'y sont alors pas examinés.
    sens: Option<String>,
    montant: f64,
    ville: Option<String>,
    contrepartie: Option<String>,
    pays: Option<String>,
}

/// Graphe joint à l'alerte : le téléphone n'a pas le moteur et l'affiche tel
/// quel. Le poste, lui, le recalcule à chaque ouverture.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Graphe {
    pub noeuds: Vec<Noeud>,
    pub liens: Vec<Lien>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AlerteADeposer {
    pub compte: String,
    pub gravite: String,
    pub categorie: String,
    pub motifs: Vec<String>,
    pub montant: f64,
    pub fondement: String,
    /// Toujours transmis, même vide : un réseau qui n'existe plus est retiré.
    pub reseau: Option<Graphe>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanSynchro {
    pub clients: usize,
    pub operations: usize,
    /// Comptes pour lesquels le moteur a au moins une alerte.
    pub alertes: usize,
    /// Réseaux de comptes parmi elles.
    pub reseaux: usize,
    pub nouvelles: u64,
    pub completees: u64,
    /// Correspondances avec les listes de sanctions (membres criblés).
    pub correspondances: usize,
}

/// Réseaux de comptes présents dans les opérations reçues.
fn chercher_reseaux(lot: &Lot) -> Vec<ReseauDetecte> {
    let titulaires: HashMap<String, Titulaire> = lot
        .clients
        .iter()
        .map(|c| {
            let nom = format!("{} {}", c.nom, c.prenoms).trim().to_string();
            (c.compte.clone(), Titulaire { nom, identifiant: c.identifiant.clone() })
        })
        .collect();
    let operations: Vec<Operation> = lot
        .operations
        .iter()
        .filter_map(|o| {
            let nature = match (o.type_operation.as_str(), o.sens.as_deref()) {
                ("depot", _) => Nature::Depot,
                ("retrait", _) => Nature::Retrait,
                (_, Some("credit")) => Nature::VirementRecu,
                (_, Some("debit")) => Nature::VirementEmis,
                _ => return None,
            };
            let le = NaiveDateTime::parse_from_str(&o.horodatage, "%Y-%m-%dT%H:%M:%S%.f").ok()?;
            Some(Operation { compte: o.compte.clone(), le, nature, montant: o.montant, contrepartie: o.contrepartie.clone() })
        })
        .collect();
    let mandats: Vec<Mandat> = lot
        .mandats
        .iter()
        .map(|m| Mandat { compte: m.compte.clone(), personne: m.personne.clone(), nom: m.nom.clone() })
        .collect();
    reseaux::detecter_avec_mandats(&operations, &titulaires, &mandats)
}

fn traduire(lot: Lot) -> (Vec<ClientImporte>, Vec<TransactionImportee>) {
    let clients = lot
        .clients
        .into_iter()
        .map(|c| ClientImporte {
            id: format!("{PREFIXE}{}", c.compte),
            nom: c.nom,
            prenoms: c.prenoms,
            date_ouverture_compte: c.ouverture.unwrap_or_default(),
            ville_domicile: c.ville,
            profession: c.profession,
            activite: c.activite,
            revenu_mensuel_declare: c.revenu,
            identifiant_fort: c.identifiant,
            compte_numero: c.compte,
            personne_morale: c.morale,
        })
        .collect();
    let operations = lot
        .operations
        .into_iter()
        .map(|o| TransactionImportee {
            id: format!("{PREFIXE}{}", o.reference),
            client_id: format!("{PREFIXE}{}", o.compte),
            horodatage: o.horodatage,
            canal: o.canal,
            type_operation: o.type_operation,
            montant: o.montant,
            ville: o.ville,
            compte_contrepartie: o.contrepartie,
            pays_contrepartie: o.pays,
        })
        .collect();
    (clients, operations)
}

/// Gravité et libellé d'un type d'alerte du moteur ; le rang départage : le
/// type le plus grave donne son nom à l'alerte déposée.
fn classer(alerte: &AlerteProfilView) -> (u8, &'static str, &'static str) {
    match alerte.type_alerte.as_str() {
        "juridiction_haut_risque" => (6, "critique", "juridiction à haut risque"),
        "seuil_reglementaire_especes" => (5, "critique", "espèces au-delà du seuil"),
        "juridiction_surveillance_renforcee" => (3, "elevee", "juridiction surveillée"),
        "depassement_montant" => (2, "elevee", "montant inhabituel"),
        "depassement_cumul_jour" => (2, "elevee", "cumul inhabituel"),
        _ if alerte.etage == "reglementaire" => (4, "critique", "seuil réglementaire"),
        _ => (1, "moderee", "horaire inhabituel"),
    }
}

fn date_fr(horodatage: &str) -> Option<String> {
    let (a, m, j) = (horodatage.get(0..4)?, horodatage.get(5..7)?, horodatage.get(8..10)?);
    Some(format!("{j}/{m}/{a}"))
}

/// Regroupe les alertes du moteur par compte de la base centrale. Les dossiers
/// de démonstration et d'import du poste n'en font pas partie.
/// Un réseau détecté autour d'un compte passe en tête de son alerte.
pub fn regrouper(alertes: &[AlerteProfilView], reseaux: &[ReseauDetecte]) -> Vec<AlerteADeposer> {
    fusionner_reseaux(regrouper_profils(alertes, PREFIXE), reseaux)
}

fn fusionner_reseaux(mut a_deposer: Vec<AlerteADeposer>, reseaux: &[ReseauDetecte]) -> Vec<AlerteADeposer> {
    for r in reseaux {
        let fondement = format!(
            "Indicateurs de risque {} du catalogue, sans obligation légale propre : ils orientent l'analyse de l'agent.",
            r.regles.join(", ")
        );
        let graphe = Some(Graphe { noeuds: r.noeuds.clone(), liens: r.liens.clone() });
        match a_deposer.iter_mut().find(|a| a.compte == r.compte) {
            Some(a) => {
                let mut motifs = r.motifs.clone();
                motifs.append(&mut a.motifs);
                motifs.truncate(MAX_MOTIFS);
                a.motifs = motifs;
                a.montant = a.montant.max(r.montant);
                a.fondement = format!("{fondement} {}", a.fondement);
                a.reseau = graphe;
                // Une simple convergence ne masque pas un seuil légal franchi.
                if r.gravite == "critique" || a.gravite != "critique" {
                    a.gravite = r.gravite.clone();
                    a.categorie = r.categorie.clone();
                }
            }
            None => a_deposer.push(AlerteADeposer {
                compte: r.compte.clone(),
                gravite: r.gravite.clone(),
                categorie: r.categorie.clone(),
                motifs: r.motifs.clone(),
                montant: r.montant,
                fondement,
                reseau: graphe,
            }),
        }
    }
    a_deposer
}

/// Alertes des clients venus d'un import du core banking (fichier ou API
/// `POST /api/v1/transactions`), à déposer dans la file commune. La base
/// centrale ne garde que celles dont le compte y est connu.
pub fn regrouper_import(alertes: &[AlerteProfilView], reseaux: &[ReseauDetecte]) -> Vec<AlerteADeposer> {
    fusionner_reseaux(regrouper_profils(alertes, crate::passerelle_profilage::PREFIXE_IMPORT), reseaux)
}

/// Réseaux de comptes (comptes mules : M01, M02, M04, M07) dans les
/// opérations importées du core banking. Un virement importé n'est rattaché
/// qu'au compte émetteur : le versement reçu par le bénéficiaire est
/// reconstitué ici, sinon la convergence vers un compte mule passerait
/// inaperçue. Seuls les comptes importés comme dossiers sont signalés.
#[allow(clippy::type_complexity)]
pub fn reseaux_import(
    operations: &[(String, String, String, f64, Option<String>)],
    titulaires: &[(String, String, Option<String>)],
) -> Vec<ReseauDetecte> {
    let titulaires: HashMap<String, Titulaire> = titulaires
        .iter()
        .map(|(compte, nom, identifiant)| (compte.clone(), Titulaire { nom: nom.clone(), identifiant: identifiant.clone() }))
        .collect();
    let mut liste = Vec::new();
    for (compte, horodatage, type_operation, montant, contrepartie) in operations {
        let Ok(le) = NaiveDateTime::parse_from_str(horodatage, "%Y-%m-%dT%H:%M:%S%.f") else { continue };
        let contrepartie = contrepartie.as_deref().map(str::trim).filter(|c| !c.is_empty()).map(str::to_string);
        match type_operation.as_str() {
            "depot" => liste.push(Operation { compte: compte.clone(), le, nature: Nature::Depot, montant: *montant, contrepartie: None }),
            "retrait" => liste.push(Operation { compte: compte.clone(), le, nature: Nature::Retrait, montant: *montant, contrepartie: None }),
            _ => {
                liste.push(Operation { compte: compte.clone(), le, nature: Nature::VirementEmis, montant: *montant, contrepartie: contrepartie.clone() });
                if let Some(beneficiaire) = contrepartie.filter(|c| c != compte) {
                    liste.push(Operation { compte: beneficiaire, le, nature: Nature::VirementRecu, montant: *montant, contrepartie: Some(compte.clone()) });
                }
            }
        }
    }
    reseaux::detecter(&liste, &titulaires).into_iter().filter(|r| titulaires.contains_key(&r.compte)).collect()
}

fn regrouper_profils(alertes: &[AlerteProfilView], prefixe: &str) -> Vec<AlerteADeposer> {
    let mut par_compte: BTreeMap<&str, Vec<&AlerteProfilView>> = BTreeMap::new();
    for alerte in alertes {
        if let Some(compte) = alerte.client_id.strip_prefix(prefixe) {
            par_compte.entry(compte).or_default().push(alerte);
        }
    }
    par_compte
        .into_iter()
        .map(|(compte, mut groupe)| {
            // Ordre stable d'une analyse à l'autre : sinon des motifs
            // identiques passeraient pour une nouveauté.
            groupe.sort_by(|a, b| b.operation_le.cmp(&a.operation_le).then_with(|| a.id.cmp(&b.id)));
            let (_, gravite, categorie) =
                groupe.iter().map(|a| classer(a)).max_by_key(|(rang, _, _)| *rang).unwrap_or((0, "moderee", "profil"));
            let mut references: Vec<&str> = groupe.iter().filter_map(|a| a.reference_legale.as_deref()).collect();
            references.sort_unstable();
            references.dedup();
            AlerteADeposer {
                compte: compte.to_string(),
                gravite: gravite.to_string(),
                categorie: categorie.to_string(),
                motifs: groupe
                    .iter()
                    .take(MAX_MOTIFS)
                    .map(|a| match a.operation_le.as_deref().and_then(date_fr) {
                        Some(date) => format!("{date} : {}", a.motif),
                        None => a.motif.clone(),
                    })
                    .collect(),
                montant: groupe.iter().filter_map(|a| a.montant).fold(0.0, f64::max),
                fondement: if references.is_empty() {
                    "Écart avec les habitudes du client, calculé par le moteur de profilage.".to_string()
                } else {
                    references.join(" ; ")
                },
                reseau: None,
            }
        })
        .collect()
}

async fn lire_lot(central: &CentralState) -> Result<Lot, String> {
    let reponse = central.fonction("vigie_export_moteur", serde_json::json!({})).await?;
    serde_json::from_value(reponse).map_err(|e| format!("Données centrales illisibles : {e}"))
}

/// Réseau autour d'un compte, recalculé sur les opérations actuelles : le
/// graphe n'est enregistré nulle part, il se déduit toujours des faits.
pub async fn reseau(central: &CentralState, profilage: &ProfilageState, compte: &str) -> Result<Option<ReseauDetecte>, String> {
    // Compte venu d'un import du core banking : ses opérations sont sur le
    // poste, pas dans la base centrale ; le graphe est calculé sur elles.
    if let Some(r) = reseau_importe(profilage, compte)? {
        return Ok(Some(r));
    }
    let lot = lire_lot(central).await?;
    Ok(chercher_reseaux(&lot).into_iter().find(|r| r.compte == compte))
}

/// Réseau autour d'un compte importé, calculé sur les opérations du poste.
pub fn reseau_importe(profilage: &ProfilageState, compte: &str) -> Result<Option<ReseauDetecte>, String> {
    let (operations, titulaires) = profilage.operations_pour_reseaux(crate::passerelle_profilage::PREFIXE_IMPORT)?;
    if !titulaires.iter().any(|(c, _, _)| c == compte) {
        return Ok(None);
    }
    Ok(reseaux_import(&operations, &titulaires).into_iter().find(|r| r.compte == compte))
}

/// Une seule analyse à la fois : celle lancée par l'agent et celle lancée
/// automatiquement au retour du réseau ne se chevauchent pas.
static ANALYSE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Analyse automatique : ne fait rien si une analyse est déjà en cours.
pub async fn synchroniser_si_libre(central: &CentralState, profilage: &ProfilageState, identites: &crate::identity::IdentityState) -> Option<Result<BilanSynchro, String>> {
    let _garde = ANALYSE.try_lock().ok()?;
    Some(analyser(central, profilage, identites).await)
}

pub async fn synchroniser(central: &CentralState, profilage: &ProfilageState, identites: &crate::identity::IdentityState) -> Result<BilanSynchro, String> {
    let _garde = ANALYSE.lock().await;
    analyser(central, profilage, identites).await
}

async fn analyser(central: &CentralState, profilage: &ProfilageState, identites: &crate::identity::IdentityState) -> Result<BilanSynchro, String> {
    let lot = lire_lot(central).await?;
    // Les membres (personnes physiques) sont criblés contre toutes les
    // listes de sanctions : les correspondances arrivent dans l'onglet
    // « Listes des sanctions », à instruire comme les autres.
    let membres: Vec<crate::identity::ClientCentralIdentite> = lot.clients.iter().filter(|c| !c.morale).map(|c| {
        crate::identity::ClientCentralIdentite {
            id: format!("{PREFIXE}{}", c.compte),
            nom: c.nom.clone(),
            prenoms: c.prenoms.clone(),
            date_naissance: c.naissance.clone(),
            npi: c.identifiant.clone(),
        }
    }).collect();
    let correspondances = identites.cribler_clients_centraux(&membres)?;
    let reseaux = chercher_reseaux(&lot);
    let (clients, operations) = traduire(lot);
    let ingestion = profilage.ingerer_import(&clients, &operations)?;
    profilage.detecter_tout()?;
    let a_deposer = regrouper(&profilage.alertes()?, &reseaux);

    let mut bilan = BilanSynchro {
        clients: clients.len(),
        operations: ingestion.transactions_transmises,
        alertes: a_deposer.len(),
        reseaux: reseaux.len(),
        correspondances,
        ..BilanSynchro::default()
    };
    if !a_deposer.is_empty() {
        let r = central.fonction("vigie_deposer_alertes", serde_json::json!({ "p_alertes": a_deposer })).await?;
        bilan.nouvelles = r["nouvelles"].as_u64().unwrap_or(0);
        bilan.completees = r["completees"].as_u64().unwrap_or(0);
    }
    Ok(bilan)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alerte(id: &str, client: &str, type_alerte: &str, etage: &str, le: Option<&str>, montant: f64) -> AlerteProfilView {
        AlerteProfilView {
            id: id.into(),
            client_id: client.into(),
            client_nom_complet: "X".into(),
            type_alerte: type_alerte.into(),
            etage: etage.into(),
            motif: format!("motif {id}"),
            reference_legale: (etage == "reglementaire").then(|| "art. 4".to_string()),
            detecte_le: "2026-12-02".into(),
            statut: "ouverte".into(),
            montant: Some(montant),
            operation_le: le.map(str::to_string),
        }
    }

    #[test]
    fn une_alerte_par_compte_central_avec_le_type_le_plus_grave() {
        let alertes = vec![
            alerte("a", "cen-1", "depassement_montant", "comportemental", Some("2026-11-01T10:00:00"), 5.0),
            alerte("b", "cen-1", "seuil_reglementaire_especes", "reglementaire", Some("2026-11-03T10:00:00"), 9.0),
            alerte("c", "pc-kouassi", "depassement_montant", "comportemental", None, 1.0),
            alerte("d", "cen-2", "horaire_inhabituel", "comportemental", None, 2.0),
        ];
        let d = regrouper(&alertes, &[]);
        assert_eq!(d.len(), 2, "le dossier de démonstration reste sur le poste");
        assert_eq!((d[0].gravite.as_str(), d[0].montant), ("critique", 9.0));
        assert_eq!(d[0].motifs, ["03/11/2026 : motif b", "01/11/2026 : motif a"]);
        assert_eq!(d[0].fondement, "art. 4");
        assert_eq!(d[1].gravite, "moderee");
        let inverse: Vec<_> = alertes.into_iter().rev().collect();
        assert_eq!(regrouper(&inverse, &[]), d, "l'ordre d'entrée ne change rien");
    }

    fn reseau_test(compte: &str, gravite: &str) -> ReseauDetecte {
        ReseauDetecte {
            compte: compte.into(), gravite: gravite.into(), categorie: "réseau".into(), regles: vec!["M01".into()],
            motifs: vec!["convergence".into()], montant: 7.0, noeuds: vec![], liens: vec![],
        }
    }

    #[test]
    fn un_reseau_passe_en_tete_sans_masquer_un_seuil_legal() {
        let alertes = vec![alerte("a", "cen-1", "seuil_reglementaire_especes", "reglementaire", None, 9.0)];
        let d = regrouper(&alertes, &[reseau_test("1", "elevee"), reseau_test("2", "critique")]);
        assert_eq!(d.len(), 2);
        assert_eq!((d[0].gravite.as_str(), d[0].categorie.as_str()), ("critique", "espèces au-delà du seuil"));
        assert_eq!(d[0].motifs, ["convergence", "motif a"]);
        assert!(d[0].fondement.contains("M01") && d[0].fondement.contains("art. 4"));
        assert_eq!((d[1].compte.as_str(), d[1].montant), ("2", 7.0));
        assert!(d.iter().all(|a| a.reseau.is_some()), "le téléphone lit le graphe dans l'alerte");
    }

    #[test]
    fn sans_le_sens_des_operations_aucun_reseau_nest_invente() {
        let ops: Vec<_> = (0..8)
            .map(|i| serde_json::json!({"reference": format!("r{i}"), "compte": "A", "horodatage": format!("2026-11-25T{:02}:00:00", 8 + i),
                "canal": "mobile", "type": "virement", "montant": 1000.0, "ville": null, "contrepartie": format!("X{i}"), "pays": null}))
            .collect();
        let mut brut = serde_json::json!({"clients": [], "operations": ops});
        assert!(chercher_reseaux(&serde_json::from_value(brut.clone()).unwrap()).is_empty());
        for o in brut["operations"].as_array_mut().unwrap() {
            o["sens"] = "credit".into();
        }
        assert_eq!(chercher_reseaux(&serde_json::from_value(brut).unwrap()).len(), 1);
    }

    /// Essai sur un export réel de la base centrale :
    /// VIGIE_LOT=/chemin/lot.json cargo test --lib lot_reel -- --ignored --nocapture
    #[test]
    #[ignore]
    fn lot_reel() {
        let chemin = std::env::var("VIGIE_LOT").expect("VIGIE_LOT");
        let lot: Lot = serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap();
        let reseaux = chercher_reseaux(&lot);
        if let Ok(sortie) = std::env::var("VIGIE_GRAPHES") {
            std::fs::write(sortie, serde_json::to_string_pretty(&reseaux).unwrap()).unwrap();
        }
        for r in reseaux {
            println!("== {} [{}] {} {:?}", r.compte, r.gravite, r.categorie, r.regles);
            for m in &r.motifs {
                println!("   - {m}");
            }
            for n in &r.noeuds {
                println!("   o {} {} ({:?}) {}", n.id, n.nom, n.compte, n.role);
            }
            println!("   {} liens dont {} mandats", r.liens.len(), r.liens.iter().filter(|l| l.nature == "mandat").count());
        }
    }
}

/// Une observation par compte et jour actif. Les opérations du réseau
/// des 25 et 26 novembre forment un seul cas, contrairement à 22 alertes.
#[derive(Serialize, Debug)]
pub struct Observation {
    cas: String,
    attendu: bool,
    comportement: bool,
    fixe: bool,
    complet: bool,
}

pub fn evaluer() -> Result<Vec<Observation>, String> {
    let lot: Lot = serde_json::from_str(include_str!("../assets/evaluation.json")).map_err(|e| e.to_string())?;
    let reseaux = chercher_reseaux(&lot);
    let cle = |compte: &str, jour: &str| {
        if compte >= "CPT-P010" && matches!(jour, "2026-11-25" | "2026-11-26") {
            "Réseau P010–P015 · 25–26 novembre".to_string()
        } else {
            format!("{compte} · {jour}")
        }
    };
    let mut cas = BTreeMap::new();
    for o in &lot.operations {
        if !o.horodatage.starts_with("2026-11-") { continue; }
        let id = cle(&o.compte, &o.horodatage[..10]);
        let obs = cas.entry(id.clone()).or_insert(Observation {
            cas: id, attendu: false, comportement: false, fixe: false, complet: false,
        });
        // Les références VIG-CAS-2 sont des cotisations de tontine hors
        // scénario I02. Elles ne sont pas étiquetées comme anomalie de flux.
        obs.attendu |= ["3","4","5","6","7","10"].iter().any(|n| o.reference.starts_with(&format!("VIG-CAS-{n}-")));
        obs.fixe |= o.type_operation == "depot" && o.montant >= 500_000.0;
    }
    let moteur = ProfilageState::open(std::path::Path::new(":memory:"), false)?;
    let (clients, operations) = traduire(lot);
    let bilan = moteur.ingerer_import(&clients, &operations)?;
    if bilan.transactions_transmises != operations.len() {
        return Err("Historique de mesure incomplet".into());
    }
    moteur.detecter_tout()?;
    for a in moteur.alertes()? {
        if let (Some(compte), Some(jour)) = (a.client_id.strip_prefix(PREFIXE), a.operation_le.as_deref().and_then(|s| s.get(..10))) {
            if let Some(obs) = cas.get_mut(&cle(compte, jour)) {
                obs.comportement |= a.etage == "comportemental";
                obs.complet = true;
            }
        }
    }
    for reseau in reseaux {
        for lien in reseau.liens {
            if let Some(jour) = lien.le.get(..10) {
                if let Some(obs) = cas.get_mut(&cle(&reseau.compte, jour)) { obs.complet = true; }
            }
        }
    }
    Ok(cas.into_values().collect())
}

#[test]
fn performance_sur_cas_enrichis() {
    let observations = evaluer().unwrap();
    assert_eq!(observations.iter().filter(|o| o.attendu).count(), 6);
    assert!(observations.iter().any(|o| o.cas.contains("P004") && o.attendu && o.comportement && !o.fixe));
    assert!(observations.iter().any(|o| o.cas.starts_with("Réseau") && o.complet));
    for methode in 0..3 {
        let mut compteurs = [0; 4];
        for o in &observations {
            let prediction = [o.comportement, o.fixe, o.complet][methode];
            compteurs[match (o.attendu, prediction) { (true,true)=>0,(false,true)=>1,(false,false)=>2,(true,false)=>3 }] += 1;
        }
        assert_eq!(compteurs, [[4,0,70,2], [2,3,67,4], [6,0,70,0]][methode]);
    }
}
