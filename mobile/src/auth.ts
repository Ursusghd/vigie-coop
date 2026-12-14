// Sessions mobiles ouvertes uniquement par un compte de la base centrale.

import { effacerSecret, ecrireSecret, lireSecret } from "./coffre";

const CLE = "vigiecoop.mobile.session";
/** Clé de la session, ouverte dans le coffre au démarrage (main.ts). */
export const CLE_SESSION = CLE;

export type Role = "front" | "conformite" | "superadmin";

export interface Session {
  nom: string;
  role: Role;
  agence: string;
  /** Mode central uniquement. */
  identifiant?: string;
  email?: string;
  jeton?: string;
  rafraichissement?: string;
  /** Instant d'expiration du jeton, en millisecondes depuis l'époque. */
  expire?: number;
  /** Message à montrer une fois après la connexion. */
  avertissement?: string;
}

/** Enregistre la session pour la durée de vie de l'onglet ou de
 * l'application : elle disparaît à la fermeture. */
export function ouvrirSession(session: Session): Session {
  // Chiffrée (coffre.ts) : elle porte les jetons d'accès à la base centrale.
  ecrireSecret(CLE, JSON.stringify(session));
  return session;
}

export function sessionActive(): Session | null {
  try {
    const brut = lireSecret(CLE);
    if (!brut) return null;
    const s = JSON.parse(brut) as Partial<Session>;
    if (!s.nom || !s.identifiant) {
      effacerSecret(CLE);
      return null;
    }
    return s as Session;
  } catch {
    return null;
  }
}

export function seDeconnecter() {
  effacerSecret(CLE);
}
