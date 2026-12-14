"""Génère les lots d'essai d'import (docs/recette/lots) et le script SQL qui
crée leurs comptes dans la base centrale.

Tout est fictif. Résultat identique à chaque exécution (graine fixe par lot).

    python docs/recette/lots/generer_lots.py

Chaque lot contient, à importer dans cet ordre :
    0_comptes.csv            comptes du lot (type : comptes)
    1_comptes_mules.csv      collecte puis dispersion par un compte mule
    2_import_max.csv         10 000 opérations sur 60 comptes (import en volume)
    3_seuil_journalier.csv   une opération de 12 000 000 FCFA sur un compte connu
    4_compte_inexistant.csv  une opération sur un compte absent de la base centrale
"""

import csv
import random
from datetime import date, datetime, timedelta
from pathlib import Path

ICI = Path(__file__).resolve().parent
RACINE = ICI.parents[2]

LOTS = [("lot1", "L1", 1), ("lot2", "L2", 2), ("lot3", "L3", 3), ("lot_finale", "LF", 9)]

EN_TETE_COMPTES = ["account_number", "owner_identifier", "owner_name", "party_type", "opened_at",
                   "status", "city", "profession", "activity", "monthly_income"]
EN_TETE_OPS = ["reference", "source_account_number", "destination_account_number", "amount", "currency",
               "occurred_at", "status", "operation_type", "channel", "city", "counterparty_country"]

NOMS = ["AHOUANSOU", "AKPLOGAN", "ASSOGBA", "BOKO", "DAGBA", "DOSSOU-YOVO", "GANDONOU", "GBAGUIDI",
        "HOUNGBEDJI", "HOUNSA", "KIKI", "KOUTON", "LALEYE", "MEDEGAN", "NOUDEHOU", "OGOUBIYI",
        "SOSSA", "TOFFA", "VODOUNON", "ZOUNON", "AGBOTON", "ALLAGBE", "DJIDONOU", "FANOU",
        "GNANSOUNOU", "HOUESSOU", "KOUDJO", "MIGNANWANDE", "SEWADE", "TOSSOU"]
PRENOMS = ["Aurore", "Bienvenu", "Chimène", "Déo-Gratias", "Edwige", "Fortuné", "Gisèle", "Honorat",
           "Ines", "Jocelyn", "Kévin", "Léontine", "Mathias", "Noëlie", "Odilon", "Prudence",
           "Rodolphe", "Sabine", "Thierry", "Ulrich", "Victoire", "Wilfried", "Yollande", "Zacharie"]
VILLES = ["Cotonou", "Abomey-Calavi", "Porto-Novo", "Bohicon", "Parakou", "Ouidah", "Lokossa"]
METIERS = [("Commerçante", "Vente de pagnes", 350000), ("Menuisier", "Atelier de menuiserie", 220000),
           ("Couturière", "Atelier de couture", 150000), ("Transporteur", "Transport de marchandises", 400000),
           ("Enseignant", "Enseignement privé", 180000), ("Restauratrice", "Maquis et restauration", 260000),
           ("Mécanicien", "Garage automobile", 200000), ("Vendeuse de vivriers", "Marché Dantokpa", 120000)]


def nom_complet(r):
    return f"{r.choice(NOMS)} {r.choice(PRENOMS)}"


def heure(r, debut=8, fin=17):
    return f"{r.randint(debut, fin - 1):02d}:{r.randint(0, 59):02d}:00"


