// Familles d'alertes : chaque alerte, quelle que soit sa source (base
// centrale, moteur du poste, profilage, règles locales), se range dans une
// famille que l'agent peut filtrer. Même classement que la fonction
// vigie_famille de la base centrale (central/administration.sql) et que
// desktop/src/familles.ts : à modifier aux trois endroits.

export type Famille =
  | "compte_mule"
  | "reseau"
  | "mandataires"
  | "seuil_legal"
  | "pays_risque"
  | "identification"
  | "comportement";

export const FAMILLES: { id: Famille; libelle: string; aide: string }[] = [
  { id: "compte_mule", libelle: "Compte mule", aide: "Compte qui collecte l'argent de nombreuses personnes et le fait ressortir aussitôt." },
  { id: "reseau", libelle: "Réseau de blanchiment", aide: "Plusieurs comptes reliés par des virements inhabituels : convergence, distribution, circuit." },
  { id: "mandataires", libelle: "Lien avec des mandataires", aide: "Une même personne a procuration sur les comptes de plusieurs titulaires." },
  { id: "seuil_legal", libelle: "Seuil légal et fractionnement", aide: "Espèces ou cumul au-delà des seuils de la loi, ou opérations découpées pour rester dessous." },
  { id: "pays_risque", libelle: "Pays à risque", aide: "Opération avec un pays des listes du GAFI." },
  { id: "identification", libelle: "Identification, PPE, sanctions", aide: "Pièce expirée, personne politiquement exposée, nom proche d'une liste de sanctions." },
  { id: "comportement", libelle: "Comportement inhabituel", aide: "Écart avec les habitudes du client : montant, cumul, heure, canal." },
];

export function familleDe(categorie: string | null | undefined): Famille {
  const c = (categorie ?? "").toLowerCase();
  if (c.includes("mule")) return "compte_mule";
  if (c.includes("mandataire")) return "mandataires";
  if (["réseau", "convergence", "distribution", "circuit"].some((m) => c.includes(m))) return "reseau";
  if (["seuil", "espèces", "fractionnement", "déclar"].some((m) => c.includes(m))) return "seuil_legal";
  if (["juridiction", "pays", "gafi"].some((m) => c.includes(m))) return "pays_risque";
  if (["kyc", "ppe", "sanction", "pièce", "liste", "identification"].some((m) => c.includes(m))) return "identification";
  return "comportement";
}

export const libelleFamille = (f: Famille) => FAMILLES.find((x) => x.id === f)!.libelle;

/** Pastille de famille, à placer dans une ligne d'alerte. */
export const pastilleFamille = (f: Famille) =>
  `<span class="famille famille--${f}" title="${FAMILLES.find((x) => x.id === f)!.aide}">${libelleFamille(f)}</span>`;
