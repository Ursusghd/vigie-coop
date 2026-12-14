import { mettreEnAttente } from "./attente";
import { copie, garderCopie, garderIdentite, majEmpreinte, majRafraichissement, modifierCopie, preparerEmpreinte, verifierHorsLigne } from "./horsligne";
import { suivi } from "./connectivite";
// Liaison avec la base centrale (Supabase : authentification + API REST sur
// PostgreSQL). Schéma et règles d'accès : dossier central/ du dépôt.
//
// L'application n'embarque QUE l'adresse du projet et sa clé publique, faite
// pour être distribuée. Jamais le mot de passe de la base ni une clé
// d'administration : un APK se décompile. La clé publique seule ne donne
// accès à rien ; c'est le compte de la personne connectée qui ouvre, côté
// serveur, les lignes que son rôle a le droit de voir, et chaque écriture
// passe par une fonction du serveur qui revérifie ce rôle et journalise.
//
// Aucune bibliothèque : quelques appels fetch suffisent, et l'application
// doit rester légère. Rien de ce qui vient de la base n'est conservé sur le
// téléphone (ni cache, ni stockage) : sans réseau, le mode central affiche
// qu'il est injoignable plutôt que des données périmées.

import { ouvrirSession, sessionActive, type Role, type Session } from "./auth";
import type { Action, Alerte, CodeAction } from "./data";

const DOMAINE_IDENTIFIANT = "vigiecoop.test";
const DELAI_MS = 12_000;

export interface ConfigCentrale {
  url: string;
  cle: string;
}

/** Configuration intégrée à la construction de l'application. */
export function configCentrale(): ConfigCentrale | null {
  const url = ((import.meta.env.VITE_CENTRAL_URL as string | undefined) || "").trim().replace(/\/+$/, "");
  const cle = ((import.meta.env.VITE_CENTRAL_CLE as string | undefined) || "").trim();
  return url && cle ? { url, cle } : null;
}

/** `reseau` : serveur injoignable. `session` : il faut se reconnecter.
 * `refus` : le serveur a répondu non (droits, règle métier, saisie). */
export class ErreurCentrale extends Error {
  constructor(
    message: string,
    public nature: "reseau" | "session" | "refus" | "config"
  ) {
    super(message);
  }
}

interface Reponse {
  ok: boolean;
  statut: number;
  corps: unknown;
}

async function appel(chemin: string, options: { methode?: string; corps?: unknown; jeton?: string } = {}): Promise<Reponse> {
  const config = configCentrale();
  if (!config) throw new ErreurCentrale("Connexion indisponible. Contactez l'administrateur.", "config");

  const signaler = suivi();
  const controleur = new AbortController();
  const delai = setTimeout(() => controleur.abort(), DELAI_MS);
  try {
    const reponse = await fetch(config.url + chemin, {
      method: options.methode ?? "GET",
      signal: controleur.signal,
      headers: {
        apikey: config.cle,
        Authorization: `Bearer ${options.jeton ?? config.cle}`,
        ...(options.corps !== undefined ? { "Content-Type": "application/json" } : {}),
      },
      body: options.corps !== undefined ? JSON.stringify(options.corps) : undefined,
    });
    const texte = await reponse.text();
    let corps: unknown = null;
    try {
      corps = texte ? JSON.parse(texte) : null;
    } catch {
      corps = texte;
    }
    signaler(reponse.status < 500, reponse.ok && chemin.startsWith("/rest/v1/") && !chemin.includes("session_valide"));
    return { ok: reponse.ok, statut: reponse.status, corps };
  } catch {
    signaler(false);
    throw new ErreurCentrale("Connexion indisponible. Vérifiez le réseau du téléphone.", "reseau");
  } finally {
    clearTimeout(delai);
  }
}

function messageDuServeur(corps: unknown, defaut: string): string {
  if (corps && typeof corps === "object") {
    const c = corps as Record<string, unknown>;
    const m = c.message ?? c.msg ?? c.error_description;
    if (typeof m === "string" && /SESSION_REMPLACEE/i.test(m)) return "SESSION_REMPLACEE";
  }
  return defaut;
}

// --- Authentification ----------------------------------------------------------

function emailDe(identifiant: string): string {
  const i = identifiant.trim().toLowerCase();
  return i.includes("@") ? i : `${i}@${DOMAINE_IDENTIFIANT}`;
}

interface Jetons {
  access_token: string;
  refresh_token: string;
  expires_in: number;
}

