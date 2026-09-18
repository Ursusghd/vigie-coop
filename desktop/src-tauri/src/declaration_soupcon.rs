use chrono::Utc;
use printpdf::{BuiltinFont, IndirectFontRef, Mm, PdfDocument, PdfDocumentReference, PdfLayerReference};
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
        Mm(210.0),
        Mm(297.0),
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

    let mut c = DeclarationCursor::new(&doc, page, layer);

    c.write(&bold, 14.0, "CELLULE NATIONALE DE TRAITEMENT DES INFORMATIONS FINANCIERES");
    c.write(&font, 9.0, "A envoyer à : CENTIF-BENIN, Lot 40 C4 Zone Résidentielle ZONGO, 01 BP 8255 Cotonou");
    c.space(2.0);
    c.write(&bold, 16.0, "DECLARATION DE SOUPCON");
    c.write(&italic, 8.5, "Article 79 de la loi n°2018-17 du 25 juillet 2018 relative à la LBC/FT en République du Bénin");
    c.write(
        &font,
        8.0,
        &format!("Projet établi par {} ({}) le {}", actor.nom, actor.role, Utc::now().format("%d/%m/%Y à %H:%M")),
    );
    c.space(5.0);

    c.section(&bold, "Organisme déclarant");
    c.champ(&font, "Secteur d'activité", &d.organisme.secteur_activite);
    c.champ(&font, "Numéro IFU", &d.organisme.numero_ifu);
    c.champ(&font, "Libellé de l'organisme", &d.organisme.libelle_organisme);
    c.champ(&font, "Adresse complète", &d.organisme.adresse_complete);
    c.champ(&font, "BP", &d.organisme.bp);
    c.champ(&font, "Ville", &d.organisme.ville);
    c.champ(&font, "Téléphone", &d.organisme.telephone);
    c.champ(&font, "Email", &d.organisme.email);
    c.space(3.0);

    c.section(&bold, "Personne physique déclarante");
    c.champ(&font, "Nom", &d.declarant.nom);
    c.champ(&font, "Prénoms", &d.declarant.prenoms);
    c.champ(&font, "Fonction", &d.declarant.fonction);
    c.champ(&font, "Téléphone", &d.declarant.telephone);
    c.champ(&font, "Email", &d.declarant.email);
    c.space(3.0);

    c.section(&bold, "Informations générales");
    c.champ(&font, "Date de la déclaration", &d.informations_generales.date_declaration);
    c.champ(&font, "Référence interne", &d.informations_generales.reference_interne);
    c.write(
        &font,
        10.0,
        &format!(
            "Type : {}",
            if d.informations_generales.type_declaration == "complement" {
                format!("Complément à une déclaration antérieure (réf. {})", non_vide(&d.informations_generales.reference_anterieure))
            } else {
                "Nouvelle déclaration".to_string()
            }
        ),
    );
    c.write(
        &font,
        10.0,
        &format!(
            "Pièces complémentaires : {}",
            if d.informations_generales.pieces_complementaires { "Oui" } else { "Non" }
        ),
    );
    if d.informations_generales.pieces_complementaires {
        c.write_wrapped(&font, 10.0, &non_vide(&d.informations_generales.liste_pieces).to_string(), 108);
    }
    c.space(3.0);

    c.section(&bold, "Détails de l'opération suspecte");
    c.write(&font, 10.0, &format!("Statut de l'opération : {} le {}", libelle_statut(&d.details_operation.statut), non_vide(&d.details_operation.date_statut)));
    c.champ(&font, "Motif de la déclaration", &d.details_operation.motif_declaration);
    c.champ(&font, "Date ou période", &d.details_operation.date_periode);
    c.champ(&font, "Nature de l'opération", &d.details_operation.nature_operation);
    c.champ(&font, "Nombre d'opérations", &d.details_operation.nombre_operations);
    c.champ(&font, "Lieu", &d.details_operation.lieu);
    c.write(&font, 10.0, &format!("Montant : {}  Devise : {}", non_vide(&d.details_operation.montant), non_vide(&d.details_operation.devise)));
    if !d.details_operation.supports.is_empty() {
        c.write(&bold, 9.5, "Supports utilisés (type — référence — description)");
        for support in &d.details_operation.supports {
            if support.type_support.trim().is_empty() && support.reference.trim().is_empty() && support.description.trim().is_empty() {
                continue;
            }
            c.write_wrapped(
                &font,
                9.5,
                &format!("{} — {} — {}", non_vide(&support.type_support), non_vide(&support.reference), non_vide(&support.description)),
                112,
            );
        }
    }
    c.space(3.0);

    c.section(&bold, "Indices de soupçons de blanchiment de capitaux et de financement du terrorisme");
    for (coche, libelle) in indices_liste(&d.indices) {
        c.case(&font, coche, libelle);
    }
    if !d.indices.autres_motifs.trim().is_empty() {
        c.write_wrapped(&font, 10.0, &format!("Autres motifs : {}", d.indices.autres_motifs), 106);
    }
    c.space(3.0);

    c.section(&bold, "Identification de la personne physique");
    c.champ(&font, "Nom", &d.personne_physique.nom);
    c.champ(&font, "Prénoms", &d.personne_physique.prenoms);
    c.champ(&font, "Père", &d.personne_physique.pere);
    c.champ(&font, "Mère", &d.personne_physique.mere);
    c.champ(&font, "Date de naissance", &d.personne_physique.date_naissance);
    c.champ(&font, "Lieu de naissance", &d.personne_physique.lieu_naissance);
    c.champ(&font, "Nationalité", &d.personne_physique.nationalite);
    c.champ(&font, "Situation matrimoniale", &d.personne_physique.situation_matrimoniale);
    c.champ(&font, "Conjoint(e)", &d.personne_physique.conjoint);
    c.champ(&font, "Activité professionnelle", &d.personne_physique.activite_professionnelle);
    c.champ(&font, "Employeur", &d.personne_physique.employeur);
    c.write(
        &font,
        10.0,
        &format!(
            "Document d'identité : {} n° {}, valide du {} au {}, délivré par {}",
            non_vide(&d.personne_physique.document.type_document),
            non_vide(&d.personne_physique.document.numero),
            non_vide(&d.personne_physique.document.valide_du),
            non_vide(&d.personne_physique.document.valide_au),
            non_vide(&d.personne_physique.document.delivre_par),
        ),
    );
    c.champ(&font, "Adresse", &d.personne_physique.adresse);
    c.champ(&font, "BP", &d.personne_physique.bp);
    c.champ(&font, "Domicile", &d.personne_physique.domicile);
    c.write(
        &font,
        10.0,
        &format!(
            "Tél. {}  Fax {}  Mobile {}  Email {}",
            non_vide(&d.personne_physique.telephone),
            non_vide(&d.personne_physique.fax),
            non_vide(&d.personne_physique.mobile),
            non_vide(&d.personne_physique.email),
        ),
    );
    c.space(3.0);

    let morale_renseignee = !d.personne_morale.raison_sociale.trim().is_empty();
    if morale_renseignee {
        c.section(&bold, "Identification de la personne morale");
        c.champ(&font, "Raison sociale", &d.personne_morale.raison_sociale);
        c.champ(&font, "Sigle", &d.personne_morale.sigle);
        c.champ(&font, "Forme juridique", &d.personne_morale.forme_juridique);
        c.champ(&font, "N° Identifiant fiscal unique", &d.personne_morale.numero_ifu);
        c.champ(&font, "N° Registre de commerce", &d.personne_morale.registre_commerce);
        c.champ(&font, "Date d'inscription au registre", &d.personne_morale.date_inscription);
        c.champ(&font, "Secteur d'activité", &d.personne_morale.secteur_activite);
        c.champ(&font, "Adresse", &d.personne_morale.adresse);
        c.champ(&font, "BP", &d.personne_morale.bp);
        c.champ(&font, "Siège social", &d.personne_morale.siege_social);
        c.write(
            &font,
            10.0,
            &format!(
                "Tél. {}  Fax {}  Mobile {}  Email {}  Site web {}",
                non_vide(&d.personne_morale.telephone),
                non_vide(&d.personne_morale.fax),
                non_vide(&d.personne_morale.mobile),
                non_vide(&d.personne_morale.email),
                non_vide(&d.personne_morale.site_web),
            ),
        );
        c.space(2.0);

        c.write(&bold, 11.0, "Dirigeant déclaré");
        c.champ(&font, "Nom", &d.dirigeant.nom);
        c.champ(&font, "Prénoms", &d.dirigeant.prenoms);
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
        c.write(
            &font,
            10.0,
            &format!(
                "Document d'identité : {} n° {}, valide du {} au {}, délivré par {}",
                non_vide(&d.dirigeant.document.type_document),
                non_vide(&d.dirigeant.document.numero),
                non_vide(&d.dirigeant.document.valide_du),
                non_vide(&d.dirigeant.document.valide_au),
                non_vide(&d.dirigeant.document.delivre_par),
            ),
        );
        c.space(3.0);
    }

    c.section(&bold, "Relations d'affaires");
    c.write_wrapped(&font, 10.0, &format!("Éléments clés de la relation : {}", non_vide(&d.relations.elements_cles)), 106);
    c.write(&font, 10.0, &format!("Type de client : {}", libelle_type_client(&d.relations.type_client)));
    c.champ(&font, "Date d'entrée en relation", &d.relations.date_entree_relation);
    c.champ(&font, "Date d'arrêt de la relation", &d.relations.date_arret_relation);
    c.space(3.0);

    c.section(&bold, "Personnes impliquées");
    c.write(
        &font,
        10.0,
        &format!(
            "Personnes physiques concernées : {} ({})   Personnes morales concernées : {} ({})",
            if d.personnes_impliquees.personnes_physiques_concernees { "Oui" } else { "Non" },
            non_vide(&d.personnes_impliquees.nombre_physiques),
            if d.personnes_impliquees.personnes_morales_concernees { "Oui" } else { "Non" },
            non_vide(&d.personnes_impliquees.nombre_morales),
        ),
    );
    if !d.personnes_impliquees.comptes.is_empty() {
        c.write(&bold, 9.5, "Comptes (type — intitulé — numéro)");
        for compte in &d.personnes_impliquees.comptes {
            if compte.type_compte.trim().is_empty() && compte.intitule.trim().is_empty() && compte.numero_compte.trim().is_empty() {
                continue;
            }
            c.write_wrapped(
                &font,
                9.5,
                &format!("{} — {} — {}", non_vide(&compte.type_compte), non_vide(&compte.intitule), non_vide(&compte.numero_compte)),
                112,
            );
        }
    }
    c.write_wrapped(&font, 10.0, &format!("Liens existants entre les personnes impliquées : {}", non_vide(&d.personnes_impliquees.liens_existants)), 106);
    c.write_wrapped(&font, 10.0, &format!("Autres informations : {}", non_vide(&d.personnes_impliquees.autres_informations)), 106);
    c.space(3.0);

    c.section(&bold, "Description / Analyse");
    c.write(&italic, 8.5, "Décrire tous les éléments permettant d'identifier clairement le soupçon qui motive la déclaration.");
    c.write_wrapped(&font, 10.0, &non_vide(&d.description_analyse).to_string(), 108);
    c.space(4.0);

    c.write(&bold, 10.0, &format!("Fait à {}, le {}", non_vide(&d.fait_a), non_vide(&d.date_signature)));
    c.write(&font, 10.0, "Signature du déclarant : ______________________________");

    c.space(6.0);
    c.write_wrapped(
        &italic,
        8.0,
        "Article 82, alinéa 1 et 2 de la loi 2018-17 : cette déclaration est confidentielle et ne peut être communiquée au propriétaire des sommes ou à l'auteur des opérations.",
        128,
    );
    c.write(&font, 8.0, &format!("Alerte source : {}  ·  Identifiant export : {}", d.alerte_id, Uuid::new_v4()));

    doc.save(&mut BufWriter::new(
        File::create(path).map_err(|error| format!("Impossible d'écrire le PDF : {error}"))?,
    ))
    .map_err(|error| format!("Impossible de finaliser le PDF : {error}"))?;

    Ok(())
}

