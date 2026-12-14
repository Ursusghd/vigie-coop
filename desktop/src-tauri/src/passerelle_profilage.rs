use crate::network::{CompteImporte, LotImporte, OperationImportee};
use crate::profilage::{ClientImporte, ProfilageState, TransactionImportee};
use crate::regles::ReglesState;

// Passerelle import core banking -> profilage -> règles locales (exigence CIF
// S06). Les trois modules restent indépendants : aucun ne lit la base d'un
// autre. Ce fichier est la seule couture entre eux, au même titre que les
// commandes Tauri `consolider_identites` et `evaluer_regles_locales`
// (lib.rs), qu'il complète pour le chemin d'import.
//
// Règles de traduction d'une ligne importée vers le profilage :
//   - un dossier de profilage par COMPTE (identifiant `imp-<numéro>`), comme
//     dans les données de démonstration (deux dossiers pour les deux comptes
//     de KOUASSI) ; la consolidation par personne reste une décision
//     d'agent (`consolider_identites`), jamais déduite de l'import ;
//   - dépôt : rattaché au compte crédité (destination) ; retrait : au compte
//     débité (source) ; virement (et type absent) : au compte débité, le
//     compte crédité devenant la contrepartie. Le versant crédit d'un
//     virement n'est pas profilé (limite documentée) ;
//   - opération annulée (`reversed`) ou dans une autre devise que le franc
//     CFA (XOF) : non transmise ;
//   - canal absent : guichet ; ville absente : ville de domicile du dossier.

/// Préfixe des dossiers et opérations venus d'un import : ils ne peuvent pas
/// entrer en collision avec les identifiants de démonstration (`pc-…`, `pt_…`).
pub const PREFIXE_IMPORT: &str = "imp-";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BilanPasserelle {
    pub transactions_transmises: usize,
    pub transactions_ecartees: usize,
    pub transactions_retirees: usize,
    pub alertes_profilage: usize,
    pub alertes_regles_locales: usize,
}

/// Identifiant d'une opération importée dans le profilage (même préfixe que
/// les dossiers) : partagé par l'import de fichiers et l'API.
pub fn identifiant_operation(reference: &str) -> String {
    format!("{PREFIXE_IMPORT}{reference}")
}

pub fn identifiant_dossier(numero_compte: &str) -> String {
    format!("{PREFIXE_IMPORT}{numero_compte}")
}

/// Sépare « NOM Prénoms » : les mots entièrement en capitales en tête forment
/// le nom (« DE SOUZA Marcel » -> « DE SOUZA » / « Marcel »). À défaut, le
/// premier mot. Une personne morale garde sa raison sociale entière en nom.
fn decouper_nom(nom_complet: &str, personne_morale: bool) -> (String, String) {
    let nom_complet = nom_complet.trim();
    if personne_morale {
        return (nom_complet.to_string(), String::new());
    }
    let mots: Vec<&str> = nom_complet.split_whitespace().collect();
    let en_capitales = mots
        .iter()
        .take_while(|mot| mot.chars().any(char::is_alphabetic) && !mot.chars().any(char::is_lowercase))
        .count();
    let coupure = match en_capitales {
        0 => 1.min(mots.len()),
        n if n == mots.len() => 1.min(mots.len()),
        n => n,
    };
    (mots[..coupure].join(" "), mots[coupure..].join(" "))
}

fn vers_client(compte: &CompteImporte) -> ClientImporte {
    let personne_morale = compte.type_personne == "legal_entity";
    let (nom, prenoms) = decouper_nom(&compte.nom_titulaire, personne_morale);
    ClientImporte {
        id: identifiant_dossier(&compte.numero),
        nom,
        prenoms,
        date_ouverture_compte: compte.date_ouverture.clone(),
        ville_domicile: compte.ville.clone(),
        profession: compte.profession.clone(),
        activite: compte.activite.clone(),
        revenu_mensuel_declare: compte.revenu_mensuel.map(|r| r as f64),
        // Un titulaire créé d'office n'a pas d'identifiant réel : ne pas
        // l'offrir au rapprochement d'identité.
        identifiant_fort: (!compte.titulaire_inconnu).then(|| compte.identifiant_titulaire.clone()),
        compte_numero: compte.numero.clone(),
        personne_morale,
    }
}