async function demanderJetons(email: string, motDePasse: string): Promise<Jetons | null> {
  const r = await appel("/auth/v1/token?grant_type=password", {
    methode: "POST",
    corps: { email, password: motDePasse },
  });
  if (r.ok) return r.corps as Jetons;
  // 400 : identifiant ou mot de passe faux. Tout autre refus (clé publique
  // invalide, projet en pause…) est un problème de réglage, pas de saisie.
  if (r.statut === 400) return null;
  throw new ErreurCentrale(messageDuServeur(r.corps, "Connexion refusée. Vérifiez votre accès ou contactez l'administrateur."), "config");
}

interface LigneProfil {
  identifiant: string;
  nom: string;
  role: Role;
  agence: string;
  actif: boolean;
}

interface Facteur {
  id: string;
  factor_type: string;
  status: "verified" | "unverified";
}

/** Connexion à mi-parcours : le mot de passe est validé, le code à 6 chiffres
 * pas encore. Ces jetons ne donnent accès qu'au profil (niveau « aal1 ») :
 * le serveur refuse les alertes, les dossiers et toute action tant que le
 * second facteur n'a pas été validé. Gardée en mémoire seulement. */
export interface ConnexionEnCours {
  email: string;
  jeton: string;
  /** Empreinte du mot de passe, gardée sur le téléphone seulement si le code
   * à 6 chiffres est validé (connexion sans réseau, horsligne.ts). */
  empreinte?: { sel: string; empreinte: string } | null;
  facteurId: string;
  /** Premier passage : le second facteur vient d'être créé et doit être
   * enregistré dans l'application d'authentification. */
  nouveau: boolean;
  /** Premier passage seulement : QR code (image SVG) et clé à saisir à la
   * main si le scan n'est pas possible. */
  qrCode?: string;
  cle?: string;
}

/** 8 caractères au moins, une majuscule, une minuscule, un chiffre, un caractère spécial. */
export const REGLE_MOT_DE_PASSE =
  "Au moins 8 caractères, dont une majuscule, une minuscule, un chiffre et un caractère spécial.";

export function motDePasseConforme(m: string): boolean {
  return [...m].length >= 8 && /\p{Lu}/u.test(m) && /\p{Ll}/u.test(m) && /[0-9]/.test(m) && /[^\p{L}\p{N}]/u.test(m);
}

/** Nouveau mot de passe du compte connecté. */
export async function changerMotDePasse(nouveau: string, identifiant: string): Promise<void> {
  if (!motDePasseConforme(nouveau)) throw new ErreurCentrale(REGLE_MOT_DE_PASSE, "refus");
  const r = await appel("/auth/v1/user", { methode: "PUT", jeton: await jetonCourant(), corps: { password: nouveau } });
  if (!r.ok) {
    const detail = messageDuServeur(r.corps, "").toLowerCase();
    throw new ErreurCentrale(
      detail.includes("different") || detail.includes("same")
        ? "Le nouveau mot de passe doit être différent de l'ancien."
        : "Le mot de passe n'a pas pu être changé. Réessayez.",
      "refus",
    );
  }
  majEmpreinte(identifiant, await preparerEmpreinte(nouveau));
}

/** Étape 1 : vérifie le mot de passe. Renvoie `null` si l'identifiant ou le
 * mot de passe est faux ; sinon, de quoi demander le code à 6 chiffres
 * (et, au premier passage, afficher le QR code à scanner). */
export async function connexionCentrale(identifiant: string, motDePasse: string): Promise<ConnexionEnCours | null> {
  const email = emailDe(identifiant);
  const jetons = await demanderJetons(email, motDePasse);
  if (!jetons) return null;
  const jeton = jetons.access_token;

  const u = await appel("/auth/v1/user", { jeton });
  if (!u.ok) throw new ErreurCentrale(messageDuServeur(u.corps, "Compte indisponible."), "config");
  const facteurs = ((u.corps as { factors?: Facteur[] }).factors ?? []).filter((f) => f.factor_type === "totp");

  const empreinte = await preparerEmpreinte(motDePasse);
  const verifie = facteurs.find((f) => f.status === "verified");
  if (verifie) return { email, jeton, facteurId: verifie.id, nouveau: false, empreinte };

  // Premier passage, ou enregistrement abandonné la fois précédente : un
  // second facteur non validé bloquerait la création d'un nouveau.
  for (const f of facteurs) {
    await appel(`/auth/v1/factors/${encodeURIComponent(f.id)}`, { methode: "DELETE", jeton });
  }
  const e = await appel("/auth/v1/factors", {
    methode: "POST",
    jeton,
    corps: { factor_type: "totp", friendly_name: "VIGIE-Coop", issuer: "VIGIE-Coop" },
  });
  if (!e.ok) throw new ErreurCentrale(messageDuServeur(e.corps, "Impossible de préparer la double authentification."), "refus");
  const f = e.corps as { id: string; totp: { qr_code: string; secret: string } };
  const svg = f.totp.qr_code;
  return {
    email,
    jeton,
    empreinte,
    facteurId: f.id,
    nouveau: true,
    qrCode: svg.startsWith("data:") ? svg : `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`,
    cle: f.totp.secret,
  };
}

