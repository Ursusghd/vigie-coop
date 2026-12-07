// Graphe d'un réseau de comptes, sous le détail d'une alerte. Le moteur du
// poste le calcule et le joint à l'alerte : le téléphone le dessine, sans rien
// y ajouter.
//
// L'écran est étroit et haut : ceux qui versent à gauche, le compte pivot au
// milieu, ceux qui reçoivent à droite. L'argent se lit de gauche à droite, et
// chaque personne garde une zone assez haute pour le doigt. Les mandataires
// (règle I02) et les autres comptes sous leur procuration sont sur une
// dernière rangée, reliés en pointillés aux comptes sur lesquels ils ont
// procuration.

import type { GrapheReseau } from "./central";
import { echapper } from "./ui";

/** Les règles M01 et M02 (argent) ou I02 (mandataires) du catalogue sont le
 * point de départ de tout réseau. */
export const porteSurUnReseau = (fondement: string) => /\b(M0[12]|I02)\b/.test(fondement);

type Lien = GrapheReseau["liens"][number];
const estMandat = (l: Lien) => l.nature === "mandat";
const enBas = (n: GrapheReseau["noeuds"][number]) => n.role.startsWith("Mandataire") || n.role.startsWith("Autre compte");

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
  g.liens.filter((l) => !estMandat(l) && l[cote] === id).reduce((s, l) => s + l.montant, 0);

