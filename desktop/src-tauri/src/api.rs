use crate::identity::IdentityState;
use crate::profilage::ProfilageState;
use crate::regles::ReglesState;
use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::get;
use axum::Router;
use serde::Serialize;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::CorsLayer;

// API réseau : donne à l'application mobile de l'agent de conformité, où
// qu'il se trouve du moment que les deux appareils ont accès l'un à
// l'autre, un accès en lecture aux correspondances de sanctions détectées
// sur le poste. Chaque route délègue à l'état déjà utilisé par les
// commandes Tauri (`IdentityState`, `ProfilageState`, `ReglesState`) : c'est
// la même logique, exposée par un second transport.
//
// Volontairement limitée aux SANCTIONS, jamais au profilage ni aux règles
// locales : c'est la seule catégorie d'alerte dont le délai de traitement
// (gel « sans délai ») justifie de suivre l'agent hors de l'agence. Élargir
// à d'autres modules est possible (même patron qu'une route existante),
// mais chaque élargissement fait sortir davantage d'informations de
// conformité de l'agence : à décider au cas par cas, pas par défaut.
//
// Portée réseau : ce module écoute sur toutes les interfaces de la machine
// (voir `demarrer`), donc joignable depuis le Wi-Fi de l'agence sans rien
// de plus. Le rendre joignable depuis l'extérieur de l'agence (« de
// n'importe où ») est une décision d'infrastructure, pas de code : il faut
// exposer ce port à Internet par un moyen choisi et sécurisé par
// l'institution (tunnel chiffré, VPN vers le poste, ou redirection de port
// avec un reverse proxy TLS devant) ; ce fichier ne fait aucune hypothèse
// sur ce choix, il se contente de répondre à qui le joint avec le bon
// jeton. Voir le README, §3 et §13, pour ce que cela implique en pratique.
//
// Jeton d'appairage obligatoire : sans lui, quiconque atteint ce port,
// sur le Wi-Fi de l'agence ou via l'exposition Internet choisie par
// l'institution, pourrait lire des correspondances de sanctions, ce que la
// loi interdit de révéler à qui que ce soit d'autre que l'agent habilité.
// Un jeton aléatoire est généré au premier démarrage et conservé dans
// `<répertoire de données>/api-token.txt` : à lire une fois sur le poste, à
// saisir une fois sur le mobile.
//
// Lecture seule : les décisions sur une correspondance de sanction restent
// des commandes Tauri, prises depuis le desktop.

pub const PORT: u16 = 4737;
const NOM_FICHIER_JETON: &str = "api-token.txt";
const EN_TETE_JETON: &str = "x-vigie-token";

#[derive(Clone)]
struct ApiState {
    identity: Arc<IdentityState>,
    #[allow(dead_code)] // réservé aux futures routes de profilage/règles, voir le commentaire de module
    profilage: Arc<ProfilageState>,
    #[allow(dead_code)]
    regles: Arc<ReglesState>,
    jeton: Arc<str>,
}

/// Lit le jeton d'appairage sur disque, ou en génère un nouveau (32
/// caractères hexadécimaux, tirés de `uuid` pour ne pas ajouter de
/// dépendance) au premier démarrage. Stable d'un lancement à l'autre : le
/// mobile n'a besoin de le saisir qu'une fois.
fn jeton_appairage(repertoire_donnees: &std::path::Path) -> Result<String, String> {
    let chemin: PathBuf = repertoire_donnees.join(NOM_FICHIER_JETON);
    if let Ok(existant) = std::fs::read_to_string(&chemin) {
        let existant = existant.trim().to_string();
        if !existant.is_empty() {
            return Ok(existant);
        }
    }
    let nouveau = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    std::fs::write(&chemin, &nouveau)
        .map_err(|erreur| format!("impossible d'écrire le jeton d'appairage : {erreur}"))?;
    Ok(nouveau)
}

async fn exiger_jeton(State(etat): State<ApiState>, request: Request, next: Next) -> Response {
    let fourni = request
        .headers()
        .get(EN_TETE_JETON)
        .and_then(|valeur| valeur.to_str().ok())
        .unwrap_or_default();
    if fourni == etat.jeton.as_ref() {
        next.run(request).await
    } else {
        (StatusCode::UNAUTHORIZED, Json(ErreurApi { erreur: "Jeton d'appairage manquant ou invalide.".to_string() }))
            .into_response()
    }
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
pub async fn demarrer(
    identity: Arc<IdentityState>,
    profilage: Arc<ProfilageState>,
    regles: Arc<ReglesState>,
    repertoire_donnees: PathBuf,
) -> Result<(), String> {
    let jeton = jeton_appairage(&repertoire_donnees)?;
    eprintln!(
        "API réseau : jeton d'appairage dans {}",
        repertoire_donnees.join(NOM_FICHIER_JETON).display()
    );
    let etat = ApiState { identity, profilage, regles, jeton: Arc::from(jeton.as_str()) };

    // CORS permissif : cette API ne sert que des données déjà protégées par
    // le jeton d'appairage.
    let cors = CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods([Method::GET])
        .allow_headers([axum::http::header::CONTENT_TYPE, EN_TETE_JETON.parse().unwrap()]);

    let routes_protegees = Router::new()
        .route("/api/sanctions", get(lister_sanctions))
        .route_layer(middleware::from_fn_with_state(etat.clone(), exiger_jeton));

    // /api/sante reste public : le mobile doit pouvoir vérifier que le poste
    // répond avant même de connaître le jeton (première prise de contact).
    let app = Router::new()
        .route("/api/sante", get(sante))
        .merge(routes_protegees)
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

/// Uniquement les correspondances de type 'sanction' encore en attente de
/// décision : une correspondance déjà tranchée par l'agent n'est plus une
/// alerte à traiter, et le PPE (art. 29, jamais bloquant, jamais « sans
/// délai ») reste hors de cette route par choix, voir le commentaire de
/// module.
async fn lister_sanctions(State(etat): State<ApiState>) -> impl IntoResponse {
    match etat.identity.list_sanctions_matches(None) {
        Ok(correspondances) => {
            let sanctions: Vec<_> = correspondances
                .into_iter()
                .filter(|c| c.type_liste == "sanction" && c.decision.is_none())
                .collect();
            Ok(Json(sanctions))
        }
        Err(erreur) => Err(en_erreur(erreur)),
    }
}
