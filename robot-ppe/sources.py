"""Sources officielles des listes de PPE, pays par pays.

Chaque source est une page ou un document officiel public, lu sans IA
externe, de l'une de ces façons :
  - « page »        : page HTML bien rangée, lue par un petit lecteur écrit
                      pour elle ;
  - « ocr »         : document scanné (décret en PDF image), rendu en texte
                      par Tesseract (reconnaissance de caractères, sur la
                      machine du robot), puis lu par des règles ;
  - « nominations » : textes officiels qui annoncent des nominations
                      (comptes rendus du Conseil des ministres, titres des
                      décrets), lus par les règles d'extraction.py. Liste
                      cumulative : une personne nommée y reste.
Les bases ouvertes sont à part : OpenSanctions (« base_ouverte »,
opensanctions.py) et Wikidata (« wikidata », wikidata.py).

Pays branchés : Bénin (BJ), Sénégal (SN), Côte d'Ivoire (CI), Togo (TG) et
institutions régionales (XU : BCEAO). Les autres pays de l'UEMOA sont
couverts par Wikidata et OpenSanctions.

Pour ajouter un pays : ajouter ses sources ici, puis cocher le pays dans
l'onglet PPE du poste. `fonction_id` renvoie au référentiel des 11 fonctions
de la loi 2024-01, art. 2 pt 41 (central/ppe.sql, table vigie_ppe_fonctions).
"""

from __future__ import annotations

import re
import subprocess
import tempfile
from dataclasses import dataclass
from datetime import date
from pathlib import Path
from typing import Callable

from extraction import (classer, composition_gouvernement, fonction_ppe, membres_par_civilite, nomination_par_titre,
                        nominations_conseil, nominations_est_nomme, normaliser, texte)

# Une personne trouvée : nom, fonction, extrait ; et, au besoin, fonction_id
# (si la source mêle plusieurs fonctions), url (page où elle figure),
# naissance, alias.
Personne = dict
Telecharger = Callable[[str], tuple[bytes, str]]


@dataclass
class Lecture:
    personnes: list[Personne]
    # Adresse réellement lue, quand elle change d'un jour à l'autre (dernier
    # décret paru) ; sinon celle de la source.
    url: str | None = None


@dataclass(frozen=True)
class Source:
    id: str
    pays: str
    nom: str
    url: str
    methode: str  # « page », « ocr » ou « nominations »
    fonction_id: int | None
    lecteur: Callable[[Telecharger], Lecture]
    cumulatif: bool = False

    def description(self, url: str | None = None) -> dict:
        return {"id": self.id, "pays": self.pays, "nom": self.nom, "url": url or self.url,
                "methode": self.methode, "fonction_id": self.fonction_id, "cumulatif": self.cumulatif}


def page(telecharger: Telecharger, url: str) -> str:
    return telecharger(url)[0].decode("utf-8", errors="replace")


def texte_pdf(contenu: bytes) -> str:
    """Texte d'un PDF : celui qu'il contient, ou, s'il est scanné, celui que
    Tesseract y reconnaît (français, 300 points par pouce)."""
    with tempfile.TemporaryDirectory() as dossier:
        pdf = Path(dossier) / "document.pdf"
        pdf.write_bytes(contenu)
        try:
            integre = subprocess.run(["pdftotext", "-layout", str(pdf), "-"], capture_output=True, text=True,
                                     timeout=120).stdout
            if len(integre.strip()) > 300:
                return integre
            subprocess.run(["pdftoppm", "-r", "300", "-gray", "-png", str(pdf), f"{dossier}/p"], check=True,
                           capture_output=True, timeout=600)
            images = sorted(Path(dossier).glob("p-*.png"), key=lambda p: int(p.stem.split("-")[-1]))
            if not images or len(images) > 40:
                raise ValueError(f"Document de {len(images)} page(s) : lecture abandonnée.")
            return "\n".join(subprocess.run(["tesseract", str(i), "-", "-l", "fra", "--psm", "4"], capture_output=True,
                                            text=True, check=True, timeout=300).stdout for i in images)
        except FileNotFoundError as e:
            raise ValueError(f"Outil de lecture des documents scannés absent ({e.filename}) : installer "
                             "tesseract-ocr, tesseract-ocr-fra et poppler-utils.")
        except subprocess.CalledProcessError as e:
            raise ValueError(f"Lecture du document scanné impossible ({e.cmd[0]}).")


