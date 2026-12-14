use crate::identity::{IdentiteSaisie, IdentityState};
use crate::journal::JournalState;
use crate::profilage::{ClientImporte, ProfilageState, TransactionImportee};
use crate::regles::ReglesState;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path as CheminUrl, Query, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Json, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use tauri::{AppHandle, Manager};
use tower_http::cors::{AllowOrigin, CorsLayer};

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
// Portée réseau : par défaut, ce module n'écoute QUE sur la boucle locale
// (127.0.0.1) : rien ne sort du poste tant que l'institution ne l'a pas
// décidé. Pour le rendre joignable depuis le Wi-Fi de l'agence (cas du
// mobile), il faut démarrer le desktop avec `VIGIE_API_RESEAU=1` (ou
// `true`, `oui`) : l'API écoute alors sur toutes les interfaces (voir
// `adresse_ecoute`). Le rendre joignable depuis l'extérieur de l'agence (« de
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
// saisir une fois sur le mobile. Sous Unix, ce fichier est créé en mode 0600
// (lisible par le seul compte qui exécute VIGIE-Coop) ; sous Windows, il
// hérite des droits du répertoire de données de l'utilisateur
// (`%APPDATA%`), déjà privé à ce compte, et rien de plus n'est fait.
//
// Le jeton se renouvelle depuis le desktop (commande `renouveler_jeton_api`,
// réservée à la conformité) sans redémarrer le serveur : l'ancien jeton cesse
// immédiatement d'être accepté, le mobile doit saisir le nouveau. À faire
// après la perte d'un téléphone appairé ou le départ d'un agent.
//
// La comparaison du jeton se fait en temps constant (HMAC-SHA-256 vérifié par
// `ring`, voir `VerificateurJeton`) : le temps de réponse ne révèle pas
// combien de caractères du jeton proposé sont corrects.
//
// Lecture seule pour le téléphone : les décisions sur une correspondance de
// sanction restent des commandes Tauri, prises depuis le desktop.
//
// Version 1 (`/api/v1/...`, contrat dans docs/openapi.yaml, page Swagger sur
// `/api/docs`) :
//   - deux jetons, deux périmètres. Le jeton d'APPAIRAGE (téléphone de
//     l'agent de conformité) lit les sanctions, les alertes et le risque
//     d'un client. Le jeton d'INTÉGRATION (`api-integration-token.txt`,
//     système d'information de la Coopec) peut en plus filtrer une identité
//     et déposer des opérations. Chaque route vérifie le périmètre ;
//   - HTTPS dès que l'API est ouverte au réseau (`VIGIE_API_RESEAU=1`) :
//     certificat auto-signé créé au premier lancement, dont l'empreinte
//     SHA-256 s'affiche sur le poste pour être vérifiée à l'appairage. Sur la
//     boucle locale seule, HTTP suffit : rien ne quitte le poste ;
//   - réponses d'erreur uniformes `{ "erreur": { "code", "message" } }` ;
//   - pagination (`?page=1&taille=50`) des listes ;
//   - 300 requêtes par minute et par adresse au plus ;
//   - chaque appel qui lit ou écrit des données de conformité est inscrit
//     au journal d'audit, au nom du jeton utilisé.
// Les anciennes routes (`/api/sante`, `/api/sanctions`) restent servies à
// l'identique pour les téléphones déjà appairés.

pub static EN_ECOUTE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub const PORT: u16 = 4737;
const NOM_FICHIER_JETON: &str = "api-token.txt";
const EN_TETE_JETON: &str = "x-vigie-token";
/// Variable d'environnement qui autorise l'écoute sur le réseau local.
pub const VARIABLE_API_RESEAU: &str = "VIGIE_API_RESEAU";

const NOM_FICHIER_JETON_INTEGRATION: &str = "api-integration-token.txt";
const NOM_CERTIFICAT: &str = "api-certificat.pem";
const NOM_CLE_TLS: &str = "api-cle-tls.pem";
const REQUETES_PAR_MINUTE: u32 = 300;
const TAILLE_PAGE_DEFAUT: usize = 50;
const TAILLE_PAGE_MAX: usize = 500;
const OPERATIONS_MAX_PAR_LOT: usize = 5000;

#[derive(Clone)]
struct ApiState {
    identity: Arc<IdentityState>,
    profilage: Arc<ProfilageState>,
    regles: Arc<ReglesState>,
    jeton: Arc<RwLock<VerificateurJeton>>,
    integration: Arc<RwLock<VerificateurJeton>>,
    app: Option<AppHandle>,
    compteurs: Arc<Mutex<HashMap<IpAddr, (Instant, u32)>>>,
}

impl ApiState {
    /// Inscrit l'appel au journal d'audit. Un échec d'écriture n'empêche pas
    /// la réponse, mais il est signalé dans la console du poste.
    fn tracer(&self, portee: Portee, action: &str, objet: &str, details: &str) {
        let Some(app) = &self.app else { return };
        if let Some(journal) = app.try_state::<JournalState>() {
            if let Err(erreur) = journal.tracer_api(portee.code(), action, objet, details) {
                eprintln!("API : trace au journal impossible ({erreur})");
            }
        }
    }
}

/// Périmètre du jeton présenté.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Portee {
    /// Téléphone de l'agent de conformité : lecture seule.
    Appairage,
    /// Système d'information de la Coopec : lecture, filtrage et dépôt.
    Integration,
}

impl Portee {
    fn code(self) -> &'static str {
        match self {
            Portee::Appairage => "appairage",
            Portee::Integration => "integration",
        }
    }
}

/// Ce que le serveur garde du jeton pour le vérifier : une clé HMAC tirée au
/// hasard à chaque démarrage et l'empreinte HMAC du jeton attendu. Vérifier
/// un jeton proposé revient à recalculer son empreinte et à la comparer à
/// celle-ci avec `hmac::verify`, dont `ring` garantit l'exécution en temps
/// constant. Un simple `==` entre chaînes s'arrête au premier caractère
/// différent : mesuré sur beaucoup de requêtes, ce délai permettrait de
/// deviner le jeton caractère par caractère.
struct VerificateurJeton {
    cle: hmac::Key,
    empreinte: hmac::Tag,
}

