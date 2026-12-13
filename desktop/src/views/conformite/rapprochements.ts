import { invoke } from "@tauri-apps/api/core";
import {
  deciderRapprochement,
  detecterRapprochements,
  listerRapprochements,
  rechercherIdentiteDoublons,
  type IdentiteSaisie,
  type Reconciliation,
  type Verdict,
} from "../../identity-api";

const VERDICTS: Record<Verdict, string> = {
  exact: "Identique",
  proche: "Proche",
  absent: "Non renseigné",
  different: "Différent",
};

function echapper(valeur: unknown): string {
  return String(valeur ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#039;");
}

function rechercheHtml(
  resultats: Reconciliation[] | null,
  recherche: boolean,
  erreurRecherche: string,
  saisie: Record<string, string>,
): string {
  const champ = (nom: string, libelle: string, placeholder: string, type = "text") =>
    `<label class="field">${libelle}<input data-recherche="${nom}" type="${type}" placeholder="${placeholder}" value="${echapper(saisie[nom] ?? "")}" /></label>`;
  const champsForm = `
    <div class="field-grid">
      ${champ("nom", "Nom", "Nom")}
      ${champ("prenoms", "Prénoms", "Prénoms")}
      ${champ("numeroPiece", "Numéro de pièce", "CNI, passeport...")}
      ${champ("npi", "NPI", "Numéro personnel d'identification")}
      ${champ("dateNaissance", "Date de naissance", "", "date")}
      ${champ("telephone", "Téléphone", "Téléphone")}
      ${champ("lieuNaissance", "Lieu de naissance", "Lieu de naissance")}
      ${champ("nationalite", "Nationalité", "Nationalité")}
    </div>
    <div class="screening-note">Seuls nom et prénoms sont obligatoires. Numéro de pièce, NPI, téléphone, date et lieu de naissance sont facultatifs : s'ils sont renseignés, ils affinent le rapprochement, mais le nom seul suffit à lancer la recherche. Utile avant de créer un nouveau dossier, pour vérifier qu'il n'existe pas déjà sous une autre orthographe.</div>
    <div class="screening-actions">
      <span></span>
      <div><button class="btn btn--primary" id="lancer-recherche">Rechercher</button></div>
    </div>
    ${erreurRecherche ? `<div class="form-error">${echapper(erreurRecherche)}</div>` : ""}
  `;

  if (resultats === null) {
    return `<section class="surface" style="margin-bottom: var(--space-4);"><div class="surface__body">${champsForm}</div></section>`;
  }
  if (recherche) {
    return `<section class="surface" style="margin-bottom: var(--space-4);"><div class="surface__body">${champsForm}<div class="empty"><div class="empty__title">Recherche en cours...</div></div></div></section>`;
  }

  const corpsResultats =
    resultats.length === 0
      ? `<div class="empty"><div class="empty__title">Aucun dossier proche trouvé</div><p>Aucun dossier existant ne se rapproche de cette identité.</p></div>`
      : resultats
          .map(
            (item) => `<section class="surface" style="margin-bottom: var(--space-4);">
              <div class="surface__header">
                <div>
                  <div class="surface__title">${echapper(item.nomCompletA)} · ${echapper(item.nomCompletB)}</div>
                  <div class="surface__meta">Indice de rapprochement : ${(item.fiabilite * 100).toFixed(0)} %</div>
                </div>
                <span class="severity severity--moderee">DOSSIER EXISTANT</span>
              </div>
              <div class="surface__body surface__body--flush table-scroll">
                <table class="table confrontation">
                  <thead><tr><th>Champ</th><th>Saisie</th><th>Dossier existant</th><th>Verdict</th></tr></thead>
                  <tbody>${item.champs
                    .map(
                      (champ) => `<tr class="confrontation--${champ.verdict}">
                        <td>${echapper(champ.libelle)}</td>
                        <td>${echapper(champ.valeurA)}</td>
                        <td>${echapper(champ.valeurB)}</td>
                        <td><span class="verdict verdict--${champ.verdict}">${VERDICTS[champ.verdict]}</span></td>
                      </tr>`,
                    )
                    .join("")}</tbody>
                </table>
              </div>
              <div class="screening-note">Recherche ponctuelle, non instruite : le dossier existant retrouvé conserve sa propre fiche. Pour fusionner ou écarter, ouvrez-le et passez par le circuit habituel de décision.</div>
            </section>`,
          )
          .join("");

  return `<section class="surface" style="margin-bottom: var(--space-4);"><div class="surface__body">${champsForm}</div></section>${corpsResultats}`;
}

export function renderRapprochements(container: HTMLElement) {
  let rapprochements: Reconciliation[] = [];
  let chargement = true;
  let erreur = "";
  let panneauRechercheOuvert = false;
  let resultatsRecherche: Reconciliation[] | null = null;
  let rechercheEnCours = false;
  let erreurRecherche = "";
  const saisieRecherche: Record<string, string> = {};

  function dessiner() {
    const enAttente = rapprochements.filter(
      (rapprochement) => rapprochement.decision === null || rapprochement.decision === "reporte",
    );
    container.innerHTML = `<div class="content__header">
      <div class="content__title">
        <span class="content__eyebrow">Conformité</span>
        <h1>Rapprochements d'identité</h1>
        <p class="content__subtitle">Dossiers susceptibles de représenter une même personne.</p>
      </div>
      <span class="content__count">${enAttente.length} à vérifier</span>
    </div>
    <div class="screening-actions" style="margin-bottom: var(--space-4);">
      <span></span>
      <div><button class="btn btn--sm" id="basculer-recherche">${panneauRechercheOuvert ? "Fermer la recherche" : "Faire une recherche"}</button></div>
    </div>
    ${!chargement && !panneauRechercheOuvert ? rapprochements.filter(r=>r.decision==="fusion").map(r=>
      `<form class="surface annulation" data-id="${echapper(r.id)}"><div class="surface__body">
      <strong>Fusion confirmée · ${echapper(r.nomCompletA)} / ${echapper(r.nomCompletB)}</strong>
      <label class="field">Motif de l’annulation<input class="login__input" name="motif" maxlength="500" required></label>
      <button class="btn btn--sm" type="submit">Annuler ce lien et réexaminer</button>
      <small>Les autres liens confirmés restent actifs.</small><p role="status"></p></div></form>`).join("") : ""}
    <div id="liste-rapprochements">
      ${
        panneauRechercheOuvert
          ? rechercheHtml(resultatsRecherche, rechercheEnCours, erreurRecherche, saisieRecherche)
          : chargement
            ? `<div class="empty"><div class="empty__title">Analyse des identités...</div></div>`
            : erreur
              ? `<div class="empty"><div class="empty__title">Rapprochements indisponibles</div><p>${echapper(erreur)}</p><button class="btn btn--sm" id="reessayer">Réessayer</button></div>`
              : enAttente.length === 0
                ? `<div class="empty"><div class="empty__title">Aucun rapprochement en attente</div><p>Les décisions sont conservées avec les dossiers concernés.</p></div>`
                : enAttente.map(carteHtml).join("")
      }
    </div>`;

    container.querySelectorAll<HTMLFormElement>(".annulation").forEach(form => {
      form.onsubmit = async ev => {
        ev.preventDefault();
        const bouton = form.querySelector("button")!;
        const motif = String(new FormData(form).get("motif") ?? "").trim();
        if (!motif || bouton.disabled) return;
        bouton.disabled = true;
        form.querySelector("p")!.textContent = "Recalcul des profils…";
        try {
          await invoke("annuler_fusion",{id:form.dataset.id,motif});
          await charger(false);
        } catch (x) { form.querySelector("p")!.textContent = String(x); bouton.disabled=false; }
      };
    });
    container.querySelector("#reessayer")?.addEventListener("click", () => void charger());
    container.querySelector("#basculer-recherche")?.addEventListener("click", () => {
      panneauRechercheOuvert = !panneauRechercheOuvert;
      dessiner();
    });
    container.querySelectorAll<HTMLInputElement>("[data-recherche]").forEach((champ) => {
      champ.addEventListener("input", () => {
        saisieRecherche[champ.dataset.recherche!] = champ.value;
      });
    });
    container.querySelector("#lancer-recherche")?.addEventListener("click", async () => {
      const nom = (saisieRecherche.nom ?? "").trim();
      const prenoms = (saisieRecherche.prenoms ?? "").trim();
      if (!nom || !prenoms) {
        erreurRecherche = "Nom et prénoms sont obligatoires pour lancer une recherche.";
        dessiner();
        return;
      }
      const optionnel = (champ: string) => saisieRecherche[champ]?.trim() || undefined;
      const saisie: IdentiteSaisie = {
        nom,
        prenoms,
        numeroPiece: optionnel("numeroPiece"),
        npi: optionnel("npi"),
        dateNaissance: optionnel("dateNaissance"),
        lieuNaissance: optionnel("lieuNaissance"),
        nationalite: optionnel("nationalite"),
        telephone: optionnel("telephone"),
      };
      erreurRecherche = "";
      rechercheEnCours = true;
      dessiner();
      try {
        resultatsRecherche = await rechercherIdentiteDoublons(saisie);
      } catch (cause) {
        erreurRecherche = String(cause);
        resultatsRecherche = null;
      } finally {
        rechercheEnCours = false;
        dessiner();
      }
    });
    container.querySelectorAll<HTMLButtonElement>("[data-action]").forEach((bouton) => {
      bouton.addEventListener("click", async () => {
        const id = bouton.dataset.id;
        const action = bouton.dataset.action as "fusion" | "distinctes" | "reporte";
        if (!id) return;
        try {
          await deciderRapprochement(id, action);
          await charger(false);
        } catch (cause) {
          erreur = String(cause);
          dessiner();
        }
      });
    });
  }

  function carteHtml(rapprochement: Reconciliation): string {
    return `<section class="surface" style="margin-bottom: var(--space-4);">
      <div class="surface__header">
        <div>
          <div class="surface__title">${echapper(rapprochement.nomCompletA)} · ${echapper(rapprochement.nomCompletB)}</div>
          <div class="surface__meta">Indice de rapprochement : ${(rapprochement.fiabilite * 100).toFixed(0)} %</div>
        </div>
        <span class="severity severity--moderee">À VÉRIFIER</span>
      </div>
      <div class="surface__body surface__body--flush table-scroll">
        <table class="table confrontation">
          <thead><tr><th>Champ</th><th>Dossier A</th><th>Dossier B</th><th>Verdict</th></tr></thead>
          <tbody>${rapprochement.champs.map((champ) => `<tr class="confrontation--${champ.verdict}">
            <td>${echapper(champ.libelle)}</td><td>${echapper(champ.valeurA)}</td><td>${echapper(champ.valeurB)}</td>
            <td><span class="verdict verdict--${champ.verdict}">${VERDICTS[champ.verdict]}</span></td>
          </tr>`).join("")}</tbody>
        </table>
      </div>
      <div class="surface__body screening-actions">
        <span>Décision nominative conservée avec les deux dossiers</span>
        <div>
          <button class="btn btn--sm" data-action="distinctes" data-id="${echapper(rapprochement.id)}">Personnes différentes</button>
          <button class="btn btn--sm" data-action="reporte" data-id="${echapper(rapprochement.id)}">Reporter</button>
          <button class="btn btn--sm btn--primary" data-action="fusion" data-id="${echapper(rapprochement.id)}">Même personne</button>
        </div>
      </div>
    </section>`;
  }

  async function charger(relancerDetection = true) {
    chargement = true;
    erreur = "";
    dessiner();
    try {
      if (relancerDetection) await detecterRapprochements();
      rapprochements = await listerRapprochements();
    } catch (cause) {
      erreur = String(cause);
    } finally {
      chargement = false;
      dessiner();
    }
  }

  dessiner();
  void charger();
}
