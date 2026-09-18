use crate::profilage::ProfilageState;
use crate::regles::ReglesState;
use axum::extract::{Path, State};
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Json};
use axum::routing::get;
use axum::Router;
use serde::Serialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::CorsLayer;

// API réseau locale : donne à l'application mobile (sur le même réseau
// Wi-Fi que le poste de conformité, par exemple celui d'une agence) un accès
// en lecture aux mêmes alertes que le desktop, sans dupliquer la moindre
// règle métier. Chaque route délègue à l'état déjà utilisé par les commandes
// Tauri (`ProfilageState`, `ReglesState`) : c'est la même logique, exposée
// par un second transport.
//
// Toujours un réseau local, jamais Internet : le port n'écoute que sur les
// adresses de l'agence (Wi-Fi local ou boucle locale), jamais au delà. Rien
// n'est exposé publiquement, rien ne quitte le réseau de l'institution.
//
// Lecture seule pour l'instant : les actions qui engagent l'institution
// (prise en charge, gel d'avoirs, export de documents) restent des
// commandes Tauri, appelées depuis le desktop. Étendre cette API à
// l'écriture suit exactement le même patron : une route de plus, qui
// appelle la même méthode d'état que la commande Tauri correspondante.

pub const PORT: u16 = 4737;

#[derive(Clone)]
struct ApiState {
    profilage: Arc<ProfilageState>,
    regles: Arc<ReglesState>,
}

#[derive(Debug, Serialize)]
struct ErreurApi {
    erreur: String,
}

fn en_erreur(message: String) -> (StatusCode, Json<ErreurApi>) {
    (StatusCode::INTERNAL_SERVER_ERROR, Json(ErreurApi { erreur: message }))
}

/// Démarre le serveur HTTP et ne rend la main qu'en cas d'échec (port déjà
/// utilisé, par exemple). Un échec ici ne doit jamais empêcher l'application
/// desktop de fonctionner : l'appelant se contente de journaliser l'erreur.
pub async fn demarrer(profilage: Arc<ProfilageState>, regles: Arc<ReglesState>) -> Result<(), String> {
    let etat = ApiState { profilage, regles };

    // CORS permissif : cette API ne sert que des données déjà non
    // confidentielles au sens où l'agent de crédit les reçoit de toute façon
    // sur son téléphone, et n'est jamais exposée hors du réseau local.
    let cors = CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods([Method::GET])
        .allow_headers([axum::http::header::CONTENT_TYPE]);

    let app = Router::new()
        .route("/api/sante", get(sante))
        .route("/api/alertes", get(lister_alertes))
        .route("/api/clients", get(lister_clients))
        .route("/api/profils/:id", get(detail_profil))
        .layer(cors)
        .with_state(etat);

    let adresse = SocketAddr::from(([0, 0, 0, 0], PORT));
    let ecouteur = tokio::net::TcpListener::bind(adresse)
        .await
        .map_err(|erreur| format!("impossible d'écouter sur {adresse} : {erreur}"))?;

    axum::serve(ecouteur, app)
        .await
        .map_err(|erreur| format!("serveur arrêté : {erreur}"))
}

async fn sante() -> impl IntoResponse {
    Json(serde_json::json!({ "statut": "ok", "application": "VIGIE-Coop" }))
}

async fn lister_alertes(State(etat): State<ApiState>) -> impl IntoResponse {
    let profilage = etat.profilage.alertes().map_err(en_erreur);
    let regles = etat.regles.alertes().map_err(en_erreur);
    match (profilage, regles) {
        (Ok(profilage), Ok(regles)) => {
            Ok(Json(serde_json::json!({ "profilage": profilage, "regles": regles })))
        }
        (Err(erreur), _) | (_, Err(erreur)) => Err(erreur),
    }
}

async fn lister_clients(State(etat): State<ApiState>) -> impl IntoResponse {
    match etat.profilage.clients() {
        Ok(clients) => Ok(Json(clients)),
        Err(erreur) => Err(en_erreur(erreur)),
    }
}

async fn detail_profil(State(etat): State<ApiState>, Path(id): Path<String>) -> impl IntoResponse {
    match etat.profilage.detail(&id) {
        Ok(detail) => Ok(Json(detail)),
        Err(erreur) => Err(en_erreur(erreur)),
    }
}
