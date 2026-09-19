use serde::Serialize;

// Lecture de la liste récapitulative des sanctions du Conseil de sécurité
// des Nations unies, publiée en XML à l'adresse
// https://scsanctions.un.org/resources/xml/en/consolidated.xml
//
// Ce module ne fait que traduire le XML officiel vers la forme attendue par
// `identity.rs` : il ne décide rien, n'écrit rien en base, et ne modifie
// aucun libellé de fond (le motif reste le texte de l'ONU). Le criblage
// lui-même est inchangé : il travaille sur la table `watchlist_entries`,
// quelle que soit la façon dont elle a été remplie.
//
// Les noms des personnes sont éclatés par l'ONU en quatre champs
// (FIRST_NAME à FOURTH_NAME) qui ne correspondent pas à « prénom / nom » :
// ce sont les composants du nom dans l'ordre de translittération. On les
// recolle donc dans l'ordre, sans les interpréter, et c'est la normalisation
// phonétique d'`identity.rs` qui se charge ensuite de comparer sans dépendre
// de cet ordre.

/// Source telle qu'elle apparaît à l'agent dans l'état des référentiels.
pub const SOURCE_ONU: &str = "Liste récapitulative du Conseil de sécurité de l'ONU";

/// Adresse de publication du fichier officiel, conservée avec la source pour
/// que l'agent sache d'où vient ce qu'il crible.
pub const URL_SOURCE_ONU: &str = "https://scsanctions.un.org/resources/xml/en/consolidated.xml";

/// Une entrée prête à être insérée dans `watchlist_entries`.
#[derive(Debug, Clone)]
pub struct EntreeWatchlist {
    pub id: String,
    pub type_entite: &'static str,
    pub reference_externe: String,
    pub regime: String,
    pub nom_complet: String,
    pub alias: Option<String>,
    pub qualite_alias: Option<String>,
    pub type_date_naissance: Option<String>,
    pub date_naissance: Option<String>,
    pub annee_naissance: Option<i64>,
    pub annee_naissance_debut: Option<i64>,
    pub annee_naissance_fin: Option<i64>,
    pub lieu_naissance: Option<String>,
    pub nationalite: Option<String>,
    pub identifiants_json: String,
    pub adresses_json: String,
    pub motif: String,
    pub liste_le: Option<String>,
}

/// Résultat de la lecture du fichier officiel.
#[derive(Debug)]
pub struct ListeOnu {
    /// Version affichée à l'agent, dérivée de la date de génération du
    /// fichier par l'ONU : c'est elle qui sert à juger de la fraîcheur.
    pub version: String,
    /// Date de génération brute, telle que l'ONU l'écrit.
    pub genere_le: String,
    pub entrees: Vec<EntreeWatchlist>,
}

/// Compte rendu d'import, rendu à l'écran de filtrage.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatImportOnu {
    pub version: String,
    pub genere_le: String,
    pub personnes: usize,
    pub entites: usize,
    pub noms_indexes: usize,
}

fn texte(noeud: roxmltree::Node<'_, '_>, balise: &str) -> Option<String> {
    noeud
        .children()
        .find(|enfant| enfant.has_tag_name(balise))
        .and_then(|enfant| enfant.text())
        .map(str::trim)
        .filter(|valeur| !valeur.is_empty())
        .map(str::to_string)
}

fn valeurs(noeud: roxmltree::Node<'_, '_>, balise: &str) -> Vec<String> {
    noeud
        .children()
        .filter(|enfant| enfant.has_tag_name(balise))
        .filter_map(|enfant| texte(enfant, "VALUE"))
        .collect()
}

fn joindre(morceaux: &[Option<String>], separateur: &str) -> Option<String> {
    let assemble = morceaux
        .iter()
        .filter_map(|morceau| morceau.as_deref())
        .collect::<Vec<_>>()
        .join(separateur);
    if assemble.trim().is_empty() {
        None
    } else {
        Some(assemble)
    }
}

