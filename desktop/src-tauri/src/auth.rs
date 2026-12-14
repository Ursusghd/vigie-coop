use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// Authentification et rôles côté backend (exigence CIF S03). Avant ce
// module, le frontend vérifiait lui-même les mots de passe puis envoyait
// `{ nom, role }` à chaque commande, et Rust le croyait sur parole.
// Désormais :
// - les comptes et les empreintes de mot de passe vivent dans
//   `vigie-coop-auth.sqlite` (migration 014) ;
// - la session est tenue ici, en mémoire du processus, jamais fournie par
//   le frontend ;
// - chaque commande sensible appelle [`AuthState::exiger`], qui renvoie
//   l'acteur authentifié : c'est son nom qui est tracé, pas un paramètre.

const SCHEMA: &str = include_str!("../migrations/014_auth_schema.sql");

/// Rattachement de chaque compte (exigence CIF A05) : toute action tracée
/// au journal porte le réseau, la Coopec et l'agence de son auteur. Colonnes
/// ajoutées après la migration 014 : on les crée si une base existante ne
/// les a pas encore (voir [`ajouter_colonnes_rattachement`]).
const COLONNES_RATTACHEMENT: [&str; 3] = ["reseau", "coopec", "agence"];

/// Recommandation OWASP (2023) pour PBKDF2-HMAC-SHA256.
const ITERATIONS: u32 = 600_000;
const LONGUEUR_SEL: usize = 16;
const LONGUEUR_EMPREINTE: usize = 32;
static ALGORITHME: pbkdf2::Algorithm = pbkdf2::PBKDF2_HMAC_SHA256;

/// Au-delà, le compte est refusé pendant [`DUREE_BLOCAGE`], même avec le
/// bon mot de passe : freine l'essai systématique de mots de passe.
const ECHECS_AVANT_BLOCAGE: u32 = 5;
const DUREE_BLOCAGE: Duration = Duration::from_secs(60);

/// Filet de sécurité du backend : le frontend verrouille l'écran après cinq
/// minutes sans activité (`verrouillage.ts`) ; si ce verrouillage n'a pas
/// lieu, la session expire tout de même ici après trente minutes sans
/// aucune commande.
const EXPIRATION_INACTIVITE: Duration = Duration::from_secs(30 * 60);

const LONGUEUR_MIN_MOT_DE_PASSE: usize = 12;

/// Comptes de démonstration, créés uniquement si les données de démo sont
/// activées par l'application. Réservé aux tests unitaires.
const COMPTES_DEMO: [(&str, &str, Role); 3] = [
    ("front.dantokpa", "AHOUANSOU Rachidatou", Role::Front),
    ("conformite.dantokpa", "KOSSOU A.", Role::Conformite),
    ("superadmin.dantokpa", "Superadmin de démonstration", Role::Superadmin),
];
/// Rattachement fictif des comptes de démo ; la Coopec est celle des
/// données de démonstration (`005_identity_matching_seed.sql`).
const RATTACHEMENT_DEMO: Rattachement = Rattachement {
    reseau: "Réseau de démonstration",
    coopec: "Coopec Cotonou-Dantokpa",
    agence: "Cotonou-Dantokpa",
};
const MOT_DE_PASSE_DEMO: &str = "demo";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Front,
    Conformite,
    /// Lit le journal des actions, et rien d'autre : ni clients, ni alertes.
    /// Celui qui contrôle n'agit pas, et ceux qui agissent ne lisent pas le
    /// journal.
    Superadmin,
}

