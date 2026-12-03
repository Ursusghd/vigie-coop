// Lecture d'un fichier d'import (CSV, Excel, JSON), correspondance entre ses
// colonnes et les informations attendues, puis conversion des valeurs.
//
// Chaque caisse exporte ses fichiers avec ses propres noms de colonnes : c'est
// l'agent qui dit quelle colonne contient quoi (écran « Import données »). Ce
// module propose une correspondance, l'agent la corrige, et les valeurs sont
// converties ici, une seule fois, avant tout enregistrement : « 1 500 000
// FCFA » devient 1500000, « 18/09/2026 10h05 » devient 2026-09-18 10:05:00.
//
// Règle constante : une valeur qui n'est pas comprise fait rejeter sa ligne,
// avec le motif. Elle n'est jamais devinée ni remplacée en silence.

use crate::network::{
    normalize_account_status, normalize_channel, normalize_header, normalize_operation_type,
    normalize_party_type, normalize_transaction_status, parse_amount, CoreImportErrorView,
    CoreImportKind,
};
use calamine::{Data, Reader, Xls, Xlsx};
use chrono::{DateTime, Duration, NaiveDate, NaiveTime};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::io::Cursor;

/// Information attendue (code du champ) -> rang de la colonne dans le fichier.
pub type Correspondance = HashMap<String, usize>;

const EXEMPLES_PAR_COLONNE: usize = 3;
const LIGNES_APERCU: usize = 5;
const ERREURS_APERCU: usize = 10;
/// Titre, date d'édition… : lignes tolérées au-dessus des en-têtes.
const LIGNES_AVANT_ENTETE: usize = 15;

// --- Fichier lu, avant toute interprétation ----------------------------------

#[derive(Debug)]
pub struct LigneBrute {
    /// Numéro de ligne dans le fichier, tel que l'agent le voit.
    pub numero: usize,
    pub valeurs: Vec<String>,
}

#[derive(Debug)]
pub struct Tableau {
    pub en_tetes: Vec<String>,
    pub lignes: Vec<LigneBrute>,
}

pub fn lire_tableau(nom_fichier: &str, octets: &[u8]) -> Result<Tableau, String> {
    let nom = nom_fichier.to_lowercase();
    let tableau = if nom.ends_with(".csv") || nom.ends_with(".txt") {
        tableau_depuis_lignes(lire_csv(octets)?)?
    } else if nom.ends_with(".xlsx") {
        let classeur = Xlsx::new(Cursor::new(octets)).map_err(|e| format!("Fichier XLSX illisible : {e}"))?;
        tableau_depuis_lignes(lire_classeur(classeur)?)?
    } else if nom.ends_with(".xls") {
        let classeur = Xls::new(Cursor::new(octets)).map_err(|e| format!("Fichier XLS illisible : {e}"))?;
        tableau_depuis_lignes(lire_classeur(classeur)?)?
    } else if nom.ends_with(".json") {
        lire_json(octets)?
    } else {
        return Err("Format non supporté. Utilisez CSV, XLSX, XLS ou JSON.".to_string());
    };
    if tableau.lignes.is_empty() {
        return Err("Le fichier ne contient aucune ligne de données".to_string());
    }
    Ok(tableau)
}

/// Les exports anciens sont souvent en Windows-1252 : sans cela, un seul
/// accent ferait refuser le fichier entier.
fn decoder_texte(octets: &[u8]) -> String {
    let utf16 = |reste: &[u8], lire: fn([u8; 2]) -> u16| {
        let unites: Vec<u16> = reste.chunks_exact(2).map(|p| lire([p[0], p[1]])).collect();
        String::from_utf16_lossy(&unites)
    };
    match octets {
        [0xEF, 0xBB, 0xBF, reste @ ..] => String::from_utf8_lossy(reste).into_owned(),
        [0xFF, 0xFE, reste @ ..] => utf16(reste, u16::from_le_bytes),
        [0xFE, 0xFF, reste @ ..] => utf16(reste, u16::from_be_bytes),
        _ => match std::str::from_utf8(octets) {
            Ok(texte) => texte.to_string(),
            Err(_) => octets.iter().map(|o| caractere_windows_1252(*o)).collect(),
        },
    }
}

fn caractere_windows_1252(octet: u8) -> char {
    const HAUT: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match octet {
        0x80..=0x9F => HAUT[usize::from(octet - 0x80)],
        autre => char::from(autre),
    }
}

/// Séparateur : celui qui découpe le plus de lignes du début du fichier, pas
/// seulement la première, qui peut être un titre.
fn separateur(texte: &str) -> u8 {
    let debut: Vec<&str> = texte.lines().filter(|l| !l.trim().is_empty()).take(LIGNES_AVANT_ENTETE).collect();
    let mut choix = (b';', 0);
    for candidat in [b';', b'\t', b'|', b','] {
        let total: usize = debut.iter().map(|l| l.matches(char::from(candidat)).count()).sum();
        // À égalité, l'ordre de la liste l'emporte : « 1500,50;1600,50 ».
        if total > choix.1 {
            choix = (candidat, total);
        }
    }
    choix.0
}

fn lire_csv(octets: &[u8]) -> Result<Vec<LigneBrute>, String> {
    let texte = decoder_texte(octets);
    let mut lecteur = csv::ReaderBuilder::new()
        .delimiter(separateur(&texte))
        .has_headers(false)
        .flexible(true)
        .from_reader(texte.as_bytes());
    let mut lignes = Vec::new();
    for enregistrement in lecteur.records() {
        let enregistrement = enregistrement.map_err(|e| format!("Ligne CSV illisible : {e}"))?;
        let numero = enregistrement.position().map_or(lignes.len() + 1, |p| p.line() as usize);
        lignes.push(LigneBrute {
            numero,
            valeurs: enregistrement.iter().map(|v| v.trim().to_string()).collect(),
        });
    }
    Ok(lignes)
}

/// Première feuille qui contient des données.
fn lire_classeur<R, RS>(mut classeur: R) -> Result<Vec<LigneBrute>, String>
where
    R: Reader<RS>,
    RS: std::io::Read + std::io::Seek,
{
    for rang in 0..classeur.sheet_names().len() {
        let Some(feuille) = classeur.worksheet_range_at(rang) else { continue };
        let feuille = feuille.map_err(|e| format!("Feuille Excel illisible : {e:?}"))?;
        if feuille.is_empty() {
            continue;
        }
        let premiere = feuille.start().map_or(0, |(ligne, _)| ligne as usize);
        return Ok(feuille
            .rows()
            .enumerate()
            .map(|(i, ligne)| LigneBrute {
                numero: premiere + i + 1,
                valeurs: ligne.iter().map(texte_cellule).collect(),
            })
            .collect());
    }
    Err("Le fichier Excel ne contient aucune donnée".to_string())
}

