import { confirmerIdentite, deciderPpe, lirePpe, type CasPpe } from "../../central-api";
import { navigate } from "../../router";
import { bandeau, champ, e, entete, instant, jour, nouvelleRacine, selection, surface, texteErreur, vide } from "./commun";

// Circuit PPE de la base commune (central/ppe.sql). Une PPE n'est jamais
// bloquée : l'agent autorise la relation en établissant l'origine du
// patrimoine et des fonds, ou écarte la qualification avec un motif.
// Réévaluation à 3 ans.

const CHEMIN: Record<CasPpe["chemin"], string> = {
  declaration: "Déclaré par le membre à l'ouverture",
  fonction_declaree: "Fonction déclarée reconnue",
  famille: "Famille d'une PPE (déclaré)",
  proche: "Proche associé d'une PPE (déclaré)",
  donnees_existantes: "Déjà enregistré comme PPE",
  beneficiaire: "Bénéficiaire effectif PPE",
};

const STATUT: Record<CasPpe["statut"], string> = {
  a_examiner: "À examiner",
  autorisee: "Relation autorisée",
  ecartee: "Qualification écartée",
};

const badge = (c: CasPpe) =>
  `<span class="severity severity--${c.statut === "a_examiner" ? "elevee" : c.aReevaluer ? "moderee" : "info"}">${c.aReevaluer ? "À réévaluer" : STATUT[c.statut]}</span>`;

