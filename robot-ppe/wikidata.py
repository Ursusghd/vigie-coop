"""Wikidata : base de connaissances libre, licence CC0 (domaine public :
réutilisation libre, même commerciale, sans licence à acheter).

Le robot y lit, pour chaque pays surveillé, les personnes vivantes qui
occupent ou ont occupé un poste rattaché au pays (propriété « position
occupée », P39) : chefs d'État, ministres, parlementaires, hautes
juridictions, ambassadeurs… Chaque poste est classé dans le référentiel des
11 fonctions de la loi uniforme (classer_poste) ; un poste qui n'en relève
pas (maire, préfet…) est ignoré. S'y ajoutent les membres de la famille
(conjoint, enfants, parents, frères et sœurs) de ces personnes, et, pour la
zone « institutions régionales », les dirigeants de la BCEAO, de la BOAD,
de l'UEMOA et de l'AMF-UMOA.

Les données viennent du moteur QLever (Université de Fribourg), copie de
Wikidata mise à jour régulièrement et sans clé ; à défaut, du service
officiel de Wikidata. Quatre requêtes par passage, espacées : les deux
services limitent les rafales.
"""

from __future__ import annotations

import json
import re
import time
import urllib.error
import urllib.parse
import urllib.request

from extraction import classer

POINTS = ["https://qlever.dev/api/wikidata", "https://query.wikidata.org/sparql"]
PAGE = "https://www.wikidata.org/"
LICENCE = "Wikidata, base libre (licence CC0)"

# Pays surveillables -> élément Wikidata.
PAYS = {"BJ": "Q962", "BF": "Q965", "CI": "Q1008", "GW": "Q1007", "ML": "Q912", "NE": "Q1032", "SN": "Q1041",
        "TG": "Q945", "NG": "Q1033", "GH": "Q117"}
# Institutions régionales (code de zone XU) : BCEAO, BOAD, UEMOA, AMF-UMOA.
REGION = "XU"
INSTITUTIONS = {"Q620942": "BCEAO", "Q2883427": "BOAD", "Q1929699": "UEMOA", "Q123600865": "AMF-UMOA"}

PREFIXES = """PREFIX wd: <http://www.wikidata.org/entity/>
PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX p: <http://www.wikidata.org/prop/>
PREFIX ps: <http://www.wikidata.org/prop/statement/>
PREFIX pq: <http://www.wikidata.org/prop/qualifier/>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX skos: <http://www.w3.org/2004/02/skos/core#>
"""

LIENS = {"P26": "conjoint(e)", "P40": "enfant", "P22": "père", "P25": "mère", "P3373": "frère ou sœur"}


def description(pays: str) -> dict:
    nom = (f"{LICENCE} — dirigeants des institutions régionales (BCEAO, BOAD, UEMOA, AMF-UMOA)" if pays == REGION
           else f"{LICENCE} — personnes ayant occupé une fonction de PPE, et leur famille")
    return {"id": f"wikidata-{pays.lower()}", "pays": pays, "nom": nom, "url": PAGE, "methode": "wikidata",
            "fonction_id": None, "cumulatif": False}


# ---------------------------------------------------------------------------
# Classement d'un poste
# ---------------------------------------------------------------------------

_REGLES: list[tuple[int, str]] = [
    (5, r"assembl[ée]e nationale|s[ée]nat\b|parlement|\bd[ée]put[ée]|s[ée]nateur|parlementaire|national assembly|"
        r"\bparliament|\bsenat|\bdeputy\b|legislat|speaker of"),
    (6, r"cour constitutionnelle|conseil constitutionnel|cour supr[eê]me|haute cour de justice|cour de cassation|"
        r"conseil d'[ée]tat|constitutional (court|council)|supreme court|high court of justice|court of cassation"),
    (7, r"cour des comptes|banque centrale|\bbceao\b|central bank|court of (audit|accounts)"),
    (8, r"ambassad|nonce apostolique|apostolic nuncio|haut[- ]commissaire|high commissioner|consul g[ée]n[ée]ral|"
        r"consul general|charg[ée] d'affaires"),
    (9, r"chef d'[ée]tat[- ]major|chief of (the )?(general |defen[cs]e |army )?staff|g[ée]n[ée]ral d'arm[ée]e"),
    (3, r"secr[ée]taire g[ée]n[ée]ral (de la pr[ée]sidence|du gouvernement)|secretary[- ]general (of|to) the "
        r"(presidency|government)"),
    (1, r"pr[ée]sident de la r[ée]publique|chef de l'[ée]tat|vice-pr[ée]sident (de la r[ée]publique|du (b[ée]nin|"
        r"burkina|s[ée]n[ée]gal|togo|niger|mali|ghana|nigeria))|premier ministre|^ministre|ministre d'[ée]tat|"
        r"ministre d[ée]l[ée]gu[ée]|secr[ée]taire d'[ée]tat|garde des sceaux|^minist[eè]re|president of (the "
        r"republic|benin|burkina|senegal|togo|niger|mali|ghana|nigeria|c[oô]te|guinea)|head of state|vice[- ]president "
        r"of|prime minister|^minister|secretary of state"),
]
_SOMMET = r"pr[ée]sident de la r[ée]publique|president of|head of state|premier ministre|prime minister"
_EXCLUS = r"\b(maire|mayor|pr[ée]fet|prefect|gouverneur de (la )?r[ée]gion|regional governor|conseiller municipal|" \
          r"premi[eè]re dame|first lady|[ée]v[eê]que|bishop|recteur|rector)\b"


