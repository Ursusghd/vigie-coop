import { sessionActive } from "../../auth";
import { formaterFCFA } from "../../regles-api";
import {
  detecterProfils,
  getProfilDetail,
  listerAlertesProfil,
  listerProfils,
  proposerReevaluations,
  type AlerteProfil,
  type ProfilClient,
  type ProfilDetail,
} from "../../profilage-api";

// Écran « Profilage » : la vue d'ensemble comportementale des clients et,
// au clic sur l'un d'eux, son profil complet — baseline, virements internes
// et externes, transactions, alertes et réévaluation en attente. Le clic
// est la seule navigation : le reste tient dans un même écran, pour que
// l'agent garde le contexte de la liste en revenant.

const LIBELLE_ETAGE: Record<AlerteProfil["etage"], string> = {
  comportemental: "Comportemental",
  reglementaire: "Réglementaire",
};

const CLASSE_ETAGE: Record<AlerteProfil["etage"], string> = {
  comportemental: "severity--moderee",
  reglementaire: "severity--critique",
};

const LIBELLE_TYPE_ALERTE: Record<string, string> = {
  depassement_montant: "Montant hors baseline",
  depassement_cumul_jour: "Cumul journalier hors baseline",
  horaire_inhabituel: "Horaire inhabituel",
  ville_inhabituelle: "Ville inhabituelle",
  canal_inhabituel: "Canal inhabituel",
  seuil_reglementaire_especes: "Seuil espèces (art. 4)",
  seuil_reglementaire_fractionnement: "Fractionnement détecté",
  cumul_consolide_declaration: "Cumul consolidé — seuil de déclaration",
  cumul_consolide_identification_renforcee: "Cumul consolidé — identification renforcée",
  juridiction_surveillance_renforcee: "Juridiction sous surveillance renforcée (liste grise GAFI)",
  juridiction_haut_risque: "Juridiction à haut risque (liste noire GAFI)",
};

