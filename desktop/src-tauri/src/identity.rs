use crate::watchlist_onu::ResultatImportOnu;
use chrono::{NaiveDateTime, Utc};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

// Module identité : deux moteurs qui partagent la même mécanique de
// comparaison (blocage puis confrontation champ par champ pondérée), au
// service de deux écrans déjà conçus côté desktop (REFERENCE_CODAGE.md §2.4
// et §3, CHECKLIST_AGENT_CONFORMITE.md écrans 15 et 16) :
//
//   - `sanctions_matches`      : un client face à une entrée de liste PPE/sanctions.
//   - `identity_reconciliations` : deux dossiers clients d'une même Coopec qui
//     pourraient être la même personne inscrite deux fois.
//
// Le système ne fusionne et n'écarte jamais seul : il ne fait que produire un
// dossier de comparaison explicable (chaque champ, chaque distance) et le
// soumettre à l'agent de conformité. Une fois une décision prise, la ligne
// est gelée : une nouvelle détection ne l'écrase plus (article 23, dix ans de
// conservation).

const SCHEMA: &str = include_str!("../migrations/004_identity_matching_schema.sql");
const DEMO_SEED: &str = include_str!("../migrations/005_identity_matching_seed.sql");
const WATCHLIST_SCHEMA: &str = include_str!("../migrations/008_watchlist_uemoa_schema.sql");

/// Seuil de similarité Jaro-Winkler au-dessus duquel deux valeurs textuelles
/// distinctes sont jugées « proches » plutôt que « différentes ».
const SEUIL_PROCHE_NOM: f64 = 0.85;
const SEUIL_PROCHE_TEXTE: f64 = 0.85;
/// Identifiants courts (téléphone, numéro de pièce) : une différence d'un
/// seul caractère est traitée comme une erreur de saisie probable, pas comme
/// une valeur différente.
const SEUIL_PROCHE_IDENTIFIANT: f64 = 0.90;

/// En dessous de ce score combiné, le cas n'est même pas remonté à l'agent :
/// le doute est trop faible pour mériter son temps.
const SEUIL_SIGNALEMENT: f64 = 0.35;

/// Échelle de la fonction logistique qui convertit la somme des poids en un
/// indice de rapprochement non calibré. Ce nombre n'est pas une probabilité
/// d'identité et ne peut jamais confirmer seul une correspondance. Quelques accords forts
/// (identifiant stable + date de naissance) suffisent à approcher 1,0 sans
/// qu'un seul accord faible (ex. nationalité) y suffise seul.
const ECHELLE_SCORE: f64 = 4.0;

fn logistique(score_brut: f64) -> f64 {
    1.0 / (1.0 + (-score_brut / ECHELLE_SCORE).exp())
}

// --- Normalisation et distances ---------------------------------------------

pub(crate) fn depouiller_accents(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ÿ' => 'y',
        'À' | 'Â' | 'Ä' | 'Á' => 'A',
        'Ç' => 'C',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Î' | 'Ï' => 'I',
        'Ô' | 'Ö' => 'O',
        'Ù' | 'Û' | 'Ü' => 'U',
        autre => autre,
    }
}

/// Nom normalisé pour comparaison : majuscules, sans accents, espaces
/// multiples réduits à un seul. Ne sert qu'au calcul de similarité ; les
/// valeurs d'origine restent affichées à l'agent.
fn normaliser(valeur: &str) -> String {
    let sans_accents: String = valeur.chars().map(depouiller_accents).collect();
    sans_accents
        .to_uppercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn jaro_winkler(a: &str, b: &str) -> f64 {
    strsim::jaro_winkler(a, b)
}

fn levenshtein(a: &str, b: &str) -> u32 {
    strsim::levenshtein(a, b) as u32
}

// --- Rapprochement de noms, multi-composants ---------------------------------
//
// Un Jaro-Winkler sur la chaîne complète a un défaut documenté (audit du
// 18/09/2026 sur le prototype `IdentificationPPE_Sanction/`, confirmé ici) :
// il produit un score non négligeable entre deux noms qui n'ont rien en
// commun, et surtout entre deux personnes qui ne partagent qu'un patronyme —
// très fréquent au Bénin, où plusieurs familles non apparentées portent le
// même nom. « SOGLO Pierre » et « SOGLO Bernadette » obtiennent ~0,80 en
// comparaison brute alors qu'il s'agit de deux personnes distinctes.
//
// La correction : découper chaque nom en composants (insensible à l'ordre,
// « KOFFI Jean » = « Jean KOFFI »), chercher l'appariement qui maximise la
// somme des similarités, et exiger que le composant le moins bien apparié
// (`score_min`) franchisse lui aussi le seuil. Un vrai rapprochement doit
// faire concorder TOUS les composants du nom le plus court, pas seulement la
// moyenne. C'est `score_min`, pas `score_global`, qui sert de garde-fou.

const MAX_COMPOSANTS_NOM: usize = 6;

/// Digrammes fon/yoruba fréquents sur les formulaires béninois : une même
/// personne s'y retrouve orthographiée « Houngbédji », « Hungbedji » ou
/// « Hounbedji ». Sert uniquement au rapprochement de noms de personnes,
/// jamais aux autres champs texte (nationalité, lieu, adresse), où réduire
/// ces digrammes réduirait la capacité distinctive sans raison légale.
fn normaliser_nom_phonetique(nom: &str) -> String {
    let sans_accents: String = nom.chars().map(depouiller_accents).collect();
    let mut t: String = sans_accents
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase())
        .collect();
    t = t.replace("ou", "u");
    t = t.replace("dj", "j");
    t = t.replace("ph", "f");
    t = t.replace("gb", "b");
    t = t.replace("kp", "p");
    if let Some(reste) = t.strip_prefix('h') {
        t = reste.to_string();
    }
    let mut simplifie = String::with_capacity(t.len());
    for c in t.chars() {
        if !simplifie.ends_with(c) {
            simplifie.push(c);
        }
    }
    simplifie
}

fn composants_nom_phonetique(nom_complet: &str) -> Vec<String> {
    nom_complet
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(normaliser_nom_phonetique)
        .filter(|s| !s.is_empty())
        .collect()
}

/// k-permutations de `items` (arrangements ordonnés de longueur `k`, sans
/// répétition). `items` compte au plus [`MAX_COMPOSANTS_NOM`] éléments, donc
/// au plus 6! = 720 arrangements : énumération exhaustive acceptable ici,
/// pas de raison d'introduire un algorithme d'appariement plus complexe.
fn k_permutations<T: Clone>(items: &[T], k: usize) -> Vec<Vec<T>> {
    if k == 0 {
        return vec![Vec::new()];
    }
    let mut resultat = Vec::new();
    for i in 0..items.len() {
        let mut reste = items.to_vec();
        let element = reste.remove(i);
        for mut arrangement in k_permutations(&reste, k - 1) {
            arrangement.insert(0, element.clone());
            resultat.push(arrangement);
        }
    }
    resultat
}

/// Rapproche deux noms complets, insensible à l'ordre des composants.
/// Renvoie `(score_global, score_min)` : le score global est la somme de
/// l'appariement optimal normalisée par le nombre maximal de composants ; le
/// score minimal est la plus faible similarité de cet appariement, le
/// garde-fou décisif (voir note ci-dessus).
/// Similarité entre deux composants de nom, avec un cas particulier pour les
/// initiales (« A. » abrégé sur un second formulaire, courant quand la même
/// personne se réinscrit). Jaro-Winkler pénalise durement les chaînes d'une
/// seule lettre comparées à un mot entier alors qu'une initiale compatible
/// avec la première lettre du prénom déclaré ailleurs n'est pas un signe de
/// personne différente — seulement une preuve plus faible.
fn similarite_composant(x: &str, y: &str) -> f64 {
    if x.chars().count() == 1 || y.chars().count() == 1 {
        return if x.chars().next() == y.chars().next() {
            1.0
        } else {
            0.0
        };
    }
    jaro_winkler(x, y)
}

pub(crate) fn rapprocher_noms(nom_a: &str, nom_b: &str) -> (f64, f64) {
    let a: Vec<String> = composants_nom_phonetique(nom_a)
        .into_iter()
        .take(MAX_COMPOSANTS_NOM)
        .collect();
    let b: Vec<String> = composants_nom_phonetique(nom_b)
        .into_iter()
        .take(MAX_COMPOSANTS_NOM)
        .collect();
    if a.is_empty() || b.is_empty() {
        return (0.0, 0.0);
    }
    let (court, long_) = if a.len() <= b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };

    let mut meilleur_total = -1.0f64;
    let mut minimum_associe = 0.0f64;
    for arrangement in k_permutations(long_, court.len()) {
        let similarites: Vec<f64> = court
            .iter()
            .zip(arrangement.iter())
            .map(|(x, y)| similarite_composant(x, y))
            .collect();
        let total: f64 = similarites.iter().sum();
        if total > meilleur_total {
            meilleur_total = total;
            minimum_associe = similarites.iter().cloned().fold(f64::INFINITY, f64::min);
        }
    }
    (
        meilleur_total / (a.len().max(b.len()) as f64),
        minimum_associe,
    )
}

// --- Confrontation champ par champ ------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Exact,
    Proche,
    Absent,
    Different,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampComparaison {
    pub libelle: String,
    pub valeur_a: String,
    pub valeur_b: String,
    pub verdict: Verdict,
    pub jaro_winkler: Option<f64>,
    pub levenshtein: Option<u32>,
}

struct PoidsChamp {
    accord_exact: f64,
    accord_proche: f64,
    desaccord: f64,
}

/// Compare deux valeurs textuelles optionnelles et retourne le champ prêt à
/// afficher ainsi que sa contribution au score combiné. `normaliser_affichage`
/// contrôle si la valeur montrée à l'agent est la forme normalisée (utile pour
/// « nom normalisé » lors d'un rapprochement) ou la valeur d'origine (listes
/// réglementaires, où la casse d'origine fait partie de la preuve).
#[allow(clippy::too_many_arguments)]
fn comparer_texte_pondere(
    libelle: &str,
    a: Option<&str>,
    b: Option<&str>,
    seuil_proche: f64,
    poids: &PoidsChamp,
    normaliser_affichage: bool,
) -> (ChampComparaison, f64) {
    let a = a.map(str::trim).filter(|s| !s.is_empty());
    let b = b.map(str::trim).filter(|s| !s.is_empty());

    match (a, b) {
        (None, _) | (_, None) => (
            ChampComparaison {
                libelle: libelle.to_string(),
                valeur_a: a.unwrap_or("Non renseigné").to_string(),
                valeur_b: b.unwrap_or("Non renseigné").to_string(),
                verdict: Verdict::Absent,
                jaro_winkler: None,
                levenshtein: None,
            },
            0.0,
        ),
        (Some(va), Some(vb)) => {
            let na = normaliser(va);
            let nb = normaliser(vb);
            let jw = jaro_winkler(&na, &nb);
            let lev = levenshtein(&na, &nb);
            let (verdict, contribution) = if na == nb {
                (Verdict::Exact, poids.accord_exact)
            } else if jw >= seuil_proche {
                (Verdict::Proche, poids.accord_proche)
            } else {
                (Verdict::Different, poids.desaccord)
            };
            let (affiche_a, affiche_b) = if normaliser_affichage {
                (na.to_lowercase(), nb.to_lowercase())
            } else {
                (va.to_string(), vb.to_string())
            };
            (
                ChampComparaison {
                    libelle: libelle.to_string(),
                    valeur_a: affiche_a,
                    valeur_b: affiche_b,
                    verdict,
                    jaro_winkler: Some(jw),
                    levenshtein: Some(lev),
                },
                contribution,
            )
        }
    }
}

/// Variante de [`comparer_texte_pondere`] spécifique aux noms de personnes :
/// utilise [`rapprocher_noms`] (multi-composants, insensible à l'ordre,
/// garde-fou sur le composant le plus faible) plutôt qu'un Jaro-Winkler sur
/// la chaîne complète. Voir la note en tête de la section « Rapprochement de
/// noms, multi-composants ».
fn comparer_noms_pondere(
    libelle: &str,
    a: Option<&str>,
    b: Option<&str>,
    poids: &PoidsChamp,
    normaliser_affichage: bool,
) -> (ChampComparaison, f64) {
    let a = a.map(str::trim).filter(|s| !s.is_empty());
    let b = b.map(str::trim).filter(|s| !s.is_empty());

    match (a, b) {
        (None, _) | (_, None) => (
            ChampComparaison {
                libelle: libelle.to_string(),
                valeur_a: a.unwrap_or("Non renseigné").to_string(),
                valeur_b: b.unwrap_or("Non renseigné").to_string(),
                verdict: Verdict::Absent,
                jaro_winkler: None,
                levenshtein: None,
            },
            0.0,
        ),
        (Some(va), Some(vb)) => {
            let (score_global, score_min) = rapprocher_noms(va, vb);
            let lev = levenshtein(&normaliser(va), &normaliser(vb));

            let mut composants_a = composants_nom_phonetique(va);
            composants_a.sort();
            let mut composants_b = composants_nom_phonetique(vb);
            composants_b.sort();

            let (verdict, contribution) = if composants_a == composants_b {
                (Verdict::Exact, poids.accord_exact)
            } else if score_min >= SEUIL_PROCHE_NOM {
                (Verdict::Proche, poids.accord_proche)
            } else {
                (Verdict::Different, poids.desaccord)
            };
            let (affiche_a, affiche_b) = if normaliser_affichage {
                (normaliser(va).to_lowercase(), normaliser(vb).to_lowercase())
            } else {
                (va.to_string(), vb.to_string())
            };
            (
                ChampComparaison {
                    libelle: libelle.to_string(),
                    valeur_a: affiche_a,
                    valeur_b: affiche_b,
                    verdict,
                    jaro_winkler: Some(score_global),
                    levenshtein: Some(lev),
                },
                contribution,
            )
        }
    }
}