def classer_poste(fr: str | None, en: str | None) -> int | None:
    """Poste Wikidata (libellés français et anglais) -> fonction 1 à 11, ou None."""
    libelles = " | ".join(x for x in (fr, en) if x).lower()
    if not libelles or re.search(_EXCLUS, libelles):
        return None
    for numero, motif in _REGLES:
        for libelle in (fr, en):
            if libelle and re.search(motif, libelle.lower()):
                return numero
    return classer(fr) if fr else None


# ---------------------------------------------------------------------------
# Requêtes
# ---------------------------------------------------------------------------

def _requete(sparql: str, agent: str) -> list[dict]:
    """Résultat d'une requête SPARQL (QLever, sinon Wikidata), en lignes {variable: valeur}."""
    corps = urllib.parse.urlencode({"query": PREFIXES + sparql}).encode()
    erreurs = []
    for point in POINTS:
        for essai in range(3):
            requete = urllib.request.Request(point, data=corps, method="POST", headers={
                "User-Agent": agent, "Accept": "application/sparql-results+json",
                "Content-Type": "application/x-www-form-urlencoded"})
            try:
                with urllib.request.urlopen(requete, timeout=180) as reponse:
                    lignes = json.loads(reponse.read())["results"]["bindings"]
                time.sleep(5)  # pas de rafale
                return [{k: v["value"] for k, v in ligne.items()} for ligne in lignes]
            except urllib.error.HTTPError as e:
                attente = e.headers.get("Retry-After", "") if e.headers else ""
                erreurs.append(f"{urllib.parse.urlsplit(point).netloc} répond {e.code}")
                if e.code == 429 and attente.isdigit() and int(attente) <= 120:
                    time.sleep(int(attente) + 1)
                    continue
                if e.code in (429, 500, 502, 503, 504):
                    time.sleep(20 * (essai + 1))
                    continue
                break
            except (urllib.error.URLError, TimeoutError, OSError, ValueError, KeyError) as e:
                erreurs.append(f"{urllib.parse.urlsplit(point).netloc} injoignable ({getattr(e, 'reason', e)})")
                time.sleep(10)
    raise OSError("Wikidata indisponible : " + " ; ".join(erreurs[-4:]))


def _qid(uri: str) -> str:
    return uri.rsplit("/", 1)[-1]


def _valeurs(qids: list[str]) -> str:
    return " ".join(f"wd:{q}" for q in qids)


def _annee(valeur: str | None) -> str:
    m = re.match(r"-?(\d{4})", valeur or "")
    return m.group(1) if m else ""


def _periode(debut: str, fin: str) -> str:
    d, f = _annee(debut), _annee(fin)
    if d and f:
        return f"{d}–{f}" if d != f else d
    if f:
        return f"jusqu'en {f}"
    return f"depuis {d}" if d else ""


def _postes_pays(codes: list[str], agent: str) -> list[dict]:
    pays = {PAYS[c]: c for c in codes if c in PAYS}
    if not pays:
        return []
    return [dict(l, pays=pays[_qid(l["pays"])]) for l in _requete(f"""
SELECT ?pays ?p ?pos ?posFr ?posEn ?debut ?fin WHERE {{
  VALUES ?pays {{ {_valeurs(list(pays))} }}
  {{ ?pos wdt:P1001 ?pays }} UNION {{ ?pos wdt:P17 ?pays }}
  ?p p:P39 ?st . ?st ps:P39 ?pos . ?p wdt:P31 wd:Q5 .
  FILTER NOT EXISTS {{ ?p wdt:P570 ?deces }}
  OPTIONAL {{ ?st pq:P580 ?debut }} OPTIONAL {{ ?st pq:P582 ?fin }}
  OPTIONAL {{ ?pos rdfs:label ?posFr FILTER(lang(?posFr) = "fr") }}
  OPTIONAL {{ ?pos rdfs:label ?posEn FILTER(lang(?posEn) = "en") }}
}}""", agent)]


