import { invoke } from "@tauri-apps/api/core";

// Journal d'audit en ajout seul (src-tauri/src/journal.rs, S11). L'agent
// inscrit est toujours celui de la session Rust.

export interface EntreeJournal {
  seq: number;
  /** Absent pour les lignes écrites avant A05 (format 1). */
  uuid: string | null;
  format: number;
  horodatage: string;
  identifiant: string;
  nom: string;
  role: string;
  reseau: string;
  coopec: string;
  agence: string;
  action: string;
  objet: string;
  details: string;
}

export interface VerificationJournal {
  entrees: number;
  intact: boolean;
  premiereRupture: number | null;
}

export function accuserLectureAlerte(alerteId: string): Promise<EntreeJournal> {
  return invoke<EntreeJournal>("accuser_lecture_alerte", { alerteId });
}

export function listerJournal(limite = 200, objet: string | null = null): Promise<EntreeJournal[]> {
  return invoke<EntreeJournal[]>("lister_journal", { limite, objet });
}

export function verifierJournal(): Promise<VerificationJournal> {
  return invoke<VerificationJournal>("verifier_journal");
}