impl Role {
    pub(crate) fn depuis_base(valeur: &str) -> Result<Self, String> {
        match valeur {
            "front" => Ok(Role::Front),
            "conformite" => Ok(Role::Conformite),
            "superadmin" => Ok(Role::Superadmin),
            autre => Err(format!("Rôle inconnu en base : {autre}")),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Role::Front => "front",
            Role::Conformite => "conformite",
            Role::Superadmin => "superadmin",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Rattachement<'a> {
    pub reseau: &'a str,
    pub coopec: &'a str,
    pub agence: &'a str,
}

/// Ce que le frontend reçoit et affiche. Il ne la renvoie jamais au backend.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub identifiant: String,
    pub nom: String,
    pub role: Role,
    pub reseau: String,
    pub coopec: String,
    pub agence: String,
    /// Session d'un compte de la base centrale : le frontend affiche alors les
    /// données communes au lieu des écrans de démonstration.
    pub centrale: bool,
    /// Message à montrer une fois, à l'ouverture de la session (par exemple :
    /// la session du même compte sur un autre poste vient d'être fermée).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avertissement: Option<String>,
    /// Le mot de passe ne respecte pas les règles : l'agent doit le changer
    /// avant d'utiliser le poste.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub changer_mot_de_passe: bool,
}

/// Règles des mots de passe : 8 caractères au moins, une majuscule, une
/// minuscule, un chiffre et un caractère spécial.
pub const REGLE_MOT_DE_PASSE: &str =
    "Le mot de passe doit contenir au moins 8 caractères, dont une majuscule, une minuscule, un chiffre et un caractère spécial.";

pub fn mot_de_passe_conforme(mot_de_passe: &str) -> bool {
    mot_de_passe.chars().count() >= 8
        && mot_de_passe.chars().any(|c| c.is_uppercase())
        && mot_de_passe.chars().any(|c| c.is_lowercase())
        && mot_de_passe.chars().any(|c| c.is_ascii_digit())
        && mot_de_passe.chars().any(|c| !c.is_alphanumeric())
}

/// L'agent authentifié, tel que le voit une commande après [`AuthState::exiger`].
#[derive(Debug, Clone)]
pub struct Acteur {
    pub identifiant: String,
    pub nom: String,
    pub role: Role,
    pub reseau: String,
    pub coopec: String,
    pub agence: String,
}

struct Session {
    vue: SessionView,
    derniere_activite: Instant,
    verrouillee: bool,
    /// Session ouverte par un compte de la base centrale (`central.rs`) :
    /// son adresse technique, pour revérifier le mot de passe auprès du
    /// serveur au déverrouillage. `None` pour un compte local du poste.
    email_central: Option<String>,
}

struct Echecs {
    nombre: u32,
    bloque_jusqu_a: Option<Instant>,
}

pub struct AuthState {
    connection: Mutex<Connection>,
    session: Mutex<Option<Session>>,
    echecs: Mutex<HashMap<String, Echecs>>,
}

const ERREUR_IDENTIFIANTS: &str = "Identifiant ou mot de passe incorrect";
const ERREUR_SANS_SESSION: &str = "Session expirée : reconnectez-vous";
const ERREUR_VERROUILLEE: &str = "Session verrouillée : saisissez votre mot de passe";

impl AuthState {
    pub fn open(path: &Path, donnees_demo: bool) -> Result<Self, String> {
        let connection = crate::base::ouvrir(path).map_err(db_error)?;
        Self::initialiser(connection, donnees_demo)
    }

    #[cfg(test)]
    fn in_memory(donnees_demo: bool) -> Result<Self, String> {
        Self::initialiser(Connection::open_in_memory().map_err(db_error)?, donnees_demo)
    }

    fn initialiser(connection: Connection, donnees_demo: bool) -> Result<Self, String> {
        connection.execute_batch(SCHEMA).map_err(db_error)?;
        ajouter_colonnes_rattachement(&connection)?;
        admettre_superadmin(&connection)?;
        if !donnees_demo {
            // Comptes de démonstration d'une version précédente (mot de
            // passe « demo ») : supprimés, ils ne doivent plus ouvrir de
            // session sur un poste réel.
            for (identifiant, _, _) in COMPTES_DEMO {
                connection
                    .execute("DELETE FROM comptes WHERE identifiant = ?1", params![identifiant])
                    .map_err(db_error)?;
            }
        }
        if donnees_demo {
            for (identifiant, nom, role) in COMPTES_DEMO {
                let existe: bool = connection
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM comptes WHERE identifiant = ?1)",
                        params![identifiant],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                // Le hachage est volontairement coûteux : on ne le refait pas
                // à chaque démarrage pour un compte déjà présent.
                if !existe {
                    inserer_compte(&connection, identifiant, nom, role, RATTACHEMENT_DEMO, MOT_DE_PASSE_DEMO)?;
                }
            }
            // Comptes de démo créés avant l'ajout du rattachement.
            connection
                .execute(
                    "UPDATE comptes SET reseau = ?1, coopec = ?2, agence = ?3
                     WHERE identifiant IN (?4, ?5) AND agence = ''",
                    params![
                        RATTACHEMENT_DEMO.reseau, RATTACHEMENT_DEMO.coopec, RATTACHEMENT_DEMO.agence,
                        COMPTES_DEMO[0].0, COMPTES_DEMO[1].0
                    ],
                )
                .map_err(db_error)?;
        }
        Ok(Self {
            connection: Mutex::new(connection),
            session: Mutex::new(None),
            echecs: Mutex::new(HashMap::new()),
        })
    }

    pub fn se_connecter(&self, identifiant: &str, mot_de_passe: &str) -> Result<SessionView, String> {
        let identifiant = identifiant.trim().to_lowercase();
        self.verifier_mot_de_passe(&identifiant, mot_de_passe)?;
        let vue = self.lire_compte(&identifiant)?.ok_or(ERREUR_IDENTIFIANTS)?.0;
        *self.session.lock().map_err(lock_error)? = Some(Session {
            vue: vue.clone(),
            derniere_activite: Instant::now(),
            verrouillee: false,
            email_central: None,
        });
        Ok(vue)
    }

