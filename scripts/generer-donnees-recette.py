"""Jeux de données de recette VIGIE-Coop (données FICTIVES).

Produit, dans docs/recette/donnees/ :
  - comptes_recette.csv          comptes à importer en premier ;
  - transactions_recette.csv     historique (mois 4 à 18 après ouverture)
                                 puis opérations testées (décembre 2026) ;
  - transactions_annulation.csv  réimport qui annule une opération testée ;
  - dossiers_recette.sql         dossiers d'ouverture pour la base centrale
                                 (noms PPE, variantes d'orthographe) ;
  - depot_api.json               corps de POST /api/v1/transactions.

Les clients sont fictifs. Seuls les noms des personnalités publiques servent
à tester la détection PPE (ce sont des fonctions publiques connues, et le
but est justement de les retrouver dans les listes officielles).

    python scripts/generer-donnees-recette.py
"""

import csv
import json
import random
from datetime import datetime, timedelta
from pathlib import Path

random.seed(2026)
SORTIE = Path(__file__).resolve().parent.parent / "docs" / "recette" / "donnees"
SORTIE.mkdir(parents=True, exist_ok=True)

OUVERTURE = "2025-01-10"  # mois 19 et suivants = décembre 2026 testable
COMPTES = [
    # numéro, NPI, nom, type, ville, profession, activité, revenu
    ("RC-0001", "1979031401001", "KOUDJO Firmin", "Cotonou", "Commerçant", "Vente de tissus au marché Dantokpa", 600000),
    ("RC-0002", "1990061501002", "AGBO Rosine", "Bohicon", "Salariée agricole", "Récolte et conditionnement", 60000),
    ("RC-0003", "1984111201003", "SOSSA Gédéon", "Porto-Novo", "Transporteur", "Location de véhicules", 250000),
    ("RC-0004", "1975020801004", "HOUNGBO Aristide", "Cotonou", "Importateur", "Pièces détachées", 900000),
    ("RC-0005", "1993072201005", "DOSSOU Mireille", "Abomey-Calavi", "Coiffeuse", "Salon de coiffure", 120000),
    ("RC-0006", "1981100301006", "AHOLOU Bertin", "Cotonou", "Consultant", "Conseil aux entreprises", 400000),
    ("RC-0007", "1996041801007", "ZINSOU Brice", "Cotonou", "Étudiant", "Sans activité déclarée", 30000),
    ("RC-0008", "1998012001008", "KPOVIESSI Léa", "Cotonou", "Étudiante", "Sans activité déclarée", 25000),
    ("RC-0009", "1997050501009", "TOSSOU Marcel", "Ouidah", "Apprenti mécanicien", "Garage", 40000),
    ("RC-0010", "1999090901010", "HOUESSOU Prisca", "Cotonou", "Vendeuse", "Vente de beignets", 45000),
    ("RC-0011", "1995121201011", "GBENOU Rodrigue", "Cotonou", "Zémidjan", "Moto-taxi", 70000),
    ("RC-0012", "1994030301012", "ADJAHO Carine", "Cotonou", "Couturière", "Atelier", 80000),
    ("RC-0013", "1987080801013", "ADJOVI Kossi Romaric", "Cotonou", "Enseignant", "Lycée public", 180000),
    ("RC-0014", "1987080801013", "ADJOVY Kossi", "Lokossa", "Enseignant", "Lycée public", 180000),
    ("RC-0015", "1986020201015", "ADJOVI Kossi", "Natitingou", "Infirmier", "Centre de santé", 150000),
]

with open(SORTIE / "comptes_recette.csv", "w", newline="", encoding="utf-8") as f:
    w = csv.writer(f, delimiter=";")
    w.writerow(["account_number", "owner_identifier", "owner_name", "party_type", "opened_at", "status",
                "city", "profession", "activity", "monthly_income"])
    for numero, npi, nom, ville, metier, activite, revenu in COMPTES:
        w.writerow([numero, npi, nom, "personne physique", OUVERTURE, "actif", ville, metier, activite, revenu])

ENTETE = ["reference", "source_account_number", "destination_account_number", "amount", "currency",
          "occurred_at", "status", "operation_type", "channel", "city", "counterparty_country"]
