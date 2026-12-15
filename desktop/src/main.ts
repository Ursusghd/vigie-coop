import { oublierInstruction } from "./views/central/instruction";
import { lireAlertes, lireDossiers, verifierSession } from "./central-api";
import { listerAlertesProfil } from "./profilage-api";
import { CLE_ALERTES_VUES } from "./views/conformite/profilage";
// Sous-ensembles latin uniquement (langue de l'interface : français).
// Les autres alphabets embarqués par défaut (cyrillique, grec, vietnamien...)
// n'ont aucun usage ici et alourdissent l'application pour rien.
import { renderPpeCentral } from "./views/central/ppe";
import { invoke } from "@tauri-apps/api/core";
import { renderAdministrationLocale, renderComptes, renderRapportActivite } from "./views/central/administration";
import "@fontsource/inter/latin-400.css";
import "@fontsource/inter/latin-500.css";
import "@fontsource/inter/latin-600.css";
import "@fontsource/inter/latin-700.css";
import "@fontsource/inter/latin-ext-400.css";
import "@fontsource/inter/latin-ext-500.css";
import "@fontsource/inter/latin-ext-600.css";
import "@fontsource/inter/latin-ext-700.css";

import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/layout.css";
import "./styles/components.css";
import "./styles/login.css";

import { registerRoute, onRouteChange, startRouter, navigate } from "./router";
import { renderAlertes } from "./views/alertes";
import { renderTableauBord } from "./views/front/tableau-bord";
import { renderListeMembres } from "./views/front/liste-membres";
import { renderFicheMembre } from "./views/front/fiche-membre";
import { renderHistorique } from "./views/front/historique";
import { renderTableauBordConformite } from "./views/conformite/tableau-bord";
import { renderValidationListe } from "./views/conformite/validation-liste";
import { renderValidationDetail } from "./views/conformite/validation-detail";
import { renderRepertoire } from "./views/conformite/repertoire";
import { renderFicheClient } from "./views/conformite/fiche-client";
import { renderDossierAlerte } from "./views/conformite/dossier-alerte";
import { renderFicheAnalyse } from "./views/conformite/fiche-analyse";
import { renderDeclarationSoupcon } from "./views/conformite/declaration-soupcon";
import { renderDeclaration } from "./views/conformite/declaration";
import { renderSanctions } from "./views/conformite/sanctions";
import { renderRapprochements } from "./views/conformite/rapprochements";
import { renderRapports } from "./views/conformite/rapports";
import { renderJournal } from "./views/conformite/journal";
import { renderImports } from "./views/conformite/imports";
import { renderProfilage } from "./views/conformite/profilage";
import { renderRegles } from "./views/conformite/regles";
import { renderCatalogue } from "./views/conformite/catalogue";
import { etapeAlerte, oublierAnalyse, renderAccueilCentral, renderAlerteCentrale, renderAlertesCentrales } from "./views/central/alertes";
import { renderClientCentral, renderClientsCentraux } from "./views/central/clients";
import { renderDossierCentral, renderDossiersCentraux, renderPiecesCentrales } from "./views/central/dossiers";
import { renderChangementMotDePasse, renderLogin } from "./views/login";
import { seDeconnecter, sessionActive, synchroniserSession, type Role, type Session } from "./auth";
import { surveillerInactivite, arreterSurveillance } from "./verrouillage";
import logoUrl from "./assets/icon-source.svg";
import { changerHorsLigne } from "./mode";
import { installerProtections } from "./erreurs";

interface NavItem {
  path: string;
  label: string;
  badge?: () => number;
}

// Compte local du poste (secours) : uniquement les écrans branchés sur les
// moteurs du poste. Les dossiers membres et la file commune des alertes
// demandent un compte de la base centrale.
const NAV_PAR_ROLE: Record<Role, NavItem[]> = {
  front: [{ path: "/front/tableau-bord", label: "Dossiers membres" }],
  conformite: [
    { path: "/sanctions", label: "Listes des sanctions" },
    { path: "/rapprochements", label: "Rapprochements" },
    { path: "/profilage", label: "Profilage", badge: () => compteurs.profilage },
    { path: "/regles", label: "Règles Coopec" },
    { path: "/imports", label: "Import données" },
  ],
  superadmin: [
    { path: "/journal", label: "Journal des actions" },
    { path: "/comptes", label: "Comptes" },
    { path: "/rapport-activite", label: "Rapport d'activité" },
  ],
};

