use chrono::Utc;
use printpdf::{
    BuiltinFont, Color, Greyscale, Image, ImageTransform, IndirectFontRef, Line, LineDashPattern,
    Mm, PdfDocument, PdfDocumentReference, PdfLayerIndex, PdfLayerReference, PdfPageIndex, Point,
    Rect, Rgb,
};
use printpdf::path::PaintMode;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use uuid::Uuid;

// Déclaration de Soupçon — reproduction fidèle du formulaire CENTIF-BENIN
// (article 79 de la loi n°2018-17 du 25 juillet 2018 relative à la LBC/FT).
// Proposée en projet dès qu'un avis technique ou une décision de la fiche
// d'analyse retient « Déclaration à la CENTIF » : pré-remplie depuis le
// dossier, entièrement modifiable, jamais transmise automatiquement — seul
// l'export PDF matérialise le document, à charge pour l'agent de le déposer
// lui-même auprès de la CENTIF. Module isolé, comme le reste du projet.
//
// La mise en page reprend celle du formulaire papier officiel
// (DECLARATION_D_OPERATION_SUSPECTE.docx, à la racine du dépôt) : en-tête
// République du Bénin et logo CENTIF, titre et référence légale, puis les
// mêmes blocs encadrés portant leur intitulé sur une bande verticale, dans
// le même ordre et avec les mêmes libellés de champs. Un agent de la CENTIF
// doit retrouver le document qu'il a l'habitude de recevoir, pas une sortie
// d'outil informatique : c'est une pièce administrative avant d'être un
// export.

/// Armoiries et en-tête « Ministère de l'Économie et des Finances /
/// République du Bénin », extraits du formulaire officiel.
const LOGO_REPUBLIQUE: &[u8] = include_bytes!("../assets/entete-republique-benin.png");
/// Logo de la Cellule Nationale de Traitement des Informations Financières.
const LOGO_CENTIF: &[u8] = include_bytes!("../assets/logo-centif.jpg");

const PAGE_LARGEUR: f64 = 210.0;
const PAGE_HAUTEUR: f64 = 297.0;
const MARGE_GAUCHE: f64 = 13.0;
const MARGE_DROITE: f64 = 13.0;
/// Plancher du contenu : en dessous vient la mention de confidentialité,
/// reprise en pied de chaque page comme sur le formulaire papier.
const MARGE_BAS: f64 = 34.0;
const PADDING: f64 = 3.0;

/// Bords du cadre arrondi qui entoure chaque bloc.
const X_BLOC_GAUCHE: f64 = 18.0;
const X_BLOC_DROITE: f64 = 192.0;
/// Rayon des coins arrondis du cadre, repris du formulaire.
const RAYON_COIN: f64 = 7.0;

/// Bord gauche du texte à l'intérieur d'un bloc.
const X_TEXTE: f64 = X_BLOC_GAUCHE + 6.0;
/// Bord droit du texte à l'intérieur d'un bloc.
const X_FIN: f64 = X_BLOC_DROITE - 6.0;

/// Mention reprise au bas de chaque page du formulaire officiel.
const MENTION_CONFIDENTIALITE: &str = "Article 82- alinéa 1 et 2 de la loi 2018-17 du 25 juillet 2018 portant LBC/FT en République du Bénin : Ces déclarations sont confidentielles et ne peuvent être communiquées au propriétaire des sommes ou à l'auteur des opérations induisant une déclaration de soupçon.";

fn encre_foncee() -> Color {
    Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None))
}

/// Vert des bandeaux de titre, relevé dans le formulaire officiel (8BF195).
fn vert_bandeau() -> Color {
    Color::Rgb(Rgb::new(139.0 / 255.0, 241.0 / 255.0, 149.0 / 255.0, None))
}

/// Gris du pavé de signature, relevé dans le formulaire officiel (BFBFBF).
fn gris_signature() -> Color {
    Color::Rgb(Rgb::new(0.749, 0.749, 0.749, None))
}

fn gris(valeur: f32) -> Color {
    Color::Greyscale(Greyscale::new(valeur, None))
}

fn noir() -> Color {
    Color::Greyscale(Greyscale::new(0.0, None))
}

/// Largeurs Helvetica et Helvetica-Bold (métriques AFM standard, en
/// millièmes de cadratin) pour les codes ASCII 32 à 126. printpdf n'expose
/// pas les métriques de ses polices intégrées, et une moyenne par caractère
/// ne suffit pas : un intitulé tout en capitales est près de moitié plus
/// large qu'un texte en minuscules, ce qui faisait déborder les intitulés
/// verticaux de leur bande.
const LARGEURS_HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const LARGEURS_HELVETICA_GRAS: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Largeur d'un texte en millimètres, à la taille donnée. Les caractères
/// accentués sont mesurés comme leur lettre de base, dont ils partagent la
/// chasse dans ces polices.
fn largeur_approx(texte: &str, taille: f32, gras: bool) -> f64 {
    let table = if gras { &LARGEURS_HELVETICA_GRAS } else { &LARGEURS_HELVETICA };
    let milliemes: u32 = texte
        .chars()
        .map(|caractere| {
            let base = sans_accent(caractere);
            if (' '..='~').contains(&base) {
                u32::from(table[base as usize - 32])
            } else {
                u32::from(table[('o' as usize) - 32])
            }
        })
        .sum();
    f64::from(milliemes) / 1000.0 * f64::from(taille) * 0.3528
}

fn sans_accent(caractere: char) -> char {
    match caractere {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'À' | 'Â' | 'Ä' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Î' | 'Ï' => 'I',
        'Ô' | 'Ö' => 'O',
        'Ù' | 'Û' | 'Ü' => 'U',
        'Ç' => 'C',
        autre => autre,
    }
}

/// Hauteur minimale d'un bloc, pour qu'un bloc court garde l'allure des
/// cadres du formulaire papier plutôt que de se réduire à un filet.
fn hauteur_minimale_bloc() -> f64 {
    30.0
}

/// Interligne d'un champ rempli. La fiche d'identification tient sur une
/// page dans le formulaire papier : ce pas serré permet de garder la même
/// pagination une fois les champs remplis.
const HAUTEUR_CHAMP: f64 = 4.6;

/// Hauteur du bandeau vert, selon qu'il porte une ou deux lignes.
fn hauteur_bandeau(sous_titre: Option<&str>) -> f64 {
    if sous_titre.is_some() {
        14.0
    } else {
        9.0
    }
}

/// Constante d'approximation d'un quart de cercle par une courbe de Bézier
/// cubique.
const BEZIER_CERCLE: f64 = 0.5523;

