"""Robot PPE de VIGIE-Coop.

Lit chaque jour les listes officielles de personnes politiquement exposées
(sources.py) des pays que la conformité surveille (onglet PPE du poste), et
dépose ce qu'il trouve dans la base centrale (central/ppe-listes.sql). La
comparaison avec les membres se fait dans la base : le robot ne voit aucune
donnée de client, et l'IA ne lit que des documents publics.

Variables d'environnement :
  VIGIE_CENTRAL_URL, VIGIE_CENTRAL_CLE  adresse et clé PUBLIQUE de la base ;
  VIGIE_ROBOT_JETON                     jeton du robot (secret du dépôt) ;
  ANTHROPIC_API_KEY                     clé de l'IA, facultative : sans elle,
                                        les sources « ia » sont signalées
                                        « non lues » et les autres sont lues.

  python robot.py            lit et dépose ;
  python robot.py --essai    lit et affiche, sans rien déposer.
"""

from __future__ import annotations

import base64
import json
import os
import sys
import time
import unicodedata
import urllib.error
import urllib.request

from sources import SOURCES, Personne, Source, texte

AGENT = "VIGIE-Coop-robot-PPE/1.0 (lecture quotidienne des listes officielles de PPE)"
MODELE_IA = "claude-opus-5-5"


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


# ---------------------------------------------------------------------------
# Lecture « ia »
# ---------------------------------------------------------------------------

CONSIGNE_GENERALE = """Tu relèves des listes de personnes dans des documents officiels publics (décrets, pages \
d'institutions) pour le service de conformité anti-blanchiment d'une coopérative d'épargne et de crédit.

- Recopie chaque nom exactement comme il est écrit dans le document, prénoms compris, sans titre ni civilité \
(« M. », « Mme », « Dr », « Pr », « Général »).
- Ne relève que des personnes nommées dans ce document. N'en ajoute aucune, même si tu sais qui occupe la fonction.
- « extrait » est la ligne du document où figure la personne, recopiée telle quelle.
- Si le document n'est pas celui décrit, ou s'il est illisible, mets document_conforme à false, explique pourquoi \
dans remarque, et laisse la liste vide."""

SCHEMA = {
    "type": "object",
    "properties": {
        "document_conforme": {"type": "boolean"},
        "remarque": {"type": "string"},
        "personnes": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {"nom": {"type": "string"}, "fonction": {"type": "string"}, "extrait": {"type": "string"}},
                "required": ["nom", "fonction", "extrait"],
                "additionalProperties": False,
            },
        },
    },
    "required": ["document_conforme", "remarque", "personnes"],
    "additionalProperties": False,
}


def mots(nom: str) -> set[str]:
    """Comme vigie__mots_nom dans la base : minuscules, sans accents."""
    sans_accents = "".join(c for c in unicodedata.normalize("NFD", nom.lower()) if unicodedata.category(c) != "Mn")
    return {m for m in "".join(c if "a" <= c <= "z" else " " for c in sans_accents).split() if len(m) >= 2}


