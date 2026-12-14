// Connexion par les comptes de la base centrale (projet Supabase), avec
// double authentification obligatoire. Schéma et règles d'accès : dossier
// `central/` à la racine du dépôt.
//
// Deux rôles. D'abord vérifier une identité : mot de passe, puis code à 6
// chiffres d'une application d'authentification ; c'est ensuite `auth.rs` qui
// ouvre la session, exactement comme pour un compte local. Puis, tant que
// cette session est ouverte, lire et écrire les données communes au téléphone
// et au poste (alertes, dossiers, clients, pièces) : uniquement par les accès
// énumérés dans `chemin_lecture` et `FONCTIONS`, dont les droits sont
// revérifiés par le serveur. Rien de ces données n'est gardé sur le disque,
// sauf les opérations versées au moteur de profilage (`synchro_centrale.rs`).
//
// Les jetons de Supabase restent dans ce processus : le frontend ne les voit
// jamais. Le poste n'embarque que l'adresse du projet et sa clé PUBLIQUE,
// faite pour être distribuée ; jamais le mot de passe de la base ni une clé
// d'administration.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Fichier facultatif du répertoire de données : `{"url": "...", "cle": "..."}`.
const FICHIER_CONFIG: &str = "central.json";
const DOMAINE_IDENTIFIANT: &str = "vigiecoop.test";
const DELAI_RESEAU: Duration = Duration::from_secs(12);
/// Le code à 6 chiffres doit être saisi dans ce délai après le mot de passe.
const DUREE_ATTENTE_CODE: Duration = Duration::from_secs(5 * 60);

pub const ERREUR_IDENTIFIANTS: &str = "Identifiant ou mot de passe incorrect";
/// Identifiant de cette installation du poste (créé une fois, lib.rs) :
/// permet à la base de reconnaître le même poste qui se reconnecte.
static APPAREIL_ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn definir_appareil(repertoire: &std::path::Path) {
    let chemin = repertoire.join("appareil-id.txt");
    let id = std::fs::read_to_string(&chemin)
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| {
            let nouveau = uuid::Uuid::new_v4().to_string();
            let _ = std::fs::write(&chemin, &nouveau);
            nouveau
        });
    let _ = APPAREIL_ID.set(id);
}

pub const ERREUR_RESEAU: &str = "Base centrale non joignable pour le moment.";
/// Session de connexion ouverte sans réseau (mot de passe vérifié sur le
/// poste) : pas encore de jetons du serveur. Traité comme une absence de
/// réseau par la copie locale (lib.rs).
pub const SESSION_RESEAU_ABSENTE: &str = "Session de la base centrale terminée : reconnectez-vous";

/// Fonctions qui ne font que lire : leur réponse est gardée sur le poste et
/// servie sans réseau.
pub const FONCTIONS_LECTURE: &[&str] = &[
    "vigie_liste_clients",
    "vigie_client",
    "vigie_pieces",
    "vigie_ppe_liste",
    "vigie_ppe_listes",
    "vigie_ppe_reglages",
    "vigie_ppe_officiels",
];
/// Réglages qui agissent tout de suite sur la base commune (surveillance
/// d'un pays, OpenSanctions) : jamais mis en file, « nécessite Internet ».
pub const FONCTIONS_EN_LIGNE: &[&str] = &["vigie_ppe_surveiller_pays", "vigie_ppe_regler"];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ConfigCentrale {
    pub url: String,
    pub cle: String,
}

impl ConfigCentrale {
    /// Ordre de priorité : variables d'environnement `VIGIE_CENTRAL_URL` et
    /// `VIGIE_CENTRAL_CLE`, puis `central.json` dans le répertoire de
    /// données, puis les valeurs fixées à la construction de l'installateur.
    pub fn charger(repertoire: &Path) -> Option<Self> {
        let env = |nom: &str| std::env::var(nom).ok().filter(|v| !v.trim().is_empty());
        if let (Some(url), Some(cle)) = (env("VIGIE_CENTRAL_URL"), env("VIGIE_CENTRAL_CLE")) {
            return Self::valider(url, cle);
        }
        if let Ok(texte) = std::fs::read_to_string(repertoire.join(FICHIER_CONFIG)) {
            return match serde_json::from_str::<ConfigCentrale>(&texte) {
                Ok(c) => Self::valider(c.url, c.cle),
                Err(erreur) => {
                    eprintln!("{FICHIER_CONFIG} illisible, base centrale désactivée : {erreur}");
                    None
                }
            };
        }
        match (option_env!("VIGIE_CENTRAL_URL"), option_env!("VIGIE_CENTRAL_CLE")) {
            (Some(url), Some(cle)) if !url.is_empty() && !cle.is_empty() => {
                Self::valider(url.to_string(), cle.to_string())
            }
            _ => None,
        }
    }

