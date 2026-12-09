"""Robot PPE de VIGIE-Coop.

Lit chaque jour les listes officielles de personnes politiquement exposées
(sources.py) des pays que la conformité surveille (onglet PPE du poste), la
base libre Wikidata (wikidata.py, licence CC0 : PPE et leur famille, pour
tous les pays surveillés et les institutions régionales), et, si la
conformité l'a activée, la base ouverte OpenSanctions (opensanctions.py). Il dépose ce qu'il trouve dans la base centrale
(central/ppe-listes.sql), qui le compare aux membres. Le robot ne voit
aucune donnée de client.

Aucune IA ni API externe : pages lues par des lecteurs écrits pour elles,
documents scannés lus par Tesseract (OCR) sur la machine du robot, textes de
nominations lus par des règles (extraction.py, tests_extraction.py).

Variables d'environnement :
  VIGIE_CENTRAL_URL, VIGIE_CENTRAL_CLE  adresse et clé PUBLIQUE de la base ;
  VIGIE_ROBOT_JETON                     jeton du robot (secret du dépôt).

  python robot.py                          lit et dépose ;
  python robot.py --essai                  lit les sources officielles et
                                           affiche, sans rien déposer ;
  python robot.py --essai --opensanctions  idem, avec OpenSanctions ;
  python robot.py --essai --wikidata       idem, avec Wikidata ;
  python robot.py --essai --pays SN,TG     seulement ces pays.
"""

from __future__ import annotations

import json
import os
import sys
import time
import urllib.error
import urllib.request

import opensanctions
import wikidata
from sources import SOURCES, Lecture, Source

AGENT = "VIGIE-Coop-robot-PPE/2.0 (lecture quotidienne des listes officielles de PPE)"
LOT = 500  # personnes par dépôt : la base limite la durée de chaque appel


class ErreurSource(Exception):
    """Erreur de lecture d'une source, déposée telle quelle dans la base."""


# ---------------------------------------------------------------------------
# Réseau
# ---------------------------------------------------------------------------

def telecharger(url: str) -> tuple[bytes, str]:
    """Contenu et type d'une page, trois essais espacés."""
    derniere = ""
    for essai in range(3):
        if essai:
            time.sleep(15 * essai)
        try:
            requete = urllib.request.Request(url, headers={"User-Agent": AGENT, "Accept-Language": "fr"})
            with urllib.request.urlopen(requete, timeout=60) as reponse:
                return reponse.read(), reponse.headers.get("Content-Type", "")
        except urllib.error.HTTPError as e:
            derniere = f"le site répond {e.code}"
            if 400 <= e.code < 500:
                break
        except (urllib.error.URLError, TimeoutError, OSError) as e:
            derniere = f"site injoignable ({getattr(e, 'reason', e)})"
    raise ErreurSource(f"{url} : {derniere}.")


