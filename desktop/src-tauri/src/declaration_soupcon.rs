use chrono::Utc;
use printpdf::{
    BuiltinFont, Color, Greyscale, Image, ImageTransform, IndirectFontRef, Line, LineDashPattern,
    Mm, PdfDocument, PdfDocumentReference, PdfLayerIndex, PdfLayerReference, PdfPageIndex, Point,
    Rect, Rgb, TextMatrix,
};
use printpdf::path::PaintMode;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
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
const MARGE_BAS: f64 = 16.0;
/// Largeur de la bande verticale qui porte l'intitulé d'un bloc, comme sur
/// le formulaire papier.
const BANDE_LARGEUR: f64 = 7.0;
const PADDING: f64 = 3.0;

/// Bord gauche du texte à l'intérieur d'un bloc encadré.
const X_TEXTE: f64 = MARGE_GAUCHE + BANDE_LARGEUR + PADDING;
/// Bord droit du texte à l'intérieur d'un bloc encadré.
const X_FIN: f64 = PAGE_LARGEUR - MARGE_DROITE - PADDING;

fn encre_foncee() -> Color {
    Color::Rgb(Rgb::new(0.09, 0.16, 0.29, None))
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

/// En deçà de cette taille, l'intitulé d'une bande n'est plus lisible à
/// l'impression : le bloc est alors étiré plutôt que le texte réduit.
const TAILLE_INTITULE_MIN: f32 = 6.0;

/// Hauteur sous laquelle un bloc ne peut pas descendre sans que son intitulé
/// vertical déborde de sa bande.
fn hauteur_minimale_bloc(intitule: &str) -> f64 {
    largeur_approx(intitule, TAILLE_INTITULE_MIN, true) + 6.0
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
    let base = app
        .path()
        .document_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|error| format!("Répertoire local indisponible : {error}"))?;
    Ok(base.join("Vigie Coop").join("Déclarations CENTIF"))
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

    entete_officiel(&c)?;
    c.y = 266.0;

    c.ligne_centree(&bold, 9.0, "CELLULE NATIONALE DE TRAITEMENT DES INFORMATIONS FINANCIERES", true);
    c.ligne_centree(&font, 7.5, "Tél : 21 31 20 98 - Fax : 21 31 20 87", false);
    c.ligne_centree(&font, 7.5, "01 BP 8255 COTONOU - Zone Résidentielle Zongo", false);
    c.espace(1.5);
    c.ligne(MARGE_GAUCHE, c.y, PAGE_LARGEUR - MARGE_DROITE, c.y, 1.0, encre_foncee());
    c.ligne(MARGE_GAUCHE, c.y - 0.9, PAGE_LARGEUR - MARGE_DROITE, c.y - 0.9, 0.3, encre_foncee());
    c.espace(7.0);

    c.ligne_centree(&bold, 15.0, "DECLARATION DE SOUPCON", true);
    c.espace(1.0);
    c.paragraphe_centre(
        &italic,
        8.0,
        "Article 79 de la loi n°2018-17 du 25 juillet 2018 relative à la lutte contre le blanchiment de capitaux et le financement du terrorisme en République du Bénin",
        false,
    );
    c.espace(2.0);
    c.ligne_centree(&font, 8.5, "A envoyer à :", false);
    c.ligne_centree(&bold, 8.5, "Cellule Nationale de Traitement des Informations Financières (CENTIF-BENIN)", true);
    c.ligne_centree(&font, 8.5, "Lot 40 C4 Zone Résidentielle ZONGO - 01 BP 8255 Cotonou", false);

    // --- Organisme déclarant -------------------------------------------------
    c.ouvrir_bloc("ORGANISME DECLARANT");
    c.champs_paire(&font, "Secteur d'activité", &d.organisme.secteur_activite, "Numéro IFU", &d.organisme.numero_ifu);
    c.champ(&font, "Libellé de l'organisme", &d.organisme.libelle_organisme);
    c.champ(&font, "Adresse complète", &d.organisme.adresse_complete);
    c.champs_paire(&font, "BP", &d.organisme.bp, "Ville", &d.organisme.ville);
    c.champs_paire(&font, "Téléphone", &d.organisme.telephone, "Email", &d.organisme.email);
    c.fermer_bloc();

    // --- Personne physique déclarante ---------------------------------------
    c.ouvrir_bloc("PERSONNE PHYSIQUE DECLARANTE");
    c.champ(&font, "Nom", &d.declarant.nom);
    c.champ(&font, "Prénoms", &d.declarant.prenoms);
    c.champ(&font, "Fonction", &d.declarant.fonction);
    c.champs_paire(&font, "Téléphone", &d.declarant.telephone, "Email", &d.declarant.email);
    c.fermer_bloc();

    // --- Informations générales ---------------------------------------------
    c.ouvrir_bloc("INFORMATIONS GENERALES");
    c.champs_paire(
        &font,
        "Date de la déclaration",
        &d.informations_generales.date_declaration,
        "Référence interne",
        &d.informations_generales.reference_interne,
    );
    let nouvelle = d.informations_generales.type_declaration != "complement";
    let y_ligne = c.y;
    let suite = c.case_inline(&font, X_TEXTE, y_ligne, nouvelle, "Nouvelle déclaration");
    c.case_inline(&font, suite + 4.0, y_ligne, !nouvelle, "Complément à une déclaration antérieure");
    c.espace(5.0);
    if !nouvelle {
        c.champ(&font, "Référence de la déclaration antérieure", &d.informations_generales.reference_anterieure);
    }
    let y_pieces = c.y;
    c.texte(&font, 8.5, X_TEXTE, y_pieces, "Cette déclaration comporte-t-elle des pièces complémentaires ?");
    let x_cases = X_TEXTE + largeur_approx("Cette déclaration comporte-t-elle des pièces complémentaires ?", 8.5, false) + 4.0;
    let suite = c.case_inline(&font, x_cases, y_pieces, !d.informations_generales.pieces_complementaires, "Non");
    c.case_inline(&font, suite + 4.0, y_pieces, d.informations_generales.pieces_complementaires, "Oui");
    c.espace(5.0);
    if d.informations_generales.pieces_complementaires {
        c.ligne_texte(&italic, 8.0, X_TEXTE, "Si OUI, les énumérer :");
        c.paragraphe(&font, 8.5, non_vide(&d.informations_generales.liste_pieces));
    }
    c.fermer_bloc();

    // --- Détails de l'opération suspecte -------------------------------------
    c.ouvrir_bloc("DETAILS DE L'OPERATION SUSPECTE");
    c.sous_titre(&bold, "Statut de l'opération");
    let statut = d.details_operation.statut.as_str();
    let date_statut = non_vide(&d.details_operation.date_statut).to_string();
    let milieu = X_TEXTE + (X_FIN - X_TEXTE) / 2.0;
    let y_statut = c.y;
    c.case_inline(&font, X_TEXTE, y_statut, statut == "executee", &format!("Exécutée(s) le {}", si_statut(statut, "executee", &date_statut)));
    c.case_inline(&font, milieu, y_statut, statut == "a_executer", &format!("A exécuter le {}", si_statut(statut, "a_executer", &date_statut)));
    c.espace(5.0);
    let y_statut = c.y;
    c.case_inline(&font, X_TEXTE, y_statut, statut == "annulee", &format!("Annulée(s) par le client le {}", si_statut(statut, "annulee", &date_statut)));
    c.case_inline(&font, milieu, y_statut, statut == "refusee", &format!("Refusée(s) par l'organisme le {}", si_statut(statut, "refusee", &date_statut)));
    c.espace(5.5);

    c.sous_titre(&bold, "Détails des transactions suspectes");
    c.champ(&font, "Motif de la déclaration", &d.details_operation.motif_declaration);
    c.champ(&font, "Date ou Période", &d.details_operation.date_periode);
    c.champ(&font, "Nature de l'opération", &d.details_operation.nature_operation);
    c.champs_paire(&font, "Nombre d'opérations", &d.details_operation.nombre_operations, "Lieu", &d.details_operation.lieu);
    c.champs_paire(&font, "Montant", &d.details_operation.montant, "Devise", &d.details_operation.devise);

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
    if !supports.is_empty() {
        c.sous_titre(&bold, "Supports utilisés");
        c.tableau(
            &font,
            &bold,
            &["Types", "Référence", "Description, modalités, observations"],
            &[38.0, 42.0, X_FIN - X_TEXTE - 80.0],
            &supports,
        );
    }
    c.fermer_bloc();

    // --- Indices de soupçons -------------------------------------------------
    c.espace(3.0);
    c.assurer(24.0);
    c.ligne_centree(&bold, 10.5, "INDICES DE SOUPCONS DE BLANCHIMENT DE CAPITAUX ET", true);
    c.ligne_centree(&bold, 10.5, "DE FINANCEMENT DU TERRORISME", true);
    c.espace(2.5);
    for (cochee, libelle) in indices_liste(&d.indices) {
        c.case(&font, cochee, libelle);
    }
    c.espace(1.0);
    c.champ(&font, "Autres motifs, à préciser", &d.indices.autres_motifs);

    // --- Identification de la personne ---------------------------------------
    c.ouvrir_bloc("IDENTIFICATION DE LA PERSONNE");
    c.ligne_texte(&italic, 8.0, X_TEXTE, "Remplir une fiche d'identification pour chaque intervenant");
    c.sous_titre(&bold, "Personne physique");
    c.champs_paire(&font, "Nom", &d.personne_physique.nom, "Prénom(s)", &d.personne_physique.prenoms);
    c.champs_paire(&font, "Père", &d.personne_physique.pere, "Mère", &d.personne_physique.mere);
    c.champs_paire(&font, "Date de naissance", &d.personne_physique.date_naissance, "Lieu de naissance", &d.personne_physique.lieu_naissance);
    c.champs_paire(&font, "Nationalité", &d.personne_physique.nationalite, "Situation matrimoniale", &d.personne_physique.situation_matrimoniale);
    c.champs_paire(&font, "Conjoint(e)", &d.personne_physique.conjoint, "Activité professionnelle", &d.personne_physique.activite_professionnelle);
    c.champ(&font, "Employeur", &d.personne_physique.employeur);

    c.sous_titre(&bold, "Document d'identité");
    c.champs_paire(&font, "Type", &d.personne_physique.document.type_document, "N°", &d.personne_physique.document.numero);
    c.champs_paire(&font, "Valide du", &d.personne_physique.document.valide_du, "au", &d.personne_physique.document.valide_au);
    c.champ(&font, "Délivré par", &d.personne_physique.document.delivre_par);

    c.sous_titre(&bold, "Adresse");
    c.champs_paire(&font, "Adresse", &d.personne_physique.adresse, "BP", &d.personne_physique.bp);
    c.champ(&font, "Domicile", &d.personne_physique.domicile);
    c.champs_paire(&font, "Tél.", &d.personne_physique.telephone, "Fax", &d.personne_physique.fax);
    c.champs_paire(&font, "Mobile", &d.personne_physique.mobile, "E-mail", &d.personne_physique.email);

    let morale_renseignee = !d.personne_morale.raison_sociale.trim().is_empty();
    if morale_renseignee {
        c.sous_titre(&bold, "Personne morale");
        c.champs_paire(&font, "Raison sociale", &d.personne_morale.raison_sociale, "Sigle", &d.personne_morale.sigle);
        c.champs_paire(&font, "Forme juridique", &d.personne_morale.forme_juridique, "N° Identifiant fiscal unique", &d.personne_morale.numero_ifu);
        c.champs_paire(&font, "N° Registre de commerce", &d.personne_morale.registre_commerce, "Date d'inscription", &d.personne_morale.date_inscription);
        c.champ(&font, "Secteur d'activité", &d.personne_morale.secteur_activite);
        c.champs_paire(&font, "Adresse", &d.personne_morale.adresse, "BP", &d.personne_morale.bp);
        c.champ(&font, "Siège social", &d.personne_morale.siege_social);
        c.champs_paire(&font, "Tél.", &d.personne_morale.telephone, "Fax", &d.personne_morale.fax);
        c.champs_paire(&font, "Mobile", &d.personne_morale.mobile, "E-mail", &d.personne_morale.email);
        c.champ(&font, "Site web", &d.personne_morale.site_web);

        c.sous_titre(&bold, "Dirigeant déclaré");
        c.champs_paire(&font, "Nom", &d.dirigeant.nom, "Prénom(s)", &d.dirigeant.prenoms);
        c.champs_paire(&font, "Père", &d.dirigeant.pere, "Mère", &d.dirigeant.mere);
        c.champs_paire(&font, "Qualité", &d.dirigeant.qualite, "Date de naissance", &d.dirigeant.date_naissance);
        c.champs_paire(&font, "Lieu de naissance", &d.dirigeant.lieu_naissance, "Nationalité", &d.dirigeant.nationalite);
        c.champs_paire(&font, "Situation matrimoniale", &d.dirigeant.situation_matrimoniale, "Conjoint(e)", &d.dirigeant.conjoint);
        c.champs_paire(&font, "Activité professionnelle déclarée", &d.dirigeant.activite_professionnelle, "Employeur", &d.dirigeant.employeur);

        c.sous_titre(&bold, "Document d'identité du dirigeant");
        c.champs_paire(&font, "Type", &d.dirigeant.document.type_document, "N°", &d.dirigeant.document.numero);
        c.champs_paire(&font, "Valide du", &d.dirigeant.document.valide_du, "au", &d.dirigeant.document.valide_au);
        c.champ(&font, "Délivré par", &d.dirigeant.document.delivre_par);
    }

    c.sous_titre(&bold, "Relations d'affaires");
    c.ligne_texte(&italic, 8.0, X_TEXTE, "Éléments clés de la relation (profil du client, patrimoine connu)");
    c.paragraphe(&font, 8.5, non_vide(&d.relations.elements_cles));
    c.espace(1.0);
    let y_type = c.y;
    c.texte(&font, 8.5, X_TEXTE, y_type, "Type de client :");
    let mut x = X_TEXTE + largeur_approx("Type de client :", 8.5, false) + 4.0;
    for (cle, libelle) in [
        ("occasionnel", "Occasionnel"),
        ("habituel", "Habituel"),
        ("connu", "Connu du déclarant"),
        ("termine", "Relation client terminée"),
    ] {
        x = c.case_inline(&font, x, y_type, d.relations.type_client == cle, libelle) + 3.0;
    }
    c.espace(5.0);
    c.champs_paire(
        &font,
        "Date d'entrée en relation",
        &d.relations.date_entree_relation,
        "Date d'arrêt de la relation",
        &d.relations.date_arret_relation,
    );
    c.fermer_bloc();

    // --- Identification de la personne (suite) -------------------------------
    c.ouvrir_bloc("IDENTIFICATION DE LA PERSONNE (suite)");
    c.sous_titre(&bold, "Personnes impliquées");
    let y_pp = c.y;
    c.texte(&font, 8.5, X_TEXTE, y_pp, "Personnes physiques concernées ?");
    let x_pp = X_TEXTE + largeur_approx("Personnes physiques concernées ?", 8.5, false) + 4.0;
    let suite = c.case_inline(&font, x_pp, y_pp, d.personnes_impliquees.personnes_physiques_concernees, "Oui");
    c.case_inline(&font, suite + 3.0, y_pp, !d.personnes_impliquees.personnes_physiques_concernees, "Non");
    c.texte(&font, 8.5, milieu + 30.0, y_pp, &format!("Nombre : {}", non_vide(&d.personnes_impliquees.nombre_physiques)));
    c.espace(5.0);
    let y_pm = c.y;
    c.texte(&font, 8.5, X_TEXTE, y_pm, "Personnes morales concernées ?");
    let x_pm = X_TEXTE + largeur_approx("Personnes morales concernées ?", 8.5, false) + 4.0;
    let suite = c.case_inline(&font, x_pm, y_pm, d.personnes_impliquees.personnes_morales_concernees, "Oui");
    c.case_inline(&font, suite + 3.0, y_pm, !d.personnes_impliquees.personnes_morales_concernees, "Non");
    c.texte(&font, 8.5, milieu + 30.0, y_pm, &format!("Nombre : {}", non_vide(&d.personnes_impliquees.nombre_morales)));
    c.espace(6.0);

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
    if !comptes.is_empty() {
        c.tableau(
            &font,
            &bold,
            &["Type de compte", "Intitulé", "Numéro de compte"],
            &[45.0, 60.0, X_FIN - X_TEXTE - 105.0],
            &comptes,
        );
    }

    c.sous_titre(&bold, "Liens existants entre les personnes impliquées");
    c.paragraphe(&font, 8.5, non_vide(&d.personnes_impliquees.liens_existants));
    c.sous_titre(&bold, "Autres informations");
    c.paragraphe(&font, 8.5, non_vide(&d.personnes_impliquees.autres_informations));
    c.fermer_bloc();

    // --- Description / Analyse ------------------------------------------------
    c.espace(3.0);
    c.assurer(30.0);
    c.ligne_centree(&bold, 11.0, "DESCRIPTION/ANALYSE", true);
    c.paragraphe_centre(
        &italic,
        8.0,
        "(Décrire tous les éléments permettant d'identifier clairement le soupçon qui motive la déclaration)",
        false,
    );
    c.espace(2.0);
    let haut_description = c.y + 4.5;
    c.paragraphe(&font, 9.0, non_vide(&d.description_analyse));
    c.espace(3.0);
    c.cadre(MARGE_GAUCHE, c.y, PAGE_LARGEUR - MARGE_DROITE, haut_description, 0.5, gris(0.45));

    // --- Signature -------------------------------------------------------------
    c.espace(8.0);
    c.assurer(26.0);
    let y_signature = c.y;
    c.texte(
        &font,
        9.5,
        X_TEXTE,
        y_signature,
        &format!(
            "Fait à {}, le {}",
            non_vide(&d.fait_a),
            non_vide(&d.date_signature)
        ),
    );
    c.texte(&bold, 9.5, PAGE_LARGEUR - MARGE_DROITE - 52.0, y_signature, "Signature du déclarant");
    c.cadre(
        PAGE_LARGEUR - MARGE_DROITE - 55.0,
        y_signature - 20.0,
        PAGE_LARGEUR - MARGE_DROITE,
        y_signature - 3.0,
        0.5,
        gris(0.45),
    );
    c.y = y_signature - 24.0;

    // --- Mentions de bas de document ------------------------------------------
    c.espace(3.0);
    c.paragraphe(
        &italic,
        7.5,
        "Article 82, alinéas 1 et 2 de la loi n°2018-17 : cette déclaration est confidentielle et ne peut être communiquée au propriétaire des sommes ou à l'auteur des opérations.",
    );
    c.ligne_texte(
        &font,
        7.0,
        X_TEXTE,
        &format!(
            "Projet établi par {} ({}) le {} - Alerte source : {} - Identifiant export : {}",
            actor.nom,
            actor.role,
            Utc::now().format("%d/%m/%Y à %H:%M"),
            d.alerte_id,
            Uuid::new_v4()
        ),
    );

    numeroter_pages(&doc, &c.pages, &font);

    doc.save(&mut BufWriter::new(
        File::create(path).map_err(|error| format!("Impossible d'écrire le PDF : {error}"))?,
    ))
    .map_err(|error| format!("Impossible de finaliser le PDF : {error}"))?;

    Ok(())
}

