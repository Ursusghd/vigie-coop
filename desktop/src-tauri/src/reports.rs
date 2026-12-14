use chrono::Utc;
use printpdf::{BuiltinFont, Mm, PdfDocument};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportActor {
    pub nom: String,
    pub role: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertTransactionReport {
    pub id: String,
    pub date_heure: String,
    pub compte: String,
    pub operation: String,
    pub operant: String,
    pub destination: String,
    pub montant: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertReportInput {
    pub alerte_id: String,
    pub client: String,
    pub categorie: String,
    pub gravite: String,
    pub declenchee_le: String,
    pub statut: String,
    pub explication: String,
    pub motifs: Vec<String>,
    pub fondement: String,
    pub comptes: Vec<String>,
    pub transactions: Vec<AlertTransactionReport>,
    pub total_transactions: String,
    pub note_interne: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertReportExport {
    pub path: String,
    pub file_name: String,
}

pub fn export_alert_report_pdf(
    app: &AppHandle,
    actor: &ReportActor,
    report: &AlertReportInput,
) -> Result<AlertReportExport, String> {
    if actor.role != "conformite" {
        return Err("Export réservé aux agents de conformité".to_string());
    }

    let reports_dir = reports_directory(app)?;
    std::fs::create_dir_all(&reports_dir)
        .map_err(|error| format!("Impossible de créer le dossier rapports : {error}"))?;
    let file_name = format!(
        "rapport-alerte-{}-{}.pdf",
        safe_file_segment(&report.alerte_id),
        Utc::now().format("%Y%m%d-%H%M%S")
    );
    let path = reports_dir.join(&file_name);

    render_alert_pdf(&path, actor, report)?;

    Ok(AlertReportExport {
        path: path.to_string_lossy().to_string(),
        file_name,
    })
}

// --- Rapport d'activité des agences (superadmin) -----------------------------

#[derive(Debug, Deserialize)]
pub struct SectionRapport {
    pub titre: String,
    pub lignes: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RapportActivite {
    pub titre: String,
    pub sous_titre: String,
    pub sections: Vec<SectionRapport>,
}

/// Le contenu est mis en forme par l'écran (chiffres déjà lus dans la base
/// centrale) ; ici, seulement la mise en page PDF.
/// Nom proposé dans la fenêtre « Enregistrer sous ».
pub fn nom_rapport_activite() -> String {
    format!("rapport-activite-{}.pdf", Utc::now().format("%Y%m%d-%H%M%S"))
}

/// Écrit le rapport d'activité à l'endroit choisi par le superadmin.
pub fn export_rapport_activite_pdf(chemin: &Path, auteur: &str, rapport: &RapportActivite) -> Result<AlertReportExport, String> {
    let mut path = chemin.to_path_buf();
    if path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() != Some("pdf") {
        path.set_extension("pdf");
    }
    render_rapport_activite(&path, auteur, rapport)?;
    let file_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Ok(AlertReportExport { path: path.to_string_lossy().to_string(), file_name })
}

fn render_rapport_activite(path: &Path, auteur: &str, rapport: &RapportActivite) -> Result<(), String> {
    let (doc, page, layer) = PdfDocument::new(rapport.titre.clone(), Mm(210.0), Mm(297.0), "Rapport");
    let font = doc.add_builtin_font(BuiltinFont::Helvetica).map_err(|error| format!("Police PDF indisponible : {error}"))?;
    let bold = doc.add_builtin_font(BuiltinFont::HelveticaBold).map_err(|error| format!("Police PDF indisponible : {error}"))?;
    let mut cursor = PdfCursor::new(&doc, page, layer);
    cursor.write(&bold, 16.0, &rapport.titre);
    cursor.write_wrapped(&font, 10.0, &rapport.sous_titre, 95);
    cursor.write(&font, 9.0, &format!("Généré le {} par {auteur}", Utc::now().format("%d/%m/%Y %H:%M")));
    cursor.space(4.0);
    for section in &rapport.sections {
        cursor.section(&bold, &section.titre);
        cursor.space(1.0);
        for ligne in &section.lignes {
            cursor.write_wrapped(&font, 9.5, ligne, 100);
            cursor.space(0.8);
        }
    }
    apposer_mention(&cursor.calques, &font, auteur);
    let file = File::create(path).map_err(|error| format!("Impossible de créer le PDF : {error}"))?;
    doc.save(&mut BufWriter::new(file)).map_err(|error| format!("Impossible d'écrire le PDF : {error}"))
}

pub(crate) fn reports_directory(app: &AppHandle) -> Result<PathBuf, String> {
    dossier_exports(app, "Rapports alertes")
}

/// Dossier des documents exportés : celui, privé, des données de
/// l'application, et non « Documents », souvent synchronisé vers un nuage
/// (OneDrive) ou partagé. Une déclaration de soupçon ne doit pas quitter le
/// poste sans décision de l'agent (art. 25 : interdiction de divulgation).
pub(crate) fn dossier_exports(app: &AppHandle, sous_dossier: &str) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Répertoire local indisponible : {error}"))?;
    let dossier = base.join("Exports").join(sous_dossier);
    std::fs::create_dir_all(&dossier).map_err(|error| format!("Impossible de créer le dossier d'export : {error}"))?;
    Ok(dossier)
}

/// Pied de page de chaque page d'un document de conformité : mention de
/// confidentialité, auteur et date d'édition, numéro de page. Un document
/// imprimé ou transféré garde ainsi la trace de qui l'a produit.
pub(crate) fn apposer_mention(calques: &[printpdf::PdfLayerReference], font: &printpdf::IndirectFontRef, agent: &str) {
    let total = calques.len();
    let quand = Utc::now().format("%d/%m/%Y %H:%M");
    for (i, calque) in calques.iter().enumerate() {
        let texte = format!(
            "CONFIDENTIEL - art. 25 loi 2024-01 : ne pas communiquer au client ni a un tiers - edite par {} le {} - page {}/{}",
            clean_pdf_text(agent),
            quand,
            i + 1,
            total
        );
        calque.use_text(texte, 6.5, Mm(18.0), Mm(7.0), font);
    }
}

fn render_alert_pdf(
    path: &Path,
    actor: &ReportActor,
    report: &AlertReportInput,
) -> Result<(), String> {
    let (doc, page, layer) = PdfDocument::new(
        format!("Rapport {}", report.alerte_id),
        Mm(210.0),
        Mm(297.0),
        "Rapport",
    );
    let font = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|error| format!("Police PDF indisponible : {error}"))?;
    let bold = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(|error| format!("Police PDF indisponible : {error}"))?;
    let mut cursor = PdfCursor::new(&doc, page, layer);

    cursor.write(&bold, 17.0, "Rapport d'alerte - Vigie Coop");
    cursor.write(
        &font,
        9.5,
        &format!(
            "Généré localement le {} par {}",
            Utc::now().format("%d/%m/%Y %H:%M"),
            actor.nom
        ),
    );
    cursor.space(6.0);

    cursor.section(&bold, "Synthèse du cas");
    for line in [
        format!("Alerte : {}", report.alerte_id),
        format!("Client : {}", report.client),
        format!("Catégorie : {}", report.categorie),
        format!("Gravité : {}", report.gravite),
        format!("Déclenchée le : {}", report.declenchee_le),
        format!("Statut : {}", report.statut),
        format!(
            "Comptes concernés : {}",
            empty_dash(report.comptes.join(", "))
        ),
    ] {
        cursor.write_wrapped(&font, 10.0, &line, 96);
    }
    cursor.space(4.0);

    cursor.section(&bold, "Explication");
    cursor.write_wrapped(&font, 10.0, &report.explication, 108);
    cursor.space(4.0);

    cursor.section(&bold, "Signaux retenus");
    if report.motifs.is_empty() {
        cursor.write(&font, 10.0, "Aucun signal détaillé disponible.");
    } else {
        for (index, motif) in report.motifs.iter().enumerate() {
            cursor.write_wrapped(&font, 10.0, &format!("{}. {}", index + 1, motif), 106);
        }
    }
    cursor.space(4.0);

    cursor.section(&bold, "Transactions pertinentes");
    cursor.write(
        &font,
        10.0,
        &format!(
            "Total des opérations listées : {}",
            report.total_transactions
        ),
    );
    if report.transactions.is_empty() {
        cursor.write(&font, 10.0, "Aucune transaction jointe au rapport.");
    } else {
        for transaction in &report.transactions {
            cursor.write_wrapped(
                &font,
                9.2,
                &format!(
                    "{} | {} | {} | {} -> {} | {} | {}",
                    transaction.id,
                    transaction.date_heure,
                    transaction.compte,
                    transaction.operant,
                    transaction.destination,
                    transaction.operation,
                    transaction.montant
                ),
                118,
            );
        }
    }
    cursor.space(4.0);

    cursor.section(&bold, "Base d'analyse");
    cursor.write_wrapped(&font, 9.5, &report.fondement, 112);
    cursor.write_wrapped(
        &font,
        9.5,
        "Une alerte constitue un signal à analyser. Elle ne démontre pas, à elle seule, une activité illicite.",
        112,
    );

    if let Some(note) = report
        .note_interne
        .as_deref()
        .filter(|note| !note.trim().is_empty())
    {
        cursor.space(4.0);
        cursor.section(&bold, "Note interne");
        cursor.write_wrapped(&font, 9.5, note, 112);
    }

    cursor.space(5.0);
    cursor.write(&font, 8.5, &format!("Identifiant export : {}", Uuid::new_v4()));
    apposer_mention(&cursor.calques, &font, &actor.nom);

    doc.save(&mut BufWriter::new(File::create(path).map_err(
        |error| format!("Impossible d'écrire le PDF : {error}"),
    )?))
    .map_err(|error| format!("Impossible de finaliser le PDF : {error}"))?;

    Ok(())
}

/// Crée une vraie page supplémentaire quand le contenu dépasse la première,
/// au lieu de réécrire par-dessus le haut de la page 1 : un rapport dont les
/// transactions ou les signaux sont nombreux dépasse couramment une page.
struct PdfCursor<'a> {
    doc: &'a printpdf::PdfDocumentReference,
    layer: printpdf::PdfLayerReference,
    /// Toutes les pages, pour le pied de page (`apposer_mention`).
    calques: Vec<printpdf::PdfLayerReference>,
    y: f64,
    page_height: f64,
    margin_left: f64,
    margin_bottom: f64,
}

impl<'a> PdfCursor<'a> {
    fn new(
        doc: &'a printpdf::PdfDocumentReference,
        page: printpdf::PdfPageIndex,
        layer: printpdf::PdfLayerIndex,
    ) -> Self {
        let premier = doc.get_page(page).get_layer(layer);
        Self {
            doc,
            calques: vec![premier.clone()],
            layer: premier,
            y: 278.0,
            page_height: 297.0,
            margin_left: 18.0,
            margin_bottom: 18.0,
        }
    }

    fn nouvelle_page_si_necessaire(&mut self, hauteur_ligne: f64) {
        if self.y - hauteur_ligne < self.margin_bottom {
            let (page, layer) = self.doc.add_page(Mm(210.0), Mm(297.0), "Rapport (suite)");
            self.layer = self.doc.get_page(page).get_layer(layer);
            self.calques.push(self.layer.clone());
            self.y = self.page_height - 18.0;
        }
    }

    fn write(&mut self, font: &printpdf::IndirectFontRef, size: f32, text: &str) {
        let hauteur = f64::from(size) * 0.47;
        self.nouvelle_page_si_necessaire(hauteur);
        self.layer.use_text(
            clean_pdf_text(text),
            size,
            Mm(self.margin_left as f32),
            Mm(self.y as f32),
            font,
        );
        self.y -= hauteur;
    }

    fn write_wrapped(&mut self, font: &printpdf::IndirectFontRef, size: f32, text: &str, max_chars: usize) {
        for line in wrap_text(text, max_chars) {
            self.write(font, size, &line);
        }
    }

    fn section(&mut self, font: &printpdf::IndirectFontRef, title: &str) {
        self.space(3.5);
        self.write(font, 12.0, title);
    }

    fn space(&mut self, value: f64) {
        self.y -= value;
    }
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.len() + word.len() + 1 > max_chars && !current.is_empty() {
            lines.push(current);
            current = String::new();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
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
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>()
}

fn empty_dash(value: String) -> String {
    if value.trim().is_empty() {
        "-".to_string()
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produit_un_fichier_pdf_valide() {
        let actor = ReportActor { nom: "KOSSOU A.".to_string(), role: "conformite".to_string() };
        let report = AlertReportInput {
            alerte_id: "al-011".to_string(),
            client: "MEDJI Constant".to_string(),
            categorie: "compte mule".to_string(),
            gravite: "critique".to_string(),
            declenchee_le: "18/09/2026 à 12:20".to_string(),
            statut: "nouvelle".to_string(),
            explication: "Sept dépôts de mandataires distincts en moins de 4 heures.".to_string(),
            motifs: vec!["Sept dépôts de mandataires distincts en moins de 4 heures".to_string()],
            fondement: "Fractionnement de versements sous les seuils.".to_string(),
            comptes: vec!["CP-10245".to_string()],
            transactions: vec![AlertTransactionReport {
                id: "tx-30".to_string(),
                date_heure: "15/09 09:12".to_string(),
                compte: "CP-10245".to_string(),
                operation: "Dépôt espèces".to_string(),
                operant: "Titulaire".to_string(),
                destination: "Guichet".to_string(),
                montant: "3 100 000 FCFA".to_string(),
            }],
            total_transactions: "3 100 000 FCFA".to_string(),
            note_interne: None,
        };
        let chemin = std::env::temp_dir().join(format!("vigie-coop-test-rapport-{}.pdf", Uuid::new_v4()));

        render_alert_pdf(&chemin, &actor, &report).expect("le rendu du PDF ne doit pas échouer");

        let contenu = std::fs::read(&chemin).expect("le fichier PDF doit avoir été écrit");
        assert!(contenu.len() > 200, "le PDF généré ne doit pas être vide ou tronqué");
        assert!(contenu.starts_with(b"%PDF-"), "le fichier doit commencer par l'en-tête PDF standard");

        std::fs::remove_file(&chemin).ok();
    }
}
