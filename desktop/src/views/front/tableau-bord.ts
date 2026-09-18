import { dossiers, elementsManquants, tauxCompletude } from "../../data/mock";
import { selectionnerMembre } from "../../selection";
import { navigate } from "../../router";

function ouvrir(id: string) {
  selectionnerMembre(id);
  navigate("/front/membre");
}

export function renderTableauBord(container: HTMLElement) {
  const aCompleter = dossiers.filter((d) => d.statut === "a_completer");
  const enAttente = dossiers.filter((d) => d.statut === "en_attente_validation");
  const renvoyes = dossiers.filter((d) => d.statut === "renvoye");
  const valides = dossiers.filter((d) => d.statut === "valide");
  const transmis = dossiers.filter((d) => d.statut !== "a_completer");
  const presqueComplets = aCompleter.filter((d) => elementsManquants(d).length === 1);
  const priorites = [...renvoyes, ...presqueComplets, ...aCompleter.filter((d) => elementsManquants(d).length > 1)];

  container.innerHTML = `
    <div class="content__header">
      <div class="content__title">
        <span class="content__eyebrow">Front office</span>
        <h1>File d'accueil membres</h1>
        <p class="content__subtitle">Compléter les dossiers reçus du système existant, joindre les pièces requises et transmettre uniquement les dossiers prêts.</p>
      </div>
      <div class="content__actions">
        <button class="btn btn--primary" id="voir-membres">Nouveaux membres</button>
      </div>
    </div>

    <div class="front-strip">
      <div class="front-metric front-metric--focus">
        <div class="front-metric__value">${aCompleter.length}</div>
        <div class="front-metric__label">Dossiers à compléter</div>
        <div class="front-metric__foot">${presqueComplets.length} presque prêts</div>
      </div>
      <div class="front-metric ${renvoyes.length > 0 ? "front-metric--warn" : ""}">
        <div class="front-metric__value">${renvoyes.length}</div>
        <div class="front-metric__label">Renvoyés à corriger</div>
        <div class="front-metric__foot">Motif visible dans la fiche</div>
      </div>
      <div class="front-metric">
        <div class="front-metric__value">${enAttente.length}</div>
        <div class="front-metric__label">En validation conformité</div>
        <div class="front-metric__foot">Aucun motif sensible affiché</div>
      </div>
      <div class="front-metric">
        <div class="front-metric__value">${valides.length}</div>
        <div class="front-metric__label">Validés récemment</div>
        <div class="front-metric__foot">${transmis.length} transmis au total</div>
      </div>
    </div>

    <div class="front-workspace">
      <div class="front-main">
        <section class="surface">
          <div class="surface__header">
            <div>
              <div class="surface__title">À traiter maintenant</div>
              <div class="surface__meta">${priorites.length} dossiers classés par urgence opérationnelle</div>
            </div>
          </div>
          <div class="surface__body surface__body--flush" id="priorite"></div>
        </section>

        <section class="surface">
          <div class="surface__header">
            <div>
              <div class="surface__title">Activité récente</div>
              <div class="surface__meta">Dossiers transmis et décisions reçues</div>
            </div>
            ${transmis.length > 3 ? `<button class="lien" id="voir-historique">Voir tout</button>` : ""}
          </div>
          <div class="surface__body surface__body--flush" id="apercu-historique"></div>
        </section>
      </div>

      <aside class="front-side">
        <section class="surface">
          <div class="surface__header">
            <div class="surface__title">Points de vigilance</div>
          </div>
          <div class="surface__body">
            <ul class="quick-list">
              <li class="quick-list__item">
                <span class="quick-list__mark">1</span>
                <div>
                  <div class="quick-list__title">Mandataires complets</div>
                  <div class="quick-list__text">NPI, pièce et fichier sont nécessaires avant transmission.</div>
                </div>
              </li>
              <li class="quick-list__item">
                <span class="quick-list__mark">2</span>
                <div>
                  <div class="quick-list__title">Pièces lisibles</div>
                  <div class="quick-list__text">Un document illisible reviendra depuis la conformité.</div>
                </div>
              </li>
              <li class="quick-list__item">
                <span class="quick-list__mark">3</span>
                <div>
                  <div class="quick-list__title">Neutralité au guichet</div>
                  <div class="quick-list__text">Le front office ne voit jamais les alertes ni les motifs de soupçon.</div>
                </div>
              </li>
            </ul>
          </div>
        </section>

        <section class="surface">
          <div class="surface__header">
            <div class="surface__title">État de l'outil</div>
          </div>
          <div class="surface__body">
            <div class="field-grid" style="grid-template-columns: 1fr;">
              <div class="field"><span class="field__label">Connexion</span><span class="field__value">Connecté au système central</span></div>
              <div class="field"><span class="field__label">Listes réglementaires</span><span class="field__value">Synchronisées il y a 3 h</span></div>
              <div class="field"><span class="field__label">Synchronisation</span><span class="field__value">Active en continu</span></div>
            </div>
          </div>
        </section>
      </aside>
    </div>
  `;

  const prioriteEl = container.querySelector("#priorite")!;

  if (priorites.length === 0) {
    prioriteEl.outerHTML = `<div class="empty"><div class="empty__title">Rien de prioritaire pour l'instant</div></div>`;
  } else {
    prioriteEl.innerHTML = priorites
      .map((d) => {
        const manque = elementsManquants(d);
        const taux = tauxCompletude(d);
        const action = d.statut === "renvoye" ? "Corriger" : taux >= 100 ? "Transmettre" : "Compléter";
        const detail =
          d.statut === "renvoye"
            ? d.motifRenvoi ?? "Complément demandé par la conformité"
            : manque.length === 1
              ? `Dernier élément : ${manque[0]}`
              : `${manque.length} éléments manquants`;
        return `
      <div class="work-item">
        <div class="work-item__main">
          <div class="work-item__name">${d.recu.nom} ${d.recu.prenoms}</div>
          <div class="work-item__detail">${d.recu.profession} · ${d.recu.telephone} · reçu ${d.recuLe}</div>
          <div class="work-item__missing">${detail}</div>
        </div>
        <div class="work-item__status">
          <div class="progress">
            <div class="progress__track"><div class="progress__bar" style="width: ${taux}%"></div></div>
            <div class="progress__label">${taux}% complet</div>
          </div>
        </div>
        <div class="dossier-card__actions">
          <button class="btn btn--sm" data-id="${d.id}">${action}</button>
        </div>
      </div>
    `;
      })
      .join("");

    prioriteEl.querySelectorAll<HTMLButtonElement>("[data-id]").forEach((btn) => {
      btn.addEventListener("click", () => ouvrir(btn.dataset.id!));
    });
  }

  container.querySelector("#voir-membres")?.addEventListener("click", () => navigate("/front/membres"));

  const apercuHistoriqueEl = container.querySelector("#apercu-historique")!;
  if (transmis.length === 0) {
    apercuHistoriqueEl.outerHTML = `<div class="empty"><div class="empty__title">Aucun dossier transmis</div></div>`;
  } else {
    apercuHistoriqueEl.innerHTML = transmis
      .slice(0, 3)
      .map(
        (d) => `
      <div class="dossier-card dossier-card--clic" data-id="${d.id}">
        <div class="dossier-card__main">
          <div class="dossier-card__nom">${d.recu.nom} ${d.recu.prenoms}</div>
          <div class="dossier-card__meta">
            <span>Transmis ${d.transmisLe}</span>
            <span class="dossier-card__dot"></span>
            <span>${d.recu.typePiece} ${d.recu.numeroPiece}</span>
          </div>
        </div>
        <span class="severity severity--${d.statut === "renvoye" ? "moderee" : "info"}">
          ${d.statut === "en_attente_validation" ? "En attente" : d.statut === "valide" ? "Validé" : "Renvoyé"}
        </span>
      </div>
    `
      )
      .join("");

    apercuHistoriqueEl.querySelectorAll<HTMLElement>("[data-id]").forEach((row) => {
      row.addEventListener("click", () => ouvrir(row.dataset.id!));
    });
  }

  container.querySelector("#voir-historique")?.addEventListener("click", () => navigate("/front/historique"));
}
