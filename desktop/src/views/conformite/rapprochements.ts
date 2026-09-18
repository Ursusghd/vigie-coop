import { sessionActive } from "../../auth";
import {
  deciderRapprochement,
  detecterRapprochements,
  listerRapprochements,
  type Reconciliation,
  type Verdict,
} from "../../identity-api";

const VERDICTS: Record<Verdict, string> = {
  exact: "Identique",
  proche: "Proche",
  absent: "Non renseigné",
  different: "Différent",
};

function echapper(valeur: unknown): string {
  return String(valeur ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#039;");
}

export function renderRapprochements(container: HTMLElement) {
  let rapprochements: Reconciliation[] = [];
  let chargement = true;
  let erreur = "";
  const acteur = sessionActive()?.nom ?? "Agent de conformité";

  function dessiner() {
    const enAttente = rapprochements.filter(
      (rapprochement) => rapprochement.decision === null || rapprochement.decision === "reporte",
    );
    container.innerHTML = `<div class="content__header">
      <div class="content__title">
        <span class="content__eyebrow">Conformité</span>
        <h1>Rapprochements d'identité</h1>
        <p class="content__subtitle">Dossiers susceptibles de représenter une même personne.</p>
      </div>
      <span class="content__count">${enAttente.length} à vérifier</span>
    </div>
    <div id="liste-rapprochements">
      ${chargement ? `<div class="empty"><div class="empty__title">Analyse des identités...</div></div>` : erreur ? `<div class="empty"><div class="empty__title">Rapprochements indisponibles</div><p>${echapper(erreur)}</p><button class="btn btn--sm" id="reessayer">Réessayer</button></div>` : enAttente.length === 0 ? `<div class="empty"><div class="empty__title">Aucun rapprochement en attente</div><p>Les décisions sont conservées avec les dossiers concernés.</p></div>` : enAttente.map(carteHtml).join("")}
    </div>`;

    container.querySelector("#reessayer")?.addEventListener("click", () => void charger());
    container.querySelectorAll<HTMLButtonElement>("[data-action]").forEach((bouton) => {
      bouton.addEventListener("click", async () => {
        const id = bouton.dataset.id;
        const action = bouton.dataset.action as "fusion" | "distinctes" | "reporte";
        if (!id) return;
        try {
          await deciderRapprochement(id, action, acteur);
          await charger(false);
        } catch (cause) {
          erreur = String(cause);
          dessiner();
        }
      });
    });
  }

  function carteHtml(rapprochement: Reconciliation): string {
    return `<section class="surface" style="margin-bottom: var(--space-4);">
      <div class="surface__header">
        <div>
          <div class="surface__title">${echapper(rapprochement.nomCompletA)} · ${echapper(rapprochement.nomCompletB)}</div>
          <div class="surface__meta">Indice de rapprochement : ${(rapprochement.fiabilite * 100).toFixed(0)} %</div>
        </div>
        <span class="severity severity--moderee">À VÉRIFIER</span>
      </div>
      <div class="surface__body surface__body--flush table-scroll">
        <table class="table confrontation">
          <thead><tr><th>Champ</th><th>Dossier A</th><th>Dossier B</th><th>Verdict</th></tr></thead>
          <tbody>${rapprochement.champs.map((champ) => `<tr class="confrontation--${champ.verdict}">
            <td>${echapper(champ.libelle)}</td><td>${echapper(champ.valeurA)}</td><td>${echapper(champ.valeurB)}</td>
            <td><span class="verdict verdict--${champ.verdict}">${VERDICTS[champ.verdict]}</span></td>
          </tr>`).join("")}</tbody>
        </table>
      </div>
      <div class="surface__body screening-actions">
        <span>Décision nominative conservée avec les deux dossiers</span>
        <div>
          <button class="btn btn--sm" data-action="distinctes" data-id="${echapper(rapprochement.id)}">Personnes différentes</button>
          <button class="btn btn--sm" data-action="reporte" data-id="${echapper(rapprochement.id)}">Reporter</button>
          <button class="btn btn--sm btn--primary" data-action="fusion" data-id="${echapper(rapprochement.id)}">Même personne</button>
        </div>
      </div>
    </section>`;
  }

  async function charger(relancerDetection = true) {
    chargement = true;
    erreur = "";
    dessiner();
    try {
      if (relancerDetection) await detecterRapprochements();
      rapprochements = await listerRapprochements();
    } catch (cause) {
      erreur = String(cause);
    } finally {
      chargement = false;
      dessiner();
    }
  }

  dessiner();
  void charger();
}
