import { invoke as invokeTauri } from "./operation";
import type { InvokeArgs } from "@tauri-apps/api/core";
import { messageUtilisateur } from "./erreurs";

/** Préfixe d'erreur du serveur : le compte s'est connecté sur un autre poste. */
export const SESSION_REMPLACEE = "SESSION_REMPLACEE";

/** Toute réponse « session remplacée » ramène à l'écran de connexion
 * (main.ts écoute l'événement), où que l'agent se trouve. */
async function invoke<T>(commande: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invokeTauri<T>(commande, args);
  } catch (erreur) {
    const texte = String(erreur);
    if (texte.includes(SESSION_REMPLACEE)) {
      window.dispatchEvent(new CustomEvent("vigie:session-remplacee", { detail: texte.replace(`${SESSION_REMPLACEE} : `, "") }));
      throw erreur;
    }
    // Phrase claire pour l'agent ; le texte technique part dans la console.
    throw new Error(messageUtilisateur(erreur));
  }
}

// Données communes au téléphone et au poste, lues dans la base centrale par
// Rust (src-tauri/src/central.rs). Réservé aux sessions ouvertes par un compte
// de la base centrale ; les droits de chaque rôle sont imposés par le serveur.

export type GraviteCentrale = "critique" | "elevee" | "moderee";

export interface ActionPrise {
  code: string;
  libelle: string;
  motif: string;
  auteur_nom: string;
  horodatage: string;
}

export interface AlerteCentrale {
  id: string;
  reference: string;
  gravite: GraviteCentrale;
  categorie: string;
  recue_le: string;
  echeance: string | null;
  client: string;
  comptes: string;
  motifs: string[];
  montant: number;
  fondement: string;
  lue_par_nom: string | null;
  lue_le: string | null;
  prise_en_charge_nom: string | null;
  company_id: number | null;
  source: "demo" | "base" | "moteur";
  vigie_actions: ActionPrise[];
}

export interface ClientResume {
  id: number;
  numero: string;
  nom: string;
  particulier: boolean;
  ville: string | null;
  activite: string | null;
  risque: string | null;
  ppe: boolean;
  comptes: number;
  alertes: number;
}

export interface OperationClient {
  reference: string;
  compte: string;
  date: string;
  heure: string | null;
  sens: "credit" | "debit";
  montant: number;
  devise: string;
  type: "depot" | "retrait" | "virement" | null;
  canal: string | null;
  libelle: string | null;
  contrepartie: string | null;
  pays: string | null;
}

export interface FicheClient {
  id: number;
  numero: string;
  nom: string;
  particulier: boolean;
  nomFamille: string | null;
  prenoms: string | null;
  npi: string | null;
  dateNaissance: string | null;
  revenuMensuel: number | null;
  activite: string | null;
  formeJuridique: string | null;
  rccm: string | null;
  chiffreAffaires: number | null;
  ville: string | null;
  adresse: string | null;
  telephone: string | null;
  entree: string | null;
  risque: string | null;
  kyc: string | null;
  ppe: boolean;
  comptes: { numero: string; libelle: string | null; devise: string; solde: number; ouvert: string | null; statut: string }[];
  operations: OperationClient[];
  beneficiaires: { nom: string; nationalite: string | null; part: number | null; ppe: boolean }[];
  mandataires: { nom: string; fonction: string | null; compte: string }[];
  pieces: { type: string; statut: string; expire: string | null }[];
  alertes: { id: string; reference: string; gravite: GraviteCentrale; categorie: string }[];
}

export type StatutDossier = "a_completer" | "transmis" | "valide" | "renvoye";
export type ReponsePpe = "non" | "lui_meme" | "famille" | "proche";
export const REPONSES_PPE: Record<ReponsePpe, string> = {
  non: "Non",
  lui_meme: "Oui, le membre lui-même",
  famille: "Oui, un membre de sa famille",
  proche: "Oui, un proche associé",
};

/** Cas PPE de la base commune (central/ppe.sql). */
export interface CasPpe {
  id: string;
  clientId: number;
  client: string;
  numero: string;
  chemin: "declaration" | "fonction_declaree" | "famille" | "proche" | "donnees_existantes" | "beneficiaire" | "liste_officielle";
  categorie: string | null;
  fonction: string | null;
  motif: string;
  referenceLegale: string | null;
  statut: "a_examiner" | "autorisee" | "ecartee";
  originePatrimoine: string | null;
  origineFonds: string | null;
  motifDecision: string | null;
  decidePar: string | null;
  decideLe: string | null;
  reevaluation: string | null;
  aReevaluer: boolean;
  detecteLe: string;
  alerte: string | null;
  /** Noms trouvés sur les listes officielles (central/ppe-listes.sql). */
  trouveSur?: TrouveSurListe[];
}

