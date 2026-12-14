// Téléphone sans réseau, comme le poste (docs/superpowers/specs/
// 2026-12-13-hors-ligne-design.md) :
//   - copies : dernière réponse de chaque lecture de la base centrale
//     (alertes, dossiers, pièces, fiches client, graphes), servie sans
//     réseau avec sa date ;
//   - identités : de quoi reconnaître un agent sans réseau (empreinte
//     PBKDF2 du mot de passe, profil, jeton de renouvellement), gardé après
//     chaque connexion complète avec code. Connexion sans réseau autorisée
//     si cette connexion complète date de moins de 7 jours.
// Tout est rangé dans le coffre (coffre.ts) : chiffré par le Keystore dans
// l'APK, par WebCrypto dans un navigateur en HTTPS.

import { ecrireSecret, lireSecret } from "./coffre";

export const CLE_COPIES = "vigiecoop.mobile.copies";
export const CLE_IDENTITES = "vigiecoop.mobile.identites";
const JOURS_CONNEXION_HORS_LIGNE = 7;
const ITERATIONS = 150_000;

interface Copie {
  v: unknown;
  le: string;
}

let derniereCopie: string | null = null;

/** Heure (ISO) de la copie servie en dernier, ou null si la dernière lecture
 * est venue du serveur. */
export function copieServie(): string | null {
  return derniereCopie;
}

/** « copie du 13/12 à 22h40 » */
export function libelleCopie(iso: string): string {
  const d = new Date(iso);
  const jour = d.toLocaleDateString("fr-FR", { day: "2-digit", month: "2-digit" });
  return `copie du ${jour} à ${String(d.getHours()).padStart(2, "0")}h${String(d.getMinutes()).padStart(2, "0")}`;
}

function lireTable<T>(cle: string): Record<string, T> {
  try {
    return JSON.parse(lireSecret(cle) || "{}") as Record<string, T>;
  } catch {
    return {};
  }
}

export function garderCopie(cle: string, valeur: unknown) {
  const table = lireTable<Copie>(CLE_COPIES);
  table[cle] = { v: valeur, le: new Date().toISOString() };
  ecrireSecret(CLE_COPIES, JSON.stringify(table));
  derniereCopie = null;
}

export function copie<T>(cle: string): T | undefined {
  const c = lireTable<Copie>(CLE_COPIES)[cle];
  if (!c) return undefined;
  derniereCopie = c.le;
  return c.v as T;
}

/** Corrige une copie sans changer sa date : l'écran montre tout de suite un
 * acte mis en file. */
export function modifierCopie<T>(cle: string, f: (valeur: T) => void) {
  const table = lireTable<Copie>(CLE_COPIES);
  if (!table[cle]) return;
  f(table[cle].v as T);
  ecrireSecret(CLE_COPIES, JSON.stringify(table));
}

// --- Identités hors ligne ------------------------------------------------------

export interface IdentiteHorsLigne {
  identifiant: string;
  email: string;
  sel: string;
  empreinte: string;
  profil: { nom: string; role: string; agence: string };
  rafraichissement?: string;
  codeValideLe: string;
}

function versBase64(octets: Uint8Array): string {
  let texte = "";
  for (const o of octets) texte += String.fromCharCode(o);
  return btoa(texte);
}

async function deriver(motDePasse: string, sel: Uint8Array): Promise<string | null> {
  if (!globalThis.crypto?.subtle) return null;
  const base = await crypto.subtle.importKey("raw", new TextEncoder().encode(motDePasse), "PBKDF2", false, ["deriveBits"]);
  const bits = await crypto.subtle.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt: sel, iterations: ITERATIONS }, base, 256);
  return versBase64(new Uint8Array(bits));
}

/** Empreinte du mot de passe, calculée à l'étape mot de passe et gardée
 * seulement si le code à 6 chiffres est validé ensuite. */
export async function preparerEmpreinte(motDePasse: string): Promise<{ sel: string; empreinte: string } | null> {
  try {
    const sel = crypto.getRandomValues(new Uint8Array(16));
    const empreinte = await deriver(motDePasse, sel);
    return empreinte ? { sel: versBase64(sel), empreinte } : null;
  } catch {
    return null;
  }
}

export function garderIdentite(identite: IdentiteHorsLigne) {
  const table = lireTable<IdentiteHorsLigne>(CLE_IDENTITES);
  table[identite.identifiant] = identite;
  ecrireSecret(CLE_IDENTITES, JSON.stringify(table));
}

/** Après un changement de mot de passe : la connexion sans réseau
 * reconnaît le nouveau. */
export function majEmpreinte(identifiant: string | undefined, e: { sel: string; empreinte: string } | null) {
  if (!identifiant || !e) return;
  const table = lireTable<IdentiteHorsLigne>(CLE_IDENTITES);
  if (!table[identifiant]) return;
  table[identifiant].sel = e.sel;
  table[identifiant].empreinte = e.empreinte;
  ecrireSecret(CLE_IDENTITES, JSON.stringify(table));
}

export function majRafraichissement(identifiant: string | undefined, rafraichissement: string | undefined) {
  if (!identifiant) return;
  const table = lireTable<IdentiteHorsLigne>(CLE_IDENTITES);
  if (!table[identifiant]) return;
  table[identifiant].rafraichissement = rafraichissement;
  ecrireSecret(CLE_IDENTITES, JSON.stringify(table));
}

/** Vérifie le mot de passe sans réseau. Renvoie l'identité, ou lève une
 * erreur au message clair. */
export async function verifierHorsLigne(identifiant: string, motDePasse: string): Promise<IdentiteHorsLigne> {
  const id = lireTable<IdentiteHorsLigne>(CLE_IDENTITES)[identifiant.trim().toLowerCase()];
  if (!id) {
    throw new Error("Connexion impossible sans réseau : première connexion sur ce téléphone.");
  }
  const sel = Uint8Array.from(atob(id.sel), (c) => c.charCodeAt(0));
  if ((await deriver(motDePasse, sel)) !== id.empreinte) {
    throw new Error("Identifiant ou mot de passe incorrect.");
  }
  const age = Date.now() - new Date(id.codeValideLe).getTime();
  if (!(age < JOURS_CONNEXION_HORS_LIGNE * 24 * 3600 * 1000)) {
    throw new Error("Connexion impossible sans réseau : dernière connexion avec code il y a plus de 7 jours.");
  }
  return id;
}
