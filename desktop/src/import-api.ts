import { invoke } from "@tauri-apps/api/core";
import type { Session } from "./auth";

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
}

export async function importerFichierCore(
  session: Session,
  kind: CoreImportKind,
  file: File
): Promise<CoreImportResult> {
  const buffer = await file.arrayBuffer();
  const bytes = Array.from(new Uint8Array(buffer));
  return invoke<CoreImportResult>("import_core_banking_file", {
    actor: { nom: session.nom, role: session.role },
    kind,
    fileName: file.name,
    bytes,
  });
}
