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

export const alertes: Alerte[] = [
  {
    id: "al-011",
    gravite: "critique",
    client: "MEDJI Constant",
    categorie: "compte_mule",
    statut: "nouvelle",
    assignee: null,
    motifs: [
      "Sept dépôts de mandataires distincts en moins de 4 heures",
      "Aucun montant unitaire au dessus de 300 000 FCFA",
      "Six mandataires ajoutés au compte depuis moins de trois semaines",
    ],
    explication: "Le compte a reçu sept dépôts en espèces compris entre 160 000 et 295 000 FCFA, tous effectués le même jour entre 08h12 et 12h02 par des mandataires différents, dont aucun ne déclare de lien familial avec le titulaire. Aucun versement pris isolément n'attire l'attention. C'est leur convergence sur une fenêtre de quatre heures, rapportée à un revenu déclaré de 95 000 FCFA par mois, qui caractérise un compte receveur.",
    fondement: "Fractionnement de versements sous les seuils et mandataires récemment ajoutés sans lien déclaré.",
    transactionIds: ["tx-30", "tx-31", "tx-32", "tx-33", "tx-34", "tx-35", "tx-36"],
    declencheeLe: "18/09/2026 à 12:20",
    recueA: "aujourd'hui à 12:20",
    echeance: "9 h 15",
    luePar: null,
    typeReseau: true,
  },
  {
    id: "al-010",
    gravite: "critique",
    client: "AGBODJAN Firmin",
    categorie: "compte_mule",
    statut: "nouvelle",
    assignee: null,
    motifs: [
      "Huit comptes alimentent un mandataire unique en 36 heures",
      "Reversement global de 23 180 000 FCFA vers le titulaire",
      "Aucun lien familial déclaré sur le mandataire pivot",
    ],
    explication: "Huit comptes distincts ont versé des montants proches de 2,9 millions de FCFA vers le mandataire SOSSOU Rémi, qui a reversé 23 180 000 FCFA au titulaire. Aucun de ces comptes n'a de lien familial déclaré avec le mandataire. La structure en collecte puis reversement et la régularité des montants caractérisent un schéma de comptes mules.",
    fondement: "Concentration de flux par mandataire commun et reversement unique au dessus du seuil déclaratif.",
    transactionIds: ["tx-20", "tx-21", "tx-22", "tx-23"],
    declencheeLe: "17/09/2026 à 17:02",
    recueA: "aujourd'hui à 17:02",
    echeance: "6 h 30",
    luePar: null,
    typeReseau: true,
  },
  {
    id: "al-001",
    gravite: "critique",
    client: "KOFFI Jean",
    categorie: "compte_mule",
    statut: "nouvelle",
    assignee: null,
    motifs: [
      "Correspondance sur liste de sanctions (probable)",
      "Cumul journalier 14 850 000 FCFA sur 3 comptes",
    ],
    explication: "Cinq dépôts rapprochés ont alimenté trois comptes du même client pour un cumul de 14 850 000 FCFA. Le mandataire DOSSOU Paul relie également plusieurs comptes sans lien familial déclaré. La proximité avec le seuil légal et la structure du réseau nécessitent une analyse immédiate.",
    fondement: "Cumul journalier proche du seuil déclaratif et connexions multiples par mandataire.",
    transactionIds: ["tx-1", "tx-2", "tx-3", "tx-4", "tx-5"],
    declencheeLe: "16/09/2026 à 15:48",
    recueA: "hier à 15:48",
    echeance: "4 h 12",
    luePar: null,
    typeReseau: true,
  },
  {
    id: "al-002",
    gravite: "elevee",
    client: "ADJOVI Marie Chantal",
    categorie: "reseau",
    statut: "en_analyse",
    assignee: "Vous",
    motifs: [
      "17 comptes sources en 48 h, fonds réémis en 11 minutes",
      "Aucun enregistrement comme collecteur",
    ],
    explication: "Le compte a reçu des fonds provenant de 17 comptes sur 48 heures, puis les a réémis en moyenne 11 minutes après réception. Ce rythme ne correspond pas au profil de commerce déclaré.",
    fondement: "Concentration de flux entrants suivie de sorties rapides et activité non déclarée de collecte.",
    transactionIds: ["tx-6", "tx-7"],
    declencheeLe: "17/09/2026 à 08:03",
    recueA: "08:03",
    luePar: "vous à 08:31",
    typeReseau: true,
  },
  {
    id: "al-003",
    gravite: "moderee",
    client: "SOGLO Bernard",
    categorie: "profil",
    statut: "surveillance",
    assignee: "ZINSOU M.",
    motifs: ["Activité 23 fois supérieure au revenu déclaré"],
    explication: "Un dépôt de 4 100 000 FCFA a été observé alors que le revenu mensuel déclaré est de 180 000 FCFA. Le profil est encore en construction et l'origine des fonds doit être documentée.",
    fondement: "Écart significatif entre l'activité réelle et les ressources déclarées.",
    transactionIds: ["tx-8"],
    declencheeLe: "17/09/2026 à 09:40",
    recueA: "09:40",
    luePar: "ZINSOU M. (prise en charge)",
  },
];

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

