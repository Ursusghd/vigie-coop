"""Tests des règles d'extraction, sur des lignes réelles des comptes rendus
du Conseil des ministres et des décrets publiés par le SGG du Bénin, des
communiqués du Conseil des ministres du Sénégal, de Côte d'Ivoire et du Togo,
et des postes lus dans Wikidata.

    python -m unittest tests_extraction -v
"""

import unittest

from extraction import (classer, composition_gouvernement, fonction_ppe, membres_par_civilite, nom_en_tete,
                        nomination_par_titre, nominations_conseil, nominations_est_nomme, personnes_dans)
from sources import date_fr
from wikidata import classer_poste


def compte_rendu(*lignes: str) -> str:
    """Page minimale au format du SGG."""
    corps = "".join(f"<p>{l}</p>" for l in lignes)
    return ("<p>Le Conseil des Ministres s'est réuni mercredi, sous la présidence de Monsieur Romuald WADAGNI, "
            "Président de la République, Chef de l'État.</p><p>III. Mesures individuelles.</p>"
            f"{corps}<p>Fait à Cotonou, le 2 décembre 2026,</p>")


class Noms(unittest.TestCase):
    def test_prenoms_puis_nom(self):
        self.assertEqual(personnes_dans("Monsieur Serge Oscar DOSSOU-YOVO."), [("Serge Oscar DOSSOU-YOVO", None)])

    def test_initiales_et_particules(self):
        self.assertEqual(personnes_dans("Monsieur Benoît K. M. DATO"), [("Benoît K. M. DATO", None)])
        self.assertEqual(personnes_dans("Monsieur Ruffino d’ALMEIDA"), [("Ruffino d’ALMEIDA", None)])
        self.assertEqual(personnes_dans("Madame Tido Catherine N’DA"), [("Tido Catherine N’DA", None)])

    def test_epouse(self):
        self.assertEqual(personnes_dans("Madame Aurelie Adam SOULE épouse ZOUMAROU"),
                         [("Aurelie Adam SOULE épouse ZOUMAROU", None)])

    def test_mention_apres_le_nom(self):
        self.assertEqual(personnes_dans("Monsieur Gilles AHOUANMENOU (cumulativement avec ses fonctions actuelles)"),
                         [("Gilles AHOUANMENOU", None)])
        self.assertEqual(personnes_dans("Monsieur Victorien DOUGNON, cumulativement avec ses fonctions actuelles."),
                         [("Victorien DOUGNON", None)])

    def test_grade_militaire(self):
        self.assertEqual(personnes_dans("Général de division Fructueux Candide Ahodègnon GBAGUIDI"),
                         [("Fructueux Candide Ahodègnon GBAGUIDI", "Général de division")])
        self.assertEqual(personnes_dans("Contrôleur général de Police Brice Kocou ALLOWANOU"),
                         [("Brice Kocou ALLOWANOU", "Contrôleur général de Police")])

    def test_nom_puis_prenoms(self):
        self.assertEqual(nom_en_tete("TCHOKPO Clarisse Afiavi".split()), ("TCHOKPO Clarisse Afiavi", 3))

    def test_pas_de_nom_dans_un_intitule(self):
        self.assertIsNone(nom_en_tete("Directeur Exécutif de la Fondation".split()))
        self.assertIsNone(nom_en_tete("Alibori".split()))


class Classement(unittest.TestCase):
    def test_dirigeants_publics(self):
        self.assertEqual(classer("Directeur général de l’Agence nationale pour l’Emploi"), 10)
        self.assertEqual(classer("Directrice générale de la Société béninoise pour l’Approvisionnement en Produits de Santé"), 10)
        self.assertEqual(classer("Directeur général du Fonds d’Investissement communal"), 10)

    def test_directeur_general_de_ministere(self):
        self.assertEqual(classer("Directeur général des Impôts", "Au ministère en charge des Finances"), 4)
        self.assertEqual(classer("Directeur de Cabinet", "Au ministère de l’Economie et des Finances"), 4)

    def test_secretaire_general(self):
        self.assertEqual(classer("Secrétaire général du ministère", "Au ministère de la Santé"), 3)
        self.assertIsNone(classer("Secrétaire général de la Cellule nationale de Traitement des Informations financières",
                                  "Au ministère en charge des Finances"))

    def test_pas_ppe(self):
        for intitule in ("Conseiller technique à l’Intelligence artificielle", "Directeur départemental de la Santé du Borgou",
                         "Directeur de la Transformation digitale et de l'Innovation", "Doyen",
                         "Conseiller du Président de la République à la stratégie internationale"):
            self.assertIsNone(classer(intitule, "A la Présidence de la République"), intitule)

    def test_juridictions(self):
        self.assertEqual(classer("Conseiller", "A la Cour suprême"), 6)
        self.assertIsNone(classer("Conseillers", "A la Cour suprême | Dans les juridictions | Cour d’appel de Cotonou"))

    def test_militaires_et_diplomates(self):
        self.assertEqual(classer("Général de brigade, pour compter du 1er janvier 2026"), 9)
        self.assertEqual(classer("Conseiller technique à la Sécurité", grade="Contrôleur général de Police"), 9)
        self.assertEqual(classer("Ambassadeur Extraordinaire et Plénipotentiaire"), 8)

    def test_senat(self):
        self.assertEqual(classer("Personnalités de haut rang désignées par le Président de la République", "Au Sénat"), 5)
        self.assertEqual(classer("Ministre, Secrétaire permanent du Comité national"), 1)


