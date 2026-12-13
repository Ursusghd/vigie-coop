import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreImportKind = "accounts" | "transactions";

export interface CoreImportError {
  rowNumber: number;
  message: string;
  rawRow: string;
}

export interface CoreImportResult {
  batchId: string;
  fileName: string;
  fileType: string;
  totalRows: number;
  insertedRows: number;
  updatedRows: number;
  rejectedRows: number;
  projectionEdgeCount: number;
  errors: CoreImportError[];
  /** Opérations versées au profilage comportemental après l'import. */
  profilageTransactionsTransmises: number;
  /** Opérations non versées au profilage (annulées, autre devise, date illisible). */
  profilageTransactionsEcartees: number;
  profilageTransactionsRetirees: number;
  /** Alertes de profil nées de la détection relancée après l'import. */
  alertesProfilage: number;
  /** Alertes de règles locales nées de l'évaluation relancée après l'import. */
  alertesReglesLocales: number;
}

/** Information attendue (code) -> rang de la colonne dans le fichier. */
export type Correspondance = Record<string, number>;

export interface AnalyseFichier {
  totalLignes: number;
  colonnes: { nom: string; exemples: string[] }[];
  champs: { code: string; libelle: string; aide: string; obligatoire: boolean; proposition: number | null }[];
}

export interface ApercuFichier {
  totalLignes: number;
  lignesValides: number;
  lignesRejetees: number;
  enTetes: string[];
  lignes: { numero: number; valeurs: string[] }[];
  erreurs: CoreImportError[];
  avertissements: string[];
}

/** Fichier lu une fois, envoyé à chacune des trois étapes. */
export interface FichierLu {
  fileName: string;
  bytes: number[];
}

export async function lireFichier(file: File): Promise<FichierLu> {
  return { fileName: file.name, bytes: Array.from(new Uint8Array(await file.arrayBuffer())) };
}

export const analyserFichier = (kind: CoreImportKind, fichier: FichierLu) =>
  invoke<AnalyseFichier>("analyser_fichier_import", { kind, ...fichier });

export const apercuFichier = (kind: CoreImportKind, fichier: FichierLu, correspondance: Correspondance) =>
  invoke<ApercuFichier>("apercu_fichier_import", { kind, ...fichier, correspondance });

export const importerFichierCore = (kind: CoreImportKind, fichier: FichierLu, correspondance: Correspondance, informer: (texte: string) => void) => {
  const progression = new Channel<string>();
  progression.onmessage = informer;
  return invoke<CoreImportResult>("import_core_banking_file", { kind, ...fichier, correspondance, progression });
};
