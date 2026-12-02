// Base clients factice pour le poste de l'agent de conformité.
// À remplacer par les requêtes vers la base locale une fois le backend branché.

export interface Transaction {
  id: string;
  compteOperant: string;
  mandataire: string | null;
  destinataire: string;
  dateHeure: string;
  somme: number;
  type: "Dépôt espèces" | "Retrait" | "Virement entrant" | "Virement sortant";
  agent: string;
  agence: string;
}

export interface ProfilComportemental {
  segment: string;
  seuilActuel: number;
  plafondLegal: number;
  revenuDeclare: number;
  volumeObserve: number;
  seuilPrecedent: number;
  derniereMiseAJour: string;
  confiance: "etabli" | "en_construction";
  nombreOperations: number;
}

export type FamilleLien = "mandat" | "personne_morale" | "identite_partagee" | "transactionnel";

export interface NoeudReseau {
  id: string;
  nom: string; // toujours le nom de la personne, jamais un numéro seul
  concerne: boolean; // fait partie de la portion à l'origine d'une alerte réseau
  type?: "personne" | "compte"; // distingue la forme du noeud, personne par défaut
  compte?: string; // numéro de compte rattaché, affiché sous le nom
  role?: string; // rôle dans le réseau : titulaire, mandataire, déposant...
  npi?: string;
  solde?: number;
  operations?: number;
}

export interface LienReseau {
  source: string;
  cible: string;
  famille: FamilleLien;
  label: string;
  concerne: boolean;
}

export interface Reseau {
  noeuds: NoeudReseau[];
  liens: LienReseau[];
}

export interface Client {
  id: string;
  nom: string;
  prenoms: string;
  dateNaissance: string;
  lieuNaissance: string;
  nationalite: string;
  sexe: string;
  npi: string;
  typePiece: string;
  numeroPiece: string;
  telephone: string;
  adresse: string;
  profession: string;
  activite: string;
  objetRelation: string;
  dateEntreeRelation: string;
  agenceOuverture: string;
  agentOuverture: string;
  comptes: string[];
  soldeGlobal: number;
  mandataires: { nom: string; lienParente: string; npi: string; piece: string; statut: "Actif" | "Révoqué"; depuis: string }[];
  ppe: boolean;
  profilageId?: string;
  profil: ProfilComportemental;
  transactions: Transaction[];
  reseau: Reseau;
  alerteId?: string;
  /** Personne morale (clients de la base centrale). */
  societe?: { formeJuridique: string; rccm: string };
}

