// Détection de réseaux de comptes sur les opérations de la base centrale :
// règles M01 (convergence d'émetteurs), M02 (dispersion), M04 (les fonds ne
// s'arrêtent pas) et M07 (retrait rapide) du catalogue.
//
// Le point de départ est toujours une convergence ou une dispersion anormale
// pour le compte lui-même ; M04 et M07 ne font que la qualifier. Seules, elles
// signaleraient tout client qui retire son salaire.
//
// Ce sont des indicateurs de risque, pas des obligations légales : le calcul
// donne des faits datés et un graphe, l'agent conclut.
//
// Mandataires (règle I02) : une personne qui a procuration sur plusieurs
// comptes les relie, même sans aucun virement entre eux. Voir
// `ajouter_mandataires` plus bas.
//
// Limites : un dépôt d'espèces ne porte pas de contrepartie et n'entre donc
// pas dans la convergence ; les chaînes de plusieurs relais (G01) et les
// cycles (G03) ne sont pas cherchés.

use chrono::{Duration, NaiveDateTime};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Nombre de contreparties distinctes en 24 h à partir duquel on regarde.
const MIN_CONTREPARTIES: usize = 5;
/// ... et multiple de l'habitude du compte à atteindre : un employeur qui paie
/// huit salaires chaque mois n'est pas signalé.
const MULTIPLE_HABITUDE: usize = 2;
const PART_TRANSIT: f64 = 0.8;
const JOURS_OBSERVES: i64 = 90;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Nature {
    VirementRecu,
    VirementEmis,
    Depot,
    Retrait,
}

#[derive(Debug, Clone)]
pub struct Operation {
    pub compte: String,
    pub le: NaiveDateTime,
    pub nature: Nature,
    pub montant: f64,
    pub contrepartie: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Titulaire {
    pub nom: String,
    /// NPI ou RCCM : un virement entre deux comptes d'une même personne n'est
    /// pas un versement de tiers.
    pub identifiant: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Noeud {
    pub id: String,
    pub nom: String,
    pub compte: Option<String>,
    pub role: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lien {
    pub source: String,
    pub cible: String,
    pub montant: f64,
    /// Premier virement du lien, AAAA-MM-JJTHH:MM:SS.
    pub le: String,
    pub nombre: usize,
    /// `virement` : argent passé de la source à la cible ; `mandat` : la
    /// source (un mandataire) a procuration sur le compte cible.
    pub nature: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReseauDetecte {
    pub compte: String,
    pub gravite: String,
    pub categorie: String,
    /// Codes du catalogue, dans l'ordre.
    pub regles: Vec<String>,
    pub motifs: Vec<String>,
    /// Fonds collectés, ou à défaut distribués.
    pub montant: f64,
    pub noeuds: Vec<Noeud>,
    pub liens: Vec<Lien>,
}

/// Plus forte convergence (ou dispersion) anormale d'un compte sur 24 h.
struct Rafale<'a> {
    virements: Vec<&'a Operation>,
    distinctes: usize,
    habitude: usize,
    total: f64,
}

impl Rafale<'_> {
    fn debut(&self) -> NaiveDateTime {
        self.virements[0].le
    }
    fn fin(&self) -> NaiveDateTime {
        self.virements[self.virements.len() - 1].le
    }
}

fn cle(texte: &str) -> String {
    texte.trim().to_uppercase()
}

/// `virements` : d'un seul sens, triés par date, avec contrepartie.
fn rafale<'a>(virements: &[&'a Operation], observe_depuis: NaiveDateTime) -> Option<Rafale<'a>> {
    let jour = Duration::hours(24);
    let cles: Vec<String> = virements.iter().map(|o| cle(o.contrepartie.as_deref().unwrap_or(""))).collect();
    // Fenêtre [i, fins[i]) : moins de 24 h à partir du virement i.
    let mut comptees: HashMap<&str, usize> = HashMap::new();
    let mut distinctes = vec![0; virements.len()];
    let mut fins = vec![0; virements.len()];
    let mut j = 0;
    for i in 0..virements.len() {
        while j < virements.len() && virements[j].le < virements[i].le + jour {
            *comptees.entry(&cles[j]).or_default() += 1;
            j += 1;
        }
        distinctes[i] = comptees.len();
        fins[i] = j;
        if let Some(n) = comptees.get_mut(cles[i].as_str()) {
            *n -= 1;
            if *n == 0 {
                comptees.remove(cles[i].as_str());
            }
        }
    }

    let mut meilleure: Option<(usize, usize)> = None;
    let (mut habitude, mut k) = (0, 0);
    for i in 0..virements.len() {
        // Habitude : fenêtres entièrement closes avant celle-ci.
        while virements[k].le + jour <= virements[i].le {
            habitude = habitude.max(distinctes[k]);
            k += 1;
        }
        let anormal = distinctes[i] >= MIN_CONTREPARTIES && distinctes[i] >= MULTIPLE_HABITUDE * habitude;
        if anormal && virements[i].le >= observe_depuis && meilleure.is_none_or(|(m, _)| distinctes[i] > distinctes[m]) {
            meilleure = Some((i, habitude));
        }
    }
    meilleure.map(|(i, habitude)| {
        let retenus = virements[i..fins[i]].to_vec();
        Rafale { distinctes: distinctes[i], habitude, total: retenus.iter().map(|o| o.montant).sum(), virements: retenus }
    })
}