/// Les dates n'ont pas de notion de « proche » : soit elles concordent, soit
/// l'écart est un fait à part entière (erreur de saisie ou personne
/// différente), jamais une variante orthographique.
fn comparer_date_pondere(
    libelle: &str,
    a: Option<&str>,
    b: Option<&str>,
    poids_accord: f64,
    poids_desaccord: f64,
) -> (ChampComparaison, f64) {
    let a = a.map(str::trim).filter(|s| !s.is_empty());
    let b = b.map(str::trim).filter(|s| !s.is_empty());

    match (a, b) {
        (None, _) | (_, None) => (
            ChampComparaison {
                libelle: libelle.to_string(),
                valeur_a: a.unwrap_or("Non renseigné").to_string(),
                valeur_b: b.unwrap_or("Non renseigné").to_string(),
                verdict: Verdict::Absent,
                jaro_winkler: None,
                levenshtein: None,
            },
            0.0,
        ),
        (Some(va), Some(vb)) => {
            let (verdict, contribution) = if va == vb {
                (Verdict::Exact, poids_accord)
            } else {
                (Verdict::Different, poids_desaccord)
            };
            (
                ChampComparaison {
                    libelle: libelle.to_string(),
                    valeur_a: va.to_string(),
                    valeur_b: vb.to_string(),
                    verdict,
                    jaro_winkler: None,
                    levenshtein: None,
                },
                contribution,
            )
        }
    }
}

// --- Enregistrements internes ------------------------------------------------

#[derive(Debug, Clone)]
struct ClientIdentity {
    id: String,
    coopec_id: String,
    nom: String,
    prenoms: String,
    date_naissance: Option<String>,
    lieu_naissance: Option<String>,
    nationalite: Option<String>,
    npi: Option<String>,
    numero_piece: Option<String>,
    telephone: Option<String>,
}

impl ClientIdentity {
    fn nom_complet(&self) -> String {
        format!("{} {}", self.nom, self.prenoms)
    }
}

#[derive(Debug, Clone)]
struct WatchlistEntry {
    id: String,
    nom_complet: String,
    alias: Option<String>,
    date_naissance: Option<String>,
    lieu_naissance: Option<String>,
    nationalite: Option<String>,
}

// --- Confrontations spécifiques ---------------------------------------------

/// Champs comparés entre un client et une entrée de liste réglementaire
/// (REFERENCE_CODAGE.md §2.4, restreint aux champs qu'une liste renseigne
/// habituellement).
fn confronter_sanctions(
    client: &ClientIdentity,
    entree: &WatchlistEntry,
) -> (Vec<ChampComparaison>, f64) {
    let mut champs = Vec::new();
    let mut score = 0.0;

    let nom_client = client.nom_complet();
    let (champ, contribution) = comparer_noms_pondere(
        "Nom et prénoms",
        Some(&nom_client),
        Some(&entree.nom_complet),
        &PoidsChamp {
            accord_exact: 3.5,
            accord_proche: 1.75,
            desaccord: -2.5,
        },
        false,
    );
    champs.push(champ);
    score += contribution;

    let (champ, contribution) = comparer_date_pondere(
        "Date de naissance",
        client.date_naissance.as_deref(),
        entree.date_naissance.as_deref(),
        3.0,
        -3.0,
    );
    champs.push(champ);
    score += contribution;

    let (champ, contribution) = comparer_texte_pondere(
        "Nationalité",
        client.nationalite.as_deref(),
        entree.nationalite.as_deref(),
        SEUIL_PROCHE_TEXTE,
        &PoidsChamp {
            accord_exact: 0.5,
            accord_proche: 0.25,
            desaccord: -1.0,
        },
        false,
    );
    champs.push(champ);
    score += contribution;

    let (champ, contribution) = comparer_texte_pondere(
        "Lieu de naissance",
        client.lieu_naissance.as_deref(),
        entree.lieu_naissance.as_deref(),
        SEUIL_PROCHE_TEXTE,
        &PoidsChamp {
            accord_exact: 1.0,
            accord_proche: 0.5,
            desaccord: -0.5,
        },
        false,
    );
    champs.push(champ);
    score += contribution;

    // Un numéro de pièce ne figure quasiment jamais sur une liste
    // réglementaire ; son absence ne doit ni aider ni pénaliser, elle
    // s'affiche simplement comme non renseignée (cohérent avec la maquette
    // desktop, cas cs-001).
    let (champ, contribution) = comparer_texte_pondere(
        "Numéro de pièce",
        client.numero_piece.as_deref(),
        None,
        SEUIL_PROCHE_IDENTIFIANT,
        &PoidsChamp {
            accord_exact: 0.0,
            accord_proche: 0.0,
            desaccord: 0.0,
        },
        false,
    );
    champs.push(champ);
    score += contribution;

    if let Some(alias) = entree.alias.as_deref().filter(|s| !s.trim().is_empty()) {
        // Un alias qui concorde renforce le doute ; un alias qui ne concorde
        // pas n'est pas informatif (un individu recensé peut avoir plusieurs
        // alias sans que le client corresponde à aucun).
        let (champ, contribution) = comparer_noms_pondere(
            "Alias listé",
            Some(&nom_client),
            Some(alias),
            &PoidsChamp {
                accord_exact: 1.0,
                accord_proche: 0.5,
                desaccord: 0.0,
            },
            false,
        );
        champs.push(champ);
        score += contribution;
    }

    (champs, logistique(score))
}

/// Champs comparés entre deux dossiers clients d'une même Coopec
/// (REFERENCE_CODAGE.md §2.4, jeu complet des identifiants stables et
/// changeants). L'identifiant personnel (NPI) pèse le plus lourd car il ne
/// change pas d'un renouvellement de pièce à l'autre ; le numéro de pièce
/// physique, moins fiable seul, pèse moins et pénalise peu en cas de
/// désaccord puisqu'un simple renouvellement l'explique.
fn confronter_rapprochement(
    a: &ClientIdentity,
    b: &ClientIdentity,
) -> (Vec<ChampComparaison>, f64) {
    let mut champs = Vec::new();
    let mut score = 0.0;

    let nom_a = a.nom_complet();
    let nom_b = b.nom_complet();
    let (champ, contribution) = comparer_noms_pondere(
        "Nom normalisé",
        Some(&nom_a),
        Some(&nom_b),
        &PoidsChamp {
            accord_exact: 3.0,
            accord_proche: 1.5,
            desaccord: -2.0,
        },
        true,
    );
    champs.push(champ);
    score += contribution;

    let (champ, contribution) = comparer_date_pondere(
        "Date de naissance",
        a.date_naissance.as_deref(),
        b.date_naissance.as_deref(),
        3.0,
        -3.0,
    );
    champs.push(champ);
    score += contribution;

    let (champ, contribution) = comparer_texte_pondere(
        "Téléphone",
        a.telephone.as_deref(),
        b.telephone.as_deref(),
        SEUIL_PROCHE_IDENTIFIANT,
        &PoidsChamp {
            accord_exact: 2.0,
            accord_proche: 1.0,
            desaccord: -0.5,
        },
        false,
    );
    champs.push(champ);
    score += contribution;

    let (champ, contribution) = comparer_texte_pondere(
        "Numéro de pièce",
        a.numero_piece.as_deref(),
        b.numero_piece.as_deref(),
        SEUIL_PROCHE_IDENTIFIANT,
        &PoidsChamp {
            accord_exact: 3.0,
            accord_proche: 1.5,
            desaccord: -0.5,
        },
        false,
    );
    champs.push(champ);
    score += contribution;

    let (champ, contribution) = comparer_texte_pondere(
        "NPI",
        a.npi.as_deref(),
        b.npi.as_deref(),
        0.95,
        &PoidsChamp {
            accord_exact: 6.0,
            accord_proche: 3.0,
            desaccord: -3.0,
        },
        false,
    );
    champs.push(champ);
    score += contribution;

    let (champ, contribution) = comparer_texte_pondere(
        "Lieu de naissance",
        a.lieu_naissance.as_deref(),
        b.lieu_naissance.as_deref(),
        SEUIL_PROCHE_TEXTE,
        &PoidsChamp {
            accord_exact: 1.0,
            accord_proche: 0.5,
            desaccord: -0.5,
        },
        false,
    );
    champs.push(champ);
    score += contribution;

    (champs, logistique(score))
}

/// Étage de blocage : condition bon marché à vérifier avant de lancer la
/// confrontation complète. Sans elle, chaque nouveau dossier se comparerait à
/// tous les autres de la Coopec, ce qui ne tient pas dans le budget matériel
/// documenté (`config/performance.yaml`). Un identifiant unique partagé ou
/// quasi partagé suffit à ouvrir le doute ; c'est alors seulement que le nom
/// est comparé, comme demandé.
fn identifiants_proches(a: &ClientIdentity, b: &ClientIdentity) -> bool {
    fn egaux_ou_proches(x: Option<&str>, y: Option<&str>, seuil: f64) -> bool {
        match (x, y) {
            (Some(x), Some(y)) if !x.trim().is_empty() && !y.trim().is_empty() => {
                let nx = normaliser(x);
                let ny = normaliser(y);
                nx == ny || jaro_winkler(&nx, &ny) >= seuil
            }
            _ => false,
        }
    }

    egaux_ou_proches(a.npi.as_deref(), b.npi.as_deref(), 0.95)
        || egaux_ou_proches(
            a.numero_piece.as_deref(),
            b.numero_piece.as_deref(),
            SEUIL_PROCHE_IDENTIFIANT,
        )
        || egaux_ou_proches(
            a.telephone.as_deref(),
            b.telephone.as_deref(),
            SEUIL_PROCHE_IDENTIFIANT,
        )
        || match (a.date_naissance.as_deref(), b.date_naissance.as_deref()) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        }
}

// --- Vues exposées au frontend ----------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SanctionsMatchView {
    pub id: String,
    pub client_identity_id: String,
    pub client_nom_complet: String,
    pub watchlist_entry_id: String,
    /// 'sanction' (mesure urgente à instruire si la correspondance est
    /// confirmée) ou 'ppe' (art. 29, vigilance renforcée). Vigie Coop ne
    /// bloque jamais automatiquement une opération ou un compte.
    pub type_liste: String,
    pub source: String,
    pub version_liste: String,
    pub motif: String,
    pub similarite: f64,
    pub champs: Vec<ChampComparaison>,
    pub decision: Option<String>,
    pub decision_motif: Option<String>,
    pub decide_par: Option<String>,
    pub decide_le: Option<String>,
    pub detecte_le: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchlistHealthView {
    pub source: String,
    pub autorite: String,
    pub juridiction: String,
    pub type_liste: String,
    pub version_liste: String,
    pub synchronise_le: String,
    pub age_heures: Option<f64>,
    pub fraiche: bool,
    pub nb_entrees: i64,
    pub statut: String,
}

pub struct SanctionsDecisionContext {
    pub client_identity_id: String,
    pub type_liste: String,
    pub source: String,
    pub motif: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationView {
    pub id: String,
    pub client_identity_a_id: String,
    pub client_identity_b_id: String,
    pub nom_complet_a: String,
    pub nom_complet_b: String,
    pub fiabilite: f64,
    pub champs: Vec<ChampComparaison>,
    pub decision: Option<String>,
    pub decide_par: Option<String>,
    pub decide_le: Option<String>,
    pub detecte_le: String,
}

// --- État partagé et opérations ---------------------------------------------

pub struct IdentityState {
    connection: Mutex<Connection>,
}

impl IdentityState {
    /// `donnees_demo` : amorce les identités fictives (005_identity_matching_seed.sql)
    /// dans une base vide. La liste ONU embarquée et les sources de listes,
    /// elles, sont toujours chargées. L'application ne charge pas les identités fictives.
    pub fn open(path: &Path, donnees_demo: bool) -> Result<Self, String> {
        let mut connection = crate::base::ouvrir(path).map_err(db_error)?;
        initialize(&connection, donnees_demo)?;
        if let Err(erreur) = amorcer_liste_onu(&mut connection) {
            eprintln!("Liste ONU embarquée non chargée : {erreur}");
        }
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    #[cfg(test)]
    pub(crate) fn in_memory() -> Result<Self, String> {
        let connection = Connection::open_in_memory().map_err(db_error)?;
        initialize(&connection, true)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub fn detect_sanctions_matches(&self) -> Result<usize, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        detect_sanctions_matches_inner(&connection)
    }

    pub fn list_sanctions_matches(
        &self,
        coopec_id: Option<&str>,
    ) -> Result<Vec<SanctionsMatchView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        list_sanctions_matches_inner(&connection, coopec_id)
    }

    pub fn cribler_identite(&self, saisie: &IdentiteSaisie) -> Result<Vec<SanctionsMatchView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        cribler_identite_inner(&connection, saisie)
    }