    fn valider(url: String, cle: String) -> Option<Self> {
        let url = url.trim().trim_end_matches('/').to_string();
        let cle = cle.trim().to_string();
        if !url.starts_with("https://") {
            eprintln!("Base centrale désactivée : l'adresse doit commencer par https://");
            return None;
        }
        if cle.contains("service_role") || cle.starts_with("sb_secret_") {
            eprintln!("Base centrale désactivée : clé d'administration refusée, utilisez la clé publique");
            return None;
        }
        Some(Self { url, cle })
    }
}

/// Ce que le frontend reçoit après un mot de passe correct.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtapeCode {
    /// Premier passage : il faut enregistrer le second facteur.
    pub nouveau: bool,
    /// Premier passage seulement : QR code (image SVG, en `data:` URI) et clé
    /// à saisir à la main si le scan n'est pas possible.
    pub qr_code: Option<String>,
    pub cle: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProfilCentral {
    pub identifiant: String,
    pub nom: String,
    pub role: String,
    pub reseau: String,
    pub coopec: String,
    pub agence: String,
    pub actif: bool,
    /// Vrai si cette connexion a fermé une session du même compte ouverte
    /// sur un autre poste (une session par type d'appareil).
    #[serde(skip)]
    pub autre_session_fermee: bool,
}

/// Préfixe des erreurs du serveur quand la session a été remplacée par une
/// connexion plus récente du même compte sur un autre poste.
pub const SESSION_REMPLACEE: &str = "SESSION_REMPLACEE";

struct Attente {
    identifiant: String,
    email: String,
    jeton: String,
    facteur_id: String,
    debut: Instant,
}

pub struct CentralState {
    config: Option<ConfigCentrale>,
    http: reqwest::Client,
    attente: Mutex<Option<Attente>>,
    session: Mutex<Option<SessionDistante>>,
    /// Actes du journal en cours d'envoi à la base centrale.
    actes: AtomicUsize,
}

/// Jetons de niveau 2 de la session ouverte sur ce poste.
#[derive(Clone)]
struct SessionDistante {
    jeton: String,
    rafraichissement: String,
    expire: Instant,
}

/// Fonctions du serveur que le frontend peut appeler, et aucune autre.
const FONCTIONS: &[&str] = &[
    "vigie_ouvrir_alerte",
    "vigie_agir",
    "vigie_liste_clients",
    "vigie_client",
    "vigie_decider_dossier",
    "vigie_saisir_dossier",
    "vigie_enregistrer_dossier",
    "vigie_transmettre_dossier",
    "vigie_pieces",
    "vigie_renouveler_piece",
    "vigie_ppe_liste",
    "vigie_decider_ppe",
    "vigie_ppe_listes",
    "vigie_ppe_officiels",
    "vigie_ppe_surveiller_pays",
    "vigie_ppe_reglages",
    "vigie_ppe_regler",
];

/// Fonctions d'administration, réservées au superadmin (gestion des comptes,
/// rapport d'activité). Le serveur revérifie le rôle.
const FONCTIONS_ADMIN: &[&str] = &[
    "vigie_sa_comptes",
    "vigie_sa_creer_compte",
    "vigie_sa_agences",
    "vigie_sa_changer_agence",
    "vigie_sa_suspendre",
    "vigie_sa_reactiver",
    "vigie_sa_supprimer",
    "vigie_sa_nouveau_mot_de_passe",
    "vigie_sa_reinitialiser_2fa",
    "vigie_sa_rapport",
];

fn chemin_lecture(ressource: &str) -> Option<&'static str> {
    match ressource {
        "alertes" => Some(
            "/rest/v1/vigie_alertes?select=*,vigie_actions(code,libelle,motif,auteur_nom,horodatage)&order=recue_le.desc",
        ),
        "dossiers" => Some("/rest/v1/vigie_dossiers?select=*,vigie_manquants&order=reference.asc"),
        _ => None,
    }
}

#[derive(Deserialize)]
struct Jetons {
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    expires_in: u64,
}