export const clients: Client[] = [
  {
    id: "cl-koffi",
    nom: "KOFFI",
    prenoms: "Jean",
    dateNaissance: "14/03/1979",
    lieuNaissance: "Abomey-Calavi",
    nationalite: "Béninoise",
    sexe: "Masculin",
    npi: "197903140184729",
    typePiece: "Carte nationale d'identité",
    numeroPiece: "0184729",
    telephone: "97 55 12 34",
    adresse: "Abomey-Calavi",
    profession: "Commerçant",
    activite: "Négoce de matériaux",
    objetRelation: "Encaissement de recettes commerciales",
    dateEntreeRelation: "12/04/2021",
    agenceOuverture: "Cotonou-Dantokpa",
    agentOuverture: "AHOUANSOU R.",
    comptes: ["CP-10245", "CP-10389", "CP-10502"],
    soldeGlobal: 14_850_000,
    mandataires: [{ nom: "DOSSOU Paul", lienParente: "Aucun lien déclaré", npi: "198504220278114", piece: "CNI 0281142", statut: "Actif", depuis: "06/01/2025" }],
    ppe: false,
    profilageId: "pc-kouassi",
    profil: { segment: "Commerce, volume moyen", seuilActuel: 3_500_000, plafondLegal: 15_000_000, revenuDeclare: 850_000, volumeObserve: 8_900_000, seuilPrecedent: 2_800_000, derniereMiseAJour: "16/09/2026", confiance: "etabli", nombreOperations: 142 },
    transactions: [
      { id: "tx-1", compteOperant: "CP-10245", mandataire: null, destinataire: "Guichet", dateHeure: "15/09 09:12", somme: 3_100_000, type: "Dépôt espèces", agent: "AHOUANSOU R.", agence: "Cotonou-Dantokpa" },
      { id: "tx-2", compteOperant: "CP-10389", mandataire: null, destinataire: "Guichet", dateHeure: "15/09 11:47", somme: 2_950_000, type: "Dépôt espèces", agent: "AHOUANSOU R.", agence: "Cotonou-Dantokpa" },
      { id: "tx-3", compteOperant: "CP-10502", mandataire: null, destinataire: "Guichet", dateHeure: "15/09 16:03", somme: 3_000_000, type: "Dépôt espèces", agent: "ZINSOU M.", agence: "Cotonou-Dantokpa" },
      { id: "tx-4", compteOperant: "CP-10245", mandataire: null, destinataire: "Guichet", dateHeure: "16/09 08:55", somme: 2_900_000, type: "Dépôt espèces", agent: "AHOUANSOU R.", agence: "Cotonou-Dantokpa" },
      { id: "tx-5", compteOperant: "CP-10389", mandataire: null, destinataire: "Guichet", dateHeure: "16/09 15:48", somme: 2_900_000, type: "Dépôt espèces", agent: "ZINSOU M.", agence: "Cotonou-Dantokpa" },
    ],
    reseau: {
      noeuds: [
        { id: "cl-koffi", nom: "KOFFI Jean", type: "personne", concerne: true, compte: "CP-10245", role: "Titulaire étudié", npi: "197903140184729", solde: 14_850_000, operations: 142 },
        { id: "n-dossou", nom: "DOSSOU Paul", type: "personne", concerne: true, compte: "CP-10988", role: "Mandataire pivot, aucun lien familial", npi: "198504220278114", operations: 87 },
        { id: "n-agossou", nom: "AGOSSOU Bernadette", type: "personne", concerne: false, compte: "CP-09873", role: "Mandataire, conjointe", npi: "197909030198734", solde: 1_260_000, operations: 96 },
        { id: "n-tossou", nom: "TOSSOU Éric", type: "personne", concerne: true, compte: "CP-11204", role: "Compte sous mandat du pivot", npi: "199501270356982", solde: 310_000, operations: 14 },
        { id: "n-mule1", nom: "AHOSSOU Firmin", type: "compte", concerne: true, compte: "CP-11298", role: "Compte sous mandat du pivot", solde: 205_000, operations: 9 },
        { id: "n-mule2", nom: "BIO Sanni", type: "compte", concerne: true, compte: "CP-11350", role: "Compte sous mandat du pivot", solde: 178_000, operations: 7 },
        { id: "n-mule3", nom: "DAGBA Léonie", type: "compte", concerne: true, compte: "CP-11402", role: "Compte sous mandat du pivot", solde: 240_000, operations: 11 },
      ],
      liens: [
        // Couche 1 : la structure juridique déclarée (mandats).
        { source: "cl-koffi", cible: "n-dossou", famille: "mandat", label: "mandataire, aucun lien", concerne: true },
        { source: "cl-koffi", cible: "n-agossou", famille: "mandat", label: "mandataire, conjointe", concerne: false },
        { source: "n-dossou", cible: "n-tossou", famille: "mandat", label: "mandataire, aucun lien", concerne: true },
        { source: "n-dossou", cible: "n-mule1", famille: "mandat", label: "mandataire, aucun lien", concerne: true },
        { source: "n-dossou", cible: "n-mule2", famille: "mandat", label: "mandataire, aucun lien", concerne: true },
        { source: "n-dossou", cible: "n-mule3", famille: "mandat", label: "mandataire, aucun lien", concerne: true },
        // Couche 2 : la circulation réelle des fonds, orientée source vers cible.
        // Seule cette famille porte une animation de flux : un mandat ne fait circuler
        // aucun argent, l'animer laisserait croire à un mouvement qui n'existe pas.
        { source: "n-mule1", cible: "n-dossou", famille: "transactionnel", label: "2 950 000 FCFA", concerne: true },
        { source: "n-mule2", cible: "n-dossou", famille: "transactionnel", label: "3 000 000 FCFA", concerne: true },
        { source: "n-mule3", cible: "n-dossou", famille: "transactionnel", label: "2 900 000 FCFA", concerne: true },
        { source: "n-dossou", cible: "cl-koffi", famille: "transactionnel", label: "8 850 000 FCFA", concerne: true },
      ],
    },
    alerteId: "al-001",
  },
  {
    id: "cl-adjovi",
    nom: "ADJOVI",
    prenoms: "Marie Chantal",
    dateNaissance: "08/11/1984",
    lieuNaissance: "Porto-Novo",
    nationalite: "Béninoise",
    sexe: "Féminin",
    npi: "198411080297318",
    typePiece: "Carte nationale d'identité",
    numeroPiece: "0297318",
    telephone: "97 12 34 56",
    adresse: "Lot 214, quartier Dantokpa",
    profession: "Commerçante",
    activite: "Commerce de vivres",
    objetRelation: "Collecte quotidienne des recettes",
    dateEntreeRelation: "18/02/2020",
    agenceOuverture: "Cotonou-Dantokpa",
    agentOuverture: "ZINSOU M.",
    comptes: ["CP-10891"],
    soldeGlobal: 2_840_000,
    mandataires: [
      { nom: "DOSSOU Paul", lienParente: "Conjoint", npi: "198504220278114", piece: "CNI 0281142", statut: "Actif", depuis: "05/06/2022" },
      { nom: "ADJOVI Félicité", lienParente: "Sœur", npi: "199102180314205", piece: "CNI 0314205", statut: "Actif", depuis: "11/03/2024" },
    ],
    ppe: false,
    profilageId: "pc-adeyemi",
    profil: { segment: "Commerce, collecte quotidienne", seuilActuel: 950_000, plafondLegal: 15_000_000, revenuDeclare: 450_000, volumeObserve: 3_800_000, seuilPrecedent: 900_000, derniereMiseAJour: "17/09/2026", confiance: "etabli", nombreOperations: 380 },
    transactions: [
      { id: "tx-6", compteOperant: "CP-10891", mandataire: null, destinataire: "Guichet", dateHeure: "17/09 07:40", somme: 610_000, type: "Dépôt espèces", agent: "AHOUANSOU R.", agence: "Cotonou-Dantokpa" },
      { id: "tx-7", compteOperant: "CP-10891", mandataire: null, destinataire: "Guichet", dateHeure: "16/09 07:35", somme: 590_000, type: "Dépôt espèces", agent: "AHOUANSOU R.", agence: "Cotonou-Dantokpa" },
    ],
    reseau: {
      noeuds: [
        { id: "cl-adjovi", nom: "ADJOVI Marie Chantal", concerne: false },
        { id: "n-dossou2", nom: "DOSSOU Paul", concerne: false },
        { id: "n-felicite", nom: "ADJOVI Félicité", concerne: false },
      ],
      liens: [
        { source: "cl-adjovi", cible: "n-dossou2", famille: "mandat", label: "mandataire, conjoint", concerne: false },
        { source: "cl-adjovi", cible: "n-felicite", famille: "mandat", label: "mandataire, sœur", concerne: false },
      ],
    },
    alerteId: "al-002",
  },
  {
    id: "cl-soglo",
    nom: "SOGLO",
    prenoms: "Bernard",
    dateNaissance: "22/06/1990",
    lieuNaissance: "Cotonou",
    nationalite: "Béninoise",
    sexe: "Masculin",
    npi: "199006220311492",
    typePiece: "Carte nationale d'identité",
    numeroPiece: "0311492",
    telephone: "96 44 12 08",
    adresse: "Quartier Gbégamey",
    profession: "Artisan",
    activite: "Menuiserie",
    objetRelation: "Épargne et dépenses professionnelles",
    dateEntreeRelation: "02/09/2026",
    agenceOuverture: "Cotonou-Dantokpa",
    agentOuverture: "ZINSOU M.",
    comptes: ["CP-11002"],
    soldeGlobal: 4_120_000,
    mandataires: [],
    ppe: false,
    profilageId: "pc-boukari",
    profil: { segment: "Artisanat", seuilActuel: 200_000, plafondLegal: 15_000_000, revenuDeclare: 180_000, volumeObserve: 4_140_000, seuilPrecedent: 180_000, derniereMiseAJour: "17/09/2026", confiance: "en_construction", nombreOperations: 12 },
    transactions: [
      { id: "tx-8", compteOperant: "CP-11002", mandataire: null, destinataire: "Guichet", dateHeure: "09/09 10:20", somme: 4_100_000, type: "Dépôt espèces", agent: "ZINSOU M.", agence: "Cotonou-Dantokpa" },
    ],
    reseau: {
      noeuds: [{ id: "cl-soglo", nom: "SOGLO Bernard", concerne: false }],
      liens: [],
    },
    alerteId: "al-003",
  },
  {
    id: "cl-agossou",
    nom: "AGOSSOU",
    prenoms: "Bernadette",
    dateNaissance: "03/09/1979",
    lieuNaissance: "Abomey",
    nationalite: "Béninoise",
    sexe: "Féminin",
    npi: "197909030198734",
    typePiece: "Carte nationale d'identité",
    numeroPiece: "0198734",
    telephone: "97 30 21 09",
    adresse: "Quartier Zongo",
    profession: "Commerçante",
    activite: "Commerce textile",
    objetRelation: "Encaissement des ventes",
    dateEntreeRelation: "15/08/2019",
    agenceOuverture: "Cotonou-Dantokpa",
    agentOuverture: "AHOUANSOU R.",
    comptes: ["CP-09873"],
    soldeGlobal: 1_260_000,
    mandataires: [],
    ppe: false,
    profil: { segment: "Commerce, volume modeste", seuilActuel: 400_000, plafondLegal: 15_000_000, revenuDeclare: 300_000, volumeObserve: 1_480_000, seuilPrecedent: 380_000, derniereMiseAJour: "10/09/2026", confiance: "etabli", nombreOperations: 96 },
    transactions: [
      { id: "tx-9", compteOperant: "CP-09873", mandataire: null, destinataire: "Guichet", dateHeure: "10/09 09:00", somme: 380_000, type: "Dépôt espèces", agent: "AHOUANSOU R.", agence: "Cotonou-Dantokpa" },
    ],
    // Réseau d'une cliente sans alerte : relations familiales et commerciales
    // ordinaires. Aucun noeud n'est marqué concerné, le graphe se lit donc
    // entièrement en bleu, sans portion mise en évidence.
    reseau: {
      noeuds: [
        { id: "cl-agossou", nom: "AGOSSOU Bernadette", type: "personne", concerne: false, compte: "CP-09873", role: "Titulaire étudiée", npi: "197909030198734", solde: 1_260_000, operations: 96 },
        { id: "n-ag-epoux", nom: "AGOSSOU Célestin", type: "personne", concerne: false, compte: "CP-09901", role: "Mandataire, époux", npi: "197505120176443", solde: 480_000, operations: 62 },
        { id: "n-ag-fille", nom: "AGOSSOU Marielle", type: "personne", concerne: false, compte: "CP-10120", role: "Mandataire, fille", npi: "200203080287119", solde: 95_000, operations: 18 },
        { id: "n-ag-fourn", nom: "Établissements KONE", type: "compte", concerne: false, compte: "CP-08440", role: "Fournisseur habituel", operations: 44 },
        { id: "n-ag-cli1", nom: "DJOSSOU Hervé", type: "compte", concerne: false, compte: "CP-10455", role: "Client régulier", operations: 27 },
        { id: "n-ag-cli2", nom: "SALAMI Fatou", type: "compte", concerne: false, compte: "CP-10488", role: "Cliente régulière", operations: 31 },
        { id: "n-ag-petite", nom: "AGOSSOU Rachelle", type: "personne", concerne: false, compte: "CP-10620", role: "Compte sous mandat de l'époux", operations: 9 },
      ],
      liens: [
        { source: "cl-agossou", cible: "n-ag-epoux", famille: "mandat", label: "mandataire, époux", concerne: false },
        { source: "cl-agossou", cible: "n-ag-fille", famille: "mandat", label: "mandataire, fille", concerne: false },
        { source: "n-ag-epoux", cible: "n-ag-petite", famille: "mandat", label: "mandataire, nièce", concerne: false },
        { source: "cl-agossou", cible: "n-ag-fourn", famille: "transactionnel", label: "310 000", concerne: false },
        { source: "n-ag-cli1", cible: "cl-agossou", famille: "transactionnel", label: "180 000", concerne: false },
        { source: "n-ag-cli2", cible: "cl-agossou", famille: "transactionnel", label: "205 000", concerne: false },
      ],
    },
  },
];

