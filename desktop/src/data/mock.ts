// Plus aucune donnée fictive (mode démonstration retiré le 14/12/2026) :
// ces tableaux ne servent que de mémoire de travail pour les données réelles.
// ============================================================================
// MENTION DE DÉMONSTRATION — DONNÉES FICTIVES ET SCÉNARISÉES
// Toutes les données de ce fichier (clients, comptes, transactions, alertes,
// correspondances de listes, rapprochements, agents) sont inventées pour la
// démonstration. Elles ne proviennent d'aucune coopérative, d'aucune liste
// officielle (ONU, PPE ou autre) ni d'aucun calcul du moteur : ce sont des
// cas écrits à la main, statiques, destinés à illustrer les écrans.
// Toute ressemblance avec des personnes réelles serait fortuite.
// Les résultats réellement calculés proviennent du backend Rust (base locale
// et moteurs), pas de ce fichier.
// ============================================================================
// À remplacer par les appels au moteur de décision et à la base locale une fois le backend branché.

export type Gravite = "critique" | "elevee" | "moderee" | "info";

export interface Alerte {
  id: string;
  gravite: Gravite;
  client: string;
  categorie: "reseau" | "compte_mule" | "sanctions" | "profil";
  statut: "nouvelle" | "en_analyse" | "surveillance";
  assignee: string | null;
  motifs: string[];
  explication: string;
  fondement: string;
  transactionIds: string[];
  declencheeLe: string;
  recueA: string;
  echeance?: string; // ex: "4 h 12", uniquement pour les alertes à délai légal
  luePar: string | null;
  typeReseau?: boolean; // ouvre directement l'onglet Réseau, surligné, depuis l'alerte
}

export const alertes: Alerte[] = [];

// --- Front officer : dossiers de membres, du système d'inscription existant ---
// jusqu'à la validation par l'agent de conformité. Une seule structure, un seul
// tableau : que le dossier vienne d'être reçu ou qu'il revienne pour correction,
// on retrouve toujours le même client avec les mêmes informations et les mêmes
// actions possibles. C'est ce qui garantit qu'un clic sur un client, où qu'il
// apparaisse dans l'application, ouvre toujours sa fiche complète.

export type StatutDossier = "a_completer" | "en_attente_validation" | "valide" | "renvoye";
// Le système ne possède aucune fonction de blocage. Une correspondance sur liste de sanctions
// ou tout autre motif grave se traduit uniquement par une alerte (voir `alertes`), instruite par l'agent
// de conformité au même titre que les autres. La validation n'a que deux issues : valider ou
// renvoyer au front officer.

export interface FichierJoint {
  nom: string;
  taille: number;
  type: string;
}

export interface MandataireDeclare {
  nom: string;
  lienParente: string;
  npi: string | null;
  typePiece: string | null;
  numeroPiece: string | null;
  fichierPiece: FichierJoint | null;
}

export interface PieceRequise {
  id: string;
  label: string;
  fichier: FichierJoint | null;
}

export interface ReçuDuSystemeExistant {
  nom: string;
  prenoms: string;
  dateNaissance: string;
  lieuNaissance: string;
  nationalite: string;
  typePiece: string;
  numeroPiece: string;
  telephone: string;
  adresse: string;
  profession: string;
  activite: string;
  revenuMensuelEstime: string;
}

export interface Dossier {
  id: string;
  recu: ReçuDuSystemeExistant;
  recuLe: string;
  mandataires: MandataireDeclare[];
  piecesRequises: PieceRequise[];
  statut: StatutDossier;
  transmisLe?: string;
  motifRenvoi?: string;
  numeroCompte?: string; // attribué au moment de la validation
  valideLe?: string;
  validePar?: string;
}

/** Numérotation séquentielle des comptes ouverts, préfixe du pays puis rang. */
export function attribuerNumeroCompte(): string {
  const existants = dossiers.filter((d) => d.numeroCompte).length;
  return `CP-${(20250 + existants + 1).toString()}`;
}

export function estComplet(dossier: Dossier): boolean {
  const piecesOk = dossier.piecesRequises.every((p) => p.fichier !== null);
  const mandatairesOk = dossier.mandataires.every((m) => m.fichierPiece !== null && m.npi);
  return piecesOk && mandatairesOk;
}

export function elementsManquants(dossier: Dossier): string[] {
  const manque: string[] = [];
  dossier.piecesRequises
    .filter((p) => p.fichier === null)
    .forEach((p) => manque.push(p.label));
  dossier.mandataires
    .filter((m) => m.fichierPiece === null || !m.npi)
    .forEach((m) => manque.push(`identification complète de ${m.nom} (mandataire)`));
  return manque;
}

export function totalElementsAttendus(dossier: Dossier): number {
  return dossier.piecesRequises.length + dossier.mandataires.length;
}

export function totalElementsCompletes(dossier: Dossier): number {
  const pieces = dossier.piecesRequises.filter((p) => p.fichier !== null).length;
  const mandataires = dossier.mandataires.filter((m) => m.fichierPiece !== null && m.npi).length;
  return pieces + mandataires;
}

export function tauxCompletude(dossier: Dossier): number {
  const total = totalElementsAttendus(dossier);
  if (total === 0) return 100;
  return Math.round((totalElementsCompletes(dossier) / total) * 100);
}

export const dossiers: Dossier[] = [];

// --- Correspondances de listes à trancher ------------------------------------
// Le filtrage produit trois issues : correspondance certaine, absence de
// correspondance, et cette zone intermédiaire qui remonte à un humain.

export interface ChampConfronte {
  libelle: string;
  client: string;
  liste: string;
  verdict: "exact" | "proche" | "absent" | "different";
}

export interface CorrespondanceSanction {
  id: string;
  clientId: string;
  source: string;
  versionListe: string;
  similarite: number;
  motifListe: string;
  champs: ChampConfronte[];
  decision: "confirmee" | "ecartee" | null;
  decidePar?: string;
}

export const correspondancesSanctions: CorrespondanceSanction[] = [];

// --- Rapprochements d'identité à vérifier -------------------------------------
// Sorties de la zone intermédiaire du modèle de liaison : le poids de liaison
// est trop élevé pour ignorer, trop faible pour fusionner automatiquement.

export interface ChampRapproche {
  libelle: string;
  gauche: string;
  droite: string;
  verdict: "exact" | "proche" | "absent" | "different";
}

export interface Rapprochement {
  id: string;
  fiabilite: number;
  gauche: string;
  droite: string;
  champs: ChampRapproche[];
  decision: "fusion" | "distinctes" | "reporte" | null;
}

export const rapprochements: Rapprochement[] = [];
