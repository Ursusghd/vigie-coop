import { openUrl } from "@tauri-apps/plugin-opener";
import {
  chercherOfficiels, confirmerIdentite, deciderPpe, lireListesPpe, lirePpe, surveillerPays,
  type CasPpe, type OfficielPpe, type PaysPpe, type SourcePpe,
} from "../../central-api";
import { navigate } from "../../router";
import { bandeau, champ, e, entete, instant, jour, nouvelleRacine, selection, surface, texteErreur, vide } from "./commun";

// Circuit PPE de la base commune (central/ppe.sql). Une PPE n'est jamais
// bloquée : l'agent autorise la relation en établissant l'origine du
// patrimoine et des fonds, ou écarte la qualification avec un motif.
// Réévaluation à 3 ans.
//
// Listes officielles (central/ppe-listes.sql) : la conformité choisit les
// pays surveillés ; le robot PPE (robot-ppe/) lit chaque jour leurs pages et
// documents officiels ; un nom qui correspond à un membre ou à un bénéficiaire
// effectif crée un cas « À examiner » (homonymie possible : l'agent tranche).

const CHEMIN: Record<CasPpe["chemin"], string> = {
  declaration: "Déclaré par le membre à l'ouverture",
  fonction_declaree: "Fonction déclarée reconnue",
  famille: "Famille d'une PPE (déclaré)",
  proche: "Proche associé d'une PPE (déclaré)",
  donnees_existantes: "Déjà enregistré comme PPE",
  beneficiaire: "Bénéficiaire effectif PPE",
  liste_officielle: "Nom trouvé sur une liste officielle",
};

const ETAT_SOURCE: Record<SourcePpe["etat"], string> = { attente: "Pas encore lue", ok: "Lue", erreur: "En erreur" };