    pub fn rechercher_identite_doublons(
        &self,
        saisie: &IdentiteSaisie,
    ) -> Result<Vec<ReconciliationView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        rechercher_identite_doublons_inner(&connection, saisie)
    }

    /// Remplace le contenu de la liste ONU par celui du fichier officiel
    /// fourni. Les entrées absentes du nouveau fichier ne sont pas effacées
    /// mais désactivées : une radiation doit rester lisible dans l'historique
    /// des décisions déjà prises, et les correspondances déjà instruites
    /// pointent vers ces entrées.
    pub fn importer_liste_onu(&self, xml: &str) -> Result<ResultatImportOnu, String> {
        let liste = crate::watchlist_onu::analyser(xml)?;
        let mut connection = self.connection.lock().map_err(lock_error)?;
        importer_liste_onu_inner(&mut connection, &liste)
    }

    pub fn charger_onu_recente(&self, xml: &str) -> Result<String, String> {
        let liste = crate::watchlist_onu::analyser(xml)?;
        let date = chrono::NaiveDate::parse_from_str(liste.version.trim_start_matches("ONU-"), "%Y-%m-%d")
            .map_err(|_| "Date ONU invalide")?;
        if date > chrono::Utc::now().date_naive() || liste.entrees.is_empty() {
            return Err("Liste ONU invalide".into());
        }
        let mut connexion = self.connection.lock().map_err(lock_error)?;
        let sources = watchlist_health_inner(&connexion)?;
        if let Some(source) = sources.iter().find(|s| s.source == crate::watchlist_onu::SOURCE_ONU) {
            if liste.version < source.version_liste || (liste.entrees.len() as i64) < source.nb_entrees / 2 {
                return Err("Liste ancienne ou incomplète, dernière version conservée".into());
            }
        }
        importer_liste_onu_inner(&mut connexion, &liste)?;
        Ok(liste.version)
    }

    /// Charge une liste téléchargée (n'importe quelle source). Refuse une
    /// version plus ancienne que celle en base, ou deux fois plus courte :
    /// un fichier tronqué ne doit pas radier la moitié des inscrits.
    pub fn charger_liste_recente(
        &self,
        source: &crate::listes_sanctions::SourceListe,
        liste: &crate::watchlist_onu::ListeOnu,
    ) -> Result<String, String> {
        if liste.entrees.is_empty() {
            return Err("Liste vide".into());
        }
        let mut connexion = self.connection.lock().map_err(lock_error)?;
        let sources = watchlist_health_inner(&connexion)?;
        let maintenant = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        if let Some(existante) = sources.iter().find(|s| s.source == source.nom) {
            if liste.version < existante.version_liste {
                marquer_telechargement(&connexion, source.nom, &maintenant)?;
                return Ok(format!("{} déjà à jour", existante.version_liste));
            }
            if (liste.entrees.len() as i64) < existante.nb_entrees / 2 {
                return Err("Liste incomplète, dernière version conservée".into());
            }
        }
        importer_liste_inner(&mut connexion, source, liste)?;
        marquer_telechargement(&connexion, source.nom, &maintenant)?;
        Ok(liste.version.clone())
    }

    /// Dernier téléchargement réussi d'une source (UTC, « AAAA-MM-JJ HH:MM:SS »).
    pub fn dernier_telechargement(&self, source: &str) -> Result<Option<String>, String> {
        let connexion = self.connection.lock().map_err(lock_error)?;
        connexion
            .query_row(
                "SELECT telecharge_le FROM watchlist_sources WHERE id = ?1",
                params![source],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map(|v| v.flatten())
            .map_err(db_error)
    }

    /// Clients de la base centrale (personnes physiques) recopiés pour le
    /// criblage, puis criblés contre toutes les listes. Renvoie le nombre de
    /// correspondances signalées.
    pub fn cribler_clients_centraux(&self, clients: &[ClientCentralIdentite]) -> Result<usize, String> {
        let connexion = self.connection.lock().map_err(lock_error)?;
        connexion
            .execute(
                "INSERT OR IGNORE INTO coopecs (id, display_name) VALUES ('central', 'Base centrale')",
                [],
            )
            .map_err(db_error)?;
        for c in clients {
            connexion
                .execute(
                    "INSERT INTO client_identities (id, coopec_id, nom, prenoms, date_naissance, npi)
                     VALUES (?1, 'central', ?2, ?3, ?4, ?5)
                     ON CONFLICT(id) DO UPDATE SET nom = excluded.nom, prenoms = excluded.prenoms,
                         date_naissance = excluded.date_naissance, npi = excluded.npi",
                    params![c.id, c.nom, c.prenoms, c.date_naissance, c.npi],
                )
                .map_err(db_error)?;
        }
        detect_sanctions_matches_inner(&connexion)
    }

    pub fn watchlist_health(&self) -> Result<Vec<WatchlistHealthView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        watchlist_health_inner(&connection)
    }

    pub fn decide_sanctions_match(
        &self,
        id: &str,
        decision: &str,
        decide_par: &str,
        decision_motif: &str,
    ) -> Result<(), String> {
        if decision != "confirmee" && decision != "ecartee" {
            return Err(format!(
                "Décision de correspondance de liste invalide : {decision}"
            ));
        }
        if decision_motif.trim().len() < 8 {
            return Err("Le motif de décision doit comporter au moins 8 caractères".to_string());
        }
        let connection = self.connection.lock().map_err(lock_error)?;
        let affected = connection
            .execute(
                "UPDATE sanctions_matches
                 SET decision = ?2, decide_par = ?3, decision_motif = ?4,
                     decide_le = CURRENT_TIMESTAMP
                 WHERE id = ?1 AND decision IS NULL",
                params![id, decision, decide_par, decision_motif.trim()],
            )
            .map_err(db_error)?;
        if affected == 0 {
            return Err(deja_tranche_ou_inconnu(
                &connection,
                "sanctions_matches",
                id,
            )?);
        }
        Ok(())
    }

    pub fn sanctions_decision_context(&self, id: &str) -> Result<SanctionsDecisionContext, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        connection
            .query_row(
                "SELECT sm.client_identity_id, we.type_liste, we.source, we.motif
                   FROM sanctions_matches sm
                   JOIN watchlist_entries we ON we.id = sm.watchlist_entry_id
                  WHERE sm.id = ?1",
                [id],
                |row| {
                    Ok(SanctionsDecisionContext {
                        client_identity_id: row.get(0)?,
                        type_liste: row.get(1)?,
                        source: row.get(2)?,
                        motif: row.get(3)?,
                    })
                },
            )
            .map_err(db_error)
    }

    pub fn detect_identity_reconciliations(&self) -> Result<usize, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        detect_reconciliations_inner(&connection)
    }

    pub fn list_identity_reconciliations(
        &self,
        coopec_id: Option<&str>,
    ) -> Result<Vec<ReconciliationView>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        list_reconciliations_inner(&connection, coopec_id)
    }

    pub fn annuler_fusion(&self, id: &str, auteur: &str, motif: &str) -> Result<(), String> {
        if motif.trim().is_empty() { return Err("Motif obligatoire".into()); }
        let connexion = self.connection.lock().map_err(lock_error)?;
        let n = connexion.execute("UPDATE identity_reconciliations SET decision = 'reporte',
            decide_par = ?2, decide_le = CURRENT_TIMESTAMP WHERE id = ?1 AND decision = 'fusion'",
            params![id,auteur]).map_err(db_error)?;
        if n == 0 { return Err("Aucune fusion active pour ce rapprochement.".into()); }
        Ok(())
    }

    pub fn decide_identity_reconciliation(
        &self,
        id: &str,
        decision: &str,
        decide_par: &str,
    ) -> Result<(), String> {
        if !["fusion", "distinctes", "reporte"].contains(&decision) {
            return Err(format!("Décision de rapprochement invalide : {decision}"));
        }
        let connection = self.connection.lock().map_err(lock_error)?;
        let affected = connection
            .execute(
                "UPDATE identity_reconciliations
                 SET decision = ?2, decide_par = ?3, decide_le = CURRENT_TIMESTAMP
                 WHERE id = ?1 AND (decision IS NULL OR decision = 'reporte')",
                params![id, decision, decide_par],
            )
            .map_err(db_error)?;
        if affected == 0 {
            return Err(deja_tranche_ou_inconnu(
                &connection,
                "identity_reconciliations",
                id,
            )?);
        }
        Ok(())
    }

    /// Décisions confirmées (sanctions) ou de fusion (rapprochement) mises en
    /// forme dans le vocabulaire attendu par `identification-module`
    /// (`RetourModuleAvalDto`). Pur calcul, aucun appel réseau : voir la note
    /// en tête de la section « Pont vers le contrat des modules avals ».
    pub fn signaux_module_aval(&self) -> Result<Vec<SignalModuleAval>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        let mut signaux = signaux_sanctions_confirmes(&connection)?;
        signaux.extend(signaux_rapprochements_confirmes(&connection)?);
        Ok(signaux)
    }

    /// Regroupe les dossiers qu'un agent a déclarés « même personne ».
    ///
    /// Sert de socle à tout ce qui doit s'apprécier PAR PERSONNE et non par
    /// compte : le cumul journalier de l'article 17 i) d'abord, mais aussi
    /// le seuil comportemental, qui n'a aucun sens s'il est calculé sur la
    /// moitié de l'activité d'un client. Sans ce regroupement, quelqu'un qui
    /// répartit ses dépôts entre deux dossiers passe sous tous les seuils
    /// alors que son cumul réel les dépasse.
    ///
    /// Seules les fusions **confirmées par un agent** comptent. Un simple
    /// score de rapprochement ne consolide rien : regrouper à tort deux
    /// personnes distinctes leur attribuerait mutuellement leurs opérations,
    /// ce qui serait une faute plus grave que de rater un doublon.
    pub fn groupes_identite(&self) -> Result<Vec<GroupeIdentite>, String> {
        let connection = self.connection.lock().map_err(lock_error)?;
        groupes_identite_inner(&connection)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MembreGroupe {
    pub client_identity_id: String,
    pub nom_complet: String,
    pub npi: Option<String>,
    pub numero_piece: Option<String>,
    pub compte_numero: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupeIdentite {
    /// Identifiant stable du groupe : le plus petit identifiant de dossier
    /// qu'il contient, pour que le groupe garde le même nom d'une exécution
    /// à l'autre quel que soit l'ordre de découverte des fusions.
    pub id: String,
    pub membres: Vec<MembreGroupe>,
    /// Identifiants forts de tous les membres (NPI et numéros de pièce),
    /// utilisés pour raccrocher ce groupe aux autres modules qui ne
    /// connaissent pas les identifiants de dossier.
    pub cles_pont: Vec<String>,
}

fn racine(parents: &mut std::collections::HashMap<String, String>, element: &str) -> String {
    let mut courant = element.to_string();
    while let Some(parent) = parents.get(&courant) {
        if parent == &courant {
            break;
        }
        courant = parent.clone();
    }
    // Compression de chemin : les fusions en chaîne (A avec B, B avec C)
    // doivent donner un seul groupe, pas trois.
    let mut a_reparenter = element.to_string();
    while let Some(parent) = parents.get(&a_reparenter).cloned() {
        if parent == a_reparenter {
            break;
        }
        parents.insert(a_reparenter.clone(), courant.clone());
        a_reparenter = parent;
    }
    courant
}

fn groupes_identite_inner(connection: &Connection) -> Result<Vec<GroupeIdentite>, String> {
    let mut statement = connection
        .prepare(
            "SELECT client_identity_a_id, client_identity_b_id
               FROM identity_reconciliations
              WHERE decision = 'fusion'
              ORDER BY client_identity_a_id, client_identity_b_id",
        )
        .map_err(db_error)?;
    let fusions: Vec<(String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    if fusions.is_empty() {
        return Ok(Vec::new());
    }

    let mut parents: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for (a, b) in &fusions {
        parents.entry(a.clone()).or_insert_with(|| a.clone());
        parents.entry(b.clone()).or_insert_with(|| b.clone());
    }
    for (a, b) in &fusions {
        let racine_a = racine(&mut parents, a);
        let racine_b = racine(&mut parents, b);
        if racine_a != racine_b {
            // On rattache toujours au plus petit identifiant : le groupe
            // porte ainsi le même nom quel que soit l'ordre des fusions.
            let (garde, absorbe) = if racine_a <= racine_b {
                (racine_a, racine_b)
            } else {
                (racine_b, racine_a)
            };
            parents.insert(absorbe, garde);
        }
    }

    let mut par_groupe: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    let membres_connus: Vec<String> = parents.keys().cloned().collect();
    for membre in membres_connus {
        let racine_membre = racine(&mut parents, &membre);
        par_groupe.entry(racine_membre).or_default().push(membre);
    }

    let mut groupes = Vec::new();
    for (racine_groupe, mut membres) in par_groupe {
        membres.sort();
        let mut details = Vec::new();
        let mut cles = Vec::new();
        for id in &membres {
            let detail: Option<MembreGroupe> = connection
                .query_row(
                    "SELECT id, nom, prenoms, npi, numero_piece, compte_numero
                       FROM client_identities WHERE id = ?1",
                    [id],
                    |row| {
                        let nom: String = row.get(1)?;
                        let prenoms: String = row.get(2)?;
                        Ok(MembreGroupe {
                            client_identity_id: row.get(0)?,
                            nom_complet: format!("{nom} {prenoms}"),
                            npi: row.get(3)?,
                            numero_piece: row.get(4)?,
                            compte_numero: row.get(5)?,
                        })
                    },
                )
                .optional()
                .map_err(db_error)?;
            if let Some(detail) = detail {
                for cle in [detail.npi.as_deref(), detail.numero_piece.as_deref()]
                    .into_iter()
                    .flatten()
                    .filter(|c| !c.trim().is_empty())
                {
                    if !cles.iter().any(|existante| existante == cle) {
                        cles.push(cle.to_string());
                    }
                }
                details.push(detail);
            }
        }
        if details.len() < 2 {
            continue; // un dossier seul n'est pas un regroupement
        }
        groupes.push(GroupeIdentite {
            id: format!("grp_{racine_groupe}"),
            membres: details,
            cles_pont: cles,
        });
    }

    Ok(groupes)
}

fn deja_tranche_ou_inconnu(
    connection: &Connection,
    table: &str,
    id: &str,
) -> Result<String, String> {
    let sql = format!("SELECT decision FROM {table} WHERE id = ?1");
    let decision: Option<Option<String>> = connection
        .query_row(&sql, [id], |row| row.get(0))
        .optional()
        .map_err(db_error)?;
    match decision {
        Some(Some(existante)) => Ok(format!(
            "Ce cas a déjà été tranché ({existante}) ; la décision est conservée et ne peut plus être modifiée."
        )),
        _ => Ok(format!("Identifiant inconnu : {id}")),
    }
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Erreur SQLite identité : {error}")
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> String {
    "La base d'identité est indisponible".to_string()
}

fn initialize(connection: &Connection, seed_demo: bool) -> Result<(), String> {
    connection.execute_batch(SCHEMA).map_err(db_error)?;
    migrate_existing_schema(connection)?;
    connection
        .execute_batch(WATCHLIST_SCHEMA)
        .map_err(db_error)?;
    let client_count: i64 = connection
        .query_row("SELECT COUNT(*) FROM client_identities", [], |row| {
            row.get(0)
        })
        .map_err(db_error)?;
    if seed_demo && client_count == 0 {
        connection.execute_batch(DEMO_SEED).map_err(db_error)?;
    }
    // Les bases créées avant l'import de la vraie liste de l'ONU portent une
    // entrée de démonstration dont la source imitait celle de l'ONU. Elle est
    // renommée ici pour qu'aucun écran ne puisse la présenter comme une
    // inscription réelle, maintenant que le vrai référentiel est chargé.
    connection
        .execute(
            "UPDATE watchlist_entries
                SET source = 'Jeu de démonstration Vigie Coop (fictif)',
                    version_liste = 'DEMO-2026-09-12'
              WHERE id = 'wl-onu-2253-01' AND source LIKE '%ONU%'",
            [],
        )
        .map_err(db_error)?;
    // Les versions antérieures ne distinguaient pas le type de liste. Cette
    // correction ciblée préserve les décisions déjà prises.
    connection
        .execute(
            "UPDATE watchlist_entries SET type_liste = 'ppe'
             WHERE lower(source) LIKE '%ppe%' OR id LIKE 'wl-ppe-%'",
            [],
        )
        .map_err(db_error)?;
    seed_watchlist_sources(connection)?;
    ensure_column(connection, "watchlist_sources", "telecharge_le", "TEXT")?;
    // L'index n'est reconstruit au démarrage que s'il manque des noms : avec
    // toutes les listes chargées, le refaire à chaque ouverture serait long.
    let sans_index: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM watchlist_entries e WHERE e.actif = 1
               AND NOT EXISTS (SELECT 1 FROM watchlist_names n WHERE n.entry_id = e.id)",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if sans_index > 0 {
        rebuild_watchlist_name_index(connection)?;
    }
    Ok(())
}

/// Instantané de la liste récapitulative de l'ONU embarqué dans le binaire,
/// pour que le criblage porte sur le vrai référentiel dès la première
/// ouverture, sans attendre un import manuel. Cet instantané se périme : la
/// fraîcheur affichée à l'agent le signale, et l'écran de filtrage permet de
/// recharger le fichier du jour.
const LISTE_ONU_EMBARQUEE: &str = include_str!("../assets/liste-onu-consolidee.xml");

/// Charge l'instantané embarqué si aucune entrée de l'ONU n'est encore en
/// base. Un échec n'empêche jamais l'application de démarrer : il vaut mieux
/// une liste vide, visible comme telle dans l'état des sources, qu'un
/// démarrage refusé.
fn amorcer_liste_onu(connection: &mut Connection) -> Result<(), String> {
    let deja_charge: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM watchlist_entries WHERE source = ?1",
            params![crate::watchlist_onu::SOURCE_ONU],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if deja_charge > 0 {
        return Ok(());
    }
    let liste = crate::watchlist_onu::analyser(LISTE_ONU_EMBARQUEE)?;
    importer_liste_onu_inner(connection, &liste)?;
    Ok(())
}

fn column_exists(connection: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let sql = format!("PRAGMA table_info({table})");
    let mut statement = connection.prepare(&sql).map_err(db_error)?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(columns.iter().any(|existing| existing == column))
}

fn ensure_column(
    connection: &Connection,
    table: &str,
    column: &str,
    definition: &str,
) -> Result<(), String> {
    if !column_exists(connection, table, column)? {
        connection
            .execute_batch(&format!(
                "ALTER TABLE {table} ADD COLUMN {column} {definition};"
            ))
            .map_err(db_error)?;
    }
    Ok(())
}

fn migrate_existing_schema(connection: &Connection) -> Result<(), String> {
    for (column, definition) in [
        ("profession", "TEXT"),
        ("employeur", "TEXT"),
        ("pere", "TEXT"),
        ("mere", "TEXT"),
        ("conjoint", "TEXT"),
    ] {
        ensure_column(connection, "client_identities", column, definition)?;
    }
    for (column, definition) in [
        ("type_liste", "TEXT NOT NULL DEFAULT 'sanction'"),
        ("type_entite", "TEXT NOT NULL DEFAULT 'personne'"),
        ("reference_externe", "TEXT"),
        ("regime", "TEXT"),
        ("qualite_alias", "TEXT"),
        ("type_date_naissance", "TEXT"),
        ("annee_naissance", "INTEGER"),
        ("annee_naissance_debut", "INTEGER"),
        ("annee_naissance_fin", "INTEGER"),
        ("identifiants_json", "TEXT NOT NULL DEFAULT '[]'"),
        ("adresses_json", "TEXT NOT NULL DEFAULT '[]'"),
        ("liste_le", "TEXT"),
        ("actif", "INTEGER NOT NULL DEFAULT 1"),
    ] {
        ensure_column(connection, "watchlist_entries", column, definition)?;
    }
    ensure_column(connection, "sanctions_matches", "decision_motif", "TEXT")?;
    Ok(())
}

fn seed_watchlist_sources(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "INSERT OR IGNORE INTO watchlist_sources (
                 id, libelle, autorite, juridiction, type_liste,
                 version_liste, synchronise_le, nb_entrees, statut
             )
             SELECT source, source,
                    CASE WHEN source LIKE '%ONU%' THEN 'Conseil de sécurité des Nations Unies'
                         ELSE 'Autorité compétente / référentiel interne vérifié' END,
                    CASE WHEN source LIKE '%ONU%' THEN 'International' ELSE 'Bénin / UMOA' END,
                    type_liste, MAX(version_liste), MAX(synced_at), COUNT(*), 'succes'
               FROM watchlist_entries
              GROUP BY source, type_liste;",
        )
        .map_err(db_error)
}

/// Écrit la liste ONU en base, en une seule transaction : un import
/// interrompu à mi-parcours laisserait un référentiel partiel, que rien à
/// l'écran ne distinguerait d'un référentiel complet.
fn importer_liste_onu_inner(
    connection: &mut Connection,
    liste: &crate::watchlist_onu::ListeOnu,
) -> Result<ResultatImportOnu, String> {
    importer_liste_inner(connection, &crate::listes_sanctions::SOURCES[0], liste)
}

/// Écrit une liste de sanctions en base (ONU, OFAC, UE, Royaume-Uni), en
/// une seule transaction.
fn importer_liste_inner(
    connection: &mut Connection,
    source: &crate::listes_sanctions::SourceListe,
    liste: &crate::watchlist_onu::ListeOnu,
) -> Result<ResultatImportOnu, String> {
    let transaction = connection.transaction().map_err(db_error)?;

    // Tout ce qui vient de l'ONU est d'abord désactivé : ne seront réactivées
    // que les entrées présentes dans le fichier du jour. Ce qui reste inactif
    // est une radiation, et cesse d'être criblé sans disparaître.
    transaction
        .execute(
            "UPDATE watchlist_entries SET actif = 0 WHERE source = ?1",
            params![source.nom],
        )
        .map_err(db_error)?;

    let mut personnes = 0_usize;
    let mut entites = 0_usize;
    for entree in &liste.entrees {
        transaction
            .execute(
                "INSERT INTO watchlist_entries (
                     id, type_liste, type_entite, source, version_liste, reference_externe,
                     regime, nom_complet, alias, qualite_alias, type_date_naissance,
                     date_naissance, annee_naissance, annee_naissance_debut, annee_naissance_fin,
                     lieu_naissance, nationalite, identifiants_json, adresses_json, motif,
                     liste_le, actif, synced_at
                 ) VALUES (
                     ?1, 'sanction', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                     ?15, ?16, ?17, ?18, ?19, ?20, 1, ?21
                 )
                 ON CONFLICT(id) DO UPDATE SET
                     type_entite = excluded.type_entite,
                     version_liste = excluded.version_liste,
                     reference_externe = excluded.reference_externe,
                     regime = excluded.regime,
                     nom_complet = excluded.nom_complet,
                     alias = excluded.alias,
                     qualite_alias = excluded.qualite_alias,
                     type_date_naissance = excluded.type_date_naissance,
                     date_naissance = excluded.date_naissance,
                     annee_naissance = excluded.annee_naissance,
                     annee_naissance_debut = excluded.annee_naissance_debut,
                     annee_naissance_fin = excluded.annee_naissance_fin,
                     lieu_naissance = excluded.lieu_naissance,
                     nationalite = excluded.nationalite,
                     identifiants_json = excluded.identifiants_json,
                     adresses_json = excluded.adresses_json,
                     motif = excluded.motif,
                     liste_le = excluded.liste_le,
                     actif = 1,
                     synced_at = excluded.synced_at",
                params![
                    entree.id,
                    entree.type_entite,
                    source.nom,
                    liste.version,
                    entree.reference_externe,
                    entree.regime,
                    entree.nom_complet,
                    entree.alias,
                    entree.qualite_alias,
                    entree.type_date_naissance,
                    entree.date_naissance,
                    entree.annee_naissance,
                    entree.annee_naissance_debut,
                    entree.annee_naissance_fin,
                    entree.lieu_naissance,
                    entree.nationalite,
                    entree.identifiants_json,
                    entree.adresses_json,
                    entree.motif,
                    entree.liste_le,
                    liste.genere_le,
                ],
            )
            .map_err(db_error)?;
        if entree.type_entite == "personne_morale" {
            entites += 1;
        } else {
            personnes += 1;
        }
    }

    transaction
        .execute(
            "INSERT INTO watchlist_sources (
                 id, libelle, autorite, juridiction, type_liste, url_source,
                 version_liste, genere_le, synchronise_le, nb_entrees, statut
             ) VALUES (?1, ?1, ?7, ?8,
                       'sanction', ?2, ?3, ?4, ?5, ?6, 'succes')
             ON CONFLICT(id) DO UPDATE SET
                 url_source = excluded.url_source,
                 version_liste = excluded.version_liste,
                 genere_le = excluded.genere_le,
                 synchronise_le = excluded.synchronise_le,
                 nb_entrees = excluded.nb_entrees,
                 statut = 'succes'",
            params![
                source.nom,
                source.urls.first().copied().unwrap_or_default(),
                liste.version,
                liste.genere_le,
                Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                liste.entrees.len() as i64,
                source.autorite,
                source.juridiction,
            ],
        )
        .map_err(db_error)?;

    reindexer_noms(&transaction, Some(source.nom))?;
    let noms_indexes: i64 = transaction
        .query_row("SELECT COUNT(*) FROM watchlist_names", [], |row| row.get(0))
        .map_err(db_error)?;

    transaction.commit().map_err(db_error)?;

    Ok(ResultatImportOnu {
        version: liste.version.clone(),
        genere_le: liste.genere_le.clone(),
        personnes,
        entites,
        noms_indexes: noms_indexes as usize,
    })
}