fn somme(operations: &[&Operation], natures: &[Nature], de: NaiveDateTime, a: NaiveDateTime) -> f64 {
    operations.iter().filter(|o| natures.contains(&o.nature) && o.le >= de && o.le <= a).map(|o| o.montant).sum()
}

fn fcfa(montant: f64) -> String {
    let chiffres = format!("{:.0}", montant.abs());
    let mut texte = String::new();
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i) % 3 == 0 {
            texte.push(' ');
        }
        texte.push(c);
    }
    format!("{texte} FCFA")
}

fn habituellement(n: usize) -> String {
    match n {
        0 => "aucun jusque-là en une journée".to_string(),
        n => format!("{n} au plus jusque-là en une journée"),
    }
}

pub fn detecter(operations: &[Operation], titulaires: &HashMap<String, Titulaire>) -> Vec<ReseauDetecte> {
    let Some(derniere) = operations.iter().map(|o| o.le).max() else { return Vec::new() };
    let observe_depuis = derniere - Duration::days(JOURS_OBSERVES);
    let mut par_compte: BTreeMap<&str, Vec<&Operation>> = BTreeMap::new();
    for o in operations {
        par_compte.entry(&o.compte).or_default().push(o);
    }
    for liste in par_compte.values_mut() {
        // Départage complet : le résultat ne dépend pas de l'ordre reçu.
        liste.sort_by(|a, b| {
            a.le.cmp(&b.le).then_with(|| a.contrepartie.cmp(&b.contrepartie)).then(a.montant.total_cmp(&b.montant))
        });
    }
    par_compte.iter().filter_map(|(compte, liste)| {
        let mut signal = analyser(compte, liste, &par_compte, titulaires, observe_depuis);
        if let Some((montant, motif)) = reactivation(liste, observe_depuis, 6, 1_000_000.0) {
            let r = signal.get_or_insert_with(|| ReseauDetecte {
                compte: compte.to_string(), gravite: "elevee".into(), categorie: "Compte dormant réactivé".into(),
                regles: vec![], motifs: vec![], montant, noeuds: vec![], liens: vec![],
            });
            r.regles.push("M09".into());
            r.motifs.push(motif);
        }
        signal
    }).collect()
}

// M09 exige deux mouvements réels, jamais une simple date d’ouverture.
fn reactivation(ops: &[&Operation], depuis: NaiveDateTime, mois: u32, minimum: f64) -> Option<(f64,String)> {
    for i in (1..ops.len()).rev() {
        let debut = ops[i].le;
        if debut < depuis { break; }
        let precedent = ops[i-1].le;
        if debut < precedent.checked_add_months(chrono::Months::new(mois))? { continue; }
        let flux: f64 = ops[i..].iter().take_while(|o| o.le < debut + Duration::days(30)).map(|o| o.montant).sum();
        if flux >= minimum {
            return Some((flux, format!("M09 · Après le {}, aucun mouvement pendant au moins {mois} mois. Reprise le {} : {:.0} FCFA de flux cumulés sur les 30 premiers jours observés (seuil {:.0} FCFA). Vérifier une reprise saisonnière.",
                precedent.format("%d/%m/%Y"), debut.format("%d/%m/%Y"), flux, minimum)));
        }
    }
    None
}

