// État de connectivité partagé entre les écrans.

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