/** Étape 2 : vérifie le code à 6 chiffres auprès du serveur et ouvre la
 * session complète. Renvoie `null` si le code est faux ou expiré. */
export async function validerSecondFacteur(c: ConnexionEnCours, code: string): Promise<Session | null> {
  const chiffres = code.replace(/\D/g, "");
  if (chiffres.length !== 6) return null;
  const id = encodeURIComponent(c.facteurId);
  const defi = await appel(`/auth/v1/factors/${id}/challenge`, { methode: "POST", jeton: c.jeton, corps: {} });
  if (defi.statut === 401) throw new ErreurCentrale("Connexion expirée. Recommencez depuis le mot de passe.", "session");
  if (!defi.ok) throw new ErreurCentrale(messageDuServeur(defi.corps, "Vérification du code impossible."), "refus");
  const v = await appel(`/auth/v1/factors/${id}/verify`, {
    methode: "POST",
    jeton: c.jeton,
    corps: { challenge_id: (defi.corps as { id: string }).id, code: chiffres },
  });
  if (v.statut === 400 || v.statut === 422) return null;
  if (!v.ok) throw new ErreurCentrale(messageDuServeur(v.corps, "Vérification du code impossible."), "refus");
  const jetons = v.corps as Jetons;

  const r = await appel("/rest/v1/vigie_profils?select=identifiant,nom,role,agence,actif", { jeton: jetons.access_token });
  if (!r.ok) throw new ErreurCentrale(messageDuServeur(r.corps, "Profil indisponible."), "config");
  const profil = (r.corps as LigneProfil[])[0];
  if (!profil || !profil.actif) {
    throw new ErreurCentrale("Ce compte n'a pas de profil VIGIE-Coop actif.", "refus");
  }
  // Une seule session par compte sur les téléphones : celle-ci ferme
  // l'éventuelle précédente. Une base d'avant cette règle n'a pas la
  // fonction (404) : la connexion continue sans elle.
  const o = await appel("/rest/v1/rpc/vigie_ouvrir_session", {
    methode: "POST",
    jeton: jetons.access_token,
    corps: { p_appareil: "telephone", p_appareil_id: identifiantAppareil() },
  });
  if (!o.ok && o.statut !== 404) {
    throw new ErreurCentrale(messageDuServeur(o.corps, "Ouverture de session refusée.").replace("COMPTE_DEJA_OUVERT : ", ""), "refus");
  }
  const autreSessionFermee = o.ok && (o.corps as { remplacee?: boolean } | null)?.remplacee === true;
  const session = ouvrirSession({
    nom: profil.nom,
    role: profil.role,
    agence: profil.agence,
    identifiant: profil.identifiant,
    email: c.email,
    jeton: jetons.access_token,
    rafraichissement: jetons.refresh_token,
    expire: Date.now() + jetons.expires_in * 1000,
    avertissement: autreSessionFermee
      ? "Votre compte était ouvert sur un autre téléphone : cette session-là vient d'être fermée. Si ce n'était pas vous, prévenez le superadmin."
      : undefined,
  });
  if (c.empreinte) {
    garderIdentite({
      identifiant: profil.identifiant.trim().toLowerCase(),
      email: c.email,
      sel: c.empreinte.sel,
      empreinte: c.empreinte.empreinte,
      profil: { nom: profil.nom, role: profil.role, agence: profil.agence },
      rafraichissement: jetons.refresh_token,
      codeValideLe: new Date().toISOString(),
    });
  }
  tracerActe("connexion", "session", "double authentification");
  return session;
}

/** Connexion sans réseau : mot de passe vérifié sur le téléphone, si la
 * dernière connexion complète y date de moins de 7 jours ET si ce téléphone
 * détient encore la place du compte (pas de déconnexion faite en ligne
 * depuis, pas d'éjection). La session reprend seule avec le serveur au
 * retour du réseau. */