fn analyser(
    compte: &str,
    liste: &[&Operation],
    par_compte: &BTreeMap<&str, Vec<&Operation>>,
    titulaires: &HashMap<String, Titulaire>,
    observe_depuis: NaiveDateTime,
) -> Option<ReseauDetecte> {
    let identifiant = titulaires.get(compte).and_then(|t| t.identifiant.as_deref());
    let de_tiers = |o: &&&Operation| match o.contrepartie.as_deref().map(str::trim) {
        None | Some("") => false,
        Some(c) if c == compte => false,
        Some(c) => identifiant.is_none() || titulaires.get(c).and_then(|t| t.identifiant.as_deref()) != identifiant,
    };
    let virements = |nature: Nature| -> Vec<&Operation> {
        liste.iter().filter(|o| o.nature == nature).filter(de_tiers).copied().collect()
    };
    let mut collecte = rafale(&virements(Nature::VirementRecu), observe_depuis);
    let mut dispersion = rafale(&virements(Nature::VirementEmis), observe_depuis);

    let trois_jours = Duration::hours(72);
    // Une dispersion sans rapport dans le temps avec la collecte est un autre
    // fait : on garde le plus récent plutôt que d'inventer un circuit.
    if let (Some(c), Some(d)) = (&collecte, &dispersion) {
        if d.debut() < c.debut() || d.debut() > c.fin() + trois_jours {
            if d.debut() > c.debut() {
                collecte = None;
            } else {
                dispersion = None;
            }
        }
    }

    let mut regles = Vec::new();
    let mut motifs = Vec::new();
    let jour = |d: NaiveDateTime| d.format("%d/%m/%Y").to_string();
    if let Some(c) = &collecte {
        regles.push("M01");
        motifs.push(format!(
            "{} : {} émetteurs différents ont versé {} sur ce compte en moins de 24 h ({})",
            jour(c.debut()), c.distinctes, fcfa(c.total), habituellement(c.habitude)
        ));
    }
    if let Some(d) = &dispersion {
        regles.push("M02");
        motifs.push(format!(
            "{} : {} distribués à {} bénéficiaires différents en moins de 24 h ({})",
            jour(d.debut()), fcfa(d.total), d.distinctes, habituellement(d.habitude)
        ));
    }

    // M04 : part des fonds reçus ressortie sous 72 h.
    let (entre, sorti) = match (&collecte, &dispersion) {
        (Some(c), _) => (
            c.total,
            somme(liste, &[Nature::VirementEmis, Nature::Retrait], c.debut(), c.fin() + trois_jours),
        ),
        (None, Some(d)) => (
            somme(liste, &[Nature::VirementRecu, Nature::Depot], d.debut() - trois_jours, d.fin()),
            d.total,
        ),
        (None, None) => return None,
    };
    let transit = entre > 0.0 && sorti / entre >= PART_TRANSIT;
    if transit {
        regles.push("M04");
        motifs.push(format!(
            "Les fonds ne restent pas : {} entrés, {} ressortis en moins de 72 h ({:.0} %)",
            fcfa(entre), fcfa(sorti), (sorti / entre * 100.0).min(100.0)
        ));
    }

    // M07 : bénéficiaires, clients de la base, qui retirent aussitôt.
    let mut retirent: HashSet<String> = HashSet::new();
    if let Some(d) = &dispersion {
        for v in &d.virements {
            let beneficiaire = v.contrepartie.as_deref().unwrap_or("").trim();
            if let Some(operations) = par_compte.get(beneficiaire) {
                if somme(operations, &[Nature::Retrait], v.le, v.le + Duration::hours(24)) >= PART_TRANSIT * v.montant {
                    retirent.insert(cle(beneficiaire));
                }
            }
        }
        if !retirent.is_empty() {
            regles.push("M07");
            motifs.push(format!(
                "{} bénéficiaire{} sur {} {} retiré l'argent en espèces dans les 24 h",
                retirent.len(), if retirent.len() > 1 { "s" } else { "" }, d.distinctes,
                if retirent.len() > 1 { "ont" } else { "a" }
            ));
        }
    }

    let (gravite, categorie) = match (&collecte, &dispersion) {
        (Some(_), Some(_)) => ("critique", "compte mule possible : collecte et distribution"),
        (Some(_), None) if transit => ("critique", "compte mule possible : collecte et transit"),
        (Some(_), None) => ("elevee", "convergence de versements"),
        _ => ("elevee", "distribution inhabituelle"),
    };
    let (noeuds, liens) = graphe(compte, collecte.as_ref(), dispersion.as_ref(), &retirent, titulaires);
    Some(ReseauDetecte {
        compte: compte.to_string(),
        gravite: gravite.into(),
        categorie: categorie.into(),
        regles: regles.into_iter().map(String::from).collect(),
        motifs,
        montant: collecte.as_ref().or(dispersion.as_ref()).map_or(0.0, |r| r.total),
        noeuds,
        liens,
    })
}

