import { bandeauSync } from "./connectivite";
import { nombreEnAttente, arreterEnvoiAutomatique, demarrerEnvoiAutomatique, CLE_ATTENTE, utiliserStockage } from "./attente";
import "./styles/app.css";
import { installerProtections } from "./protections";
import { ecrireSecret, lireSecret, ouvrirCoffre } from "./coffre";
import { CLE_COPIES, CLE_IDENTITES, copieServie, libelleCopie } from "./horsligne";
import { CLE_SESSION, ouvrirSession, sessionActive, seConnecterDemo, seDeconnecter, verifierCode, type Session } from "./auth";
import {
  alertes,
  ACTIONS,
  formaterFCFA,
  formaterDuree,
  heureCourante,
  type Alerte,
  type Action,
} from "./data";
import { ecranFicheAnalyse, ficheRetientDeclarationCentif } from "./fiche-analyse";
import { ecranDeclaration } from "./declaration";
import { brancherBoutonRetour, estNatif } from "./natif";
import {
  adressePosteEnregistree,
  arreterSynchronisationContinue,
  demarrerSynchronisationContinue,
  enregistrerAdressePoste,
  enregistrerJetonPoste,
  jetonPosteEnregistre,
  CLE_JETON_POSTE,
} from "./network-api";
import {
  agirCentrale,
  chargerAlertes,
  chargerClient,
  compterDossiersTransmis,
  configCentrale,
  connexionCentrale,
  connexionHorsLigne,
  enregistrerConfigCentrale,
  ErreurCentrale,
  chargerReseau,
  ouvrirAlerteCentrale,
  reglagesCentraleSaisis,
  tracerActe,
  fermerSessionCentrale,
  validerSecondFacteur,
  verifierMotDePasseCentral,
  type ConnexionEnCours,
  verifierSession,
} from "./central";
import { definirRetourConnexion, ecranDossiers } from "./dossiers";
import { blocsClient } from "./clients";
import { blocReseau, brancherReseau, porteSurUnReseau } from "./reseau";
import { ecranJournal } from "./journal";
import { ecranComptes, ecranRapport, type NavigationAdmin } from "./administration";
import { FAMILLES, familleDe, pastilleFamille, type Famille } from "./familles";
import { actualiserRegulierement, app, echapper, estEcranCourant, nouvelEcran } from "./ui";

// Seuil au delà duquel le compte à rebours passe en alerte visuelle.
const SEUIL_URGENCE_MINUTES = 120;

function badgeGravite(g: Alerte["gravite"]): string {
  const marques = { critique: "■", elevee: "▲", moderee: "●" };
  const mots = { critique: "CRITIQUE", elevee: "ÉLEVÉE", moderee: "MODÉRÉE" };
  return `<span class="gravite gravite--${g}"><span class="gravite__marque">${marques[g]}</span>${mots[g]}</span>`;
}

const SAISIE_SECRETE = 'type="password" autocomplete="current-password" autocapitalize="none" autocorrect="off" spellcheck="false"';

// --- Écran de connexion ------------------------------------------------------
//
// Deux portes :
//   - la base centrale, quand elle est configurée : chacun entre avec son
//     identifiant et son mot de passe, vérifiés par le serveur, et arrive sur
//     les écrans de son rôle (front officer ou agent de conformité) ;
//   - le mode démonstration, hors base centrale : compte unique d'agent de
//     conformité, mot de passe « demo », données locales au téléphone.
// La ré-authentification reste exigée plus loin, avant l'ouverture d'une
// alerte et pour toute disposition à effet réel : c'est elle qui protège
// l'écran exposé, pas cet écran d'accueil.

function quitter() {
  arreterSynchronisationContinue();
  arreterEnvoiAutomatique();
  tracerActe("deconnexion", "session");
  fermerSessionCentrale();
  seDeconnecter();
  ecranConnexion();
}

// --- Déconnexion forcée ---------------------------------------------------------
//
// Le même compte vient de se connecter sur un autre téléphone : la session de
// celui-ci est déjà fermée par la base. Fenêtre bloquante, conseil d'appeler
// le superadmin si ce n'est pas la personne, décompte de 30 secondes, puis
// écran de connexion (identifiant, mot de passe, code à 6 chiffres).

const DECOMPTE_DECONNEXION_S = 30;
let decompteEnCours = false;

window.addEventListener("vigie:session-remplacee", () => {
  if (decompteEnCours) return;
  decompteEnCours = true;
  arreterSynchronisationContinue();
  arreterEnvoiAutomatique();
  document.querySelectorAll(".voile").forEach((v) => v.remove());
  let reste = DECOMPTE_DECONNEXION_S;
  const fenetre = document.createElement("div");
  fenetre.className = "deconnexion-forcee";
  fenetre.setAttribute("role", "alertdialog");
  fenetre.setAttribute("aria-modal", "true");
  fenetre.setAttribute("aria-labelledby", "deconnexion-titre");
  fenetre.innerHTML = `
    <div class="deconnexion-forcee__carte">
      <div class="deconnexion-forcee__titre" id="deconnexion-titre">Vous avez été déconnecté</div>
      <p class="deconnexion-forcee__texte">Votre compte vient de se connecter sur un autre téléphone. Cette session est fermée : plus aucune action n'est possible ici.</p>
      <div class="deconnexion-forcee__urgence">Si ce n'est pas vous qui vous êtes connecté, <strong>appelez en urgence le superadmin</strong> : quelqu'un utilise peut-être votre compte.</div>
      <div class="deconnexion-forcee__decompte" aria-live="polite">Retour à l'écran de connexion dans <strong id="decompte">${reste}</strong> s</div>
      <button class="btn btn--primaire" id="reconnecter">Revenir à la connexion maintenant</button>
    </div>`;
  document.body.appendChild(fenetre);
  const terminer = () => {
    window.clearInterval(minuterie);
    fenetre.remove();
    decompteEnCours = false;
    seDeconnecter();
    ecranConnexion();
  };
  const minuterie = window.setInterval(() => {
    reste -= 1;
    const compteur = fenetre.querySelector("#decompte");
    if (compteur) compteur.textContent = String(reste);
    if (reste <= 0) terminer();
  }, 1000);
  fenetre.querySelector<HTMLButtonElement>("#reconnecter")!.addEventListener("click", terminer);
});

