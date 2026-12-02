import { alertes } from "../../data/mock";
import { clientParAlerteId } from "../../data/clients";
import { alerteCourante, selectionnerAlerte } from "../../selection";
import { navigate } from "../../router";
import { sessionActive } from "../../auth";
import {
  exporterFicheAnalysePdf,
  type FicheAnalyseInput,
  type IndicateursSoupcon,
  type IssueAnalyse,
} from "../../fiche-analyse-api";

// Fiche d'Analyse de Soupçon LBC/FT — reproduit à l'écran le formulaire papier
// FECECAM-BENIN (DGRC / Service Conformité et LBC/FT). Pré-remplie depuis le
// dossier d'alerte ouvert, entièrement modifiable avant export, exactement
// comme le formulaire papier qu'elle remplace : rien n'y est jamais figé tant
// que le Chef Service ou la Directrice Conformité n'a pas signé.

function formaterFCFA(montant: number): string {
  return `${montant.toLocaleString("fr-FR")} FCFA`;
}

function aujourdhui(): string {
  return new Date().toLocaleDateString("fr-FR");
}

/** Devine les indicateurs de soupçon à partir du texte de l'alerte : un point
 * de départ pour l'agent, jamais une conclusion — chaque case reste à
 * confirmer ou décocher avant export. */
function indicateursDepuisTexte(texte: string): IndicateursSoupcon {
  const t = texte.toLowerCase();
  return {
    incoherenceProfil: /incohéren|profil|hors norme|hors baseline/.test(t),
    depotsFractionnes: /fraction|dépôts distincts|mandataires distincts|plusieurs comptes/.test(t),
    paysRisque: /pays|juridiction|transfrontalier|international/.test(t),
    comportementSuspect: /évasif|suspect|refus|injoignable/.test(t),
    refusDocuments: /document/.test(t) && /refus/.test(t),
    refusSourcesRevenus: /source(s)? de revenu/.test(t) && /refus/.test(t),
    autreCoche: false,
    autreTexte: "",
  };
}

function niveauRisqueDepuisGravite(gravite: string): string {
  if (gravite === "critique") return "Élevé";
  if (gravite === "elevee") return "Élevé";
  if (gravite === "moderee") return "Moyen";
  return "Faible";
}

function brouillonInitial(): FicheAnalyseInput | null {
  const id = alerteCourante();
  const alerte = alertes.find((item) => item.id === id);
  if (!alerte) return null;
  const client = clientParAlerteId(alerte.id);
  const session = sessionActive();

  const liees = client ? client.transactions.filter((t) => alerte.transactionIds.includes(t.id)) : [];
  const datesOperation = [...new Set(liees.map((t) => t.dateHeure.split(" ")[0]))].join(", ");
  const totalMontants = liees.reduce((total, t) => total + t.somme, 0);

  return {
    alerteId: alerte.id,
    clcam: "",
    agence: client?.agenceOuverture ?? "",
    nomClient: client ? `${client.nom} ${client.prenoms}`.trim() : alerte.client,
    numeroCompte: client?.comptes[0] ?? "",
    dateOuverture: client?.dateEntreeRelation ?? "",
    typeClient: client?.ppe ? "PPE" : client?.societe ? "Entreprise" : "Particulier",
    niveauRisque: niveauRisqueDepuisGravite(alerte.gravite),
    datesOperation: datesOperation || alerte.declencheeLe,
    montants: liees.length ? formaterFCFA(totalMontants) : "",
    canal: "Guichet",
    resumeFaits: alerte.explication,
    indicateurs: indicateursDepuisTexte(`${alerte.explication} ${alerte.motifs.join(" ")}`),
    analyseChefService: alerte.fondement,
    avisTechnique: "enquete_a_poursuivre",
    signatureChefService: session?.role === "conformite" ? session.nom : "",
    dateChefService: aujourdhui(),
    validationDirectrice: "",
    decisionDirectrice: "",
    signatureDirectrice: "",
    dateDirectrice: "",
  };
}