/// Compte auquel l'opération est rattachée, et sa contrepartie éventuelle.
fn rattachement(operation: &OperationImportee) -> (&str, &str, Option<&str>) {
    match operation.type_operation.as_deref() {
        Some("depot") => (operation.compte_destination.as_str(), "depot", None),
        Some("retrait") => (operation.compte_source.as_str(), "retrait", None),
        _ => (
            operation.compte_source.as_str(),
            "virement",
            Some(operation.compte_destination.as_str()),
        ),
    }
}

/// Traduit un lot importé en dossiers et opérations de profilage. Renvoie
/// aussi le nombre d'opérations non transmises (annulées).
fn traduire_lot(lot: &LotImporte) -> (Vec<ClientImporte>, Vec<TransactionImportee>, Vec<String>, usize) {
    let mut transactions = Vec::new();
    let mut comptes_rattaches: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut ecartees = 0;

    let mut retraits = Vec::new();
    // Comme dans la base réseau, la dernière ligne acceptée fait foi.
    let mut dernieres = std::collections::HashMap::new();
    for (i, op) in lot.operations.iter().enumerate() {
        dernieres.insert(op.reference.as_str(), i);
    }
    for (i, operation) in lot.operations.iter().enumerate() {
        if dernieres[operation.reference.as_str()] != i {
            // Une version remplacée dans le même lot n’est pas un rejet métier.
            continue;
        }
        // Annulée : l'opération n'a pas eu lieu. Autre devise que le franc
        // CFA : sans conversion, son montant fausserait baseline et seuils
        // légaux, tous exprimés en FCFA.
        let devise = operation.devise.trim().to_uppercase();
        if operation.statut == "reversed" || !matches!(devise.as_str(), "XOF" | "FCFA" | "F CFA" | "CFA") {
            retraits.push(format!("{PREFIXE_IMPORT}{}", operation.reference));
            ecartees += 1;
            continue;
        }
        let (compte, type_operation, contrepartie) = rattachement(operation);
        comptes_rattaches.insert(compte);
        transactions.push(TransactionImportee {
            id: identifiant_operation(&operation.reference),
            client_id: identifiant_dossier(compte),
            horodatage: operation.date_operation.clone(),
            canal: operation.canal.clone().unwrap_or_else(|| "guichet".to_string()),
            type_operation: type_operation.to_string(),
            montant: operation.montant as f64,
            ville: operation.ville.clone(),
            compte_contrepartie: contrepartie.map(str::to_string),
            pays_contrepartie: operation.pays_contrepartie.clone(),
        });
    }

    // Import de comptes : tous les comptes du fichier deviennent des dossiers
    // (catégorisés à l'inscription, comme DIALLO dans la démonstration).
    // Import de transactions : seuls les comptes qui portent une opération ;
    // une simple contrepartie (compte d'un tiers, souvent externe) n'ouvre
    // pas de dossier.
    let clients = lot
        .comptes
        .iter()
        .filter(|compte| lot.operations.is_empty() || comptes_rattaches.contains(compte.numero.as_str()))
        .map(vers_client)
        .collect();

    (clients, transactions, retraits, ecartees)
}