/** Vérifie la session tout de suite, puis toutes les 5 secondes tant que
 * l'application est au premier plan : une connexion ailleurs se voit aussitôt,
 * pas seulement à la prochaine action. */
function verifierSessionMaintenant() {
  if (decompteEnCours || document.hidden || sessionActive()?.mode !== "central") return;
  void verifierSession().catch(() => undefined);
}
window.setInterval(verifierSessionMaintenant, 5000);
document.addEventListener("visibilitychange", verifierSessionMaintenant);

/** Premier écran d'une session, selon le rôle. */
function accueil(session: Session) {
  if (session.mode === "central") {
    demarrerEnvoiAutomatique((b) => {
      const textes = [
        b.envoyes ? `Réseau revenu : ${b.envoyes} enregistrement${b.envoyes > 1 ? "s" : ""} fait${b.envoyes > 1 ? "s" : ""} hors ligne ${b.envoyes > 1 ? "sont partis" : "est parti"}.` : "",
        ...b.refus.map((r) => `Refusé par la base : ${r}`),
      ].filter(Boolean);
      alerteBreve(textes.join(" "));
    });
  }
  if (session.avertissement) {
    const texte = session.avertissement;
    ouvrirSession({ ...session, avertissement: undefined });
    setTimeout(() => alerteBreve(texte), 300);
  }
  if (session.role === "front") {
    ecranDossiers({ session, sortie: { libelle: "Quitter", action: quitter } });
  } else if (session.role === "superadmin") {
    const nav: NavigationAdmin = {
      session,
      quitter,
      sessionPerdue: (message) => {
        seDeconnecter();
        ecranConnexion(message);
      },
      aller: (onglet) => (onglet === "comptes" ? ecranComptes(nav) : onglet === "rapport" ? ecranRapport(nav) : ecranJournal(nav)),
    };
    ecranJournal(nav);
  } else {
    ecranFile(session);
  }
}

// Construction de production (VITE_PRODUCTION=1) : aucun mode démonstration.
// Base centrale configurée : la démonstration n'est plus proposée, pour qu'un
// agent ne confonde jamais exemples fictifs et vraies alertes.
const PRODUCTION = import.meta.env.VITE_PRODUCTION === "1";
function demoPermise(): boolean {
  return !PRODUCTION && !configCentrale();
}

function ecranConnexion(message = "", mode: "central" | "demo" = demoPermise() ? "demo" : "central") {
  nouvelEcran();
  if (mode === "demo" && !demoPermise()) mode = "central";
  const central = mode === "central";
  app.innerHTML = `
    <form class="centre" id="form">
      <img src="/icone.svg" alt="" class="logo" />
      <h1 style="text-align:center;font-size:19px;margin-bottom:4px;">VIGIE-Coop</h1>
      <p style="text-align:center;font-size:13px;color:var(--gray-500);margin-bottom:22px;">
        ${central ? "Base centrale · un compte par personne" : "Mode démonstration · données locales"}
      </p>
      ${message ? `<div class="erreur">${echapper(message)}</div>` : ""}
      ${
        central
          ? `<label class="champ" for="identifiant">Identifiant</label>
             <input class="saisie" id="identifiant" autocomplete="username" autocapitalize="none" autocorrect="off" spellcheck="false" />`
          : ""
      }
      <label class="champ" for="mdp">Mot de passe</label>
      <input class="saisie" id="mdp" ${SAISIE_SECRETE} />
      <div class="erreur" id="err" hidden></div>
      <button class="btn btn--primaire" type="submit" id="entrer">Continuer</button>
      ${
        central
          ? ""
          : configCentrale()
            ? `<button class="lien" type="button" id="vers-central">Se connecter à la base centrale</button>`
            : ""
      }
      <button class="lien" type="button" id="reglages">Réglages de la base centrale</button>
    </form>
  `;

  const erreur = app.querySelector<HTMLElement>("#err")!;
  const afficherErreur = (texte: string) => {
    erreur.textContent = texte;
    erreur.hidden = false;
  };
  app.querySelector("#vers-demo")?.addEventListener("click", () => ecranConnexion("", "demo"));
  app.querySelector("#vers-central")?.addEventListener("click", () => ecranConnexion("", "central"));
  app.querySelector("#reglages")!.addEventListener("click", ecranReglagesCentrale);

  app.querySelector<HTMLFormElement>("#form")!.addEventListener("submit", (e) => {
    e.preventDefault();
    const mdp = (app.querySelector("#mdp") as HTMLInputElement).value;

    if (!central) {
      if (!demoPermise()) return ecranConnexion("", "central");
      if (verifierCode(mdp)) accueil(seConnecterDemo());
      else afficherErreur("Mot de passe incorrect.");
      return;
    }

    const identifiant = (app.querySelector("#identifiant") as HTMLInputElement).value;
    if (!identifiant.trim() || !mdp) {
      afficherErreur("Saisissez votre identifiant et votre mot de passe.");
      return;
    }
    const bouton = app.querySelector<HTMLButtonElement>("#entrer")!;
    bouton.disabled = true;
    bouton.textContent = "Connexion…";
    erreur.hidden = true;
    connexionCentrale(identifiant, mdp)
      .then((enCours) => {
        if (enCours) {
          ecranSecondFacteur(enCours);
          return;
        }
        afficherErreur("Identifiant ou mot de passe incorrect.");
      })
      .catch(async (e: unknown) => {
        // Sans réseau : le mot de passe est vérifié sur le téléphone, si la
        // dernière connexion avec code y date de moins de 7 jours.
        if (e instanceof ErreurCentrale && e.nature === "reseau") {
          try {
            const session = await connexionHorsLigne(identifiant, mdp);
            tracerActe("connexion", "session", "sans réseau, mot de passe vérifié sur le téléphone");
            accueil(session);
          } catch (h) {
            afficherErreur(h instanceof Error ? h.message : "Connexion impossible sans réseau.");
          }
          return;
        }
        afficherErreur(e instanceof ErreurCentrale ? e.message : "Connexion impossible.");
      })
      .finally(() => {
        bouton.disabled = false;
        bouton.textContent = "Continuer";
      });
  });
}

