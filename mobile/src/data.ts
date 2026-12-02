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

export const alertes: Alerte[] = [
  {
    id: "al-010",
    gravite: "critique",
    categorie: "compte mule",
    echeanceMinutes: 214,
    recueIlYaMinutes: 26,
    client: "AGBODJAN Firmin",
    comptes: "CP-12044 · CP-12088",
    motifs: [
      "Huit comptes alimentent un mandataire unique en 36 heures",
      "Reversement global de 23 180 000 FCFA vers le titulaire",
      "Aucun lien familial déclaré sur le mandataire pivot",
    ],
    montant: 23_180_000,
    fondement: "Concentration de flux par mandataire commun et reversement au dessus du seuil déclaratif.",
    luePar: null,
    priseEnChargePar: null,
    actionsPrises: [],
  },
  {
    id: "al-001",
    gravite: "critique",
    categorie: "sanctions",
    echeanceMinutes: 47,
    recueIlYaMinutes: 193,
    client: "KOFFI Jean",
    comptes: "CP-10245 · CP-10389 · CP-10502",
    motifs: [
      "Correspondance probable sur liste de sanctions (jeu de démonstration fictif)",
      "Cumul journalier de 14 850 000 FCFA sur trois comptes",
    ],
    montant: 14_850_000,
    fondement: "Correspondance de liste à trancher et cumul proche du seuil déclaratif.",
    luePar: null,
    priseEnChargePar: null,
    actionsPrises: [],
  },
  {
    id: "al-011",
    gravite: "elevee",
    categorie: "compte mule",
    echeanceMinutes: 540,
    recueIlYaMinutes: 58,
    client: "MEDJI Constant",
    comptes: "CP-14900",
    motifs: [
      "Sept dépôts de mandataires distincts en moins de 4 heures",
      "Aucun montant unitaire au dessus de 300 000 FCFA",
    ],
    montant: 1_530_000,
    fondement: "Fractionnement de versements sous les seuils et mandataires récemment ajoutés.",
    luePar: null,
    priseEnChargePar: null,
    actionsPrises: [],
  },
  {
    id: "al-003",
    gravite: "moderee",
    categorie: "profil",
    echeanceMinutes: null,
    recueIlYaMinutes: 320,
    client: "SOGLO Bernard",
    comptes: "CP-11002",
    motifs: ["Activité 23 fois supérieure au revenu déclaré"],
    montant: 4_100_000,
    fondement: "Écart entre le profil déclaré et l'activité constatée.",
    luePar: "ZINSOU M. à 09:40",
    priseEnChargePar: "ZINSOU M.",
    actionsPrises: [],
  },
];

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
