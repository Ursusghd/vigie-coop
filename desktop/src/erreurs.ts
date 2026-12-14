// Messages d'erreur pour l'agent : une erreur technique (Rust, base
// centrale, réseau, SQLite) devient une phrase claire qui dit quoi faire.
// Le texte d'origine reste dans la console pour le support.

const REGLES: Array<[RegExp, string]> = [
  [/statement timeout|canceling statement|57014/i, "La recherche a pris trop de temps. Réessayez, ou précisez le nom."],
  [/SESSION_REMPLACEE/i, "Votre compte s'est connecté sur un autre appareil : reconnectez-vous."],
  [/session expir|jwt expired|invalid jwt|token.*expired/i, "Session expirée : reconnectez-vous."],
  [/error sending request|failed to fetch|networkerror|connection refused|dns error|timed out|tcp connect|injoignable|non joignable/i,
    "Cette action nécessite Internet ; le reste du poste fonctionne normalement."],
  [/database is locked|database table is locked|SQLITE_BUSY/i, "Le poste est occupé par une autre opération : réessayez dans quelques secondes."],
  [/\b42501\b|permission denied|row-level security/i, "Action non autorisée pour votre rôle ou votre périmètre."],
  [/unique constraint|duplicate key|23505/i, "Cet élément existe déjà : rien n'a été enregistré en double."],
  [/no such table|no such column|syntax error|malformed|not a database|file is not a database/i,
    "La base du poste est illisible ou d'une version différente. Prévenez l'administrateur (aucune donnée n'a été modifiée)."],
  [/ollama/i, "L'assistant IA local est indisponible. Le reste de l'application fonctionne normalement."],
  [/supabase|\bsql\b|postgres|postgrest|\bapi\b|schema cache|http[s]?:\/\//i,
    "Service momentanément indisponible. Réessayez ou contactez l'administrateur."],
];

/** Texte à montrer à l'agent pour une erreur quelconque. */
export function messageUtilisateur(erreur: unknown): string {
  const brut = erreur instanceof Error ? erreur.message : String(erreur ?? "");
  for (const [motif, message] of REGLES) {
    if (motif.test(brut)) {
      console.warn("[VIGIE-Coop] erreur technique :", brut);
      return message;
    }
  }
  // Message déjà rédigé pour l'agent (cas général des erreurs Rust) : on le
  // garde, sans préfixe technique ni pile d'appels.
  const propre = brut.replace(/^(Error|Erreur)\s*:\s*/i, "").split("\n")[0].trim();
  return propre || "Une erreur inattendue est survenue. Réessayez ; si elle persiste, prévenez l'administrateur.";
}

/** Bandeau d'erreur global, pour les erreurs qu'aucun écran n'a traitées. */
export function afficherErreurGlobale(erreur: unknown) {
  const texte = messageUtilisateur(erreur);
  document.querySelector(".erreur-globale")?.remove();
  const bandeau = document.createElement("div");
  bandeau.className = "avertissement-global erreur-globale";
  bandeau.setAttribute("role", "alert");
  bandeau.textContent = texte;
  bandeau.title = "Cliquer pour fermer";
  bandeau.addEventListener("click", () => bandeau.remove());
  document.body.appendChild(bandeau);
  setTimeout(() => bandeau.remove(), 12000);
}

// Anti double soumission, pour tous les écrans : un second clic sur le même
// bouton, ou un second envoi du même formulaire, dans la seconde qui suit
// est ignoré. Les écrans qui désactivent déjà leur bouton pendant l'envoi
// gardent ce comportement ; ceci couvre les autres.
const DELAI_DOUBLE_CLIC_MS = 1000;
const derniereActivation = new WeakMap<EventTarget, number>();

function bloquerSiRepete(cible: EventTarget | null, evenement: Event) {
  if (!cible) return;
  const maintenant = Date.now();
  const precedente = derniereActivation.get(cible) ?? 0;
  if (maintenant - precedente < DELAI_DOUBLE_CLIC_MS) {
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
  window.addEventListener("unhandledrejection", (evenement) => {
    afficherErreurGlobale(evenement.reason);
  });
}