// --- Double authentification --------------------------------------------------
//
// Après le mot de passe, le serveur exige un code à 6 chiffres produit par une
// application d'authentification (Google Authenticator, Microsoft
// Authenticator, FreeOTP…). Tant que ce code n'est pas validé, la base refuse
// les alertes, les dossiers et toute action : ce n'est pas cet écran qui
// protège, c'est le serveur (central/schema.sql, vigie_aal2).

function grouper(cle: string): string {
  return cle.replace(/(.{4})/g, "$1 ").trim();
}

function ecranSecondFacteur(enCours: ConnexionEnCours) {
  nouvelEcran();
  app.innerHTML = `
    <form class="centre" id="form">
      <img src="/icone.svg" alt="" class="logo" />
      <h1 style="text-align:center;font-size:19px;margin-bottom:4px;">Double authentification</h1>
      ${
        enCours.nouveau
          ? `<p class="feuille__texte" style="margin-bottom:12px;">
               Première connexion : ouvrez une application d'authentification (Google Authenticator, Microsoft Authenticator, FreeOTP…), ajoutez un compte en scannant ce QR code, puis saisissez le code à 6 chiffres qu'elle affiche.
             </p>
             <div class="bloc" style="text-align:center;">
               <img src="${echapper(enCours.qrCode)}" alt="QR code à scanner" style="width:200px;height:200px;background:#fff;" />
               <div class="client__meta" style="margin-top:8px;">Scan impossible ? Saisissez cette clé dans l'application :</div>
               <div style="font-family:monospace;font-size:14px;word-break:break-all;margin-top:4px;user-select:all;">${echapper(grouper(enCours.cle ?? ""))}</div>
             </div>`
          : `<p style="text-align:center;font-size:13px;color:var(--gray-500);margin-bottom:22px;">
               Saisissez le code à 6 chiffres affiché par votre application d'authentification.
             </p>`
      }
      <label class="champ" for="code">Code à 6 chiffres</label>
      <input class="saisie" id="code" inputmode="numeric" autocomplete="one-time-code" maxlength="7" pattern="[0-9 ]*" style="font-size:22px;letter-spacing:6px;text-align:center;" />
      <div class="erreur" id="err" hidden></div>
      <button class="btn btn--primaire" type="submit" id="valider">Valider</button>
      <button class="lien" type="button" id="annuler">Annuler</button>
    </form>
  `;
  const champ = app.querySelector<HTMLInputElement>("#code")!;
  const erreur = app.querySelector<HTMLElement>("#err")!;
  const bouton = app.querySelector<HTMLButtonElement>("#valider")!;
  champ.focus();
  app.querySelector("#annuler")!.addEventListener("click", () => ecranConnexion());
  app.querySelector<HTMLFormElement>("#form")!.addEventListener("submit", (e) => {
    e.preventDefault();
    erreur.hidden = true;
    bouton.disabled = true;
    bouton.textContent = "Vérification…";
    validerSecondFacteur(enCours, champ.value)
      .then((session) => {
        if (session) {
          accueil(session);
          return;
        }
        erreur.textContent = "Code incorrect ou expiré. Saisissez le code affiché en ce moment.";
        erreur.hidden = false;
        champ.select();
      })
      .catch((err: unknown) => {
        if (err instanceof ErreurCentrale && err.nature === "session") {
          ecranConnexion(err.message);
          return;
        }
        erreur.textContent = err instanceof ErreurCentrale ? err.message : "Vérification impossible.";
        erreur.hidden = false;
      })
      .finally(() => {
        bouton.disabled = false;
        bouton.textContent = "Valider";
      });
  });
}

// Adresse du projet et clé PUBLIQUE de la base centrale. Ce ne sont pas des
// secrets (la clé publique est faite pour être distribuée) ; le mot de passe
// de la base et les clés d'administration, eux, ne se saisissent jamais ici.
function ecranReglagesCentrale() {
  const actuels = reglagesCentraleSaisis();
  const voile = document.createElement("div");
  voile.className = "voile";
  voile.innerHTML = `
    <form class="feuille" id="f">
      <div class="feuille__titre">Base centrale</div>
      <p class="feuille__texte">
        Adresse du projet et clé publique (« anon » ou « publishable »), fournies par l'administrateur de la base. Ne saisissez jamais ici le mot de passe de la base ni une clé « service_role » ou « secret ».
      </p>
      <label class="champ" for="url">Adresse du projet</label>
      <input class="saisie" id="url" inputmode="url" autocapitalize="none" autocorrect="off" spellcheck="false" placeholder="https://xxxxxxxx.supabase.co" value="${echapper(actuels.url)}" />
      <label class="champ" for="cle">Clé publique</label>
      <input class="saisie" id="cle" autocapitalize="none" autocorrect="off" spellcheck="false" value="${echapper(actuels.cle)}" />
      <div class="erreur" id="e" hidden></div>
      <div class="feuille__boutons">
        <button class="btn btn--primaire" type="submit">Enregistrer</button>
        <button class="btn" type="button" id="annuler">Fermer</button>
      </div>
    </form>
  `;
  document.body.appendChild(voile);
  voile.querySelector("#annuler")!.addEventListener("click", () => voile.remove());
  voile.querySelector<HTMLFormElement>("#f")!.addEventListener("submit", (e) => {
    e.preventDefault();
    const url = (voile.querySelector("#url") as HTMLInputElement).value.trim();
    const cle = (voile.querySelector("#cle") as HTMLInputElement).value.trim();
    const erreur = voile.querySelector<HTMLElement>("#e")!;
    if (url && !/^https:\/\//i.test(url)) {
      erreur.textContent = "L'adresse doit commencer par https://";
      erreur.hidden = false;
      return;
    }
    if (/service_role|sb_secret_/i.test(cle) || cleEstServiceRole(cle)) {
      erreur.textContent = "Ceci est une clé d'administration. Utilisez la clé publique (anon ou publishable).";
      erreur.hidden = false;
      return;
    }
    enregistrerConfigCentrale(url, cle);
    voile.remove();
    ecranConnexion();
  });
}