export function clientParId(id: string): Client | undefined {
  return clients.find((c) => c.id === id);
}


// --- Cas de collecte étendue -------------------------------------------------
// Réseau réaliste d'un dossier de compte mule : 22 entités, dont 10 dans la
// portion à l'origine de l'alerte. Sert autant de démonstration que de test de
// tenue du graphe à une échelle représentative.

function reseauCollecteEtendue(): Reseau {
  const noeuds: NoeudReseau[] = [
    { id: "cl-agbodjan", nom: "AGBODJAN Firmin", type: "personne", concerne: true, compte: "CP-12044", role: "Titulaire étudié", npi: "198107050451203", solde: 23_180_000, operations: 268 },
    { id: "n-sossou", nom: "SOSSOU Rémi", type: "personne", concerne: true, compte: "CP-12310", role: "Mandataire pivot, aucun lien familial", npi: "199002110338907", operations: 64 },
    { id: "n-kpadonou", nom: "KPADONOU Alice", type: "personne", concerne: false, compte: "CP-13180", role: "Mandataire, aucun lien familial", npi: "198806300412775", operations: 22 },
    { id: "n-celestine", nom: "AGBODJAN Célestine", type: "personne", concerne: false, compte: "CP-14300", role: "Mandataire, conjointe", npi: "198409170221548", operations: 51 },
  ];
  const liens: LienReseau[] = [
    { source: "cl-agbodjan", cible: "n-sossou", famille: "mandat", label: "mandataire, aucun lien", concerne: true },
    { source: "cl-agbodjan", cible: "n-kpadonou", famille: "mandat", label: "mandataire, aucun lien", concerne: false },
    { source: "cl-agbodjan", cible: "n-celestine", famille: "mandat", label: "mandataire, conjointe", concerne: false },
  ];

  // Huit comptes alimentent le mandataire pivot : c'est la portion alertée.
  const collecteurs = [
    { nom: "ADANDE Pierre", montant: 2_850_000 },
    { nom: "KOUTON Mireille", montant: 2_900_000 },
    { nom: "AHLONSOU Régis", montant: 2_950_000 },
    { nom: "TOGBE Sylvie", montant: 2_750_000 },
    { nom: "AMOUSSOU Blaise", montant: 3_050_000 },
    { nom: "HOUNKPE Delphine", montant: 2_800_000 },
    { nom: "ZANNOU Isidore", montant: 2_980_000 },
    { nom: "BOKO Estelle", montant: 2_900_000 },
  ];
  collecteurs.forEach(({ nom: nomCollecteur, montant }, i) => {
    const id = `n-col${i + 1}`;
    noeuds.push({
      id, nom: nomCollecteur, type: "compte", concerne: true,
      compte: `CP-12${(101 + i * 7).toString().padStart(3, "0")}`,
      role: "Compte alimentant le pivot", operations: 4 + i,
    });
    liens.push({ source: "n-sossou", cible: id, famille: "mandat", label: "mandataire, aucun lien", concerne: true });
    liens.push({ source: id, cible: "n-sossou", famille: "transactionnel", label: `${(montant / 1_000_000).toFixed(2)} M`, concerne: true });
  });
  liens.push({ source: "n-sossou", cible: "cl-agbodjan", famille: "transactionnel", label: "23,18 M", concerne: true });

  // Six comptes rattachés au second mandataire, hors portion alertée.
  for (let i = 0; i < 6; i += 1) {
    const id = `n-sec${i + 1}`;
    const secondaires = ["GANDAHO Paul", "SAGBO Aline", "TOHOUN Marcel", "ADJIBI Reine", "OKE Samuel", "VIEYRA Carine"];
    noeuds.push({
      id, nom: secondaires[i], type: "compte", concerne: false,
      compte: `CP-13${(204 + i * 11).toString().padStart(3, "0")}`,
      role: "Compte sous mandat, hors portion alertée",
    });
    liens.push({ source: "n-kpadonou", cible: id, famille: "mandat", label: "mandataire, aucun lien", concerne: false });
  }

  // Quatre comptes familiaux, légitimes.
  for (let i = 0; i < 4; i += 1) {
    const id = `n-fam${i + 1}`;
    const familiaux = ["AGBODJAN Rita", "AGBODJAN Serge", "AGBODJAN Noé", "AGBODJAN Lucie"];
    noeuds.push({
      id, nom: familiaux[i], type: "compte", concerne: false,
      compte: `CP-14${(310 + i * 9).toString().padStart(3, "0")}`,
      role: "Compte familial",
    });
    liens.push({ source: "n-celestine", cible: id, famille: "mandat", label: "mandataire, famille", concerne: false });
  }

  return { noeuds, liens };
}

