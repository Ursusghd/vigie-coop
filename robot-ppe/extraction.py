"""Extraction par règles des personnes nommées dans les textes officiels.

Aucune IA externe : le robot lit des textes administratifs très réguliers
(comptes rendus du Conseil des ministres, titres et corps de décrets), où la
fonction et la personne se suivent toujours de la même façon :

    Directeur général de l'Agence nationale pour l'Emploi : Monsieur Macaire AGBANTE
    le Ministre de la Santé (MS) : monsieur Benjamin Ignace Bodounrin HOUNKPATIN ;
    portant nomination de monsieur Damien MAMA en qualité de Ministre, ...

Trois étapes :
  1. repérer les personnes : civilité (Monsieur, Madame), grade militaire
     (Général de brigade...) ou nom écrit « Prénoms NOM » dans une liste ;
  2. leur associer la fonction : à gauche des deux-points, ou dans le titre
     de la liste, avec la rubrique (« Au ministère de... ») comme contexte ;
  3. classer la fonction dans le référentiel des 11 fonctions de PPE de la
     loi 2024-01, art. 2 pt 41 (central/ppe.sql) ; les autres nominations
     (conseillers techniques, directeurs départementaux...) sont écartées.

Les cas réels qui ont servi à écrire ces règles sont dans tests_extraction.py.
"""

from __future__ import annotations

import html
import re
import unicodedata

# ---------------------------------------------------------------------------
# Texte
# ---------------------------------------------------------------------------


def texte(fragment: str) -> str:
    """Fragment HTML -> texte sur une ligne."""
    sans_balises = re.sub(r"<[^>]+>", " ", fragment)
    return re.sub(r"\s+", " ", html.unescape(sans_balises)).strip()


def lignes(page: str) -> list[str]:
    """Page HTML -> lignes de texte (une par paragraphe, élément de liste...)."""
    s = re.sub(r"<(script|style)\b.*?</\1>", "", page, flags=re.S | re.I)
    s = re.sub(r"<br\s*/?>|</(p|li|h\d|div|tr|td|th)>", "\n", s, flags=re.I)
    s = html.unescape(re.sub(r"<[^>]+>", " ", s))
    resultat = []
    for ligne in s.split("\n"):
        ligne = re.sub(r"\s+", " ", ligne).strip()
        ligne = re.sub(r"^(?:[ü•➢✓►▪◦\-–\*]\s+)+", "", ligne)  # puces
        if ligne:
            resultat.append(ligne)
    return resultat


def normaliser(s: str) -> str:
    """Minuscules, sans accents ni ponctuation : « Directrice générale de l'ANIP » -> « directrice generale de l anip »."""
    s = "".join(c for c in unicodedata.normalize("NFD", s.lower()) if unicodedata.category(c) != "Mn")
    return re.sub(r"[^a-z0-9]+", " ", s).strip()


# ---------------------------------------------------------------------------
# Personnes
# ---------------------------------------------------------------------------

CIVILITES = {"monsieur", "madame", "mademoiselle", "messieurs", "mesdames", "m.", "mme", "mme.", "mlle", "mlle."}
TITRES = {"professeur", "docteur", "dr", "dr.", "pr", "pr.", "maitre", "maître", "me", "honorable", "ingenieur", "ingénieur"}
LIENS_NOM = {"épouse", "epouse", "épse", "epse", "née", "nee", "veuve", "vve"}
DEBUTS_GRADE = {"general", "generale", "colonel", "lieutenant", "commandant", "capitaine", "contre", "vice", "amiral",
                "intendant", "medecin", "controleur", "inspecteur", "chef", "commissaire"}
RE_CIVILITE = re.compile(r"(?<![\w’'])(?:Monsieur|Madame|Mademoiselle|M\.|Mme|Mlle)\s", re.I)


def _sans_ponctuation(mot: str) -> str:
    return mot.strip(",;:()«»\"")


def _majuscules(mot: str) -> bool:
    """NOM de famille : lettres toutes en capitales (« d'ALMEIDA », « N'DA » compris)."""
    lettres = [c for c in re.sub(r"^[dDlLnN][’']", "", mot) if c.isalpha()]
    return len(lettres) >= 2 and all(c.isupper() for c in lettres)