# ---------------------------------------------------------------------------
# Bénin
# ---------------------------------------------------------------------------

URL_DEPUTES_BJ = "https://assemblee-nationale.bj/index.php/depute/menu-liste-des-deputes/liste-des-deputes/"


def lire_deputes_bj(telecharger: Telecharger) -> Lecture:
    """Tableau « Nom & Prénoms » de l'Assemblée nationale (un député par ligne)."""
    s = page(telecharger, URL_DEPUTES_BJ)
    tableau = re.search(r"<table[^>]*tablepress[^>]*>(.*?)</table>", s, re.S | re.I)
    if not tableau:
        raise ValueError("Tableau des députés introuvable : la page a changé.")
    personnes = []
    for ligne in re.findall(r"<tr[^>]*>(.*?)</tr>", tableau.group(1), re.S | re.I):
        cellules = [texte(c) for c in re.findall(r"<t[dh][^>]*>(.*?)</t[dh]>", ligne, re.S | re.I)]
        if not cellules or not cellules[0] or "prénom" in cellules[0].lower():
            continue
        personnes.append({"nom": cellules[0], "fonction": "Député à l'Assemblée nationale", "extrait": cellules[0]})
    return Lecture(personnes)


URL_COUR_CONSTITUTIONNELLE_BJ = "https://courconstitutionnelle.bj/fr/la-cour/membres"
URL_COUR_PRESIDENT_BJ = "https://courconstitutionnelle.bj/fr/la-cour/president"
URL_COUR_VICE_PRESIDENT_BJ = "https://courconstitutionnelle.bj/fr/la-cour/vice-president"


def lire_cour_constitutionnelle_bj(telecharger: Telecharger) -> Lecture:
    """Membres (nom en <h4>, suivi de « Qualité,Membre »), puis les pages du
    président et du vice-président (nom en <h1>, qualité en <h2>)."""
    personnes = []
    for m in re.finditer(r"<h4[^>]*>(.*?)</h4>(.{0,400})", page(telecharger, URL_COUR_CONSTITUTIONNELLE_BJ), re.S | re.I):
        nom, suite = texte(m.group(1)), texte(m.group(2))
        if not re.search(r",\s*Membre", suite):
            continue
        qualite = suite.split(",")[0].strip()
        personnes.append({"nom": nom, "fonction": f"Membre de la Cour constitutionnelle ({qualite})",
                          "extrait": f"{nom} — {suite[:80]}"})
    for url, titre in ((URL_COUR_PRESIDENT_BJ, "Président"), (URL_COUR_VICE_PRESIDENT_BJ, "Vice-président")):
        s = re.sub(r"<(script|style|nav|header)\b.*?</\1>", "", page(telecharger, url), flags=re.S | re.I)
        noms = [texte(x) for x in re.findall(r"<h1[^>]*>(.*?)</h1>", s, re.S | re.I)]
        noms = [n for n in noms if n and n.lower().replace("-", "").replace(" ", "") != titre.lower().replace("-", "")]
        if not noms:
            raise ValueError(f"Nom du {titre.lower()} de la Cour introuvable : la page a changé.")
        qualite = texte((re.findall(r"<h2[^>]*>(.*?)</h2>", s, re.S | re.I) or [""])[0])
        personnes.append({"nom": noms[0], "fonction": f"{titre} de la Cour constitutionnelle",
                          "extrait": f"{noms[0]} — {qualite}"})
    if len(personnes) < 3:
        raise ValueError(f"Seulement {len(personnes)} membre(s) de la Cour trouvé(s) : la page a changé.")
    return Lecture(personnes)