export async function connexionHorsLigne(identifiant: string, motDePasse: string): Promise<Session> {
  const id = await verifierHorsLigne(identifiant, motDePasse);
  if (!id.rafraichissement) {
    throw new Error("Connexion impossible sans réseau : ce compte a été fermé sur ce téléphone. La prochaine connexion demande le réseau.");
  }
  return ouvrirSession({
    nom: id.profil.nom,
    role: id.profil.role as Role,
    agence: id.profil.agence,
    identifiant: id.identifiant,
    email: id.email,
    jeton: "",
    rafraichissement: id.rafraichissement,
    expire: 0,
  });
}

/** Ré-authentification : le mot de passe est revérifié par le serveur, pas
 * comparé sur le téléphone. Lève ErreurCentrale si le serveur est injoignable. */
export async function verifierMotDePasseCentral(session: Session, motDePasse: string): Promise<boolean> {
  if (!session.email || !motDePasse) return false;
  try {
    return (await demanderJetons(session.email, motDePasse)) !== null;
  } catch (e) {
    // Sans réseau : vérification sur le téléphone (empreinte de la dernière
    // connexion complète).
    if (!(e instanceof ErreurCentrale && e.nature === "reseau") || !session.identifiant) throw e;
    return verifierHorsLigne(session.identifiant, motDePasse).then(() => true, () => false);
  }
}

/** Jeton valide de la session en cours, renouvelé s'il arrive à expiration. */
async function jetonCourant(forcer = false): Promise<string> {
  const session = sessionActive();
  if (!session || (!session.jeton && !session.rafraichissement)) {
    throw new ErreurCentrale("Session terminée. Reconnectez-vous.", "session");
  }
  if (!forcer && session.jeton && (session.expire ?? 0) - Date.now() > 60_000) return session.jeton;

  const r = await appel("/auth/v1/token?grant_type=refresh_token", {
    methode: "POST",
    corps: { refresh_token: session.rafraichissement },
  });
  if (!r.ok) throw new ErreurCentrale("Session expirée. Reconnectez-vous.", "session");
  const j = r.corps as Jetons;
  ouvrirSession({
    ...session,
    jeton: j.access_token,
    rafraichissement: j.refresh_token,
    expire: Date.now() + j.expires_in * 1000,
  });
  // Le serveur change le jeton de renouvellement à chaque usage : celui de
  // la connexion sans réseau doit suivre.
  majRafraichissement(session.identifiant, j.refresh_token);
  return j.access_token;
}

async function requete<T>(chemin: string, options: { methode?: string; corps?: unknown } = {}): Promise<T> {
  let r = await appel(chemin, { ...options, jeton: await jetonCourant() });
  if (r.statut === 401) r = await appel(chemin, { ...options, jeton: await jetonCourant(true) });
  if (r.statut === 401) throw new ErreurCentrale("Session expirée. Reconnectez-vous.", "session");
  if (!r.ok) {
    const message = messageDuServeur(r.corps, "Action impossible. Réessayez ou contactez l'administrateur.");
    if (message.includes("SESSION_REMPLACEE")) {
      // Éjecté : ce téléphone ne détient plus la place du compte.
      majRafraichissement(sessionActive()?.identifiant, undefined);
      // main.ts affiche la fenêtre de déconnexion avec son décompte, où que
      // la personne se trouve dans l'application.
      window.dispatchEvent(new CustomEvent("vigie:session-remplacee"));
      throw new ErreurCentrale(
        "Votre compte vient de se connecter sur un autre téléphone : cette session est fermée. Si ce n'est pas vous, appelez en urgence le superadmin.",
        "session",
      );
    }
    if (r.statut >= 500 || r.statut === 429 || r.statut === 408)
      throw new ErreurCentrale(message, "reseau");
    throw new ErreurCentrale(message, "refus");
  }
  return r.corps as T;
}

function rpc<T>(fonction: string, parametres: Record<string, unknown>): Promise<T> {
  return requete<T>(`/rest/v1/rpc/${fonction}`, { methode: "POST", corps: parametres });
}

/** Vérification légère, toutes les 5 secondes (main.ts) : la session de ce
 * téléphone est-elle toujours la session en cours du compte ? Si le compte
 * s'est connecté sur un autre téléphone, la base répond SESSION_REMPLACEE et
 * `requete` déclenche la fenêtre de déconnexion. */
export const verifierSession = () => rpc<boolean>("vigie_session_valide", {});

/** Envoi différé (attente.ts) : même chemin que les appels directs. */
export const appelerFonction = (fonction: string, parametres: Record<string, unknown>) => rpc<unknown>(fonction, parametres);

