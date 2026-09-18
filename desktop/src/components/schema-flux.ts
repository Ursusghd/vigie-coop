import type { Reseau } from "../data/clients";

// Schéma statique du flux financier, pour la pièce jointe d'une déclaration
// d'opération suspecte (écran « Déclaration », rubrique pièces jointes).
// Distinct du graphe réseau interactif de reseau.ts, qui reste radial, sans
// montants visibles et sans cette disposition en couches : deux usages
// différents. Ici, l'exhibit doit se lire seul, hors contexte applicatif,
// donc les montants apparaissent en clair sur chaque flèche.
//
// Disposition déterministe, sans simulation physique, pour la même raison
// que le graphe réseau : un document versé à un dossier doit rendre
// exactement la même image à chaque génération.
//
// Ne montre que la couche transactionnelle de la portion à l'origine de
// l'alerte (liens `famille === "transactionnel"` et `concerne === true`) :
// c'est la circulation de fonds que l'exposé des motifs doit illustrer, pas
// la structure juridique (mandats), déjà couverte par le mode preuve du
// graphe réseau.

const LARGEUR_CARTE = 190;
const HAUTEUR_CARTE = 54;
const ESPACE_X = 44;
const ESPACE_Y = 96;
const MARGE = 32;

function echapper(texte: string): string {
  return texte.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

interface NoeudFlux {
  id: string;
  nom: string;
  compte?: string;
  couche: number;
  x: number;
  y: number;
}

interface AreteFlux {
  d: string;
  milieuX: number;
  milieuY: number;
  label: string;
}

/**
 * Génère le SVG du schéma en couches. Renvoie `null` si le dossier n'a
 * aucun flux transactionnel dans sa portion concernée (rien à illustrer).
 */
export function genererSchemaFlux(reseau: Reseau): string | null {
  const flux = reseau.liens.filter((l) => l.famille === "transactionnel" && l.concerne);
  if (flux.length === 0) return null;

  const noeudsParId = new Map(reseau.noeuds.map((n) => [n.id, n]));
  const idsImpliques = new Set<string>();
  flux.forEach((l) => {
    idsImpliques.add(l.source);
    idsImpliques.add(l.cible);
  });

  // Attribution des couches : plus long chemin depuis une source (aucune
  // entrée), par relaxation successive — correct sur un graphe orienté
  // acyclique, tel qu'un flux de fonds tracé dans le temps l'est toujours.
  const couche = new Map<string, number>();
  idsImpliques.forEach((id) => couche.set(id, 0));
  for (let passe = 0; passe < idsImpliques.size; passe += 1) {
    let stable = true;
    flux.forEach((l) => {
      const suggestion = (couche.get(l.source) ?? 0) + 1;
      if (suggestion > (couche.get(l.cible) ?? 0)) {
        couche.set(l.cible, suggestion);
        stable = false;
      }
    });
    if (stable) break;
  }

  const nombreCouches = Math.max(...couche.values()) + 1;
  const parCouche: string[][] = Array.from({ length: nombreCouches }, () => []);
  idsImpliques.forEach((id) => parCouche[couche.get(id)!].push(id));
  parCouche.forEach((ids) => ids.sort()); // ordre déterministe, indépendant de la découverte

  const largeurCanevas =
    Math.max(...parCouche.map((ids) => ids.length)) * (LARGEUR_CARTE + ESPACE_X) - ESPACE_X + MARGE * 2;
  const hauteurCanevas = nombreCouches * HAUTEUR_CARTE + (nombreCouches - 1) * ESPACE_Y + MARGE * 2;

  const noeuds = new Map<string, NoeudFlux>();
  parCouche.forEach((ids, indexCouche) => {
    const largeurLigne = ids.length * LARGEUR_CARTE + (ids.length - 1) * ESPACE_X;
    const departX = (largeurCanevas - largeurLigne) / 2;
    ids.forEach((id, i) => {
      const source = noeudsParId.get(id);
      noeuds.set(id, {
        id,
        nom: source?.nom ?? id,
        compte: source?.compte,
        couche: indexCouche,
        x: departX + i * (LARGEUR_CARTE + ESPACE_X),
        y: MARGE + indexCouche * (HAUTEUR_CARTE + ESPACE_Y),
      });
    });
  });

  const aretes: AreteFlux[] = flux.map((l) => {
    const a = noeuds.get(l.source)!;
    const b = noeuds.get(l.cible)!;
    const x1 = a.x + LARGEUR_CARTE / 2;
    const y1 = a.y + HAUTEUR_CARTE;
    const x2 = b.x + LARGEUR_CARTE / 2;
    const y2 = b.y;
    const dy = (y2 - y1) * 0.4;
    return {
      d: `M ${x1} ${y1} C ${x1} ${y1 + dy}, ${x2} ${y2 - dy}, ${x2} ${y2}`,
      milieuX: (x1 + x2) / 2,
      milieuY: (y1 + y2) / 2,
      label: l.label,
    };
  });

  const noeudsHtml = Array.from(noeuds.values())
    .map(
      (n) => `
      <g transform="translate(${n.x}, ${n.y})">
        <rect class="flux__forme" width="${LARGEUR_CARTE}" height="${HAUTEUR_CARTE}" rx="8" />
        <text class="flux__nom" x="${LARGEUR_CARTE / 2}" y="${n.compte ? 22 : HAUTEUR_CARTE / 2 + 5}" text-anchor="middle">${echapper(n.nom)}</text>
        ${n.compte ? `<text class="flux__compte" x="${LARGEUR_CARTE / 2}" y="38" text-anchor="middle">${echapper(n.compte)}</text>` : ""}
      </g>`
    )
    .join("");

  const aretesHtml = aretes
    .map(
      (a) => `
      <path class="flux__trait" d="${a.d}" marker-end="url(#flux-fleche)" />
      <g transform="translate(${a.milieuX}, ${a.milieuY})">
        <rect class="flux__etiquette-fond" x="${-(a.label.length * 3.6 + 10)}" y="-11" width="${a.label.length * 7.2 + 20}" height="22" rx="11" />
        <text class="flux__etiquette" text-anchor="middle" dy="4">${echapper(a.label)}</text>
      </g>`
    )
    .join("");

  return `
    <svg class="flux-svg" viewBox="0 0 ${largeurCanevas} ${hauteurCanevas}" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Schéma du flux financier concerné">
      <defs>
        <marker id="flux-fleche" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
          <path d="M 0 0 L 10 5 L 0 10 z" class="flux__fleche" />
        </marker>
      </defs>
      ${aretesHtml}
      ${noeudsHtml}
    </svg>
  `;
}
