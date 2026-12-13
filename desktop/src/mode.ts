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
  return etat.donneesDemo;
}
