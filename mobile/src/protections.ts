// Anti double soumission sur tous les écrans du téléphone : un second appui
// sur le même bouton, ou un second envoi du même formulaire, dans la seconde
// qui suit est ignoré (réseau lent, doigt qui insiste).
const DELAI_DOUBLE_APPUI_MS = 1000;
const derniereActivation = new WeakMap<EventTarget, number>();

function bloquerSiRepete(cible: EventTarget | null, evenement: Event) {
  if (!cible) return;
  const maintenant = Date.now();
  if (maintenant - (derniereActivation.get(cible) ?? 0) < DELAI_DOUBLE_APPUI_MS) {
    evenement.preventDefault();
    evenement.stopImmediatePropagation();
    return;
  }
  derniereActivation.set(cible, maintenant);
}

export function installerProtections() {
  document.addEventListener(
    "click",
    (evenement) => {
      const bouton = (evenement.target as HTMLElement | null)?.closest?.("button, .btn");
      if (bouton) bloquerSiRepete(bouton, evenement);
    },
    true,
  );
  document.addEventListener("submit", (evenement) => bloquerSiRepete(evenement.target, evenement), true);
}
