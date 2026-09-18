// Authentification minimale pour la démo : deux comptes fixes, un par rôle.
// À remplacer par une vérification contre la base locale une fois le backend branché.

export type Role = "front" | "conformite";

export interface Session {
  nom: string;
  role: Role;
}

const COMPTES: Record<string, { motDePasse: string; nom: string; role: Role }> = {
  "front.dantokpa": { motDePasse: "demo", nom: "AHOUANSOU Rachidatou", role: "front" },
  "conformite.dantokpa": { motDePasse: "demo", nom: "KOSSOU A.", role: "conformite" },
};

const CLE_SESSION = "vigiecoop.session";

export function seConnecter(identifiant: string, motDePasse: string): Session | null {
  const compte = COMPTES[identifiant.trim().toLowerCase()];
  if (!compte || compte.motDePasse !== motDePasse) return null;

  const session: Session = { nom: compte.nom, role: compte.role };
  sessionStorage.setItem(CLE_SESSION, JSON.stringify(session));
  return session;
}

export function sessionActive(): Session | null {
  try {
    const brut = sessionStorage.getItem(CLE_SESSION);
    return brut ? (JSON.parse(brut) as Session) : null;
  } catch {
    return null;
  }
}

export function seDeconnecter() {
  sessionStorage.removeItem(CLE_SESSION);
}
