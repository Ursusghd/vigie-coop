"""Base ouverte OpenSanctions : personnes politiquement exposées du monde
entier (environ 730 000, 238 sources), en un fichier CSV publié chaque jour,
sans clé ni inscription.

Licence : CC BY-NC 4.0. Gratuite pour un usage non commercial (test,
démonstration, challenge) ; OpenSanctions considère le contrôle des clients
d'une institution financière comme un usage commercial : une licence est
nécessaire avant l'usage réel (tarif réduit pour les organisations à but non
lucratif : https://www.opensanctions.org/licensing/). La conformité l'active
ou la désactive dans l'onglet PPE du poste ; désactivée, ses données sont
effacées de la base et le robot ne la télécharge plus.

Le robot ne garde que les personnes des pays surveillés.
"""

from __future__ import annotations

import csv
import io
import re
import shutil
import tempfile
import urllib.request

URL = "https://data.opensanctions.org/datasets/latest/peps/targets.simple.csv"
PAGE = "https://www.opensanctions.org/datasets/peps/"

# Noms des listes d'origine les plus fréquentes, en français.
LISTES = {
    "Wikidata Politically Exposed Persons": "PPE recensée par Wikidata",
    "Wikidata Persons in Relevant Categories": "personnalité politique recensée par Wikidata",
    "Wikidata State Enterprise, Institution and Party Leadership":
        "dirigeant d'entreprise publique, d'institution ou de parti (Wikidata)",
    "US CIA World Leaders": "dirigeant (liste « World Leaders » de la CIA)",
    "MySociety's EveryPolitician Legislators": "parlementaire (EveryPolitician)",
    "UN Heads of State, Heads of Government and Ministers for Foreign Affairs":
        "chef d'État, de gouvernement ou ministre des Affaires étrangères (liste de l'ONU)",
}
SANS_INTERET = {"PEP position annotations by OpenSanctions"}


def description(pays: str) -> dict:
    return {"id": f"opensanctions-{pays.lower()}", "pays": pays,
            "nom": "OpenSanctions — personnes politiquement exposées (base ouverte, licence CC BY-NC 4.0)",
            "url": PAGE, "methode": "base_ouverte", "fonction_id": None, "cumulatif": False}


def _liste(nom: str) -> str:
    if nom in LISTES:
        return LISTES[nom]
    m = re.fullmatch(r"(.+?) Members of the (?:National Assembly|Parliament|House of Representatives|Senate)", nom)
    return f"parlementaire ({m.group(1)})" if m else nom


def fonction(listes: str) -> str:
    noms = [_liste(x.strip()) for x in listes.split(";") if x.strip() and x.strip() not in SANS_INTERET]
    return ("Recensée par OpenSanctions : " + "; ".join(noms or ["liste de PPE"]))[:300]


def lire(pays: set[str], agent: str) -> dict[str, list[dict]]:
    """Personnes des pays demandés (codes ISO en capitales), par pays."""
    voulus = {p.lower(): p for p in pays}
    resultat: dict[str, list[dict]] = {p: [] for p in pays}
    with tempfile.TemporaryFile() as fichier:
        requete = urllib.request.Request(URL, headers={"User-Agent": agent})
        with urllib.request.urlopen(requete, timeout=300) as reponse:
            shutil.copyfileobj(reponse, fichier, 1 << 20)
        fichier.seek(0)
        csv.field_size_limit(1 << 24)
        for ligne in csv.DictReader(io.TextIOWrapper(fichier, encoding="utf-8", newline="")):
            if ligne["schema"] != "Person":
                continue
            for code in {c for c in ligne["countries"].split(";")} & voulus.keys():
                resultat[voulus[code]].append({
                    "nom": ligne["name"][:200],
                    "fonction": fonction(ligne["dataset"]),
                    "extrait": f"Fiche OpenSanctions {ligne['id']}",
                    "url": f"https://www.opensanctions.org/entities/{ligne['id']}/",
                    "naissance": ";".join(d for d in ligne["birth_date"].split(";") if d)[:60] or None,
                    "alias": [a[:200] for a in ligne["aliases"].split(";") if a.strip()][:10],
                })
    return resultat
