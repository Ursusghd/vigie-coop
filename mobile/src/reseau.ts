// Graphe d'un réseau de comptes, sous le détail d'une alerte. Le moteur du
// poste le calcule et le joint à l'alerte : le téléphone le dessine, sans rien
// y ajouter.
//
// L'écran est étroit et haut : ceux qui versent à gauche, le compte pivot au
// milieu, ceux qui reçoivent à droite. L'argent se lit de gauche à droite, et
// chaque personne garde une zone assez haute pour le doigt.

import type { GrapheReseau } from "./central";
import { echapper } from "./ui";

/** Les règles M01 et M02 du catalogue sont le point de départ de tout réseau. */
export const porteSurUnReseau = (fondement: string) => /\bM0[12]\b/.test(fondement);

const LARGEUR = 340;
const PAS = 50; // hauteur d'une personne
const X_GAUCHE = 88;
const X_DROITE = LARGEUR - X_GAUCHE;
const CENTRE = LARGEUR / 2;
const R = 9;
const R_PIVOT = 22;
const LIGNE_MAX = 13; // caractères par ligne de nom

const somme = (m: number) => `${Math.round(m).toLocaleString("fr-FR")} FCFA`;
const court = (t: string) => (t.length > LIGNE_MAX ? `${t.slice(0, LIGNE_MAX - 1)}…` : t);
const quand = (le: string) => `${le.slice(8, 10)}/${le.slice(5, 7)} ${le.slice(11, 16)}`;

/** Nom sur deux lignes au plus, coupé entre deux mots. */
function lignes(nom: string): string[] {
  const mots = nom.split(/\s+/);
  let premiere = mots.shift() ?? "";
  while (mots.length > 1 && `${premiere} ${mots[0]}`.length <= LIGNE_MAX) premiere += ` ${mots.shift()}`;
  return [premiere, mots.join(" ")].filter(Boolean).map(court);
}

const total = (g: GrapheReseau, id: string, cote: "source" | "cible") =>
  g.liens.filter((l) => l[cote] === id).reduce((s, l) => s + l.montant, 0);

function dessin(g: GrapheReseau): string {
  const pivot = g.noeuds.find((n) => n.id === "pivot")!;
  const autres = g.noeuds.filter((n) => n.id !== "pivot");
  const emet = (id: string) => g.liens.some((l) => l.source === id);
  const gauche = autres.filter((n) => emet(n.id));
  const droite = autres.filter((n) => !emet(n.id));
  const haut = 26;
  const hauteur = haut + Math.max(gauche.length, droite.length, 3) * PAS;
  const yPivot = haut + (hauteur - haut) / 2;

  const place = new Map<string, { x: number; y: number; aGauche: boolean }>();
  [gauche, droite].forEach((liste, k) =>
    liste.forEach((n, i) =>
      place.set(n.id, { x: k ? X_DROITE : X_GAUCHE, y: yPivot + (i - (liste.length - 1) / 2) * PAS, aGauche: !k })));

  const traits = g.liens.map((l) => {
    const versPivot = l.cible === "pivot";
    const p = place.get(versPivot ? l.source : l.cible);
    if (!p) return "";
    const s = p.aGauche ? 1 : -1;
    // Une personne qui verse et reçoit a deux traits, légèrement écartés.
    const e = p.aGauche && !versPivot ? 7 : 0;
    const a = [p.x + s * (R + 4), p.y + e];
    // Les arrivées s'étalent sur le bord du pivot au lieu de s'y empiler.
    const etale = Math.max(-1, Math.min(1, (p.y - yPivot) / (hauteur / 2))) * 15 + e;
    const b = [CENTRE - s * (R_PIVOT + 5), yPivot + etale];
    const [d, f] = versPivot ? [a, b] : [b, a];
    const m = (d[0] + f[0]) / 2;
    return `<path class="reseau__flux" marker-end="url(#reseau-fleche)" d="M${d[0]} ${d[1].toFixed(1)} C${m} ${d[1].toFixed(1)} ${m} ${f[1].toFixed(1)} ${f[0]} ${f[1].toFixed(1)}"/>`;
  }).join("");

  const personnes = autres.map((n) => {
    const p = place.get(n.id)!;
    const nom = lignes(n.nom);
    const x = p.aGauche ? p.x - R - 6 : p.x + R + 6;
    const y0 = p.y - (nom.length - 1) * 6.5 + 4;
    return `<g class="reseau__noeud" data-noeud="${echapper(n.id)}" role="button" tabindex="0" aria-label="${echapper(`${n.nom}, ${n.role}`)}">
      <rect class="reseau__zone" x="${p.aGauche ? 0 : p.x - R - 6}" y="${p.y - PAS / 2}" width="${X_GAUCHE + R + 6}" height="${PAS}"/>
      <circle cx="${p.x}" cy="${p.y}" r="${R}"/>
      ${nom.map((t, i) => `<text x="${x}" y="${(y0 + i * 13).toFixed(1)}" text-anchor="${p.aGauche ? "end" : "start"}">${echapper(t)}</text>`).join("")}
    </g>`;
  }).join("");

  return `<svg class="reseau__svg" viewBox="0 0 ${LARGEUR} ${hauteur}" role="group" aria-label="Réseau de ${g.noeuds.length} personnes et ${g.liens.length} liens">
    <defs><marker id="reseau-fleche" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="5" markerHeight="5" orient="auto"><path d="M0 0L10 5L0 10z"/></marker></defs>
    ${gauche.length ? `<text class="reseau__titre" x="0" y="12">Versent (${gauche.length})</text>` : ""}
    ${droite.length ? `<text class="reseau__titre" x="${LARGEUR}" y="12" text-anchor="end">Reçoivent (${droite.length})</text>` : ""}
    ${traits}${personnes}
    <g class="reseau__noeud reseau__noeud--pivot" data-noeud="pivot" role="button" tabindex="0" aria-label="${echapper(`${pivot.nom}, ${pivot.role}`)}">
      <circle cx="${CENTRE}" cy="${yPivot}" r="${R_PIVOT}"/>
      ${lignes(pivot.nom).map((t, i) => `<text x="${CENTRE}" y="${yPivot + R_PIVOT + 16 + i * 13}" text-anchor="middle">${echapper(t)}</text>`).join("")}
    </g>
  </svg>`;
}