impl From<Jetons> for SessionDistante {
    fn from(j: Jetons) -> Self {
        Self {
            jeton: j.access_token,
            rafraichissement: j.refresh_token,
            expire: Instant::now() + Duration::from_secs(j.expires_in),
        }
    }
}

#[derive(Deserialize)]
struct Facteur {
    id: String,
    factor_type: String,
    status: String,
}

#[derive(Deserialize)]
struct Utilisateur {
    #[serde(default)]
    factors: Option<Vec<Facteur>>,
}

#[derive(Deserialize)]
struct Enrolement {
    id: String,
    totp: Totp,
}

#[derive(Deserialize)]
struct Totp {
    qr_code: String,
    secret: String,
}

#[derive(Deserialize)]
struct Defi {
    id: String,
}

pub fn email_de(identifiant: &str) -> String {
    let i = identifiant.trim().to_lowercase();
    if i.contains('@') {
        i
    } else {
        format!("{i}@{DOMAINE_IDENTIFIANT}")
    }
}

fn en_data_uri(svg: &str) -> String {
    if svg.starts_with("data:") {
        return svg.to_string();
    }
    let mut sortie = String::from("data:image/svg+xml;charset=utf-8,");
    for octet in svg.bytes() {
        match octet {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => sortie.push(octet as char),
            _ => sortie.push_str(&format!("%{octet:02X}")),
        }
    }
    sortie
}

fn message(corps: &serde_json::Value, defaut: &str) -> String {
    ["msg", "message", "error_description"]
        .iter()
        .find_map(|cle| corps.get(cle).and_then(|v| v.as_str()))
        .map(str::to_string)
        .unwrap_or_else(|| defaut.to_string())
}

impl CentralState {
    pub fn new(config: Option<ConfigCentrale>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(DELAI_RESEAU)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { config, http, attente: Mutex::new(None), session: Mutex::new(None), actes: AtomicUsize::new(0) }
    }

    pub fn disponible(&self) -> bool {
        self.config.is_some()
    }

    /// Le serveur répond-il ? Petite requête sans compte (point de santé du
    /// service d'authentification), faite en fond toutes les 30 secondes.
    pub async fn joignable(&self) -> bool {
        matches!(self.appel(reqwest::Method::GET, "/auth/v1/health", None, None).await, Ok((200, _)))
    }

    fn config(&self) -> Result<&ConfigCentrale, String> {
        self.config.as_ref().ok_or_else(|| "La base centrale n'est pas configurée sur ce poste.".to_string())
    }

    async fn appel(
        &self,
        methode: reqwest::Method,
        chemin: &str,
        jeton: Option<&str>,
        corps: Option<serde_json::Value>,
    ) -> Result<(u16, serde_json::Value), String> {
        let config = self.config()?;
        let mut requete = self
            .http
            .request(methode, format!("{}{chemin}", config.url))
            .header("apikey", &config.cle)
            .bearer_auth(jeton.unwrap_or(&config.cle));
        if let Some(corps) = corps {
            requete = requete.json(&corps);
        }
        let reponse = requete.send().await.map_err(|_| ERREUR_RESEAU.to_string())?;
        let statut = reponse.status().as_u16();
        let texte = reponse.text().await.map_err(|_| ERREUR_RESEAU.to_string())?;
        let valeur = serde_json::from_str(&texte).unwrap_or(serde_json::Value::Null);
        Ok((statut, valeur))
    }

    /// Jeton de niveau 1 (mot de passe seul), ou `None` si le mot de passe
    /// est faux.
    async fn jeton_mot_de_passe(&self, email: &str, mot_de_passe: &str) -> Result<Option<String>, String> {
        let (statut, corps) = self
            .appel(
                reqwest::Method::POST,
                "/auth/v1/token?grant_type=password",
                None,
                Some(serde_json::json!({ "email": email, "password": mot_de_passe })),
            )
            .await?;
        match statut {
            200 => serde_json::from_value::<Jetons>(corps)
                .map(|j| Some(j.access_token))
                .map_err(|_| "Réponse inattendue de la base centrale".to_string()),
            400 => Ok(None),
            _ => Err(message(&corps, &format!("La base centrale a refusé la connexion ({statut})"))),
        }
    }

