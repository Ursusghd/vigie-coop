// Fiche d'Analyse de Soupçon LBC/FT — même formulaire FECECAM-BENIN que sur
// le poste de travail (DGRC / Service Conformité et LBC/FT), condensé pour un
// écran de téléphone. Pré-remplie depuis l'alerte, entièrement modifiable,
// exportée via l'impression du navigateur (« Enregistrer au format PDF ») :
// aucune dépendance supplémentaire, ça fonctionne hors ligne sur n'importe
// quel mobile.

import type { Alerte } from "./data";
import type { Session } from "./auth";
import { heureCourante } from "./data";
import { tracerActe } from "./central";
import { imprimerDocument } from "./natif";

export type Issue = "declaration_centif" | "enquete_a_poursuivre" | "classement_sans_suite" | "";

export interface FicheAnalyseMobile {
  clcam: string;
  agence: string;
  nomClient: string;
  numeroCompte: string;
  dateOuverture: string;
  typeClient: string;
  niveauRisque: string;
  datesOperation: string;
  montants: string;
  canal: string;
  resumeFaits: string;
  incoherenceProfil: boolean;
  depotsFractionnes: boolean;
  paysRisque: boolean;
  comportementSuspect: boolean;
  refusDocuments: boolean;
  refusSourcesRevenus: boolean;
  autreTexte: string;
  analyseChefService: string;
  avisTechnique: Issue;
  signatureChefService: string;
  dateChefService: string;
  validationDirectrice: string;
  decisionDirectrice: Issue;
  signatureDirectrice: string;
  dateDirectrice: string;
}

// Brouillon conservé en mémoire par alerte : perdu si l'onglet se ferme, ce
// qui correspond à ce que fait déjà le reste de l'application mobile (voir
// data.ts, "proviendront de la même interface serveur une fois celle-ci en
// place").
const brouillons = new Map<string, FicheAnalyseMobile>();

function aujourdhui(): string {
  return new Date().toLocaleDateString("fr-FR");
}

function niveauRisqueDepuisGravite(gravite: Alerte["gravite"]): string {
  if (gravite === "critique") return "Élevé";
  if (gravite === "elevee") return "Élevé";
  return "Moyen";
}

function indicesDepuisTexte(texte: string) {
  const t = texte.toLowerCase();
  return {
    incoherenceProfil: /incohéren|profil|hors norme|revenu déclaré/.test(t),
    depotsFractionnes: /fraction|dépôts distincts|mandataires distincts|comptes alimentent/.test(t),
    paysRisque: /pays|juridiction|transfrontalier/.test(t),
    comportementSuspect: /évasif|suspect|refus|injoignable/.test(t),
  };
}

function brouillonInitial(session: Session, alerte: Alerte): FicheAnalyseMobile {
  const heuristique = indicesDepuisTexte(`${alerte.fondement} ${alerte.motifs.join(" ")}`);
  return {
    clcam: "",
    agence: "",
    nomClient: alerte.client,
    numeroCompte: alerte.comptes,
    dateOuverture: "",
    typeClient: "Particulier",
    niveauRisque: niveauRisqueDepuisGravite(alerte.gravite),
    datesOperation: "",
    montants: `${alerte.montant.toLocaleString("fr-FR")} FCFA`,
    canal: "Guichet",
    resumeFaits: `${alerte.fondement} ${alerte.motifs.join(" ; ")}`,
    incoherenceProfil: heuristique.incoherenceProfil,
    depotsFractionnes: heuristique.depotsFractionnes,
    paysRisque: heuristique.paysRisque,
    comportementSuspect: heuristique.comportementSuspect,
    refusDocuments: false,
    refusSourcesRevenus: false,
    autreTexte: "",
    analyseChefService: alerte.fondement,
    avisTechnique: "",
    signatureChefService: session.nom,
    dateChefService: aujourdhui(),
    validationDirectrice: "",
    decisionDirectrice: "",
    signatureDirectrice: "",
    dateDirectrice: "",
  };
}

