import { invoke } from "@tauri-apps/api/core";

export type Verdict = "exact" | "proche" | "absent" | "different";

export interface ChampComparaison {
  libelle: string;
  valeurA: string;
  valeurB: string;
  verdict: Verdict;
  jaroWinkler: number | null;
  levenshtein: number | null;
}

export interface SanctionsMatch {
  id: string;
  clientIdentityId: string;
  clientNomComplet: string;
  watchlistEntryId: string;
  typeListe: "sanction" | "ppe";
  source: string;
  versionListe: string;
  motif: string;
  similarite: number;
  champs: ChampComparaison[];
  decision: "confirmee" | "ecartee" | null;
  decisionMotif: string | null;
  decidePar: string | null;
  decideLe: string | null;
  detecteLe: string;
}

export interface WatchlistHealth {
  source: string;
  autorite: string;
  juridiction: string;
  typeListe: "sanction" | "ppe";
  versionListe: string;
  synchroniseLe: string;
  ageHeures: number | null;
  fraiche: boolean;
  nbEntrees: number;
  statut: "succes" | "echec";
}

export interface PpeStatut {
  id: string;
  clientIdentityId: string;
  clientNomComplet: string;
  categorie: string;
  typePpe: "nationale" | "etrangere" | "organisation_internationale";
  cheminDetection: string;
  motif: string;
  referenceLegale: string | null;
  statutValidation: "a_valider" | "approuve_direction" | "rejete";
  validePar: string | null;
  dateValidation: string | null;
  motifDecision: string | null;
  originePatrimoine: string | null;
  origineFonds: string | null;
  dateDetection: string;
  dateReevaluation: string;
}

export interface Reconciliation {
  id: string;
  clientIdentityAId: string;
  clientIdentityBId: string;
  nomCompletA: string;
  nomCompletB: string;
  fiabilite: number;
  champs: ChampComparaison[];
  decision: "fusion" | "distinctes" | "reporte" | null;
  decidePar: string | null;
  decideLe: string | null;
  detecteLe: string;
}

export async function detecterCorrespondances(): Promise<number> {
  return invoke("detect_sanctions_matches");
}

export async function listerCorrespondances(): Promise<SanctionsMatch[]> {
  return invoke("list_sanctions_matches", { coopecId: null });
}

export async function deciderCorrespondance(
  id: string,
  decision: "confirmee" | "ecartee",
  decidePar: string,
  decisionMotif: string,
): Promise<void> {
  return invoke("decide_sanctions_match", { id, decision, decidePar, decisionMotif });
}

export async function etatSources(): Promise<WatchlistHealth[]> {
  return invoke("get_watchlist_health");
}

export async function detecterPpe(): Promise<number> {
  return invoke("detect_ppe_statuts");
}

export async function listerPpe(): Promise<PpeStatut[]> {
  return invoke("list_ppe_statuts", { coopecId: null });
}

export async function approuverPpe(
  id: string,
  validePar: string,
  originePatrimoine: string,
  origineFonds: string,
): Promise<void> {
  return invoke("approuver_ppe_statut", {
    id,
    validePar,
    originePatrimoine,
    origineFonds,
  });
}

export async function rejeterPpe(id: string, validePar: string, motif: string): Promise<void> {
  return invoke("rejeter_ppe_statut", { id, validePar, motif });
}

export async function detecterRapprochements(): Promise<number> {
  return invoke("detect_identity_reconciliations");
}

export async function listerRapprochements(): Promise<Reconciliation[]> {
  return invoke("list_identity_reconciliations", { coopecId: null });
}

export async function deciderRapprochement(
  id: string,
  decision: "fusion" | "distinctes" | "reporte",
  decidePar: string,
): Promise<void> {
  return invoke("decide_identity_reconciliation", { id, decision, decidePar });
}