def _mot_de_nom(mot: str) -> bool:
    mot = _sans_ponctuation(mot)
    if not mot:
        return False
    if re.fullmatch(r"[A-ZÀ-ÖØ-Ý]\.(?:-?[A-ZÀ-ÖØ-Ý]\.)*", mot):  # initiale : « K. », « J.-B. »
        return True
    if re.fullmatch(r"[dlnDLN][’'][A-ZÀ-ÖØ-Ý][\w’'\-]*", mot):  # d'ALMEIDA, N'DA
        return True
    return bool(re.fullmatch(r"[A-ZÀ-ÖØ-Ý][\w’'\-\.]*", mot)) and not mot.isdigit()


def nom_en_tete(mots: list[str]) -> tuple[str, int] | None:
    """Nom « Prénoms NOM » au début de `mots` : (nom, nombre de mots pris), ou
    None. Le nom s'arrête après le dernier mot en capitales."""
    pris: list[str] = []
    i = 0
    while i < len(mots):
        brut = mots[i]
        mot = _sans_ponctuation(brut)
        if mot.lower() in LIENS_NOM and i + 1 < len(mots) and _majuscules(_sans_ponctuation(mots[i + 1])):
            pris.append(mot)
        elif _mot_de_nom(brut):
            pris.append(mot.rstrip(".") if _majuscules(mot) else mot)
        else:
            break
        i += 1
        if re.search(r"[,;:)]$", brut) or (brut.endswith(".") and _majuscules(mot)):
            break
    dernier = max((k for k, m in enumerate(pris) if _majuscules(m)), default=None)
    if dernier is None:
        return None
    # « Prénoms NOM » : le nom s'arrête au dernier mot en capitales ; « NOM
    # Prénoms » : on garde les prénoms qui suivent.
    fin = len(pris) if _majuscules(pris[0]) else dernier + 1
    if not 2 <= fin <= 8:
        return None
    return " ".join(pris[:fin]), fin


def _grade_en_tete(mots: list[str]) -> tuple[str, list[str]] | None:
    """« Général de brigade aérienne Taffa ADAM » -> (« Général de brigade aérienne », [Taffa, ADAM])."""
    if not mots or normaliser(mots[0]).split(" ")[0] not in DEBUTS_GRADE:
        return None
    i = 1
    while i < len(mots):
        m = mots[i]
        precedent = normaliser(mots[i - 1])
        if m[:1].islower() or re.fullmatch(r"\d+(?:e|è|ème|eme|re|er)", m) or precedent in ("de", "d", "du", "des"):
            i += 1
            continue
        break
    return " ".join(mots[:i]), mots[i:]


def personnes_dans(fragment: str) -> list[tuple[str, str | None]]:
    """Personnes nommées dans un fragment (« Monsieur A B, Madame C D ») :
    liste de (nom, grade militaire éventuel)."""
    resultat = []
    for segment in re.split(r"\s*[;,]\s*|\s+et\s+(?=[A-ZÀ-Ýa-z])", fragment):
        mots = segment.split()
        while mots and (mots[0].lower() in CIVILITES or normaliser(mots[0]) in TITRES or mots[0].lower() in ("et", "le", "la")):
            mots = mots[1:]
        grade = None
        g = _grade_en_tete(mots)
        while g:  # « Médecin Lieutenant-Colonel Youssouf TINE » : grades successifs
            grade, mots = (f"{grade} {g[0]}" if grade else g[0]), g[1]
            g = _grade_en_tete(mots)
        while mots and (mots[0].lower() in CIVILITES or normaliser(mots[0]) in TITRES):
            mots = mots[1:]
        trouve = nom_en_tete(mots)
        if not trouve and grade:
            # Après un grade, le nom peut être écrit sans capitales (« le Colonel Pidassa Bakaï »).
            pris = []
            for brut in mots:
                if not _mot_de_nom(brut):
                    break
                pris.append(_sans_ponctuation(brut))
                if re.search(r"[,;:)]$", brut):
                    break
            trouve = (" ".join(pris), len(pris)) if 2 <= len(pris) <= 5 else None
        if trouve:
            resultat.append((trouve[0], grade))
    return resultat


def _commence_par_personne(fragment: str) -> bool:
    mots = fragment.split()
    if not mots:
        return False
    if mots[0].lower() in CIVILITES or _grade_en_tete(mots):
        return True
    trouve = nom_en_tete(mots)
    return bool(trouve) and trouve[1] >= len(mots) - 1


# ---------------------------------------------------------------------------
# Classement de la fonction (référentiel de central/ppe.sql)
# ---------------------------------------------------------------------------

