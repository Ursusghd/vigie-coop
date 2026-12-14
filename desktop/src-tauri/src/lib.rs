mod api;

mod auth;
mod catalogue;
mod central;
mod connecteur;
mod declaration_soupcon;
mod base;
mod cache_central;
mod depot;
mod fiche_analyse;
mod identity;
mod import_fichier;
mod journal;
mod network;
mod passerelle_profilage;
mod ppe;
mod profilage;
mod regles;
mod reports;
mod reseaux;
mod schema_version;
mod synchro_centrale;
mod watchlist_onu;
mod listes_sanctions;

use auth::{AuthState, Rattachement, Role, SessionView};
use central::{CentralState, ConfigCentrale, EtapeCode};
use catalogue::{RegleCatalogue, ScenarioCatalogue, SyntheseCatalogue};
use declaration_soupcon::{
    DeclarationSoupconExport, DeclarationSoupconInput, ReportActor as DeclarationSoupconActor,
};
use fiche_analyse::{
    FicheAnalyseExport, FicheAnalyseInput, ReportActor as FicheAnalyseActor,
};
use import_fichier::{AnalyseFichier, Apercu, Correspondance};
use identity::{
    GroupeIdentite, IdentiteSaisie, IdentityState, ReconciliationView, SanctionsMatchView,
    SignalModuleAval, WatchlistHealthView,
};
use journal::{EntreeJournal, JournalState, VerificationJournal};
use cache_central::CacheCentral;
use std::sync::Mutex;
use watchlist_onu::ResultatImportOnu;
use network::{
    CoreImportActor, CoreImportKind, CoreImportResult, NetworkGraph, NetworkPartySummary,
    NetworkState,
};
use ppe::{PpeState, PpeStatutView};
use profilage::{
    AlerteProfilView, CategorieView, ProfilClientView, ProfilDetail, ProfilageState,
    ReevaluationView,
};
use regles::{AlerteRegleView, HistoriqueRegleView, RegleLocaleInput, RegleLocaleView, ReglesState};
use reports::{AlertReportExport, AlertReportInput, ReportActor};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

#[tauri::command(rename_all = "camelCase")]
fn get_network(
    auth: State<'_, AuthState>,
    state: State<'_, NetworkState>,
    party_id: String,
    max_depth: Option<u8>,
) -> Result<NetworkGraph, String> {
    auth.exiger_conformite()?;
    state.graph(&party_id, max_depth.unwrap_or(2))
}

#[tauri::command]
fn list_network_parties(
    auth: State<'_, AuthState>,
    state: State<'_, NetworkState>,
) -> Result<Vec<NetworkPartySummary>, String> {
    auth.exiger_conformite()?;
    state.parties()
}

#[tauri::command(async)]
fn refresh_network_projection(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, NetworkState>,
) -> Result<usize, String> {
    let acteur = auth.exiger_conformite()?;
    let nombre = state.refresh()?;
    journal.tracer(&acteur, "verification_reseau", "reseau", &format!("{nombre} liens recalculés"))?;
    Ok(nombre)
}

/// Étape 1 d'un import : colonnes du fichier et correspondance proposée.
/// Rien n'est enregistré.
#[tauri::command(async, rename_all = "camelCase")]
fn analyser_fichier_import(
    auth: State<'_, AuthState>,
    kind: CoreImportKind,
    file_name: String,
    bytes: Vec<u8>,
) -> Result<AnalyseFichier, String> {
    auth.exiger_conformite()?;
    import_fichier::analyser(kind, &file_name, &bytes)
}

/// Étape 2 : résultat de la conversion avec les colonnes choisies par
/// l'agent. Rien n'est enregistré.
#[tauri::command(async, rename_all = "camelCase")]
fn apercu_fichier_import(
    auth: State<'_, AuthState>,
    kind: CoreImportKind,
    file_name: String,
    bytes: Vec<u8>,
    correspondance: Correspondance,
) -> Result<Apercu, String> {
    auth.exiger_conformite()?;
    import_fichier::apercu(kind, &file_name, &bytes, &correspondance)
}