export function blocReseau(g: GrapheReseau | null): string {
  if (!g || !g.liens.length || !g.noeuds.some((n) => n.id === "pivot")) return "";
  const nom = new Map(g.noeuds.map((n) => [n.id, n.nom]));
  const mouvements = [...g.liens].sort((a, b) => a.le.localeCompare(b.le));
  return `<div class="bloc reseau">
    <div class="bloc__titre">Réseau de comptes</div>
    ${dessin(g)}
    <div class="reseau__detail" id="reseau-detail" aria-live="polite">Touchez une personne pour voir son rôle.</div>
    <details class="reseau__mouvements"><summary>Voir les ${mouvements.length} mouvements</summary>
      ${mouvements.map((l) => `<div class="ligne"><span>${quand(l.le)}</span><span>${echapper(nom.get(l.source))} → ${echapper(nom.get(l.cible))}<br><b>${somme(l.montant)}</b>${l.nombre > 1 ? ` (${l.nombre} virements)` : ""}</span></div>`).join("")}
    </details>
    <div class="client__meta">Établi par le moteur du poste le ${new Date(g.etabliLe).toLocaleDateString("fr-FR")}.</div>
  </div>`;
}

export function brancherReseau(zone: HTMLElement, g: GrapheReseau) {
  const detail = zone.querySelector<HTMLElement>("#reseau-detail");
  if (!detail) return;
  const noeuds = zone.querySelectorAll<SVGGElement>("[data-noeud]");
  const choisir = (el: SVGGElement) => {
    const n = g.noeuds.find((x) => x.id === el.dataset.noeud);
    if (!n) return;
    noeuds.forEach((x) => x.classList.toggle("reseau__noeud--choisi", x === el));
    const ligne = (a: string, b: string) => `<div class="ligne"><span>${a}</span><span>${b}</span></div>`;
    const recu = total(g, n.id, "cible");
    const envoye = total(g, n.id, "source");
    detail.innerHTML = `<div class="carte__titre">${echapper(n.nom)}</div>
      ${ligne("Rôle", echapper(n.role))}${ligne("Compte", echapper(n.compte ?? "Hors de la coopérative"))}
      ${recu ? ligne("Reçu", somme(recu)) : ""}${envoye ? ligne("Envoyé", somme(envoye)) : ""}`;
  };
  noeuds.forEach((el) => {
    el.addEventListener("click", () => choisir(el));
    el.addEventListener("keydown", (e) => {
      if (e.key !== "Enter" && e.key !== " ") return;
      e.preventDefault();
      choisir(el);
    });
  });
}
