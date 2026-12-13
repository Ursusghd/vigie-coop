"""Contrôle indépendant du jeu MEDJI. Ne lance pas le moteur Rust."""
import csv
from itertools import accumulate
from pathlib import Path
from statistics import quantiles

source = Path(__file__).resolve().parents[1] / "docs/exemples/medji_transactions.csv"
with source.open(encoding="utf-8-sig", newline="") as fichier:
    lignes = sorted(csv.DictReader(fichier, delimiter=";"), key=lambda r: r["occurred_at"])

def verifier(libelle, observe, attendu):
    if observe != attendu:
        raise SystemExit(f"ÉCHEC — {libelle} : {observe} au lieu de {attendu}")
    print(f"OK — {libelle} : {observe}")

verifier("Opérations", len(lignes), 25)
verifier("Références distinctes", len({r["reference"] for r in lignes}), 25)
verifier("Opérations MEDJI validées en XOF", sum(
    (r["source_account_number"], r["status"], r["currency"])
    == ("CF-914900", "posted", "XOF") for r in lignes), 25)
historique = [int(r["amount"]) for r in lignes if "2025-05" <= r["occurred_at"][:7] <= "2026-07"]
jour = [int(r["amount"]) for r in lignes if r["operation_type"] == "depot" and r["occurred_at"][:10] == "2026-09-18"]
verifier("Historique de référence", len(historique), 17)
verifier("Dépôts du 18 septembre", len(jour), 7)
q1, _, q3 = quantiles(historique, method="inclusive")
seuil = q3 + 3 * (q3 - q1)
verifier("Seuil Q3 + 3 × IQR en FCFA", seuil, 365000)
cumuls = list(accumulate(jour))
verifier("Cumul au deuxième dépôt", cumuls[1], 425000)
verifier("Total de la journée", cumuls[-1], 1595000)
verifier("Dépôts dépassant individuellement le seuil", sum(x > seuil for x in jour), 0)
verifier("Cumuls dépassant le seuil", sum(x > seuil for x in cumuls), 6)