    /// Ouvre la session d'un compte de la base centrale, une fois son mot de
    /// passe ET son code à 6 chiffres vérifiés par le serveur
    /// (`central::CentralState::valider_code`). À partir d'ici, la session se
    /// comporte exactement comme celle d'un compte local : mêmes rôles, même
    /// point de contrôle [`AuthState::exiger`], même verrouillage.
    pub fn ouvrir_session_centrale(&self, vue: SessionView, email: String) -> Result<SessionView, String> {
        *self.session.lock().map_err(lock_error)? = Some(Session {
            vue: vue.clone(),
            derniere_activite: Instant::now(),
            verrouillee: false,
            email_central: Some(email),
        });
        Ok(vue)
    }

    /// Le mot de passe vient d'être changé : la session est utilisable.
    pub fn mot_de_passe_change(&self) -> Result<(), String> {
        if let Some(session) = self.session.lock().map_err(lock_error)?.as_mut() {
            session.vue.changer_mot_de_passe = false;
        }
        Ok(())
    }

    /// Adresse technique de la session si elle vient de la base centrale.
    pub fn email_session_centrale(&self) -> Result<Option<String>, String> {
        let mut garde = self.session.lock().map_err(lock_error)?;
        expirer_si_inactive(&mut garde);
        Ok(garde.as_ref().and_then(|s| s.email_central.clone()))
    }

    /// Lève le verrou d'une session centrale dont le mot de passe vient
    /// d'être revérifié par le serveur. Réservé à ce cas : une session locale
    /// passe par [`AuthState::deverrouiller`], qui vérifie l'empreinte.
    pub fn lever_verrou_central(&self) -> Result<SessionView, String> {
        let mut garde = self.session.lock().map_err(lock_error)?;
        expirer_si_inactive(&mut garde);
        let session = garde.as_mut().ok_or(ERREUR_SANS_SESSION)?;
        if session.email_central.is_none() {
            return Err("Session locale : le mot de passe doit être vérifié sur ce poste".to_string());
        }
        session.verrouillee = false;
        session.derniere_activite = Instant::now();
        Ok(session.vue.clone())
    }

    pub fn se_deconnecter(&self) -> Result<(), String> {
        *self.session.lock().map_err(lock_error)? = None;
        Ok(())
    }

    /// Session ouverte, verrouillée ou non. Permet au frontend de se
    /// resynchroniser au démarrage au lieu de croire son propre stockage.
    pub fn session_courante(&self) -> Result<Option<SessionView>, String> {
        let mut garde = self.session.lock().map_err(lock_error)?;
        expirer_si_inactive(&mut garde);
        Ok(garde.as_ref().map(|session| session.vue.clone()))
    }

    pub fn verrouiller(&self) -> Result<(), String> {
        if let Some(session) = self.session.lock().map_err(lock_error)?.as_mut() {
            session.verrouillee = true;
        }
        Ok(())
    }

    pub fn deverrouiller(&self, mot_de_passe: &str) -> Result<SessionView, String> {
        let identifiant = {
            let mut garde = self.session.lock().map_err(lock_error)?;
            expirer_si_inactive(&mut garde);
            let session = garde.as_ref().ok_or(ERREUR_SANS_SESSION)?;
            if session.email_central.is_some() {
                return Err("Session de la base centrale : le mot de passe est vérifié par le serveur".to_string());
            }
            session.vue.identifiant.clone()
        };
        // Vérification hors du verrou de session : le hachage prend du temps.
        self.verifier_mot_de_passe(&identifiant, mot_de_passe)?;
        let mut garde = self.session.lock().map_err(lock_error)?;
        let session = garde.as_mut().ok_or(ERREUR_SANS_SESSION)?;
        session.verrouillee = false;
        session.derniere_activite = Instant::now();
        Ok(session.vue.clone())
    }

    /// Point de contrôle unique des commandes : renvoie l'agent connecté si
    /// la session est ouverte, non verrouillée, et si son rôle figure parmi
    /// `roles`. Toute autre situation est une erreur.
    pub fn exiger(&self, roles: &[Role]) -> Result<Acteur, String> {
        self.controler(roles, true)
    }

    /// Même contrôle pour une actualisation automatique de l'écran : sans
    /// compter comme une activité de l'agent, sinon la session n'expirerait
    /// jamais tant qu'une liste est affichée.
    pub fn exiger_en_fond(&self) -> Result<Acteur, String> {
        self.controler(&[Role::Front, Role::Conformite], false)
    }

    pub fn lecture_en_fond(&self) -> Result<Acteur, String> {
        self.controler(&[Role::Front, Role::Conformite, Role::Superadmin], false)
    }