class ConseilDesMinistres(unittest.TestCase):
    def test_fonction_et_personne_sur_une_ligne(self):
        noms, president = nominations_conseil(compte_rendu(
            "Au ministère des Petites et Moyennes Entreprises et de la Promotion de l’Emploi",
            "Directeur général de l’Agence nationale pour l’Emploi : Monsieur Macaire AGBANTE",
            "Conseiller technique à la Promotion de l'Emploi : Monsieur Urbain AMEGBEDJI"))
        self.assertEqual(president, "Romuald WADAGNI")
        self.assertEqual([(n["nom"], fonction_ppe(n)) for n in noms],
                         [("Macaire AGBANTE", 10), ("Urbain AMEGBEDJI", None)])

    def test_fonction_au_dessus_des_noms(self):
        noms, _ = nominations_conseil(compte_rendu(
            "ü Au ministère de l’Economie et des Finances",
            "Directeur général du Fonds d’Investissement communal",
            "Monsieur Réginal KOUMAGBEAFIDE"))
        self.assertEqual([(n["nom"], n["fonction"], fonction_ppe(n)) for n in noms],
                         [("Réginal KOUMAGBEAFIDE", "Directeur général du Fonds d’Investissement communal", 10)])

    def test_liste_sans_civilite(self):
        noms, _ = nominations_conseil(compte_rendu(
            "Au Sénat", "Personnalités de haut rang désignées par le Président de la République :",
            "Messieurs", "Ousmane BATOKO", "Pascal Irénée KOUPAKI", "Au Conseil économique et social",
            "Alibori", "Membre désigné par le secteur agricole", "Monsieur Bani MORA SARE GANDE"))
        self.assertEqual([(n["nom"], fonction_ppe(n)) for n in noms],
                         [("Ousmane BATOKO", 5), ("Pascal Irénée KOUPAKI", 5), ("Bani MORA SARE GANDE", None)])

    def test_liste_qui_continue(self):
        noms, _ = nominations_conseil(compte_rendu(
            "A la Cour suprême", "Conseiller : Monsieur Comlan Christian ADJAKAS",
            "Auditeurs : Madame et messieurs Audrey TCHOGNINOU", "Daniel Gilles Antonio d’ALMEIDA",
            "Dans les juridictions", "Cour d’appel de Cotonou",
            "Conseillers : Madame et messieurs Eudoxie Akouavi Marie Christiane AKAKPO", "Epiphane YEYE"))
        self.assertEqual([(n["nom"], n["fonction"], fonction_ppe(n)) for n in noms], [
            ("Comlan Christian ADJAKAS", "Conseiller", 6), ("Audrey TCHOGNINOU", "Auditeurs", None),
            ("Daniel Gilles Antonio d’ALMEIDA", "Auditeurs", None),
            ("Eudoxie Akouavi Marie Christiane AKAKPO", "Conseillers", None), ("Epiphane YEYE", "Conseillers", None)])

    def test_titre_de_liste(self):
        noms, _ = nominations_conseil(compte_rendu(
            "Au ministère des Affaires étrangères", "Ambassadeurs ainsi qu’il suit :",
            "France : Monsieur Jean FICTIF", "Ghana : Madame Awa EXEMPLE"))
        self.assertEqual([(n["nom"], fonction_ppe(n)) for n in noms], [("Jean FICTIF", 8), ("Awa EXEMPLE", 8)])

    def test_promotions(self):
        noms, _ = nominations_conseil(compte_rendu(
            "Les promotions ci-après, aux grades supérieurs dans le haut commandement des Forces de Défense et de "
            "Sécurité, ont été prononcées :", "Au ministère de la Défense Nationale",
            "Général de brigade, pour compter du 15 janvier 2026 : Colonel Faïzou GOMINA."))
        self.assertEqual([(n["nom"], n["grade"], fonction_ppe(n)) for n in noms], [("Faïzou GOMINA", "Colonel", 9)])