/** Une clé au format JWT porte son rôle en clair dans sa partie centrale. */
function cleEstServiceRole(cle: string): boolean {
  try {
    const charge = cle.split(".")[1];
    if (!charge) return false;
    return (JSON.parse(atob(charge.replace(/-/g, "+").replace(/_/g, "/"))) as { role?: string }).role === "service_role";
  } catch {
    return false;
  }
}

/** Ré-authentification. Mode démonstration : code local. Base centrale : le
 * mot de passe de la personne, revérifié par le serveur. */
async function confirmerIdentite(session: Session, saisie: string): Promise<boolean> {
  if (session.mode === "central") return verifierMotDePasseCentral(session, saisie);
  return verifierCode(saisie);
}

function texteErreur(e: unknown): string {
  if (e instanceof ErreurCentrale) {
    if (e.nature === "session") {
      arreterSynchronisationContinue();
      seDeconnecter();
      document.querySelectorAll(".voile").forEach((v) => v.remove());
      ecranConnexion(e.message);
    }
    return e.message;
  }
  return "Erreur inattendue.";
}

// --- File d'attente ----------------------------------------------------------
// Aucun nom de client n'apparaît ici : c'est l'écran consulté d'un coup d'oeil,
// au guichet ou dans la rue, donc celui qui reste exposé aux regards.

type StatutSync = "inconnu" | "direct" | "local";

function ecranFile(session: Session) {
  if (session.mode === "central") ecranFileCentrale(session);
  else ecranFileLocale(session);
}

interface OptionsFile {
  statut: string;
  erreur?: string;
  /** Base centrale : nombre de dossiers membres en attente de validation. */
  dossiersTransmis?: number | null;
}

// Famille choisie dans la file : gardée quand la file se redessine (toutes
// les 20 secondes sur la base centrale).
let familleChoisie: Famille | "toutes" = "toutes";

function dessinerFile(session: Session, options: OptionsFile) {
  const central = session.mode === "central";
  const enAttente = alertes.filter((a) => !a.priseEnChargePar);

  app.innerHTML = `
    <div class="ecran">
      <div class="barre">
        <div>
          <div class="barre__titre">Alertes</div>
          <div class="barre__sous">${echapper(session.nom)}${central ? ` · conformité · ${echapper(session.agence)}` : ""}</div>
        </div>
        <div style="display:flex; gap:6px;">
          ${central ? "" : `<button class="barre__retour" id="poste" aria-label="Poste de conformité">⚙</button>`}
          <button class="barre__retour" id="quitter" aria-label="Se déconnecter">Quitter</button>
        </div>
      </div>
      <div class="corps">
        <div class="compteur">${enAttente.length} en attente sur ${alertes.length}</div>
        <div class="compteur" style="margin-top:-6px;">${echapper(options.statut)}</div>
        ${options.erreur ? `<div class="erreur">${echapper(options.erreur)}</div>` : ""}
        ${
          central
            ? `<button class="carte" id="dossiers">
                 <div class="carte__haut">
                   <span class="carte__titre">Dossiers membres à valider</span>
                   <span class="etat etat--transmis">${options.dossiersTransmis ?? "…"}</span>
                 </div>
                 <div class="carte__bas"><span>Transmis par les front officers</span></div>
               </button>`
            : ""
        }
        <div class="familles" id="familles" role="group" aria-label="Familles d'alertes"></div>
        <div id="liste"></div>
      </div>
    </div>
  `;

  app.querySelector("#poste")?.addEventListener("click", () => ecranReglagesPoste(session));
  app.querySelector("#quitter")!.addEventListener("click", quitter);
  app.querySelector("#dossiers")?.addEventListener("click", () => {
    ecranDossiers({ session, sortie: { libelle: "Alertes", action: () => ecranFile(session) } });
  });

  const liste = app.querySelector("#liste")!;
  if (alertes.length === 0) {
    liste.innerHTML = `<div class="vide"><div class="vide__titre">Aucune alerte</div><p>Rien ne vous attend.</p></div>`;
    return;
  }

  const presentes = FAMILLES.filter((f) => alertes.some((a) => familleDe(a.categorie) === f.id));
  if (familleChoisie !== "toutes" && !presentes.some((f) => f.id === familleChoisie)) familleChoisie = "toutes";
  const filtre = app.querySelector<HTMLElement>("#familles")!;
  filtre.innerHTML = presentes.length > 1
    ? [{ id: "toutes", libelle: "Toutes" }, ...presentes]
        .map((f) => {
          const n = f.id === "toutes" ? alertes.length : alertes.filter((a) => familleDe(a.categorie) === f.id).length;
          return `<button type="button" data-famille="${f.id}" aria-pressed="${familleChoisie === f.id}">${echapper(f.libelle)} (${n})</button>`;
        })
        .join("")
    : "";
  filtre.querySelectorAll<HTMLButtonElement>("[data-famille]").forEach((b) =>
    b.addEventListener("click", () => {
      familleChoisie = b.dataset.famille as Famille | "toutes";
      dessinerFile(session, options);
    }));

  liste.innerHTML = alertes
    .filter((a) => familleChoisie === "toutes" || familleDe(a.categorie) === familleChoisie)
    .map((a) => {
      const urgent = a.echeanceMinutes !== null && a.echeanceMinutes <= SEUIL_URGENCE_MINUTES;
      return `
      <button class="carte carte--${a.gravite}" data-id="${a.id}">
        <div class="carte__haut">
          <span class="carte__categorie">${echapper(a.categorie)}</span>
          ${badgeGravite(a.gravite)}
        </div>
        <div style="margin:2px 0 6px;">${pastilleFamille(familleDe(a.categorie))}</div>
        <div class="carte__bas">
          <span>Reçue il y a ${formaterDuree(a.recueIlYaMinutes)}</span>
          ${
            a.echeanceMinutes !== null
              ? `<span class="echeance ${urgent ? "echeance--urgent" : "echeance--normal"}">
                   Échéance dans ${formaterDuree(a.echeanceMinutes)}
                 </span>`
              : `<span>${a.priseEnChargePar ? "Prise en charge" : "Sans échéance"}</span>`
          }
        </div>
      </button>`;
    })
    .join("");

  liste.querySelectorAll<HTMLButtonElement>("[data-id]").forEach((b) => {
    b.addEventListener("click", () => demanderAcces(session, b.dataset.id!));
  });
}

