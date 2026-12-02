import { alertes, dossiers } from "../../data/mock";
import { clientParAlerteId } from "../../data/clients";
import { selectionnerAlerte, selectionnerMembre } from "../../selection";
import { navigate } from "../../router";
import { sessionActive } from "../../auth";
import { severityBadge } from "../../components/severity";

function echapper(texte: string): string {
  return texte.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export function renderTableauBordConformite(container: HTMLElement) {
  const nonLues = alertes.filter((alerte) => !alerte.luePar);
  const critiques = alertes.filter((alerte) => alerte.gravite === "critique");
  const enAttente = dossiers.filter((dossier) => dossier.statut === "en_attente_validation");

  container.innerHTML = `
    <div class="content__header">
      <div class="content__title">
        <span class="content__eyebrow">Poste conformité · ${new Date().toLocaleDateString("fr-FR", { day: "numeric", month: "long", year: "numeric" })}</span>
        <h1>Bonjour, ${echapper(sessionActive()?.nom ?? "")}</h1>
        <span class="content__subtitle">Voici les dossiers qui réclament votre attention aujourd’hui.</span>
      </div>
      <button class="btn btn--primary" id="ouvrir-alertes">Ouvrir la file de travail</button>
    </div>

    <div class="compliance-metrics">
      <button class="metric-panel metric-panel--urgent" data-route="/alertes">
        <span class="metric-panel__label">Alertes non lues</span>
        <strong>${nonLues.length}</strong>
        <small>${critiques.length} critique${critiques.length > 1 ? "s" : ""} à analyser</small>
      </button>
      <button class="metric-panel" data-route="/validation">
        <span class="metric-panel__label">Comptes à valider</span>
        <strong>${enAttente.length}</strong>
        <small>Le plus ancien : 18 h</small>
      </button>
      <div class="metric-panel">
        <span class="metric-panel__label">Délai moyen de lecture</span>
        <strong>18 min</strong>
        <small>Objectif interne : moins de 30 min</small>
      </div>
      <div class="metric-panel">
        <span class="metric-panel__label">Échéance la plus proche</span>
        <strong>4 h 12</strong>
        <small>Dossier KOFFI Jean</small>
      </div>
    </div>

    <div class="compliance-grid">
      <div class="compliance-main">
        <section class="surface">
          <div class="surface__header">
            <div>
              <div class="surface__title">Priorités immédiates</div>
              <div class="surface__meta">Classées par gravité puis par échéance</div>
            </div>
            <button class="lien" id="voir-alertes">Voir les alertes</button>
          </div>
          <div class="surface__body--flush">
            ${alertes
              .map(
                (alerte) => `<button class="priority-row" data-alerte="${alerte.id}">
                  <span class="priority-row__marker priority-row__marker--${alerte.gravite}"></span>
                  <span class="priority-row__body"><strong>${alerte.client}</strong><small>${alerte.motifs[0]}</small></span>
                  ${severityBadge(alerte.gravite)}
                  <span class="priority-row__time">${alerte.echeance ? `${alerte.echeance} restantes` : alerte.recueA}</span>
                  <span class="priority-row__arrow">→</span>
                </button>`
              )
              .join("")}
          </div>
        </section>

        <section class="surface">
          <div class="surface__header">
            <div>
              <div class="surface__title">Validations en attente</div>
              <div class="surface__meta">Dossiers complets transmis par le front office</div>
            </div>
            <button class="lien" id="voir-validations">Voir la file</button>
          </div>
          <div class="surface__body--flush">
            ${enAttente
              .map(
                (dossier) => `<button class="validation-row" data-dossier="${dossier.id}">
                  <span class="avatar-initials">${dossier.recu.prenoms[0]}${dossier.recu.nom[0]}</span>
                  <span><strong>${dossier.recu.nom} ${dossier.recu.prenoms}</strong><small>${dossier.piecesRequises.length} pièces · Aucun mandataire · Transmis ${dossier.transmisLe}</small></span>
                  <span class="status-text">Dossier complet</span>
                  <span>→</span>
                </button>`
              )
              .join("")}
          </div>
        </section>
      </div>

      <aside class="compliance-side">
        <section class="surface focus-panel">
          <div class="surface__header"><div class="surface__title">À surveiller aujourd’hui</div></div>
          <div class="surface__body">
            <div class="focus-item"><strong>1 échéance légale</strong><span>À traiter avant 14:00</span></div>
            <div class="focus-item"><strong>2 réseaux liés</strong><span>Un même mandataire apparaît dans les dossiers KOFFI et ADJOVI.</span></div>
            <div class="focus-item"><strong>Listes à jour</strong><span>Dernière synchronisation il y a 3 h.</span></div>
          </div>
        </section>
        <section class="surface">
          <div class="surface__header"><div class="surface__title">Accès rapide</div></div>
          <div class="surface__body quick-actions">
            <button data-route="/clients"><span>Base clients</span><small>Rechercher dans tous les dossiers</small></button>
            <button data-route="/validation"><span>Validation des comptes</span><small>Contrôler les ouvertures reçues</small></button>
            <button data-route="/alertes"><span>Alertes réseau</span><small>Examiner graphes et transactions</small></button>
          </div>
        </section>
      </aside>
    </div>
  `;

  container.querySelector("#ouvrir-alertes")?.addEventListener("click", () => navigate("/alertes"));
  container.querySelector("#voir-alertes")?.addEventListener("click", () => navigate("/alertes"));
  container.querySelector("#voir-validations")?.addEventListener("click", () => navigate("/validation"));
  container.querySelectorAll<HTMLElement>("[data-route]").forEach((element) => element.addEventListener("click", () => navigate(element.dataset.route!)));
  container.querySelectorAll<HTMLElement>("[data-alerte]").forEach((element) => {
    element.addEventListener("click", () => {
      const alerte = alertes.find((item) => item.id === element.dataset.alerte);
      if (!alerte || !clientParAlerteId(alerte.id)) return;
      selectionnerAlerte(alerte.id);
      navigate("/alerte");
    });
  });
  container.querySelectorAll<HTMLElement>("[data-dossier]").forEach((element) => {
    element.addEventListener("click", () => {
      selectionnerMembre(element.dataset.dossier!);
      navigate("/validation/dossier");
    });
  });
}