clients.push({
  id: "cl-agbodjan",
  nom: "AGBODJAN",
  prenoms: "Firmin",
  dateNaissance: "05/07/1981",
  lieuNaissance: "Bohicon",
  nationalite: "Béninoise",
  sexe: "Masculin",
  npi: "198107050451203",
  typePiece: "Carte nationale d'identité",
  numeroPiece: "0451203",
  telephone: "97 88 40 12",
  adresse: "Quartier Vèdoko",
  profession: "Négociant",
  activite: "Import de pièces détachées",
  objetRelation: "Encaissement de recettes commerciales",
  dateEntreeRelation: "03/02/2022",
  agenceOuverture: "Cotonou-Dantokpa",
  agentOuverture: "AHOUANSOU R.",
  comptes: ["CP-12044", "CP-12088"],
  soldeGlobal: 23_180_000,
  mandataires: [
    { nom: "SOSSOU Rémi", lienParente: "Aucun lien déclaré", npi: "199002110338907", piece: "CNI 0338907", statut: "Actif", depuis: "18/03/2025" },
    { nom: "KPADONOU Alice", lienParente: "Aucun lien déclaré", npi: "198806300412775", piece: "CNI 0412775", statut: "Actif", depuis: "02/06/2025" },
    { nom: "AGBODJAN Célestine", lienParente: "Conjointe", npi: "198409170221548", piece: "CNI 0221548", statut: "Actif", depuis: "03/02/2022" },
  ],
  ppe: false,
  profilageId: "pc-tossou",
  profil: {
    segment: "Commerce, volume élevé",
    seuilActuel: 4_200_000,
    plafondLegal: 15_000_000,
    revenuDeclare: 1_100_000,
    volumeObserve: 23_180_000,
    seuilPrecedent: 3_600_000,
    derniereMiseAJour: "17/09/2026",
    confiance: "etabli",
    nombreOperations: 268,
  },
  transactions: [
    { id: "tx-20", compteOperant: "CP-12044", mandataire: "SOSSOU Rémi", destinataire: "Guichet", dateHeure: "17/09 08:22", somme: 2_850_000, type: "Dépôt espèces", agent: "AHOUANSOU R.", agence: "Cotonou-Dantokpa" },
    { id: "tx-21", compteOperant: "CP-12044", mandataire: "SOSSOU Rémi", destinataire: "Guichet", dateHeure: "17/09 10:05", somme: 2_900_000, type: "Dépôt espèces", agent: "ZINSOU M.", agence: "Cotonou-Dantokpa" },
    { id: "tx-22", compteOperant: "CP-12088", mandataire: "SOSSOU Rémi", destinataire: "Guichet", dateHeure: "17/09 11:47", somme: 2_950_000, type: "Dépôt espèces", agent: "AHOUANSOU R.", agence: "Cotonou-Dantokpa" },
    { id: "tx-23", compteOperant: "CP-12088", mandataire: null, destinataire: "CP-19002", dateHeure: "17/09 16:31", somme: 8_400_000, type: "Virement sortant", agent: "ZINSOU M.", agence: "Cotonou-Dantokpa" },
  ],
  reseau: reseauCollecteEtendue(),
  alerteId: "al-010",
});