ORGANISME_PUBLIC = re.compile(
    r"\b(agence|societe|office|caisse|port autonome|loterie|banque|fonds|entreprise|regie|centre hospitalier|chu|cnhu"
    r"|centre national hospitalier|hopital|etablissement public|autorite|compagnie|sonapra|sbee|soneb|lonab|abe|anip)\b")
SIEGE_GOUVERNEMENT = re.compile(r"\b(ministere|presidence|gouvernement|primature|vice presidence)\b")
GRADES_SUPERIEURS = re.compile(
    r"^(general|generale|colonel|lieutenant colonel|contre amiral|vice amiral|amiral|intendant general|medecin general"
    r"|capitaine de vaisseau|capitaine de fregate|capitaine de corvette|commandant|chef d escadrons?|chef de bataillon"
    r"|inspecteur general de police"
    r"|controleur general de police|chef d etat major)\b")


def classer(fonction: str, contexte: str = "", grade: str | None = None) -> int | None:
    """Numéro de la fonction de PPE (1 à 11, central/ppe.sql), ou None si la
    nomination ne relève pas des PPE. `contexte` : rubrique et titres qui
    précèdent (« Au ministère de la Défense nationale »...)."""
    f = normaliser(fonction)
    c = normaliser(contexte)
    tout = f + " " + c

    if re.search(r"\bsenat\b", c) or re.match(r"(senateur|senatrice|depute|deputee)\b", f):
        return 5  # parlementaire
    mots_grade = normaliser(grade or "").split()
    if any(GRADES_SUPERIEURS.match(" ".join(mots_grade[i:])) for i in range(len(mots_grade))) \
            or GRADES_SUPERIEURS.match(f):
        return 9  # officier supérieur (« Médecin Lieutenant-Colonel » compris)
    if re.match(r"(premier ministre|ministre|secretaire d etat|vice president de la republique|president de la republique)\b", f):
        return 1  # chef de l'État, ministre
    # Haute juridiction, mais pas les cours d'appel ni les tribunaux qui
    # suivent souvent la Cour suprême dans la même rubrique.
    if re.search(r"\b(cour supreme|cour constitutionnelle|haute cour de justice)\b", tout) and not re.search(
            r"\b(cour d appel|tribunal|juridictions|cour speciale|instance)\b", tout) and re.match(
            r"(premier |vice )?(presidente?|conseill(er|ere)|juge|membre|procureure? general|avocate? general)\b", f):
        return 6  # haute juridiction
    if re.search(r"\b(cour des comptes|bceao|banque centrale)\b", tout) and re.match(
            r"(presidente?|conseill(er|ere)|membre|gouverneur|vice gouverneur|directeur national|directrice nationale)\b", f):
        return 7  # cour des comptes, banque centrale
    if re.match(r"(ambassadeur|ambassadrice|charge e? d affaires|consul general|haut commissaire|representant permanent)", f):
        return 8  # diplomate
    if re.fullmatch(r"secretaire generale?( adjointe?)?( (du|de la) (ministere|presidence|gouvernement|primature"
                    r"|vice presidence)\b.*)?", f) and SIEGE_GOUVERNEMENT.search(tout):
        return 3  # secrétaire général de ministère, de la présidence
    dirigeant = re.match(r"((directeur|directrice) generale?|presidente? directeur general|presidente? directrice generale"
                         r"|presidente? du conseil d administration|presidente? du conseil de surveillance"
                         r"|(directeur|directrice) executi(f|ve)|administrat(eur|rice) generale?)\b", f)
    if dirigeant:
        if ORGANISME_PUBLIC.search(f):
            return 10  # dirigeant d'entreprise ou d'établissement public
        if re.match(r"(directeur|directrice) generale?\b", f) and SIEGE_GOUVERNEMENT.search(c):
            return 4  # directeur général de ministère
        return None
    if re.match(r"(directeur|directrice) de cabinet\b", f):
        return 4
    return None


# ---------------------------------------------------------------------------
# Comptes rendus du Conseil des ministres
# ---------------------------------------------------------------------------

RUBRIQUE = re.compile(
    r"^(?:A|À|Au|Aux)\s+(?:la\s+|l[’']\s*|le\s+)?(?:Présidence|Vice-Présidence|minist[eè]re|Primature|Sénat|Assemblée"
    r"|Cour|Haute|Conseil|Secrétariat|Médiat|Autorité|Commission|Grande|Ambassade)", re.I)
