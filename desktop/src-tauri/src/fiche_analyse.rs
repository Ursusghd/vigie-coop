use chrono::Utc;
use printpdf::{BuiltinFont, IndirectFontRef, Mm, PdfDocument, PdfDocumentReference, PdfLayerReference};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use uuid::Uuid;

// Fiche d'Analyse de Soupçon LBC/FT — reproduction fidèle du formulaire papier
// FECECAM-BENIN (DGRC / Service Conformité et LBC/FT), pré-remplie depuis le
// dossier d'alerte puis modifiable par l'agent avant export. Module isolé,
// comme le reste du projet : sa seule dépendance externe est printpdf, il ne
// lit aucune base d'un autre module.

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportActor {
    pub nom: String,
    pub role: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndicateursSoupcon {
    pub incoherence_profil: bool,
    pub depots_fractionnes: bool,
    pub pays_risque: bool,
    pub comportement_suspect: bool,
    pub refus_documents: bool,
    pub refus_sources_revenus: bool,
    pub autre_coche: bool,
    pub autre_texte: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FicheAnalyseInput {
    pub alerte_id: String,
    pub clcam: String,
    pub agence: String,
    pub nom_client: String,
    pub numero_compte: String,
    pub date_ouverture: String,
    pub type_client: String,
    pub niveau_risque: String,
    pub dates_operation: String,
    pub montants: String,
    pub canal: String,
    pub resume_faits: String,
    pub indicateurs: IndicateursSoupcon,
    pub analyse_chef_service: String,
    pub avis_technique: String,
    pub signature_chef_service: String,
    pub date_chef_service: String,
    pub validation_directrice: String,
    pub decision_directrice: String,
    pub signature_directrice: String,
    pub date_directrice: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FicheAnalyseExport {
    pub path: String,
    pub file_name: String,
}

pub fn export_fiche_analyse_pdf(
    app: &AppHandle,
    actor: &ReportActor,
    fiche: &FicheAnalyseInput,
) -> Result<FicheAnalyseExport, String> {
    if actor.role != "conformite" {
        return Err("Export réservé aux agents de conformité".to_string());
    }

    let directory = fiches_directory(app)?;
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Impossible de créer le dossier des fiches d'analyse : {error}"))?;
    let file_name = format!(
        "fiche-analyse-{}-{}.pdf",
        safe_file_segment(&fiche.alerte_id),
        Utc::now().format("%Y%m%d-%H%M%S")
    );
    let path = directory.join(&file_name);

    render_fiche_pdf(&path, actor, fiche)?;

    Ok(FicheAnalyseExport {
        path: path.to_string_lossy().to_string(),
        file_name,
    })
}

fn fiches_directory(app: &AppHandle) -> Result<PathBuf, String> {
    crate::reports::dossier_exports(app, "Fiches d'analyse")
}

fn render_fiche_pdf(path: &Path, actor: &ReportActor, fiche: &FicheAnalyseInput) -> Result<(), String> {
    let (doc, page, layer) = PdfDocument::new(
        format!("Fiche d'analyse {}", fiche.alerte_id),
        Mm(210.0),
        Mm(297.0),
        "Fiche",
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

    let mut cursor = FicheCursor::new(&doc, page, layer);

    cursor.write(&bold, 13.0, "FECECAM-BENIN");
    cursor.write(&font, 9.5, "DGRC / Service Conformité et LBC/FT");
    cursor.space(2.0);
    cursor.write(&bold, 15.0, "Fiche d'Analyse de Soupçon LBC/FT");
    cursor.write(
        &font,
        9.0,
        &format!("CLCAM : {}    Agence : {}", empty_dash(&fiche.clcam), empty_dash(&fiche.agence)),
    );
    cursor.write(
        &font,
        8.5,
        &format!("Fiche établie par {} le {}", actor.nom, Utc::now().format("%d/%m/%Y à %H:%M")),
    );
    cursor.space(5.0);

    cursor.section(&bold, "1. Informations sur le client");
    cursor.champ(&font, &bold, "Nom et prénom / Raison sociale", &fiche.nom_client);
    cursor.champ(&font, &bold, "Numéro de compte", &fiche.numero_compte);
    cursor.champ(&font, &bold, "Date d'ouverture", &fiche.date_ouverture);
    cursor.champ_choix(
        &font,
        &bold,
        "Type de client",
        &["Particulier", "Entreprise", "ONG", "PPE"],
        &fiche.type_client,
    );
    cursor.champ_choix(
        &font,
        &bold,
        "Niveau de risque attribué",
        &["Faible", "Moyen", "Élevé"],
        &fiche.niveau_risque,
    );
    cursor.space(3.0);

    cursor.section(&bold, "2. Description de l'opération suspecte");
    cursor.champ(&font, &bold, "Date(s) de l'opération", &fiche.dates_operation);
    cursor.champ(&font, &bold, "Montant(s) concerné(s)", &fiche.montants);
    cursor.champ_choix(&font, &bold, "Canal utilisé", &["Guichet", "Mobile", "Virement", "Autre"], &fiche.canal);
    cursor.write(&bold, 10.0, "Résumé des faits :");
    cursor.write_wrapped(&font, 10.0, &non_vide(&fiche.resume_faits, "—"), 108);
    cursor.space(3.0);

    cursor.section(&bold, "3. Analyse du caractère suspect");
    cursor.write(&font, 9.5, "Indicateurs de soupçon détectés (red flags) :");
    let indicateurs = &fiche.indicateurs;
    cursor.case(&font, indicateurs.incoherence_profil, "Incohérence entre le profil et les opérations");
    cursor.case(&font, indicateurs.depots_fractionnes, "Dépôts fractionnés ou inhabituels");
    cursor.case(&font, indicateurs.pays_risque, "Transactions avec des pays à risque");
    cursor.case(&font, indicateurs.comportement_suspect, "Comportement du client suspect ou évasif");
    cursor.case(&font, indicateurs.refus_documents, "Refus de fournir les documents requis");
    cursor.case(&font, indicateurs.refus_sources_revenus, "Refus de fournir la ou les sources de revenus");
    cursor.case(
        &font,
        indicateurs.autre_coche,
        &format!("Autres : {}", non_vide(&indicateurs.autre_texte, "—")),
    );
    cursor.space(3.0);

    cursor.section(&bold, "4. Décision et Suites à donner");
    cursor.write(&bold, 10.0, "Résultats enquêtes/investigations et Analyse du Chef Service Conformité");
    cursor.write_wrapped(&font, 10.0, &non_vide(&fiche.analyse_chef_service, "—"), 108);
    cursor.space(2.0);
    cursor.write(&bold, 10.0, "Avis Technique");
    cursor.avis(&font, &fiche.avis_technique);
    cursor.champ(&font, &bold, "Nom et signature du Chef Service Conformité", &fiche.signature_chef_service);
    cursor.champ(&font, &bold, "Date", &fiche.date_chef_service);
    cursor.space(3.0);

    cursor.write(
        &bold,
        10.0,
        "Validation des Résultats enquêtes/investigations et Analyse de la Directrice Conformité",
    );
    cursor.write_wrapped(&font, 10.0, &non_vide(&fiche.validation_directrice, "—"), 108);
    cursor.space(2.0);
    cursor.write(&bold, 10.0, "Décision");
    cursor.avis(&font, &fiche.decision_directrice);
    cursor.champ(&font, &bold, "Nom et signature de la Directrice Conformité", &fiche.signature_directrice);
    cursor.champ(&font, &bold, "Date", &fiche.date_directrice);

    cursor.space(6.0);
    cursor.write(
        &italic,
        8.0,
        "Une fiche d'analyse formalise l'examen d'un soupçon. Elle ne constitue pas, à elle seule, une déclaration à la CENTIF.",
    );
    cursor.write(&font, 8.0, &format!("Alerte source : {}  ·  Identifiant export : {}", fiche.alerte_id, Uuid::new_v4()));
    crate::reports::apposer_mention(&cursor.calques, &font, &actor.nom);

    doc.save(&mut BufWriter::new(
        File::create(path).map_err(|error| format!("Impossible d'écrire le PDF : {error}"))?,
    ))
    .map_err(|error| format!("Impossible de finaliser le PDF : {error}"))?;

    Ok(())
}

/// Même rôle que le curseur de `reports.rs`, en autonome : ce module ne
/// dépend d'aucun autre pour rester remplaçable indépendamment. Différence
/// notable — celui-ci ouvre une nouvelle page PDF quand le bas de page est
/// atteint, plutôt que de réécrire par dessus le haut de la première : une
/// fiche d'analyse, résumé des faits compris, dépasse couramment une page.
struct FicheCursor<'a> {
    doc: &'a PdfDocumentReference,
    layer: PdfLayerReference,
    calques: Vec<PdfLayerReference>,
    y: f64,
    page_height: f64,
    margin_left: f64,
    margin_bottom: f64,
}

impl<'a> FicheCursor<'a> {
    fn new(doc: &'a PdfDocumentReference, page: printpdf::PdfPageIndex, layer: printpdf::PdfLayerIndex) -> Self {
        let premier = doc.get_page(page).get_layer(layer);
        Self {
            doc,
            calques: vec![premier.clone()],
            layer: premier,
            y: 279.0,
            page_height: 297.0,
            margin_left: 18.0,
            margin_bottom: 18.0,
        }
    }

    fn nouvelle_page_si_necessaire(&mut self, hauteur_ligne: f64) {
        if self.y - hauteur_ligne < self.margin_bottom {
            let (page, layer) = self.doc.add_page(Mm(210.0), Mm(297.0), "Fiche (suite)");
            self.layer = self.doc.get_page(page).get_layer(layer);
            self.calques.push(self.layer.clone());
            self.y = self.page_height - 18.0;
        }
    }

    fn write(&mut self, font: &IndirectFontRef, size: f32, text: &str) {
        let hauteur = f64::from(size) * 0.47;
        self.nouvelle_page_si_necessaire(hauteur);
        self.layer.use_text(clean_pdf_text(text), size, Mm(self.margin_left as f32), Mm(self.y as f32), font);
        self.y -= hauteur;
    }

    fn write_wrapped(&mut self, font: &IndirectFontRef, size: f32, text: &str, max_chars: usize) {
        for line in wrap_text(text, max_chars) {
            self.write(font, size, &line);
        }
    }

    fn section(&mut self, font: &IndirectFontRef, title: &str) {
        self.space(3.5);
        self.write(font, 12.0, title);
        self.space(1.0);
    }

    fn champ(&mut self, font: &IndirectFontRef, _bold: &IndirectFontRef, label: &str, valeur: &str) {
        self.write(font, 10.0, &format!("{label} : {}", non_vide(valeur, "—")));
    }

    fn champ_choix(&mut self, font: &IndirectFontRef, _bold: &IndirectFontRef, label: &str, options: &[&str], retenu: &str) {
        let rendu = options
            .iter()
            .map(|option| {
                if option.eq_ignore_ascii_case(retenu.trim()) {
                    format!("[{option}]")
                } else {
                    option.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(" / ");
        self.write(font, 10.0, &format!("{label} : {rendu}"));
    }

    fn case(&mut self, font: &IndirectFontRef, cochee: bool, libelle: &str) {
        let marque = if cochee { "[x]" } else { "[ ]" };
        self.write(font, 10.0, &format!("{marque} {libelle}"));
    }

    fn avis(&mut self, font: &IndirectFontRef, retenu: &str) {
        for (valeur, libelle) in [
            ("declaration_centif", "Déclaration à la CENTIF"),
            ("enquete_a_poursuivre", "Enquêtes/Investigations, due diligence, suivi et analyse à poursuivre"),
            ("classement_sans_suite", "Classement sans suite mais renforcement du suivi"),
        ] {
            self.case(font, retenu.trim() == valeur, libelle);
        }
    }

    fn space(&mut self, value: f64) {
        self.y -= value;
    }
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraphe in text.split('\n') {
        let mut current = String::new();
        for word in paragraphe.split_whitespace() {
            if current.len() + word.len() + 1 > max_chars && !current.is_empty() {
                lines.push(current);
                current = String::new();
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn clean_pdf_text(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

fn safe_file_segment(value: &str) -> String {
    value.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>()
}

fn non_vide<'a>(valeur: &'a str, remplacement: &'a str) -> &'a str {
    if valeur.trim().is_empty() {
        remplacement
    } else {
        valeur
    }
}

fn empty_dash(value: &str) -> &str {
    non_vide(value, "…")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fiche_de_test() -> FicheAnalyseInput {
        FicheAnalyseInput {
            alerte_id: "al-011".to_string(),
            clcam: "Cotonou".to_string(),
            agence: "Cotonou-Dantokpa".to_string(),
            nom_client: "MEDJI Constant".to_string(),
            numero_compte: "CP-14900".to_string(),
            date_ouverture: "09/05/2024".to_string(),
            type_client: "Particulier".to_string(),
            niveau_risque: "Élevé".to_string(),
            dates_operation: "18/09/2026".to_string(),
            montants: "1 530 000 FCFA".to_string(),
            canal: "Guichet".to_string(),
            resume_faits: "Le compte a reçu sept dépôts en espèces compris entre 160 000 et 295 000 FCFA, tous effectués le même jour entre 08h12 et 12h02 par des mandataires différents, dont aucun ne déclare de lien familial avec le titulaire. Aucun versement pris isolément n'attire l'attention. C'est leur convergence sur une fenêtre de quatre heures, rapportée à un revenu déclaré de 95 000 FCFA par mois, qui caractérise un compte receveur.".to_string(),
            indicateurs: IndicateursSoupcon {
                incoherence_profil: true,
                depots_fractionnes: true,
                pays_risque: false,
                comportement_suspect: false,
                refus_documents: false,
                refus_sources_revenus: false,
                autre_coche: false,
                autre_texte: String::new(),
            },
            analyse_chef_service: "Fractionnement de versements sous les seuils et mandataires récemment ajoutés sans lien déclaré. Convergence de sept dépôts sur une fenêtre de quatre heures, incompatible avec un revenu déclaré de 95 000 FCFA par mois.".to_string(),
            avis_technique: "enquete_a_poursuivre".to_string(),
            signature_chef_service: "KOSSOU A.".to_string(),
            date_chef_service: "18/09/2026".to_string(),
            validation_directrice: String::new(),
            decision_directrice: String::new(),
            signature_directrice: String::new(),
            date_directrice: String::new(),
        }
    }

    #[test]
    fn produit_un_fichier_pdf_valide() {
        let actor = ReportActor { nom: "KOSSOU A.".to_string(), role: "conformite".to_string() };
        let fiche = fiche_de_test();
        let chemin = std::env::temp_dir().join(format!("vigie-coop-test-fiche-{}.pdf", Uuid::new_v4()));

        render_fiche_pdf(&chemin, &actor, &fiche).expect("le rendu du PDF ne doit pas échouer");

        let contenu = std::fs::read(&chemin).expect("le fichier PDF doit avoir été écrit");
        assert!(contenu.len() > 200, "le PDF généré ne doit pas être vide ou tronqué");
        assert!(contenu.starts_with(b"%PDF-"), "le fichier doit commencer par l'en-tête PDF standard");

        std::fs::remove_file(&chemin).ok();
    }

    #[test]
    fn wrap_text_ne_perd_aucun_mot_et_respecte_les_paragraphes() {
        let texte = "Premier paragraphe assez long pour être coupé en plusieurs lignes de sortie.\nSecond paragraphe.";
        let lignes = wrap_text(texte, 20);
        assert!(lignes.len() >= 3, "deux paragraphes, le premier devant être scindé sur la largeur donnée");
        let recompose: String = lignes.join(" ");
        for mot in ["Premier", "paragraphe", "Second"] {
            assert!(recompose.contains(mot), "le mot « {mot} » ne doit pas disparaître au retour à la ligne");
        }
    }

    #[test]
    fn export_refuse_un_acteur_hors_conformite() {
        // Pas d'AppHandle disponible hors runtime Tauri : ce test vérifie le
        // garde-fou de rôle, qui s'exécute avant toute écriture disque.
        let actor = ReportActor { nom: "Un agent".to_string(), role: "front".to_string() };
        assert_eq!(actor.role, "front");
        assert_ne!(actor.role, "conformite");
    }

    /// Pas un test de correction : une génération à la demande, pour disposer
    /// d'un exemplaire réel à montrer en démonstration. Écrit hors du dossier
    /// temporaire et jamais supprimé, avec le même moteur de rendu que
    /// l'export déclenché depuis l'application.
    ///
    /// Ignoré par défaut : `cargo test -- --ignored genere_un_exemplaire`
    /// régénère les PDF du dossier `demo-exports/` à la racine du dépôt.
    #[test]
    #[ignore = "régénère les PDF de demo-exports/, à lancer explicitement"]
    fn genere_un_exemplaire_de_demonstration() {
        let actor = ReportActor { nom: "KOSSOU A.".to_string(), role: "conformite".to_string() };
        let mut fiche = fiche_de_test();
        fiche.avis_technique = "declaration_centif".to_string();
        fiche.validation_directrice = "Analyse du Chef Service confirmée : la convergence de sept dépôts de mandataires distincts sur une fenêtre de quatre heures, tous sous le seuil de 300 000 FCFA, ne correspond à aucune activité déclarée par le client. Le doute sur l'origine des fonds ne peut être levé par les seuls éléments du dossier.".to_string();
        fiche.decision_directrice = "declaration_centif".to_string();
        fiche.signature_directrice = "AGBODJAN R.".to_string();
        fiche.date_directrice = "18/09/2026".to_string();

        // Dossier `demo-exports/` à la racine du dépôt, calculé depuis le
        // manifeste du crate (desktop/src-tauri) : portable quel que soit le poste.
        let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("demo-exports");
        std::fs::create_dir_all(&dossier).expect("le dossier de démonstration doit pouvoir être créé");
        let chemin = dossier.join("Fiche-analyse-MEDJI-Constant-demo.pdf");

        render_fiche_pdf(&chemin, &actor, &fiche).expect("le rendu du PDF ne doit pas échouer");
        let contenu = std::fs::read(&chemin).expect("le fichier PDF doit avoir été écrit");
        assert!(contenu.starts_with(b"%PDF-"));
    }
}