/// Nom complet d'une personne : les quatre champs de l'ONU recollés dans
/// l'ordre, sans tenter de deviner lequel est le patronyme.
fn nom_personne(noeud: roxmltree::Node<'_, '_>) -> String {
    joindre(
        &[
            texte(noeud, "FIRST_NAME"),
            texte(noeud, "SECOND_NAME"),
            texte(noeud, "THIRD_NAME"),
            texte(noeud, "FOURTH_NAME"),
        ],
        " ",
    )
    .unwrap_or_default()
}

/// Alias d'une entrée, avec leur qualité telle que l'ONU la déclare
/// (« Good » ou « Low »). La qualité n'est conservée que si elle est la même
/// pour tous les alias : le schéma n'en garde qu'une par entrée, et il vaut
/// mieux ne rien affirmer que d'étendre à tous la qualité du premier.
fn alias(noeud: roxmltree::Node<'_, '_>, balise: &str) -> (Option<String>, Option<String>) {
    let mut noms = Vec::new();
    let mut qualites = Vec::new();
    for entree in noeud.children().filter(|e| e.has_tag_name(balise)) {
        if let Some(nom) = texte(entree, "ALIAS_NAME") {
            // Un même champ contient parfois plusieurs graphies séparées par
            // un point-virgule : le séparateur est aussi celui qu'attend
            // l'index de noms, on le laisse tel quel.
            noms.push(nom);
            qualites.push(texte(entree, "QUALITY").unwrap_or_default());
        }
    }
    if noms.is_empty() {
        return (None, None);
    }
    let qualite = if qualites.iter().all(|q| q == &qualites[0]) && !qualites[0].is_empty() {
        Some(qualites[0].clone())
    } else {
        None
    };
    (Some(noms.join(";")), qualite)
}

fn date_naissance(noeud: roxmltree::Node<'_, '_>) -> (Option<String>, Option<String>, Option<i64>, Option<i64>, Option<i64>) {
    let Some(bloc) = noeud
        .children()
        .find(|enfant| enfant.has_tag_name("INDIVIDUAL_DATE_OF_BIRTH"))
    else {
        return (None, None, None, None, None);
    };
    let entier = |balise: &str| texte(bloc, balise).and_then(|v| v.parse::<i64>().ok());
    (
        texte(bloc, "TYPE_OF_DATE"),
        texte(bloc, "DATE"),
        entier("YEAR"),
        entier("FROM_YEAR"),
        entier("TO_YEAR"),
    )
}

fn lieu_naissance(noeud: roxmltree::Node<'_, '_>) -> Option<String> {
    let bloc = noeud
        .children()
        .find(|enfant| enfant.has_tag_name("INDIVIDUAL_PLACE_OF_BIRTH"))?;
    joindre(
        &[
            texte(bloc, "CITY"),
            texte(bloc, "STATE_PROVINCE"),
            texte(bloc, "COUNTRY"),
        ],
        ", ",
    )
}

fn adresses_json(noeud: roxmltree::Node<'_, '_>, balise: &str) -> String {
    let adresses: Vec<serde_json::Value> = noeud
        .children()
        .filter(|enfant| enfant.has_tag_name(balise))
        .filter_map(|bloc| {
            let ligne = joindre(
                &[
                    texte(bloc, "STREET"),
                    texte(bloc, "CITY"),
                    texte(bloc, "STATE_PROVINCE"),
                    texte(bloc, "ZIP_CODE"),
                    texte(bloc, "COUNTRY"),
                ],
                ", ",
            )?;
            Some(serde_json::json!({
                "adresse": ligne,
                "note": texte(bloc, "NOTE"),
            }))
        })
        .collect();
    serde_json::to_string(&adresses).unwrap_or_else(|_| "[]".to_string())
}

