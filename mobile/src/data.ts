// Plus aucune donnée fictive (mode démonstration retiré le 14/12/2026) :
// ces tableaux ne servent que de mémoire de travail pour les données réelles.
// Données factices alignées sur le poste de travail. Elles proviendront de la
// même interface serveur une fois celle-ci en place.

export type Gravite = "critique" | "elevee" | "moderee";

export type CodeAction =
  | "suspendre_operation"
  | "geler_avoirs"
  | "surveillance_renforcee"
  | "suspendre_mandataire"
  | "prendre_en_charge"
  | "escalader"
  | "demander_complement"
  | "consigner";

export interface Action {
  code: CodeAction;
  libelle: string;
  /** Effet réel sur un client : exige ré-authentification et confirmation. */
  effetReel: boolean;
  note: string;
  fondement?: string;
}

export const ACTIONS: Action[] = [
  {
    code: "suspendre_operation",
    libelle: "Suspendre l'opération en cours",
    effetReel: true,
    note: "L'opération ne sera pas exécutée au guichet",
    fondement: "Loi 2024-01, art. 25 b)",
  },
  {
    code: "geler_avoirs",
    libelle: "Geler les avoirs",
    effetReel: true,
    note: "Irréversible depuis le mobile, obligation légale sous 24 h",
    fondement: "Loi 2024-01, art. 2 pt 49 et 50",
  },
  {
    code: "surveillance_renforcee",
    libelle: "Placer sous surveillance renforcée",
    effetReel: true,
    note: "Seuils abaissés, chaque opération examinée",
    fondement: "Loi 2024-01, art. 29 d)",
  },
  {
    code: "suspendre_mandataire",
    libelle: "Suspendre le mandataire",
    effetReel: true,
    note: "Le mandataire ne pourra plus opérer sur le compte",
    fondement: "Loi 2024-01, art. 16 et 25",
  },
  {
    code: "prendre_en_charge",
    libelle: "Prendre en charge",
    effetReel: false,
    note: "L'alerte cesse d'être orpheline",
  },
  {
    code: "escalader",
    libelle: "Escalader au responsable",
    effetReel: false,
    note: "Transfert de responsabilité, tracé",
  },
  {
    code: "demander_complement",
    libelle: "Demander un complément à l'agence",
    effetReel: false,
    note: "Demande opérationnelle, sans motif de soupçon",
  },
  {
    code: "consigner",
    libelle: "Consigner une instruction",
    effetReel: false,
    note: "Note portée au journal du dossier",
  },
];

export interface Alerte {
  id: string;
  gravite: Gravite;
  categorie: string;
  /** Minutes restantes avant l'échéance réglementaire. */
  echeanceMinutes: number | null;
  recueIlYaMinutes: number;
  // Ce qui suit n'apparaît jamais dans la file : uniquement après ouverture
  // et ré-authentification.
  client: string;
  comptes: string;
  /** Client de la base centrale rattaché à l'alerte, s'il y en a un. */
  clientId?: number | null;
  motifs: string[];
  montant: number;
  fondement: string;
  luePar: string | null;
  priseEnChargePar: string | null;
  actionsPrises: { code: CodeAction; libelle: string; horodatage: string; motif: string }[];
}

export const alertes: Alerte[] = [];

export function formaterFCFA(montant: number): string {
  return `${montant.toLocaleString("fr-FR")} FCFA`;
}

export function formaterDuree(minutes: number): string {
  if (minutes < 60) return `${minutes} min`;
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return m === 0 ? `${h} h` : `${h} h ${m.toString().padStart(2, "0")}`;
}

export function heureCourante(): string {
  return new Date().toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
}
