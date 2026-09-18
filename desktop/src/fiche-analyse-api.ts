import { invoke } from "@tauri-apps/api/core";
import type { Session } from "./auth";

// Fiche d'Analyse de Soupçon LBC/FT — reproduit le formulaire papier
// FECECAM-BENIN (DGRC / Service Conformité et LBC/FT). Pré-remplie depuis le
// dossier d'alerte, entièrement modifiable, puis exportée en PDF dans le même
// format que le papier.

export interface IndicateursSoupcon {
  incoherenceProfil: boolean;
  depotsFractionnes: boolean;
  paysRisque: boolean;
  comportementSuspect: boolean;
  refusDocuments: boolean;
  refusSourcesRevenus: boolean;
  autreCoche: boolean;
  autreTexte: string;
}

/** Les trois issues possibles, identiques pour l'avis technique et la décision. */
export type IssueAnalyse = "declaration_centif" | "enquete_a_poursuivre" | "classement_sans_suite" | "";

export interface FicheAnalyseInput {
  alerteId: string;
  clcam: string;
  agence: string;
  nomClient: string;
  numeroCompte: string;
  dateOuverture: string;
  typeClient: string;
  niveauRisque: string;
  datesOperation: string;
  montants: string;
  canal: string;
  resumeFaits: string;
  indicateurs: IndicateursSoupcon;
  analyseChefService: string;
  avisTechnique: IssueAnalyse;
  signatureChefService: string;
  dateChefService: string;
  validationDirectrice: string;
  decisionDirectrice: IssueAnalyse;
  signatureDirectrice: string;
  dateDirectrice: string;
}

export interface FicheAnalyseExport {
  path: string;
  fileName: string;
}

export function exporterFicheAnalysePdf(session: Session, fiche: FicheAnalyseInput): Promise<FicheAnalyseExport> {
  return invoke<FicheAnalyseExport>("export_fiche_analyse_pdf", {
    actor: { nom: session.nom, role: session.role },
    fiche,
  });
}
