import { openUrl } from "@tauri-apps/plugin-opener";
import { exigerInternet } from "../../mode";
import {
  chercherOfficiels, confirmerIdentite, deciderPpe, lireListesPpe, lirePpe, lireReglagesPpe, reglerOpenSanctions,
  surveillerPays, type CasPpe, type MethodePpe, type OfficielPpe, type PaysPpe, type ReglagesPpe, type SourcePpe,
} from "../../central-api";
import { navigate } from "../../router";
import { bandeau, champ, e, entete, instant, jour, nouvelleRacine, selection, surface, texteErreur, vide } from "./commun";

// Circuit PPE de la base commune (central/ppe.sql). Une PPE n'est jamais
// bloquée : l'agent autorise la relation en établissant l'origine du
// patrimoine et des fonds, ou écarte la qualification avec un motif.
// Réévaluation à 3 ans.
//
// Listes officielles (central/ppe-listes.sql) : la conformité choisit les
// pays surveillés (les huit de l'UEMOA et les institutions régionales
// d'office) ; le robot PPE (robot-ppe/), sans IA externe, lit chaque jour
// leurs pages, documents scannés (OCR) et nominations officielles, la base
// libre Wikidata (PPE et leur famille) et, si elle est activée ici, la base
// ouverte OpenSanctions ; un nom qui
// correspond à un membre ou à un bénéficiaire effectif crée un cas « À
// examiner » (homonymie possible : l'agent tranche).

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

