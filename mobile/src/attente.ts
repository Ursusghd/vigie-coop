// File d'attente du téléphone : ce qui n'a pas pu partir faute de réseau
// part tout seul dès que le réseau revient (retour signalé par le système,
// puis nouvel essai toutes les 20 secondes).
//
// Ne concerne que ce qui peut attendre sans risque :
//   - les actes du journal que seul le téléphone connaît (connexion,
//     impression…) ;
//   - les compléments d'un dossier membre saisis par le front officer, et sa
//     transmission à la conformité.
// Une disposition sur une alerte, elle, ne se met jamais en attente : elle
// engage l'institution et exige le serveur au moment où elle est prise.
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
  fonction: "vigie_tracer" | "vigie_enregistrer_dossier" | "vigie_transmettre_dossier";
  parametres: Record<string, unknown>;
  /** Ce que la personne verra si l'envoi est refusé. */
  libelle: string;
  le: string;
}

function lire(): EnAttente[] {
  try {
    return JSON.parse(localStorage.getItem(CLE) ?? "[]") as EnAttente[];
  } catch {
    return [];
  }
}

function ecrire(liste: EnAttente[]) {
  try {
    localStorage.setItem(CLE, JSON.stringify(liste));
  } catch {
    /* stockage plein ou indisponible : rien de plus à faire */
  }
}

export function mettreEnAttente(element: Omit<EnAttente, "le" | "identifiant">) {
  const session = sessionActive();
  if (!session?.identifiant) return;
  ecrire([...lire(), { ...element, identifiant: session.identifiant, le: new Date().toISOString() }]);
}

/** Nombre d'envois en attente pour le compte connecté. */
export function nombreEnAttente(): number {
  const id = sessionActive()?.identifiant;
  return id ? lire().filter((e) => e.identifiant === id).length : 0;
}

let envoiEnCours = false;

/** Envoie, dans l'ordre, ce qui attend pour le compte connecté. S'arrête au
 * premier échec de réseau ; un refus du serveur retire l'élément. */
export async function envoyerAttente(): Promise<{ envoyes: number; refus: string[] }> {
  const session = sessionActive();
  const bilan = { envoyes: 0, refus: [] as string[] };
  if (envoiEnCours || !session || session.mode !== "central" || !session.identifiant) return bilan;
  envoiEnCours = true;
  try {
    for (const element of lire().filter((e) => e.identifiant === session.identifiant)) {
      const parametres = { ...element.parametres };
      if (element.fonction === "vigie_tracer") {
        const le = new Date(element.le).toLocaleString("fr-FR");
        parametres.p_detail = `${parametres.p_detail ?? ""} [acte fait sur le téléphone le ${le}, transmis au retour du réseau]`.trim();
      }
      try {
        await appelerFonction(element.fonction, parametres);
        bilan.envoyes += 1;
      } catch (e) {
        if (e instanceof ErreurCentrale && (e.nature === "reseau" || e.nature === "session")) break;
        bilan.refus.push(`${element.libelle} : ${e instanceof Error ? e.message : "refusé"}`);
      }
      ecrire(lire().filter((x) => !(x.le === element.le && x.fonction === element.fonction && x.identifiant === element.identifiant)));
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