// --- Journal des actions -------------------------------------------------------

/** Inscrit au journal commun un acte que seul le téléphone connaît (connexion,
 * déconnexion, impression). Les autres sont inscrits par la base elle-même.
 * Le jeton est pris tout de suite : l'appel peut précéder une déconnexion.
 * Un échec d'envoi ne bloque jamais la personne. */
/** Identifiant de cette installation : la base reconnaît le même téléphone
 * qui se reconnecte (après un plantage, par exemple). */
function identifiantAppareil(): string {
  const cle = "vigiecoop.mobile.appareil";
  try {
    let id = localStorage.getItem(cle);
    if (!id) {
      id = crypto.randomUUID();
      localStorage.setItem(cle, id);
    }
    return id;
  } catch {
    return "";
  }
}

/** Déconnexion volontaire : libère la place de ce téléphone dans la base.
 * Une fois la place libérée, un autre téléphone peut ouvrir ce compte : ce
 * téléphone ne pourra donc plus le rouvrir sans réseau. */
export function fermerSessionCentrale() {
  const session = sessionActive();
  if (!session || !session.jeton) return;
  void appel("/rest/v1/rpc/vigie_fermer_session", {
    methode: "POST",
    jeton: session.jeton,
    corps: { p_appareil: "telephone" },
  })
    .then((r) => {
      if (r.ok) majRafraichissement(session.identifiant, undefined);
    })
    .catch(() => undefined);
}

export function tracerActe(type: string, objet: string, detail = "") {
  const session = sessionActive();
  if (!session || !session.jeton) return;
  const parametres = { p_identifiant: session.identifiant, p_type: type, p_objet: objet, p_detail: detail, p_origine: "telephone" };
  void appel("/rest/v1/rpc/vigie_tracer", { methode: "POST", jeton: session.jeton, corps: parametres }).catch((e) => {
    // Sans réseau, l'acte attend sur le téléphone (attente.ts).
    if (e instanceof ErreurCentrale && e.nature === "reseau") {
      mettreEnAttente({ fonction: "vigie_tracer", parametres, libelle: `Acte « ${type} »` }, undefined, session.identifiant);
    }
  });
}

export interface Acte {
  id: string;
  horodatage: string;
  auteur_nom: string;
  role: string;
  agence: string;
  type: string;
  objet: string;
  detail: Record<string, unknown>;
}

/** Page du journal commun, du plus récent au plus ancien. Réservé au
 * superadmin par le serveur. */
export function chargerJournal(texte: string, apres: Acte | null): Promise<{ total: number; lignes: Acte[] }> {
  return rpc("vigie_lire_journal", {
    p_avant: apres?.horodatage ?? null,
    p_avant_id: apres?.id ?? null,
    p_limite: 50,
    p_texte: texte || null,
  });
}

// --- Alertes (agent de conformité) ---------------------------------------------

interface LigneAction {
  code: CodeAction;
  libelle: string;
  motif: string;
  auteur_nom: string;
  horodatage: string;
}

interface LigneAlerte {
  id: string;
  reference: string;
  gravite: Alerte["gravite"];
  categorie: string;
  recue_le: string;
  echeance: string | null;
  client: string;
  comptes: string;
  motifs: string[];
  montant: number;
  fondement: string;
  lue_par_nom: string | null;
  lue_le: string | null;
  prise_en_charge_nom: string | null;
  company_id: number | null;
  vigie_actions?: LigneAction[];
}

export function heure(horodatage: string): string {
  return new Date(horodatage).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
}

export function dateHeure(horodatage: string): string {
  const d = new Date(horodatage);
  return `${d.toLocaleDateString("fr-FR")} à ${heure(horodatage)}`;
}

function minutesEntre(debut: number, fin: number): number {
  return Math.max(0, Math.round((fin - debut) / 60000));
}

function versAlerte(l: LigneAlerte): Alerte {
  const maintenant = Date.now();
  return {
    id: l.id,
    gravite: l.gravite,
    categorie: l.categorie,
    echeanceMinutes: l.echeance ? minutesEntre(maintenant, new Date(l.echeance).getTime()) : null,
    recueIlYaMinutes: minutesEntre(new Date(l.recue_le).getTime(), maintenant),
    client: l.client,
    comptes: `${l.reference} · ${l.comptes}`,
    clientId: l.company_id,
    motifs: l.motifs,
    montant: Number(l.montant),
    fondement: l.fondement,
    luePar: l.lue_par_nom ? `${l.lue_par_nom}${l.lue_le ? ` à ${heure(l.lue_le)}` : ""}` : null,
    priseEnChargePar: l.prise_en_charge_nom,
    actionsPrises: (l.vigie_actions ?? [])
      .slice()
      .sort((a, b) => a.horodatage.localeCompare(b.horodatage))
      .map(versActionPrise),
  };
}