const OPTIONS_ISSUE: { valeur: IssueAnalyse; libelle: string }[] = [
  { valeur: "declaration_centif", libelle: "Déclaration à la CENTIF" },
  { valeur: "enquete_a_poursuivre", libelle: "Enquêtes/Investigations, due diligence, suivi et analyse à poursuivre" },
  { valeur: "classement_sans_suite", libelle: "Classement sans suite mais renforcement du suivi" },
];

function echapper(texte: string): string {
  return texte.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

export function renderFicheAnalyse(container: HTMLElement) {
  let fiche = brouillonInitial();
  let message: { texte: string; erreur: boolean } | null = null;
  let exportEnCours = false;

  function champ(id: keyof FicheAnalyseInput, label: string, options?: { type?: string; large?: boolean }): string {
    const valeur = String(fiche![id] ?? "");
    return `
      <label class="decision-field">${label}
        <input class="login__input" id="champ-${id}" type="${options?.type ?? "text"}" value="${echapper(valeur)}" />
      </label>`;
  }

  function zone(id: keyof FicheAnalyseInput, label: string, lignes = 3): string {
    const valeur = String(fiche![id] ?? "");
    return `
      <label class="decision-field">${label}
        <textarea id="champ-${id}" rows="${lignes}">${echapper(valeur)}</textarea>
      </label>`;
  }

  function choix(id: keyof FicheAnalyseInput, label: string, options: string[]): string {
    const retenu = String(fiche![id] ?? "");
    return `
      <label class="decision-field">${label}
        <select class="select-control" id="champ-${id}">
          ${options.map((option) => `<option value="${option}"${option === retenu ? " selected" : ""}>${option}</option>`).join("")}
        </select>
      </label>`;
  }

  function caseACocher(id: keyof IndicateursSoupcon, label: string): string {
    const cochee = Boolean(fiche!.indicateurs[id]);
    return `
      <label class="fiche-flag">
        <input type="checkbox" id="flag-${id}" ${cochee ? "checked" : ""} />
        <span>${label}</span>
      </label>`;
  }

  function blocAvis(id: "avisTechnique" | "decisionDirectrice"): string {
    const retenu = fiche![id];
    return `
      <div class="fiche-avis" id="bloc-${id}">
        ${OPTIONS_ISSUE.map(
          (option) => `
          <label class="fiche-flag">
            <input type="radio" name="${id}" value="${option.valeur}" ${retenu === option.valeur ? "checked" : ""} />
            <span>${option.libelle}</span>
          </label>`
        ).join("")}
      </div>`;
  }

  function dessiner() {
    if (!fiche) {
      container.innerHTML = `
        <div class="empty">
          <div class="empty__title">Aucune alerte sélectionnée</div>
          <p>Ouvrez un dossier depuis la file des alertes puis « Instruire » avant d'établir la fiche d'analyse.</p>
          <button class="btn" id="retour-alertes">Revenir aux alertes</button>
        </div>`;
      container.querySelector("#retour-alertes")?.addEventListener("click", () => navigate("/alertes"));
      return;
    }

    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <button class="lien back-link" id="retour-dossier">← Dossier ${echapper(fiche.alerteId.toUpperCase())}</button>
          <span class="content__eyebrow">FECECAM-BENIN · DGRC / Service Conformité et LBC/FT</span>
          <h1>Fiche d'Analyse de Soupçon LBC/FT</h1>
          <p class="content__subtitle">Pré-remplie depuis le dossier, entièrement modifiable avant export — rien n'est figé tant qu'elle n'est pas signée.</p>
        </div>
        <button class="btn btn--primary" id="exporter-fiche">${exportEnCours ? "Export..." : "Exporter en PDF"}</button>
      </div>

      ${message ? `<div class="${message.erreur ? "alerte-inline" : "feedback-bar"}">${echapper(message.texte)}</div>` : ""}

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">CLCAM et agence</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${champ("clcam", "CLCAM")}
            ${champ("agence", "Agence")}
          </div>
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">1. Informations sur le client</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${champ("nomClient", "Nom et prénom / Raison sociale")}
            ${champ("numeroCompte", "Numéro de compte")}
          </div>
          <div class="regle-form__ligne">
            ${champ("dateOuverture", "Date d'ouverture")}
            ${choix("typeClient", "Type de client", ["Particulier", "Entreprise", "ONG", "PPE"])}
            ${choix("niveauRisque", "Niveau de risque attribué", ["Faible", "Moyen", "Élevé"])}
          </div>
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">2. Description de l'opération suspecte</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${champ("datesOperation", "Date(s) de l'opération")}
            ${champ("montants", "Montant(s) concerné(s)")}
            ${choix("canal", "Canal utilisé", ["Guichet", "Mobile", "Virement", "Autre"])}
          </div>
          ${zone("resumeFaits", "Résumé des faits", 4)}
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header">
          <div>
            <div class="surface__title">3. Analyse du caractère suspect</div>
            <div class="surface__meta">Indicateurs de soupçon détectés (red flags) — pré-cochés depuis le dossier, à confirmer</div>
          </div>
        </div>
        <div class="surface__body fiche-flags">
          ${caseACocher("incoherenceProfil", "Incohérence entre le profil et les opérations")}
          ${caseACocher("depotsFractionnes", "Dépôts fractionnés ou inhabituels")}
          ${caseACocher("paysRisque", "Transactions avec des pays à risque")}
          ${caseACocher("comportementSuspect", "Comportement du client suspect ou évasif")}
          ${caseACocher("refusDocuments", "Refus de fournir les documents requis")}
          ${caseACocher("refusSourcesRevenus", "Refus de fournir la ou les sources de revenus")}
          <label class="fiche-flag fiche-flag--autre">
            <input type="checkbox" id="flag-autreCoche" ${fiche.indicateurs.autreCoche ? "checked" : ""} />
            <span>Autres :</span>
            <input class="login__input" id="champ-autreTexte" value="${echapper(fiche.indicateurs.autreTexte)}" />
          </label>
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">4. Décision et Suites à donner</div></div>
        <div class="surface__body">
          ${zone("analyseChefService", "Résultats enquêtes/investigations et Analyse du Chef Service Conformité", 4)}
          <div class="regle-form__ligne" style="margin-top: var(--space-3);">
            <span class="decision-field__label" style="font-weight: var(--weight-semibold);">Avis Technique</span>
          </div>
          ${blocAvis("avisTechnique")}
          <div class="regle-form__ligne" style="margin-top: var(--space-3);">
            ${champ("signatureChefService", "Nom et signature du Chef Service Conformité")}
            ${champ("dateChefService", "Date")}
          </div>
        </div>
      </section>

      <section class="surface">
        <div class="surface__header"><div class="surface__title">Validation Directrice Conformité</div></div>
        <div class="surface__body">
          ${zone("validationDirectrice", "Validation des Résultats enquêtes/investigations et Analyse de la Directrice Conformité", 4)}
          <div class="regle-form__ligne" style="margin-top: var(--space-3);">
            <span class="decision-field__label" style="font-weight: var(--weight-semibold);">Décision</span>
          </div>
          ${blocAvis("decisionDirectrice")}
          <div class="regle-form__ligne" style="margin-top: var(--space-3);">
            ${champ("signatureDirectrice", "Nom et signature de la Directrice Conformité")}
            ${champ("dateDirectrice", "Date")}
          </div>
        </div>
      </section>

      ${
        fiche.avisTechnique === "declaration_centif" || fiche.decisionDirectrice === "declaration_centif"
          ? `<section class="surface" style="margin-top: var(--space-4); border-color: var(--accent-600);">
              <div class="surface__header">
                <div>
                  <div class="surface__title">Déclaration à la CENTIF retenue</div>
                  <div class="surface__meta">Un projet de déclaration de soupçon peut être établi à partir de ce dossier</div>
                </div>
                <button class="btn btn--primary" id="etablir-declaration">Établir la déclaration CENTIF</button>
              </div>
            </section>`
          : ""
      }
    `;

    brancher();
  }

  function lireFormulaire() {
    if (!fiche) return;
    const valeur = (id: string) => container.querySelector<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(`#champ-${id}`)?.value ?? "";

    fiche.clcam = valeur("clcam");
    fiche.agence = valeur("agence");
    fiche.nomClient = valeur("nomClient");
    fiche.numeroCompte = valeur("numeroCompte");
    fiche.dateOuverture = valeur("dateOuverture");
    fiche.typeClient = valeur("typeClient");
    fiche.niveauRisque = valeur("niveauRisque");
    fiche.datesOperation = valeur("datesOperation");
    fiche.montants = valeur("montants");
    fiche.canal = valeur("canal");
    fiche.resumeFaits = valeur("resumeFaits");
    fiche.analyseChefService = valeur("analyseChefService");
    fiche.signatureChefService = valeur("signatureChefService");
    fiche.dateChefService = valeur("dateChefService");
    fiche.validationDirectrice = valeur("validationDirectrice");
    fiche.signatureDirectrice = valeur("signatureDirectrice");
    fiche.dateDirectrice = valeur("dateDirectrice");

    fiche.indicateurs = {
      incoherenceProfil: container.querySelector<HTMLInputElement>("#flag-incoherenceProfil")?.checked ?? false,
      depotsFractionnes: container.querySelector<HTMLInputElement>("#flag-depotsFractionnes")?.checked ?? false,
      paysRisque: container.querySelector<HTMLInputElement>("#flag-paysRisque")?.checked ?? false,
      comportementSuspect: container.querySelector<HTMLInputElement>("#flag-comportementSuspect")?.checked ?? false,
      refusDocuments: container.querySelector<HTMLInputElement>("#flag-refusDocuments")?.checked ?? false,
      refusSourcesRevenus: container.querySelector<HTMLInputElement>("#flag-refusSourcesRevenus")?.checked ?? false,
      autreCoche: container.querySelector<HTMLInputElement>("#flag-autreCoche")?.checked ?? false,
      autreTexte: valeur("autreTexte"),
    };

    const avisCoche = container.querySelector<HTMLInputElement>("input[name='avisTechnique']:checked");
    fiche.avisTechnique = (avisCoche?.value as IssueAnalyse) ?? "";
    const decisionCochee = container.querySelector<HTMLInputElement>("input[name='decisionDirectrice']:checked");
    fiche.decisionDirectrice = (decisionCochee?.value as IssueAnalyse) ?? "";
  }

  function brancher() {
    if (!fiche) return;

    container.querySelector("#retour-dossier")?.addEventListener("click", () => {
      selectionnerAlerte(fiche!.alerteId);
      navigate("/alerte");
    });

    // Conserver la saisie en cours à chaque changement, pour ne rien perdre
    // si l'agent bascule d'onglet avant l'export.
    container.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(
      "input, textarea, select"
    ).forEach((element) => {
      const evenement = element.tagName === "SELECT" ? "change" : "input";
      element.addEventListener(evenement, lireFormulaire);
    });

    // L'avis technique et la décision pilotent l'apparition du bouton
    // « Établir la déclaration CENTIF » : ces deux groupes redessinent
    // l'écran au changement, contrairement aux champs de saisie libre.
    container.querySelectorAll<HTMLInputElement>("input[name='avisTechnique'], input[name='decisionDirectrice']").forEach((element) => {
      element.addEventListener("change", () => {
        lireFormulaire();
        dessiner();
      });
    });

    container.querySelector("#etablir-declaration")?.addEventListener("click", () => {
      navigate("/declaration-centif");
    });

    container.querySelector("#exporter-fiche")?.addEventListener("click", async () => {
      const session = sessionActive();
      if (!session) {
        message = { texte: "Session expirée : reconnectez-vous avant l'export.", erreur: true };
        dessiner();
        return;
      }
      lireFormulaire();
      exportEnCours = true;
      dessiner();
      try {
        const resultat = await exporterFicheAnalysePdf(fiche!);
        message = { texte: `Fiche exportée en PDF : ${resultat.path}`, erreur: false };
      } catch (erreur) {
        message = { texte: erreur instanceof Error ? erreur.message : String(erreur), erreur: true };
      }
      exportEnCours = false;
      dessiner();
    });
  }

  dessiner();
}
