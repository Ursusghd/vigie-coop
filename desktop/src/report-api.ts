import { invoke } from "@tauri-apps/api/core";

export interface AlertTransactionReport {
  id: string;
  dateHeure: string;
  compte: string;
  operation: string;
  operant: string;
  destination: string;
  montant: string;
}

export interface AlertReportInput {
  alerteId: string;
  client: string;
  categorie: string;
  gravite: string;
  declencheeLe: string;
  statut: string;
  explication: string;
  motifs: string[];
  fondement: string;
  comptes: string[];
  transactions: AlertTransactionReport[];
  totalTransactions: string;
  noteInterne?: string | null;
}

export interface AlertReportExport {
  path: string;
  fileName: string;
}

export function exporterRapportAlertePdf(report: AlertReportInput): Promise<AlertReportExport> {
  return invoke<AlertReportExport>("export_alert_report_pdf", { report });
}