// --- Cas de compte mule par petits dépôts ------------------------------------
// Typologie différente du réseau de collecte : ici aucun montant n'est notable
// pris isolément. C'est la convergence de nombreux petits versements de
// mandataires distincts sur une fenêtre de quelques heures qui fait le signal.

const DEPOSANTS: { nom: string; compte: string; npi: string; montant: number; heure: string }[] = [
  { nom: "AKPACA Sylvain", compte: "CP-15021", npi: "199203110512004", montant: 185_000, heure: "08:12" },
  { nom: "GBAGUIDI Rose", compte: "CP-15048", npi: "198807250498116", montant: 240_000, heure: "08:47" },
  { nom: "TCHIBOZO Marc", compte: "CP-15063", npi: "199511020530287", montant: 160_000, heure: "09:25" },
  { nom: "LOKOSSOU Anne", compte: "CP-15090", npi: "199001190476332", montant: 295_000, heure: "10:03" },
  { nom: "HOUEDANOU Paul", compte: "CP-15112", npi: "198612070441509", montant: 210_000, heure: "10:41" },
  { nom: "SEIDOU Rachida", compte: "CP-15137", npi: "199408300519874", montant: 175_000, heure: "11:18" },
  { nom: "DANSOU Ernest", compte: "CP-15154", npi: "198903140463221", montant: 265_000, heure: "12:02" },
];

