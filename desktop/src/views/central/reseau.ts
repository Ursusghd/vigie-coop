import type { AlerteCentrale, ReseauDetecte } from "../../central-api";
import { brancherReseau, rendreReseau } from "../../components/reseau";
import type { Reseau } from "../../data/clients";
import { champ, e, jour, montant, surface } from "./commun";

// Graphe d'un réseau trouvé par le moteur. Chaque lien est un ou plusieurs
// virements enregistrés : rien n'est ajouté aux opérations.

/** Les règles M01 et M02 du catalogue sont le point de départ de tout réseau. */
export const porteSurUnReseau = (a: AlerteCentrale) => a.source === "moteur" && /\bM0[12]\b/.test(a.fondement);

const heure = (le: string) => `${jour(le.slice(0, 10))} ${le.slice(11, 16)}`;

const enGraphe = (r: ReseauDetecte): Reseau => ({
  noeuds: r.noeuds.map((n) => ({ id: n.id, nom: n.nom, compte: n.compte ?? undefined, role: n.role, type: "personne", concerne: true })),
  liens: r.liens.map((l) => ({ source: l.source, cible: l.cible, famille: "transactionnel", label: montant(l.montant), concerne: true })),
});

/** `undefined` : calcul en cours ; `null` : plus rien dans les opérations. */
export function blocReseau(r: ReseauDetecte | null | undefined): string {
  if (!r) {
    return surface("Réseau de comptes", `<p>${r === undefined ? "Reconstitution du réseau à partir des opérations…" : "Ce réseau n'apparaît plus dans les opérations des 90 derniers jours."}</p>`);
  }
  const nom = new Map(r.noeuds.map((n) => [n.id, n.nom]));
  const recus = r.liens.filter((l) => l.cible === "pivot").length;
  return surface("Réseau de comptes", `
    <div class="network-evidence">
      <div class="reseau">${rendreReseau(enGraphe(r), "pivot", { surligner: true })}</div>
      <p class="fiche__aide">${recus} versement${recus > 1 ? "s" : ""} vers le compte pivot, ${r.liens.length - recus} depuis ce compte. Les flèches suivent l'argent. Cliquez sur une personne pour voir son rôle.</p>
      <div class="noeud-detail" id="noeud-detail" hidden></div>
    </div>
    <div class="table-scroll"><table class="table" id="mouvements"><thead><tr><th>Date</th><th>De</th><th>Vers</th><th>Montant</th></tr></thead><tbody>${[...r.liens]
      .sort((x, y) => x.le.localeCompare(y.le))
      .map((l) => `<tr><td>${heure(l.le)}</td><td>${e(nom.get(l.source))}</td><td>${e(nom.get(l.cible))}</td><td>${montant(l.montant)}${l.nombre > 1 ? ` (${l.nombre} virements)` : ""}</td></tr>`)
      .join("")}</tbody></table></div>`);
}

export function brancherGraphe(racine: HTMLElement, r: ReseauDetecte) {
  const panneau = racine.querySelector<HTMLElement>("#noeud-detail");
  if (!panneau) return;
  brancherReseau(racine, (id) => {
    const n = r.noeuds.find((x) => x.id === id);
    if (!n) return;
    const total = (cote: "source" | "cible") => r.liens.filter((l) => l[cote] === id).reduce((s, l) => s + l.montant, 0);
    panneau.innerHTML = `<div class="noeud-detail__nom">${e(n.nom)}</div>
      <div class="field-grid">${champ("Rôle", n.role)}${champ("Compte", n.compte ?? "Hors de la coopérative")}${champ("Reçu", montant(total("cible")))}${champ("Envoyé", montant(total("source")))}</div>`;
    panneau.hidden = false;
  });
}