class Decrets(unittest.TestCase):
    def test_titre_de_decret(self):
        self.assertEqual(nomination_par_titre(
            "portant nomination de monsieur Damien MAMA en qualité de Ministre, Secrétaire permanent du Comité "
            "national de pilotage des pôles de développement territorial."),
            [("Damien MAMA", "Ministre, Secrétaire permanent du Comité national de pilotage des pôles de "
                             "développement territorial")])
        self.assertEqual(nomination_par_titre("portant nomination des membres du Conseil national"), [])

    def test_composition_du_gouvernement(self):
        # Texte tel que l'OCR le rend (décret n° 2026-314), coupures et
        # numéros mal lus compris.
        texte = """Le Gouvernement de la République du Bénin est composé comme suit :
1. le Garde des Sceaux, Ministre de la Justice et de la Législation (MJL) : monsieur
Yvon DETCHENOU ;
7.
8. le Ministre de la Santé (MS): monsieur Benjamin Ignace Bodounrin
HOUNKPATIN ;
13.le Ministre de la Décentralisation et de la Gouvernance locale (MDGL) monsieur
François Janvier YAHOUÉDÉOU ;
20.le Ministre de la Communication, chargé des Médias (MCM) : madame Aurelie
Adam SOULE épouse ZOUMAROU ;
21.le Ministre des Sports et de l'Engagement civique (MSEC) : monsieur Benoît K. M.
DATO ;
24.le Ministre délégué auprès du Ministre de l'Économie et des Finances, chargé de la
mobilisation des ressources extérieures et de la gestion de la dette (MMOG) : monsieur

Hugues Oscar LOKOSSOU.
7
Article 2
Le présent décret abroge les dispositions du décret n° 2025-327 ; monsieur Pierre AUTRE."""
        personnes = composition_gouvernement(texte)
        self.assertEqual([p["nom"] for p in personnes], [
            "Yvon DETCHENOU", "Benjamin Ignace Bodounrin HOUNKPATIN", "François Janvier YAHOUÉDÉOU",
            "Aurelie Adam SOULE épouse ZOUMAROU", "Benoît K. M. DATO", "Hugues Oscar LOKOSSOU"])
        self.assertEqual(personnes[0]["fonction"], "Garde des Sceaux, Ministre de la Justice et de la Législation")



def communique(*lignes: str, rubrique: bool = True) -> str:
    """Communiqué minimal au format du Sénégal ou de la Côte d'Ivoire."""
    corps = "".join(f"<p>{l}</p>" for l in lignes)
    return ("<p>Le Conseil des ministres s’est tenu le mercredi 20 mai 2026, sous la présidence de Son Excellence "
            "Monsieur Bassirou Diomaye Diakhar FAYE, Président de la République.</p>"
            + ("<p>AU TITRE DES MESURES INDIVIDUELLES</p>" if rubrique else "") + corps
            + "<p>Le Ministre de la Communication, Porte-parole du Gouvernement</p>")