/// Import d'un fichier du core banking. Après l'écriture dans la base
/// réseau, le lot est versé au profilage (passerelle_profilage.rs), dont la
/// détection est relancée, puis les règles locales sont réévaluées : un
/// import réel produit ainsi les mêmes alertes que les données de
/// démonstration (exigence CIF S06). Les modules restent indépendants, c'est
/// cette commande qui les relie.
#[tauri::command(rename_all = "camelCase")]
async fn import_core_banking_file(
    app: AppHandle,
    auth: State<'_, AuthState>,
    progression: tauri::ipc::Channel<String>,
    kind: CoreImportKind,
    file_name: String,
    bytes: Vec<u8>,
    correspondance: Option<Correspondance>,
) -> Result<CoreImportResult, String> {
    let acteur = auth.exiger_conformite()?;
    if matches!(kind, CoreImportKind::Transactions) {
        let _ = progression.send("Vérification des comptes auprès de la base centrale…".to_owned());
        rafraichir_comptes_centraux(&app.state::<CentralState>(), &app.state::<CacheCentral>(), &app.state::<NetworkState>()).await;
    }
    tauri::async_runtime::spawn_blocking(move || {
    let informer = |texte: &str| {
        let _ = progression.send(texte.to_owned());
    };
    let journal = app.state::<JournalState>();
    let state = app.state::<NetworkState>();
    let profilage = app.state::<Arc<ProfilageState>>();
    let regles = app.state::<Arc<ReglesState>>();
    informer("1/3 · Validation et enregistrement du lot…");
    let actor = CoreImportActor { nom: acteur.nom.clone(), role: acteur.role.code().to_string() };
    let mut resultat = state.import_core_file(&actor, kind, &file_name, &bytes, correspondance.as_ref())?;
    informer("2/3 · Recalcul des profils et règles…");
    let bilan = match passerelle_profilage::alimenter_profilage(&resultat.lot, &profilage, &regles) {
        Ok(bilan) => bilan,
        Err(erreur) => {
            // Le lot réseau est déjà validé : la trace doit le dire, et
            // l'agent doit savoir que le profilage n'a pas suivi. Réimporter
            // le même fichier est sans risque (import idempotent).
            journal.tracer(
                &acteur,
                "import_core_banking",
                &format!("lot:{}", resultat.batch_id),
                &format!(
                    "{} ({}) : {} lignes, {} insérées, {} mises à jour, {} rejetées ; profilage en échec : {erreur}",
                    resultat.file_name, resultat.file_type, resultat.total_rows,
                    resultat.inserted_rows, resultat.updated_rows, resultat.rejected_rows
                ),
            )?;
            return Err(format!(
                "Lot {} enregistré dans la base réseau, mais le profilage n'a pas pu être alimenté : {erreur}",
                resultat.batch_id
            ));
        }
    };
    informer("3/3 · Journalisation…");
    // Alertes du lot vers la file commune (téléphones, autres postes).
    let _ = deposer_alertes_import(&app.state::<CacheCentral>(), &profilage);
    resultat.profilage_transactions_transmises = bilan.transactions_transmises;
    resultat.profilage_transactions_ecartees = bilan.transactions_ecartees;
    resultat.profilage_transactions_retirees = bilan.transactions_retirees;
    resultat.alertes_profilage = bilan.alertes_profilage;
    resultat.alertes_regles_locales = bilan.alertes_regles_locales;
    journal.tracer(
        &acteur,
        "import_core_banking",
        &format!("lot:{}", resultat.batch_id),
        &format!(
            "{} ({}) : {} lignes, {} insérées, {} mises à jour, {} rejetées ; profilage : \
             {} opérations transmises, {} écartées, {} retirées du calcul, {} nouvelles alertes de profil, \
             {} nouvelles alertes de règles locales ; colonnes : {}",
            resultat.file_name, resultat.file_type, resultat.total_rows,
            resultat.inserted_rows, resultat.updated_rows, resultat.rejected_rows,
            bilan.transactions_transmises, bilan.transactions_ecartees, bilan.transactions_retirees,
            bilan.alertes_profilage, bilan.alertes_regles_locales, resultat.correspondance
        ),
    )?;
    Ok(resultat)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command(async, rename_all = "camelCase")]
fn export_alert_report_pdf(
    app: AppHandle,
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    report: AlertReportInput,
) -> Result<AlertReportExport, String> {
    let acteur = auth.exiger_conformite()?;
    let actor = ReportActor { nom: acteur.nom.clone(), role: acteur.role.code().to_string() };
    let mut export = reports::export_alert_report_pdf(&app, &actor, &report)?;
    export.path = enregistrer_sous(&app, "Enregistrer le rapport d'alerte", &export.path, &export.file_name);
    journal.tracer(&acteur, "export_rapport_alerte", &format!("alerte:{}", report.alerte_id), &export.file_name)?;
    Ok(export)
}

/// Le document est d'abord archivé dans le dossier des exports du poste,
/// puis l'agent choisit où en enregistrer une copie (fenêtre « Enregistrer
/// sous »). S'il annule, le chemin de l'archive est rendu.
fn enregistrer_sous(app: &AppHandle, titre: &str, archive: &str, nom: &str) -> String {
    use tauri_plugin_dialog::DialogExt;
    let choix = app.dialog().file().set_title(titre).set_file_name(nom)
        .add_filter("Document PDF", &["pdf"]).blocking_save_file();
    match choix.and_then(|c| c.into_path().ok()) {
        Some(chemin) if std::fs::copy(archive, &chemin).is_ok() => chemin.display().to_string(),
        _ => archive.to_string(),
    }
}

#[tauri::command(async, rename_all = "camelCase")]
fn export_fiche_analyse_pdf(
    app: AppHandle,
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    fiche: FicheAnalyseInput,
) -> Result<FicheAnalyseExport, String> {
    let acteur = auth.exiger_conformite()?;
    let actor = FicheAnalyseActor { nom: acteur.nom.clone(), role: acteur.role.code().to_string() };
    let mut export = fiche_analyse::export_fiche_analyse_pdf(&app, &actor, &fiche)?;
    export.path = enregistrer_sous(&app, "Enregistrer la fiche d'analyse", &export.path, &export.file_name);
    journal.tracer(&acteur, "export_fiche_analyse", &format!("alerte:{}", fiche.alerte_id), &export.file_name)?;
    Ok(export)
}

#[tauri::command(async, rename_all = "camelCase")]
fn export_declaration_soupcon_pdf(
    app: AppHandle,
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    declaration: DeclarationSoupconInput,
) -> Result<DeclarationSoupconExport, String> {
    let acteur = auth.exiger_conformite()?;
    let actor = DeclarationSoupconActor { nom: acteur.nom.clone(), role: acteur.role.code().to_string() };
    let mut export = declaration_soupcon::export_declaration_soupcon_pdf(&app, &actor, &declaration)?;
    export.path = enregistrer_sous(&app, "Enregistrer la déclaration de soupçon", &export.path, &export.file_name);
    journal.tracer(&acteur, "export_declaration_soupcon", &format!("alerte:{}", declaration.alerte_id), &export.file_name)?;
    Ok(export)
}

#[tauri::command(async)]
fn detect_sanctions_matches(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<IdentityState>>,
) -> Result<usize, String> {
    let acteur = auth.exiger_conformite()?;
    let nombre = state.detect_sanctions_matches()?;
    journal.tracer(&acteur, "verification_sanctions", "sanctions", &format!("{nombre} correspondances détectées"))?;
    Ok(nombre)
}

#[tauri::command(rename_all = "camelCase")]
fn list_sanctions_matches(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<IdentityState>>,
    coopec_id: Option<String>,
) -> Result<Vec<SanctionsMatchView>, String> {
    auth.exiger_conformite()?;
    state.list_sanctions_matches(coopec_id.as_deref())
}

/// Une recherche est rattachée à la personne recherchée (A05), sans copier
/// au journal les autres éléments d'identité saisis (pièce, téléphone...).
fn objet_recherche(saisie: &IdentiteSaisie) -> String {
    format!("personne:{} {}", saisie.nom.trim(), saisie.prenoms.trim())
}

#[tauri::command(rename_all = "camelCase")]
fn cribler_identite(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<IdentityState>>,
    saisie: IdentiteSaisie,
) -> Result<Vec<SanctionsMatchView>, String> {
    let acteur = auth.exiger_agent()?;
    let resultats = state.cribler_identite(&saisie)?;
    journal.tracer(&acteur, "recherche_criblage", &objet_recherche(&saisie), &format!("{} résultats", resultats.len()))?;
    Ok(resultats)
}

#[tauri::command(rename_all = "camelCase")]
fn rechercher_identite_doublons(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<IdentityState>>,
    saisie: IdentiteSaisie,
) -> Result<Vec<ReconciliationView>, String> {
    let acteur = auth.exiger_agent()?;
    let resultats = state.rechercher_identite_doublons(&saisie)?;
    journal.tracer(&acteur, "recherche_doublons", &objet_recherche(&saisie), &format!("{} résultats", resultats.len()))?;
    Ok(resultats)
}

#[tauri::command(rename_all = "camelCase")]
fn decide_sanctions_match(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    identity: State<'_, Arc<IdentityState>>,
    ppe: State<'_, PpeState>,
    id: String,
    decision: String,
    decision_motif: String,
) -> Result<(), String> {
    let acteur = auth.exiger_conformite()?;
    let context = identity.sanctions_decision_context(&id)?;
    identity.decide_sanctions_match(&id, &decision, &acteur.nom, &decision_motif)?;
    journal.tracer(
        &acteur,
        "decision_sanctions",
        &format!("sanctions:{id}"),
        &format!("{decision} ({} {}) : {decision_motif}", context.source, context.type_liste),
    )?;
    if decision == "confirmee" && context.type_liste == "ppe" {
        ppe.enregistrer_correspondance_liste(
            &context.client_identity_id,
            &format!(
                "Correspondance confirmée avec {} : {}",
                context.source, context.motif
            ),
            Some("Loi uniforme UMOA LBC/FT/FP, art. 29"),
        )?;
    }
    Ok(())
}

/// Import de la liste récapitulative de l'ONU, à partir du fichier XML
/// officiel fourni par l'agent. Réservé à la conformité, comme tout ce qui
/// touche au référentiel de criblage.
#[tauri::command(async, rename_all = "camelCase")]
fn importer_liste_onu(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<IdentityState>>,
    xml: String,
) -> Result<ResultatImportOnu, String> {
    let acteur = auth.exiger_conformite()?;
    let resultat = state.importer_liste_onu(&xml)?;
    journal.tracer(
        &acteur,
        "import_liste_onu",
        &format!("liste_onu:{}", resultat.version),
        &format!("{} personnes, {} entités", resultat.personnes, resultat.entites),
    )?;
    Ok(resultat)
}

#[tauri::command]
fn get_watchlist_health(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<IdentityState>>,
) -> Result<Vec<WatchlistHealthView>, String> {
    auth.lecture_en_fond()?;
    state.watchlist_health()
}

#[tauri::command(async)]
fn detect_identity_reconciliations(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<IdentityState>>,
) -> Result<usize, String> {
    let acteur = auth.exiger_conformite()?;
    let nombre = state.detect_identity_reconciliations()?;
    journal.tracer(&acteur, "verification_rapprochements", "rapprochements", &format!("{nombre} rapprochements détectés"))?;
    Ok(nombre)
}

#[tauri::command(rename_all = "camelCase")]
fn list_identity_reconciliations(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<IdentityState>>,
    coopec_id: Option<String>,
) -> Result<Vec<ReconciliationView>, String> {
    auth.exiger_conformite()?;
    state.list_identity_reconciliations(coopec_id.as_deref())
}

#[tauri::command(rename_all = "camelCase")]
fn decide_identity_reconciliation(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<IdentityState>>,
    profilage: State<'_, Arc<ProfilageState>>,
    id: String,
    decision: String,
) -> Result<(), String> {
    let acteur = auth.exiger_conformite()?;
    state.decide_identity_reconciliation(&id, &decision, &acteur.nom)?;
    journal.tracer(&acteur, "decision_rapprochement", &format!("rapprochement:{id}"), &decision)?;
    // Une fusion confirmée change immédiatement la façon dont les seuils et
    // les cumuls sont calculés : les comptes de cette personne ne doivent
    // plus être jugés séparément à partir de cet instant, sans attendre une
    // action supplémentaire de l'agent.
    if decision == "fusion" {
        let groupes: Vec<(String, Vec<String>)> = state
            .groupes_identite()?
            .into_iter()
            .map(|groupe| (groupe.id, groupe.cles_pont))
            .collect();
        profilage.appliquer_groupes(&groupes)?;
    }
    Ok(())
}

/// Décisions confirmées (sanctions) ou de fusion (rapprochement) mises en
/// forme dans le vocabulaire du contrat `RetourModuleAvalDto` attendu par le
/// service séparé `identification-module` (voir
/// `identity.rs`, section « Pont vers le contrat des modules avals »).
/// Aucun appel réseau : cette commande ne fait qu'exposer la traduction,
/// prête pour un futur transport (export, appel HTTP...).
#[tauri::command(rename_all = "camelCase")]
fn list_signaux_module_aval(
    auth: State<'_, AuthState>,
    identity: State<'_, Arc<IdentityState>>,
    ppe: State<'_, PpeState>,
) -> Result<Vec<SignalModuleAval>, String> {
    auth.exiger_conformite()?;
    let mut signaux = identity.signaux_module_aval()?;
    signaux.extend(ppe.signaux_module_aval()?);
    Ok(signaux)
}

#[tauri::command(async)]
fn detect_ppe_statuts(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, PpeState>,
) -> Result<usize, String> {
    let acteur = auth.exiger_conformite()?;
    let nombre = state.detect()?;
    journal.tracer(&acteur, "verification_ppe", "ppe", &format!("{nombre} statuts PPE détectés"))?;
    Ok(nombre)
}

#[tauri::command(rename_all = "camelCase")]
fn list_ppe_statuts(
    auth: State<'_, AuthState>,
    state: State<'_, PpeState>,
    coopec_id: Option<String>,
) -> Result<Vec<PpeStatutView>, String> {
    auth.exiger_conformite()?;
    state.list(coopec_id.as_deref())
}

#[tauri::command(rename_all = "camelCase")]
fn approuver_ppe_statut(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, PpeState>,
    id: String,
    origine_patrimoine: String,
    origine_fonds: String,
) -> Result<(), String> {
    let acteur = auth.exiger_conformite()?;
    state.approuver(&id, &acteur.nom, &origine_patrimoine, &origine_fonds)?;
    journal.tracer(
        &acteur,
        "approbation_ppe",
        &format!("ppe:{id}"),
        &format!("Patrimoine : {origine_patrimoine} ; fonds : {origine_fonds}"),
    )
}

#[tauri::command(rename_all = "camelCase")]
fn rejeter_ppe_statut(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, PpeState>,
    id: String,
    motif: String,
) -> Result<(), String> {
    let acteur = auth.exiger_conformite()?;
    state.rejeter(&id, &acteur.nom, &motif)?;
    journal.tracer(&acteur, "rejet_ppe", &format!("ppe:{id}"), &motif)
}

#[tauri::command(async)]
fn detect_profils(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<ProfilageState>>,
) -> Result<usize, String> {
    let acteur = auth.exiger_conformite()?;
    let nombre = state.detecter_tout()?;
    journal.tracer(&acteur, "verification_profils", "profilage", &format!("{nombre} alertes de profil"))?;
    Ok(nombre)
}

#[tauri::command]
fn list_profil_categories(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<ProfilageState>>,
) -> Result<Vec<CategorieView>, String> {
    auth.exiger_conformite()?;
    state.categories()
}

#[tauri::command]
fn list_profil_clients(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<ProfilageState>>,
) -> Result<Vec<ProfilClientView>, String> {
    auth.exiger_conformite()?;
    state.clients()
}

#[tauri::command]
fn list_profil_alertes(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<ProfilageState>>,
) -> Result<Vec<AlerteProfilView>, String> {
    auth.exiger_conformite()?;
    state.alertes()
}

#[tauri::command(rename_all = "camelCase")]
fn get_profil_detail(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<ProfilageState>>,
    client_id: String,
) -> Result<ProfilDetail, String> {
    let acteur = auth.exiger_conformite()?;
    let detail = state.detail(&client_id)?;
    // Art. 25 : savoir qui a consulté le dossier d'un client.
    journal.tracer(&acteur, "consultation_profil", &format!("client:{client_id}"), "")?;
    Ok(detail)
}

/// Consolide les dossiers qu'un agent a confirmés comme désignant la même
/// personne, puis relance la détection. À partir de là, le seuil comportemental
/// et le cumul journalier de l'article 17 i) s'apprécient sur l'ensemble de ses
/// comptes : répartir ses dépôts entre plusieurs de ses propres dossiers ne
/// permet plus de rester sous les seuils.
///
/// Les deux modules restent indépendants : l'identité fournit des groupes
/// décrits par leurs identifiants forts, le profilage les applique. Aucun des
/// deux ne lit la base de l'autre.
#[tauri::command]
fn consolider_identites(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    identity: State<'_, Arc<IdentityState>>,
    profilage: State<'_, Arc<ProfilageState>>,
) -> Result<usize, String> {
    let acteur = auth.exiger_conformite()?;
    let groupes: Vec<(String, Vec<String>)> = identity
        .groupes_identite()?
        .into_iter()
        .map(|groupe| (groupe.id, groupe.cles_pont))
        .collect();
    let consolides = profilage.appliquer_groupes(&groupes)?;
    journal.tracer(&acteur, "consolidation_identites", "profilage", &format!("{consolides} dossiers consolidés"))?;
    Ok(consolides)
}

#[tauri::command]
fn list_groupes_identite(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<IdentityState>>,
) -> Result<Vec<GroupeIdentite>, String> {
    auth.exiger_conformite()?;
    state.groupes_identite()
}

#[tauri::command]
fn proposer_reevaluations(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<ProfilageState>>,
) -> Result<usize, String> {
    let acteur = auth.exiger_conformite()?;
    let nombre = state.proposer_reevaluations()?;
    journal.tracer(&acteur, "verification_reevaluations", "profilage", &format!("{nombre} réévaluations proposées"))?;
    Ok(nombre)
}

#[tauri::command]
fn list_profil_reevaluations(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<ProfilageState>>,
) -> Result<Vec<ReevaluationView>, String> {
    auth.exiger_conformite()?;
    state.reevaluations()
}

#[tauri::command(rename_all = "camelCase")]
fn decider_reevaluation(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<ProfilageState>>,
    id: String,
    decision: String,
) -> Result<(), String> {
    let acteur = auth.exiger_conformite()?;
    state.decider_reevaluation(&id, &decision, &acteur.nom)?;
    journal.tracer(&acteur, "decision_reevaluation", &format!("reevaluation:{id}"), &decision)
}

/// Catalogue des règles de détection : ce que le moteur sait détecter, avec
/// pour chaque règle son statut réel et la nature de son fondement
/// (obligation légale citée, ou simple indicateur de risque).
#[tauri::command]
fn list_catalogue_regles(auth: State<'_, AuthState>) -> Result<Vec<RegleCatalogue>, String> {
    auth.exiger_agent()?;
    Ok(catalogue::REGLES.to_vec())
}

#[tauri::command]
fn list_catalogue_scenarios(auth: State<'_, AuthState>) -> Result<Vec<ScenarioCatalogue>, String> {
    auth.exiger_agent()?;
    Ok(catalogue::SCENARIOS.to_vec())
}

#[tauri::command]
fn get_catalogue_synthese(auth: State<'_, AuthState>) -> Result<SyntheseCatalogue, String> {
    auth.exiger_agent()?;
    Ok(catalogue::synthese())
}

#[tauri::command(rename_all = "camelCase")]
fn creer_regle_locale(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<ReglesState>>,
    entree: RegleLocaleInput,
) -> Result<RegleLocaleView, String> {
    let acteur = auth.exiger_conformite()?;
    let regle = state.creer(entree, &acteur.nom)?;
    journal.tracer(&acteur, "creation_regle_locale", &format!("regle:{}", regle.id), &regle.libelle)?;
    Ok(regle)
}

#[tauri::command(rename_all = "camelCase")]
fn modifier_regle_locale(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<ReglesState>>,
    id: String,
    entree: RegleLocaleInput,
) -> Result<RegleLocaleView, String> {
    let acteur = auth.exiger_conformite()?;
    let regle = state.modifier(&id, entree, &acteur.nom)?;
    journal.tracer(&acteur, "modification_regle_locale", &format!("regle:{}", regle.id), &regle.libelle)?;
    Ok(regle)
}

#[tauri::command(rename_all = "camelCase")]
fn changer_statut_regle_locale(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    state: State<'_, Arc<ReglesState>>,
    id: String,
    statut: String,
) -> Result<(), String> {
    let acteur = auth.exiger_conformite()?;
    state.changer_statut(&id, &statut, &acteur.nom)?;
    journal.tracer(&acteur, "statut_regle_locale", &format!("regle:{id}"), &statut)
}

#[tauri::command]
fn list_regles_locales(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<ReglesState>>,
) -> Result<Vec<RegleLocaleView>, String> {
    auth.exiger_conformite()?;
    state.lister()
}

#[tauri::command(rename_all = "camelCase")]
fn historique_regle_locale(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<ReglesState>>,
    regle_id: String,
) -> Result<Vec<HistoriqueRegleView>, String> {
    auth.exiger_conformite()?;
    state.historique(&regle_id)
}

/// Récupère les transactions du module de profilage et les évalue contre
/// les règles locales actives. Les deux modules restent indépendants :
/// c'est cette commande, pas l'un ou l'autre module, qui les relie.
#[tauri::command(async)]
fn evaluer_regles_locales(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    profilage: State<'_, Arc<ProfilageState>>,
    regles: State<'_, Arc<ReglesState>>,
) -> Result<usize, String> {
    let acteur = auth.exiger_conformite()?;
    let transactions = profilage.toutes_transactions()?;
    let nombre = regles.evaluer(&transactions)?;
    journal.tracer(
        &acteur,
        "verification_regles_locales",
        "regles",
        &format!("{nombre} alertes sur {} transactions", transactions.len()),
    )?;
    Ok(nombre)
}

#[tauri::command]
fn list_regles_locales_alertes(
    auth: State<'_, AuthState>,
    state: State<'_, Arc<ReglesState>>,
) -> Result<Vec<AlerteRegleView>, String> {
    auth.exiger_conformite()?;
    state.alertes()
}

// --- Session de l'agent (S03) -----------------------------------------------
// Seules commandes accessibles sans session : elles servent à en ouvrir une.

#[tauri::command(rename_all = "camelCase")]
fn se_connecter(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    identifiant: String,
    mot_de_passe: String,
) -> Result<SessionView, String> {
    match auth.se_connecter(&identifiant, &mot_de_passe) {
        Ok(session) => {
            journal.tracer(&auth.exiger_connecte()?, "connexion", "session", "")?;
            Ok(session)
        }
        Err(erreur) => {
            journal.tracer_sans_session(&identifiant.trim().to_lowercase(), "connexion_refusee", &erreur)?;
            Err(erreur)
        }
    }
}

#[tauri::command]
async fn se_deconnecter(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    journal: State<'_, JournalState>,
    cache: State<'_, CacheCentral>,
) -> Result<(), String> {
    let trace = match auth.exiger_connecte() {
        Ok(acteur) => journal.tracer(&acteur, "deconnexion", "session", ""),
        Err(_) => Ok(()),
    };
    let email = auth.email_session_centrale().ok().flatten();
    auth.se_deconnecter()?;
    // Les jetons sont oubliés quoi qu'il arrive, après un court délai laissé
    // aux derniers actes pour atteindre le journal central.
    let liberee = central.fermer_apres_envoi().await;
    // Place libérée dans la base : un autre poste peut maintenant ouvrir ce
    // compte, donc ce poste ne doit plus pouvoir le rouvrir sans réseau.
    if let (true, Some(email)) = (liberee, email) {
        let _ = cache.changer_rafraichissement(&email, None);
    }
    trace
}

#[tauri::command]
fn session_courante(auth: State<'_, AuthState>) -> Result<Option<SessionView>, String> {
    auth.session_courante()
}

#[tauri::command]
fn verrouiller_session(auth: State<'_, AuthState>, journal: State<'_, JournalState>) -> Result<(), String> {
    if let Ok(acteur) = auth.exiger_connecte() {
        journal.tracer(&acteur, "verrouillage", "session", "Inactivité")?;
    }
    auth.verrouiller()
}

#[tauri::command(rename_all = "camelCase")]
async fn deverrouiller_session(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    journal: State<'_, JournalState>,
    cache: State<'_, CacheCentral>,
    mot_de_passe: String,
) -> Result<SessionView, String> {
    // Session ouverte par la base centrale : le mot de passe est revérifié
    // par le serveur. Sans réseau, il est vérifié sur le poste avec
    // l'empreinte gardée à la dernière connexion complète, comme à la
    // connexion hors ligne.
    let resultat = match auth.email_session_centrale()? {
        Some(email) => match central.verifier_mot_de_passe(&email, &mot_de_passe).await {
            Ok(true) => auth.lever_verrou_central(),
            Ok(false) => Err(central::ERREUR_IDENTIFIANTS.to_string()),
            Err(erreur) if erreur_de_reseau(&erreur) => match cache.identite_par_email(&email)? {
                Some(identite) if auth::verifier_empreinte(&identite.empreinte, &mot_de_passe) => auth.lever_verrou_central(),
                Some(_) => Err(central::ERREUR_IDENTIFIANTS.to_string()),
                None => Err("Déverrouillage impossible sans réseau : aucune connexion complète de ce compte sur ce poste.".to_string()),
            },
            Err(erreur) => Err(erreur),
        },
        None => auth.deverrouiller(&mot_de_passe),
    };
    match resultat {
        Ok(session) => {
            journal.tracer(&auth.exiger_connecte()?, "deverrouillage", "session", "")?;
            Ok(session)
        }
        Err(erreur) => {
            if let Some(session) = auth.session_courante()? {
                journal.tracer_sans_session(&session.identifiant, "deverrouillage_refuse", &erreur)?;
            }
            Err(erreur)
        }
    }
}

// --- Connexion par la base centrale, double authentification ----------------

#[tauri::command]
fn connexion_centrale_disponible(central: State<'_, CentralState>) -> bool {
    central.disponible()
}

/// Étape 1 : mot de passe vérifié par la base centrale. Aucune session n'est
/// ouverte ici : il faut encore le code à 6 chiffres (étape 2).
#[tauri::command(rename_all = "camelCase")]
async fn se_connecter_central(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    journal: State<'_, JournalState>,
    cache: State<'_, CacheCentral>,
    etat: State<'_, Mutex<EtatHorsLigne>>,
    identifiant: String,
    mot_de_passe: String,
) -> Result<ResultatConnexion, String> {
    let identifiant_norme = identifiant.trim().to_lowercase();
    match central.mot_de_passe(&identifiant, &mot_de_passe).await {
        Ok(etape) => {
            // Empreinte gardée en mémoire jusqu'au code : elle n'est écrite
            // sur le poste qu'après une connexion complète.
            if let Ok(empreinte) = auth::calculer_empreinte(&mot_de_passe) {
                if let Ok(mut e) = etat.lock() {
                    e.empreinte_en_attente = Some((identifiant_norme, empreinte));
                }
            }
            if let Ok(mut e) = etat.lock() {
                e.mot_de_passe_faible = !auth::mot_de_passe_conforme(&mot_de_passe);
            }
            Ok(ResultatConnexion { etape: Some(etape), session: None })
        }
        Err(erreur) if erreur == central::ERREUR_RESEAU => {
            // Sans réseau : le mot de passe est vérifié sur le poste.
            if let Some(identite) = cache.identite(&identifiant_norme)? {
                if !auth::verifier_empreinte(&identite.empreinte, &mot_de_passe) {
                    let _ = journal.tracer_sans_session(&identifiant_norme, "connexion_hors_ligne_refusee", "mot de passe incorrect");
                    return Err(central::ERREUR_IDENTIFIANTS.to_string());
                }
                let recente = chrono::DateTime::parse_from_rfc3339(&identite.code_valide_le)
                    .map(|le| chrono::Utc::now().signed_duration_since(le) < chrono::Duration::days(JOURS_CONNEXION_HORS_LIGNE))
                    .unwrap_or(false);
                if !recente {
                    return Err(CONNEXION_HORS_LIGNE_IMPOSSIBLE.to_string());
                }
                // Le poste ne détient plus la place du compte (déconnexion
                // faite en ligne, ou session remplacée) : un autre appareil
                // peut l'occuper, la connexion demande donc le réseau.
                if identite.rafraichissement.is_none() {
                    return Err("Connexion impossible sans réseau : ce compte a été fermé sur ce poste (déconnexion). La prochaine connexion demande le réseau.".to_string());
                }
                let vue = vue_depuis_profil(&identite.profil)?;
                let session = auth.ouvrir_session_centrale(vue, identite.email.clone())?;
                if let Ok(mut e) = etat.lock() {
                    e.hors_ligne = true;
                }
                journal.tracer(&auth.exiger_connecte()?, "connexion", "session", "hors ligne, mot de passe vérifié sur le poste")?;
                return Ok(ResultatConnexion { etape: None, session: Some(session) });
            }
            // Compte local du poste (secours, démonstration).
            match auth.se_connecter(&identifiant, &mot_de_passe) {
                Ok(session) => {
                    journal.tracer(&auth.exiger_connecte()?, "connexion", "session", "compte local du poste")?;
                    Ok(ResultatConnexion { etape: None, session: Some(session) })
                }
                Err(_) => Err(CONNEXION_HORS_LIGNE_IMPOSSIBLE.to_string()),
            }
        }
        Err(erreur) => {
            // Identifiant inconnu de la base centrale : peut-être un compte
            // local du poste, essayé avec le même formulaire.
            if erreur == central::ERREUR_IDENTIFIANTS {
                if let Ok(session) = auth.se_connecter(&identifiant, &mot_de_passe) {
                    journal.tracer(&auth.exiger_connecte()?, "connexion", "session", "compte local du poste")?;
                    return Ok(ResultatConnexion { etape: None, session: Some(session) });
                }
            }
            let _ = journal.tracer_sans_session(&identifiant_norme, "connexion_centrale_refusee", &erreur);
            Err(erreur)
        }
    }
}

/// Connexion sans réseau autorisée si la dernière connexion complète (avec
/// code) sur ce poste date de moins de 7 jours.
const JOURS_CONNEXION_HORS_LIGNE: i64 = 7;
const CONNEXION_HORS_LIGNE_IMPOSSIBLE: &str =
    "Connexion impossible sans Internet : première connexion sur ce poste, ou dernière connexion avec code il y a plus de 7 jours.";

/// Résultat de l'étape mot de passe : soit le code est attendu (`etape`),
/// soit la session est déjà ouverte (sans réseau, ou compte local).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ResultatConnexion {
    etape: Option<EtapeCode>,
    session: Option<SessionView>,
}

fn vue_depuis_profil(profil: &serde_json::Value) -> Result<SessionView, String> {
    let texte = |cle: &str| profil.get(cle).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    Ok(SessionView {
        identifiant: texte("identifiant"),
        nom: texte("nom"),
        role: Role::depuis_base(&texte("role"))?,
        reseau: texte("reseau"),
        coopec: texte("coopec"),
        agence: texte("agence"),
        centrale: true,
        avertissement: None,
        changer_mot_de_passe: false,
    })
}

/// Étape 2 : code à 6 chiffres vérifié par la base centrale, puis ouverture
/// de la session avec le rôle et le rattachement lus dans la base.
#[tauri::command(rename_all = "camelCase")]
async fn valider_code_central(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    journal: State<'_, JournalState>,
    cache: State<'_, CacheCentral>,
    etat: State<'_, Mutex<EtatHorsLigne>>,
    code: String,
) -> Result<SessionView, String> {
    let (profil, email) = match central.valider_code(&code).await {
        Ok(resultat) => resultat,
        Err(erreur) => {
            let _ = journal.tracer_sans_session("base centrale", "code_refuse", &erreur);
            return Err(erreur);
        }
    };
    let vue = SessionView {
        identifiant: profil.identifiant,
        nom: profil.nom,
        role: Role::depuis_base(&profil.role)?,
        reseau: profil.reseau,
        coopec: profil.coopec,
        agence: profil.agence,
        centrale: true,
        avertissement: None,
        changer_mot_de_passe: false,
    };
    // Connexion complète : le poste garde de quoi reconnaître cet agent
    // sans réseau (empreinte, jeton de renouvellement, profil).
    let empreinte = etat
        .lock()
        .ok()
        .and_then(|mut e| e.empreinte_en_attente.take())
        .filter(|(identifiant, _)| *identifiant == vue.identifiant)
        .map(|(_, empreinte)| empreinte);
    if let (Some(empreinte), Ok(profil)) = (empreinte, serde_json::to_value(&vue)) {
        let _ = cache.garder_identite(&cache_central::IdentiteHorsLigne {
            identifiant: vue.identifiant.clone(),
            email: email.clone(),
            empreinte,
            rafraichissement: central.rafraichissement_courant(),
            profil,
            code_valide_le: chrono::Utc::now().to_rfc3339(),
        });
    }
    let mut vue = vue;
    if let Ok(mut e) = etat.lock() {
        e.hors_ligne = false;
        vue.changer_mot_de_passe = std::mem::take(&mut e.mot_de_passe_faible);
    }
    let mut session = auth.ouvrir_session_centrale(vue, email)?;
    journal.tracer(&auth.exiger_connecte()?, "connexion", "session", "base centrale, double authentification")?;
    if profil.autre_session_fermee {
        session.avertissement = Some(
            "Votre compte était ouvert sur un autre poste : cette session-là vient d'être fermée. Si ce n'était pas vous, prévenez le superadmin."
                .to_string(),
        );
    }
    Ok(session)
}

/// Changement du mot de passe par l'agent lui-même (compte de la base
/// centrale), imposé quand l'ancien ne respecte pas les règles.
#[tauri::command]
async fn central_changer_mot_de_passe(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    journal: State<'_, JournalState>,
    cache: State<'_, CacheCentral>,
    nouveau: String,
) -> Result<(), String> {
    if auth.email_session_centrale()?.is_none() {
        return Err("Session de la base centrale requise.".into());
    }
    if !auth::mot_de_passe_conforme(&nouveau) {
        return Err(auth::REGLE_MOT_DE_PASSE.into());
    }
    central.changer_mot_de_passe(&nouveau).await?;
    auth.mot_de_passe_change()?;
    let acteur = auth.exiger_connecte()?;
    // La connexion sans réseau reconnaît désormais le nouveau mot de passe.
    if let (Ok(Some(mut identite)), Ok(empreinte)) = (cache.identite(&acteur.identifiant), auth::calculer_empreinte(&nouveau)) {
        identite.empreinte = empreinte;
        let _ = cache.garder_identite(&identite);
    }
    journal.tracer(&acteur, "changement_mot_de_passe", "session", "Mot de passe mis aux règles")?;
    Ok(())
}

/// État « sans réseau » du poste, lu par la barre d'état (`etat_hors_ligne`).
#[derive(Default)]
pub struct EtatHorsLigne {
    pub hors_ligne: bool,
    /// Heure de la copie servie en dernier, RFC 3339.
    pub copie_du: Option<String>,
    /// Actes refusés par le serveur à l'envoi, depuis le démarrage.
    pub refuses: usize,
    /// Empreinte du mot de passe entre les deux étapes de connexion.
    pub empreinte_en_attente: Option<(String, String)>,
    /// Le mot de passe saisi ne respecte pas les règles : à changer dès la
    /// connexion complète.
    pub mot_de_passe_faible: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct VueHorsLigne {
    hors_ligne: bool,
    copie_du: Option<String>,
    en_attente: usize,
    refuses: usize,
}

#[tauri::command]
fn etat_hors_ligne(etat: State<'_, Mutex<EtatHorsLigne>>, cache: State<'_, CacheCentral>) -> Result<VueHorsLigne, String> {
    let etat = etat.lock().map_err(|_| "État indisponible".to_string())?;
    Ok(VueHorsLigne {
        hors_ligne: etat.hors_ligne,
        copie_du: etat.copie_du.clone(),
        en_attente: cache.nombre_en_file().unwrap_or(0),
        refuses: etat.refuses,
    })
}

/// L'erreur vient-elle de l'absence de réseau (ou d'une session ouverte sans
/// réseau, pas encore reprise) ? Seules celles-là sont couvertes par la copie
/// locale ; un refus du serveur reste un refus.
fn erreur_de_reseau(erreur: &str) -> bool {
    erreur == central::ERREUR_RESEAU || erreur == central::SESSION_RESEAU_ABSENTE
}

const PAS_DE_COPIE: &str = "Pas encore de copie sur ce poste : nécessite Internet une première fois.";

/// Lecture « réseau d'abord, copie ensuite ».
async fn lire_avec_copie<F>(
    cle: &str,
    etat: &Mutex<EtatHorsLigne>,
    cache: &CacheCentral,
    lecture: F,
) -> Result<serde_json::Value, String>
where
    F: std::future::Future<Output = Result<serde_json::Value, String>>,
{
    match lecture.await {
        Ok(valeur) => {
            let _ = cache.garder(cle, &valeur);
            if let Ok(mut e) = etat.lock() {
                e.hors_ligne = false;
                e.copie_du = None;
            }
            Ok(valeur)
        }
        Err(erreur) if erreur_de_reseau(&erreur) => {
            let copie = cache.copie(cle)?;
            if let Ok(mut e) = etat.lock() {
                e.hors_ligne = true;
                if let Some((_, le)) = &copie {
                    e.copie_du = Some(le.clone());
                }
            }
            copie.map(|(valeur, _)| valeur).ok_or_else(|| PAS_DE_COPIE.to_string())
        }
        Err(erreur) => Err(erreur),
    }
}

/// Clé de copie d'un appel de fonction : nom et paramètres (objet JSON, clés
/// triées par serde_json).
fn cle_fonction(fonction: &str, parametres: &serde_json::Value) -> String {
    format!("fn:{fonction}:{parametres}")
}

const CLE_COMPTES_CENTRAUX: &str = "comptes_centraux";

fn vers_comptes_centraux(valeur: &serde_json::Value) -> Option<network::ComptesCentraux> {
    let liste = valeur.as_array()?;
    Some(network::ComptesCentraux::Connus(
        liste.iter().filter_map(|v| v.as_str()).map(|n| n.trim().to_string()).collect(),
    ))
}

/// Dernière liste des comptes de la base centrale gardée sur ce poste.
fn comptes_centraux_du_poste(cache: &CacheCentral) -> network::ComptesCentraux {
    cache
        .copie(CLE_COMPTES_CENTRAUX)
        .ok()
        .flatten()
        .and_then(|(valeur, _)| vers_comptes_centraux(&valeur))
        .unwrap_or(network::ComptesCentraux::Inconnus)
}

/// Liste des comptes reçue du serveur, gardée pour l'import sans réseau. En
/// cas d'échec (pas de réseau, rôle autre que conformité), la liste gardée
/// reste en vigueur.
async fn rafraichir_comptes_centraux(central: &CentralState, cache: &CacheCentral, network: &NetworkState) {
    if !central.session_ouverte() {
        return;
    }
    if let Ok(valeur) = central.fonction("vigie_comptes_connus", serde_json::json!({})).await {
        if let Some(comptes) = vers_comptes_centraux(&valeur) {
            let _ = cache.garder(CLE_COMPTES_CENTRAUX, &valeur);
            network.definir_comptes_centraux(comptes);
        }
    }
}

/// Lecture d'une liste commune (alertes, dossiers).
#[tauri::command]
async fn central_lire(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    etat: State<'_, Mutex<EtatHorsLigne>>,
    cache: State<'_, CacheCentral>,
    ressource: String,
    fond: bool,
) -> Result<serde_json::Value, String> {
    if fond {
        auth.exiger_en_fond()?;
    } else {
        auth.exiger_agent()?;
        exiger_session_centrale(&auth)?;
    }
    lire_avec_copie(&format!("lire:{ressource}"), &etat, &cache, central.lire(&ressource)).await
}

/// File du poste (pas d'un agent) : alertes produites par un import du core
/// banking, à déposer dans la file commune. Elle part avec la session de
/// n'importe quel agent de conformité connecté au réseau (suivre_centrale).
pub const FILE_DU_POSTE: &str = "poste";

/// Met en file le dépôt des alertes d'import dans la base centrale. Le
/// serveur ignore les comptes qu'il ne connaît pas et met à jour une alerte
/// déjà déposée pour le même compte (pas de doublon).
pub fn deposer_alertes_import(cache: &CacheCentral, profilage: &ProfilageState) -> Result<usize, String> {
    let (operations, titulaires) = profilage.operations_pour_reseaux(passerelle_profilage::PREFIXE_IMPORT)?;
    let reseaux = synchro_centrale::reseaux_import(&operations, &titulaires);
    let a_deposer = synchro_centrale::regrouper_import(&profilage.alertes()?, &reseaux);
    if a_deposer.is_empty() {
        return Ok(0);
    }
    let nombre = a_deposer.len();
    for lot in a_deposer.chunks(400) {
        cache.mettre_en_file(
            FILE_DU_POSTE,
            "vigie_deposer_alertes",
            &serde_json::json!({ "p_alertes": lot }),
            &format!("{} alerte(s) d'import vers la file commune", lot.len()),
        )?;
    }
    Ok(nombre)
}

/// Libellé lisible d'un acte mis en file.
fn libelle_acte(fonction: &str, parametres: &serde_json::Value) -> String {
    let texte = |cle: &str| parametres.get(cle).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    match fonction {
        "vigie_agir" => format!("Disposition « {} »", texte("p_libelle")),
        "vigie_ouvrir_alerte" => "Lecture d'une alerte".to_string(),
        "vigie_enregistrer_dossier" => "Compléments d'un dossier".to_string(),
        "vigie_transmettre_dossier" => "Transmission d'un dossier à la conformité".to_string(),
        "vigie_saisir_dossier" => {
            if parametres.get("p_transmettre").and_then(|v| v.as_bool()) == Some(true) {
                "Compléments et transmission d'un dossier".to_string()
            } else {
                "Compléments d'un dossier".to_string()
            }
        }
        "vigie_decider_dossier" => format!("Décision sur un dossier ({})", texte("p_decision")),
        "vigie_renouveler_piece" => "Renouvellement d'une pièce".to_string(),
        "vigie_decider_ppe" => format!("Décision PPE ({})", texte("p_decision")),
        autre => autre.to_string(),
    }
}

/// L'écran montre tout de suite l'acte mis en file : la copie locale est
/// corrigée comme le serveur le fera à l'envoi.
fn appliquer_a_la_copie(cache: &CacheCentral, acteur: &auth::Acteur, fonction: &str, parametres: &serde_json::Value) {
    let p = |cle: &str| parametres.get(cle).cloned().unwrap_or(serde_json::Value::Null);
    let id_dossier = p("p_dossier");
    let id_alerte = p("p_alerte");
    let maintenant = chrono::Utc::now().to_rfc3339();
    let pour_chaque = |cle: &str, id: &serde_json::Value, f: &dyn Fn(&mut serde_json::Map<String, serde_json::Value>)| {
        let _ = cache.modifier_copie(cle, |liste| {
            if let Some(liste) = liste.as_array_mut() {
                for ligne in liste.iter_mut() {
                    if ligne.get("id") == Some(id) {
                        if let Some(objet) = ligne.as_object_mut() {
                            f(objet);
                        }
                    }
                }
            }
        });
    };
    match fonction {
        "vigie_enregistrer_dossier" => pour_chaque("lire:dossiers", &id_dossier, &|d| {
            if let Some(champs) = parametres.get("p_champs").and_then(|c| c.as_object()) {
                for (k, v) in champs {
                    d.insert(k.clone(), v.clone());
                }
            }
            d.insert("modifie_par_nom".into(), acteur.nom.clone().into());
        }),
        // Saisie avec contrôle de version (central/conflits.sql) : la copie
        // garde la version d'origine ; si le dossier a changé sur le serveur
        // entre-temps, l'envoi sera refusé et signalé (conflit de version).
        "vigie_saisir_dossier" => pour_chaque("lire:dossiers", &id_dossier, &|d| {
            if let Some(champs) = parametres.get("p_champs").and_then(|c| c.as_object()) {
                for (k, v) in champs {
                    d.insert(k.clone(), v.clone());
                }
            }
            d.insert("modifie_par_nom".into(), acteur.nom.clone().into());
            if parametres.get("p_transmettre").and_then(|v| v.as_bool()) == Some(true) {
                d.insert("statut".into(), "transmis".into());
                d.insert("transmis_par_nom".into(), acteur.nom.clone().into());
                d.insert("transmis_le".into(), maintenant.clone().into());
            }
        }),
        "vigie_transmettre_dossier" => pour_chaque("lire:dossiers", &id_dossier, &|d| {
            d.insert("statut".into(), "transmis".into());
            d.insert("transmis_par_nom".into(), acteur.nom.clone().into());
            d.insert("transmis_le".into(), maintenant.clone().into());
        }),
        "vigie_decider_dossier" => pour_chaque("lire:dossiers", &id_dossier, &|d| {
            d.insert("statut".into(), p("p_decision"));
            d.insert("decide_par_nom".into(), acteur.nom.clone().into());
            d.insert("decide_le".into(), maintenant.clone().into());
            d.insert("motif_renvoi".into(), p("p_motif"));
        }),
        "vigie_ouvrir_alerte" => pour_chaque("lire:alertes", &id_alerte, &|a| {
            if a.get("lue_par_nom").is_none_or(|v| v.is_null()) {
                a.insert("lue_par_nom".into(), acteur.nom.clone().into());
                a.insert("lue_le".into(), maintenant.clone().into());
            }
        }),
        "vigie_agir" => pour_chaque("lire:alertes", &id_alerte, &|a| {
            let action = serde_json::json!({
                "code": p("p_code"), "libelle": p("p_libelle"), "motif": p("p_motif"),
                "auteur_nom": acteur.nom, "horodatage": maintenant, "enAttente": true
            });
            match a.get_mut("vigie_actions").and_then(|v| v.as_array_mut()) {
                Some(actions) => actions.push(action),
                None => {
                    a.insert("vigie_actions".into(), serde_json::Value::Array(vec![action]));
                }
            }
            if p("p_code") == "prendre_en_charge" {
                a.insert("prise_en_charge_nom".into(), acteur.nom.clone().into());
                a.insert("prise_en_charge_le".into(), maintenant.clone().into());
            }
        }),
        _ => {}
    }
}

/// Appel d'une des fonctions autorisées (central.rs, `FONCTIONS`). Le serveur
/// revérifie le rôle et inscrit l'acte à son journal ; le poste en garde aussi
/// la trace dans le sien. Sans réseau : les lectures sont servies depuis la
/// copie du poste, les écritures partent dans la file d'attente et seront
/// envoyées dans l'ordre au retour du réseau (suivre_centrale).
#[tauri::command]
async fn central_appeler(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    journal: State<'_, JournalState>,
    etat: State<'_, Mutex<EtatHorsLigne>>,
    cache: State<'_, CacheCentral>,
    fonction: String,
    parametres: serde_json::Value,
) -> Result<serde_json::Value, String> {
    auth.exiger_agent()?;
    let acteur = exiger_session_centrale(&auth)?;
    if central::FONCTIONS_LECTURE.contains(&fonction.as_str()) {
        let cle = cle_fonction(&fonction, &parametres);
        let reponse = lire_avec_copie(&cle, &etat, &cache, central.appeler(&fonction, parametres.clone())).await?;
        if fonction == "vigie_client" {
            let objet = parametres.get("p_client").map(|v| v.to_string()).unwrap_or_default();
            journal.tracer(&acteur, &fonction, &format!("base centrale:{objet}"), "")?;
        }
        return Ok(reponse);
    }
    let objet = ["p_alerte", "p_dossier", "p_client", "p_piece", "p_ppe", "p_pays", "p_cle"]
        .iter()
        .find_map(|cle| parametres.get(cle))
        .map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))
        .unwrap_or_default();
    let details = parametres
        .get("p_code")
        .or_else(|| parametres.get("p_decision"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    match central.appeler(&fonction, parametres.clone()).await {
        Ok(reponse) => {
            if let Ok(mut e) = etat.lock() {
                e.hors_ligne = false;
            }
            journal.tracer(&acteur, &fonction, &format!("base centrale:{objet}"), &details)?;
            Ok(reponse)
        }
        Err(erreur) if erreur_de_reseau(&erreur) => {
            if central::FONCTIONS_EN_LIGNE.contains(&fonction.as_str()) {
                return Err("Ce réglage nécessite Internet.".to_string());
            }
            if let Ok(mut e) = etat.lock() {
                e.hors_ligne = true;
            }
            let libelle = libelle_acte(&fonction, &parametres);
            cache.mettre_en_file(&acteur.identifiant, &fonction, &parametres, &libelle)?;
            appliquer_a_la_copie(&cache, &acteur, &fonction, &parametres);
            journal.tracer(&acteur, "acte_en_attente", &format!("base centrale:{objet}"), &format!("{libelle} {details}"))?;
            Ok(serde_json::Value::Null)
        }
        Err(erreur) => Err(erreur),
    }
}

/// Journal commun à tous les téléphones et postes, par pages. Le serveur
/// revérifie le rôle et inscrit la consultation.
#[tauri::command]
async fn central_journal(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    filtres: serde_json::Value,
) -> Result<serde_json::Value, String> {
    auth.exiger_superadmin()?;
    exiger_session_centrale(&auth)?;
    central.fonction("vigie_lire_journal", filtres).await
}

/// Gestion des comptes et rapport d'activité, réservés au superadmin. Le
/// serveur revérifie le rôle et inscrit chaque acte à son journal ; le poste
/// en garde aussi la trace (sans jamais le mot de passe saisi).
#[tauri::command]
async fn central_administrer(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    journal: State<'_, JournalState>,
    fonction: String,
    parametres: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let acteur = auth.exiger_superadmin()?;
    exiger_session_centrale(&auth)?;
    let reponse = central.administrer(&fonction, parametres.clone()).await?;
    if fonction != "vigie_sa_comptes" && fonction != "vigie_sa_agences" {
        let objet = parametres.get("p_identifiant").and_then(|v| v.as_str()).unwrap_or("comptes");
        let motif = parametres.get("p_motif").and_then(|v| v.as_str()).unwrap_or_default();
        journal.tracer(&acteur, &fonction, &format!("base centrale:{objet}"), motif)?;
    }
    Ok(reponse)
}

/// Rapport d'activité des agences mis en PDF, dans Documents/Vigie Coop.
#[tauri::command(async)]
async fn exporter_rapport_activite(
    app: tauri::AppHandle,
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    rapport: reports::RapportActivite,
) -> Result<Option<reports::AlertReportExport>, String> {
    let acteur = auth.exiger_superadmin()?;
    // Le superadmin choisit où enregistrer : fenêtre « Enregistrer sous » du
    // système, ouverte ici (le chemin ne vient que de cette fenêtre). Rien
    // n'est écrit s'il annule.
    let fenetre = app.clone();
    let choix = tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        fenetre
            .dialog()
            .file()
            .set_title("Enregistrer le rapport d'activité")
            .set_file_name(reports::nom_rapport_activite())
            .add_filter("Document PDF", &["pdf"])
            .blocking_save_file()
    })
    .await
    .map_err(|e| format!("Fenêtre d'enregistrement indisponible : {e}"))?;
    let Some(choix) = choix else { return Ok(None) };
    let chemin = choix.into_path().map_err(|e| format!("Emplacement inutilisable : {e}"))?;
    let export = reports::export_rapport_activite_pdf(&chemin, &acteur.nom, &rapport)?;
    journal.tracer(&acteur, "export_rapport_activite", &export.path, &rapport.sous_titre)?;
    Ok(Some(export))
}