impl VerificateurJeton {
    fn nouveau(jeton: &str) -> Result<Self, String> {
        let cle = hmac::Key::generate(hmac::HMAC_SHA256, &SystemRandom::new())
            .map_err(|_| "générateur aléatoire indisponible".to_string())?;
        let empreinte = hmac::sign(&cle, jeton.as_bytes());
        Ok(Self { cle, empreinte })
    }

    fn accepte(&self, fourni: &str) -> bool {
        hmac::verify(&self.cle, fourni.as_bytes(), self.empreinte.as_ref()).is_ok()
    }
}

/// État Tauri partagé entre le serveur HTTP et les commandes du poste :
/// remplacer un vérificateur ici suffit pour que le serveur déjà démarré
/// refuse l'ancien jeton dès la requête suivante. Un clone partage les mêmes
/// vérificateurs (même `Arc`).
#[derive(Clone)]
pub struct ApiJetonState {
    chemin: PathBuf,
    verificateur: Arc<RwLock<VerificateurJeton>>,
    chemin_integration: PathBuf,
    integration: Arc<RwLock<VerificateurJeton>>,
    /// Empreinte SHA-256 du certificat, connue une fois le serveur HTTPS
    /// démarré ; `None` en HTTP sur la boucle locale.
    empreinte_tls: Arc<RwLock<Option<String>>>,
}

/// Ce que l'écran du poste affiche de l'API (jamais la valeur des jetons).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatApi {
    pub port: u16,
    pub https: bool,
    pub empreinte_certificat: Option<String>,
    pub fichier_jeton_appairage: String,
    pub fichier_jeton_integration: String,
}

impl ApiJetonState {
    /// Lit (ou crée au premier démarrage) les jetons du répertoire de
    /// données.
    pub fn open(repertoire_donnees: &Path) -> Result<Self, String> {
        let chemin = repertoire_donnees.join(NOM_FICHIER_JETON);
        let jeton = jeton_appairage(&chemin)?;
        let chemin_integration = repertoire_donnees.join(NOM_FICHIER_JETON_INTEGRATION);
        let jeton_integration = jeton_appairage(&chemin_integration)?;
        Ok(Self {
            verificateur: Arc::new(RwLock::new(VerificateurJeton::nouveau(&jeton)?)),
            chemin,
            integration: Arc::new(RwLock::new(VerificateurJeton::nouveau(&jeton_integration)?)),
            chemin_integration,
            empreinte_tls: Arc::new(RwLock::new(None)),
        })
    }

    pub fn chemin(&self) -> &Path {
        &self.chemin
    }

    pub fn etat(&self) -> EtatApi {
        let empreinte = self.empreinte_tls.read().ok().and_then(|e| e.clone());
        EtatApi {
            port: PORT,
            https: empreinte.is_some(),
            empreinte_certificat: empreinte,
            fichier_jeton_appairage: self.chemin.display().to_string(),
            fichier_jeton_integration: self.chemin_integration.display().to_string(),
        }
    }

    /// Génère un nouveau jeton d'appairage, l'écrit à la place de l'ancien et
    /// le fait adopter par le serveur en cours d'exécution. Ne renvoie jamais
    /// la valeur : elle ne quitte le poste que par le fichier, lu par l'agent.
    pub fn renouveler(&self) -> Result<PathBuf, String> {
        Self::renouveler_fichier(&self.chemin, &self.verificateur)
    }

    /// Même chose pour le jeton d'intégration du système d'information.
    pub fn renouveler_integration(&self) -> Result<PathBuf, String> {
        Self::renouveler_fichier(&self.chemin_integration, &self.integration)
    }

    fn renouveler_fichier(chemin: &Path, verrou: &RwLock<VerificateurJeton>) -> Result<PathBuf, String> {
        let jeton = generer_jeton()?;
        let verificateur = VerificateurJeton::nouveau(&jeton)?;
        // Fichier d'abord : si l'écriture échoue, l'ancien jeton reste
        // valable partout plutôt que d'avoir un serveur qui attend un jeton
        // que personne ne peut lire.
        ecrire_jeton(chemin, &jeton)?;
        *verrou.write().map_err(|_| "état du jeton indisponible".to_string())? = verificateur;
        Ok(chemin.to_path_buf())
    }
}

/// Certificat auto-signé de l'API, créé au premier lancement et conservé :
/// son empreinte ne change pas d'un démarrage à l'autre, le téléphone n'a
/// donc à la vérifier qu'une fois. Renvoie (certificat PEM, clé PEM,
/// empreinte SHA-256 du certificat).
fn certificat_tls(repertoire: &Path) -> Result<(Vec<u8>, Vec<u8>, String), String> {
    let chemin_cert = repertoire.join(NOM_CERTIFICAT);
    let chemin_cle = repertoire.join(NOM_CLE_TLS);
    if !(chemin_cert.exists() && chemin_cle.exists()) {
        let noms = vec!["localhost".to_string(), "127.0.0.1".to_string(), "vigie-coop.local".to_string()];
        let certifie = rcgen::generate_simple_self_signed(noms)
            .map_err(|e| format!("certificat TLS impossible à créer : {e}"))?;
        std::fs::write(&chemin_cert, certifie.cert.pem()).map_err(|e| format!("certificat TLS : {e}"))?;
        ecrire_jeton(&chemin_cle, &certifie.key_pair.serialize_pem())?;
    }
    let cert = std::fs::read(&chemin_cert).map_err(|e| format!("certificat TLS illisible : {e}"))?;
    let cle = std::fs::read(&chemin_cle).map_err(|e| format!("clé TLS illisible : {e}"))?;
    let der = pem_vers_der(&cert).ok_or("certificat TLS illisible")?;
    let empreinte = ring::digest::digest(&ring::digest::SHA256, &der)
        .as_ref()
        .iter()
        .map(|o| format!("{o:02X}"))
        .collect::<Vec<_>>()
        .join(":");
    Ok((cert, cle, empreinte))
}