// Compte de la base centrale : mêmes données que sur les téléphones. Les écrans
// parcours réservés au compte central ne sont pas proposés aux comptes locaux.
const NAV_CENTRALE: Record<Role, NavItem[]> = {
  front: [
    { path: "/front/tableau-bord", label: "Dossiers membres", badge: () => compteurs.retours },
    { path: "/front/pieces", label: "Pièces des clients" },
  ],
  conformite: [
    { path: "/conformite/tableau-bord", label: "Tableau de bord" },
    { path: "/alertes", label: "Alertes", badge: () => compteurs.alertes },
    { path: "/validation", label: "Validation", badge: () => compteurs.validation },
    { path: "/clients", label: "Clients" },
    { path: "/sanctions", label: "Listes des sanctions" },
    { path: "/ppe", label: "PPE" },
    { path: "/rapprochements", label: "Rapprochements" },
    { path: "/profilage", label: "Profilage", badge: () => compteurs.profilage },
    { path: "/regles", label: "Règles Coopec" },
    { path: "/imports", label: "Import données" },
  ],
  superadmin: [
    { path: "/journal", label: "Journal des actions" },
    { path: "/comptes", label: "Comptes" },
    { path: "/rapport-activite", label: "Rapport d'activité" },
  ],
};

// Pastilles des onglets, comme pour de nouveaux messages :
// - conformité : dossiers transmis par les front officers, à valider ;
// - front officer : dossiers validés ou renvoyés depuis sa dernière visite.
const compteurs = { validation: 0, retours: 0, alertes: 0, profilage: 0 };
let minuterieCompteurs: number | undefined;
let signalCompteurs: () => void = () => undefined;
const cleVus = (s: Session) => `vigiecoop.dossiers-vus.${s.identifiant}`;

async function actualiserCompteurs(session: Session, cheminCourant: () => string) {
  if (session.role === "superadmin") return;
  if (session.role === "conformite") {
    // Alertes du moteur du poste (imports) apparues depuis la dernière visite
    // de l'écran Profilage.
    try {
      const vu = localStorage.getItem(CLE_ALERTES_VUES);
      const locales = await listerAlertesProfil();
      compteurs.profilage = cheminCourant().startsWith("/profilage") ? 0
        : locales.filter((a) => a.statut === "ouverte" && (vu === null || a.detecteLe > vu)).length;
    } catch { /* moteur indisponible : pastille inchangée */ }
    if (session.centrale) {
      try {
        // File commune : alertes à instruire pas encore lues.
        const file = await lireAlertes(true);
        compteurs.alertes = file.filter((a) => !a.lue_par_nom && etapeAlerte(a) === "a_instruire").length;
      } catch { /* sans réseau ni copie */ }
    }
    renderNav(session, cheminCourant());
  }
  if (!session.centrale) return;
  try {
    const dossiers = await lireDossiers(true);
    if (session.role === "conformite") {
      compteurs.validation = dossiers.filter((d) => d.statut === "transmis").length;
    } else {
      const decides = dossiers.filter((d) => (d.statut === "valide" || d.statut === "renvoye") && d.decide_le);
      const dernier = decides.reduce((max, d) => (d.decide_le! > max ? d.decide_le! : max), "");
      if (cheminCourant().startsWith("/front/tableau-bord")) {
        if (dernier) localStorage.setItem(cleVus(session), dernier);
        compteurs.retours = 0;
      } else {
        const vu = localStorage.getItem(cleVus(session));
        // Première connexion sur ce poste : rien n'est « nouveau ».
        if (vu === null) {
          localStorage.setItem(cleVus(session), dernier);
          compteurs.retours = 0;
        } else {
          compteurs.retours = decides.filter((d) => d.decide_le! > vu).length;
        }
      }
    }
    renderNav(session, cheminCourant());
  } catch {
    // Sans réseau ni copie : les pastilles gardent leur dernière valeur.
  }
}

