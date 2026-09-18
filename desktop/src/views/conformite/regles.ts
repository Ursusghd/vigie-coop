import { sessionActive } from "../../auth";
import {
  apercuPhrase,
  changerStatutRegle,
  creerRegle,
  evaluerRegles,
  formaterFCFA,
  historiqueRegle,
  listerAlertesRegles,
  listerRegles,
  modifierRegle,
  type AlerteRegle,
  type ChampRegle,
  type ComparateurRegle,
  type PeriodeRegle,
  type RegleLocale,
  type RegleLocaleInput,
  type SeveriteRegle,
} from "../../regles-api";

// Écran « Règles Coopec » : l'institution définit elle-même ses seuils
// d'alerte, sans développeur, pour suivre sa politique interne ou anticiper
// un texte réglementaire qui change.
//
// Trois rappels tenus en permanence à l'écran, parce que ce sont les trois
// points sur lesquels une règle mal comprise ferait le plus de dégâts :
//   - une règle ne bloque jamais rien, elle crée une alerte ;
//   - elle s'ajoute aux seuils légaux, elle ne les remplace pas ;
//   - chaque modification est versionnée et conservée.

const LIBELLE_SEVERITE: Record<SeveriteRegle, string> = {
  informative: "Informative",
  a_verifier: "À vérifier",
  grave: "Grave",
};

const CLASSE_SEVERITE: Record<SeveriteRegle, string> = {
  informative: "severity--info",
  a_verifier: "severity--moderee",
  grave: "severity--critique",
};

