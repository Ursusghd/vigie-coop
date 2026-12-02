// Routeur minimal, sans dépendance : une route est une fonction qui rend
// son contenu dans le conteneur fourni. Pas de virtual DOM, pas de
// framework — conforme à la contrainte de sobriété du poste de travail.

export type ViewRenderer = (container: HTMLElement) => void;

const routes = new Map<string, ViewRenderer>();
let onChange: ((path: string) => void) | null = null;
let ecouteur: (() => void) | null = null;

export function registerRoute(path: string, renderer: ViewRenderer) {
  routes.set(path, renderer);
}

export function onRouteChange(callback: (path: string) => void) {
  onChange = callback;
}

function currentPath(): string {
  return window.location.hash.replace(/^#/, "") || "/alertes";
}

export function navigate(path: string) {
  window.location.hash = path;
}

export function startRouter(container: HTMLElement) {
  const render = () => {
    const path = currentPath();
    const renderer = routes.get(path);
    container.innerHTML = "";
    if (renderer) {
      renderer(container);
    } else {
      container.innerHTML = `<div class="empty"><div class="empty__title">Écran introuvable</div></div>`;
    }
    onChange?.(path);
  };

  // Une reconnexion relance le routeur : sans ce retrait, l'écran précédent
  // continuerait de se dessiner (et d'agir) dans un conteneur détaché.
  if (ecouteur) window.removeEventListener("hashchange", ecouteur);
  ecouteur = render;
  window.addEventListener("hashchange", render);
  render();
}