export const dossiers: Dossier[] = [
  {
    id: "mb-001",
    recuLe: "il y a 2 jours",
    statut: "a_completer",
    recu: {
      nom: "ADJOVI",
      prenoms: "Marie Chantal",
      dateNaissance: "08/11/1984",
      lieuNaissance: "Porto-Novo",
      nationalite: "Béninoise",
      typePiece: "Carte nationale d'identité",
      numeroPiece: "0297318",
      telephone: "97 12 34 56",
      adresse: "Lot 214, quartier Dantokpa",
      profession: "Commerçante",
      activite: "Commerce de vivres",
      revenuMensuelEstime: "450 000 FCFA",
    },
    mandataires: [
      { nom: "DOSSOU Paul", lienParente: "Conjoint", npi: null, typePiece: null, numeroPiece: null, fichierPiece: null },
    ],
    piecesRequises: [
      { id: "p1", label: "Pièce d'identité (titulaire)", fichier: { nom: "cni_adjovi.pdf", taille: 812_000, type: "application/pdf" } },
      { id: "p2", label: "Acte de naissance (titulaire)", fichier: null },
      { id: "p3", label: "Justificatif de domicile", fichier: { nom: "domicile_adjovi.jpg", taille: 1_240_000, type: "image/jpeg" } },
    ],
  },
  {
    id: "mb-002",
    recuLe: "aujourd'hui, 09:14",
    statut: "a_completer",
    recu: {
      nom: "SOGLO",
      prenoms: "Bernard",
      dateNaissance: "22/06/1990",
      lieuNaissance: "Cotonou",
      nationalite: "Béninoise",
      typePiece: "Carte nationale d'identité",
      numeroPiece: "0311492",
      telephone: "96 44 12 08",
      adresse: "Quartier Gbégamey",
      profession: "Artisan",
      activite: "Menuiserie",
      revenuMensuelEstime: "180 000 FCFA",
    },
    mandataires: [],
    piecesRequises: [
      { id: "p1", label: "Pièce d'identité (titulaire)", fichier: null },
      { id: "p2", label: "Acte de naissance (titulaire)", fichier: null },
      { id: "p3", label: "Justificatif de domicile", fichier: null },
    ],
  },
  {
    id: "mb-003",
    recuLe: "hier, 16:22",
    statut: "en_attente_validation",
    transmisLe: "hier, 16:22",
    recu: {
      nom: "HOUNKPATIN",
      prenoms: "Rose",
      dateNaissance: "15/02/1988",
      lieuNaissance: "Cotonou",
      nationalite: "Béninoise",
      typePiece: "Carte nationale d'identité",
      numeroPiece: "0405217",
      telephone: "95 20 18 44",
      adresse: "Quartier Akpakpa",
      profession: "Enseignante",
      activite: "Éducation",
      revenuMensuelEstime: "220 000 FCFA",
    },
    mandataires: [],
    piecesRequises: [
      { id: "p1", label: "Pièce d'identité (titulaire)", fichier: { nom: "cni_hounkpatin.pdf", taille: 754_000, type: "application/pdf" } },
      { id: "p2", label: "Acte de naissance (titulaire)", fichier: { nom: "acte_hounkpatin.pdf", taille: 611_000, type: "application/pdf" } },
      { id: "p3", label: "Justificatif de domicile", fichier: { nom: "domicile_hounkpatin.pdf", taille: 430_000, type: "application/pdf" } },
    ],
  },
  {
    id: "mb-004",
    recuLe: "14/09, 11:05",
    statut: "valide",
    transmisLe: "14/09, 11:05",
    recu: {
      nom: "AGOSSOU",
      prenoms: "Bernadette",
      dateNaissance: "03/09/1979",
      lieuNaissance: "Abomey",
      nationalite: "Béninoise",
      typePiece: "Carte nationale d'identité",
      numeroPiece: "0198734",
      telephone: "97 30 21 09",
      adresse: "Quartier Zongo",
      profession: "Commerçante",
      activite: "Textile",
      revenuMensuelEstime: "300 000 FCFA",
    },
    mandataires: [],
    piecesRequises: [
      { id: "p1", label: "Pièce d'identité (titulaire)", fichier: { nom: "cni_agossou.pdf", taille: 690_000, type: "application/pdf" } },
      { id: "p2", label: "Acte de naissance (titulaire)", fichier: { nom: "acte_agossou.pdf", taille: 512_000, type: "application/pdf" } },
      { id: "p3", label: "Justificatif de domicile", fichier: { nom: "domicile_agossou.jpg", taille: 980_000, type: "image/jpeg" } },
    ],
  },
  {
    id: "mb-005",
    recuLe: "12/09, 15:40",
    statut: "renvoye",
    transmisLe: "12/09, 15:40",
    motifRenvoi: "Acte de naissance illisible : le document déposé ne permet pas de vérifier la date de naissance. Merci de déposer un nouveau scan.",
    recu: {
      nom: "TOSSOU",
      prenoms: "Éric",
      dateNaissance: "27/01/1995",
      lieuNaissance: "Lokossa",
      nationalite: "Béninoise",
      typePiece: "Carte nationale d'identité",
      numeroPiece: "0356982",
      telephone: "96 11 45 67",
      adresse: "Quartier Missèbo",
      profession: "Chauffeur",
      activite: "Transport",
      revenuMensuelEstime: "150 000 FCFA",
    },
    mandataires: [],
    piecesRequises: [
      { id: "p1", label: "Pièce d'identité (titulaire)", fichier: { nom: "cni_tossou.pdf", taille: 705_000, type: "application/pdf" } },
      { id: "p2", label: "Acte de naissance (titulaire)", fichier: null },
      { id: "p3", label: "Justificatif de domicile", fichier: { nom: "domicile_tossou.pdf", taille: 388_000, type: "application/pdf" } },
    ],
  },
];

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

