// Petit état partagé pour transporter une sélection entre deux écrans
// (ex : file de membres -> fiche d'un membre, alerte -> fiche client) sans
// alourdir le routeur avec des paramètres dynamiques pour cette itération.

let membreSelectionne: string | null = null;
let clientSelectionne: string | null = null;
let alerteSelectionnee: string | null = null;
let ouvrirReseauSurligne = false;
let ongletClient: string | null = null;

export function selectionnerMembre(id: string) {
  membreSelectionne = id;
}

export function membreCourant(): string | null {
  return membreSelectionne;
}

/** `depuisAlerteReseau` : ouvre directement l'onglet Réseau avec la portion concernée surlignée. */
export function selectionnerClient(id: string, depuisAlerteReseau = false, onglet?: string) {
  clientSelectionne = id;
  ouvrirReseauSurligne = depuisAlerteReseau;
  ongletClient = onglet ?? null;
}

export function clientCourant(): string | null {
  return clientSelectionne;
}

export function doitOuvrirReseauSurligne(): boolean {
  return ouvrirReseauSurligne;
}

export function ongletClientSouhaite(): string | null {
  return ongletClient;
}

export function selectionnerAlerte(id: string) {
  alerteSelectionnee = id;
}

export function alerteCourante(): string | null {
  return alerteSelectionnee;
}