const METHODE: Record<MethodePpe, string> = {
  page: "page lue directement",
  ocr: "document scanné lu par reconnaissance de texte (OCR)",
  nominations: "nominations lues dans les textes officiels (liste cumulative)",
  base_ouverte: "base ouverte OpenSanctions",
  wikidata: "base libre Wikidata (licence CC0, libre d'usage)",
};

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
  let reglages: ReglagesPpe | null = null;
  let recherche = { pays: "", texte: "" };
  let resultats: OfficielPpe[] | null = null;

  const badgeSource = (s: SourcePpe) =>
    `<span class="severity severity--${s.etat === "ok" ? "info" : s.etat === "erreur" ? "elevee" : "moderee"}">${ETAT_SOURCE[s.etat]}</span>`;

  const blocOpenSanctions = () => {
    if (!reglages) return "";
    const o = reglages.opensanctions;
    return `
      <div style="padding:var(--space-3);border-bottom:1px solid var(--color-border, #ddd);">
        <label style="display:flex;gap:var(--space-2);align-items:center;font-weight:600;">
          <input type="checkbox" data-opensanctions ${o.actif ? "checked" : ""} />
          Utiliser aussi la base ouverte OpenSanctions${o.actif ? ` (${o.personnes} personne${o.personnes > 1 ? "s" : ""} des pays surveillés)` : ""}
        </label>
        <p class="fiche__aide" style="margin:var(--space-1) 0 0;">
          PPE du monde entier recensées par ${lien("https://www.opensanctions.org/datasets/peps/", "OpenSanctions")}, avec dates de naissance et autres noms connus.
          Licence CC BY-NC 4.0 : gratuite pour le test ; <strong>avant l'usage réel, la CIF doit prendre une licence</strong>
          (le contrôle des clients est un usage commercial selon OpenSanctions ; ${lien("https://www.opensanctions.org/licensing/", "conditions et tarif réduit")}).
          Décochée, ses données sont effacées de la base.${o.modifiePar ? ` Dernier changement : ${e(o.modifiePar)}, ${e(instant(o.modifieLe))}.` : ""}
        </p>
      </div>`;
  };

  const blocListes = () => {
    if (listes === null) return vide("Chargement…");
    const lignes = listes.map((p) => `
      <tr>
        <td><label style="display:flex;gap:var(--space-2);align-items:center;"><input type="checkbox" data-pays="${e(p.code)}" ${p.surveille ? "checked" : ""} /> ${e(p.nom)}</label></td>
        <td>${p.surveille || p.personnes ? `${p.personnes}${p.anciens ? ` <span class="fiche__aide">(+ ${p.anciens} ancienne${p.anciens > 1 ? "s" : ""})</span>` : ""}` : "—"}</td>
        <td>${p.sources.length ? p.sources.map((s) => `
          <div style="margin-bottom:var(--space-2);">
            ${badgeSource(s)} ${lien(s.url, s.nom)} <span class="fiche__aide">· ${METHODE[s.methode] ?? s.methode}</span><br/>
            <span class="fiche__aide">${s.dernierSucces ? `Dernière lecture réussie : ${e(instant(s.dernierSucces))}` : "Jamais lue avec succès"}${s.message ? ` · ${e(s.message)}` : ""}</span>
          </div>`).join("") : `<span class="fiche__aide">${p.surveille ? "Pas encore lu : le robot lira ce pays à son prochain passage (chaque matin)." : "—"}</span>`}</td>
      </tr>`).join("");
    return `${blocOpenSanctions()}
      <table class="table"><thead><tr><th>Pays ou zone surveillé</th><th>Personnes connues</th><th>Sources</th></tr></thead><tbody>${lignes}</tbody></table>`;
  };

  // Recherche dans les listes officielles, en haut de l'écran. La base
  // tolère les fautes : un nom mal écrit ressort quand même, marqué
  // « nom approchant » ; les correspondances exactes passent en premier.
  const PROXIMITE: Record<string, string> = { approchant: "nom approchant", partiel: "un mot non retrouvé" };
  const blocRecherche = () => {
    const pays = (listes ?? []).filter((p) => p.personnes || p.anciens);
    return `
      <form data-recherche style="display:flex;gap:var(--space-2);flex-wrap:wrap;align-items:flex-end;">
        <label class="field" style="flex:1;min-width:260px;">Nom (même mal écrit) ou fonction<input class="login__input" name="texte" value="${e(recherche.texte)}" placeholder="ex. Faure Gnassingbe, ADJOVI, ministre…" /></label>
        <label class="field">Pays<select class="login__input" name="pays"><option value="">Tous</option>${pays.map((p) => `<option value="${e(p.code)}" ${recherche.pays === p.code ? "selected" : ""}>${e(p.nom)}</option>`).join("")}</select></label>
        <button class="btn btn--primary">Chercher</button>
      </form>
      ${resultats === null ? "" : resultats.length === 0 ? vide("Aucune personne trouvée, même en tolérant des fautes") : `
        <table class="table" style="margin-top:var(--space-3);"><thead><tr><th>Nom</th><th>Fonction</th><th>Source</th><th>Sur la liste</th></tr></thead><tbody>${resultats.map((o) => `
          <tr><td>${e(o.nom)}${o.proximite && PROXIMITE[o.proximite] ? ` <span class="severity severity--moderee">${e(PROXIMITE[o.proximite])}</span>` : ""}${o.alias?.length ? `<br/><span class="fiche__aide">Autres noms : ${e(o.alias.join(", "))}</span>` : ""}${o.naissance ? `<br/><span class="fiche__aide">Naissance : ${e(o.naissance.replaceAll(";", ", "))}</span>` : ""}</td>
          <td>${e(o.fonction)}</td><td>${lien(o.url, o.source)}</td>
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
            ${lien(t.url, t.source)} (${e(METHODE[t.methode] ?? t.methode)})${t.naissance ? ` — naissance selon la source : ${e(t.naissance.replaceAll(";", ", "))}` : ""}${t.retireLe ? ` — n'y figure plus depuis le ${e(jour(t.retireLe))}` : ""}</li>`).join("")}</ul></div>` : ""}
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
    racine.innerHTML = `${entete("Listes de référence", "Personnes politiquement exposées",
      "Une PPE n'est jamais bloquée : autorisez la relation en établissant l'origine du patrimoine et des fonds, ou écartez la qualification. Réévaluation à 3 ans.")}
      ${bandeau(info, erreur)}
      ${listes === null ? "" : surface("Rechercher une personne politiquement exposée", blocRecherche(), true)}
      ${cas === null ? (erreur ? "" : vide("Chargement…")) :
        surface(`À examiner (${aExaminer.length})`, aExaminer.length ? aExaminer.map(carte).join("") : vide("Aucun cas en attente"), true) +
        surface(`Décidés (${decides.length})`, decides.length ? decides.map(carte).join("") : vide("Aucune décision pour l'instant"), true)}
      ${surface("Listes officielles de PPE (lues chaque jour par le robot)", blocListes(), true)}
      <p class="fiche__aide">Cas détectés par la base : réponse du membre à la question PPE de son dossier, fonction déclarée comparée aux 11 fonctions de la loi 2024-01 (art. 2 pt 41), données déjà connues, ou nom trouvé sur une liste officielle d'un pays surveillé. Chaque cas a aussi une alerte dans la file commune.</p>
      <p class="fiche__aide">Listes officielles : une fois par jour, sans IA externe, le robot PPE lit les sources des pays et zones cochés (les huit pays de l'UEMOA et les institutions régionales BCEAO, BOAD, UEMOA d'office) : pages officielles (gouvernements, députés, hautes juridictions, Gouverneur de la BCEAO), documents scannés par reconnaissance de texte (décret de composition du Gouvernement du Bénin), nominations publiées en Conseil des ministres au Bénin, au Sénégal, en Côte d'Ivoire et au Togo (directeurs généraux, secrétaires généraux, ambassadeurs, officiers supérieurs…, et anciens titulaires remplacés), et la base libre Wikidata (licence CC0 : PPE de tous les pays cochés, et membres de leur famille : conjoint, enfants, parents, frères et sœurs). Les fonctions sont classées selon les 11 fonctions de la loi uniforme LBC/FT (loi 2024-01 au Bénin). Les postes reçoivent les listes à leur connexion. La comparaison se fait dans la base, à une faute de frappe près, avec les autres noms connus ; une date de naissance connue des deux côtés écarte un homonyme né une autre année. Aucune donnée de membre n'est envoyée au robot. Un nom qui correspond n'est qu'un indice : vérifiez l'identité avant de décider. Une personne qui ne figure plus sur une liste reste connue comme ancienne PPE.</p>`;

    racine.querySelectorAll<HTMLElement>("[data-lien]").forEach((a) => a.addEventListener("click", (ev) => {
      ev.preventDefault();
      void openUrl(a.dataset.lien!);
    }));
    // Réglages qui agissent tout de suite sur la base commune : sans réseau,
    // grisés (« nécessite Internet »), le reste de l'écran fonctionne.
    racine.querySelectorAll<HTMLInputElement>("[data-pays], [data-opensanctions]").forEach(exigerInternet);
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
    racine.querySelector<HTMLInputElement>("[data-opensanctions]")?.addEventListener("change", async (ev) => {
      const c = ev.target as HTMLInputElement;
      c.disabled = true;
      try {
        const r = await reglerOpenSanctions(c.checked);
        [reglages, listes, cas] = await Promise.all([lireReglagesPpe(), lireListesPpe(), lirePpe()]);
        resultats = null;
        dessiner(r.actif
          ? "OpenSanctions est activée : le robot la lira au prochain passage pour les pays surveillés. Licence à prendre avant l'usage réel."
          : `OpenSanctions est désactivée : ${r.effaces} personne(s) effacée(s) de la base. Les cas déjà ouverts restent à traiter.`);
      } catch (x) {
        dessiner("", texteErreur(x));
      }
    });
    racine.querySelector<HTMLFormElement>("[data-recherche]")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const f = ev.target as HTMLFormElement;
      recherche = {
        texte: (f.elements.namedItem("texte") as HTMLInputElement).value.trim(),
        pays: (f.elements.namedItem("pays") as HTMLSelectElement).value,
      };
      // Barre de progression pendant la recherche (plus de 5 000 personnes).
      const zone = racine.querySelector<HTMLElement>("[data-recherche]");
      zone?.querySelectorAll<HTMLButtonElement | HTMLInputElement | HTMLSelectElement>("button, input, select").forEach((c) => (c.disabled = true));
      zone?.insertAdjacentHTML("afterend", `<div id="progression-ppe"><div class="barre-progression"></div><div class="barre-progression__texte">Recherche dans les listes officielles, y compris les noms mal écrits…</div></div>`);
      try {
        resultats = await chercherOfficiels(recherche.pays || null, recherche.texte);
        dessiner();
      } catch (x) {
        resultats = null;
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
      [cas, listes, reglages] = await Promise.all([lirePpe(), lireListesPpe(), lireReglagesPpe()]);
      dessiner();
    } catch (x) {
      dessiner("", texteErreur(x));
    }
  };
  // Pas d'actualisation automatique : chaque lecture passe par le journal.
  dessiner();
  void charger();
}
