// Sessions de l'application mobile. Deux modes :
//
//   - « central » : chaque personne a son compte dans la base centrale
//     (identifiant + mot de passe vérifiés par le serveur), avec son rôle
//     (front officer ou agent de conformité). Voir central.ts et central/.
//   - « demo » : hors base centrale, un compte de démonstration unique
//     (l'agent de conformité), mot de passe « demo », données locales.
//
// Dans les deux modes, une ré-authentification est exigée pour ouvrir une
// alerte et pour toute disposition à effet réel, parce que l'écran d'un
// téléphone est exposé et qu'une disposition engage l'institution.

const COMPTE = { motDePasse: "demo", nom: "KOSSOU A." };

import { effacerSecret, ecrireSecret, lireSecret } from "./coffre";

const CLE = "vigiecoop.mobile.session";
/** Clé de la session, ouverte dans le coffre au démarrage (main.ts). */
export const CLE_SESSION = CLE;

export type Role = "front" | "conformite" | "superadmin";

export interface Session {
  nom: string;
  role: Role;
  mode: "demo" | "central";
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

/** Connexion de démonstration : le mot de passe a déjà été vérifié par
 * l'écran de connexion (verifierCode). */
export function seConnecterDemo(): Session {
  return ouvrirSession({ nom: COMPTE.nom, role: "conformite", mode: "demo", agence: "Agence Dantokpa" });
}

export function sessionActive(): Session | null {
  try {
    const brut = lireSecret(CLE);
    if (!brut) return null;
    const s = JSON.parse(brut) as Partial<Session>;
    if (!s.nom) return null;
    // Une session enregistrée par une version antérieure n'a ni rôle ni mode.
    return { role: "conformite", mode: "demo", agence: "Agence Dantokpa", ...s } as Session;
  } catch {
    return null;
  }
}

export function seDeconnecter() {
  effacerSecret(CLE);
}

/** Vérifie le code de démonstration sans ouvrir de session. */
export function verifierCode(code: string): boolean {
  // Les claviers de téléphone ajoutent volontiers une majuscule initiale ou
  // une espace finale : pour ce mot de passe de démonstration, on les tolère
  // plutôt que d'afficher « incorrect » à quelqu'un qui a tapé le bon mot.
  return code.trim().toLowerCase() === COMPTE.motDePasse;
}
