import { invoke } from "@tauri-apps/api/core";
import type { Session } from "./auth";

// Déclaration de Soupçon — reproduit le formulaire officiel CENTIF-BENIN
// (article 79 de la loi n°2018-17 du 25 juillet 2018). Proposée en projet
// dès qu'une fiche d'analyse retient « Déclaration à la CENTIF », pré-remplie
// depuis le dossier, entièrement modifiable, puis exportée en PDF dans le
// même format que le papier — jamais transmise automatiquement.

export interface OrganismeDeclarant {
  secteurActivite: string;
  numeroIfu: string;
  libelleOrganisme: string;
  adresseComplete: string;
  bp: string;
  ville: string;
  telephone: string;
  email: string;
}

export interface PersonnePhysiqueDeclarante {
  nom: string;
  prenoms: string;
  fonction: string;
  telephone: string;
  email: string;
}

export type TypeDeclaration = "nouvelle" | "complement";

export interface InformationsGenerales {
  dateDeclaration: string;
  referenceInterne: string;
  typeDeclaration: TypeDeclaration;
  referenceAnterieure: string;
  piecesComplementaires: boolean;
  listePieces: string;
}

export interface SupportUtilise {
  typeSupport: string;
  reference: string;
  description: string;
}

export type StatutOperation = "executee" | "a_executer" | "annulee" | "refusee";

export interface DetailsOperation {
  statut: StatutOperation;
  dateStatut: string;
  motifDeclaration: string;
  datePeriode: string;
  natureOperation: string;
  nombreOperations: string;
  lieu: string;
  montant: string;
  devise: string;
  supports: SupportUtilise[];
}

export interface IndicesSoupcon {
  suspicionSommesInhabituelles: boolean;
  transfertSuiviRetraits: boolean;
  disproportionChiffreAffaires: boolean;
  changeFauxDocuments: boolean;
  fractionnementOperations: boolean;
  douteIdentiteBeneficiaire: boolean;
  fauxBillets: boolean;
  absenceCorrespondanceObjetSocial: boolean;
  arretBrusqueSurDemandePieces: boolean;
  moyensConfortablesSansRevenus: boolean;
  depotsInexpliquesOng: boolean;
  chequesGainsDeJeux: boolean;
  personneGelDeFonds: boolean;
  lienPaysARisque: boolean;
  portefeuilleSansRapportRevenus: boolean;
  primeUniqueHorsProportion: boolean;
  resiliationBrusqueSansSouciPenalites: boolean;
  achatsImmobiliersImportants: boolean;
  montagesJuridiquesSuccessifs: boolean;
  prisePaticipationSocieteEnFaillite: boolean;
  autresMotifs: string;
}

export interface DocumentIdentite {
  typeDocument: string;
  numero: string;
  valideDu: string;
  valideAu: string;
  delivrePar: string;
}

export interface PersonnePhysiqueIdentifiee {
  nom: string;
  prenoms: string;
  pere: string;
  mere: string;
  dateNaissance: string;
  lieuNaissance: string;
  nationalite: string;
  situationMatrimoniale: string;
  conjoint: string;
  activiteProfessionnelle: string;
  employeur: string;
  document: DocumentIdentite;
  adresse: string;
  bp: string;
  domicile: string;
  telephone: string;
  fax: string;
  mobile: string;
  email: string;
}

export interface PersonneMoraleIdentifiee {
  raisonSociale: string;
  sigle: string;
  formeJuridique: string;
  numeroIfu: string;
  registreCommerce: string;
  dateInscription: string;
  secteurActivite: string;
  adresse: string;
  bp: string;
  siegeSocial: string;
  telephone: string;
  fax: string;
  mobile: string;
  email: string;
  siteWeb: string;
}

export interface DirigeantDeclare {
  nom: string;
  prenoms: string;
  pere: string;
  mere: string;
  qualite: string;
  dateNaissance: string;
  lieuNaissance: string;
  nationalite: string;
  situationMatrimoniale: string;
  conjoint: string;
  activiteProfessionnelle: string;
  employeur: string;
  document: DocumentIdentite;
}

export type TypeClient = "occasionnel" | "habituel" | "connu" | "termine";

export interface RelationsAffaires {
  elementsCles: string;
  typeClient: TypeClient;
  dateEntreeRelation: string;
  dateArretRelation: string;
}

export interface CompteImplique {
  typeCompte: string;
  intitule: string;
  numeroCompte: string;
}

export interface PersonnesImpliquees {
  personnesPhysiquesConcernees: boolean;
  nombrePhysiques: string;
  personnesMoralesConcernees: boolean;
  nombreMorales: string;
  comptes: CompteImplique[];
  liensExistants: string;
  autresInformations: string;
}

export interface DeclarationSoupconInput {
  alerteId: string;
  organisme: OrganismeDeclarant;
  declarant: PersonnePhysiqueDeclarante;
  informationsGenerales: InformationsGenerales;
  detailsOperation: DetailsOperation;
  indices: IndicesSoupcon;
  personnePhysique: PersonnePhysiqueIdentifiee;
  personneMorale: PersonneMoraleIdentifiee;
  dirigeant: DirigeantDeclare;
  relations: RelationsAffaires;
  personnesImpliquees: PersonnesImpliquees;
  descriptionAnalyse: string;
  faitA: string;
  dateSignature: string;
}

export interface DeclarationSoupconExport {
  path: string;
  fileName: string;
}

export function exporterDeclarationSoupconPdf(
  session: Session,
  declaration: DeclarationSoupconInput
): Promise<DeclarationSoupconExport> {
  return invoke<DeclarationSoupconExport>("export_declaration_soupcon_pdf", {
    actor: { nom: session.nom, role: session.role },
    declaration,
  });
}
