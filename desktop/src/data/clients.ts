// Plus aucune donnée fictive (mode démonstration retiré le 14/12/2026) :
// ces tableaux ne servent que de mémoire de travail pour les données réelles.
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

export const clients: Client[] = [];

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