SGG = "https://sgg.gouv.bj"
RECHERCHE_GOUVERNEMENT_BJ = SGG + "/recherche/?type=decret&begin=&end=&keywords=composition+du+Gouvernement"


def documents_sgg(html_page: str) -> list[tuple[str, str]]:
    """Liste de documents du SGG -> [(adresse de la page du document, titre complet)]."""
    resultat = []
    for m in re.finditer(r"<a href='(/doc/[a-z]+-[0-9-]+/)' class='doc-title[^>]*>(.*?)</a>\s*(?:</h\d>\s*)?"
                         r"(?:<p[^>]*doc-desc[^>]*>(.*?)</p>)?", html_page, re.S):
        resultat.append((SGG + m.group(1), texte(m.group(2) + " " + (m.group(3) or ""))))
    return resultat


def lire_gouvernement_bj(telecharger: Telecharger) -> Lecture:
    """Dernier décret « portant composition du Gouvernement » publié par le
    SGG (trouvé par la recherche du site : rien à changer au remaniement),
    lu par OCR."""
    decrets = [(u, t) for u, t in documents_sgg(page(telecharger, RECHERCHE_GOUVERNEMENT_BJ))
               if re.search(r"portant composition du Gouvernement\.?$", t, re.I)]
    if not decrets:
        raise ValueError("Aucun décret portant composition du Gouvernement trouvé sur le site du SGG.")
    url, titre = decrets[0]
    contenu, _ = telecharger(url + "download")
    personnes = composition_gouvernement(texte_pdf(contenu))
    if len(personnes) < 8:
        raise ValueError(f"{titre} : seulement {len(personnes)} membre(s) du Gouvernement reconnu(s) dans le "
                         "document scanné ; liste précédente conservée.")
    reference = re.sub(r"\s+portant composition du Gouvernement\.?$", "", titre, flags=re.I)
    for p in personnes:
        p["extrait"] = f"{reference} : {p['extrait']}"
    return Lecture(personnes, url=url)


LISTE_CONSEILS_BJ = SGG + "/comptes-rendus-conseils-ministres/"
LISTE_DECRETS_BJ = SGG + "/documentheque/decrets/"
PAGES_LUES = 2  # environ 40 conseils (deux ans) et 40 décrets par passage


def _rubrique(rubrique: str) -> str:
    return re.sub(r"^(?:A|À|Au|Aux)\s+(?:la\s+|l[’']\s*|le\s+)?", "", rubrique).strip(" ,:")


def intitule_nomination(n: dict, quand: date) -> str:
    """« Directeur général des Impôts (ministère en charge des Finances), Conseil des ministres du 03/06/2026 »."""
    f = n["fonction"]
    if n.get("titre") and classer(f, n["contexte"], n.get("grade")) is None:
        f = f"{n['titre']} — {f}"  # « Ambassadeurs ainsi qu'il suit — France »
    if n.get("grade") and normaliser(n["grade"]) not in normaliser(f):
        f = f"{n['grade']}, {f}"
    r = _rubrique(n.get("rubrique", ""))
    if r and normaliser(r) not in normaliser(f):
        f = f"{f} ({r})"
    return f"{f[:230]}, Conseil des ministres du {quand:%d/%m/%Y}"