function versActionPrise(a: LigneAction): Alerte["actionsPrises"][number] {
  return { code: a.code, libelle: a.libelle, horodatage: `${heure(a.horodatage)} · ${a.auteur_nom}`, motif: a.motif };
}

/** Toutes les alertes, avec les dispositions déjà prises par l'ensemble des
 * agents. Les plus urgentes d'abord. */
export async function chargerAlertes(): Promise<Alerte[]> {
  const lignes = await avecCopie("alertes", () => requete<LigneAlerte[]>(
    "/rest/v1/vigie_alertes?select=*,vigie_actions(code,libelle,motif,auteur_nom,horodatage)&order=echeance.asc.nullslast,recue_le.desc"
  ));
  return lignes.map(versAlerte);
}

/** Lecture « serveur d'abord, copie ensuite » : sans réseau, la dernière
 * copie gardée sur le téléphone (chiffrée) est servie. */
async function avecCopie<T>(cle: string, lecture: () => Promise<T>): Promise<T> {
  try {
    const valeur = await lecture();
    garderCopie(cle, valeur);
    return valeur;
  } catch (e) {
    if (!(e instanceof ErreurCentrale && e.nature === "reseau")) throw e;
    const gardee = copie<T>(cle);
    if (gardee === undefined) throw new ErreurCentrale("Pas encore de copie sur ce téléphone : nécessite le réseau une première fois.", "reseau");
    return gardee;
  }
}

/** Écriture qui peut attendre le réseau : sans réseau, elle part dans la file
 * du téléphone (chiffrée) et sera envoyée dans l'ordre au retour du réseau.
 * Renvoie vrai si l'acte a été mis en file. */
async function ecrireOuAttendre(fonction: EnFile, parametres: Record<string, unknown>, libelle: string): Promise<{ enFile: boolean; reponse?: unknown }> {
  try {
    return { enFile: false, reponse: await rpc<unknown>(fonction, parametres) };
  } catch (e) {
    if (!(e instanceof ErreurCentrale && e.nature === "reseau")) throw e;
    if (!mettreEnAttente({ fonction, parametres, libelle })) {
      throw new ErreurCentrale("Pas de réseau, et l'acte n'a pas pu être gardé sur le téléphone.", "reseau");
    }
    return { enFile: true };
  }
}
type EnFile = "vigie_ouvrir_alerte" | "vigie_agir" | "vigie_renouveler_piece";

/** Enregistre la consultation (et la première lecture) côté serveur. */
export async function ouvrirAlerteCentrale(alerteId: string): Promise<{ luePar: string | null }> {
  const r = await ecrireOuAttendre("vigie_ouvrir_alerte", { p_alerte: alerteId }, "Lecture d'une alerte");
  if (r.enFile) return { luePar: sessionActive()?.nom ?? null };
  return { luePar: versAlerte(r.reponse as LigneAlerte).luePar };
}

/** Disposition sur une alerte, y compris à effet réel : sans réseau, elle est
 * gardée sur le téléphone et part au retour du réseau, avec son heure réelle
 * (même règle que le poste). */
export async function agirCentrale(alerteId: string, action: Action, motif: string): Promise<Alerte["actionsPrises"][number]> {
  const parametres = { p_alerte: alerteId, p_code: action.code, p_libelle: action.libelle, p_motif: motif };
  const r = await ecrireOuAttendre("vigie_agir", parametres, `Disposition « ${action.libelle} »`);
  if (!r.enFile) return versActionPrise(r.reponse as LigneAction);
  const ligne: LigneAction = {
    code: action.code,
    libelle: `${action.libelle} (en attente d'envoi)`,
    motif,
    auteur_nom: sessionActive()?.nom ?? "",
    horodatage: new Date().toISOString(),
  };
  modifierCopie<LigneAlerte[]>("alertes", (alertes) => {
    const a = alertes.find((x) => (x as unknown as { id: string }).id === alerteId) as unknown as { vigie_actions?: LigneAction[] } | undefined;
    if (a) a.vigie_actions = [...(a.vigie_actions ?? []), ligne];
  });
  return versActionPrise(ligne);
}

// --- Clients de la base centrale -------------------------------------------------

