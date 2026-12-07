import type { AlerteCentrale, ReseauDetecte } from "../../central-api";
import { brancherReseau, rendreReseau } from "../../components/reseau";
import type { Reseau } from "../../data/clients";
import { champ, e, jour, montant, surface } from "./commun";

// Graphe d'un réseau trouvé par le moteur. Deux sortes de liens :
//   - virement : un ou plusieurs virements enregistrés, fléchés dans le sens
//     de l'argent ;
//   - mandat : une procuration (règle I02), en trait plein sans flèche.
// Rien n'est ajouté aux opérations.

/** Les règles M01 et M02 (argent) ou I02 (mandataires) du catalogue sont le
 * point de départ de tout réseau. */
export const porteSurUnReseau = (a: AlerteCentrale) => a.source === "moteur" && /\b(M0[12]|I02)\b/.test(a.fondement);

const estMandat = (l: ReseauDetecte["liens"][number]) => l.nature === "mandat";

const heure = (le: string) => `${jour(le.slice(0, 10))} ${le.slice(11, 16)}`;

const enGraphe = (r: ReseauDetecte): Reseau => ({
  noeuds: r.noeuds.map((n) => ({ id: n.id, nom: n.nom, compte: n.compte ?? undefined, role: n.role, type: "personne", concerne: true })),
  liens: r.liens.map((l) =>
    estMandat(l)
      ? { source: l.source, cible: l.cible, famille: "mandat", label: "Procuration sur ce compte", concerne: true }
      : { source: l.source, cible: l.cible, famille: "transactionnel", label: montant(l.montant), concerne: true }),
});

/** `undefined` : calcul en cours ; `null` : plus rien dans les opérations. */
export function blocReseau(r: ReseauDetecte | null | undefined): string {
  if (!r) {
    return surface("Réseau de comptes", `<p>${r === undefined ? "Reconstitution du réseau à partir des opérations…" : "Ce réseau n'apparaît plus dans les opérations des 90 derniers jours."}</p>`);
  }
  const nom = new Map(r.noeuds.map((n) => [n.id, n.nom]));
  const virements = r.liens.filter((l) => !estMandat(l));
  const mandats = r.liens.filter(estMandat);
  const recus = virements.filter((l) => l.cible === "pivot").length;
  const parMandataire = new Map<string, string[]>();
  mandats.forEach((l) => parMandataire.set(l.source, [...(parMandataire.get(l.source) ?? []), nom.get(l.cible) ?? l.cible]));
  const aide = [
    virements.length ? `${recus} versement${recus > 1 ? "s" : ""} vers le compte pivot, ${virements.length - recus} depuis ce compte. Les flèches suivent l'argent.` : "",
    mandats.length ? "Les traits pleins sans flèche sont des procurations." : "",
    "Cliquez sur une personne pour voir son rôle.",
  ].filter(Boolean).join(" ");
  return surface("Réseau de comptes", `
    <div class="network-evidence">
      <div class="reseau">${rendreReseau(enGraphe(r), "pivot", { surligner: true })}</div>
      <p class="fiche__aide">${aide}</p>
      <div class="noeud-detail" id="noeud-detail" hidden></div>
    </div>
    ${parMandataire.size ? `<div class="table-scroll"><table class="table"><thead><tr><th>Mandataire</th><th>A procuration sur</th></tr></thead><tbody>${[...parMandataire]
      .map(([m, comptes]) => `<tr><td>${e(nom.get(m))}</td><td>${comptes.map(e).join(", ")}</td></tr>`)
      .join("")}</tbody></table></div>` : ""}
    ${virements.length ? `<div class="table-scroll"><table class="table" id="mouvements"><thead><tr><th>Date</th><th>De</th><th>Vers</th><th>Montant</th></tr></thead><tbody>${[...virements]
      .sort((x, y) => x.le.localeCompare(y.le))
      .map((l) => `<tr><td>${heure(l.le)}</td><td>${e(nom.get(l.source))}</td><td>${e(nom.get(l.cible))}</td><td>${montant(l.montant)}${l.nombre > 1 ? ` (${l.nombre} virements)` : ""}</td></tr>`)
      .join("")}</tbody></table></div>` : ""}`);
}

export function brancherGraphe(racine: HTMLElement, r: ReseauDetecte) {
  const panneau = racine.querySelector<HTMLElement>("#noeud-detail");
  if (!panneau) return;
  brancherReseau(racine, (id) => {
    const n = r.noeuds.find((x) => x.id === id);
    if (!n) return;
    const total = (cote: "source" | "cible") => r.liens.filter((l) => !estMandat(l) && l[cote] === id).reduce((s, l) => s + l.montant, 0);
    const procurations = r.liens.filter((l) => estMandat(l) && (l.source === id || l.cible === id)).length;
    panneau.innerHTML = `<div class="noeud-detail__nom">${e(n.nom)}</div>
      <div class="field-grid">${champ("Rôle", n.role)}${champ("Compte", n.compte ?? "Hors de la coopérative")}${champ("Reçu", montant(total("cible")))}${champ("Envoyé", montant(total("source")))}${procurations ? champ("Procurations", String(procurations)) : ""}</div>`;
    panneau.hidden = false;
  });
}