fn marquer_telechargement(connection: &Connection, source: &str, le: &str) -> Result<(), String> {
    connection
        .execute("UPDATE watchlist_sources SET telecharge_le = ?2 WHERE id = ?1", params![source, le])
        .map_err(db_error)?;
    Ok(())
}

/// Client de la base centrale, tel que le poste le crible.
pub struct ClientCentralIdentite {
    pub id: String,
    pub nom: String,
    pub prenoms: String,
    pub date_naissance: Option<String>,
    pub npi: Option<String>,
}

fn rebuild_watchlist_name_index(connection: &Connection) -> Result<(), String> {
    reindexer_noms(connection, None)
}

/// Reconstruit l'index des noms, pour une seule source ou pour toutes. Une
/// source à la fois : réindexer les ~30 000 entrées de toutes les listes à
/// chaque téléchargement serait inutilement long.
fn reindexer_noms(connection: &Connection, source: Option<&str>) -> Result<(), String> {
    match source {
        None => connection
            .execute_batch("DELETE FROM watchlist_name_components; DELETE FROM watchlist_names;")
            .map_err(db_error)?,
        Some(source) => {
            connection
                .execute(
                    "DELETE FROM watchlist_name_components WHERE name_id IN (
                         SELECT n.id FROM watchlist_names n JOIN watchlist_entries e ON e.id = n.entry_id
                          WHERE e.source = ?1)",
                    params![source],
                )
                .map_err(db_error)?;
            connection
                .execute(
                    "DELETE FROM watchlist_names WHERE entry_id IN (SELECT id FROM watchlist_entries WHERE source = ?1)",
                    params![source],
                )
                .map_err(db_error)?;
        }
    }
    let mut statement = connection
        .prepare(
            "SELECT id, nom_complet, alias, qualite_alias FROM watchlist_entries
              WHERE actif = 1 AND (?1 IS NULL OR source = ?1)",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map(params![source], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    for (entry_id, principal, aliases, qualite_alias) in rows {
        let mut noms = vec![(principal, true, None)];
        if let Some(aliases) = aliases {
            noms.extend(
                aliases
                    .split([';', '|'])
                    .map(str::trim)
                    .filter(|nom| !nom.is_empty())
                    .map(|nom| (nom.to_string(), false, qualite_alias.clone())),
            );
        }
        for (nom, principal, qualite) in noms {
            connection
                .prepare_cached(
                    "INSERT OR IGNORE INTO watchlist_names (entry_id, nom, est_principal, qualite)
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .and_then(|mut st| st.execute(params![entry_id, nom, principal as i64, qualite]))
                .map_err(db_error)?;
            let name_id: i64 = connection
                .prepare_cached("SELECT id FROM watchlist_names WHERE entry_id = ?1 AND nom = ?2")
                .and_then(|mut st| st.query_row(params![entry_id, nom], |row| row.get(0)))
                .map_err(db_error)?;
            for composant in composants_nom_phonetique(&nom) {
                connection
                    .prepare_cached(
                        "INSERT OR IGNORE INTO watchlist_name_components (name_id, composant)
                         VALUES (?1, ?2)",
                    )
                    .and_then(|mut st| st.execute(params![name_id, composant]))
                    .map_err(db_error)?;
            }
        }
    }
    Ok(())
}