export interface FicheClient {
  numero: string;
  nom: string;
  particulier: boolean;
  revenuMensuel: number | null;
  activite: string | null;
  chiffreAffaires: number | null;
  ville: string | null;
  entree: string | null;
  risque: string | null;
  ppe: boolean;
  comptes: { numero: string; devise: string; solde: number; statut: string }[];
  operations: {
    reference: string;
    date: string;
    heure: string | null;
    sens: "credit" | "debit";
    montant: number;
    devise: string;
    type: "depot" | "retrait" | "virement" | null;
    libelle: string | null;
    pays: string | null;
  }[];
  beneficiaires: { nom: string; part: number | null; ppe: boolean }[];
  pieces: { type: string; statut: string; expire: string | null }[];
}

/** Fiche d'un client ; la consultation est inscrite au journal du serveur. */
export function chargerClient(id: number): Promise<FicheClient> {
  return avecCopie(`client:${id}`, () => rpc<FicheClient>("vigie_client", { p_client: id }));
}

/** Réseau de comptes joint à une alerte par le moteur du poste. Le compte
 * étudié porte l'identifiant « pivot ». */
export interface GrapheReseau {
  noeuds: { id: string; nom: string; compte: string | null; role: string }[];
  /** `nature` : « virement » (argent) ou « mandat » (procuration) ; absente d'un graphe d'avant la règle I02. */
  liens: { source: string; cible: string; montant: number; le: string; nombre: number; nature?: "virement" | "mandat" }[];
  etabliLe: string;
}

export function chargerReseau(alerteId: string): Promise<GrapheReseau | null> {
  return avecCopie(`reseau:${alerteId}`, () => rpc<GrapheReseau | null>("vigie_reseau", { p_alerte: alerteId }));
}

export interface PieceClient {
  id: number;
  client: string;
  numero: string;
  type: string;
  expire: string | null;
  statut: "valid" | "expired" | "missing" | "rejected";
}

/** Pièces des clients (front officer). */
export function chargerPieces(): Promise<PieceClient[]> {
  return avecCopie("pieces", () => rpc<PieceClient[]>("vigie_pieces", {}));
}

export async function renouvelerPiece(id: number, emise: string, expire: string): Promise<void> {
  await ecrireOuAttendre("vigie_renouveler_piece", { p_piece: id, p_emise: emise, p_expire: expire }, "Renouvellement d'une pièce");
}

// --- Dossiers membres (front officer, puis validation par la conformité) -------

export type StatutDossier = "a_completer" | "transmis" | "valide" | "renvoye";

export interface Dossier {
  id: string;
  reference: string;
  agence: string;
  statut: StatutDossier;
  nom: string;
  prenoms: string;
  date_naissance: string | null;
  npi: string | null;
  type_piece: string | null;
  numero_piece: string | null;
  piece_identite_vue: boolean;
  justificatif_domicile_vu: boolean;
  telephone: string | null;
  adresse: string | null;
  profession: string | null;
  employeur: string | null;
  revenu_mensuel_declare: number | null;
  sans_mandataire: boolean;
  mandataire_nom: string | null;
  mandataire_npi: string | null;
  mandataire_lien: string | null;
  ppe_reponse: ReponsePpe | null;
  ppe_fonction: string | null;
  ppe_organisme: string | null;
  ppe_personne: string | null;
  ppe_lien: string | null;
  modifie_par_nom: string | null;
  modifie_le: string | null;
  transmis_par_nom: string | null;
  transmis_le: string | null;
  decide_par_nom: string | null;
  decide_le: string | null;
  motif_renvoi: string | null;
  /** Personne physique (par défaut) ou morale (association, GIE, société). */
  type_membre?: "physique" | "morale";
  raison_sociale?: string | null;
  forme_juridique?: string | null;
  rccm?: string | null;
  ifu?: string | null;
  siege_social?: string | null;
  representant_nom?: string | null;
  representant_fonction?: string | null;
  statuts_vus?: boolean;
  beneficiaires?: BeneficiaireEffectif[];
  /** Éléments encore manquants, calculés par le serveur. */
  vigie_manquants: string[];
}

/** Bénéficiaire effectif d'une personne morale (loi 2024-01, art. 2). */
export interface BeneficiaireEffectif {
  nom: string;
  npi: string;
  nationalite: string;
  part: number | null;
  controle: string;
  ppe: boolean;
}