fn pem_vers_der(pem: &[u8]) -> Option<Vec<u8>> {
    use base64::Engine;
    let texte = std::str::from_utf8(pem).ok()?;
    let corps: String = texte.lines().filter(|l| !l.starts_with("-----")).collect();
    base64::engine::general_purpose::STANDARD.decode(corps.trim()).ok()
}

/// 32 octets tirés du générateur aléatoire du système, en hexadécimal
/// (64 caractères).
fn generer_jeton() -> Result<String, String> {
    let mut octets = [0u8; 32];
    SystemRandom::new()
        .fill(&mut octets)
        .map_err(|_| "générateur aléatoire indisponible".to_string())?;
    Ok(octets.iter().map(|octet| format!("{octet:02x}")).collect())
}

/// Écrit le jeton en remplaçant tout contenu précédent. Sous Unix, le
/// fichier est créé en mode 0600 et ses droits sont resserrés s'il existait
/// déjà avec des droits plus larges (fichier créé par une version
/// antérieure). Sous Windows, rien de particulier : le répertoire de
/// données (`%APPDATA%`) est déjà privé au compte de l'utilisateur.
fn ecrire_jeton(chemin: &Path, jeton: &str) -> Result<(), String> {
    use std::io::Write;
    let erreur_ecriture = |erreur: std::io::Error| format!("impossible d'écrire le jeton d'appairage : {erreur}");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut fichier = options.open(chemin).map_err(erreur_ecriture)?;
    restreindre_droits(chemin)?;
    fichier.write_all(jeton.as_bytes()).map_err(erreur_ecriture)?;
    fichier.sync_all().map_err(erreur_ecriture)
}

#[cfg(unix)]
fn restreindre_droits(chemin: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(chemin, std::fs::Permissions::from_mode(0o600))
        .map_err(|erreur| format!("impossible de restreindre les droits du jeton d'appairage : {erreur}"))
}

#[cfg(not(unix))]
fn restreindre_droits(_chemin: &Path) -> Result<(), String> {
    Ok(())
}

/// Lit le jeton d'appairage sur disque, ou en génère un nouveau au premier
/// démarrage. Stable d'un lancement à l'autre : le mobile n'a besoin de le
/// saisir qu'une fois (jusqu'au prochain renouvellement).
fn jeton_appairage(chemin: &Path) -> Result<String, String> {
    if let Ok(existant) = std::fs::read_to_string(chemin) {
        let existant = existant.trim().to_string();
        if !existant.is_empty() {
            restreindre_droits(chemin)?;
            return Ok(existant);
        }
    }
    let nouveau = generer_jeton()?;
    ecrire_jeton(chemin, &nouveau)?;
    Ok(nouveau)
}

/// `true` si `VIGIE_API_RESEAU` vaut "1", "true" ou "oui" (casse et espaces
/// ignorés). Absente ou toute autre valeur :
/// boucle locale seulement.
pub(crate) fn exposition_reseau_demandee(valeur: Option<&str>) -> bool {
    valeur.is_some_and(|valeur| matches!(valeur.trim().to_lowercase().as_str(), "1" | "true" | "oui"))
}

/// Adresse d'écoute : 127.0.0.1 par défaut (joignable depuis ce poste
/// seulement), 0.0.0.0 (toutes les interfaces, donc le Wi-Fi de l'agence)
/// si l'exposition réseau a été demandée explicitement.
fn adresse_ecoute(reseau: bool) -> SocketAddr {
    let ip = if reseau { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
    SocketAddr::from((ip, PORT))
}

// --- Erreurs uniformes ------------------------------------------------------

#[derive(Debug, Serialize)]
struct ErreurApi {
    erreur: DetailErreur,
}

#[derive(Debug, Serialize)]
struct DetailErreur {
    code: &'static str,
    message: String,
}

fn erreur(statut: StatusCode, code: &'static str, message: impl Into<String>) -> Response {
    (statut, Json(ErreurApi { erreur: DetailErreur { code, message: message.into() } })).into_response()
}

fn erreur_interne(message: String) -> Response {
    eprintln!("API : erreur interne : {message}");
    erreur(StatusCode::INTERNAL_SERVER_ERROR, "erreur_interne", "Erreur interne du poste : réessayez ; si elle persiste, prévenez l'administrateur.")
}

fn exiger(portee: Portee, attendue: Portee) -> Result<(), Response> {
    if portee == Portee::Integration || portee == attendue {
        Ok(())
    } else {
        Err(erreur(
            StatusCode::FORBIDDEN,
            "portee_insuffisante",
            "Ce jeton ne permet pas cette opération : utilisez le jeton d'intégration du système d'information.",
        ))
    }
}

// --- Pagination -------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct Pagination {
    page: Option<usize>,
    taille: Option<usize>,
}

#[derive(Debug, Serialize)]
struct Page<T: Serialize> {
    donnees: Vec<T>,
    page: usize,
    taille: usize,
    total: usize,
}

fn paginer<T: Serialize>(liste: Vec<T>, pagination: &Pagination) -> Result<Page<T>, Response> {
    let page = pagination.page.unwrap_or(1);
    let taille = pagination.taille.unwrap_or(TAILLE_PAGE_DEFAUT);
    if page == 0 || taille == 0 || taille > TAILLE_PAGE_MAX {
        return Err(erreur(
            StatusCode::BAD_REQUEST,
            "pagination_invalide",
            format!("page commence à 1 ; taille entre 1 et {TAILLE_PAGE_MAX}"),
        ));
    }
    let total = liste.len();
    let donnees = liste.into_iter().skip((page - 1) * taille).take(taille).collect();
    Ok(Page { donnees, page, taille, total })
}