fn texte_cellule(cellule: &Data) -> String {
    match cellule {
        Data::Empty => String::new(),
        Data::String(valeur) => valeur.trim().to_string(),
        Data::Float(valeur) => texte_nombre(*valeur),
        Data::Int(valeur) => valeur.to_string(),
        Data::Bool(valeur) => valeur.to_string(),
        // Excel garde une date sous forme d'un nombre de jours.
        Data::DateTime(valeur) => {
            date_depuis_serie(valeur.as_f64()).unwrap_or_else(|| valeur.as_f64().to_string())
        }
        Data::DateTimeIso(valeur) | Data::DurationIso(valeur) => valeur.clone(),
        Data::Error(valeur) => format!("{valeur:?}"),
    }
}

/// Un nombre déjà numérique garde son sens : « 1500.125 » écrit tel quel
/// serait relu comme un million et demi (trois chiffres après un séparateur
/// unique = milliers). Quatre décimales lèvent l'ambiguïté.
fn texte_nombre(valeur: f64) -> String {
    if valeur.fract() == 0.0 {
        format!("{valeur:.0}")
    } else {
        format!("{valeur:.4}")
    }
}

/// Repère la ligne d'en-têtes : la première qui a autant de cellules remplies
/// que la mieux remplie du début du fichier (à une près). Les exports
/// commencent souvent par un titre ou une date d'édition.
fn tableau_depuis_lignes(mut lignes: Vec<LigneBrute>) -> Result<Tableau, String> {
    lignes.retain(|l| l.valeurs.iter().any(|v| !v.trim().is_empty()));
    let remplies = |l: &LigneBrute| l.valeurs.iter().filter(|v| !v.trim().is_empty()).count();
    let maximum = lignes.iter().take(LIGNES_AVANT_ENTETE).map(remplies).max().unwrap_or(0);
    let debut = lignes
        .iter()
        .take(LIGNES_AVANT_ENTETE)
        .position(|l| remplies(l) * 2 > maximum)
        .ok_or("Le fichier ne contient aucune ligne d'en-tête")?;
    let lignes_utiles = lignes.split_off(debut);
    let mut lignes_utiles = lignes_utiles.into_iter();
    let en_tetes = lignes_utiles.next().ok_or("Le fichier ne contient aucune ligne d'en-tête")?.valeurs;
    let lignes: Vec<LigneBrute> = lignes_utiles.collect();
    let largeur = lignes.iter().map(|l| l.valeurs.len()).max().unwrap_or(0).max(en_tetes.len());
    let en_tetes = (0..largeur)
        .map(|i| match en_tetes.get(i).map(|t| t.trim()).filter(|t| !t.is_empty()) {
            Some(titre) => titre.to_string(),
            None => format!("Colonne {}", i + 1),
        })
        .collect();
    Ok(Tableau { en_tetes, lignes })
}

/// Formes acceptées : un tableau d'objets ; un objet qui contient ce tableau
/// (« {"operations": [...]} ») ; un objet par ligne. Les objets imbriqués sont
/// mis à plat : « client.nom ».
fn lire_json(octets: &[u8]) -> Result<Tableau, String> {
    let texte = decoder_texte(octets);
    let elements = match serde_json::from_str::<serde_json::Value>(&texte) {
        Ok(valeur) => elements_json(valeur)?,
        Err(erreur) => texte
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(serde_json::from_str)
            .collect::<Result<Vec<serde_json::Value>, _>>()
            .map_err(|_| format!("Fichier JSON illisible : {erreur}"))?,
    };
    let mut en_tetes: Vec<String> = Vec::new();
    let mut rangs: HashMap<String, usize> = HashMap::new();
    let mut lignes = Vec::new();
    for (i, element) in elements.into_iter().enumerate() {
        if !element.is_object() {
            return Err(format!("Fichier JSON : l'élément {} n'est pas un objet", i + 1));
        }
        let mut champs = Vec::new();
        aplatir("", element, &mut champs);
        let mut valeurs = vec![String::new(); en_tetes.len()];
        for (nom, valeur) in champs {
            let rang = *rangs.entry(nom.clone()).or_insert_with(|| {
                en_tetes.push(nom);
                en_tetes.len() - 1
            });
            if valeurs.len() <= rang {
                valeurs.resize(rang + 1, String::new());
            }
            valeurs[rang] = valeur;
        }
        lignes.push(LigneBrute { numero: i + 1, valeurs });
    }
    Ok(Tableau { en_tetes, lignes })
}

fn elements_json(valeur: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    use serde_json::Value;
    match valeur {
        Value::Array(elements) => Ok(elements),
        Value::Object(objet) => {
            let est_liste = |v: &Value| v.as_array().is_some_and(|t| t.first().is_some_and(Value::is_object));
            let listes: Vec<&String> = objet.iter().filter(|(_, v)| est_liste(v)).map(|(nom, _)| nom).collect();
            match listes.as_slice() {
                [] => Ok(vec![Value::Object(objet)]),
                [nom] => Ok(objet[nom.as_str()].as_array().cloned().unwrap_or_default()),
                // Choisir à la place de l'agent ferait importer la mauvaise liste.
                plusieurs => Err(format!(
                    "Fichier JSON : plusieurs listes trouvées ({}). Gardez-en une seule par fichier.",
                    plusieurs.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(", ")
                )),
            }
        }
        _ => Err("Fichier JSON : une liste d'objets est attendue".to_string()),
    }
}

fn aplatir(prefixe: &str, valeur: serde_json::Value, champs: &mut Vec<(String, String)>) {
    use serde_json::Value;
    let texte = match valeur {
        Value::Object(objet) => {
            for (cle, enfant) in objet {
                let nom = if prefixe.is_empty() { cle } else { format!("{prefixe}.{cle}") };
                aplatir(&nom, enfant, champs);
            }
            return;
        }
        Value::Null => String::new(),
        Value::String(texte) => texte.trim().to_string(),
        Value::Number(nombre) if nombre.is_f64() => texte_nombre(nombre.as_f64().unwrap_or_default()),
        autre => autre.to_string(),
    };
    champs.push((prefixe.to_string(), texte));
}

// --- Informations attendues --------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nature {
    Texte,
    Montant,
    Date,
    Heure,
    Personne,
    StatutCompte,
    StatutOperation,
    TypeOperation,
    Canal,
}

