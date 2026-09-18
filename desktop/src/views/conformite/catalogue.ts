import {
  LIBELLE_FAMILLE,
  LIBELLE_RISQUE,
  LIBELLE_STATUT,
  listerReglesCatalogue,
  listerScenariosCatalogue,
  syntheseCatalogue,
  type FamilleRegle,
  type RegleCatalogue,
  type ScenarioCatalogue,
  type SyntheseCatalogue,
} from "../../catalogue-api";

// Écran « Catalogue de détection » : la liste de ce que le moteur sait
// détecter, à montrer telle quelle à un auditeur.
//
// Le parti pris d'affichage : la distinction entre obligation légale et
// indicateur de risque est mise au premier plan, avant le reste. C'est le
// point sur lequel un audit mordrait en premier — présenter un seuil interne
// comme une obligation exposerait l'institution, et l'inverse ferait croire
// qu'une obligation est facultative.

const ORDRE_FAMILLES: FamilleRegle[] = [
  "sanctions",
  "structuration",
  "mule",
  "graphe",
  "identite",
  "comportement",
  "proliferation",
];

const CLASSE_RISQUE: Record<string, string> = {
  faible: "severity--info",
  modere: "severity--moderee",
  eleve: "severity--elevee",
  critique: "severity--critique",
};

