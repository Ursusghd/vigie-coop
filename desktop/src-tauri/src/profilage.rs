use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

// Module de profilage comportemental — porté depuis l'audit du 18/09/2026 du
// prototype `module de profilage/hack-cif/profiling.py` (LBC/FT UMOA/BCEAO).
//
// Ce que ce module fait, dans l'ordre :
//   1. Apprend une baseline par client à partir de ses transactions passées
//      (médiane/Q1/Q3/IQR des montants, cumul journalier, fréquence,
//      horaires, villes et canaux habituels) — jamais de valeur "métier"
//      codée en dur, tout est appris depuis les données du client lui-même.
//   2. Détecte les écarts par rapport à cette baseline (règle de Tukey
//      étendue Q3 + k×IQR, règle horaire réglementaire).
//   3. Détecte, séparément, les dépassements de seuils réglementaires
//      absolus (Décision n°003/28-03-2024/CM/UMOA), qui s'appliquent dès la
//      première transaction, sans baseline.
//   4. Catégorise les clients : un nouveau client sans historique est
//      rattaché à une catégorie de référence à partir des informations
//      reçues à l'inscription (profession, activité, revenu déclaré), le
//      temps que sa propre baseline se construise — point que le prototype
//      ne traitait pas, ajouté ici.
//   5. Propose des réévaluations de seuil quand le comportement récent d'un
//      client s'écarte durablement de sa baseline d'origine, sans jamais les
//      appliquer seul : l'agent valide ou rejette.
//
// Simplification assumée par rapport au prototype : le modèle Isolation
// Forest n'est pas porté. C'est un score composite qui ne se décompose pas
// en facteurs lisibles un par un, ce qui ne satisfait pas l'exigence du
// projet de motiver chaque alerte par ses facteurs explicites (voir
// CHECKLIST_AGENT_CONFORMITE.md). Les règles IQR/horaire ci-dessous couvrent
// le même besoin en restant intégralement explicables et vérifiables ligne à
// ligne — cohérent avec le choix déjà fait ailleurs dans ce projet de ne
// jamais utiliser un modèle qui ne s'explique pas (voir
// project_decisions_tranchees, mémoire).
//
// Base entièrement séparée des autres modules (identity, ppe, network) : son
// propre fichier SQLite, pour ne pas interférer avec les migrations en cours
// d'écriture ailleurs au même moment sur ce projet.

const SCHEMA: &str = include_str!("../migrations/009_profilage_schema.sql");
const CONSOLIDATION: &str = include_str!("../migrations/011_profilage_consolidation.sql");
const VIREMENTS: &str = include_str!("../migrations/012_profilage_virements.sql");
const JURIDICTIONS: &str = include_str!("../migrations/013_profilage_juridictions_risque.sql");

/// Version du schéma appliquée, stockée dans `PRAGMA user_version`. Sans ce
/// garde-fou, une migration qui reconstruit une table s'exécuterait à chaque
/// démarrage et effacerait les alertes déjà conservées.
const VERSION_SCHEMA: i64 = 5;

// --- Juridictions à risque (GAFI, listes du 19 juin 2026) ------------------
//
// Deux listes distinctes, jamais confondues :
//   - la liste grise (« surveillance renforcée ») appelle une vigilance
//     renforcée, pas un blocage — c'est la même règle que pour toute
//     transaction visée par l'article 29 ;
//   - la liste noire (« appel à action ») appelle la même vigilance
//     renforcée, avec la priorité la plus élevée, mais ne bloque pas non
//     plus automatiquement : cohérent avec le principe déjà retenu partout
//     ailleurs dans ce projet — jamais de blocage sans décision humaine, y
//     compris ici où c'est un pays et non une personne qui est visé(e).
//
// Reproduites telles que fournies, hors mise en forme : toute mise à jour de
// ces listes se fait en modifiant ce tableau, jamais en devinant une
// équivalence à partir d'un code pays.
const LISTE_GRISE_GAFI: &[&str] = &[
    "Angola",
    "Bolivie",
    "Bosnie-Herzégovine",
    "Bulgarie",
    "Cameroun",
    "Côte d'Ivoire",
    "Haïti",
    "Îles Vierges (Royaume-Uni)",
    "Irak",
    "Kenya",
    "Koweït",
    "Liban",
    "Monaco",
    "Nepal",
    "Papouasie Nouvelle Guinée",
    "République démocratique du Congo",
    "République populaire démocratique Lao",
    "Soudan du Sud",
    "Syrie",
    "Venezuela",
    "Vietnam",
    "Yemen",
];

const LISTE_NOIRE_GAFI: &[&str] = &[
    "République populaire démocratique de Corée",
    "Iran",
    "Myanmar",
];

/// Compare sans tenir compte de la casse ni des accents : le pays saisi côté
/// import ne suit pas forcément la même orthographe que la liste officielle.
fn normaliser_pays(nom: &str) -> String {
    nom.trim()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'à' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => 'a',
            'î' | 'ï' | 'Î' | 'Ï' => 'i',
            'ô' | 'ö' | 'Ô' | 'Ö' => 'o',
            'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            autre => autre,
        })
        .collect::<String>()
        .to_uppercase()
}

/// `None` si le pays n'est sur aucune des deux listes.
fn classer_juridiction(pays: &str) -> Option<(&'static str, &'static str)> {
    let cle = normaliser_pays(pays);
    if LISTE_NOIRE_GAFI.iter().any(|p| normaliser_pays(p) == cle) {
        return Some((
            "juridiction_haut_risque",
            "juridiction à haut risque visée par un appel à action du GAFI (liste noire, 19 juin 2026)",
        ));
    }
    if LISTE_GRISE_GAFI.iter().any(|p| normaliser_pays(p) == cle) {
        return Some((
            "juridiction_surveillance_renforcee",
            "juridiction sous surveillance renforcée du GAFI (liste grise, 19 juin 2026)",
        ));
    }
    None
}

// --- CONFIG réglementaire / statistique, identique aux 8 pays UMOA ---------

const MOIS_DEBUT_BASELINE: i64 = 4;
const MOIS_FIN_BASELINE: i64 = 18;
const MOIS_DEBUT_TEST: i64 = 19;
const SEUIL_NETTOYAGE_TRAIN_MONTANT: f64 = 5_000_000.0;
const MULTIPLICATEUR_IQR: f64 = 3.0;
const HEURE_LIMITE_BANQUE: f64 = 18.0;
/// Avant l'ouverture des guichets : une opération « au guichet » à 2 h du
/// matin est aussi anormale qu'à 21 h.
const HEURE_OUVERTURE_BANQUE: f64 = 7.0;
/// Choix propre à ce portage (absent du prototype, qui s'en servait pour
/// décider d'entraîner un modèle ML dédié) : en dessous de ce nombre de
/// transactions en baseline, la fiabilité statistique de l'IQR est jugée
/// trop faible pour être présentée comme "établie" à l'agent.
const MIN_TX_BASELINE_CONFIANCE: usize = 10;

/// Art. 4, Décision n°003/28-03-2024/CM/UMOA : au-delà de ce montant, un
/// paiement en espèces doit passer par virement/chèque ; le seuil s'applique
/// aussi au cumul d'opérations fractionnées apparemment liées le même jour.
const SEUIL_ESPECES_REGLEMENTE: f64 = 20_000_000.0;

/// Cumul journalier de l'entité à partir duquel la déclaration est
/// obligatoire (REFERENCE_CODAGE.md §3). Ce seuil s'apprécie PAR PERSONNE :
/// c'est ce qui rend inopérant le fractionnement entre les comptes d'un même
/// titulaire.
const SEUIL_CUMUL_DECLARATION: f64 = 15_000_000.0;
/// Bande intermédiaire imposant une identification renforcée avant d'exécuter
/// l'opération, sans déclaration automatique.
const SEUIL_CUMUL_IDENTIFICATION_RENFORCEE: f64 = 9_000_000.0;

/// Fenêtre récente utilisée pour proposer une réévaluation de seuil (derniers
/// N mois), comparée à la baseline d'origine.
const MOIS_FENETRE_REEVALUATION: i64 = 6;
/// Variation minimale, en pourcentage du seuil, pour qu'un changement de
/// comportement soit proposé à la réévaluation plutôt qu'ignoré comme bruit.
const SEUIL_REEVALUATION_VARIATION_PCT: f64 = 30.0;

// --- Statistiques -------------------------------------------------------