/** Façon dont le robot lit une source (central/ppe-listes.sql). */
export type MethodePpe = "page" | "ocr" | "nominations" | "base_ouverte" | "wikidata";

export interface TrouveSurListe {
  nomClient: string;
  qui: string;
  officiel: string;
  fonction: string;
  source: string;
  url: string;
  methode: MethodePpe;
  naissance: string | null;
  retireLe: string | null;
  trouveLe: string;
}

/** Une page ou un document officiel lu chaque jour par le robot PPE. */
export interface SourcePpe {
  id: string;
  nom: string;
  url: string;
  methode: MethodePpe;
  cumulatif: boolean;
  etat: "attente" | "ok" | "erreur";
  message: string | null;
  derniereLecture: string | null;
  dernierSucces: string | null;
  nbPersonnes: number;
}

export interface PaysPpe {
  code: string;
  nom: string;
  surveille: boolean;
  modifiePar: string | null;
  modifieLe: string | null;
  personnes: number;
  anciens: number;
  sources: SourcePpe[];
}

export interface OfficielPpe {
  nom: string;
  fonction: string;
  pays: string;
  source: string;
  url: string;
  methode: MethodePpe;
  naissance: string | null;
  alias: string[];
  premiereVue: string;
  derniereVue: string;
  retireLe: string | null;
  /** exact, approchant (à quelques lettres près) ou partiel (un mot tapé non retrouvé). */
  proximite?: "exact" | "approchant" | "partiel";
}

export interface DossierCentral {
  id: string;
  reference: string;
  agence: string;
  statut: StatutDossier;
  nom: string;
  prenoms: string;
  date_naissance: string | null;
  npi: string | null;
  type_piece: string | null;
  numero_piece: string | null;
  piece_identite_vue: boolean;
  justificatif_domicile_vu: boolean;
  telephone: string | null;
  adresse: string | null;
  profession: string | null;
  employeur: string | null;
  revenu_mensuel_declare: number | null;
  sans_mandataire: boolean;
  mandataire_nom: string | null;
  mandataire_npi: string | null;
  mandataire_lien: string | null;
  /** Question PPE : « non », le membre lui-même, sa famille, un proche. */
  ppe_reponse: ReponsePpe | null;
  ppe_fonction: string | null;
  ppe_organisme: string | null;
  ppe_personne: string | null;
  ppe_lien: string | null;
  transmis_par_nom: string | null;
  transmis_le: string | null;
  decide_par_nom: string | null;
  modifie_le: string | null;
  decide_le: string | null;
  motif_renvoi: string | null;
  /** Personne physique (par défaut) ou morale (association, GIE, société). */
  type_membre?: "physique" | "morale";
  raison_sociale?: string | null;
  forme_juridique?: string | null;
  rccm?: string | null;
  ifu?: string | null;
  siege_social?: string | null;
  representant_nom?: string | null;
  representant_fonction?: string | null;
  statuts_vus?: boolean;
  beneficiaires?: BeneficiaireEffectif[];
  vigie_manquants: string[];
}

/** Bénéficiaire effectif d'une personne morale (loi 2024-01, art. 2). */
export interface BeneficiaireEffectif {
  nom: string;
  npi: string;
  nationalite: string;
  part: number | null;
  controle: string;
  ppe: boolean;
}

export interface PieceClient {
  id: number;
  client: string;
  numero: string;
  type: string;
  emise: string | null;
  expire: string | null;
  statut: "valid" | "expired" | "missing" | "rejected";
}

export interface BilanSynchro {
  clients: number;
  operations: number;
  alertes: number;
  reseaux: number;
  nouvelles: number;
  completees: number;
}

/** Mêmes dispositions que sur le téléphone (mobile/src/data.ts). */
export const DISPOSITIONS: { code: string; libelle: string; effetReel: boolean }[] = [
  { code: "prendre_en_charge", libelle: "Prendre en charge", effetReel: false },
  { code: "escalader", libelle: "Escalader au responsable", effetReel: false },
  { code: "demander_complement", libelle: "Demander un complément à l'agence", effetReel: false },
  { code: "consigner", libelle: "Consigner une instruction", effetReel: false },
  { code: "surveillance_renforcee", libelle: "Placer sous surveillance renforcée", effetReel: true },
  { code: "suspendre_operation", libelle: "Suspendre l'opération en cours", effetReel: true },
  { code: "suspendre_mandataire", libelle: "Suspendre le mandataire", effetReel: true },
  { code: "geler_avoirs", libelle: "Geler les avoirs", effetReel: true },
];

const appeler = <T>(fonction: string, parametres: Record<string, unknown> = {}) =>
  invoke<T>("central_appeler", { fonction, parametres });

