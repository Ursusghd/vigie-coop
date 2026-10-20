import { sessionActive } from "../../auth";
import { importerFichierCore, type CoreImportKind, type CoreImportResult } from "../../import-api";
import { renouvelerJetonApi } from "../../appairage-api";

type ImportSlot = {
  kind: CoreImportKind;
  title: string;
  meta: string;
  expected: string[];
};

const SLOTS: ImportSlot[] = [
  {
    kind: "accounts",
    title: "Nouveaux comptes",
    meta: "CSV, XLSX ou XLS exporté du core banking",
    expected: [
      "numero_compte",
      "identifiant_client / npi / rccm",
      "nom_client / titulaire",
      "type_personne",
      "date_ouverture",
      "ville, profession, activite, revenu_mensuel (facultatifs)",
    ],
  },
  {
    kind: "transactions",
    title: "Transactions de la journée",
    meta: "Batch journalier, traité dès réception",
    expected: [
      "reference",
      "compte_source",
      "compte_destination",
      "montant",
      "date_operation",
      "devise",
      "type_operation, canal, ville, pays_contrepartie (facultatifs)",
    ],
  },
];

function renderResult(result: CoreImportResult): string {
  return `
    <div class="import-result">
      <div><span>Lignes lues</span><strong>${result.totalRows}</strong></div>
      <div><span>Créées</span><strong>${result.insertedRows}</strong></div>
      <div><span>Mises à jour</span><strong>${result.updatedRows}</strong></div>
      <div><span>Rejetées</span><strong>${result.rejectedRows}</strong></div>
      <div><span>Liens réseau</span><strong>${result.projectionEdgeCount}</strong></div>
    </div>
    <div class="import-result">
      <div><span>Transmises au profilage</span><strong>${result.profilageTransactionsTransmises}</strong></div>
      <div><span>Écartées du profilage</span><strong>${result.profilageTransactionsEcartees}</strong></div>
      <div><span>Nouvelles alertes de profil</span><strong>${result.alertesProfilage}</strong></div>
      <div><span>Nouvelles alertes de règles locales</span><strong>${result.alertesReglesLocales}</strong></div>
    </div>
    ${
      result.errors.length === 0
        ? `<div class="feedback-bar">Import terminé sans erreur bloquante.</div>`
        : `<div class="import-errors">
            <div class="surface__meta">Erreurs affichées : ${result.errors.length}${result.rejectedRows > result.errors.length ? ` sur ${result.rejectedRows}` : ""}</div>
            ${result.errors
              .map(
                (error) => `
                  <div class="import-error">
                    <strong>Ligne ${error.rowNumber}</strong>
                    <span>${error.message}</span>
                    <code>${error.rawRow}</code>
                  </div>`
              )
              .join("")}
          </div>`
    }
  `;
}

function renderSlot(slot: ImportSlot, state: string): string {
  return `
    <section class="surface import-card" data-kind="${slot.kind}">
      <div class="surface__header">
        <div>
          <div class="surface__title">${slot.title}</div>
          <div class="surface__meta">${slot.meta}</div>
        </div>
        <label class="btn btn--primary import-picker">
          Choisir fichier
          <input class="import-input" type="file" accept=".csv,.xlsx,.xls" data-file-kind="${slot.kind}" />
        </label>
      </div>
      <div class="surface__body">
        <div class="import-schema">
          ${slot.expected.map((column) => `<span>${column}</span>`).join("")}
        </div>
        <div class="import-state" id="import-state-${slot.kind}">
          ${state}
        </div>
      </div>
    </section>
  `;
}

function echapper(texte: string): string {
  return texte.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export function renderImports(container: HTMLElement) {
  // Résultat du dernier renouvellement du jeton mobile : le chemin du
  // fichier (jamais la valeur du jeton), ou l'erreur.
  let etatJeton = "";
  const states: Record<CoreImportKind, string> = {
    accounts: `<div class="empty empty--compact"><div class="empty__title">Aucun fichier de comptes importé</div></div>`,
    transactions: `<div class="empty empty--compact"><div class="empty__title">Aucun fichier de transactions importé</div></div>`,
  };

  function repeindre() {
    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Alimentation locale</span>
          <h1>Import core banking</h1>
          <p class="content__subtitle">Pour les structures sans API, Vigie Coop accepte des fichiers batch. Après chaque import, le graphe réseau est recalculé, les opérations sont versées au profilage comportemental, dont la détection est relancée, puis les règles locales sont réévaluées.</p>
        </div>
      </div>

      <div class="import-layout">
        ${SLOTS.map((slot) => renderSlot(slot, states[slot.kind])).join("")}
      </div>

      <section class="surface import-guide">
        <div class="surface__header">
          <div>
            <div class="surface__title">Règles d'intégration</div>
            <div class="surface__meta">Formats tolérés par l'import batch</div>
          </div>
        </div>
        <div class="surface__body">
          <div class="import-guide__grid">
            <div><strong>CSV</strong><span>Séparateur virgule ou point-virgule détecté automatiquement.</span></div>
            <div><strong>Excel</strong><span>Première feuille utilisée, première ligne considérée comme en-tête.</span></div>
            <div><strong>Réseau</strong><span>Les transactions importées alimentent les liens E1, E2 et E3.</span></div>
            <div><strong>Profilage</strong><span>Un dossier par compte. Dépôt rattaché au compte crédité, retrait et virement au compte débité ; sans type_operation, l'opération est lue comme un virement. Les alertes apparaissent dans Profilage et Alertes.</span></div>
            <div><strong>Temps réel</strong><span>Sans API core banking, les traitements démarrent dès que le fichier est reçu.</span></div>
          </div>
        </div>
      </section>

      <section class="surface import-guide">
        <div class="surface__header">
          <div>
            <div class="surface__title">Application mobile</div>
            <div class="surface__meta">Jeton d'appairage de l'API (fichier api-token.txt du répertoire de données)</div>
          </div>
          <button class="btn" id="renouveler-jeton-api">Renouveler le jeton</button>
        </div>
        <div class="surface__body">
          <p class="surface__meta">À faire après la perte d'un téléphone appairé ou le départ d'un agent : l'ancien jeton est refusé immédiatement, le mobile devra saisir le nouveau.</p>
          ${etatJeton}
        </div>
      </section>
    `;

    container.querySelector("#renouveler-jeton-api")?.addEventListener("click", async () => {
      try {
        const chemin = await renouvelerJetonApi();
        etatJeton = `<div class="feedback-bar">Nouveau jeton écrit dans ${echapper(chemin)}.</div>`;
      } catch (error) {
        etatJeton = `<div class="form-error">${echapper(error instanceof Error ? error.message : String(error))}</div>`;
      }
      repeindre();
    });

    container.querySelectorAll<HTMLInputElement>(".import-input").forEach((input) => {
      input.addEventListener("change", async () => {
        const file = input.files?.[0];
        const kind = input.dataset.fileKind as CoreImportKind;
        const session = sessionActive();
        if (!file || !session) return;

        const stateEl = container.querySelector<HTMLElement>(`#import-state-${kind}`)!;
        stateEl.innerHTML = `<div class="import-progress">Import de ${file.name}...</div>`;
        try {
          const result = await importerFichierCore(kind, file);
          states[kind] = renderResult(result);
        } catch (error) {
          states[kind] = `<div class="form-error">${error instanceof Error ? error.message : String(error)}</div>`;
        }
        repeindre();
      });
    });
  }

  repeindre();
}