// --- Contrôles communs : débit, jeton --------------------------------------

/// Au plus `REQUETES_PAR_MINUTE` requêtes par minute et par adresse : un
/// appareil qui boucle, ou un essai de jetons en rafale, est freiné.
async fn limiter_debit(State(etat): State<ApiState>, ConnectInfo(client): ConnectInfo<SocketAddr>, request: Request, next: Next) -> Response {
    let refuse = match etat.compteurs.lock() {
        Ok(mut compteurs) => {
            let maintenant = Instant::now();
            if compteurs.len() > 10_000 {
                compteurs.retain(|_, (debut, _)| maintenant.duration_since(*debut).as_secs() < 60);
            }
            let entree = compteurs.entry(client.ip()).or_insert((maintenant, 0));
            if maintenant.duration_since(entree.0).as_secs() >= 60 {
                *entree = (maintenant, 0);
            }
            entree.1 += 1;
            entree.1 > REQUETES_PAR_MINUTE
        }
        Err(_) => false,
    };
    if refuse {
        let mut reponse = erreur(StatusCode::TOO_MANY_REQUESTS, "trop_de_requetes", "Trop de requêtes : réessayez dans une minute.");
        reponse.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
        return reponse;
    }
    next.run(request).await
}

async fn exiger_jeton(State(etat): State<ApiState>, mut request: Request, next: Next) -> Response {
    let fourni = request
        .headers()
        .get(EN_TETE_JETON)
        .and_then(|valeur| valeur.to_str().ok())
        .unwrap_or_default()
        .to_string();
    // Verrous relâchés avant `next.run(...).await` : aucun garde ne
    // traverse un point d'attente.
    let portee = if etat.integration.read().map(|v| v.accepte(&fourni)).unwrap_or(false) {
        Some(Portee::Integration)
    } else if etat.jeton.read().map(|v| v.accepte(&fourni)).unwrap_or(false) {
        Some(Portee::Appairage)
    } else {
        None
    };
    let mut reponse = match portee {
        Some(portee) => {
            request.extensions_mut().insert(portee);
            next.run(request).await
        }
        None => {
            if let Some(app) = &etat.app {
                if let Some(journal) = app.try_state::<JournalState>() {
                    let _ = journal.tracer_api("inconnu", "api_acces_refuse", request.uri().path(), "jeton absent ou invalide");
                }
            }
            erreur(StatusCode::UNAUTHORIZED, "jeton_invalide", "Jeton manquant ou invalide.")
        }
    };
    // Les réponses nomment des clients sous soupçon : aucun cache (navigateur,
    // proxy) ne doit les conserver.
    reponse.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    reponse
}

/// Démarre le serveur et ne rend la main qu'en cas d'échec (port déjà
/// utilisé, par exemple). Un échec ici ne doit jamais empêcher l'application
/// desktop de fonctionner : l'appelant se contente de journaliser l'erreur.
pub async fn demarrer(
    app: Option<AppHandle>,
    identity: Arc<IdentityState>,
    profilage: Arc<ProfilageState>,
    regles: Arc<ReglesState>,
    jeton: ApiJetonState,
) -> Result<(), String> {
    eprintln!("API réseau : jeton d'appairage dans {}", jeton.chemin().display());
    eprintln!("API réseau : jeton d'intégration dans {}", jeton.chemin_integration.display());
    let etat = ApiState {
        identity,
        profilage,
        regles,
        jeton: Arc::clone(&jeton.verificateur),
        integration: Arc::clone(&jeton.integration),
        app,
        compteurs: Arc::new(Mutex::new(HashMap::new())),
    };

    // CORS : l'origine reste ouverte (la PWA mobile est servie depuis une
    // adresse que le poste ne connaît pas à l'avance) et aucun cookie n'est
    // utilisé : un site tiers ouvert dans le navigateur du téléphone ne peut
    // rien lire sans connaître un jeton. La protection repose sur le jeton.
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::any())
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([axum::http::HeaderName::from_static(EN_TETE_JETON), header::CONTENT_TYPE]);

    let routes_protegees = Router::new()
        .route("/api/sanctions", get(lister_sanctions_v0))
        .route("/api/v1/sanctions", get(lister_sanctions))
        .route("/api/v1/alertes", get(lister_alertes))
        .route("/api/v1/clients/:id/risque", get(risque_client))
        .route("/api/v1/screening", post(filtrer_identite))
        .route("/api/v1/transactions", post(deposer_transactions))
        .route_layer(middleware::from_fn_with_state(etat.clone(), exiger_jeton));

    // Publiques : la santé (le téléphone vérifie que le poste répond avant
    // de connaître le jeton) et la documentation du contrat, qui ne contient
    // aucune donnée.
    let app = Router::new()
        .route("/api/sante", get(sante))
        .route("/api/v1/sante", get(sante))
        .route("/api/docs", get(documentation))
        .route("/api/openapi.yaml", get(contrat_openapi))
        .merge(routes_protegees)
        .fallback(route_inconnue)
        .layer(middleware::from_fn_with_state(etat.clone(), limiter_debit))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(cors)
        .with_state(etat);
    let service = app.into_make_service_with_connect_info::<SocketAddr>();

    let reseau = exposition_reseau_demandee(std::env::var(VARIABLE_API_RESEAU).ok().as_deref());
    let adresse = adresse_ecoute(reseau);
    if !reseau {
        eprintln!(
            "API réseau : écoute sur http://{adresse} (boucle locale seulement) : démarrer avec {VARIABLE_API_RESEAU}=1 pour l'ouvrir au réseau local, en HTTPS"
        );
        let ecouteur = tokio::net::TcpListener::bind(adresse)
            .await
            .map_err(|erreur| format!("impossible d'écouter sur {adresse} : {erreur}"))?;
        EN_ECOUTE.store(true, std::sync::atomic::Ordering::Relaxed);
        let resultat = axum::serve(ecouteur, service)
            .await
            .map_err(|erreur| format!("serveur arrêté : {erreur}"));
        EN_ECOUTE.store(false, std::sync::atomic::Ordering::Relaxed);
        return resultat;
    }

    // Ouverte au réseau : HTTPS obligatoire. Fournisseur cryptographique
    // `ring`, déjà utilisé par le reste du poste.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let repertoire = jeton.chemin.parent().map(Path::to_path_buf).unwrap_or_default();
    let (cert, cle, empreinte) = certificat_tls(&repertoire)?;
    let config = axum_server::tls_rustls::RustlsConfig::from_pem(cert, cle)
        .await
        .map_err(|erreur| format!("configuration TLS impossible : {erreur}"))?;
    if let Ok(mut place) = jeton.empreinte_tls.write() {
        *place = Some(empreinte.clone());
    }
    eprintln!("API réseau : écoute sur https://{adresse} ({VARIABLE_API_RESEAU} activé), empreinte du certificat SHA-256 {empreinte}");
    EN_ECOUTE.store(true, std::sync::atomic::Ordering::Relaxed);
    let resultat = axum_server::bind_rustls(adresse, config)
        .serve(service)
        .await
        .map_err(|erreur| format!("serveur arrêté : {erreur}"));
    EN_ECOUTE.store(false, std::sync::atomic::Ordering::Relaxed);
    resultat
}

