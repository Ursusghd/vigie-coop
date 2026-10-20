use rusqlite::{params, Connection};

use super::db_error;

// Données de démonstration : au plus 5 profils (consigne explicite), chacun
// choisi pour illustrer un mécanisme différent du moteur plutôt que pour
// être réaliste en volume :
//   - KOUASSI Bernard    : baseline mûre, une transaction hors norme (IQR).
//   - ADEYEMI Solange    : baseline mûre, une transaction hors horaire.
//   - BOUKARI Amidou     : baseline trop mince, confiance "en_construction".
//   - DIALLO Fatoumata   : aucun historique, catégorisée à l'inscription.
//   - TOSSOU Rémi        : comportement récent durablement différent, sans
//                          aucune transaction alertée — candidat à la
//                          réévaluation de seuil.
//
// Dates ancrées sur une ouverture de compte au 18/02/2025, choisie pour que
// la fenêtre de baseline (mois 4 à 18) et la fenêtre de test (mois 19+)
// retombent respectivement sur mai 2025-juillet 2026 et août-septembre 2026,
// proche de la date de démonstration du projet (18/09/2026).

fn mois_relatif(date_ouverture: &str, date_tx: &str) -> i64 {
    let annee_ouverture: i64 = date_ouverture[0..4].parse().unwrap_or(0);
    let mois_ouverture: i64 = date_ouverture[5..7].parse().unwrap_or(1);
    let annee: i64 = date_tx[0..4].parse().unwrap_or(0);
    let mois: i64 = date_tx[5..7].parse().unwrap_or(1);
    (annee - annee_ouverture) * 12 + (mois - mois_ouverture) + 1
}

struct TransactionSeed {
    date: &'static str,
    heure: &'static str,
    canal: &'static str,
    type_operation: &'static str,
    montant: f64,
    ville: &'static str,
    /// Compte d'en face. `None` pour un dépôt ou un retrait au guichet, qui
    /// n'a pas de contrepartie interne à l'institution.
    contrepartie: Option<&'static str>,
    /// Pays de la contrepartie pour un virement transfrontalier. `None` pour
    /// un dépôt, un retrait, ou un virement domestique.
    pays_contrepartie: Option<&'static str>,
}

