import { sessionActive } from "../../auth";
import { etatSources, listerCorrespondances, listerRapprochements } from "../../identity-api";
import { listerAlertesProfil } from "../../profilage-api";
import { listerAlertesRegles } from "../../regles-api";
import { navigate } from "../../router";
import { e, entete, nouvelleRacine, surface, vide } from "../central/commun";

export function renderTableauBordConformite(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  racine.innerHTML = entete("Conformité · poste local", `Bonjour, ${sessionActive()?.nom ?? ""}`,
    "Indicateurs calculés sur les bases du poste, y compris les jeux de démonstration éventuellement chargés.",
    '<button class="btn" id="actualiser">Actualiser</button>') + '<div id="synthese" aria-live="polite"></div>';
  const bouton = racine.querySelector<HTMLButtonElement>("#actualiser")!;
  const zone = racine.querySelector<HTMLElement>("#synthese")!;
  racine.addEventListener("click", (ev) => {
    const route = (ev.target as Element).closest<HTMLElement>("[data-route]")?.dataset.route;
    if (route) navigate(route);
  });
  async function charger() {
    if (bouton.disabled) return;
    bouton.disabled = true;
    zone.innerHTML = vide("Lecture des bases locales…");
    const [listes, profils, regles, liens, sources] = await Promise.allSettled([
      listerCorrespondances(), listerAlertesProfil(), listerAlertesRegles(), listerRapprochements(), etatSources(),
    ]);
    if (!racine.isConnected) return;
    const attentes = listes.status === "fulfilled" ? listes.value.filter(a => a.decision === null) : undefined;
    const comportements = profils.status === "fulfilled" ? profils.value.filter(a => a.statut === "ouverte") : undefined;
    const locales = regles.status === "fulfilled" ? regles.value.filter(a => a.statut === "ouverte") : undefined;
    const identites = liens.status === "fulfilled" ? liens.value.filter(a => !a.decision || a.decision === "reporte") : undefined;
    const tuile = (titre: string, nombre: number | undefined, route: string, detail: string) =>
      `<button class="metric-panel" data-route="${route}"><span class="metric-panel__label">${titre}</span>
         <strong>${nombre ?? "—"}</strong><small>${nombre === undefined ? "Lecture indisponible" : detail}</small></button>`;
    const lignes = [
      ...(attentes ?? []).map(a => ({ nom: a.clientNomComplet, motif: a.motif, date: a.detecteLe,
        groupe: a.typeListe === "sanction" ? "Sanction" : "PPE", route: "/sanctions" })),
      ...(comportements ?? []).map(a => ({ nom: a.clientNomComplet, motif: a.motif, date: a.detecteLe,
        groupe: "Profilage", route: "/profilage" })),
      ...(locales ?? []).map(a => ({ nom: a.clientNomComplet, motif: a.motif, date: a.detecteLe,
        groupe: "Règle locale", route: "/regles" })),
    ].sort((a, b) => b.date.localeCompare(a.date)).slice(0, 8);
    const partiel = !attentes || !comportements || !locales;
    zone.innerHTML = `
      <div class="compliance-metrics">
        ${tuile("Sanctions à examiner", attentes?.filter(a => a.typeListe === "sanction").length, "/sanctions",
          "PPE à examiner séparément : " + attentes?.filter(a => a.typeListe === "ppe").length)}
        ${tuile("Alertes de profil", comportements?.length, "/profilage", "Ouvertes")}
        ${tuile("Règles Coopec", locales?.length, "/regles", "Alertes ouvertes")}
        ${tuile("Rapprochements", identites?.length, "/rapprochements", "En attente ou reportés")}
      </div>
      ${partiel ? vide("Résultats partiels. Actualisez pour réessayer.") : ""}
      ${surface("Dernières détections ouvertes · accès aux modules", lignes.map(l =>
        `<button class="priority-row" data-route="${l.route}"><span class="priority-row__body"><strong>${e(l.nom)}</strong>
        <small>${e(l.motif)}</small></span><span>${l.groupe} · ${e(l.date)}</span><span>→</span></button>`).join("")
        || vide(partiel ? "Aucune ligne disponible" : "Aucune détection ouverte"), true)}
      ${surface("Sources de filtrage", sources.status === "fulfilled"
        ? sources.value.map(s => `<div class="focus-item"><strong>${e(s.source)}</strong>
          <span>${s.fraiche && s.statut === "succes" ? "À jour" : "À vérifier"} · ${e(s.synchroniseLe)}</span></div>`).join("") || vide("Aucune source enregistrée")
        : vide("État des sources indisponible"))}`;
    bouton.disabled = false;
  }
  bouton.addEventListener("click", () => void charger());
  void charger();
}