async fn route_inconnue() -> Response {
    erreur(StatusCode::NOT_FOUND, "route_inconnue", "Route inconnue : voir /api/docs.")
}

async fn sante() -> impl IntoResponse {
    Json(serde_json::json!({ "statut": "ok", "application": "VIGIE-Coop", "version": env!("CARGO_PKG_VERSION"), "api": "v1" }))
}

/// Contrat OpenAPI du dépôt, embarqué à la compilation : la page Swagger et
/// le code ne peuvent pas diverger d'une version à l'autre.
async fn contrat_openapi() -> Response {
    (
        [(header::CONTENT_TYPE, HeaderValue::from_static("application/yaml; charset=utf-8"))],
        include_str!("../../../docs/openapi.yaml"),
    )
        .into_response()
}

/// Page Swagger UI interactive. Ses fichiers viennent d'un CDN : sans
/// Internet, le contrat brut reste lisible sur /api/openapi.yaml.
async fn documentation() -> Html<&'static str> {
    Html(
        r##"<!DOCTYPE html>
<html lang="fr"><head><meta charset="utf-8"><title>VIGIE-Coop · API du poste</title>
<link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5/swagger-ui.css"></head>
<body><div id="swagger"><p style="font-family:sans-serif;padding:16px">Chargement de la documentation… Sans Internet, le contrat est lisible sur <a href="/api/openapi.yaml">/api/openapi.yaml</a>.</p></div>
<script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-bundle.js"></script>
<script>window.onload=function(){if(window.SwaggerUIBundle){SwaggerUIBundle({url:"/api/openapi.yaml",dom_id:"#swagger"});}};</script>
</body></html>"##,
    )
}

// --- Sanctions ---------------------------------------------------------------

/// Uniquement les correspondances de type 'sanction' encore en attente de
/// décision : une correspondance déjà tranchée n'est plus une alerte à
/// traiter, et le PPE (art. 29, jamais bloquant, jamais « sans délai ») reste
/// hors de cette route par choix, voir le commentaire de module.
fn sanctions_en_attente(etat: &ApiState) -> Result<Vec<crate::identity::SanctionsMatchView>, String> {
    Ok(etat
        .identity
        .list_sanctions_matches(None)?
        .into_iter()
        .filter(|c| c.type_liste == "sanction" && c.decision.is_none())
        .collect())
}

/// Ancienne route, réponse inchangée (tableau) pour les téléphones déjà
/// appairés.
async fn lister_sanctions_v0(State(etat): State<ApiState>, Extension(portee): Extension<Portee>) -> Response {
    match sanctions_en_attente(&etat) {
        Ok(liste) => {
            etat.tracer(portee, "api_lecture_sanctions", "sanctions", &format!("{} correspondance(s)", liste.len()));
            Json(liste).into_response()
        }
        Err(message) => erreur_interne(message),
    }
}

async fn lister_sanctions(State(etat): State<ApiState>, Extension(portee): Extension<Portee>, Query(pagination): Query<Pagination>) -> Response {
    let liste = match sanctions_en_attente(&etat) {
        Ok(liste) => liste,
        Err(message) => return erreur_interne(message),
    };
    etat.tracer(portee, "api_lecture_sanctions", "sanctions", &format!("{} correspondance(s)", liste.len()));
    match paginer(liste, &pagination) {
        Ok(page) => Json(page).into_response(),
        Err(reponse) => reponse,
    }
}

// --- Alertes -----------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AlerteApi {
    id: String,
    /// 'profilage' (moteur comportemental ou seuil légal) ou 'regle_locale'.
    source: &'static str,
    client_id: String,
    client_nom: String,
    type_alerte: String,
    motif: String,
    reference_legale: Option<String>,
    montant: Option<f64>,
    detecte_le: String,
    statut: String,
    /// File commune : heure de la copie lue par le poste.
    #[serde(skip_serializing_if = "Option::is_none")]
    copie_du: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FiltreAlertes {
    page: Option<usize>,
    taille: Option<usize>,
    /// 'ouverte' pour n'avoir que les alertes à traiter.
    statut: Option<String>,
    /// 'poste' (moteurs du poste), 'centrale' (file commune de la base
    /// centrale, partagée avec les téléphones) ou 'toutes' (par défaut).
    source: Option<String>,
}