def _postes_region(agent: str) -> list[dict]:
    """Titulaires des postes qui dirigent les institutions, et dirigeants
    déclarés de l'institution (président, directeur général)."""
    lignes = _requete(f"""
SELECT ?org ?orgFr ?p ?pos ?posFr ?posEn ?rel ?debut ?fin WHERE {{
  VALUES ?org {{ {_valeurs(list(INSTITUTIONS))} }}
  {{ ?pos wdt:P2389 ?org . ?p p:P39 ?st . ?st ps:P39 ?pos .
     OPTIONAL {{ ?st pq:P580 ?debut }} OPTIONAL {{ ?st pq:P582 ?fin }}
     OPTIONAL {{ ?pos rdfs:label ?posFr FILTER(lang(?posFr) = "fr") }}
     OPTIONAL {{ ?pos rdfs:label ?posEn FILTER(lang(?posEn) = "en") }} }}
  UNION
  {{ VALUES ?rel {{ p:P488 p:P169 }} ?org ?rel ?st . ?st ?ps ?p . FILTER(?ps IN (ps:P488, ps:P169))
     OPTIONAL {{ ?st pq:P580 ?debut }} OPTIONAL {{ ?st pq:P582 ?fin }} }}
  ?p wdt:P31 wd:Q5 .
  FILTER NOT EXISTS {{ ?p wdt:P570 ?deces }}
  OPTIONAL {{ ?org rdfs:label ?orgFr FILTER(lang(?orgFr) = "fr") }}
}}""", agent)
    resultat = []
    for l in lignes:
        sigle = INSTITUTIONS.get(_qid(l["org"]), l.get("orgFr", ""))
        if "posFr" not in l and "posEn" not in l:
            titre = "Président" if l.get("rel", "").endswith("P488") else "Directeur général"
            l["posFr"] = f"{titre} de la {sigle}" if sigle != "UEMOA" else f"{titre} de l'UEMOA"
        l["pos"] = l.get("pos", l["org"])
        l["pays"] = REGION
        l["region"] = sigle
        resultat.append(l)
    return resultat


def _familles(qids: list[str], agent: str) -> list[dict]:
    if not qids:
        return []
    return _requete(f"""
SELECT ?ppe ?lien ?p WHERE {{
  VALUES ?ppe {{ {_valeurs(qids)} }}
  VALUES ?lien {{ {" ".join("wdt:" + l for l in LIENS)} }}
  ?ppe ?lien ?p . ?p wdt:P31 wd:Q5 .
  FILTER NOT EXISTS {{ ?p wdt:P570 ?deces }}
}}""", agent)


def _identites(qids: list[str], agent: str) -> dict[str, dict]:
    """Nom (français, sinon anglais, sinon toutes langues), autres noms, années de naissance."""
    identites: dict[str, dict] = {}
    for i in range(0, len(qids), 2000):
        for l in _requete(f"""
SELECT ?p ?nomFr ?nomEn ?nomMul ?naissance (GROUP_CONCAT(DISTINCT ?autre; separator="|") AS ?alias) WHERE {{
  VALUES ?p {{ {_valeurs(qids[i:i + 2000])} }}
  OPTIONAL {{ ?p rdfs:label ?nomFr FILTER(lang(?nomFr) = "fr") }}
  OPTIONAL {{ ?p rdfs:label ?nomEn FILTER(lang(?nomEn) = "en") }}
  OPTIONAL {{ ?p rdfs:label ?nomMul FILTER(lang(?nomMul) = "mul") }}
  OPTIONAL {{ ?p wdt:P569 ?naissance }}
  OPTIONAL {{ ?p skos:altLabel ?autre FILTER(lang(?autre) IN ("fr", "en")) }}
}} GROUP BY ?p ?nomFr ?nomEn ?nomMul ?naissance""", agent):
            q = _qid(l["p"])
            ident = identites.setdefault(q, {"noms": [], "naissances": set()})
            for n in (l.get("nomFr"), l.get("nomEn"), l.get("nomMul"), *(l.get("alias") or "").split("|")):
                if n and n.strip() and n.strip() not in ident["noms"]:
                    ident["noms"].append(n.strip())
            if _annee(l.get("naissance")):
                ident["naissances"].add(_annee(l.get("naissance")))
    return identites