lignes = []
n = 0


def op(compte, montant, quand, type_op="depot", canal="guichet", ville="Cotonou", vers=None, pays="", statut="posted"):
    global n
    n += 1
    ref = f"RC-OP-{n:05d}"
    src, dst = (compte, compte) if type_op in ("depot", "retrait") else (compte, vers)
    lignes.append([ref, src, dst, int(montant), "XOF", quand.strftime("%Y-%m-%d %H:%M:%S"), statut, type_op, canal, ville, pays])
    return ref


# Historique de référence : mai 2025 à juin 2026 (mois 4 à 18).
debut = datetime(2025, 5, 5, 9, 0)
for numero, _, _, ville, _, _, revenu in COMPTES:
    for mois in range(14):
        for k in range(2):
            jour = debut + timedelta(days=30 * mois + 12 * k, hours=random.randint(0, 7))
            montant = round(revenu * random.uniform(0.6, 1.2), -3)
            op(numero, montant, jour, ville=ville, canal=random.choice(["guichet", "agent"]))

T = datetime(2026, 12, 1)
ATTENDU = {}

# 1. Comportement contre seuil fixe : deux dépôts de 650 000 / 500 000.
op("RC-0001", 650000, T + timedelta(days=1, hours=10))  # normal pour un commerçant
ref_agbo = op("RC-0002", 500000, T + timedelta(days=1, hours=11), ville="Bohicon")  # exceptionnel
ATTENDU["RC-0001"] = "aucune alerte comportementale (650 000 est habituel pour lui) ; une règle fixe à 500 000 alerterait à tort"
ATTENDU["RC-0002"] = "alerte comportementale : 500 000 contre une médiane d'environ 55 000"

# 2. Fractionnement : 4 dépôts de 4 100 000 le même jour (16,4 M, chacun < 5 M).
for h in (9, 11, 14, 16):
    op("RC-0003", 4100000, T + timedelta(days=2, hours=h), ville="Porto-Novo")
ATTENDU["RC-0003"] = "seuil réglementaire de cumul (15 M) franchi par fractionnement"

# 3. Espèces au-delà de 20 M en une opération.
op("RC-0004", 21000000, T + timedelta(days=3, hours=10))
ATTENDU["RC-0004"] = "seuil réglementaire espèces (20 M)"

# 4. Heure inhabituelle.
op("RC-0005", 115000, T + timedelta(days=3, hours=2, minutes=40), ville="Abomey-Calavi")
ATTENDU["RC-0005"] = "horaire inhabituel (2 h 40)"

# 5. Juridiction à risque (liste GAFI).
op("RC-0006", 3500000, T + timedelta(days=4, hours=15), type_op="virement", vers="EXT-IR-01", pays="Iran")
ATTENDU["RC-0006"] = "virement vers une juridiction de la liste GAFI"

# 6. Compte collecteur (mule) : 5 dépôts de tiers puis sortie en quelques heures.
for i, src in enumerate(["RC-0008", "RC-0009", "RC-0010", "RC-0011", "RC-0012"]):
    op(src, 300000, T + timedelta(days=5, hours=8, minutes=10 * i), type_op="virement", vers="RC-0007")
op("RC-0007", 900000, T + timedelta(days=5, hours=13), type_op="virement", vers="EXT-01")
op("RC-0007", 550000, T + timedelta(days=5, hours=13, minutes=20), type_op="virement", vers="EXT-02")
ATTENDU["RC-0007"] = "montant très au-dessus du profil ; réseau collecteur (convergence puis sortie) dans l'analyse de la base centrale"

# 7. Rapprochement d'identité : RC-0013 et RC-0014 même NPI, orthographe
#    voisine (même personne, deux caisses) ; RC-0015 nom identique à RC-0013
#    mais autre NPI et autre date de naissance (homonyme à ne PAS fusionner).
ATTENDU["RC-0013/RC-0014"] = "même personne (même NPI) : consolidation du solde"
ATTENDU["RC-0015"] = "homonyme : ne doit pas être fusionné sans décision humaine"