fn libelle_statut(statut: &str) -> &'static str {
    match statut {
        "executee" => "Exécutée(s)",
        "a_executer" => "À exécuter",
        "annulee" => "Annulée(s) par le client",
        "refusee" => "Refusée(s) par l'organisme déclarant",
        _ => "Non renseigné",
    }
}

fn libelle_type_client(type_client: &str) -> &'static str {
    match type_client {
        "occasionnel" => "Occasionnel",
        "habituel" => "Habituel",
        "connu" => "Connu du déclarant",
        "termine" => "Relation client terminée",
        _ => "Non renseigné",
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

/// Même curseur que celui de `fiche_analyse.rs`, dupliqué à dessein : chaque
/// module d'export reste indépendant, remplaçable sans toucher aux autres.
struct DeclarationCursor<'a> {
    doc: &'a PdfDocumentReference,
    layer: PdfLayerReference,
    y: f64,
    page_height: f64,
    margin_left: f64,
    margin_bottom: f64,
}

impl<'a> DeclarationCursor<'a> {
    fn new(doc: &'a PdfDocumentReference, page: printpdf::PdfPageIndex, layer: printpdf::PdfLayerIndex) -> Self {
        Self {
            doc,
            layer: doc.get_page(page).get_layer(layer),
            y: 279.0,
            page_height: 297.0,
            margin_left: 18.0,
            margin_bottom: 18.0,
        }
    }

    fn nouvelle_page_si_necessaire(&mut self, hauteur_ligne: f64) {
        if self.y - hauteur_ligne < self.margin_bottom {
            let (page, layer) = self.doc.add_page(Mm(210.0), Mm(297.0), "Déclaration (suite)");
            self.layer = self.doc.get_page(page).get_layer(layer);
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

    fn champ(&mut self, font: &IndirectFontRef, label: &str, valeur: &str) {
        self.write(font, 10.0, &format!("{label} : {}", non_vide(valeur)));
    }

    fn case(&mut self, font: &IndirectFontRef, cochee: bool, libelle: &str) {
        let marque = if cochee { "[x]" } else { "[ ]" };
        self.write_wrapped(font, 9.5, &format!("{marque} {libelle}"), 112);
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