def lire_nominations_bj(telecharger: Telecharger) -> Lecture:
    """Nominations aux fonctions de PPE prononcées en Conseil des ministres
    (rubrique « Mesures individuelles » des comptes rendus) ou par décret
    (titre « portant nomination de monsieur X en qualité de Y »), et
    président de la République qui préside le Conseil."""
    trouvees: dict[str, Personne] = {}
    presidents: dict[str, list[date]] = {}

    conseils = set()
    for numero in range(1, PAGES_LUES + 1):
        liste = page(telecharger, LISTE_CONSEILS_BJ + (f"{numero}/" if numero > 1 else ""))
        conseils |= set(re.findall(r"/cm/(\d{4}-\d{2}-\d{2})/", liste))
    if not conseils:
        raise ValueError("Aucun compte rendu du Conseil des ministres trouvé : la page du SGG a changé.")
    lus = 0
    for jour in sorted(conseils):  # du plus ancien au plus récent : la nomination la plus récente l'emporte
        url = f"{SGG}/cm/{jour}/"
        nominations, president = nominations_conseil(page(telecharger, url))
        quand = date.fromisoformat(jour)
        lus += 1
        if president:
            presidents.setdefault(president, []).append(quand)
        for n in nominations:
            numero_fonction = fonction_ppe(n)
            if numero_fonction is None:
                continue
            trouvees[normaliser(n["nom"])] = {
                "nom": n["nom"], "fonction": intitule_nomination(n, quand), "fonction_id": numero_fonction,
                "extrait": n["ligne"][:480], "url": url}

    decrets = []
    for numero in range(1, PAGES_LUES + 1):
        decrets += documents_sgg(page(telecharger, LISTE_DECRETS_BJ + (f"{numero}/" if numero > 1 else "")))
    for url, titre in reversed(decrets):
        for nom, fonction in nomination_par_titre(titre):
            numero_fonction = classer(fonction)
            if numero_fonction is None:
                continue
            reference = re.sub(r"\s+portant nomination.*$", "", titre, flags=re.I)
            trouvees[normaliser(nom)] = {
                "nom": nom, "fonction": f"{fonction[:220]} ({reference})", "fonction_id": numero_fonction,
                "extrait": titre[:480], "url": url}

    for nom, jours in presidents.items():
        trouvees[normaliser(nom)] = {
            "nom": nom, "fonction_id": 1,
            "fonction": f"Président de la République (a présidé le Conseil des ministres du {min(jours):%d/%m/%Y} "
                        f"au {max(jours):%d/%m/%Y})",
            "extrait": f"Le Conseil des ministres s'est réuni sous la présidence de {nom}, Président de la République.",
            "url": f"{SGG}/cm/{max(jours).isoformat()}/"}
    if not trouvees:
        raise ValueError(f"{lus} compte(s) rendu(s) lu(s), aucune nomination reconnue : la présentation a peut-être changé.")
    return Lecture(list(trouvees.values()), url=LISTE_CONSEILS_BJ)


# ---------------------------------------------------------------------------
# Nominations rédigées « X est nommé F » (Sénégal, Côte d'Ivoire, Togo)
# ---------------------------------------------------------------------------

MOIS = {"janvier": 1, "fevrier": 2, "mars": 3, "avril": 4, "mai": 5, "juin": 6, "juillet": 7, "aout": 8,
        "septembre": 9, "octobre": 10, "novembre": 11, "decembre": 12}


def date_fr(t: str) -> date | None:
    """Première date écrite en français dans `t` : « 25 novembre 2026 », « 1er juillet 2026 », « 25-novembre-2026 »."""
    m = re.search(r"\b(\d{1,2})(?:er)?[\s-]+([a-z]+)[\s-]+(\d{4})\b", normaliser(t).replace(" ", "-").replace("-", " "))
    if not m or m.group(2) not in MOIS:
        return None
    try:
        return date(int(m.group(3)), MOIS[m.group(2)], int(m.group(1)))
    except ValueError:
        return None


