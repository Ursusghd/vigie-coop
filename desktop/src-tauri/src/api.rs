use crate::identity::IdentityState;
use crate::profilage::ProfilageState;
use crate::regles::ReglesState;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::get;
use axum::Router;
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use serde::Serialize;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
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
// Lecture seule : les décisions sur une correspondance de sanction restent
// des commandes Tauri, prises depuis le desktop.

pub static EN_ECOUTE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub const PORT: u16 = 4737;
const NOM_FICHIER_JETON: &str = "api-token.txt";
const EN_TETE_JETON: &str = "x-vigie-token";
/// Variable d'environnement qui autorise l'écoute sur le réseau local.
pub const VARIABLE_API_RESEAU: &str = "VIGIE_API_RESEAU";

#[derive(Clone)]
struct ApiState {
    identity: Arc<IdentityState>,
    #[allow(dead_code)] // réservé aux futures routes de profilage/règles, voir le commentaire de module
    profilage: Arc<ProfilageState>,
    #[allow(dead_code)]
    regles: Arc<ReglesState>,
    jeton: Arc<RwLock<VerificateurJeton>>,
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

/// État Tauri partagé entre le serveur HTTP et la commande
/// `renouveler_jeton_api` : remplacer le vérificateur ici suffit pour que le
/// serveur déjà démarré refuse l'ancien jeton dès la requête suivante. Un
/// clone partage le même vérificateur (même `Arc`).
#[derive(Clone)]
pub struct ApiJetonState {
    chemin: PathBuf,
    verificateur: Arc<RwLock<VerificateurJeton>>,
}

impl ApiJetonState {
    /// Lit (ou crée au premier démarrage) le jeton d'appairage du
    /// répertoire de données.
    pub fn open(repertoire_donnees: &Path) -> Result<Self, String> {
        let chemin = repertoire_donnees.join(NOM_FICHIER_JETON);
        let jeton = jeton_appairage(&chemin)?;
        Ok(Self { verificateur: Arc::new(RwLock::new(VerificateurJeton::nouveau(&jeton)?)), chemin })
    }

    pub fn chemin(&self) -> &Path {
        &self.chemin
    }

    /// Génère un nouveau jeton, l'écrit à la place de l'ancien et le fait
    /// adopter par le serveur en cours d'exécution. Ne renvoie jamais la
    /// valeur : elle ne quitte le poste que par le fichier, lu par l'agent.
    pub fn renouveler(&self) -> Result<PathBuf, String> {
        let jeton = generer_jeton()?;
        let verificateur = VerificateurJeton::nouveau(&jeton)?;
        // Fichier d'abord : si l'écriture échoue, l'ancien jeton reste
        // valable partout plutôt que d'avoir un serveur qui attend un jeton
        // que personne ne peut lire.
        ecrire_jeton(&self.chemin, &jeton)?;
        *self
            .verificateur
            .write()
            .map_err(|_| "état du jeton d'appairage indisponible".to_string())? = verificateur;
        Ok(self.chemin.clone())
    }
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
/// ignorés, comme `VIGIE_DONNEES_DEMO`). Absente ou toute autre valeur :
/// boucle locale seulement.
pub(crate) fn exposition_reseau_demandee(valeur: Option<&str>) -> bool {
    crate::demo_mode::est_affirmatif(valeur)
}

/// Adresse d'écoute : 127.0.0.1 par défaut (joignable depuis ce poste
/// seulement), 0.0.0.0 (toutes les interfaces, donc le Wi-Fi de l'agence)
/// si l'exposition réseau a été demandée explicitement.
fn adresse_ecoute(reseau: bool) -> SocketAddr {
    let ip = if reseau { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
    SocketAddr::from((ip, PORT))
}

async fn exiger_jeton(State(etat): State<ApiState>, request: Request, next: Next) -> Response {
    let fourni = request
        .headers()
        .get(EN_TETE_JETON)
        .and_then(|valeur| valeur.to_str().ok())
        .unwrap_or_default();
    // Verrou relâché avant `next.run(...).await` : le garde ne traverse
    // jamais un point d'attente.
    let accepte = etat.jeton.read().map(|verificateur| verificateur.accepte(fourni)).unwrap_or(false);
    let mut reponse = if accepte {
        next.run(request).await
    } else {
        (StatusCode::UNAUTHORIZED, Json(ErreurApi { erreur: "Jeton d'appairage manquant ou invalide.".to_string() }))
            .into_response()
    };
    // Les réponses nomment des clients sous soupçon : aucun cache (navigateur,
    // proxy) ne doit les conserver.
    reponse.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    reponse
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
    jeton: ApiJetonState,
) -> Result<(), String> {
    eprintln!("API réseau : jeton d'appairage dans {}", jeton.chemin().display());
    let etat = ApiState { identity, profilage, regles, jeton: Arc::clone(&jeton.verificateur) };

    // CORS : méthode GET et en-tête du jeton uniquement, rien d'autre n'est
    // nécessaire au mobile (`mobile/src/network-api.ts` n'envoie qu'un GET
    // avec `x-vigie-token`, sans corps ni Content-Type). L'origine, elle,
    // reste ouverte : la PWA mobile est servie depuis une adresse que le
    // poste ne connaît pas à l'avance (serveur de dev, hébergement statique
    // de l'institution, adresse IP variable sur le Wi-Fi), et aucun cookie
    // n'est utilisé (pas de `allow_credentials`) : un site tiers ouvert dans
    // le navigateur du téléphone ne peut rien lire sans connaître le jeton.
    // La protection repose donc sur le jeton, pas sur l'origine.
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::any())
        .allow_methods([Method::GET])
        .allow_headers([axum::http::HeaderName::from_static(EN_TETE_JETON)]);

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

    let reseau = exposition_reseau_demandee(std::env::var(VARIABLE_API_RESEAU).ok().as_deref());
    let adresse = adresse_ecoute(reseau);
    let ecouteur = tokio::net::TcpListener::bind(adresse)
        .await
        .map_err(|erreur| format!("impossible d'écouter sur {adresse} : {erreur}"))?;
    if reseau {
        eprintln!(
            "API réseau : écoute sur {adresse} (toutes les interfaces, {VARIABLE_API_RESEAU} activé) : joignable depuis le réseau local avec le jeton d'appairage"
        );
    } else {
        eprintln!(
            "API réseau : écoute sur {adresse} (boucle locale seulement) : démarrer avec {VARIABLE_API_RESEAU}=1 pour l'ouvrir au mobile sur le réseau local"
        );
    }

    EN_ECOUTE.store(true, std::sync::atomic::Ordering::Relaxed);
    let resultat = axum::serve(ecouteur, app)
        .await
        .map_err(|erreur| format!("serveur arrêté : {erreur}"));
    EN_ECOUTE.store(false, std::sync::atomic::Ordering::Relaxed);
    resultat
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