// Mode démonstration : alertes locales, complétées par les correspondances de
// sanctions du poste de conformité quand il est joignable.
function ecranFileLocale(session: Session) {
  nouvelEcran();
  const libelle = (s: StatutSync) =>
    s === "direct"
      ? "Données en direct (poste de conformité)"
      : s === "local"
        ? "Données locales (poste non joignable)"
        : "Données locales";

  dessinerFile(session, { statut: libelle("inconnu") });

  // Synchronisation continue tant que cette file reste affichée : un agent
  // qui garde l'écran ouvert doit voir apparaître une nouvelle alerte sans
  // avoir à quitter et revenir. Le statut (direct/local) est affiché à
  // l'écran, jamais deviné silencieusement.
  //
  // La file n'est redessinée que si quelque chose a changé (statut, nombre
  // d'alertes), et ce redessin ne relance PAS la synchronisation : sinon
  // chaque résultat redessine, chaque redessin relance une tentative, et
  // sans poste configuré (réponse immédiate) l'application se fige dans une
  // boucle sans fin dès la connexion.
  let statut: StatutSync = "inconnu";
  let nombre = alertes.length;
  demarrerSynchronisationContinue((enDirect) => {
    if (!sessionActive()) return;
    const nouveau: StatutSync = enDirect ? "direct" : "local";
    if (nouveau === statut && alertes.length === nombre) return;
    statut = nouveau;
    nombre = alertes.length;
    dessinerFile(session, { statut: libelle(nouveau) });
  });
}

// Base centrale : la file est celle du serveur, commune à tous les agents de
// conformité. Elle se réactualise seule pour montrer ce que font les autres
// (lecture, prise en charge, dispositions).
function ecranFileCentrale(session: Session) {
  const numero = nouvelEcran();
  arreterSynchronisationContinue();
  let signature = "";
  let dossiersTransmis: number | null = null;

  const actualiser = async () => {
    try {
      const [recues, transmis] = await Promise.all([chargerAlertes(), compterDossiersTransmis()]);
      if (!estEcranCourant(numero)) return;
      dossiersTransmis = transmis;
      const s = JSON.stringify([recues, transmis]);
      if (s === signature) return;
      signature = s;
      alertes.splice(0, alertes.length, ...recues);
      const copieDu = copieServie();
      dessinerFile(session, { statut: copieDu ? `Base centrale · ${libelleCopie(copieDu)}` : `Base centrale · à jour à ${heureCourante()}`, dossiersTransmis });
    } catch (e) {
      const message = texteErreur(e);
      if (!estEcranCourant(numero)) return;
      signature = "";
      dessinerFile(session, { statut: "Base centrale", erreur: message, dossiersTransmis });
    }
  };

  // Les alertes locales de démonstration n'ont rien à faire dans une session
  // sur la base centrale.
  alertes.splice(0, alertes.length);
  dessinerFile(session, { statut: "Connexion à la base centrale…" });
  void actualiser();
  actualiserRegulierement(numero, () => void actualiser());
}

// --- Réglages du poste de conformité ------------------------------------------
// Adresse et jeton d'appairage (stocké dans <répertoire de données>/api-token.txt ;
// le desktop journalise seulement le chemin de ce fichier au démarrage) : sans les deux, aucune donnée en
// direct, et c'est volontaire, voir desktop/src-tauri/src/api.rs.

function ecranReglagesPoste(session: Session) {
  const voile = document.createElement("div");
  voile.className = "voile";
  voile.innerHTML = `
    <form class="feuille" id="f">
      <div class="feuille__titre">Poste de conformité</div>
      <p class="feuille__texte">
        Reçoit en direct les correspondances de sanctions détectées sur le poste, tant que l'adresse saisie reste joignable (Wi-Fi de l'agence, ou toute exposition mise en place par l'institution). Le jeton se trouve dans le fichier api-token.txt du répertoire de données du desktop, dont le chemin est indiqué dans les journaux au démarrage.
      </p>
      <p class="feuille__texte">
        Sur le réseau, le poste répond en <strong>HTTPS</strong> avec son propre certificat. Avant d'enregistrer, ouvrez une fois l'adresse du poste suivie de <code>/api/sante</code> dans le navigateur du téléphone, vérifiez que l'empreinte du certificat est celle affichée sur le poste (écran « À propos »), puis acceptez-le.
      </p>
      <label class="champ" for="adresse">Adresse du poste</label>
      <input class="saisie" id="adresse" placeholder="https://192.168.1.x:4737" value="${echapper(adressePosteEnregistree())}" />
      <div class="erreur" id="err-poste" hidden></div>
      <label class="champ" for="jeton">Jeton d'appairage</label>
      <input class="saisie" id="jeton" value="${echapper(jetonPosteEnregistre())}" />
      <div class="feuille__boutons">
        <button class="btn btn--primaire" type="submit">Enregistrer</button>
        <button class="btn" type="button" id="annuler">Fermer</button>
      </div>
    </form>
  `;
  document.body.appendChild(voile);

  voile.querySelector("#annuler")!.addEventListener("click", () => voile.remove());
  voile.querySelector<HTMLFormElement>("#f")!.addEventListener("submit", (e) => {
    e.preventDefault();
    const adresse = (voile.querySelector("#adresse") as HTMLInputElement).value.trim();
    // En clair, le jeton et les noms sous sanction traverseraient le Wi-Fi :
    // seule la boucle locale (démonstration sur le même appareil) l'accepte.
    if (adresse && !/^https:\/\//i.test(adresse) && !/^http:\/\/(localhost|127\.0\.0\.1)(:|\/|$)/i.test(adresse)) {
      const err = voile.querySelector<HTMLElement>("#err-poste")!;
      err.textContent = "L'adresse du poste doit commencer par https:// (le poste chiffre ses réponses sur le réseau).";
      err.hidden = false;
      return;
    }
    enregistrerAdressePoste(adresse);
    enregistrerJetonPoste((voile.querySelector("#jeton") as HTMLInputElement).value);
    voile.remove();
    ecranFile(session);
  });
}