    /// Étape 1 : mot de passe. Prépare l'étape du code à 6 chiffres et, au
    /// premier passage, crée le second facteur à enregistrer.
    pub async fn mot_de_passe(&self, identifiant: &str, mot_de_passe: &str) -> Result<EtapeCode, String> {
        let identifiant = identifiant.trim().to_lowercase();
        let email = email_de(&identifiant);
        let jeton = self
            .jeton_mot_de_passe(&email, mot_de_passe)
            .await?
            .ok_or_else(|| ERREUR_IDENTIFIANTS.to_string())?;

        let (statut, corps) = self.appel(reqwest::Method::GET, "/auth/v1/user", Some(&jeton), None).await?;
        if statut != 200 {
            return Err(message(&corps, "Compte illisible sur la base centrale"));
        }
        let facteurs: Vec<Facteur> = serde_json::from_value::<Utilisateur>(corps)
            .ok()
            .and_then(|u| u.factors)
            .unwrap_or_default()
            .into_iter()
            .filter(|f| f.factor_type == "totp")
            .collect();

        let (facteur_id, etape) = if let Some(f) = facteurs.iter().find(|f| f.status == "verified") {
            (f.id.clone(), EtapeCode { nouveau: false, qr_code: None, cle: None })
        } else {
            // Enregistrement abandonné la fois précédente : un facteur non
            // validé bloquerait la création d'un nouveau.
            for f in &facteurs {
                self.appel(reqwest::Method::DELETE, &format!("/auth/v1/factors/{}", f.id), Some(&jeton), None)
                    .await?;
            }
            let (statut, corps) = self
                .appel(
                    reqwest::Method::POST,
                    "/auth/v1/factors",
                    Some(&jeton),
                    Some(serde_json::json!({
                        "factor_type": "totp", "friendly_name": "VIGIE-Coop", "issuer": "VIGIE-Coop"
                    })),
                )
                .await?;
            if statut != 200 {
                return Err(message(&corps, "Impossible de préparer la double authentification"));
            }
            let e: Enrolement =
                serde_json::from_value(corps).map_err(|_| "Réponse inattendue de la base centrale".to_string())?;
            (
                e.id,
                EtapeCode { nouveau: true, qr_code: Some(en_data_uri(&e.totp.qr_code)), cle: Some(e.totp.secret) },
            )
        };

        *self.attente.lock().map_err(|_| "Connexion indisponible".to_string())? =
            Some(Attente { identifiant, email, jeton, facteur_id, debut: Instant::now() });
        Ok(etape)
    }

    /// Étape 2 : code à 6 chiffres. Renvoie le profil du compte, lu avec le
    /// jeton de niveau 2 : la base ne le livre qu'à ce niveau pour les
    /// données, et le profil confirme le rôle et le rattachement.
    pub async fn valider_code(&self, code: &str) -> Result<(ProfilCentral, String), String> {
        let chiffres: String = code.chars().filter(char::is_ascii_digit).collect();
        let (identifiant, email, jeton, facteur_id) = {
            let garde = self.attente.lock().map_err(|_| "Connexion indisponible".to_string())?;
            let a = garde
                .as_ref()
                .filter(|a| a.debut.elapsed() < DUREE_ATTENTE_CODE)
                .ok_or_else(|| "Délai dépassé : recommencez depuis le mot de passe".to_string())?;
            (a.identifiant.clone(), a.email.clone(), a.jeton.clone(), a.facteur_id.clone())
        };
        if chiffres.len() != 6 {
            return Err("Le code compte 6 chiffres".to_string());
        }
        let (statut, corps) = self
            .appel(
                reqwest::Method::POST,
                &format!("/auth/v1/factors/{facteur_id}/challenge"),
                Some(&jeton),
                Some(serde_json::json!({})),
            )
            .await?;
        if statut != 200 {
            return Err(message(&corps, "Vérification du code impossible"));
        }
        let defi: Defi = serde_json::from_value(corps).map_err(|_| "Réponse inattendue".to_string())?;
        let (statut, corps) = self
            .appel(
                reqwest::Method::POST,
                &format!("/auth/v1/factors/{facteur_id}/verify"),
                Some(&jeton),
                Some(serde_json::json!({ "challenge_id": defi.id, "code": chiffres })),
            )
            .await?;
        if statut == 400 || statut == 422 {
            return Err("Code incorrect ou expiré".to_string());
        }
        if statut != 200 {
            return Err(message(&corps, "Vérification du code impossible"));
        }
        let distante: SessionDistante =
            serde_json::from_value::<Jetons>(corps).map_err(|_| "Réponse inattendue".to_string())?.into();
        let jeton2 = distante.jeton.clone();

        let (statut, corps) = self
            .appel(
                reqwest::Method::GET,
                "/rest/v1/vigie_profils?select=identifiant,nom,role,reseau,coopec,agence,actif",
                Some(&jeton2),
                None,
            )
            .await?;
        if statut != 200 {
            return Err(message(&corps, "Profil illisible sur la base centrale"));
        }
        let profil = serde_json::from_value::<Vec<ProfilCentral>>(corps)
            .ok()
            .and_then(|l| l.into_iter().next())
            .filter(|p| p.actif && p.identifiant == identifiant)
            .ok_or_else(|| "Ce compte n'a pas de profil VIGIE-Coop actif".to_string())?;
        let mut profil = profil;
        // Une seule session par compte sur les postes : celle-ci ferme
        // l'éventuelle précédente. Une base d'avant cette règle n'a pas la
        // fonction (404) : la connexion continue sans elle.
        let (statut, corps) = self
            .appel(
                reqwest::Method::POST,
                "/rest/v1/rpc/vigie_ouvrir_session",
                Some(&jeton2),
                Some(serde_json::json!({ "p_appareil": "poste", "p_appareil_id": APPAREIL_ID.get() })),
            )
            .await?;
        match statut {
            200 => profil.autre_session_fermee = corps["remplacee"].as_bool().unwrap_or(false),
            404 => {}
            _ => {
                return Err(message(&corps, "Ouverture de session refusée par la base centrale")
                    .replace("COMPTE_DEJA_OUVERT : ", ""))
            }
        }
        if let Ok(mut garde) = self.attente.lock() {
            *garde = None;
        }
        *self.session.lock().map_err(|_| "Connexion indisponible".to_string())? = Some(distante);
        Ok((profil, email))
    }