/// La session de ce poste est-elle toujours la session en cours du compte ?
/// Appelée toutes les 5 secondes par l'écran. Une connexion du même compte
/// sur un autre ordinateur fait répondre SESSION_REMPLACEE (central.rs ferme
/// alors la session locale) ; l'écran affiche le décompte de 30 secondes.
/// Ne compte pas comme une activité de l'agent.
#[tauri::command]
async fn central_verifier_session(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    cache: State<'_, CacheCentral>,
) -> Result<bool, String> {
    if !central.session_ouverte() {
        // Session ouverte sans réseau : rien à vérifier tant que le serveur
        // n'est pas joignable ; pas de décompte de déconnexion.
        return Ok(auth.email_session_centrale().ok().flatten().is_some());
    }
    match central.fonction("vigie_session_valide", serde_json::json!({})).await {
        Ok(valeur) => Ok(valeur.as_bool().unwrap_or(false)),
        // Base d'une version antérieure, sans cette fonction : rien à signaler.
        Err(erreur) if erreur.contains(central::SESSION_REMPLACEE) => {
            // Éjecté : ce poste ne détient plus la place du compte.
            if let Ok(Some(email)) = auth.email_session_centrale() {
                let _ = cache.changer_rafraichissement(&email, None);
            }
            Err(erreur)
        }
        Err(_) => Ok(true),
    }
}