fn quantile(triee: &[f64], q: f64) -> f64 {
    if triee.is_empty() {
        return 0.0;
    }
    if triee.len() == 1 {
        return triee[0];
    }
    let pos = q * (triee.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    if lo == hi {
        return triee[lo];
    }
    triee[lo] + (triee[hi] - triee[lo]) * (pos - lo as f64)
}

fn mediane(valeurs: &[f64]) -> f64 {
    quantile(valeurs, 0.5)
}

struct Baseline {
    mediane: f64,
    q1: f64,
    q3: f64,
    iqr: f64,
    q1_journalier: f64,
    q3_journalier: f64,
    iqr_journalier: f64,
    frequence_mensuelle: f64,
    heure_mediane: f64,
    villes_habituelles: Vec<String>,
    canaux_habituels: Vec<String>,
    /// Comptes vers lesquels le client vire habituellement. Un virement vers
    /// un bénéficiaire absent de cette liste est un facteur de contexte, pas
    /// une alerte en soi : ouvrir une relation commerciale est banal.
    beneficiaires_habituels: Vec<String>,
    nb_transactions_baseline: usize,
}

// Marge interne pour les historiques constants. Un IQR nul implique Q3 = médiane.
fn seuil_robuste(q3: f64, iqr: f64) -> f64 {
    if iqr == 0.0 { q3 * 1.20 } else { q3 + MULTIPLICATEUR_IQR * iqr }
}

fn seuil_montant(baseline: &Baseline) -> f64 {
    seuil_robuste(baseline.q3, baseline.iqr)
}

/// Calcule la baseline d'un client à partir d'une fenêtre de transactions
/// déjà filtrée (mois de baseline, montants "propres"). Même logique que
/// `construire_profils_baseline()` du prototype, indépendante du nombre de
/// mois couverts : la réévaluation réutilise cette fonction sur une fenêtre
/// glissante récente plutôt que sur mois 4-18.
fn calculer_baseline(transactions: &[TransactionLue], duree_mois: i64) -> Baseline {
    let mut montants: Vec<f64> = transactions.iter().map(|t| t.montant).collect();
    montants.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let q1 = quantile(&montants, 0.25);
    let q3 = quantile(&montants, 0.75);

    let mut par_jour: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    for t in transactions {
        let jour = &t.horodatage[0..10];
        *par_jour.entry(jour.to_string()).or_insert(0.0) += t.montant;
    }
    let mut cumuls_jour: Vec<f64> = par_jour.values().copied().collect();
    cumuls_jour.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (q1_j, q3_j) = if cumuls_jour.len() >= 2 {
        (quantile(&cumuls_jour, 0.25), quantile(&cumuls_jour, 0.75))
    } else {
        let seule = cumuls_jour.first().copied().unwrap_or(0.0);
        (seule, seule)
    };

    let mut heures: Vec<f64> = transactions.iter().map(|t| t.heure_decimale()).collect();
    heures.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let mut villes: Vec<String> = transactions.iter().map(|t| t.ville.clone()).collect();
    villes.sort();
    villes.dedup();
    let mut canaux: Vec<String> = transactions.iter().map(|t| t.canal.clone()).collect();
    canaux.sort();
    canaux.dedup();

    let mut beneficiaires: Vec<String> = transactions
        .iter()
        .filter(|t| !t.interne)
        .filter_map(|t| t.compte_contrepartie.clone())
        .collect();
    beneficiaires.sort();
    beneficiaires.dedup();

    Baseline {
        mediane: mediane(&montants),
        q1,
        q3,
        iqr: q3 - q1,
        q1_journalier: q1_j,
        q3_journalier: q3_j,
        iqr_journalier: q3_j - q1_j,
        frequence_mensuelle: transactions.len() as f64 / duree_mois.max(1) as f64,
        heure_mediane: mediane(&heures),
        villes_habituelles: villes,
        canaux_habituels: canaux,
        beneficiaires_habituels: beneficiaires,
        nb_transactions_baseline: transactions.len(),
    }
}

// --- Lecture --------------------------------------------------------------

#[derive(Debug, Clone)]
struct TransactionLue {
    id: String,
    horodatage: String, // AAAA-MM-JJTHH:MM:SS
    canal: String,
    type_operation: String,
    montant: f64,
    ville: String,
    /// Compte d'en face. `None` pour un dépôt ou un retrait au guichet, qui
    /// n'a pas de contrepartie interne à l'institution.
    compte_contrepartie: Option<String>,
    /// Vrai quand la contrepartie est un autre compte de la MÊME personne
    /// consolidée. Ce n'est alors pas de l'activité économique : le même
    /// argent se déplace, et le compter dans un cumul le doublerait.
    interne: bool,
    /// Pays de la contrepartie pour un virement transfrontalier. `None` pour
    /// un dépôt, un retrait, ou un virement domestique.
    pays_contrepartie: Option<String>,
}

impl TransactionLue {
    fn heure_decimale(&self) -> f64 {
        let heure = &self.horodatage[11..19];
        let mut it = heure.split(':');
        let h: f64 = it.next().unwrap_or("0").parse().unwrap_or(0.0);
        let m: f64 = it.next().unwrap_or("0").parse().unwrap_or(0.0);
        let s: f64 = it.next().unwrap_or("0").parse().unwrap_or(0.0);
        h + m / 60.0 + s / 3600.0
    }

    fn jour_semaine(&self) -> u32 {
        // Zeller-like via chrono non disponible ici sans dépendance ; on
        // dérive le jour de semaine depuis AAAA-MM-JJ avec un calcul de
        // jour julien simplifié (calendrier grégorien, suffisant pour des
        // dates modernes). Renvoie 0=lundi .. 6=dimanche.
        let annee: i64 = self.horodatage[0..4].parse().unwrap_or(2000);
        let mois: i64 = self.horodatage[5..7].parse().unwrap_or(1);
        let jour: i64 = self.horodatage[8..10].parse().unwrap_or(1);
        let (a, m, y) = if mois < 3 { (1, mois + 12, annee - 1) } else { (0, mois, annee) };
        let _ = a;
        let k = y % 100;
        let j = y / 100;
        let h = (jour + (13 * (m + 1)) / 5 + k + k / 4 + j / 4 + 5 * j) % 7;
        // h: 0=samedi,1=dimanche,2=lundi... on convertit vers 0=lundi..6=dimanche
        (((h + 5) % 7) as u32).min(6)
    }

    fn est_dimanche(&self) -> bool {
        self.jour_semaine() == 6
    }
}

/// Transactions de TOUTE la personne : le dossier interrogé plus les autres
/// dossiers qu'un agent a confirmés comme étant la même personne. C'est cette
/// fonction, et non `fetch_transactions`, qui doit servir dès qu'on calcule
/// un seuil ou un cumul — sinon une personne éclatée sur deux dossiers se
/// retrouve avec deux demi-baselines, toutes deux trop basses pour alerter.
fn fetch_transactions_consolide(
    connection: &Connection,
    cle_agregation: &str,
    mois_min: i64,
    mois_max: i64,
) -> Result<Vec<TransactionLue>, String> {
    // `interne` est calculé par la requête : la contrepartie est-elle un
    // compte rattaché à la même personne consolidée ?
    let mut statement = connection
        .prepare(
            "SELECT t.id, t.horodatage, t.canal, t.type_operation, t.montant, t.ville,
                    t.compte_contrepartie,
                    EXISTS(
                        SELECT 1 FROM profil_clients membre
                         WHERE COALESCE(membre.identite_consolidee, membre.id) = ?1
                           AND membre.compte_numero IS NOT NULL
                           AND membre.compte_numero = t.compte_contrepartie
                    ) AS interne,
                    t.pays_contrepartie
               FROM profil_operations_actives t
               JOIN profil_clients c ON c.id = t.client_id
              WHERE COALESCE(c.identite_consolidee, c.id) = ?1
                AND t.mois_relatif BETWEEN ?2 AND ?3
              ORDER BY t.horodatage",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map(params![cle_agregation, mois_min, mois_max], |row| {
            Ok(TransactionLue {
                id: row.get(0)?,
                horodatage: row.get(1)?,
                canal: row.get(2)?,
                type_operation: row.get(3)?,
                montant: row.get(4)?,
                ville: row.get(5)?,
                compte_contrepartie: row.get(6)?,
                interne: row.get::<_, i64>(7)? == 1,
                pays_contrepartie: row.get(8)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

fn fetch_transactions(
    connection: &Connection,
    client_id: &str,
    mois_min: i64,
    mois_max: i64,
) -> Result<Vec<TransactionLue>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, horodatage, canal, type_operation, montant, ville, compte_contrepartie,
                    pays_contrepartie
               FROM profil_operations_actives
              WHERE client_id = ?1 AND mois_relatif BETWEEN ?2 AND ?3
              ORDER BY horodatage",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map(params![client_id, mois_min, mois_max], |row| {
            Ok(TransactionLue {
                id: row.get(0)?,
                horodatage: row.get(1)?,
                canal: row.get(2)?,
                type_operation: row.get(3)?,
                montant: row.get(4)?,
                ville: row.get(5)?,
                compte_contrepartie: row.get(6)?,
                // Vue par dossier isolé : la notion d'interne n'a pas de sens
                // sans identité consolidée, elle est portée par
                // `fetch_transactions_consolide`.
                interne: false,
                pays_contrepartie: row.get(7)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

// --- Détection comportementale ---------------------------------------------

fn nettoyer_train(transactions: Vec<TransactionLue>) -> Vec<TransactionLue> {
    transactions
        .into_iter()
        .filter(|t| t.montant <= SEUIL_NETTOYAGE_TRAIN_MONTANT)
        .collect()
}

struct AlerteDetectee {
    transaction_id: Option<String>,
    type_alerte: &'static str,
    motif: String,
}

/// Évalue les transactions de test d'un client contre sa baseline. Même
/// logique que `evaluer_test()` du prototype (sans le volet Isolation
/// Forest) : parcours séquentiel, cumul journalier glissant, villes/canaux
/// connus qui s'enrichissent au fil du parcours (pas de fuite d'information
/// depuis le futur).
fn evaluer_transactions(transactions: &[TransactionLue], globale: &Baseline, historique: &[TransactionLue], saisonnier: bool) -> Vec<AlerteDetectee> {
    let mut alertes = Vec::new();
    let baseline = globale;
    let mut villes_connues: std::collections::HashSet<String> =
        baseline.villes_habituelles.iter().cloned().collect();
    let mut canaux_connus: std::collections::HashSet<String> =
        baseline.canaux_habituels.iter().cloned().collect();
    let mut beneficiaires_connus: std::collections::HashSet<String> =
        baseline.beneficiaires_habituels.iter().cloned().collect();
    let mut cumuls_jour: std::collections::HashMap<String, f64> = std::collections::HashMap::new();

    // Un trimestre ne remplace la référence globale que si l’historique
    // antérieur contient suffisamment d’observations de cette saison.
    let trimestre = |t: &TransactionLue| (t.horodatage[5..7].parse::<u32>().unwrap_or(1) - 1) / 3;
    let mut saisons = std::collections::HashMap::new();
    if saisonnier {
        for q in 0..4 {
            let lot: Vec<_> = historique.iter().filter(|t| trimestre(t) == q).cloned().collect();
            if lot.len() >= MIN_TX_BASELINE_CONFIANCE {
                saisons.insert(q, calculer_baseline(&lot, 3));
            }
        }
    }
    for t in transactions {
        let q = trimestre(t);
        let saison = saisons.get(&q);
        let baseline = saison.unwrap_or(globale);
        let seuil_m = seuil_montant(baseline);
        let seuil_c = seuil_robuste(baseline.q3_journalier, baseline.iqr_journalier);
        let jour = t.horodatage[0..10].to_string();
        // Un virement interne ne crée pas d'activité : le même argent passe
        // d'un compte de la personne à un autre. L'inclure dans le cumul
        // journalier reviendrait à le compter deux fois.
        let cumul = cumuls_jour.entry(jour).or_insert(0.0);
        if !t.interne {
            *cumul += t.montant;
        }
        let cumul_jour = *cumul;

        let ville_inhabituelle = !villes_connues.contains(&t.ville);
        let canal_inhabituel = !canaux_connus.contains(&t.canal);
        let beneficiaire_inhabituel = !t.interne
            && t.compte_contrepartie
                .as_deref()
                .is_some_and(|compte| !beneficiaires_connus.contains(compte));
        villes_connues.insert(t.ville.clone());
        canaux_connus.insert(t.canal.clone());
        if let Some(compte) = t.compte_contrepartie.clone() {
            if !t.interne {
                beneficiaires_connus.insert(compte);
            }
        }

        let depasse_montant = t.montant > seuil_m;
        let depasse_cumul = cumul_jour > seuil_c;
        let horaire_inhabituel =
            t.canal == "guichet"
                && (t.heure_decimale() > HEURE_LIMITE_BANQUE || t.heure_decimale() < HEURE_OUVERTURE_BANQUE || t.est_dimanche());

        if !(depasse_montant || depasse_cumul || horaire_inhabituel) {
            continue;
        }

        let mut raisons = Vec::new();
        // Une transaction isolée peut franchir plusieurs seuils à la fois
        // (un dépôt exceptionnel dépasse presque toujours aussi le cumul du
        // jour s'il est le seul de la journée). Le type retenu suit un ordre
        // de priorité fixe — montant, puis cumul, puis horaire — pour que le
        // libellé de l'alerte nomme toujours la cause la plus spécifique,
        // toutes les raisons réelles restant listées dans le motif.
        let type_retenu = if depasse_montant {
            "depassement_montant"
        } else if depasse_cumul {
            "depassement_cumul_jour"
        } else {
            "horaire_inhabituel"
        };
        if depasse_montant {
            raisons.push(format!("montant supérieur au seuil de {seuil_m:.0} FCFA"));
        }
        if depasse_cumul {
            raisons.push(format!(
                "cumul du jour {cumul_jour:.0} FCFA au dessus du seuil IQR ({seuil_c:.0} FCFA)"
            ));
        }
        if horaire_inhabituel {
            raisons.push("horaire hors plage réglementaire de guichet (après 18h ou dimanche)".to_string());
        }
        if ville_inhabituelle {
            raisons.push(format!("ville inhabituelle ({})", t.ville));
        }
        if canal_inhabituel {
            raisons.push(format!("canal inhabituel ({})", t.canal));
        }
        if beneficiaire_inhabituel {
            raisons.push(format!(
                "bénéficiaire jamais vu dans la baseline ({})",
                t.compte_contrepartie.as_deref().unwrap_or("compte inconnu")
            ));
        }
        if t.interne {
            raisons.push(format!(
                "virement interne vers un autre compte du même titulaire ({}), hors cumul",
                t.compte_contrepartie.as_deref().unwrap_or("compte inconnu")
            ));
        }

        let confiance = if baseline.iqr == 0.0 || baseline.iqr_journalier == 0.0 { "faible" }
            else if baseline.nb_transactions_baseline >= MIN_TX_BASELINE_CONFIANCE { "établie" } else { "en construction" };
        let periode = if saison.is_some() { format!("T{}", q+1) } else { "globale".into() };
        let formule = if baseline.iqr == 0.0 { "plancher +20 %" } else { "Q3 + 3 × IQR" };
        let fixe = if t.type_operation == "depot" && t.montant >= 500_000.0 { "aurait alerté" } else { "n’aurait pas alerté" };
        raisons.insert(0, format!("Référence {periode} · médiane {:.0} FCFA · seuil {formule} {:.0} FCFA · {} observé {:.0} FCFA · confiance {confiance} · une règle fixe (dépôt ≥ 500 000 FCFA) {fixe}",
            baseline.mediane, seuil_m, t.type_operation, t.montant));
        alertes.push(AlerteDetectee {
            transaction_id: Some(t.id.clone()),
            type_alerte: type_retenu,
            motif: raisons.join(" ; "),
        });
    }

    alertes
}

fn detecter_reglementaire(connection: &Connection, client_id: &str) -> Result<Vec<AlerteDetectee>, String> {
    // Toute la profondeur du dossier, y compris une opération datée avant
    // l'ouverture déclarée (mois relatif <= 0) : un compte importé sans sa
    // fiche d'ouverture reçoit la date du jour, et un seuil légal absolu ne
    // doit pas devenir aveugle à cause d'une date d'ouverture approximative.
    let transactions = fetch_transactions(connection, client_id, i64::MIN, i64::MAX)?;
    let mut alertes = Vec::new();
    let mut cumuls_especes_jour: std::collections::HashMap<String, f64> = std::collections::HashMap::new();

    for t in &transactions {
        if t.type_operation != "depot" && t.type_operation != "retrait" {
            continue;
        }
        if t.montant >= SEUIL_ESPECES_REGLEMENTE {
            alertes.push(AlerteDetectee {
                transaction_id: Some(t.id.clone()),
                type_alerte: "seuil_reglementaire_especes",
                motif: format!(
                    "Opération espèces isolée de {:.0} FCFA >= {SEUIL_ESPECES_REGLEMENTE:.0} FCFA — \
                     paiement en espèces au delà de ce montant interdit, virement ou chèque obligatoire \
                     (art. 4, Décision n°003/28-03-2024/CM/UMOA)",
                    t.montant
                ),
            });
        }
        let jour = t.horodatage[0..10].to_string();
        *cumuls_especes_jour.entry(jour).or_insert(0.0) += t.montant;
    }

    for (jour, cumul) in cumuls_especes_jour {
        if cumul >= SEUIL_ESPECES_REGLEMENTE {
            alertes.push(AlerteDetectee {
                transaction_id: None,
                type_alerte: "seuil_reglementaire_fractionnement",
                motif: format!(
                    "Cumul espèces du {jour} : {cumul:.0} FCFA >= {SEUIL_ESPECES_REGLEMENTE:.0} FCFA — \
                     opérations fractionnées apparemment liées (art. 4, Décision n°003/28-03-2024/CM/UMOA)"
                ),
            });
        }
    }

    Ok(alertes)
}

/// Virements transfrontaliers vers ou depuis une juridiction des listes GAFI
/// (liste grise ou liste noire, 19 juin 2026). Absolu, comme le seuil
/// espèces : s'applique dès la première opération, sans attendre une
/// baseline, et à toute la profondeur de l'historique du dossier — une
/// exposition à une juridiction à risque ne se périme pas au bout de 15
/// mois. Ne bloque jamais rien : elle déclenche la vigilance renforcée de
/// l'article 29, à l'agent de statuer.
fn detecter_juridictions_risque(connection: &Connection, client_id: &str) -> Result<Vec<AlerteDetectee>, String> {
    // Toute la profondeur du dossier, y compris une opération datée avant
    // l'ouverture déclarée (mois relatif <= 0) : un compte importé sans sa
    // fiche d'ouverture reçoit la date du jour, et un seuil légal absolu ne
    // doit pas devenir aveugle à cause d'une date d'ouverture approximative.
    let transactions = fetch_transactions(connection, client_id, i64::MIN, i64::MAX)?;
    let mut alertes = Vec::new();

    for t in &transactions {
        let Some(pays) = t.pays_contrepartie.as_deref() else { continue };
        let Some((type_alerte, libelle_liste)) = classer_juridiction(pays) else { continue };
        alertes.push(AlerteDetectee {
            transaction_id: Some(t.id.clone()),
            type_alerte,
            motif: format!(
                "Virement de {:.0} FCFA le {} avec une contrepartie en {pays} — {libelle_liste}, \
                 vigilance renforcée obligatoire avant exécution (art. 29, Loi 2024-01)",
                t.montant, &t.horodatage[0..10]
            ),
        });
    }

    Ok(alertes)
}

// --- Vues exposées au frontend ----------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategorieView {
    pub id: String,
    pub libelle: String,
    pub description: String,
    pub montant_median_reference: f64,
    pub frequence_mensuelle_reference: f64,
    pub seuil_initial: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilClientView {
    pub id: String,
    pub nom_complet: String,
    pub compte_numero: Option<String>,
    /// Renseigné quand un agent a confirmé que ce dossier et d'autres
    /// désignent la même personne : seuils et cumuls sont alors calculés sur
    /// l'ensemble, plus sur ce seul dossier.
    pub identite_consolidee: Option<String>,
    pub date_ouverture_compte: String,
    pub categorie_id: Option<String>,
    pub categorie_libelle: Option<String>,
    pub confiance: String,
    pub seuil_actuel: Option<f64>,
    pub seuil_precedent: Option<f64>,
    pub nb_transactions_baseline: Option<i64>,
    pub frequence_mensuelle: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlerteProfilView {
    pub id: String,
    pub client_id: String,
    pub client_nom_complet: String,
    pub type_alerte: String,
    pub etage: String,
    pub motif: String,
    pub reference_legale: Option<String>,
    pub detecte_le: String,
    pub statut: String,
    /// Opération à l'origine de l'alerte ; `None` pour un cumul journalier.
    pub montant: Option<f64>,
    pub operation_le: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReevaluationView {
    pub id: String,
    pub client_id: String,
    pub client_nom_complet: String,
    pub ancien_seuil: f64,
    pub nouveau_seuil: f64,
    pub variation_pct: f64,
    pub motif: String,
    pub statut_validation: String,
    pub valide_par: Option<String>,
    pub date_proposition: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompteConsolide {
    pub client_id: String,
    pub nom_complet: String,
    pub compte_numero: Option<String>,
    pub date_ouverture_compte: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineView {
    pub mediane: f64,
    pub q1: f64,
    pub q3: f64,
    pub iqr: f64,
    /// Seuil d'alerte sur une opération : Q3 + k x IQR.
    pub seuil_operation: f64,
    pub seuil_journalier: f64,
    pub frequence_mensuelle: f64,
    pub heure_mediane: f64,
    pub nb_transactions_baseline: i64,
    pub villes_habituelles: Vec<String>,
    pub canaux_habituels: Vec<String>,
    pub beneficiaires_habituels: Vec<String>,
    pub seuil_precedent: Option<f64>,
    pub date_calcul: String,
}

/// Comportement de virement, séparé en deux parce que les deux n'ont pas le
/// même sens : déplacer ses fonds entre ses comptes n'est pas de l'activité
/// économique, envoyer à un tiers si.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeVirements {
    pub nb_internes: i64,
    pub montant_interne: f64,
    pub nb_externes: i64,
    pub montant_externe: f64,
    pub beneficiaires_distincts: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionDetail {
    pub id: String,
    pub horodatage: String,
    pub canal: String,
    pub type_operation: String,
    pub montant: f64,
    pub ville: String,
    pub compte_contrepartie: Option<String>,
    pub interne: bool,
    pub compte_numero: Option<String>,
    pub pays_contrepartie: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilDetail {
    pub client: ProfilClientView,
    /// Tous les dossiers de la même personne, y compris celui consulté.
    pub comptes: Vec<CompteConsolide>,
    pub baseline: Option<BaselineView>,
    pub virements: ResumeVirements,
    pub transactions: Vec<TransactionDetail>,
    pub alertes: Vec<AlerteProfilView>,
    pub reevaluation: Option<ReevaluationView>,
}

pub struct ProfilageState {
    connection: Mutex<Connection>,
}

impl ProfilageState {
    /// `donnees_demo` : amorce les profils fictifs (profilage/demo.rs) dans
    /// une base vide. Les catégories de référence sont toujours chargées.
    /// L'application désactive toujours ce chargement.
    pub fn open(path: &Path, donnees_demo: bool) -> Result<Self, String> {
        let connection = crate::base::ouvrir(path).map_err(db_error)?;
        initialize(&connection, donnees_demo)?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    #[cfg(test)]
    fn in_memory() -> Result<Self, String> {
        let connection = Connection::open_in_memory().map_err(db_error)?;
        initialize(&connection, true)?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    /// Recalcule la baseline, la catégorie et les alertes (comportementales
    /// et réglementaires) de tous les clients. Idempotent : une baseline déjà
    /// "établie" n'est jamais dégradée en "en_construction", et les alertes
    /// déjà détectées ne sont pas dupliquées (contrainte d'unicité implicite
    /// via un id déterministe par transaction/type).
    pub fn detecter_tout(&self) -> Result<usize, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        detecter_tout_inner(&connection)
    }

    pub fn version_base(&self) -> Result<i64,String> {
        let db = self.connection.lock().map_err(lock_error)?;
        crate::schema_version::version_courante(&db)
    }

    pub fn categories(&self) -> Result<Vec<CategorieView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let mut statement = connection
            .prepare(
                "SELECT id, libelle, description, montant_median_reference,
                        frequence_mensuelle_reference, seuil_initial
                   FROM profil_categories
                  ORDER BY ordre",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok(CategorieView {
                    id: row.get(0)?,
                    libelle: row.get(1)?,
                    description: row.get(2)?,
                    montant_median_reference: row.get(3)?,
                    frequence_mensuelle_reference: row.get(4)?,
                    seuil_initial: row.get(5)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok(rows)
    }

    pub fn clients(&self) -> Result<Vec<ProfilClientView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        clients_inner(&connection)
    }

    pub fn alertes(&self) -> Result<Vec<AlerteProfilView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let sql = "SELECT a.id, a.client_id, c.nom, c.prenoms, a.type_alerte, a.etage,
                          CASE WHEN EXISTS (SELECT 1 FROM profil_transactions t
                              WHERE t.id = a.transaction_id AND t.hors_profil = 1)
                              THEN 'Opération retirée du profilage. Motif historique : ' || a.motif
                              ELSE a.motif END, a.reference_legale, a.detecte_le, a.statut,
                          (SELECT t.montant FROM profil_transactions t WHERE t.id = a.transaction_id),
                          (SELECT t.horodatage FROM profil_transactions t WHERE t.id = a.transaction_id)
                     FROM profil_alertes a
                     JOIN profil_clients c ON c.id = a.client_id
                    ORDER BY a.detecte_le DESC";
        let mut statement = connection.prepare(sql).map_err(db_error)?;
        let rows = statement
            .query_map([], |row| {
                let nom: String = row.get(2)?;
                let prenoms: String = row.get(3)?;
                Ok(AlerteProfilView {
                    id: row.get(0)?,
                    client_id: row.get(1)?,
                    client_nom_complet: format!("{nom} {prenoms}"),
                    type_alerte: row.get(4)?,
                    etage: row.get(5)?,
                    motif: row.get(6)?,
                    reference_legale: row.get(7)?,
                    detecte_le: row.get(8)?,
                    statut: row.get(9)?,
                    montant: row.get(10)?,
                    operation_le: row.get(11)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok(rows)
    }
}

fn clients_inner(connection: &Connection) -> Result<Vec<ProfilClientView>, String> {
    let sql = "SELECT c.id, c.nom, c.prenoms, c.date_ouverture_compte, c.categorie_id,
                          cat.libelle, CASE WHEN b.iqr = 0 OR b.iqr_journalier = 0 THEN 'faible' ELSE c.confiance END, b.q3, b.iqr, b.seuil_precedent,
                          b.nb_transactions_baseline, b.frequence_mensuelle,
                          c.compte_numero, c.identite_consolidee
                     FROM profil_clients c
                     LEFT JOIN profil_categories cat ON cat.id = c.categorie_id
                     LEFT JOIN profil_baseline b ON b.client_id = c.id
                    ORDER BY c.id";
        let mut statement = connection.prepare(sql).map_err(db_error)?;
        let rows = statement
            .query_map([], |row| {
                let nom: String = row.get(1)?;
                let prenoms: String = row.get(2)?;
                let q3: Option<f64> = row.get(7)?;
                let iqr: Option<f64> = row.get(8)?;
                let seuil_actuel = match (q3, iqr) {
                    (Some(q3), Some(iqr)) => Some(seuil_robuste(q3, iqr)),
                    _ => None,
                };
                Ok(ProfilClientView {
                    id: row.get(0)?,
                    nom_complet: format!("{nom} {prenoms}"),
                    compte_numero: row.get(12)?,
                    identite_consolidee: row.get(13)?,
                    date_ouverture_compte: row.get(3)?,
                    categorie_id: row.get(4)?,
                    categorie_libelle: row.get(5)?,
                    confiance: row.get(6)?,
                    seuil_actuel,
                    seuil_precedent: row.get(9)?,
                    nb_transactions_baseline: row.get(10)?,
                    frequence_mensuelle: row.get(11)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok(rows)
}

impl ProfilageState {
    /// Compare, pour chaque client à baseline établie, sa baseline d'origine
    /// à une baseline recalculée sur les [`MOIS_FENETRE_REEVALUATION`]
    /// derniers mois. Ne propose une réévaluation que si l'écart dépasse
    /// [`SEUIL_REEVALUATION_VARIATION_PCT`] ET qu'aucune des transactions de
    /// la fenêtre récente n'est déjà signalée par une alerte ouverte : un
    /// changement de comportement qui déclenche déjà des alertes n'est pas
    /// "justifié", il est le sujet même de l'alerte — le seuil ne doit
    /// jamais dériver silencieusement pour absorber une dérive suspecte.
    pub fn proposer_reevaluations(&self) -> Result<usize, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        proposer_reevaluations_inner(&connection)
    }

    pub fn reevaluations(&self) -> Result<Vec<ReevaluationView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let sql = "SELECT r.id, r.client_id, c.nom, c.prenoms, r.ancien_seuil, r.nouveau_seuil,
                          r.variation_pct, r.motif, r.statut_validation, r.valide_par, r.date_proposition
                     FROM profil_reevaluations r
                     JOIN profil_clients c ON c.id = r.client_id
                    ORDER BY r.statut_validation <> 'a_valider', r.date_proposition DESC";
        let mut statement = connection.prepare(sql).map_err(db_error)?;
        let rows = statement
            .query_map([], |row| {
                let nom: String = row.get(2)?;
                let prenoms: String = row.get(3)?;
                Ok(ReevaluationView {
                    id: row.get(0)?,
                    client_id: row.get(1)?,
                    client_nom_complet: format!("{nom} {prenoms}"),
                    ancien_seuil: row.get(4)?,
                    nouveau_seuil: row.get(5)?,
                    variation_pct: row.get(6)?,
                    motif: row.get(7)?,
                    statut_validation: row.get(8)?,
                    valide_par: row.get(9)?,
                    date_proposition: row.get(10)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok(rows)
    }

    pub fn decider_reevaluation(&self, id: &str, decision: &str, valide_par: &str) -> Result<(), String> {
        if decision != "approuve" && decision != "rejete" {
            return Err(format!("Décision de réévaluation invalide : {decision}"));
        }
        let connection = self.connection.lock().map_err(lock_error)?;
        let affected = connection
            .execute(
                "UPDATE profil_reevaluations
                 SET statut_validation = ?2, valide_par = ?3, date_validation = CURRENT_TIMESTAMP
                 WHERE id = ?1 AND statut_validation = 'a_valider'",
                params![id, decision, valide_par],
            )
            .map_err(db_error)?;
        if affected == 0 {
            return Err(format!("Identifiant inconnu ou déjà tranché : {id}"));
        }
        if decision == "approuve" {
            appliquer_reevaluation(&connection, id)?;
        }
        Ok(())
    }

    /// Profil détaillé d'un client : tout ce qui le concerne, apprécié sur la
    /// personne consolidée et non sur le seul dossier consulté.
    pub fn detail(&self, client_id: &str) -> Result<ProfilDetail, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let cle = cle_agregation(&connection, client_id)?;

        let client = clients_inner(&connection)?
            .into_iter()
            .find(|c| c.id == client_id)
            .ok_or_else(|| format!("Client inconnu : {client_id}"))?;

        let mut statement = connection
            .prepare(
                "SELECT id, nom, prenoms, compte_numero, date_ouverture_compte
                   FROM profil_clients
                  WHERE COALESCE(identite_consolidee, id) = ?1
                  ORDER BY id",
            )
            .map_err(db_error)?;
        let comptes = statement
            .query_map([&cle], |row| {
                let nom: String = row.get(1)?;
                let prenoms: String = row.get(2)?;
                Ok(CompteConsolide {
                    client_id: row.get(0)?,
                    nom_complet: format!("{nom} {prenoms}"),
                    compte_numero: row.get(3)?,
                    date_ouverture_compte: row.get(4)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;

        let baseline = connection
            .query_row(
                "SELECT mediane, q1, q3, iqr, q3_journalier, iqr_journalier, frequence_mensuelle,
                        heure_mediane, nb_transactions_baseline, villes_habituelles_json,
                        canaux_habituels_json, beneficiaires_habituels_json, seuil_precedent, date_calcul
                   FROM profil_baseline WHERE client_id = ?1",
                [client_id],
                |row| {
                    let q3: f64 = row.get(2)?;
                    let iqr: f64 = row.get(3)?;
                    let q3_j: f64 = row.get(4)?;
                    let iqr_j: f64 = row.get(5)?;
                    let villes: String = row.get(9)?;
                    let canaux: String = row.get(10)?;
                    let beneficiaires: String = row.get(11)?;
                    Ok(BaselineView {
                        mediane: row.get(0)?,
                        q1: row.get(1)?,
                        q3,
                        iqr,
                        seuil_operation: seuil_robuste(q3, iqr),
                        seuil_journalier: seuil_robuste(q3_j, iqr_j),
                        frequence_mensuelle: row.get(6)?,
                        heure_mediane: row.get(7)?,
                        nb_transactions_baseline: row.get(8)?,
                        villes_habituelles: serde_json::from_str(&villes).unwrap_or_default(),
                        canaux_habituels: serde_json::from_str(&canaux).unwrap_or_default(),
                        beneficiaires_habituels: serde_json::from_str(&beneficiaires).unwrap_or_default(),
                        seuil_precedent: row.get(12)?,
                        date_calcul: row.get(13)?,
                    })
                },
            )
            .optional()
            .map_err(db_error)?;

        let transactions = transactions_detaillees(&connection, &cle)?;
        let virements = resumer_virements(&transactions);

        let mut statement = connection
            .prepare(
                "SELECT a.id, a.client_id, c.nom, c.prenoms, a.type_alerte, a.etage,
                        CASE WHEN EXISTS (SELECT 1 FROM profil_transactions t
                              WHERE t.id = a.transaction_id AND t.hors_profil = 1)
                              THEN 'Opération retirée du profilage. Motif historique : ' || a.motif
                              ELSE a.motif END, a.reference_legale, a.detecte_le, a.statut,
                          (SELECT t.montant FROM profil_transactions t WHERE t.id = a.transaction_id),
                          (SELECT t.horodatage FROM profil_transactions t WHERE t.id = a.transaction_id)
                   FROM profil_alertes a
                   JOIN profil_clients c ON c.id = a.client_id
                  WHERE COALESCE(c.identite_consolidee, c.id) = ?1
                  ORDER BY a.detecte_le DESC",
            )
            .map_err(db_error)?;
        let alertes = statement
            .query_map([&cle], |row| {
                let nom: String = row.get(2)?;
                let prenoms: String = row.get(3)?;
                Ok(AlerteProfilView {
                    id: row.get(0)?,
                    client_id: row.get(1)?,
                    client_nom_complet: format!("{nom} {prenoms}"),
                    type_alerte: row.get(4)?,
                    etage: row.get(5)?,
                    motif: row.get(6)?,
                    reference_legale: row.get(7)?,
                    detecte_le: row.get(8)?,
                    statut: row.get(9)?,
                    montant: row.get(10)?,
                    operation_le: row.get(11)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;

        let reevaluation = connection
            .query_row(
                "SELECT r.id, r.client_id, c.nom, c.prenoms, r.ancien_seuil, r.nouveau_seuil,
                        r.variation_pct, r.motif, r.statut_validation, r.valide_par, r.date_proposition
                   FROM profil_reevaluations r
                   JOIN profil_clients c ON c.id = r.client_id
                  WHERE r.client_id = ?1 AND r.statut_validation = 'a_valider'",
                [client_id],
                |row| {
                    let nom: String = row.get(2)?;
                    let prenoms: String = row.get(3)?;
                    Ok(ReevaluationView {
                        id: row.get(0)?,
                        client_id: row.get(1)?,
                        client_nom_complet: format!("{nom} {prenoms}"),
                        ancien_seuil: row.get(4)?,
                        nouveau_seuil: row.get(5)?,
                        variation_pct: row.get(6)?,
                        motif: row.get(7)?,
                        statut_validation: row.get(8)?,
                        valide_par: row.get(9)?,
                        date_proposition: row.get(10)?,
                    })
                },
            )
            .optional()
            .map_err(db_error)?;

        Ok(ProfilDetail { client, comptes, baseline, virements, transactions, alertes, reevaluation })
    }

    /// Applique les groupes d'identité confirmés par un agent (produits par
    /// le module de rapprochement) puis relance la détection, pour que les
    /// seuils et les cumuls soient immédiatement recalculés par personne.
    ///
    /// Le paramètre est volontairement une structure neutre `(identifiant du
    /// groupe, identifiants forts de ses membres)` et non un type du module
    /// identité : les deux modules restent indépendants, c'est la commande
    /// Tauri qui les relie.
    pub fn appliquer_groupes(&self, groupes: &[(String, Vec<String>)]) -> Result<usize, String> {
        let mut garde = self.connection.lock().map_err(lock_error)?;
        let connection = garde.transaction().map_err(db_error)?;
        let consolides = appliquer_groupes_inner(&connection, groupes)?;
        detecter_tout_inner(&connection)?;
        connection.commit().map_err(db_error)?;
        Ok(consolides)
    }

    /// Verse dans le profilage les dossiers et opérations reçus d'un import
    /// core banking. Idempotent : clé = identifiant du dossier pour les
    /// clients, identifiant de l'opération pour les transactions ; réimporter
    /// le même lot met à jour sans dupliquer. Tout ou rien (une transaction
    /// SQLite) ; les lignes inexploitables sont écartées et listées dans le
    /// bilan, sans faire échouer le reste. Ne relance PAS la détection : à
    /// l'appelant d'appeler `detecter_tout`, comme après `appliquer_groupes`.
    pub fn ingerer_import(
        &self,
        clients: &[ClientImporte],
        transactions: &[TransactionImportee],
    ) -> Result<BilanIngestion, String> {
        let mut connection = self.connection.lock().map_err(lock_error)?;
        let transaction = connection.transaction().map_err(db_error)?;
        let bilan = ingerer_import_inner(&transaction, clients, transactions)?;
        transaction.commit().map_err(db_error)?;
        Ok(bilan)
    }

    /// Import local et recalcul indivisibles. Les opérations retirées restent
    /// accessibles pour justifier les alertes et décisions historiques.
    pub fn importer_et_recalculer(
        &self,
        clients: &[ClientImporte],
        operations: &[TransactionImportee],
        retraits: &[String],
    ) -> Result<(BilanIngestion, usize, usize), String> {
        let mut connection = self.connection.lock().map_err(lock_error)?;
        let tx = connection.transaction().map_err(db_error)?;
        let compter = || tx.query_row("SELECT COUNT(*) FROM profil_alertes", [], |r| r.get::<_, i64>(0))
            .map_err(db_error);
        let avant = compter()?;
        let bilan = ingerer_import_inner(&tx, clients, operations)?;
        let mut retirees = 0;
        for id in retraits {
            retirees += tx.execute(
                "UPDATE profil_transactions SET hors_profil = 1 WHERE id = ?1 AND hors_profil = 0",
                [id],
            ).map_err(db_error)?;
            // L'opération n'a pas eu lieu : les alertes qu'elle portait sont
            // closes, avec la raison, et ne réapparaissent pas.
            tx.execute(
                "UPDATE profil_alertes
                    SET statut = 'traitee',
                        motif = motif || ' (opération annulée par la Coopec : alerte close)'
                  WHERE transaction_id = ?1 AND statut = 'ouverte'",
                [id],
            ).map_err(db_error)?;
        }
        detecter_tout_inner(&tx)?;
        let nouvelles = (compter()? - avant).max(0) as usize;
        tx.commit().map_err(db_error)?;
        Ok((bilan, retirees, nouvelles))
    }

    /// Nombre d'alertes de profil enregistrées, toutes périodes confondues :
    /// la différence avant/après un import donne les alertes qu'il a fait
    /// naître (`detecter_tout` recompte aussi celles déjà connues).
    #[cfg(test)]
    pub fn nombre_alertes(&self) -> Result<usize, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        connection
            .query_row("SELECT COUNT(*) FROM profil_alertes", [], |row| row.get::<_, i64>(0))
            .map(|n| n as usize)
            .map_err(db_error)
    }

    /// Expose les transactions brutes pour un moteur externe (module de
    /// règles locales) sans lui donner accès à la base de profilage. Garde
    /// ce module et le module de règles indépendants l'un de l'autre :
    /// c'est la commande Tauri (lib.rs) qui relie les deux, jamais un accès
    /// direct entre bases.
    /// Opérations et titulaires des dossiers dont l'identifiant commence par
    /// `prefixe` (dossiers d'import), pour la détection de réseaux de comptes.
    /// Opération : (compte, horodatage, type, montant, contrepartie) ;
    /// titulaire : (compte, nom complet, identité consolidée).
    #[allow(clippy::type_complexity)]
    pub fn operations_pour_reseaux(
        &self,
        prefixe: &str,
    ) -> Result<(Vec<(String, String, String, f64, Option<String>)>, Vec<(String, String, Option<String>)>), String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let motif = format!("{prefixe}%");
        let mut statement = connection
            .prepare(
                "SELECT c.compte_numero, t.horodatage, t.type_operation, t.montant, t.compte_contrepartie
                   FROM profil_operations_actives t
                   JOIN profil_clients c ON c.id = t.client_id
                  WHERE c.id LIKE ?1 AND c.compte_numero IS NOT NULL",
            )
            .map_err(db_error)?;
        let operations = statement
            .query_map([&motif], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        let mut statement = connection
            .prepare(
                "SELECT compte_numero, trim(nom || ' ' || COALESCE(prenoms, '')), identite_consolidee
                   FROM profil_clients WHERE id LIKE ?1 AND compte_numero IS NOT NULL",
            )
            .map_err(db_error)?;
        let titulaires = statement
            .query_map([&motif], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok((operations, titulaires))
    }

    pub fn toutes_transactions(&self) -> Result<Vec<TransactionExport>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let sql = "SELECT t.client_id, c.nom, c.prenoms, t.horodatage, t.montant
                     FROM profil_operations_actives t
                     JOIN profil_clients c ON c.id = t.client_id
                    ORDER BY t.client_id, t.horodatage";
        let mut statement = connection.prepare(sql).map_err(db_error)?;
        let rows = statement
            .query_map([], |row| {
                let nom: String = row.get(1)?;
                let prenoms: String = row.get(2)?;
                Ok(TransactionExport {
                    client_id: row.get(0)?,
                    client_nom_complet: format!("{nom} {prenoms}"),
                    horodatage: row.get(3)?,
                    montant: row.get(4)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok(rows)
    }
}

// --- Ingestion d'un import core banking ---------------------------------------
//
// Jusqu'ici, seules les données de démonstration (profilage/demo.rs)
// alimentaient `profil_clients` et `profil_transactions` : un import réel ne
// produisait donc aucune alerte de profil (exigence CIF S06). Les structures
// ci-dessous sont volontairement neutres : ce module ne connaît pas le module
// réseau, qui reçoit les fichiers. C'est la passerelle appelée par la
// commande Tauri (passerelle_profilage.rs) qui traduit l'un vers l'autre,
// comme `appliquer_groupes` pour le module identité.

/// Catégorie provisoire d'un client importé sans revenu déclaré. Le seul
/// critère disponible dans le canevas d'import est le type de personne :
/// une personne morale est rattachée au commerce établi, une personne
/// physique à l'activité de volume modeste. Choix documenté et provisoire
/// (docs/IMPORT_CORE_BANKING.md) : la catégorie n'entre dans aucun calcul de
/// seuil, elle sert de repère tant que la baseline propre du client n'existe
/// pas, et cède la place au revenu déclaré dès qu'il est importé.
const CATEGORIE_DEFAUT_PERSONNE_PHYSIQUE: &str = "cat-artisanat";
const CATEGORIE_DEFAUT_PERSONNE_MORALE: &str = "cat-commerce-moyen";

/// Un dossier (un compte et son titulaire) tel que reçu d'un import.
#[derive(Debug, Clone)]
pub struct ClientImporte {
    /// Identifiant du dossier de profilage, stable d'un import à l'autre.
    pub id: String,
    pub nom: String,
    pub prenoms: String,
    /// Date d'ouverture du compte. Formats lus : AAAA-MM-JJ (éventuellement
    /// suivi d'une heure) ou JJ/MM/AAAA. Illisible ou vide : date du jour.
    pub date_ouverture_compte: String,
    pub ville_domicile: Option<String>,
    pub profession: Option<String>,
    pub activite: Option<String>,
    pub revenu_mensuel_declare: Option<f64>,
    /// NPI, numéro de pièce ou RCCM : sert au rattachement par
    /// `appliquer_groupes`, qui compare cette clé au NPI comme au numéro de
    /// pièce.
    pub identifiant_fort: Option<String>,
    pub compte_numero: String,
    pub personne_morale: bool,
}

/// Une opération rattachée à un dossier importé.
#[derive(Debug, Clone)]
pub struct TransactionImportee {
    pub id: String,
    pub client_id: String,
    /// Formats lus : AAAA-MM-JJ HH:MM:SS, AAAA-MM-JJTHH:MM:SS, sans les
    /// secondes, ou date seule (minuit). Toute autre forme est écartée.
    pub horodatage: String,
    /// 'guichet' | 'mobile' | 'agent'
    pub canal: String,
    /// 'depot' | 'retrait' | 'virement'
    pub type_operation: String,
    /// Montant entier en FCFA, converti en `f64` comme le reste du moteur.
    pub montant: f64,
    /// `None` : ville de domicile du dossier, à défaut « Non renseignée ».
    pub ville: Option<String>,
    pub compte_contrepartie: Option<String>,
    pub pays_contrepartie: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct BilanIngestion {
    pub clients_crees: usize,
    pub clients_mis_a_jour: usize,
    /// Opérations écrites (créées ou mises à jour) dans `profil_transactions`.
    pub transactions_transmises: usize,
    /// Opérations refusées par le profilage, avec le motif.
    pub transactions_ecartees: Vec<(String, String)>,
}

/// Date AAAA-MM-JJ validée, depuis AAAA-MM-JJ[...] ou JJ/MM/AAAA.
fn normaliser_date(valeur: &str) -> Option<String> {
    let valeur = valeur.trim();
    let (annee, mois, jour) = if valeur.len() >= 10 && valeur.as_bytes()[4] == b'-' && valeur.as_bytes()[7] == b'-' {
        (valeur.get(0..4)?, valeur.get(5..7)?, valeur.get(8..10)?)
    } else if valeur.len() >= 10 && valeur.as_bytes()[2] == b'/' && valeur.as_bytes()[5] == b'/' {
        (valeur.get(6..10)?, valeur.get(3..5)?, valeur.get(0..2)?)
    } else {
        return None;
    };
    let annee: i32 = annee.parse().ok()?;
    let mois: u32 = mois.parse().ok()?;
    let jour: u32 = jour.parse().ok()?;
    chrono::NaiveDate::from_ymd_opt(annee, mois, jour)?;
    Some(format!("{annee:04}-{mois:02}-{jour:02}"))
}

/// Horodatage AAAA-MM-JJTHH:MM:SS validé : c'est le format que découpe le
/// moteur (`TransactionLue::heure_decimale`), qui ne doit jamais recevoir
/// une chaîne plus courte.
fn normaliser_horodatage(valeur: &str) -> Option<String> {
    let valeur = valeur.trim();
    if valeur.len() < 10 || valeur.as_bytes()[4] != b'-' {
        return None;
    }
    let date = normaliser_date(valeur.get(0..10)?)?;
    let reste = valeur.get(10..)?.trim_start_matches(['T', ' ']);
    if reste.is_empty() {
        return Some(format!("{date}T00:00:00"));
    }
    let mut morceaux = reste.get(0..reste.len().min(8))?.split(':');
    let heure: u32 = morceaux.next()?.parse().ok()?;
    let minute: u32 = morceaux.next()?.parse().ok()?;
    let seconde: u32 = morceaux.next().map(|s| s.parse().ok()).unwrap_or(Some(0))?;
    if heure > 23 || minute > 59 || seconde > 59 {
        return None;
    }
    Some(format!("{date}T{heure:02}:{minute:02}:{seconde:02}"))
}

fn texte_ou_rien(valeur: &Option<String>) -> Option<&str> {
    valeur.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

fn ingerer_import_inner(
    connection: &Connection,
    clients: &[ClientImporte],
    transactions: &[TransactionImportee],
) -> Result<BilanIngestion, String> {
    let mut bilan = BilanIngestion::default();
    let aujourdhui = chrono::Utc::now().date_naive().to_string();
    let mut dossiers_touches: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for client in clients {
        let date_ouverture =
            normaliser_date(&client.date_ouverture_compte).unwrap_or_else(|| aujourdhui.clone());
        let categorie = match client.revenu_mensuel_declare {
            Some(revenu) => categoriser_par_inscription(connection, Some(revenu))?,
            None => Some(
                if client.personne_morale {
                    CATEGORIE_DEFAUT_PERSONNE_MORALE
                } else {
                    CATEGORIE_DEFAUT_PERSONNE_PHYSIQUE
                }
                .to_string(),
            ),
        };
        let existait: bool = connection
            .query_row("SELECT EXISTS(SELECT 1 FROM profil_clients WHERE id = ?1)", [&client.id], |row| row.get(0))
            .map_err(db_error)?;
        // Les champs facultatifs absents d'un import ne doivent pas effacer
        // ceux reçus par un import précédent (un fichier de transactions ne
        // porte ni ville ni profession) : COALESCE garde l'existant.
        connection
            .execute(
                "INSERT INTO profil_clients
                    (id, nom, prenoms, date_ouverture_compte, ville_domicile, profession, activite,
                     revenu_mensuel_declare, categorie_id, npi, compte_numero, date_derniere_maj)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, CURRENT_TIMESTAMP)
                 ON CONFLICT(id) DO UPDATE SET
                    nom = excluded.nom,
                    prenoms = excluded.prenoms,
                    date_ouverture_compte = excluded.date_ouverture_compte,
                    ville_domicile = COALESCE(excluded.ville_domicile, profil_clients.ville_domicile),
                    profession = COALESCE(excluded.profession, profil_clients.profession),
                    activite = COALESCE(excluded.activite, profil_clients.activite),
                    revenu_mensuel_declare = COALESCE(excluded.revenu_mensuel_declare, profil_clients.revenu_mensuel_declare),
                    categorie_id = CASE
                        WHEN excluded.revenu_mensuel_declare IS NOT NULL THEN excluded.categorie_id
                        ELSE COALESCE(profil_clients.categorie_id, excluded.categorie_id)
                    END,
                    npi = COALESCE(excluded.npi, profil_clients.npi),
                    compte_numero = excluded.compte_numero,
                    date_derniere_maj = CURRENT_TIMESTAMP",
                params![
                    client.id,
                    client.nom.trim(),
                    client.prenoms.trim(),
                    date_ouverture,
                    texte_ou_rien(&client.ville_domicile),
                    texte_ou_rien(&client.profession),
                    texte_ou_rien(&client.activite),
                    client.revenu_mensuel_declare,
                    categorie,
                    texte_ou_rien(&client.identifiant_fort),
                    client.compte_numero,
                ],
            )
            .map_err(db_error)?;
        if existait {
            bilan.clients_mis_a_jour += 1;
        } else {
            bilan.clients_crees += 1;
        }
        dossiers_touches.insert(client.id.clone());
    }

    for transaction in transactions {
        let refus = |motif: String| (transaction.id.clone(), motif);
        let Some(horodatage) = normaliser_horodatage(&transaction.horodatage) else {
            bilan.transactions_ecartees.push(refus(format!(
                "date d'opération illisible pour le profilage : {} (attendu AAAA-MM-JJ HH:MM:SS)",
                transaction.horodatage
            )));
            continue;
        };
        if !matches!(transaction.type_operation.as_str(), "depot" | "retrait" | "virement") {
            bilan.transactions_ecartees.push(refus(format!(
                "type d'opération inconnu : {}",
                transaction.type_operation
            )));
            continue;
        }
        if !(transaction.montant.is_finite() && transaction.montant > 0.0) {
            bilan.transactions_ecartees.push(refus("montant non strictement positif".to_string()));
            continue;
        }
        let dossier_connu: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM profil_clients WHERE id = ?1)",
                [&transaction.client_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !dossier_connu {
            bilan.transactions_ecartees.push(refus(format!(
                "dossier de profilage inconnu : {}",
                transaction.client_id
            )));
            continue;
        }
        // Le mois relatif est recalculé plus bas pour tout le dossier : 0
        // n'est qu'une valeur d'attente.
        connection
            .execute(
                "INSERT INTO profil_transactions
                    (id, client_id, horodatage, canal, type_operation, montant, ville, mois_relatif,
                     compte_contrepartie, pays_contrepartie)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6,
                         COALESCE(?7, (SELECT ville_domicile FROM profil_clients WHERE id = ?2), 'Non renseignée'),
                         0, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                    hors_profil = 0,
                    client_id = excluded.client_id,
                    horodatage = excluded.horodatage,
                    canal = excluded.canal,
                    type_operation = excluded.type_operation,
                    montant = excluded.montant,
                    ville = excluded.ville,
                    compte_contrepartie = excluded.compte_contrepartie,
                    pays_contrepartie = excluded.pays_contrepartie",
                params![
                    transaction.id,
                    transaction.client_id,
                    horodatage,
                    transaction.canal,
                    transaction.type_operation,
                    transaction.montant,
                    texte_ou_rien(&transaction.ville),
                    texte_ou_rien(&transaction.compte_contrepartie),
                    texte_ou_rien(&transaction.pays_contrepartie),
                ],
            )
            .map_err(db_error)?;
        bilan.transactions_transmises += 1;
        dossiers_touches.insert(transaction.client_id.clone());
    }

    // Mois relatif recalculé sur tout le dossier, pas seulement sur les
    // lignes de ce lot : une date d'ouverture corrigée par un import de
    // comptes ultérieur doit déplacer aussi les opérations déjà reçues entre
    // fenêtre de baseline et fenêtre de test. Même formule que demo.rs.
    for dossier in &dossiers_touches {
        connection
            .execute(
                "UPDATE profil_transactions
                    SET mois_relatif = (
                        SELECT (CAST(substr(profil_transactions.horodatage, 1, 4) AS INTEGER)
                                - CAST(substr(c.date_ouverture_compte, 1, 4) AS INTEGER)) * 12
                             + (CAST(substr(profil_transactions.horodatage, 6, 2) AS INTEGER)
                                - CAST(substr(c.date_ouverture_compte, 6, 2) AS INTEGER)) + 1
                          FROM profil_clients c
                         WHERE c.id = profil_transactions.client_id
                    )
                  WHERE client_id = ?1",
                [dossier],
            )
            .map_err(db_error)?;
    }

    Ok(bilan)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionExport {
    pub client_id: String,
    pub client_nom_complet: String,
    pub horodatage: String,
    pub montant: f64,
}

fn appliquer_reevaluation(connection: &Connection, reevaluation_id: &str) -> Result<(), String> {
    let (client_id, ancien_seuil, nouveau_seuil): (String, f64, f64) = connection
        .query_row(
            "SELECT client_id, ancien_seuil, nouveau_seuil FROM profil_reevaluations WHERE id = ?1",
            [reevaluation_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(db_error)?;

    let transactions = fetch_transactions(
        connection,
        &client_id,
        MOIS_DEBUT_TEST - MOIS_FENETRE_REEVALUATION,
        i64::MAX,
    )?;
    let baseline = calculer_baseline(&transactions, MOIS_FENETRE_REEVALUATION);
    let confiance = confiance_pour(baseline.nb_transactions_baseline);
    enregistrer_baseline(connection, &client_id, &baseline, Some(ancien_seuil))?;
    connection
        .execute(
            "UPDATE profil_clients SET confiance = ?2, date_derniere_maj = CURRENT_TIMESTAMP WHERE id = ?1",
            params![client_id, confiance],
        )
        .map_err(db_error)?;
    let _ = nouveau_seuil; // le nouveau seuil réel est recalculé depuis la baseline recalculée
    Ok(())
}

fn confiance_pour(nb_transactions: usize) -> &'static str {
    if nb_transactions >= MIN_TX_BASELINE_CONFIANCE {
        "etabli"
    } else {
        "en_construction"
    }
}

fn enregistrer_baseline(
    connection: &Connection,
    client_id: &str,
    baseline: &Baseline,
    seuil_precedent: Option<f64>,
) -> Result<(), String> {
    let villes_json = serde_json::to_string(&baseline.villes_habituelles).map_err(|e| e.to_string())?;
    let canaux_json = serde_json::to_string(&baseline.canaux_habituels).map_err(|e| e.to_string())?;
    let beneficiaires_json =
        serde_json::to_string(&baseline.beneficiaires_habituels).map_err(|e| e.to_string())?;
    connection
        .execute(
            "INSERT INTO profil_baseline (
                client_id, mediane, q1, q3, iqr, q1_journalier, q3_journalier, iqr_journalier,
                frequence_mensuelle, heure_mediane, villes_habituelles_json, canaux_habituels_json,
                nb_transactions_baseline, seuil_precedent, beneficiaires_habituels_json, date_calcul
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, CURRENT_TIMESTAMP)
             ON CONFLICT(client_id) DO UPDATE SET
                mediane = excluded.mediane, q1 = excluded.q1, q3 = excluded.q3, iqr = excluded.iqr,
                q1_journalier = excluded.q1_journalier, q3_journalier = excluded.q3_journalier,
                iqr_journalier = excluded.iqr_journalier, frequence_mensuelle = excluded.frequence_mensuelle,
                heure_mediane = excluded.heure_mediane, villes_habituelles_json = excluded.villes_habituelles_json,
                canaux_habituels_json = excluded.canaux_habituels_json,
                nb_transactions_baseline = excluded.nb_transactions_baseline,
                seuil_precedent = COALESCE(?14, profil_baseline.seuil_precedent),
                beneficiaires_habituels_json = excluded.beneficiaires_habituels_json,
                date_calcul = excluded.date_calcul",
            params![
                client_id, baseline.mediane, baseline.q1, baseline.q3, baseline.iqr,
                baseline.q1_journalier, baseline.q3_journalier, baseline.iqr_journalier,
                baseline.frequence_mensuelle, baseline.heure_mediane, villes_json, canaux_json,
                baseline.nb_transactions_baseline as i64, seuil_precedent, beneficiaires_json,
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

fn enregistrer_alerte(
    connection: &Connection,
    client_id: &str,
    alerte: &AlerteDetectee,
    etage: &str,
    reference_legale: Option<&str>,
) -> Result<(), String> {
    // Id déterministe : une même transaction/type ne produit jamais deux
    // lignes, une nouvelle détection ne duplique pas ce qui existe déjà.
    let id = format!(
        "pa_{client_id}_{}_{}",
        alerte.transaction_id.as_deref().unwrap_or("cumul"),
        alerte.type_alerte
    );
    connection
        .execute(
            "INSERT OR IGNORE INTO profil_alertes
                (id, client_id, transaction_id, type_alerte, etage, motif, reference_legale, detecte_le)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, CURRENT_TIMESTAMP)
             ON CONFLICT(id) DO UPDATE SET motif = excluded.motif
             WHERE profil_alertes.statut = 'ouverte' AND profil_alertes.motif <> excluded.motif",
            params![
                id, client_id, alerte.transaction_id, alerte.type_alerte, etage, alerte.motif, reference_legale
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

// --- Consolidation par personne ---------------------------------------------

/// Rattache les dossiers de profilage aux groupes d'identité confirmés par un
/// agent (voir `IdentityState::groupes_identite`). Le rapprochement se fait
/// sur les identifiants forts (NPI, numéro de pièce) : les deux modules ne
/// partagent pas d'identifiant de dossier, et ne doivent pas en partager —
/// ils vivent dans deux bases distinctes et évoluent séparément.
///
/// Renvoie le nombre de dossiers de profilage effectivement consolidés.
fn appliquer_groupes_inner(
    connection: &Connection,
    groupes: &[(String, Vec<String>)],
) -> Result<usize, String> {
    // On repart d'une table propre : une fusion annulée côté identité doit
    // faire disparaître la consolidation, jamais la laisser traîner.
    connection
        .execute("UPDATE profil_clients SET identite_consolidee = NULL", [])
        .map_err(db_error)?;

    let mut consolides = 0;
    for (identifiant_groupe, cles) in groupes {
        for cle in cles {
            let cle = cle.trim();
            if cle.is_empty() {
                continue;
            }
            consolides += connection
                .execute(
                    "UPDATE profil_clients
                     SET identite_consolidee = ?2, date_derniere_maj = CURRENT_TIMESTAMP
                     WHERE (npi = ?1 OR numero_piece = ?1) AND identite_consolidee IS NULL",
                    params![cle, identifiant_groupe],
                )
                .map_err(db_error)?;
        }
    }
    Ok(consolides)
}

/// Clé d'agrégation d'un client : son identité consolidée si un agent a
/// confirmé une fusion, son propre dossier sinon.
fn cle_agregation(connection: &Connection, client_id: &str) -> Result<String, String> {
    let consolidee: Option<String> = connection
        .query_row(
            "SELECT identite_consolidee FROM profil_clients WHERE id = ?1",
            [client_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    Ok(consolidee.unwrap_or_else(|| client_id.to_string()))
}

/// Dossiers rattachés à une même clé d'agrégation.
fn membres_de(connection: &Connection, cle: &str) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id FROM profil_clients
              WHERE identite_consolidee = ?1 OR (identite_consolidee IS NULL AND id = ?1)
              ORDER BY id",
        )
        .map_err(db_error)?;
    let ids = statement
        .query_map([cle], |row| row.get::<_, String>(0))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(ids)
}

/// Cumul journalier apprécié PAR PERSONNE, tous comptes confondus.
///
/// C'est la règle qui ferme le fractionnement entre les comptes d'un même
/// titulaire : chaque dépôt pris isolément peut rester sous le seuil, le
/// cumul de la personne ne le reste pas. Les seuils sont ceux de
/// REFERENCE_CODAGE.md, appliqués tels quels.
fn detecter_cumul_consolide(connection: &Connection) -> Result<usize, String> {
    // Les virements internes sont exclus du cumul : déplacer des fonds entre
    // deux de ses propres comptes n'est pas une opération économique, et les
    // compter gonflerait artificiellement le cumul d'une personne dont les
    // comptes viennent justement d'être consolidés.
    let mut statement = connection
        .prepare(
            "WITH operations AS (
                SELECT c.id AS dossier,
                       COALESCE(c.identite_consolidee, c.id) AS cle,
                       substr(t.horodatage, 1, 10) AS jour,
                       t.montant,
                       EXISTS(
                           SELECT 1 FROM profil_clients membre
                            WHERE COALESCE(membre.identite_consolidee, membre.id)
                                  = COALESCE(c.identite_consolidee, c.id)
                              AND membre.compte_numero IS NOT NULL
                              AND membre.compte_numero = t.compte_contrepartie
                       ) AS interne
                  FROM profil_operations_actives t
                  JOIN profil_clients c ON c.id = t.client_id
             )
             SELECT cle, jour, SUM(montant), COUNT(*), COUNT(DISTINCT dossier), MIN(dossier)
               FROM operations
              WHERE interne = 0
              GROUP BY cle, jour
             HAVING SUM(montant) >= ?1",
        )
        .map_err(db_error)?;

    let lignes: Vec<(String, String, f64, i64, i64, String)> = statement
        .query_map([SEUIL_CUMUL_IDENTIFICATION_RENFORCEE], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let mut signales = 0;
    for (cle, jour, cumul, nb_operations, nb_dossiers, dossier_referent) in lignes {
        let (type_alerte, reference, exigence) = if cumul >= SEUIL_CUMUL_DECLARATION {
            (
                "cumul_consolide_declaration",
                "Loi 2024-01, art. 17 i) ; Décision 021/2023, art. 8",
                "déclaration obligatoire",
            )
        } else {
            (
                "cumul_consolide_identification_renforcee",
                "Décision 021/2023, art. 3",
                "identification renforcée obligatoire avant exécution",
            )
        };

        // Le détail compte autant que le déclenchement : l'agent doit voir
        // d'où vient le cumul, sinon il ne peut ni l'expliquer ni le défendre.
        let repartition = repartition_par_dossier(connection, &cle, &jour)?;
        let motif = format!(
            "Cumul du {jour} apprécié par personne : {} sur {nb_operations} opération(s) \
             réparties sur {nb_dossiers} dossier(s) — {exigence}. Répartition : {repartition}",
            formater_fcfa(cumul)
        );

        let id = format!("pc_{cle}_{jour}_{type_alerte}");
        signales += connection
            .execute(
                "INSERT OR IGNORE INTO profil_alertes
                    (id, client_id, transaction_id, type_alerte, etage, motif, reference_legale, detecte_le)
                 VALUES (?1, ?2, NULL, ?3, 'reglementaire', ?4, ?5, CURRENT_TIMESTAMP)",
                params![id, dossier_referent, type_alerte, motif, reference],
            )
            .map_err(db_error)?;
    }
    Ok(signales)
}

/// Toutes les opérations de la personne consolidée, du plus récent au plus
/// ancien, avec le drapeau `interne` calculé de la même manière que dans le
/// moteur : la contrepartie est un autre compte de la même personne.
fn transactions_detaillees(connection: &Connection, cle: &str) -> Result<Vec<TransactionDetail>, String> {
    let mut statement = connection
        .prepare(
            "SELECT t.id, t.horodatage, t.canal, t.type_operation, t.montant, t.ville,
                    t.compte_contrepartie, c.compte_numero,
                    EXISTS(
                        SELECT 1 FROM profil_clients membre
                         WHERE COALESCE(membre.identite_consolidee, membre.id) = ?1
                           AND membre.compte_numero IS NOT NULL
                           AND membre.compte_numero = t.compte_contrepartie
                    ),
                    t.pays_contrepartie
               FROM profil_operations_actives t
               JOIN profil_clients c ON c.id = t.client_id
              WHERE COALESCE(c.identite_consolidee, c.id) = ?1
              ORDER BY t.horodatage DESC",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map([cle], |row| {
            Ok(TransactionDetail {
                id: row.get(0)?,
                horodatage: row.get(1)?,
                canal: row.get(2)?,
                type_operation: row.get(3)?,
                montant: row.get(4)?,
                ville: row.get(5)?,
                compte_contrepartie: row.get(6)?,
                compte_numero: row.get(7)?,
                interne: row.get::<_, i64>(8)? == 1,
                pays_contrepartie: row.get(9)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

/// Ne compte que les virements : un dépôt ou un retrait n'a pas de
/// contrepartie au sens où l'entend ce résumé.
fn resumer_virements(transactions: &[TransactionDetail]) -> ResumeVirements {
    let mut resume = ResumeVirements {
        nb_internes: 0,
        montant_interne: 0.0,
        nb_externes: 0,
        montant_externe: 0.0,
        beneficiaires_distincts: 0,
    };
    let mut beneficiaires: Vec<&str> = Vec::new();
    for transaction in transactions.iter().filter(|t| t.type_operation == "virement") {
        if transaction.interne {
            resume.nb_internes += 1;
            resume.montant_interne += transaction.montant;
        } else {
            resume.nb_externes += 1;
            resume.montant_externe += transaction.montant;
            if let Some(compte) = transaction.compte_contrepartie.as_deref() {
                if !beneficiaires.contains(&compte) {
                    beneficiaires.push(compte);
                }
            }
        }
    }
    resume.beneficiaires_distincts = beneficiaires.len() as i64;
    resume
}

fn repartition_par_dossier(connection: &Connection, cle: &str, jour: &str) -> Result<String, String> {
    let mut statement = connection
        .prepare(
            "SELECT c.nom, c.prenoms, COALESCE(c.compte_numero, c.id), SUM(t.montant)
               FROM profil_operations_actives t
               JOIN profil_clients c ON c.id = t.client_id
              WHERE COALESCE(c.identite_consolidee, c.id) = ?1
                AND substr(t.horodatage, 1, 10) = ?2
                AND NOT EXISTS(
                    SELECT 1 FROM profil_clients membre
                     WHERE COALESCE(membre.identite_consolidee, membre.id) = ?1
                       AND membre.compte_numero IS NOT NULL
                       AND membre.compte_numero = t.compte_contrepartie
                )
              GROUP BY c.id
              ORDER BY c.id",
        )
        .map_err(db_error)?;
    let parts: Vec<String> = statement
        .query_map(params![cle, jour], |row| {
            let nom: String = row.get(0)?;
            let prenoms: String = row.get(1)?;
            let compte: String = row.get(2)?;
            let montant: f64 = row.get(3)?;
            Ok(format!("{nom} {prenoms} ({compte}) {}", formater_fcfa(montant)))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(parts.join(" + "))
}

fn formater_fcfa(montant: f64) -> String {
    let entier = format!("{:.0}", montant.abs());
    let mut avec_separateurs = String::with_capacity(entier.len() + entier.len() / 3);
    for (i, c) in entier.chars().enumerate() {
        if i > 0 && (entier.len() - i) % 3 == 0 {
            avec_separateurs.push(' ');
        }
        avec_separateurs.push(c);
    }
    format!("{avec_separateurs} FCFA")
}

// --- Catégorisation ---------------------------------------------------------

/// Rattache un client à la catégorie de référence dont le montant médian est
/// le plus proche de son revenu mensuel déclaré à l'inscription — seul champ
/// disponible pour un client sans historique. Choix documenté, provisoire
/// par construction (art. 6, Instruction 001-03-2025 : intégration d'une
/// information nouvelle sous 30 jours) : à affiner dès que la baseline
/// propre au client existe, qui prend alors le pas (voir `detecter_tout`).
fn categoriser_par_inscription(connection: &Connection, revenu_declare: Option<f64>) -> Result<Option<String>, String> {
    let Some(revenu) = revenu_declare else { return Ok(None) };
    let mut statement = connection
        .prepare("SELECT id, montant_median_reference FROM profil_categories ORDER BY ordre")
        .map_err(db_error)?;
    let categories: Vec<(String, f64)> = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?)))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    let plus_proche = categories
        .into_iter()
        .min_by(|(_, a), (_, b)| (a - revenu).abs().partial_cmp(&(b - revenu).abs()).unwrap());
    Ok(plus_proche.map(|(id, _)| id))
}

// --- Orchestration ----------------------------------------------------------

fn detecter_tout_inner(connection: &Connection) -> Result<usize, String> {
    let mut signales = 0;
    let mut cles_traitees: std::collections::HashSet<String> = std::collections::HashSet::new();

    let mut statement = connection
        .prepare("SELECT id, revenu_mensuel_declare, categorie_id FROM profil_clients")
        .map_err(db_error)?;
    let clients: Vec<(String, Option<f64>, Option<String>)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    for (client_id, revenu_declare, categorie_actuelle) in &clients {
        // Tout se calcule sur la personne consolidée, pas sur le dossier.
        let cle = cle_agregation(connection, client_id)?;
        let train = nettoyer_train(fetch_transactions_consolide(
            connection,
            &cle,
            MOIS_DEBUT_BASELINE,
            MOIS_FIN_BASELINE,
        )?);

        // Seuils légaux absolus : ils s'appliquent dès la première opération,
        // avec ou sans baseline. Évalués AVANT le test de baseline, sinon un
        // client tout juste importé, sans historique, échapperait au seuil
        // espèces et aux juridictions à risque.
        for alerte in detecter_reglementaire(connection, client_id)? {
            enregistrer_alerte(
                connection,
                client_id,
                &alerte,
                "reglementaire",
                Some("Décision n°003/28-03-2024/CM/UMOA, art. 4"),
            )?;
            signales += 1;
        }

        for alerte in detecter_juridictions_risque(connection, client_id)? {
            enregistrer_alerte(connection, client_id, &alerte, "reglementaire", Some("Loi 2024-01, art. 29"))?;
            signales += 1;
        }

        if train.is_empty() {
            // Une annulation peut avoir retiré tout l’historique de référence.
            connection.execute("DELETE FROM profil_baseline WHERE client_id = ?1", [client_id]).map_err(db_error)?;
            connection.execute(
                "UPDATE profil_clients SET confiance = 'en_construction'
                 WHERE id = ?1 AND confiance <> 'en_construction'", [client_id],
            ).map_err(db_error)?;
            // Aucune baseline exploitable : client trop récent. Il reste (ou
            // devient) catégorisé sur les seules informations d'inscription.
            if categorie_actuelle.is_none() {
                if let Some(categorie) = categoriser_par_inscription(connection, *revenu_declare)? {
                    connection
                        .execute(
                            "UPDATE profil_clients SET categorie_id = ?2, date_derniere_maj = CURRENT_TIMESTAMP WHERE id = ?1",
                            params![client_id, categorie],
                        )
                        .map_err(db_error)?;
                }
            }
            continue;
        }

        let duree = MOIS_FIN_BASELINE - MOIS_DEBUT_BASELINE + 1;
        let baseline = calculer_baseline(&train, duree);
        let confiance = confiance_pour(baseline.nb_transactions_baseline);
        enregistrer_baseline(connection, client_id, &baseline, None)?;
        connection
            .execute(
                "UPDATE profil_clients SET confiance = ?2, date_derniere_maj = CURRENT_TIMESTAMP WHERE id = ?1",
                params![client_id, confiance],
            )
            .map_err(db_error)?;

        // Les alertes comportementales portent sur la personne : on ne les
        // produit qu'une fois par identité consolidée, rattachées au dossier
        // référent, sinon deux dossiers fusionnés généreraient deux alertes
        // pour la même opération.
        if cles_traitees.insert(cle.clone()) {
            let referent = membres_de(connection, &cle)?
                .first()
                .cloned()
                .unwrap_or_else(|| client_id.clone());

            let test = fetch_transactions_consolide(connection, &cle, MOIS_DEBUT_TEST, i64::MAX)?;
            let activite: String = connection.query_row(
                "SELECT COALESCE(profession,'') || ' ' || COALESCE(activite,'') FROM profil_clients WHERE id=?1",
                [&referent], |row| row.get(0)).map_err(db_error)?;
            let texte = activite.to_lowercase();
            let saisonnier = ["saisonn", "agric", "récolte", "recolte", "élevage", "éleveur", "culture de"]
                .iter().any(|terme| texte.contains(*terme));
            for alerte in evaluer_transactions(&test, &baseline, &train, saisonnier) {
                enregistrer_alerte(connection, &referent, &alerte, "comportemental", None)?;
                signales += 1;
            }
        }

    }

    // Cumul journalier par personne : c'est cette passe qui ferme le
    // fractionnement entre les comptes d'un même titulaire.
    signales += detecter_cumul_consolide(connection)?;

    Ok(signales)
}

fn proposer_reevaluations_inner(connection: &Connection) -> Result<usize, String> {
    let mut signales = 0;
    let mut statement = connection
        .prepare(
            "SELECT c.id, b.q3, b.iqr, b.mediane
               FROM profil_clients c
               JOIN profil_baseline b ON b.client_id = c.id
              WHERE c.confiance = 'etabli'",
        )
        .map_err(db_error)?;
    let clients: Vec<(String, f64, f64, f64)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    for (client_id, q3_origine, iqr_origine, mediane_origine) in clients {
        let ancien_seuil = seuil_robuste(q3_origine, iqr_origine);

        let fenetre = fetch_transactions(
            &connection,
            &client_id,
            MOIS_DEBUT_TEST - MOIS_FENETRE_REEVALUATION,
            i64::MAX,
        )?;
        if fenetre.len() < MIN_TX_BASELINE_CONFIANCE {
            continue;
        }

        // Garde-fou : une fenêtre récente qui contient déjà une transaction
        // alertée ne "justifie" rien, elle EST le sujet de l'alerte.
        let ids_fenetre: std::collections::HashSet<&str> =
            fenetre.iter().map(|t| t.id.as_str()).collect();
        let deja_alertee: bool = connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM profil_alertes
                    WHERE client_id = ?1 AND statut = 'ouverte' AND transaction_id IS NOT NULL
                 )",
                [&client_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if deja_alertee {
            // Vérifie que l'alerte ouverte porte bien sur une transaction de
            // la fenêtre récente avant d'écarter la proposition.
            let mut stmt = connection
                .prepare(
                    "SELECT transaction_id FROM profil_alertes
                     WHERE client_id = ?1 AND statut = 'ouverte' AND transaction_id IS NOT NULL",
                )
                .map_err(db_error)?;
            let ids_alertes: Vec<String> = stmt
                .query_map([&client_id], |row| row.get(0))
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?;
            if ids_alertes.iter().any(|id| ids_fenetre.contains(id.as_str())) {
                continue;
            }
        }

        let baseline_recente = calculer_baseline(&fenetre, MOIS_FENETRE_REEVALUATION);
        let nouveau_seuil = seuil_montant(&baseline_recente);
        if ancien_seuil <= 0.0 || mediane_origine <= 0.0 {
            continue;
        }
        // Déclenchement fondé sur la MÉDIANE, pas sur Q3+k×IQR : la fenêtre
        // d'origine (mois 4-18) et la fenêtre récente se recouvrent
        // partiellement dès qu'un changement progressif traverse les deux,
        // ce qui rend la distribution bimodale et gonfle artificiellement
        // l'IQR bien au delà du changement réel. La médiane reste fiable
        // dans ce cas. Les seuils Q3+k×IQR sont conservés pour information :
        // ce sont eux que l'agent verra appliqués si la réévaluation est
        // approuvée.
        let variation_pct = (baseline_recente.mediane - mediane_origine) / mediane_origine * 100.0;
        if variation_pct.abs() < SEUIL_REEVALUATION_VARIATION_PCT {
            continue;
        }

        let id = format!("re_{client_id}");
        let motif = format!(
            "Comportement des {MOIS_FENETRE_REEVALUATION} derniers mois durablement différent de la \
             baseline d'origine, sans alerte associée sur cette période : montant médian passé de \
             {mediane_origine:.0} à {:.0} FCFA ({variation_pct:+.0} %) ; seuil d'alerte recalculé \
             {ancien_seuil:.0} -> {nouveau_seuil:.0} FCFA.",
            baseline_recente.mediane
        );
        connection
            .execute(
                "INSERT INTO profil_reevaluations
                    (id, client_id, ancien_seuil, nouveau_seuil, variation_pct, motif, date_proposition)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, CURRENT_TIMESTAMP)
                 ON CONFLICT(client_id, statut_validation) DO UPDATE SET
                    nouveau_seuil = excluded.nouveau_seuil,
                    variation_pct = excluded.variation_pct,
                    motif = excluded.motif,
                    date_proposition = excluded.date_proposition
                 WHERE profil_reevaluations.statut_validation = 'a_valider'",
                params![id, client_id, ancien_seuil, nouveau_seuil, variation_pct, motif],
            )
            .map_err(db_error)?;
        signales += 1;
    }

    Ok(signales)
}

pub(crate) fn db_error(error: rusqlite::Error) -> String {
    format!("Erreur SQLite profilage : {error}")
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> String {
    "La base de profilage est indisponible".to_string()
}

fn initialize(connection: &Connection, donnees_demo: bool) -> Result<(), String> {
    connection.execute_batch(SCHEMA).map_err(db_error)?;

    let version = crate::schema_version::version_courante(connection)?;
    // Migrations appliquées dans l'ordre, chacune une seule fois : une base
    // déjà à la version 1 ne rejoue pas la reconstruction de table.
    if version < 1 {
        connection.execute_batch(CONSOLIDATION).map_err(db_error)?;
    }
    if version < 2 {
        connection.execute_batch(VIREMENTS).map_err(db_error)?;
    }
    if version < 3 {
        connection.execute_batch(JURIDICTIONS).map_err(db_error)?;
    }
    if version < 4 {
        // Correctif de dérive de migration : sur une base déjà passée en
        // version 1 avant que `compte_numero` ne soit ajouté à la migration
        // 011, la colonne n'a jamais été créée (le garde-fou empêche de
        // rejouer une migration déjà marquée appliquée). Vérifié par son nom
        // plutôt que rejoué en aveugle : une base saine ne doit pas se voir
        // proposer deux fois la même colonne.
        ajouter_colonne_si_absente(connection, "profil_clients", "compte_numero", "TEXT")?;
    }
    if version < 5 {
        ajouter_colonne_si_absente(connection, "profil_transactions", "hors_profil", "INTEGER NOT NULL DEFAULT 0")?;
        connection.execute_batch(
            "CREATE VIEW IF NOT EXISTS profil_operations_actives AS
             SELECT * FROM profil_transactions WHERE hors_profil = 0;"
        ).map_err(db_error)?;
    }
    if version < VERSION_SCHEMA {
        crate::schema_version::definir_version(connection, VERSION_SCHEMA)?;
    }

    // Les catégories sont le référentiel de rattachement des clients
    // (`categoriser_par_inscription`) : chargées même sans démonstration.
    let nb_categories: i64 = connection
        .query_row("SELECT COUNT(*) FROM profil_categories", [], |row| row.get(0))
        .map_err(db_error)?;
    if nb_categories == 0 {
        demo::seed_categories(connection)?;
    }

    let nb_clients: i64 = connection
        .query_row("SELECT COUNT(*) FROM profil_clients", [], |row| row.get(0))
        .map_err(db_error)?;
    if donnees_demo && nb_clients == 0 {
        demo::seed_demo(connection)?;
    }
    Ok(())
}

/// Ajoute une colonne seulement si elle n'existe pas déjà, en l'inspectant
/// via `PRAGMA table_info` plutôt qu'en rejouant une migration marquée
/// appliquée. Nécessaire quand une base a franchi le garde-fou de version
/// avant qu'une colonne ne soit ajoutée après coup au fichier de migration.
fn ajouter_colonne_si_absente(
    connection: &Connection,
    table: &str,
    colonne: &str,
    type_sql: &str,
) -> Result<(), String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(db_error)?;
    let existe = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(db_error)?
        .filter_map(Result::ok)
        .any(|nom| nom == colonne);
    if !existe {
        connection
            .execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {colonne} {type_sql}"))
            .map_err(db_error)?;
    }
    Ok(())
}

mod demo;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn historique_constant_conserve_une_marge() {
        let depot = |j, montant| TransactionLue {
            id:format!("T{j}"), horodatage:format!("2026-01-{j:02}T10:00:00"),
            canal:"mobile".into(), type_operation:"depot".into(), montant, ville:"Test".into(),
            compte_contrepartie:None, interne:false, pays_contrepartie:None,
        };
        let train: Vec<_> = (1..=12).map(|i| depot(i,100_000.0)).collect();
        let b = calculer_baseline(&train, 1);
        let cas = [depot(13,100_001.0), depot(14,120_000.0), depot(15,120_001.0)];
        let alertes = evaluer_transactions(&cas,&b,&train,false);
        assert_eq!(alertes.len(),1);
        for texte in ["médiane 100000", "120000 FCFA", "observé 120001", "confiance faible", "n’aurait pas alerté"] {
            assert!(alertes[0].motif.contains(texte), "{}", alertes[0].motif);
        }
        assert_eq!(seuil_robuste(100_000.0, 0.0), 120_000.0);
        assert_eq!(seuil_robuste(100_000.0, 10_000.0), 130_000.0);
    }

    #[test]
    fn ajouter_colonne_si_absente_est_reellement_idempotente() {
        let connection = Connection::open_in_memory().expect("connexion en mémoire");
        connection
            .execute_batch("CREATE TABLE exemple (id TEXT PRIMARY KEY)")
            .expect("table de test");

        ajouter_colonne_si_absente(&connection, "exemple", "compte_numero", "TEXT")
            .expect("premier ajout");
        let colonnes = |c: &Connection| -> Vec<String> {
            let mut statement = c.prepare("PRAGMA table_info(exemple)").unwrap();
            statement
                .query_map([], |row| row.get::<_, String>(1))
                .unwrap()
                .filter_map(Result::ok)
                .collect()
        };
        assert!(colonnes(&connection).contains(&"compte_numero".to_string()));

        // Rejouée sur une base qui a déjà la colonne : ne doit jamais échouer
        // avec « duplicate column name », contrairement à un ALTER TABLE nu.
        ajouter_colonne_si_absente(&connection, "exemple", "compte_numero", "TEXT")
            .expect("deuxième appel, idempotent");
    }

    /// Reproduit la dérive réellement rencontrée : une base qui a franchi le
    /// garde-fou de version 1 avant que `compte_numero` ne soit ajouté au
    /// fichier de migration 011 ne doit pas rester bloquée pour autant.
    #[test]
    fn une_base_ayant_deja_saute_letape_011_recupere_la_colonne_manquante() {
        let connection = Connection::open_in_memory().expect("connexion en mémoire");
        connection.execute_batch(SCHEMA).expect("schéma de base");
        // Simule l'état réel observé : npi/numero_piece/identite_consolidee
        // présents (une partie de la migration 011 avait tourné), mais pas
        // compte_numero (ajouté après coup au fichier), et la version déjà
        // marquée à 1 pour ne plus jamais rejouer 011.
        connection
            .execute_batch(
                "ALTER TABLE profil_clients ADD COLUMN npi TEXT;
                 ALTER TABLE profil_clients ADD COLUMN numero_piece TEXT;
                 ALTER TABLE profil_clients ADD COLUMN identite_consolidee TEXT;
                 PRAGMA user_version = 1;",
            )
            .expect("état simulé de la dérive");

        initialize(&connection, true).expect("l'initialisation doit combler la colonne manquante");

        let mut statement = connection.prepare("PRAGMA table_info(profil_clients)").unwrap();
        let colonnes: Vec<String> = statement
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .filter_map(Result::ok)
            .collect();
        assert!(colonnes.contains(&"compte_numero".to_string()));
    }

    #[test]
    fn categories_bootstrapees_et_diallo_categorisee_a_linscription() {
        let state = ProfilageState::in_memory().expect("base profilage");
        let categories = state.categories().expect("catégories");
        assert_eq!(categories.len(), 5);

        state.detecter_tout().expect("détection");
        let clients = state.clients().expect("clients");
        let diallo = clients.iter().find(|c| c.id == "pc-diallo").expect("Diallo présente");
        assert_eq!(
            diallo.categorie_id.as_deref(),
            Some("cat-service-public"),
            "revenu déclaré 220k FCFA doit rattacher au segment le plus proche (210k)"
        );
        assert_eq!(diallo.confiance, "en_construction");
        assert_eq!(diallo.nb_transactions_baseline, None);
    }

    #[test]
    fn kouassi_produit_une_alerte_de_depassement_montant() {
        let state = ProfilageState::in_memory().expect("base profilage");
        state.detecter_tout().expect("détection");
        let alertes = state.alertes().expect("alertes");
        let kouassi = alertes
            .iter()
            .find(|a| a.client_id == "pc-kouassi" && a.type_alerte == "depassement_montant")
            .expect("KOUASSI doit produire une alerte de dépassement de montant");
        assert_eq!(kouassi.etage, "comportemental");
    }

    #[test]
    fn virement_vers_une_juridiction_a_risque_produit_lalerte_correspondante() {
        let state = ProfilageState::in_memory().expect("base profilage");
        state.detecter_tout().expect("détection");
        let alertes = state.alertes().expect("alertes");

        let kouassi = alertes
            .iter()
            .find(|a| a.client_id == "pc-kouassi" && a.type_alerte == "juridiction_haut_risque")
            .expect("KOUASSI doit produire une alerte liste noire (virement vers l'Iran)");
        assert_eq!(kouassi.etage, "reglementaire");
        assert!(kouassi.motif.contains("Iran"));

        let adeyemi = alertes
            .iter()
            .find(|a| a.client_id == "pc-adeyemi" && a.type_alerte == "juridiction_surveillance_renforcee")
            .expect("ADEYEMI doit produire une alerte liste grise (virement vers le Vietnam)");
        assert_eq!(adeyemi.etage, "reglementaire");
        assert!(adeyemi.motif.contains("Vietnam"));
    }

    #[test]
    fn classer_juridiction_ignore_accents_et_casse() {
        assert_eq!(classer_juridiction("iran").unwrap().0, "juridiction_haut_risque");
        assert_eq!(classer_juridiction("côte d'ivoire").unwrap().0, "juridiction_surveillance_renforcee");
        assert_eq!(classer_juridiction("BOSNIE-HERZEGOVINE").unwrap().0, "juridiction_surveillance_renforcee");
        assert!(classer_juridiction("Bénin").is_none());
        assert!(classer_juridiction("France").is_none());
    }

    #[test]
    fn adeyemi_produit_une_alerte_horaire() {
        let state = ProfilageState::in_memory().expect("base profilage");
        state.detecter_tout().expect("détection");
        let alertes = state.alertes().expect("alertes");
        assert!(
            alertes
                .iter()
                .any(|a| a.client_id == "pc-adeyemi" && a.type_alerte == "horaire_inhabituel"),
            "ADEYEMI doit produire une alerte horaire (dépôt guichet à 21h)"
        );
    }

    #[test]
    fn boukari_reste_en_construction_faute_de_baseline_suffisante() {
        let state = ProfilageState::in_memory().expect("base profilage");
        state.detecter_tout().expect("détection");
        let clients = state.clients().expect("clients");
        let boukari = clients.iter().find(|c| c.id == "pc-boukari").unwrap();
        assert_eq!(boukari.confiance, "en_construction");
        assert!(boukari.nb_transactions_baseline.unwrap_or(0) < MIN_TX_BASELINE_CONFIANCE as i64);
    }

    #[test]
    fn tossou_ne_produit_aucune_alerte_mais_devient_candidat_a_reevaluation() {
        let state = ProfilageState::in_memory().expect("base profilage");
        state.detecter_tout().expect("détection");
        let alertes = state.alertes().expect("alertes");
        assert!(
            !alertes.iter().any(|a| a.client_id == "pc-tossou"),
            "un changement organique et stable ne doit déclencher aucune alerte"
        );

        state.proposer_reevaluations().expect("proposition de réévaluation");
        let reevaluations = state.reevaluations().expect("liste réévaluations");
        let proposition = reevaluations
            .iter()
            .find(|r| r.client_id == "pc-tossou")
            .expect("TOSSOU doit être candidat à la réévaluation de seuil");
        assert_eq!(proposition.statut_validation, "a_valider");
        assert!(
            proposition.variation_pct > 30.0,
            "le montant médian récent doit être nettement supérieur à la baseline d'origine : {}",
            proposition.variation_pct
        );
    }

    #[test]
    fn le_fractionnement_entre_deux_dossiers_dune_meme_personne_est_rattrape() {
        let state = ProfilageState::in_memory().expect("base profilage");
        state.detecter_tout().expect("détection avant consolidation");

        // Tant que les deux dossiers sont jugés séparément, chaque dépôt du
        // 15/09 (8,5 M puis 8,2 M) reste sous le seuil d'identification
        // renforcée de 9 M : rien ne se déclenche. C'est exactement le
        // contournement que la consolidation doit fermer.
        let avant = state.alertes().expect("alertes avant");
        assert!(
            !avant.iter().any(|a| a.type_alerte.starts_with("cumul_consolide")),
            "aucun cumul légal ne doit être détecté tant que les dossiers sont séparés"
        );

        // L'agent confirme que les deux dossiers désignent la même personne.
        // Le groupe est transmis par sa clé forte (le NPI partagé).
        let consolides = state
            .appliquer_groupes(&[(
                "grp_ci_kouassi_1".to_string(),
                vec!["198806140352117".to_string()],
            )])
            .expect("consolidation");
        assert_eq!(consolides, 2, "les deux dossiers doivent être rattachés");

        let apres = state.alertes().expect("alertes après consolidation");
        let cumul = apres
            .iter()
            .find(|a| a.type_alerte == "cumul_consolide_declaration")
            .expect("le cumul par personne doit franchir le seuil de déclaration");
        assert_eq!(cumul.etage, "reglementaire");
        assert!(
            cumul.motif.contains("16 700 000 FCFA"),
            "le motif doit donner le cumul reconstitué : {}",
            cumul.motif
        );
        assert!(
            cumul.motif.contains("2 dossier"),
            "le motif doit dire sur combien de dossiers le cumul est réparti : {}",
            cumul.motif
        );
        assert!(
            cumul.motif.contains("CP-10801") && cumul.motif.contains("CP-10990"),
            "le motif doit détailler les comptes qui composent le cumul : {}",
            cumul.motif
        );
        assert_eq!(
            cumul.reference_legale.as_deref(),
            Some("Loi 2024-01, art. 17 i) ; Décision 021/2023, art. 8")
        );
    }

    #[test]
    fn un_virement_entre_ses_propres_comptes_ne_gonfle_pas_le_cumul_legal() {
        let state = ProfilageState::in_memory().expect("base profilage");
        state
            .appliquer_groupes(&[(
                "grp_ci_kouassi_1".to_string(),
                vec!["198806140352117".to_string()],
            )])
            .expect("consolidation");

        let alertes = state.alertes().expect("alertes");

        // Le 16/09, KOUASSI vire 4 000 000 de son compte CP-10801 vers son
        // propre compte CP-10990. Le même argent se déplace : aucun cumul
        // légal ne doit être déclenché ce jour là, alors que 4 M dépasseraient
        // le seuil d'identification renforcée s'ils étaient comptés.
        assert!(
            !alertes
                .iter()
                .any(|a| a.type_alerte.starts_with("cumul_consolide") && a.motif.contains("2026-09-16")),
            "un virement interne ne doit pas produire de cumul légal : {:?}",
            alertes.iter().map(|a| &a.motif).collect::<Vec<_>>()
        );

        // Il reste visible comme comportement, avec la mention explicite.
        let comportement = alertes
            .iter()
            .find(|a| a.etage == "comportemental" && a.motif.contains("virement interne"))
            .expect("le virement interne doit rester visible dans le profil");
        assert!(comportement.motif.contains("CP-10990"));
        assert!(comportement.motif.contains("hors cumul"));
    }

    #[test]
    fn la_consolidation_est_reversible_si_la_fusion_est_annulee() {
        let state = ProfilageState::in_memory().expect("base profilage");
        state
            .appliquer_groupes(&[(
                "grp_ci_kouassi_1".to_string(),
                vec!["198806140352117".to_string()],
            )])
            .expect("consolidation");
        assert!(state
            .alertes()
            .expect("alertes")
            .iter()
            .any(|a| a.type_alerte == "cumul_consolide_declaration"));

        // Plus aucun groupe transmis : les dossiers redeviennent indépendants.
        let consolides = state.appliquer_groupes(&[]).expect("dé-consolidation");
        assert_eq!(consolides, 0);
        let clients = state.clients().expect("clients");
        let kouassi = clients.iter().find(|c| c.id == "pc-kouassi").unwrap();
        assert!(kouassi.identite_consolidee.is_none());
    }

    #[test]
    fn reevaluation_geleee_apres_decision_et_jamais_appliquee_seule() {
        let state = ProfilageState::in_memory().expect("base profilage");
        state.detecter_tout().expect("détection");
        state.proposer_reevaluations().expect("proposition");
        let avant = state.reevaluations().expect("liste avant");
        let tossou = avant.iter().find(|r| r.client_id == "pc-tossou").unwrap();

        state
            .decider_reevaluation(&tossou.id, "approuve", "KOSSOU A.")
            .expect("approbation acceptée");

        let refus = state.decider_reevaluation(&tossou.id, "rejete", "ZINSOU M.");
        assert!(refus.is_err(), "une décision déjà tranchée ne doit plus pouvoir être modifiée");

        let clients = state.clients().expect("clients après approbation");
        let tossou_client = clients.iter().find(|c| c.id == "pc-tossou").unwrap();
        assert!(tossou_client.seuil_precedent.is_some(), "l'ancien seuil doit rester consultable");
    }

    /// Installation sans jeux fictifs : les catégories de
    /// référence sont chargées, aucun profil ni transaction fictifs.
    #[test]
    fn sans_demo_la_base_profilage_ne_garde_que_les_categories() {
        let state = ProfilageState::open(Path::new(":memory:"), false).expect("base sans démo");
        assert_eq!(state.categories().expect("catégories").len(), 5);
        assert!(state.clients().expect("clients").is_empty());

        state.detecter_tout().expect("détection sur base vide");
        assert!(state.alertes().expect("alertes").is_empty());

        let connection = state.connection.lock().expect("verrou");
        let transactions: i64 = connection
            .query_row("SELECT COUNT(*) FROM profil_transactions", [], |row| row.get(0))
            .expect("comptage");
        assert_eq!(transactions, 0);
    }
}
