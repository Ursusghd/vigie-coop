"""Génère les fichiers d'import d'une caisse FICTIVE, la « Coopec Mahougnon ».

Aucune personne, entreprise ou opération réelle. Les opérations sont simulées
dans l'ordre du temps, avec un solde par compte : personne ne retire ce qu'il
n'a pas. Le tirage est fixe : relancer le script redonne les mêmes données.

    pip install openpyxl xlwt
    python generer.py
"""
import csv
import io
import json
import math
import random
from datetime import date, datetime, time, timedelta
from pathlib import Path

import xlwt
from openpyxl import Workbook
from openpyxl.styles import Alignment, Font, PatternFill
from openpyxl.utils import get_column_letter

R = random.Random(20261203)
ICI = Path(__file__).parent
CAISSE = "COOPEC MAHOUGNON (caisse fictive)"
FIN = date(2026, 12, 2)
AGENCES = {"GDM": ("114", "Godomey"), "DTK": ("115", "Cotonou"), "CAL": ("116", "Abomey-Calavi"), "OUI": ("117", "Ouidah")}
FERIES = {(1, 1), (1, 10), (5, 1), (8, 1), (8, 15), (11, 1), (12, 25)}
FERIES_MOBILES = {date(2025, 4, 21), date(2025, 5, 29), date(2025, 6, 9), date(2026, 4, 6), date(2026, 5, 14), date(2026, 5, 25)}

comptes, evenements = {}, []


def ouvrable(j):
    return j.weekday() != 6 and (j.month, j.day) not in FERIES and j not in FERIES_MOBILES


def jour_ouvrable(j):
    while not ouvrable(j):
        j += timedelta(days=1)
    return j


def compte(agence, nom, profession, activite, revenu, ouvert, ville=None, morale=False, identifiant=None, statut="Actif"):
    n = len(comptes) + 1
    base = int(AGENCES[agence][0] + f"{1000 + n * 37:08d}")
    numero = f"{AGENCES[agence][0]}-{1000 + n * 37:08d}-{97 - base * 100 % 97:02d}"
    comptes[numero] = dict(
        numero=numero, agence=agence, nom=nom, profession=profession, activite=activite, revenu=revenu,
        ouvert=ouvert, ville=ville or AGENCES[agence][1], morale=morale, statut=statut,
        # NPI : 10 chiffres ; la série 99 est inventée.
        identifiant=identifiant or (f"RB/COT/{ouvert.year % 100} B 99{n:03d}" if morale else f"99{R.randrange(10**8):08d}"),
    )
    return numero


def arrondi(x):
    pas = 500 if x < 20_000 else 1_000 if x < 100_000 else 5_000 if x < 1_000_000 else 50_000
    return max(pas, round(x / pas) * pas)


def montant(mediane, sigma=0.38):
    return arrondi(mediane * min(2.1, max(0.45, math.exp(R.gauss(0, sigma)))))


def heure(canal, j):
    if canal == "Mobile money":
        h = min(21.8, max(6.2, R.gauss(14.5, 4)))
    elif j.weekday() == 5:
        h = R.uniform(8.2, 12.3)
    else:
        h = R.choice([R.uniform(8.1, 12.4), R.uniform(8.1, 12.4), R.uniform(14.6, 16.9)])
    return time(int(h), int(h % 1 * 60), R.randrange(60))


def op(cpt, j, type_op, m, canal="Guichet", vers=None, libelle="", a=None, agence=None, pays="", statut="Validée", devise="XOF", ferme=False):
    """ferme : opération écrite telle quelle, jamais réduite au solde."""
    if j > FIN or j < comptes[cpt]["ouvert"]:
        return
    if canal != "Mobile money" and not ferme:
        j = jour_ouvrable(j)
        if j > FIN:
            return
    evenements.append(dict(quand=datetime.combine(j, a or heure(canal, j)), compte=cpt, type=type_op, montant=m, canal=canal,
                           vers=vers, libelle=libelle, agence=agence or comptes[cpt]["agence"], pays=pays, statut=statut,
                           devise=devise, ferme=ferme))


