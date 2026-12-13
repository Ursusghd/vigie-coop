import { invoke } from "@tauri-apps/api/core";

// Mode de fonctionnement du poste, lu une fois au démarrage (lib.rs,
// commande `etat_application`). En démonstration, les exemples écrits dans
// le code (data/mock.ts, data/clients.ts) sont proposés et clairement
// signalés ; hors démonstration, ils ne sont jamais montrés.

export interface EtatApplication {
  version: string;
  donneesDemo: boolean;
  constructionProduction: boolean;
  basesChiffrees: boolean;
}

let etat: EtatApplication = { version: "", donneesDemo: true, constructionProduction: false, basesChiffrees: false };

export async function chargerEtatApplication(): Promise<EtatApplication> {
  try {
    etat = await invoke<EtatApplication>("etat_application");
  } catch {
    // Backend plus ancien : on garde le comportement de démonstration.
  }
  return etat;
}

export function etatApplication(): EtatApplication {
  return etat;
}

/** Les écrans d'exemple (données écrites dans le code) sont-ils permis ? */
export function exemplesAutorises(): boolean {
  // Le mode démonstration est retiré : les exemples écrits dans le code ne
  // sont plus jamais montrés, quelle que soit la configuration.
  return false;
}

// État « sans réseau », tenu à jour par la barre d'état (main.ts) à partir
// de la commande `etat_hors_ligne`. Les écrans s'en servent pour griser ce
// qui nécessite Internet, sans message d'erreur.
let horsLigne = false;

export function estHorsLigne(): boolean {
  return horsLigne;
}

export function changerHorsLigne(valeur: boolean) {
  if (valeur === horsLigne) return;
  horsLigne = valeur;
  window.dispatchEvent(new CustomEvent("vigie:hors-ligne", { detail: valeur }));
}

/** Désactive un bouton qui nécessite Internet tant que le poste est sans réseau. */
export function exigerInternet(bouton: HTMLButtonElement | HTMLInputElement | null) {
  if (!bouton) return;
  const appliquer = () => {
    if (!bouton.isConnected) return window.removeEventListener("vigie:hors-ligne", appliquer);
    if (horsLigne) {
      bouton.dataset.internet = "1";
      bouton.disabled = true;
      bouton.title = "nécessite Internet";
    } else if (bouton.dataset.internet === "1") {
      delete bouton.dataset.internet;
      bouton.disabled = false;
      bouton.title = "";
    }
  };
  window.addEventListener("vigie:hors-ligne", appliquer);
  appliquer();
}
