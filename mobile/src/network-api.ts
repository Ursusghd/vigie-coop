import { suivi } from "./connectivite";
// Connexion à l'API du poste de conformité (voir
// desktop/src-tauri/src/api.rs). Le mobile fonctionne entièrement sans elle
// (mode dégradé sur ses données locales), mais dès que les deux appareils
// peuvent se joindre, cette connexion tourne en continu (pas une seule
// tentative au démarrage) pour approcher le « tant qu'il est connecté »
// attendu d'un agent qui peut être hors du Wi-Fi de l'agence.
//
// Volontairement limitée aux alertes de SANCTIONS (voir api.rs pour
// pourquoi) : aucune alerte de profilage ni de règle locale ne transite ici.
//
// Joindre le poste « de n'importe où » suppose que son adresse soit
// réellement atteignable depuis là où se trouve le téléphone : sur le
// Wi-Fi de l'agence, l'adresse locale du poste suffit ; en dehors, il faut
// que l'institution ait choisi un moyen d'exposer ce port (tunnel, VPN,
// redirection de port avec TLS) et que l'agent y renseigne l'adresse
// correspondante. Ce fichier ne fait aucune hypothèse là-dessus : il essaie
// l'adresse enregistrée, où qu'elle mène.

import { alertes } from "./data";
import { ecrireSecret, lireSecret } from "./coffre";

const DELAI_TENTATIVE_MS = 4000;
const INTERVALLE_SYNCHRONISATION_MS = 20_000;
/** Délai réglementaire de traitement d'une correspondance de sanction
 * (Instruction 001-03-2025, art. 6 al. 3 : « sans délai », défini à 24 h). */
const DELAI_TRAITEMENT_SANCTION_MINUTES = 24 * 60;

/** Adresse du poste de conformité, et jeton d'appairage. Le jeton n'est pas
 * affiché : au démarrage, le desktop journalise seulement le chemin du
 * fichier api-token.txt (dans son répertoire de données) qui le contient
 * (voir desktop/src-tauri/src/api.rs). Sans le jeton,
 * le poste refuse la requête : ce n'est pas une option, c'est ce qui
 * empêche quiconque atteint ce port de lire des correspondances de
 * sanctions. Réglables depuis la file d'attente (bouton « Poste de
 * conformité »). */
const CLE_ADRESSE = "vigiecoop.mobile.adresse_poste";
const CLE_JETON = "vigiecoop.mobile.jeton_poste";

export function adressePosteEnregistree(): string {
  try {
    return localStorage.getItem(CLE_ADRESSE) ?? "";
  } catch {
    return "";
  }
}

export function enregistrerAdressePoste(adresse: string) {
  try {
    localStorage.setItem(CLE_ADRESSE, adresse.trim());
  } catch {
    /* stockage indisponible : la saisie reste valable pour la session en cours */
  }
}

/** Clé du jeton dans le coffre (Keystore Android dans l'APK, voir coffre.ts). */
export const CLE_JETON_POSTE = CLE_JETON;

export function jetonPosteEnregistre(): string {
  return lireSecret(CLE_JETON);
}

export function enregistrerJetonPoste(jeton: string) {
  ecrireSecret(CLE_JETON, jeton.trim());
}

interface SanctionApi {
  id: string;
  clientIdentityId: string;
  clientNomComplet: string;
  typeListe: "sanction" | "ppe";
  source: string;
  motif: string;
  detecteLe: string;
}

/** Lit un horodatage du poste. SQLite (CURRENT_TIMESTAMP) écrit
 * « AAAA-MM-JJ HH:MM:SS » en UTC, sans fuseau ; or `new Date()` lit une
 * date-heure sans fuseau comme une heure LOCALE, ce qui décalerait
 * l'échéance de 24 h du décalage horaire du téléphone. Sans fuseau
 * explicite, on ajoute donc « Z » ; un horodatage qui en porte déjà un
 * (Z ou ±HH:MM) est lu tel quel. */
