// Authentification de démonstration, alignée sur le poste de travail.
// Le mobile distingue deux niveaux :
//   - la connexion, qui ouvre la file d'attente ;
//   - la ré-authentification, exigée pour ouvrir une alerte et pour toute
//     disposition à effet réel, parce que l'écran d'un téléphone est exposé et
//     qu'une disposition engage l'institution.

const COMPTE = { identifiant: "conformite.dantokpa", motDePasse: "demo", nom: "KOSSOU A." };

const CLE = "vigiecoop.mobile.session";

export interface Session {
  nom: string;
}

export function seConnecter(identifiant: string, motDePasse: string): Session | null {
  if (identifiant.trim().toLowerCase() !== COMPTE.identifiant || motDePasse !== COMPTE.motDePasse) {
    return null;
  }
  const session = { nom: COMPTE.nom };
  sessionStorage.setItem(CLE, JSON.stringify(session));
  return session;
}

/** Connexion sans écran de saisie, pour les démonstrations : l'identifiant
 * et le mot de passe restent ceux du compte de démonstration ci-dessus, ils
 * ne sont simplement plus demandés à l'écran. La ré-authentification par
 * code reste active avant l'ouverture d'une alerte et pour toute
 * disposition à effet réel : elle seule protège l'écran exposé. */
export function seConnecterDemo(): Session {
  const session = { nom: COMPTE.nom };
  sessionStorage.setItem(CLE, JSON.stringify(session));
  return session;
}

export function sessionActive(): Session | null {
  try {
    const brut = sessionStorage.getItem(CLE);
    return brut ? (JSON.parse(brut) as Session) : null;
  } catch {
    return null;
  }
}

export function seDeconnecter() {
  sessionStorage.removeItem(CLE);
}

/** Vérifie le code sans ouvrir de session : sert aux ré-authentifications. */
export function verifierCode(code: string): boolean {
  // Les claviers de téléphone ajoutent volontiers une majuscule initiale ou
  // une espace finale : pour ce mot de passe de démonstration, on les tolère
  // plutôt que d'afficher « incorrect » à quelqu'un qui a tapé le bon mot.
  return code.trim().toLowerCase() === COMPTE.motDePasse;
}
