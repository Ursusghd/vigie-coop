// Listes de sanctions téléchargées automatiquement, en plus de la liste
// récapitulative de l'ONU (voir `watchlist_onu.rs`) :
//
//   - OFAC (Trésor américain), liste SDN : SDN.CSV + ALT.CSV (alias) ;
//   - Union européenne, liste consolidée des sanctions financières (CSV) ;
//   - Royaume-Uni, UK Sanctions List du FCDO (CSV).
//
// Comme pour l'ONU, ce module ne fait que traduire chaque fichier officiel
// vers `EntreeWatchlist` : l'écriture en base et le criblage restent ceux
// d'`identity.rs`, quelle que soit la liste d'origine. Seules les personnes
// physiques et les entités sont reprises : navires et aéronefs ne sont pas
// des clients d'une Coopec.

use crate::watchlist_onu::{EntreeWatchlist, ListeOnu};
use std::collections::BTreeMap;

/// Une liste téléchargeable : ce qui s'affiche à l'agent et d'où elle vient.
pub struct SourceListe {
    /// Nom de la source, tel qu'il apparaît à l'agent (et clé en base).
    pub nom: &'static str,
    pub autorite: &'static str,
    pub juridiction: &'static str,
    /// Fichiers à télécharger, dans l'ordre attendu par `analyser`.
    pub urls: &'static [&'static str],
    pub format: Format,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Onu,
    Ofac,
    Ue,
    RoyaumeUni,
}

pub const SOURCE_OFAC: &str = "Liste SDN de l'OFAC (États-Unis)";
pub const SOURCE_UE: &str = "Liste consolidée des sanctions financières de l'Union européenne";
pub const SOURCE_RU: &str = "UK Sanctions List (Royaume-Uni)";

/// Toutes les listes téléchargées chaque matin.
pub const SOURCES: [SourceListe; 4] = [
    SourceListe {
        nom: crate::watchlist_onu::SOURCE_ONU,
        autorite: "Conseil de sécurité des Nations Unies",
        juridiction: "International",
        urls: &[crate::watchlist_onu::URL_SOURCE_ONU],
        format: Format::Onu,
    },
    SourceListe {
        nom: SOURCE_OFAC,
        autorite: "Office of Foreign Assets Control (Trésor américain)",
        juridiction: "États-Unis",
        urls: &[
            "https://sanctionslistservice.ofac.treas.gov/api/PublicationPreview/exports/SDN.CSV",
            "https://sanctionslistservice.ofac.treas.gov/api/PublicationPreview/exports/ALT.CSV",
        ],
        format: Format::Ofac,
    },
    SourceListe {
        nom: SOURCE_UE,
        autorite: "Commission européenne",
        juridiction: "Union européenne",
        urls: &["https://webgate.ec.europa.eu/fsd/fsf/public/files/csvFullSanctionsList_1_1/content?token=dG9rZW4tMjAxNw"],
        format: Format::Ue,
    },
    SourceListe {
        nom: SOURCE_RU,
        autorite: "Foreign, Commonwealth & Development Office",
        juridiction: "Royaume-Uni",
        urls: &["https://sanctionslist.fcdo.gov.uk/docs/UK-Sanctions-List.csv"],
        format: Format::RoyaumeUni,
    },
];

/// Traduit les fichiers téléchargés d'une source.
pub fn analyser(format: Format, fichiers: &[Vec<u8>]) -> Result<ListeOnu, String> {
    let premier = fichiers.first().ok_or("Aucun fichier reçu")?;
    match format {
        Format::Onu => crate::watchlist_onu::analyser(&texte(premier)),
        Format::Ofac => analyser_ofac(&texte(premier), fichiers.get(1).map(|f| texte(f)).as_deref()),
        Format::Ue => analyser_ue(&texte(premier)),
        Format::RoyaumeUni => analyser_ru(&texte(premier)),
    }
}

/// UTF-8 si possible, sinon Latin-1 (l'OFAC publie encore en Windows-1252).
fn texte(octets: &[u8]) -> String {
    let octets = octets.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(octets);
    match std::str::from_utf8(octets) {
        Ok(t) => t.to_string(),
        Err(_) => octets.iter().map(|&b| b as char).collect(),
    }
}

fn propre(valeur: &str) -> Option<String> {
    let v = valeur.trim();
    if v.is_empty() || v == "-0-" {
        None
    } else {
        Some(v.to_string())
    }
}

fn aujourd_hui() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

