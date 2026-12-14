// Outils partagés par les écrans branchés sur la base centrale.

export function e(valeur: unknown): string {
  return String(valeur ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export const montant = (valeur: number, devise = "XOF") =>
  `${Number(valeur).toLocaleString("fr-FR", { maximumFractionDigits: 2 })} ${devise === "XOF" ? "FCFA" : devise}`;

/** JJ/MM/AAAA, depuis AAAA-MM-JJ ou un horodatage du serveur. */
export function jour(valeur: string | null | undefined): string {
  if (!valeur) return "—";
  if (valeur.length === 10) return valeur.split("-").reverse().join("/");
  return new Date(valeur).toLocaleDateString("fr-FR");
}

export function instant(valeur: string | null | undefined): string {
  if (!valeur) return "—";
  return `${jour(valeur)} à ${new Date(valeur).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}`;
}

export const champ = (libelle: string, valeur: unknown) =>
  `<div class="field"><span class="field__label">${e(libelle)}</span><span class="field__value">${valeur === null || valeur === undefined || valeur === "" ? "—" : e(valeur)}</span></div>`;

export const surface = (titre: string, corps: string, plein = false) => `
  <section class="surface" style="margin-bottom: var(--space-4);">
    <div class="surface__header"><div class="surface__title">${e(titre)}</div></div>
    <div class="surface__body${plein ? " surface__body--flush table-scroll" : ""}">${corps}</div>
  </section>`;

export const entete = (surtitre: string, titre: string, sousTitre: string, actions = "") => `
  <div class="content__header">
    <div class="content__title">
      <span class="content__eyebrow">${e(surtitre)}</span>
      <h1>${e(titre)}</h1>
      <span class="content__subtitle">${e(sousTitre)}</span>
    </div>
    <div class="content__actions">${actions}</div>
  </div>`;

export const bandeau = (info: string, erreur: string) =>
  `${erreur ? `<div class="form-error">${e(erreur)}</div>` : ""}${info ? `<div class="screening-note" style="margin-bottom: var(--space-4);">${e(info)}</div>` : ""}`;

export const vide = (titre: string) => `<div class="empty"><div class="empty__title">${e(titre)}</div></div>`;

export const texteErreur = (erreur: unknown) => {
  const message = erreur instanceof Error ? erreur.message : String(erreur);
  return /supabase|\bsql\b|sqlite|database|postgres|postgrest|\bapi\b|schema cache|relation .* does not exist|column .* does not exist|http[s]?:\/\//i.test(message)
    ? "Service momentanément indisponible. Réessayez ou contactez l'administrateur."
    : message;
};

/** Rappelle `tache` toutes les 20 secondes tant que `racine` est à l'écran. */
export function actualiser(racine: HTMLElement, tache: () => void) {
  const minuterie = window.setInterval(() => {
    if (racine.isConnected) tache();
    else window.clearInterval(minuterie);
  }, 20_000);
}

/** Conteneur propre à un affichage : il quitte la page dès que le routeur
 * change d'écran, ce qui rend sans effet une réponse arrivée trop tard. */
export function nouvelleRacine(container: HTMLElement): HTMLElement {
  const racine = document.createElement("div");
  container.replaceChildren(racine);
  return racine;
}

/** Sélection transmise d'un écran central à l'autre. */
export const selection: { client: number | null; dossier: string | null } = { client: null, dossier: null };