INTRODUCTION = re.compile(r"^(?:Les|La|Sous ce chapitre|Le Conseil|Il a été|Ont été|En plus)\b.*\b(?:prononc|nomm|promotion|désign)", re.I)
LISTE_SANS_CIVILITE = re.compile(r"^(?:Messieurs|Mesdames|Madame et messieurs|Mesdames et messieurs|Monsieur et madame)\.?$", re.I)
RE_PRESIDENT = re.compile(r"sous la (?:haute )?présidence de (?:Son Excellence,?\s+)?(?:Monsieur|Madame)\s+(.+?),"
                          r"\s*Président(?:e)? (?:de la République|du Conseil)", re.I)


def nominations_conseil(page: str) -> tuple[list[dict], str | None]:
    """Compte rendu du Conseil des ministres -> (nominations, président de
    séance). Chaque nomination : nom, fonction (intitulé lu), contexte
    (rubrique et titres), grade, ligne (telle que publiée)."""
    ls = lignes(page)
    president = next((m.group(1).strip() for l in ls if (m := RE_PRESIDENT.search(l))), None)
    debut = max((i for i, l in enumerate(ls) if re.search(r"mesures individuelles", l, re.I)), default=None)
    if debut is None:
        return [], president

    resultat: list[dict] = []
    # liste : les lignes qui suivent peuvent être des noms sans civilité
    # (après « Messieurs »...) ; fonction_liste : leur fonction commune.
    rubrique, introduction, titres, liste, fonction_liste = "", "", [], False, ""
    for ligne in ls[debut + 1:]:
        if re.match(r"^Fait à ", ligne):
            break
        sans_point = ligne.rstrip(" .:")
        if RUBRIQUE.match(sans_point) and not RE_CIVILITE.search(ligne) and ":" not in sans_point:
            rubrique, titres, liste, fonction_liste = sans_point, [], False, ""
            continue
        if INTRODUCTION.match(ligne) and not RE_CIVILITE.search(ligne):
            introduction = ligne
            m = re.search(r"\b(?:au|à la|aux)\s+((?:minist[eè]re|Présidence)[^:]*)", ligne, re.I)
            if m:
                rubrique, titres = "Au " + m.group(1).strip(" :."), []
            liste, fonction_liste = ligne.rstrip().endswith(":"), ""
            continue
        if LISTE_SANS_CIVILITE.match(ligne):
            liste = True
            continue

        # Fonction : personne(s), en prenant le dernier « : » suivi d'une personne.
        gauche, droite = None, None
        positions = [m.start() for m in re.finditer(":", ligne)]
        for p in reversed(positions):
            if _commence_par_personne(ligne[p + 1:].strip()):
                gauche, droite = ligne[:p].strip(), ligne[p + 1:].strip()
                break
        if droite is None and ":" in ligne and LISTE_SANS_CIVILITE.match(ligne.rsplit(":", 1)[1].strip()):
            # « Conseillers : Messieurs », noms sur les lignes suivantes.
            titres = (titres + [ligne.rsplit(":", 1)[0].strip()])[-3:]
            liste, fonction_liste = True, ligne.rsplit(":", 1)[0].strip()
            continue
        if droite is None:
            m = RE_CIVILITE.search(ligne)
            if m and m.start() > 0:
                gauche, droite = ligne[:m.start()].strip(" :"), ligne[m.start():]
            elif m or _grade_en_tete(ligne.split()) or (liste and _commence_par_personne(ligne)):
                gauche, droite = "", ligne
        personnes = personnes_dans(droite) if droite is not None else []
        if not personnes:
            # Ni personne ni rubrique : titre des lignes qui suivent.
            titres = (titres + [sans_point.rstrip(" :")])[-3:]
            liste = ligne.rstrip().endswith(":") or liste
            fonction_liste = ""
            continue

        titre = titres[-1] if titres else ""
        fonction = gauche or fonction_liste or titre
        contexte = " | ".join(x for x in [rubrique, *titres[:-1], titre if fonction != titre else "", introduction] if x)
        for nom, grade in personnes:
            resultat.append({"nom": nom, "fonction": fonction, "titre": titre if fonction != titre else "",
                             "contexte": contexte, "rubrique": rubrique, "grade": grade, "ligne": ligne})
        if gauche:
            # « Conseillers : Madame et messieurs A B » : la liste continue
            # sur les lignes suivantes, avec la même fonction.
            pluriel = re.match(r"(?:Messieurs|Mesdames|Madame et messieurs|Mesdames et messieurs)\b", droite, re.I)
            liste, fonction_liste = (True, gauche) if pluriel else (False, "")
    return resultat, president