# ---------------------------------------------------------------------------
# Lecture
# ---------------------------------------------------------------------------

def lire(pays: set[str], agent: str) -> dict[str, list[dict]]:
    """Personnes par pays demandé (et XU pour les institutions régionales)."""
    codes = sorted(c for c in pays if c in PAYS)
    lignes = _postes_pays(codes, agent) + (_postes_region(agent) if REGION in pays else [])

    # Postes retenus par personne et par pays.
    postes: dict[tuple[str, str], list[dict]] = {}
    for l in lignes:
        numero = 7 if l.get("region") == "BCEAO" else classer_poste(l.get("posFr"), l.get("posEn"))
        if numero is None and not l.get("region"):
            continue
        libelle = (l.get("posFr") or l.get("posEn") or "").strip()
        if not libelle:
            continue
        libelle = libelle[0].upper() + libelle[1:]
        if l.get("region") and l["region"] not in libelle and l["region"] != "UEMOA":
            libelle = f"{libelle} ({l['region']})"
        poste = {"libelle": libelle, "fonction_id": numero, "debut": l.get("debut", ""), "fin": l.get("fin", "")}
        liste = postes.setdefault((_qid(l["p"]), l["pays"]), [])
        # Même poste lu deux fois (poste occupé et dirigeant déclaré de l'institution) : gardé une fois.
        if not any(_annee(x["debut"]) == _annee(poste["debut"]) and _annee(x["fin"]) == _annee(poste["fin"])
                   and (x["libelle"] == poste["libelle"] or l.get("region")) for x in liste):
            liste.append(poste)

    ppe = sorted({q for q, _ in postes})
    familles = _familles(ppe, agent) if ppe else []
    proches = sorted({_qid(f["p"]) for f in familles} - set(ppe))
    identites = _identites(ppe + proches, agent) if ppe else {}

    resultat: dict[str, list[dict]] = {c: [] for c in pays}
    for (q, code), liste in postes.items():
        ident = identites.get(q)
        if not ident or not ident["noms"]:
            continue
        # Postes en cours d'abord, puis les plus récents.
        liste.sort(key=lambda x: (bool(x["fin"]), x["fonction_id"] is None, "-" + (x["fin"] or x["debut"])))
        textes = [f"{x['libelle']} ({_periode(x['debut'], x['fin'])})" if _periode(x["debut"], x["fin"])
                  else x["libelle"] for x in liste[:3]]
        resultat[code].append(_personne(q, ident, "; ".join(textes), liste[0]["fonction_id"],
                                        f"Wikidata {q} : poste occupé (P39) « {liste[0]['libelle']} »"))

    noms_ppe = {q: identites[q]["noms"][0] for q in ppe if q in identites and identites[q]["noms"]}
    vus: set[tuple[str, str]] = set()
    for f in familles:
        q, parent, lien = _qid(f["p"]), _qid(f["ppe"]), _qid(f["lien"])
        ident = identites.get(q)
        if q in ppe or not ident or not ident["noms"] or parent not in noms_ppe:
            continue
        for code in sorted({c for (x, c) in postes if x == parent}):
            if (q, code) in vus:
                continue
            vus.add((q, code))
            # Fonction la plus haute du parent (chef d'État avant parlementaire…).
            poste = min(postes[(parent, code)], key=lambda x: (x["fonction_id"] is None, x["fonction_id"] or 0,
                                                                 not re.search(_SOMMET, x["libelle"].lower())))
            periode = _periode(poste["debut"], poste["fin"])
            fonction_parent = f"{poste['libelle']}, {periode}" if periode else poste["libelle"]
            resultat[code].append(_personne(
                q, ident, f"Membre de la famille d'une PPE : {LIENS[lien]} de {noms_ppe[parent]} ({fonction_parent})",
                None, f"Wikidata {q} : {LIENS[lien]} de {noms_ppe[parent]} (Wikidata {parent})"))
    return resultat


def _personne(q: str, ident: dict, fonction: str, fonction_id: int | None, extrait: str) -> dict:
    return {"nom": ident["noms"][0][:200], "fonction": fonction[:300], "fonction_id": fonction_id,
            "extrait": extrait[:480], "url": f"https://www.wikidata.org/wiki/{q}",
            "naissance": ";".join(sorted(ident["naissances"]))[:60] or None,
            "alias": [n[:200] for n in ident["noms"][1:11]]}