fn identifiants_json(noeud: roxmltree::Node<'_, '_>) -> String {
    let documents: Vec<serde_json::Value> = noeud
        .children()
        .filter(|enfant| enfant.has_tag_name("INDIVIDUAL_DOCUMENT"))
        .filter_map(|bloc| {
            let numero = texte(bloc, "NUMBER")?;
            Some(serde_json::json!({
                "type": texte(bloc, "TYPE_OF_DOCUMENT"),
                "numero": numero,
                "paysEmission": texte(bloc, "ISSUING_COUNTRY"),
                "paysDelivrance": texte(bloc, "COUNTRY_OF_ISSUE"),
                "note": texte(bloc, "NOTE"),
            }))
        })
        .collect();
    serde_json::to_string(&documents).unwrap_or_else(|_| "[]".to_string())
}

/// Motif affiché à l'agent. L'ONU fournit un exposé des motifs (COMMENTS1) ;
/// à défaut, on se rabat sur le régime de sanctions et la référence, pour
/// qu'aucune entrée ne se présente sans justification à l'écran.
fn motif(noeud: roxmltree::Node<'_, '_>, regime: &str, reference: &str) -> String {
    texte(noeud, "COMMENTS1").unwrap_or_else(|| {
        format!("Inscrit au régime de sanctions {regime} des Nations unies (référence {reference})")
    })
}