fn fetch_client_identities(
    connection: &Connection,
    coopec_id: Option<&str>,
) -> Result<Vec<ClientIdentity>, String> {
    let sql = "SELECT id, coopec_id, nom, prenoms, date_naissance, lieu_naissance, nationalite,
                      npi, numero_piece, telephone
               FROM client_identities
               WHERE status = 'active' AND (?1 IS NULL OR coopec_id = ?1)
               ORDER BY id";
    let mut statement = connection.prepare(sql).map_err(db_error)?;
    let rows = statement
        .query_map([coopec_id], |row| {
            Ok(ClientIdentity {
                id: row.get(0)?,
                coopec_id: row.get(1)?,
                nom: row.get(2)?,
                prenoms: row.get(3)?,
                date_naissance: row.get(4)?,
                lieu_naissance: row.get(5)?,
                nationalite: row.get(6)?,
                npi: row.get(7)?,
                numero_piece: row.get(8)?,
                telephone: row.get(9)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

fn fetch_watchlist_entries(
    connection: &Connection,
    nom_client: &str,
) -> Result<Vec<WatchlistEntry>, String> {
    let composants = composants_nom_phonetique(nom_client);
    if composants.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = std::iter::repeat_n("?", composants.len())
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!(
        "SELECT DISTINCT e.id, n.nom,
                CASE WHEN n.est_principal = 0 THEN n.nom ELSE NULL END,
                e.date_naissance, e.lieu_naissance, e.nationalite
           FROM watchlist_name_components c
           JOIN watchlist_names n ON n.id = c.name_id
           JOIN watchlist_entries e ON e.id = n.entry_id
          WHERE c.composant IN ({placeholders})
            AND e.actif = 1
            AND e.type_entite = 'personne'
          ORDER BY e.id, n.est_principal DESC"
    );
    let mut statement = connection.prepare(&sql).map_err(db_error)?;
    let rows = statement
        .query_map(params_from_iter(composants.iter()), |row| {
            Ok(WatchlistEntry {
                id: row.get(0)?,
                nom_complet: row.get(1)?,
                alias: row.get(2)?,
                date_naissance: row.get(3)?,
                lieu_naissance: row.get(4)?,
                nationalite: row.get(5)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

/// Variante de `fetch_watchlist_entries` pour le criblage ponctuel : mêmes
/// candidats via l'index phonétique (rapide même sur une grande liste), mais
/// avec les champs d'affichage (type de liste, source, version, motif) que
/// la comparaison en lot va chercher séparément au moment de la lecture.
struct WatchlistEntryCriblage {
    entree: WatchlistEntry,
    type_liste: String,
    source: String,
    version_liste: String,
    motif: String,
}

fn fetch_watchlist_entries_pour_criblage(
    connection: &Connection,
    nom_client: &str,
) -> Result<Vec<WatchlistEntryCriblage>, String> {
    let composants = composants_nom_phonetique(nom_client);
    if composants.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = std::iter::repeat_n("?", composants.len())
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!(
        "SELECT DISTINCT e.id, n.nom,
                CASE WHEN n.est_principal = 0 THEN n.nom ELSE NULL END,
                e.date_naissance, e.lieu_naissance, e.nationalite,
                e.type_liste, e.source, e.version_liste, e.motif
           FROM watchlist_name_components c
           JOIN watchlist_names n ON n.id = c.name_id
           JOIN watchlist_entries e ON e.id = n.entry_id
          WHERE c.composant IN ({placeholders})
            AND e.actif = 1
            AND e.type_entite = 'personne'
          ORDER BY e.id, n.est_principal DESC"
    );
    let mut statement = connection.prepare(&sql).map_err(db_error)?;
    let rows = statement
        .query_map(params_from_iter(composants.iter()), |row| {
            Ok(WatchlistEntryCriblage {
                entree: WatchlistEntry {
                    id: row.get(0)?,
                    nom_complet: row.get(1)?,
                    alias: row.get(2)?,
                    date_naissance: row.get(3)?,
                    lieu_naissance: row.get(4)?,
                    nationalite: row.get(5)?,
                },
                type_liste: row.get(6)?,
                source: row.get(7)?,
                version_liste: row.get(8)?,
                motif: row.get(9)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

/// Identité saisie à la main par l'agent pour un criblage immédiat (visiteur,
/// bénéficiaire d'un virement, toute personne qui n'a pas encore de dossier
/// client). Seuls nom et prénoms sont obligatoires ; chaque champ
/// supplémentaire renseigné (numéro de pièce, NPI, date de naissance...)
/// affine la comparaison exactement comme pour un client déjà en base, voir
/// `confronter_sanctions`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentiteSaisie {
    pub nom: String,
    pub prenoms: String,
    pub date_naissance: Option<String>,
    pub lieu_naissance: Option<String>,
    pub nationalite: Option<String>,
    pub npi: Option<String>,
    pub numero_piece: Option<String>,
    pub telephone: Option<String>,
}

fn vider_si_vide(valeur: Option<String>) -> Option<String> {
    valeur.filter(|v| !v.trim().is_empty())
}

/// Crible une identité saisie à la main contre les listes de sanctions et
/// PPE, sans exiger qu'elle soit déjà un client enregistré. Le nom seul
/// suffit à retrouver des candidats (index phonétique), mais un numéro de
/// pièce, un NPI ou une date de naissance renseignés en plus permettent à
/// `confronter_sanctions` de distinguer un homonyme d'une vraie
/// correspondance, ce que le nom seul ne peut pas faire. N'écrit rien en
/// base : c'est une consultation, pas une détection de lot à instruire.
fn cribler_identite_inner(
    connection: &Connection,
    saisie: &IdentiteSaisie,
) -> Result<Vec<SanctionsMatchView>, String> {
    let client = ClientIdentity {
        id: String::new(),
        coopec_id: String::new(),
        nom: saisie.nom.trim().to_string(),
        prenoms: saisie.prenoms.trim().to_string(),
        date_naissance: vider_si_vide(saisie.date_naissance.clone()),
        lieu_naissance: vider_si_vide(saisie.lieu_naissance.clone()),
        nationalite: vider_si_vide(saisie.nationalite.clone()),
        npi: vider_si_vide(saisie.npi.clone()),
        numero_piece: vider_si_vide(saisie.numero_piece.clone()),
        telephone: vider_si_vide(saisie.telephone.clone()),
    };
    let nom_client = client.nom_complet();
    let candidats = fetch_watchlist_entries_pour_criblage(connection, &nom_client)?;

    let mut resultats: Vec<SanctionsMatchView> = candidats
        .into_iter()
        .filter_map(|candidat| {
            let (_, score_min_nom) = rapprocher_noms(&nom_client, &candidat.entree.nom_complet);
            if score_min_nom < SEUIL_PROCHE_NOM {
                return None;
            }
            let (champs, similarite) = confronter_sanctions(&client, &candidat.entree);
            if similarite < SEUIL_SIGNALEMENT {
                return None;
            }
            Some(SanctionsMatchView {
                id: format!("adhoc_{}", candidat.entree.id),
                client_identity_id: String::new(),
                client_nom_complet: nom_client.clone(),
                watchlist_entry_id: candidat.entree.id,
                type_liste: candidat.type_liste,
                source: candidat.source,
                version_liste: candidat.version_liste,
                motif: candidat.motif,
                similarite,
                champs,
                decision: None,
                decision_motif: None,
                decide_par: None,
                decide_le: None,
                detecte_le: String::new(),
            })
        })
        .collect();

    resultats.sort_by(|a, b| b.similarite.partial_cmp(&a.similarite).unwrap());
    // Une inscription trouvée par plusieurs de ses noms n'est montrée qu'une
    // fois, avec son meilleur score.
    let mut vues = std::collections::HashSet::new();
    resultats.retain(|r| vues.insert(r.watchlist_entry_id.clone()));
    Ok(resultats)
}

/// Recherche ponctuelle d'un doublon potentiel dans la base de la Coopec,
/// pour une identité saisie à la main (avant de créer un nouveau dossier,
/// par exemple). Seuls nom et prénoms sont obligatoires : contrairement à la
/// détection en lot (`identifiants_proches`, qui exige un identifiant proche
/// avant de comparer, pour tenir dans le budget d'une comparaison de toute la
/// base à toute la base), une recherche ponctuelle ne compare la saisie qu'à
/// chaque dossier une seule fois, donc le nom seul suffit à ouvrir la
/// comparaison complète ; NPI, numéro de pièce, téléphone et date de
/// naissance, s'ils sont renseignés, affinent seulement le score via
/// `confronter_rapprochement`.
fn rechercher_identite_doublons_inner(
    connection: &Connection,
    saisie: &IdentiteSaisie,
) -> Result<Vec<ReconciliationView>, String> {
    let saisie_identity = ClientIdentity {
        id: String::new(),
        coopec_id: String::new(),
        nom: saisie.nom.trim().to_string(),
        prenoms: saisie.prenoms.trim().to_string(),
        date_naissance: vider_si_vide(saisie.date_naissance.clone()),
        lieu_naissance: vider_si_vide(saisie.lieu_naissance.clone()),
        nationalite: vider_si_vide(saisie.nationalite.clone()),
        npi: vider_si_vide(saisie.npi.clone()),
        numero_piece: vider_si_vide(saisie.numero_piece.clone()),
        telephone: vider_si_vide(saisie.telephone.clone()),
    };
    let nom_saisie = saisie_identity.nom_complet();
    let candidats = fetch_client_identities(connection, None)?;

    let mut resultats: Vec<ReconciliationView> = candidats
        .into_iter()
        .filter_map(|existant| {
            let identifiant_proche = identifiants_proches(&saisie_identity, &existant);
            let (_, score_min_nom) = rapprocher_noms(&nom_saisie, &existant.nom_complet());
            if !identifiant_proche && score_min_nom < SEUIL_PROCHE_NOM {
                return None;
            }
            let (champs, fiabilite) = confronter_rapprochement(&saisie_identity, &existant);
            if fiabilite < SEUIL_SIGNALEMENT {
                return None;
            }
            Some(ReconciliationView {
                id: format!("radhoc_{}", existant.id),
                client_identity_a_id: String::new(),
                client_identity_b_id: existant.id.clone(),
                nom_complet_a: nom_saisie.clone(),
                nom_complet_b: existant.nom_complet(),
                fiabilite,
                champs,
                decision: None,
                decide_par: None,
                decide_le: None,
                detecte_le: String::new(),
            })
        })
        .collect();

    resultats.sort_by(|a, b| b.fiabilite.partial_cmp(&a.fiabilite).unwrap());
    Ok(resultats)
}

fn detect_sanctions_matches_inner(connection: &Connection) -> Result<usize, String> {
    let clients = fetch_client_identities(connection, None)?;
    let mut signales = 0;

    for client in &clients {
        let nom_client = client.nom_complet();
        let entries = fetch_watchlist_entries(connection, &nom_client)?;
        for entree in &entries {
            let (_, score_min_nom) = rapprocher_noms(&nom_client, &entree.nom_complet);
            if score_min_nom < SEUIL_PROCHE_NOM {
                continue;
            }
            let (champs, similarite) = confronter_sanctions(client, entree);
            if similarite < SEUIL_SIGNALEMENT {
                continue;
            }
            let champs_json = serde_json::to_string(&champs).map_err(|e| e.to_string())?;
            let id = format!("sm_{}_{}", client.id, entree.id);
            connection
                .execute(
                    "INSERT INTO sanctions_matches
                        (id, client_identity_id, watchlist_entry_id, similarite, champs_json, detecte_le)
                     VALUES (?1, ?2, ?3, ?4, ?5, CURRENT_TIMESTAMP)
                     ON CONFLICT(client_identity_id, watchlist_entry_id) DO UPDATE SET
                        similarite = excluded.similarite,
                        champs_json = excluded.champs_json,
                        detecte_le = excluded.detecte_le
                     WHERE sanctions_matches.decision IS NULL",
                    params![id, client.id, entree.id, similarite, champs_json],
                )
                .map_err(db_error)?;
            signales += 1;
        }
    }
    Ok(signales)
}

fn watchlist_health_inner(connection: &Connection) -> Result<Vec<WatchlistHealthView>, String> {
    let mut statement = connection
        .prepare(
            "SELECT libelle, autorite, juridiction, type_liste, version_liste,
                    synchronise_le, nb_entrees, statut
               FROM watchlist_sources
              ORDER BY type_liste, libelle",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, String>(7)?,
            ))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    Ok(rows
        .into_iter()
        .map(
            |(
                source,
                autorite,
                juridiction,
                type_liste,
                version_liste,
                synchronise_le,
                nb_entrees,
                statut,
            )| {
                let age_heures =
                    NaiveDateTime::parse_from_str(&synchronise_le, "%Y-%m-%d %H:%M:%S")
                        .ok()
                        .map(|instant| {
                            (Utc::now().naive_utc() - instant).num_minutes() as f64 / 60.0
                        })
                        .map(|age| age.max(0.0));
                // « Sans délai » vaut 24 h dans la loi uniforme. La fraîcheur est
                // une alerte d'exploitation, jamais une fausse assurance métier.
                let publication_valide = source != crate::watchlist_onu::SOURCE_ONU ||
                    chrono::NaiveDate::parse_from_str(version_liste.trim_start_matches("ONU-"), "%Y-%m-%d")
                        .is_ok_and(|d| (0..=7).contains(&(Utc::now().date_naive() - d).num_days()));
                let fraiche = statut == "succes" && publication_valide && age_heures.is_some_and(|age| age <= 24.0);
                WatchlistHealthView {
                    source,
                    autorite,
                    juridiction,
                    type_liste,
                    version_liste,
                    synchronise_le,
                    age_heures,
                    fraiche,
                    nb_entrees,
                    statut,
                }
            },
        )
        .collect())
}

fn detect_reconciliations_inner(connection: &Connection) -> Result<usize, String> {
    let clients = fetch_client_identities(connection, None)?;
    let mut signales = 0;

    for i in 0..clients.len() {
        for j in (i + 1)..clients.len() {
            let (a, b) = if clients[i].id < clients[j].id {
                (&clients[i], &clients[j])
            } else {
                (&clients[j], &clients[i])
            };
            if a.coopec_id != b.coopec_id {
                continue;
            }
            if !identifiants_proches(a, b) {
                continue;
            }
            let (champs, fiabilite) = confronter_rapprochement(a, b);
            if fiabilite < SEUIL_SIGNALEMENT {
                continue;
            }
            let champs_json = serde_json::to_string(&champs).map_err(|e| e.to_string())?;
            let id = format!("rc_{}_{}", a.id, b.id);
            connection
                .execute(
                    "INSERT INTO identity_reconciliations
                        (id, client_identity_a_id, client_identity_b_id, fiabilite, champs_json, detecte_le)
                     VALUES (?1, ?2, ?3, ?4, ?5, CURRENT_TIMESTAMP)
                     ON CONFLICT(client_identity_a_id, client_identity_b_id) DO UPDATE SET
                        fiabilite = excluded.fiabilite,
                        champs_json = excluded.champs_json,
                        detecte_le = excluded.detecte_le
                     WHERE identity_reconciliations.decision IS NULL
                        OR identity_reconciliations.decision = 'reporte'",
                    params![id, a.id, b.id, fiabilite, champs_json],
                )
                .map_err(db_error)?;
            signales += 1;
        }
    }
    Ok(signales)
}

fn list_sanctions_matches_inner(
    connection: &Connection,
    coopec_id: Option<&str>,
) -> Result<Vec<SanctionsMatchView>, String> {
    let sql = "SELECT sm.id, sm.client_identity_id, ci.nom, ci.prenoms,
                      sm.watchlist_entry_id, we.type_liste, we.source, we.version_liste, we.motif,
                      sm.similarite, sm.champs_json, sm.decision, sm.decision_motif,
                      sm.decide_par, sm.decide_le, sm.detecte_le
               FROM sanctions_matches sm
               JOIN client_identities ci ON ci.id = sm.client_identity_id
               JOIN watchlist_entries we ON we.id = sm.watchlist_entry_id
               WHERE (?1 IS NULL OR ci.coopec_id = ?1)
               ORDER BY sm.decision IS NOT NULL, sm.similarite DESC";
    let mut statement = connection.prepare(sql).map_err(db_error)?;
    let rows = statement
        .query_map([coopec_id], |row| {
            let champs_json: String = row.get(10)?;
            let nom: String = row.get(2)?;
            let prenoms: String = row.get(3)?;
            Ok((
                SanctionsMatchView {
                    id: row.get(0)?,
                    client_identity_id: row.get(1)?,
                    client_nom_complet: format!("{nom} {prenoms}"),
                    watchlist_entry_id: row.get(4)?,
                    type_liste: row.get(5)?,
                    source: row.get(6)?,
                    version_liste: row.get(7)?,
                    motif: row.get(8)?,
                    similarite: row.get(9)?,
                    champs: Vec::new(),
                    decision: row.get(11)?,
                    decision_motif: row.get(12)?,
                    decide_par: row.get(13)?,
                    decide_le: row.get(14)?,
                    detecte_le: row.get(15)?,
                },
                champs_json,
            ))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    rows.into_iter()
        .map(|(mut vue, champs_json)| {
            vue.champs = serde_json::from_str(&champs_json).map_err(|e| e.to_string())?;
            Ok(vue)
        })
        .collect()
}

fn list_reconciliations_inner(
    connection: &Connection,
    coopec_id: Option<&str>,
) -> Result<Vec<ReconciliationView>, String> {
    let sql = "SELECT ir.id, ir.client_identity_a_id, ca.nom, ca.prenoms,
                      ir.client_identity_b_id, cb.nom, cb.prenoms,
                      ir.fiabilite, ir.champs_json, ir.decision, ir.decide_par, ir.decide_le, ir.detecte_le
               FROM identity_reconciliations ir
               JOIN client_identities ca ON ca.id = ir.client_identity_a_id
               JOIN client_identities cb ON cb.id = ir.client_identity_b_id
               WHERE (?1 IS NULL OR ca.coopec_id = ?1)
               ORDER BY ir.decision IS NOT NULL, ir.fiabilite DESC";
    let mut statement = connection.prepare(sql).map_err(db_error)?;
    let rows = statement
        .query_map([coopec_id], |row| {
            let champs_json: String = row.get(8)?;
            let nom_a: String = row.get(2)?;
            let prenoms_a: String = row.get(3)?;
            let nom_b: String = row.get(5)?;
            let prenoms_b: String = row.get(6)?;
            Ok((
                ReconciliationView {
                    id: row.get(0)?,
                    client_identity_a_id: row.get(1)?,
                    nom_complet_a: format!("{nom_a} {prenoms_a}"),
                    client_identity_b_id: row.get(4)?,
                    nom_complet_b: format!("{nom_b} {prenoms_b}"),
                    fiabilite: row.get(7)?,
                    champs: Vec::new(),
                    decision: row.get(9)?,
                    decide_par: row.get(10)?,
                    decide_le: row.get(11)?,
                    detecte_le: row.get(12)?,
                },
                champs_json,
            ))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    rows.into_iter()
        .map(|(mut vue, champs_json)| {
            vue.champs = serde_json::from_str(&champs_json).map_err(|e| e.to_string())?;
            Ok(vue)
        })
        .collect()
}

// --- Pont vers le contrat des modules avals ---------------------------------
//
// `identification-module` (service NestJS/PostgreSQL séparé, voir
// Architecture_Module_Identification_.md §6.2) attend des modules SANCTIONS/
// PPE/RAPPROCHEMENT un signal `RetourModuleAvalDto` : identifiantDossier,
// moduleSource, typeSignal, motif, horodatage — soit écrit dans sa table
// `signaux_modules_avals`, soit posté sur son endpoint REST. Ce module tourne
// en Rust/SQLite embarqué dans le poste de l'agent, pas en HTTP/Postgres ; ce
// qui suit ne fait qu'exprimer nos décisions confirmées dans ce vocabulaire
// exact, pour que la jonction future (appel HTTP ou export) n'ait qu'un
// transport à écrire, jamais une nouvelle traduction métier. Aucun appel
// réseau ici, aucune écriture dans la base de l'autre module.
//
// Un signal n'est émis qu'après décision humaine (`confirmee` / `fusion`),
// jamais à la détection seule : c'est la décision de l'agent qui devient le
// fait transmis, pas un score. Cohérent avec la règle « le système ne bloque
// jamais seul » (voir project_decisions_tranchees, mémoire).

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ModuleSourceAval {
    Sanctions,
    Ppe,
    Rapprochement,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TypeSignalAval {
    Bloquant,
    Surveillance,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalModuleAval {
    pub identifiant_dossier: String,
    pub module_source: ModuleSourceAval,
    pub type_signal: TypeSignalAval,
    pub motif: serde_json::Value,
    pub horodatage: String,
}

/// `identification-module` identifie un dossier par son propre id Postgres,
/// que ce module n'a aucun moyen de connaître (aucune liaison entre les deux
/// bases aujourd'hui, voir project_vigie_coop, mémoire). En attendant cette
/// liaison, le meilleur identifiant disponible ici sert de clé de pont : NPI
/// (stable) en priorité, numéro de pièce à défaut, id interne en dernier
/// recours. À remplacer par le véritable identifiantDossier dès que
/// l'inscription et l'identité partageront une clé commune.
fn identifiant_dossier_pont(client: &ClientIdentity) -> String {
    client
        .npi
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            client
                .numero_piece
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .map(str::to_string)
        .unwrap_or_else(|| client.id.clone())
}

/// SQLite `CURRENT_TIMESTAMP` rend `AAAA-MM-JJ HH:MM:SS` (UTC, sans zone) ;
/// le contrat attend une date ISO 8601.
fn horodatage_iso(valeur_sqlite: &str) -> String {
    format!("{}Z", valeur_sqlite.replace(' ', "T"))
}

fn signaux_sanctions_confirmes(connection: &Connection) -> Result<Vec<SignalModuleAval>, String> {
    let sql = "SELECT sm.champs_json, sm.similarite, sm.decide_par, sm.decide_le,
                      we.source, we.motif, we.type_liste,
                      ci.id, ci.npi, ci.numero_piece
               FROM sanctions_matches sm
               JOIN client_identities ci ON ci.id = sm.client_identity_id
               JOIN watchlist_entries we ON we.id = sm.watchlist_entry_id
               WHERE sm.decision = 'confirmee'";
    let mut statement = connection.prepare(sql).map_err(db_error)?;
    let signaux = statement
        .query_map([], |row| {
            let champs_json: String = row.get(0)?;
            let similarite: f64 = row.get(1)?;
            let decide_par: String = row.get(2)?;
            let decide_le: String = row.get(3)?;
            let source: String = row.get(4)?;
            let motif_liste: String = row.get(5)?;
            let type_liste: String = row.get(6)?;
            let client = ClientIdentity {
                id: row.get(7)?,
                coopec_id: String::new(),
                nom: String::new(),
                prenoms: String::new(),
                date_naissance: None,
                lieu_naissance: None,
                nationalite: None,
                npi: row.get(8)?,
                numero_piece: row.get(9)?,
                telephone: None,
            };
            Ok((
                champs_json,
                similarite,
                decide_par,
                decide_le,
                source,
                motif_liste,
                type_liste,
                client,
            ))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?
        .into_iter()
        .map(
            |(
                champs_json,
                similarite,
                decide_par,
                decide_le,
                source,
                motif_liste,
                type_liste,
                client,
            )| {
                let champs: Vec<ChampComparaison> =
                    serde_json::from_str(&champs_json).map_err(|e| e.to_string())?;
                // Distinction non négociable (art. 25 vs art. 29, audit du
                // 18/09/2026) : une correspondance de SANCTIONS confirmée est
                // bloquante ; une correspondance PPE confirmée ne l'est jamais,
                // elle déclenche seulement une vigilance renforcée à instruire.
                let (module_source, type_signal) = if type_liste == "ppe" {
                    (ModuleSourceAval::Ppe, TypeSignalAval::Surveillance)
                } else {
                    (ModuleSourceAval::Sanctions, TypeSignalAval::Bloquant)
                };
                Ok(SignalModuleAval {
                    identifiant_dossier: identifiant_dossier_pont(&client),
                    module_source,
                    type_signal,
                    motif: serde_json::json!({
                        "source": source,
                        "motifListe": motif_liste,
                        "similarite": similarite,
                        "champs": champs,
                        "decidePar": decide_par,
                    }),
                    horodatage: horodatage_iso(&decide_le),
                })
            },
        )
        .collect::<Result<Vec<_>, String>>()?;
    Ok(signaux)
}

fn signaux_rapprochements_confirmes(
    connection: &Connection,
) -> Result<Vec<SignalModuleAval>, String> {
    let sql = "SELECT ir.champs_json, ir.fiabilite, ir.decide_par, ir.decide_le,
                      ca.id, ca.npi, ca.numero_piece,
                      cb.id, cb.npi, cb.numero_piece
               FROM identity_reconciliations ir
               JOIN client_identities ca ON ca.id = ir.client_identity_a_id
               JOIN client_identities cb ON cb.id = ir.client_identity_b_id
               WHERE ir.decision = 'fusion'";
    let mut statement = connection.prepare(sql).map_err(db_error)?;
    let signaux = statement
        .query_map([], |row| {
            let champs_json: String = row.get(0)?;
            let fiabilite: f64 = row.get(1)?;
            let decide_par: String = row.get(2)?;
            let decide_le: String = row.get(3)?;
            let client_a = ClientIdentity {
                id: row.get(4)?,
                coopec_id: String::new(),
                nom: String::new(),
                prenoms: String::new(),
                date_naissance: None,
                lieu_naissance: None,
                nationalite: None,
                npi: row.get(5)?,
                numero_piece: row.get(6)?,
                telephone: None,
            };
            let id_dossier_b = identifiant_dossier_pont(&ClientIdentity {
                id: row.get(7)?,
                coopec_id: String::new(),
                nom: String::new(),
                prenoms: String::new(),
                date_naissance: None,
                lieu_naissance: None,
                nationalite: None,
                npi: row.get(8)?,
                numero_piece: row.get(9)?,
                telephone: None,
            });
            Ok((
                champs_json,
                fiabilite,
                decide_par,
                decide_le,
                client_a,
                id_dossier_b,
            ))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?
        .into_iter()
        .map(
            |(champs_json, fiabilite, decide_par, decide_le, client_a, id_dossier_b)| {
                let champs: Vec<ChampComparaison> =
                    serde_json::from_str(&champs_json).map_err(|e| e.to_string())?;
                Ok(SignalModuleAval {
                    identifiant_dossier: identifiant_dossier_pont(&client_a),
                    module_source: ModuleSourceAval::Rapprochement,
                    // Un rapprochement confirmé consolide deux dossiers d'une même
                    // personne ; ce n'est pas en soi un motif légal de blocage
                    // (contrairement à une correspondance de sanctions), donc
                    // SURVEILLANCE plutôt que BLOQUANT — à charge du module
                    // d'identification de décider de la suite.
                    type_signal: TypeSignalAval::Surveillance,
                    motif: serde_json::json!({
                        "identifiantDossierRapproche": id_dossier_b,
                        "fiabilite": fiabilite,
                        "champs": champs,
                        "decidePar": decide_par,
                    }),
                    horodatage: horodatage_iso(&decide_le),
                })
            },
        )
        .collect::<Result<Vec<_>, String>>()?;
    Ok(signaux)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jaro_winkler_reconnait_les_vecteurs_classiques() {
        // Vecteurs de référence de l'article original de Winkler (1990).
        assert!((jaro_winkler("MARTHA", "MARHTA") - 0.961).abs() < 0.005);
        assert!((jaro_winkler("DIXON", "DICKSONX") - 0.813).abs() < 0.005);
        assert_eq!(jaro_winkler("JEAN", "JEAN"), 1.0);
    }

    #[test]
    fn levenshtein_compte_les_editions() {
        assert_eq!(levenshtein("KOFFI", "KOFI"), 1);
        assert_eq!(levenshtein("DOSSOU", "DOSSOU"), 0);
    }

    #[test]
    fn rapprocher_noms_rejette_le_simple_patronyme_commun() {
        // Cas d'audit du 18/09/2026 (prototype IdentificationPPE_Sanction) :
        // un Jaro-Winkler sur la chaîne complète rapproche à tort deux
        // personnes qui ne partagent qu'un patronyme, fréquent au Bénin.
        let (_, min_soglo) = rapprocher_noms("SOGLO Pierre", "SOGLO Bernadette");
        assert!(
            min_soglo < 0.7,
            "score_min trop haut pour un simple patronyme commun : {min_soglo}"
        );

        let (_, min_sans_rapport) = rapprocher_noms("DOSSOU Rachelle", "ADJOVI Marcel");
        assert!(min_sans_rapport < 0.7);
    }

    #[test]
    fn rapprocher_noms_insensible_a_lordre_et_aux_variantes_phonetiques() {
        let (global, min) = rapprocher_noms("KOFFI Jean", "Jean KOFFI");
        assert!(global > 0.99 && min > 0.99);

        let (_, min) = rapprocher_noms("Houngbédji Paul", "Paul Hungbedji");
        assert!(min > 0.9, "variantes fon/yoruba non reconnues : {min}");

        let (_, min) = rapprocher_noms("Houngbédji Paul", "Paul Hounbedji");
        assert!(min > 0.9, "variantes fon/yoruba non reconnues : {min}");
    }

    #[test]
    fn similarite_composant_traite_les_initiales_avec_indulgence() {
        assert_eq!(similarite_composant("a", "adjoua"), 1.0);
        assert_eq!(similarite_composant("a", "bernadette"), 0.0);
    }

    #[test]
    fn sanctions_retrouve_les_deux_cas_de_la_maquette() {
        let state = IdentityState::in_memory().expect("base identité");
        let signales = state
            .detect_sanctions_matches()
            .expect("détection sanctions");
        assert!(signales >= 2);

        let vues = state.list_sanctions_matches(None).expect("liste sanctions");
        let koffi = vues
            .iter()
            .find(|v| v.client_identity_id == "ci_koffi")
            .expect("KOFFI Jean doit apparaître face à la liste ONU");
        assert_eq!(koffi.watchlist_entry_id, "wl-onu-2253-01");
        assert!(koffi.similarite >= SEUIL_SIGNALEMENT);
        let champ_nom = koffi
            .champs
            .iter()
            .find(|c| c.libelle == "Nom et prénoms")
            .unwrap();
        // KOFFI/KOFI : consonne doublée réduite par la normalisation phonétique
        // fon/yoruba, donc composants identiques (Exact), pas seulement proches.
        assert_eq!(champ_nom.verdict, Verdict::Exact);
        assert!(champ_nom.jaro_winkler.unwrap() > 0.9);

        let adjovi = vues
            .iter()
            .find(|v| v.client_identity_id == "ci_adjovi")
            .expect("ADJOVI Marie Chantal doit apparaître face à la liste PPE");
        let champ_date = adjovi
            .champs
            .iter()
            .find(|c| c.libelle == "Date de naissance")
            .unwrap();
        assert_eq!(champ_date.verdict, Verdict::Different);

        // Un client sans aucune ressemblance ne doit jamais apparaître.
        assert!(!vues.iter().any(|v| v.client_identity_id == "ci_soglo"));
    }

    #[test]
    fn criblage_ponctuel_retrouve_une_identite_saisie_a_la_main() {
        let state = IdentityState::in_memory().expect("base identité");
        // Rejoue le cas KOFFI Jean / liste ONU (005_identity_matching_seed.sql),
        // mais sans passer par un dossier client déjà en base : exactement le
        // cas d'un visiteur ou d'un bénéficiaire de virement qui n'a pas encore
        // de dossier.
        let saisie = IdentiteSaisie {
            nom: "KOFFI".to_string(),
            prenoms: "Jean".to_string(),
            date_naissance: Some("1979-03-14".to_string()),
            lieu_naissance: Some("Abomey-Calavi".to_string()),
            nationalite: Some("Béninoise".to_string()),
            npi: None,
            numero_piece: Some("B-9988776".to_string()),
            telephone: None,
        };
        let resultats = state.cribler_identite(&saisie).expect("criblage");
        let onu = resultats
            .iter()
            .find(|v| v.watchlist_entry_id == "wl-onu-2253-01")
            .expect("la liste ONU doit ressortir pour cette identité saisie à la main");
        assert!(onu.similarite >= SEUIL_SIGNALEMENT);
        assert_eq!(onu.client_identity_id, "", "identité ad hoc, non liée à un dossier client");

        // Un numéro de pièce n'apparaît jamais sur une liste réglementaire :
        // le saisir ne doit ni aider ni pénaliser la correspondance, seulement
        // s'afficher comme non renseigné côté liste.
        let champ_piece = onu
            .champs
            .iter()
            .find(|c| c.libelle == "Numéro de pièce")
            .unwrap();
        assert_eq!(champ_piece.verdict, Verdict::Absent);
    }

    #[test]
    fn criblage_ponctuel_homonyme_sans_ressemblance_ne_ressort_pas() {
        let state = IdentityState::in_memory().expect("base identité");
        let saisie = IdentiteSaisie {
            nom: "SOGLO".to_string(),
            prenoms: "Paul".to_string(),
            date_naissance: None,
            lieu_naissance: None,
            nationalite: None,
            npi: None,
            numero_piece: None,
            telephone: None,
        };
        let resultats = state.cribler_identite(&saisie).expect("criblage");
        assert!(
            resultats.is_empty(),
            "un nom sans aucune entrée de liste proche ne doit rien retourner"
        );
    }

    #[test]
    fn recherche_doublons_le_nom_seul_suffit_avant_creation() {
        let state = IdentityState::in_memory().expect("base identité");
        // Un agent s'apprête à ouvrir un dossier pour cette personne et vérifie
        // d'abord si elle n'a pas déjà un dossier sous une autre orthographe
        // (cas HOUNGBÉDJI/HUNGBEDJI de 005_identity_matching_seed.sql), sans
        // connaître le moindre identifiant de cette personne : seuls nom et
        // prénoms sont obligatoires dans ce formulaire.
        let saisie = IdentiteSaisie {
            nom: "HOUNGBEDJI".to_string(),
            prenoms: "Cécile".to_string(),
            date_naissance: None,
            lieu_naissance: None,
            nationalite: None,
            npi: None,
            numero_piece: None,
            telephone: None,
        };
        let resultats = state
            .rechercher_identite_doublons(&saisie)
            .expect("recherche doublons");
        assert!(
            resultats.iter().any(|r| r.client_identity_b_id == "ci_houngbedji_1"),
            "le dossier HOUNGBÉDJI existant doit ressortir sur le nom seul"
        );
        assert!(
            resultats.iter().any(|r| r.client_identity_b_id == "ci_houngbedji_2"),
            "le second dossier HOUNGBEDJI existant doit aussi ressortir"
        );
        assert!(resultats.iter().all(|r| r.client_identity_a_id.is_empty()));
    }

    #[test]
    fn recherche_doublons_un_nom_sans_ressemblance_ne_ressort_pas() {
        let state = IdentityState::in_memory().expect("base identité");
        let saisie = IdentiteSaisie {
            nom: "ZINSOU".to_string(),
            prenoms: "Grégoire".to_string(),
            date_naissance: None,
            lieu_naissance: None,
            nationalite: None,
            npi: None,
            numero_piece: None,
            telephone: None,
        };
        let resultats = state
            .rechercher_identite_doublons(&saisie)
            .expect("recherche doublons");
        assert!(
            resultats.is_empty(),
            "un nom sans aucun dossier proche ne doit rien retourner"
        );
    }

    #[test]
    fn rapprochement_retrouve_les_deux_doublons_potentiels() {
        let state = IdentityState::in_memory().expect("base identité");
        let signales = state
            .detect_identity_reconciliations()
            .expect("détection rapprochements");
        assert!(signales >= 2);

        let vues = state
            .list_identity_reconciliations(None)
            .expect("liste rapprochements");

        let houngbedji = vues
            .iter()
            .find(|v| {
                v.client_identity_a_id == "ci_houngbedji_1"
                    && v.client_identity_b_id == "ci_houngbedji_2"
            })
            .expect("le doublon HOUNGBEDJI doit être détecté");
        assert!(
            houngbedji.fiabilite > 0.7,
            "fiabilité trop faible : {}",
            houngbedji.fiabilite
        );
        let champ_tel = houngbedji
            .champs
            .iter()
            .find(|c| c.libelle == "Téléphone")
            .unwrap();
        assert_eq!(champ_tel.verdict, Verdict::Exact);

        let dossou = vues
            .iter()
            .find(|v| {
                v.client_identity_a_id == "ci_dossou_1" && v.client_identity_b_id == "ci_dossou_2"
            })
            .expect("l'homonymie DOSSOU doit être détectée malgré des coordonnées différentes");
        assert!(
            dossou.fiabilite < houngbedji.fiabilite,
            "un simple homonyme doit peser moins qu'un doublon corroboré"
        );
        let champ_tel = dossou
            .champs
            .iter()
            .find(|c| c.libelle == "Téléphone")
            .unwrap();
        assert_eq!(champ_tel.verdict, Verdict::Different);

        // Aucun rapprochement ne doit relier deux clients qui ne partagent et
        // n'approchent aucun identifiant.
        assert!(!vues.iter().any(|v| {
            [&v.client_identity_a_id, &v.client_identity_b_id]
                .iter()
                .any(|id| id.as_str() == "ci_soglo")
        }));
    }

    #[test]
    fn decision_gele_la_ligne_et_empeche_une_nouvelle_decision() {
        let state = IdentityState::in_memory().expect("base identité");
        state.detect_identity_reconciliations().expect("détection");
        let avant = state
            .list_identity_reconciliations(None)
            .expect("liste avant");
        let cible = avant
            .iter()
            .find(|v| v.client_identity_a_id == "ci_dossou_1")
            .expect("cas Dossou présent");

        state
            .decide_identity_reconciliation(&cible.id, "distinctes", "KOSSOU A.")
            .expect("décision acceptée");

        let apres = state
            .list_identity_reconciliations(None)
            .expect("liste après décision");
        let decide = apres.iter().find(|v| v.id == cible.id).unwrap();
        assert_eq!(decide.decision.as_deref(), Some("distinctes"));
        assert_eq!(decide.decide_par.as_deref(), Some("KOSSOU A."));

        let refus = state.decide_identity_reconciliation(&cible.id, "fusion", "ZINSOU M.");
        assert!(
            refus.is_err(),
            "une décision déjà tranchée (hors report) ne doit plus pouvoir être modifiée"
        );

        // Une nouvelle détection ne doit pas effacer la décision déjà prise.
        state
            .detect_identity_reconciliations()
            .expect("re-détection");
        let apres_redetection = state
            .list_identity_reconciliations(None)
            .expect("liste après re-détection");
        let toujours_decide = apres_redetection.iter().find(|v| v.id == cible.id).unwrap();
        assert_eq!(toujours_decide.decision.as_deref(), Some("distinctes"));
    }

    #[test]
    fn decision_reportee_reste_modifiable() {
        let state = IdentityState::in_memory().expect("base identité");
        state.detect_identity_reconciliations().expect("détection");
        let avant = state
            .list_identity_reconciliations(None)
            .expect("liste avant");
        let cible = avant
            .iter()
            .find(|v| v.client_identity_a_id == "ci_dossou_1")
            .unwrap();

        state
            .decide_identity_reconciliation(&cible.id, "reporte", "KOSSOU A.")
            .expect("report accepté");
        state
            .decide_identity_reconciliation(&cible.id, "distinctes", "KOSSOU A.")
            .expect("un cas reporté doit rester modifiable");
    }

    #[test]
    fn seules_les_fusions_confirmees_forment_un_groupe() {
        let state = IdentityState::in_memory().expect("base identité");
        state.detect_identity_reconciliations().expect("détection");

        // Tant qu'aucun agent n'a tranché, rien n'est consolidé : un score de
        // rapprochement ne suffit jamais à fusionner deux dossiers.
        assert!(state.groupes_identite().expect("groupes").is_empty());

        let candidats = state.list_identity_reconciliations(None).expect("liste");
        let houngbedji = candidats
            .iter()
            .find(|v| v.client_identity_a_id == "ci_houngbedji_1")
            .unwrap();
        state
            .decide_identity_reconciliation(&houngbedji.id, "fusion", "KOSSOU A.")
            .expect("fusion confirmée");

        let groupes = state.groupes_identite().expect("groupes après fusion");
        assert_eq!(groupes.len(), 1);
        assert_eq!(groupes[0].membres.len(), 2);
        assert_eq!(groupes[0].id, "grp_ci_houngbedji_1");
        assert!(
            groupes[0].cles_pont.iter().any(|c| c == "198703140184730"),
            "le groupe doit exposer les identifiants forts de ses membres : {:?}",
            groupes[0].cles_pont
        );
    }

    #[test]
    fn annulation_fusion_motivee_et_unique() {
        let state = IdentityState::in_memory().unwrap();
        state.detect_identity_reconciliations().unwrap();
        let id = state.list_identity_reconciliations(None).unwrap()[0].id.clone();
        state.decide_identity_reconciliation(&id, "fusion", "Test").unwrap();
        assert!(state.annuler_fusion(&id, "Test", " ").is_err());
        assert_eq!(state.groupes_identite().unwrap().len(),1);
        state.annuler_fusion(&id,"Test","Homonyme confirmé").unwrap();
        assert!(state.groupes_identite().unwrap().is_empty());
        assert!(state.annuler_fusion(&id,"Test","bis").is_err());
    }

    #[test]
    fn les_fusions_en_chaine_ne_donnent_quun_seul_groupe() {
        let state = IdentityState::in_memory().expect("base identité");
        let connection = state.connection.lock().expect("verrou");

        // A fusionné avec B, puis B fusionné avec C : les trois dossiers
        // décrivent la même personne, pas deux paires distinctes.
        connection
            .execute_batch(
                "INSERT INTO identity_reconciliations
                    (id, client_identity_a_id, client_identity_b_id, fiabilite, champs_json,
                     decision, decide_par, decide_le, detecte_le)
                 VALUES
                    ('r1', 'ci_agossou', 'ci_koffi', 0.9, '[]', 'fusion', 'KOSSOU A.', '2026-09-18', '2026-09-18'),
                    ('r2', 'ci_koffi', 'ci_soglo', 0.9, '[]', 'fusion', 'KOSSOU A.', '2026-09-18', '2026-09-18');",
            )
            .expect("fusions en chaîne");
        drop(connection);

        let groupes = state.groupes_identite().expect("groupes");
        assert_eq!(groupes.len(), 1, "trois dossiers liés en chaîne forment un seul groupe");
        assert_eq!(groupes[0].membres.len(), 3);
    }

    #[test]
    fn signaux_module_aval_ne_contiennent_que_les_decisions_confirmees() {
        let state = IdentityState::in_memory().expect("base identité");
        state
            .detect_sanctions_matches()
            .expect("détection sanctions");
        state
            .detect_identity_reconciliations()
            .expect("détection rapprochements");

        // Rien avant décision : le système ne signale jamais un simple score.
        assert!(state
            .signaux_module_aval()
            .expect("signaux vides")
            .is_empty());

        let sanctions = state.list_sanctions_matches(None).expect("liste sanctions");
        let koffi = sanctions
            .iter()
            .find(|v| v.client_identity_id == "ci_koffi")
            .unwrap();
        state
            .decide_sanctions_match(
                &koffi.id,
                "confirmee",
                "KOSSOU A.",
                "Identité vérifiée sur pièces",
            )
            .expect("confirmation");
        let adjovi = sanctions
            .iter()
            .find(|v| v.client_identity_id == "ci_adjovi")
            .unwrap();
        state
            .decide_sanctions_match(
                &adjovi.id,
                "confirmee",
                "KOSSOU A.",
                "Identité vérifiée sur pièces",
            )
            .expect("confirmation PPE");

        let rapprochements = state
            .list_identity_reconciliations(None)
            .expect("liste rapprochements");
        let houngbedji = rapprochements
            .iter()
            .find(|v| v.client_identity_a_id == "ci_houngbedji_1")
            .unwrap();
        state
            .decide_identity_reconciliation(&houngbedji.id, "fusion", "KOSSOU A.")
            .expect("fusion");
        let dossou = rapprochements
            .iter()
            .find(|v| v.client_identity_a_id == "ci_dossou_1")
            .unwrap();
        state
            .decide_identity_reconciliation(&dossou.id, "distinctes", "KOSSOU A.")
            .expect("distinctes");

        let signaux = state
            .signaux_module_aval()
            .expect("signaux après décisions");
        assert_eq!(
            signaux.len(),
            3,
            "seules les décisions confirmee/fusion produisent un signal"
        );

        let signal_sanctions = signaux
            .iter()
            .find(|s| matches!(s.module_source, ModuleSourceAval::Sanctions))
            .expect("signal sanctions présent");
        assert!(matches!(
            signal_sanctions.type_signal,
            TypeSignalAval::Bloquant
        ));
        assert_eq!(
            signal_sanctions.identifiant_dossier, "197903140184729",
            "doit utiliser le NPI comme clé de pont"
        );
        assert!(signal_sanctions.horodatage.ends_with('Z'));
        assert!(signal_sanctions.horodatage.contains('T'));

        // Distinction non négociable (art. 25 vs art. 29) : une correspondance
        // PPE confirmée n'est JAMAIS bloquante, contrairement à une sanction.
        let signal_ppe = signaux
            .iter()
            .find(|s| matches!(s.module_source, ModuleSourceAval::Ppe))
            .expect("signal PPE présent");
        assert!(
            matches!(signal_ppe.type_signal, TypeSignalAval::Surveillance),
            "une correspondance PPE ne doit jamais produire BLOQUANT"
        );

        let signal_rapprochement = signaux
            .iter()
            .find(|s| matches!(s.module_source, ModuleSourceAval::Rapprochement))
            .expect("signal rapprochement présent");
        assert!(matches!(
            signal_rapprochement.type_signal,
            TypeSignalAval::Surveillance
        ));
        // ci_houngbedji_1 (dossier a, id le plus petit alphabétiquement) porte un NPI dans les données de démo.
        assert_eq!(signal_rapprochement.identifiant_dossier, "198703140184730");
    }
}

#[cfg(test)]
mod tests_import_onu {
    use super::*;

    /// Import de l'instantané officiel embarqué. Ce test porte sur les vraies
    /// données de l'ONU, pas sur un extrait : c'est la seule façon de vérifier
    /// que le fichier tel qu'il est publié reste lisible par le module.
    #[test]
    fn actualisation_onu_refuse_retour_en_arriere_et_xml_invalide() {
        let state = IdentityState::in_memory().unwrap();
        state.importer_liste_onu(LISTE_ONU_EMBARQUEE).unwrap();
        let version = || state.watchlist_health().unwrap().into_iter()
            .find(|s| s.source == crate::watchlist_onu::SOURCE_ONU).unwrap().version_liste;
        let avant = version();
        assert!(state.charger_onu_recente("<vide/>").is_err());
        let ancienne = LISTE_ONU_EMBARQUEE.replacen("dateGenerated=\"20", "dateGenerated=\"19", 1);
        assert!(state.charger_onu_recente(&ancienne).is_err());
        assert_eq!(version(), avant);
    }

    #[test]
    fn importe_la_liste_onu_embarquee() {
        let state = IdentityState::in_memory().expect("base identité");
        let resultat = state
            .importer_liste_onu(LISTE_ONU_EMBARQUEE)
            .expect("import de la liste embarquée");

        assert!(
            resultat.personnes > 500 && resultat.entites > 200,
            "liste anormalement courte : {} personnes, {} entités",
            resultat.personnes,
            resultat.entites
        );
        // Chaque inscrit apporte ses alias : l'index doit être nettement plus
        // fourni que le nombre d'inscrits, sinon les alias ont été perdus.
        assert!(resultat.noms_indexes > resultat.personnes + resultat.entites);
        assert!(resultat.version.starts_with("ONU-"));
    }

    /// Un référentiel de cette taille ne doit ni ralentir le criblage ni
    /// noyer l'agent : le filtre phonétique ne compare finement que les
    /// candidats déjà resserrés.
    #[test]
    fn le_criblage_reste_exploitable_avec_la_liste_reelle() {
        let state = IdentityState::in_memory().expect("base identité");
        state
            .importer_liste_onu(LISTE_ONU_EMBARQUEE)
            .expect("import de la liste embarquée");
        state.detect_sanctions_matches().expect("détection");

        let vues = state.list_sanctions_matches(None).expect("liste");
        assert!(
            vues.len() < 15,
            "{} correspondances sur douze clients de démonstration : le seuil laisse passer trop d'homonymies",
            vues.len()
        );
        // Le cas de démonstration reste identifiable comme fictif à côté des
        // inscriptions réelles.
        let demo = vues
            .iter()
            .find(|v| v.client_identity_id == "ci_koffi")
            .expect("le cas de démonstration doit rester détecté");
        assert!(demo.source.contains("fictif"));
    }

    /// Résultats annoncés aux testeurs (guide de test, écran Listes).
    #[test]
    fn guide_testeurs_recherche_sur_la_liste_onu() {
        let state = IdentityState::open(Path::new(":memory:"), true).expect("base identité");
        let chercher = |nom: &str, prenoms: &str| {
            state
                .cribler_identite(&IdentiteSaisie {
                    nom: nom.into(),
                    prenoms: prenoms.into(),
                    date_naissance: None,
                    lieu_naissance: None,
                    nationalite: None,
                    npi: None,
                    numero_piece: None,
                    telephone: None,
                })
                .expect("criblage")
        };
        // Nom inversé par rapport à la liste officielle : trouvé quand même.
        for (nom, prenoms) in [("SOLEIMANI", "Qasem"), ("QASEM", "Soleimani")] {
            let vues = chercher(nom, prenoms);
            assert!(vues.iter().any(|v| v.type_liste == "sanction"), "{nom} {prenoms} : {} résultat(s)", vues.len());
        }
        assert!(chercher("ZINSOUVI", "Mahoutondji").is_empty());
    }

    /// Installation sans jeux fictifs : aucune identité,
    /// Coopec ni inscription fictive, mais la liste ONU embarquée et sa
    /// source sont bien chargées par le même chemin que l'application.
    #[test]
    fn sans_demo_la_base_identite_ne_garde_que_le_referentiel_onu() {
        let state = IdentityState::open(Path::new(":memory:"), false).expect("base sans démo");
        let connection = state.connection.lock().expect("verrou");
        let compter = |sql: &str| -> i64 {
            connection.query_row(sql, [], |row| row.get(0)).expect("comptage")
        };

        assert_eq!(compter("SELECT COUNT(*) FROM client_identities"), 0);
        assert_eq!(compter("SELECT COUNT(*) FROM coopecs"), 0);
        assert_eq!(
            compter(
                "SELECT COUNT(*) FROM watchlist_entries
                  WHERE source LIKE '%fictif%' OR version_liste LIKE 'DEMO-%'"
            ),
            0
        );

        let onu: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM watchlist_entries WHERE source = ?1",
                params![crate::watchlist_onu::SOURCE_ONU],
                |row| row.get(0),
            )
            .expect("comptage ONU");
        assert!(onu > 500, "liste ONU embarquée non chargée : {onu} entrées");
        let sources: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM watchlist_sources WHERE id = ?1",
                params![crate::watchlist_onu::SOURCE_ONU],
                |row| row.get(0),
            )
            .expect("comptage sources");
        assert_eq!(sources, 1, "la source ONU doit figurer dans l'état des sources");
    }
}