def ajouter_nominations(trouvees: dict[str, Personne], presidents: dict[str, list], page_html: str,
                        quand: date, url: str) -> None:
    """Nominations aux fonctions de PPE d'un communiqué « X est nommé F, en
    remplacement de Y » : la personne nommée, et l'ancien titulaire
    remplacé (« ont exercé » : il reste une PPE). Les communiqués sont lus du
    plus ancien au plus récent : la mention la plus récente l'emporte."""
    nominations, president = nominations_est_nomme(page_html)
    if president:  # même personne, orthographes diverses (« GNASSINGBE », « Gnassingbé ») : une seule entrée
        presidents.setdefault(normaliser(president), []).append((quand, president))
    # Anciens titulaires d'abord : une nomination du même jour l'emporte.
    for n in nominations:
        if not n.get("remplace"):
            continue
        ancien = dict(n, grade=n.get("remplace_grade"))  # son grade, pas celui du nouveau titulaire
        numero = fonction_ppe(ancien)
        if numero is not None:
            trouvees[normaliser(n["remplace"])] = {
                "nom": n["remplace"], "fonction_id": numero,
                "fonction": f"Ancien titulaire : {intitule_nomination(ancien, quand)[:200]} (remplacé(e) par {n['nom']})",
                "extrait": n["ligne"][:480], "url": url}
    retenues = [(n, f) for n in nominations if (f := fonction_ppe(n)) is not None]
    for n, numero in retenues:
        trouvees[normaliser(n["nom"])] = {"nom": n["nom"], "fonction": intitule_nomination(n, quand),
                                          "fonction_id": numero, "extrait": n["ligne"][:480], "url": url}


def ajouter_presidents(trouvees: dict[str, Personne], presidents: dict[str, list], titre: str, url: str) -> None:
    """Président qui a présidé les Conseils lus (de la République, ou du Conseil au Togo)."""
    for cle, seances in presidents.items():
        jours = [j for j, _ in seances]
        nom = max(seances)[1]  # orthographe la plus récente
        trouvees[cle] = {
            "nom": nom, "fonction_id": 1,
            "fonction": f"{titre} (a présidé le Conseil des ministres du {min(jours):%d/%m/%Y} au {max(jours):%d/%m/%Y})",
            "extrait": f"Le Conseil des ministres s'est tenu sous la présidence de {nom}, {titre}.", "url": url}


CONSEILS_LUS = 45  # environ deux ans de Conseils des ministres

# Sénégal : site du Gouvernement (Primature).
PRIMATURE_SN = "https://primature.sn"
URL_GOUVERNEMENT_SN = PRIMATURE_SN + "/le-gouvernement"
LISTE_CONSEILS_SN = PRIMATURE_SN + "/publications/conseil-des-ministres"


def lire_gouvernement_sn(telecharger: Telecharger) -> Lecture:
    """Page « Le Gouvernement » : « Monsieur Prénoms NOM » puis sa fonction."""
    personnes = [dict(p, fonction_id=classer(p["fonction"]) or 1)
                 for p in membres_par_civilite(page(telecharger, URL_GOUVERNEMENT_SN))]
    if len(personnes) < 10:
        raise ValueError(f"Seulement {len(personnes)} membre(s) du Gouvernement trouvé(s) : la page a changé.")
    return Lecture(personnes)


def lire_nominations_sn(telecharger: Telecharger) -> Lecture:
    """Communiqués du Conseil des ministres (« Au titre des mesures individuelles »)."""
    conseils: dict[str, date] = {}
    for numero in range(0, 8):
        liste = page(telecharger, f"{LISTE_CONSEILS_SN}?page={numero}")
        for chemin in re.findall(r'href="(/publications/conseil-des-ministres/[a-z0-9-]+)"', liste):
            quand = date_fr(chemin.rsplit("/", 1)[-1])
            if quand:
                conseils[PRIMATURE_SN + chemin] = quand
        if len(conseils) >= CONSEILS_LUS:
            break
    if not conseils:
        raise ValueError("Aucun communiqué du Conseil des ministres trouvé : la page du Gouvernement a changé.")
    trouvees: dict[str, Personne] = {}
    presidents: dict[str, list] = {}
    for url, quand in sorted(conseils.items(), key=lambda x: x[1])[-CONSEILS_LUS:]:
        ajouter_nominations(trouvees, presidents, page(telecharger, url), quand, url)
    ajouter_presidents(trouvees, presidents, "Président de la République", LISTE_CONSEILS_SN)
    if not trouvees:
        raise ValueError(f"{len(conseils)} communiqué(s) lu(s), aucune nomination reconnue : la présentation a changé.")
    return Lecture(list(trouvees.values()), url=LISTE_CONSEILS_SN)


