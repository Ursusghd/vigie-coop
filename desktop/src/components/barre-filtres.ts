// Barre de filtres commune à tous les écrans de liste.
//
// Elle existe pour deux raisons : garantir que le filtrage se présente et se
// comporte de la même façon partout, et rester visible pendant le défilement
// d'une longue file, pour que l'agent sache toujours ce qu'il est en train de
// regarder.
//
// La barre n'est rendue qu'une fois. Seule la liste est redessinée quand un
// critère change, ce qui évite de perdre le focus et la position du curseur
// pendant la saisie.

export interface OptionFiltre {
  id: string;
  label: string;
  compte?: number;
}

export interface ConfigBarre {
  recherche?: {
    placeholder: string;
    libelle?: string;
    large?: boolean;
  };
  filtres: OptionFiltre[];
  filtreActif: string;
}

const ID_RECHERCHE = "barre-filtres-recherche";
const ID_PUCES = "barre-filtres-puces";
const ID_RESUME = "barre-filtres-resume";

export function rendreBarreFiltres(config: ConfigBarre): string {
  const { recherche, filtres, filtreActif } = config;

  const champ = recherche
    ? `<label class="search-field${recherche.large ? " search-field--wide" : ""}" for="${ID_RECHERCHE}">
         ${recherche.libelle ? `<span>${recherche.libelle}</span>` : ""}
         <input id="${ID_RECHERCHE}" type="search" placeholder="${recherche.placeholder}" autocomplete="off" />
       </label>`
    : "";

  const puces = filtres
    .map(
      (filtre) => `
      <button class="filter${filtre.id === filtreActif ? " is-active" : ""}" data-filtre="${filtre.id}" type="button">
        ${filtre.label}${filtre.compte !== undefined ? `<span class="filter__compte">${filtre.compte}</span>` : ""}
      </button>`
    )
    .join("");

  return `
    <div class="toolbar-fixe">
      <div class="toolbar-fixe__haut">
        ${champ}
        <span class="toolbar-fixe__resume" id="${ID_RESUME}"></span>
      </div>
      <div class="filters" id="${ID_PUCES}">${puces}</div>
    </div>
  `;
}

export type SurChangement = (etat: { recherche: string; filtre: string }) => void;

/** À appeler une seule fois, juste après avoir inséré la barre dans le document. */
export function brancherBarreFiltres(
  container: HTMLElement,
  filtreInitial: string,
  onChangement: SurChangement
) {
  let recherche = "";
  let filtre = filtreInitial;

  const champ = container.querySelector<HTMLInputElement>(`#${ID_RECHERCHE}`);
  const puces = container.querySelectorAll<HTMLButtonElement>(`#${ID_PUCES} [data-filtre]`);

  champ?.addEventListener("input", () => {
    recherche = champ.value.trim();
    onChangement({ recherche, filtre });
  });

  puces.forEach((bouton) => {
    bouton.addEventListener("click", () => {
      filtre = bouton.dataset.filtre!;
      puces.forEach((autre) => autre.classList.toggle("is-active", autre === bouton));
      onChangement({ recherche, filtre });
    });
  });
}

/** Met à jour le compteur de résultats affiché à droite de la recherche. */
export function majResume(container: HTMLElement, texte: string) {
  const resume = container.querySelector(`#${ID_RESUME}`);
  if (resume) resume.textContent = texte;
}