function dessin(g: GrapheReseau): string {
  const pivot = g.noeuds.find((n) => n.id === "pivot")!;
  const autres = g.noeuds.filter((n) => n.id !== "pivot");
  const virements = g.liens.filter((l) => !estMandat(l));
  const emet = (id: string) => virements.some((l) => l.source === id);
  const bas = autres.filter((n) => enBas(n) && n.role !== "Mandataire, compte personnel");
  const cotes = autres.filter((n) => !bas.includes(n));
  const gauche = cotes.filter((n) => emet(n.id));
  const droite = cotes.filter((n) => !emet(n.id));
  const haut = 26;
  const hauteurCotes = haut + Math.max(gauche.length, droite.length, 3) * PAS;
  const yPivot = haut + (hauteurCotes - haut) / 2;
  const yBas = hauteurCotes + PAS * 0.9;
  const hauteur = bas.length ? yBas + 44 : hauteurCotes;

  const place = new Map<string, { x: number; y: number; aGauche: boolean; enBas?: boolean }>();
  place.set("pivot", { x: CENTRE, y: yPivot, aGauche: false });
  [gauche, droite].forEach((liste, k) =>
    liste.forEach((n, i) =>
      place.set(n.id, { x: k ? X_DROITE : X_GAUCHE, y: yPivot + (i - (liste.length - 1) / 2) * PAS, aGauche: !k })));
  bas.forEach((n, i) => place.set(n.id, { x: (LARGEUR * (i + 1)) / (bas.length + 1), y: yBas, aGauche: false, enBas: true }));

  const traitsArgent = virements.map((l) => {
    const versPivot = l.cible === "pivot";
    if (!versPivot && l.source !== "pivot") return "";
    const p = place.get(versPivot ? l.source : l.cible);
    if (!p || p.enBas) return "";
    const s = p.aGauche ? 1 : -1;
    // Une personne qui verse et reçoit a deux traits, légèrement écartés.
    const e = p.aGauche && !versPivot ? 7 : 0;
    const a = [p.x + s * (R + 4), p.y + e];
    // Les arrivées s'étalent sur le bord du pivot au lieu de s'y empiler.
    const etale = Math.max(-1, Math.min(1, (p.y - yPivot) / (hauteurCotes / 2))) * 15 + e;
    const b = [CENTRE - s * (R_PIVOT + 5), yPivot + etale];
    const [d, f] = versPivot ? [a, b] : [b, a];
    const m = (d[0] + f[0]) / 2;
    return `<path class="reseau__flux" marker-end="url(#reseau-fleche)" d="M${d[0]} ${d[1].toFixed(1)} C${m} ${d[1].toFixed(1)} ${m} ${f[1].toFixed(1)} ${f[0]} ${f[1].toFixed(1)}"/>`;
  }).join("");
  const traitsMandat = g.liens.filter(estMandat).map((l) => {
    const a = place.get(l.source);
    const b = place.get(l.cible);
    if (!a || !b) return "";
    return `<line class="reseau__mandat" x1="${a.x.toFixed(1)}" y1="${a.y.toFixed(1)}" x2="${b.x.toFixed(1)}" y2="${b.y.toFixed(1)}"/>`;
  }).join("");

  const personnes = cotes.map((n) => {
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
  const dessous = bas.map((n) => {
    const p = place.get(n.id)!;
    const mandataire = n.role.startsWith("Mandataire");
    const largeur = LARGEUR / (bas.length + 1);
    return `<g class="reseau__noeud${mandataire ? " reseau__noeud--mandataire" : ""}" data-noeud="${echapper(n.id)}" role="button" tabindex="0" aria-label="${echapper(`${n.nom}, ${n.role}`)}">
      <rect class="reseau__zone" x="${(p.x - largeur / 2).toFixed(1)}" y="${p.y - 16}" width="${largeur.toFixed(1)}" height="54"/>
      ${mandataire ? `<rect x="${p.x - R}" y="${p.y - R}" width="${2 * R}" height="${2 * R}" rx="3"/>` : `<circle cx="${p.x}" cy="${p.y}" r="${R}"/>`}
      ${lignes(n.nom).map((t, i) => `<text x="${p.x.toFixed(1)}" y="${(p.y + R + 14 + i * 13).toFixed(1)}" text-anchor="middle">${echapper(t)}</text>`).join("")}
    </g>`;
  }).join("");

  return `<svg class="reseau__svg" viewBox="0 0 ${LARGEUR} ${hauteur}" role="group" aria-label="Réseau de ${g.noeuds.length} personnes et ${g.liens.length} liens">
    <defs><marker id="reseau-fleche" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="5" markerHeight="5" orient="auto"><path d="M0 0L10 5L0 10z"/></marker></defs>
    ${gauche.length ? `<text class="reseau__titre" x="0" y="12">Versent (${gauche.length})</text>` : ""}
    ${droite.length ? `<text class="reseau__titre" x="${LARGEUR}" y="12" text-anchor="end">${droite.some((n) => virements.some((l) => l.cible === n.id)) ? "Reçoivent" : "Sous procuration"} (${droite.length})</text>` : ""}
    ${bas.length ? `<text class="reseau__titre" x="0" y="${(yBas - 26).toFixed(1)}">Procurations (pointillés)</text>` : ""}
    ${traitsMandat}${traitsArgent}${personnes}${dessous}
    <g class="reseau__noeud reseau__noeud--pivot" data-noeud="pivot" role="button" tabindex="0" aria-label="${echapper(`${pivot.nom}, ${pivot.role}`)}">
      <circle cx="${CENTRE}" cy="${yPivot}" r="${R_PIVOT}"/>
      ${lignes(pivot.nom).map((t, i) => `<text x="${CENTRE}" y="${yPivot + R_PIVOT + 16 + i * 13}" text-anchor="middle">${echapper(t)}</text>`).join("")}
    </g>
  </svg>`;
}

export function blocReseau(g: GrapheReseau | null): string {
  if (!g || !g.liens.length || !g.noeuds.some((n) => n.id === "pivot")) return "";
  const nom = new Map(g.noeuds.map((n) => [n.id, n.nom]));
  const mouvements = g.liens.filter((l) => !estMandat(l)).sort((a, b) => a.le.localeCompare(b.le));
  const parMandataire = new Map<string, string[]>();
  g.liens.filter(estMandat).forEach((l) => parMandataire.set(l.source, [...(parMandataire.get(l.source) ?? []), nom.get(l.cible) ?? l.cible]));
  return `<div class="bloc reseau">
    <div class="bloc__titre">Réseau de comptes</div>
    ${dessin(g)}
    <div class="reseau__detail" id="reseau-detail" aria-live="polite">Touchez une personne pour voir son rôle.</div>
    ${[...parMandataire].map(([m, comptes]) => `<div class="ligne"><span>Procuration</span><span><b>${echapper(nom.get(m))}</b> sur ${comptes.map(echapper).join(", ")}</span></div>`).join("")}
    ${mouvements.length ? `<details class="reseau__mouvements"><summary>Voir les ${mouvements.length} mouvements</summary>
      ${mouvements.map((l) => `<div class="ligne"><span>${quand(l.le)}</span><span>${echapper(nom.get(l.source))} → ${echapper(nom.get(l.cible))}<br><b>${somme(l.montant)}</b>${l.nombre > 1 ? ` (${l.nombre} virements)` : ""}</span></div>`).join("")}
    </details>` : ""}
    <div class="client__meta">Établi par le moteur du poste le ${new Date(g.etabliLe).toLocaleDateString("fr-FR")}.</div>
  </div>`;
}

export function brancherReseau(zone: HTMLElement, g: GrapheReseau) {
  const detail = zone.querySelector<HTMLElement>("#reseau-detail");
  if (!detail) return;
  const noeuds = zone.querySelectorAll<SVGGElement>("[data-noeud]");
  const nom = (id: string) => g.noeuds.find((x) => x.id === id)?.nom ?? id;
  const choisir = (el: SVGGElement) => {
    const n = g.noeuds.find((x) => x.id === el.dataset.noeud);
    if (!n) return;
    noeuds.forEach((x) => x.classList.toggle("reseau__noeud--choisi", x === el));
    const ligne = (a: string, b: string) => `<div class="ligne"><span>${a}</span><span>${b}</span></div>`;
    const recu = total(g, n.id, "cible");
    const envoye = total(g, n.id, "source");
    const procurations = g.liens.filter((l) => estMandat(l) && l.source === n.id).map((l) => nom(l.cible));
    const sousMandat = g.liens.filter((l) => estMandat(l) && l.cible === n.id).map((l) => nom(l.source));
    detail.innerHTML = `<div class="carte__titre">${echapper(n.nom)}</div>
      ${ligne("Rôle", echapper(n.role))}${ligne("Compte", echapper(n.compte ?? "Hors de la coopérative"))}
      ${recu ? ligne("Reçu", somme(recu)) : ""}${envoye ? ligne("Envoyé", somme(envoye)) : ""}
      ${procurations.length ? ligne("Procuration sur", procurations.map(echapper).join(", ")) : ""}
      ${sousMandat.length ? ligne("Mandataire", sousMandat.map(echapper).join(", ")) : ""}`;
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
