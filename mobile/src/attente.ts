// File d'attente du téléphone : ce qui n'a pas pu partir faute de réseau
// part tout seul dès que le réseau revient (retour signalé par le système,
// puis nouvel essai toutes les 20 secondes).
//
// Ne concerne que ce qui peut attendre sans risque :
//   - les actes du journal que seul le téléphone connaît (connexion,
//     impression…) ;
//   - les compléments d'un dossier membre saisis par le front officer, et sa
//     transmission à la conformité.
// Depuis la finale, comme sur le poste : les dispositions sur une alerte
// (y compris à effet réel), la lecture d'une alerte et le renouvellement
// d'une pièce attendent aussi, avec leur heure réelle ; la base revérifie
// tout à l'envoi.
//
// La file est rangée sur le téléphone (localStorage) avec l'identifiant de
// son auteur ; elle ne part qu'avec une session de ce même compte, et la
// base revérifie tout (rôle, dossier encore modifiable, pièces complètes).

import { sessionActive } from "./auth";
import { appelerFonction, ErreurCentrale } from "./central";

const CLE = "vigiecoop.mobile.attente";
const INTERVALLE_MS = 20_000;

export interface EnAttente {
  identifiant: string;
  conflit?: boolean;
  fonction:
    | "vigie_saisir_dossier" | "vigie_tracer" | "vigie_enregistrer_dossier" | "vigie_transmettre_dossier"
    | "vigie_agir" | "vigie_ouvrir_alerte" | "vigie_renouveler_piece";
  parametres: Record<string, unknown>;
  /** Ce que la personne verra si l'envoi est refusé. */
  libelle: string;
  le: string;
}

// Stockage de la file : le stockage local du navigateur par défaut ; dans
// l'APK, main.ts branche le coffre chiffré (Keystore Android, coffre.ts) :
// la file contient des compléments de dossier (identité, adresse) et des
// motifs, qui ne doivent pas rester en clair sur un téléphone.
interface Stockage {
  getItem(cle: string): string | null;
  setItem(cle: string, valeur: string): void;
}
let stockage: Stockage = {
  getItem: (cle) => localStorage.getItem(cle),
  setItem: (cle, valeur) => localStorage.setItem(cle, valeur),
};

/** Clé de la file, pour l'ouverture du coffre au démarrage. */
export const CLE_ATTENTE = CLE;

export function utiliserStockage(nouveau: Stockage) {
  stockage = nouveau;
}

function lire(): EnAttente[] | null {
  try {
    const liste = JSON.parse(stockage.getItem(CLE) ?? "[]");
    return Array.isArray(liste) && liste.every(x => x && x.parametres && x.identifiant) ? liste : null;
  } catch {
    return null;
  }
}

function ecrire(liste: EnAttente[]): boolean {
  try {
    stockage.setItem(CLE, JSON.stringify(liste));
    return true;
  } catch {
    return false;
  }
}

export function conflitDossier(id: string) {
  const auteur = sessionActive()?.identifiant;
  return lire()?.find(x => x.conflit && x.identifiant === auteur && x.parametres.p_dossier === id);
}

export function retirerConflit(id: string) {
  const auteur = sessionActive()?.identifiant;
  const liste = lire();
  return liste && ecrire(liste.filter(x => !(x.conflit && x.identifiant === auteur && x.parametres.p_dossier === id)));
}

type Acte = Omit<EnAttente, "le" | "identifiant">;

// Une seule écriture pour le couple saisie/transmission, même en cas de quota atteint.
export function mettreEnAttente(element: Acte, suite?: Acte, auteur?: string): boolean {
  const session = sessionActive();
  const identifiant = session?.identifiant;
  const liste = lire();
  if (!liste || session?.mode !== "central" || !identifiant || (auteur && auteur !== identifiant)) return false;
  const le = new Date().toISOString();
  const actes = suite ? [element, suite] : [element];
  return ecrire([...liste, ...actes.map(a => ({ ...a, identifiant, le }))]);
}