class UEMOA(unittest.TestCase):
    """Communiqués du Sénégal, de Côte d'Ivoire et du Togo (lignes réelles)."""

    def test_senegal_nomination_et_ancien_titulaire(self):
        n, president = nominations_est_nomme(communique(
            "Au titre de la Présidence de la République",
            "Monsieur Lamine DIAGNE, titulaire d’un Master en Relations internationales et Négociations stratégiques, "
            "est nommé Directeur général de la Société de Gestion des Infrastructures publiques dans les Pôles Urbains "
            "de Diamniadio et du Lac Rose (SOGIP SA), en remplacement de Monsieur Dame MBODJ;"))
        self.assertEqual(president, "Bassirou Diomaye Diakhar FAYE")
        self.assertEqual((n[0]["nom"], n[0]["remplace"], n[0]["rubrique"]),
                         ("Lamine DIAGNE", "Dame MBODJ", "Présidence de la République"))
        self.assertEqual(fonction_ppe(n[0]), 10)

    def test_senegal_grades_successifs(self):
        n, _ = nominations_est_nomme(communique(
            "• Lieutenant-Colonel Biram Simon NDIAYE, Médecin-spécialiste en Santé publique, matricule de solde "
            "n° 412 922/D, est nommé Directeur régional de la Santé de Ziguinchor, en remplacement du Médecin "
            "Lieutenant-Colonel Youssouf TINE, appelé à d’autres fonctions ;"))
        self.assertEqual((n[0]["nom"], n[0]["grade"]), ("Biram Simon NDIAYE", "Lieutenant-Colonel"))
        self.assertEqual((n[0]["remplace"], n[0]["remplace_grade"]), ("Youssouf TINE", "Médecin Lieutenant-Colonel"))
        self.assertEqual(fonction_ppe(dict(n[0], grade=n[0]["remplace_grade"])), 9)

    def test_senegal_poste_hors_ppe(self):
        n, _ = nominations_est_nomme(communique(
            "Madame Dieynaba SECK, titulaire d’un Master en Droit privé, est nommée Directeur de l’Equité sociale, "
            "en remplacement de Madame Fatoumata Bintou DIEDHIOU ;"))
        self.assertEqual(n[0]["nom"], "Dieynaba SECK")
        self.assertIsNone(fonction_ppe(n[0]))

    def test_cote_d_ivoire_ambassadeurs(self):
        n, _ = nominations_est_nomme(communique(
            "Au titre du Ministère des Affaires Etrangères et de la Coopération Internationale ;",
            "Ainsi sont nommés :",
            "• Madame KONE née FOFANA Nanzeguela, Ambassadeur, 2e échelon, Matricule 303.479-J, en qualité "
            "d’Ambassadeur Extraordinaire et Plénipotentiaire de la République de Côte d’Ivoire près la République "
            "Fédérale Démocratique d’Ethiopie, avec résidence à Addis-Abeba ;",
            "C/–  COMMUNICATIONS", "Monsieur Pierre AUTRE, est nommé Ministre de rien ;"))
        self.assertEqual([x["nom"] for x in n], ["KONE née FOFANA Nanzeguela"])
        self.assertTrue(n[0]["fonction"].startswith("Ambassadeur Extraordinaire et Plénipotentiaire"))
        self.assertEqual(fonction_ppe(n[0]), 8)

    def test_togo_sans_rubrique(self):
        n, _ = nominations_est_nomme(communique(
            "– Le Colonel (R) AKAGNA Kodjo est nommé préfet de Bas-Mono ;",
            "Au ministère de l’administration territoriale, de la gouvernance locale et des affaires coutumières, "
            "le Colonel Pidassa Bakaï est nommé préfet de Kpendjal Ouest.",
            "– Le Lieutenant-Colonel ATOULELOU Kpatcha est nommé directeur général de l’Agence nationale de la "
            "sécurité alimentaire (ANSAT).", rubrique=False))
        self.assertEqual([(x["nom"], x["grade"]) for x in n], [
            ("AKAGNA Kodjo", "Colonel"), ("Pidassa Bakaï", "Colonel"), ("ATOULELOU Kpatcha", "Lieutenant-Colonel")])
        self.assertTrue(n[1]["rubrique"].startswith("ministère de l’administration territoriale"))
        self.assertEqual([fonction_ppe(x) for x in n], [9, 9, 9])

    def test_gouvernement_senegal(self):
        page = ("<div>Monsieur Ahmadou Alhaminou Mohamed LO</div><div>Premier Ministre</div>"
                "<div>Madame Marie Angélique Mame Selbé DIOUF</div>"
                "<div>Ministre de la Famille, de l’Action sociale et des Solidarités</div>")
        self.assertEqual([(p["nom"], p["fonction"]) for p in membres_par_civilite(page)], [
            ("Ahmadou Alhaminou Mohamed LO", "Premier Ministre"),
            ("Marie Angélique Mame Selbé DIOUF", "Ministre de la Famille, de l’Action sociale et des Solidarités")])

    def test_dates(self):
        self.assertEqual(str(date_fr("conseil-des-ministres-du-25-novembre-2026")), "2026-11-25")
        self.assertEqual(str(date_fr("Le mercredi 1er juillet 2026, un Conseil")), "2026-07-01")
        self.assertEqual(str(date_fr("du 30 Décembre 2025")), "2025-12-30")


class Wikidata(unittest.TestCase):
    """Libellés réels de postes Wikidata (français, anglais)."""

    def test_postes(self):
        cas = {
            ("membre du Sénat du Bénin", None): 5,
            ("président de l'Assemblée nationale du Bénin", "President of the National Assembly of Benin"): 5,
            ("député", "Deputy"): 5,
            ("président de la république du Bénin", "President of the Republic of Benin"): 1,
            ("Premier ministre du Bénin", "Prime Minister of Benin"): 1,
            ("garde des Sceaux, ministre de la Justice", "Minister of Justice"): 1,
            (None, "Minister of the Environment of Benin"): 1,
            ("président de la Cour constitutionnelle", "President of the Constitutional Court of Benin"): 6,
            ("Haute Cour de Justice du Bénin", "High Court of Justice"): 6,
            ("ambassadeur de France au Bénin", "ambassador of France to Benin"): 8,
            ("nonce apostolique au Bénin", "apostolic nuncio to Benin"): 8,
        }
        for (fr, en), attendu in cas.items():
            self.assertEqual(classer_poste(fr, en), attendu, fr or en)

    def test_postes_hors_ppe(self):
        for fr, en in (("première dame du Bénin", "First Lady of Benin"), ("maire de Cotonou", "mayor of Cotonou"),
                       ("médiateur de la République", "Mediator of the Republic")):
            self.assertIsNone(classer_poste(fr, en), fr)


if __name__ == "__main__":
    unittest.main()
