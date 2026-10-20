mod api;
mod assistant;
mod catalogue;
mod declaration_soupcon;
mod demo_mode;
mod fiche_analyse;
mod identity;
mod network;
mod ppe;
mod profilage;
mod regles;
mod reports;
mod schema_version;
mod watchlist_onu;

use assistant::{
    AiHealth, AssistantActor, AssistantConfig, AssistantReply, AssistantState, CaseScope,
    ConversationStarted,
};
use catalogue::{RegleCatalogue, ScenarioCatalogue, SyntheseCatalogue};
use declaration_soupcon::{
    DeclarationSoupconExport, DeclarationSoupconInput, ReportActor as DeclarationSoupconActor,
};
use fiche_analyse::{
    FicheAnalyseExport, FicheAnalyseInput, ReportActor as FicheAnalyseActor,
};
use identity::{
    GroupeIdentite, IdentiteSaisie, IdentityState, ReconciliationView, SanctionsMatchView,
    SignalModuleAval, WatchlistHealthView,
};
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
    state: State<'_, NetworkState>,
    party_id: String,
    max_depth: Option<u8>,
) -> Result<NetworkGraph, String> {
    state.graph(&party_id, max_depth.unwrap_or(2))
}

#[tauri::command]
fn list_network_parties(
    state: State<'_, NetworkState>,
) -> Result<Vec<NetworkPartySummary>, String> {
    state.parties()
}

#[tauri::command]
fn refresh_network_projection(state: State<'_, NetworkState>) -> Result<usize, String> {
    state.refresh()
}

#[tauri::command(rename_all = "camelCase")]
fn import_core_banking_file(
    state: State<'_, NetworkState>,
    actor: CoreImportActor,
    kind: CoreImportKind,
    file_name: String,
    bytes: Vec<u8>,
) -> Result<CoreImportResult, String> {
    state.import_core_file(&actor, kind, &file_name, &bytes)
}

#[tauri::command(rename_all = "camelCase")]
fn export_alert_report_pdf(
    app: AppHandle,
    actor: ReportActor,
    report: AlertReportInput,
) -> Result<AlertReportExport, String> {
    reports::export_alert_report_pdf(&app, &actor, &report)
}

#[tauri::command(rename_all = "camelCase")]
fn export_fiche_analyse_pdf(
    app: AppHandle,
    actor: FicheAnalyseActor,
    fiche: FicheAnalyseInput,
) -> Result<FicheAnalyseExport, String> {
    fiche_analyse::export_fiche_analyse_pdf(&app, &actor, &fiche)
}

#[tauri::command(rename_all = "camelCase")]
fn export_declaration_soupcon_pdf(
    app: AppHandle,
    actor: DeclarationSoupconActor,
    declaration: DeclarationSoupconInput,
) -> Result<DeclarationSoupconExport, String> {
    declaration_soupcon::export_declaration_soupcon_pdf(&app, &actor, &declaration)
}

#[tauri::command]
fn detect_sanctions_matches(state: State<'_, Arc<IdentityState>>) -> Result<usize, String> {
    state.detect_sanctions_matches()
}

#[tauri::command(rename_all = "camelCase")]
fn list_sanctions_matches(
    state: State<'_, Arc<IdentityState>>,
    coopec_id: Option<String>,
) -> Result<Vec<SanctionsMatchView>, String> {
    state.list_sanctions_matches(coopec_id.as_deref())
}

#[tauri::command(rename_all = "camelCase")]
fn cribler_identite(
    state: State<'_, Arc<IdentityState>>,
    saisie: IdentiteSaisie,
) -> Result<Vec<SanctionsMatchView>, String> {
    state.cribler_identite(&saisie)
}

#[tauri::command(rename_all = "camelCase")]
fn rechercher_identite_doublons(
    state: State<'_, Arc<IdentityState>>,
    saisie: IdentiteSaisie,
) -> Result<Vec<ReconciliationView>, String> {
    state.rechercher_identite_doublons(&saisie)
}

