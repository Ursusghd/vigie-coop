"""Sources officielles des listes de PPE, pays par pays.

Chaque source est une page ou un document officiel public. Deux façons de la
lire :
  - « page » : page HTML bien rangée, lue directement par un petit lecteur
    écrit pour elle (plus sûr que l'IA quand la page est structurée) ;
  - « ia »   : document en désordre ou scanné (décret en PDF image), lu par
    l'IA, qui recopie les noms et la ligne où elle les a trouvés.

Pour ajouter un pays : ajouter ses sources ici, puis cocher le pays dans
l'onglet PPE du poste. `fonction_id` renvoie au référentiel des 11 fonctions
de la loi 2024-01, art. 2 pt 41 (central/ppe.sql, table vigie_ppe_fonctions).
"""

from __future__ import annotations

import html
import re
from dataclasses import dataclass, field
from typing import Callable

# Une personne trouvée : {"nom", "fonction", "extrait"}.
Personne = dict[str, str]


def texte(fragment: str) -> str:
    """Fragment HTML -> texte sur une ligne."""
    sans_balises = re.sub(r"<[^>]+>", " ", fragment)
    return re.sub(r"\s+", " ", html.unescape(sans_balises)).strip()


@dataclass(frozen=True)
class Source:
    id: str
    pays: str
    nom: str
    url: str
    methode: str  # "page" ou "ia"
    fonction_id: int | None
    # « page » : lecteur qui reçoit {url: html} pour l'url principale et les
    # pages complémentaires.
    lecteur: Callable[[dict[str, str]], list[Personne]] | None = None
    pages_complementaires: tuple[str, ...] = field(default_factory=tuple)
    # « ia » : ce que le document doit contenir et ce qu'il faut en relever.
    consigne: str = ""
    fonction_par_defaut: str = ""

    def description(self) -> dict:
        return {"id": self.id, "pays": self.pays, "nom": self.nom, "url": self.url,
                "methode": self.methode, "fonction_id": self.fonction_id}


# ---------------------------------------------------------------------------
# Bénin
# ---------------------------------------------------------------------------

URL_DEPUTES_BJ = "https://assemblee-nationale.bj/index.php/depute/menu-liste-des-deputes/liste-des-deputes/"


def lire_deputes_bj(pages: dict[str, str]) -> list[Personne]:
    """Tableau « Nom & Prénoms » de l'Assemblée nationale (un député par ligne)."""
    s = pages[URL_DEPUTES_BJ]
    tableau = re.search(r"<table[^>]*tablepress[^>]*>(.*?)</table>", s, re.S | re.I)
    if not tableau:
        raise ValueError("Tableau des députés introuvable : la page a changé.")
    personnes = []
    for ligne in re.findall(r"<tr[^>]*>(.*?)</tr>", tableau.group(1), re.S | re.I):
        cellules = [texte(c) for c in re.findall(r"<t[dh][^>]*>(.*?)</t[dh]>", ligne, re.S | re.I)]
        if not cellules or not cellules[0] or "prénom" in cellules[0].lower():
            continue
        personnes.append({"nom": cellules[0], "fonction": "Député à l'Assemblée nationale", "extrait": cellules[0]})
    return personnes


URL_COUR_CONSTITUTIONNELLE_BJ = "https://courconstitutionnelle.bj/fr/la-cour/membres"
URL_COUR_PRESIDENT_BJ = "https://courconstitutionnelle.bj/fr/la-cour/president"
URL_COUR_VICE_PRESIDENT_BJ = "https://courconstitutionnelle.bj/fr/la-cour/vice-president"


def lire_cour_constitutionnelle_bj(pages: dict[str, str]) -> list[Personne]:
    """Membres (nom en <h4>, suivi de « Qualité,Membre »), puis les pages du
    président et du vice-président (nom en <h1>, qualité en <h2>)."""
    personnes = []
    for m in re.finditer(r"<h4[^>]*>(.*?)</h4>(.{0,400})", pages[URL_COUR_CONSTITUTIONNELLE_BJ], re.S | re.I):
        nom, suite = texte(m.group(1)), texte(m.group(2))
        if not re.search(r",\s*Membre", suite):
            continue
        qualite = suite.split(",")[0].strip()
        personnes.append({"nom": nom, "fonction": f"Membre de la Cour constitutionnelle ({qualite})",
                          "extrait": f"{nom} — {suite[:80]}"})
    for url, titre in ((URL_COUR_PRESIDENT_BJ, "Président"), (URL_COUR_VICE_PRESIDENT_BJ, "Vice-président")):
        s = re.sub(r"<(script|style|nav|header)\b.*?</\1>", "", pages[url], flags=re.S | re.I)
        noms = [texte(x) for x in re.findall(r"<h1[^>]*>(.*?)</h1>", s, re.S | re.I)]
        noms = [n for n in noms if n and n.lower().replace("-", "").replace(" ", "") != titre.lower().replace("-", "")]
        if not noms:
            raise ValueError(f"Nom du {titre.lower()} de la Cour introuvable : la page a changé.")
        qualite = texte((re.findall(r"<h2[^>]*>(.*?)</h2>", s, re.S | re.I) or [""])[0])
        personnes.append({"nom": noms[0], "fonction": f"{titre} de la Cour constitutionnelle",
                          "extrait": f"{noms[0]} — {qualite}"})
    if len(personnes) < 3:
        raise ValueError(f"Seulement {len(personnes)} membre(s) de la Cour trouvé(s) : la page a changé.")
    return personnes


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
        pages_complementaires=(URL_COUR_PRESIDENT_BJ, URL_COUR_VICE_PRESIDENT_BJ),
    ),
    Source(
        # Décret n° 2026-314 du 24 mai 2026 portant composition du
        # Gouvernement, publié par le Secrétariat général du Gouvernement.
        # PDF scanné (aucun texte) : lu par l'IA. À remplacer par le nouveau
        # décret à chaque remaniement.
        id="bj-gouvernement",
        pays="BJ",
        nom="Secrétariat général du Gouvernement — décret de composition du Gouvernement",
        url="https://sgg.gouv.bj/doc/decret-2026-314/download",
        methode="ia",
        fonction_id=1,
        consigne=(
            "Ce document devrait être le décret portant composition du Gouvernement de la République du Bénin. "
            "Relève chaque membre du Gouvernement qu'il nomme (ministre d'État, ministre, ministre délégué, "
            "secrétaire d'État), avec l'intitulé de son portefeuille dans « fonction » (par exemple « Ministre "
            "de l'Économie et des Finances »)."
        ),
        fonction_par_defaut="Membre du Gouvernement",
    ),
]