#[allow(clippy::too_many_arguments)]
fn inserer_client(
    connection: &Connection,
    id: &str,
    nom: &str,
    prenoms: &str,
    date_ouverture: &str,
    ville_domicile: &str,
    profession: &str,
    activite: &str,
    revenu_mensuel_declare: f64,
    npi: Option<&str>,
    numero_piece: Option<&str>,
    compte_numero: Option<&str>,
    transactions: &[TransactionSeed],
) -> Result<(), String> {
    connection
        .execute(
            "INSERT INTO profil_clients
                (id, nom, prenoms, date_ouverture_compte, ville_domicile, profession, activite,
                 revenu_mensuel_declare, npi, numero_piece, compte_numero, date_derniere_maj)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, CURRENT_TIMESTAMP)",
            params![
                id, nom, prenoms, date_ouverture, ville_domicile, profession, activite,
                revenu_mensuel_declare, npi, numero_piece, compte_numero
            ],
        )
        .map_err(db_error)?;

    for (i, t) in transactions.iter().enumerate() {
        let horodatage = format!("{}T{}", t.date, t.heure);
        let mois = mois_relatif(date_ouverture, t.date);
        connection
            .execute(
                "INSERT INTO profil_transactions
                    (id, client_id, horodatage, canal, type_operation, montant, ville, mois_relatif,
                     compte_contrepartie, pays_contrepartie)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    format!("pt_{id}_{i}"), id, horodatage, t.canal, t.type_operation, t.montant,
                    t.ville, mois, t.contrepartie, t.pays_contrepartie
                ],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

/// Catégories de rattachement : référentiel du moteur, chargé avec ou sans
/// démonstration (voir `initialize` dans profilage.rs). Leurs valeurs de
/// référence ont été bootstrapées à partir des profils de démonstration
/// ci-dessous et sont à recalibrer sur l'activité réelle de l'institution.
pub(super) fn seed_categories(connection: &Connection) -> Result<(), String> {
    let categories: &[(&str, &str, &str, f64, f64, f64)] = &[
        (
            "cat-collecte-quotidienne",
            "Commerce, collecte quotidienne",
            "Encaissements fréquents, montants unitaires modestes — commerce de détail ou de vivres.",
            80_000.0, 8.0, 250_000.0,
        ),
        (
            "cat-artisanat",
            "Artisanat, volume modeste",
            "Activité artisanale, opérations peu fréquentes et de montant limité.",
            150_000.0, 3.0, 400_000.0,
        ),
        (
            "cat-service-public",
            "Salariat, fonction publique ou privée",
            "Revenu régulier, opérations mensuelles de montant stable.",
            210_000.0, 2.0, 500_000.0,
        ),
        (
            "cat-commerce-moyen",
            "Commerce, volume moyen",
            "Commerce établi, opérations régulières de montant intermédiaire.",
            340_000.0, 1.2, 900_000.0,
        ),
        (
            "cat-commerce-eleve",
            "Commerce, volume élevé",
            "Négoce ou commerce de gros, montants unitaires élevés.",
            750_000.0, 1.5, 2_000_000.0,
        ),
    ];
    for (i, (id, libelle, description, montant_ref, freq_ref, seuil_initial)) in categories.iter().enumerate() {
        connection
            .execute(
                "INSERT OR IGNORE INTO profil_categories
                    (id, libelle, description, montant_median_reference, frequence_mensuelle_reference, seuil_initial, ordre)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, libelle, description, montant_ref, freq_ref, seuil_initial, i as i64],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

/// Profils fictifs, chargés seulement si la démonstration est active. Les
/// catégories doivent déjà exister (`seed_categories`).
pub(super) fn seed_demo(connection: &Connection) -> Result<(), String> {
    // --- KOUASSI Bernard : baseline mûre, pic isolé en test --------------
    let mut kouassi: Vec<TransactionSeed> = vec![
        TransactionSeed { date: "2025-05-06", heure: "09:15:00", canal: "guichet", type_operation: "depot", montant: 320_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-06-04", heure: "10:05:00", canal: "guichet", type_operation: "virement", montant: 350_000.0, ville: "Cotonou", contrepartie: Some("CP-40118"), pays_contrepartie: None },
        TransactionSeed { date: "2025-07-08", heure: "09:40:00", canal: "guichet", type_operation: "depot", montant: 300_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-08-05", heure: "11:10:00", canal: "guichet", type_operation: "depot", montant: 380_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-09-09", heure: "09:20:00", canal: "guichet", type_operation: "virement", montant: 340_000.0, ville: "Cotonou", contrepartie: Some("CP-40118"), pays_contrepartie: None },
        TransactionSeed { date: "2025-10-07", heure: "10:30:00", canal: "guichet", type_operation: "depot", montant: 360_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-11-04", heure: "09:05:00", canal: "guichet", type_operation: "depot", montant: 310_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-12-09", heure: "10:45:00", canal: "guichet", type_operation: "virement", montant: 330_000.0, ville: "Cotonou", contrepartie: Some("CP-40118"), pays_contrepartie: None },
        TransactionSeed { date: "2026-01-06", heure: "09:50:00", canal: "guichet", type_operation: "depot", montant: 370_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-02-05", heure: "10:15:00", canal: "guichet", type_operation: "depot", montant: 350_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-03-04", heure: "09:30:00", canal: "guichet", type_operation: "virement", montant: 300_000.0, ville: "Cotonou", contrepartie: Some("CP-40118"), pays_contrepartie: None },
        TransactionSeed { date: "2026-04-08", heure: "10:00:00", canal: "guichet", type_operation: "depot", montant: 360_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-05-06", heure: "09:10:00", canal: "guichet", type_operation: "depot", montant: 340_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-06-03", heure: "10:40:00", canal: "guichet", type_operation: "virement", montant: 320_000.0, ville: "Cotonou", contrepartie: Some("CP-40118"), pays_contrepartie: None },
        TransactionSeed { date: "2026-07-07", heure: "09:25:00", canal: "guichet", type_operation: "depot", montant: 350_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        // Test (mois 19-20, août-septembre 2026)
        TransactionSeed { date: "2026-08-05", heure: "10:00:00", canal: "guichet", type_operation: "depot", montant: 340_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-08-20", heure: "11:00:00", canal: "guichet", type_operation: "depot", montant: 360_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-09-10", heure: "09:30:00", canal: "guichet", type_operation: "depot", montant: 2_500_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        // Premier versant du fractionnement : sous le seuil d'identification
        // renforcée (9 M) pris isolément, donc invisible tant que le dossier
        // est jugé seul.
        TransactionSeed { date: "2026-09-15", heure: "08:40:00", canal: "guichet", type_operation: "depot", montant: 8_500_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        // Virement vers son PROPRE second compte : le même argent se déplace,
        // il ne doit donc pas gonfler le cumul journalier de la personne.
        TransactionSeed { date: "2026-09-16", heure: "11:05:00", canal: "guichet", type_operation: "virement", montant: 4_000_000.0, ville: "Cotonou", contrepartie: Some("CP-10990"), pays_contrepartie: None },
        // Virement transfrontalier vers une juridiction de la liste noire
        // GAFI (19 juin 2026) : vigilance renforcée article 29, jamais un
        // blocage automatique.
        TransactionSeed { date: "2026-09-17", heure: "09:45:00", canal: "guichet", type_operation: "virement", montant: 750_000.0, ville: "Cotonou", contrepartie: Some("SWIFT-IR-40217"), pays_contrepartie: Some("Iran") },
    ];
    kouassi.shrink_to_fit();
    inserer_client(
        connection, "pc-kouassi", "KOUASSI", "Bernard", "2025-02-18", "Cotonou",
        "Commerçant", "Négoce de matériaux", 900_000.0,
        Some("198806140352117"), Some("0352117"), Some("CP-10801"), &kouassi,
    )?;

    // Second dossier de la MÊME personne (même NPI, même pièce), ouvert plus
    // tard dans une autre agence. Ce n'est pas un sixième profil : c'est le
    // deuxième compte du premier, et c'est tout l'objet de la démonstration.
    let kouassi_bis: Vec<TransactionSeed> = vec![
        TransactionSeed { date: "2026-08-12", heure: "10:10:00", canal: "guichet", type_operation: "depot", montant: 280_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-08-26", heure: "10:25:00", canal: "guichet", type_operation: "depot", montant: 310_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        // Second versant du fractionnement, le même jour que le premier.
        TransactionSeed { date: "2026-09-15", heure: "15:20:00", canal: "guichet", type_operation: "depot", montant: 8_200_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
    ];
    inserer_client(
        connection, "pc-kouassi-2", "KOUASSI", "Bernard", "2025-02-18", "Cotonou",
        "Commerçant", "Négoce de matériaux", 900_000.0,
        Some("198806140352117"), Some("0352117"), Some("CP-10990"), &kouassi_bis,
    )?;

    // --- ADEYEMI Solange : collecte quotidienne, une transaction hors horaire ---
    let mut adeyemi: Vec<TransactionSeed> = Vec::new();
    let jours_baseline: &[&str] = &[
        "2025-05-05", "2025-05-19", "2025-06-03", "2025-06-17", "2025-07-02", "2025-07-16",
        "2025-08-04", "2025-08-18", "2025-09-03", "2025-09-17", "2025-10-06", "2025-10-20",
        "2025-11-05", "2025-11-19", "2025-12-04", "2025-12-18", "2026-01-06", "2026-01-20",
        "2026-02-05", "2026-02-19", "2026-03-05", "2026-03-19", "2026-04-06", "2026-04-20",
        "2026-05-05", "2026-05-19", "2026-06-04", "2026-06-18", "2026-07-06", "2026-07-20",
    ];
    for (i, jour) in jours_baseline.iter().enumerate() {
        let montant = 75_000.0 + ((i % 5) as f64) * 6_000.0;
        adeyemi.push(TransactionSeed {
            date: jour, heure: "07:45:00", canal: "agent", type_operation: "depot",
            montant, ville: "Porto-Novo", contrepartie: None, pays_contrepartie: None,
        });
    }
    // Test (mois 19-20) : deux collectes normales puis une au guichet à 21h.
    adeyemi.push(TransactionSeed { date: "2026-08-06", heure: "07:50:00", canal: "agent", type_operation: "depot", montant: 82_000.0, ville: "Porto-Novo", contrepartie: None, pays_contrepartie: None });
    adeyemi.push(TransactionSeed { date: "2026-08-20", heure: "07:40:00", canal: "agent", type_operation: "depot", montant: 79_000.0, ville: "Porto-Novo", contrepartie: None, pays_contrepartie: None });
    adeyemi.push(TransactionSeed { date: "2026-09-12", heure: "21:10:00", canal: "guichet", type_operation: "depot", montant: 85_000.0, ville: "Porto-Novo", contrepartie: None, pays_contrepartie: None });
    // Virement transfrontalier vers une juridiction de la liste grise GAFI
    // (19 juin 2026) : vigilance renforcée, sans commune mesure de gravité
    // avec la liste noire.
    adeyemi.push(TransactionSeed { date: "2026-09-14", heure: "10:20:00", canal: "guichet", type_operation: "virement", montant: 120_000.0, ville: "Porto-Novo", contrepartie: Some("SWIFT-VN-88213"), pays_contrepartie: Some("Vietnam") });
    inserer_client(
        connection, "pc-adeyemi", "ADEYEMI", "Solange", "2025-02-18", "Porto-Novo",
        "Commerçante", "Collecte quotidienne de recettes", 450_000.0,
        Some("198507230298441"), Some("0298441"), Some("CP-10891"), &adeyemi,
    )?;

    // --- BOUKARI Amidou : baseline trop mince (confiance en_construction) ---
    let boukari: Vec<TransactionSeed> = vec![
        TransactionSeed { date: "2025-06-10", heure: "14:00:00", canal: "guichet", type_operation: "depot", montant: 140_000.0, ville: "Parakou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-08-12", heure: "14:20:00", canal: "guichet", type_operation: "depot", montant: 160_000.0, ville: "Parakou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-10-14", heure: "13:50:00", canal: "guichet", type_operation: "depot", montant: 150_000.0, ville: "Parakou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-12-15", heure: "14:10:00", canal: "guichet", type_operation: "depot", montant: 155_000.0, ville: "Parakou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-02-11", heure: "14:05:00", canal: "guichet", type_operation: "depot", montant: 145_000.0, ville: "Parakou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-04-13", heure: "13:45:00", canal: "guichet", type_operation: "depot", montant: 165_000.0, ville: "Parakou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-06-09", heure: "14:15:00", canal: "guichet", type_operation: "depot", montant: 150_000.0, ville: "Parakou", contrepartie: None, pays_contrepartie: None },
        // Test
        TransactionSeed { date: "2026-08-11", heure: "14:00:00", canal: "guichet", type_operation: "depot", montant: 155_000.0, ville: "Parakou", contrepartie: None, pays_contrepartie: None },
    ];
    inserer_client(
        connection, "pc-boukari", "BOUKARI", "Amidou", "2025-02-18", "Parakou",
        "Artisan", "Menuiserie", 300_000.0,
        Some("199011050366210"), Some("0366210"), Some("CP-11002"), &boukari,
    )?;

    // --- DIALLO Fatoumata : nouveau client, aucun historique -------------
    // Compte ouvert il y a trois semaines : aucune transaction en baseline
    // n'est possible. Catégorisée uniquement depuis les informations reçues
    // à l'inscription (profession, revenu déclaré) — voir
    // `categoriser_par_inscription` dans profilage.rs.
    inserer_client(
        connection, "pc-diallo", "DIALLO", "Fatoumata", "2026-08-25", "Cotonou",
        "Enseignante", "Éducation", 220_000.0,
        Some("199411300623456"), Some("0623456"), Some("CP-21004"), &[],
    )?;

    // --- TOSSOU Rémi : comportement récent durablement différent ---------
    // Mois 4 à 14 : commerce modeste et stable (~230-260k). À partir du
    // mois 15 (avril 2026), le volume augmente durablement — organiquement,
    // aucun montant hors norme pris isolément, aucun horaire inhabituel :
    // rien ne déclenche d'alerte, mais la baseline d'origine ne reflète
    // plus son activité réelle. Candidat à la réévaluation de seuil.
    let mut tossou: Vec<TransactionSeed> = vec![
        TransactionSeed { date: "2025-05-07", heure: "09:00:00", canal: "guichet", type_operation: "depot", montant: 230_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-06-06", heure: "09:15:00", canal: "guichet", type_operation: "depot", montant: 250_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-07-09", heure: "09:05:00", canal: "guichet", type_operation: "virement", montant: 240_000.0, ville: "Cotonou", contrepartie: Some("CP-52204"), pays_contrepartie: None },
        TransactionSeed { date: "2025-08-07", heure: "09:20:00", canal: "guichet", type_operation: "depot", montant: 260_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-09-08", heure: "09:10:00", canal: "guichet", type_operation: "depot", montant: 235_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-10-06", heure: "09:00:00", canal: "guichet", type_operation: "virement", montant: 245_000.0, ville: "Cotonou", contrepartie: Some("CP-52204"), pays_contrepartie: None },
        TransactionSeed { date: "2025-11-07", heure: "09:25:00", canal: "guichet", type_operation: "depot", montant: 255_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2025-12-05", heure: "09:05:00", canal: "guichet", type_operation: "depot", montant: 240_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-01-08", heure: "09:15:00", canal: "guichet", type_operation: "virement", montant: 250_000.0, ville: "Cotonou", contrepartie: Some("CP-52204"), pays_contrepartie: None },
        TransactionSeed { date: "2026-02-06", heure: "09:00:00", canal: "guichet", type_operation: "depot", montant: 245_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-03-07", heure: "09:10:00", canal: "guichet", type_operation: "depot", montant: 255_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        // À partir d'avril 2026 (mois 15) : palier durable, deux opérations par mois.
        TransactionSeed { date: "2026-04-04", heure: "09:00:00", canal: "guichet", type_operation: "depot", montant: 560_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-04-18", heure: "09:30:00", canal: "guichet", type_operation: "virement", montant: 600_000.0, ville: "Cotonou", contrepartie: Some("CP-52204"), pays_contrepartie: None },
        TransactionSeed { date: "2026-05-05", heure: "09:05:00", canal: "guichet", type_operation: "depot", montant: 590_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-05-19", heure: "09:20:00", canal: "guichet", type_operation: "depot", montant: 610_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-06-04", heure: "09:00:00", canal: "guichet", type_operation: "virement", montant: 580_000.0, ville: "Cotonou", contrepartie: Some("CP-52204"), pays_contrepartie: None },
        TransactionSeed { date: "2026-06-18", heure: "09:15:00", canal: "guichet", type_operation: "depot", montant: 620_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-07-06", heure: "09:05:00", canal: "guichet", type_operation: "depot", montant: 600_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-07-20", heure: "09:25:00", canal: "guichet", type_operation: "virement", montant: 590_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        // Test (mois 19-20) : le palier se poursuit, toujours sans anomalie isolée.
        TransactionSeed { date: "2026-08-05", heure: "09:00:00", canal: "guichet", type_operation: "depot", montant: 610_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-08-19", heure: "09:15:00", canal: "guichet", type_operation: "depot", montant: 595_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
        TransactionSeed { date: "2026-09-03", heure: "09:05:00", canal: "guichet", type_operation: "virement", montant: 605_000.0, ville: "Cotonou", contrepartie: Some("CP-77310"), pays_contrepartie: None },
        TransactionSeed { date: "2026-09-16", heure: "09:20:00", canal: "guichet", type_operation: "depot", montant: 615_000.0, ville: "Cotonou", contrepartie: None, pays_contrepartie: None },
    ];
    tossou.shrink_to_fit();
    inserer_client(
        connection, "pc-tossou", "TOSSOU", "Rémi", "2025-02-18", "Cotonou",
        "Commerçant", "Commerce de gros, activité en expansion", 1_200_000.0,
        Some("198203170411902"), Some("0411902"), Some("CP-12044"), &tossou,
    )?;

    Ok(())
}
