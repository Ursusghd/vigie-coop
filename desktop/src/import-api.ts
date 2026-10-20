import { invoke } from "@tauri-apps/api/core";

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
  /** Alertes de profil nées de la détection relancée après l'import. */
  alertesProfilage: number;
  /** Alertes de règles locales nées de l'évaluation relancée après l'import. */
  alertesReglesLocales: number;
}

export async function importerFichierCore(
  kind: CoreImportKind,
  file: File
): Promise<CoreImportResult> {
  const buffer = await file.arrayBuffer();
  const bytes = Array.from(new Uint8Array(buffer));
  return invoke<CoreImportResult>("import_core_banking_file", {
    kind,
    fileName: file.name,
    bytes,
  });
}