export function renderPpeCentral(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  let cas: CasPpe[] | null = null;
  let ouvert: string | null = null;

  const formulaire = (c: CasPpe) => `
    <form data-decision="${e(c.id)}" style="margin-top:var(--space-3);border-top:1px solid var(--color-border, #ddd);padding-top:var(--space-3);">
      <div class="field-grid">
        <label class="field">Origine du patrimoine (pour autoriser)<input class="login__input" name="patrimoine" value="${e(c.originePatrimoine)}" placeholder="Héritage, épargne sur salaire, vente d'un bien…" /></label>
        <label class="field">Origine des fonds (pour autoriser)<input class="login__input" name="fonds" value="${e(c.origineFonds)}" placeholder="Salaire, loyers, revenus d'une activité…" /></label>
        <label class="field">Motif de la décision<input class="login__input" name="motif" required placeholder="Pièces vues, vérifications faites…" /></label>
        <label class="field">Votre mot de passe<input class="login__input" name="mdp" type="password" autocomplete="current-password" required /></label>
      </div>
      <div style="margin-top:var(--space-3);display:flex;gap:var(--space-2);flex-wrap:wrap;">
        <button class="btn btn--primary" data-suite="autorisee">Autoriser la relation (vigilance renforcée)</button>
        <button class="btn" data-suite="ecartee">Écarter la qualification PPE</button>
      </div>
    </form>`;

  const carte = (c: CasPpe) => `
    <div class="dossier-card" style="flex-direction:column;align-items:stretch;">
      <div style="display:flex;justify-content:space-between;gap:var(--space-3);align-items:flex-start;">
        <div class="dossier-card__main">
          <div class="dossier-card__nom">${e(c.client)}</div>
          <div class="dossier-card__meta"><span>${e(c.numero)}</span><span class="dossier-card__dot"></span><span>${e(CHEMIN[c.chemin])}</span>${c.alerte ? `<span class="dossier-card__dot"></span><span>Alerte ${e(c.alerte)}</span>` : ""}</div>
        </div>
        <div class="dossier-card__actions">${badge(c)}
          <button class="btn btn--sm" data-ouvrir="${e(c.id)}">${ouvert === c.id ? "Fermer" : c.statut === "a_examiner" ? "Examiner" : "Voir"}</button>
          <button class="btn btn--sm" data-client="${c.clientId}">Fiche client</button>
        </div>
      </div>
      ${ouvert === c.id ? `
        <p style="margin:var(--space-3) 0 0;">${e(c.motif)}</p>
        <div class="field-grid" style="margin-top:var(--space-3);">
          ${champ("Fondement", c.referenceLegale)}${champ("Détecté le", instant(c.detecteLe))}
          ${c.statut !== "a_examiner" ? champ("Décision", `${STATUT[c.statut]} par ${c.decidePar}, ${instant(c.decideLe)}`) + champ("Motif", c.motifDecision) : ""}
          ${c.statut === "autorisee" ? champ("Origine du patrimoine", c.originePatrimoine) + champ("Origine des fonds", c.origineFonds) + champ("Réévaluation", jour(c.reevaluation)) : ""}
        </div>
        ${c.statut === "a_examiner" || c.aReevaluer ? formulaire(c) : `<details style="margin-top:var(--space-3);"><summary>Revoir la décision</summary>${formulaire(c)}</details>`}` : ""}
    </div>`;

  const dessiner = (info = "", erreur = "") => {
    if (!racine.isConnected) return;
    const aExaminer = (cas ?? []).filter((c) => c.statut === "a_examiner" || c.aReevaluer);
    const decides = (cas ?? []).filter((c) => !aExaminer.includes(c));
    racine.innerHTML = `${entete("Base centrale · partagée avec les téléphones", "Personnes politiquement exposées",
      "Une PPE n'est jamais bloquée : autorisez la relation en établissant l'origine du patrimoine et des fonds, ou écartez la qualification. Réévaluation à 3 ans.")}
      ${bandeau(info, erreur)}
      ${cas === null ? (erreur ? "" : vide("Chargement…")) :
        surface(`À examiner (${aExaminer.length})`, aExaminer.length ? aExaminer.map(carte).join("") : vide("Aucun cas en attente"), true) +
        surface(`Décidés (${decides.length})`, decides.length ? decides.map(carte).join("") : vide("Aucune décision pour l'instant"), true)}
      <p class="fiche__aide">Cas détectés par la base : réponse du membre à la question PPE de son dossier, fonction déclarée comparée aux 11 fonctions de la loi 2024-01 (art. 2 pt 41), ou données déjà connues. Chaque cas a aussi une alerte dans la file commune.</p>`;

    racine.querySelectorAll<HTMLElement>("[data-ouvrir]").forEach((b) => b.addEventListener("click", () => {
      ouvert = ouvert === b.dataset.ouvrir ? null : b.dataset.ouvrir!;
      dessiner();
    }));
    racine.querySelectorAll<HTMLElement>("[data-client]").forEach((b) => b.addEventListener("click", () => {
      selection.client = Number(b.dataset.client);
      navigate("/client");
    }));
    racine.querySelectorAll<HTMLFormElement>("[data-decision]").forEach((f) => f.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const decision = ((ev as SubmitEvent).submitter as HTMLElement | null)?.dataset.suite as "autorisee" | "ecartee";
      const val = (n: string) => (f.elements.namedItem(n) as HTMLInputElement).value.trim();
      f.querySelectorAll("button").forEach((b) => (b.disabled = true));
      try {
        if (!(await confirmerIdentite(val("mdp")))) throw new Error("Votre mot de passe est incorrect.");
        await deciderPpe(f.dataset.decision!, decision, val("patrimoine") || null, val("fonds") || null, val("motif"));
        cas = await lirePpe();
        ouvert = null;
        dessiner(decision === "autorisee"
          ? "Relation autorisée sous vigilance renforcée. Réévaluation dans 3 ans ; décision inscrite au journal."
          : "Qualification PPE écartée. Décision inscrite au journal.");
      } catch (x) {
        dessiner("", texteErreur(x));
      }
    }));
  };

  const charger = async () => {
    try {
      cas = await lirePpe();
      dessiner();
    } catch (x) {
      dessiner("", texteErreur(x));
    }
  };
  // Pas d'actualisation automatique : chaque lecture passe par le journal.
  dessiner();
  void charger();
}