/** `fond` : actualisation automatique, qui ne compte pas comme une activité
 * de l'agent et ne prolonge donc pas sa session. */
export const lireAlertes = (fond = false) => invoke<AlerteCentrale[]>("central_lire", { ressource: "alertes", fond });
export const lireDossiers = (fond = false) => invoke<DossierCentral[]>("central_lire", { ressource: "dossiers", fond });
export const ouvrirAlerte = (id: string) => appeler<unknown>("vigie_ouvrir_alerte", { p_alerte: id });
export const agir = (id: string, code: string, libelle: string, motif: string) =>
  appeler<unknown>("vigie_agir", { p_alerte: id, p_code: code, p_libelle: libelle, p_motif: motif });
export const lireClients = () => appeler<ClientResume[]>("vigie_liste_clients");
export const lireClient = (id: number) => appeler<FicheClient>("vigie_client", { p_client: id });
export const deciderDossier = (id: string, decision: "valide" | "renvoye", motif: string | null) =>
  appeler<unknown>("vigie_decider_dossier", { p_dossier: id, p_decision: decision, p_motif: motif });
export const enregistrerDossier = (d: DossierCentral, champs: Record<string, unknown>, transmettre: boolean) =>
  appeler<unknown>("vigie_saisir_dossier", { p_dossier:d.id, p_champs:champs, p_version:d.modifie_le, p_decision:d.decide_le, p_transmettre:transmettre });
export const lirePieces = () => appeler<PieceClient[]>("vigie_pieces");
export const renouvelerPiece = (id: number, emise: string, expire: string) =>
  appeler<unknown>("vigie_renouveler_piece", { p_piece: id, p_emise: emise, p_expire: expire });
export const lirePpe = () => appeler<CasPpe[]>("vigie_ppe_liste");
export const deciderPpe = (id: string, decision: "autorisee" | "ecartee", originePatrimoine: string | null, origineFonds: string | null, motif: string) =>
  appeler<unknown>("vigie_decider_ppe", {
    p_ppe: id, p_decision: decision, p_origine_patrimoine: originePatrimoine, p_origine_fonds: origineFonds, p_motif: motif,
  });
export const lireListesPpe = () => appeler<PaysPpe[]>("vigie_ppe_listes");
export const chercherOfficiels = (pays: string | null, recherche: string) =>
  appeler<OfficielPpe[]>("vigie_ppe_officiels", { p_pays: pays, p_recherche: recherche || null });
export const surveillerPays = (pays: string, surveille: boolean) =>
  appeler<{ surveille: boolean; correspondances: number }>("vigie_ppe_surveiller_pays", { p_pays: pays, p_surveille: surveille });
/** Base ouverte OpenSanctions : active ou non, et nombre de personnes gardées. */
export interface ReglagesPpe {
  opensanctions: { actif: boolean; modifiePar: string | null; modifieLe: string | null; personnes: number };
}
export const lireReglagesPpe = () => appeler<ReglagesPpe>("vigie_ppe_reglages");
export const reglerOpenSanctions = (actif: boolean) =>
  appeler<{ actif: boolean; effaces: number; correspondances: number }>("vigie_ppe_regler", { p_cle: "opensanctions", p_actif: actif });
/** Rappelé toutes les 5 secondes (main.ts) : déclenche le décompte de
 * déconnexion si le compte s'est connecté sur un autre ordinateur. */
export const verifierSession = () => invoke<boolean>("central_verifier_session");
export const confirmerIdentite = (motDePasse: string) => invoke<boolean>("central_confirmer_identite", { motDePasse });
/** Journal commun, réservé au superadmin. */
export interface ActeCentral {
  id: string;
  horodatage: string;
  auteur_nom: string;
  role: string;
  reseau: string;
  coopec: string;
  agence: string;
  type: string;
  objet: string;
  /** Acte déclaré par une application : `origine` et `texte`. Sinon, détail
   * inscrit par la base elle-même. */
  detail: Record<string, unknown>;
}
export interface PageJournal {
  total: number;
  lignes: ActeCentral[];
  auteurs: string[];
  types: string[];
}
export interface FiltresJournal {
  auteur: string;
  type: string;
  texte: string;
  du: string;
  au: string;
}
export const lireJournalCentral = (f: FiltresJournal, apres: ActeCentral | null) =>
  invoke<PageJournal>("central_journal", {
    filtres: {
      p_avant: apres?.horodatage ?? null,
      p_avant_id: apres?.id ?? null,
      p_limite: 100,
      p_auteur: f.auteur || null,
      p_type: f.type || null,
      p_texte: f.texte || null,
      p_du: f.du || null,
      p_au: f.au || null,
    },
  });