export const correspondancesSanctions: CorrespondanceSanction[] = [
  {
    id: "cs-001",
    clientId: "cl-koffi",
    source: "Jeu de démonstration Vigie Coop (fictif)",
    versionListe: "DEMO-2026-09-12 · jeu de démonstration local",
    similarite: 0.91,
    motifListe: "Cas fictif de démonstration : profil calqué sur une inscription pour financement du terrorisme",
    champs: [
      { libelle: "Nom et prénoms", client: "KOFFI Jean", liste: "KOFI Jean", verdict: "proche" },
      { libelle: "Date de naissance", client: "14/03/1979", liste: "14/03/1979", verdict: "exact" },
      { libelle: "Nationalité", client: "Béninoise", liste: "Béninoise", verdict: "exact" },
      { libelle: "Lieu de naissance", client: "Abomey-Calavi", liste: "Non renseigné", verdict: "absent" },
      { libelle: "Numéro de pièce", client: "CNI 0184729", liste: "Non renseigné", verdict: "absent" },
    ],
    decision: null,
  },
  {
    id: "cs-002",
    clientId: "cl-adjovi",
    source: "Jeu de démonstration PPE (fictif)",
    versionListe: "DEMO-PPE-2026-09-12 · jeu de démonstration local",
    similarite: 0.74,
    motifListe: "Parente d'un directeur général d'entreprise publique",
    champs: [
      { libelle: "Nom et prénoms", client: "ADJOVI Marie Chantal", liste: "ADJOVI Marie", verdict: "proche" },
      { libelle: "Date de naissance", client: "08/11/1984", liste: "22/07/1979", verdict: "different" },
      { libelle: "Nationalité", client: "Béninoise", liste: "Béninoise", verdict: "exact" },
      { libelle: "Commune", client: "Cotonou", liste: "Porto-Novo", verdict: "different" },
    ],
    decision: null,
  },
];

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

export const rapprochements: Rapprochement[] = [
  {
    id: "rp-001",
    fiabilite: 0.78,
    gauche: "HOUNGBÉDJI Cécile Adjoua",
    droite: "HUNGBEDJI Cecile A.",
    champs: [
      { libelle: "Nom normalisé", gauche: "houngbedji", droite: "hungbedji", verdict: "proche" },
      { libelle: "Date de naissance", gauche: "14/03/1987", droite: "14/03/1987", verdict: "exact" },
      { libelle: "Téléphone", gauche: "70 12 34 56", droite: "70 12 34 56", verdict: "exact" },
      { libelle: "Numéro de pièce", gauche: "CNI 0184729", droite: "Non renseigné", verdict: "absent" },
      { libelle: "Lieu de naissance", gauche: "Abomey-Calavi", droite: "Calavi", verdict: "proche" },
    ],
    decision: null,
  },
  {
    id: "rp-002",
    fiabilite: 0.62,
    gauche: "DOSSOU Paul",
    droite: "DOSSOU Paulin",
    champs: [
      { libelle: "Nom normalisé", gauche: "dossou paul", droite: "dossou paulin", verdict: "proche" },
      { libelle: "Date de naissance", gauche: "22/04/1985", droite: "22/04/1985", verdict: "exact" },
      { libelle: "Téléphone", gauche: "97 41 08 22", droite: "96 15 77 30", verdict: "different" },
      { libelle: "Numéro de pièce", gauche: "CNI 0281142", droite: "CNI 0309887", verdict: "different" },
    ],
    decision: null,
  },
];