fn graphe(
    compte: &str,
    collecte: Option<&Rafale>,
    dispersion: Option<&Rafale>,
    retirent: &HashSet<String>,
    titulaires: &HashMap<String, Titulaire>,
) -> (Vec<Noeud>, Vec<Lien>) {
    let noeud = |id: String, contrepartie: &str, role: &str| {
        let connu = titulaires.get(contrepartie.trim());
        Noeud {
            id,
            nom: connu.map_or_else(|| contrepartie.trim().to_string(), |t| t.nom.clone()),
            compte: connu.map(|_| contrepartie.trim().to_string()),
            role: role.to_string(),
        }
    };
    let mut noeuds = vec![noeud("pivot".into(), compte, "Compte pivot")];
    let mut liens: Vec<Lien> = Vec::new();
    let mut ids: HashMap<String, usize> = HashMap::new();
    for (rafale, entrant) in [(collecte, true), (dispersion, false)] {
        for v in rafale.map_or(&[][..], |r| &r.virements) {
            let nom = v.contrepartie.as_deref().unwrap_or("");
            let k = cle(nom);
            let role = match (entrant, retirent.contains(&k)) {
                (true, _) => "Émetteur",
                (false, true) => "Bénéficiaire, espèces retirées en moins de 24 h",
                (false, false) => "Bénéficiaire",
            };
            let i = *ids.entry(k).or_insert_with(|| {
                noeuds.push(noeud(format!("n{}", noeuds.len()), nom, role));
                noeuds.len() - 1
            });
            if !entrant && noeuds[i].role == "Émetteur" {
                noeuds[i].role = format!("Émetteur et {}", role.to_lowercase());
            }
            let autre = noeuds[i].id.clone();
            let (source, cible) = if entrant { (autre, "pivot".to_string()) } else { ("pivot".to_string(), autre) };
            match liens.iter_mut().find(|l| l.source == source && l.cible == cible) {
                Some(l) => {
                    l.montant += v.montant;
                    l.nombre += 1;
                }
                None => liens.push(Lien {
                    source,
                    cible,
                    montant: v.montant,
                    le: v.le.format("%Y-%m-%dT%H:%M:%S").to_string(),
                    nombre: 1,
                    nature: "virement".into(),
                }),
            }
        }
    }
    (noeuds, liens)
}

// --- Mandataires (règle I02) --------------------------------------------------

/// Procuration d'une personne sur un compte.
#[derive(Debug, Clone)]
pub struct Mandat {
    pub compte: String,
    /// Qui est cette personne : numéro de sa pièce d'identité, ou à défaut
    /// NOM PRÉNOMS. Deux fiches au même numéro sont une seule personne.
    pub personne: String,
    pub nom: String,
}

/// Nombre de titulaires différents sous mandat d'une même personne à partir
/// duquel la règle I02 donne une alerte à elle seule, sans aucun virement.
const MIN_TITULAIRES_MANDAT: usize = 3;
const CATEGORIE_MANDATAIRE: &str = "lien avec des mandataires : mandataire commun";