// --- Ré-authentification avant ouverture -------------------------------------

function demanderAcces(session: Session, alerteId: string) {
  const central = session.mode === "central";
  const voile = document.createElement("div");
  voile.className = "voile";
  voile.innerHTML = `
    <form class="feuille" id="f">
      <div class="feuille__titre">Confirmer votre identité</div>
      <p class="feuille__texte">
        Le détail d'une alerte nomme un client. Confirmez avant affichage.
      </p>
      <label class="champ" for="code">${central ? "Votre mot de passe" : "Code"}</label>
      <input class="saisie" id="code" ${SAISIE_SECRETE} />
      <div class="erreur" id="e" hidden></div>
      <div class="feuille__boutons">
        <button class="btn btn--primaire" type="submit">Afficher l'alerte</button>
        <button class="btn" type="button" id="annuler">Annuler</button>
      </div>
    </form>
  `;
  document.body.appendChild(voile);
  const champ = voile.querySelector<HTMLInputElement>("#code")!;
  const erreur = voile.querySelector<HTMLElement>("#e")!;
  const bouton = voile.querySelector<HTMLButtonElement>("[type=submit]")!;
  champ.focus();

  voile.querySelector("#annuler")!.addEventListener("click", () => voile.remove());
  voile.querySelector<HTMLFormElement>("#f")!.addEventListener("submit", (e) => {
    e.preventDefault();
    bouton.disabled = true;
    erreur.hidden = true;
    void (async () => {
      try {
        if (!(await confirmerIdentite(session, champ.value))) {
          erreur.textContent = central ? "Mot de passe incorrect." : "Code incorrect.";
          erreur.hidden = false;
          champ.select();
          return;
        }
        // L'ouverture vaut accusé de lecture : c'est ce qui rend la diligence
        // démontrable au titre de l'article 19. Sur la base centrale, c'est
        // le serveur qui l'enregistre et qui journalise la consultation.
        let messageLecture = "";
        const alerte = alertes.find((a) => a.id === alerteId);
        if (!alerte) {
          voile.remove();
          ecranFile(session);
          return;
        }
        if (central) {
          const dejaLue = alerte.luePar !== null;
          alerte.luePar = (await ouvrirAlerteCentrale(alerteId)).luePar;
          messageLecture = dejaLue
            ? "Consultation portée au journal."
            : `Lecture enregistrée à ${heureCourante()} et portée au journal.`;
        } else if (!alerte.luePar) {
          alerte.luePar = `${session.nom} à ${heureCourante()}`;
          messageLecture = `Lecture enregistrée à ${heureCourante()} et portée au journal.`;
        }
        arreterSynchronisationContinue();
        voile.remove();
        ecranAlerte(session, alerteId, messageLecture);
      } catch (err) {
        erreur.textContent = texteErreur(err);
        erreur.hidden = false;
      } finally {
        bouton.disabled = false;
      }
    })();
  });
}

// --- Détail d'une alerte -----------------------------------------------------

