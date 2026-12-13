import { listerCorrespondances, listerRapprochements, listerPpe } from "../../identity-api";
import { listerAlertesProfil, listerProfils } from "../../profilage-api";
import { listerAlertesRegles } from "../../regles-api";
import { bandeau, e, entete, nouvelleRacine, surface, texteErreur, vide } from "../central/commun";

// L’export agrégé ne contient ni identité, ni pièce, ni motif nominatif.
export async function renderRapports(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  racine.innerHTML = vide("Calcul du rapport local…");
  try {
    const [profils, alertes, regles, listes, liens, ppe] = await Promise.all([
      listerProfils(), listerAlertesProfil(), listerAlertesRegles(),
      listerCorrespondances(), listerRapprochements(), listerPpe(),
    ]);
    if (!racine.isConnected) return;
    const instant = new Date();
    const mesures: [string, number][] = [
      ["Profils enregistrés", profils.length],
      ["Profils établis", profils.filter(p => p.confiance === "etabli").length],
      ["Alertes comportementales ouvertes", alertes.filter(a => a.statut === "ouverte" && a.etage === "comportemental").length],
      ["Alertes réglementaires ouvertes", alertes.filter(a => a.statut === "ouverte" && a.etage === "reglementaire").length],
      ["Alertes de profil traitées", alertes.filter(a => a.statut === "traitee").length],
      ["Alertes de règles locales ouvertes", regles.filter(a => a.statut === "ouverte").length],
      ["Sanctions à examiner", listes.filter(a => a.typeListe === "sanction" && !a.decision).length],
      ["Correspondances PPE à examiner", listes.filter(a => a.typeListe === "ppe" && !a.decision).length],
      ["Statuts PPE à valider", ppe.filter(p => p.statutValidation === "a_valider").length],
      ["Rapprochements en attente ou reportés", liens.filter(l => !l.decision || l.decision === "reporte").length],
      ["Fusions confirmées", liens.filter(l => l.decision === "fusion").length],
    ];
    const decisions = [
      ...listes.filter(l => l.decision).map(l => [l.decideLe, l.clientNomComplet, l.typeListe, l.decision, l.decidePar]),
      ...liens.filter(l => l.decision).map(l => [l.decideLe, l.nomCompletA + " / " + l.nomCompletB, "identité", l.decision, l.decidePar]),
    ].sort((a,b) => (b[0] ?? "").localeCompare(a[0] ?? ""));
    racine.innerHTML = entete("Conformité · poste local", "Rapport d’activité",
      `Situation au ${instant.toLocaleString("fr-FR")}. Toutes périodes, données de démonstration incluses si chargées. Export sans noms.`,
      '<button class="btn" id="exporter">Exporter les indicateurs CSV</button>')
      + surface("Indicateurs du poste", `<table class="table"><thead><tr><th>Indicateur</th><th>Nombre</th></tr></thead>
        <tbody>${mesures.map(([nom, n]) => `<tr><td>${e(nom)}</td><td>${n}</td></tr>`).join("")}</tbody></table>`, true)
      + surface("Décisions sur les listes et les rapprochements", decisions.length
        ? `<table class="table"><thead><tr><th>Date</th><th>Dossier</th><th>Type</th><th>Décision</th><th>Agent</th></tr></thead>
          <tbody>${decisions.map(ligne => `<tr>${ligne.map(v => `<td>${e(v ?? "—")}</td>`).join("")}</tr>`).join("")}</tbody></table>`
        : vide("Aucune décision enregistrée"), true);
    racine.querySelector("#exporter")!.addEventListener("click", () => {
      const date = instant.toISOString();
      const csv = ["Date UTC;Indicateur;Nombre", ...mesures.map(([titre, n]) => `${date};${titre};${n}`)].join("\r\n");
      const lien = document.createElement("a");
      lien.href = URL.createObjectURL(new Blob(["\uFEFF", csv], {type:"text/csv;charset=utf-8"}));
      lien.download = `vigie-indicateurs-${date.slice(0,10)}.csv`;
      lien.click();
      setTimeout(() => URL.revokeObjectURL(lien.href), 30000);
    });
  } catch (erreur) {
    racine.innerHTML = bandeau("", "Rapport incomplet, export suspendu. " + texteErreur(erreur))
      + '<button class="btn" id="recharger">Réessayer</button>';
    racine.querySelector("#recharger")!.addEventListener("click", () => void renderRapports(container));
  }
}
