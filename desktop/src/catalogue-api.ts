import { invoke } from "@tauri-apps/api/core";

// Catalogue des règles de détection (voir src-tauri/src/catalogue.rs).
// Donnée de référence, en lecture seule : les seuils que la Coopec ajuste
// elle-même vivent dans le module des règles locales, pas ici.

export type FamilleRegle =
  | "mule"
  | "structuration"
  | "graphe"
  | "sanctions"
  | "identite"
  | "comportement"
  | "proliferation";

export type TypeFondement = "obligation_legale" | "indicateur_de_risque";
export type StatutRegle = "implemente" | "partiel" | "planifie" | "hors_perimetre";
export type NiveauRisque = "faible" | "modere" | "eleve" | "critique";

export interface RegleCatalogue {
  code: string;
  famille: FamilleRegle;
  libelle: string;
  detection: string;
  donneesRequises: string;
  fenetre: string;
  seuil: string;
  niveauRisque: NiveauRisque;
  typeFondement: TypeFondement;
  fondementLegal: string | null;
  fauxPositifs: string;
  statut: StatutRegle;
  module: string | null;
  note: string | null;
}

export interface ScenarioCatalogue {
  code: string;
  libelle: string;
  description: string;
  niveauRisque: NiveauRisque;
  reglesRequises: string[];
  reglesContributives: string[];
  suiteAttendue: string;
}

export interface SyntheseCatalogue {
  total: number;
  implemente: number;
  partiel: number;
  planifie: number;
  horsPerimetre: number;
  obligationsLegales: number;
  indicateursDeRisque: number;
}

export function listerReglesCatalogue(): Promise<RegleCatalogue[]> {
  return invoke<RegleCatalogue[]>("list_catalogue_regles");
}

export function listerScenariosCatalogue(): Promise<ScenarioCatalogue[]> {
  return invoke<ScenarioCatalogue[]>("list_catalogue_scenarios");
}

export function syntheseCatalogue(): Promise<SyntheseCatalogue> {
  return invoke<SyntheseCatalogue>("get_catalogue_synthese");
}

export const LIBELLE_FAMILLE: Record<FamilleRegle, string> = {
  mule: "Compte mule",
  structuration: "Structuration",
  graphe: "Réseau et graphe",
  sanctions: "Sanctions et réseau sanctionné",
  identite: "Identité",
  comportement: "Comportement",
  proliferation: "Financement de la prolifération",
};

export const LIBELLE_STATUT: Record<StatutRegle, string> = {
  implemente: "Implémentée",
  partiel: "Partielle",
  planifie: "Spécifiée",
  hors_perimetre: "Hors périmètre",
};

export const LIBELLE_RISQUE: Record<NiveauRisque, string> = {
  faible: "Faible",
  modere: "Modéré",
  eleve: "Élevé",
  critique: "Critique",
};