struct Champ {
    /// Nom sous lequel network.rs lit la colonne.
    code: &'static str,
    libelle: &'static str,
    aide: &'static str,
    obligatoire: bool,
    nature: Nature,
    /// Noms de colonnes reconnus d'office.
    alias: &'static [&'static str],
}

const fn champ(
    code: &'static str,
    libelle: &'static str,
    obligatoire: bool,
    nature: Nature,
    aide: &'static str,
    alias: &'static [&'static str],
) -> Champ {
    Champ { code, libelle, aide, obligatoire, nature, alias }
}

const CHAMPS_COMPTES: &[Champ] = &[
    champ("account_number", "Numéro de compte", true, Nature::Texte, "",
        &["numero_compte", "num_compte", "compte", "n_compte", "numero_de_compte", "no_compte", "iban"]),
    champ("owner_identifier", "Identifiant du titulaire", true, Nature::Texte, "NPI, numéro de client, numéro de pièce ou RCCM",
        &["identifiant_client", "numero_client", "npi", "piece", "rccm", "id_client", "code_client", "matricule", "numero_piece", "ifu"]),
    champ("owner_name", "Nom du titulaire", true, Nature::Texte, "Nom et prénoms, ou raison sociale",
        &["nom_client", "client", "titulaire", "raison_sociale", "nom_et_prenoms", "nom_prenoms", "nom_complet", "nom_du_client", "nom", "intitule_compte", "intitule"]),
    champ("party_type", "Type de personne", false, Nature::Personne, "Sans colonne : personne physique",
        &["type_client", "type_personne", "personne_type", "nature_client"]),
    champ("opened_at", "Date d'ouverture", false, Nature::Date, "Sans colonne : date du jour",
        &["date_ouverture", "ouverture", "date_d_ouverture", "date_creation"]),
    champ("status", "Statut du compte", false, Nature::StatutCompte, "Actif ou fermé",
        &["statut", "etat", "statut_compte", "etat_compte"]),
    champ("city", "Ville", false, Nature::Texte, "", &["ville", "ville_domicile", "localite", "commune"]),
    champ("profession", "Profession", false, Nature::Texte, "", &["metier"]),
    champ("activity", "Activité", false, Nature::Texte, "", &["activite", "secteur_activite", "secteur"]),
    champ("monthly_income", "Revenu mensuel", false, Nature::Montant, "Converti en nombre",
        &["revenu_mensuel", "revenu_mensuel_declare", "revenu", "salaire"]),
];

const CHAMPS_OPERATIONS: &[Champ] = &[
    champ("reference", "Référence de l'opération", true, Nature::Texte, "Unique : évite d'importer deux fois la même opération",
        &["ref", "id_transaction", "transaction_id", "reference_operation", "numero_operation", "num_operation", "numero_transaction", "id_operation", "n_piece"]),
    champ("source_account_number", "Compte débité", true, Nature::Texte, "Dépôt ou retrait : le compte du client",
        &["compte_source", "compte_debit", "compte_debite", "debit", "emetteur", "compte_emetteur", "numero_compte", "num_compte", "compte"]),
    champ("destination_account_number", "Compte crédité", false, Nature::Texte, "Indispensable pour un virement ; pour un dépôt ou un retrait, le compte du client est repris",
        &["compte_destination", "compte_credit", "compte_credite", "credit", "beneficiaire_compte", "compte_beneficiaire", "compte_contrepartie", "compte_destinataire"]),
    champ("amount", "Montant", true, Nature::Montant, "Converti en nombre",
        &["montant", "somme", "montant_operation", "montant_fcfa", "montant_xof"]),
    champ("occurred_at", "Date de l'opération", true, Nature::Date, "Avec ou sans l'heure",
        &["date_operation", "date_transaction", "date", "date_heure", "date_d_operation", "horodatage"]),
    champ("occurred_time", "Heure de l'opération", false, Nature::Heure, "Seulement si elle est dans une autre colonne que la date",
        &["heure", "heure_operation", "heure_transaction", "time"]),
    champ("operation_type", "Type d'opération", false, Nature::TypeOperation, "Dépôt, retrait ou virement. Sans colonne : virement",
        &["type_operation", "nature_operation", "type_op", "type_transaction", "nature", "type"]),
    champ("currency", "Devise", false, Nature::Texte, "Sans colonne : franc CFA (XOF)", &["devise", "monnaie"]),
    champ("status", "Statut", false, Nature::StatutOperation, "Une opération annulée n'est pas analysée", &["statut", "etat"]),
    champ("channel", "Canal", false, Nature::Canal, "Guichet, mobile ou agent. Sans colonne : guichet", &["canal", "canal_operation"]),
    champ("city", "Ville", false, Nature::Texte, "", &["ville", "lieu_operation", "lieu", "localite"]),
    champ("counterparty_country", "Pays de la contrepartie", false, Nature::Texte, "Comparé aux listes du GAFI",
        &["pays_contrepartie", "pays_beneficiaire", "pays_destination", "pays"]),
];

fn champs(genre: CoreImportKind) -> &'static [Champ] {
    match genre {
        CoreImportKind::Accounts => CHAMPS_COMPTES,
        CoreImportKind::Transactions => CHAMPS_OPERATIONS,
    }
}

// --- Proposition de correspondance -------------------------------------------

/// En-tête réduit à ses mots : « N° de Compte » et « n_compte » se rejoignent.
fn mots(texte: &str) -> Vec<String> {
    normalize_header(texte)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|m| !m.is_empty() && !["de", "du", "la", "le", "l", "d", "des"].contains(m))
        .map(str::to_string)
        .collect()
}

