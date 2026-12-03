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
    par_compte.iter().filter_map(|(compte, liste)| analyser(compte, liste, &par_compte, titulaires, observe_depuis)).collect()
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
                }),
            }
        }
    }
    (noeuds, liens)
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
}
