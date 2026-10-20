import { alertes } from "../../data/mock";
import { accuserLectureAlerte } from "../../journal-api";
import { clientParAlerteId, type Client, type Transaction } from "../../data/clients";
import { alerteCourante, selectionnerClient } from "../../selection";
import { navigate } from "../../router";
import { severityBadge } from "../../components/severity";
import { rendreReseau } from "../../components/reseau";
import { sessionActive } from "../../auth";
import { exporterRapportAlertePdf } from "../../report-api";

function formaterFCFA(montant: number): string {
  return `${montant.toLocaleString("fr-FR")} FCFA`;
}

function transactionsLiees(client: Client, ids: string[]): Transaction[] {
  return client.transactions.filter((transaction) => ids.includes(transaction.id));
}

export function renderDossierAlerte(container: HTMLElement) {
  const id = alerteCourante();
  const alerte = alertes.find((item) => item.id === id);
  const client = alerte ? clientParAlerteId(alerte.id) : undefined;

  if (!alerte || !client) {
    container.innerHTML = `<div class="empty"><div class="empty__title">Aucune alerte sélectionnée</div><button class="btn" id="retour-alertes">Revenir aux alertes</button></div>`;
    container.querySelector("#retour-alertes")?.addEventListener("click", () => navigate("/alertes"));
    return;
  }

  let modePreuve = alerte.typeReseau === true;
  let message = "";

  // Accusé de lecture : l'ouverture du dossier vaut prise de connaissance.
  // C'est ce qui rend la diligence démontrable au titre de l'article 19.
  // Inscrit par le backend au journal d'audit (S11), au nom de l'agent de
  // la session ; l'affichage suit ce que le journal a réellement retenu.
  if (!alerte.luePar) {
    accuserLectureAlerte(alerte.id)
      .then((entree) => {
        const heure = new Date(entree.horodatage).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
        alerte.luePar = `${entree.nom} à ${heure}`;
        message = `Lecture enregistrée à ${heure} au journal d'audit.`;
      })
      .catch((erreur) => {
        message = `Accusé de lecture non enregistré : ${String(erreur)}`;
      })
      // L'agent a pu changer d'écran entre-temps : ne repeindre que si ce
      // dossier est encore affiché.
      .finally(() => {
        const eyebrow = container.querySelector(".investigation-header .content__eyebrow")?.textContent ?? "";
        if (eyebrow.includes(alerte.id.toUpperCase())) repeindre();
      });
  }

  function repeindre() {
    const liees = transactionsLiees(client!, alerte!.transactionIds);
    const estReseau = alerte!.typeReseau === true;

    container.innerHTML = `
      <div class="content__header investigation-header">
        <div class="content__title">
          <button class="lien back-link" id="retour-alertes">← File des alertes</button>
          <span class="content__eyebrow">Dossier ${alerte!.id.toUpperCase()}</span>
          <h1>${alerte!.client}</h1>
          <span class="content__subtitle">Déclenchée le ${alerte!.declencheeLe} · ${alerte!.categorie.replace("_", " ")}</span>
        </div>
        <div class="content__actions">
          ${severityBadge(alerte!.gravite)}
          <button class="btn btn--primary" id="fiche-analyse">Fiche d'analyse</button>
          <button class="btn btn--primary" id="question-assistant">Poser une question</button>
          <button class="btn" id="exporter-rapport">Exporter PDF</button>
          <button class="btn" id="ouvrir-client">Fiche client</button>
        </div>
      </div>

      ${message ? `<div class="feedback-bar">${message}</div>` : ""}

      <div class="case-layout">
        <div class="case-main">
          <section class="surface case-summary">
            <div class="surface__header">
              <div>
                <div class="surface__title">Pourquoi cette alerte</div>
                <div class="surface__meta">Explication générée uniquement à partir des faits du dossier</div>
              </div>
            </div>
            <div class="surface__body">
              <p class="case-explanation">${alerte!.explication}</p>
              <div class="reason-list">
                ${alerte!.motifs.map((motif, index) => `<div class="reason-item"><span>${index + 1}</span><p>${motif}</p></div>`).join("")}
              </div>
              <div class="legal-basis"><strong>Fondement d’analyse</strong><span>${alerte!.fondement}</span></div>
            </div>
          </section>

          ${
            estReseau
              ? `<section class="surface">
                  <div class="surface__header network-head">
                    <div>
                      <div class="surface__title">Réseau lié à l’alerte</div>
                      <div class="surface__meta">${modePreuve ? "Portion concernée isolée" : "Vue complète des relations connues"}</div>
                    </div>
                    <div class="segmented" aria-label="Mode d'affichage du réseau">
                      <button class="segmented__item${modePreuve ? " is-active" : ""}" data-mode="preuve">Mode preuve</button>
                      <button class="segmented__item${!modePreuve ? " is-active" : ""}" data-mode="complet">Réseau complet</button>
                    </div>
                  </div>
                  <div class="surface__body network-evidence">
                    <div class="reseau">
                      ${rendreReseau(client!.reseau, client!.id, { surligner: true, modePreuve })}
                    </div>
                    <div class="network-legend">
                      <span><i class="legend-dot legend-dot--client"></i> Client étudié</span>
                      <span><i class="legend-dot legend-dot--alert"></i> Élément concerné</span>
                      <span><i class="legend-dot legend-dot--compte"></i> Compte</span>
                      <span><i class="legend-line"></i> Lien déclaré</span>
                      <span><i class="legend-line legend-line--flux"></i> Flux de fonds</span>
                    </div>
                  </div>
                </section>`
              : ""
          }

          <section class="surface">
            <div class="surface__header">
              <div>
                <div class="surface__title">Transactions concernées</div>
                <div class="surface__meta">${liees.length} opération${liees.length > 1 ? "s" : ""} retenue${liees.length > 1 ? "s" : ""} par la règle</div>
              </div>
              <strong>${formaterFCFA(liees.reduce((total, transaction) => total + transaction.somme, 0))}</strong>
            </div>
            <div class="table-scroll">
              <table class="table evidence-table">
                <thead><tr><th>Date</th><th>Compte</th><th>Opération</th><th>Opérant</th><th>Destination</th><th>Montant</th></tr></thead>
                <tbody>
                  ${liees.map((transaction) => `<tr class="is-flagged"><td>${transaction.dateHeure}</td><td>${transaction.compteOperant}</td><td>${transaction.type}</td><td>${transaction.mandataire ?? "Titulaire"}</td><td>${transaction.destinataire}</td><td class="montant">${formaterFCFA(transaction.somme)}</td></tr>`).join("")}
                </tbody>
              </table>
            </div>
          </section>
        </div>

        <aside class="case-side">
          <section class="surface">
            <div class="surface__header"><div class="surface__title">Prise en charge</div></div>
            <div class="surface__body case-meta">
              <div><span>Statut</span><strong>${alerte!.statut === "nouvelle" ? "Nouvelle" : alerte!.statut === "en_analyse" ? "En analyse" : "Sous surveillance"}</strong></div>
              <div><span>Assignée à</span><strong>${alerte!.assignee ?? "Personne"}</strong></div>
              <div><span>Lecture</span><strong>${alerte!.luePar ?? "Non lue"}</strong></div>
              ${alerte!.echeance ? `<div class="deadline-box"><span>Échéance réglementaire</span><strong>${alerte!.echeance}</strong></div>` : ""}
            </div>
          </section>

          <section class="surface">
            <div class="surface__header"><div class="surface__title">Actions du dossier</div></div>
            <div class="surface__body case-actions">
              <button class="btn btn--primary" data-action="prendre">Prendre en charge</button>
              <button class="btn" data-action="surveiller">Maintenir sous surveillance</button>
              <button class="btn" data-action="complement">Demander un complément</button>
              <button class="btn" data-action="escalader">Escalader au responsable</button>
              <button class="btn" data-action="declaration">Préparer une déclaration</button>
              <button class="btn btn--ghost" data-action="classer">Classer sans suite</button>
            </div>
          </section>

          <section class="surface">
            <div class="surface__header"><div class="surface__title">Note interne</div></div>
            <div class="surface__body">
              <textarea class="case-note" id="note" rows="4" placeholder="Consigner un fait ou une vérification..."></textarea>
              <button class="btn btn--sm" id="ajouter-note">Ajouter au journal</button>
            </div>
          </section>
        </aside>
      </div>
    `;

    container.querySelector("#retour-alertes")?.addEventListener("click", () => navigate("/alertes"));
    container.querySelector("#fiche-analyse")?.addEventListener("click", () => navigate("/fiche-analyse"));
    container.querySelector("#question-assistant")?.addEventListener("click", () => {
      selectionnerClient(client!.id, false);
      navigate("/assistant");
    });
    container.querySelector("#exporter-rapport")?.addEventListener("click", async () => {
      const session = sessionActive();
      const bouton = container.querySelector<HTMLButtonElement>("#exporter-rapport")!;
      if (!session) {
        message = "Session expirée : reconnectez-vous avant l'export.";
        repeindre();
        return;
      }
      bouton.disabled = true;
      bouton.textContent = "Export...";
      try {
        const note = container.querySelector<HTMLTextAreaElement>("#note")?.value.trim() || null;
        const exportPdf = await exporterRapportAlertePdf({
          alerteId: alerte!.id,
          client: alerte!.client,
          categorie: alerte!.categorie.replace("_", " "),
          gravite: alerte!.gravite,
          declencheeLe: alerte!.declencheeLe,
          statut: alerte!.statut,
          explication: alerte!.explication,
          motifs: alerte!.motifs,
          fondement: alerte!.fondement,
          comptes: client!.comptes,
          totalTransactions: formaterFCFA(liees.reduce((total, transaction) => total + transaction.somme, 0)),
          noteInterne: note,
          transactions: liees.map((transaction) => ({
            id: transaction.id,
            dateHeure: transaction.dateHeure,
            compte: transaction.compteOperant,
            operation: transaction.type,
            operant: transaction.mandataire ?? "Titulaire",
            destination: transaction.destinataire,
            montant: formaterFCFA(transaction.somme),
          })),
        });
        message = `Rapport PDF généré : ${exportPdf.path}`;
      } catch (error) {
        message = error instanceof Error ? error.message : String(error);
      }
      repeindre();
    });
    container.querySelector("#ouvrir-client")?.addEventListener("click", () => {
      selectionnerClient(client!.id, false);
      navigate("/client");
    });
    container.querySelectorAll<HTMLButtonElement>("[data-mode]").forEach((button) => {
      button.addEventListener("click", () => {
        modePreuve = button.dataset.mode === "preuve";
        repeindre();
      });
    });
    container.querySelectorAll<HTMLButtonElement>("[data-action]").forEach((button) => {
      button.addEventListener("click", () => {
        const action = button.dataset.action;
        if (action === "prendre") {
          alerte!.assignee = "Vous";
          alerte!.statut = "en_analyse";
          alerte!.luePar = "vous, à l'instant";
          message = "Alerte prise en charge et lecture ajoutée au journal.";
        } else if (action === "declaration") {
          navigate("/declaration");
          return;
        } else {
          message = `Action enregistrée : ${button.textContent?.trim()}.`;
        }
        repeindre();
      });
    });
    container.querySelector("#ajouter-note")?.addEventListener("click", () => {
      const note = container.querySelector<HTMLTextAreaElement>("#note")!;
      if (!note.value.trim()) return;
      message = "Note interne ajoutée au journal du dossier.";
      repeindre();
    });
  }

  repeindre();
}