/// Rectangle à coins arrondis, tel que le formulaire encadre chacun de ses
/// blocs. printpdf construit les courbes à partir de points marqués comme
/// poignées de Bézier : deux poignées consécutives ouvrent une cubique.
fn chemin_arrondi(x1: f64, y1: f64, x2: f64, y2: f64, rayon: f64) -> Line {
    let r = rayon.min((x2 - x1) / 2.0).min((y2 - y1) / 2.0).max(0.0);
    let k = r * BEZIER_CERCLE;
    let point = |x: f64, y: f64, poignee: bool| (Point::new(Mm(x as f32), Mm(y as f32)), poignee);
    Line {
        points: vec![
            point(x1 + r, y1, false),
            // coin bas droit
            point(x2 - r, y1, true),
            point(x2 - r + k, y1, true),
            point(x2, y1 + r - k, false),
            point(x2, y1 + r, false),
            // coin haut droit
            point(x2, y2 - r, true),
            point(x2, y2 - r + k, true),
            point(x2 - r + k, y2, false),
            point(x2 - r, y2, false),
            // coin haut gauche
            point(x1 + r, y2, true),
            point(x1 + r - k, y2, true),
            point(x1, y2 - r + k, false),
            point(x1, y2 - r, false),
            // coin bas gauche
            point(x1, y1 + r, true),
            point(x1, y1 + r - k, true),
            point(x1 + r - k, y1, false),
            point(x1 + r, y1, false),
        ],
        is_closed: true,
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportActor {
    pub nom: String,
    pub role: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganismeDeclarant {
    pub secteur_activite: String,
    pub numero_ifu: String,
    pub libelle_organisme: String,
    pub adresse_complete: String,
    pub bp: String,
    pub ville: String,
    pub telephone: String,
    pub email: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonnePhysiqueDeclarante {
    pub nom: String,
    pub prenoms: String,
    pub fonction: String,
    pub telephone: String,
    pub email: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InformationsGenerales {
    pub date_declaration: String,
    pub reference_interne: String,
    pub type_declaration: String, // "nouvelle" | "complement"
    pub reference_anterieure: String,
    pub pieces_complementaires: bool,
    pub liste_pieces: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportUtilise {
    pub type_support: String,
    pub reference: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailsOperation {
    pub statut: String, // "executee" | "a_executer" | "annulee" | "refusee"
    pub date_statut: String,
    pub motif_declaration: String,
    pub date_periode: String,
    pub nature_operation: String,
    pub nombre_operations: String,
    pub lieu: String,
    pub montant: String,
    pub devise: String,
    pub supports: Vec<SupportUtilise>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndicesSoupcon {
    pub suspicion_sommes_inhabituelles: bool,
    pub transfert_suivi_retraits: bool,
    pub disproportion_chiffre_affaires: bool,
    pub change_faux_documents: bool,
    pub fractionnement_operations: bool,
    pub doute_identite_beneficiaire: bool,
    pub faux_billets: bool,
    pub absence_correspondance_objet_social: bool,
    pub arret_brusque_sur_demande_pieces: bool,
    pub moyens_confortables_sans_revenus: bool,
    pub depots_inexpliques_ong: bool,
    pub cheques_gains_de_jeux: bool,
    pub personne_gel_de_fonds: bool,
    pub lien_pays_a_risque: bool,
    pub portefeuille_sans_rapport_revenus: bool,
    pub prime_unique_hors_proportion: bool,
    pub resiliation_brusque_sans_souci_penalites: bool,
    pub achats_immobiliers_importants: bool,
    pub montages_juridiques_successifs: bool,
    pub prise_participation_societe_en_faillite: bool,
    pub autres_motifs: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentIdentite {
    pub type_document: String,
    pub numero: String,
    pub valide_du: String,
    pub valide_au: String,
    pub delivre_par: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonnePhysiqueIdentifiee {
    pub nom: String,
    pub prenoms: String,
    pub pere: String,
    pub mere: String,
    pub date_naissance: String,
    pub lieu_naissance: String,
    pub nationalite: String,
    pub situation_matrimoniale: String,
    pub conjoint: String,
    pub activite_professionnelle: String,
    pub employeur: String,
    pub document: DocumentIdentite,
    pub adresse: String,
    pub bp: String,
    pub domicile: String,
    pub telephone: String,
    pub fax: String,
    pub mobile: String,
    pub email: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonneMoraleIdentifiee {
    pub raison_sociale: String,
    pub sigle: String,
    pub forme_juridique: String,
    pub numero_ifu: String,
    pub registre_commerce: String,
    pub date_inscription: String,
    pub secteur_activite: String,
    pub adresse: String,
    pub bp: String,
    pub siege_social: String,
    pub telephone: String,
    pub fax: String,
    pub mobile: String,
    pub email: String,
    pub site_web: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirigeantDeclare {
    pub nom: String,
    pub prenoms: String,
    pub pere: String,
    pub mere: String,
    pub qualite: String,
    pub date_naissance: String,
    pub lieu_naissance: String,
    pub nationalite: String,
    pub situation_matrimoniale: String,
    pub conjoint: String,
    pub activite_professionnelle: String,
    pub employeur: String,
    pub document: DocumentIdentite,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationsAffaires {
    pub elements_cles: String,
    pub type_client: String, // "occasionnel" | "habituel" | "connu" | "termine"
    pub date_entree_relation: String,
    pub date_arret_relation: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompteImplique {
    pub type_compte: String,
    pub intitule: String,
    pub numero_compte: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonnesImpliquees {
    pub personnes_physiques_concernees: bool,
    pub nombre_physiques: String,
    pub personnes_morales_concernees: bool,
    pub nombre_morales: String,
    pub comptes: Vec<CompteImplique>,
    pub liens_existants: String,
    pub autres_informations: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclarationSoupconInput {
    pub alerte_id: String,
    pub organisme: OrganismeDeclarant,
    pub declarant: PersonnePhysiqueDeclarante,
    pub informations_generales: InformationsGenerales,
    pub details_operation: DetailsOperation,
    pub indices: IndicesSoupcon,
    pub personne_physique: PersonnePhysiqueIdentifiee,
    pub personne_morale: PersonneMoraleIdentifiee,
    pub dirigeant: DirigeantDeclare,
    pub relations: RelationsAffaires,
    pub personnes_impliquees: PersonnesImpliquees,
    pub description_analyse: String,
    pub fait_a: String,
    pub date_signature: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclarationSoupconExport {
    pub path: String,
    pub file_name: String,
}

pub fn export_declaration_soupcon_pdf(
    app: &AppHandle,
    actor: &ReportActor,
    declaration: &DeclarationSoupconInput,
) -> Result<DeclarationSoupconExport, String> {
    if actor.role != "conformite" {
        return Err("Export réservé aux agents de conformité".to_string());
    }

    let directory = declarations_directory(app)?;
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Impossible de créer le dossier des déclarations : {error}"))?;
    let file_name = format!(
        "declaration-soupcon-{}-{}.pdf",
        safe_file_segment(&declaration.alerte_id),
        Utc::now().format("%Y%m%d-%H%M%S")
    );
    let path = directory.join(&file_name);

    render_declaration_pdf(&path, actor, declaration)?;

    Ok(DeclarationSoupconExport {
        path: path.to_string_lossy().to_string(),
        file_name,
    })
}

fn declarations_directory(app: &AppHandle) -> Result<PathBuf, String> {
    crate::reports::dossier_exports(app, "Déclarations CENTIF")
}

fn render_declaration_pdf(
    path: &Path,
    actor: &ReportActor,
    d: &DeclarationSoupconInput,
) -> Result<(), String> {
    let (doc, page, layer) = PdfDocument::new(
        format!("Déclaration de soupçon {}", d.alerte_id),
        Mm(PAGE_LARGEUR as f32),
        Mm(PAGE_HAUTEUR as f32),
        "Déclaration",
    );
    let font = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|error| format!("Police PDF indisponible : {error}"))?;
    let bold = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(|error| format!("Police PDF indisponible : {error}"))?;
    let italic = doc
        .add_builtin_font(BuiltinFont::HelveticaOblique)
        .map_err(|error| format!("Police PDF indisponible : {error}"))?;

    let mut c = DeclarationCursor::new(&doc, page, layer, bold.clone());

    // --- En-tête officiel, page 1 uniquement ---------------------------------
    entete_officiel(&c, &font, &bold)?;
    c.y = 242.0;

    c.ligne_centree(&bold, 14.0, "DECLARATION DE SOUPCON", true);
    c.espace(0.5);
    c.paragraphe_centre(
        &italic,
        7.5,
        "Article 79 de la loi n°2018-17 du 25 juillet 2018 relative à la lutte contre le blanchiment de capitaux et le financement du terrorisme en République du Bénin",
        false,
    );
    c.espace(3.0);
    c.ligne_centree(&bold, 10.0, "A envoyer à :", true);
    c.espace(1.0);
    c.ligne_centree(&bold, 10.0, "Cellule Nationale de Traitement des Informations Financières (CENTIF-BENIN)", true);
    c.ligne_centree(&bold, 10.0, "Lot 40 C4 Zone Résidentielle ZONGO 01 BP 8255 Cotonou", true);
    c.espace(6.0);

    // --- Organisme déclarant -------------------------------------------------
    c.ouvrir_bloc("ORGANISME DECLARANT", None);
    c.champs_paire(&font, "Secteur d'activité", &d.organisme.secteur_activite, "Numéro IFU", &d.organisme.numero_ifu);
    c.champ(&font, "Libellé de l'organisme", &d.organisme.libelle_organisme);
    c.champ(&font, "Adresse complète", &d.organisme.adresse_complete);
    c.champs_paire(&font, "BP", &d.organisme.bp, "Ville", &d.organisme.ville);
    c.champs_paire(&font, "Téléphone", &d.organisme.telephone, "Email", &d.organisme.email);
    c.fermer_bloc();

    // --- Personne physique déclarante ---------------------------------------
    c.espace(5.0);
    c.ouvrir_bloc("PERSONNE PHYSIQUE DECLARANTE", None);
    c.champ(&font, "Nom", &d.declarant.nom);
    c.champ(&font, "Prénoms", &d.declarant.prenoms);
    c.champ(&font, "Fonction", &d.declarant.fonction);
    c.champ(&font, "Téléphone", &d.declarant.telephone);
    c.champ(&font, "Email", &d.declarant.email);
    c.fermer_bloc();

    // --- Informations générales ---------------------------------------------
    c.page_suivante();
    c.ouvrir_bloc_page("INFORMATIONS GENERALES", None);
    c.champs_paire(
        &font,
        "Date de la déclaration",
        &d.informations_generales.date_declaration,
        "Référence interne",
        &d.informations_generales.reference_interne,
    );
    c.espace(2.0);
    let nouvelle = d.informations_generales.type_declaration != "complement";
    let y_ligne = c.y;
    c.case_inline(&font, X_TEXTE, y_ligne, nouvelle, "Nouvelle déclaration");
    c.espace(6.0);
    let y_ligne = c.y;
    let suite = c.case_inline(&font, X_TEXTE, y_ligne, !nouvelle, "Complément à une déclaration antérieure");
    c.texte(
        &font,
        9.0,
        suite + 6.0,
        y_ligne,
        &format!("Référence : {}", non_vide(&d.informations_generales.reference_anterieure)),
    );
    c.espace(7.0);
    let y_pieces = c.y;
    c.texte(&font, 9.0, X_TEXTE, y_pieces, "Cette déclaration comporte-t-elle des pièces complémentaires ?");
    c.espace(6.0);
    let y_cases = c.y;
    let suite = c.case_inline(&font, X_TEXTE, y_cases, !d.informations_generales.pieces_complementaires, "Non");
    c.case_inline(&font, suite + 6.0, y_cases, d.informations_generales.pieces_complementaires, "Oui");
    c.espace(7.0);
    c.ligne_texte(&font, 9.0, X_TEXTE, "Si OUI, les énumérer");
    c.espace(1.0);
    if d.informations_generales.pieces_complementaires {
        c.paragraphe(&font, 9.0, non_vide(&d.informations_generales.liste_pieces));
    } else {
        c.lignes_a_remplir(3);
    }
    c.fermer_bloc();

    // --- Détails de l'opération suspecte -------------------------------------
    c.page_suivante();
    c.ouvrir_bloc_page("DETAILS DE L'OPERATION SUSPECTE", None);
    c.sous_titre(&bold, "Statut de l'opération");
    let statut = d.details_operation.statut.as_str();
    let date_statut = non_vide(&d.details_operation.date_statut).to_string();
    let milieu = X_TEXTE + (X_FIN - X_TEXTE) / 2.0;
    let y_statut = c.y;
    c.case_inline(&font, X_TEXTE, y_statut, statut == "executee", &format!("Exécutée(s) le {}", si_statut(statut, "executee", &date_statut)));
    c.case_inline(&font, milieu, y_statut, statut == "a_executer", &format!("A exécuter le {}", si_statut(statut, "a_executer", &date_statut)));
    c.espace(6.5);
    let y_statut = c.y;
    c.case_inline(&font, X_TEXTE, y_statut, statut == "annulee", &format!("Annulée(s) par le client le {}", si_statut(statut, "annulee", &date_statut)));
    c.case_inline(&font, milieu, y_statut, statut == "refusee", &format!("Refusée(s) par l'organisme déclarant le {}", si_statut(statut, "refusee", &date_statut)));
    c.espace(8.0);

    c.sous_titre(&bold, "Détails des transactions suspectes");
    c.champ(&font, "Motif de la déclaration", &d.details_operation.motif_declaration);
    c.champ(&font, "Date ou Période", &d.details_operation.date_periode);
    c.champ(&font, "Nature de l'opération", &d.details_operation.nature_operation);
    c.champ(&font, "Nombre d'opérations", &d.details_operation.nombre_operations);
    c.champ(&font, "Lieu", &d.details_operation.lieu);
    c.champs_paire(&font, "Montant", &d.details_operation.montant, "Devise", &d.details_operation.devise);
    c.espace(3.0);

    c.sous_titre(&bold, "Supports utilisés");
    let supports: Vec<Vec<String>> = d
        .details_operation
        .supports
        .iter()
        .filter(|s| !(s.type_support.trim().is_empty() && s.reference.trim().is_empty() && s.description.trim().is_empty()))
        .map(|s| {
            vec![
                non_vide(&s.type_support).to_string(),
                non_vide(&s.reference).to_string(),
                non_vide(&s.description).to_string(),
            ]
        })
        .collect();
    c.tableau(
        &font,
        &bold,
        &["Types", "Référence", "Description, modalités, observations"],
        &[36.0, 40.0, X_FIN - X_TEXTE - 76.0],
        &supports,
    );
    c.fermer_bloc();

    // --- Indices de soupçons -------------------------------------------------
    c.page_suivante();
    c.ouvrir_bloc_deux_lignes(
        "INDICES DE SOUPCONS DE BLANCHIMENT DE CAPITAUX ET",
        "DE FINANCEMENT DU TERRORISME",
    );
    for (cochee, libelle) in indices_liste(&d.indices) {
        c.case(&font, cochee, libelle);
        c.espace(0.8);
    }
    c.champ(&font, "Autres motifs, à préciser", &d.indices.autres_motifs);
    c.fermer_bloc();

    // --- Identification de la personne ---------------------------------------
    c.page_suivante();
    c.ouvrir_bloc_page(
        "IDENTIFICATION DE LA PERSONNE",
        Some("Remplir une fiche d'identification pour chaque intervenant"),
    );

    // Le formulaire présente cette page sur deux colonnes : état civil et
    // société à gauche, pièces d'identité et dirigeant à droite.
    let y_colonnes = c.y;
    c.colonne(Colonne::Gauche);
    c.sous_titre(&bold, "Personne physique");
    c.champ(&font, "Nom", &d.personne_physique.nom);
    c.champ(&font, "Prénom(s)", &d.personne_physique.prenoms);
    c.champ(&font, "Père", &d.personne_physique.pere);
    c.champ(&font, "Mère", &d.personne_physique.mere);
    c.champ(&font, "Date de naissance", &d.personne_physique.date_naissance);
    c.champ(&font, "Lieu de naissance", &d.personne_physique.lieu_naissance);
    c.champ(&font, "Nationalité", &d.personne_physique.nationalite);
    c.champ(&font, "Situation matrimoniale", &d.personne_physique.situation_matrimoniale);
    c.champ(&font, "Conjoint(e)", &d.personne_physique.conjoint);
    c.champ(&font, "Activité professionnelle", &d.personne_physique.activite_professionnelle);
    c.champ(&font, "Employeur", &d.personne_physique.employeur);
    c.espace(2.0);
    c.sous_titre(&bold, "Personne morale");
    c.champ(&font, "Raison sociale", &d.personne_morale.raison_sociale);
    c.champ(&font, "Sigle", &d.personne_morale.sigle);
    c.champ(&font, "Forme juridique", &d.personne_morale.forme_juridique);
    c.champ(&font, "N° Identifiant fiscal unique", &d.personne_morale.numero_ifu);
    c.champ(&font, "N° Registre de commerce", &d.personne_morale.registre_commerce);
    c.champ(&font, "Date d'inscription au registre", &d.personne_morale.date_inscription);
    c.champ(&font, "Secteur d'activité", &d.personne_morale.secteur_activite);
    c.espace(2.0);
    c.sous_titre(&bold, "Adresse");
    c.champ(&font, "Adresse", &d.personne_morale.adresse);
    c.champ(&font, "BP", &d.personne_morale.bp);
    c.champ(&font, "Siège social", &d.personne_morale.siege_social);
    c.champ(&font, "Tél.", &d.personne_morale.telephone);
    c.champ(&font, "Fax", &d.personne_morale.fax);
    c.champ(&font, "Mobile", &d.personne_morale.mobile);
    c.champ(&font, "E-mail", &d.personne_morale.email);
    c.champ(&font, "Site web", &d.personne_morale.site_web);
    let bas_gauche = c.y;

    c.y = y_colonnes;
    c.colonne(Colonne::Droite);
    c.sous_titre(&bold, "Document d'identité");
    c.champ(&font, "Type", &d.personne_physique.document.type_document);
    c.champ(&font, "N°", &d.personne_physique.document.numero);
    c.champ(&font, "Valide du", &d.personne_physique.document.valide_du);
    c.champ(&font, "au", &d.personne_physique.document.valide_au);
    c.champ(&font, "Délivré par", &d.personne_physique.document.delivre_par);
    c.espace(2.0);
    c.sous_titre(&bold, "Adresse");
    c.champ(&font, "Adresse", &d.personne_physique.adresse);
    c.champ(&font, "BP", &d.personne_physique.bp);
    c.champ(&font, "Domicile", &d.personne_physique.domicile);
    c.champ(&font, "Tél.", &d.personne_physique.telephone);
    c.champ(&font, "Fax", &d.personne_physique.fax);
    c.champ(&font, "Mobile", &d.personne_physique.mobile);
    c.champ(&font, "E-mail", &d.personne_physique.email);
    c.espace(2.0);
    c.sous_titre(&bold, "Dirigeant déclaré");
    c.champ(&font, "Nom", &d.dirigeant.nom);
    c.champ(&font, "Prénom(s)", &d.dirigeant.prenoms);
    c.champ(&font, "Père", &d.dirigeant.pere);
    c.champ(&font, "Mère", &d.dirigeant.mere);
    c.champ(&font, "Qualité", &d.dirigeant.qualite);
    c.champ(&font, "Date de naissance", &d.dirigeant.date_naissance);
    c.champ(&font, "Lieu de naissance", &d.dirigeant.lieu_naissance);
    c.champ(&font, "Nationalité", &d.dirigeant.nationalite);
    c.champ(&font, "Situation matrimoniale", &d.dirigeant.situation_matrimoniale);
    c.champ(&font, "Conjoint(e)", &d.dirigeant.conjoint);
    c.champ(&font, "Activité professionnelle déclarée", &d.dirigeant.activite_professionnelle);
    c.champ(&font, "Employeur", &d.dirigeant.employeur);
    c.espace(2.0);
    c.sous_titre(&bold, "Document d'identité du dirigeant");
    c.champ(&font, "Type", &d.dirigeant.document.type_document);
    c.champ(&font, "N°", &d.dirigeant.document.numero);
    c.champ(&font, "Valide du", &d.dirigeant.document.valide_du);
    c.champ(&font, "au", &d.dirigeant.document.valide_au);
    c.champ(&font, "Délivré par", &d.dirigeant.document.delivre_par);

    c.y = c.y.min(bas_gauche);
    c.colonne(Colonne::Pleine);
    c.espace(4.0);
    c.titre_centre(&bold, 10.5, "Relations d'affaires");
    c.espace(2.0);

    let y_relations = c.y;
    c.colonne(Colonne::Gauche);
    c.sous_titre(&bold, "Eléments clés de la relation (Profil du client, patrimoine connu)");
    c.paragraphe(&font, 8.5, non_vide(&d.relations.elements_cles));
    let bas_gauche = c.y;

    c.y = y_relations;
    c.colonne(Colonne::Droite);
    c.sous_titre(&bold, "Type de client :");
    for (cle, libelle) in [
        ("occasionnel", "Occasionnel"),
        ("habituel", "Habituel"),
        ("connu", "Connu du déclarant"),
        ("termine", "Relation client terminée"),
    ] {
        let y = c.y;
        c.case_inline(&font, c.x_debut, y, d.relations.type_client == cle, libelle);
        c.espace(5.5);
    }
    c.espace(2.0);
    c.champ(&font, "Date d'entrée en relation", &d.relations.date_entree_relation);
    c.champ(&font, "Date d'arrêt de la relation", &d.relations.date_arret_relation);

    c.y = c.y.min(bas_gauche);
    c.colonne(Colonne::Pleine);
    c.fermer_bloc();

    // --- Identification de la personne (suite) -------------------------------
    c.page_suivante();
    c.ouvrir_bloc_page(
        "IDENTIFICATION DE LA PERSONNE (suite)",
        Some("Remplir une fiche d'identification pour chaque intervenant"),
    );
    c.sous_titre(&bold, "Personnes impliquées");
    let y_pp = c.y;
    let suite = c.case_inline(&font, X_TEXTE, y_pp, d.personnes_impliquees.personnes_physiques_concernees, "Personnes physiques concernées ?");
    c.texte(&font, 9.0, suite.max(X_TEXTE + 75.0), y_pp, &format!("Nombre : {}", non_vide(&d.personnes_impliquees.nombre_physiques)));
    c.espace(6.0);
    let y_pm = c.y;
    let suite = c.case_inline(&font, X_TEXTE, y_pm, d.personnes_impliquees.personnes_morales_concernees, "Personnes morales concernées ?");
    c.texte(&font, 9.0, suite.max(X_TEXTE + 75.0), y_pm, &format!("Nombre : {}", non_vide(&d.personnes_impliquees.nombre_morales)));
    c.espace(9.0);

    let comptes: Vec<Vec<String>> = d
        .personnes_impliquees
        .comptes
        .iter()
        .filter(|compte| {
            !(compte.type_compte.trim().is_empty()
                && compte.intitule.trim().is_empty()
                && compte.numero_compte.trim().is_empty())
        })
        .map(|compte| {
            vec![
                non_vide(&compte.type_compte).to_string(),
                non_vide(&compte.intitule).to_string(),
                non_vide(&compte.numero_compte).to_string(),
            ]
        })
        .collect();
    c.tableau(
        &font,
        &bold,
        &["Type de compte", "Intitulé", "Numéro de compte"],
        &[45.0, 62.0, X_FIN - X_TEXTE - 107.0],
        &comptes,
    );
    c.espace(6.0);

    c.sous_titre(&bold, "Liens existants entre les personnes impliquées");
    c.paragraphe(&font, 9.0, non_vide(&d.personnes_impliquees.liens_existants));
    c.espace(5.0);
    c.sous_titre(&bold, "Autres informations :");
    c.paragraphe(&font, 9.0, non_vide(&d.personnes_impliquees.autres_informations));
    c.fermer_bloc();

    // --- Description / Analyse ------------------------------------------------
    c.page_suivante();
    c.ouvrir_bloc_page(
        "DESCRIPTION/ANALYSE",
        Some("(Décrire tous les éléments permettant d'identifier clairement le soupçon qui motive la déclaration)"),
    );
    c.paragraphe(&font, 9.0, non_vide(&d.description_analyse));

    // Pavé de signature gris, au bas du cadre de la dernière page comme sur
    // le formulaire papier.
    // Retrait d'un millimètre et bas relevé au dessus du rayon des coins :
    // sans cela, les angles droits du pavé dépasseraient de l'arrondi.
    let x_pave_gauche = X_BLOC_GAUCHE + 1.0;
    let x_pave_droite = X_BLOC_DROITE - 1.0;
    let bas_pave = MARGE_BAS + RAYON_COIN + 2.0;
    let haut_pave = bas_pave + 21.0;
    c.pave(x_pave_gauche, bas_pave, x_pave_droite, haut_pave, gris_signature());
    c.cadre(x_pave_gauche, bas_pave, x_pave_droite, haut_pave, 0.5, encre_foncee());
    c.texte(
        &bold,
        9.5,
        X_TEXTE,
        haut_pave - 7.0,
        &format!(
            "Fait à {}, le {}",
            non_vide(&d.fait_a),
            non_vide(&d.date_signature)
        ),
    );
    let mention = "Signature du déclarant";
    let x_signature = X_BLOC_DROITE - 62.0;
    c.texte(&bold, 9.5, x_signature, haut_pave - 7.0, mention);
    c.ligne(
        x_signature,
        haut_pave - 8.4,
        x_signature + largeur_approx(mention, 9.5, true),
        haut_pave - 8.4,
        0.5,
        encre_foncee(),
    );
    // Traçabilité de l'export, hors formulaire : discrète, sous le pavé.
    // Écrite sans passer par le flux, pour ne pas provoquer de rupture de
    // page si près du bas du cadre.
    c.texte(
        &font,
        6.5,
        X_TEXTE,
        bas_pave - 4.0,
        &format!(
            "Projet établi par {} ({}) le {} - Alerte source : {} - Identifiant export : {}",
            actor.nom,
            actor.role,
            Utc::now().format("%d/%m/%Y à %H:%M"),
            d.alerte_id,
            Uuid::new_v4()
        ),
    );
    c.fermer_bloc();

    pieds_de_page(&doc, &c.pages, &font, &italic);
    // Auteur et date sur chaque page, en plus de la mention de
    // confidentialité du formulaire.
    let calques: Vec<_> = c.pages.iter().map(|(page, layer)| doc.get_page(*page).get_layer(*layer)).collect();
    crate::reports::apposer_mention(&calques, &font, &actor.nom);

    doc.save(&mut BufWriter::new(
        File::create(path).map_err(|error| format!("Impossible d'écrire le PDF : {error}"))?,
    ))
    .map_err(|error| format!("Impossible de finaliser le PDF : {error}"))?;

    Ok(())
}

/// En-tête officiel de la première page : armoiries de la République du
/// Bénin en haut à gauche, logo CENTIF et intitulé de la Cellule en dessous,
/// coordonnées dans un pavé gris à droite.
fn entete_officiel(
    c: &DeclarationCursor<'_>,
    font: &IndirectFontRef,
    bold: &IndirectFontRef,
) -> Result<(), String> {
    let armoiries = printpdf::image_crate::load_from_memory(LOGO_REPUBLIQUE)
        .map_err(|error| format!("En-tête République du Bénin illisible : {error}"))?;
    let largeur_armoiries = 44.0_f64;
    Image::from_dynamic_image(&armoiries).add_to_layer(
        c.layer.clone(),
        ImageTransform {
            translate_x: Some(Mm(MARGE_GAUCHE as f32)),
            translate_y: Some(Mm(278.0)),
            dpi: Some((710.0 * 25.4 / largeur_armoiries) as f32),
            ..Default::default()
        },
    );

    let centif = printpdf::image_crate::load_from_memory(LOGO_CENTIF)
        .map_err(|error| format!("Logo CENTIF illisible : {error}"))?;
    let largeur_centif = 27.0_f64;
    Image::from_dynamic_image(&centif).add_to_layer(
        c.layer.clone(),
        ImageTransform {
            translate_x: Some(Mm(MARGE_GAUCHE as f32)),
            translate_y: Some(Mm(261.0)),
            dpi: Some((197.0 * 25.4 / largeur_centif) as f32),
            ..Default::default()
        },
    );

    c.texte(bold, 10.0, MARGE_GAUCHE + 32.0, 270.5, "CELLULE NATIONALE DE TRAITEMENT");
    c.texte(bold, 10.0, MARGE_GAUCHE + 32.0, 265.5, "DES INFORMATIONS FINANCIERES");

    // Coordonnées dans le pavé gris, comme sur le formulaire.
    let x_pave = 133.0;
    c.pave(x_pave, 266.0, PAGE_LARGEUR - MARGE_DROITE, 281.0, gris_signature());
    c.texte(font, 8.0, x_pave + 2.5, 277.0, "Tél : 21 31 20 98 - Fax : 21 31 20 87");
    c.texte(font, 8.0, x_pave + 2.5, 272.5, "01 BP 8255 COTONOU - Zone");
    c.texte(font, 8.0, x_pave + 2.5, 268.5, "Résidentielle Zongo");
    Ok(())
}

/// Numéro de page en haut à droite et mention de confidentialité en bas,
/// sur chaque page, comme le formulaire papier les porte.
fn pieds_de_page(
    doc: &PdfDocumentReference,
    pages: &[(PdfPageIndex, PdfLayerIndex)],
    font: &IndirectFontRef,
    italic: &IndirectFontRef,
) {
    let lignes = couper_largeur(MENTION_CONFIDENTIALITE, 7.5, 155.0, false);
    for (index, (page, layer)) in pages.iter().enumerate() {
        let couche = doc.get_page(*page).get_layer(*layer);
        let numero = format!("{}", index + 1);
        couche.use_text(
            &numero,
            10.0,
            Mm((X_BLOC_DROITE - largeur_approx(&numero, 10.0, false)) as f32),
            Mm(285.0),
            font,
        );
        let mut y = 24.0;
        for ligne in &lignes {
            couche.use_text(
                clean_pdf_text(ligne),
                7.5,
                Mm(((PAGE_LARGEUR - largeur_approx(ligne, 7.5, false)) / 2.0) as f32),
                Mm(y as f32),
                italic,
            );
            y -= 3.6;
        }
    }
}

/// N'affiche la date du statut que sur la case effectivement cochée : le
/// formulaire papier a une date par statut, pas une date commune.
fn si_statut(statut: &str, attendu: &str, date: &str) -> String {
    if statut == attendu {
        date.to_string()
    } else {
        "....../....../......".to_string()
    }
}

/// Ordre et libellés strictement identiques à ceux du formulaire papier.
fn indices_liste(i: &IndicesSoupcon) -> Vec<(bool, &'static str)> {
    vec![
        (i.suspicion_sommes_inhabituelles, "Suspicion portant sur des sommes ou opérations inhabituelles"),
        (i.transfert_suivi_retraits, "Transfert important de fonds sur des comptes bancaires ne présentant pas d'opérations d'autre nature, suivi immédiatement de retraits en espèces, de chèques et de transferts nationaux et internationaux"),
        (i.disproportion_chiffre_affaires, "Disproportion excessive entre le chiffre d'affaires déclaré et l'importance des opérations financières effectuées"),
        (i.change_faux_documents, "Autorisations de change justifiées par de faux documents commerciaux (transferts frauduleux)"),
        (i.fractionnement_operations, "Fractionnement des opérations en montant juste inférieur au seuil d'identification prévu"),
        (i.doute_identite_beneficiaire, "Doute sur l'identité du donneur d'ordre ou du bénéficiaire effectif ou de l'ayant droit économique"),
        (i.faux_billets, "Détection d'une quantité plus ou moins importante de faux billets ou de billets maculés dans les fonds servant à une opération"),
        (i.absence_correspondance_objet_social, "Absence totale de correspondance entre l'objet social de la société ou de l'entité et l'activité générant les fonds"),
        (i.arret_brusque_sur_demande_pieces, "Arrêt brusque des opérations par le client lorsque l'institution financière demande des pièces justificatives pertinentes"),
        (i.moyens_confortables_sans_revenus, "Clients ayant des moyens de subsistance confortables sans revenus connus"),
        (i.depots_inexpliques_ong, "Multiplications inexpliquées de dépôts en espèces de la part des membres d'organisations à but non lucratif et d'œuvres caritatives"),
        (i.cheques_gains_de_jeux, "Remise de chèques importants déclarés représentant un « gain de jeux »"),
        (i.personne_gel_de_fonds, "Opérations impliquant une personne ou entité concernée par une procédure de gel de fonds ou des ressources financières"),
        (i.lien_pays_a_risque, "Cas d'opérations ayant un lien avec les pays à haut risque ou pays non coopératifs"),
        (i.portefeuille_sans_rapport_revenus, "Portefeuille des titres sans rapport avec les revenus connus ou avec l'activité du client"),
        (i.prime_unique_hors_proportion, "Achat d'une police à prime unique réalisé en espèces ou par chèque pour un montant hors de proportion avec les revenus du souscripteur"),
        (i.resiliation_brusque_sans_souci_penalites, "Résiliation brusque d'un contrat sans que le client ne soit inquiet du montant important des pénalités ou impôts à payer"),
        (i.achats_immobiliers_importants, "Achats successifs de biens immobiliers de valeurs importantes réglés en espèces ou par chèques"),
        (i.montages_juridiques_successifs, "Montages juridiques successifs de sociétés de valeurs importantes"),
        (i.prise_participation_societe_en_faillite, "Prise de participation ou acquisition de sociétés en faillite"),
    ]
}

/// Bloc encadré en cours d'écriture : on ne connaît la hauteur du cadre
/// qu'une fois son contenu posé, donc le cadre et sa bande d'intitulé sont
/// tracés après coup, à la fermeture du bloc (ou à la rupture de page, qui
/// referme le cadre en bas de page et le rouvre en haut de la suivante).
struct BlocOuvert {
    intitule: String,
    /// Deuxième ligne du bandeau, en italique, quand le formulaire en
    /// prévoit une (« Remplir une fiche d'identification... »).
    sous_titre: Option<String>,
    /// Vrai quand la deuxième ligne du bandeau est un titre de même rang
    /// que le premier, et non une consigne en petits caractères.
    sous_titre_grand: bool,
    /// Vrai pour les rubriques qui occupent leur propre page : le cadre
    /// descend alors jusqu'au bas de page, comme sur le formulaire papier,
    /// au lieu d'épouser la hauteur du contenu.
    pleine_page: bool,
    /// Sommet du bandeau vert ; le cadre arrondi commence à mi-hauteur de
    /// celui-ci, que le bandeau recouvre, comme sur le formulaire papier.
    sommet: f64,
}

/// Curseur de mise en page du formulaire. Propre à ce module : la fiche
/// d'analyse a le sien, chaque export reste remplaçable sans toucher aux
/// autres.
struct DeclarationCursor<'a> {
    doc: &'a PdfDocumentReference,
    layer: PdfLayerReference,
    /// Toutes les pages créées, pour numéroter « Page i sur n » à la fin,
    /// quand le total est enfin connu.
    pages: Vec<(PdfPageIndex, PdfLayerIndex)>,
    /// Police des intitulés portés par les bandeaux, conservée ici parce que
    /// le bandeau est tracé après le contenu, hors du fil d'écriture.
    police_bande: IndirectFontRef,
    y: f64,
    /// Bornes horizontales du texte : pleine largeur, ou l'une des deux
    /// colonnes de la page d'identification.
    x_debut: f64,
    x_fin: f64,
    bloc: Option<BlocOuvert>,
}

/// Le formulaire présente la fiche d'identification sur deux colonnes.
#[derive(Clone, Copy, PartialEq)]
enum Colonne {
    Pleine,
    Gauche,
    Droite,
}

impl<'a> DeclarationCursor<'a> {
    fn new(
        doc: &'a PdfDocumentReference,
        page: PdfPageIndex,
        layer: PdfLayerIndex,
        police_bande: IndirectFontRef,
    ) -> Self {
        Self {
            doc,
            layer: doc.get_page(page).get_layer(layer),
            pages: vec![(page, layer)],
            police_bande,
            y: PAGE_HAUTEUR - 12.0,
            x_debut: X_TEXTE,
            x_fin: X_FIN,
            bloc: None,
        }
    }

    fn colonne(&mut self, colonne: Colonne) {
        let milieu = X_TEXTE + (X_FIN - X_TEXTE) / 2.0;
        let (debut, fin) = match colonne {
            Colonne::Pleine => (X_TEXTE, X_FIN),
            Colonne::Gauche => (X_TEXTE, milieu - 4.0),
            Colonne::Droite => (milieu + 4.0, X_FIN),
        };
        self.x_debut = debut;
        self.x_fin = fin;
    }

    /// Passe à une page vierge : chaque grande rubrique du formulaire
    /// commence sur sa propre page.
    fn page_suivante(&mut self) {
        self.bloc = None;
        let (page, layer) = self
            .doc
            .add_page(Mm(PAGE_LARGEUR as f32), Mm(PAGE_HAUTEUR as f32), "Déclaration");
        self.pages.push((page, layer));
        self.layer = self.doc.get_page(page).get_layer(layer);
        self.y = PAGE_HAUTEUR - 22.0;
        self.colonne(Colonne::Pleine);
    }

    // --- primitives de dessin ------------------------------------------------

    fn ligne(&self, x1: f64, y1: f64, x2: f64, y2: f64, epaisseur: f32, couleur: Color) {
        self.layer.set_outline_color(couleur);
        self.layer.set_outline_thickness(epaisseur);
        self.layer.add_line(Line {
            points: vec![
                (Point::new(Mm(x1 as f32), Mm(y1 as f32)), false),
                (Point::new(Mm(x2 as f32), Mm(y2 as f32)), false),
            ],
            is_closed: false,
        });
    }

    fn ligne_pointillee(&self, x1: f64, x2: f64, y: f64, couleur: Color) {
        self.layer.set_line_dash_pattern(LineDashPattern {
            dash_1: Some(1),
            gap_1: Some(2),
            ..Default::default()
        });
        self.ligne(x1, y, x2, y, 0.3, couleur);
        self.layer.set_line_dash_pattern(LineDashPattern::default());
    }

    fn cadre(&self, x1: f64, y1: f64, x2: f64, y2: f64, epaisseur: f32, couleur: Color) {
        self.layer.set_outline_color(couleur);
        self.layer.set_outline_thickness(epaisseur);
        self.layer.add_rect(
            Rect::new(Mm(x1 as f32), Mm(y1 as f32), Mm(x2 as f32), Mm(y2 as f32))
                .with_mode(PaintMode::Stroke),
        );
    }

    fn pave(&self, x1: f64, y1: f64, x2: f64, y2: f64, couleur: Color) {
        self.layer.set_fill_color(couleur);
        self.layer.add_rect(
            Rect::new(Mm(x1 as f32), Mm(y1 as f32), Mm(x2 as f32), Mm(y2 as f32))
                .with_mode(PaintMode::Fill),
        );
        self.layer.set_fill_color(noir());
    }

    fn texte(&self, font: &IndirectFontRef, taille: f32, x: f64, y: f64, contenu: &str) {
        self.layer
            .use_text(clean_pdf_text(contenu), taille, Mm(x as f32), Mm(y as f32), font);
    }

    fn texte_couleur(
        &self,
        font: &IndirectFontRef,
        taille: f32,
        x: f64,
        y: f64,
        contenu: &str,
        couleur: Color,
    ) {
        self.layer.set_fill_color(couleur);
        self.texte(font, taille, x, y, contenu);
        self.layer.set_fill_color(noir());
    }

    // --- flux vertical -------------------------------------------------------

    fn espace(&mut self, valeur: f64) {
        self.y -= valeur;
    }

    fn assurer(&mut self, hauteur: f64) {
        if self.y - hauteur < MARGE_BAS {
            self.nouvelle_page();
        }
    }

    fn nouvelle_page(&mut self) {
        let a_reprendre = self
            .bloc
            .as_ref()
            .map(|b| (b.intitule.clone(), b.sous_titre.clone()));
        if a_reprendre.is_some() {
            // Referme proprement le cadre en bas de la page qu'on quitte.
            self.fermer_cadre(MARGE_BAS);
        }
        let (page, layer) = self
            .doc
            .add_page(Mm(PAGE_LARGEUR as f32), Mm(PAGE_HAUTEUR as f32), "Déclaration (suite)");
        self.pages.push((page, layer));
        self.layer = self.doc.get_page(page).get_layer(layer);
        self.y = PAGE_HAUTEUR - 22.0;
        self.bloc = None;
        if let Some((intitule, sous_titre)) = a_reprendre {
            self.ouvrir_bloc(&intitule, sous_titre.as_deref());
        }
    }

    /// Écrit une ligne de texte simple et descend d'autant.
    fn ligne_texte(&mut self, font: &IndirectFontRef, taille: f32, x: f64, contenu: &str) {
        let hauteur = f64::from(taille) * 0.47;
        self.assurer(hauteur);
        self.texte(font, taille, x, self.y, contenu);
        self.y -= hauteur;
    }

    fn ligne_centree(&mut self, font: &IndirectFontRef, taille: f32, contenu: &str, gras: bool) {
        let x = (PAGE_LARGEUR - largeur_approx(contenu, taille, gras)) / 2.0;
        self.ligne_texte(font, taille, x.max(MARGE_GAUCHE), contenu);
    }

    fn paragraphe(&mut self, font: &IndirectFontRef, taille: f32, contenu: &str) {
        for ligne in couper_largeur(contenu, taille, self.x_fin - self.x_debut, false) {
            let x = self.x_debut;
            self.ligne_texte(font, taille, x, &ligne);
        }
    }

    fn paragraphe_centre(&mut self, font: &IndirectFontRef, taille: f32, contenu: &str, gras: bool) {
        let largeur = PAGE_LARGEUR - MARGE_GAUCHE - MARGE_DROITE - 24.0;
        for ligne in couper_largeur(contenu, taille, largeur, gras) {
            self.ligne_centree(font, taille, &ligne, gras);
        }
    }

    // --- éléments de formulaire ---------------------------------------------

    /// Ouvre un bloc : le bandeau vert et le cadre arrondi ne sont tracés
    /// qu'à la fermeture, quand la hauteur du contenu est connue.
    fn ouvrir_bloc(&mut self, intitule: &str, sous_titre: Option<&str>) {
        self.ouvrir_bloc_avec(intitule, sous_titre, false, false);
    }

    /// Rubrique occupant sa propre page : son cadre descend jusqu'au bas de
    /// page, comme sur le formulaire papier.
    fn ouvrir_bloc_page(&mut self, intitule: &str, sous_titre: Option<&str>) {
        self.ouvrir_bloc_avec(intitule, sous_titre, true, false);
    }

    /// Bandeau à deux lignes de titre de même rang (indices de soupçons).
    fn ouvrir_bloc_deux_lignes(&mut self, ligne1: &str, ligne2: &str) {
        self.ouvrir_bloc_avec(ligne1, Some(ligne2), true, true);
    }

    fn ouvrir_bloc_avec(
        &mut self,
        intitule: &str,
        sous_titre: Option<&str>,
        pleine_page: bool,
        sous_titre_grand: bool,
    ) {
        self.espace(3.0);
        let hauteur_bandeau = hauteur_bandeau(sous_titre);
        self.bloc = Some(BlocOuvert {
            intitule: intitule.to_string(),
            sous_titre: sous_titre.map(str::to_string),
            sous_titre_grand,
            pleine_page,
            sommet: self.y,
        });
        self.y -= hauteur_bandeau + 5.0;
    }

    /// Trace le cadre arrondi du bloc courant jusqu'à `bas`, puis son
    /// bandeau vert à cheval sur le bord supérieur.
    fn fermer_cadre(&mut self, bas: f64) {
        let Some(bloc) = self.bloc.as_ref() else {
            return;
        };
        let intitule = bloc.intitule.clone();
        let sous_titre = bloc.sous_titre.clone();
        let sous_titre_grand = bloc.sous_titre_grand;
        let sommet = bloc.sommet;
        let hauteur_bandeau = hauteur_bandeau(sous_titre.as_deref());
        let haut_cadre = sommet - hauteur_bandeau / 2.0;

        self.layer.set_outline_color(encre_foncee());
        self.layer.set_outline_thickness(0.7);
        self.layer
            .add_line(chemin_arrondi(X_BLOC_GAUCHE, bas, X_BLOC_DROITE, haut_cadre, RAYON_COIN));

        self.bandeau(&intitule, sous_titre.as_deref(), sous_titre_grand, sommet);
    }

    /// Bandeau vert de titre, centré, à cheval sur le haut du cadre.
    fn bandeau(&self, intitule: &str, sous_titre: Option<&str>, sous_titre_grand: bool, sommet: f64) {
        let police = self.police_bande.clone();
        let hauteur = hauteur_bandeau(sous_titre);
        let taille_sous_titre = if sous_titre_grand { 11.0 } else { 8.0 };
        let largeur_titre = largeur_approx(intitule, 11.0, true);
        let largeur_sous_titre = sous_titre
            .map(|texte| largeur_approx(texte, taille_sous_titre, true))
            .unwrap_or(0.0);
        let largeur = largeur_titre.max(largeur_sous_titre) + 18.0;
        let x1 = (PAGE_LARGEUR - largeur) / 2.0;

        self.pave(x1, sommet - hauteur, x1 + largeur, sommet, vert_bandeau());
        self.texte(
            &police,
            11.0,
            (PAGE_LARGEUR - largeur_titre) / 2.0,
            sommet - 6.0,
            intitule,
        );
        if let Some(texte) = sous_titre {
            self.texte(
                &police,
                taille_sous_titre,
                (PAGE_LARGEUR - largeur_sous_titre) / 2.0,
                sommet - 11.5,
                texte,
            );
        }
    }

    /// Lignes de pointillés vierges, là où le formulaire en propose et que
    /// la rubrique est sans objet : la place reste offerte à la main.
    fn lignes_a_remplir(&mut self, nombre: usize) {
        for _ in 0..nombre {
            self.assurer(5.5);
            let (debut, fin, y) = (self.x_debut, self.x_fin, self.y);
            self.ligne_pointillee(debut, fin, y, gris(0.55));
            self.y -= 5.5;
        }
    }

    fn titre_centre(&mut self, font: &IndirectFontRef, taille: f32, libelle: &str) {
        self.assurer(7.0);
        let largeur = largeur_approx(libelle, taille, true);
        let x = (PAGE_LARGEUR - largeur) / 2.0;
        self.texte(font, taille, x, self.y, libelle);
        self.ligne(x, self.y - 1.3, x + largeur, self.y - 1.3, 0.5, encre_foncee());
        self.y -= 6.0;
    }

    fn fermer_bloc(&mut self) {
        if self.bloc.is_none() {
            return;
        }
        let bloc = self.bloc.as_ref().expect("bloc ouvert");
        let (sommet, pleine_page) = (bloc.sommet, bloc.pleine_page);
        let bas = if pleine_page {
            MARGE_BAS
        } else {
            (self.y - PADDING).min(sommet - hauteur_minimale_bloc())
        };
        self.fermer_cadre(bas);
        self.bloc = None;
        self.y = bas - 2.0;
    }

    /// Champ « Libellé : valeur » posé sur un filet pointillé, comme les
    /// lignes de pointillés à remplir du formulaire papier.
    fn champ(&mut self, font: &IndirectFontRef, label: &str, valeur: &str) {
        self.champ_largeur(font, label, valeur, self.x_debut, self.x_fin);
    }

    fn champ_largeur(&mut self, font: &IndirectFontRef, label: &str, valeur: &str, x: f64, x_fin: f64) {
        let taille = 9.0_f32;
        let hauteur = HAUTEUR_CHAMP;
        self.assurer(hauteur);
        let libelle = format!("{label} : ");
        self.texte(font, taille, x, self.y, &libelle);
        let x_valeur = x + largeur_approx(&libelle, taille, false);
        // Une valeur plus large que la colonne continue sur la ligne suivante :
        // sur une déclaration, aucune valeur saisie ne doit disparaître au
        // rognage, surtout pas une adresse ou une activité déclarée.
        for (index, ligne) in couper_largeur(non_vide(valeur), taille, x_fin - x_valeur, false)
            .iter()
            .enumerate()
        {
            if index > 0 {
                self.assurer(hauteur);
            }
            let depart = if index == 0 { x_valeur } else { x + 3.0 };
            self.texte(font, taille, depart, self.y, ligne);
            let fin_texte = depart + largeur_approx(ligne, taille, false);
            if fin_texte + 2.0 < x_fin {
                self.ligne_pointillee(fin_texte + 1.0, x_fin, self.y - 1.2, gris(0.65));
            }
            self.y -= hauteur;
        }
    }

    /// Deux champs sur la même ligne, comme les colonnes du formulaire.
    fn champs_paire(
        &mut self,
        font: &IndirectFontRef,
        label_a: &str,
        valeur_a: &str,
        label_b: &str,
        valeur_b: &str,
    ) {
        let milieu = self.x_debut + (self.x_fin - self.x_debut) / 2.0;
        let y_depart = self.y;
        self.champ_largeur(font, label_a, valeur_a, self.x_debut, milieu - 3.0);
        let y_apres = self.y;
        // Le second champ s'écrit sur la même ligne : on remonte, on écrit,
        // puis on repart de la ligne suivante.
        if (y_depart - y_apres - HAUTEUR_CHAMP).abs() < 0.001 {
            self.y = y_depart;
            self.champ_largeur(font, label_b, valeur_b, milieu, self.x_fin);
        } else {
            // Une rupture de page a eu lieu entre les deux : le second champ
            // prend simplement la ligne suivante, plutôt que d'être écrit
            // sur une page qu'on a quittée.
            self.champ_largeur(font, label_b, valeur_b, self.x_debut, milieu - 3.0);
        }
    }

    /// Case à cocher dessinée (Helvetica n'a pas de glyphe ☐/☒), suivie de
    /// son libellé sur autant de lignes que nécessaire.
    fn case(&mut self, font: &IndirectFontRef, cochee: bool, libelle: &str) {
        let taille = 8.5_f32;
        let cote = 2.6;
        let x_case = self.x_debut;
        let x_libelle = x_case + cote + 2.0;
        let lignes = couper_largeur(libelle, taille, self.x_fin - x_libelle, false);
        let hauteur_ligne = f64::from(taille) * 0.47;
        self.assurer(hauteur_ligne * lignes.len() as f64);

        let y_case = self.y - 0.4;
        self.cadre(x_case, y_case, x_case + cote, y_case + cote, 0.5, gris(0.25));
        if cochee {
            let m = 0.55;
            self.ligne(x_case + m, y_case + m, x_case + cote - m, y_case + cote - m, 0.7, encre_foncee());
            self.ligne(x_case + m, y_case + cote - m, x_case + cote - m, y_case + m, 0.7, encre_foncee());
        }
        for ligne in &lignes {
            self.ligne_texte(font, taille, x_libelle, ligne);
        }
    }

    /// Case à cocher courte, utilisée en ligne (« Oui » / « Non »).
    fn case_inline(&mut self, font: &IndirectFontRef, x: f64, y: f64, cochee: bool, libelle: &str) -> f64 {
        let cote = 2.6;
        self.cadre(x, y - 0.4, x + cote, y - 0.4 + cote, 0.5, gris(0.25));
        if cochee {
            let m = 0.55;
            self.ligne(x + m, y - 0.4 + m, x + cote - m, y - 0.4 + cote - m, 0.7, encre_foncee());
            self.ligne(x + m, y - 0.4 + cote - m, x + cote - m, y - 0.4 + m, 0.7, encre_foncee());
        }
        self.texte(font, 8.5, x + cote + 1.5, y, libelle);
        x + cote + 2.5 + largeur_approx(libelle, 8.5, false)
    }

    /// Intitulé de sous-partie à l'intérieur d'un bloc (« Dirigeant déclaré »,
    /// « Document d'identité »...), souligné comme sur le formulaire.
    fn sous_titre(&mut self, font: &IndirectFontRef, libelle: &str) {
        self.espace(1.5);
        // Un sous-titre seul en bas de page, avec son contenu sur la suivante,
        // se lit mal : on réserve de quoi l'accompagner d'au moins deux lignes.
        self.assurer(18.0);
        let x = self.x_debut;
        // Un intitulé plus large que la colonne déborderait sur la colonne
        // voisine : il se replie sur plusieurs lignes, toutes soulignées.
        for ligne in couper_largeur(libelle, 9.0, self.x_fin - x, true) {
            self.texte_couleur(font, 9.0, x, self.y, &ligne, encre_foncee());
            let largeur = largeur_approx(&ligne, 9.0, true);
            self.ligne(x, self.y - 1.3, x + largeur, self.y - 1.3, 0.5, encre_foncee());
            self.y -= 5.0;
        }
    }

    /// Tableau à filets, pour « Supports utilisés » et la liste des comptes.
    fn tableau(
        &mut self,
        font: &IndirectFontRef,
        gras: &IndirectFontRef,
        entetes: &[&str],
        largeurs: &[f64],
        lignes: &[Vec<String>],
    ) {
        let hauteur_ligne = 5.2;
        self.assurer(hauteur_ligne * 2.0);

        let (x_gauche, x_droite) = (self.x_debut, self.x_fin);
        let dessiner_ligne = |curseur: &Self, y: f64, cellules: &[String], police: &IndirectFontRef, fond: bool| {
            let mut x = x_gauche;
            if fond {
                curseur.pave(x_gauche, y - 1.4, x_droite, y + 3.4, gris(0.90));
            }
            for (index, cellule) in cellules.iter().enumerate() {
                let largeur = largeurs.get(index).copied().unwrap_or(30.0);
                let mut contenu = cellule.clone();
                while largeur_approx(&contenu, 8.0, false) > largeur - 2.4 && contenu.chars().count() > 1 {
                    contenu.pop();
                }
                if contenu.chars().count() < cellule.chars().count() {
                    contenu.push('.');
                }
                curseur.texte(police, 8.0, x + 1.2, y, &contenu);
                x += largeur;
            }
            curseur.cadre(x_gauche, y - 1.4, x_droite, y + 3.4, 0.4, encre_foncee());
            let mut separateur = x_gauche;
            for largeur in largeurs.iter().take(largeurs.len().saturating_sub(1)) {
                separateur += largeur;
                curseur.ligne(separateur, y - 1.4, separateur, y + 3.4, 0.4, encre_foncee());
            }
        };

        let entetes_texte: Vec<String> = entetes.iter().map(|e| (*e).to_string()).collect();
        dessiner_ligne(self, self.y, &entetes_texte, gras, true);
        self.y -= hauteur_ligne;

        for ligne in lignes {
            self.assurer(hauteur_ligne);
            dessiner_ligne(self, self.y, ligne, font, false);
            self.y -= hauteur_ligne;
        }
    }
}

/// Découpe un texte en lignes qui tiennent dans `largeur_max` millimètres,
/// mesurées avec les métriques réelles de la police. Un mot plus long que la
/// largeur disponible est laissé tel quel sur sa ligne plutôt que coupé : sur
/// un formulaire, une référence tronquée serait pire qu'une ligne trop longue.
fn couper_largeur(texte: &str, taille: f32, largeur_max: f64, gras: bool) -> Vec<String> {
    let mut lignes = Vec::new();
    for paragraphe in texte.split('\n') {
        let mut courante = String::new();
        for mot in paragraphe.split_whitespace() {
            let candidate = if courante.is_empty() {
                mot.to_string()
            } else {
                format!("{courante} {mot}")
            };
            if largeur_approx(&candidate, taille, gras) > largeur_max && !courante.is_empty() {
                lignes.push(std::mem::take(&mut courante));
                courante.push_str(mot);
            } else {
                courante = candidate;
            }
        }
        lignes.push(courante);
    }
    if lignes.is_empty() {
        lignes.push(String::new());
    }
    lignes
}

fn clean_pdf_text(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

fn safe_file_segment(value: &str) -> String {
    value.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>()
}

fn non_vide(valeur: &str) -> &str {
    if valeur.trim().is_empty() {
        "—"
    } else {
        valeur
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration_de_test() -> DeclarationSoupconInput {
        DeclarationSoupconInput {
            alerte_id: "al-011".to_string(),
            organisme: OrganismeDeclarant {
                secteur_activite: "Établissement de microfinance".to_string(),
                numero_ifu: "3202112345678".to_string(),
                libelle_organisme: "FECECAM-BENIN — CLCAM Cotonou-Dantokpa".to_string(),
                adresse_complete: "Marché Dantokpa".to_string(),
                bp: "01 BP 1234".to_string(),
                ville: "Cotonou".to_string(),
                telephone: "21 31 20 98".to_string(),
                email: "conformite@fececam.bj".to_string(),
            },
            declarant: PersonnePhysiqueDeclarante {
                nom: "KOSSOU".to_string(),
                prenoms: "A.".to_string(),
                fonction: "Agent de conformité".to_string(),
                telephone: "97000000".to_string(),
                email: "kossou@fececam.bj".to_string(),
            },
            informations_generales: InformationsGenerales {
                date_declaration: "18/09/2026".to_string(),
                reference_interne: "al-011".to_string(),
                type_declaration: "nouvelle".to_string(),
                reference_anterieure: String::new(),
                pieces_complementaires: false,
                liste_pieces: String::new(),
            },
            details_operation: DetailsOperation {
                statut: "executee".to_string(),
                date_statut: "18/09/2026".to_string(),
                motif_declaration: "Fractionnement de versements sous les seuils et mandataires récemment ajoutés sans lien déclaré.".to_string(),
                date_periode: "18/09/2026, de 08h12 à 12h02".to_string(),
                nature_operation: "Dépôts espèces".to_string(),
                nombre_operations: "7".to_string(),
                lieu: "Cotonou-Dantokpa".to_string(),
                montant: "1 530 000".to_string(),
                devise: "FCFA".to_string(),
                supports: vec![
                    SupportUtilise { type_support: "Espèces".to_string(), reference: "CP-15021".to_string(), description: "18/09 08:12 — 185 000 FCFA, déposant AKPACA Sylvain".to_string() },
                    SupportUtilise { type_support: "Espèces".to_string(), reference: "CP-15048".to_string(), description: "18/09 08:47 — 240 000 FCFA, déposant GBAGUIDI Rose".to_string() },
                    SupportUtilise { type_support: "Espèces".to_string(), reference: "CP-15063".to_string(), description: "18/09 09:25 — 160 000 FCFA, déposant TCHIBOZO Marc".to_string() },
                    SupportUtilise { type_support: "Espèces".to_string(), reference: "CP-15090".to_string(), description: "18/09 10:03 — 295 000 FCFA, déposant LOKOSSOU Anne".to_string() },
                    SupportUtilise { type_support: "Espèces".to_string(), reference: "CP-15112".to_string(), description: "18/09 10:41 — 210 000 FCFA, déposant HOUEDANOU Paul".to_string() },
                    SupportUtilise { type_support: "Espèces".to_string(), reference: "CP-15137".to_string(), description: "18/09 11:18 — 175 000 FCFA, déposant SEIDOU Rachida".to_string() },
                    SupportUtilise { type_support: "Espèces".to_string(), reference: "CP-15154".to_string(), description: "18/09 12:02 — 265 000 FCFA, déposant DANSOU Ernest".to_string() },
                ],
            },
            indices: IndicesSoupcon {
                suspicion_sommes_inhabituelles: true,
                transfert_suivi_retraits: false,
                disproportion_chiffre_affaires: false,
                change_faux_documents: false,
                fractionnement_operations: true,
                doute_identite_beneficiaire: true,
                faux_billets: false,
                absence_correspondance_objet_social: false,
                arret_brusque_sur_demande_pieces: false,
                moyens_confortables_sans_revenus: false,
                depots_inexpliques_ong: false,
                cheques_gains_de_jeux: false,
                personne_gel_de_fonds: false,
                lien_pays_a_risque: false,
                portefeuille_sans_rapport_revenus: false,
                prime_unique_hors_proportion: false,
                resiliation_brusque_sans_souci_penalites: false,
                achats_immobiliers_importants: false,
                montages_juridiques_successifs: false,
                prise_participation_societe_en_faillite: false,
                autres_motifs: String::new(),
            },
            personne_physique: PersonnePhysiqueIdentifiee {
                nom: "MEDJI".to_string(),
                prenoms: "Constant".to_string(),
                pere: String::new(),
                mere: String::new(),
                date_naissance: "22/07/1991".to_string(),
                lieu_naissance: "Ouidah".to_string(),
                nationalite: "Béninoise".to_string(),
                situation_matrimoniale: String::new(),
                conjoint: String::new(),
                activite_professionnelle: "Vendeur ambulant (vente de recharges téléphoniques)".to_string(),
                employeur: String::new(),
                document: DocumentIdentite {
                    type_document: "Carte nationale d'identité".to_string(),
                    numero: "0389455".to_string(),
                    valide_du: String::new(),
                    valide_au: String::new(),
                    delivre_par: String::new(),
                },
                adresse: "Quartier Agla, Cotonou".to_string(),
                bp: String::new(),
                domicile: "Quartier Agla, Cotonou".to_string(),
                telephone: "96 27 51 40".to_string(),
                fax: String::new(),
                mobile: String::new(),
                email: String::new(),
            },
            personne_morale: PersonneMoraleIdentifiee {
                raison_sociale: String::new(),
                sigle: String::new(),
                forme_juridique: String::new(),
                numero_ifu: String::new(),
                registre_commerce: String::new(),
                date_inscription: String::new(),
                secteur_activite: String::new(),
                adresse: String::new(),
                bp: String::new(),
                siege_social: String::new(),
                telephone: String::new(),
                fax: String::new(),
                mobile: String::new(),
                email: String::new(),
                site_web: String::new(),
            },
            dirigeant: DirigeantDeclare {
                nom: String::new(),
                prenoms: String::new(),
                pere: String::new(),
                mere: String::new(),
                qualite: String::new(),
                date_naissance: String::new(),
                lieu_naissance: String::new(),
                nationalite: String::new(),
                situation_matrimoniale: String::new(),
                conjoint: String::new(),
                activite_professionnelle: String::new(),
                employeur: String::new(),
                document: DocumentIdentite {
                    type_document: String::new(),
                    numero: String::new(),
                    valide_du: String::new(),
                    valide_au: String::new(),
                    delivre_par: String::new(),
                },
            },
            relations: RelationsAffaires {
                elements_cles: "Compte d'épargne personnel, vendeur ambulant, revenu mensuel déclaré de 95 000 FCFA, seuil comportemental établi à 260 000 FCFA. Quatre mandataires ajoutés au compte depuis moins de trois semaines.".to_string(),
                type_client: "habituel".to_string(),
                date_entree_relation: "09/05/2024".to_string(),
                date_arret_relation: String::new(),
            },
            personnes_impliquees: PersonnesImpliquees {
                personnes_physiques_concernees: true,
                nombre_physiques: "8".to_string(),
                personnes_morales_concernees: false,
                nombre_morales: "0".to_string(),
                comptes: vec![
                    CompteImplique { type_compte: "Compte d'épargne".to_string(), intitule: "MEDJI Constant".to_string(), numero_compte: "CP-14900".to_string() },
                    CompteImplique { type_compte: "Compte courant".to_string(), intitule: "AKPACA Sylvain (mandataire)".to_string(), numero_compte: "CP-15021".to_string() },
                    CompteImplique { type_compte: "Compte courant".to_string(), intitule: "GBAGUIDI Rose (mandataire)".to_string(), numero_compte: "CP-15048".to_string() },
                    CompteImplique { type_compte: "Compte courant".to_string(), intitule: "TCHIBOZO Marc (mandataire)".to_string(), numero_compte: "CP-15063".to_string() },
                    CompteImplique { type_compte: "Compte courant".to_string(), intitule: "LOKOSSOU Anne (déposante)".to_string(), numero_compte: "CP-15090".to_string() },
                ],
                liens_existants: "Six des sept déposants ne déclarent aucun lien familial avec le titulaire ; trois d'entre eux ont été ajoutés comme mandataires moins de trois semaines avant les faits.".to_string(),
                autres_informations: String::new(),
            },
            description_analyse: "Le compte a reçu sept dépôts en espèces compris entre 160 000 et 295 000 FCFA, tous effectués le même jour entre 08h12 et 12h02 par des mandataires différents, dont aucun ne déclare de lien familial avec le titulaire. Aucun versement pris isolément n'attire l'attention. C'est leur convergence sur une fenêtre de quatre heures, rapportée à un revenu déclaré de 95 000 FCFA par mois, qui caractérise un compte receveur.".to_string(),
            fait_a: "Cotonou".to_string(),
            date_signature: "18/09/2026".to_string(),
        }
    }

    #[test]
    fn produit_un_fichier_pdf_valide() {
        let actor = ReportActor { nom: "KOSSOU A.".to_string(), role: "conformite".to_string() };
        let declaration = declaration_de_test();
        let chemin = std::env::temp_dir().join(format!("vigie-coop-test-declaration-{}.pdf", Uuid::new_v4()));

        render_declaration_pdf(&chemin, &actor, &declaration).expect("le rendu du PDF ne doit pas échouer");

        let contenu = std::fs::read(&chemin).expect("le fichier PDF doit avoir été écrit");
        assert!(contenu.len() > 200, "le PDF généré ne doit pas être vide ou tronqué");
        assert!(contenu.starts_with(b"%PDF-"), "le fichier doit commencer par l'en-tête PDF standard");

        std::fs::remove_file(&chemin).ok();
    }

    #[test]
    fn les_18_indices_du_formulaire_papier_sont_tous_representes() {
        let vide = IndicesSoupcon {
            suspicion_sommes_inhabituelles: false, transfert_suivi_retraits: false,
            disproportion_chiffre_affaires: false, change_faux_documents: false,
            fractionnement_operations: false, doute_identite_beneficiaire: false,
            faux_billets: false, absence_correspondance_objet_social: false,
            arret_brusque_sur_demande_pieces: false, moyens_confortables_sans_revenus: false,
            depots_inexpliques_ong: false, cheques_gains_de_jeux: false,
            personne_gel_de_fonds: false, lien_pays_a_risque: false,
            portefeuille_sans_rapport_revenus: false, prime_unique_hors_proportion: false,
            resiliation_brusque_sans_souci_penalites: false, achats_immobiliers_importants: false,
            montages_juridiques_successifs: false, prise_participation_societe_en_faillite: false,
            autres_motifs: String::new(),
        };
        assert_eq!(indices_liste(&vide).len(), 20);
    }

    /// Pas un test de correction : une génération à la demande, pour disposer
    /// d'un exemplaire réel à montrer en démonstration, dans la continuité de
    /// la fiche d'analyse du même dossier (voir `fiche_analyse.rs`).
    ///
    /// Ignoré par défaut : `cargo test -- --ignored genere_un_exemplaire`
    /// régénère les PDF du dossier `demo-exports/` à la racine du dépôt.
    #[test]
    #[ignore = "régénère les PDF de demo-exports/, à lancer explicitement"]
    fn genere_un_exemplaire_de_demonstration() {
        let actor = ReportActor { nom: "KOSSOU A.".to_string(), role: "conformite".to_string() };
        let declaration = declaration_de_test();

        // Dossier `demo-exports/` à la racine du dépôt, calculé depuis le
        // manifeste du crate (desktop/src-tauri) : portable quel que soit le poste.
        let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("demo-exports");
        std::fs::create_dir_all(&dossier).expect("le dossier de démonstration doit pouvoir être créé");
        let chemin = dossier.join("Declaration-soupcon-MEDJI-Constant-demo.pdf");

        render_declaration_pdf(&chemin, &actor, &declaration).expect("le rendu du PDF ne doit pas échouer");
        let contenu = std::fs::read(&chemin).expect("le fichier PDF doit avoir été écrit");
        assert!(contenu.starts_with(b"%PDF-"));
    }
}