/// Chemin complet appelé après un import réussi : ingestion dans le
/// profilage, détection relancée, puis règles locales réévaluées sur toutes
/// les transactions du profilage (dont celles du lot).
pub fn alimenter_profilage(
    lot: &LotImporte,
    profilage: &ProfilageState,
    regles: &ReglesState,
) -> Result<BilanPasserelle, String> {
    let (clients, transactions, retraits, annulees) = traduire_lot(lot);
    if clients.is_empty() && transactions.is_empty() && retraits.is_empty() {
        return Ok(BilanPasserelle { transactions_ecartees: annulees, ..BilanPasserelle::default() });
    }

    let (ingestion, transactions_retirees, alertes_profilage) =
        profilage.importer_et_recalculer(&clients, &transactions, &retraits)?;

    let alertes_regles_locales = regles.evaluer(&profilage.toutes_transactions()?)?;

    Ok(BilanPasserelle {
        transactions_transmises: ingestion.transactions_transmises,
        transactions_ecartees: annulees + ingestion.transactions_ecartees.len(),
        transactions_retirees,
        alertes_profilage,
        alertes_regles_locales,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::{CoreImportActor, CoreImportKind, NetworkState};
    use std::path::{Path, PathBuf};

    fn exemple(nom: &str) -> Vec<u8> {
        let chemin: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "docs", "exemples", nom]
            .iter()
            .collect();
        std::fs::read(&chemin).unwrap_or_else(|e| panic!("lecture de {}: {e}", chemin.display()))
    }

    fn agent() -> CoreImportActor {
        CoreImportActor { nom: "Agent de test".to_string(), role: "conformite".to_string() }
    }

    /// Bases neuves, sans aucune donnée de démonstration : seule l'activité
    /// importée peut produire une alerte.
    fn bases() -> (NetworkState, ProfilageState, ReglesState) {
        (
            NetworkState::open(Path::new(":memory:"), false).expect("base réseau"),
            ProfilageState::open(Path::new(":memory:"), false).expect("base profilage"),
            ReglesState::open(Path::new(":memory:")).expect("base règles"),
        )
    }

    fn importer(
        network: &NetworkState,
        profilage: &ProfilageState,
        regles: &ReglesState,
        kind: CoreImportKind,
        fichier: &str,
    ) -> (crate::network::CoreImportResult, BilanPasserelle) {
        let resultat = network
            .import_core_file(&agent(), kind, fichier, &exemple(fichier), None)
            .expect("import réseau");
        let bilan = alimenter_profilage(&resultat.lot, profilage, regles).expect("passerelle");
        (resultat, bilan)
    }

    #[test]
    fn decouper_nom_isole_le_nom_en_capitales() {
        assert_eq!(decouper_nom("MEDJI Constant", false), ("MEDJI".into(), "Constant".into()));
        assert_eq!(decouper_nom("DE SOUZA Marcel Comlan", false), ("DE SOUZA".into(), "Marcel Comlan".into()));
        assert_eq!(decouper_nom("Kossi Afi", false), ("Kossi".into(), "Afi".into()));
        assert_eq!(decouper_nom("TITULAIRE", false), ("TITULAIRE".into(), "".into()));
        assert_eq!(
            decouper_nom("ETS TCHIBOZO ET FILS", true),
            ("ETS TCHIBOZO ET FILS".into(), "".into())
        );
    }

    /// Résultat annoncé aux testeurs (guide de test, écran Règles Coopec) :
    /// seuil de 500 000 FCFA par opération, sur les données de démonstration.
    #[test]
    fn guide_testeurs_une_regle_a_500_000_signale_kouassi() {
        let profilage = ProfilageState::open(Path::new(":memory:"), true).expect("base profilage");
        let regles = ReglesState::open(Path::new(":memory:")).expect("base règles");
        regles
            .creer(
                crate::regles::RegleLocaleInput {
                    libelle: "Test".into(),
                    champ: "montant_operation".into(),
                    comparateur: "superieur".into(),
                    valeur: 500_000.0,
                    valeur_max: None,
                    periode: "instantanee".into(),
                    periode_heures: None,
                    severite: "a_verifier".into(),
                    motif: "Essai du guide testeurs".into(),
                },
                "Testeur",
            )
            .expect("création de la règle");
        regles.evaluer(&profilage.toutes_transactions().expect("transactions")).expect("évaluation");
        let alertes = regles.alertes().expect("alertes");
        let noms: Vec<_> = alertes.iter().map(|a| (a.client_nom_complet.clone(), a.montant_constate)).collect();
        println!("alertes de la règle : {noms:?}");
        assert!(noms.iter().any(|(n, _)| n.contains("KOUASSI")), "{noms:?}");
    }

    #[test]
    fn annulation_rejeu_et_retablissement_medji() {
        let (network, profilage, regles) = bases();
        importer(&network, &profilage, &regles, CoreImportKind::Accounts, "medji_comptes.csv");
        let (initial, _) = importer(&network, &profilage, &regles, CoreImportKind::Transactions, "medji_transactions.csv");
        let mut lot = initial.lot.clone();
        for op in &mut lot.operations {
            op.statut = "reversed".into();
        }
        let appliquer = |lot: &LotImporte| alimenter_profilage(lot, &profilage, &regles).unwrap();
        assert_eq!(appliquer(&lot).transactions_retirees, 25);
        assert_eq!(appliquer(&lot).transactions_retirees, 0);
        assert!(profilage.toutes_transactions().unwrap().is_empty());
        assert!(profilage.detail("imp-CF-914900").unwrap().baseline.is_none());
        assert_eq!(profilage.nombre_alertes().unwrap(), 6);
        assert_eq!(appliquer(&initial.lot).alertes_profilage, 0);
        assert_eq!(profilage.toutes_transactions().unwrap().len(), 25);
        assert!(profilage.detail("imp-CF-914900").unwrap().baseline.is_some());
        let mut mixte = initial.lot.clone();
        mixte.operations.push(lot.operations[0].clone());
        assert_eq!(appliquer(&mixte).transactions_retirees, 1);
        assert_eq!(profilage.toutes_transactions().unwrap().len(), 24);
    }

    /// S13 : le jeu `docs/exemples/medji_*.csv`, passé par le même chemin que
    /// la commande `import_core_banking_file`, fait produire par le moteur
    /// une alerte de profil pour MEDJI Constant. Rien n'est écrit à la main
    /// dans la base de profilage.
    #[test]
    fn import_medji_produit_une_alerte_de_profil_par_le_moteur() {
        let (network, profilage, regles) = bases();

        let (comptes, bilan_comptes) =
            importer(&network, &profilage, &regles, CoreImportKind::Accounts, "medji_comptes.csv");
        assert_eq!(comptes.rejected_rows, 0, "erreurs : {:?}", comptes.errors);
        assert_eq!(bilan_comptes.alertes_profilage, 0, "un dossier sans opération n'alerte pas");

        let (transactions, bilan) = importer(
            &network,
            &profilage,
            &regles,
            CoreImportKind::Transactions,
            "medji_transactions.csv",
        );
        assert_eq!(transactions.rejected_rows, 0, "erreurs : {:?}", transactions.errors);
        assert_eq!(bilan.transactions_transmises, transactions.total_rows);
        assert_eq!(bilan.transactions_ecartees, 0);
        assert!(bilan.alertes_profilage > 0, "le lot doit faire naître au moins une alerte");

        let client = profilage
            .clients()
            .expect("clients")
            .into_iter()
            .find(|c| c.nom_complet == "MEDJI Constant")
            .expect("dossier MEDJI créé par l'import");
        assert_eq!(client.confiance, "etabli", "baseline d'au moins dix opérations");
        assert_eq!(client.compte_numero.as_deref(), Some("CF-914900"));
        assert_eq!(
            client.categorie_id.as_deref(),
            Some("cat-collecte-quotidienne"),
            "revenu déclaré 95 000 FCFA : catégorie de référence la plus proche (80 000)"
        );

        let alertes: Vec<_> = profilage
            .alertes()
            .expect("alertes")
            .into_iter()
            .filter(|a| a.client_id == client.id)
            .collect();
        assert!(
            alertes.iter().any(|a| a.type_alerte == "depassement_cumul_jour"),
            "sept dépôts du 18/09/2026 : cumul du jour au dessus de la baseline, alertes = {alertes:?}"
        );
        assert_eq!(
            alertes.len(),
            6,
            "un dépôt sous le seuil, puis six dépôts qui portent le cumul au delà : {alertes:?}"
        );
        assert!(
            alertes.iter().all(|a| a.type_alerte != "depassement_montant"),
            "aucun dépôt pris isolément ne dépasse le seuil d'opération"
        );

        // Réimporter le même lot ne duplique rien.
        let (_, rejoue) = importer(
            &network,
            &profilage,
            &regles,
            CoreImportKind::Transactions,
            "medji_transactions.csv",
        );
        assert_eq!(rejoue.alertes_profilage, 0);
        assert_eq!(
            profilage.toutes_transactions().expect("transactions").len(),
            transactions.total_rows
        );
    }

    /// Jeu « Coopec Mahougnon » (docs/exemples/caisse_fictive) : les huit
    /// fichiers, dans l'ordre du mode d'emploi, avec les colonnes proposées
    /// d'office. Les nombres sont ceux annoncés dans son LISEZ-MOI.
    #[test]
    fn la_caisse_fictive_simporte_sans_reglage() {
        use CoreImportKind::{Accounts, Transactions};
        let (network, profilage, regles) = bases();
        // Fichier, lignes lues, rejetées, écartées du profilage, nouvelles alertes.
        for (genre, fichier, lues, rejetees, ecartees, alertes) in [
            (Accounts, "1_comptes_des_membres.xlsx", 60, 0, 0, 0),
            (Transactions, "2_historique_janvier_2025_a_octobre_2026.csv", 6508, 0, 0, 8),
            (Transactions, "3_operations_novembre_2026.xls", 378, 0, 2, 28),
            (Transactions, "4_journee_du_01_decembre_2026.xlsx", 31, 0, 0, 1),
            (Transactions, "5_agences_du_02_decembre_2026.json", 26, 0, 0, 3),
            (Transactions, "6_mobile_money_du_02_decembre_2026.txt", 10, 0, 0, 4),
            (Accounts, "7_nouveaux_comptes_du_02_decembre_2026.csv", 4, 0, 0, 0),
            (Transactions, "8_saisie_manuelle_avec_erreurs.xlsx", 13, 6, 0, 0),
        ] {
            let (r, b) = importer(&network, &profilage, &regles, genre, &format!("caisse_fictive/{fichier}"));
            assert_eq!(
                (r.total_rows, r.rejected_rows, b.transactions_ecartees, b.alertes_profilage),
                (lues, rejetees, ecartees, alertes),
                "{fichier} : {:?}",
                r.errors
            );
            if fichier.starts_with("2_") {
                assert!(profilage.alertes().unwrap().iter().any(|a| a.client_nom_complet.contains("HOUNTONDJI")
                    && a.motif.contains("Référence T3") && a.motif.contains("93000 FCFA")));
            }
        }

        let alertes = profilage.alertes().expect("alertes");
        for (nom, type_alerte) in [
            ("AGOSSOU Rachidi", "cumul_consolide_declaration"),
            ("DAH-GBETO Germain", "seuil_reglementaire_especes"),
            ("LOKOSSI Brunel", "depassement_montant"),
            ("GLOBAL NOKOUE IMPORT SARL", "juridiction_surveillance_renforcee"),
            ("TCHIAKPE Alphonse", "horaire_inhabituel"),
            ("DOVONON Clémence", "depassement_montant"),
            ("HOUNTONDJI Sylvain", "depassement_montant"),
            ("SOCIETE TOVALOU BATIMENT SARL", "cumul_consolide_identification_renforcee"),
            ("YESSOUFOU Moutiou", "cumul_consolide_identification_renforcee"),
            ("HOUESSOU Romaric", "depassement_montant"),
        ] {
            assert!(
                alertes.iter().any(|a| a.client_nom_complet.trim() == nom && a.type_alerte == type_alerte),
                "{nom} : {type_alerte} attendu"
            );
        }
    }

    #[test]
    fn les_exemples_historiques_alimentent_aussi_le_profilage() {
        let (network, profilage, regles) = bases();
        importer(&network, &profilage, &regles, CoreImportKind::Accounts, "comptes.csv");
        let (resultat, bilan) =
            importer(&network, &profilage, &regles, CoreImportKind::Transactions, "transactions.csv");
        assert_eq!(resultat.total_rows, 12);
        // VCF-TX-0010 est annulée : jamais transmise au profilage.
        assert_eq!(bilan.transactions_transmises, 11);
        assert_eq!(bilan.transactions_ecartees, 1);
        // Les 11 comptes du fichier de comptes sont devenus des dossiers.
        assert_eq!(profilage.clients().expect("clients").len(), 11);
    }

    #[test]
    fn un_depot_especes_au_dela_du_seuil_alerte_sans_attendre_de_baseline() {
        let (network, profilage, regles) = bases();
        let comptes = "numero_compte;identifiant_client;nom_client;type_personne;date_ouverture\n\
                       CF-990001;9990009001;NOUVEAU Client;personne physique;2026-10-01\n";
        let resultat = network
            .import_core_file(&agent(), CoreImportKind::Accounts, "c.csv", comptes.as_bytes(), None)
            .expect("import comptes");
        alimenter_profilage(&resultat.lot, &profilage, &regles).expect("passerelle");
        let operations = "reference;compte_source;compte_destination;montant;date_operation;type_operation\n\
                          T-1;CF-990001;CF-990001;25 000 000;2026-10-02 10:00:00;dépôt espèces\n";
        let resultat = network
            .import_core_file(&agent(), CoreImportKind::Transactions, "t.csv", operations.as_bytes(), None)
            .expect("import transactions");
        let bilan = alimenter_profilage(&resultat.lot, &profilage, &regles).expect("passerelle");
        assert_eq!(bilan.transactions_transmises, 1);
        let alertes = profilage.alertes().expect("alertes");
        assert!(alertes.iter().any(|a| a.type_alerte == "seuil_reglementaire_especes"));
        // Catégorie par défaut d'une personne physique sans revenu déclaré.
        let client = &profilage.clients().expect("clients")[0];
        assert_eq!(client.categorie_id.as_deref(), Some("cat-artisanat"));
    }

    #[test]
    fn un_depot_de_dix_millions_dans_la_journee_demande_une_identification_renforcee() {
        let (network, profilage, regles) = bases();
        let comptes = "numero_compte;identifiant_client;nom_client;type_personne;date_ouverture\n\
                       CF-990002;9990009002;CUMUL Client;personne physique;2026-10-01\n";
        let resultat = network
            .import_core_file(&agent(), CoreImportKind::Accounts, "c.csv", comptes.as_bytes(), None)
            .expect("import comptes");
        alimenter_profilage(&resultat.lot, &profilage, &regles).expect("passerelle");
        let operations = "reference;compte_source;compte_destination;montant;date_operation;type_operation\n\
                          T-1;CF-990002;CF-990002;10 000 000;2026-10-02 10:00:00;dépôt espèces\n";
        let resultat = network
            .import_core_file(&agent(), CoreImportKind::Transactions, "t.csv", operations.as_bytes(), None)
            .expect("import transactions");
        let bilan = alimenter_profilage(&resultat.lot, &profilage, &regles).expect("passerelle");
        assert_eq!(bilan.transactions_transmises, 1);
        let alertes = profilage.alertes().expect("alertes");
        let types: Vec<_> = alertes.iter().map(|a| a.type_alerte.clone()).collect();
        assert!(types.iter().any(|t| t == "cumul_consolide_identification_renforcee"), "{types:?}");
    }

    /// Lot d'essai docs/recette/lots/lot1, importé comme sur le poste, avec la
    /// base centrale qui connaît les comptes de 0_comptes.csv.
    #[test]
    fn le_lot_dessai_1_donne_les_resultats_annonces() {
        let lire = |nom: &str| {
            let chemin: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "docs", "recette", "lots", "lot1", nom].iter().collect();
            std::fs::read(&chemin).unwrap_or_else(|e| panic!("lecture de {}: {e}", chemin.display()))
        };
        let (network, profilage, regles) = bases();
        let comptes = lire("0_comptes.csv");
        let connus = String::from_utf8(comptes.clone()).unwrap().lines().skip(1)
            .map(|l| l.split(';').next().unwrap().to_string()).collect();
        network.definir_comptes_centraux(crate::network::ComptesCentraux::Connus(connus));
        let importer = |kind, nom: &str| {
            let resultat = network.import_core_file(&agent(), kind, nom, &lire(nom), None).expect(nom);
            alimenter_profilage(&resultat.lot, &profilage, &regles).expect("passerelle");
            resultat
        };
        assert_eq!(importer(CoreImportKind::Accounts, "0_comptes.csv").rejected_rows, 0);
        assert_eq!(importer(CoreImportKind::Transactions, "1_comptes_mules.csv").rejected_rows, 0);
        let max = importer(CoreImportKind::Transactions, "2_import_max.csv");
        assert_eq!((max.total_rows, max.rejected_rows), (10_000, 0));
        assert_eq!(importer(CoreImportKind::Transactions, "3_seuil_journalier.csv").rejected_rows, 0);
        let inconnu = importer(CoreImportKind::Transactions, "4_compte_inexistant.csv");
        assert_eq!(inconnu.rejected_rows, 1);
        assert!(inconnu.errors[0].message.contains("L1-INCONNU-01 absent de la base centrale"));

        let alertes = profilage.alertes().expect("alertes");
        assert!(alertes.iter().any(|a| a.type_alerte == "cumul_consolide_identification_renforcee"
            && a.client_id == identifiant_dossier("L1-SEUIL-01")));
        let (operations, titulaires) = profilage.operations_pour_reseaux(PREFIXE_IMPORT).expect("opérations");
        let reseaux = crate::synchro_centrale::reseaux_import(&operations, &titulaires);
        let mule = reseaux.iter().find(|r| r.compte == "L1-MULE-01").expect("compte mule détecté");
        assert_eq!(mule.regles, ["M01", "M02", "M04", "M07"]);
        assert_eq!(mule.gravite, "critique");
        let a_deposer = crate::synchro_centrale::regrouper_import(&alertes, &reseaux);
        let depot_mule = a_deposer.iter().find(|a| a.compte == "L1-MULE-01").expect("alerte mule à déposer");
        assert!(depot_mule.categorie.contains("mule"), "{}", depot_mule.categorie);
        // Graphe affiché par « Instruire » : calculé sur les opérations du poste.
        let graphe = crate::synchro_centrale::reseau_importe(&profilage, "L1-MULE-01").expect("graphe").expect("réseau");
        assert!(graphe.noeuds.len() >= 12, "{} noeuds", graphe.noeuds.len());
        assert!(crate::synchro_centrale::reseau_importe(&profilage, "L1-SEUIL-01").expect("graphe").is_none());
        println!("réseaux : {:?}", reseaux.iter().map(|r| (&r.compte, &r.regles)).collect::<Vec<_>>());
        println!("alertes à déposer : {}", a_deposer.len());
    }

    #[test]
    fn un_type_doperation_inconnu_rejette_la_ligne_sans_creer_de_compte() {
        let (network, _, _) = bases();
        let operations = "reference;compte_source;compte_destination;montant;date_operation;type_operation\n\
                          T-1;CF-1;CF-2;1000;2026-10-02 10:00:00;change\n";
        let resultat = network
            .import_core_file(&agent(), CoreImportKind::Transactions, "t.csv", operations.as_bytes(), None)
            .expect("import transactions");
        assert_eq!(resultat.rejected_rows, 1);
        assert!(resultat.errors[0].message.starts_with("Type d'opération inconnu"));
        assert!(network.parties().expect("parties").is_empty());
    }
}