# Côte d'Ivoire : portail officiel du Gouvernement.
GOUV_CI = "https://www.gouv.ci"
LISTE_CONSEILS_CI = GOUV_CI + "/publications/documents/Conseils%20des%20Ministres"


def lire_nominations_ci(telecharger: Telecharger) -> Lecture:
    """Communiqués du Conseil des ministres (« B/– Mesures individuelles »,
    « Ainsi sont nommés : Monsieur NOM Prénoms, ..., en qualité de ... »)."""
    numeros = sorted({int(n) for n in re.findall(r"/publications/conseils-des-ministres/(\d+)",
                                                  page(telecharger, LISTE_CONSEILS_CI))})[-CONSEILS_LUS:]
    if not numeros:
        raise ValueError("Aucun communiqué du Conseil des ministres trouvé : la page du Gouvernement a changé.")
    lus: list[tuple[date, str, str]] = []
    for n in numeros:
        url = f"{GOUV_CI}/publications/conseils-des-ministres/{n}"
        contenu = page(telecharger, url)
        m = re.search(r"Le \w+ (\d{1,2}(?:er)? \w+ \d{4}),? un Conseil des Ministres", texte(contenu), re.I)
        quand = date_fr(m.group(1)) if m else None
        if quand:
            lus.append((quand, url, contenu))
    trouvees: dict[str, Personne] = {}
    presidents: dict[str, list] = {}
    for quand, url, contenu in sorted(lus, key=lambda x: x[0]):
        ajouter_nominations(trouvees, presidents, contenu, quand, url)
    ajouter_presidents(trouvees, presidents, "Président de la République", LISTE_CONSEILS_CI)
    if not trouvees:
        raise ValueError(f"{len(lus)} communiqué(s) lu(s), aucune nomination reconnue : la présentation a changé.")
    return Lecture(list(trouvees.values()), url=LISTE_CONSEILS_CI)


# Togo : site de la Présidence du Conseil (Ve République : le Président du
# Conseil dirige le Gouvernement). Les comptes rendus sont lus par l'interface
# de publication du site (WordPress), sans page à télécharger un à un.
PRESIDENCE_CONSEIL_TG = "https://presidenceduconseil.gouv.tg"
API_CONSEILS_TG = PRESIDENCE_CONSEIL_TG + "/wp-json/wp/v2/posts?search=conseil+des+ministres&per_page=50&_fields=date,link,title,content"


def lire_nominations_tg(telecharger: Telecharger) -> Lecture:
    import json
    articles = []
    for numero in (1, 2):
        try:
            lot = json.loads(page(telecharger, f"{API_CONSEILS_TG}&page={numero}"))
        except ValueError:
            break
        if not isinstance(lot, list) or not lot:
            break
        articles += lot
        if len(lot) < 50:  # dernière page : en demander une de plus serait refusé (400)
            break
    conseils = [a for a in articles if re.search(r"conseil des ministres", texte(a["title"]["rendered"]), re.I)]
    if not conseils:
        raise ValueError("Aucun compte rendu du Conseil des ministres trouvé sur le site de la Présidence du Conseil.")
    trouvees: dict[str, Personne] = {}
    presidents: dict[str, list] = {}
    for a in sorted(conseils, key=lambda a: a["date"])[-CONSEILS_LUS:]:
        quand = date_fr(texte(a["title"]["rendered"])) or date.fromisoformat(a["date"][:10])
        ajouter_nominations(trouvees, presidents, a["content"]["rendered"], quand, a["link"])
    ajouter_presidents(trouvees, presidents, "Président du Conseil des ministres", PRESIDENCE_CONSEIL_TG)
    if not trouvees:
        raise ValueError(f"{len(conseils)} compte(s) rendu(s) lu(s), aucune nomination reconnue : la présentation a changé.")
    return Lecture(list(trouvees.values()), url=PRESIDENCE_CONSEIL_TG + "/actualites/")


