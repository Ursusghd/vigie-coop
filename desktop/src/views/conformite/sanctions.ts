import { chercherOfficiels, type OfficielPpe } from "../../central-api";
import { sessionActive } from "../../auth";
import {
  approuverPpe,
  criblerIdentite,
  deciderCorrespondance,
  detecterCorrespondances,
  detecterPpe,
  etatSources,
  importerListeOnu,
  listerCorrespondances,
  listerPpe,
  rejeterPpe,
  type IdentiteSaisie,
  type PpeStatut,
  type ResultatImportOnu,
  type SanctionsMatch,
  type Verdict,
  type WatchlistHealth,
} from "../../identity-api";

const VERDICTS: Record<Verdict, string> = {
  exact: "Identique",
  proche: "Proche",
  absent: "Non renseigné",
  different: "Différent",
};

type Mode = "correspondances" | "ppe";

function echapper(valeur: unknown): string {
  return String(valeur ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#039;");
}

function libelleChemin(chemin: string): string {
  const libelles: Record<string, string> = {
    fonction_declaree: "Fonction déclarée",
    liste_ppe: "Référentiel PPE",
    famille_parent: "Lien familial déclaré",
    famille_ascendant: "Ascendant ou conjoint",
    famille_fratrie: "Parenté à vérifier",
    associe_verifie: "Associé proche vérifié",
    designation_interne: "Analyse de risque interne",
  };
  return libelles[chemin] ?? chemin;
}

function sourcesHtml(sources: WatchlistHealth[], messageImport: string): string {
  const barre = `<div class="screening-actions" style="margin-bottom: var(--space-3);">
      <span>${messageImport ? echapper(messageImport) : "Référentiels de criblage"}</span>
      <div>
        <input type="file" accept=".xml" id="fichier-onu" hidden />
        <button class="btn btn--sm" id="charger-onu">Mettre à jour la liste ONU (XML)</button>
      </div>
    </div>`;
  if (sources.length === 0) {
    return `${barre}<div class="source-health source-health--alerte"><strong>Aucune source enregistrée</strong><span>Le filtrage ne peut pas être considéré à jour.</span></div>`;
  }
  return `${barre}<div class="source-health-grid">${sources
    .map(
      (source) => `<div class="source-health ${source.fraiche ? "" : "source-health--alerte"}">
        <span class="source-health__status">${source.fraiche ? "À jour" : "Mise à jour requise"}</span>
        <strong>${echapper(source.source)}</strong>
        <span>${echapper(source.versionListe)} · ${source.nbEntrees} entrée${source.nbEntrees > 1 ? "s" : ""}</span>
        <small>${echapper(source.autorite)} · ${echapper(source.juridiction)}</small>
      </div>`,
    )
    .join("")}</div>`;
}

function correspondanceHtml(item: SanctionsMatch | undefined, total: number): string {
  if (!item) {
    return `<div class="empty"><div class="empty__title">Aucune correspondance en attente</div><p>Les décisions antérieures restent conservées dans les dossiers.</p></div>`;
  }
  const sanction = item.typeListe === "sanction";
  return `<section class="surface screening-case">
    <div class="surface__header">
      <div>
        <div class="surface__title">${echapper(item.clientNomComplet)}</div>
        <div class="surface__meta">${echapper(item.source)} · indice de rapprochement ${(item.similarite * 100).toFixed(0)} %</div>
      </div>
      <span class="severity ${sanction ? "severity--elevee" : "severity--moderee"}">${sanction ? "SANCTION" : "PPE"} · À INSTRUIRE</span>
    </div>
    <div class="surface__body surface__body--flush table-scroll">
      <table class="table confrontation">
        <thead><tr><th>Champ</th><th>Notre client</th><th>Liste</th><th>Verdict</th></tr></thead>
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
    <div class="surface__body screening-evidence">
      <div class="field-grid">
        <div class="field"><span class="field__label">Motif de la liste</span><span class="field__value">${echapper(item.motif)}</span></div>
        <div class="field"><span class="field__label">Version examinée</span><span class="field__value">${echapper(item.versionListe)}</span></div>
      </div>
      <label class="decision-field">Motif de votre décision
        <textarea id="decision-motif" rows="3" placeholder="Éléments vérifiés, pièce consultée, raison de confirmation ou d'exclusion"></textarea>
      </label>
      <div class="screening-note">${sanction ? "Une confirmation déclenche une escalade réglementaire. Vigie Coop ne bloque aucun compte automatiquement." : "Une confirmation ouvre le circuit PPE de vigilance renforcée; elle ne constitue pas une sanction."}</div>
      <div class="screening-actions">
        <span>${total} dossier${total > 1 ? "s" : ""} en attente</span>
        <div>
          <button class="btn btn--sm" id="ecarter">Écarter la correspondance</button>
          <button class="btn btn--primary" id="confirmer">Confirmer la correspondance</button>
        </div>
      </div>
      <div class="form-error" id="decision-error" hidden></div>
    </div>
  </section>`;
}

function ppeHtml(statuts: PpeStatut[]): string {
  const enAttente = statuts.filter((statut) => statut.statutValidation === "a_valider");
  if (enAttente.length === 0) {
    return `<div class="empty"><div class="empty__title">Aucune qualification PPE en attente</div><p>Les profils validés restent soumis à la surveillance renforcée et à leur échéance de réévaluation.</p></div>`;
  }
  return enAttente
    .map(
      (statut) => `<section class="surface ppe-case" data-ppe-id="${echapper(statut.id)}">
        <div class="surface__header">
          <div>
            <div class="surface__title">${echapper(statut.clientNomComplet)}</div>
            <div class="surface__meta">${echapper(libelleChemin(statut.cheminDetection))} · catégorie ${echapper(statut.categorie)}</div>
          </div>
          <span class="severity severity--moderee">PPE · À VALIDER</span>
        </div>
        <div class="surface__body ppe-review-grid">
          <div class="ppe-review-facts">
            <div class="field"><span class="field__label">Élément déclencheur</span><span class="field__value">${echapper(statut.motif)}</span></div>
            <div class="field"><span class="field__label">Référence</span><span class="field__value">${echapper(statut.referenceLegale ?? "À documenter")}</span></div>
            <div class="field"><span class="field__label">Réévaluation prévue</span><span class="field__value">${echapper(statut.dateReevaluation)}</span></div>
          </div>
          <div class="ppe-review-form">
            <label class="decision-field">Origine du patrimoine
              <textarea data-field="patrimoine" rows="2" placeholder="Patrimoine constitué et justificatifs examinés"></textarea>
            </label>
            <label class="decision-field">Origine des fonds
              <textarea data-field="fonds" rows="2" placeholder="Source des fonds de la relation ou de l'opération"></textarea>
            </label>
            <label class="decision-field">Motif si la qualification est écartée
              <textarea data-field="rejet" rows="2" placeholder="Erreur de fonction, lien non confirmé, homonyme..."></textarea>
            </label>
          </div>
        </div>
        <div class="surface__body screening-actions">
          <span>Autorisation nominative et surveillance renforcée</span>
          <div>
            <button class="btn btn--sm" data-ppe-action="rejeter">Écarter la qualification</button>
            <button class="btn btn--primary" data-ppe-action="approuver">Autoriser la relation PPE</button>
          </div>
          <div class="form-error" data-ppe-error hidden></div>
        </div>
      </section>`,
    )
    .join("");
}

function criblageHtml(
  resultats: SanctionsMatch[] | null,
  recherche: boolean,
  erreurCriblage: string,
  saisie: Record<string, string>,
): string {
  const champ = (nom: string, libelle: string, placeholder: string, type = "text") =>
    `<label class="field">${libelle}<input data-criblage="${nom}" type="${type}" placeholder="${placeholder}" value="${echapper(saisie[nom] ?? "")}" /></label>`;
  const champsForm = `
    <div class="field-grid">
      ${champ("nom", "Nom", "Nom")}
      ${champ("prenoms", "Prénoms", "Prénoms")}
      ${champ("numeroPiece", "Numéro de pièce", "CNI, passeport...")}
      ${champ("npi", "NPI", "Numéro personnel d'identification")}
      ${champ("dateNaissance", "Date de naissance", "", "date")}
      ${champ("lieuNaissance", "Lieu de naissance", "Lieu de naissance")}
      ${champ("nationalite", "Nationalité", "Nationalité")}
      ${champ("telephone", "Téléphone", "Téléphone")}
    </div>
    <div class="screening-note">Seul le nom est obligatoire ; avec un compte de la base centrale, la recherche porte aussi sur les listes officielles de PPE (tolérante aux fautes). Numéro de pièce, NPI et téléphone sont conservés pour la trace de la recherche mais ne figurent quasiment jamais sur une liste réglementaire : ils n'affinent pas ce criblage précis (voir date de naissance, lieu de naissance et nationalité pour ça). Utile pour toute personne qui n'a pas encore de dossier client : visiteur, bénéficiaire d'un virement.</div>
    <div class="screening-actions">
      <span></span>
      <div><button class="btn btn--primary" id="lancer-criblage">Rechercher</button></div>
    </div>
    ${erreurCriblage ? `<div class="form-error">${echapper(erreurCriblage)}</div>` : ""}
  `;

  if (resultats === null) {
    return `<section class="surface screening-case"><div class="surface__body">${champsForm}</div></section>`;
  }
  if (recherche) {
    return `<section class="surface screening-case"><div class="surface__body">${champsForm}<div class="empty"><div class="empty__title">Recherche en cours...</div></div></div></section>`;
  }

  const corpsResultats =
    resultats.length === 0
      ? `<div class="empty"><div class="empty__title">Aucune correspondance trouvée</div><p>Aucune entrée des listes de sanctions ou PPE ne se rapproche de cette identité.</p></div>`
      : resultats
          .map((item) => {
            const sanction = item.typeListe === "sanction";
            return `<section class="surface screening-case">
              <div class="surface__header">
                <div>
                  <div class="surface__title">${echapper(item.clientNomComplet)}</div>
                  <div class="surface__meta">${echapper(item.source)} · indice de rapprochement ${(item.similarite * 100).toFixed(0)} %</div>
                </div>
                <span class="severity ${sanction ? "severity--elevee" : "severity--moderee"}">${sanction ? "SANCTION" : "PPE"}</span>
              </div>
              <div class="surface__body surface__body--flush table-scroll">
                <table class="table confrontation">
                  <thead><tr><th>Champ</th><th>Saisie</th><th>Liste</th><th>Verdict</th></tr></thead>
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
              <div class="screening-note">Recherche ponctuelle, non instruite : pour agir sur une correspondance réelle, créez ou ouvrez le dossier du client afin qu'elle passe par le circuit habituel de décision.</div>
            </section>`;
          })
          .join("");

  return `<section class="surface screening-case"><div class="surface__body">${champsForm}</div></section>${corpsResultats}`;
}

const PROXIMITE: Record<string, string> = { exact: "nom exact", approchant: "nom approchant", partiel: "un mot non retrouvé" };

/** Résultats des listes officielles de PPE (base centrale). */
function blocOfficiels(liste: OfficielPpe[] | null, erreur: string): string {
  if (liste === null && !erreur) return "";
  const corps = erreur
    ? `<div class="form-error">${echapper(erreur)}</div>`
    : !liste || liste.length === 0
      ? `<div class="empty"><div class="empty__title">Aucune personne politiquement exposée trouvée, même en tolérant des fautes</div></div>`
      : `<div class="surface__body surface__body--flush table-scroll"><table class="table"><thead><tr><th>Nom</th><th>Fonction</th><th>Pays</th><th>Source</th><th>Proximité</th></tr></thead><tbody>${liste
          .slice(0, 50)
          .map((o) => `<tr><td>${echapper(o.nom)}${o.retireLe ? `<br><small>ancienne PPE</small>` : ""}</td><td>${echapper(o.fonction)}</td><td>${echapper(o.pays)}</td><td>${echapper(o.source)}</td><td>${echapper(PROXIMITE[o.proximite ?? "exact"] ?? "")}</td></tr>`)
          .join("")}</tbody></table></div>`;
  return `<section class="surface screening-case"><div class="surface__header"><div><div class="surface__title">Listes officielles de PPE (base centrale)</div><div class="surface__meta">Pays de l'UEMOA et institutions régionales, lues chaque jour ; recherche tolérante aux fautes d'orthographe</div></div><span class="severity severity--moderee">PPE</span></div>${corps}</section>`;
}

export function renderSanctions(container: HTMLElement) {
  let mode: Mode = "correspondances";
  let correspondances: SanctionsMatch[] = [];
  let statutsPpe: PpeStatut[] = [];
  let sources: WatchlistHealth[] = [];
  let chargement = true;
  let erreur = "";
  let panneauRechercheOuvert = false;
  let resultatsCriblage: SanctionsMatch[] | null = null;
  // Listes officielles de PPE de la base centrale (5 000 personnes et plus),
  // cherchées en même temps, avec tolérance aux fautes d'orthographe.
  let officiels: OfficielPpe[] | null = null;
  let erreurOfficiels = "";
  let rechercheCriblageEnCours = false;
  let erreurCriblage = "";
  let messageImport = "";
  const saisieCriblage: Record<string, string> = {};

  // Compte de la base centrale : les PPE ont leur propre onglet (circuit de
  // la base commune, views/central/ppe.ts). Le circuit local du poste ne
  // reste proposé qu'en mode local, où il est le seul.
  const avecCircuitPpe = !sessionActive()?.centrale;

  function dessiner() {
    const enAttente = correspondances.filter((item) => item.decision === null);
    if (!avecCircuitPpe) mode = "correspondances";
    container.innerHTML = `<div class="content__header">
      <div class="content__title">
        <span class="content__eyebrow">Conformité</span>
        <h1>Filtrage réglementaire</h1>
        <p class="content__subtitle">${avecCircuitPpe ? "Sanctions financières ciblées et personnes politiquement exposées." : "Sanctions financières ciblées. Les personnes politiquement exposées sont dans l'onglet « PPE »."}</p>
      </div>
      <span class="content__count">${enAttente.length + (avecCircuitPpe ? statutsPpe.filter((s) => s.statutValidation === "a_valider").length : 0)} à instruire</span>
    </div>
    ${sourcesHtml(sources, messageImport)}
    <div class="segmented screening-tabs" role="tablist">
      <button class="segmented__item ${mode === "correspondances" ? "is-active" : ""}" data-mode="correspondances">Correspondances de listes</button>
      ${avecCircuitPpe ? `<button class="segmented__item ${mode === "ppe" ? "is-active" : ""}" data-mode="ppe">Circuit PPE</button>` : ""}
      ${
        mode === "correspondances"
          ? `<button class="btn btn--sm" id="basculer-recherche" style="margin-left: auto;">${panneauRechercheOuvert ? "Fermer la recherche" : "Faire une recherche"}</button>`
          : ""
      }
    </div>
    <div id="screening-content">
      ${
        mode === "correspondances" && panneauRechercheOuvert
          ? criblageHtml(resultatsCriblage, rechercheCriblageEnCours, erreurCriblage, saisieCriblage) + blocOfficiels(officiels, erreurOfficiels)
          : chargement
            ? `<div class="empty"><div class="empty__title">Analyse des référentiels...</div></div>`
            : erreur
              ? `<div class="empty"><div class="empty__title">Filtrage indisponible</div><p>${echapper(erreur)}</p><button class="btn btn--sm" id="reessayer">Réessayer</button></div>`
              : mode === "correspondances"
                ? correspondanceHtml(enAttente[0], enAttente.length)
                : ppeHtml(statutsPpe)
      }
    </div>`;

    container.querySelectorAll<HTMLButtonElement>("[data-mode]").forEach((bouton) => {
      bouton.addEventListener("click", () => {
        mode = bouton.dataset.mode as Mode;
        dessiner();
      });
    });
    container.querySelector("#reessayer")?.addEventListener("click", () => void charger());

    const champFichier = container.querySelector<HTMLInputElement>("#fichier-onu");
    container.querySelector("#charger-onu")?.addEventListener("click", () => champFichier?.click());
    champFichier?.addEventListener("change", async () => {
      const fichier = champFichier.files?.[0];
      if (!fichier) return;
      messageImport = `Lecture de ${fichier.name}...`;
      dessiner();
      try {
        const resultat: ResultatImportOnu = await importerListeOnu(fichier);
        messageImport = `Liste ${resultat.version} chargée : ${resultat.personnes} personnes, ${resultat.entites} entités, ${resultat.nomsIndexes} noms et alias indexés.`;
        await charger();
      } catch (cause) {
        messageImport = `Import refusé : ${String(cause)}`;
        dessiner();
      }
    });
    container.querySelector("#basculer-recherche")?.addEventListener("click", () => {
      panneauRechercheOuvert = !panneauRechercheOuvert;
      dessiner();
    });

    const decider = async (decision: "confirmee" | "ecartee") => {
      const item = enAttente[0];
      const motif = (container.querySelector<HTMLTextAreaElement>("#decision-motif")?.value ?? "").trim();
      const zoneErreur = container.querySelector<HTMLElement>("#decision-error");
      if (motif.length < 8) {
        if (zoneErreur) {
          zoneErreur.hidden = false;
          zoneErreur.textContent = "Précisez les éléments vérifiés avant de valider votre décision.";
        }
        return;
      }
      if (!item) return;
      try {
        await deciderCorrespondance(item.id, decision, motif);
        await charger(false);
      } catch (cause) {
        if (zoneErreur) {
          zoneErreur.hidden = false;
          zoneErreur.textContent = String(cause);
        }
      }
    };
    container.querySelector("#ecarter")?.addEventListener("click", () => void decider("ecartee"));
    container.querySelector("#confirmer")?.addEventListener("click", () => void decider("confirmee"));

    container.querySelectorAll<HTMLInputElement>("[data-criblage]").forEach((champ) => {
      champ.addEventListener("input", () => {
        saisieCriblage[champ.dataset.criblage!] = champ.value;
      });
    });
    container.querySelector("#lancer-criblage")?.addEventListener("click", async () => {
      const nom = (saisieCriblage.nom ?? "").trim();
      const prenoms = (saisieCriblage.prenoms ?? "").trim();
      if (!nom) {
        erreurCriblage = "Le nom est obligatoire pour lancer une recherche.";
        dessiner();
        return;
      }
      const optionnel = (champ: string) => saisieCriblage[champ]?.trim() || undefined;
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
      erreurCriblage = "";
      rechercheCriblageEnCours = true;
      dessiner();
      officiels = null;
      erreurOfficiels = "";
      const central = sessionActive()?.centrale
        ? chercherOfficiels(null, `${nom} ${prenoms}`.trim())
            .then((r) => (officiels = r))
            .catch((x) => {
              officiels = [];
              erreurOfficiels = x instanceof Error ? x.message : String(x);
            })
        : Promise.resolve();
      try {
        // Listes du poste : nom et prénoms requis par le moteur local.
        resultatsCriblage = prenoms ? await criblerIdentite(saisie) : [];
      } catch (cause) {
        erreurCriblage = String(cause);
        resultatsCriblage = null;
      } finally {
        await central;
        rechercheCriblageEnCours = false;
        dessiner();
      }
    });

    container.querySelectorAll<HTMLElement>("[data-ppe-id]").forEach((carte) => {
      const id = carte.dataset.ppeId!;
      const zoneErreur = carte.querySelector<HTMLElement>("[data-ppe-error]");
      carte.querySelector("[data-ppe-action='approuver']")?.addEventListener("click", async () => {
        const patrimoine = carte.querySelector<HTMLTextAreaElement>("[data-field='patrimoine']")?.value.trim() ?? "";
        const fonds = carte.querySelector<HTMLTextAreaElement>("[data-field='fonds']")?.value.trim() ?? "";
        if (!patrimoine || !fonds) {
          if (zoneErreur) {
            zoneErreur.hidden = false;
            zoneErreur.textContent = "Renseignez séparément l'origine du patrimoine et l'origine des fonds.";
          }
          return;
        }
        try {
          await approuverPpe(id, patrimoine, fonds);
          await charger(false);
        } catch (cause) {
          if (zoneErreur) {
            zoneErreur.hidden = false;
            zoneErreur.textContent = String(cause);
          }
        }
      });
      carte.querySelector("[data-ppe-action='rejeter']")?.addEventListener("click", async () => {
        const motif = carte.querySelector<HTMLTextAreaElement>("[data-field='rejet']")?.value.trim() ?? "";
        if (motif.length < 8) {
          if (zoneErreur) {
            zoneErreur.hidden = false;
            zoneErreur.textContent = "Le motif d'exclusion doit être documenté.";
          }
          return;
        }
        try {
          await rejeterPpe(id, motif);
          await charger(false);
        } catch (cause) {
          if (zoneErreur) {
            zoneErreur.hidden = false;
            zoneErreur.textContent = String(cause);
          }
        }
      });
    });
  }

  async function charger(relancerDetection = true) {
    chargement = true;
    erreur = "";
    dessiner();
    try {
      if (relancerDetection) await Promise.all([detecterCorrespondances(), detecterPpe()]);
      [correspondances, statutsPpe, sources] = await Promise.all([
        listerCorrespondances(),
        listerPpe(),
        etatSources(),
      ]);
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