/// D'abord les noms reconnus exactement, dans l'ordre des alias ; puis, pour
/// les champs restants, les colonnes qui contiennent tous les mots d'un alias
/// (« Montant de l'opération (FCFA) »). Une colonne n'est proposée qu'une
/// fois. L'agent vérifie et corrige : ce n'est qu'une proposition.
fn proposer(genre: CoreImportKind, en_tetes: &[String]) -> Correspondance {
    let titres: Vec<Vec<String>> = en_tetes.iter().map(|t| mots(t)).collect();
    let mut prises: HashSet<usize> = HashSet::new();
    let mut resultat = Correspondance::new();
    let noms = |c: &'static Champ| std::iter::once(c.code).chain(c.alias.iter().copied()).map(mots);

    for c in champs(genre) {
        let trouve = noms(c).find_map(|nom| (0..titres.len()).find(|i| !prises.contains(i) && titres[*i] == nom));
        if let Some(i) = trouve {
            prises.insert(i);
            resultat.insert(c.code.to_string(), i);
        }
    }
    for c in champs(genre).iter().filter(|c| !resultat.contains_key(c.code)).collect::<Vec<_>>() {
        let trouve = noms(c)
            .flat_map(|nom| {
                (0..titres.len())
                    .filter(|i| !prises.contains(i) && nom.iter().all(|m| titres[*i].contains(m)))
                    .map(|i| (nom.len(), i))
                    .collect::<Vec<_>>()
            })
            .max_by_key(|(longueur, i)| (*longueur, std::cmp::Reverse(*i)));
        if let Some((_, i)) = trouve {
            prises.insert(i);
            resultat.insert(c.code.to_string(), i);
        }
    }
    resultat
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColonneVue {
    pub nom: String,
    pub exemples: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampVue {
    pub code: String,
    pub libelle: String,
    pub aide: String,
    pub obligatoire: bool,
    /// Colonne proposée, si une ressemble.
    pub proposition: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyseFichier {
    pub total_lignes: usize,
    pub colonnes: Vec<ColonneVue>,
    pub champs: Vec<ChampVue>,
}

/// Étape 1 : ce que contient le fichier et la correspondance proposée.
pub fn analyser(genre: CoreImportKind, nom_fichier: &str, octets: &[u8]) -> Result<AnalyseFichier, String> {
    let tableau = lire_tableau(nom_fichier, octets)?;
    let proposition = proposer(genre, &tableau.en_tetes);
    let colonnes = tableau
        .en_tetes
        .iter()
        .enumerate()
        .map(|(i, nom)| ColonneVue {
            nom: nom.clone(),
            exemples: tableau
                .lignes
                .iter()
                .filter_map(|l| l.valeurs.get(i).filter(|v| !v.is_empty()).cloned())
                .take(EXEMPLES_PAR_COLONNE)
                .collect(),
        })
        .collect();
    let champs = champs(genre)
        .iter()
        .map(|c| ChampVue {
            code: c.code.to_string(),
            libelle: c.libelle.to_string(),
            aide: c.aide.to_string(),
            obligatoire: c.obligatoire,
            proposition: proposition.get(c.code).copied(),
        })
        .collect();
    Ok(AnalyseFichier { total_lignes: tableau.lignes.len(), colonnes, champs })
}

// --- Conversion --------------------------------------------------------------

#[derive(Debug)]
pub struct LigneConvertie {
    pub numero: usize,
    /// Ligne d'origine, pour le compte rendu des rejets.
    pub brute: String,
    /// Une valeur par en-tête du lot, ou le motif du rejet.
    pub valeurs: Result<Vec<String>, String>,
}

#[derive(Debug)]
pub struct LotConverti {
    /// Codes des champs, dans l'ordre des valeurs.
    pub en_tetes: Vec<String>,
    pub lignes: Vec<LigneConvertie>,
    pub avertissements: Vec<String>,
    /// « Montant <- MT_OPE ; … », pour le journal.
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ordre {
    JourMois,
    MoisJour,
}

/// Lit le fichier et convertit toutes ses lignes, sans rien enregistrer.
/// Sans correspondance, celle que le module propose est appliquée.
pub fn convertir(
    genre: CoreImportKind,
    nom_fichier: &str,
    octets: &[u8],
    correspondance: Option<&Correspondance>,
) -> Result<LotConverti, String> {
    let tableau = lire_tableau(nom_fichier, octets)?;
    let proposee;
    let correspondance = match correspondance {
        Some(choisie) => {
            controler_correspondance(genre, &tableau, choisie)?;
            choisie
        }
        None => {
            proposee = proposer(genre, &tableau.en_tetes);
            &proposee
        }
    };
    let retenus: Vec<(&Champ, usize)> = champs(genre)
        .iter()
        .filter_map(|c| correspondance.get(c.code).map(|i| (c, *i)))
        .collect();

    let mut avertissements = Vec::new();
    let mut ordres: HashMap<&str, Ordre> = HashMap::new();
    for (c, colonne) in retenus.iter().filter(|(c, _)| c.nature == Nature::Date) {
        let valeurs = tableau.lignes.iter().filter_map(|l| l.valeurs.get(*colonne));
        let ordre = ordre_des_dates(valeurs.map(String::as_str));
        if ordre == Ordre::MoisJour {
            avertissements.push(format!(
                "{} : les dates de la colonne « {} » sont écrites mois/jour/année, elles sont lues ainsi.",
                c.libelle, tableau.en_tetes[*colonne]
            ));
        }
        ordres.insert(c.code, ordre);
    }

    let en_tetes: Vec<String> = match genre {
        CoreImportKind::Accounts => CHAMPS_COMPTES,
        CoreImportKind::Transactions => CHAMPS_OPERATIONS,
    }
    .iter()
    .filter(|c| c.nature != Nature::Heure)
    .map(|c| c.code.to_string())
    .collect();

    let lignes: Vec<LigneConvertie> = tableau
        .lignes
        .iter()
        .map(|ligne| LigneConvertie {
            numero: ligne.numero,
            brute: ligne.valeurs.join(" | "),
            valeurs: convertir_ligne(genre, ligne, &retenus, &ordres).map(|valeurs| {
                en_tetes.iter().map(|code| valeurs.get(code.as_str()).cloned().unwrap_or_default()).collect()
            }),
        })
        .collect();

    let cle = &en_tetes[0];
    let mut vues = HashSet::new();
    let doublons = lignes
        .iter()
        .filter_map(|l| l.valeurs.as_ref().ok().map(|v| &v[0]))
        .filter(|v| !vues.insert(v.as_str()))
        .count();
    if doublons > 0 {
        let libelle = champs(genre).iter().find(|c| c.code == cle).map_or("Clé", |c| c.libelle);
        avertissements.push(format!(
            "{libelle} : {doublons} ligne(s) répètent une valeur déjà présente dans le fichier. Seule la dernière sera gardée."
        ));
    }

    let description = retenus
        .iter()
        .map(|(c, i)| format!("{} <- {}", c.libelle, tableau.en_tetes[*i]))
        .collect::<Vec<_>>()
        .join(" ; ");
    Ok(LotConverti { en_tetes, lignes, avertissements, description })
}

fn controler_correspondance(genre: CoreImportKind, tableau: &Tableau, choisie: &Correspondance) -> Result<(), String> {
    for (code, colonne) in choisie {
        if !champs(genre).iter().any(|c| c.code == code) {
            return Err(format!("Information inconnue : {code}"));
        }
        if *colonne >= tableau.en_tetes.len() {
            return Err("La correspondance ne va pas avec ce fichier : choisissez à nouveau les colonnes".to_string());
        }
    }
    let manquants: Vec<&str> = champs(genre)
        .iter()
        .filter(|c| c.obligatoire && !choisie.contains_key(c.code))
        .map(|c| c.libelle)
        .collect();
    if manquants.is_empty() {
        Ok(())
    } else {
        Err(format!("Indiquez la colonne de : {}", manquants.join(", ")))
    }
}

fn convertir_ligne(
    genre: CoreImportKind,
    ligne: &LigneBrute,
    retenus: &[(&Champ, usize)],
    ordres: &HashMap<&str, Ordre>,
) -> Result<HashMap<&'static str, String>, String> {
    let mut valeurs: HashMap<&'static str, String> = HashMap::new();
    let mut heure = String::new();
    for (c, colonne) in retenus {
        let brute = ligne.valeurs.get(*colonne).map(|v| v.trim()).unwrap_or_default();
        if brute.is_empty() {
            continue;
        }
        let convertie = match c.nature {
            Nature::Texte => brute.to_string(),
            Nature::Montant => convertir_montant(brute).map_err(|e| format!("{} : {e}", c.libelle))?.to_string(),
            Nature::Date => {
                let ordre = ordres.get(c.code).copied().unwrap_or(Ordre::JourMois);
                convertir_date(brute, ordre).ok_or_else(|| format!("{} : date non comprise « {brute} »", c.libelle))?
            }
            Nature::Heure => {
                heure = convertir_heure(brute).ok_or_else(|| format!("{} : heure non comprise « {brute} »", c.libelle))?;
                continue;
            }
            Nature::Personne => match normalize_party_type(brute) {
                "legal_entity" => "personne morale".to_string(),
                _ => "personne physique".to_string(),
            },
            Nature::StatutCompte => match normalize_account_status(brute) {
                "closed" => "fermé".to_string(),
                _ => "actif".to_string(),
            },
            Nature::StatutOperation => match normalize_transaction_status(brute) {
                "reversed" => "annulée".to_string(),
                _ => "passée".to_string(),
            },
            Nature::TypeOperation => normalize_operation_type(brute)?.unwrap_or_default().to_string(),
            Nature::Canal => normalize_channel(brute)?.unwrap_or_default().to_string(),
        };
        valeurs.insert(c.code, convertie);
    }

    if matches!(genre, CoreImportKind::Transactions) {
        // Dépôt ou retrait en espèces : un seul compte, celui du client.
        if matches!(valeurs.get("operation_type").map(String::as_str), Some("depot" | "retrait")) {
            let (source, destination) = ("source_account_number", "destination_account_number");
            match (valeurs.get(source).cloned(), valeurs.get(destination).cloned()) {
                (Some(compte), None) => valeurs.insert(destination, compte),
                (None, Some(compte)) => valeurs.insert(source, compte),
                _ => None,
            };
        }
        if !heure.is_empty() {
            if let Some(date) = valeurs.get_mut("occurred_at") {
                date.truncate(10);
                date.push(' ');
                date.push_str(&heure);
            }
        }
        if !valeurs.contains_key("destination_account_number") {
            controler_presence(genre, &valeurs)?;
            return Err("Compte crédité absent : il est indispensable pour un virement".to_string());
        }
    }
    controler_presence(genre, &valeurs)?;
    Ok(valeurs)
}

fn controler_presence(genre: CoreImportKind, valeurs: &HashMap<&'static str, String>) -> Result<(), String> {
    match champs(genre).iter().find(|c| c.obligatoire && !valeurs.contains_key(c.code)) {
        Some(c) => Err(format!("Champ obligatoire absent : {}", c.libelle)),
        None => Ok(()),
    }
}

/// « 1 500 000 FCFA » -> 1500000. Seule la mention du franc CFA est retirée :
/// « 1500 EUR » reste refusé, la devise a sa propre colonne.
fn convertir_montant(valeur: &str) -> Result<i64, String> {
    let majuscules: String = valeur.to_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
    let nu = ["FRANCSCFA", "FRCFA", "F.CFA", "FCFA", "CFA", "XOF", "F"]
        .iter()
        .find_map(|devise| majuscules.strip_suffix(devise).or_else(|| majuscules.strip_prefix(devise)))
        .unwrap_or(&majuscules);
    parse_amount(nu).map_err(|erreur| {
        // Le motif cite la valeur telle que l'agent la voit dans son fichier.
        match erreur.split_once(" : ") {
            Some((motif, _)) => format!("{motif} : {valeur}"),
            None => erreur,
        }
    })
}

/// Nombre de jours d'Excel (1 = 1er janvier 1900) -> date, avec l'heure si
/// elle est renseignée. Hors de 1954-2119 : ce n'est pas une date.
fn date_depuis_serie(serie: f64) -> Option<String> {
    if !(20_000.0..80_000.0).contains(&serie) {
        return None;
    }
    let secondes = (serie * 86_400.0).round() as i64;
    let instant = NaiveDate::from_ymd_opt(1899, 12, 30)?.and_time(NaiveTime::MIN) + Duration::seconds(secondes);
    Some(if secondes % 86_400 == 0 {
        instant.format("%Y-%m-%d").to_string()
    } else {
        instant.format("%Y-%m-%d %H:%M:%S").to_string()
    })
}

/// Trois nombres séparés par « / », « - » ou « . », en tête de la valeur.
fn trois_nombres(valeur: &str) -> Option<[&str; 3]> {
    let date = valeur.split([' ', 'T', 't']).next()?;
    let morceaux: Vec<&str> = date.split(['/', '-', '.']).collect();
    match morceaux.as_slice() {
        [a, b, c] if morceaux.iter().all(|m| !m.is_empty() && m.len() <= 4 && m.bytes().all(|o| o.is_ascii_digit())) => {
            Some([a, b, c])
        }
        _ => None,
    }
}

/// Jour d'abord, l'usage de la sous-région, sauf si la colonne elle-même
/// prouve le contraire : au moins une date impossible en jour/mois, et aucune
/// impossible en mois/jour.
fn ordre_des_dates<'a>(valeurs: impl Iterator<Item = &'a str>) -> Ordre {
    let (mut jour_impossible, mut mois_impossible) = (false, false);
    for valeur in valeurs {
        let Some([a, b, _]) = trois_nombres(valeur) else { continue };
        if a.len() == 4 {
            continue;
        }
        let grand = |m: &str| m.parse::<u32>().is_ok_and(|n| n > 12);
        jour_impossible |= grand(b);
        mois_impossible |= grand(a);
    }
    if jour_impossible && !mois_impossible {
        Ordre::MoisJour
    } else {
        Ordre::JourMois
    }
}

fn mois_en_lettres(mot: &str) -> Option<u32> {
    let mot = normalize_header(mot.trim_end_matches('.'));
    const MOIS: [(&str, u32); 19] = [
        ("janv", 1), ("jan", 1), ("fev", 2), ("feb", 2), ("mar", 3), ("avr", 4), ("apr", 4), ("mai", 5),
        ("may", 5), ("juin", 6), ("jun", 6), ("juil", 7), ("jul", 7), ("aou", 8), ("aug", 8), ("sep", 9),
        ("oct", 10), ("nov", 11), ("dec", 12),
    ];
    MOIS.iter().find(|(debut, _)| mot.starts_with(debut)).map(|(_, numero)| *numero)
}

/// Date -> « AAAA-MM-JJ », suivie de « HH:MM:SS » si l'heure est donnée.
/// `None` si la valeur n'est pas comprise.
fn convertir_date(valeur: &str, ordre: Ordre) -> Option<String> {
    let valeur = valeur.trim();
    let chiffres = !valeur.is_empty() && valeur.bytes().all(|o| o.is_ascii_digit());
    if chiffres {
        let nombre: i64 = valeur.parse().ok()?;
        return match valeur.len() {
            5 => date_depuis_serie(nombre as f64),
            8 => assembler(&valeur[..4], &valeur[4..6], &valeur[6..], ""),
            10 => Some(DateTime::from_timestamp(nombre, 0)?.format("%Y-%m-%d %H:%M:%S").to_string()),
            13 => Some(DateTime::from_timestamp_millis(nombre)?.format("%Y-%m-%d %H:%M:%S").to_string()),
            14 => assembler(
                &valeur[..4],
                &valeur[4..6],
                &valeur[6..8],
                &format!("{}:{}:{}", &valeur[8..10], &valeur[10..12], &valeur[12..]),
            ),
            _ => None,
        };
    }
    if let Some([a, b, c]) = trois_nombres(valeur) {
        let reste = valeur.split_once([' ', 'T', 't']).map_or("", |(_, r)| r);
        return match (a.len(), c.len(), ordre) {
            (4, _, _) => assembler(a, b, c, reste),
            (1 | 2, 4 | 2, Ordre::JourMois) => assembler(c, b, a, reste),
            (1 | 2, 4 | 2, Ordre::MoisJour) => assembler(c, a, b, reste),
            _ => None,
        };
    }
    if let Some(date) = valeur.replace(',', ".").parse::<f64>().ok().and_then(date_depuis_serie) {
        return Some(date);
    }
    // « 18 septembre 2026 à 10h05 », « 18-Sep-2026 ».
    let separe = valeur.replacen('-', " ", 2);
    let mut mots = separe.split_whitespace();
    let jour = mots.next()?.trim_end_matches("er");
    let mois = mois_en_lettres(mots.next()?)?.to_string();
    let annee = mots.next()?;
    assembler(annee, &mois, jour, &mots.filter(|m| *m != "à").collect::<Vec<_>>().join(" "))
}

fn assembler(annee: &str, mois: &str, jour: &str, heure: &str) -> Option<String> {
    let annee: i32 = match annee.len() {
        4 => annee.parse().ok()?,
        // 70 à 99 : années 1900 (ouvertures de comptes anciens).
        2 => annee.parse::<i32>().ok().map(|a| if a >= 70 { 1900 + a } else { 2000 + a })?,
        _ => return None,
    };
    if !(1900..=2100).contains(&annee) {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(annee, mois.parse().ok()?, jour.parse().ok()?)?;
    if heure.trim().is_empty() {
        Some(date.to_string())
    } else {
        Some(format!("{date} {}", convertir_heure(heure)?))
    }
}

/// « 10:05 », « 10h05 », « 2:05:30 PM », « 10:05:30.123Z », « 10:05+01:00 »,
/// ou une fraction de jour d'Excel (0,5 = midi). L'heure écrite est gardée :
/// le décalage horaire n'est pas appliqué.
fn convertir_heure(valeur: &str) -> Option<String> {
    let mut texte = valeur.trim().to_lowercase();
    if let Ok(fraction) = texte.replace(',', ".").parse::<f64>() {
        if texte.contains(['.', ',']) && (0.0..1.0).contains(&fraction) {
            let secondes = ((fraction * 86_400.0).round() as u32).min(86_399);
            return Some(NaiveTime::from_num_seconds_from_midnight_opt(secondes, 0)?.format("%H:%M:%S").to_string());
        }
    }
    let mut decalage = 0;
    for (suffixe, apres_midi) in [("am", false), ("pm", true)] {
        if let Some(debut) = texte.strip_suffix(suffixe) {
            let debut = debut.trim().to_string();
            let douze = debut.split(':').next()? == "12";
            decalage = match (apres_midi, douze) {
                (true, false) => 12,
                (false, true) => -12,
                _ => 0,
            };
            texte = debut;
            break;
        }
    }
    let sans_zone = texte.trim_end_matches('z').split(['+', '-', '.']).next()?.trim();
    let sans_zone = sans_zone.trim_end_matches('h').replace('h', ":");
    let morceaux: Vec<&str> = sans_zone.split(':').map(str::trim).collect();
    if morceaux.len() > 3 || (morceaux.len() == 1 && !valeur.to_lowercase().contains('h')) {
        return None;
    }
    let lire = |i: usize| morceaux.get(i).map_or(Some(0), |m| m.parse::<i32>().ok());
    let heure = u32::try_from(lire(0)? + decalage).ok()?;
    let instant = NaiveTime::from_hms_opt(heure, u32::try_from(lire(1)?).ok()?, u32::try_from(lire(2)?).ok()?)?;
    Some(instant.format("%H:%M:%S").to_string())
}

// --- Aperçu avant enregistrement ---------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneApercu {
    pub numero: usize,
    pub valeurs: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Apercu {
    pub total_lignes: usize,
    pub lignes_valides: usize,
    pub lignes_rejetees: usize,
    /// Libellés des colonnes affichées.
    pub en_tetes: Vec<String>,
    pub lignes: Vec<LigneApercu>,
    pub erreurs: Vec<CoreImportErrorView>,
    pub avertissements: Vec<String>,
}

/// Étape 2 : le résultat de la conversion de tout le fichier, sans écriture.
pub fn apercu(
    genre: CoreImportKind,
    nom_fichier: &str,
    octets: &[u8],
    correspondance: &Correspondance,
) -> Result<Apercu, String> {
    let lot = convertir(genre, nom_fichier, octets, Some(correspondance))?;
    // Compte crédité : repris du compte débité, donc affiché même sans colonne.
    let affiches: Vec<(usize, &str)> = lot
        .en_tetes
        .iter()
        .enumerate()
        .filter(|(_, code)| correspondance.contains_key(code.as_str()) || *code == "destination_account_number")
        .filter_map(|(i, code)| champs(genre).iter().find(|c| c.code == code).map(|c| (i, c.libelle)))
        .collect();
    let valides = lot.lignes.iter().filter(|l| l.valeurs.is_ok()).count();
    Ok(Apercu {
        total_lignes: lot.lignes.len(),
        lignes_valides: valides,
        lignes_rejetees: lot.lignes.len() - valides,
        en_tetes: affiches.iter().map(|(_, libelle)| libelle.to_string()).collect(),
        lignes: lot
            .lignes
            .iter()
            .filter_map(|l| l.valeurs.as_ref().ok().map(|v| (l.numero, v)))
            .take(LIGNES_APERCU)
            .map(|(numero, v)| LigneApercu { numero, valeurs: affiches.iter().map(|(i, _)| v[*i].clone()).collect() })
            .collect(),
        erreurs: lot
            .lignes
            .iter()
            .filter_map(|l| {
                l.valeurs.as_ref().err().map(|message| CoreImportErrorView {
                    row_number: l.numero,
                    message: message.clone(),
                    raw_row: l.brute.clone(),
                })
            })
            .take(ERREURS_APERCU)
            .collect(),
        avertissements: lot.avertissements,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour(valeur: &str) -> Option<String> {
        convertir_date(valeur, Ordre::JourMois)
    }

    fn colonnes(paires: &[(&str, usize)]) -> Correspondance {
        paires.iter().map(|(code, i)| (code.to_string(), *i)).collect()
    }

    #[test]
    fn les_dates_usuelles_sont_converties() {
        for (saisie, attendu) in [
            ("2026-09-18", "2026-09-18"),
            ("2026-09-18 09:20:00", "2026-09-18 09:20:00"),
            ("2026-09-18T09:20:00.123Z", "2026-09-18 09:20:00"),
            ("2026-09-18T09:20:00+01:00", "2026-09-18 09:20:00"),
            ("18/09/2026", "2026-09-18"),
            ("18/09/2026 10:05", "2026-09-18 10:05:00"),
            ("18-09-26 10h05", "2026-09-18 10:05:00"),
            ("1.2.2025", "2025-02-01"),
            ("20260918", "2026-09-18"),
            ("20260918102030", "2026-09-18 10:20:30"),
            ("46283", "2026-09-18"),
            ("46283.5", "2026-09-18 12:00:00"),
            ("18 septembre 2026 à 10h05", "2026-09-18 10:05:00"),
            ("1er août 2026", "2026-08-01"),
            ("18-Sep-2026", "2026-09-18"),
            ("18/09/2026 2:05:30 PM", "2026-09-18 14:05:30"),
        ] {
            assert_eq!(jour(saisie).as_deref(), Some(attendu), "{saisie}");
        }
    }

    #[test]
    fn une_date_impossible_ou_incomprise_est_refusee() {
        for saisie in ["", "31/02/2026", "18/09", "hier", "18/13/2026", "12", "18/09/2026 25:00", "18/09/20266", "é", "2026-é9-18"] {
            assert_eq!(jour(saisie), None, "{saisie}");
        }
    }

    #[test]
    fn lordre_mois_jour_se_deduit_de_toute_la_colonne() {
        assert_eq!(ordre_des_dates(["03/04/2026", "09/18/2026"].into_iter()), Ordre::MoisJour);
        assert_eq!(ordre_des_dates(["03/04/2026", "18/09/2026"].into_iter()), Ordre::JourMois);
        assert_eq!(ordre_des_dates(["03/04/2026"].into_iter()), Ordre::JourMois);
        // Contradictoire : jour d'abord, et la date impossible sera rejetée.
        assert_eq!(ordre_des_dates(["18/09/2026", "09/18/2026"].into_iter()), Ordre::JourMois);
    }

    #[test]
    fn les_montants_ecrits_en_texte_deviennent_des_nombres() {
        for (saisie, attendu) in [
            ("1 500 000 FCFA", 1_500_000),
            ("1.500.000 F CFA", 1_500_000),
            ("XOF 250000", 250_000),
            ("75 000 F", 75_000),
            ("1500,50", 1501),
        ] {
            assert_eq!(convertir_montant(saisie), Ok(attendu), "{saisie}");
        }
        for refuse in ["1500 EUR", "abc", "-500 FCFA", "FCFA"] {
            assert!(convertir_montant(refuse).is_err(), "{refuse}");
        }
    }

    #[test]
    fn un_nombre_a_trois_decimales_nest_pas_multiplie_par_mille() {
        assert_eq!(convertir_montant(&texte_cellule(&Data::Float(1500.125))), Ok(1500));
        let t = lire_tableau("a.json", br#"[{"m": 1500.125, "n": 1500000.0}]"#).unwrap();
        assert_eq!(convertir_montant(&t.lignes[0].valeurs[0]), Ok(1500));
        assert_eq!(convertir_montant(&t.lignes[0].valeurs[1]), Ok(1_500_000));
    }

    #[test]
    fn un_export_aux_colonnes_inconnues_simporte_avec_la_correspondance_choisie() {
        // Titre au-dessus, accents Windows-1252, tabulations, en-têtes maison.
        let texte = "Relevé du jour\nCOL_A\tCOL_B\tCOL_C\tCOL_D\tCOL_E\nX1\tC-9\t25 000 FCFA\t18/09/2026\tdépôt espèces\nX2\tC-9\tabc\t18/09/2026\tdépôt\n";
        let octets: Vec<u8> = texte.chars().map(|c| c as u32 as u8).collect();
        let analyse = analyser(CoreImportKind::Transactions, "releve.csv", &octets).unwrap();
        assert_eq!(analyse.total_lignes, 2);
        assert_eq!(analyse.colonnes[4].exemples[0], "dépôt espèces");
        assert!(analyse.champs.iter().all(|c| c.proposition.is_none()));

        let choix = colonnes(&[
            ("reference", 0),
            ("source_account_number", 1),
            ("amount", 2),
            ("occurred_at", 3),
            ("operation_type", 4),
        ]);
        let a = apercu(CoreImportKind::Transactions, "releve.csv", &octets, &choix).unwrap();
        assert_eq!((a.lignes_valides, a.lignes_rejetees), (1, 1));
        assert_eq!(a.lignes[0].numero, 3);
        assert_eq!(a.lignes[0].valeurs, ["X1", "C-9", "C-9", "25000", "2026-09-18", "depot"]);
        assert_eq!(a.erreurs[0].row_number, 4);
        assert!(a.erreurs[0].message.contains("Montant"), "{}", a.erreurs[0].message);
    }

    #[test]
    fn un_champ_obligatoire_sans_colonne_est_signale() {
        let erreur = apercu(CoreImportKind::Transactions, "a.csv", b"a;b\n1;2\n", &colonnes(&[("reference", 0)])).unwrap_err();
        assert!(erreur.contains("Montant") && erreur.contains("Date de l'opération"), "{erreur}");
        assert!(apercu(CoreImportKind::Transactions, "a.csv", b"a;b\n1;2\n", &colonnes(&[("reference", 9)])).is_err());
    }

    #[test]
    fn un_virement_sans_compte_credite_est_rejete() {
        let csv = b"reference;compte;montant;date;type\nT1;C1;1000;2026-09-18;virement\n";
        let lot = convertir(CoreImportKind::Transactions, "a.csv", csv, None).unwrap();
        assert!(lot.lignes[0].valeurs.as_ref().unwrap_err().contains("Compte crédité"));
    }

    #[test]
    fn les_colonnes_proches_sont_proposees() {
        let analyse = analyser(
            CoreImportKind::Transactions,
            "a.csv",
            "N° Opération;Numéro de compte;Montant de l'opération (FCFA);Date d'opération;Heure\n1;C;5;2026-01-01;10h30\n".as_bytes(),
        )
        .unwrap();
        let propose = |code: &str| analyse.champs.iter().find(|c| c.code == code).unwrap().proposition;
        assert_eq!(propose("source_account_number"), Some(1));
        assert_eq!(propose("amount"), Some(2));
        assert_eq!(propose("occurred_at"), Some(3));
        assert_eq!(propose("occurred_time"), Some(4));
    }

    #[test]
    fn la_date_et_lheure_de_deux_colonnes_sont_reunies() {
        let csv = b"reference;compte_source;compte_destination;montant;date;heure\nT1;C1;C2;1000;18/09/2026;10h30\n";
        let lot = convertir(CoreImportKind::Transactions, "a.csv", csv, None).unwrap();
        assert!(lot.lignes[0].valeurs.as_ref().unwrap().contains(&"2026-09-18 10:30:00".to_string()));
    }

    #[test]
    fn le_json_accepte_une_liste_un_objet_enveloppe_et_un_objet_par_ligne() {
        for texte in [
            r#"[{"ref":"A","client":{"compte":"C1"}},{"ref":"B","devise":"XOF"}]"#,
            r#"{"total":2,"operations":[{"ref":"A","client":{"compte":"C1"}},{"ref":"B","devise":"XOF"}]}"#,
            "{\"ref\":\"A\",\"client\":{\"compte\":\"C1\"}}\n{\"ref\":\"B\",\"devise\":\"XOF\"}\n",
        ] {
            let t = lire_tableau("a.json", texte.as_bytes()).unwrap();
            assert_eq!(t.lignes.len(), 2, "{texte}");
            let rang = |nom: &str| t.en_tetes.iter().position(|e| e == nom).unwrap();
            assert_eq!(t.lignes[0].valeurs[rang("client.compte")], "C1");
            assert_eq!(t.lignes[1].valeurs[rang("devise")], "XOF");
        }
        assert!(lire_tableau("a.json", b"[1,2]").is_err());
        assert!(lire_tableau("a.json", b"{oups").is_err());
        assert!(lire_tableau("a.json", br#"{"a":[{"x":1}],"b":[{"x":2}]}"#).unwrap_err().contains("plusieurs listes"));
    }

    #[test]
    fn les_references_repetees_sont_annoncees() {
        let csv = b"reference;compte_source;compte_destination;montant;date\nT1;A;B;10;2026-01-01\nT1;A;B;20;2026-01-02\n";
        let lot = convertir(CoreImportKind::Transactions, "a.csv", csv, None).unwrap();
        assert!(lot.avertissements[0].contains("1 ligne(s)"), "{:?}", lot.avertissements);
    }

    /// Les deux exemples remis aux testeurs : mêmes opérations en Excel (vraies
    /// cellules de date, nombres et textes mêlés) et en JSON.
    #[test]
    fn les_exemples_excel_et_json_donnent_le_meme_resultat() {
        let lire = |nom: &str| {
            let chemin: std::path::PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "docs", "exemples", nom].iter().collect();
            std::fs::read(chemin).unwrap()
        };
        for (nom, titres) in [
            ("export_colonnes_libres.xlsx", ["N° pièce", "Cpte", "Cpte 2", "Mvt", "Quand", "Libellé mvt", "Via"]),
            ("export_colonnes_libres.json", ["id", "client.cpte", "vers", "mvt", "quand", "libelle", "via"]),
        ] {
            let octets = lire(nom);
            let analyse = analyser(CoreImportKind::Transactions, nom, &octets).unwrap();
            let codes = [
                "reference", "source_account_number", "destination_account_number", "amount", "occurred_at",
                "operation_type", "channel",
            ];
            let choix: Correspondance = codes
                .iter()
                .zip(titres)
                .map(|(code, titre)| (code.to_string(), analyse.colonnes.iter().position(|c| c.nom == titre).unwrap()))
                .collect();
            let a = apercu(CoreImportKind::Transactions, nom, &octets, &choix).unwrap();
            assert_eq!((a.total_lignes, a.lignes_valides, a.lignes_rejetees), (5, 4, 1), "{nom}");
            assert!(a.erreurs[0].message.contains("montant illisible"), "{nom}");
            let valeurs: Vec<String> = a.lignes.iter().map(|l| l.valeurs.join("|")).collect();
            assert_eq!(
                valeurs,
                [
                    "OP-7001|CF-914900|CF-914900|1250000|2026-09-18 09:20:00|depot|guichet",
                    "OP-7002|CF-914900|CF-900003|85000|2026-09-18 11:05:00|virement|mobile",
                    "OP-7003|CF-914900|CF-914900|45000|2026-09-19 16:10:00|retrait|guichet",
                    "OP-7005|CF-914900|CF-914900|60001|2026-09-20 08:45:00|depot|agent",
                ],
                "{nom}"
            );
            // Jeu de données des essais d'écran, écrit seulement sur demande.
            if let Ok(dossier) = std::env::var("VIGIE_ESSAI_ECRAN") {
                let json = serde_json::json!({ "analyse": analyse, "apercu": a, "choix": choix });
                std::fs::write(format!("{dossier}/{nom}.sortie.json"), json.to_string()).unwrap();
            }
        }
    }
}