function reseauPetitsDepots(): Reseau {
  const noeuds: NoeudReseau[] = [
    {
      id: "cl-medji", nom: "MEDJI Constant", type: "personne", concerne: true,
      compte: "CP-14900", role: "Titulaire du compte receveur", npi: "199107220389455",
      solde: 1_530_000, operations: 41,
    },
    {
      id: "n-zomahoun", nom: "ZOMAHOUN Élise", type: "personne", concerne: false,
      compte: "CP-14955", role: "Mandataire, sœur", npi: "198905160371228",
      solde: 640_000, operations: 96,
    },
  ];
  const liens: LienReseau[] = [
    { source: "cl-medji", cible: "n-zomahoun", famille: "mandat", label: "mandataire, sœur", concerne: false },
  ];

  DEPOSANTS.forEach((d, i) => {
    const id = `n-dep${i + 1}`;
    noeuds.push({
      id, nom: d.nom, type: "personne", concerne: true, compte: d.compte,
      role: "Mandataire déposant, aucun lien familial", npi: d.npi, operations: 3 + i,
    });
    liens.push({ source: "cl-medji", cible: id, famille: "mandat", label: "mandataire, aucun lien", concerne: true });
    liens.push({ source: id, cible: "cl-medji", famille: "transactionnel", label: `${d.montant.toString().replace(/\B(?=(\d{3})+(?!\d))/g, " ")}`, concerne: true });
  });

  return { noeuds, liens };
}