function ecranAlerte(session: Session, alerteId: string, messageLecture = "") {
  const numero = nouvelEcran();
  const alerte = alertes.find((a) => a.id === alerteId);
  if (!alerte) {
    ecranFile(session);
    return;
  }

  const dejaPrises = new Set(alerte.actionsPrises.map((a) => a.code));

  app.innerHTML = `
    <div class="ecran">
      <div class="barre">
        <button class="barre__retour" id="retour">← Alertes</button>
        ${badgeGravite(alerte.gravite)}
      </div>
      <div class="corps">
        ${
          messageLecture
            ? `<div class="bloc" style="background:var(--accent-50);border-color:var(--accent-100);">
                 <div style="font-size:13px;color:var(--accent-800);">${echapper(messageLecture)}</div>
               </div>`
            : ""
        }

        <div class="bloc">
          <div class="client">${echapper(alerte.client)}</div>
          <div class="client__meta">${echapper(alerte.comptes)} · ${echapper(alerte.categorie)}</div>
          <div style="margin-top:6px;">${pastilleFamille(familleDe(alerte.categorie))}</div>
          <div class="montant" style="margin-top:10px;">${formaterFCFA(alerte.montant)}</div>
          ${
            alerte.echeanceMinutes !== null
              ? `<div class="client__meta" style="margin-top:6px;">
                   Échéance réglementaire dans
                   <span class="echeance ${alerte.echeanceMinutes <= SEUIL_URGENCE_MINUTES ? "echeance--urgent" : "echeance--normal"}">${formaterDuree(alerte.echeanceMinutes)}</span>
                 </div>`
              : ""
          }
          ${
            alerte.luePar || alerte.priseEnChargePar
              ? `<div class="client__meta" style="margin-top:6px;">
                   ${alerte.luePar ? `Première lecture : ${echapper(alerte.luePar)}` : ""}
                   ${alerte.priseEnChargePar ? `<br>Prise en charge : ${echapper(alerte.priseEnChargePar)}` : ""}
                 </div>`
              : ""
          }
        </div>

        <div class="bloc">
          <div class="bloc__titre">Pourquoi cette alerte</div>
          ${alerte.motifs
            .map((m, i) => `<div class="motif"><span class="motif__rang">${i + 1}</span><span>${echapper(m)}</span></div>`)
            .join("")}
          <div class="fondement" style="margin-top:12px;">${echapper(alerte.fondement)}</div>
        </div>

        ${session.mode === "central" && porteSurUnReseau(alerte.fondement) ? `<div id="reseau-central"><div class="bloc">Chargement du réseau de comptes…</div></div>` : ""}

        ${
          alerte.actionsPrises.length > 0
            ? `<div class="bloc">
                 <div class="bloc__titre">Dispositions déjà prises</div>
                 ${alerte.actionsPrises
                   .map(
                     (a) => `<div class="motif"><span>✓</span><span>${echapper(a.libelle)}<br>
                       <span style="font-size:12px;color:var(--gray-500);">${echapper(a.horodatage)} · ${echapper(a.motif)}</span></span></div>`
                   )
                   .join("")}
               </div>`
            : ""
        }

        ${session.mode === "central" && alerte.clientId ? `<div id="client-central"><div class="bloc">Chargement de la fiche client…</div></div>` : ""}

        <div class="bloc">
          <div class="bloc__titre">Instruction du dossier</div>
          <div class="actions">
            <button class="action" id="ouvrir-fiche-analyse">
              <span>Fiche d'analyse de soupçon<span class="action__note">Formulaire FECECAM, pré-rempli, modifiable</span></span>
              <span>›</span>
            </button>
            ${
              ficheRetientDeclarationCentif(alerte.id)
                ? `<button class="action" id="ouvrir-declaration">
                     <span>Déclaration CENTIF<span class="action__note">Retenue par la fiche d'analyse — article 79</span></span>
                     <span>›</span>
                   </button>`
                : ""
            }
          </div>
        </div>

        <div class="bloc">
          <div class="bloc__titre">Dispositions à effet immédiat</div>
          <div class="actions">
            ${ACTIONS.filter((a) => a.effetReel)
              .map(
                (a) => `<button class="action action--effet" data-action="${a.code}" ${dejaPrises.has(a.code) ? "disabled" : ""}>
                  <span>${a.libelle}<span class="action__note">${a.note}</span></span>
                  <span>›</span>
                </button>`
              )
              .join("")}
          </div>
        </div>

        <div class="bloc">
          <div class="bloc__titre">Conduite du dossier</div>
          <div class="actions">
            ${ACTIONS.filter((a) => !a.effetReel)
              .map(
                (a) => `<button class="action" data-action="${a.code}" ${dejaPrises.has(a.code) ? "disabled" : ""}>
                  <span>${a.libelle}<span class="action__note">${a.note}</span></span>
                  <span>›</span>
                </button>`
              )
              .join("")}
          </div>
        </div>
      </div>
    </div>
  `;

  app.querySelector("#retour")!.addEventListener("click", () => ecranFile(session));
  app.querySelectorAll<HTMLButtonElement>("[data-action]").forEach((b) => {
    b.addEventListener("click", () => {
      const action = ACTIONS.find((a) => a.code === b.dataset.action)!;
      confirmerAction(session, alerte, action);
    });
  });
  app.querySelector("#ouvrir-fiche-analyse")?.addEventListener("click", () => ouvrirFicheAnalyse(session, alerte));
  app.querySelector("#ouvrir-declaration")?.addEventListener("click", () => ouvrirDeclaration(session, alerte));

  const zoneReseau = app.querySelector<HTMLElement>("#reseau-central");
  if (zoneReseau) {
    chargerReseau(alerte.id)
      .then((g) => {
        if (!estEcranCourant(numero)) return;
        zoneReseau.innerHTML = blocReseau(g) || `<div class="bloc">Graphe du réseau : lancez « Analyser les opérations » sur un poste à jour.</div>`;
        if (g) brancherReseau(zoneReseau, g);
      })
      .catch((err: unknown) => {
        if (estEcranCourant(numero)) zoneReseau.innerHTML = `<div class="erreur">${echapper(texteErreur(err))}</div>`;
      });
  }

  if (session.mode === "central" && alerte.clientId) {
    chargerClient(alerte.clientId)
      .then((c) => blocsClient(c))
      .catch((err: unknown) => `<div class="erreur">${echapper(texteErreur(err))}</div>`)
      .then((html) => {
        const zone = app.querySelector("#client-central");
        if (zone && estEcranCourant(numero)) zone.innerHTML = html;
      });
  }
}

// Navigation entre les trois écrans du dossier (alerte → fiche d'analyse →
// déclaration), chacun revenant au précédent — jamais en cascade.
function ouvrirFicheAnalyse(session: Session, alerte: Alerte) {
  nouvelEcran();
  ecranFicheAnalyse(
    session,
    alerte,
    () => ecranAlerte(session, alerte.id),
    () => ouvrirDeclaration(session, alerte)
  );
}

function ouvrirDeclaration(session: Session, alerte: Alerte) {
  nouvelEcran();
  ecranDeclaration(session, alerte, () => ouvrirFicheAnalyse(session, alerte));
}

// --- Confirmation en deux temps ---------------------------------------------

const MOTIFS_COURANTS = [
  "Correspondance de sanctions à vérifier",
  "Schéma de collecte caractérisé",
  "Écart majeur avec le profil déclaré",
  "Dossier incomplet ou incohérent",
];