function echapper(texte: string): string {
  return texte.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function brouillonVide(): RegleLocaleInput {
  return {
    libelle: "",
    champ: "montant_operation",
    comparateur: "superieur",
    valeur: 5_000_000,
    valeurMax: null,
    periode: "instantanee",
    periodeHeures: 24,
    severite: "a_verifier",
    motif: "",
  };
}

export function renderRegles(container: HTMLElement) {
  const session = sessionActive();
  let brouillon = brouillonVide();
  let regles: RegleLocale[] = [];
  let alertes: AlerteRegle[] = [];
  let message: { texte: string; erreur: boolean } | null = null;
  let regleEnEdition: string | null = null;
  let historiqueOuvert: string | null = null;
  let historiqueLignes: { version: number; acteur: string; horodatage: string; resume: string }[] = [];

  async function charger() {
    try {
      [regles, alertes] = await Promise.all([listerRegles(), listerAlertesRegles()]);
    } catch (erreur) {
      message = { texte: `Lecture impossible : ${erreur}`, erreur: true };
    }
    dessiner();
  }

  function formulaire(): string {
    const estCumul = brouillon.champ === "cumul_periode";
    const estEntre = brouillon.comparateur === "entre";
    const estGlissante = brouillon.periode === "heures_glissantes";

    return `
      <section class="surface">
        <div class="surface__header">
          <div>
            <div class="surface__title">${regleEnEdition ? "Modifier la règle" : "Nouvelle règle"}</div>
            <div class="surface__meta">${
              regleEnEdition
                ? "L'enregistrement crée une nouvelle version ; l'ancienne reste consultable."
                : "Composez la règle, relisez la phrase produite, puis enregistrez."
            }</div>
          </div>
        </div>
        <div class="surface__body">
          <div class="regle-form">
            <label class="decision-field">Nom de la règle
              <input class="login__input" id="libelle" value="${echapper(brouillon.libelle)}"
                     placeholder="Ex. : seuil interne sur les dépôts espèces" />
            </label>

            <div class="regle-form__ligne">
              <label class="decision-field">Contrôler
                <select class="select-control" id="champ">
                  <option value="montant_operation"${brouillon.champ === "montant_operation" ? " selected" : ""}>Le montant d'une opération</option>
                  <option value="cumul_periode"${estCumul ? " selected" : ""}>Le cumul des opérations d'un client</option>
                </select>
              </label>

              <label class="decision-field">Condition
                <select class="select-control" id="comparateur">
                  <option value="superieur"${brouillon.comparateur === "superieur" ? " selected" : ""}>est supérieur à</option>
                  <option value="superieur_egal"${brouillon.comparateur === "superieur_egal" ? " selected" : ""}>est supérieur ou égal à</option>
                  <option value="inferieur"${brouillon.comparateur === "inferieur" ? " selected" : ""}>est inférieur à</option>
                  <option value="inferieur_egal"${brouillon.comparateur === "inferieur_egal" ? " selected" : ""}>est inférieur ou égal à</option>
                  <option value="entre"${estEntre ? " selected" : ""}>est compris entre</option>
                </select>
              </label>

              <label class="decision-field">${estEntre ? "Montant minimum (FCFA)" : "Montant (FCFA)"}
                <input class="login__input" id="valeur" type="number" min="0" step="1000" value="${brouillon.valeur}" />
              </label>

              ${
                estEntre
                  ? `<label class="decision-field">Montant maximum (FCFA)
                      <input class="login__input" id="valeur-max" type="number" min="0" step="1000" value="${brouillon.valeurMax ?? ""}" />
                    </label>`
                  : ""
              }
            </div>

            <div class="regle-form__ligne">
              <label class="decision-field">Période considérée
                <select class="select-control" id="periode">
                  ${
                    estCumul
                      ? `
                        <option value="heures_glissantes"${estGlissante ? " selected" : ""}>Fenêtre glissante (en heures)</option>
                        <option value="jour_calendaire"${brouillon.periode === "jour_calendaire" ? " selected" : ""}>Journée calendaire</option>
                        <option value="semaine_calendaire"${brouillon.periode === "semaine_calendaire" ? " selected" : ""}>Semaine calendaire</option>
                        <option value="mois_calendaire"${brouillon.periode === "mois_calendaire" ? " selected" : ""}>Mois calendaire</option>`
                      : `<option value="instantanee" selected>Cette seule opération</option>`
                  }
                </select>
              </label>

              ${
                estGlissante
                  ? `<label class="decision-field">Durée de la fenêtre (heures)
                      <input class="login__input" id="periode-heures" type="number" min="1" step="1" value="${brouillon.periodeHeures ?? 24}" />
                    </label>`
                  : ""
              }

              <label class="decision-field">Sévérité de l'alerte
                <select class="select-control" id="severite">
                  <option value="informative"${brouillon.severite === "informative" ? " selected" : ""}>Informative</option>
                  <option value="a_verifier"${brouillon.severite === "a_verifier" ? " selected" : ""}>À vérifier</option>
                  <option value="grave"${brouillon.severite === "grave" ? " selected" : ""}>Grave, à traiter en priorité</option>
                </select>
              </label>
            </div>

            <label class="decision-field">Motif interne (conservé pour l'audit)
              <textarea id="motif" rows="2" placeholder="Pourquoi cette règle : politique interne, nouveau texte réglementaire, consigne du responsable LBC/FT...">${echapper(brouillon.motif)}</textarea>
            </label>

            <div class="regle-apercu">
              <div class="regle-apercu__titre">Phrase qui sera enregistrée</div>
              <p class="regle-apercu__texte" id="apercu">${echapper(apercuPhrase(brouillon))}</p>
            </div>
          </div>
        </div>
        <div class="surface__body fiche__bas">
          <p class="fiche__aide">Cette règle s'ajoute aux seuils légaux, elle ne les remplace pas. Elle ne bloque aucune opération : elle crée une alerte pour l'agent de conformité.</p>
          <div style="display:flex; gap: var(--space-3);">
            ${regleEnEdition ? `<button class="btn btn--sm" id="annuler">Annuler</button>` : ""}
            <button class="btn btn--primary" id="enregistrer">${regleEnEdition ? "Enregistrer la nouvelle version" : "Enregistrer la règle"}</button>
          </div>
        </div>
      </section>
    `;
  }

  function listeRegles(): string {
    if (regles.length === 0) {
      return `<div class="empty">
        <div class="empty__title">Aucune règle définie</div>
        <p>Les contrôles légaux restent actifs : ils ne dépendent pas de cet écran.</p>
      </div>`;
    }

    return regles
      .map(
        (regle) => `
        <section class="surface" style="margin-bottom: var(--space-4);">
          <div class="surface__header">
            <div>
              <div class="surface__title">${echapper(regle.libelle)}</div>
              <div class="surface__meta">Version ${regle.version} · créée par ${echapper(regle.creePar)} le ${echapper(regle.creeLe)}${
                regle.modifiePar ? ` · modifiée par ${echapper(regle.modifiePar)} le ${echapper(regle.modifieLe ?? "")}` : ""
              }</div>
            </div>
            <span class="severity ${CLASSE_SEVERITE[regle.severite]}"><span class="severity__mark">●</span>${LIBELLE_SEVERITE[regle.severite]}</span>
          </div>
          <div class="surface__body">
            <p class="regle-phrase${regle.statut === "suspendue" ? " regle-phrase--suspendue" : ""}">${echapper(regle.phrase)}</p>
            <div class="field-grid">
              <div class="field"><span class="field__label">Motif interne</span><span class="field__value">${echapper(regle.motif)}</span></div>
              <div class="field"><span class="field__label">Statut</span><span class="field__value">${regle.statut === "active" ? "Active" : "Suspendue"}</span></div>
            </div>
            ${
              historiqueOuvert === regle.id
                ? `<div class="regle-historique">
                    <div class="surface__meta">Historique des versions</div>
                    ${historiqueLignes
                      .map(
                        (ligne) => `<div class="regle-historique__ligne">
                          <strong>v${ligne.version}</strong>
                          <span>${echapper(ligne.resume)}</span>
                          <span class="regle-historique__meta">${echapper(ligne.acteur)} · ${echapper(ligne.horodatage)}</span>
                        </div>`
                      )
                      .join("")}
                  </div>`
                : ""
            }
          </div>
          <div class="surface__body" style="display:flex; justify-content:flex-end; gap: var(--space-2);">
            <button class="btn btn--sm" data-action="historique" data-id="${regle.id}">${historiqueOuvert === regle.id ? "Masquer l'historique" : "Historique"}</button>
            <button class="btn btn--sm" data-action="statut" data-id="${regle.id}">${regle.statut === "active" ? "Suspendre" : "Réactiver"}</button>
            <button class="btn btn--sm" data-action="modifier" data-id="${regle.id}">Modifier</button>
          </div>
        </section>`
      )
      .join("");
  }

  function listeAlertes(): string {
    if (alertes.length === 0) {
      return `<div class="empty">
        <div class="empty__title">Aucune alerte produite par ces règles</div>
        <p>Lancez une évaluation pour confronter les règles aux transactions connues.</p>
      </div>`;
    }
    return `
      <table class="table">
        <thead><tr><th>Règle</th><th>Client</th><th>Montant constaté</th><th>Période</th><th>Sévérité</th><th>Motif</th></tr></thead>
        <tbody>
          ${alertes
            .map(
              (alerte) => `<tr>
                <td>${echapper(alerte.regleLibelle)}</td>
                <td>${echapper(alerte.clientNomComplet)}</td>
                <td class="montant">${formaterFCFA(alerte.montantConstate)}</td>
                <td>${echapper(alerte.periodeDebut ?? "")}${alerte.periodeDebut && alerte.periodeFin && alerte.periodeDebut !== alerte.periodeFin ? " → " : ""}${echapper(
                  alerte.periodeFin && alerte.periodeFin !== alerte.periodeDebut ? alerte.periodeFin : ""
                )}</td>
                <td><span class="severity ${CLASSE_SEVERITE[alerte.severite]}"><span class="severity__mark">●</span>${LIBELLE_SEVERITE[alerte.severite]}</span></td>
                <td>${echapper(alerte.motif)}</td>
              </tr>`
            )
            .join("")}
        </tbody>
      </table>`;
  }

  function dessiner() {
    const actives = regles.filter((r) => r.statut === "active").length;

    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Conformité</span>
          <h1>Règles de la Coopec</h1>
          <p class="content__subtitle">Seuils définis par l'institution elle-même, en complément des contrôles légaux. Une règle produit une alerte, jamais un blocage.</p>
        </div>
        <span class="content__count">${actives} règle${actives > 1 ? "s" : ""} active${actives > 1 ? "s" : ""}</span>
      </div>

      ${
        message
          ? `<div class="${message.erreur ? "alerte-inline" : "feedback-bar"}">${echapper(message.texte)}</div>`
          : ""
      }

      ${formulaire()}

      <div class="content__header" style="margin-top: var(--space-6);">
        <div class="content__title"><h2 style="font-size: var(--text-lg);">Règles en vigueur</h2></div>
      </div>
      ${listeRegles()}

      <section class="surface" style="margin-top: var(--space-6);">
        <div class="surface__header">
          <div>
            <div class="surface__title">Alertes produites par ces règles</div>
            <div class="surface__meta">Confrontation des règles actives aux transactions connues</div>
          </div>
          <button class="btn btn--sm" id="evaluer">Évaluer maintenant</button>
        </div>
        <div class="surface__body surface__body--flush">${listeAlertes()}</div>
      </section>
    `;

    brancherFormulaire();
    brancherListe();
  }

  function lireFormulaire() {
    const champ = (id: string) => container.querySelector<HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement>(`#${id}`);
    brouillon = {
      libelle: champ("libelle")?.value ?? "",
      champ: (champ("champ")?.value as ChampRegle) ?? "montant_operation",
      comparateur: (champ("comparateur")?.value as ComparateurRegle) ?? "superieur",
      valeur: Number(champ("valeur")?.value ?? 0),
      valeurMax: champ("valeur-max") ? Number(champ("valeur-max")!.value) : null,
      periode: (champ("periode")?.value as PeriodeRegle) ?? "instantanee",
      periodeHeures: champ("periode-heures") ? Number(champ("periode-heures")!.value) : brouillon.periodeHeures,
      severite: (champ("severite")?.value as SeveriteRegle) ?? "a_verifier",
      motif: champ("motif")?.value ?? "",
    };
    // Le backend refuse les combinaisons incohérentes ; on les évite dès la
    // saisie pour que l'agent ne se heurte pas à un message d'erreur.
    if (brouillon.champ === "montant_operation") {
      brouillon.periode = "instantanee";
    } else if (brouillon.periode === "instantanee") {
      brouillon.periode = "jour_calendaire";
    }
  }

  function brancherFormulaire() {
    const rafraichirApercu = () => {
      const apercu = container.querySelector("#apercu");
      if (apercu) apercu.textContent = apercuPhrase(brouillon);
    };

    ["libelle", "valeur", "valeur-max", "periode-heures", "motif"].forEach((id) => {
      container.querySelector(`#${id}`)?.addEventListener("input", () => {
        lireFormulaire();
        rafraichirApercu();
      });
    });

    // Un changement de liste déroulante peut faire apparaître ou disparaître
    // un champ (montant maximum, durée de fenêtre) : on redessine.
    ["champ", "comparateur", "periode", "severite"].forEach((id) => {
      container.querySelector(`#${id}`)?.addEventListener("change", () => {
        lireFormulaire();
        dessiner();
      });
    });

    container.querySelector("#annuler")?.addEventListener("click", () => {
      regleEnEdition = null;
      brouillon = brouillonVide();
      message = null;
      dessiner();
    });

    container.querySelector("#enregistrer")?.addEventListener("click", async () => {
      if (!session) return;
      lireFormulaire();
      try {
        if (regleEnEdition) {
          await modifierRegle(session, regleEnEdition, brouillon);
          message = { texte: "Nouvelle version enregistrée. L'ancienne reste consultable dans l'historique.", erreur: false };
        } else {
          await creerRegle(session, brouillon);
          message = { texte: "Règle enregistrée. Elle produira des alertes à la prochaine évaluation.", erreur: false };
        }
        regleEnEdition = null;
        brouillon = brouillonVide();
        await charger();
      } catch (erreur) {
        message = { texte: `${erreur}`, erreur: true };
        dessiner();
      }
    });

    container.querySelector("#evaluer")?.addEventListener("click", async () => {
      try {
        const nouvelles = await evaluerRegles();
        message = {
          texte:
            nouvelles === 0
              ? "Évaluation terminée : aucune nouvelle alerte."
              : `Évaluation terminée : ${nouvelles} nouvelle${nouvelles > 1 ? "s" : ""} alerte${nouvelles > 1 ? "s" : ""}.`,
          erreur: false,
        };
        await charger();
      } catch (erreur) {
        message = { texte: `Évaluation impossible : ${erreur}`, erreur: true };
        dessiner();
      }
    });
  }

  function brancherListe() {
    container.querySelectorAll<HTMLButtonElement>("[data-action]").forEach((bouton) => {
      bouton.addEventListener("click", async () => {
        const id = bouton.dataset.id!;
        const regle = regles.find((r) => r.id === id);
        if (!regle || !session) return;

        if (bouton.dataset.action === "modifier") {
          regleEnEdition = id;
          brouillon = {
            libelle: regle.libelle,
            champ: regle.champ,
            comparateur: regle.comparateur,
            valeur: regle.valeur,
            valeurMax: regle.valeurMax,
            periode: regle.periode,
            periodeHeures: regle.periodeHeures,
            severite: regle.severite,
            motif: regle.motif,
          };
          message = null;
          dessiner();
          container.querySelector("#libelle")?.scrollIntoView({ behavior: "smooth", block: "center" });
          return;
        }

        if (bouton.dataset.action === "statut") {
          try {
            await changerStatutRegle(session, id, regle.statut === "active" ? "suspendue" : "active");
            await charger();
          } catch (erreur) {
            message = { texte: `${erreur}`, erreur: true };
            dessiner();
          }
          return;
        }

        if (bouton.dataset.action === "historique") {
          if (historiqueOuvert === id) {
            historiqueOuvert = null;
            dessiner();
            return;
          }
          try {
            const entrees = await historiqueRegle(id);
            historiqueOuvert = id;
            historiqueLignes = entrees.map((entree) => ({
              version: entree.version,
              acteur: entree.acteur,
              horodatage: entree.horodatage,
              resume: apercuPhrase(entree.snapshot),
            }));
            dessiner();
          } catch (erreur) {
            message = { texte: `${erreur}`, erreur: true };
            dessiner();
          }
        }
      });
    });
  }

  dessiner();
  void charger();
}