/// Confirmation d'identité avant une disposition à effet réel.
#[tauri::command(rename_all = "camelCase")]
async fn central_confirmer_identite(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    cache: State<'_, CacheCentral>,
    mot_de_passe: String,
) -> Result<bool, String> {
    exiger_session_centrale(&auth)?;
    let email = auth.email_session_centrale()?.ok_or("Session de la base centrale requise")?;
    match central.verifier_mot_de_passe(&email, &mot_de_passe).await {
        // Sans réseau : vérification sur le poste, avec l'empreinte gardée à
        // la dernière connexion complète.
        Err(erreur) if erreur_de_reseau(&erreur) => Ok(cache
            .identite_par_email(&email)?
            .is_some_and(|identite| auth::verifier_empreinte(&identite.empreinte, &mot_de_passe))),
        autre => autre,
    }
}

/// Lit clients et opérations de la base centrale, relance le moteur de
/// profilage du poste et dépose ses alertes dans la file commune.
#[tauri::command]
async fn central_synchroniser(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    journal: State<'_, JournalState>,
    profilage: State<'_, Arc<ProfilageState>>,
    identites: State<'_, Arc<IdentityState>>,
) -> Result<synchro_centrale::BilanSynchro, String> {
    exiger_session_centrale(&auth)?;
    let acteur = auth.exiger_conformite()?;
    let bilan = synchro_centrale::synchroniser(&central, &profilage, &identites).await?;
    journal.tracer(
        &acteur,
        "analyse_base_centrale",
        "profilage",
        &format!(
            "{} comptes, {} opérations, {} alertes déposées, {} complétées",
            bilan.clients, bilan.operations, bilan.nouvelles, bilan.completees
        ),
    )?;
    Ok(bilan)
}

