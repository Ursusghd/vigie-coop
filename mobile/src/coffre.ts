// Secrets du téléphone (jeton d'appairage du poste).
//
// Dans l'APK : chiffrés par le Keystore Android (plugin natif « Coffre »,
// android/.../CoffrePlugin.java). Dans un navigateur (PWA de démonstration),
// aucun coffre n'existe : repli sur le stockage local, comme avant.
//
// Les écrans lisent ces valeurs de façon synchrone : le coffre est donc lu
// une fois au démarrage (`ouvrirCoffre`) et gardé en mémoire ; chaque
// écriture part aussitôt dans le coffre.

import { registerPlugin } from "@capacitor/core";
import { estNatif } from "./natif";

interface CoffrePlugin {
  lire(options: { cle: string }): Promise<{ valeur: string | null }>;
  ecrire(options: { cle: string; valeur: string }): Promise<void>;
  effacer(options: { cle: string }): Promise<void>;
}

const Coffre = registerPlugin<CoffrePlugin>("Coffre");
const memoire = new Map<string, string>();

/** Charge les secrets nommés. Un secret encore dans le stockage local (version
 * précédente de l'application) passe dans le coffre et quitte ce stockage. */
export async function ouvrirCoffre(cles: string[]): Promise<void> {
  if (!estNatif()) return;
  for (const cle of cles) {
    try {
      const ancien = localStorage.getItem(cle);
      if (ancien) {
        await Coffre.ecrire({ cle, valeur: ancien });
        localStorage.removeItem(cle);
      }
      const { valeur } = await Coffre.lire({ cle });
      if (valeur) memoire.set(cle, valeur);
    } catch {
      /* coffre indisponible : le secret sera à ressaisir */
    }
  }
}

export function lireSecret(cle: string): string {
  if (estNatif()) return memoire.get(cle) ?? "";
  try {
    return localStorage.getItem(cle) ?? "";
  } catch {
    return "";
  }
}

export function ecrireSecret(cle: string, valeur: string) {
  if (estNatif()) {
    memoire.set(cle, valeur);
    void Coffre.ecrire({ cle, valeur }).catch(() => undefined);
    return;
  }
  try {
    localStorage.setItem(cle, valeur);
  } catch {
    /* stockage indisponible : la saisie vaut pour la session en cours */
  }
}