def lire_par_ia(source: Source, contenu: bytes, type_contenu: str) -> list[Personne]:
    if not os.environ.get("ANTHROPIC_API_KEY"):
        raise ErreurSource("Clé de l'IA non configurée (secret ANTHROPIC_API_KEY du dépôt) : document non lu.")
    import anthropic

    est_pdf = contenu[:5] == b"%PDF-" or "pdf" in type_contenu
    if est_pdf:
        bloc = {"type": "document",
                "source": {"type": "base64", "media_type": "application/pdf",
                           "data": base64.standard_b64encode(contenu).decode()}}
        texte_source = ""
    else:
        texte_source = texte(contenu.decode("utf-8", errors="replace"))
        if len(texte_source) > 400_000:
            raise ErreurSource("Page trop longue pour être lue par l'IA.")
        bloc = {"type": "text", "text": f"<document>\n{texte_source}\n</document>"}

    client = anthropic.Anthropic()
    try:
        reponse = client.beta.messages.create(
            model=MODELE_IA,
            max_tokens=16000,
            # Si le modèle décline, l'API reprend la demande sur un autre
            # modèle dans le même appel.
            betas=["server-side-fallback-2026-07-01"],
            fallbacks="default",
            output_config={"effort": "medium", "format": {"type": "json_schema", "schema": SCHEMA}},
            system=CONSIGNE_GENERALE,
            messages=[{"role": "user", "content": [bloc, {"type": "text", "text": source.consigne}]}],
        )
    except anthropic.AuthenticationError:
        raise ErreurSource("Clé de l'IA refusée : vérifier le secret ANTHROPIC_API_KEY du dépôt.")
    except anthropic.RateLimitError:
        raise ErreurSource("IA momentanément saturée : nouvelle lecture au prochain passage.")
    except anthropic.APIStatusError as e:
        raise ErreurSource(f"IA : erreur {e.status_code} ({e.message[:150]}).")
    except anthropic.APIConnectionError:
        raise ErreurSource("IA injoignable : nouvelle lecture au prochain passage.")

    if reponse.stop_reason == "refusal":
        raise ErreurSource("L'IA a refusé de lire ce document.")
    if reponse.stop_reason == "max_tokens":
        raise ErreurSource("Réponse de l'IA incomplète (document trop long).")
    donnees = json.loads(next(b.text for b in reponse.content if b.type == "text"))
    if not donnees["document_conforme"]:
        raise ErreurSource(f"Le document ne contient pas la liste attendue : {donnees['remarque'][:300]}")

    personnes = []
    for p in donnees["personnes"]:
        p = {"nom": p["nom"].strip(), "fonction": p["fonction"].strip() or source.fonction_par_defaut,
             "extrait": p["extrait"].strip()}
        # Garde-fou contre un nom inventé : sur une page texte, chaque mot du
        # nom doit figurer dans la page. (Un PDF scanné n'a pas de texte à
        # comparer : la ligne recopiée et la source restent dans le motif.)
        if texte_source and not mots(p["nom"]) <= mots(texte_source):
            print(f"    écarté (absent de la page) : {p['nom']}")
            continue
        personnes.append(p)
    return personnes


# ---------------------------------------------------------------------------
# Passage quotidien
# ---------------------------------------------------------------------------

def lire(source: Source) -> list[Personne]:
    if source.methode == "page":
        pages = {}
        for url in (source.url, *source.pages_complementaires):
            contenu, _ = telecharger(url)
            pages[url] = contenu.decode("utf-8", errors="replace")
        try:
            return source.lecteur(pages)
        except ValueError as e:
            raise ErreurSource(str(e))
    if not os.environ.get("ANTHROPIC_API_KEY"):
        raise ErreurSource("Clé de l'IA non configurée (secret ANTHROPIC_API_KEY du dépôt) : document non lu.")
    contenu, type_contenu = telecharger(source.url)
    return lire_par_ia(source, contenu, type_contenu)


def main() -> int:
    essai = "--essai" in sys.argv
    if essai:
        pays = {s.pays for s in SOURCES}
    else:
        programme = rpc("vigie_robot_programme", {"p_jeton": os.environ["VIGIE_ROBOT_JETON"]})
        pays = set(programme["pays"])
    print(f"Pays surveillés : {', '.join(sorted(pays)) or 'aucun'}")

    for source in SOURCES:
        if source.pays not in pays:
            continue
        print(f"- {source.nom}")
        try:
            personnes, erreur = lire(source), None
            print(f"    {len(personnes)} personne(s) lue(s)")
        except ErreurSource as e:
            personnes, erreur = [], str(e)
            print(f"    ERREUR : {erreur}")
        if essai:
            for p in personnes:
                print(f"    {p['nom']} — {p['fonction']}")
            continue
        bilan = rpc("vigie_robot_deposer", {"p_jeton": os.environ["VIGIE_ROBOT_JETON"], "p_source": source.description(),
                                            "p_personnes": personnes, "p_erreur": erreur})
        print(f"    base : {bilan}")

    for code in sorted(pays - {s.pays for s in SOURCES}):
        print(f"- {code} : aucune source officielle branchée pour l'instant (robot-ppe/sources.py).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