/// Détection complète : réseaux d'argent (M01, M02, M04, M07), complétés par
/// les mandataires qui les relient, puis mandataires communs à plusieurs
/// comptes hors de tout réseau (I02).
pub fn detecter_avec_mandats(
    operations: &[Operation],
    titulaires: &HashMap<String, Titulaire>,
    mandats: &[Mandat],
) -> Vec<ReseauDetecte> {
    let mut reseaux = detecter(operations, titulaires);
    // Personne -> (nom, comptes de TIERS sous son mandat). Une procuration sur
    // son propre compte ne relie rien.
    let mut par_personne: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for m in mandats {
        let personne = cle(&m.personne);
        if personne.is_empty() {
            continue;
        }
        let titulaire = titulaires.get(m.compte.trim()).and_then(|t| t.identifiant.as_deref()).map(cle);
        if titulaire.as_deref() == Some(personne.as_str()) {
            continue;
        }
        let entree = par_personne.entry(personne).or_insert_with(|| (m.nom.trim().to_string(), Vec::new()));
        if !entree.1.iter().any(|c| c == m.compte.trim()) {
            entree.1.push(m.compte.trim().to_string());
        }
    }
    for (_, comptes) in par_personne.values_mut() {
        comptes.sort();
    }
    let nom_de = |compte: &str| titulaires.get(compte).map_or_else(|| compte.to_string(), |t| t.nom.clone());

    // 1. Réseaux d'argent : chaque mandataire d'un de leurs comptes y entre.
    let mut deja_signales: HashSet<String> = HashSet::new();
    for r in &mut reseaux {
        for (personne, (nom, comptes)) in &par_personne {
            let id_du = |r: &ReseauDetecte, compte: &str| -> Option<String> {
                if compte == r.compte {
                    return Some("pivot".to_string());
                }
                r.noeuds.iter().find(|n| n.compte.as_deref() == Some(compte)).map(|n| n.id.clone())
            };
            let mut dedans: Vec<&String> = comptes.iter().filter(|c| id_du(r, c).is_some()).collect();
            // Le compte pivot d'abord, pour la lecture.
            dedans.sort_by_key(|c| **c != r.compte);
            if dedans.is_empty() {
                continue;
            }
            let id = format!("m{}", r.noeuds.len());
            r.noeuds.push(Noeud { id: id.clone(), nom: nom.clone(), compte: None, role: "Mandataire".into() });
            for compte in comptes {
                let cible = match id_du(r, compte) {
                    Some(cible) => cible,
                    None => {
                        let autre = format!("n{}", r.noeuds.len());
                        r.noeuds.push(Noeud {
                            id: autre.clone(),
                            nom: nom_de(compte),
                            compte: Some(compte.clone()),
                            role: "Autre compte sous le même mandataire".into(),
                        });
                        autre
                    }
                };
                r.liens.push(Lien { source: id.clone(), cible, montant: 0.0, le: String::new(), nombre: 1, nature: "mandat".into() });
            }
            if dedans.len() >= 2 {
                deja_signales.insert(personne.clone());
                if !r.regles.iter().any(|c| c == "I02") {
                    r.regles.push("I02".into());
                }
                let noms: Vec<String> = dedans.iter().map(|c| nom_de(c)).collect();
                r.motifs.push(format!(
                    "{nom} a procuration sur {} comptes de ce réseau ({}) : ces comptes ne sont pas indépendants les uns des autres",
                    dedans.len(),
                    noms.join(", ")
                ));
                if comptes.len() > dedans.len() {
                    r.motifs.push(format!("{nom} a aussi procuration sur {} autre(s) compte(s), ajouté(s) au graphe", comptes.len() - dedans.len()));
                }
                r.gravite = "critique".into();
            }
        }
    }

    // 2. Mandataire commun à plusieurs titulaires, hors réseau d'argent.
    let derniere = operations.iter().map(|o| o.le).max();
    for (personne, (nom, comptes)) in &par_personne {
        if deja_signales.contains(personne) {
            continue;
        }
        let distincts: HashSet<String> = comptes
            .iter()
            .map(|c| titulaires.get(c).and_then(|t| t.identifiant.as_deref()).map_or_else(|| cle(c), cle))
            .collect();
        if distincts.len() < MIN_TITULAIRES_MANDAT {
            continue;
        }
        // Le mandataire est-il lui-même client ? Son compte porte l'alerte.
        let propre = titulaires
            .iter()
            .filter(|(_, t)| t.identifiant.as_deref().map(cle).as_deref() == Some(personne.as_str()))
            .map(|(c, _)| c.clone())
            .min();
        let compte_alerte = propre.clone().unwrap_or_else(|| comptes[0].clone());
        if reseaux.iter().any(|r| r.compte == compte_alerte) {
            continue;
        }
        let mut noeuds = vec![Noeud {
            id: "pivot".into(),
            nom: if propre.is_some() { nom.clone() } else { nom_de(&compte_alerte) },
            compte: Some(compte_alerte.clone()),
            role: if propre.is_some() { "Mandataire, compte personnel".into() } else { "Compte sous mandat".into() },
        }];
        let source_mandat = if propre.is_some() {
            "pivot".to_string()
        } else {
            noeuds.push(Noeud { id: "m1".into(), nom: nom.clone(), compte: None, role: "Mandataire".into() });
            "m1".to_string()
        };
        let mut liens = Vec::new();
        let mut ids: HashMap<String, String> = HashMap::from([(compte_alerte.clone(), "pivot".to_string())]);
        for compte in comptes {
            let id = ids
                .entry(compte.clone())
                .or_insert_with(|| {
                    let id = format!("n{}", noeuds.len());
                    noeuds.push(Noeud { id: id.clone(), nom: nom_de(compte), compte: Some(compte.clone()), role: "Compte sous mandat".into() });
                    id
                })
                .clone();
            liens.push(Lien { source: source_mandat.clone(), cible: id, montant: 0.0, le: String::new(), nombre: 1, nature: "mandat".into() });
        }
        // Argent passé entre ces comptes (et celui du mandataire) en 90 jours.
        let mut circule = 0.0;
        if let Some(derniere) = derniere {
            let depuis = derniere - Duration::days(JOURS_OBSERVES);
            for o in operations.iter().filter(|o| o.nature == Nature::VirementEmis && o.le >= depuis) {
                let vers = o.contrepartie.as_deref().unwrap_or("").trim();
                if let (Some(source), Some(cible)) = (ids.get(o.compte.trim()), ids.get(vers)) {
                    circule += o.montant;
                    match liens.iter_mut().find(|l| l.nature == "virement" && &l.source == source && &l.cible == cible) {
                        Some(l) => {
                            l.montant += o.montant;
                            l.nombre += 1;
                        }
                        None => liens.push(Lien {
                            source: source.clone(),
                            cible: cible.clone(),
                            montant: o.montant,
                            le: o.le.format("%Y-%m-%dT%H:%M:%S").to_string(),
                            nombre: 1,
                            nature: "virement".into(),
                        }),
                    }
                }
            }
        }
        let noms: Vec<String> = comptes.iter().map(|c| nom_de(c)).collect();
        let mut motifs = vec![format!(
            "{nom} a procuration sur les comptes de {} titulaires différents : {}",
            distincts.len(),
            noms.join(", ")
        )];
        if circule > 0.0 {
            motifs.push(format!("{} ont circulé entre ces comptes en {JOURS_OBSERVES} jours", fcfa(circule)));
        }
        motifs.push("À vérifier : lien familial ou professionnel déclaré (parent, comptable d'un groupement), ou recrutement de prête-noms".into());
        reseaux.push(ReseauDetecte {
            compte: compte_alerte,
            gravite: if circule > 0.0 { "elevee".into() } else { "moderee".into() },
            categorie: CATEGORIE_MANDATAIRE.into(),
            regles: vec!["I02".into()],
            motifs,
            montant: circule,
            noeuds,
            liens,
        });
    }
    reseaux
}