const ACCUEIL_PAR_ROLE: Record<Role, string> = {
  front: "/front/tableau-bord",
  conformite: "/conformite/tableau-bord",
  superadmin: "/journal",
};

const NOM_ROLE: Record<Role, string> = {
  front: "Front officer",
  conformite: "Conformité",
  superadmin: "Superadmin",
};

function echapperHtml(texte: string): string {
  return texte.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

function afficherLogin(avis = "") {
  oublierInstruction();
  const app = document.getElementById("app")!;
  app.innerHTML = `<div id="login-root"></div>`;
  void renderLogin(app.querySelector("#login-root")!, (session) => {
    afficherApplication(session);
  }, undefined, avis);
}

// Le même compte vient de se connecter sur un autre ordinateur : la session
// de ce poste est déjà fermée côté serveur. Une fenêtre bloquante prévient
// l'agent, avec un décompte de 30 secondes, puis l'écran de connexion
// (identifiant, mot de passe, code à 6 chiffres) revient.
const DECOMPTE_DECONNEXION_S = 30;
let decompteEnCours = false;

window.addEventListener("vigie:session-remplacee", () => {
  if (decompteEnCours) return;
  decompteEnCours = true;
  arreterSurveillance();
  let reste = DECOMPTE_DECONNEXION_S;
  const voile = document.createElement("div");
  voile.className = "verrouillage deconnexion-forcee";
  voile.setAttribute("role", "alertdialog");
  voile.setAttribute("aria-modal", "true");
  voile.setAttribute("aria-labelledby", "deconnexion-titre");
  voile.innerHTML = `
    <div class="verrouillage__carte deconnexion-forcee__carte">
      <div class="verrouillage__titre" id="deconnexion-titre">Vous avez été déconnecté</div>
      <p class="verrouillage__texte">Votre compte vient de se connecter sur un autre ordinateur. Cette session est fermée : plus aucune action n'est possible ici.</p>
      <div class="deconnexion-forcee__urgence">Si ce n'est pas vous qui vous êtes connecté, <strong>appelez en urgence le superadmin</strong> : quelqu'un utilise peut-être votre compte.</div>
      <div class="deconnexion-forcee__decompte" aria-live="polite">Retour à l'écran de connexion dans <strong id="decompte">${reste}</strong> s</div>
      <button class="btn btn--primary" id="reconnecter">Revenir à la connexion maintenant</button>
    </div>`;
  document.body.appendChild(voile);
  const terminer = () => {
    window.clearInterval(minuterie);
    voile.remove();
    decompteEnCours = false;
    void seDeconnecter().then(() => afficherLogin());
  };
  const minuterie = window.setInterval(() => {
    reste -= 1;
    const compteur = voile.querySelector("#decompte");
    if (compteur) compteur.textContent = String(reste);
    if (reste <= 0) terminer();
  }, 1000);
  voile.querySelector<HTMLButtonElement>("#reconnecter")!.addEventListener("click", terminer);
});

// Vérification toutes les 5 secondes, pour qu'une connexion ailleurs se voie
// tout de suite et non à la prochaine action de l'agent.
window.setInterval(() => {
  if (sessionActive()?.centrale && !decompteEnCours) void verifierSession().catch(() => undefined);
}, 5000);

function buildShell(session: Session): HTMLElement {
  const app = document.getElementById("app")!;
  app.innerHTML = `
    <div class="shell shell--${session.role}">
      <div class="statusbar">
        <button class="statusbar__retour" id="retour-ecran" type="button" title="Revenir à l'écran précédent" aria-label="Revenir à l'écran précédent" hidden>←</button>
        <span class="statusbar__item statusbar__agence">VIGIE-Coop${session.agence ? ` · ${echapperHtml(session.agence)}` : ""}</span>
        <span class="statusbar__spacer"></span>
        <span class="statusbar__item" id="statut-reseau"></span>
        <span class="statusbar__item" id="statut-sync"></span>
      </div>
      <div class="body">
        <nav class="sidebar">
          <div class="sidebar__brand">
            <img src="${logoUrl}" alt="VIGIE-Coop" class="sidebar__logo" />
          </div>
          <div class="sidebar__nav" id="nav"></div>
          <div class="sidebar__spacer"></div>
          <div class="sidebar__divider"></div>
          <button class="sidebar__link" id="deconnexion">Se déconnecter</button>
          <div class="sidebar__user">
            <div class="sidebar__user-name">${echapperHtml(session.nom)}</div>
            <div class="sidebar__user-role">${NOM_ROLE[session.role]}${session.agence ? ` · ${echapperHtml(session.agence)}` : ""}</div>
          </div>
        </nav>
        <main class="content" id="content"></main>
      </div>
    </div>
  `;

  void majBarreEtat(app);

  app.querySelector("#deconnexion")?.addEventListener("click", () => {
    arreterSurveillance();
    void seDeconnecter().then(() => afficherLogin());
  });

  return app;
}

interface EtatCentrale {
  configuree: boolean;
  enLigne: boolean | null;
  actesEnAttente: number;
  derniereAnalyse: string | null;
  bilanAnalyse: string | null;
}

/** Base centrale : en ligne ou non, actes en attente d'envoi, dernière
 * analyse automatique. Le suivi tourne côté Rust (lib.rs, suivre_centrale) ;
 * l'écran le relit toutes les 15 secondes. */
interface EtatHorsLigne {
  horsLigne: boolean;
  copieDu: string | null;
  enAttente: number;
  refuses: number;
}

/** « données du 13/12 à 22h40 » */
function dateCopie(iso: string): string {
  const d = new Date(iso);
  const jour = d.toLocaleDateString("fr-FR", { day: "2-digit", month: "2-digit" });
  const heure = `${String(d.getHours()).padStart(2, "0")}h${String(d.getMinutes()).padStart(2, "0")}`;
  return `données du ${jour} à ${heure}`;
}

// Barre d'état : jamais « injoignable » ni « connexion coupée ». Sans réseau,
// le poste continue sur sa copie ; on montre au plus les actions en attente
// d'envoi et la date de la copie, en gris.
function suivreBaseCentrale(racine: HTMLElement) {
  const reseau = racine.querySelector<HTMLElement>("#statut-reseau");
  const sync = racine.querySelector<HTMLElement>("#statut-sync");
  let refusesVus = 0;
  const maj = async () => {
    if (!reseau?.isConnected) return window.clearInterval(minuterie);
    let etat: EtatCentrale;
    let hl: EtatHorsLigne = { horsLigne: false, copieDu: null, enAttente: 0, refuses: 0 };
    try {
      etat = await invoke<EtatCentrale>("etat_centrale");
      hl = await invoke<EtatHorsLigne>("etat_hors_ligne").catch(() => hl);
    } catch {
      return;
    }
    const sansReseau = hl.horsLigne || etat.enLigne === false;
    changerHorsLigne(etat.configuree && sansReseau);
    const enAttente = hl.enAttente + (etat.actesEnAttente ?? 0);
    const morceaux: string[] = [];
    if (!etat.configuree) morceaux.push("Disponible hors ligne");
    else if (!sansReseau && etat.enLigne) morceaux.push(`<span class="statusbar__dot statusbar__dot--ok"></span> Synchronisé`);
    if (enAttente > 0) morceaux.push(`${enAttente} action${enAttente > 1 ? "s" : ""} en attente d'envoi`);
    if (sansReseau && hl.copieDu) morceaux.push(`<span style="color:var(--gray-500, #6b7280);">${dateCopie(hl.copieDu)}</span>`);
    if (hl.refuses > refusesVus) {
      const n = hl.refuses - refusesVus;
      morceaux.push(`${n} acte${n > 1 ? "s" : ""} refusé${n > 1 ? "s" : ""} à l'envoi, voir le journal`);
      refusesVus = hl.refuses;
    }
    reseau.innerHTML = morceaux.join(" · ");
    reseau.classList.remove("statusbar__item--alerte");
    if (sync) {
      sync.textContent = etat.derniereAnalyse
        ? `Analyse automatique à ${new Date(etat.derniereAnalyse).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}${etat.bilanAnalyse ? ` : ${etat.bilanAnalyse}` : ""}`
        : "Filtrage local actif";
    }
  };
  const minuterie = window.setInterval(() => void maj(), 5_000);
  void maj();
}

async function majBarreEtat(racine: HTMLElement) {
  // Barre d'état : seulement la connexion et la synchronisation.
  suivreBaseCentrale(racine);
}

const routesLocalesIndisponibles = new Set(["/conformite/tableau-bord", "/rapports", "/alertes", "/alerte", "/clients", "/client", "/validation", "/validation/dossier",
  "/front/tableau-bord", "/front/membre", "/front/membres", "/front/historique", "/declaration",
  "/fiche-analyse", "/declaration-centif"
]);

function renderNav({ role, centrale }: Session, activePath: string) {
  const navEl = document.getElementById("nav");
  if (!navEl) return;

  navEl.innerHTML = (centrale ? NAV_CENTRALE : NAV_PAR_ROLE)[role]
    .filter(item => centrale || !routesLocalesIndisponibles.has(item.path))
    .map(
      (item) => `
    <button class="sidebar__link${estNavigationActive(item.path, activePath) ? " is-active" : ""}" data-path="${item.path}">
      <span>${item.label}</span>
      ${item.badge && item.badge() > 0 ? `<span class="sidebar__badge">${item.badge()}</span>` : ""}
    </button>
  `
    )
    .join("");

  navEl.querySelectorAll<HTMLElement>("[data-path]").forEach((btn) => {
    btn.addEventListener("click", () => navigate(btn.dataset.path!));
  });
}

function estNavigationActive(itemPath: string, activePath: string): boolean {
  if (activePath === itemPath || activePath.startsWith(itemPath + "/")) return true;
  if (itemPath === "/alertes" && activePath === "/alerte") return true;
  if (itemPath === "/clients" && activePath === "/client") return true;
  return false;
}

function afficherApplication(session: Session) {
  if (session.changerMotDePasse) {
    const app = document.getElementById("app")!;
    app.innerHTML = `<div id="login-root"></div>`;
    renderChangementMotDePasse(app.querySelector("#login-root")!, () => {
      afficherApplication({ ...session, changerMotDePasse: false });
    });
    return;
  }
  oublierInstruction();
  buildShell(session);

  // Routes agent de conformité
  registerRoute("/conformite/tableau-bord", renderTableauBordConformite);
  registerRoute("/alertes", renderAlertes);
  registerRoute("/alerte", renderDossierAlerte);
  registerRoute("/fiche-analyse", renderFicheAnalyse);
  registerRoute("/declaration-centif", renderDeclarationSoupcon);
  registerRoute("/validation", renderValidationListe);
  registerRoute("/validation/dossier", renderValidationDetail);
  registerRoute("/clients", renderRepertoire);
  registerRoute("/client", renderFicheClient);
  registerRoute("/declaration", renderDeclaration);
  registerRoute("/sanctions", renderSanctions);
  registerRoute("/rapprochements", renderRapprochements);
  registerRoute("/imports", renderImports);
  registerRoute("/profilage", renderProfilage);
  registerRoute("/regles", renderRegles);
  registerRoute("/catalogue", renderCatalogue);
  registerRoute("/rapports", renderRapports);
  registerRoute("/journal", renderJournal);
  registerRoute("/comptes", renderAdministrationLocale);
  registerRoute("/rapport-activite", renderAdministrationLocale);

  // Routes front officer
  registerRoute("/front/tableau-bord", renderTableauBord);
  registerRoute("/front/membres", renderListeMembres);
  registerRoute("/front/membre", renderFicheMembre);
  registerRoute("/front/historique", renderHistorique);

  for (const route of routesLocalesIndisponibles) {
    registerRoute(route, (conteneur) => {
      conteneur.innerHTML = '<div class="empty">Ce parcours nécessite un compte agent.</div>';
    });
  }

  if (session.centrale) {
    oublierAnalyse();
    registerRoute("/conformite/tableau-bord", renderAccueilCentral);
    registerRoute("/alertes", renderAlertesCentrales);
    registerRoute("/alerte", renderAlerteCentrale);
    registerRoute("/validation", renderDossiersCentraux);
    registerRoute("/validation/dossier", renderDossierCentral);
    registerRoute("/clients", renderClientsCentraux);
    registerRoute("/ppe", renderPpeCentral);
    registerRoute("/client", renderClientCentral);
    registerRoute("/front/tableau-bord", renderDossiersCentraux);
    registerRoute("/front/membre", renderDossierCentral);
    registerRoute("/front/pieces", renderPiecesCentrales);
    registerRoute("/comptes", renderComptes);
    registerRoute("/rapport-activite", renderRapportActivite);
    // Instruction d'une alerte centrale : fiche d'analyse et déclaration
    // CENTIF, préparées depuis le dossier (views/central/instruction.ts).
    registerRoute("/fiche-analyse", renderFicheAnalyse);
    registerRoute("/declaration-centif", renderDeclarationSoupcon);
  }

  // Flèche de retour : les écrans visités depuis la connexion, pour revenir
  // au précédent quel que soit le chemin pris (menu, dossier, fiche…).
  const pile: string[] = [];
  const retour = document.getElementById("retour-ecran") as HTMLButtonElement | null;
  retour?.addEventListener("click", () => { if (pile.length > 1) history.back(); });
  onRouteChange((path) => {
    if (pile.length > 1 && pile[pile.length - 2] === path) pile.pop();
    else if (pile[pile.length - 1] !== path) pile.push(path);
    if (retour) retour.hidden = pile.length < 2;
    renderNav(session, path);
    if (/^\/(front\/tableau-bord|validation|alertes|alerte|profilage)/.test(path)) void actualiserCompteurs(session, chemin);
  });
  const chemin = () => window.location.hash.replace(/^#/, "");
  window.clearInterval(minuterieCompteurs);
  compteurs.validation = 0;
  compteurs.retours = 0;
  void actualiserCompteurs(session, chemin);
  minuterieCompteurs = window.setInterval(() => void actualiserCompteurs(session, chemin), 60_000);
  window.removeEventListener("vigie:compteurs", signalCompteurs);
  signalCompteurs = () => void actualiserCompteurs(session, chemin);
  window.addEventListener("vigie:compteurs", signalCompteurs);

  const content = document.getElementById("content")!;
  navigate(
    session.centrale ? ACCUEIL_PAR_ROLE[session.role]
      : session.role === "superadmin" ? "/comptes"
      : session.role === "conformite" ? "/profilage"
      : ACCUEIL_PAR_ROLE[session.role],
  );
  startRouter(content);
  surveillerInactivite();
  if (session.avertissement) afficherAvertissement(session.avertissement);
}

/** Bandeau bref en haut de l'écran, fermé par un clic. */
function afficherAvertissement(texte: string) {
  const bandeau = document.createElement("div");
  bandeau.className = "avertissement-global";
  bandeau.setAttribute("role", "status");
  bandeau.textContent = texte;
  bandeau.title = "Cliquer pour fermer";
  bandeau.addEventListener("click", () => bandeau.remove());
  document.body.appendChild(bandeau);
  setTimeout(() => bandeau.remove(), 15000);
}

async function bootstrap() {
  installerProtections();
  const session = await synchroniserSession();
  if (session) {
    afficherApplication(session);
  } else {
    afficherLogin();
  }
}

window.addEventListener("DOMContentLoaded", () => void bootstrap());
