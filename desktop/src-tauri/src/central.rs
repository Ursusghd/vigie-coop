// Connexion par les comptes de la base centrale (projet Supabase), avec
// double authentification obligatoire. Schéma et règles d'accès : dossier
// `central/` à la racine du dépôt.
//
// Ce module ne fait QUE vérifier une identité : mot de passe, puis code à 6
// chiffres d'une application d'authentification. Une fois les deux validés,
// il renvoie le profil (nom, rôle, rattachement) et c'est `auth.rs` qui
// ouvre la session, exactement comme pour un compte local : les rôles, le
// journal et le verrouillage ne changent pas. Les données du poste
// (alertes, profilage, réseau) restent dans ses bases SQLite.
//
// Les jetons de Supabase restent dans ce processus : le frontend ne les voit
// jamais. Le poste n'embarque que l'adresse du projet et sa clé PUBLIQUE,
// faite pour être distribuée ; jamais le mot de passe de la base ni une clé
// d'administration.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Fichier facultatif du répertoire de données : `{"url": "...", "cle": "..."}`.
const FICHIER_CONFIG: &str = "central.json";
const DOMAINE_IDENTIFIANT: &str = "vigiecoop.test";
const DELAI_RESEAU: Duration = Duration::from_secs(12);
/// Le code à 6 chiffres doit être saisi dans ce délai après le mot de passe.
const DUREE_ATTENTE_CODE: Duration = Duration::from_secs(5 * 60);

pub const ERREUR_IDENTIFIANTS: &str = "Identifiant ou mot de passe incorrect";
const ERREUR_RESEAU: &str =
    "Base centrale injoignable. Vérifiez la connexion Internet, ou utilisez un compte local du poste.";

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
}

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
}

#[derive(Deserialize)]
struct Jetons {
    access_token: String,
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
        Self { config, http, attente: Mutex::new(None) }
    }

    pub fn disponible(&self) -> bool {
        self.config.is_some()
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
        let jeton2 = serde_json::from_value::<Jetons>(corps)
            .map_err(|_| "Réponse inattendue".to_string())?
            .access_token;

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
        if let Ok(mut garde) = self.attente.lock() {
            *garde = None;
        }
        Ok((profil, email))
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
        });
    }

    fn totp(secret: &str) -> String {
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