fn entree_vide(id: String, nom: String, personne: bool) -> EntreeWatchlist {
    EntreeWatchlist {
        id,
        type_entite: if personne { "personne" } else { "personne_morale" },
        reference_externe: String::new(),
        regime: String::new(),
        nom_complet: nom,
        alias: None,
        qualite_alias: None,
        type_date_naissance: None,
        date_naissance: None,
        annee_naissance: None,
        annee_naissance_debut: None,
        annee_naissance_fin: None,
        lieu_naissance: None,
        nationalite: None,
        identifiants_json: "[]".into(),
        adresses_json: "[]".into(),
        motif: String::new(),
        liste_le: None,
    }
}

fn ajouter_alias(entree: &mut EntreeWatchlist, nom: &str) {
    let nom = nom.trim();
    if nom.is_empty() || nom.eq_ignore_ascii_case(&entree.nom_complet) {
        return;
    }
    match &mut entree.alias {
        Some(existants) => {
            if !existants.split(';').any(|a| a.trim().eq_ignore_ascii_case(nom)) {
                existants.push_str("; ");
                existants.push_str(nom);
            }
        }
        None => entree.alias = Some(nom.to_string()),
    }
}

/// « LAST, First » (OFAC) devient « First LAST » ; les noms d'entités,
/// qui contiennent aussi des virgules (« CIMEX, S.A. »), sont laissés tels quels.
fn nom_ofac(brut: &str, personne: bool) -> String {
    let brut = brut.trim();
    if personne {
        if let Some((nom, prenoms)) = brut.split_once(", ") {
            return format!("{} {}", prenoms.trim(), nom.trim());
        }
    }
    brut.to_string()
}

const MOIS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// Date de naissance d'une remarque OFAC : « DOB 10 Dec 1948 », « DOB 1948 »,
/// « DOB circa 1950 », « DOB 1960 to 1962 ». Seule la première est gardée.
fn dob_ofac(remarques: &str) -> (Option<String>, Option<String>, Option<i64>) {
    let Some(debut) = remarques.find("DOB ") else { return (None, None, None) };
    let segment = remarques[debut + 4..].split(';').next().unwrap_or("");
    let mots: Vec<&str> = segment.split_whitespace().collect();
    if mots.len() >= 3 {
        if let (Ok(jour), Some(mois), Ok(annee)) = (
            mots[0].parse::<u32>(),
            MOIS.iter().position(|m| mots[1].to_ascii_lowercase().starts_with(m)),
            mots[2].parse::<i64>(),
        ) {
            return (Some("EXACT".into()), Some(format!("{annee:04}-{:02}-{jour:02}", mois + 1)), Some(annee));
        }
    }
    let annee = mots.iter().find_map(|m| m.trim_matches(|c: char| !c.is_ascii_digit()).parse::<i64>().ok().filter(|a| (1900..2100).contains(a)));
    (annee.map(|_| "APPROXIMATELY".into()), None, annee)
}

fn champ_remarque(remarques: &str, cle: &str) -> Option<String> {
    let debut = remarques.find(cle)?;
    propre(remarques[debut + cle.len()..].split(';').next()?.trim_end_matches('.'))
}

fn analyser_ofac(sdn: &str, alt: Option<&str>) -> Result<ListeOnu, String> {
    let mut entrees: BTreeMap<String, EntreeWatchlist> = BTreeMap::new();
    let mut lecteur = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(sdn.as_bytes());
    for ligne in lecteur.records() {
        let ligne = ligne.map_err(|e| format!("Fichier OFAC illisible : {e}"))?;
        let champ = |i: usize| ligne.get(i).and_then(propre);
        let (Some(num), Some(nom)) = (champ(0), champ(1)) else { continue };
        let type_sdn = champ(2).unwrap_or_default().to_ascii_lowercase();
        if type_sdn == "vessel" || type_sdn == "aircraft" {
            continue;
        }
        let personne = type_sdn == "individual";
        let remarques = champ(11).unwrap_or_default();
        let mut entree = entree_vide(format!("ofac-{num}"), nom_ofac(&nom, personne), personne);
        entree.reference_externe = num;
        entree.regime = champ(3).unwrap_or_default();
        if personne {
            let (type_date, date, annee) = dob_ofac(&remarques);
            entree.type_date_naissance = type_date;
            entree.date_naissance = date;
            entree.annee_naissance = annee;
            entree.lieu_naissance = champ_remarque(&remarques, "POB ");
            entree.nationalite = champ_remarque(&remarques, "nationality ");
        }
        entree.motif = format!(
            "Inscrit sur la liste SDN de l'OFAC (programme {}).{}",
            if entree.regime.is_empty() { "non précisé" } else { &entree.regime },
            if remarques.is_empty() { String::new() } else { format!(" {remarques}") }
        );
        entrees.insert(entree.reference_externe.clone(), entree);
    }
    if let Some(alt) = alt {
        let mut lecteur = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(alt.as_bytes());
        for ligne in lecteur.records().flatten() {
            let (Some(num), Some(nom)) = (ligne.get(0).and_then(propre), ligne.get(3).and_then(propre)) else { continue };
            if let Some(entree) = entrees.get_mut(&num) {
                let personne = entree.type_entite == "personne";
                ajouter_alias(entree, &nom_ofac(&nom, personne));
            }
        }
    }
    if entrees.len() < 100 {
        return Err("Fichier OFAC incomplet".into());
    }
    let jour = aujourd_hui();
    Ok(ListeOnu { version: format!("OFAC-{jour}"), genere_le: jour, entrees: entrees.into_values().collect() })
}