const lien = (url: string, libelle: string) => `<a href="#" data-lien="${e(url)}">${e(libelle)}</a>`;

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
  let listes: PaysPpe[] | null = null;
  let recherche = { pays: "", texte: "" };
  let resultats: OfficielPpe[] | null = null;

  const badgeSource = (s: SourcePpe) =>
    `<span class="severity severity--${s.etat === "ok" ? "info" : s.etat === "erreur" ? "elevee" : "moderee"}">${ETAT_SOURCE[s.etat]}</span>`;

  const blocListes = () => {
    if (listes === null) return vide("Chargement…");
    const lignes = listes.map((p) => `
      <tr>
        <td><label style="display:flex;gap:var(--space-2);align-items:center;"><input type="checkbox" data-pays="${e(p.code)}" ${p.surveille ? "checked" : ""} /> ${e(p.nom)}</label></td>
        <td>${p.surveille || p.personnes ? `${p.personnes}${p.anciens ? ` <span class="fiche__aide">(+ ${p.anciens} ancienne${p.anciens > 1 ? "s" : ""})</span>` : ""}` : "—"}</td>
        <td>${p.sources.length ? p.sources.map((s) => `
          <div style="margin-bottom:var(--space-2);">
            ${badgeSource(s)} ${lien(s.url, s.nom)} <span class="fiche__aide">· ${s.methode === "ia" ? "document lu par l'IA" : "page lue directement"}</span><br/>
            <span class="fiche__aide">${s.dernierSucces ? `Dernière lecture réussie : ${e(instant(s.dernierSucces))}` : "Jamais lue avec succès"}${s.message ? ` · ${e(s.message)}` : ""}</span>
          </div>`).join("") : `<span class="fiche__aide">${p.surveille ? "Aucune source branchée pour ce pays pour l'instant : le robot n'a rien à lire." : "—"}</span>`}</td>
      </tr>`).join("");
    const pays = listes.filter((p) => p.personnes || p.anciens);
    return `
      <table class="table"><thead><tr><th>Pays surveillé</th><th>Personnes connues</th><th>Sources officielles</th></tr></thead><tbody>${lignes}</tbody></table>
      <form data-recherche style="display:flex;gap:var(--space-2);flex-wrap:wrap;align-items:flex-end;padding:var(--space-3);">
        <label class="field">Chercher un nom ou une fonction<input class="login__input" name="texte" value="${e(recherche.texte)}" placeholder="ex. ADJOVI, ministre, député…" /></label>
        <label class="field">Pays<select class="login__input" name="pays"><option value="">Tous</option>${pays.map((p) => `<option value="${e(p.code)}" ${recherche.pays === p.code ? "selected" : ""}>${e(p.nom)}</option>`).join("")}</select></label>
        <button class="btn">Chercher</button>
      </form>
      ${resultats === null ? "" : resultats.length === 0 ? vide("Aucune personne trouvée") : `
        <table class="table"><thead><tr><th>Nom</th><th>Fonction</th><th>Source</th><th>Sur la liste</th></tr></thead><tbody>${resultats.map((o) => `
          <tr><td>${e(o.nom)}</td><td>${e(o.fonction)}</td><td>${lien(o.url, o.source)}</td>
          <td>${o.retireLe ? `N'y figure plus depuis le ${e(jour(o.retireLe))}` : `Depuis le ${e(jour(o.premiereVue))}`}</td></tr>`).join("")}</tbody></table>
        ${resultats.length === 200 ? `<p class="fiche__aide">200 premiers résultats : précisez la recherche.</p>` : ""}`}`;
  };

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
        <p style="margin:var(--space-3) 0 0;white-space:pre-line;">${e(c.motif)}</p>
        ${c.trouveSur?.length ? `<div style="margin-top:var(--space-3);"><strong>Trouvé sur les listes officielles</strong><ul style="margin:var(--space-1) 0 0;padding-left:var(--space-5);">${c.trouveSur.map((t) => `
          <li>${e(t.qui === "membre" ? "Membre" : "Bénéficiaire effectif")} « ${e(t.nomClient)} » ↔ « ${e(t.officiel)} », ${e(t.fonction)} :
            ${lien(t.url, t.source)}${t.methode === "ia" ? " (lu par l'IA)" : ""}${t.retireLe ? ` — n'y figure plus depuis le ${e(jour(t.retireLe))}` : ""}</li>`).join("")}</ul></div>` : ""}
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
      ${surface("Listes officielles de PPE (lues chaque jour par le robot)", blocListes(), true)}
      <p class="fiche__aide">Cas détectés par la base : réponse du membre à la question PPE de son dossier, fonction déclarée comparée aux 11 fonctions de la loi 2024-01 (art. 2 pt 41), données déjà connues, ou nom trouvé sur une liste officielle d'un pays surveillé. Chaque cas a aussi une alerte dans la file commune.</p>
      <p class="fiche__aide">Listes officielles : une fois par jour, le robot PPE lit les pages et documents officiels des pays cochés (députés, membres du gouvernement, hautes juridictions…) ; les postes reçoivent la liste à leur connexion. La comparaison avec les membres se fait dans la base : aucune donnée de membre n'est envoyée au robot ni à l'IA. Un nom qui correspond n'est qu'un indice (homonymes) : vérifiez l'identité avant de décider. Une personne qui ne figure plus sur une liste reste connue comme ancienne PPE.</p>`;

    racine.querySelectorAll<HTMLElement>("[data-lien]").forEach((a) => a.addEventListener("click", (ev) => {
      ev.preventDefault();
      void openUrl(a.dataset.lien!);
    }));
    racine.querySelectorAll<HTMLInputElement>("[data-pays]").forEach((c) => c.addEventListener("change", async () => {
      c.disabled = true;
      try {
        const r = await surveillerPays(c.dataset.pays!, c.checked);
        [listes, cas] = await Promise.all([lireListesPpe(), lirePpe()]);
        const nom = listes.find((p) => p.code === c.dataset.pays)?.nom ?? c.dataset.pays;
        dessiner(r.surveille
          ? `${nom} est surveillé.${r.correspondances ? ` ${r.correspondances} nom(s) correspondent déjà à des membres : voir « À examiner ».` : ""} Le robot lira ses sources au prochain passage.`
          : `${nom} n'est plus surveillé. Les cas déjà ouverts restent à traiter.`);
      } catch (x) {
        dessiner("", texteErreur(x));
      }
    }));
    racine.querySelector<HTMLFormElement>("[data-recherche]")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const f = ev.target as HTMLFormElement;
      recherche = {
        texte: (f.elements.namedItem("texte") as HTMLInputElement).value.trim(),
        pays: (f.elements.namedItem("pays") as HTMLSelectElement).value,
      };
      try {
        resultats = await chercherOfficiels(recherche.pays || null, recherche.texte);
        dessiner();
      } catch (x) {
        dessiner("", texteErreur(x));
      }
    });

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
      [cas, listes] = await Promise.all([lirePpe(), lireListesPpe()]);
      dessiner();
    } catch (x) {
      dessiner("", texteErreur(x));
    }
  };
  // Pas d'actualisation automatique : chaque lecture passe par le journal.
  dessiner();
  void charger();
}