/// En-tête officiel : armoiries de la République du Bénin à gauche, logo
/// CENTIF à droite, aux proportions du formulaire papier.
fn entete_officiel(c: &DeclarationCursor<'_>) -> Result<(), String> {
    let banniere = printpdf::image_crate::load_from_memory(LOGO_REPUBLIQUE)
        .map_err(|error| format!("En-tête République du Bénin illisible : {error}"))?;
    let largeur_banniere = 80.0_f64;
    Image::from_dynamic_image(&banniere).add_to_layer(
        c.layer.clone(),
        ImageTransform {
            translate_x: Some(Mm(MARGE_GAUCHE as f32)),
            translate_y: Some(Mm(270.2)),
            dpi: Some((710.0 * 25.4 / largeur_banniere) as f32),
            ..Default::default()
        },
    );

    let centif = printpdf::image_crate::load_from_memory(LOGO_CENTIF)
        .map_err(|error| format!("Logo CENTIF illisible : {error}"))?;
    let largeur_centif = 24.0_f64;
    Image::from_dynamic_image(&centif).add_to_layer(
        c.layer.clone(),
        ImageTransform {
            translate_x: Some(Mm((PAGE_LARGEUR - MARGE_DROITE - largeur_centif) as f32)),
            translate_y: Some(Mm(271.5)),
            dpi: Some((197.0 * 25.4 / largeur_centif) as f32),
            ..Default::default()
        },
    );
    Ok(())
}

