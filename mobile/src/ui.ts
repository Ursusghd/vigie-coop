// Petits outils partagés par les écrans.

export const app = document.getElementById("app")!;

/** Échappe un texte pour l'insérer dans du HTML, y compris dans la valeur
 * d'un attribut entre guillemets. */
export function echapper(t: string | number | null | undefined): string {
  return String(t ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

// --- Écran courant et actualisation périodique --------------------------------
//
// Les écrans branchés sur la base centrale se réactualisent seuls, pour voir
// ce que font les autres personnes connectées. Chaque écran appelle
// nouvelEcran() en s'affichant : cela arrête l'actualisation de l'écran
// précédent, et lui donne un numéro qui permet à une réponse arrivée trop
// tard (après un changement d'écran) de ne rien redessiner.

let numeroEcran = 0;
let minuterie: ReturnType<typeof setInterval> | null = null;

export function nouvelEcran(): number {
  if (minuterie !== null) {
    clearInterval(minuterie);
    minuterie = null;
  }
  numeroEcran += 1;
  return numeroEcran;
}

export function estEcranCourant(numero: number): boolean {
  return numero === numeroEcran;
}

/** Rappelle `tache` à intervalle régulier tant que l'écran `numero` reste
 * affiché. Un seul suivi à la fois. */
export function actualiserRegulierement(numero: number, tache: () => void, intervalleMs = 20_000) {
  if (!estEcranCourant(numero)) return;
  if (minuterie !== null) clearInterval(minuterie);
  minuterie = setInterval(() => {
    if (estEcranCourant(numero)) tache();
  }, intervalleMs);
}
