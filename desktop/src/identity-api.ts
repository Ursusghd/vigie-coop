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

export interface IdentiteSaisie {
  nom: string;
  prenoms: string;
  dateNaissance?: string;
  lieuNaissance?: string;
  nationalite?: string;
  npi?: string;
  numeroPiece?: string;
  telephone?: string;
}

export async function detecterCorrespondances(): Promise<number> {
  return invoke("detect_sanctions_matches");
}

/** Crible à la demande une identité saisie à la main (visiteur, bénéficiaire
 * d'un virement, toute personne sans dossier client) contre les listes de
 * sanctions et PPE. Ne modifie rien en base : c'est une consultation. */
export async function criblerIdentite(saisie: IdentiteSaisie): Promise<SanctionsMatch[]> {
  return invoke("cribler_identite", { saisie });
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

export interface ResultatImportOnu {
  version: string;
  genereLe: string;
  personnes: number;
  entites: number;
  nomsIndexes: number;
}

/** Recharge la liste récapitulative du Conseil de sécurité de l'ONU depuis
 * le fichier XML officiel (scsanctions.un.org). Les entrées absentes du
 * nouveau fichier sont désactivées, jamais effacées : les décisions déjà
 * prises continuent de renvoyer à l'inscription qui les a motivées. */
export async function importerListeOnu(
  session: { nom: string; role: string },
  fichier: File,
): Promise<ResultatImportOnu> {
  const xml = await fichier.text();
  return invoke<ResultatImportOnu>("importer_liste_onu", {
    actor: { nom: session.nom, role: session.role },
    xml,
  });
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

/** Recherche ponctuelle d'un doublon potentiel dans la base, pour une
 * identité saisie à la main avant de créer un nouveau dossier. Exige au
 * moins un identifiant (NPI, numéro de pièce, téléphone) ou une date de
 * naissance en plus du nom : c'est ce qui permet de retrouver un candidat
 * dans toute la base sans la parcourir en entier. */
export async function rechercherIdentiteDoublons(saisie: IdentiteSaisie): Promise<Reconciliation[]> {
  return invoke("rechercher_identite_doublons", { saisie });
}