#[tauri::command(rename_all = "camelCase")]
fn decide_sanctions_match(
    identity: State<'_, Arc<IdentityState>>,
    ppe: State<'_, PpeState>,
    id: String,
    decision: String,
    decide_par: String,
    decision_motif: String,
) -> Result<(), String> {
    let context = identity.sanctions_decision_context(&id)?;
    identity.decide_sanctions_match(&id, &decision, &decide_par, &decision_motif)?;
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
#[tauri::command(rename_all = "camelCase")]
fn importer_liste_onu(
    state: State<'_, Arc<IdentityState>>,
    actor: ReportActor,
    xml: String,
) -> Result<ResultatImportOnu, String> {
    if actor.role != "conformite" {
        return Err("Import réservé aux agents de conformité".to_string());
    }
    state.importer_liste_onu(&xml)
}

#[tauri::command]
fn get_watchlist_health(
    state: State<'_, Arc<IdentityState>>,
) -> Result<Vec<WatchlistHealthView>, String> {
    state.watchlist_health()
}

#[tauri::command]
fn detect_identity_reconciliations(state: State<'_, Arc<IdentityState>>) -> Result<usize, String> {
    state.detect_identity_reconciliations()
}

#[tauri::command(rename_all = "camelCase")]
fn list_identity_reconciliations(
    state: State<'_, Arc<IdentityState>>,
    coopec_id: Option<String>,
) -> Result<Vec<ReconciliationView>, String> {
    state.list_identity_reconciliations(coopec_id.as_deref())
}

#[tauri::command(rename_all = "camelCase")]
fn decide_identity_reconciliation(
    state: State<'_, Arc<IdentityState>>,
    profilage: State<'_, Arc<ProfilageState>>,
    id: String,
    decision: String,
    decide_par: String,
) -> Result<(), String> {
    state.decide_identity_reconciliation(&id, &decision, &decide_par)?;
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
    identity: State<'_, Arc<IdentityState>>,
    ppe: State<'_, PpeState>,
) -> Result<Vec<SignalModuleAval>, String> {
    let mut signaux = identity.signaux_module_aval()?;
    signaux.extend(ppe.signaux_module_aval()?);
    Ok(signaux)
}

#[tauri::command]
fn detect_ppe_statuts(state: State<'_, PpeState>) -> Result<usize, String> {
    state.detect()
}

#[tauri::command(rename_all = "camelCase")]
fn list_ppe_statuts(
    state: State<'_, PpeState>,
    coopec_id: Option<String>,
) -> Result<Vec<PpeStatutView>, String> {
    state.list(coopec_id.as_deref())
}

#[tauri::command(rename_all = "camelCase")]
fn approuver_ppe_statut(
    state: State<'_, PpeState>,
    id: String,
    valide_par: String,
    origine_patrimoine: String,
    origine_fonds: String,
) -> Result<(), String> {
    state.approuver(&id, &valide_par, &origine_patrimoine, &origine_fonds)
}

#[tauri::command(rename_all = "camelCase")]
fn rejeter_ppe_statut(
    state: State<'_, PpeState>,
    id: String,
    valide_par: String,
    motif: String,
) -> Result<(), String> {
    state.rejeter(&id, &valide_par, &motif)
}

#[tauri::command]
fn detect_profils(state: State<'_, Arc<ProfilageState>>) -> Result<usize, String> {
    state.detecter_tout()
}

#[tauri::command]
fn list_profil_categories(state: State<'_, Arc<ProfilageState>>) -> Result<Vec<CategorieView>, String> {
    state.categories()
}

#[tauri::command]
fn list_profil_clients(state: State<'_, Arc<ProfilageState>>) -> Result<Vec<ProfilClientView>, String> {
    state.clients()
}

#[tauri::command]
fn list_profil_alertes(state: State<'_, Arc<ProfilageState>>) -> Result<Vec<AlerteProfilView>, String> {
    state.alertes()
}

#[tauri::command(rename_all = "camelCase")]
fn get_profil_detail(
    state: State<'_, Arc<ProfilageState>>,
    client_id: String,
) -> Result<ProfilDetail, String> {
    state.detail(&client_id)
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
    identity: State<'_, Arc<IdentityState>>,
    profilage: State<'_, Arc<ProfilageState>>,
) -> Result<usize, String> {
    let groupes: Vec<(String, Vec<String>)> = identity
        .groupes_identite()?
        .into_iter()
        .map(|groupe| (groupe.id, groupe.cles_pont))
        .collect();
    profilage.appliquer_groupes(&groupes)
}

#[tauri::command]
fn list_groupes_identite(state: State<'_, Arc<IdentityState>>) -> Result<Vec<GroupeIdentite>, String> {
    state.groupes_identite()
}

#[tauri::command]
fn proposer_reevaluations(state: State<'_, Arc<ProfilageState>>) -> Result<usize, String> {
    state.proposer_reevaluations()
}

#[tauri::command]
fn list_profil_reevaluations(state: State<'_, Arc<ProfilageState>>) -> Result<Vec<ReevaluationView>, String> {
    state.reevaluations()
}

#[tauri::command(rename_all = "camelCase")]
fn decider_reevaluation(
    state: State<'_, Arc<ProfilageState>>,
    id: String,
    decision: String,
    valide_par: String,
) -> Result<(), String> {
    state.decider_reevaluation(&id, &decision, &valide_par)
}

/// Catalogue des règles de détection : ce que le moteur sait détecter, avec
/// pour chaque règle son statut réel et la nature de son fondement
/// (obligation légale citée, ou simple indicateur de risque).
#[tauri::command]
fn list_catalogue_regles() -> Vec<RegleCatalogue> {
    catalogue::REGLES.to_vec()
}

#[tauri::command]
fn list_catalogue_scenarios() -> Vec<ScenarioCatalogue> {
    catalogue::SCENARIOS.to_vec()
}

#[tauri::command]
fn get_catalogue_synthese() -> SyntheseCatalogue {
    catalogue::synthese()
}

#[tauri::command(rename_all = "camelCase")]
fn creer_regle_locale(
    state: State<'_, Arc<ReglesState>>,
    entree: RegleLocaleInput,
    acteur: String,
) -> Result<RegleLocaleView, String> {
    state.creer(entree, &acteur)
}

#[tauri::command(rename_all = "camelCase")]
fn modifier_regle_locale(
    state: State<'_, Arc<ReglesState>>,
    id: String,
    entree: RegleLocaleInput,
    acteur: String,
) -> Result<RegleLocaleView, String> {
    state.modifier(&id, entree, &acteur)
}

#[tauri::command(rename_all = "camelCase")]
fn changer_statut_regle_locale(
    state: State<'_, Arc<ReglesState>>,
    id: String,
    statut: String,
    acteur: String,
) -> Result<(), String> {
    state.changer_statut(&id, &statut, &acteur)
}

#[tauri::command]
fn list_regles_locales(state: State<'_, Arc<ReglesState>>) -> Result<Vec<RegleLocaleView>, String> {
    state.lister()
}

#[tauri::command(rename_all = "camelCase")]
fn historique_regle_locale(
    state: State<'_, Arc<ReglesState>>,
    regle_id: String,
) -> Result<Vec<HistoriqueRegleView>, String> {
    state.historique(&regle_id)
}

/// Récupère les transactions du module de profilage et les évalue contre
/// les règles locales actives. Les deux modules restent indépendants :
/// c'est cette commande, pas l'un ou l'autre module, qui les relie.
#[tauri::command]
fn evaluer_regles_locales(
    profilage: State<'_, Arc<ProfilageState>>,
    regles: State<'_, Arc<ReglesState>>,
) -> Result<usize, String> {
    let transactions = profilage.toutes_transactions()?;
    regles.evaluer(&transactions)
}

#[tauri::command]
fn list_regles_locales_alertes(state: State<'_, Arc<ReglesState>>) -> Result<Vec<AlerteRegleView>, String> {
    state.alertes()
}

#[tauri::command]
async fn ai_health(state: State<'_, AssistantState>) -> Result<AiHealth, String> {
    Ok(state.health().await)
}

/// Précharge le modèle en tâche de fond dès l'ouverture de l'écran assistant,
/// avant que l'agent ait fini de lire le contexte et de formuler sa question.
/// Toujours `Ok` : un échec de préchargement n'est pas une erreur pour
/// l'agent, seule une conversation réelle en produit une.
#[tauri::command]
async fn warm_up_ai(state: State<'_, AssistantState>) -> Result<(), String> {
    state.warm_up().await;
    Ok(())
}

#[tauri::command]
fn get_ai_config(state: State<'_, AssistantState>) -> Result<AssistantConfig, String> {
    state.config()
}

#[tauri::command(rename_all = "camelCase")]
fn update_ai_config(
    state: State<'_, AssistantState>,
    actor: AssistantActor,
    config: AssistantConfig,
) -> Result<AssistantConfig, String> {
    if actor.role != "conformite" {
        return Err("Configuration réservée aux agents de conformité".to_string());
    }
    state.update_config(config)
}

#[tauri::command(rename_all = "camelCase")]
fn start_ai_conversation(
    state: State<'_, AssistantState>,
    actor: AssistantActor,
    scope: CaseScope,
) -> Result<ConversationStarted, String> {
    state.start_conversation(&actor, scope)
}

#[tauri::command(rename_all = "camelCase")]
async fn send_ai_message(
    assistant: State<'_, AssistantState>,
    network: State<'_, NetworkState>,
    actor: AssistantActor,
    conversation_id: String,
    message: String,
) -> Result<AssistantReply, String> {
    assistant
        .send_message(&network, &actor, &conversation_id, &message)
        .await
}

#[tauri::command(rename_all = "camelCase")]
fn clear_ai_conversation(
    state: State<'_, AssistantState>,
    actor: AssistantActor,
    conversation_id: String,
) -> Result<(), String> {
    state.clear_conversation(&actor, &conversation_id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|error| format!("Répertoire de données indisponible : {error}"))?;
            std::fs::create_dir_all(&app_data_dir)?;
            // Lue une seule fois : VIGIE_DONNEES_DEMO=0 démarre une
            // installation de production sans aucune donnée fictive (README §16).
            let donnees_demo = demo_mode::donnees_demo_actives();
            if !donnees_demo {
                eprintln!("Données de démonstration désactivées (VIGIE_DONNEES_DEMO)");
            }
            let database_path = app_data_dir.join("vigie-coop-network.sqlite");
            let network_state = NetworkState::open(&database_path, donnees_demo)
                .map_err(|error| format!("Initialisation du réseau impossible : {error}"))?;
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
            let api_identity = Arc::clone(&identity_state);
            let api_profilage = Arc::clone(&profilage_state);
            let api_regles = Arc::clone(&regles_state);
            let api_repertoire_donnees = app_data_dir.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) =
                    api::demarrer(api_identity, api_profilage, api_regles, api_repertoire_donnees).await
                {
                    eprintln!("API réseau locale indisponible : {error}");
                }
            });

            let assistant_config_path = app_data_dir.join("assistant.yaml");
            match AssistantState::open(assistant_config_path) {
                Ok(assistant_state) => {
                    app.manage(assistant_state);
                }
                Err(error) => {
                    eprintln!("Assistant local désactivé : {error}");
                    let fallback_path = app_data_dir.join("assistant-fallback.yaml");
                    app.manage(AssistantState::disabled(fallback_path));
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_network,
            list_network_parties,
            refresh_network_projection,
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
            ai_health,
            warm_up_ai,
            get_ai_config,
            update_ai_config,
            start_ai_conversation,
            send_ai_message,
            clear_ai_conversation
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