    fn controler(&self, roles: &[Role], activite: bool) -> Result<Acteur, String> {
        let mut garde = self.session.lock().map_err(lock_error)?;
        expirer_si_inactive(&mut garde);
        let session = garde.as_mut().ok_or(ERREUR_SANS_SESSION)?;
        if session.verrouillee {
            return Err(ERREUR_VERROUILLEE.to_string());
        }
        if session.vue.changer_mot_de_passe {
            return Err(REGLE_MOT_DE_PASSE.to_string());
        }
        if !roles.contains(&session.vue.role) {
            return Err("Action non autorisée pour votre rôle".to_string());
        }
        if activite {
            session.derniere_activite = Instant::now();
        }
        let vue = &session.vue;
        Ok(Acteur {
            identifiant: vue.identifiant.clone(),
            nom: vue.nom.clone(),
            role: vue.role,
            reseau: vue.reseau.clone(),
            coopec: vue.coopec.clone(),
            agence: vue.agence.clone(),
        })
    }

    pub fn exiger_conformite(&self) -> Result<Acteur, String> {
        self.exiger(&[Role::Conformite])
    }

    /// Agents qui traitent des dossiers : le superadmin en est exclu.
    pub fn exiger_agent(&self) -> Result<Acteur, String> {
        self.exiger(&[Role::Front, Role::Conformite])
    }

    /// Lecture du journal des actions.
    pub fn exiger_superadmin(&self) -> Result<Acteur, String> {
        self.exiger(&[Role::Superadmin])
    }

    /// Toute session ouverte. À réserver à ce qui ne montre aucune donnée de
    /// client : connexion, verrouillage, état des listes.
    pub fn exiger_connecte(&self) -> Result<Acteur, String> {
        self.exiger(&[Role::Front, Role::Conformite, Role::Superadmin])
    }

    pub fn comptes_existent(&self) -> Result<bool, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        connection
            .query_row("SELECT EXISTS(SELECT 1 FROM comptes)", [], |row| row.get(0))
            .map_err(db_error)
    }

    /// Installation sans données de démo : la base de comptes est vide et
    /// personne ne peut se connecter. Cette commande crée le premier administrateur
    /// local, et seulement tant qu'aucun compte n'existe.
    pub fn creer_premier_compte(
        &self,
        identifiant: &str,
        nom: &str,
        rattachement: Rattachement<'_>,
        mot_de_passe: &str,
    ) -> Result<SessionView, String> {
        let identifiant = identifiant.trim().to_lowercase();
        let nom = nom.trim();
        let rattachement = Rattachement {
            reseau: rattachement.reseau.trim(),
            coopec: rattachement.coopec.trim(),
            agence: rattachement.agence.trim(),
        };
        if identifiant.is_empty() || nom.is_empty() {
            return Err("Identifiant et nom sont obligatoires".to_string());
        }
        if rattachement.reseau.is_empty() || rattachement.coopec.is_empty() || rattachement.agence.is_empty() {
            return Err("Réseau, Coopec et agence sont obligatoires".to_string());
        }
        if mot_de_passe.trim().chars().count() < LONGUEUR_MIN_MOT_DE_PASSE {
            return Err(format!(
                "Le mot de passe doit compter au moins {LONGUEUR_MIN_MOT_DE_PASSE} caractères"
            ));
        }
        if !mot_de_passe_conforme(mot_de_passe) {
            return Err(REGLE_MOT_DE_PASSE.to_string());
        }
        {
            let mut garde = self.connection.lock().map_err(lock_error)?;
            let connection = garde.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(db_error)?;
            let deja: bool = connection
                .query_row("SELECT EXISTS(SELECT 1 FROM comptes)", [], |row| row.get(0))
                .map_err(db_error)?;
            if deja {
                return Err("Un compte existe déjà sur ce poste".to_string());
            }
            inserer_compte(&connection, &identifiant, nom, Role::Superadmin, rattachement, mot_de_passe)?;
            connection.commit().map_err(db_error)?;
        }
        self.se_connecter(&identifiant, mot_de_passe)
    }

    pub fn creer_agent_local(&self, identifiant: &str, nom: &str, secret: &str) -> Result<(), String> {
        let admin = self.exiger_superadmin()?;
        if self.email_session_centrale()?.is_some() {
            return Err("Un administrateur local est requis.".into());
        }
        let id = identifiant.trim().to_lowercase();
        if id.is_empty() || nom.trim().is_empty() || secret.trim().chars().count() < LONGUEUR_MIN_MOT_DE_PASSE {
            return Err("Identifiant, nom et mot de passe de 12 caractères minimum requis.".into());
        }
        if !mot_de_passe_conforme(secret) {
            return Err(REGLE_MOT_DE_PASSE.to_string());
        }
        let connexion = self.connection.lock().map_err(lock_error)?;
        inserer_compte(&connexion, &id, nom.trim(), Role::Conformite,
            Rattachement { reseau: &admin.reseau, coopec: &admin.coopec, agence: &admin.agence }, secret)
    }

    fn lire_compte(&self, identifiant: &str) -> Result<Option<(SessionView, String)>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        type Ligne = (String, String, String, String, String, String);
        let ligne: Option<Ligne> = connection
            .query_row(
                "SELECT nom, role, empreinte, reseau, coopec, agence
                 FROM comptes WHERE identifiant = ?1 AND actif = 1",
                params![identifiant],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)),
            )
            .optional()
            .map_err(db_error)?;
        ligne
            .map(|(nom, role, empreinte, reseau, coopec, agence)| {
                Ok((
                    SessionView {
                        identifiant: identifiant.to_string(),
                        nom,
                        role: Role::depuis_base(&role)?,
                        reseau,
                        coopec,
                        agence,
                        centrale: false,
                        avertissement: None,
                        changer_mot_de_passe: false,
                    },
                    empreinte,
                ))
            })
            .transpose()
    }

    fn verifier_mot_de_passe(&self, identifiant: &str, mot_de_passe: &str) -> Result<(), String> {
        {
            let echecs = self.echecs.lock().map_err(lock_error)?;
            if let Some(Echecs { bloque_jusqu_a: Some(fin), .. }) = echecs.get(identifiant) {
                if Instant::now() < *fin {
                    return Err("Trop de tentatives : réessayez dans une minute".to_string());
                }
            }
        }
        let valide = match self.lire_compte(identifiant)? {
            Some((_, empreinte)) => verifier_empreinte(&empreinte, mot_de_passe),
            // Même coût qu'un vrai compte : la durée de réponse ne révèle
            // pas si l'identifiant existe.
            None => {
                let _ = calculer_empreinte(mot_de_passe);
                false
            }
        };
        let mut echecs = self.echecs.lock().map_err(lock_error)?;
        if valide {
            echecs.remove(identifiant);
            return Ok(());
        }
        let entree = echecs
            .entry(identifiant.to_string())
            .or_insert(Echecs { nombre: 0, bloque_jusqu_a: None });
        if entree.bloque_jusqu_a.is_some_and(|fin| Instant::now() >= fin) {
            *entree = Echecs { nombre: 0, bloque_jusqu_a: None };
        }
        entree.nombre += 1;
        if entree.nombre >= ECHECS_AVANT_BLOCAGE {
            entree.bloque_jusqu_a = Some(Instant::now() + DUREE_BLOCAGE);
        }
        Err(ERREUR_IDENTIFIANTS.to_string())
    }
}