/// « Page i sur n » en pied de chaque page : le total n'est connu qu'une fois
/// tout le document écrit, d'où ce passage final sur les pages conservées.
fn numeroter_pages(
    doc: &PdfDocumentReference,
    pages: &[(PdfPageIndex, PdfLayerIndex)],
    font: &IndirectFontRef,
) {
    let total = pages.len();
    for (index, (page, layer)) in pages.iter().enumerate() {
        let couche = doc.get_page(*page).get_layer(*layer);
        let mention = format!("Page {} sur {}", index + 1, total);
        couche.set_fill_color(gris(0.35));
        couche.use_text(
            &mention,
            7.5,
            Mm((PAGE_LARGEUR - MARGE_DROITE - largeur_approx(&mention, 7.5, false)) as f32),
            Mm(9.0),
            font,
        );
        couche.use_text(
            "Déclaration de soupçon - CENTIF-BENIN",
            7.5,
            Mm(MARGE_GAUCHE as f32),
            Mm(9.0),
            font,
        );
        couche.set_fill_color(noir());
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
    haut: f64,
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
    /// Police des intitulés portés par les bandes verticales, conservée ici
    /// parce que le cadre est tracé après son contenu, hors du fil d'écriture.
    police_bande: IndirectFontRef,
    y: f64,
    bloc: Option<BlocOuvert>,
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
            bloc: None,
        }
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

    /// Texte tourné à 90° : l'intitulé des blocs, posé dans leur bande
    /// verticale comme sur le formulaire papier.
    fn texte_vertical(&self, font: &IndirectFontRef, taille: f32, x: f64, y: f64, contenu: &str, couleur: Color) {
        self.layer.begin_text_section();
        self.layer.set_fill_color(couleur);
        self.layer.set_font(font, taille);
        self.layer.set_text_matrix(TextMatrix::TranslateRotate(
            Mm(x as f32).into_pt(),
            Mm(y as f32).into_pt(),
            90.0,
        ));
        self.layer.write_text(clean_pdf_text(contenu), font);
        self.layer.end_text_section();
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
        let intitule = self.bloc.as_ref().map(|b| b.intitule.clone());
        if intitule.is_some() {
            // Referme proprement le cadre en bas de la page qu'on quitte.
            self.fermer_cadre(MARGE_BAS);
        }
        let (page, layer) = self
            .doc
            .add_page(Mm(PAGE_LARGEUR as f32), Mm(PAGE_HAUTEUR as f32), "Déclaration (suite)");
        self.pages.push((page, layer));
        self.layer = self.doc.get_page(page).get_layer(layer);
        self.y = PAGE_HAUTEUR - 16.0;
        if let Some(intitule) = intitule {
            self.bloc = Some(BlocOuvert {
                intitule,
                haut: self.y,
            });
            self.y -= PADDING + 1.0;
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
        for ligne in couper_largeur(contenu, taille, X_FIN - X_TEXTE, false) {
            self.ligne_texte(font, taille, X_TEXTE, &ligne);
        }
    }

    fn paragraphe_centre(&mut self, font: &IndirectFontRef, taille: f32, contenu: &str, gras: bool) {
        let largeur = PAGE_LARGEUR - MARGE_GAUCHE - MARGE_DROITE - 24.0;
        for ligne in couper_largeur(contenu, taille, largeur, gras) {
            self.ligne_centree(font, taille, &ligne, gras);
        }
    }

    // --- éléments de formulaire ---------------------------------------------

    fn ouvrir_bloc(&mut self, intitule: &str) {
        self.espace(4.0);
        self.assurer(18.0);
        self.bloc = Some(BlocOuvert {
            intitule: intitule.to_string(),
            haut: self.y,
        });
        self.y -= PADDING + 1.0;
    }

    /// Trace le cadre du bloc courant jusqu'à `bas`, avec sa bande d'intitulé.
    fn fermer_cadre(&mut self, bas: f64) {
        let Some(bloc) = self.bloc.as_ref() else {
            return;
        };
        let haut = bloc.haut;
        let droite = PAGE_LARGEUR - MARGE_DROITE;
        let bande_droite = MARGE_GAUCHE + BANDE_LARGEUR;

        self.pave(MARGE_GAUCHE, bas, bande_droite, haut, encre_foncee());
        self.cadre(MARGE_GAUCHE, bas, droite, haut, 0.6, encre_foncee());

        // Intitulé vertical, réduit si le bloc est trop court pour l'accueillir.
        // `hauteur_minimale_bloc` garantit par ailleurs qu'il reste lisible :
        // ici on ne descend que pour absorber le reste.
        let hauteur_disponible = haut - bas - 4.0;
        let mut taille = 8.0_f32;
        while taille > TAILLE_INTITULE_MIN && largeur_approx(&bloc.intitule, taille, true) > hauteur_disponible {
            taille -= 0.25;
        }
        let longueur = largeur_approx(&bloc.intitule, taille, true);
        let depart = (bas + (haut - bas - longueur) / 2.0).max(bas + 1.0);
        let intitule = bloc.intitule.clone();
        self.texte_vertical(
            &self.police_bande.clone(),
            taille,
            bande_droite - 1.6,
            depart,
            &intitule,
            gris(1.0),
        );
    }

    fn fermer_bloc(&mut self) {
        let Some(bloc) = self.bloc.as_ref() else {
            return;
        };
        // Un bloc court ne doit pas écraser son intitulé vertical : on lui
        // laisse au minimum la hauteur nécessaire pour l'écrire lisiblement.
        // Le blanc qui en résulte est celui du formulaire papier, où chaque
        // bloc occupe une bande de hauteur fixe.
        let minimum = hauteur_minimale_bloc(&bloc.intitule);
        let bas = (self.y - PADDING).min(bloc.haut - minimum);
        self.fermer_cadre(bas);
        self.bloc = None;
        self.y = bas - 1.0;
    }

    /// Champ « Libellé : valeur » posé sur un filet pointillé, comme les
    /// lignes de pointillés à remplir du formulaire papier.
    fn champ(&mut self, font: &IndirectFontRef, label: &str, valeur: &str) {
        self.champ_largeur(font, label, valeur, X_TEXTE, X_FIN);
    }

    fn champ_largeur(&mut self, font: &IndirectFontRef, label: &str, valeur: &str, x: f64, x_fin: f64) {
        let taille = 9.0_f32;
        let hauteur = 5.0;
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
        let milieu = X_TEXTE + (X_FIN - X_TEXTE) / 2.0;
        let y_depart = self.y;
        self.champ_largeur(font, label_a, valeur_a, X_TEXTE, milieu - 3.0);
        let y_apres = self.y;
        // Le second champ s'écrit sur la même ligne : on remonte, on écrit,
        // puis on repart de la ligne suivante.
        if (y_depart - y_apres - 5.0).abs() < 0.001 {
            self.y = y_depart;
            self.champ_largeur(font, label_b, valeur_b, milieu, X_FIN);
        } else {
            // Une rupture de page a eu lieu entre les deux : le second champ
            // prend simplement la ligne suivante, plutôt que d'être écrit
            // sur une page qu'on a quittée.
            self.champ_largeur(font, label_b, valeur_b, X_TEXTE, milieu - 3.0);
        }
    }

    /// Case à cocher dessinée (Helvetica n'a pas de glyphe ☐/☒), suivie de
    /// son libellé sur autant de lignes que nécessaire.
    fn case(&mut self, font: &IndirectFontRef, cochee: bool, libelle: &str) {
        let taille = 8.5_f32;
        let cote = 2.6;
        let x_libelle = X_TEXTE + cote + 2.0;
        let lignes = couper_largeur(libelle, taille, X_FIN - x_libelle, false);
        let hauteur_ligne = f64::from(taille) * 0.47;
        self.assurer(hauteur_ligne * lignes.len() as f64);

        let y_case = self.y - 0.4;
        self.cadre(X_TEXTE, y_case, X_TEXTE + cote, y_case + cote, 0.5, gris(0.25));
        if cochee {
            let m = 0.55;
            self.ligne(X_TEXTE + m, y_case + m, X_TEXTE + cote - m, y_case + cote - m, 0.7, encre_foncee());
            self.ligne(X_TEXTE + m, y_case + cote - m, X_TEXTE + cote - m, y_case + m, 0.7, encre_foncee());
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
        self.texte_couleur(font, 9.0, X_TEXTE, self.y, libelle, encre_foncee());
        let largeur = largeur_approx(libelle, 9.0, true);
        self.ligne(X_TEXTE, self.y - 1.3, X_TEXTE + largeur, self.y - 1.3, 0.5, encre_foncee());
        self.y -= 5.5;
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

        let dessiner_ligne = |curseur: &Self, y: f64, cellules: &[String], police: &IndirectFontRef, fond: bool| {
            let mut x = X_TEXTE;
            if fond {
                curseur.pave(X_TEXTE, y - 1.4, X_FIN, y + 3.4, gris(0.90));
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
            curseur.cadre(X_TEXTE, y - 1.4, X_FIN, y + 3.4, 0.4, gris(0.45));
            let mut separateur = X_TEXTE;
            for largeur in largeurs.iter().take(largeurs.len().saturating_sub(1)) {
                separateur += largeur;
                curseur.ligne(separateur, y - 1.4, separateur, y + 3.4, 0.4, gris(0.45));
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
    #[test]
    fn genere_un_exemplaire_de_demonstration() {
        let actor = ReportActor { nom: "KOSSOU A.".to_string(), role: "conformite".to_string() };
        let declaration = declaration_de_test();

        let dossier = std::path::PathBuf::from(r"C:\Users\VICTUS\OneDrive\Bureau\CIF\demo-exports");
        std::fs::create_dir_all(&dossier).expect("le dossier de démonstration doit pouvoir être créé");
        let chemin = dossier.join("Declaration-soupcon-MEDJI-Constant-demo.pdf");

        render_declaration_pdf(&chemin, &actor, &declaration).expect("le rendu du PDF ne doit pas échouer");
        let contenu = std::fs::read(&chemin).expect("le fichier PDF doit avoir été écrit");
        assert!(contenu.starts_with(b"%PDF-"));
    }
}