# Institutions régionales : page officielle de la BCEAO.
URL_BCEAO = "https://www.bceao.int/fr/content/le-comite-de-politique-monetaire"


def lire_gouverneur_bceao(telecharger: Telecharger) -> Lecture:
    """« M. Jean-Claude Kassi BROU — Gouverneur de la BCEAO »."""
    t = texte(page(telecharger, URL_BCEAO))
    noms = re.findall(r"\bM(?:\.|onsieur|adame|me)\s+((?:[A-ZÀ-Ý][\w'’-]+\s+){1,5}?[A-ZÀ-Ý]{2,}[\w-]*)\s+"
                      r"Gouverneur de la BCEAO", t)
    if not noms:
        raise ValueError("Nom du Gouverneur introuvable : la page de la BCEAO a changé.")
    return Lecture([{"nom": noms[0], "fonction": "Gouverneur de la BCEAO (Banque centrale des États de l'Afrique de "
                     "l'Ouest), président du Comité de politique monétaire", "extrait": f"M. {noms[0]} — Gouverneur de la BCEAO"}])


SOURCES: list[Source] = [
    Source(
        id="bj-assemblee-deputes",
        pays="BJ",
        nom="Assemblée nationale — liste des députés",
        url=URL_DEPUTES_BJ,
        methode="page",
        fonction_id=5,
        lecteur=lire_deputes_bj,
    ),
    Source(
        id="bj-cour-constitutionnelle",
        pays="BJ",
        nom="Cour constitutionnelle — membres",
        url=URL_COUR_CONSTITUTIONNELLE_BJ,
        methode="page",
        fonction_id=6,
        lecteur=lire_cour_constitutionnelle_bj,
    ),
    Source(
        id="bj-gouvernement",
        pays="BJ",
        nom="Secrétariat général du Gouvernement — dernier décret de composition du Gouvernement",
        url=RECHERCHE_GOUVERNEMENT_BJ,
        methode="ocr",
        fonction_id=1,
        lecteur=lire_gouvernement_bj,
    ),
    Source(
        id="bj-nominations",
        pays="BJ",
        nom="Secrétariat général du Gouvernement — nominations en Conseil des ministres et par décret",
        url=LISTE_CONSEILS_BJ,
        methode="nominations",
        fonction_id=None,
        lecteur=lire_nominations_bj,
        cumulatif=True,
    ),
    Source(
        id="sn-gouvernement",
        pays="SN",
        nom="Gouvernement du Sénégal — membres du Gouvernement (site de la Primature)",
        url=URL_GOUVERNEMENT_SN,
        methode="page",
        fonction_id=1,
        lecteur=lire_gouvernement_sn,
    ),
    Source(
        id="sn-nominations",
        pays="SN",
        nom="Gouvernement du Sénégal — nominations en Conseil des ministres (mesures individuelles)",
        url=LISTE_CONSEILS_SN,
        methode="nominations",
        fonction_id=None,
        lecteur=lire_nominations_sn,
        cumulatif=True,
    ),
    Source(
        id="ci-nominations",
        pays="CI",
        nom="Gouvernement de Côte d'Ivoire — nominations en Conseil des ministres (mesures individuelles)",
        url=LISTE_CONSEILS_CI,
        methode="nominations",
        fonction_id=None,
        lecteur=lire_nominations_ci,
        cumulatif=True,
    ),
    Source(
        id="tg-nominations",
        pays="TG",
        nom="Présidence du Conseil du Togo — nominations en Conseil des ministres",
        url=PRESIDENCE_CONSEIL_TG + "/actualites/",
        methode="nominations",
        fonction_id=None,
        lecteur=lire_nominations_tg,
        cumulatif=True,
    ),
    Source(
        id="xu-bceao-gouverneur",
        pays="XU",
        nom="BCEAO — Gouverneur (page officielle)",
        url=URL_BCEAO,
        methode="page",
        fonction_id=7,
        lecteur=lire_gouverneur_bceao,
    ),
]