#[cfg(test)]
mod tests {
    use super::*;
    use Nature::*;

    fn op(compte: &str, le: &str, nature: Nature, montant: f64, contrepartie: &str) -> Operation {
        Operation {
            compte: compte.into(),
            le: NaiveDateTime::parse_from_str(le, "%Y-%m-%d %H:%M").unwrap(),
            nature,
            montant,
            contrepartie: (!contrepartie.is_empty()).then(|| contrepartie.into()),
        }
    }

    fn titulaires(noms: &[(&str, &str, &str)]) -> HashMap<String, Titulaire> {
        noms.iter()
            .map(|(c, n, i)| (c.to_string(), Titulaire { nom: n.to_string(), identifiant: Some(i.to_string()) }))
            .collect()
    }

    #[test]
    fn reactivation_exige_un_historique_et_un_flux_suffisant() {
        let mut ops = vec![op("D", "2026-07-01 09:00", Depot, 600_000.0, "")];
        assert!(detecter(&ops,&HashMap::new()).is_empty());
        ops.push(op("D", "2026-01-01 09:00", Retrait, 10.0, ""));
        assert!(detecter(&ops,&HashMap::new()).is_empty());
        ops.push(op("D", "2026-07-02 09:00", Retrait, 400_000.0, ""));
        assert_eq!(detecter(&ops,&HashMap::new())[0].regles, vec!["M09"]);
    }

    fn circuit() -> Vec<Operation> {
        let mut ops: Vec<Operation> =
            (0..8).map(|i| op("P", &format!("2026-11-25 {:02}:10", 8 + i), VirementRecu, 400_000.0, &format!("Émetteur {i}"))).collect();
        for i in 0..5 {
            let b = format!("B{i}");
            ops.push(op("P", &format!("2026-11-26 {:02}:00", 9 + i), VirementEmis, 600_000.0, &b));
            ops.push(op(&b, &format!("2026-11-26 {:02}:00", 9 + i), VirementRecu, 600_000.0, "P"));
            if i < 4 {
                ops.push(op(&b, &format!("2026-11-26 {:02}:40", 10 + i), Retrait, 590_000.0, ""));
            }
        }
        ops
    }