def fonction_ppe(nomination: dict) -> int | None:
    """Classe une nomination lue par nominations_conseil."""
    n = classer(nomination["fonction"], nomination["contexte"], nomination.get("grade"))
    if n is None and nomination.get("titre"):
        # « Préfets ainsi qu'il suit : Alibori : Monsieur X » : la fonction
        # est dans le titre de la liste.
        n = classer(nomination["titre"], nomination["contexte"], nomination.get("grade"))
    return n


# ---------------------------------------------------------------------------
# Communiqués rédigés « X, qualité, est nommé F, en remplacement de Y »
# (Sénégal, Côte d'Ivoire...)
# ---------------------------------------------------------------------------

RE_AU_TITRE = re.compile(r"^(?:\d+\s*[-–.]\s*)?(?:Au titre (?:du|de la|de l[’']|des)|Au|À la|A la)\s*"
                         r"(?P<rubrique>(?:minist[eè]re|Présidence|Primature|Secrétariat)[^:;]*?)\s*[:;]?$", re.I)
RE_EST_NOMME = re.compile(
    r"^(?P<qui>.+?),?\s+(?:est|a été)\s+(?:nommée?|désignée?|reconduite?|confirmée?|promue?)\s+"
    r"(?:dans les fonctions de\s+|en qualité de\s+|aux fonctions de\s+|au poste de\s+)?(?P<fonction>.+?)"
    r"(?:,?\s+en remplacement d(?:e|u|e la|es)?\s+(?P<remplace>.+?))?\s*[;.]?\s*$", re.I)
RE_EN_QUALITE = re.compile(
    r"^(?P<qui>(?:Monsieur|Madame|M\.|Mme|Le|La)\s.+?),.*?\ben qualité d[e’']\s*(?P<fonction>.+?)"
    r"(?:,\s*avec résidence.*)?\s*[;.]?\s*$", re.I)
FIN_COMMUNIQUE = re.compile(r"^(?:Fait à |Date de publication|Les derniers conseils|Le Ministre .*Porte-?parole"
                            r"|Le Porte-?parole|Le Secrétaire général du Gouvernement$"
                            r"|[A-Z]\s*/?\s*[-–]\s*(?:COMMUNICATIONS?|DIVERS)\b)", re.I)


def _personne_de(qui: str) -> tuple[str, str | None] | None:
    """« Monsieur A B, titulaire d'un Master... » ou « Le professeur titulaire
    en histoire, BATCHANA Essohanam » : la personne est dans le premier
    morceau (entre virgules) qui en nomme exactement une."""
    for morceau in re.sub(r"\s*\(R\)", "", qui).split(","):
        personnes = personnes_dans(morceau)
        if len(personnes) == 1:
            return personnes[0]
    return None


def nominations_est_nomme(page: str) -> tuple[list[dict], str | None]:
    """Communiqué du Conseil des ministres (« Mesures individuelles ») rédigé
    phrase par phrase -> (nominations, président de séance). Chaque
    nomination : nom, fonction, contexte (rubrique « Au titre du
    ministère... »), grade, ligne, et remplace : personne remplacée (ancien
    titulaire), ou None."""
    ls = lignes(page)
    president = next((m.group(1).strip() for l in ls if (m := RE_PRESIDENT.search(l))), None)
    # Sans rubrique « Mesures individuelles » (Togo), tout le texte est lu.
    debut = max((i for i, l in enumerate(ls) if re.search(r"mesures individuelles", l, re.I)), default=-1)
    resultat, rubrique = [], ""
    for ligne in ls[debut + 1:]:
        if debut >= 0 and FIN_COMMUNIQUE.match(ligne):
            break
        m = RE_AU_TITRE.match(ligne)
        if m and not RE_EST_NOMME.match(ligne):
            rubrique = m.group("rubrique").rstrip(" :;")
            continue
        m = RE_EST_NOMME.match(ligne) or RE_EN_QUALITE.match(ligne)
        if not m:
            continue
        qui = m.group("qui")
        # « Au ministère de X, le Colonel A est nommé... » : rubrique en tête de phrase.
        t = re.match(r"^(?:Au|À la|A la)\s+((?:minist[eè]re|Présidence|Primature)[^,:]*)\s*[,:]\s*(.+)$", qui, re.I)
        if t:
            rubrique, qui = t.group(1).strip(), t.group(2)
        personne = _personne_de(qui)
        if not personne:
            continue
        nom, grade = personne
        fonction = m.group("fonction").strip(" ,;")
        remplace, remplace_grade = None, None
        if "remplace" in m.groupdict() and m.group("remplace"):
            ancien = _personne_de(m.group("remplace"))
            remplace, remplace_grade = ancien if ancien else (None, None)
        resultat.append({"nom": nom, "fonction": fonction, "titre": "", "contexte": rubrique, "rubrique": rubrique,
                         "grade": grade, "ligne": ligne, "remplace": remplace, "remplace_grade": remplace_grade})
    return resultat, president


