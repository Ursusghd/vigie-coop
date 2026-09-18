import { alertes, dossiers, correspondancesSanctions, rapprochements } from "../../data/mock";
import { clients } from "../../data/clients";

// L'écran répond à l'article 19 : l'institution doit être à tout moment en
// mesure de justifier l'adéquation des mesures de vigilance mises en oeuvre.
// Les chiffres affichés sont ceux dont un contrôleur demande le détail.

export function renderRapports(container: HTMLElement) {
  const traitees = alertes.filter((a) => a.luePar).length;
  const nonLues = alertes.filter((a) => !a.luePar).length;
  const valides = dossiers.filter((d) => d.statut === "valide").length;
  const renvoyes = dossiers.filter((d) => d.statut === "renvoye").length;
  const enAttente = dossiers.filter((d) => d.statut === "en_attente_validation").length;
  const ppe = clients.filter((c) => c.ppe).length;
  const sanctionsATrancher = correspondancesSanctions.filter((c) => c.decision === null).length;
  const rapprochementsATrancher = rapprochements.filter((r) => r.decision === null).length;

  const parCategorie = ["compte_mule", "reseau", "sanctions", "profil"].map((categorie) => ({
    categorie,
    nombre: alertes.filter((a) => a.categorie === categorie).length,
  }));
  const maxCategorie = Math.max(1, ...parCategorie.map((p) => p.nombre));

  container.innerHTML = `
    <div class="content__header">
      <div class="content__title">
        <span class="content__eyebrow">Conformité</span>
        <h1>Rapports et justification</h1>
        <p class="content__subtitle">Éléments à produire en cas de contrôle. Chaque chiffre renvoie à des dossiers horodatés et conservés dix ans.</p>
      </div>
      <button class="btn" id="exporter">Exporter la période</button>
    </div>

    <div class="kpi-grid">
      <div class="kpi"><div class="kpi__valeur">${alertes.length}</div><div class="kpi__label">Alertes émises</div><div class="kpi__hint">${traitees} prises en charge, ${nonLues} non lues</div></div>
      <div class="kpi"><div class="kpi__valeur">${valides}</div><div class="kpi__label">Comptes ouverts après contrôle</div><div class="kpi__hint">${enAttente} en attente, ${renvoyes} renvoyés</div></div>
      <div class="kpi ${sanctionsATrancher > 0 ? "kpi--accent" : ""}"><div class="kpi__valeur">${sanctionsATrancher}</div><div class="kpi__label">Correspondances de listes à trancher</div><div class="kpi__hint">Décision nominative exigée</div></div>
      <div class="kpi"><div class="kpi__valeur">${ppe}</div><div class="kpi__label">Personnes politiquement exposées</div><div class="kpi__hint">Réévaluation tous les 3 ans</div></div>
    </div>

    <div class="rapport-grid">
      <section class="surface">
        <div class="surface__header">
          <div><div class="surface__title">Alertes par typologie</div><div class="surface__meta">Répartition sur la période</div></div>
        </div>
        <div class="surface__body">
          ${parCategorie
            .map(
              (p) => `
            <div class="barre-ligne">
              <span class="barre-ligne__label">${p.categorie.replace("_", " ")}</span>
              <span class="barre-ligne__piste"><span class="barre-ligne__valeur" style="width: ${(p.nombre / maxCategorie) * 100}%"></span></span>
              <span class="barre-ligne__nombre">${p.nombre}</span>
            </div>`
            )
            .join("")}
        </div>
      </section>

      <section class="surface">
        <div class="surface__header">
          <div><div class="surface__title">État du dispositif</div><div class="surface__meta">Contrôles permanents</div></div>
        </div>
        <div class="surface__body">
          <div class="field-grid" style="grid-template-columns: 1fr;">
            <div class="field"><span class="field__label">Fraîcheur des listes réglementaires</span><span class="field__value">Il y a 3 h, sous le plafond légal de 24 h</span></div>
            <div class="field"><span class="field__label">Rapprochements d'identité en attente</span><span class="field__value">${rapprochementsATrancher} à vérifier</span></div>
            <div class="field"><span class="field__label">Conservation des analyses</span><span class="field__value">10 ans, article 23</span></div>
            <div class="field"><span class="field__label">Traçabilité des décisions</span><span class="field__value">Nominative et horodatée</span></div>
          </div>
        </div>
      </section>
    </div>

    <section class="surface" style="margin-top: var(--space-4);">
      <div class="surface__header">
        <div><div class="surface__title">Registre des décisions</div><div class="surface__meta">Extrait, consultable en intégralité par dossier</div></div>
      </div>
      <div class="surface__body surface__body--flush">
        <table class="table">
          <thead><tr><th>Objet</th><th>Nature</th><th>Décision</th><th>Agent</th></tr></thead>
          <tbody>
            ${dossiers
              .filter((d) => d.statut === "valide" || d.statut === "renvoye")
              .map(
                (d) => `<tr>
                  <td>${d.recu.nom} ${d.recu.prenoms}</td>
                  <td>Ouverture de compte</td>
                  <td>${d.statut === "valide" ? `Validé${d.numeroCompte ? ` · ${d.numeroCompte}` : ""}` : "Renvoyé pour complément"}</td>
                  <td>${d.validePar ?? "KOSSOU A."}</td>
                </tr>`
              )
              .join("")}
            ${correspondancesSanctions
              .filter((c) => c.decision)
              .map(
                (c) => `<tr>
                  <td>${c.champs[0].client}</td>
                  <td>Correspondance de liste</td>
                  <td>${c.decision === "confirmee" ? "Correspondance confirmée" : "Correspondance écartée"}</td>
                  <td>${c.decidePar ?? "KOSSOU A."}</td>
                </tr>`
              )
              .join("")}
          </tbody>
        </table>
      </div>
    </section>
  `;

  container.querySelector("#exporter")?.addEventListener("click", () => {
    const bouton = container.querySelector<HTMLButtonElement>("#exporter")!;
    bouton.textContent = "Export préparé";
    bouton.disabled = true;
  });
}