    /// Recopie un acte du poste dans le journal commun. `differe` : date à
    /// laquelle l'acte a eu lieu, quand il part en retard (réseau revenu) ;
    /// la base, elle, date l'inscription à la réception.
    pub async fn transmettre_acte(&self, acte: &crate::journal::ActeATransmettre, differe: Option<&str>) -> Result<(), String> {
        let details = match differe {
            Some(le) => format!("{} [acte fait sur le poste le {le} UTC, transmis au retour du réseau]", acte.details).trim().to_string(),
            None => acte.details.clone(),
        };
        let parametres = serde_json::json!({
            "p_identifiant": acte.identifiant,
            "p_type": acte.action,
            "p_objet": acte.objet,
            "p_detail": details,
            "p_origine": "poste",
        });
        self.fonction("vigie_tracer", parametres).await.map(|_| ())
    }

    /// Jeton de renouvellement de la session en cours (gardé sur le poste
    /// pour reprendre la session sans réseau, puis sans retaper le code).
    pub fn rafraichissement_courant(&self) -> Option<String> {
        self.session.lock().ok().and_then(|g| g.as_ref().map(|s| s.rafraichissement.clone()))
    }

    /// Reprend une session centrale avec un jeton de renouvellement gardé
    /// (connexion ouverte sans réseau). `Err(ERREUR_RESEAU)` : toujours pas de
    /// réseau ; autre erreur : jeton refusé, il faut une connexion complète.
    pub async fn reprendre(&self, rafraichissement: &str) -> Result<(), String> {
        let (statut, corps) = self
            .appel(
                reqwest::Method::POST,
                "/auth/v1/token?grant_type=refresh_token",
                None,
                Some(serde_json::json!({ "refresh_token": rafraichissement })),
            )
            .await?;
        if statut != 200 {
            return Err(message(&corps, "Session à rouvrir avec le code à 6 chiffres"));
        }
        let distante: SessionDistante =
            serde_json::from_value::<Jetons>(corps).map_err(|_| "Réponse inattendue".to_string())?.into();
        *self.session.lock().map_err(|_| "Connexion indisponible".to_string())? = Some(distante);
        Ok(())
    }

    pub fn session_ouverte(&self) -> bool {
        self.session.lock().is_ok_and(|garde| garde.is_some())
    }

    pub fn acte_en_attente(&self) {
        self.actes.fetch_add(1, Ordering::SeqCst);
    }

    pub fn acte_traite(&self) {
        self.actes.fetch_sub(1, Ordering::SeqCst);
    }