/// Réseau détecté autour du compte d'une alerte, pour l'afficher en graphe.
#[tauri::command]
async fn central_reseau(
    auth: State<'_, AuthState>,
    central: State<'_, CentralState>,
    etat: State<'_, Mutex<EtatHorsLigne>>,
    cache: State<'_, CacheCentral>,
    profilage: State<'_, Arc<ProfilageState>>,
    compte: String,
) -> Result<serde_json::Value, String> {
    exiger_session_centrale(&auth)?;
    auth.exiger_conformite()?;
    // Compte importé : graphe calculé sur le poste, même sans réseau.
    if let Some(reseau) = synchro_centrale::reseau_importe(&profilage, &compte)? {
        return serde_json::to_value(reseau).map_err(|e| e.to_string());
    }
    let lecture = async {
        let reseau = synchro_centrale::reseau(&central, &profilage, &compte).await?;
        serde_json::to_value(reseau).map_err(|e| e.to_string())
    };
    lire_avec_copie(&format!("reseau:{compte}"), &etat, &cache, lecture).await
}

// --- Suivi de la base centrale : reprise automatique au retour du réseau -------

/// Ce que la barre d'état du poste affiche sur la base centrale.
#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatCentrale {
    pub configuree: bool,
    /// `None` : pas encore vérifié.
    pub en_ligne: Option<bool>,
    pub actes_en_attente: i64,
    /// Heure (RFC 3339) de la dernière analyse automatique réussie.
    pub derniere_analyse: Option<String>,
    pub bilan_analyse: Option<String>,
}