def ecrire(chemin, en_tete, lignes):
    chemin.parent.mkdir(parents=True, exist_ok=True)
    with chemin.open("w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, delimiter=";", lineterminator="\n")
        w.writerow(en_tete)
        w.writerows(lignes)


def generer_lot(dossier, prefixe, graine):
    r = random.Random(f"vigie-lots-{graine}")
    comptes, mules, volume = [], [], []
    ident = iter(range(1, 10_000))

    def compte(numero, nom, ouvert, ville, metier, activite, revenu):
        comptes.append([numero, f"9{graine}{next(ident):011d}", nom, "personne physique", ouvert,
                        "actif", ville, metier, activite, revenu])

    # --- Compte mule : un étudiant reçoit de 6 émetteurs en une matinée,
    # redistribue le lendemain à 5 bénéficiaires qui retirent aussitôt.
    jour = date(2026, 12, 10)
    mule = f"{prefixe}-MULE-01"
    compte(mule, nom_complet(r), "2026-09-14", "Cotonou", "Étudiant", "Études universitaires", 40000)
    emetteurs = [f"{prefixe}-EM-{i:02d}" for i in range(1, 7)]
    beneficiaires = [f"{prefixe}-BEN-{i:02d}" for i in range(1, 6)]
    for n in emetteurs:
        m = r.choice(METIERS)
        compte(n, nom_complet(r), "2024-03-04", r.choice(VILLES), m[0], m[1], m[2])
    for n in beneficiaires:
        compte(n, nom_complet(r), "2026-10-0" + str(r.randint(1, 9)), "Cotonou", "Sans emploi", "Petits travaux", 30000)

    ref = iter(range(1, 100_000))
    # Petite activité habituelle de l'étudiant (dépôts de la famille).
    for mois in (9, 10, 11):
        j = datetime(2026, mois, r.randint(15, 27))
        mules.append([f"{prefixe}-MU-{next(ref):05d}", mule, mule, r.randrange(15000, 40001, 500), "XOF",
                      f"{j:%Y-%m-%d} {heure(r)}", "posted", "depot", "guichet", "Cotonou", ""])
    collecte = 0
    for i, e in enumerate(emetteurs):
        montant = r.randrange(380000, 430001, 5000)
        collecte += montant
        mules.append([f"{prefixe}-MU-{next(ref):05d}", e, mule, montant, "XOF",
                      f"{jour:%Y-%m-%d} {8 + i:02d}:{r.randint(0, 59):02d}:00", "posted", "virement", "mobile",
                      "Cotonou", ""])
    lendemain = jour + timedelta(days=1)
    part = collecte * 0.95 / len(beneficiaires)
    for i, b in enumerate(beneficiaires):
        montant = int(round(part / 5000) * 5000)
        h = 9 + i
        mules.append([f"{prefixe}-MU-{next(ref):05d}", mule, b, montant, "XOF",
                      f"{lendemain:%Y-%m-%d} {h:02d}:05:00", "posted", "virement", "mobile", "Cotonou", ""])
        mules.append([f"{prefixe}-MU-{next(ref):05d}", b, b, montant - 5000, "XOF",
                      f"{lendemain:%Y-%m-%d} {h + 2:02d}:30:00", "posted", "retrait", "guichet", "Cotonou", ""])

    # --- Dépassement du seuil journalier : un dépôt unique de 12 000 000.
    seuil = f"{prefixe}-SEUIL-01"
    compte(seuil, nom_complet(r), "2024-06-10", "Cotonou", "Commerçante", "Vente de pagnes", 450000)
    seuil_ops = [[f"{prefixe}-SJ-00001", seuil, seuil, 12000000, "XOF", "2026-12-12 10:30:00", "posted",
                  "depot", "guichet", "Cotonou", ""]]

    # --- Compte inexistant : le compte n'est ni dans 0_comptes.csv ni dans
    # la base centrale ; la ligne doit être rejetée.
    inconnu_ops = [[f"{prefixe}-CI-00001", f"{prefixe}-INCONNU-01", f"{prefixe}-INCONNU-01", 750000, "XOF",
                    "2026-12-12 11:00:00", "posted", "depot", "guichet", "Cotonou", ""]]

    # --- Import en volume : 60 comptes, 10 000 opérations sur 20 mois.
    clients = [f"{prefixe}-MAX-{i:03d}" for i in range(1, 61)]
    profils = {}
    for n in clients:
        m = r.choice(METIERS)
        compte(n, nom_complet(r), "2025-04-01", r.choice(VILLES), m[0], m[1], m[2])
        profils[n] = (m[2] * 0.15, m[2] * 0.9, comptes[-1][6])
    debut, fin = date(2025, 4, 1), date(2026, 12, 9)
    jours = (fin - debut).days
    anomalies = {clients[4]: 3_500_000, clients[17]: 4_200_000, clients[33]: 2_800_000}
    while len(volume) < 10_000 - len(anomalies):
        n = r.choice(clients)
        mini, maxi, ville = profils[n]
        j = debut + timedelta(days=r.randrange(jours))
        if j.weekday() == 6:
            j += timedelta(days=1)
        montant = int(round(r.uniform(mini, maxi) / 500) * 500)
        tirage = r.random()
        if tirage < 0.5:
            src, dst, typ, canal, pays = n, n, "depot", r.choice(["guichet", "agent"]), ""
        elif tirage < 0.8:
            src, dst, typ, canal, pays = n, n, "retrait", "guichet", ""
        elif tirage < 0.95:
            src, dst, typ, canal, pays = n, r.choice([c for c in clients if c != n]), "virement", "mobile", ""
        else:
            src, dst, typ, canal, pays = n, f"EXT-{r.randint(1, 40):03d}", "virement", "agent", ""
        volume.append([f"{prefixe}-MX-{len(volume) + 1:05d}", src, dst, montant, "XOF",
                       f"{j:%Y-%m-%d} {heure(r)}", "posted", typ, canal, ville, pays])
    for n, montant in anomalies.items():
        volume.append([f"{prefixe}-MX-{len(volume) + 1:05d}", n, n, montant, "XOF",
                       f"2026-12-08 {heure(r)}", "posted", "depot", "guichet", profils[n][2], ""])
    volume.sort(key=lambda l: l[5])

    racine = ICI / dossier
    ecrire(racine / "0_comptes.csv", EN_TETE_COMPTES, comptes)
    ecrire(racine / "1_comptes_mules.csv", EN_TETE_OPS, mules)
    ecrire(racine / "2_import_max.csv", EN_TETE_OPS, volume)
    ecrire(racine / "3_seuil_journalier.csv", EN_TETE_OPS, seuil_ops)
    ecrire(racine / "4_compte_inexistant.csv", EN_TETE_OPS, inconnu_ops)
    return racine / "0_comptes.csv"


def lire_comptes(chemin):
    with chemin.open(encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter=";"))