/// File commune de la base centrale, telle que le poste l'a lue en dernier
/// (rafraîchie en continu quand un agent de conformité est connecté).
fn alertes_centrales(etat: &ApiState) -> Vec<AlerteApi> {
    let Some(copie) = etat
        .app
        .as_ref()
        .and_then(|app| app.try_state::<crate::cache_central::CacheCentral>())
        .and_then(|cache| cache.copie("lire:alertes").ok().flatten())
    else {
        return Vec::new();
    };
    let (liste, le) = copie;
    liste
        .as_array()
        .map(|l| {
            l.iter()
                .map(|a| {
                    let texte = |cle: &str| a.get(cle).and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let traitee = a
                        .get("vigie_actions")
                        .and_then(|v| v.as_array())
                        .is_some_and(|actions| actions.iter().any(|x| x.get("code").and_then(|c| c.as_str()) != Some("prendre_en_charge")));
                    AlerteApi {
                        id: texte("reference"),
                        source: "base_centrale",
                        client_id: texte("comptes"),
                        client_nom: texte("client"),
                        type_alerte: texte("categorie"),
                        motif: a
                            .get("motifs")
                            .and_then(|v| v.as_array())
                            .map(|m| m.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ; "))
                            .unwrap_or_default(),
                        reference_legale: Some(texte("fondement")).filter(|t| !t.is_empty()),
                        montant: a.get("montant").and_then(|v| v.as_f64()),
                        detecte_le: texte("recue_le"),
                        statut: if traitee { "traitee".to_string() } else { "ouverte".to_string() },
                        copie_du: Some(le.clone()),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn lister_alertes(State(etat): State<ApiState>, Extension(portee): Extension<Portee>, Query(filtre): Query<FiltreAlertes>) -> Response {
    let profil = match etat.profilage.alertes() {
        Ok(liste) => liste,
        Err(message) => return erreur_interne(message),
    };
    let regles = match etat.regles.alertes() {
        Ok(liste) => liste,
        Err(message) => return erreur_interne(message),
    };
    let mut alertes: Vec<AlerteApi> = profil
        .into_iter()
        .map(|a| AlerteApi {
            id: a.id,
            source: "profilage",
            client_id: a.client_id,
            client_nom: a.client_nom_complet,
            type_alerte: a.type_alerte,
            motif: a.motif,
            reference_legale: a.reference_legale,
            montant: a.montant,
            detecte_le: a.detecte_le,
            statut: a.statut,
            copie_du: None,
        })
        .chain(regles.into_iter().map(|a| AlerteApi {
            id: a.id,
            source: "regle_locale",
            client_id: a.client_reference,
            client_nom: a.client_nom_complet,
            type_alerte: a.regle_libelle,
            motif: a.motif,
            reference_legale: None,
            montant: Some(a.montant_constate),
            detecte_le: a.detecte_le,
            statut: a.statut,
            copie_du: None,
        }))
        .chain(alertes_centrales(&etat))
        .filter(|a| match filtre.source.as_deref() {
            Some("poste") => a.source != "base_centrale",
            Some("centrale") => a.source == "base_centrale",
            _ => true,
        })
        .filter(|a| filtre.statut.as_deref().map_or(true, |s| a.statut == s))
        .collect();
    alertes.sort_by(|a, b| b.detecte_le.cmp(&a.detecte_le));
    etat.tracer(portee, "api_lecture_alertes", "alertes", &format!("{} alerte(s)", alertes.len()));
    match paginer(alertes, &Pagination { page: filtre.page, taille: filtre.taille }) {
        Ok(page) => Json(page).into_response(),
        Err(reponse) => reponse,
    }
}

// --- Risque d'un client ------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RisqueApi {
    client_id: String,
    /// 'eleve' (alerte réglementaire ouverte), 'moyen' (alerte
    /// comportementale ouverte) ou 'faible'. Indicateur d'aide : la décision
    /// reste celle de l'agent de conformité.
    niveau: &'static str,
    motifs: Vec<String>,
    alertes_ouvertes: usize,
    profil: crate::profilage::ProfilDetail,
}

async fn risque_client(State(etat): State<ApiState>, Extension(portee): Extension<Portee>, CheminUrl(id): CheminUrl<String>) -> Response {
    if id.trim().is_empty() || id.len() > 200 {
        return erreur(StatusCode::BAD_REQUEST, "identifiant_invalide", "Identifiant de client invalide.");
    }
    let profil = match etat.profilage.detail(&id) {
        Ok(profil) => profil,
        Err(_) => return erreur(StatusCode::NOT_FOUND, "client_inconnu", format!("Aucun profil pour le client {id}.")),
    };
    let ouvertes: Vec<_> = profil.alertes.iter().filter(|a| a.statut == "ouverte").collect();
    let niveau = if ouvertes.iter().any(|a| a.etage == "reglementaire") {
        "eleve"
    } else if !ouvertes.is_empty() {
        "moyen"
    } else {
        "faible"
    };
    let motifs = ouvertes.iter().map(|a| a.motif.clone()).collect();
    let alertes_ouvertes = ouvertes.len();
    etat.tracer(portee, "api_lecture_risque", &id, niveau);
    Json(RisqueApi { client_id: id, niveau, motifs, alertes_ouvertes, profil }).into_response()
}

// --- Filtrage d'une identité (intégration) ------------------------------------

async fn filtrer_identite(State(etat): State<ApiState>, Extension(portee): Extension<Portee>, corps: Option<Json<IdentiteSaisie>>) -> Response {
    if let Err(reponse) = exiger(portee, Portee::Integration) {
        return reponse;
    }
    let Some(Json(saisie)) = corps else {
        return erreur(StatusCode::BAD_REQUEST, "corps_invalide", "Corps JSON attendu : { nom, prenoms, dateNaissance?, nationalite?, npi?, ... }.");
    };
    if saisie.nom.trim().is_empty() || saisie.nom.len() > 200 || saisie.prenoms.len() > 200 {
        return erreur(StatusCode::UNPROCESSABLE_ENTITY, "nom_invalide", "Le nom est obligatoire (200 caractères au plus).");
    }
    let objet = format!("{} {}", saisie.nom.trim(), saisie.prenoms.trim());
    match etat.identity.cribler_identite(&saisie) {
        Ok(correspondances) => {
            let sanctions = correspondances.iter().filter(|c| c.type_liste == "sanction").count();
            let ppe = correspondances.len() - sanctions;
            let conclusion = if sanctions > 0 {
                "sanction_a_verifier"
            } else if ppe > 0 {
                "ppe_a_verifier"
            } else {
                "aucune_correspondance"
            };
            etat.tracer(portee, "api_filtrage_identite", &objet, conclusion);
            Json(serde_json::json!({
                "conclusion": conclusion,
                "correspondances": correspondances,
                "avertissement": "Une correspondance est une présomption : la décision revient à l'agent de conformité (aucun blocage automatique)."
            }))
            .into_response()
        }
        Err(message) => erreur(StatusCode::UNPROCESSABLE_ENTITY, "identite_invalide", message),
    }
}

// --- Dépôt d'opérations (intégration) ------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClientApi {
    /// Numéro de compte dans le core banking : identifie le dossier.
    compte: String,
    nom: String,
    #[serde(default)]
    prenoms: String,
    date_ouverture: String,
    ville: Option<String>,
    profession: Option<String>,
    activite: Option<String>,
    revenu_mensuel: Option<f64>,
    /// NPI, numéro de pièce ou RCCM : sert au rapprochement d'identité.
    identifiant: Option<String>,
    #[serde(default)]
    personne_morale: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OperationApi {
    reference: String,
    compte: String,
    /// AAAA-MM-JJ HH:MM:SS (ou sans les secondes, ou date seule).
    date: String,
    /// 'depot' | 'retrait' | 'virement'
    #[serde(rename = "type")]
    type_operation: String,
    montant: f64,
    canal: Option<String>,
    ville: Option<String>,
    compte_contrepartie: Option<String>,
    pays_contrepartie: Option<String>,
    /// 'annulee' retire l'opération du profil si elle y était déjà.
    statut: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LotApi {
    #[serde(default)]
    clients: Vec<ClientApi>,
    #[serde(default)]
    operations: Vec<OperationApi>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct OperationEcartee {
    reference: String,
    motif: String,
}

async fn deposer_transactions(State(etat): State<ApiState>, Extension(portee): Extension<Portee>, corps: Option<Json<LotApi>>) -> Response {
    if let Err(reponse) = exiger(portee, Portee::Integration) {
        return reponse;
    }
    let Some(Json(lot)) = corps else {
        return erreur(StatusCode::BAD_REQUEST, "corps_invalide", "Corps JSON attendu : { clients: [...], operations: [...] } (voir /api/docs).");
    };
    if lot.operations.len() > OPERATIONS_MAX_PAR_LOT || lot.clients.len() > OPERATIONS_MAX_PAR_LOT {
        return erreur(StatusCode::PAYLOAD_TOO_LARGE, "lot_trop_grand", format!("{OPERATIONS_MAX_PAR_LOT} opérations et {OPERATIONS_MAX_PAR_LOT} clients au plus par appel."));
    }
    for client in &lot.clients {
        if client.compte.trim().is_empty() || client.nom.trim().is_empty() {
            return erreur(StatusCode::UNPROCESSABLE_ENTITY, "client_invalide", "Chaque client doit avoir un compte et un nom.");
        }
    }
    let clients: Vec<ClientImporte> = lot
        .clients
        .iter()
        .map(|c| ClientImporte {
            id: crate::passerelle_profilage::identifiant_dossier(c.compte.trim()),
            nom: c.nom.trim().to_string(),
            prenoms: c.prenoms.trim().to_string(),
            date_ouverture_compte: c.date_ouverture.clone(),
            ville_domicile: c.ville.clone(),
            profession: c.profession.clone(),
            activite: c.activite.clone(),
            revenu_mensuel_declare: c.revenu_mensuel,
            identifiant_fort: c.identifiant.clone().filter(|v| !v.trim().is_empty()),
            compte_numero: c.compte.trim().to_string(),
            personne_morale: c.personne_morale,
        })
        .collect();

    let mut ecartees = Vec::new();
    let mut annulees = Vec::new();
    let mut transactions = Vec::new();
    for o in &lot.operations {
        let reference = o.reference.trim();
        if reference.is_empty() || o.compte.trim().is_empty() {
            ecartees.push(OperationEcartee { reference: reference.to_string(), motif: "référence et compte obligatoires".to_string() });
            continue;
        }
        let identifiant = crate::passerelle_profilage::identifiant_operation(reference);
        if matches!(o.statut.as_deref(), Some("annulee" | "annulée" | "reversed")) {
            annulees.push(identifiant);
            continue;
        }
        if !matches!(o.type_operation.as_str(), "depot" | "retrait" | "virement") {
            ecartees.push(OperationEcartee { reference: reference.to_string(), motif: format!("type inconnu : {} (depot, retrait ou virement)", o.type_operation) });
            continue;
        }
        if !(o.montant.is_finite() && o.montant > 0.0) {
            ecartees.push(OperationEcartee { reference: reference.to_string(), motif: "montant strictement positif attendu (FCFA)".to_string() });
            continue;
        }
        transactions.push(TransactionImportee {
            id: identifiant,
            client_id: crate::passerelle_profilage::identifiant_dossier(o.compte.trim()),
            horodatage: o.date.clone(),
            canal: o.canal.clone().unwrap_or_else(|| "guichet".to_string()),
            type_operation: o.type_operation.clone(),
            montant: o.montant,
            ville: o.ville.clone(),
            compte_contrepartie: o.compte_contrepartie.clone(),
            pays_contrepartie: o.pays_contrepartie.clone(),
        });
    }

    let resultat = (|| -> Result<serde_json::Value, String> {
        // Même chemin que l'import de fichiers : ingestion, retrait des
        // opérations annulées, détection, dans une seule transaction.
        let (bilan, retirees, alertes_nouvelles) =
            etat.profilage.importer_et_recalculer(&clients, &transactions, &annulees)?;
        let alertes_regles = etat.regles.evaluer(&etat.profilage.toutes_transactions()?)?;
        let mut refusees: Vec<OperationEcartee> = bilan
            .transactions_ecartees
            .into_iter()
            .map(|(reference, motif)| OperationEcartee { reference, motif })
            .collect();
        refusees.append(&mut ecartees);
        Ok(serde_json::json!({
            "clientsCrees": bilan.clients_crees,
            "clientsMisAJour": bilan.clients_mis_a_jour,
            "operationsTransmises": bilan.transactions_transmises,
            "operationsAnnuleesRetirees": retirees,
            "operationsEcartees": refusees,
            "alertesProfilageNouvelles": alertes_nouvelles,
            "alertesReglesLocales": alertes_regles,
        }))
    })();
    match resultat {
        Ok(bilan) => {
            // Les alertes produites partent aussi vers la file commune
            // (téléphones, autres postes), dès qu'un agent de conformité est
            // connecté au réseau.
            let en_file = etat
                .app
                .as_ref()
                .and_then(|app| app.try_state::<crate::cache_central::CacheCentral>())
                .map(|cache| crate::deposer_alertes_import(&cache, &etat.profilage).unwrap_or(0))
                .unwrap_or(0);
            let mut bilan = bilan;
            bilan["alertesEnFileVersBaseCentrale"] = serde_json::json!(en_file);
            etat.tracer(
                portee,
                "api_depot_operations",
                "transactions",
                &format!("{} client(s), {} opération(s) reçue(s)", lot.clients.len(), lot.operations.len()),
            );
            (StatusCode::OK, Json(bilan)).into_response()
        }
        Err(message) => erreur_interne(message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repertoire_temporaire(nom: &str) -> PathBuf {
        let chemin = std::env::temp_dir().join(format!("vigie-api-{nom}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&chemin).unwrap();
        chemin
    }

    #[test]
    fn le_verificateur_n_accepte_que_le_jeton_exact() {
        let verificateur = VerificateurJeton::nouveau("abcdef0123456789").unwrap();
        assert!(verificateur.accepte("abcdef0123456789"));
        assert!(!verificateur.accepte("abcdef012345678"), "préfixe refusé");
        assert!(!verificateur.accepte("abcdef01234567890"), "jeton plus long refusé");
        assert!(!verificateur.accepte("Abcdef0123456789"), "casse différente refusée");
        assert!(!verificateur.accepte(""), "jeton absent refusé");
    }

    #[test]
    fn le_jeton_genere_est_aleatoire_et_hexadecimal() {
        let premier = generer_jeton().unwrap();
        let second = generer_jeton().unwrap();
        assert_eq!(premier.len(), 64);
        assert!(premier.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(premier, second);
    }

    #[test]
    fn la_boucle_locale_est_l_ecoute_par_defaut() {
        assert!(!exposition_reseau_demandee(None));
        for valeur in ["0", "false", "non", "", "peut-être"] {
            assert!(!exposition_reseau_demandee(Some(valeur)), "{valeur:?} ne doit pas exposer l'API");
        }
        for valeur in ["1", "true", "TRUE", "oui", " Oui "] {
            assert!(exposition_reseau_demandee(Some(valeur)), "{valeur:?} doit exposer l'API");
        }
        assert_eq!(adresse_ecoute(false), SocketAddr::from(([127, 0, 0, 1], PORT)));
        assert_eq!(adresse_ecoute(true), SocketAddr::from(([0, 0, 0, 0], PORT)));
    }

    #[test]
    fn le_jeton_est_stable_puis_renouvele_sans_redemarrage() {
        let repertoire = repertoire_temporaire("rotation");
        let etat = ApiJetonState::open(&repertoire).unwrap();
        let ancien = std::fs::read_to_string(etat.chemin()).unwrap();
        // Le serveur partage ce même verrou : on vérifie à travers lui.
        let partage = Arc::clone(&etat.verificateur);
        assert!(partage.read().unwrap().accepte(&ancien));

        // Second démarrage : même jeton.
        let rouvert = ApiJetonState::open(&repertoire).unwrap();
        assert_eq!(std::fs::read_to_string(rouvert.chemin()).unwrap(), ancien);

        let chemin = etat.renouveler().unwrap();
        assert_eq!(chemin, repertoire.join(NOM_FICHIER_JETON));
        let nouveau = std::fs::read_to_string(&chemin).unwrap();
        assert_ne!(nouveau, ancien);
        assert!(!partage.read().unwrap().accepte(&ancien), "l'ancien jeton doit être refusé aussitôt");
        assert!(partage.read().unwrap().accepte(&nouveau));
        std::fs::remove_dir_all(repertoire).ok();
    }

    #[cfg(unix)]
    #[test]
    fn le_fichier_jeton_n_est_lisible_que_par_son_proprietaire() {
        use std::os::unix::fs::PermissionsExt;
        let repertoire = repertoire_temporaire("droits");
        let chemin = repertoire.join(NOM_FICHIER_JETON);
        let mode = |chemin: &Path| std::fs::metadata(chemin).unwrap().permissions().mode() & 0o777;

        let etat = ApiJetonState::open(&repertoire).unwrap();
        assert_eq!(mode(&chemin), 0o600);

        // Fichier hérité d'une version antérieure, lisible par tous : les
        // droits sont resserrés à l'ouverture et au renouvellement.
        std::fs::set_permissions(&chemin, std::fs::Permissions::from_mode(0o644)).unwrap();
        ApiJetonState::open(&repertoire).unwrap();
        assert_eq!(mode(&chemin), 0o600);
        std::fs::set_permissions(&chemin, std::fs::Permissions::from_mode(0o644)).unwrap();
        etat.renouveler().unwrap();
        assert_eq!(mode(&chemin), 0o600);
        std::fs::remove_dir_all(repertoire).ok();
    }
}