#[derive(Default)]
pub struct SuiviCentrale {
    etat: std::sync::Mutex<EtatCentrale>,
}

/// Analyse automatique des opérations de la base centrale : au retour du
/// réseau, puis toutes les 15 minutes tant qu'un agent de conformité est
/// connecté avec son compte de la base centrale.
const INTERVALLE_ANALYSE_AUTO: std::time::Duration = std::time::Duration::from_secs(15 * 60);
const INTERVALLE_SUIVI: std::time::Duration = std::time::Duration::from_secs(30);

/// Dossier de dépôt du core banking et derniers fichiers traités.
pub struct SuiviDepot {
    pub dossier: std::path::PathBuf,
    pub derniers: Mutex<Vec<depot::ResultatDepot>>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct VueDepot {
    dossier: String,
    derniers: Vec<depot::ResultatDepot>,
}

#[tauri::command]
fn etat_depot(auth: State<'_, AuthState>, suivi: State<'_, SuiviDepot>) -> Result<VueDepot, String> {
    auth.exiger_conformite()?;
    Ok(VueDepot {
        dossier: suivi.dossier.display().to_string(),
        derniers: suivi.derniers.lock().map(|d| d.clone()).unwrap_or_default(),
    })
}

/// Toutes les 30 secondes : importe les fichiers déposés par le core
/// banking et, à son intervalle, lit directement la base du core banking
/// (connecteur.json), puis met en file les alertes vers la base centrale.
async fn surveiller_depot(app: AppHandle) {
    let mut dernier_connecteur: Option<std::time::Instant> = None;
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        let a = app.clone();
        let repertoire = match a.path().app_data_dir() {
            Ok(r) => r,
            Err(_) => continue,
        };
        let config = match connecteur::charger(&repertoire) {
            Ok(c) => c,
            Err(erreur) => {
                eprintln!("{erreur}");
                None
            }
        };
        let lancer_connecteur = config.as_ref().is_some_and(|c| {
            dernier_connecteur.is_none_or(|d| d.elapsed() >= std::time::Duration::from_secs(c.intervalle_minutes.max(1) * 60))
        });
        if lancer_connecteur {
            dernier_connecteur = Some(std::time::Instant::now());
        }
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let suivi = a.state::<SuiviDepot>();
            let journal = a.state::<JournalState>();
            let tracer = |action: &str, objet: &str, detail: &str| {
                let _ = journal.tracer_api("depot", action, objet, detail);
            };
            let mut resultats = depot::traiter(
                &suivi.dossier,
                &a.state::<NetworkState>(),
                &a.state::<Arc<ProfilageState>>(),
                &a.state::<Arc<ReglesState>>(),
                &tracer,
            );
            if let (true, Some(config)) = (lancer_connecteur, config.as_ref()) {
                resultats.extend(connecteur::extraire(
                    config,
                    &repertoire,
                    &a.state::<NetworkState>(),
                    &a.state::<Arc<ProfilageState>>(),
                    &a.state::<Arc<ReglesState>>(),
                    &tracer,
                ));
            }
            if resultats.is_empty() {
                return;
            }
            if resultats.iter().any(|r| r.reussi) {
                let _ = deposer_alertes_import(&a.state::<CacheCentral>(), &a.state::<Arc<ProfilageState>>());
            }
            if let Ok(mut derniers) = suivi.derniers.lock() {
                for r in resultats {
                    derniers.insert(0, r);
                }
                derniers.truncate(20);
            };
        })
        .await;
    }
}

async fn suivre_centrale(app: AppHandle) {
    let mut hors_ligne_avant = false;
    let mut derniere_analyse: Option<std::time::Instant> = None;
    loop {
        let central = app.state::<CentralState>();
        let journal = app.state::<JournalState>();
        let auth = app.state::<AuthState>();
        let en_ligne = if central.disponible() { Some(central.joignable().await) } else { None };
        let cache = app.state::<CacheCentral>();
        let etat_hl = app.state::<Mutex<EtatHorsLigne>>();
        let email_session = auth.email_session_centrale().ok().flatten();

        // Retour du réseau après une connexion ouverte sans réseau : la
        // session reprend avec le jeton de renouvellement gardé, sans code.
        if en_ligne == Some(true) && !central.session_ouverte() {
            if let Some(email) = &email_session {
                if let Ok(Some(identite)) = cache.identite_par_email(email) {
                    match identite.rafraichissement.as_deref() {
                        Some(jeton) => match central.reprendre(jeton).await {
                            Ok(()) => {
                                if let Ok(acteur) = auth.exiger_en_fond() {
                                    let _ = journal.tracer(&acteur, "session_reprise", "session", "retour du réseau");
                                }
                            }
                            Err(erreur) if erreur == central::ERREUR_RESEAU => {}
                            Err(_) => {
                                // Jeton refusé (mot de passe changé, session
                                // fermée ailleurs) : il faut une connexion
                                // complète ; la file reste sur le poste.
                                let _ = cache.changer_rafraichissement(email, None);
                                let _ = auth.se_deconnecter();
                            }
                        },
                        None => {
                            let _ = auth.se_deconnecter();
                        }
                    }
                }
            }
        }

        // Jeton de renouvellement à jour : le serveur le change à chaque
        // renouvellement, l'ancien ne vaut plus.
        if central.session_ouverte() {
            if let (Some(email), Some(jeton)) = (&email_session, central.rafraichissement_courant()) {
                let _ = cache.changer_rafraichissement(email, Some(&jeton));
            }
        }

        if en_ligne == Some(true) && central.session_ouverte() {
            // 0. La file des actes faits sans réseau part, dans l'ordre ;
            // pour un agent de conformité, aussi celle du poste (alertes
            // d'import), puis la copie de la file commune est rafraîchie
            // (lue par l'API du poste, GET /api/v1/alertes).
            if let Ok(acteur) = auth.exiger_en_fond() {
                let mut file = cache.file(&acteur.identifiant).unwrap_or_default();
                if acteur.role == Role::Conformite {
                    rafraichir_comptes_centraux(&central, &cache, &app.state::<NetworkState>()).await;
                    file.extend(cache.file(FILE_DU_POSTE).unwrap_or_default());
                    if let Ok(alertes) = central.lire("alertes").await {
                        let _ = cache.garder("lire:alertes", &alertes);
                    }
                }
                for (id, fonction, parametres, libelle, _le) in file {
                    match central.fonction(&fonction, parametres).await {
                        Ok(_) => {
                            let _ = cache.retirer(id);
                            let _ = journal.tracer(&acteur, "acte_envoye", "base centrale", &libelle);
                        }
                        Err(erreur) if erreur_de_reseau(&erreur) => break,
                        // Session remplacée : la file reste sur le poste et
                        // partira à la prochaine connexion complète.
                        Err(erreur) if erreur.contains(central::SESSION_REMPLACEE) => break,
                        Err(erreur) => {
                            let _ = cache.retirer(id);
                            let _ = journal.tracer(&acteur, "acte_refuse", "base centrale", &format!("{libelle} : {erreur}"));
                            if let Ok(mut e) = etat_hl.lock() {
                                e.refuses += 1;
                            }
                        }
                    }
                }
            }
            if let Ok(mut e) = etat_hl.lock() {
                e.hors_ligne = false;
                e.copie_du = None;
            }
        }
        if en_ligne == Some(false) {
            if let Ok(mut e) = etat_hl.lock() {
                e.hors_ligne = true;
            }
        }

        if en_ligne == Some(true) && central.session_ouverte() {
            let acteur = auth.exiger_en_fond().ok();
            let session_centrale = auth.email_session_centrale().ok().flatten().is_some();
            if let (Some(acteur), true) = (&acteur, session_centrale) {
                // 1. Les actes restés sur le poste partent, dans l'ordre.
                for (id, le, acte) in journal.actes_en_attente(&acteur.identifiant).unwrap_or_default() {
                    match central.transmettre_acte(&acte, Some(&le)).await {
                        Ok(()) => {
                            let _ = journal.retirer_de_lattente(id);
                        }
                        Err(erreur) if erreur == central::ERREUR_RESEAU => break,
                        // Refusé (session remplacée…) : il reste dans le
                        // journal local, inutile de le renvoyer sans fin.
                        Err(_) => {
                            let _ = journal.retirer_de_lattente(id);
                        }
                    }
                }
                // 2. Les opérations arrivées entre-temps sont analysées.
                let a_relancer = hors_ligne_avant || derniere_analyse.is_none_or(|d| d.elapsed() >= INTERVALLE_ANALYSE_AUTO);
                if acteur.role == Role::Conformite && a_relancer {
                    let profilage = app.state::<Arc<ProfilageState>>();
                    if let Some(resultat) = synchro_centrale::synchroniser_si_libre(&central, &profilage, &app.state::<Arc<IdentityState>>()).await {
                        derniere_analyse = Some(std::time::Instant::now());
                        if let Ok(bilan) = resultat {
                            let texte = format!(
                                "automatique{} : {} opérations, {} alertes nouvelles, {} complétées",
                                if hors_ligne_avant { " (retour du réseau)" } else { "" },
                                bilan.operations, bilan.nouvelles, bilan.completees
                            );
                            let _ = journal.tracer(acteur, "analyse_base_centrale", "profilage", &texte);
                            if let Ok(mut etat) = app.state::<SuiviCentrale>().etat.lock() {
                                etat.derniere_analyse = Some(chrono::Utc::now().to_rfc3339());
                                etat.bilan_analyse = Some(format!("{} alerte(s) nouvelle(s), {} complétée(s)", bilan.nouvelles, bilan.completees));
                            }
                        }
                    }
                }
            }
        }
        if !central.session_ouverte() {
            derniere_analyse = None;
        }
        if en_ligne.is_some() {
            hors_ligne_avant = en_ligne == Some(false);
        }
        if let Ok(mut etat) = app.state::<SuiviCentrale>().etat.lock() {
            etat.configuree = central.disponible();
            etat.en_ligne = en_ligne;
            etat.actes_en_attente = journal.nombre_en_attente().unwrap_or(0);
        }
        tokio::time::sleep(INTERVALLE_SUIVI).await;
    }
}