    #[test]
    fn collecte_puis_distribution_donne_un_seul_reseau_autour_du_pivot() {
        let t = titulaires(&[("P", "PIVOT Jean", "1"), ("B0", "BÉNÉ Zéro", "2")]);
        let r = detecter(&circuit(), &t);
        assert_eq!(r.len(), 1, "les bénéficiaires font partie du réseau, pas d'alertes à part");
        let r = &r[0];
        assert_eq!((r.compte.as_str(), r.gravite.as_str()), ("P", "critique"));
        assert_eq!(r.regles, ["M01", "M02", "M04", "M07"]);
        assert_eq!((r.montant, r.noeuds.len(), r.liens.len()), (3_200_000.0, 14, 13));
        assert!(r.motifs[0].starts_with("25/11/2026 : 8 émetteurs différents ont versé 3 200 000 FCFA"), "{}", r.motifs[0]);
        assert!(r.motifs[2].contains("(94 %)"), "{}", r.motifs[2]);
        assert!(r.motifs[3].starts_with("4 bénéficiaires sur 5 ont retiré"), "{}", r.motifs[3]);
        assert!(r.noeuds.iter().any(|n| n.nom == "BÉNÉ Zéro" && n.compte.as_deref() == Some("B0")));
    }

    #[test]
    fn lordre_des_operations_ne_change_rien() {
        let t = titulaires(&[("P", "PIVOT Jean", "1")]);
        let inverse: Vec<_> = circuit().into_iter().rev().collect();
        assert_eq!(detecter(&circuit(), &t), detecter(&inverse, &t));
    }

    #[test]
    fn un_employeur_qui_paie_chaque_mois_nest_pas_signale() {
        let ops: Vec<_> = (6..=11)
            .flat_map(|m| (0..8).map(move |i| op("E", &format!("2026-{m:02}-25 {:02}:00", 8 + i), VirementEmis, 90_000.0, &format!("Salarié {i}"))))
            .collect();
        assert!(detecter(&ops[8..], &HashMap::new()).is_empty(), "premier mois hors observation : il fait l'habitude");
        assert!(detecter(&ops, &HashMap::new()).is_empty());
    }

    #[test]
    fn quatre_emetteurs_ou_le_meme_dix_fois_ne_suffisent_pas() {
        let quatre: Vec<_> = (0..4).map(|i| op("A", &format!("2026-11-25 {:02}:00", 8 + i), VirementRecu, 9e5, &format!("X{i}"))).collect();
        assert!(detecter(&quatre, &HashMap::new()).is_empty());
        let meme: Vec<_> = (0..10).map(|i| op("A", &format!("2026-11-25 {:02}:00", 8 + i), VirementRecu, 9e5, if i % 2 == 0 { "Koffi " } else { "KOFFI" })).collect();
        assert!(detecter(&meme, &HashMap::new()).is_empty());
    }

    #[test]
    fn des_versements_etales_sur_plusieurs_jours_ne_font_pas_une_rafale() {
        let ops: Vec<_> = (10..18).map(|j| op("A", &format!("2026-11-{j} 09:00"), VirementRecu, 4e5, &format!("X{j}"))).collect();
        assert!(detecter(&ops, &HashMap::new()).is_empty());
    }

    #[test]
    fn les_comptes_dune_meme_personne_ne_sont_pas_des_tiers() {
        let noms: Vec<(String, Titulaire)> = (0..6)
            .map(|i| (format!("C{i}"), Titulaire { nom: "MOI".into(), identifiant: Some("npi".into()) }))
            .chain([("A".to_string(), Titulaire { nom: "MOI".into(), identifiant: Some("npi".into()) })])
            .collect();
        let ops: Vec<_> = (0..6).map(|i| op("A", &format!("2026-11-25 {:02}:00", 8 + i), VirementRecu, 4e5, &format!("C{i}"))).collect();
        assert!(detecter(&ops, &noms.into_iter().collect()).is_empty());
    }

    #[test]
    fn une_collecte_dont_les_fonds_restent_est_moins_grave() {
        let ops: Vec<_> = (0..6).map(|i| op("A", &format!("2026-11-25 {:02}:00", 8 + i), VirementRecu, 4e5, &format!("X{i}"))).collect();
        let r = detecter(&ops, &HashMap::new());
        assert_eq!((r[0].gravite.as_str(), r[0].regles.len()), ("elevee", 1));
    }