/// Une session verrouillée n'expire pas : le verrou refuse déjà toute
/// commande, et seul le bon mot de passe le lève. L'expiration ne sert que si
/// l'écran ne s'est pas verrouillé. Sans cela, un agent absent plus de
/// trente minutes restait bloqué devant l'écran verrouillé : même le bon mot
/// de passe répondait « Session expirée ».
fn expirer_si_inactive(session: &mut Option<Session>) {
    if session.as_ref().is_some_and(|s| !s.verrouillee && s.derniere_activite.elapsed() > EXPIRATION_INACTIVITE) {
        *session = None;
    }
}

fn inserer_compte(
    connection: &Connection,
    identifiant: &str,
    nom: &str,
    role: Role,
    rattachement: Rattachement<'_>,
    mot_de_passe: &str,
) -> Result<(), String> {
    connection
        .execute(
            "INSERT INTO comptes (identifiant, nom, role, empreinte, reseau, coopec, agence)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                identifiant, nom, role.code(), calculer_empreinte(mot_de_passe)?,
                rattachement.reseau, rattachement.coopec, rattachement.agence
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

/// Idempotent : n'ajoute que les colonnes absentes, ce qui migre une base
/// créée par la seule migration 014 sans toucher aux comptes existants.
fn ajouter_colonnes_rattachement(connection: &Connection) -> Result<(), String> {
    let existantes = crate::schema_version::colonnes(connection, "comptes")?;
    for colonne in COLONNES_RATTACHEMENT {
        if !existantes.iter().any(|existante| existante == colonne) {
            connection
                .execute_batch(&format!("ALTER TABLE comptes ADD COLUMN {colonne} TEXT NOT NULL DEFAULT ''"))
                .map_err(db_error)?;
        }
    }
    Ok(())
}

/// Les bases créées avant le rôle superadmin le refusent par une contrainte,
/// que SQLite ne sait pas modifier : la table est recopiée, comptes compris.
fn admettre_superadmin(connection: &Connection) -> Result<(), String> {
    let definition: String = connection
        .query_row("SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'comptes'", [], |row| row.get(0))
        .map_err(db_error)?;
    if definition.contains("'superadmin'") {
        return Ok(());
    }
    let nouvelle = definition.replace("'conformite')", "'conformite', 'superadmin')");
    if nouvelle == definition {
        return Err("Base des comptes : contrainte de rôle inattendue".to_string());
    }
    let transaction = connection.unchecked_transaction().map_err(db_error)?;
    transaction
        .execute_batch(&format!(
            "ALTER TABLE comptes RENAME TO comptes_anciens;
             {nouvelle};
             INSERT INTO comptes SELECT * FROM comptes_anciens;
             DROP TABLE comptes_anciens;"
        ))
        .map_err(db_error)?;
    transaction.commit().map_err(db_error)
}

pub(crate) fn calculer_empreinte(mot_de_passe: &str) -> Result<String, String> {
    let mut sel = [0u8; LONGUEUR_SEL];
    SystemRandom::new()
        .fill(&mut sel)
        .map_err(|_| "Générateur aléatoire indisponible".to_string())?;
    let mut empreinte = [0u8; LONGUEUR_EMPREINTE];
    pbkdf2::derive(ALGORITHME, iterations(ITERATIONS), &sel, mot_de_passe.as_bytes(), &mut empreinte);
    Ok(format!(
        "pbkdf2-sha256${ITERATIONS}${}${}",
        BASE64.encode(sel),
        BASE64.encode(empreinte)
    ))
}

/// Comparaison en temps constant (assurée par `ring`). Une empreinte mal
/// formée ne valide jamais.
pub(crate) fn verifier_empreinte(stockee: &str, mot_de_passe: &str) -> bool {
    let morceaux: Vec<&str> = stockee.split('$').collect();
    let [schema, nombre, sel, empreinte] = morceaux.as_slice() else {
        return false;
    };
    if *schema != "pbkdf2-sha256" {
        return false;
    }
    let (Ok(nombre), Ok(sel), Ok(empreinte)) =
        (nombre.parse::<u32>(), BASE64.decode(sel), BASE64.decode(empreinte))
    else {
        return false;
    };
    if nombre == 0 {
        return false;
    }
    pbkdf2::verify(ALGORITHME, iterations(nombre), &sel, mot_de_passe.as_bytes(), &empreinte).is_ok()
}

fn iterations(nombre: u32) -> NonZeroU32 {
    NonZeroU32::new(nombre).unwrap_or(NonZeroU32::MIN)
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Base des comptes : {error}")
}

fn lock_error<T>(_: T) -> String {
    "Le module d'authentification est indisponible".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rattachement_test() -> Rattachement<'static> {
        Rattachement { reseau: "Réseau test", coopec: "Coopec test", agence: "Agence test" }
    }

    #[test]
    fn lacteur_porte_le_rattachement_de_son_compte() {
        let etat = etat_demo();
        etat.se_connecter("conformite.dantokpa", "demo").unwrap();
        let acteur = etat.exiger_conformite().unwrap();
        assert_eq!(acteur.reseau, RATTACHEMENT_DEMO.reseau);
        assert_eq!(acteur.coopec, RATTACHEMENT_DEMO.coopec);
        assert_eq!(acteur.agence, RATTACHEMENT_DEMO.agence);
    }

    #[test]
    fn une_base_creee_avant_le_rattachement_est_migree_sans_perdre_ses_comptes() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(SCHEMA).unwrap();
        connection
            .execute(
                "INSERT INTO comptes (identifiant, nom, role, empreinte) VALUES (?1, ?2, 'conformite', ?3)",
                params!["conformite.dantokpa", "KOSSOU A.", calculer_empreinte("demo").unwrap()],
            )
            .unwrap();
        let etat = AuthState::initialiser(connection, true).unwrap();
        let session = etat.se_connecter("conformite.dantokpa", "demo").unwrap();
        assert_eq!(session.agence, RATTACHEMENT_DEMO.agence);
    }

    fn etat_demo() -> AuthState {
        AuthState::in_memory(true).expect("base des comptes en mémoire")
    }

    #[test]
    fn le_mot_de_passe_nest_jamais_stocke_en_clair() {
        let etat = etat_demo();
        let connection = etat.connection.lock().unwrap();
        let empreinte: String = connection
            .query_row("SELECT empreinte FROM comptes WHERE identifiant = 'conformite.dantokpa'", [], |r| r.get(0))
            .unwrap();
        assert!(empreinte.starts_with("pbkdf2-sha256$600000$"));
        assert!(!empreinte.contains(MOT_DE_PASSE_DEMO));
    }

    #[test]
    fn la_connexion_renvoie_le_role_lu_en_base() {
        let etat = etat_demo();
        let session = etat.se_connecter(" Conformite.Dantokpa ", "demo").expect("connexion");
        assert_eq!(session.role, Role::Conformite);
        assert_eq!(session.nom, "KOSSOU A.");
    }

    #[test]
    fn un_mauvais_mot_de_passe_ou_un_compte_inconnu_sont_refuses_pareil() {
        let etat = etat_demo();
        let mauvais = etat.se_connecter("conformite.dantokpa", "faux").unwrap_err();
        let inconnu = etat.se_connecter("personne", "demo").unwrap_err();
        assert_eq!(mauvais, inconnu);
        assert!(etat.exiger_connecte().is_err());
    }

    #[test]
    fn sans_session_toute_commande_est_refusee() {
        let etat = etat_demo();
        assert_eq!(etat.exiger_conformite().unwrap_err(), ERREUR_SANS_SESSION);
    }

    #[test]
    fn le_front_officer_ne_peut_pas_agir_comme_la_conformite() {
        let etat = etat_demo();
        etat.se_connecter("front.dantokpa", "demo").unwrap();
        assert!(etat.exiger_connecte().is_ok());
        assert!(etat.exiger_conformite().is_err());
    }

    #[test]
    fn le_superadmin_lit_le_journal_et_rien_dautre() {
        let etat = etat_demo();
        etat.se_connecter("superadmin.dantokpa", "demo").unwrap();
        assert!(etat.exiger_superadmin().is_ok());
        assert!(etat.exiger_connecte().is_ok());
        assert!(etat.exiger_conformite().is_err());
        assert!(etat.exiger_agent().is_err());
        assert!(etat.exiger_en_fond().is_err());
        for autre in ["conformite.dantokpa", "front.dantokpa"] {
            etat.se_connecter(autre, "demo").unwrap();
            assert!(etat.exiger_superadmin().is_err(), "{autre}");
        }
    }

    #[test]
    fn une_base_creee_avant_le_superadmin_est_migree_une_seule_fois() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(&SCHEMA.replace(", 'superadmin'", "")).unwrap();
        connection
            .execute(
                "INSERT INTO comptes (identifiant, nom, role, empreinte) VALUES ('agent', 'AGENT', 'conformite', ?1)",
                params![calculer_empreinte("secret").unwrap()],
            )
            .unwrap();
        let etat = AuthState::initialiser(connection, true).unwrap();
        assert!(etat.se_connecter("agent", "secret").is_ok());
        assert_eq!(etat.se_connecter("superadmin.dantokpa", "demo").unwrap().role, Role::Superadmin);
        let connection = etat.connection.into_inner().unwrap();
        assert!(AuthState::initialiser(connection, true).unwrap().se_connecter("agent", "secret").is_ok());
    }

    #[test]
    fn lacteur_trace_est_celui_de_la_session() {
        let etat = etat_demo();
        etat.se_connecter("conformite.dantokpa", "demo").unwrap();
        let acteur = etat.exiger_conformite().unwrap();
        assert_eq!(acteur.nom, "KOSSOU A.");
        assert_eq!(acteur.role, Role::Conformite);
    }

    #[test]
    fn une_session_verrouillee_bloque_les_commandes_jusquau_bon_mot_de_passe() {
        let etat = etat_demo();
        etat.se_connecter("conformite.dantokpa", "demo").unwrap();
        etat.verrouiller().unwrap();
        assert_eq!(etat.exiger_conformite().unwrap_err(), ERREUR_VERROUILLEE);
        assert!(etat.deverrouiller("faux").is_err());
        assert!(etat.exiger_conformite().is_err());
        etat.deverrouiller("demo").unwrap();
        assert!(etat.exiger_conformite().is_ok());
    }

    #[test]
    fn une_session_verrouillee_se_deverrouille_meme_apres_une_longue_absence() {
        let etat = etat_demo();
        etat.se_connecter("conformite.dantokpa", "demo").unwrap();
        etat.verrouiller().unwrap();
        let il_y_a_une_heure = Instant::now().checked_sub(Duration::from_secs(60 * 60)).unwrap();
        etat.session.lock().unwrap().as_mut().unwrap().derniere_activite = il_y_a_une_heure;
        assert!(etat.session_courante().unwrap().is_some());
        etat.deverrouiller("demo").unwrap();
        assert!(etat.exiger_conformite().is_ok());
    }

    #[test]
    fn une_session_ouverte_non_verrouillee_expire_apres_trente_minutes() {
        let etat = etat_demo();
        etat.se_connecter("conformite.dantokpa", "demo").unwrap();
        let il_y_a_une_heure = Instant::now().checked_sub(Duration::from_secs(60 * 60)).unwrap();
        etat.session.lock().unwrap().as_mut().unwrap().derniere_activite = il_y_a_une_heure;
        assert!(etat.session_courante().unwrap().is_none());
    }

    #[test]
    fn la_deconnexion_ferme_la_session() {
        let etat = etat_demo();
        etat.se_connecter("conformite.dantokpa", "demo").unwrap();
        etat.se_deconnecter().unwrap();
        assert!(etat.session_courante().unwrap().is_none());
        assert!(etat.exiger_conformite().is_err());
    }

    #[test]
    fn cinq_echecs_bloquent_le_compte_meme_avec_le_bon_mot_de_passe() {
        let etat = etat_demo();
        for _ in 0..ECHECS_AVANT_BLOCAGE {
            assert!(etat.se_connecter("conformite.dantokpa", "faux").is_err());
        }
        let erreur = etat.se_connecter("conformite.dantokpa", "demo").unwrap_err();
        assert!(erreur.contains("Trop de tentatives"), "{erreur}");
    }

    #[test]
    fn sans_demo_aucun_compte_puis_un_seul_premier_compte() {
        let etat = AuthState::in_memory(false).unwrap();
        assert!(!etat.comptes_existent().unwrap());
        assert!(etat.se_connecter("conformite.dantokpa", "demo").is_err());
        assert!(etat.creer_premier_compte("agent", "AGENT Test", rattachement_test(), "court").is_err());
        assert!(etat
            .creer_premier_compte("agent", "AGENT Test", Rattachement { reseau: "", coopec: "C", agence: "A" }, "un mot de passe long")
            .is_err());
        let session = etat
            .creer_premier_compte("Agent", "AGENT Test", rattachement_test(), "Un mot de passe long 1")
            .expect("premier compte");
        assert_eq!(session.agence, "Agence test");
        assert_eq!(session.identifiant, "agent");
        assert_eq!(session.role, Role::Superadmin);
        assert!(etat.exiger_conformite().is_err());
        assert!(etat.creer_agent_local("conf", "Agent", "court").is_err());
        assert!(etat.creer_agent_local("conf", "Agent", "mot de passe long").is_err());
        etat.creer_agent_local("conf", "Agent", "Mot de passe long 2").unwrap();
        assert!(etat.comptes_existent().unwrap());
        assert!(etat
            .creer_premier_compte("autre", "AUTRE", rattachement_test(), "un autre mot de passe")
            .is_err());
    }

    #[test]
    fn regles_du_mot_de_passe() {
        assert!(mot_de_passe_conforme("Vigie#2026"));
        assert!(!mot_de_passe_conforme("Vig#2026".get(..7).unwrap()));
        assert!(!mot_de_passe_conforme("vigie#2026"));
        assert!(!mot_de_passe_conforme("VIGIE#2026"));
        assert!(!mot_de_passe_conforme("Vigie2026"));
        assert!(!mot_de_passe_conforme("Vigie#coop"));
    }

    fn vue_centrale(role: Role) -> SessionView {
        SessionView {
            identifiant: "thibaut".into(),
            nom: "TCHINHOUN Thibaut".into(),
            role,
            reseau: "Réseau".into(),
            coopec: "Coopec".into(),
            agence: "Agence".into(),
            centrale: true,
            avertissement: None,
            changer_mot_de_passe: false,
        }
    }

    #[test]
    fn une_session_centrale_passe_par_le_meme_controle_des_roles() {
        let etat = AuthState::in_memory(false).unwrap();
        etat.ouvrir_session_centrale(vue_centrale(Role::Front), "thibaut@vigiecoop.test".into()).unwrap();
        assert!(etat.exiger_connecte().is_ok());
        assert!(etat.exiger_conformite().is_err());
        assert_eq!(etat.email_session_centrale().unwrap().as_deref(), Some("thibaut@vigiecoop.test"));
        etat.se_deconnecter().unwrap();
        assert!(etat.exiger_connecte().is_err());
    }

    #[test]
    fn une_session_centrale_verrouillee_ne_se_leve_quapres_verification_serveur() {
        let etat = AuthState::in_memory(true).unwrap();
        etat.ouvrir_session_centrale(vue_centrale(Role::Conformite), "thibaut@vigiecoop.test".into()).unwrap();
        etat.verrouiller().unwrap();
        assert_eq!(etat.exiger_conformite().unwrap_err(), ERREUR_VERROUILLEE);
        // Le mot de passe local ne s'applique pas à une session centrale.
        assert!(etat.deverrouiller("demo").is_err());
        assert!(etat.exiger_conformite().is_err());
        etat.lever_verrou_central().unwrap();
        assert!(etat.exiger_conformite().is_ok());
    }

    #[test]
    fn une_session_locale_ne_peut_pas_etre_levee_comme_une_session_centrale() {
        let etat = etat_demo();
        etat.se_connecter("conformite.dantokpa", "demo").unwrap();
        etat.verrouiller().unwrap();
        assert!(etat.lever_verrou_central().is_err());
        assert!(etat.exiger_conformite().is_err());
        assert!(etat.email_session_centrale().unwrap().is_none());
    }

    #[test]
    fn une_empreinte_mal_formee_ne_valide_jamais() {
        for stockee in ["", "demo", "pbkdf2-sha256$0$AAAA$AAAA", "md5$1$AAAA$AAAA", "pbkdf2-sha256$x$y$z"] {
            assert!(!verifier_empreinte(stockee, "demo"), "{stockee:?}");
        }
    }
}