with open(SORTIE / "transactions_recette.csv", "w", newline="", encoding="utf-8") as f:
    w = csv.writer(f, delimiter=";")
    w.writerow(ENTETE)
    w.writerows(lignes)

# Réimport : le dépôt de 500 000 d'AGBO Rosine est annulé par la caisse.
annule = next(l for l in lignes if l[0] == ref_agbo)
with open(SORTIE / "transactions_annulation.csv", "w", newline="", encoding="utf-8") as f:
    w = csv.writer(f, delimiter=";")
    w.writerow(ENTETE)
    w.writerow(annule[:6] + ["reversed"] + annule[7:])

# Dossiers d'ouverture pour la base centrale : PPE réelles (fonctions
# publiques) écrites correctement ou avec des fautes, et membres ordinaires.
DOSSIERS = [
    ("DM-RC-01", "GNASSINGBE", "Faure Essozimna", "1966-06-06", "PPE Togo, nom exact"),
    ("DM-RC-02", "GNASSIGBE", "Faure", None, "PPE Togo, nom mal écrit (lettre manquante)"),
    ("DM-RC-03", "TALLON", "Patrise", "1958-05-01", "PPE Bénin, deux fautes"),
    ("DM-RC-04", "WADAGNY", "Romuald", None, "PPE Bénin, y au lieu de i"),
    ("DM-RC-05", "TALON", "Claudine", None, "membre de famille d'une PPE (épouse)"),
    ("DM-RC-06", "SALL", "Macky", "1961-12-11", "ancienne PPE Sénégal (ancien titulaire)"),
    ("DM-RC-07", "HOUNKANRIN", "Bienvenu", "1990-04-04", "membre ordinaire, aucune correspondance attendue"),
    ("DM-RC-08", "SEGLA", "Ornella", "1995-09-19", "membre ordinaire, aucune correspondance attendue"),
]
with open(SORTIE / "dossiers_recette.sql", "w", encoding="utf-8") as f:
    f.write("-- Dossiers d'ouverture de recette (base centrale de TEST uniquement).\n")
    f.write("-- À jouer après les scripts de central/README.md. Rejouable.\n")
    f.write("-- Puis : compléter et transmettre (front), valider (conformité) ; la\n")
    f.write("-- validation crée le client, comparé aux listes PPE officielles.\n\n")
    for ref, nom, prenoms, naissance, note in DOSSIERS:
        nais = f"'{naissance}'" if naissance else "null"
        f.write(f"-- {note}\n")
        f.write("insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, date_naissance, npi)\n")
        f.write(f"select '{ref}', 'Agence Dantokpa', 'a_completer', '{nom}', '{prenoms}', {nais}, null\n")
        f.write(f"where not exists (select 1 from public.vigie_dossiers where reference = '{ref}');\n\n")

# Corps de dépôt pour l'API (POST /api/v1/transactions).
depot = {
    "clients": [{"compte": "RC-API-01", "nom": "AKPLOGAN", "prenoms": "Sylvain", "dateOuverture": OUVERTURE,
                 "ville": "Cotonou", "profession": "Commerçant", "revenuMensuel": 150000, "identifiant": "1980010101099"}],
    "operations": [
        {"reference": f"RC-API-{i:03d}", "compte": "RC-API-01",
         "date": (datetime(2025, 5, 3) + timedelta(days=21 * i)).strftime("%Y-%m-%d 10:00:00"),
         "type": "depot", "montant": 140000 + 5000 * (i % 4), "canal": "guichet"}
        for i in range(24)
    ] + [{"reference": "RC-API-900", "compte": "RC-API-01", "date": "2026-12-08 10:30:00",
          "type": "depot", "montant": 2500000, "canal": "guichet"}],
}
(SORTIE / "depot_api.json").write_text(json.dumps(depot, ensure_ascii=False, indent=2), encoding="utf-8")
(SORTIE / "attendus.json").write_text(json.dumps(ATTENDU, ensure_ascii=False, indent=2), encoding="utf-8")

print(f"{len(COMPTES)} comptes, {len(lignes)} opérations, {len(DOSSIERS)} dossiers -> {SORTIE}")