def rpc(fonction: str, parametres: dict) -> object:
    url = os.environ["VIGIE_CENTRAL_URL"].rstrip("/") + f"/rest/v1/rpc/{fonction}"
    cle = os.environ["VIGIE_CENTRAL_CLE"]
    requete = urllib.request.Request(
        url, data=json.dumps(parametres).encode(), method="POST",
        headers={"apikey": cle, "Authorization": f"Bearer {cle}", "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(requete, timeout=120) as reponse:
            return json.loads(reponse.read() or b"null")
    except urllib.error.HTTPError as e:
        raise SystemExit(f"Base centrale : {fonction} refusé ({e.code}) : {e.read().decode(errors='replace')[:300]}")


def deposer(source: dict, personnes: list[dict], erreur: str | None) -> object:
    """Dépose une lecture ; une longue liste part en plusieurs lots."""
    jeton = os.environ["VIGIE_ROBOT_JETON"]
    lots = [personnes[i:i + LOT] for i in range(0, len(personnes), LOT)] or [[]]
    bilan = None
    for numero, lot in enumerate(lots, start=1):
        bilan = rpc("vigie_robot_deposer", {
            "p_jeton": jeton, "p_source": source, "p_personnes": lot, "p_erreur": erreur,
            "p_lot": {"numero": numero, "dernier": numero == len(lots)}})
        if erreur:
            break
    return bilan


# ---------------------------------------------------------------------------
# Passage quotidien
# ---------------------------------------------------------------------------

def lire(source: Source) -> Lecture:
    try:
        return source.lecteur(telecharger)
    except ErreurSource:
        raise
    except ValueError as e:
        raise ErreurSource(str(e))
    except Exception as e:  # page inattendue : les autres sources sont lues quand même
        raise ErreurSource(f"Erreur inattendue en lisant la source ({type(e).__name__} : {str(e)[:200]}).")


def afficher(personnes: list[dict]) -> None:
    for p in personnes:
        print(f"    {p['nom']} — {p['fonction']}" + (f"  [fonction {p['fonction_id']}]" if p.get("fonction_id") else ""))


def main() -> int:
    essai = "--essai" in sys.argv
    avec_wikidata = True
    if essai:
        pays = {s.pays for s in SOURCES} | set(wikidata.PAYS)
        if "--pays" in sys.argv:
            pays = set(sys.argv[sys.argv.index("--pays") + 1].upper().split(","))
        avec_opensanctions = "--opensanctions" in sys.argv
        avec_wikidata = "--wikidata" in sys.argv
    else:
        programme = rpc("vigie_robot_programme", {"p_jeton": os.environ["VIGIE_ROBOT_JETON"]})
        pays = set(programme["pays"])
        avec_opensanctions = bool(programme.get("opensanctions"))
    print(f"Pays surveillés : {', '.join(sorted(pays)) or 'aucun'} ; "
          f"OpenSanctions : {'activée' if avec_opensanctions else 'désactivée'}")

    for source in SOURCES:
        if source.pays not in pays:
            continue
        print(f"- {source.nom}")
        try:
            lecture, erreur = lire(source), None
            print(f"    {len(lecture.personnes)} personne(s) lue(s)")
        except ErreurSource as e:
            lecture, erreur = Lecture([]), str(e)
            print(f"    ERREUR : {erreur}")
        if essai:
            afficher(lecture.personnes)
            continue
        print(f"    base : {deposer(source.description(lecture.url), lecture.personnes, erreur)}")

    if avec_wikidata and pays & (set(wikidata.PAYS) | {wikidata.REGION}):
        print("- Wikidata (base libre, CC0)")
        try:
            par_pays, erreur = wikidata.lire(pays, AGENT), None
        except OSError as e:
            par_pays, erreur = {}, str(e)
            print(f"    ERREUR : {erreur}")
        for code in sorted(pays & (set(wikidata.PAYS) | {wikidata.REGION})):
            personnes = par_pays.get(code, [])
            print(f"  {code} : {len(personnes)} personne(s)")
            if essai:
                afficher(personnes[:10])
                continue
            print(f"    base : {deposer(wikidata.description(code), personnes, erreur)}")

    pays_os = {c for c in pays if c != wikidata.REGION}  # OpenSanctions : pays seulement
    if avec_opensanctions and pays_os:
        print("- OpenSanctions")
        try:
            par_pays, erreur = opensanctions.lire(pays_os, AGENT), None
        except (urllib.error.URLError, TimeoutError, OSError) as e:
            par_pays, erreur = {}, f"Téléchargement d'OpenSanctions impossible ({getattr(e, 'reason', e)})."
            print(f"    ERREUR : {erreur}")
        for code in sorted(pays_os):
            personnes = par_pays.get(code, [])
            print(f"  {code} : {len(personnes)} personne(s)")
            if essai:
                afficher(personnes[:15])
                continue
            print(f"    base : {deposer(opensanctions.description(code), personnes, erreur)}")

    for code in sorted(pays - {s.pays for s in SOURCES}):
        print(f"- {code} : pas encore de source officielle lue directement (Wikidata et OpenSanctions seulement).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