def sql_texte(v):
    return "null" if v in (None, "") else "'" + str(v).replace("'", "''") + "'"


def decouper(nom):
    mots = nom.split()
    tete = [m for m in mots if m.isupper()] or mots[:1]
    n = len(tete)
    return " ".join(mots[:n]), " ".join(mots[n:])


def generer_sql(fichiers):
    lignes = []
    for f in fichiers:
        for c in lire_comptes(f):
            morale = "morale" in c["party_type"].lower()
            nom, prenoms = (c["owner_name"], "") if morale else decouper(c["owner_name"])
            revenu = (c.get("monthly_income") or "").strip()
            activite = (c.get("activity") or c.get("profession") or "").strip()
            lignes.append("(" + ", ".join([
                sql_texte(c["account_number"]), sql_texte(c["owner_identifier"]), sql_texte(c["owner_name"]),
                "true" if morale else "false", sql_texte(nom), sql_texte(prenoms),
                sql_texte(c["opened_at"]), sql_texte(c.get("city") or "Cotonou"),
                sql_texte(c.get("profession") or ""), sql_texte(activite),
                revenu if revenu.isdigit() else "null"]) + ")")
    sources = ", ".join(str(f.relative_to(RACINE)).replace("\\", "/") for f in fichiers)
    return f"""-- VIGIE-Coop : comptes des fichiers d'import créés dans la base centrale.
--
-- Généré par docs/recette/lots/generer_lots.py. TOUT est fictif.
-- Sources : {sources}
--
-- Sans ces comptes, le poste rejette à l'import les opérations qui les
-- concernent (compte absent de la base centrale). Un client par titulaire
-- (même identifiant = même client), un compte courant par numéro.
-- Rejouable : une seconde exécution n'ajoute rien.

begin;

create temp table t_comptes (
  compte text, identifiant text, titulaire text, morale boolean, nom text, prenoms text,
  ouvert date, ville text, profession text, activite text, revenu bigint) on commit drop;

insert into t_comptes values
  {(","+chr(10)+"  ").join(lignes)};

insert into public.companies (client_number, legal_name, legal_form, city, sector, kyc_status, kyc_last_review,
                              kyc_next_review, aml_risk_level, is_pep_related, onboarding_date)
select distinct on (identifiant) 'IMP-' || identifiant, titulaire,
       case when morale then 'Personne morale' else 'Particulier' end, ville, nullif(activite, ''),
       'approved', ouvert, ouvert + 730, 'low', false, ouvert
  from t_comptes order by identifiant, ouvert
on conflict (client_number) do nothing;

insert into public.vigie_membres (company_id, nom, prenoms, npi, profession, revenu_mensuel_declare, est_ppe)
select distinct on (c.id) c.id, t.nom, t.prenoms, t.identifiant, nullif(t.profession, ''), t.revenu, false
  from t_comptes t join public.companies c on c.client_number = 'IMP-' || t.identifiant
 where not t.morale
 order by c.id, t.ouvert
on conflict (company_id) do nothing;

insert into public.accounts (company_id, account_number, account_type, label, balance, available_balance, opened_on)
select c.id, t.compte, 'current', 'Compte courant', 0, 0, t.ouvert
  from t_comptes t join public.companies c on c.client_number = 'IMP-' || t.identifiant
on conflict (account_number) do nothing;

select count(*) filter (where a.account_number is not null) as comptes_presents, count(*) as comptes_attendus
  from t_comptes t left join public.accounts a on a.account_number = t.compte;

commit;
"""


def main():
    fichiers = [RACINE / "docs/recette/donnees/comptes_recette.csv",
                RACINE / "docs/exemples/comptes.csv",
                RACINE / "docs/exemples/medji_comptes.csv"]
    for dossier, prefixe, graine in LOTS:
        fichiers.append(generer_lot(dossier, prefixe, graine))
    sortie = RACINE / "docs/recette/donnees/comptes_centraux_imports.sql"
    sortie.write_text(generer_sql(fichiers), encoding="utf-8", newline="\n")
    print(f"{len(LOTS)} lots dans {ICI}")
    print(f"SQL : {sortie}")


if __name__ == "__main__":
    main()
