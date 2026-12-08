"""Tests des règles d'extraction, sur des lignes réelles des comptes rendus
du Conseil des ministres et des décrets publiés par le SGG du Bénin.

    python -m unittest tests_extraction -v
"""

import unittest

from extraction import (classer, composition_gouvernement, fonction_ppe, nom_en_tete, nomination_par_titre,
                        nominations_conseil, personnes_dans)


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


if __name__ == "__main__":
    unittest.main()
