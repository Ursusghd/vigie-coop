import { invoke } from "@tauri-apps/api/core";

// Authentification déléguée au backend Rust (src-tauri/src/auth.rs, S03) :
// comptes et empreintes de mot de passe en base, session tenue par Rust.
// Le frontend ne garde qu'une copie de la session pour l'affichage ; il ne
// l'envoie jamais aux commandes, qui lisent l'agent connecté côté Rust.

export type Role = "front" | "conformite" | "superadmin";

export interface Session {
  identifiant: string;
  nom: string;
  role: Role;
  /** Rattachement du compte (A05), porté par chaque ligne du journal. */
  reseau: string;
  coopec: string;
  agence: string;
  /** Compte de la base centrale : écrans communs avec les téléphones. */
  centrale: boolean;
  /** Message à montrer une fois après la connexion. */
  avertissement?: string;
  /** Mot de passe hors des règles : à changer avant d'utiliser le poste. */
  changerMotDePasse?: boolean;
}

/** 8 caractères au moins, une majuscule, une minuscule, un chiffre, un caractère spécial. */
export const REGLE_MOT_DE_PASSE =
  "Au moins 8 caractères, dont une majuscule, une minuscule, un chiffre et un caractère spécial.";

export function motDePasseConforme(m: string): boolean {
  return [...m].length >= 8 && /\p{Lu}/u.test(m) && /\p{Ll}/u.test(m) && /[0-9]/.test(m) && /[^\p{L}\p{N}]/u.test(m);
}

export async function changerMotDePasse(nouveau: string): Promise<void> {
  await invoke("central_changer_mot_de_passe", { nouveau });
}

export interface Rattachement {
  reseau: string;
  coopec: string;
  agence: string;
}

const CLE_SESSION = "vigiecoop.session";

function memoriser(session: Session | null) {
  if (session) sessionStorage.setItem(CLE_SESSION, JSON.stringify(session));
  else sessionStorage.removeItem(CLE_SESSION);
}

/** Rejette avec le message de Rust (identifiants incorrects, trop de
 * tentatives...) si la connexion est refusée. */
export async function seConnecter(identifiant: string, motDePasse: string): Promise<Session> {
  const session = await invoke<Session>("se_connecter", { identifiant, motDePasse });
  memoriser(session);
  return session;
}

/** Copie d'affichage de la session, tenue à jour par `synchroniserSession`. */
export function sessionActive(): Session | null {
  try {
    const brut = sessionStorage.getItem(CLE_SESSION);
    return brut ? (JSON.parse(brut) as Session) : null;
  } catch {
    return null;
  }
}

/** Au démarrage, la session qui fait foi est celle de Rust, pas le stockage
 * du navigateur. */
export async function synchroniserSession(): Promise<Session | null> {
  const session = await invoke<Session | null>("session_courante").catch(() => null);
  memoriser(session);
  return session;
}

export async function seDeconnecter() {
  memoriser(null);
  await invoke("se_deconnecter").catch(() => undefined);
}

export async function verrouillerSession() {
  await invoke("verrouiller_session").catch(() => undefined);
}

export function deverrouillerSession(motDePasse: string): Promise<Session> {
  return invoke<Session>("deverrouiller_session", { motDePasse });
}

export function comptesExistent(): Promise<boolean> {
  return invoke<boolean>("comptes_existent");
}

/** Installation sans données de démo : crée le premier administrateur local. */
export async function creerPremierCompte(
  identifiant: string,
  nom: string,
  rattachement: Rattachement,
  motDePasse: string,
): Promise<Session> {
  const session = await invoke<Session>("creer_premier_compte", { identifiant, nom, ...rattachement, motDePasse });
  memoriser(session);
  return session;
}

// --- Comptes de la base centrale, double authentification -------------------
// Le mot de passe puis le code à 6 chiffres sont vérifiés par la base
// centrale, via Rust (src-tauri/src/central.rs) ; les jetons du serveur ne
// quittent jamais le processus Rust.

export interface EtapeCode {
  /** Premier passage : second facteur à enregistrer (QR code). */
  nouveau: boolean;
  qrCode: string | null;
  cle: string | null;
}

export function connexionCentraleDisponible(): Promise<boolean> {
  return invoke<boolean>("connexion_centrale_disponible").catch(() => false);
}

/** Étape mot de passe. En ligne : le code à 6 chiffres est attendu
 * (`etape`). Sans réseau, ou pour un compte local du poste : la session est
 * déjà ouverte (`session`). */
export async function seConnecterCentral(
  identifiant: string,
  motDePasse: string,
): Promise<{ etape: EtapeCode | null; session: Session | null }> {
  const resultat = await invoke<{ etape: EtapeCode | null; session: Session | null }>("se_connecter_central", { identifiant, motDePasse });
  if (resultat.session) memoriser(resultat.session);
  return resultat;
}

export async function validerCodeCentral(code: string): Promise<Session> {
  const session = await invoke<Session>("valider_code_central", { code });
  memoriser(session);
  return session;
}

export function abandonnerConnexionCentrale() {
  void invoke("abandonner_connexion_centrale").catch(() => undefined);
}
