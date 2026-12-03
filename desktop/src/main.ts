// Sous-ensembles latin uniquement (langue de l'interface : français).
// Les autres alphabets embarqués par défaut (cyrillique, grec, vietnamien...)
// n'ont aucun usage ici et alourdissent l'application pour rien.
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
import { seDeconnecter, synchroniserSession, type Role, type Session } from "./auth";
import { surveillerInactivite, arreterSurveillance } from "./verrouillage";
import logoUrl from "./assets/icon-source.svg";
import { etatSources } from "./identity-api";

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
    { path: "/catalogue", label: "Catalogue de détection" },
    { path: "/regles", label: "Règles Coopec" },
    { path: "/imports", label: "Import données" },
    { path: "/rapports", label: "Rapports" },
  ],
  superadmin: [{ path: "/journal", label: "Journal des actions" }],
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
    { path: "/rapprochements", label: "Rapprochements" },
    { path: "/profilage", label: "Profilage" },
    { path: "/catalogue", label: "Catalogue de détection" },
    { path: "/regles", label: "Règles Coopec" },
    { path: "/imports", label: "Import données" },
  ],
  superadmin: [{ path: "/journal", label: "Journal des actions" }],
};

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

function afficherLogin() {
  const app = document.getElementById("app")!;
  app.innerHTML = `<div id="login-root"></div>`;
  void renderLogin(app.querySelector("#login-root")!, (session) => {
    afficherApplication(session);
  });
}

function buildShell(session: Session): HTMLElement {
  const app = document.getElementById("app")!;
  app.innerHTML = `
    <div class="shell shell--${session.role}">
      <div class="statusbar">
        <span class="statusbar__item statusbar__agence">VIGIE-Coop${session.agence ? ` · ${echapperHtml(session.agence)}` : ""}</span>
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
    void seDeconnecter().then(afficherLogin);
  });

  return app;
}

async function majBarreEtat(racine: HTMLElement) {
  const reseau = racine.querySelector("#statut-reseau");
  if (reseau) {
    reseau.innerHTML = `<span class="statusbar__dot statusbar__dot--ok"></span> Connecté`;
  }

  const listes = racine.querySelector("#statut-listes");
  const sync = racine.querySelector("#statut-sync");
  if (sync) sync.textContent = "Filtrage local actif";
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

  navEl.innerHTML = (centrale ? NAV_CENTRALE : NAV_PAR_ROLE)[role]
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

  // Routes front officer
  registerRoute("/front/tableau-bord", renderTableauBord);
  registerRoute("/front/membres", renderListeMembres);
  registerRoute("/front/membre", renderFicheMembre);
  registerRoute("/front/historique", renderHistorique);

  if (session.centrale) {
    oublierAnalyse();
    registerRoute("/conformite/tableau-bord", renderAccueilCentral);
    registerRoute("/alertes", renderAlertesCentrales);
    registerRoute("/alerte", renderAlerteCentrale);
    registerRoute("/validation", renderDossiersCentraux);
    registerRoute("/validation/dossier", renderDossierCentral);
    registerRoute("/clients", renderClientsCentraux);
    registerRoute("/client", renderClientCentral);
    registerRoute("/front/tableau-bord", renderDossiersCentraux);
    registerRoute("/front/membre", renderDossierCentral);
    registerRoute("/front/pieces", renderPiecesCentrales);
  }

  onRouteChange((path) => renderNav(session, path));

  const content = document.getElementById("content")!;
  navigate(ACCUEIL_PAR_ROLE[session.role]);
  startRouter(content);
  surveillerInactivite();
}

async function bootstrap() {
  const session = await synchroniserSession();
  if (session) {
    afficherApplication(session);
  } else {
    afficherLogin();
  }
}

window.addEventListener("DOMContentLoaded", () => void bootstrap());
