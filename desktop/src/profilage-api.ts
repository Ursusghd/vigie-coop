import { invoke } from "./operation";

export interface ProfilClient {
  id: string;
  nomComplet: string;
  compteNumero: string | null;
  identiteConsolidee: string | null;
  dateOuvertureCompte: string;
  categorieId: string | null;
  categorieLibelle: string | null;
  confiance: "etabli" | "en_construction" | "faible";
  seuilActuel: number | null;
  seuilPrecedent: number | null;
  nbTransactionsBaseline: number | null;
  frequenceMensuelle: number | null;
}

export interface AlerteProfil {
  id: string;
  clientId: string;
  clientNomComplet: string;
  typeAlerte: string;
  etage: "comportemental" | "reglementaire";
  motif: string;
  referenceLegale: string | null;
  detecteLe: string;
  statut: "ouverte" | "traitee";
}

export interface CompteConsolide {
  clientId: string;
  nomComplet: string;
  compteNumero: string | null;
  dateOuvertureCompte: string;
}

export interface BaselineProfil {
  mediane: number;
  q1: number;
  q3: number;
  iqr: number;
  seuilOperation: number;
  seuilJournalier: number;
  frequenceMensuelle: number;
  heureMediane: number;
  nbTransactionsBaseline: number;
  villesHabituelles: string[];
  canauxHabituels: string[];
  beneficiairesHabituels: string[];
  seuilPrecedent: number | null;
  dateCalcul: string;
}

export interface ResumeVirements {
  nbInternes: number;
  montantInterne: number;
  nbExternes: number;
  montantExterne: number;
  beneficiairesDistincts: number;
}

export interface TransactionProfilDetail {
  id: string;
  horodatage: string;
  canal: string;
  typeOperation: "depot" | "retrait" | "virement";
  montant: number;
  ville: string;
  compteContrepartie: string | null;
  interne: boolean;
  compteNumero: string | null;
  paysContrepartie: string | null;
}

export interface ReevaluationProfil {
  id: string;
  clientId: string;
  clientNomComplet: string;
  ancienSeuil: number;
  nouveauSeuil: number;
  variationPct: number;
  motif: string;
  statutValidation: "a_valider" | "approuve" | "rejete";
  validePar: string | null;
  dateProposition: string;
}

export interface ProfilDetail {
  client: ProfilClient;
  comptes: CompteConsolide[];
  baseline: BaselineProfil | null;
  virements: ResumeVirements;
  transactions: TransactionProfilDetail[];
  alertes: AlerteProfil[];
  reevaluation: ReevaluationProfil | null;
}

export function detecterProfils(): Promise<number> {
  return invoke<number>("detect_profils");
}

export function listerProfils(): Promise<ProfilClient[]> {
  return invoke<ProfilClient[]>("list_profil_clients");
}

export function listerAlertesProfil(): Promise<AlerteProfil[]> {
  return invoke<AlerteProfil[]>("list_profil_alertes");
}

export function proposerReevaluations(): Promise<number> {
  return invoke<number>("proposer_reevaluations");
}

export function getProfilDetail(clientId: string): Promise<ProfilDetail> {
  return invoke<ProfilDetail>("get_profil_detail", { clientId });
}
