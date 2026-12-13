import { verifierSession } from "./central-api";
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
import { renderAssistant } from "./views/conformite/assistant";
import { oublierAnalyse, renderAccueilCentral, renderAlerteCentrale, renderAlertesCentrales } from "./views/central/alertes";
import { renderClientCentral, renderClientsCentraux } from "./views/central/clients";
import { renderDossierCentral, renderDossiersCentraux, renderPiecesCentrales } from "./views/central/dossiers";
import { renderLogin } from "./views/login";
import { alertes, dossiers } from "./data/mock";
import { seDeconnecter, sessionActive, synchroniserSession, type Role, type Session } from "./auth";
import { surveillerInactivite, arreterSurveillance } from "./verrouillage";
import logoUrl from "./assets/icon-source.svg";
import { etatSources } from "./identity-api";
import { changerHorsLigne, chargerEtatApplication, etatApplication, exemplesAutorises } from "./mode";
import { installerProtections } from "./erreurs";
import { renderPoste } from "./views/poste";

interface NavItem {
  path: string;
  label: string;
  badge?: () => number;
}

const NAV_PAR_ROLE: Record<Role, NavItem[]> = {
  front: [
    { path: "/front/tableau-bord", label: "Tableau de bord" },
    { path: "/front/membres", label: "Nouveaux membres", badge: () => dossiers.filter((d) => d.statut === "a_completer").length },
    { path: "/front/historique", label: "Mes dossiers transmis" },
  ],
  conformite: [
    { path: "/conformite/tableau-bord", label: "Tableau de bord" },
    { path: "/alertes", label: "Alertes", badge: () => alertes.filter((a) => !a.luePar).length },
    { path: "/validation", label: "Validation", badge: () => dossiers.filter((d) => d.statut === "en_attente_validation").length },
    { path: "/clients", label: "Clients" },
    { path: "/sanctions", label: "Listes" },
    { path: "/rapprochements", label: "Rapprochements" },
    { path: "/profilage", label: "Profilage" },
    { path: "/regles", label: "Règles Coopec" },
    { path: "/imports", label: "Import données" },
    { path: "/rapports", label: "Rapports" },
  ],
  superadmin: [
    { path: "/journal", label: "Journal des actions" },
    { path: "/comptes", label: "Comptes" },
    { path: "/rapport-activite", label: "Rapport d'activité" },
    { path: "/poste", label: "Poste : sauvegarde" },
  ],
};

// Compte de la base centrale : mêmes données que sur les téléphones. Les écrans
// de démonstration (exemples écrits dans le code) ne sont pas proposés.
const NAV_CENTRALE: Record<Role, NavItem[]> = {
  front: [
    { path: "/front/tableau-bord", label: "Dossiers membres" },
    { path: "/front/pieces", label: "Pièces des clients" },
  ],
  conformite: [
    { path: "/conformite/tableau-bord", label: "Tableau de bord" },
    { path: "/alertes", label: "Alertes" },
    { path: "/validation", label: "Validation" },
    { path: "/clients", label: "Clients" },
    { path: "/sanctions", label: "Listes" },
    { path: "/ppe", label: "PPE" },
    { path: "/rapprochements", label: "Rapprochements" },
    { path: "/profilage", label: "Profilage" },
    { path: "/regles", label: "Règles Coopec" },
    { path: "/imports", label: "Import données" },
  ],
  superadmin: [
    { path: "/journal", label: "Journal des actions" },
    { path: "/comptes", label: "Comptes" },
    { path: "/rapport-activite", label: "Rapport d'activité" },
    { path: "/poste", label: "Poste : sauvegarde" },
  ],
};

// Écrans du compte local qui ne montrent que des exemples écrits dans le
// code (data/mock.ts) : proposés en démonstration seulement. Hors
// démonstration, le compte local (secours hors ligne) ne garde que les
// écrans branchés sur les moteurs du poste.
const ECRANS_EXEMPLES = new Set([
  "/conformite/tableau-bord",
  "/validation",
  "/clients",
  "/rapports",
  "/front/tableau-bord",
  "/front/membres",
  "/front/historique",
]);

function navigationLocale(role: Role): NavItem[] {
  const items = NAV_PAR_ROLE[role];
  if (exemplesAutorises()) return items;
  const reels = items.filter((item) => !ECRANS_EXEMPLES.has(item.path));
  return reels.map((item) => (item.path === "/alertes" ? { path: item.path, label: item.label } : item));
}