function dateUtcDuPoste(horodatage: string): Date {
  const iso = horodatage.trim().replace(" ", "T");
  const avecFuseau = /(Z|[+-]\d{2}:?\d{2})$/i.test(iso);
  return new Date(avecFuseau ? iso : `${iso}Z`);
}

function minutesDepuis(horodatage: string): number {
  const date = dateUtcDuPoste(horodatage);
  if (Number.isNaN(date.getTime())) return 0;
  return Math.max(0, Math.round((Date.now() - date.getTime()) / 60000));
}

/** Va chercher les alertes de sanctions du poste de conformité et les
 * ajoute à la file locale (sans dupliquer celles déjà connues). N'échoue
 * jamais bruyamment : une erreur réseau laisse simplement la file telle
 * qu'elle était. */
export async function synchroniserAvecLePoste(adresseBase?: string): Promise<{ ajoutees: number } | null> {
  const base = (adresseBase ?? adressePosteEnregistree()).trim();
  const jeton = jetonPosteEnregistre();
  if (!base || !jeton) return null;

  const signaler = suivi("demo");
  const controleur = new AbortController();
  const delai = setTimeout(() => controleur.abort(), DELAI_TENTATIVE_MS);
  try {
    const reponse = await fetch(`${base.replace(/\/$/, "")}/api/sanctions`, {
      signal: controleur.signal,
      headers: { "x-vigie-token": jeton },
    });
    if (!reponse.ok) { signaler(false); return null; }
    const sanctions = (await reponse.json()) as SanctionApi[];

    const connues = new Set(alertes.map((a) => a.id));
    let ajoutees = 0;

    for (const s of sanctions) {
      if (connues.has(s.id)) continue;
      const ecoule = minutesDepuis(s.detecteLe);
      alertes.push({
        id: s.id,
        gravite: "critique",
        categorie: "sanctions",
        echeanceMinutes: Math.max(0, DELAI_TRAITEMENT_SANCTION_MINUTES - ecoule),
        recueIlYaMinutes: ecoule,
        client: s.clientNomComplet,
        comptes: "",
        motifs: [s.motif],
        montant: 0,
        fondement: `Correspondance ${s.typeListe === "sanction" ? "sanctions" : "PPE"} : ${s.source}`,
        luePar: null,
        priseEnChargePar: null,
        actionsPrises: [],
      });
      ajoutees += 1;
    }

    signaler(true, true);
    return { ajoutees };
  } catch {
    signaler(false);
    // Hors ligne, poste injoignable, adresse ou jeton faux : le mode
    // dégradé reprend la main sans que l'agent ait à s'en préoccuper.
    return null;
  } finally {
    clearTimeout(delai);
  }
}

let intervalleSynchronisation: ReturnType<typeof setInterval> | null = null;

/** Lance une synchronisation immédiate puis répétée tant que l'écran
 * appelant reste affiché. `onResultat` est rappelé après chaque tentative,
 * réussie ou non, pour que l'écran mette à jour son statut (« en direct »
 * ou « local ») sans jamais le deviner. */
export function demarrerSynchronisationContinue(onResultat: (enDirect: boolean) => void) {
  arreterSynchronisationContinue();
  const tenter = () => {
    void synchroniserAvecLePoste().then((resultat) => onResultat(resultat !== null));
  };
  tenter();
  intervalleSynchronisation = setInterval(tenter, INTERVALLE_SYNCHRONISATION_MS);
}

/** À appeler en quittant l'écran qui a démarré la synchronisation continue
 * (dossier ouvert, déconnexion) : un intervalle non arrêté continuerait à
 * interroger le poste depuis un écran qui n'en a plus l'usage. */
export function arreterSynchronisationContinue() {
  if (intervalleSynchronisation !== null) {
    clearInterval(intervalleSynchronisation);
    intervalleSynchronisation = null;
  }
}