    #[test]
    fn un_retrait_de_salaire_seul_ne_dit_rien() {
        let ops = [op("A", "2026-11-25 08:00", VirementRecu, 2e5, "Employeur"), op("A", "2026-11-25 12:00", Retrait, 2e5, "")];
        assert!(detecter(&ops, &HashMap::new()).is_empty());
    }

    fn mandat(compte: &str, personne: &str, nom: &str) -> Mandat {
        Mandat { compte: compte.into(), personne: personne.into(), nom: nom.into() }
    }

    #[test]
    fn un_mandataire_commun_au_pivot_et_aux_beneficiaires_entre_dans_le_reseau() {
        let t = titulaires(&[("P", "PIVOT Jean", "1"), ("B0", "BÉNÉ Zéro", "2"), ("B1", "BÉNÉ Un", "3"), ("Z", "LOIN Zoé", "9")]);
        let m = [mandat("P", "NPI-77", "RECRUTEUR Paul"), mandat("B0", "NPI-77", "RECRUTEUR Paul"), mandat("Z", "npi-77 ", "Recruteur P.")];
        let r = detecter_avec_mandats(&circuit(), &t, &m);
        assert_eq!(r.len(), 1, "le mandataire complète le réseau, il ne fait pas une alerte de plus");
        let r = &r[0];
        assert_eq!(r.regles, ["M01", "M02", "M04", "M07", "I02"]);
        assert!(r.motifs[4].starts_with("RECRUTEUR Paul a procuration sur 2 comptes de ce réseau (PIVOT Jean, BÉNÉ Zéro)"), "{}", r.motifs[4]);
        let mandats: Vec<&Lien> = r.liens.iter().filter(|l| l.nature == "mandat").collect();
        assert_eq!(mandats.len(), 3, "P, B0 et le compte Z hors réseau");
        assert!(r.noeuds.iter().any(|n| n.compte.as_deref() == Some("Z") && n.role.starts_with("Autre compte")));
    }

    #[test]
    fn un_mandataire_dun_seul_compte_du_reseau_est_montre_sans_motif() {
        let t = titulaires(&[("P", "PIVOT Jean", "1")]);
        let r = detecter_avec_mandats(&circuit(), &t, &[mandat("P", "NPI-5", "ÉPOUSE Marie")]);
        assert_eq!(r[0].regles.len(), 4);
        assert!(r[0].noeuds.iter().any(|n| n.role == "Mandataire" && n.nom == "ÉPOUSE Marie"));
    }

    #[test]
    fn un_mandataire_de_trois_titulaires_est_signale_meme_sans_virement() {
        let t = titulaires(&[("A", "AA", "1"), ("B", "BB", "2"), ("C", "CC", "3"), ("K", "COLLECTEUR Kossi", "NPI-K")]);
        let m = [mandat("A", "NPI-K", "COLLECTEUR Kossi"), mandat("B", "NPI-K", "COLLECTEUR Kossi"), mandat("C", "NPI-K", "COLLECTEUR Kossi"), mandat("K", "NPI-K", "COLLECTEUR Kossi")];
        let ops = [op("A", "2026-11-20 09:00", VirementEmis, 150_000.0, "K"), op("A", "2026-11-25 09:00", Depot, 5_000.0, "")];
        let r = detecter_avec_mandats(&ops, &t, &m);
        assert_eq!(r.len(), 1);
        let r = &r[0];
        assert_eq!((r.compte.as_str(), r.gravite.as_str(), r.categorie.as_str()), ("K", "elevee", CATEGORIE_MANDATAIRE));
        assert_eq!(r.montant, 150_000.0);
        assert!(r.motifs[0].contains("3 titulaires différents"), "{}", r.motifs[0]);
        assert_eq!(r.liens.iter().filter(|l| l.nature == "mandat").count(), 3, "sa procuration sur son propre compte ne compte pas");
        assert_eq!(r.liens.iter().filter(|l| l.nature == "virement").count(), 1);
    }

    #[test]
    fn deux_titulaires_sous_mandat_ne_suffisent_pas() {
        let t = titulaires(&[("A", "AA", "1"), ("B", "BB", "2")]);
        let m = [mandat("A", "X", "Mère"), mandat("B", "X", "Mère")];
        assert!(detecter_avec_mandats(&[], &t, &m).is_empty());
    }
}