/// État de la base centrale pour la barre d'état (lu toutes les 15 s).
#[tauri::command]
fn etat_centrale(suivi: State<'_, SuiviCentrale>) -> Result<EtatCentrale, String> {
    suivi.etat.lock().map(|e| e.clone()).map_err(|_| "État indisponible".to_string())
}

fn exiger_session_centrale(auth: &AuthState) -> Result<auth::Acteur, String> {
    let acteur = auth.exiger_connecte()?;
    auth.email_session_centrale()?
        .ok_or("Ces données demandent un compte de la base centrale")?;
    Ok(acteur)
}

#[tauri::command]
fn abandonner_connexion_centrale(central: State<'_, CentralState>) {
    central.abandonner();
}

#[tauri::command]
fn comptes_existent(auth: State<'_, AuthState>) -> Result<bool, String> {
    auth.comptes_existent()
}

#[tauri::command(rename_all = "camelCase")]
fn creer_premier_compte(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    identifiant: String,
    nom: String,
    reseau: String,
    coopec: String,
    agence: String,
    mot_de_passe: String,
) -> Result<SessionView, String> {
    let rattachement = Rattachement { reseau: &reseau, coopec: &coopec, agence: &agence };
    let session = auth.creer_premier_compte(&identifiant, &nom, rattachement, &mot_de_passe)?;
    journal.tracer(&auth.exiger_connecte()?, "creation_premier_compte", &format!("compte:{}", session.identifiant), "")?;
    Ok(session)
}

// --- Journal d'audit (S11) --------------------------------------------------