/// « 10/12/2026 » (UE) ou « 11-Dec-2026 » (Royaume-Uni) en AAAA-MM-JJ.
fn date_iso(brut: &str) -> Option<String> {
    let brut = brut.trim();
    if let Ok(d) = chrono::NaiveDate::parse_from_str(brut, "%d/%m/%Y") {
        return Some(d.format("%Y-%m-%d").to_string());
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(brut, "%d-%b-%Y") {
        return Some(d.format("%Y-%m-%d").to_string());
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(brut, "%Y-%m-%d") {
        return Some(d.format("%Y-%m-%d").to_string());
    }
    None
}

fn ajouter_liste(cible: &mut Option<String>, valeur: Option<String>) {
    let Some(valeur) = valeur else { return };
    match cible {
        Some(existant) if existant.split(", ").any(|v| v.eq_ignore_ascii_case(&valeur)) => {}
        Some(existant) => {
            existant.push_str(", ");
            existant.push_str(&valeur);
        }
        None => *cible = Some(valeur),
    }
}

fn analyser_ue(contenu: &str) -> Result<ListeOnu, String> {
    let mut lecteur = csv::ReaderBuilder::new().delimiter(b';').flexible(true).from_reader(contenu.as_bytes());
    let entetes = lecteur.headers().map_err(|e| format!("Fichier UE illisible : {e}"))?.clone();
    let colonne = |nom: &str| entetes.iter().position(|h| h == nom);
    let c_id = colonne("Entity_LogicalId").ok_or("Ce fichier n'est pas la liste consolidée de l'UE")?;
    let c_nom = colonne("NameAlias_WholeName").ok_or("Colonne de nom absente (UE)")?;
    let (c_ref, c_type, c_prog, c_remarque, c_genere, c_date, c_annee, c_ville, c_pays, c_nat) = (
        colonne("Entity_EU_ReferenceNumber"),
        colonne("Entity_SubjectType_ClassificationCode"),
        colonne("Entity_Regulation_Programme"),
        colonne("Entity_Remark"),
        colonne("fileGenerationDate"),
        colonne("BirthDate_BirthDate"),
        colonne("BirthDate_Year"),
        colonne("BirthDate_City"),
        colonne("BirthDate_CountryDescription"),
        colonne("Citizenship_CountryDescription"),
    );
    let mut genere = None;
    let mut entrees: BTreeMap<String, EntreeWatchlist> = BTreeMap::new();
    for ligne in lecteur.records() {
        let ligne = ligne.map_err(|e| format!("Fichier UE illisible : {e}"))?;
        let champ = |c: Option<usize>| c.and_then(|i| ligne.get(i)).and_then(propre);
        let Some(id) = champ(Some(c_id)) else { continue };
        if genere.is_none() {
            genere = champ(c_genere).and_then(|d| date_iso(&d));
        }
        let nom = champ(Some(c_nom));
        let entree = entrees.entry(id.clone()).or_insert_with(|| {
            let personne = champ(c_type).map(|t| t == "person").unwrap_or(false);
            let mut e = entree_vide(format!("ue-{id}"), String::new(), personne);
            e.reference_externe = champ(c_ref).unwrap_or(id.clone());
            e.regime = champ(c_prog).unwrap_or_default();
            e.motif = format!(
                "Inscrit sur la liste consolidée des sanctions financières de l'UE (programme {}).{}",
                if e.regime.is_empty() { "non précisé" } else { &e.regime },
                champ(c_remarque).map(|r| format!(" {r}")).unwrap_or_default()
            );
            e
        });
        if let Some(nom) = nom {
            if entree.nom_complet.is_empty() {
                entree.nom_complet = nom;
            } else {
                ajouter_alias(entree, &nom);
            }
        }
        if entree.type_entite == "personne" {
            if entree.date_naissance.is_none() {
                if let Some(date) = champ(c_date).and_then(|d| date_iso(&d)) {
                    entree.annee_naissance = date[..4].parse().ok();
                    entree.date_naissance = Some(date);
                    entree.type_date_naissance = Some("EXACT".into());
                } else if entree.annee_naissance.is_none() {
                    entree.annee_naissance = champ(c_annee).and_then(|a| a.parse().ok());
                    if entree.annee_naissance.is_some() {
                        entree.type_date_naissance = Some("APPROXIMATELY".into());
                    }
                }
            }
            if entree.lieu_naissance.is_none() {
                entree.lieu_naissance = [champ(c_ville), champ(c_pays).filter(|p| p != "UNKNOWN")]
                    .into_iter()
                    .flatten()
                    .reduce(|a, b| format!("{a}, {b}"));
            }
            ajouter_liste(&mut entree.nationalite, champ(c_nat).filter(|p| p != "UNKNOWN"));
        }
    }
    let entrees: Vec<_> = entrees.into_values().filter(|e| !e.nom_complet.is_empty()).collect();
    if entrees.len() < 100 {
        return Err("Fichier UE incomplet".into());
    }
    let jour = genere.unwrap_or_else(aujourd_hui);
    Ok(ListeOnu { version: format!("UE-{jour}"), genere_le: jour, entrees })
}

fn analyser_ru(contenu: &str) -> Result<ListeOnu, String> {
    // Première ligne : « Report Date: 11-Dec-2026 », puis les en-têtes.
    let (premiere, reste) = contenu.split_once('\n').ok_or("Fichier britannique vide")?;
    let genere = premiere.trim().strip_prefix("Report Date:").and_then(|d| date_iso(d.trim().trim_matches(',')));
    let mut lecteur = csv::ReaderBuilder::new().flexible(true).from_reader(reste.as_bytes());
    let entetes = lecteur.headers().map_err(|e| format!("Fichier britannique illisible : {e}"))?.clone();
    let colonne = |nom: &str| entetes.iter().position(|h| h.trim() == nom);
    let c_id = colonne("Unique ID").ok_or("Ce fichier n'est pas la UK Sanctions List")?;
    let noms: Vec<Option<usize>> = ["Name 1", "Name 2", "Name 3", "Name 4", "Name 5", "Name 6"].iter().map(|n| colonne(n)).collect();
    let (c_type_nom, c_type, c_regime, c_info, c_dob, c_nat, c_ville, c_pays, c_onu) = (
        colonne("Name type"),
        colonne("Designation Type"),
        colonne("Regime Name"),
        colonne("Other Information"),
        colonne("D.O.B"),
        colonne("Nationality(/ies)"),
        colonne("Town of birth"),
        colonne("Country of birth"),
        colonne("UN Reference Number"),
    );
    let mut entrees: BTreeMap<String, EntreeWatchlist> = BTreeMap::new();
    let mut principaux = std::collections::HashSet::new();
    for ligne in lecteur.records() {
        let ligne = ligne.map_err(|e| format!("Fichier britannique illisible : {e}"))?;
        let champ = |c: Option<usize>| c.and_then(|i| ligne.get(i)).and_then(propre);
        let Some(id) = champ(Some(c_id)) else { continue };
        let type_designation = champ(c_type).unwrap_or_default().to_ascii_lowercase();
        if type_designation == "ship" {
            continue;
        }
        let nom = noms.iter().filter_map(|c| champ(*c)).collect::<Vec<_>>().join(" ");
        let principal = champ(c_type_nom).map(|t| t.to_ascii_lowercase().starts_with("primary name")).unwrap_or(false)
            && !champ(c_type_nom).unwrap_or_default().to_ascii_lowercase().contains("variation");
        let entree = entrees.entry(id.clone()).or_insert_with(|| {
            let mut e = entree_vide(format!("ru-{id}"), String::new(), type_designation == "individual");
            e.reference_externe = id.clone();
            e.regime = champ(c_regime).unwrap_or_default();
            e.motif = format!(
                "Inscrit sur la UK Sanctions List ({}).{}{}",
                if e.regime.is_empty() { "régime non précisé" } else { &e.regime },
                champ(c_onu).map(|r| format!(" Référence ONU {r}.")).unwrap_or_default(),
                champ(c_info).map(|r| format!(" {r}")).unwrap_or_default()
            );
            e
        });
        if !nom.is_empty() {
            if principal && principaux.insert(id.clone()) {
                let ancien = std::mem::replace(&mut entree.nom_complet, nom);
                if !ancien.is_empty() {
                    ajouter_alias(entree, &ancien);
                }
            } else if entree.nom_complet.is_empty() {
                entree.nom_complet = nom;
            } else {
                ajouter_alias(entree, &nom);
            }
        }
        if entree.type_entite == "personne" {
            if let Some(dob) = champ(c_dob) {
                // « dd/mm/1957 » : seule l'année est connue.
                if let Some(date) = date_iso(&dob) {
                    if entree.date_naissance.is_none() {
                        entree.annee_naissance = date[..4].parse().ok();
                        entree.date_naissance = Some(date);
                        entree.type_date_naissance = Some("EXACT".into());
                    }
                } else if entree.annee_naissance.is_none() {
                    entree.annee_naissance = dob.rsplit('/').next().and_then(|a| a.parse().ok());
                    if entree.annee_naissance.is_some() {
                        entree.type_date_naissance = Some("APPROXIMATELY".into());
                    }
                }
            }
            if entree.lieu_naissance.is_none() {
                entree.lieu_naissance = [champ(c_ville), champ(c_pays)].into_iter().flatten().reduce(|a, b| format!("{a}, {b}"));
            }
            ajouter_liste(&mut entree.nationalite, champ(c_nat));
        }
    }
    let entrees: Vec<_> = entrees.into_values().filter(|e| !e.nom_complet.is_empty()).collect();
    if entrees.len() < 100 {
        return Err("Fichier britannique incomplet".into());
    }
    let jour = genere.unwrap_or_else(aujourd_hui);
    Ok(ListeOnu { version: format!("RU-{jour}"), genere_le: jour, entrees })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ofac_nom_date_alias() {
        let mut sdn = String::new();
        for i in 0..120 {
            sdn.push_str(&format!("{},\"FILLER, Name{}\",\"individual\",\"SDGT\",-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- \n", 1000 + i, i));
        }
        sdn.push_str("2674,\"ABBAS, Abu\",\"individual\",\"SDGT\",\"Director\",-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,\"DOB 10 Dec 1948; POB Egypt; nationality Egypt; Director.\"\n");
        sdn.push_str("36,\"AEROCARIBBEAN AIRLINES\",-0- ,\"CUBA\",-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- \n");
        sdn.push_str("99,\"SHIP ONE\",\"vessel\",\"CUBA\",-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- \n");
        let alt = "2674,12,\"aka\",\"ABU ABBAS, Mohammed\",-0- \n";
        let liste = analyser(Format::Ofac, &[sdn.into_bytes(), alt.as_bytes().to_vec()]).unwrap();
        assert!(liste.version.starts_with("OFAC-"));
        let abbas = liste.entrees.iter().find(|e| e.id == "ofac-2674").unwrap();
        assert_eq!(abbas.nom_complet, "Abu ABBAS");
        assert_eq!(abbas.date_naissance.as_deref(), Some("1948-12-10"));
        assert_eq!(abbas.lieu_naissance.as_deref(), Some("Egypt"));
        assert_eq!(abbas.alias.as_deref(), Some("Mohammed ABU ABBAS"));
        let air = liste.entrees.iter().find(|e| e.id == "ofac-36").unwrap();
        assert_eq!(air.type_entite, "personne_morale");
        assert!(liste.entrees.iter().all(|e| e.id != "ofac-99"));
    }

    #[test]
    fn ue_regroupe_les_lignes_par_entite() {
        let mut csv = String::from("\u{feff}fileGenerationDate;Entity_LogicalId;Entity_EU_ReferenceNumber;Entity_SubjectType_ClassificationCode;Entity_Regulation_Programme;Entity_Remark;NameAlias_WholeName;BirthDate_BirthDate;BirthDate_Year;BirthDate_City;BirthDate_CountryDescription;Citizenship_CountryDescription\n");
        csv.push_str("10/12/2026;13;EU.27.28;person;IRQ;(UNSC);Saddam Hussein Al-Tikriti;1937-04-28;1937;al-Awja;IRAQ;\n");
        csv.push_str("10/12/2026;13;EU.27.28;person;IRQ;(UNSC);Abu Ali;;;;;IRAQ\n");
        for i in 0..120 {
            csv.push_str(&format!("10/12/2026;{};EU.{i};enterprise;RUS;;Societe {i};;;;;\n", 5000 + i));
        }
        let liste = analyser(Format::Ue, &[csv.into_bytes()]).unwrap();
        assert_eq!(liste.version, "UE-2026-12-10");
        let s = liste.entrees.iter().find(|e| e.id == "ue-13").unwrap();
        assert_eq!(s.nom_complet, "Saddam Hussein Al-Tikriti");
        assert_eq!(s.alias.as_deref(), Some("Abu Ali"));
        assert_eq!(s.date_naissance.as_deref(), Some("1937-04-28"));
        assert_eq!(s.nationalite.as_deref(), Some("IRAQ"));
        assert_eq!(s.type_entite, "personne");
    }

    #[test]
    fn royaume_uni_nom_principal_et_annee() {
        let mut csv = String::from("Report Date: 11-Dec-2026\nUnique ID,Name 1,Name 2,Name 6,Name type,Designation Type,Regime Name,D.O.B,Nationality(/ies),Town of birth,Country of birth,UN Reference Number,Other Information\n");
        csv.push_str("MAL0001,Iyad,Ag,GHALI,Alias,Individual,Mali,dd/mm/1958,Mali,Kidal,Mali,QDi.316,\n");
        csv.push_str("MAL0001,Iyad,,AG GHALY,Primary Name,Individual,Mali,dd/mm/1958,Mali,Kidal,Mali,QDi.316,\n");
        csv.push_str("SHP0001,,,BOAT,Primary Name,Ship,Iran,,,,,,\n");
        for i in 0..120 {
            csv.push_str(&format!("ENT{i:04},,,COMPANY {i},Primary Name,Entity,Russia,,,,,,\n"));
        }
        let liste = analyser(Format::RoyaumeUni, &[csv.into_bytes()]).unwrap();
        assert_eq!(liste.version, "RU-2026-12-11");
        let g = liste.entrees.iter().find(|e| e.id == "ru-MAL0001").unwrap();
        assert_eq!(g.nom_complet, "Iyad AG GHALY");
        assert_eq!(g.alias.as_deref(), Some("Iyad Ag GHALI"));
        assert_eq!(g.annee_naissance, Some(1958));
        assert_eq!(g.lieu_naissance.as_deref(), Some("Kidal, Mali"));
        assert!(liste.entrees.iter().all(|e| e.id != "ru-SHP0001"));
    }
}

#[cfg(test)]
mod essai_reel {
    /// Fichiers officiels réels : VIGIE_LISTES_DIR=… cargo test essai_listes_reelles -- --ignored --nocapture
    #[test]
    #[ignore]
    fn essai_listes_reelles() {
        let dossier = std::path::PathBuf::from(std::env::var("VIGIE_LISTES_DIR").unwrap());
        let lire = |n: &str| std::fs::read(dossier.join(n)).unwrap();
        let etat = crate::identity::IdentityState::in_memory().unwrap();
        for (source, fichiers) in [
            (&super::SOURCES[1], vec![lire("sdn.csv"), lire("alt.csv")]),
            (&super::SOURCES[2], vec![lire("eu.csv")]),
            (&super::SOURCES[3], vec![lire("uk.csv")]),
        ] {
            let debut = std::time::Instant::now();
            let liste = super::analyser(source.format, &fichiers).unwrap();
            let n = liste.entrees.len();
            let v = etat.charger_liste_recente(source, &liste).unwrap();
            println!("{} : {n} entrées, {v}, {:?}", source.nom, debut.elapsed());
        }
        let debut = std::time::Instant::now();
        let saisie: crate::identity::IdentiteSaisie = serde_json::from_value(serde_json::json!({"nom":"Ag Ghali","prenoms":"Iyad"})).unwrap();
        let r = etat.cribler_identite(&saisie).unwrap();
        println!("criblage {:?}", debut.elapsed());
        for m in r.iter().take(6) { println!("  {} · {} · {:.2}", m.source, m.watchlist_entry_id, m.similarite); }
        assert!(r.iter().any(|m| m.source.contains("OFAC")));
    }
}