    /// Déconnexion : laisse partir les actes en attente (3 secondes au plus,
    /// pour ne pas bloquer un poste sans réseau), puis oublie les jetons.
    /// Renvoie vrai si la place du poste a bien été libérée dans la base.
    pub async fn fermer_apres_envoi(&self) -> bool {
        let limite = Instant::now() + Duration::from_secs(3);
        while self.actes.load(Ordering::SeqCst) > 0 && Instant::now() < limite {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        // Libère la place du poste dans la base (sans attendre plus de 3 s).
        let mut liberee = false;
        if self.session_ouverte() {
            liberee = matches!(
                tokio::time::timeout(
                    Duration::from_secs(3),
                    self.fonction("vigie_fermer_session", serde_json::json!({ "p_appareil": "poste" })),
                )
                .await,
                Ok(Ok(_))
            );
        }
        self.fermer();
        liberee
    }

    /// Oublie les jetons : déconnexion de l'agent.
    pub fn fermer(&self) {
        self.abandonner();
        if let Ok(mut garde) = self.session.lock() {
            *garde = None;
        }
    }

    /// Nouveau mot de passe du compte connecté (Supabase Auth).
    pub async fn changer_mot_de_passe(&self, nouveau: &str) -> Result<(), String> {
        let jeton = self.jeton_courant().await?;
        let (statut, corps) = self
            .appel(reqwest::Method::PUT, "/auth/v1/user", Some(&jeton), Some(serde_json::json!({ "password": nouveau })))
            .await?;
        if statut == 200 {
            return Ok(());
        }
        let detail = corps.get("msg").or_else(|| corps.get("message")).and_then(|v| v.as_str()).unwrap_or("");
        Err(if detail.to_lowercase().contains("different") || detail.to_lowercase().contains("same") {
            "Le nouveau mot de passe doit être différent de l'ancien.".to_string()
        } else if detail.to_lowercase().contains("weak") || detail.to_lowercase().contains("password should") {
            crate::auth::REGLE_MOT_DE_PASSE.to_string()
        } else {
            "Le mot de passe n'a pas pu être changé. Réessayez.".to_string()
        })
    }

    async fn jeton_courant(&self) -> Result<String, String> {
        let session = self
            .session
            .lock()
            .map_err(|_| "Connexion indisponible".to_string())?
            .clone()
            .ok_or_else(|| SESSION_RESEAU_ABSENTE.to_string())?;
        if session.expire.saturating_duration_since(Instant::now()) > Duration::from_secs(60) {
            return Ok(session.jeton);
        }
        let (statut, corps) = self
            .appel(
                reqwest::Method::POST,
                "/auth/v1/token?grant_type=refresh_token",
                None,
                Some(serde_json::json!({ "refresh_token": session.rafraichissement })),
            )
            .await?;
        // Deux écrans ont pu renouveler en même temps : le jeton obtenu par
        // l'autre convient.
        if statut != 200 {
            let actuelle = self.session.lock().map_err(|_| "Connexion indisponible".to_string())?.clone();
            return match actuelle {
                Some(s) if s.jeton != session.jeton => Ok(s.jeton),
                _ => Err("Session de la base centrale expirée : reconnectez-vous".to_string()),
            };
        }
        let nouvelle: SessionDistante =
            serde_json::from_value::<Jetons>(corps).map_err(|_| "Réponse inattendue".to_string())?.into();
        let jeton = nouvelle.jeton.clone();
        let mut garde = self.session.lock().map_err(|_| "Connexion indisponible".to_string())?;
        // Une déconnexion pendant l'appel ne doit pas être annulée.
        if garde.is_some() {
            *garde = Some(nouvelle);
        }
        Ok(jeton)
    }

    async fn requete(
        &self,
        methode: reqwest::Method,
        chemin: &str,
        corps: Option<serde_json::Value>,
    ) -> Result<serde_json::Value, String> {
        let jeton = self.jeton_courant().await?;
        let (statut, corps) = self.appel(methode, chemin, Some(&jeton), corps).await?;
        match statut {
            200..=299 => Ok(corps),
            401 => Err("Session de la base centrale expirée : reconnectez-vous".to_string()),
            _ => {
                let texte = message(&corps, &format!("Refus de la base centrale ({statut})"));
                if texte.contains(SESSION_REMPLACEE) {
                    // Les jetons de cette session ne servent plus à rien.
                    self.fermer();
                    return Err(format!(
                        "{SESSION_REMPLACEE} : votre compte vient de se connecter sur un autre ordinateur, cette session est fermée. Si ce n'est pas vous, appelez en urgence le superadmin."
                    ));
                }
                Err(texte)
            }
        }
    }

    pub async fn lire(&self, ressource: &str) -> Result<serde_json::Value, String> {
        let chemin = chemin_lecture(ressource).ok_or_else(|| format!("Ressource inconnue : {ressource}"))?;
        self.requete(reqwest::Method::GET, chemin, None).await
    }

    /// Appel d'une fonction demandé par le frontend.
    pub async fn appeler(&self, fonction: &str, parametres: serde_json::Value) -> Result<serde_json::Value, String> {
        if !FONCTIONS.contains(&fonction) {
            return Err(format!("Fonction non autorisée : {fonction}"));
        }
        self.fonction(fonction, parametres).await
    }

    /// Appel d'une fonction d'administration demandé par le superadmin.
    pub async fn administrer(&self, fonction: &str, parametres: serde_json::Value) -> Result<serde_json::Value, String> {
        if !FONCTIONS_ADMIN.contains(&fonction) {
            return Err(format!("Fonction non autorisée : {fonction}"));
        }
        self.fonction(fonction, parametres).await
    }

    /// Appel d'une fonction par le backend lui-même.
    pub async fn fonction(&self, fonction: &str, parametres: serde_json::Value) -> Result<serde_json::Value, String> {
        self.requete(reqwest::Method::POST, &format!("/rest/v1/rpc/{fonction}"), Some(parametres)).await
    }

    pub fn abandonner(&self) {
        if let Ok(mut garde) = self.attente.lock() {
            *garde = None;
        }
    }

    /// Déverrouillage d'une session ouverte par la base centrale : le mot de
    /// passe est revérifié par le serveur.
    pub async fn verifier_mot_de_passe(&self, email: &str, mot_de_passe: &str) -> Result<bool, String> {
        Ok(self.jeton_mot_de_passe(email, mot_de_passe).await?.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_identifiant_court_devient_une_adresse_technique() {
        assert_eq!(email_de(" Thibaut "), "thibaut@vigiecoop.test");
        assert_eq!(email_de("a@b.c"), "a@b.c");
    }

    #[test]
    fn une_cle_dadministration_ou_une_adresse_non_chiffree_sont_refusees() {
        assert!(ConfigCentrale::valider("http://x.supabase.co".into(), "sb_publishable_x".into()).is_none());
        assert!(ConfigCentrale::valider("https://x.supabase.co".into(), "sb_secret_x".into()).is_none());
        let c = ConfigCentrale::valider(" https://x.supabase.co/ ".into(), " sb_publishable_x ".into()).unwrap();
        assert_eq!(c, ConfigCentrale { url: "https://x.supabase.co".into(), cle: "sb_publishable_x".into() });
    }

    #[test]
    fn le_qr_code_svg_devient_une_image_affichable() {
        let uri = en_data_uri("<svg a=\"1\"/>");
        assert!(uri.starts_with("data:image/svg+xml;charset=utf-8,%3Csvg"));
        assert!(!uri.contains('"') && !uri.contains('<'));
        assert_eq!(en_data_uri("data:image/png;base64,AA"), "data:image/png;base64,AA");
    }

    #[test]
    fn seuls_les_acces_enumeres_sont_possibles() {
        let etat = CentralState::new(None);
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let refus = etat.appeler("vigie_admin_creer_compte", serde_json::json!({})).await.unwrap_err();
            assert!(refus.contains("non autorisée"), "{refus}");
            assert!(etat.lire("../auth/v1/user").await.unwrap_err().contains("inconnue"));
            // Autorisé, mais sans session ouverte : refusé avant tout appel réseau.
            assert!(etat.lire("alertes").await.unwrap_err().contains("reconnectez-vous"));
        });
    }

    #[test]
    fn sans_configuration_la_base_centrale_est_indisponible() {
        let etat = CentralState::new(None);
        assert!(!etat.disponible());
    }

    /// Essai réel contre un projet Supabase, ignoré par défaut. Variables :
    /// VIGIE_CENTRAL_URL, VIGIE_CENTRAL_CLE, VIGIE_ESSAI_IDENTIFIANT,
    /// VIGIE_ESSAI_MOT_DE_PASSE (compte de test SANS second facteur : l'essai
    /// l'enregistre puis le valide avec un code calculé ici).
    #[test]
    #[ignore]
    fn essai_reel_mot_de_passe_puis_code() {
        let env = |n: &str| std::env::var(n).expect(n);
        let etat = CentralState::new(ConfigCentrale::valider(env("VIGIE_CENTRAL_URL"), env("VIGIE_CENTRAL_CLE")));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let id = env("VIGIE_ESSAI_IDENTIFIANT");
            let mdp = env("VIGIE_ESSAI_MOT_DE_PASSE");
            assert_eq!(etat.mot_de_passe(&id, "mauvais").await.unwrap_err(), ERREUR_IDENTIFIANTS);
            let etape = etat.mot_de_passe(&id, &mdp).await.unwrap();
            assert!(etape.nouveau && etape.qr_code.as_deref().unwrap().starts_with("data:image/svg"));
            let secret = etape.cle.unwrap();
            assert_eq!(etat.valider_code("000000").await.unwrap_err(), "Code incorrect ou expiré");
            let (profil, email) = etat.valider_code(&totp(&secret)).await.unwrap();
            assert_eq!(profil.identifiant, id);
            assert!(etat.verifier_mot_de_passe(&email, &mdp).await.unwrap());
            assert!(!etat.verifier_mot_de_passe(&email, "mauvais").await.unwrap());
            // Connexion suivante : plus de QR code. Attendre la fenêtre de 30 s
            // suivante, un code déjà utilisé pouvant être refusé.
            let reste = 30 - (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 30);
            tokio::time::sleep(Duration::from_secs(reste + 1)).await;
            let etape = etat.mot_de_passe(&id, &mdp).await.unwrap();
            assert!(!etape.nouveau && etape.qr_code.is_none());
            etat.valider_code(&totp(&secret)).await.unwrap();
            let mut acte = crate::journal::ActeATransmettre {
                identifiant: id.clone(),
                action: "import_core_banking".into(),
                objet: "lot:essai".into(),
                details: "colonnes : Montant <- Mvt".into(),
            };
            etat.transmettre_acte(&acte, None).await.unwrap();
            acte.identifiant = "quelqu.un.dautre".into();
            assert!(etat.transmettre_acte(&acte, None).await.is_err());
            assert!(etat.fonction("vigie_lire_journal", serde_json::json!({})).await.is_err(), "réservé au superadmin");
            if std::env::var("VIGIE_ESSAI_SYNCHRO").is_err() {
                return;
            }
            // Liaison des données : le compte d'essai doit être « conformite ».
            let profilage = crate::profilage::ProfilageState::open(Path::new(":memory:"), false).unwrap();
            let identites = crate::identity::IdentityState::in_memory().unwrap();
            let bilan = crate::synchro_centrale::synchroniser(&etat, &profilage, &identites).await.unwrap();
            println!("{bilan:?}");
            assert!(bilan.operations > 1000 && bilan.alertes > 0);
            let second = crate::synchro_centrale::synchroniser(&etat, &profilage, &identites).await.unwrap();
            println!("second passage : {second:?}");
            assert_eq!((second.nouvelles, second.completees), (0, 0), "une analyse rejouée ne dépose rien");
            for a in etat.lire("alertes").await.unwrap().as_array().unwrap() {
                println!("{} | {} | {} | {} | {}", a["reference"], a["gravite"], a["categorie"], a["client"], a["motifs"]);
            }
        });
    }

    pub(crate) fn totp(secret: &str) -> String {
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        let mut bits = 0u64;
        let mut n = 0;
        let mut cle = Vec::new();
        for c in secret.trim_end_matches('=').bytes() {
            bits = (bits << 5) | alphabet.iter().position(|&a| a == c).unwrap() as u64;
            n += 5;
            if n >= 8 {
                cle.push((bits >> (n - 8)) as u8);
                n -= 8;
            }
        }
        let compteur = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() / 30;
        let k = ring::hmac::Key::new(ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, &cle);
        let h = ring::hmac::sign(&k, &compteur.to_be_bytes());
        let h = h.as_ref();
        let o = (h[19] & 15) as usize;
        let v = u32::from_be_bytes([h[o] & 0x7f, h[o + 1], h[o + 2], h[o + 3]]) % 1_000_000;
        format!("{v:06}")
    }
}
