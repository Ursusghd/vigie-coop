// Secrets du téléphone : jeton d'appairage du poste, file d'attente hors
// ligne (compléments de dossier, motifs) et session (jetons de la base
// centrale).
//
// Dans l'APK : chiffrés par le Keystore Android (plugin natif « Coffre »,
// android/.../CoffrePlugin.java).
// Dans un navigateur : chiffrés en AES-256-GCM par la cryptographie du
// navigateur (WebCrypto). La clé est créée NON EXPORTABLE et rangée dans la
// base IndexedDB de l'application : le navigateur s'en sert sans jamais la
// livrer, et le stockage local ne contient que du texte chiffré (« vc1:… »).
// WebCrypto n'existe que sur une page sûre (HTTPS ou localhost) : ailleurs,
// repli sur le stockage en clair, comme avant, et `coffreChiffre()` le dit.
//
// Les écrans lisent ces valeurs de façon synchrone : le coffre est lu une
// fois au démarrage (`ouvrirCoffre`) et gardé en mémoire ; chaque écriture
// part aussitôt, chiffrée, dans le stockage.

import { registerPlugin } from "@capacitor/core";
import { estNatif } from "./natif";

interface CoffrePlugin {
  lire(options: { cle: string }): Promise<{ valeur: string | null }>;
  ecrire(options: { cle: string; valeur: string }): Promise<void>;
  effacer(options: { cle: string }): Promise<void>;
}

const Coffre = registerPlugin<CoffrePlugin>("Coffre");
const memoire = new Map<string, string>();
/** Clés rangées dans le stockage de l'onglet (effacé à sa fermeture). */
const clesSession = new Set<string>();
const PREFIXE = "vc1:";

let cleNavigateur: CryptoKey | null = null;
let ouvert = false;

/** Vrai si les secrets sont chiffrés sur cet appareil. */
export function coffreChiffre(): boolean {
  return estNatif() || cleNavigateur !== null;
}

function zone(cle: string): Storage {
  return clesSession.has(cle) ? sessionStorage : localStorage;
}

// --- Navigateur : clé non exportable dans IndexedDB --------------------------

function ouvrirBase(): Promise<IDBDatabase> {
  return new Promise((resoudre, rejeter) => {
    const requete = indexedDB.open("vigie-coop-coffre", 1);
    requete.onupgradeneeded = () => requete.result.createObjectStore("cles");
    requete.onsuccess = () => resoudre(requete.result);
    requete.onerror = () => rejeter(requete.error);
  });
}

async function cleDuNavigateur(): Promise<CryptoKey | null> {
  if (!globalThis.crypto?.subtle || typeof indexedDB === "undefined") return null;
  const base = await ouvrirBase();
  const lire = () =>
    new Promise<CryptoKey | undefined>((resoudre, rejeter) => {
      const r = base.transaction("cles").objectStore("cles").get("principale");
      r.onsuccess = () => resoudre(r.result as CryptoKey | undefined);
      r.onerror = () => rejeter(r.error);
    });
  const existante = await lire();
  if (existante) return existante;
  const nouvelle = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  await new Promise<void>((resoudre, rejeter) => {
    const t = base.transaction("cles", "readwrite");
    t.objectStore("cles").put(nouvelle, "principale");
    t.oncomplete = () => resoudre();
    t.onerror = () => rejeter(t.error);
  });
  return nouvelle;
}

function versBase64(octets: Uint8Array): string {
  let texte = "";
  for (const o of octets) texte += String.fromCharCode(o);
  return btoa(texte);
}

function depuisBase64(texte: string): Uint8Array {
  return Uint8Array.from(atob(texte), (c) => c.charCodeAt(0));
}

async function chiffrer(cle: CryptoKey, valeur: string): Promise<string> {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const chiffre = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv }, cle, new TextEncoder().encode(valeur)));
  const tout = new Uint8Array(iv.length + chiffre.length);
  tout.set(iv);
  tout.set(chiffre, iv.length);
  return PREFIXE + versBase64(tout);
}

async function dechiffrer(cle: CryptoKey, stocke: string): Promise<string> {
  const tout = depuisBase64(stocke.slice(PREFIXE.length));
  const clair = await crypto.subtle.decrypt({ name: "AES-GCM", iv: tout.slice(0, 12) }, cle, tout.slice(12));
  return new TextDecoder().decode(clair);
}

// --- Ouverture, lecture, écriture --------------------------------------------

/** Charge les secrets nommés. `session` : clés rangées dans le stockage de
 * l'onglet. Un secret encore en clair (version précédente) est chiffré et
 * remplacé. */
export async function ouvrirCoffre(cles: string[], session: string[] = []): Promise<void> {
  session.forEach((c) => clesSession.add(c));
  const toutes = [...cles, ...session];
  if (estNatif()) {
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
    // La session de l'onglet reste en mémoire et en stockage de session,
    // chiffrée par la clé du navigateur de la WebView si elle existe.
  }
  try {
    cleNavigateur = await cleDuNavigateur();
  } catch {
    cleNavigateur = null;
  }
  for (const cle of estNatif() ? session : toutes) {
    try {
      const stocke = zone(cle).getItem(cle);
      if (!stocke) continue;
      if (stocke.startsWith(PREFIXE)) {
        if (cleNavigateur) memoire.set(cle, await dechiffrer(cleNavigateur, stocke));
      } else {
        memoire.set(cle, stocke);
        if (cleNavigateur) zone(cle).setItem(cle, await chiffrer(cleNavigateur, stocke));
      }
    } catch {
      /* valeur illisible (clé perdue) : le secret sera à ressaisir */
      zone(cle).removeItem(cle);
    }
  }
  ouvert = true;
}

export function lireSecret(cle: string): string {
  if (ouvert && (memoire.has(cle) || coffreChiffre())) return memoire.get(cle) ?? "";
  try {
    const brut = zone(cle).getItem(cle) ?? "";
    return brut.startsWith(PREFIXE) ? "" : brut;
  } catch {
    return "";
  }
}

export function ecrireSecret(cle: string, valeur: string) {
  memoire.set(cle, valeur);
  if (estNatif() && !clesSession.has(cle)) {
    void Coffre.ecrire({ cle, valeur }).catch(() => undefined);
    return;
  }
  const cleChiffrement = cleNavigateur;
  if (cleChiffrement) {
    void chiffrer(cleChiffrement, valeur)
      .then((c) => zone(cle).setItem(cle, c))
      .catch(() => undefined);
    return;
  }
  try {
    zone(cle).setItem(cle, valeur);
  } catch {
    /* stockage indisponible : la saisie vaut pour la session en cours */
  }
}

export function effacerSecret(cle: string) {
  memoire.delete(cle);
  if (estNatif() && !clesSession.has(cle)) void Coffre.effacer({ cle }).catch(() => undefined);
  try {
    zone(cle).removeItem(cle);
  } catch {
    /* rien à effacer */
  }
}