function confirmerAction(session: Session, alerte: Alerte, action: Action) {
  const central = session.mode === "central";
  const voile = document.createElement("div");
  voile.className = "voile";
  voile.innerHTML = `
    <form class="feuille" id="f">
      <div class="feuille__titre">${action.libelle}</div>
      <p class="feuille__texte">
        ${action.effetReel ? `Effet : ${action.note.toLowerCase()}.` : action.note + "."}
        ${action.fondement ? `<br><strong>${action.fondement}</strong>` : ""}
      </p>

      <label class="champ" for="motif">Motif</label>
      <select class="saisie" id="motif">
        ${MOTIFS_COURANTS.map((m) => `<option>${m}</option>`).join("")}
      </select>

      ${
        action.effetReel
          ? `<label class="champ" for="code">${central ? "Confirmez avec votre mot de passe" : "Confirmez votre identité"}</label>
             <input class="saisie" id="code" ${SAISIE_SECRETE} />`
          : ""
      }
      <div class="erreur" id="e" hidden></div>

      <div class="feuille__boutons">
        <button class="btn ${action.effetReel ? "btn--danger" : "btn--primaire"}" type="submit">
          ${action.effetReel ? "Confirmer la disposition" : "Confirmer"}
        </button>
        <button class="btn" type="button" id="annuler">Annuler</button>
      </div>
    </form>
  `;
  document.body.appendChild(voile);
  const erreur = voile.querySelector<HTMLElement>("#e")!;
  const bouton = voile.querySelector<HTMLButtonElement>("[type=submit]")!;

  voile.querySelector("#annuler")!.addEventListener("click", () => voile.remove());
  voile.querySelector<HTMLFormElement>("#f")!.addEventListener("submit", (e) => {
    e.preventDefault();
    bouton.disabled = true;
    erreur.hidden = true;
    void (async () => {
      try {
        if (action.effetReel) {
          const code = voile.querySelector<HTMLInputElement>("#code")!;
          if (!(await confirmerIdentite(session, code.value))) {
            erreur.textContent = central ? "Mot de passe incorrect." : "Code incorrect.";
            erreur.hidden = false;
            code.select();
            return;
          }
        }

        const motif = voile.querySelector<HTMLSelectElement>("#motif")!.value;
        let horodatage = heureCourante();
        if (central) {
          // Le serveur vérifie le rôle, refuse une disposition déjà prise par
          // un autre agent, et l'inscrit au journal avec son auteur.
          const prise = await agirCentrale(alerte.id, action, motif);
          alerte.actionsPrises.push(prise);
          horodatage = prise.horodatage;
        } else {
          alerte.actionsPrises.push({ code: action.code, libelle: action.libelle, horodatage, motif });
        }
        if (action.code === "prendre_en_charge") alerte.priseEnChargePar = session.nom;

        voile.remove();
        ecranConfirmation(session, alerte, action, horodatage, motif);
      } catch (err) {
        erreur.textContent = texteErreur(err);
        erreur.hidden = false;
      } finally {
        bouton.disabled = false;
      }
    })();
  });
}

// --- Confirmation ------------------------------------------------------------

function ecranConfirmation(
  session: Session,
  alerte: Alerte,
  action: Action,
  horodatage: string,
  motif: string
) {
  nouvelEcran();
  app.innerHTML = `
    <div class="ecran">
      <div class="barre">
        <div class="barre__titre">Disposition enregistrée</div>
      </div>
      <div class="corps">
        <div class="recu">
          <div class="recu__marque">✓</div>
          <div class="recu__titre">${action.libelle}</div>
          <div class="recu__texte">${echapper(alerte.client)}</div>
          <div class="recu__texte">${echapper(motif)}</div>
          <div class="recu__trace">
            ${session.mode === "central" ? echapper(horodatage) : `${echapper(horodatage)} · ${echapper(session.nom)}`}<br>
            ${
              session.mode === "central"
                ? "Inscrite au journal de la base centrale (canal : mobile)"
                : "Mention « prise depuis mobile » portée au journal du dossier"
            }
            ${action.fondement ? `<br>${action.fondement}` : ""}
          </div>
        </div>
        <div style="display:grid;gap:8px;">
          <button class="btn btn--primaire" id="revenir">Revenir à l'alerte</button>
          <button class="btn" id="file">Retour à la file</button>
        </div>
      </div>
    </div>
  `;
  app.querySelector("#revenir")!.addEventListener("click", () => ecranAlerte(session, alerte.id));
  app.querySelector("#file")!.addEventListener("click", () => ecranFile(session));
}

/** Message en bas de l'écran, fermé par un toucher ou après 12 secondes. */
function alerteBreve(texte: string) {
  const b = document.createElement("div");
  b.className = "bulle-info bulle-info--longue";
  b.setAttribute("role", "status");
  b.textContent = texte;
  b.addEventListener("click", () => b.remove());
  document.body.appendChild(b);
  setTimeout(() => b.remove(), 12000);
}

// --- Démarrage ---------------------------------------------------------------

definirRetourConnexion((message) => {
  seDeconnecter();
  ecranConnexion(message);
});

brancherBoutonRetour();
installerProtections();

// Inactivité : même délai que le verrouillage du poste (verrouillage.ts du
// desktop, 5 minutes). Sur un téléphone, qui se perd et se prête, la session
// est fermée : il faut retaper le mot de passe et le code à 6 chiffres.
const DELAI_INACTIVITE_MS = 5 * 60 * 1000;
let derniereActivite = Date.now();
for (const evenement of ["pointerdown", "keydown", "touchstart", "scroll"]) {
  window.addEventListener(evenement, () => (derniereActivite = Date.now()), { passive: true, capture: true });
}
function verifierInactivite() {
  if (!sessionActive() || decompteEnCours) return;
  if (Date.now() - derniereActivite < DELAI_INACTIVITE_MS) return;
  arreterSynchronisationContinue();
  tracerActe("deconnexion", "session", "inactivité de 5 minutes");
  fermerSessionCentrale();
  seDeconnecter();
  ecranConnexion("Session fermée après 5 minutes sans activité. Reconnectez-vous.");
}
window.setInterval(verifierInactivite, 15_000);
// Retour sur l'application après l'avoir quittée : contrôle immédiat.
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) verifierInactivite();
});

// Le jeton du poste est lu dans le coffre (Keystore Android) avant le
// premier écran : les écrans le lisent ensuite sans attendre.
void ouvrirCoffre([CLE_JETON_POSTE, CLE_ATTENTE, CLE_COPIES, CLE_IDENTITES], [CLE_SESSION]).finally(() => {
  // File d'attente dans le coffre chiffré (Keystore dans l'APK, WebCrypto
  // dans un navigateur).
  utiliserStockage({ getItem: (cle) => lireSecret(cle) || null, setItem: (cle, valeur) => ecrireSecret(cle, valeur) });
  const session = sessionActive();
  if (session && session.mode === "demo" && !demoPermise()) {
    seDeconnecter();
    ecranConnexion();
  } else if (session) accueil(session);
  else ecranConnexion();
});

// Dans l'APK Android, les fichiers de l'application sont déjà dans le paquet :
// elle s'ouvre hors ligne sans Service Worker, et la WebView ne lui laisserait
// de toute façon pas intercepter les requêtes.
if ("serviceWorker" in navigator && !estNatif()) {
  window.addEventListener("load", () => {
    navigator.serviceWorker.register("/sw.js").catch(() => {
      /* l'application reste utilisable sans installation */
    });
  });
}

bandeauSync(nombreEnAttente);