clients.push({
  id: "cl-medji",
  nom: "MEDJI",
  prenoms: "Constant",
  dateNaissance: "22/07/1991",
  lieuNaissance: "Ouidah",
  nationalite: "Béninoise",
  sexe: "Masculin",
  npi: "199107220389455",
  typePiece: "Carte nationale d'identité",
  numeroPiece: "0389455",
  telephone: "96 27 51 40",
  adresse: "Quartier Agla",
  profession: "Vendeur ambulant",
  activite: "Vente de recharges téléphoniques",
  objetRelation: "Compte d'épargne personnel",
  dateEntreeRelation: "09/05/2024",
  agenceOuverture: "Cotonou-Dantokpa",
  agentOuverture: "ZINSOU M.",
  comptes: ["CP-14900"],
  soldeGlobal: 1_530_000,
  mandataires: [
    { nom: "ZOMAHOUN Élise", lienParente: "Sœur", npi: "198905160371228", piece: "CNI 0371228", statut: "Actif", depuis: "09/05/2024" },
    { nom: "AKPACA Sylvain", lienParente: "Aucun lien déclaré", npi: "199203110512004", piece: "CNI 0512004", statut: "Actif", depuis: "02/09/2026" },
    { nom: "GBAGUIDI Rose", lienParente: "Aucun lien déclaré", npi: "198807250498116", piece: "CNI 0498116", statut: "Actif", depuis: "02/09/2026" },
    { nom: "TCHIBOZO Marc", lienParente: "Aucun lien déclaré", npi: "199511020530287", piece: "CNI 0530287", statut: "Actif", depuis: "04/09/2026" },
  ],
  ppe: false,
  profil: {
    segment: "Particulier, petits volumes",
    seuilActuel: 260_000,
    plafondLegal: 15_000_000,
    revenuDeclare: 95_000,
    volumeObserve: 1_530_000,
    seuilPrecedent: 240_000,
    derniereMiseAJour: "18/09/2026",
    confiance: "etabli",
    nombreOperations: 41,
  },
  transactions: DEPOSANTS.map((d, i) => ({
    id: `tx-3${i}`,
    compteOperant: "CP-14900",
    mandataire: d.nom,
    destinataire: "Guichet",
    dateHeure: `18/09 ${d.heure}`,
    somme: d.montant,
    type: "Dépôt espèces" as const,
    agent: i % 2 === 0 ? "AHOUANSOU R." : "ZINSOU M.",
    agence: "Cotonou-Dantokpa",
  })),
  reseau: reseauPetitsDepots(),
  alerteId: "al-011",
});

export function clientParAlerteId(alerteId: string): Client | undefined {
  return clients.find((c) => c.alerteId === alerteId);
}

export function clientParProfilageId(profilageId: string): Client | undefined {
  return clients.find((c) => c.profilageId === profilageId);
}