/// Accusé de lecture d'une alerte (art. 19) : l'ouverture du dossier vaut
/// prise de connaissance. Renvoie l'agent et l'heure inscrits au journal.
#[tauri::command(rename_all = "camelCase")]
fn accuser_lecture_alerte(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    alerte_id: String,
) -> Result<EntreeJournal, String> {
    let acteur = auth.exiger_conformite()?;
    let objet = format!("alerte:{alerte_id}");
    journal.tracer(&acteur, "lecture_alerte", &objet, "Accusé de lecture (art. 19)")?;
    journal
        .lister(1, Some(&objet))?
        .into_iter()
        .next()
        .ok_or_else(|| "Accusé de lecture introuvable après inscription".to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn lister_journal(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    limite: Option<usize>,
    objet: Option<String>,
) -> Result<Vec<EntreeJournal>, String> {
    auth.exiger_superadmin()?;
    journal.lister(limite.unwrap_or(200), objet.as_deref())
}

#[tauri::command]
fn verifier_journal(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
) -> Result<VerificationJournal, String> {
    auth.exiger_superadmin()?;
    journal.verifier()
}

#[tauri::command]
fn creer_agent_local(auth: State<'_, AuthState>, journal: State<'_, JournalState>, identifiant: String, nom: String, secret: String) -> Result<(), String> {
    let admin = auth.exiger_superadmin()?;
    auth.creer_agent_local(&identifiant, &nom, &secret)?;
    journal.tracer(&admin, "creation_agent_local", &format!("compte:{}", identifiant.trim().to_lowercase()), "conformite")
}

/// Remplace le jeton d'appairage de l'API mobile (après la perte d'un
/// téléphone appairé, le départ d'un agent, ou par simple hygiène) : le
/// serveur déjà démarré refuse l'ancien jeton dès la requête suivante, sans
/// redémarrage. Renvoie le CHEMIN du fichier qui contient le nouveau jeton,
/// jamais sa valeur, et le journal d'audit ne trace que l'action : un jeton
/// écrit dans le journal ou renvoyé à l'interface finirait affiché ou exporté.
#[tauri::command]
fn renouveler_jeton_api(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    jeton: State<'_, api::ApiJetonState>,
) -> Result<String, String> {
    let acteur = auth.exiger_conformite()?;
    let chemin = jeton.renouveler()?;
    journal.tracer(&acteur, "renouvellement_jeton_api", "api", "")?;
    Ok(chemin.display().to_string())
}

/// État de l'API du poste pour l'écran « À propos » : port, HTTPS,
/// empreinte du certificat à comparer sur le téléphone, emplacement des
/// jetons (jamais leur valeur).
#[tauri::command]
fn etat_api(auth: State<'_, AuthState>, jeton: State<'_, api::ApiJetonState>) -> Result<api::EtatApi, String> {
    auth.exiger_conformite()?;
    Ok(jeton.etat())
}

/// Sauvegarde de toutes les bases du poste (copies chiffrées comme les
/// originaux). Réservée au superadmin, qui administre le poste sans lire les
/// données.
#[tauri::command]
fn sauvegarder_bases(app: AppHandle, auth: State<'_, AuthState>, journal: State<'_, JournalState>) -> Result<String, String> {
    let acteur = auth.exiger_superadmin()?;
    let repertoire = app.path().app_data_dir().map_err(|e| format!("Répertoire de données indisponible : {e}"))?;
    let dossier = base::sauvegarder_tout(&repertoire)?;
    journal.tracer(&acteur, "sauvegarde_bases", "postes", &dossier.display().to_string())?;
    Ok(dossier.display().to_string())
}

/// Renouvellement de la clé de chiffrement des bases, effectué au prochain
/// démarrage du poste. Réservé au superadmin.
#[tauri::command]
fn renouveler_cle_bases(app: AppHandle, auth: State<'_, AuthState>, journal: State<'_, JournalState>) -> Result<(), String> {
    let acteur = auth.exiger_superadmin()?;
    let repertoire = app.path().app_data_dir().map_err(|e| format!("Répertoire de données indisponible : {e}"))?;
    base::demander_rotation(&repertoire)?;
    journal.tracer(&acteur, "rotation_cle_bases_demandee", "poste", "appliquée au prochain démarrage")?;
    Ok(())
}

/// Renouvelle le jeton d'intégration du système d'information (par exemple
/// après un changement de prestataire). Même règle que le jeton d'appairage.
#[tauri::command]
fn renouveler_jeton_integration(
    auth: State<'_, AuthState>,
    journal: State<'_, JournalState>,
    jeton: State<'_, api::ApiJetonState>,
) -> Result<String, String> {
    let acteur = auth.exiger_conformite()?;
    let chemin = jeton.renouveler_integration()?;
    journal.tracer(&acteur, "renouvellement_jeton_integration", "api", "")?;
    Ok(chemin.display().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|error| format!("Répertoire de données indisponible : {error}"))?;
            std::fs::create_dir_all(&app_data_dir)?;
            // Les données fictives ne sont plus amorcées dans les installations.
            let donnees_demo = false;
            // Clé des bases chiffrées (construction « chiffrement ») : lue
            // ou créée avant la première ouverture de base.
            base::preparer_cle(&app_data_dir)
                .map_err(|error| format!("Clé des bases indisponible : {error}"))?;
            // Bases d'un ancien mode démonstration : mises de côté.
            base::retirer_bases_demo(&app_data_dir);
            let auth_state = AuthState::open(&app_data_dir.join("vigie-coop-auth.sqlite"), donnees_demo)
                .map_err(|error| format!("Initialisation des comptes impossible : {error}"))?;
            app.manage(auth_state);
            // Copie locale de la base centrale : le poste continue sans réseau.
            let cache_central = cache_central::CacheCentral::open(&app_data_dir.join("vigie-coop-central-cache.sqlite"))
                .map_err(|error| format!("Copie locale de la base centrale impossible : {error}"))?;
            app.manage(cache_central);
            app.manage(Mutex::new(EtatHorsLigne::default()));
            central::definir_appareil(&app_data_dir);
            let config_centrale = ConfigCentrale::charger(&app_data_dir);
            if let Some(config) = &config_centrale {
                let _ = config;
                eprintln!("Connexion par la base centrale disponible");
            }
            app.manage(CentralState::new(config_centrale));

            let journal_state = JournalState::open(&app_data_dir.join("vigie-coop-journal.sqlite"))
                .map_err(|error| format!("Initialisation du journal d'audit impossible : {error}"))?;
            // Enregistrer l'état avant de démarrer les tâches de fond :
            // suivre_centrale peut lire le journal dès son premier tour.
            app.manage(journal_state);
            // Chaque acte d'une session centrale est recopié dans le journal
            // commun, dans l'ordre. Le serveur refuse un acte dont l'auteur
            // n'est pas le compte connecté.
            let (envoi, mut reception) = tokio::sync::mpsc::unbounded_channel::<journal::ActeATransmettre>();
            let poignee = app.handle().clone();
            app.state::<JournalState>().brancher_centrale(move |acte| {
                let central = poignee.state::<CentralState>();
                if central.session_ouverte() {
                    central.acte_en_attente();
                    if envoi.send(acte).is_err() {
                        central.acte_traite();
                    }
                }
            });
            let poignee = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                while let Some(acte) = reception.recv().await {
                    let central = poignee.state::<CentralState>();
                    if let Err(erreur) = central.transmettre_acte(&acte, None).await {
                        // Sans réseau, l'acte attend et repartira tout seul
                        // (suivre_centrale). Un refus du serveur, lui, ne
                        // changerait pas en réessayant.
                        if erreur == central::ERREUR_RESEAU {
                            let _ = poignee.state::<JournalState>().mettre_en_attente(&acte);
                        } else {
                            eprintln!("Acte « {} » gardé sur ce poste seulement : {erreur}", acte.action);
                        }
                    }
                    central.acte_traite();
                }
            });
            app.manage(SuiviCentrale::default());
            tauri::async_runtime::spawn(suivre_centrale(app.handle().clone()));
            // Dossier de dépôt du core banking : importé tout seul (depot.rs).
            let dossier_depot = depot::dossier(&app_data_dir);
            if let Err(erreur) = depot::preparer(&dossier_depot) {
                eprintln!("{erreur}");
            }
            eprintln!("Dossier de dépôt du core banking : {}", dossier_depot.display());
            app.manage(SuiviDepot { dossier: dossier_depot, derniers: Mutex::new(Vec::new()) });
            tauri::async_runtime::spawn(surveiller_depot(app.handle().clone()));

            let database_path = app_data_dir.join("vigie-coop-network.sqlite");
            let network_state = NetworkState::open(&database_path, donnees_demo)
                .map_err(|error| format!("Initialisation du réseau impossible : {error}"))?;
            // Comptes de la base centrale : dernière liste gardée sur le poste,
            // rafraîchie dès qu'un agent de conformité est connecté au réseau.
            if app.state::<CentralState>().disponible() {
                network_state.definir_comptes_centraux(comptes_centraux_du_poste(&app.state::<CacheCentral>()));
            }
            app.manage(network_state);

            let identity_database_path = app_data_dir.join("vigie-coop-identity.sqlite");
            let identity_state = Arc::new(IdentityState::open(&identity_database_path, donnees_demo).map_err(|error| {
                format!("Initialisation du module identité impossible : {error}")
            })?);
            app.manage(Arc::clone(&identity_state));

            let ppe_state = PpeState::open(&identity_database_path, donnees_demo)
                .map_err(|error| format!("Initialisation du module PPE impossible : {error}"))?;
            app.manage(ppe_state);

            let profilage_database_path = app_data_dir.join("vigie-coop-profilage.sqlite");
            let profilage_state = Arc::new(
                ProfilageState::open(&profilage_database_path, donnees_demo).map_err(|error| {
                    format!("Initialisation du module profilage impossible : {error}")
                })?,
            );
            app.manage(Arc::clone(&profilage_state));

            let regles_database_path = app_data_dir.join("vigie-coop-regles.sqlite");
            let regles_state = Arc::new(ReglesState::open(&regles_database_path).map_err(|error| {
                format!("Initialisation du module règles locales impossible : {error}")
            })?);
            app.manage(Arc::clone(&regles_state));

            // Serveur HTTP : donne au mobile de l'agent de conformité, où
            // qu'il se trouve du moment qu'il peut joindre ce poste (Wi-Fi
            // de l'agence, ou exposition Internet mise en place par
            // l'institution, voir api.rs), un accès en lecture aux
            // correspondances de sanctions, sans dupliquer la logique
            // métier. Un échec au démarrage ne doit jamais empêcher
            // l'application desktop de fonctionner.
            let suivi_onu = Arc::new(std::sync::Mutex::new(String::from("Vérification en cours…")));
            app.manage(SuiviOnu(suivi_onu.clone()));
            let identites_onu = identity_state.clone();
            // Toutes les listes de sanctions téléchargeables (ONU, OFAC, UE,
            // Royaume-Uni) : chaque matin à partir de 7 h, ou dès que le poste
            // retrouve Internet s'il était hors ligne à cette heure-là.
            tauri::async_runtime::spawn(async move {
                let mut prochain_essai: std::collections::HashMap<&'static str, std::time::Instant> = Default::default();
                loop {
                    let mut lignes = Vec::new();
                    for source in listes_sanctions::SOURCES.iter() {
                        let due = identites_onu.dernier_telechargement(source.nom).ok().flatten()
                            .is_none_or(|le| le < derniere_echeance_7h());
                        let attendre = prochain_essai.get(source.nom).is_some_and(|t| std::time::Instant::now() < *t);
                        if due && !attendre {
                            match actualiser_liste(identites_onu.clone(), source).await {
                                Ok(version) => { prochain_essai.remove(source.nom); lignes.push(format!("{} : {version}", source.nom)); }
                                Err(e) => {
                                    prochain_essai.insert(source.nom, std::time::Instant::now() + std::time::Duration::from_secs(900));
                                    lignes.push(format!("{} : {e}. Version précédente conservée.", source.nom));
                                }
                            }
                        }
                    }
                    if !lignes.is_empty() {
                        if let Ok(mut etat) = suivi_onu.lock() {
                            *etat = format!("{} UTC · {}", chrono::Utc::now().format("%Y-%m-%d %H:%M"), lignes.join(" · "));
                        }
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(300)).await;
                }
            });
            let api_identity = Arc::clone(&identity_state);
            let api_profilage = Arc::clone(&profilage_state);
            let api_regles = Arc::clone(&regles_state);
            // Jeton d'appairage lu (ou créé) ici, avant le serveur : la
            // commande `renouveler_jeton_api` et le serveur partagent le même
            // état, d'où une rotation sans redémarrage.
            let api_jeton = api::ApiJetonState::open(&app_data_dir)
                .map_err(|error| format!("Initialisation du jeton d'appairage impossible : {error}"))?;
            app.manage(api_jeton.clone());
            let api_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) =
                    api::demarrer(Some(api_app), api_identity, api_profilage, api_regles, api_jeton).await
                {
                    eprintln!("API réseau locale indisponible : {error}");
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            se_connecter,
            se_deconnecter,
            session_courante,
            verrouiller_session,
            deverrouiller_session,
            comptes_existent,
            etat_hors_ligne,
            etat_api,
            etat_depot,
            sauvegarder_bases,
            renouveler_cle_bases,
            renouveler_jeton_integration,
            creer_premier_compte,
            connexion_centrale_disponible,
            se_connecter_central,
            valider_code_central,
            central_administrer,
            etat_centrale,
            central_verifier_session,
            exporter_rapport_activite,
            abandonner_connexion_centrale,
            central_lire,
            central_appeler,
            central_journal,
            central_confirmer_identite,
            central_synchroniser,
            central_reseau,
            accuser_lecture_alerte,
            lister_journal,
            verifier_journal,
            renouveler_jeton_api,
            get_network,
            list_network_parties,
            refresh_network_projection,
            analyser_fichier_import,
            apercu_fichier_import,
            import_core_banking_file,
            export_alert_report_pdf,
            export_fiche_analyse_pdf,
            export_declaration_soupcon_pdf,
            detect_sanctions_matches,
            list_sanctions_matches,
            cribler_identite,
            rechercher_identite_doublons,
            get_watchlist_health,
            importer_liste_onu,
            decide_sanctions_match,
            detect_identity_reconciliations,
            list_identity_reconciliations,
            decide_identity_reconciliation,
            list_signaux_module_aval,
            detect_ppe_statuts,
            list_ppe_statuts,
            approuver_ppe_statut,
            rejeter_ppe_statut,
            detect_profils,
            list_profil_categories,
            list_profil_clients,
            list_profil_alertes,
            get_profil_detail,
            consolider_identites,
            list_groupes_identite,
            proposer_reevaluations,
            list_profil_reevaluations,
            decider_reevaluation,
            list_catalogue_regles,
            list_catalogue_scenarios,
            get_catalogue_synthese,
            creer_regle_locale,
            modifier_regle_locale,
            changer_statut_regle_locale,
            list_regles_locales,
            historique_regle_locale,
            evaluer_regles_locales,
            list_regles_locales_alertes,
            performance_moteur,
            exporter_mesure,
            annuler_fusion,
            etat_poste,
            central_changer_mot_de_passe,
            creer_agent_local,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[tauri::command]
async fn performance_moteur(auth: State<'_, AuthState>) -> Result<Vec<synchro_centrale::Observation>, String> {
    auth.exiger_conformite()?;
    tauri::async_runtime::spawn_blocking(synchro_centrale::evaluer).await.map_err(|e| e.to_string())?
}

#[tauri::command(async)]
fn exporter_mesure(app: AppHandle, auth: State<'_, AuthState>, journal: State<'_, JournalState>,
    lignes: Vec<Vec<String>>) -> Result<String,String> {
    let agent = auth.exiger_conformite()?;
    if lignes.len() > 1000 || lignes.iter().any(|l| l.len() > 8 || l.iter().any(|s|
        s.len() > 250 || s.trim_start().starts_with(['=', '+', '-', '@']) || s.chars().any(char::is_control))) {
        return Err("Tableau de mesure invalide".into());
    }
    let mut csv = csv::WriterBuilder::new().delimiter(b';').flexible(true).from_writer(vec![0xef,0xbb,0xbf]);
    for ligne in lignes {
        csv.write_record(ligne).map_err(|e| e.to_string())?;
    }
    let dossier = reports::reports_directory(&app)?;
    std::fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let nom = format!("performance-{}.csv", chrono::Utc::now().format("%Y%m%d-%H%M%S-%f"));
    let chemin = dossier.join(&nom);
    std::fs::write(&chemin,csv.into_inner().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    journal.tracer(&agent,"export_mesure",&nom,"Performance sur données fictives")?;
    Ok(chemin.display().to_string())
}

struct SuiviOnu(Arc<std::sync::Mutex<String>>);

/// Dernier passage de 7 h (heure du poste), en UTC, au format de
/// `watchlist_sources.telecharge_le`.
fn derniere_echeance_7h() -> String {
    use chrono::{Local, TimeZone};
    let maintenant = Local::now();
    let mut jour = maintenant.date_naive();
    if maintenant.time() < chrono::NaiveTime::from_hms_opt(7, 0, 0).unwrap() {
        jour = jour.pred_opt().unwrap_or(jour);
    }
    let echeance = Local.from_local_datetime(&jour.and_hms_opt(7, 0, 0).unwrap()).earliest()
        .map(|d| d.with_timezone(&chrono::Utc)).unwrap_or_else(chrono::Utc::now);
    echeance.format("%Y-%m-%d %H:%M:%S").to_string()
}

async fn actualiser_liste(identites: Arc<IdentityState>, source: &'static listes_sanctions::SourceListe) -> Result<String,String> {
    let client = reqwest::Client::builder().https_only(true).timeout(std::time::Duration::from_secs(600))
        .user_agent("VIGIE-Coop").build().map_err(|e| e.to_string())?;
    let mut fichiers = Vec::new();
    for url in source.urls {
        let mut reponse = client.get(*url).send().await
            .and_then(|r| r.error_for_status()).map_err(|_| "Source injoignable")?;
        let mut octets = Vec::new();
        while let Some(morceau) = reponse.chunk().await.map_err(|_| "Téléchargement interrompu")? {
            if octets.len()+morceau.len() > 160*1024*1024 { return Err("Fichier trop volumineux".into()); }
            octets.extend_from_slice(&morceau);
        }
        fichiers.push(octets);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let liste = listes_sanctions::analyser(source.format, &fichiers)?;
        if source.format == listes_sanctions::Format::Onu {
            let date = chrono::NaiveDate::parse_from_str(liste.version.trim_start_matches("ONU-"), "%Y-%m-%d")
                .map_err(|_| "Date ONU invalide")?;
            if date > chrono::Utc::now().date_naive() { return Err("Liste ONU invalide".to_string()); }
        }
        identites.charger_liste_recente(source, &liste)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn etat_poste(auth: State<'_, AuthState>, profilage: State<'_, Arc<ProfilageState>>, suivi: State<'_, SuiviOnu>) -> Result<serde_json::Value,String> {
    auth.exiger_connecte()?;
    let onu = suivi.inner().0.lock().map_err(|_| "État ONU indisponible")?.clone();
    Ok(serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"base":profilage.version_base()?,
        "sqlite":rusqlite::version(),"api":api::EN_ECOUTE.load(std::sync::atomic::Ordering::Relaxed),
        "reseau":api::exposition_reseau_demandee(std::env::var(api::VARIABLE_API_RESEAU).ok().as_deref()),
        "port":api::PORT,"onu":onu,"url":watchlist_onu::URL_SOURCE_ONU}))
}

#[tauri::command]
fn annuler_fusion(auth: State<'_, AuthState>, journal: State<'_, JournalState>, state: State<'_, Arc<IdentityState>>,
    profilage: State<'_, Arc<ProfilageState>>, id: String, motif: String) -> Result<(),String> {
    let acteur = auth.exiger_conformite()?;
    let motif = motif.trim();
    if motif.is_empty() { return Err("Indiquez le motif de l’annulation.".into()); }
    let objet = format!("rapprochement:{id}");
    journal.tracer(&acteur,"demande_annulation_fusion",&objet,motif)?;
    state.annuler_fusion(&id,&acteur.nom,motif)?;
    journal.tracer(&acteur,"annulation_fusion",&objet,motif)?;
    let groupes = state.groupes_identite()?.into_iter().map(|g| (g.id,g.cles_pont)).collect::<Vec<_>>();
    profilage.appliquer_groupes(&groupes).map_err(|e| format!("Lien retiré. Relancez la consolidation des profils : {e}"))?;
    Ok(())
}