function obtenirBrouillon(session: Session, alerte: Alerte): FicheAnalyseMobile {
  if (!brouillons.has(alerte.id)) {
    brouillons.set(alerte.id, brouillonInitial(session, alerte));
  }
  return brouillons.get(alerte.id)!;
}

/** Utilisé par l'écran d'alerte pour proposer la déclaration CENTIF. */
export function ficheRetientDeclarationCentif(alerteId: string): boolean {
  const f = brouillons.get(alerteId);
  return f?.avisTechnique === "declaration_centif" || f?.decisionDirectrice === "declaration_centif";
}

function echapper(t: string): string {
  return t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

const OPTIONS_ISSUE: { valeur: Issue; libelle: string }[] = [
  { valeur: "declaration_centif", libelle: "Déclaration à la CENTIF" },
  { valeur: "enquete_a_poursuivre", libelle: "Enquêtes/Investigations à poursuivre" },
  { valeur: "classement_sans_suite", libelle: "Classement sans suite, suivi renforcé" },
];

export function ecranFicheAnalyse(session: Session, alerte: Alerte, retour: () => void, ouvrirDeclaration: () => void) {
  const app = document.getElementById("app")!;
  const f = obtenirBrouillon(session, alerte);

  function champ(id: keyof FicheAnalyseMobile, label: string): string {
    return `<label class="champ" for="c-${id}">${label}</label>
      <input class="saisie" id="c-${id}" value="${echapper(String(f[id]))}" />`;
  }

  function zone(id: keyof FicheAnalyseMobile, label: string): string {
    return `<label class="champ" for="c-${id}">${label}</label>
      <textarea class="saisie" id="c-${id}" rows="4" style="min-height:88px;">${echapper(String(f[id]))}</textarea>`;
  }

  function choix(id: keyof FicheAnalyseMobile, label: string, options: string[]): string {
    return `<label class="champ" for="c-${id}">${label}</label>
      <select class="saisie" id="c-${id}">
        ${options.map((o) => `<option value="${o}" ${f[id] === o ? "selected" : ""}>${o}</option>`).join("")}
      </select>`;
  }

  function case_(id: keyof FicheAnalyseMobile, label: string): string {
    return `<label class="case"><input type="checkbox" id="c-${id}" ${f[id] ? "checked" : ""} /><span>${label}</span></label>`;
  }

  function avis(id: "avisTechnique" | "decisionDirectrice"): string {
    return OPTIONS_ISSUE.map(
      (o) => `<label class="case"><input type="radio" name="${id}" value="${o.valeur}" ${f[id] === o.valeur ? "checked" : ""} /><span>${o.libelle}</span></label>`
    ).join("");
  }

  app.innerHTML = `
    <div class="ecran">
      <div class="barre no-print">
        <button class="barre__retour" id="retour">← Dossier</button>
        <div class="barre__titre">Fiche d'analyse</div>
      </div>
      <div class="corps no-print">
        <div class="bloc" style="background:var(--accent-50);border-color:var(--accent-100);">
          <div style="font-size:12px;color:var(--accent-800);">FECECAM-BENIN · DGRC / Service Conformité et LBC/FT — brouillon modifiable, rien n'est transmis tant qu'il n'est pas exporté.</div>
        </div>

        <div class="bloc"><div class="bloc__titre">CLCAM et agence</div>${champ("clcam", "CLCAM")}${champ("agence", "Agence")}</div>

        <div class="bloc">
          <div class="bloc__titre">1. Informations sur le client</div>
          ${champ("nomClient", "Nom et prénom / Raison sociale")}
          ${champ("numeroCompte", "Numéro de compte")}
          ${champ("dateOuverture", "Date d'ouverture")}
          ${choix("typeClient", "Type de client", ["Particulier", "Entreprise", "ONG", "PPE"])}
          ${choix("niveauRisque", "Niveau de risque attribué", ["Faible", "Moyen", "Élevé"])}
        </div>

        <div class="bloc">
          <div class="bloc__titre">2. Description de l'opération suspecte</div>
          ${champ("datesOperation", "Date(s) de l'opération")}
          ${champ("montants", "Montant(s) concerné(s)")}
          ${choix("canal", "Canal utilisé", ["Guichet", "Mobile", "Virement", "Autre"])}
          ${zone("resumeFaits", "Résumé des faits")}
        </div>

        <div class="bloc">
          <div class="bloc__titre">3. Indicateurs de soupçon détectés</div>
          ${case_("incoherenceProfil", "Incohérence entre le profil et les opérations")}
          ${case_("depotsFractionnes", "Dépôts fractionnés ou inhabituels")}
          ${case_("paysRisque", "Transactions avec des pays à risque")}
          ${case_("comportementSuspect", "Comportement du client suspect ou évasif")}
          ${case_("refusDocuments", "Refus de fournir les documents requis")}
          ${case_("refusSourcesRevenus", "Refus de fournir la ou les sources de revenus")}
          ${champ("autreTexte", "Autres, à préciser")}
        </div>

        <div class="bloc">
          <div class="bloc__titre">4. Décision et suites à donner</div>
          ${zone("analyseChefService", "Analyse du Chef Service Conformité")}
          <div class="champ" style="margin-top:10px;">Avis technique</div>
          ${avis("avisTechnique")}
          ${champ("signatureChefService", "Nom et signature du Chef Service")}
          ${champ("dateChefService", "Date")}
        </div>

        <div class="bloc">
          <div class="bloc__titre">Validation Directrice Conformité</div>
          ${zone("validationDirectrice", "Validation de l'analyse")}
          <div class="champ" style="margin-top:10px;">Décision</div>
          ${avis("decisionDirectrice")}
          ${champ("signatureDirectrice", "Nom et signature de la Directrice")}
          ${champ("dateDirectrice", "Date")}
        </div>

        <div style="display:grid;gap:8px;margin-top:4px;">
          <button class="btn btn--primaire" id="exporter">Exporter en PDF</button>
          <button class="btn" id="vers-declaration" hidden>Établir la déclaration CENTIF</button>
        </div>
      </div>
      <div class="imprimable">${rendreImprimable(f, alerte)}</div>
    </div>
  `;

  function lire() {
    const val = (id: string) => (app.querySelector<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(`#c-${id}`)?.value ?? "");
    (Object.keys(f) as (keyof FicheAnalyseMobile)[]).forEach((id) => {
      const el = app.querySelector<HTMLInputElement>(`#c-${id}`);
      if (el && el.type === "checkbox") (f as any)[id] = el.checked;
      else if (id !== "avisTechnique" && id !== "decisionDirectrice") (f as any)[id] = val(id);
    });
    const avisCoche = app.querySelector<HTMLInputElement>("input[name='avisTechnique']:checked");
    f.avisTechnique = (avisCoche?.value as Issue) ?? "";
    const decisionCochee = app.querySelector<HTMLInputElement>("input[name='decisionDirectrice']:checked");
    f.decisionDirectrice = (decisionCochee?.value as Issue) ?? "";
  }

  function actualiserBoutonDeclaration() {
    const bouton = app.querySelector<HTMLButtonElement>("#vers-declaration")!;
    bouton.hidden = !(f.avisTechnique === "declaration_centif" || f.decisionDirectrice === "declaration_centif");
  }

  app.querySelector("#retour")!.addEventListener("click", () => {
    lire();
    retour();
  });

  app.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>("input, textarea, select").forEach((el) => {
    const evt = el.tagName === "SELECT" || (el as HTMLInputElement).type === "radio" || (el as HTMLInputElement).type === "checkbox" ? "change" : "input";
    el.addEventListener(evt, () => {
      lire();
      if (el.getAttribute("name") === "avisTechnique" || el.getAttribute("name") === "decisionDirectrice") {
        actualiserBoutonDeclaration();
      }
    });
  });

  actualiserBoutonDeclaration();

  app.querySelector("#exporter")!.addEventListener("click", () => {
    lire();
    const imprimable = app.querySelector(".imprimable")!;
    imprimable.innerHTML = rendreImprimable(f, alerte);
    tracerActe("impression_document", `alerte:${alerte.id}`, "Fiche d'analyse de soupçon");
    imprimerDocument("Fiche d'analyse de soupçon");
  });

  app.querySelector("#vers-declaration")!.addEventListener("click", () => {
    lire();
    ouvrirDeclaration();
  });
}

function rendreImprimable(f: FicheAnalyseMobile, alerte: Alerte): string {
  const c = (v: boolean) => (v ? "☑" : "☐");
  return `
    <h1>FECECAM-BENIN</h1>
    <p>DGRC / Service Conformité et LBC/FT</p>
    <h2>Fiche d'Analyse de Soupçon LBC/FT</h2>
    <p>CLCAM : ${echapper(f.clcam)} — Agence : ${echapper(f.agence)}</p>
    <p>Fiche établie le ${echapper(aujourdhui())} à ${echapper(heureCourante())}</p>

    <h3>1. Informations sur le client</h3>
    <p>Nom et prénom / Raison sociale : ${echapper(f.nomClient)}<br>
    Numéro de compte : ${echapper(f.numeroCompte)}<br>
    Date d'ouverture : ${echapper(f.dateOuverture)}<br>
    Type de client : ${echapper(f.typeClient)}<br>
    Niveau de risque attribué : ${echapper(f.niveauRisque)}</p>

    <h3>2. Description de l'opération suspecte</h3>
    <p>Date(s) de l'opération : ${echapper(f.datesOperation)}<br>
    Montant(s) concerné(s) : ${echapper(f.montants)}<br>
    Canal utilisé : ${echapper(f.canal)}</p>
    <p>Résumé des faits :<br>${echapper(f.resumeFaits)}</p>

    <h3>3. Analyse du caractère suspect</h3>
    <p>${c(f.incoherenceProfil)} Incohérence entre le profil et les opérations<br>
    ${c(f.depotsFractionnes)} Dépôts fractionnés ou inhabituels<br>
    ${c(f.paysRisque)} Transactions avec des pays à risque<br>
    ${c(f.comportementSuspect)} Comportement du client suspect ou évasif<br>
    ${c(f.refusDocuments)} Refus de fournir les documents requis<br>
    ${c(f.refusSourcesRevenus)} Refus de fournir la ou les sources de revenus<br>
    Autres : ${echapper(f.autreTexte || "—")}</p>

    <h3>4. Décision et suites à données</h3>
    <p><strong>Analyse du Chef Service Conformité</strong><br>${echapper(f.analyseChefService)}</p>
    <p>Avis technique : ${echapper(libelleIssue(f.avisTechnique))}<br>
    Nom et signature : ${echapper(f.signatureChefService)} — Date : ${echapper(f.dateChefService)}</p>

    <p><strong>Validation de la Directrice Conformité</strong><br>${echapper(f.validationDirectrice || "—")}</p>
    <p>Décision : ${echapper(libelleIssue(f.decisionDirectrice))}<br>
    Nom et signature : ${echapper(f.signatureDirectrice || "—")} — Date : ${echapper(f.dateDirectrice || "—")}</p>

    <p style="font-size:11px;color:#555;">Une fiche d'analyse formalise l'examen d'un soupçon. Elle ne constitue pas, à elle seule, une déclaration à la CENTIF.<br>
    Alerte source : ${echapper(alerte.id)}</p>
  `;
}

function libelleIssue(v: Issue): string {
  return OPTIONS_ISSUE.find((o) => o.valeur === v)?.libelle ?? "Non renseigné";
}