def mois_actifs(cpt):
    j = comptes[cpt]["ouvert"]
    m = date(j.year, j.month, 1)
    while m <= FIN:
        yield m
        m = date(m.year + m.month // 12, m.month % 12 + 1, 1)


def jours(m, par_mois):
    n = int(par_mois) + (R.random() < par_mois % 1)
    return [m + timedelta(days=R.randrange(28)) for _ in range(n)]


def saison(m, depot):
    if m.month == 12:
        return 1.25
    if m.month == 9 and not depot:
        return 1.25  # rentrée des classes
    return 0.9 if m.month in (2, 6) else 1.0


def vie(cpt, depots=None, retraits=None, virements=None, canaux=("Guichet",), libelles=("Versement espèces",)):
    """depots, retraits : (nombre par mois, montant médian). virements : (nombre, médian, [comptes], libellé)."""
    comptes[cpt]["vie"] = (depots, retraits, canaux, libelles)
    o = comptes[cpt]["ouvert"]
    op(cpt, o, "Dépôt", arrondi(max(10_000, (depots or (0, 10_000))[1] * 0.8)), libelle="Ouverture de compte - premier versement", a=time(10, R.randrange(60)))
    for m in mois_actifs(cpt):
        if depots:
            for j in jours(m, depots[0]):
                op(cpt, j, "Dépôt", montant(depots[1] * saison(m, True)), R.choice(canaux), libelle=R.choice(libelles))
        if retraits:
            for j in jours(m, retraits[0]):
                op(cpt, j, "Retrait", montant(retraits[1] * saison(m, False)), R.choice([c for c in canaux if c != "Agent collecteur"] or ["Guichet"]), libelle="Retrait espèces")
        if virements:
            for j in jours(m, virements[0]):
                op(cpt, j, "Virement", montant(virements[1]), "Mobile money" if virements[1] < 300_000 else "Guichet", vers=R.choice(virements[2]), libelle=virements[3])


def ouverture(tot=(2025, 1, 6), jours_max=110):
    return jour_ouvrable(date(*tot) + timedelta(days=R.randrange(jours_max)))


# --- Entreprises et leurs fournisseurs ---------------------------------------
liaison = compte("DTK", "COMPTE DE LIAISON SALAIRES DOMICILIES", "", "Virements reçus d'autres établissements", None, date(2025, 1, 2), morale=True)
grossiste = compte("DTK", "ETS FIFAMIN DISTRIBUTION", "", "Commerce de gros alimentaire", 6_500_000, date(2025, 1, 9), morale=True)
btp = compte("GDM", "SOCIETE TOVALOU BATIMENT SARL", "", "Construction et travaux publics", 9_000_000, date(2025, 1, 14), morale=True)
ecole = compte("CAL", "COMPLEXE SCOLAIRE LES PALMIERS DU LAC", "", "Enseignement privé", 4_200_000, date(2025, 1, 8), morale=True)
pharma = compte("GDM", "PHARMACIE SOURCE DE GRACE", "", "Vente de médicaments", 5_000_000, date(2025, 1, 21), morale=True)
import_ = compte("DTK", "GLOBAL NOKOUE IMPORT SARL", "", "Importation de pièces détachées", 7_500_000, date(2025, 2, 4), morale=True)
groupement = compte("OUI", "GROUPEMENT DES MARAICHERS DE PAHOU", "", "Agriculture maraîchère", 1_400_000, date(2025, 2, 18), morale=True)
EXT = [f"BJ061 01{R.randrange(100, 999)} {R.randrange(10**11, 10**12)} {R.randrange(10, 98)}" for _ in range(6)]
LAGOS, ABIDJAN, DOUALA = "NG 058 0014477120", "CI093 01001 004418220917 33", "CM21 10005 00031 07744120981 56"

vie(liaison)
vie(grossiste, (9, 900_000), (2, 600_000), (3, 800_000, EXT[:2], "Paiement fournisseur"), libelles=("Versement recettes", "Recettes de la semaine"))
vie(btp, (3, 2_200_000), (2.5, 1_100_000), (2, 1_300_000, EXT[2:4], "Paiement matériaux"), libelles=("Acompte chantier", "Règlement client"))
vie(ecole, (5, 900_000), (2, 450_000), (1, 500_000, EXT[4:5], "Fournitures scolaires"), libelles=("Frais de scolarité", "Versement écolages"))
vie(pharma, (8, 650_000), (1.5, 400_000), (3, 700_000, EXT[4:6], "Paiement grossiste pharmaceutique"), libelles=("Versement recettes",))
vie(import_, (6, 1_500_000), (1.5, 900_000), (1.5, 1_400_000, EXT[:1], "Frais de transit et douane"), libelles=("Versement recettes magasin",))
vie(groupement, (4, 320_000), (3, 260_000), libelles=("Vente de récolte", "Cotisations des membres"))
for m in mois_actifs(import_):
    op(import_, m + timedelta(days=11), "Virement", montant(1_500_000, .2), vers=LAGOS, libelle="Achat pièces détachées", pays="Nigéria")

# --- Salariés -----------------------------------------------------------------
for employeur, gens in {
    btp: [("AGBANGLA Sourou Didier", "Chef de chantier", 210_000), ("HOUNSA Coffi Parfait", "Maçon", 105_000), ("SOGLONOU Mathieu", "Conducteur d'engin", 145_000),
          ("ALAPINI Ganiou", "Ferrailleur", 95_000), ("KPOGNON Estelle", "Comptable", 190_000)],
    ecole: [("DEGBEY Florentine", "Institutrice", 98_000), ("AHOUANDJINOU Serge", "Professeur de mathématiques", 135_000),
            ("OROU GUIWA Mariam", "Surveillante", 70_000), ("TOSSOU Bertin", "Directeur des études", 185_000)],
    pharma: [("GNONLONFOUN Ines", "Auxiliaire en pharmacie", 90_000), ("ADJIBADE Rafiatou", "Caissière", 80_000)],
    liaison: [("BIAOU Honorine", "Infirmière d'État", 165_000), ("SAKA Aboubacar", "Enseignant du secondaire", 178_000), ("ZOUNON Edouard", "Agent de mairie", 120_000),
              ("AKPOVO Thérèse", "Sage-femme", 172_000), ("GANDONOU Pascal", "Retraité de la fonction publique", 112_000)],
}.items():
    for nom, metier, salaire in gens:
        c = compte(R.choice(["GDM", "CAL", "DTK"]), nom, metier, "Salarié" if "Retraité" not in metier else "Pension", salaire, ouverture(jours_max=80))
        comptes[c]["salaire"] = (employeur, salaire)
        vie(c, (0.5, salaire * .3), (3.2, salaire * .24), (0.8, salaire * .2, EXT[4:], "Transfert famille"), canaux=("Guichet", "Guichet", "Mobile money"))
for c, d in list(comptes.items()):
    if "salaire" in d:
        for m in mois_actifs(c):
            paie = date(m.year, m.month, 25)
            while not ouvrable(paie):
                paie -= timedelta(days=1)
            op(d["salaire"][0], paie, "Virement", d["salaire"][1], vers=c, ferme=d["salaire"][0] == liaison,
               libelle=("Pension " if "Retraité" in d["profession"] else "Salaire ") + f"{m:%m/%Y}", a=time(9, R.randrange(5, 50), R.randrange(60)))

# --- Commerce, artisanat, transport, agriculture ------------------------------
COLLECTE, GUICHET, MIXTE = ("Agent collecteur",), ("Guichet",), ("Guichet", "Mobile money")
VERS_GROSSISTE = [grossiste]
for nom, metier, activite, revenu, ag, dep, ret, vir, canaux in [
    ("ADJOVI Pélagie", "Commerçante", "Vente de tomates et piments", 90_000, "DTK", (4, 22_000), (1.5, 30_000), None, COLLECTE),
    ("HOUNGBO Célestine", "Commerçante", "Vente de poisson fumé", 110_000, "DTK", (4, 26_000), (1.6, 36_000), None, COLLECTE),
    ("LAWANI Risikatou", "Commerçante", "Vente de pagnes", 260_000, "DTK", (5, 75_000), (2, 85_000), (1, 70_000, VERS_GROSSISTE, "Paiement marchandises"), GUICHET),
    ("AKODJENOU Victoire", "Commerçante", "Bar-restaurant", 230_000, "GDM", (5, 60_000), (2, 70_000), (1.5, 65_000, VERS_GROSSISTE, "Paiement boissons"), GUICHET),
    ("BELLO Nafissatou", "Commerçante", "Vente de céréales", 180_000, "CAL", (4, 48_000), (2, 55_000), (1, 50_000, VERS_GROSSISTE, "Paiement marchandises"), COLLECTE),
    ("DANSOU Eugénie", "Commerçante", "Vente de beignets", 65_000, "GDM", (4, 13_000), (1.5, 18_000), None, COLLECTE),
    ("KINDJI Odette", "Commerçante", "Friperie", 130_000, "DTK", (4, 32_000), (2, 38_000), None, COLLECTE),
    ("SOSSA Brigitte", "Commerçante", "Produits cosmétiques", 170_000, "CAL", (4, 45_000), (2, 50_000), (1, 40_000, VERS_GROSSISTE, "Paiement marchandises"), MIXTE),
    ("AGOSSOU Rachidi", "Commerçant", "Vente de tissus en gros", 850_000, "DTK", (6, 480_000), (2, 420_000), (2, 450_000, EXT[:2], "Paiement fournisseur"), GUICHET),
    ("YESSOUFOU Moutiou", "Commerçant", "Quincaillerie", 480_000, "GDM", (6, 190_000), (2, 170_000), (1.5, 180_000, EXT[2:4], "Paiement fournisseur"), GUICHET),
    ("CHABI Imorou", "Commerçant", "Vente de bétail", 420_000, "CAL", (3, 260_000), (2, 240_000), None, GUICHET),
    ("HOUESSOU Romaric", "Conducteur de taxi-moto", "Transport", 75_000, "GDM", (4, 12_000), (2, 15_000), None, MIXTE),
    ("AMOUSSOU Firmin", "Conducteur de taxi-moto", "Transport", 80_000, "CAL", (4, 13_000), (2, 16_000), None, MIXTE),
    ("GBAGUIDI Norbert", "Chauffeur de taxi", "Transport", 125_000, "DTK", (4, 28_000), (2, 33_000), None, MIXTE),
    ("TCHIAKPE Alphonse", "Transporteur", "Transport de marchandises", 380_000, "GDM", (4, 170_000), (3, 160_000), None, GUICHET),
    ("DOVONON Clémence", "Couturière", "Atelier de couture", 95_000, "GDM", (3.5, 21_000), (2, 25_000), None, MIXTE),
    ("AHOTON Juste", "Menuisier", "Menuiserie bois", 140_000, "CAL", (3.5, 42_000), (2.5, 45_000), None, GUICHET),
    ("ASSOGBA Prudence", "Coiffeuse", "Salon de coiffure", 85_000, "DTK", (4, 18_000), (2, 22_000), None, MIXTE),
    ("SANNI Kamarou", "Mécanicien", "Garage moto", 115_000, "GDM", (4, 27_000), (2.5, 31_000), None, GUICHET),
    ("DJOSSA Ulrich", "Soudeur", "Soudure métallique", 130_000, "CAL", (3.5, 36_000), (2.5, 40_000), None, GUICHET),
    ("HOUNTONDJI Sylvain", "Agriculteur", "Culture de maïs et d'ananas", 120_000, "OUI", (2.5, 45_000), (2, 48_000), None, GUICHET),
    ("ZANMENOU Rosaline", "Agricultrice", "Transformation de manioc", 80_000, "OUI", (3.5, 20_000), (1.8, 24_000), None, COLLECTE),
    ("AVOCEGAMOU Lazare", "Pêcheur", "Pêche lagunaire", 95_000, "OUI", (4, 22_000), (2, 27_000), None, GUICHET),
    ("DAH-GBETO Germain", "Retraité", "Propriétaire foncier", 150_000, "OUI", (2, 55_000), (2.5, 50_000), None, GUICHET),
    ("KOUTCHIKA Merveille", "Étudiante", "Aucune", 30_000, "CAL", (2.5, 18_000), (3, 13_000), None, MIXTE),
    ("LOKOSSI Brunel", "Étudiant", "Aucune", 35_000, "CAL", (2.5, 20_000), (3, 14_000), None, MIXTE),
]:
    c = compte(ag, nom, metier, activite, revenu, ouverture(jours_max=100))
    vie(c, dep, ret, vir, canaux, ("Versement collecte",) if canaux == COLLECTE else ("Versement espèces", "Versement recettes") if revenu > 60_000 else ("Versement parents",))
P = {d["nom"]: n for n, d in comptes.items()}

# --- Comptes plus récents : pas encore d'historique suffisant -------------------
for nom, metier, activite, revenu, ag, ouvert, dep, ret in [
    ("ODJO Waliou", "Vendeur de téléphones", "Commerce", 160_000, "DTK", date(2026, 3, 11), (4, 50_000), (2, 52_000)),
    ("MEDENOU Carine", "Esthéticienne", "Soins de beauté", 90_000, "CAL", date(2026, 5, 19), (3.5, 20_000), (2, 23_000)),
    ("TOGNISSO Blandine", "Commerçante", "Vente de jus de fruits", 70_000, "GDM", date(2026, 7, 7), (4, 14_000), (1.5, 18_000)),
]:
    vie(compte(ag, nom, metier, activite, revenu, ouvert), dep, ret, canaux=MIXTE)
compte("GDM", "VODOUNON Anselme", "Électricien", "Électricité bâtiment", 110_000, date(2025, 3, 4), statut="Clôturé")

# --- Les situations à examiner ---------------------------------------------------
# 1. Dépôts découpés dans trois agences le même jour, puis tout repart.
ago = P["AGOSSOU Rachidi"]
for h, m, ag in [(time(8, 34, 12), 3_900_000, "DTK"), (time(10, 11, 48), 4_200_000, "GDM"), (time(11, 52, 5), 3_800_000, "CAL"), (time(15, 27, 31), 4_100_000, "DTK")]:
    op(ago, date(2026, 11, 17), "Dépôt", m, a=h, agence=ag, libelle="Versement espèces", ferme=True)
op(ago, date(2026, 11, 18), "Virement", 15_500_000, vers=EXT[5], a=time(9, 14, 20), libelle="Règlement marchandises", ferme=True)
# 2. Vente de terrain payée en espèces, au-dessus de 20 millions.
op(P["DAH-GBETO Germain"], date(2026, 11, 12), "Dépôt", 22_500_000, a=time(11, 8, 40), libelle="Vente de parcelle Pahou", ferme=True)
# 3. Compte de passage : sept comptes récents versent à un étudiant, tout ressort.
etu = P["LOKOSSI Brunel"]
total = 0
for i, (nom, metier, m) in enumerate([
    ("AZANDEGBE Crépin", "Sans emploi", 320_000), ("FAGBOHOUN Idrissou", "Manœuvre", 285_000), ("HOUEDJISSI Landry", "Étudiant", 410_000),
    ("MONTCHO Pierrette", "Ménagère", 260_000), ("OLOUKOI Samson", "Conducteur de taxi-moto", 375_000), ("QUENUM-SEDJI Alida", "Vendeuse", 295_000),
    ("WOROU Bachirou", "Sans emploi", 405_000)]):
    c = compte(R.choice(["DTK", "GDM", "CAL"]), nom, metier, "Aucune" if metier in ("Sans emploi", "Étudiant", "Ménagère") else "Petits travaux", 45_000, jour_ouvrable(date(2026, 9, 28) + timedelta(days=4 * i)))
    vie(c, (1, 9_000), (0.5, 6_000))
    op(c, date(2026, 11, 20 + i % 2), "Dépôt", m + 5_000, agence="DTK", libelle="Versement espèces", ferme=True, a=time(9 + i % 3, 7 * i + 3, 11 * i % 60))
    op(c, date(2026, 11, 23), "Virement", m, "Mobile money", vers=etu, libelle="Transfert", a=time(9 + i, 5 * i + 8, 13 * i % 60), ferme=True)
    total += m
op(etu, date(2026, 11, 24), "Retrait", 1_400_000, a=time(8, 22, 17), agence="DTK", libelle="Retrait espèces", ferme=True)
for k, m in enumerate([310_000, 290_000, 280_000]):
    op(etu, date(2026, 11, 24), "Virement", m, "Mobile money", vers=EXT[k], a=time(10, 4 + 9 * k, 30), libelle="Transfert", ferme=True)
# 4. Paiements vers des pays suivis par le GAFI.
op(import_, date(2026, 11, 10), "Virement", 1_850_000, vers=ABIDJAN, a=time(10, 41, 3), libelle="Achat pièces détachées", pays="Côte d'Ivoire", ferme=True)
op(import_, date(2026, 11, 26), "Virement", 3_200_000, vers=DOUALA, a=time(15, 36, 55), libelle="Avance sur commande", pays="Cameroun", ferme=True)
# 5. Retrait au guichet après la fermeture.
op(P["TCHIAKPE Alphonse"], date(2026, 11, 27), "Retrait", 180_000, a=time(19, 42, 9), libelle="Retrait espèces", ferme=True)
# 6. Couturière : des dépôts sans rapport avec son activité.
for j, m in [(16, 850_000), (19, 920_000), (25, 780_000)]:
    op(P["DOVONON Clémence"], date(2026, 11, j), "Dépôt", m, libelle="Versement espèces", a=time(12, j, 41), ferme=True)
# 7. Alerte qui a une bonne explication : la récolte.
op(P["HOUNTONDJI Sylvain"], date(2026, 11, 13), "Dépôt", 640_000, libelle="Vente récolte maïs - bordereau joint", a=time(10, 19, 2), ferme=True)
# 8. Entreprise : plus de 9 millions en une journée.
op(btp, date(2026, 11, 19), "Dépôt", 5_600_000, libelle="Solde chantier R+2 Calavi", a=time(9, 31, 44), ferme=True)
op(btp, date(2026, 11, 19), "Dépôt", 4_700_000, libelle="Solde chantier R+2 Calavi", a=time(15, 12, 18), ferme=True)
# Vie ordinaire d'un guichet : une erreur de saisie annulée, une opération en devise.
op(P["LAWANI Risikatou"], date(2026, 11, 6), "Dépôt", 850_000, libelle="ERREUR DE SAISIE - annulée", a=time(9, 2, 11), statut="Annulée", ferme=True)
op(P["LAWANI Risikatou"], date(2026, 11, 6), "Dépôt", 85_000, libelle="Versement espèces (correction)", a=time(9, 6, 40), ferme=True)
op(import_, date(2026, 11, 4), "Dépôt", 1_200, libelle="Remise de billets en euros", a=time(11, 25, 0), devise="EUR", ferme=True)
# 2 décembre : deux nouveautés à trouver dans les fichiers du jour.
op(P["YESSOUFOU Moutiou"], date(2026, 12, 2), "Dépôt", 4_900_000, libelle="Versement espèces", a=time(9, 47, 20), ferme=True)
op(P["YESSOUFOU Moutiou"], date(2026, 12, 2), "Dépôt", 4_800_000, libelle="Versement espèces", a=time(15, 3, 52), agence="DTK", ferme=True)
for k, m in enumerate([95_000, 98_000, 96_500, 99_000]):
    op(P["HOUESSOU Romaric"], date(2026, 12, 2), "Dépôt", m, "Mobile money", libelle="Recharge compte", a=time(19, 10 + 4 * k, 7 * k), ferme=True)

# Premiers jours de décembre : l'affluence d'après la paie, avant les fêtes.
vedettes = {P["YESSOUFOU Moutiou"], P["HOUESSOU Romaric"], P["LOKOSSI Brunel"]}
for jour in (date(2026, 12, 1), date(2026, 12, 2)):
    for c, d in comptes.items():
        depots, retraits, canaux, libelles = d.get("vie", (None, None, (), ()))
        if c in vedettes or not retraits or d["ouvert"] > date(2026, 8, 1) or R.random() > .42:
            continue
        if depots[0] >= 1 and R.random() < .62:
            op(c, jour, "Dépôt", montant(depots[1], .25), R.choice(canaux), libelle=R.choice(libelles))
        else:
            op(c, jour, "Retrait", montant(retraits[1], .25), R.choice([k for k in canaux if k != "Agent collecteur"] or ["Guichet"]), libelle="Retrait espèces")

# --- Déroulement, avec les soldes ---------------------------------------------------
PLANCHER = 2_000
soldes, rangs, operations = dict.fromkeys(comptes, 0), {}, []
soldes[liaison] = 10**9
for e in sorted(evenements, key=lambda e: (e["quand"], e["compte"])):
    c, compte_ok = e["compte"], e["statut"] == "Validée" and e["devise"] == "XOF"
    if e["type"] != "Dépôt" and not e["ferme"]:
        disponible = soldes[c] - PLANCHER
        if disponible < e["montant"] * .5:
            continue  # pas assez d'argent : le membre ne se présente pas
        e["montant"] = min(e["montant"], disponible // 500 * 500)
    if compte_ok:
        soldes[c] += e["montant"] if e["type"] == "Dépôt" else -e["montant"]
        if e["type"] == "Virement" and e["vers"] in soldes:
            soldes[e["vers"]] += e["montant"]
    assert soldes[c] >= 0, (comptes[c]["nom"], e, soldes[c])
    source = "MM" if e["canal"] == "Mobile money" else e["agence"]
    cle = (source, e["quand"].date())
    rangs[cle] = rangs.get(cle, 0) + 1
    e.update(ref=f"{source}{e['quand']:%y%m%d}-{rangs[cle]:04d}", solde=soldes[c], nom=comptes[c]["nom"],
             ville=comptes[c]["ville"] if source == "MM" else AGENCES[e["agence"]][1])
    operations.append(e)


# --- Écriture -------------------------------------------------------------------------
def choisir(debut, fin, garder=lambda e: True):
    return [e for e in operations if debut <= e["quand"].date() <= fin and garder(e)]


def espaces(n):
    return f"{n:,}".replace(",", " ")


def feuille(chemin, titre, sous_titre, en_tetes, lignes, formats=None, nom_feuille="Export"):
    wb = Workbook()
    ws = wb.active
    ws.title = nom_feuille
    ws["A1"], ws["A2"] = titre, sous_titre
    ws["A1"].font = Font(bold=True, size=13)
    ws["A2"].font = Font(italic=True, color="666666")
    for i, t in enumerate(en_tetes, 1):
        cel = ws.cell(4, i, t)
        cel.font, cel.fill = Font(bold=True, color="FFFFFF"), PatternFill("solid", fgColor="1F4E5F")
        cel.alignment = Alignment(vertical="center", wrap_text=True)
        largeur = max([len(t)] + [len(str(l[i - 1])) for l in lignes if l[i - 1] is not None])
        ws.column_dimensions[get_column_letter(i)].width = min(44, largeur + 3)
    for r, ligne in enumerate(lignes, 5):
        for i, v in enumerate(ligne, 1):
            cel = ws.cell(r, i, v)
            if (formats or {}).get(i):
                cel.number_format = formats[i]
    ws.freeze_panes = "A5"
    ws.auto_filter.ref = f"A4:{get_column_letter(len(en_tetes))}{len(lignes) + 4}"
    wb.properties.creator = "Coopec Mahougnon (données fictives)"
    wb.properties.created = wb.properties.modified = datetime(2026, 12, 3)
    wb.save(ICI / chemin)


feuille("1_comptes_des_membres.xlsx", f"{CAISSE} - Liste des comptes", "Édité le 01/12/2026 - données fictives",
        ["Numéro de compte", "NPI ou RCCM", "Nom du titulaire", "Type de personne", "Date d'ouverture", "Statut", "Agence", "Ville", "Profession", "Activité", "Revenu mensuel"],
        [[d["numero"], d["identifiant"], d["nom"], "Personne morale" if d["morale"] else "Personne physique", d["ouvert"], d["statut"],
          AGENCES[d["agence"]][1] if d["agence"] != "DTK" else "Dantokpa", d["ville"], d["profession"] or None, d["activite"], d["revenu"]] for d in comptes.values()],
        {5: "dd/mm/yyyy", 11: "# ##0"}, "Comptes")

# Export d'un ancien logiciel : point-virgule, accents Windows, montants avec espaces.
tampon = io.StringIO()
w = csv.writer(tampon, delimiter=";", lineterminator="\r\n")
w.writerow(["Référence", "Date opération", "Heure", "Compte", "Nom du membre", "Type opération", "Montant", "Devise", "Compte bénéficiaire", "Pays bénéficiaire", "Canal", "Ville", "Statut", "Libellé", "Solde après"])
for e in choisir(date(2025, 1, 1), date(2026, 10, 31)):
    w.writerow([e["ref"], f"{e['quand']:%d/%m/%Y}", f"{e['quand']:%H:%M}", e["compte"], e["nom"], e["type"], espaces(e["montant"]), e["devise"],
                e["vers"] or "", e["pays"], e["canal"], e["ville"], e["statut"], e["libelle"], "" if e["compte"] == liaison else espaces(e["solde"])])
(ICI / "2_historique_janvier_2025_a_octobre_2026.csv").write_bytes(tampon.getvalue().encode("cp1252"))

# Excel 97-2003, encore courant : vraies cellules de date et de nombre.
wb = xlwt.Workbook(encoding="utf-8")
ws = wb.add_sheet("Novembre 2026")
gras = xlwt.easyxf("font: bold on")
ws.write(0, 0, f"{CAISSE} - Opérations de novembre 2026", gras)
titres = ["Référence", "Date opération", "Compte", "Nom du membre", "Type opération", "Montant", "Devise", "Compte bénéficiaire", "Pays bénéficiaire", "Canal", "Ville", "Statut", "Libellé"]
for i, (t, l) in enumerate(zip(titres, [17, 18, 18, 38, 14, 14, 8, 32, 17, 17, 15, 10, 40])):
    ws.write(2, i, t, gras)
    ws.col(i).width = l * 256
s_date, s_nombre = xlwt.easyxf(num_format_str="dd/mm/yyyy hh:mm:ss"), xlwt.easyxf(num_format_str="# ##0")
for r, e in enumerate(choisir(date(2026, 11, 1), date(2026, 11, 30)), 3):
    for i, v in enumerate([e["ref"], e["quand"], e["compte"], e["nom"], e["type"], e["montant"], e["devise"], e["vers"], e["pays"], e["canal"], e["ville"], e["statut"], e["libelle"]]):
        if v not in (None, ""):
            ws.write(r, i, v, *([s_date] if i == 1 else [s_nombre] if i == 5 else []))
wb.save(str(ICI / "3_operations_novembre_2026.xls"))

d1, d2 = date(2026, 12, 1), FIN
feuille("4_journee_du_01_decembre_2026.xlsx", f"{CAISSE} - Journal des opérations", "Journée du 01/12/2026, toutes agences - données fictives",
        ["Référence", "Date", "Heure", "N° de compte", "Membre", "Nature de l'opération", "Montant (FCFA)", "Compte crédité", "Canal", "Ville", "Libellé"],
        [[e["ref"], e["quand"].date(), e["quand"].time(), e["compte"], e["nom"], {"Dépôt": "Versement"}.get(e["type"], e["type"]), e["montant"], e["vers"], e["canal"], e["ville"], e["libelle"]] for e in choisir(d1, d1)],
        {2: "dd/mm/yyyy", 3: "hh:mm:ss", 7: "# ##0"}, "Journal")

(ICI / "5_agences_du_02_decembre_2026.json").write_text(json.dumps({
    "caisse": CAISSE, "journee": "2026-12-02", "operations": [
        {"reference": e["ref"], "date_heure": f"{e['quand']:%Y-%m-%dT%H:%M:%S}+01:00", "type_operation": {"Dépôt": "depot", "Retrait": "retrait"}.get(e["type"], "virement"),
         "client": {"numero_compte": e["compte"], "nom": e["nom"]}, "montant": e["montant"], "devise": e["devise"],
         "beneficiaire": {"compte": e["vers"]}, "canal": "guichet" if e["canal"] == "Guichet" else "agent", "ville": e["ville"], "libelle": e["libelle"]}
        for e in choisir(d2, d2, lambda e: e["canal"] != "Mobile money")]}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")

mm = [["ID TRANSACTION", "DATE HEURE", "COMPTE MEMBRE", "TYPE TRANSACTION", "MONTANT", "COMPTE BENEFICIAIRE", "CANAL", "STATUT"]]
mm += [[e["ref"], f"{e['quand']:%Y%m%d%H%M%S}", e["compte"], {"Dépôt": "DEPOT", "Retrait": "RETRAIT"}.get(e["type"], "TRANSFERT"), f"{e['montant']} FCFA", e["vers"] or "", "MOBILE", "SUCCES"]
       for e in choisir(d2, d2, lambda e: e["canal"] == "Mobile money")]
(ICI / "6_mobile_money_du_02_decembre_2026.txt").write_text("".join("|".join(l) + "\r\n" for l in mm), encoding="utf-8", newline="")

nouveaux = [("GDM", "ABLEFONLIN Kévin", "Plombier", "Plomberie", 100_000), ("DTK", "SALAMI Awaou", "Commerçante", "Vente de chaussures", 140_000),
            ("CAL", "GOUDJO Mireille", "Secrétaire", "Salariée", 115_000), ("OUI", "HOUNKPE Théodore", "Apiculteur", "Production de miel", 85_000)]
tampon = io.StringIO()
w = csv.writer(tampon, delimiter=";", lineterminator="\r\n")
w.writerow(["Numéro de compte", "NPI", "Nom du titulaire", "Type de personne", "Date d'ouverture", "Statut", "Ville", "Profession", "Activité", "Revenu mensuel"])
for n in nouveaux:
    d = comptes[compte(*n, d2)]
    w.writerow([d["numero"], d["identifiant"], d["nom"], "Personne physique", f"{d2:%d/%m/%Y}", "Actif", d["ville"], d["profession"], d["activite"], espaces(d["revenu"])])
(ICI / "7_nouveaux_comptes_du_02_decembre_2026.csv").write_bytes(b"\xef\xbb\xbf" + tampon.getvalue().encode())

# Saisie à la main d'une petite agence : ce qui arrive vraiment, erreurs comprises.
o = [P[n] for n in ("HOUNTONDJI Sylvain", "ZANMENOU Rosaline", "AVOCEGAMOU Lazare", "DAH-GBETO Germain")] + [groupement]
feuille("8_saisie_manuelle_avec_erreurs.xlsx", f"{CAISSE} - Agence de Ouidah", "Cahier de caisse recopié le 02/12/2026 - données fictives",
        ["Référence", "Date", "Compte", "Nature", "Montant", "Compte bénéficiaire", "Observation"],
        [["CAH-0201", "02/12/2026 08h40", o[0], "Versement", "45 000 FCFA", None, None],
         ["CAH-0202", "02/12/2026 08h55", o[1], "Versement", "18.500", None, None],
         ["CAH-0203", "02/12/2026 09h10", o[2], "Retrait", "25 000 F", None, None],
         ["CAH-0204", "31/11/2026 09h20", o[0], "Retrait", "30 000", None, "date impossible"],
         ["CAH-0205", "02/12/2026 09h45", o[4], "Versement", "310 000 FCFA", None, "vente du matin"],
         ["CAH-0206", "02/12/2026 10h05", o[3], "Retrait", "quarante mille", None, "montant en lettres"],
         ["CAH-0207", "02/12/2026 10h30", o[1], "Retrait", None, None, "montant oublié"],
         ["CAH-0208", "02/12/2026 11h00", o[4], "Virement", "120 000", None, "bénéficiaire oublié"],
         ["CAH-0209", "02/12/2026 11h15", o[4], "Virement", "95 000", o[0], "part de récolte"],
         ["CAH-0210", "02/12/2026 11h40", o[2], "Frais de tenue de compte", "500", None, "ni dépôt, ni retrait, ni virement"],
         ["CAH-0211", "02/12/2026 12h05", None, "Versement", "20 000", None, "compte oublié"],
         ["CAH-0212", "02/12/2026 12h10", o[3], "Retrait", "40 000", None, None],
         ["CAH-0212", "02/12/2026 12h10", o[3], "Retrait", "40 000", None, "ligne recopiée deux fois"]], nom_feuille="Cahier")

print(f"{len(comptes) - len(nouveaux)} comptes, {len(operations)} opérations")