function echapper(texte: string): string {
  return texte.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function formaterDate(iso: string): string {
  return iso ? iso.replace("T", " ").slice(0, 16) : "";
}

/** Date de la dernière visite de l'écran Profilage (format des alertes). */
export const CLE_ALERTES_VUES = "vigiecoop.profilage-vu";

export function renderProfilage(container: HTMLElement) {
  // Repère des alertes déjà vues (pastille de l'onglet, mention « Nouvelle »).
  const alertesVuesJusqua = localStorage.getItem(CLE_ALERTES_VUES);
  localStorage.setItem(CLE_ALERTES_VUES, new Date().toISOString().replace("T", " ").slice(0, 19));
  window.dispatchEvent(new Event("vigie:compteurs"));

  const session = sessionActive();
  let clients: ProfilClient[] = [];
  let alertes: AlerteProfil[] = [];
  let message: { texte: string; erreur: boolean } | null = null;
  let clientDetailleId: string | null = null;
  let detail: ProfilDetail | null = null;
  let chargementDetail = false;

  async function charger() {
    try {
      [clients, alertes] = await Promise.all([listerProfils(), listerAlertesProfil()]);
    } catch (erreur) {
      message = { texte: `Lecture impossible : ${erreur}`, erreur: true };
    }
    dessiner();
  }

  async function ouvrirDetail(id: string) {
    clientDetailleId = id;
    detail = null;
    chargementDetail = true;
    dessiner();
    try {
      detail = await getProfilDetail(id);
    } catch (erreur) {
      message = { texte: `Profil illisible : ${erreur}`, erreur: true };
    }
    chargementDetail = false;
    dessiner();
  }

  function fermerDetail() {
    clientDetailleId = null;
    detail = null;
    dessiner();
  }

  function ligneClients(): string {
    if (clients.length === 0) {
      return `<div class="empty">
        <div class="empty__title">Aucun client profilé</div>
        <p>Lancez une détection pour établir la baseline comportementale des clients connus.</p>
      </div>`;
    }
    return `
      <table class="table">
        <thead>
          <tr>
            <th>Client</th><th>Catégorie</th><th>Confiance</th>
            <th>Seuil actuel</th><th>Fréquence mensuelle</th><th></th>
          </tr>
        </thead>
        <tbody>
          ${clients
            .map(
              (client) => `<tr class="table__row--cliquable" data-client="${client.id}">
                <td>
                  ${echapper(client.nomComplet)}
                  ${client.identiteConsolidee ? `<div class="field__hint">Identité consolidée — seuils appréciés sur l'ensemble de ses comptes</div>` : ""}
                </td>
                <td>${client.categorieLibelle ? echapper(client.categorieLibelle) : "—"}</td>
                <td>${client.confiance === "etabli" ? "Établie" : client.confiance === "faible" ? "Faible" : "En construction"}</td>
                <td class="montant">${client.seuilActuel != null ? formaterFCFA(client.seuilActuel) : "—"}</td>
                <td>${client.frequenceMensuelle != null ? client.frequenceMensuelle.toFixed(1) : "—"}</td>
                <td><button class="btn btn--sm" data-action="ouvrir" data-client="${client.id}">Profil détaillé</button></td>
              </tr>`
            )
            .join("")}
        </tbody>
      </table>`;
  }

  function ligneAlertes(): string {
    if (alertes.length === 0) {
      return `<div class="empty">
        <div class="empty__title">Aucune alerte comportementale</div>
        <p>Lancez une détection pour confronter les transactions connues aux baselines.</p>
      </div>`;
    }
    // Ouvertes d'abord, les plus récentes en tête ; « Nouvelle » : détectée
    // depuis la dernière visite de cet écran.
    const vu = alertesVuesJusqua;
    return `
      <table class="table">
        <thead><tr><th>Client</th><th>Type</th><th>Étage</th><th>Motif</th><th>Détectée le</th><th>Statut</th></tr></thead>
        <tbody>
          ${[...alertes]
            .sort((a, b) => Number(a.statut !== "ouverte") - Number(b.statut !== "ouverte") || b.detecteLe.localeCompare(a.detecteLe))
            .map(
              (alerte) => `<tr class="table__row--cliquable" data-client="${alerte.clientId}">
                <td>${echapper(alerte.clientNomComplet)}${vu !== null && alerte.statut === "ouverte" && alerte.detecteLe > vu ? ' <span class="pastille-nouveau">Nouvelle</span>' : ""}</td>
                <td>${echapper(LIBELLE_TYPE_ALERTE[alerte.typeAlerte] ?? alerte.typeAlerte)}</td>
                <td><span class="severity ${CLASSE_ETAGE[alerte.etage]}"><span class="severity__mark">●</span>${LIBELLE_ETAGE[alerte.etage]}</span></td>
                <td>${echapper(alerte.motif)}</td>
                <td>${formaterDate(alerte.detecteLe)}</td>
                <td>${alerte.statut === "ouverte" ? "Ouverte" : "Traitée"}</td>
              </tr>`
            )
            .join("")}
        </tbody>
      </table>`;
  }

  function sectionVirements(): string {
    if (!detail) return "";
    const v = detail.virements;
    return `
      <div class="field-grid">
        <div class="field"><span class="field__label">Virements internes (entre ses propres comptes)</span>
          <span class="field__value">${v.nbInternes} opération${v.nbInternes > 1 ? "s" : ""} — ${formaterFCFA(v.montantInterne)}</span></div>
        <div class="field"><span class="field__label">Virements externes (vers des tiers)</span>
          <span class="field__value">${v.nbExternes} opération${v.nbExternes > 1 ? "s" : ""} — ${formaterFCFA(v.montantExterne)}</span></div>
        <div class="field"><span class="field__label">Bénéficiaires distincts</span><span class="field__value">${v.beneficiairesDistincts}</span></div>
      </div>
      <p class="fiche__aide">Les virements internes sont exclus du cumul légal journalier (même argent, même titulaire) mais restent visibles ici : déplacer des fonds entre ses comptes avant un retrait reste un comportement observable.</p>
    `;
  }

  function sectionBaseline(): string {
    if (!detail) return "";
    if (!detail.baseline) {
      return `<p class="fiche__aide">Baseline en construction : pas encore assez d'historique pour fixer un seuil comportemental.</p>`;
    }
    const b = detail.baseline;
    return `
      <div class="field-grid">
        <div class="field"><span class="field__label">Médiane</span><span class="field__value">${formaterFCFA(b.mediane)}</span></div>
        <div class="field"><span class="field__label">Seuil d'alerte (opération)</span><span class="field__value">${formaterFCFA(b.seuilOperation)}</span></div>
        <div class="field"><span class="field__label">Seuil d'alerte (cumul journalier)</span><span class="field__value">${formaterFCFA(b.seuilJournalier)}</span></div>
        <div class="field"><span class="field__label">Fréquence mensuelle habituelle</span><span class="field__value">${b.frequenceMensuelle.toFixed(1)}</span></div>
        <div class="field"><span class="field__label">Transactions dans la baseline</span><span class="field__value">${b.nbTransactionsBaseline}</span></div>
        ${b.seuilPrecedent != null ? `<div class="field"><span class="field__label">Seuil précédent</span><span class="field__value">${formaterFCFA(b.seuilPrecedent)}</span></div>` : ""}
      </div>
      <div class="field-grid" style="margin-top: var(--space-3);">
        <div class="field"><span class="field__label">Villes habituelles</span><span class="field__value">${b.villesHabituelles.length ? echapper(b.villesHabituelles.join(", ")) : "—"}</span></div>
        <div class="field"><span class="field__label">Canaux habituels</span><span class="field__value">${b.canauxHabituels.length ? echapper(b.canauxHabituels.join(", ")) : "—"}</span></div>
        <div class="field"><span class="field__label">Bénéficiaires habituels</span><span class="field__value">${b.beneficiairesHabituels.length ? echapper(b.beneficiairesHabituels.join(", ")) : "—"}</span></div>
      </div>
    `;
  }

  function sectionComptes(): string {
    if (!detail) return "";
    if (detail.comptes.length <= 1) {
      return `<p class="fiche__aide">Un seul dossier connu pour cette personne.</p>`;
    }
    return `
      <table class="table">
        <thead><tr><th>Dossier</th><th>Compte</th><th>Ouvert le</th></tr></thead>
        <tbody>
          ${detail.comptes
            .map(
              (c) => `<tr>
                <td>${echapper(c.nomComplet)}${c.clientId === clientDetailleId ? " (consulté)" : ""}</td>
                <td>${c.compteNumero ? echapper(c.compteNumero) : "—"}</td>
                <td>${echapper(c.dateOuvertureCompte)}</td>
              </tr>`
            )
            .join("")}
        </tbody>
      </table>`;
  }

  function sectionTransactions(): string {
    if (!detail) return "";
    if (detail.transactions.length === 0) {
      return `<p class="fiche__aide">Aucune transaction connue.</p>`;
    }
    return `
      <table class="table">
        <thead><tr><th>Date</th><th>Type</th><th>Canal</th><th>Montant</th><th>Ville</th><th>Contrepartie</th><th>Pays</th></tr></thead>
        <tbody>
          ${detail.transactions
            .slice(0, 50)
            .map(
              (t) => `<tr>
                <td>${formaterDate(t.horodatage)}</td>
                <td>${echapper(t.typeOperation)}${t.interne ? ` <span class="severity severity--info"><span class="severity__mark">●</span>interne</span>` : ""}</td>
                <td>${echapper(t.canal)}</td>
                <td class="montant">${formaterFCFA(t.montant)}</td>
                <td>${echapper(t.ville)}</td>
                <td>${t.compteContrepartie ? echapper(t.compteContrepartie) : "—"}</td>
                <td>${t.paysContrepartie ? `<span class="severity severity--critique"><span class="severity__mark">●</span>${echapper(t.paysContrepartie)}</span>` : "—"}</td>
              </tr>`
            )
            .join("")}
        </tbody>
      </table>
      ${detail.transactions.length > 50 ? `<p class="fiche__aide">50 opérations les plus récentes affichées sur ${detail.transactions.length}.</p>` : ""}`;
  }

  function sectionAlertes(): string {
    if (!detail) return "";
    if (detail.alertes.length === 0) {
      return `<p class="fiche__aide">Aucune alerte pour cette personne.</p>`;
    }
    return `
      <table class="table">
        <thead><tr><th>Type</th><th>Étage</th><th>Motif</th><th>Détectée le</th><th>Statut</th></tr></thead>
        <tbody>
          ${detail.alertes
            .map(
              (a) => `<tr>
                <td>${echapper(LIBELLE_TYPE_ALERTE[a.typeAlerte] ?? a.typeAlerte)}</td>
                <td><span class="severity ${CLASSE_ETAGE[a.etage]}"><span class="severity__mark">●</span>${LIBELLE_ETAGE[a.etage]}</span></td>
                <td>${echapper(a.motif)}</td>
                <td>${formaterDate(a.detecteLe)}</td>
                <td>${a.statut === "ouverte" ? "Ouverte" : "Traitée"}</td>
              </tr>`
            )
            .join("")}
        </tbody>
      </table>`;
  }

  function sectionReevaluation(): string {
    if (!detail?.reevaluation) return "";
    const r = detail.reevaluation;
    return `
      <section class="surface" style="margin-top: var(--space-4);">
        <div class="surface__header">
          <div>
            <div class="surface__title">Réévaluation de seuil proposée</div>
            <div class="surface__meta">Proposée le ${echapper(r.dateProposition)} — en attente de validation</div>
          </div>
        </div>
        <div class="surface__body">
          <p>${formaterFCFA(r.ancienSeuil)} → ${formaterFCFA(r.nouveauSeuil)} (${r.variationPct > 0 ? "+" : ""}${r.variationPct.toFixed(0)} %)</p>
          <p class="fiche__aide">${echapper(r.motif)}</p>
        </div>
      </section>`;
  }

  function vueDetail(): string {
    if (chargementDetail) {
      return `<div class="empty"><div class="empty__title">Chargement du profil…</div></div>`;
    }
    if (!detail) {
      return `<div class="empty"><div class="empty__title">Profil introuvable</div></div>`;
    }
    return `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Conformité · Profilage</span>
          <h1>${echapper(detail.client.nomComplet)}</h1>
          <p class="content__subtitle">${detail.client.categorieLibelle ? echapper(detail.client.categorieLibelle) : "Sans catégorie"} · confiance ${detail.client.confiance === "etabli" ? "établie" : detail.client.confiance === "faible" ? "faible" : "en construction"}</p>
        </div>
        <button class="btn btn--sm" id="retour-liste">← Retour à la liste</button>
      </div>

      ${detail.comptes.length > 1 ? `<section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Dossiers de la même personne</div></div>
        <div class="surface__body surface__body--flush">${sectionComptes()}</div>
      </section>` : ""}

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Baseline comportementale</div></div>
        <div class="surface__body">${sectionBaseline()}</div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Comportement de virement</div></div>
        <div class="surface__body">${sectionVirements()}</div>
      </section>

      ${sectionReevaluation()}

      <section class="surface" style="margin-bottom: var(--space-4); margin-top: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Alertes</div></div>
        <div class="surface__body surface__body--flush">${sectionAlertes()}</div>
      </section>

      <section class="surface">
        <div class="surface__header"><div class="surface__title">Transactions</div></div>
        <div class="surface__body surface__body--flush">${sectionTransactions()}</div>
      </section>
    `;
  }

  function vueListe(): string {
    return `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Conformité</span>
          <h1>Profilage comportemental</h1>
          <p class="content__subtitle">Baseline par client (montants, fréquence, horaires, villes, canaux, bénéficiaires) et alertes quand une opération s'en écarte. Cliquez un client pour son profil détaillé.</p>
        </div>
        <span class="content__count">${clients.length} client${clients.length > 1 ? "s" : ""} profilé${clients.length > 1 ? "s" : ""}</span>
      </div>

      ${message ? `<div class="${message.erreur ? "alerte-inline" : "feedback-bar"}">${echapper(message.texte)}</div>` : ""}

      <section class="surface" style="margin-bottom: var(--space-6);">
        <div class="surface__header">
          <div>
            <div class="surface__title">Clients</div>
            <div class="surface__meta">Seuils et catégories issus de la dernière détection</div>
          </div>
          <div style="display:flex; gap: var(--space-2);">
            <button class="btn btn--sm" id="reevaluer">Proposer des réévaluations</button>
            <button class="btn btn--sm btn--primary" id="detecter">Lancer une détection</button>
          </div>
        </div>
        <div class="surface__body surface__body--flush">${ligneClients()}</div>
      </section>

      <section class="surface">
        <div class="surface__header">
          <div>
            <div class="surface__title">Alertes comportementales et réglementaires</div>
            <div class="surface__meta">Cumuls appréciés par personne, hors virements entre ses propres comptes</div>
          </div>
        </div>
        <div class="surface__body surface__body--flush">${ligneAlertes()}</div>
      </section>
    `;
  }

  function dessiner() {
    container.innerHTML = clientDetailleId ? vueDetail() : vueListe();
    brancher();
  }

  function brancher() {
    if (!session) return;

    container.querySelector("#retour-liste")?.addEventListener("click", fermerDetail);

    container.querySelector("#detecter")?.addEventListener("click", async () => {
      try {
        const n = await detecterProfils();
        message = { texte: `Détection terminée : ${n} alerte${n > 1 ? "s" : ""} nouvelle${n > 1 ? "s" : ""}.`, erreur: false };
        await charger();
      } catch (erreur) {
        message = { texte: `Détection impossible : ${erreur}`, erreur: true };
        dessiner();
      }
    });

    container.querySelector("#reevaluer")?.addEventListener("click", async () => {
      try {
        const n = await proposerReevaluations();
        message = { texte: n === 0 ? "Aucune réévaluation justifiée pour le moment." : `${n} réévaluation${n > 1 ? "s" : ""} proposée${n > 1 ? "s" : ""}, à valider.`, erreur: false };
        dessiner();
      } catch (erreur) {
        message = { texte: `${erreur}`, erreur: true };
        dessiner();
      }
    });

    container.querySelectorAll<HTMLElement>("[data-client]").forEach((element) => {
      element.addEventListener("click", (evenement) => {
        // Un clic sur le bouton "Profil détaillé" déclenche déjà l'ouverture
        // via son propre data-client ; éviter le double-déclenchement quand
        // le clic vient de la ligne qui le contient.
        if ((evenement.target as HTMLElement).closest("[data-action='ouvrir']") && element.dataset.action !== "ouvrir") {
          return;
        }
        const id = element.dataset.client!;
        void ouvrirDetail(id);
      });
    });
  }

  dessiner();
  void charger();
}