export const synchroniser = () => invoke<BilanSynchro>("central_synchroniser");

/** Réseau de comptes trouvé par le moteur du poste (src-tauri/src/reseaux.rs). */
export interface ReseauDetecte {
  compte: string;
  regles: string[];
  noeuds: { id: string; nom: string; compte: string | null; role: string }[];
  /** `nature` : « virement » (argent) ou « mandat » (procuration) ; absente d'un graphe d'avant la règle I02. */
  liens: { source: string; cible: string; montant: number; le: string; nombre: number; nature?: "virement" | "mandat" }[];
}
export const lireReseau = (compte: string) => invoke<ReseauDetecte | null>("central_reseau", { compte });

// --- Administration (superadmin) ------------------------------------------------

export type StatutCompte = "actif" | "suspendu" | "supprime";
export interface CompteCentral {
  identifiant: string;
  nom: string;
  role: "front" | "conformite" | "superadmin";
  agence: string;
  coopec: string;
  statut: StatutCompte;
  motif: string | null;
  statutLe: string | null;
  statutPar: string | null;
  suspenduJusqu: string | null;
  creeLe: string;
  soi: boolean;
  secondFacteur: boolean;
  sessions: { appareil: "poste" | "telephone"; depuis: string }[];
  derniereConnexion: string | null;
}

const administrer = <T>(fonction: string, parametres: Record<string, unknown> = {}) =>
  invoke<T>("central_administrer", { fonction, parametres });

export const lireComptes = () => administrer<CompteCentral[]>("vigie_sa_comptes");
/** Agences de la table bancaire `branches` (liste du formulaire de compte). */
export const lireAgences = () => administrer<string[]>("vigie_sa_agences");
export const changerAgence = (identifiant: string, agence: string) =>
  administrer<void>("vigie_sa_changer_agence", { p_identifiant: identifiant, p_agence: agence });
export const creerCompte = (identifiant: string, nom: string, role: string, agence: string, motDePasse: string) =>
  administrer<void>("vigie_sa_creer_compte", { p_identifiant: identifiant, p_nom: nom, p_role: role, p_agence: agence, p_mot_de_passe: motDePasse });
export const suspendreCompte = (identifiant: string, motif: string, jusqu: string | null) =>
  administrer<void>("vigie_sa_suspendre", { p_identifiant: identifiant, p_motif: motif, p_jusqu: jusqu });
export const reactiverCompte = (identifiant: string, motif: string) =>
  administrer<void>("vigie_sa_reactiver", { p_identifiant: identifiant, p_motif: motif });
export const supprimerCompte = (identifiant: string, motif: string) =>
  administrer<void>("vigie_sa_supprimer", { p_identifiant: identifiant, p_motif: motif });
export const nouveauMotDePasse = (identifiant: string, motDePasse: string) =>
  administrer<void>("vigie_sa_nouveau_mot_de_passe", { p_identifiant: identifiant, p_mot_de_passe: motDePasse });
export const reinitialiserDoubleAuth = (identifiant: string) =>
  administrer<void>("vigie_sa_reinitialiser_2fa", { p_identifiant: identifiant });

export interface ActiviteAgence {
  agence: string;
  personnes: number;
  actes: number;
  connexions: number;
  alertesConsultees: number;
  dispositions: number;
  dossiersCompletes: number;
  dossiersTransmis: number;
  dossiersValides: number;
  dossiersRenvoyes: number;
  fichesClients: number;
  piecesRenouvelees: number;
  verifications: number;
  imports: number;
  exports: number;
  analyses: number;
}
export interface RapportActiviteCentral {
  du: string;
  au: string;
  genereLe: string;
  generePar: string;
  coopec: string;
  agences: ActiviteAgence[];
  parPersonne: { nom: string; role: string; agence: string; actes: number; premier: string; dernier: string }[];
  dispositions: { libelle: string; nombre: number }[];
  alertes: {
    recues: number;
    enCours: number;
    nonLues: number;
    delaiMoyenLectureHeures: number | null;
    parFamille: Record<string, number>;
    parGravite: Record<string, number>;
  };
  dossiers: Record<string, number>;
  comptes: Record<string, number>;
  evenementsSensibles: { horodatage: string; auteur: string; agence: string; type: string; objet: string; detail: Record<string, unknown> }[];
}
export const lireRapportActivite = (du: string, au: string) =>
  administrer<RapportActiviteCentral>("vigie_sa_rapport", { p_du: du, p_au: au });
export const exporterRapportActivite = (rapport: { titre: string; sousTitre: string; sections: { titre: string; lignes: string[] }[] }) =>
  invoke<{ path: string; fileName: string } | null>("exporter_rapport_activite", { rapport });