function echapper(texte: string): string {
  return texte.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

export function renderCatalogue(container: HTMLElement) {
  let regles: RegleCatalogue[] = [];
  let scenarios: ScenarioCatalogue[] = [];
  let synthese: SyntheseCatalogue | null = null;
  let familleActive: FamilleRegle | "toutes" = "toutes";
  let vue: "regles" | "scenarios" = "regles";
  let detailOuvert: string | null = null;
  let erreur: string | null = null;

  async function charger() {
    try {
      [regles, scenarios, synthese] = await Promise.all([
        listerReglesCatalogue(),
        listerScenariosCatalogue(),
        syntheseCatalogue(),
      ]);
    } catch (e) {
      erreur = `Lecture du catalogue impossible : ${e}`;
    }
    dessiner();
  }

  function enTete(): string {
    if (!synthese) return "";
    return `
      <div class="catalogue-synthese">
        <div class="catalogue-synthese__bloc">
          <span class="catalogue-synthese__valeur">${synthese.total}</span>
          <span class="catalogue-synthese__libelle">règles au catalogue</span>
        </div>
        <div class="catalogue-synthese__bloc">
          <span class="catalogue-synthese__valeur">${synthese.implemente}</span>
          <span class="catalogue-synthese__libelle">implémentées</span>
        </div>
        <div class="catalogue-synthese__bloc">
          <span class="catalogue-synthese__valeur">${synthese.partiel}</span>
          <span class="catalogue-synthese__libelle">partielles</span>
        </div>
        <div class="catalogue-synthese__bloc">
          <span class="catalogue-synthese__valeur">${synthese.planifie}</span>
          <span class="catalogue-synthese__libelle">spécifiées</span>
        </div>
        <div class="catalogue-synthese__bloc catalogue-synthese__bloc--legal">
          <span class="catalogue-synthese__valeur">${synthese.obligationsLegales}</span>
          <span class="catalogue-synthese__libelle">obligations légales</span>
        </div>
        <div class="catalogue-synthese__bloc">
          <span class="catalogue-synthese__valeur">${synthese.indicateursDeRisque}</span>
          <span class="catalogue-synthese__libelle">indicateurs de risque</span>
        </div>
      </div>`;
  }

  function carteRegle(regle: RegleCatalogue): string {
    const ouverte = detailOuvert === regle.code;
    const obligation = regle.typeFondement === "obligation_legale";

    return `
      <div class="catalogue-regle${ouverte ? " catalogue-regle--ouverte" : ""}">
        <button class="catalogue-regle__entete" data-code="${regle.code}">
          <span class="catalogue-regle__code">${regle.code}</span>
          <span class="catalogue-regle__libelle">${echapper(regle.libelle)}</span>
          <span class="badge-fondement${obligation ? " badge-fondement--legal" : ""}">${
            obligation ? "Obligation légale" : "Indicateur de risque"
          }</span>
          <span class="severity ${CLASSE_RISQUE[regle.niveauRisque]}"><span class="severity__mark">●</span>${LIBELLE_RISQUE[regle.niveauRisque]}</span>
          <span class="catalogue-statut catalogue-statut--${regle.statut}">${LIBELLE_STATUT[regle.statut]}</span>
        </button>
        ${
          ouverte
            ? `<div class="catalogue-regle__detail">
                <div class="field-grid">
                  <div class="field"><span class="field__label">Détection</span><span class="field__value">${echapper(regle.detection)}</span></div>
                  <div class="field"><span class="field__label">Données nécessaires</span><span class="field__value">${echapper(regle.donneesRequises)}</span></div>
                  <div class="field"><span class="field__label">Fenêtre</span><span class="field__value">${echapper(regle.fenetre)}</span></div>
                  <div class="field"><span class="field__label">Seuil</span><span class="field__value">${echapper(regle.seuil)}</span></div>
                  <div class="field"><span class="field__label">Fondement</span><span class="field__value">${
                    regle.fondementLegal
                      ? echapper(regle.fondementLegal)
                      : "Aucun texte ne l'impose : indicateur de risque destiné à orienter l'analyse humaine."
                  }</span></div>
                  <div class="field"><span class="field__label">Explications légitimes possibles</span><span class="field__value">${echapper(regle.fauxPositifs)}</span></div>
                  ${
                    regle.module
                      ? `<div class="field"><span class="field__label">Calculée par</span><span class="field__value">${echapper(regle.module)}</span></div>`
                      : ""
                  }
                  ${
                    regle.note
                      ? `<div class="field"><span class="field__label">Note</span><span class="field__value">${echapper(regle.note)}</span></div>`
                      : ""
                  }
                </div>
              </div>`
            : ""
        }
      </div>`;
  }

  function listeRegles(): string {
    const familles = familleActive === "toutes" ? ORDRE_FAMILLES : [familleActive];
    return familles
      .map((famille) => {
        const duGroupe = regles.filter((r) => r.famille === famille);
        if (duGroupe.length === 0) return "";
        return `
          <section class="surface" style="margin-bottom: var(--space-4);">
            <div class="surface__header">
              <div>
                <div class="surface__title">${LIBELLE_FAMILLE[famille]}</div>
                <div class="surface__meta">${duGroupe.length} règle${duGroupe.length > 1 ? "s" : ""}</div>
              </div>
            </div>
            <div class="surface__body">${duGroupe.map(carteRegle).join("")}</div>
          </section>`;
      })
      .join("");
  }

  function listeScenarios(): string {
    return scenarios
      .map((scenario) => {
        const codeVersLibelle = (code: string) => {
          const regle = regles.find((r) => r.code === code);
          return regle ? `${code} · ${echapper(regle.libelle)}` : code;
        };
        return `
          <section class="surface" style="margin-bottom: var(--space-4);">
            <div class="surface__header">
              <div>
                <div class="surface__title">${echapper(scenario.libelle)}</div>
                <div class="surface__meta">${scenario.code}</div>
              </div>
              <span class="severity ${CLASSE_RISQUE[scenario.niveauRisque]}"><span class="severity__mark">●</span>${LIBELLE_RISQUE[scenario.niveauRisque]}</span>
            </div>
            <div class="surface__body">
              <p class="scenario-description">${echapper(scenario.description)}</p>
              <div class="scenario-composition">
                <div>
                  <div class="scenario-composition__titre">Signaux requis</div>
                  <ul class="scenario-liste">${scenario.reglesRequises.map((c) => `<li>${codeVersLibelle(c)}</li>`).join("")}</ul>
                </div>
                <div>
                  <div class="scenario-composition__titre">Signaux qui renforcent</div>
                  <ul class="scenario-liste scenario-liste--secondaire">${scenario.reglesContributives.map((c) => `<li>${codeVersLibelle(c)}</li>`).join("")}</ul>
                </div>
              </div>
              <div class="field"><span class="field__label">Suite attendue</span><span class="field__value">${echapper(scenario.suiteAttendue)}</span></div>
            </div>
          </section>`;
      })
      .join("");
  }

  function dessiner() {
    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Conformité</span>
          <h1>Catalogue de détection</h1>
          <p class="content__subtitle">Ce que le moteur sait détecter, règle par règle, avec son fondement et son état réel d'implémentation.</p>
        </div>
      </div>

      ${erreur ? `<div class="alerte-inline">${echapper(erreur)}</div>` : ""}

      ${enTete()}

      <div class="alerte-inline alerte-inline--neutre">
        <div class="alerte-inline__titre">Ce qu'une alerte signifie, et ce qu'elle ne signifie pas</div>
        <div>La plupart de ces règles sont des indicateurs de risque : aucun texte ne les impose et chacune a des explications légitimes connues. Elles orientent l'analyse, elles ne prouvent rien. Ce que la loi exige, c'est que toute alerte débouche sur une analyse humaine motivée et conservée dix ans (art. 21 et 23). Le système ne bloque jamais une opération de lui-même.</div>
      </div>

      <div class="catalogue-filtres">
        <div class="catalogue-onglets">
          <button class="btn btn--sm${vue === "regles" ? " btn--primary" : ""}" data-vue="regles">Règles</button>
          <button class="btn btn--sm${vue === "scenarios" ? " btn--primary" : ""}" data-vue="scenarios">Scénarios</button>
        </div>
        ${
          vue === "regles"
            ? `<div class="catalogue-familles">
                <button class="chip${familleActive === "toutes" ? " chip--active" : ""}" data-famille="toutes">Toutes</button>
                ${ORDRE_FAMILLES.map(
                  (f) =>
                    `<button class="chip${familleActive === f ? " chip--active" : ""}" data-famille="${f}">${LIBELLE_FAMILLE[f]}</button>`
                ).join("")}
              </div>`
            : ""
        }
      </div>

      ${vue === "regles" ? listeRegles() : listeScenarios()}
    `;

    container.querySelectorAll<HTMLButtonElement>("[data-vue]").forEach((bouton) => {
      bouton.addEventListener("click", () => {
        vue = bouton.dataset.vue as "regles" | "scenarios";
        dessiner();
      });
    });

    container.querySelectorAll<HTMLButtonElement>("[data-famille]").forEach((bouton) => {
      bouton.addEventListener("click", () => {
        familleActive = bouton.dataset.famille as FamilleRegle | "toutes";
        dessiner();
      });
    });

    container.querySelectorAll<HTMLButtonElement>("[data-code]").forEach((bouton) => {
      bouton.addEventListener("click", () => {
        detailOuvert = detailOuvert === bouton.dataset.code ? null : bouton.dataset.code!;
        dessiner();
      });
    });
  }

  dessiner();
  void charger();
}