# ---------------------------------------------------------------------------
# Pages « Monsieur NOM » suivi de sa fonction (composition du Gouvernement)
# ---------------------------------------------------------------------------

def membres_par_civilite(page: str) -> list[dict]:
    """Page où chaque membre est écrit « Monsieur Prénoms NOM » puis, à la
    ligne suivante, sa fonction -> [{nom, fonction, extrait}]."""
    ls = lignes(page)
    resultat = []
    for i, ligne in enumerate(ls[:-1]):
        if not re.match(r"^(?:Monsieur|Madame|M\.|Mme)\s", ligne) or RE_CIVILITE.search(ls[i + 1]):
            continue
        personnes = personnes_dans(ligne)
        fonction = ls[i + 1].strip()
        if len(personnes) == 1 and 3 <= len(fonction) <= 250:
            resultat.append({"nom": personnes[0][0], "fonction": fonction, "extrait": f"{ligne} — {fonction}"})
    return resultat


# ---------------------------------------------------------------------------
# Décrets
# ---------------------------------------------------------------------------

RE_TITRE_NOMINATION = re.compile(
    r"portant nomination d[eu]s?\s+(?P<personnes>(?:monsieur|madame|mademoiselle|messieurs|mesdames)\s.+?)"
    r"\s+en qualit[ée] d[e’']\s*(?P<fonction>.+?)\.?$", re.I)


def nomination_par_titre(titre: str) -> list[tuple[str, str]]:
    """« portant nomination de monsieur Damien MAMA en qualité de Ministre, ... »
    -> [(« Damien MAMA », « Ministre, ... »)]."""
    m = RE_TITRE_NOMINATION.search(re.sub(r"\s+", " ", titre))
    if not m:
        return []
    return [(nom, m.group("fonction").strip()) for nom, _ in personnes_dans(m.group("personnes"))]


RE_MEMBRE_GOUVERNEMENT = re.compile(
    r"\b(?:le|la)\s+(?P<fonction>[^:;]*?(?:Ministre|Garde des Sceaux|Secrétaire d['’]État|Premier ministre)[^:;]*?)"
    r"\s*(?:\(\s*[A-ZÀ-Ý0-9 ]{2,12}\s*\)\s*)?:?\s*(?P<civilite>monsieur|madame)\s+"
    r"(?P<nom>[^;]+?)(?=\s*;|\s+\d+\s*\.\s*l[ea]\s|\s*$)",
    re.I)


def composition_gouvernement(texte_decret: str) -> list[dict]:
    """Texte (lu par OCR) du décret portant composition du Gouvernement ->
    [{nom, fonction, extrait}]."""
    t = re.sub(r"\s+", " ", texte_decret)
    debut = re.search(r"compos[ée]e? comme suit", t, re.I)
    if debut:
        t = t[debut.end():]
    fin = re.search(r"\bArticle\s+2\b", t)
    if fin:
        t = t[:fin.start()]
    personnes = []
    for m in RE_MEMBRE_GOUVERNEMENT.finditer(t):
        trouve = nom_en_tete(m.group("nom").split())
        if not trouve:
            continue
        fonction = re.sub(r"^(?:\d+\s*\.\s*)?", "", m.group("fonction")).strip(" ,")
        fonction = fonction[0].upper() + fonction[1:]
        personnes.append({"nom": trouve[0], "fonction": fonction, "extrait": re.sub(r"\s+", " ", m.group(0)).strip()})
    return personnes