function accueil(session: Session): string {
  if (session.centrale || exemplesAutorises()) return ACCUEIL_PAR_ROLE[session.role];
  if (session.role === "conformite") return "/alertes";
  if (session.role === "front") return "/front/sans-base";
  return ACCUEIL_PAR_ROLE[session.role];
}

/** Front officer sur un compte local hors démonstration : les dossiers
 * membres vivent dans la base centrale, pas sur le poste. */
function renderFrontSansBase(container: HTMLElement) {
  container.innerHTML = `
    <div class="content__header"><div><h1>Dossiers membres</h1></div></div>
    <section class="surface"><div class="surface__body">
      <p>Les dossiers d'ouverture se saisissent avec votre <strong>compte personnel de la base centrale</strong>, le même que sur le téléphone.</p>
      <p>Ce compte local sert de secours hors ligne pour la conformité ; il ne contient aucun dossier membre.</p>
    </div></section>`;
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
        <span class="statusbar__item statusbar__agence">VIGIE-Coop${session.agence ? ` · ${echapperHtml(session.agence)}` : ""}</span>
        ${etatApplication().donneesDemo ? `<span class="statusbar__item statusbar__item--alerte" title="Comptes et données fictifs : ne pas utiliser avec de vraies données">Mode démonstration</span>` : ""}
        <span class="statusbar__spacer"></span>
        <span class="statusbar__item" id="statut-reseau"></span>
        <span class="statusbar__item" id="statut-listes"></span>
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
    if (!etat.configuree) morceaux.push("Poste autonome");
    else if (!sansReseau && etat.enLigne) morceaux.push(`<span class="statusbar__dot statusbar__dot--ok"></span> Base centrale : en ligne`);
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
  suivreBaseCentrale(racine);

  const listes = racine.querySelector("#statut-listes");
  if (!listes) return;
  try {
    const sources = await etatSources();
    const perimees = sources.filter((source) => !source.fraiche);
    const ageMax = Math.ceil(Math.max(0, ...sources.map((source) => source.ageHeures ?? 24)));
    listes.innerHTML = perimees.length > 0
      ? `<span class="statusbar__dot statusbar__dot--warn"></span> ${perimees.length} source${perimees.length > 1 ? "s" : ""} à actualiser`
      : `Listes réglementaires : à jour (${ageMax} h)`;
    listes.classList.toggle("statusbar__item--alerte", perimees.length > 0);
  } catch {
    listes.innerHTML = `<span class="statusbar__dot statusbar__dot--warn"></span> État des listes indisponible`;
    listes.classList.add("statusbar__item--alerte");
  }
}

function renderNav({ role, centrale }: Session, activePath: string) {
  const navEl = document.getElementById("nav");
  if (!navEl) return;

  navEl.innerHTML = (centrale ? NAV_CENTRALE[role] : navigationLocale(role))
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
  registerRoute("/assistant", renderAssistant);
  registerRoute("/rapports", renderRapports);
  registerRoute("/journal", renderJournal);
  registerRoute("/comptes", renderAdministrationLocale);
  registerRoute("/rapport-activite", renderAdministrationLocale);
  registerRoute("/poste", renderPoste);

  // Routes front officer
  registerRoute("/front/tableau-bord", renderTableauBord);
  registerRoute("/front/membres", renderListeMembres);
  registerRoute("/front/membre", renderFicheMembre);
  registerRoute("/front/historique", renderHistorique);

  if (!session.centrale && !exemplesAutorises()) {
    registerRoute("/front/sans-base", renderFrontSansBase);
    for (const chemin of ECRANS_EXEMPLES) registerRoute(chemin, renderFrontSansBase);
    registerRoute("/front/membre", renderFrontSansBase);
    registerRoute("/validation/dossier", renderFrontSansBase);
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
  }

  onRouteChange((path) => renderNav(session, path));

  const content = document.getElementById("content")!;
  navigate(accueil(session));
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
  await chargerEtatApplication();
  const session = await synchroniserSession();
  if (session) {
    afficherApplication(session);
  } else {
    afficherLogin();
  }
}

window.addEventListener("DOMContentLoaded", () => void bootstrap());