export function dossierEnAttente(id: string): boolean {
  const auteur = sessionActive()?.identifiant;
  return (lire() ?? []).some(x => x.identifiant === auteur && x.parametres.p_dossier === id);
}

/** Nombre d'envois en attente pour le compte connecté. */
export function nombreEnAttente(): number {
  const id = sessionActive()?.identifiant;
  return id ? (lire() ?? []).filter((e) => e.identifiant === id).length : 0;
}

let envoiEnCours = false;

/** Envoie, dans l'ordre, ce qui attend pour le compte connecté. S'arrête au
 * premier échec de réseau. Les saisies versionnées refusées restent isolées. */
export async function envoyerAttente(): Promise<{ envoyes: number; refus: string[] }> {
  const session = sessionActive();
  const bilan = { envoyes: 0, refus: [] as string[] };
  if (envoiEnCours || !session || session.mode !== "central" || !session.identifiant) return bilan;
  envoiEnCours = true;
  try {
    const auteur = session.identifiant;
    // Relire la file à chaque tour pour ne jamais effacer un ajout concurrent.
    while (true) {
      const active = sessionActive();
      if (active?.mode !== "central" || active.identifiant !== auteur) break;
      const element = lire()?.find(x => !x.conflit && x.identifiant === auteur);
      if (!element) break;
      const parametres = { ...element.parametres };
      if (element.fonction === "vigie_tracer") {
        const le = new Date(element.le).toLocaleString("fr-FR");
        parametres.p_detail = `${parametres.p_detail ?? ""} [acte fait sur le téléphone le ${le}, transmis au retour du réseau]`.trim();
      }
      let isoler = false;
      let retirerSuite = false;
      try {
        await appelerFonction(element.fonction, parametres);
        bilan.envoyes += 1;
      } catch (e) {
        // Seul un refus métier explicite est définitif.
        if (!(e instanceof ErreurCentrale) || e.nature !== "refus") break;
        bilan.refus.push(`${element.libelle} : ${e.message}`);
        isoler = element.fonction === "vigie_saisir_dossier";
        retirerSuite = element.fonction === "vigie_enregistrer_dossier";
      }
      const reste = lire();
      if (!reste) break;
      const i = reste.findIndex(x => !x.conflit && x.identifiant === auteur);
      if (i < 0 || JSON.stringify(reste[i]) !== JSON.stringify(element)) break;
      if (isoler) reste[i].conflit = true;
      else reste.splice(i, 1);
      if (retirerSuite) {
        const j = reste.findIndex(x => x.identifiant === auteur && x.parametres.p_dossier === parametres.p_dossier);
        if (j >= 0 && reste[j].fonction === "vigie_transmettre_dossier") {
          bilan.refus.push(`${reste[j].libelle} : transmission annulée car la saisie a été refusée.`);
          reste.splice(j, 1);
        }
      }
      if (!ecrire(reste)) {
        bilan.refus.push("File locale non mise à jour. Vérifiez les actes sur le serveur.");
        break;
      }
    }
  } finally {
    envoiEnCours = false;
  }
  return bilan;
}

let minuterie: ReturnType<typeof setInterval> | null = null;

/** Lancé à l'ouverture d'une session centrale. `surEnvoi` est rappelé
 * quand quelque chose est parti (ou a été refusé), pour prévenir la personne. */
export function demarrerEnvoiAutomatique(surEnvoi: (bilan: { envoyes: number; refus: string[] }) => void) {
  arreterEnvoiAutomatique();
  const essayer = () => {
    if (!nombreEnAttente()) return;
    void envoyerAttente().then((b) => {
      if (b.envoyes || b.refus.length) surEnvoi(b);
    });
  };
  window.addEventListener("online", essayer);
  minuterie = setInterval(essayer, INTERVALLE_MS);
  essayer();
  arret = () => window.removeEventListener("online", essayer);
}

let arret: (() => void) | null = null;

export function arreterEnvoiAutomatique() {
  if (minuterie !== null) clearInterval(minuterie);
  minuterie = null;
  arret?.();
  arret = null;
}