/// Lit le fichier officiel. Échoue plutôt que de rendre une liste partielle :
/// un criblage réalisé sur un référentiel tronqué serait pire qu'un import
/// refusé, puisque rien ne le signalerait à l'agent.
pub fn analyser(xml: &str) -> Result<ListeOnu, String> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|erreur| format!("Fichier XML illisible : {erreur}"))?;
    let racine = document.root_element();
    if !racine.has_tag_name("CONSOLIDATED_LIST") {
        return Err(
            "Ce fichier n'est pas la liste récapitulative de l'ONU (racine CONSOLIDATED_LIST attendue)."
                .to_string(),
        );
    }

    let genere_le = racine
        .attribute("dateGenerated")
        .unwrap_or_default()
        .to_string();
    let version = format!(
        "ONU-{}",
        genere_le.split('T').next().unwrap_or("date inconnue")
    );

    let mut entrees = Vec::new();

    for individu in racine
        .children()
        .filter(|e| e.has_tag_name("INDIVIDUALS"))
        .flat_map(|section| section.children())
        .filter(|e| e.has_tag_name("INDIVIDUAL"))
    {
        let nom_complet = nom_personne(individu);
        if nom_complet.is_empty() {
            continue;
        }
        let identifiant = texte(individu, "DATAID").unwrap_or_default();
        let reference = texte(individu, "REFERENCE_NUMBER").unwrap_or_default();
        let regime = texte(individu, "UN_LIST_TYPE").unwrap_or_default();
        let (alias, qualite_alias) = alias(individu, "INDIVIDUAL_ALIAS");
        let (type_date, date, annee, annee_debut, annee_fin) = date_naissance(individu);
        let nationalites = valeurs(individu, "NATIONALITY");

        entrees.push(EntreeWatchlist {
            id: format!("onu-{identifiant}"),
            type_entite: "personne",
            motif: motif(individu, &regime, &reference),
            reference_externe: reference,
            regime,
            nom_complet,
            alias,
            qualite_alias,
            type_date_naissance: type_date,
            date_naissance: date,
            annee_naissance: annee,
            annee_naissance_debut: annee_debut,
            annee_naissance_fin: annee_fin,
            lieu_naissance: lieu_naissance(individu),
            nationalite: if nationalites.is_empty() {
                None
            } else {
                Some(nationalites.join(", "))
            },
            identifiants_json: identifiants_json(individu),
            adresses_json: adresses_json(individu, "INDIVIDUAL_ADDRESS"),
            liste_le: texte(individu, "LISTED_ON"),
        });
    }

    for entite in racine
        .children()
        .filter(|e| e.has_tag_name("ENTITIES"))
        .flat_map(|section| section.children())
        .filter(|e| e.has_tag_name("ENTITY"))
    {
        let Some(nom_complet) = texte(entite, "FIRST_NAME") else {
            continue;
        };
        let identifiant = texte(entite, "DATAID").unwrap_or_default();
        let reference = texte(entite, "REFERENCE_NUMBER").unwrap_or_default();
        let regime = texte(entite, "UN_LIST_TYPE").unwrap_or_default();
        let (alias, qualite_alias) = alias(entite, "ENTITY_ALIAS");

        entrees.push(EntreeWatchlist {
            id: format!("onu-{identifiant}"),
            type_entite: "personne_morale",
            motif: motif(entite, &regime, &reference),
            reference_externe: reference,
            regime,
            nom_complet,
            alias,
            qualite_alias,
            type_date_naissance: None,
            date_naissance: None,
            annee_naissance: None,
            annee_naissance_debut: None,
            annee_naissance_fin: None,
            lieu_naissance: None,
            nationalite: None,
            identifiants_json: "[]".to_string(),
            adresses_json: adresses_json(entite, "ENTITY_ADDRESS"),
            liste_le: texte(entite, "LISTED_ON"),
        });
    }

    if entrees.is_empty() {
        return Err("Aucune entrée trouvée dans ce fichier.".to_string());
    }

    Ok(ListeOnu {
        version,
        genere_le,
        entrees,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTRAIT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<CONSOLIDATED_LIST dateGenerated="2026-09-18T23:00:04.802Z">
  <INDIVIDUALS>
    <INDIVIDUAL>
      <DATAID>6907993</DATAID>
      <FIRST_NAME>ERIC</FIRST_NAME>
      <SECOND_NAME>BADEGE</SECOND_NAME>
      <UN_LIST_TYPE>DRC</UN_LIST_TYPE>
      <REFERENCE_NUMBER>CDi.001</REFERENCE_NUMBER>
      <LISTED_ON>2012-12-31</LISTED_ON>
      <COMMENTS1>Motif officiel de l'inscription.</COMMENTS1>
      <NATIONALITY><VALUE>Democratic Republic of the Congo</VALUE></NATIONALITY>
      <INDIVIDUAL_ALIAS><QUALITY>Good</QUALITY><ALIAS_NAME>Eric Badege Muhindo</ALIAS_NAME></INDIVIDUAL_ALIAS>
      <INDIVIDUAL_ALIAS><QUALITY>Good</QUALITY><ALIAS_NAME>Badege Eric</ALIAS_NAME></INDIVIDUAL_ALIAS>
      <INDIVIDUAL_DATE_OF_BIRTH><TYPE_OF_DATE>EXACT</TYPE_OF_DATE><YEAR>1971</YEAR></INDIVIDUAL_DATE_OF_BIRTH>
      <INDIVIDUAL_PLACE_OF_BIRTH><CITY>Goma</CITY><COUNTRY>DRC</COUNTRY></INDIVIDUAL_PLACE_OF_BIRTH>
      <INDIVIDUAL_DOCUMENT><TYPE_OF_DOCUMENT>Passport</TYPE_OF_DOCUMENT><NUMBER>AB1234</NUMBER></INDIVIDUAL_DOCUMENT>
      <INDIVIDUAL_ADDRESS><COUNTRY>Rwanda</COUNTRY><NOTE>as of early 2016</NOTE></INDIVIDUAL_ADDRESS>
    </INDIVIDUAL>
    <INDIVIDUAL>
      <DATAID>6908000</DATAID>
      <FIRST_NAME>SANS</FIRST_NAME>
      <SECOND_NAME>MOTIF</SECOND_NAME>
      <UN_LIST_TYPE>Taliban</UN_LIST_TYPE>
      <REFERENCE_NUMBER>TAi.999</REFERENCE_NUMBER>
      <INDIVIDUAL_DATE_OF_BIRTH><TYPE_OF_DATE>BETWEEN</TYPE_OF_DATE><FROM_YEAR>1960</FROM_YEAR><TO_YEAR>1965</TO_YEAR></INDIVIDUAL_DATE_OF_BIRTH>
      <INDIVIDUAL_ALIAS><QUALITY>Good</QUALITY><ALIAS_NAME>Premier</ALIAS_NAME></INDIVIDUAL_ALIAS>
      <INDIVIDUAL_ALIAS><QUALITY>Low</QUALITY><ALIAS_NAME>Second</ALIAS_NAME></INDIVIDUAL_ALIAS>
    </INDIVIDUAL>
  </INDIVIDUALS>
  <ENTITIES>
    <ENTITY>
      <DATAID>6908500</DATAID>
      <FIRST_NAME>SOCIETE EXEMPLE</FIRST_NAME>
      <UN_LIST_TYPE>Al-Qaida</UN_LIST_TYPE>
      <REFERENCE_NUMBER>QDe.001</REFERENCE_NUMBER>
      <LISTED_ON>2001-10-06</LISTED_ON>
      <COMMENTS1>Entité inscrite.</COMMENTS1>
      <ENTITY_ALIAS><QUALITY>Good</QUALITY><ALIAS_NAME>Exemple SARL</ALIAS_NAME></ENTITY_ALIAS>
      <ENTITY_ADDRESS><CITY>Peshawar</CITY><COUNTRY>Pakistan</COUNTRY></ENTITY_ADDRESS>
    </ENTITY>
  </ENTITIES>
</CONSOLIDATED_LIST>"#;

    #[test]
    fn lit_personnes_et_entites_de_la_liste_officielle() {
        let liste = analyser(EXTRAIT).expect("extrait valide");
        assert_eq!(liste.version, "ONU-2026-09-18");
        assert_eq!(liste.entrees.len(), 3);

        let badege = &liste.entrees[0];
        assert_eq!(badege.id, "onu-6907993");
        assert_eq!(badege.type_entite, "personne");
        // Les quatre champs de nom sont recollés dans l'ordre, sans être
        // réinterprétés en prénom/nom.
        assert_eq!(badege.nom_complet, "ERIC BADEGE");
        assert_eq!(badege.reference_externe, "CDi.001");
        assert_eq!(badege.regime, "DRC");
        assert_eq!(badege.alias.as_deref(), Some("Eric Badege Muhindo;Badege Eric"));
        assert_eq!(badege.qualite_alias.as_deref(), Some("Good"));
        assert_eq!(badege.annee_naissance, Some(1971));
        assert_eq!(badege.lieu_naissance.as_deref(), Some("Goma, DRC"));
        assert_eq!(badege.nationalite.as_deref(), Some("Democratic Republic of the Congo"));
        assert!(badege.identifiants_json.contains("AB1234"));
        assert!(badege.adresses_json.contains("Rwanda"));
        assert_eq!(badege.liste_le.as_deref(), Some("2012-12-31"));

        let entite = liste
            .entrees
            .iter()
            .find(|e| e.type_entite == "personne_morale")
            .expect("l'entité doit être lue");
        assert_eq!(entite.nom_complet, "SOCIETE EXEMPLE");
        assert_eq!(entite.alias.as_deref(), Some("Exemple SARL"));
    }

    #[test]
    fn intervalle_de_naissance_et_motif_absent_sont_traites() {
        let liste = analyser(EXTRAIT).expect("extrait valide");
        let sans_motif = &liste.entrees[1];
        assert_eq!(sans_motif.annee_naissance_debut, Some(1960));
        assert_eq!(sans_motif.annee_naissance_fin, Some(1965));
        assert_eq!(sans_motif.type_date_naissance.as_deref(), Some("BETWEEN"));
        // Sans exposé des motifs, l'entrée ne doit pas s'afficher sans
        // justification : le régime et la référence prennent le relais.
        assert!(sans_motif.motif.contains("Taliban"));
        assert!(sans_motif.motif.contains("TAi.999"));
        // Qualités d'alias divergentes : aucune n'est affirmée pour l'entrée.
        assert_eq!(sans_motif.qualite_alias, None);
        assert_eq!(sans_motif.alias.as_deref(), Some("Premier;Second"));
    }

    #[test]
    fn refuse_un_fichier_qui_n_est_pas_la_liste_onu() {
        let erreur = analyser("<AUTRE_CHOSE/>").unwrap_err();
        assert!(erreur.contains("CONSOLIDATED_LIST"));
    }
}