/** Champs que le front officer peut compléter. */
export type ComplementsDossier = Pick<
  Dossier,
  | "type_piece"
  | "numero_piece"
  | "piece_identite_vue"
  | "justificatif_domicile_vu"
  | "telephone"
  | "adresse"
  | "profession"
  | "employeur"
  | "revenu_mensuel_declare"
  | "sans_mandataire"
  | "mandataire_nom"
  | "mandataire_npi"
  | "mandataire_lien"
  | "ppe_reponse"
  | "ppe_fonction"
  | "ppe_organisme"
  | "ppe_personne"
  | "ppe_lien"
> & Partial<Pick<Dossier,
  | "raison_sociale" | "forme_juridique" | "rccm" | "ifu" | "siege_social"
  | "representant_nom" | "representant_fonction" | "statuts_vus" | "beneficiaires"
>>;

export type ReponsePpe = "non" | "lui_meme" | "famille" | "proche";
export const REPONSES_PPE: Record<ReponsePpe, string> = {
  non: "Non",
  lui_meme: "Oui, le membre lui-même",
  famille: "Oui, un membre de sa famille",
  proche: "Oui, un proche associé",
};

export function chargerDossiers(): Promise<Dossier[]> {
  return avecCopie("dossiers", () => requete<Dossier[]>("/rest/v1/vigie_dossiers?select=*,vigie_manquants&order=reference.asc"));
}

export async function chargerDossier(id: string): Promise<Dossier | null> {
  try {
    const l = await requete<Dossier[]>(`/rest/v1/vigie_dossiers?select=*,vigie_manquants&id=eq.${encodeURIComponent(id)}`);
    return l[0] ?? null;
  } catch (e) {
    if (!(e instanceof ErreurCentrale && e.nature === "reseau")) throw e;
    // Sans réseau : le dossier tel que la dernière liste l'a vu.
    const liste = copie<Dossier[]>("dossiers");
    if (!liste) throw e;
    return liste.find((d) => d.id === id) ?? null;
  }
}

/** Nombre de dossiers en attente de validation (rôle conformité). */
export async function compterDossiersTransmis(): Promise<number> {
  const l = await avecCopie("transmis", () => requete<{ id: string }[]>("/rest/v1/vigie_dossiers?select=id&statut=eq.transmis"));
  return l.length;
}

export const enregistrerDossier = (parametres: Record<string,unknown>) =>
  rpc("vigie_saisir_dossier",parametres);

export async function deciderDossier(id: string, decision: "valide" | "renvoye", motif: string | null): Promise<void> {
  await rpc("vigie_decider_dossier", { p_dossier: id, p_decision: decision, p_motif: motif });
}

// --- Administration (superadmin) ------------------------------------------------

export interface CompteCentral {
  identifiant: string;
  nom: string;
  role: Role;
  agence: string;
  coopec: string;
  statut: "actif" | "suspendu" | "supprime";
  motif: string | null;
  statutLe: string | null;
  statutPar: string | null;
  suspenduJusqu: string | null;
  creeLe: string;
  soi: boolean;
  secondFacteur: boolean;
  sessions: { appareil: "poste" | "telephone"; depuis: string }[];
  derniereConnexion: string | null;
}

export const lireComptes = () => rpc<CompteCentral[]>("vigie_sa_comptes", {});

/** Gestion d'un compte : vigie_sa_creer_compte, vigie_sa_suspendre,
 * vigie_sa_reactiver, vigie_sa_supprimer, vigie_sa_nouveau_mot_de_passe,
 * vigie_sa_reinitialiser_2fa. Le serveur revérifie le rôle et journalise. */
export const administrerCompte = (fonction: string, parametres: Record<string, unknown>) =>
  rpc<unknown>(fonction, parametres);

export interface RapportActivite {
  du: string;
  au: string;
  genereLe: string;
  generePar: string;
  coopec: string;
  agences: {
    agence: string; personnes: number; actes: number; connexions: number; alertesConsultees: number; dispositions: number;
    dossiersCompletes: number; dossiersTransmis: number; dossiersValides: number; dossiersRenvoyes: number;
    fichesClients: number; analyses: number; exports: number;
  }[];
  parPersonne: { nom: string; role: string; agence: string; actes: number; premier: string; dernier: string }[];
  dispositions: { libelle: string; nombre: number }[];
  alertes: { recues: number; enCours: number; nonLues: number; delaiMoyenLectureHeures: number | null; parFamille: Record<string, number>; parGravite: Record<string, number> };
  dossiers: Record<string, number>;
  comptes: Record<string, number>;
  evenementsSensibles: { horodatage: string; auteur: string; agence: string; type: string; objet: string }[];
}

export const lireRapport = (du: string, au: string) => rpc<RapportActivite>("vigie_sa_rapport", { p_du: du, p_au: au });
