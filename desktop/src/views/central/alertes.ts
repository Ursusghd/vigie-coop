import {
  agir, confirmerIdentite, DISPOSITIONS, lireAlertes, lireClient, lireDossiers, lireReseau, ouvrirAlerte, synchroniser,
  type AlerteCentrale, type FicheClient, type ReseauDetecte,
} from "../../central-api";
import { sessionActive } from "../../auth";
import { severityBadge } from "../../components/severity";
import { navigate } from "../../router";
import { alerteCourante, selectionnerAlerte } from "../../selection";
import { blocsClient } from "./clients";
import { actualiser, bandeau, champ, e, entete, instant, montant, nouvelleRacine, surface, texteErreur, vide } from "./commun";
import { preparerInstruction } from "./instruction";
import { blocReseau, brancherGraphe, porteSurUnReseau } from "./reseau";
import { FAMILLES, familleDe, pastilleFamille } from "../../familles";

// File d'alertes de la base centrale : la même que sur les téléphones.

const RANG = { critique: 0, elevee: 1, moderee: 2 };

// Étape de traitement d'une alerte, d'après les dispositions déjà prises :
// une alerte instruite quitte la file « À instruire ».
//   - à instruire : aucune disposition ;
//   - en cours : prise en charge, escalade, complément demandé, instruction
//     consignée, sans mesure à effet réel ;
//   - traitée : au moins une mesure à effet réel (surveillance renforcée,
//     suspension, gel des avoirs).
type Etape = "a_instruire" | "en_cours" | "traitee";
const EFFET_REEL = new Set(DISPOSITIONS.filter((d) => d.effetReel).map((d) => d.code));
export function etapeAlerte(a: AlerteCentrale): Etape {
  const actions = a.vigie_actions ?? [];
  if (actions.some((x) => EFFET_REEL.has(x.code))) return "traitee";
  if (actions.length || a.prise_en_charge_nom) return "en_cours";
  return "a_instruire";
}
const ETAPES: { id: Etape; libelle: string; vide: string }[] = [
  { id: "a_instruire", libelle: "À instruire", vide: "Aucune alerte à instruire" },
  { id: "en_cours", libelle: "Traitement en cours", vide: "Aucune alerte en cours de traitement" },
  { id: "traitee", libelle: "Traitées", vide: "Aucune alerte traitée" },
];
const SOURCE = { base: "Système central", moteur: "Moteur de détection" };

function trier(alertes: AlerteCentrale[]): AlerteCentrale[] {
  return [...alertes].sort(
    (a, b) =>
      Number(!!a.prise_en_charge_nom) - Number(!!b.prise_en_charge_nom) ||
      // Les nouvelles (pas encore lues) en tête, comme des messages.
      Number(!!a.lue_par_nom) - Number(!!b.lue_par_nom) ||
      RANG[a.gravite] - RANG[b.gravite] ||
      (a.echeance ? Date.parse(a.echeance) : Infinity) - (b.echeance ? Date.parse(b.echeance) : Infinity) ||
      b.recue_le.localeCompare(a.recue_le),
  );
}

function ligne(a: AlerteCentrale): string {
  return `
    <article class="queue-row queue-row--${a.gravite}${a.lue_par_nom ? "" : " is-unread"}" data-ouvrir="${e(a.reference)}">
      <div class="queue-row__priority">${severityBadge(a.gravite)}</div>
      <div class="queue-row__body">
        <div class="queue-row__top"><strong>${e(a.client)}</strong>${pastilleFamille(familleDe(a.categorie))}<span>${e(a.categorie)}</span></div>
        <p>${e(a.motifs[0])}</p>
        <div class="queue-row__meta">
          <span>${e(a.reference)}</span>
          <span>${SOURCE[a.source as "base" | "moteur"] ?? "Moteur de détection"}</span>
          <span>${a.prise_en_charge_nom ? `Prise en charge par ${e(a.prise_en_charge_nom)}` : "Non prise en charge"}</span>
          <span>${a.lue_par_nom ? `Lue par ${e(a.lue_par_nom)}` : "Non lue"}</span>
        </div>
      </div>
      <div class="queue-row__deadline"><strong>${a.montant ? montant(a.montant) : ""}</strong><span>Reçue le ${instant(a.recue_le)}</span>${a.echeance ? `<span>Échéance · ${instant(a.echeance)}</span>` : ""}</div>
      <button class="btn btn--sm">${etapeAlerte(a) === "a_instruire" ? "Instruire" : "Consulter"}</button>
    </article>`;
}

function brancherLignes(racine: HTMLElement) {
  racine.querySelectorAll<HTMLElement>("[data-ouvrir]").forEach((l) =>
    l.addEventListener("click", () => {
      selectionnerAlerte(l.dataset.ouvrir!);
      navigate("/alerte");
    }),
  );
}

// Une analyse par session suffit à l'ouverture ; ensuite, sur demande. La
// session est identifiée par l'objet renvoyé à la connexion.
let analysePour = "";
export function oublierAnalyse() {
  analysePour = "";
}

export function renderAlertesCentrales(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  let alertes: AlerteCentrale[] | null = null;
  let info = "";
  let erreur = "";
  let analyse = false;
  let filtre = "toutes";
  let famille = "toutes";
  let etape: Etape = "a_instruire";

  const charger = async (fond = false) => {
    try {
      const recues = await lireAlertes(fond);
      if (fond && !erreur && JSON.stringify(recues) === JSON.stringify(alertes)) return;
      alertes = recues;
      erreur = "";
    } catch (x) {
      if (fond && /verrouillée/i.test(texteErreur(x))) return;
      erreur = texteErreur(x);
    }
    dessiner();
  };

  const analyser = async () => {
    if (analyse) return;
    analyse = true;
    info = "Analyse des opérations en cours…";
    dessiner();
    try {
      const b = await synchroniser();
      info = `${b.operations.toLocaleString("fr-FR")} opérations analysées sur ${b.clients} comptes : ${b.nouvelles} nouvelle${b.nouvelles > 1 ? "s" : ""} alerte${b.nouvelles > 1 ? "s" : ""}, ${b.alertes} compte${b.alertes > 1 ? "s" : ""} signalé${b.alertes > 1 ? "s" : ""} au total${b.reseaux ? `, dont ${b.reseaux} réseau${b.reseaux > 1 ? "x" : ""} de comptes` : ""}.`;
      erreur = "";
    } catch (x) {
      info = "";
      erreur = `Analyse impossible : ${texteErreur(x)}`;
    }
    analyse = false;
    const conserver = erreur;
    await charger();
    if (conserver) {
      erreur = conserver;
      dessiner();
    }
  };

  function dessiner() {
    if (!racine.isConnected) return;
    const tout = trier(alertes ?? []);
    const toutes = tout.filter((a) => etapeAlerte(a) === etape);
    const visibles = toutes.filter(
      (a) =>
        (filtre === "toutes" || (filtre === "critique" ? a.gravite === "critique" : a.source === filtre)) &&
        (famille === "toutes" || familleDe(a.categorie) === famille),
    );
    const ongletEtape = (o: (typeof ETAPES)[number]) => {
      const n = tout.filter((a) => etapeAlerte(a) === o.id).length;
      return `<button class="filter${etape === o.id ? " is-active" : ""}" data-etape="${o.id}">${o.libelle} <span class="filter__compte">${n}</span></button>`;
    };
    const bouton = (id: string, libelle: string) => `<button class="filter${filtre === id ? " is-active" : ""}" data-filtre="${id}">${libelle}</button>`;
    const parFamille = (id: string) => toutes.filter((a) => familleDe(a.categorie) === id).length;
    const boutonFamille = (id: string, libelle: string, n: number, aide = "") =>
      `<button class="filter${famille === id ? " is-active" : ""}" data-famille="${id}" title="${e(aide)}">${libelle} <span class="filter__compte">${n}</span></button>`;
    racine.innerHTML = `
      ${entete("Données partagées", "File des alertes", "Chaque disposition prise ici est visible des autres agents, et inversement.",
        `<button class="btn btn--primary" id="analyser" ${analyse ? "disabled" : ""}>${analyse ? "Analyse en cours…" : "Analyser les opérations"}</button>`)}
      ${bandeau(info, erreur)}
      <div class="queue-toolbar"><div class="filters filters--etapes" aria-label="Étape de traitement">
        ${ETAPES.map(ongletEtape).join("")}
      </div></div>
      <div class="queue-toolbar"><div class="filters">
        ${bouton("toutes", "Toutes")}${bouton("critique", "Critiques")}${bouton("moteur", "Moteur")}${bouton("base", "Système central")}
      </div></div>
      <div class="queue-toolbar"><div class="filters filters--familles" aria-label="Familles d'alertes">
        ${boutonFamille("toutes", "Toutes les familles", toutes.length)}${FAMILLES.filter((f) => parFamille(f.id)).map((f) => boutonFamille(f.id, f.libelle, parFamille(f.id), f.aide)).join("")}
      </div></div>
      <div class="queue-head"><span>${visibles.length} alerte${visibles.length > 1 ? "s" : ""}</span><span>Actualisation automatique toutes les 20 secondes</span></div>
      <div class="alert-queue">${alertes === null ? vide(erreur ? "Alertes indisponibles" : "Chargement…") : visibles.length ? visibles.map(ligne).join("") : vide(toutes.length ? "Aucune alerte dans cette vue" : ETAPES.find((o) => o.id === etape)!.vide)}</div>`;
    racine.querySelector("#analyser")!.addEventListener("click", () => void analyser());
    racine.querySelectorAll<HTMLElement>("[data-filtre]").forEach((b) =>
      b.addEventListener("click", () => {
        filtre = b.dataset.filtre!;
        dessiner();
      }),
    );
    racine.querySelectorAll<HTMLElement>("[data-etape]").forEach((b) =>
      b.addEventListener("click", () => {
        etape = b.dataset.etape as Etape;
        famille = "toutes";
        dessiner();
      }),
    );
    racine.querySelectorAll<HTMLElement>("[data-famille]").forEach((b) =>
      b.addEventListener("click", () => {
        famille = b.dataset.famille!;
        dessiner();
      }),
    );
    brancherLignes(racine);
  }

  dessiner();
  const identifiant = sessionActive()?.identifiant ?? "";
  if (analysePour !== identifiant) {
    analysePour = identifiant;
    void charger().then(analyser);
  } else {
    void charger();
  }
  actualiser(racine, () => void charger(true));
}

// --- Tableau de bord ------------------------------------------------------------

export function renderAccueilCentral(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  let lecture = false;
  const dessiner = async (fond = false) => {
    if (lecture || !racine.isConnected) return;
    lecture = true;
    let corps: string;
    try {
      const [alertes, dossiers] = await Promise.all([lireAlertes(fond), lireDossiers(fond)]);
      const attente = alertes.filter((a) => etapeAlerte(a) === "a_instruire");
      const tuile = (libelle: string, valeur: number, detail: string, route: string, urgent = false) => `
        <button class="metric-panel${urgent ? " metric-panel--urgent" : ""}" data-route="${route}">
          <span class="metric-panel__label">${libelle}</span><strong>${valeur}</strong><small>${detail}</small></button>`;
      corps = `
        <div class="compliance-metrics">
          ${tuile("Alertes à instruire", attente.length, `${attente.filter((a) => a.gravite === "critique").length} critiques`, "/alertes", true)}
          ${tuile("Alertes non lues", alertes.filter((a) => !a.lue_par_nom).length, `sur ${alertes.length} au total`, "/alertes")}
          ${tuile("Dossiers à valider", dossiers.filter((d) => d.statut === "transmis").length, "transmis par les front officers", "/validation")}
          ${tuile("Dispositions prises", alertes.reduce((n, a) => n + a.vigie_actions.length, 0), "tous agents confondus", "/alertes")}
        </div>
        <div class="queue-head"><span>Prioritaires</span></div>
        <div class="alert-queue">${attente.length ? trier(attente).slice(0, 5).map(ligne).join("") : vide("Aucune alerte à instruire")}</div>`;
    } catch (x) {
      corps = bandeau("", texteErreur(x));
    } finally {
      lecture = false;
    }
    if (!racine.isConnected) return;
    const date = new Date().toLocaleDateString("fr-FR", { day: "numeric", month: "long", year: "numeric" });
    racine.innerHTML = entete(`Poste conformité · ${date}`, `Bonjour, ${sessionActive()?.nom ?? ""}`, "Actualisation toutes les 20 secondes.",
      '<button class="btn" id="actualiser">Actualiser</button>') + corps;
    racine.querySelector("#actualiser")!.addEventListener("click", () => void dessiner());
    racine.querySelectorAll<HTMLElement>("[data-route]").forEach((b) => b.addEventListener("click", () => navigate(b.dataset.route!)));
    brancherLignes(racine);
  };
  racine.innerHTML = vide("Chargement…");
  void dessiner();
  actualiser(racine, () => void dessiner(true));
}

// --- Instruction d'une alerte ------------------------------------------------------

export function renderAlerteCentrale(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  const reference = alerteCourante();
  let alerte: AlerteCentrale | undefined;
  let client: FicheClient | null = null;
  let reseau: ReseauDetecte | null | undefined;
  let info = "";
  let erreur = "";

  const charger = async () => {
    alerte = (await lireAlertes()).find((a) => a.reference === reference);
  };

  function dessiner() {
    if (!racine.isConnected) return;
    if (!alerte) {
      racine.innerHTML = bandeau("", erreur) + vide("Alerte introuvable") + `<button class="btn" id="retour">Revenir aux alertes</button>`;
      racine.querySelector("#retour")!.addEventListener("click", () => navigate("/alertes"));
      return;
    }
    const a = alerte;
    const prises = new Set(a.vigie_actions.map((x) => x.code));
    racine.innerHTML = `
      ${entete(`${a.reference} · ${a.categorie}`, a.client, `Reçue le ${instant(a.recue_le)} · ${SOURCE[a.source as "base" | "moteur"] ?? "Moteur de détection"}`,
        `${severityBadge(a.gravite)} <button class="btn" id="retour">← File des alertes</button> <button class="btn btn--primary" id="fiche" ${client ? "" : "disabled"}>Fiche d'analyse</button>`)}
      ${bandeau(info, erreur)}
      ${surface("Pourquoi cette alerte", `
        <ol style="margin:0;padding-left:1.2em;display:grid;gap:var(--space-2);">${a.motifs.map((m) => `<li>${e(m)}</li>`).join("")}</ol>
        <div class="screening-note" style="margin-top:var(--space-3);">${e(a.fondement)}</div>
        <div class="field-grid" style="margin-top:var(--space-4);">
          ${champ(porteSurUnReseau(a) ? "Fonds concernés" : "Montant le plus élevé", a.montant ? montant(a.montant) : "")}${champ("Comptes", a.comptes)}
          ${champ("Première lecture", a.lue_par_nom ? `${a.lue_par_nom}, ${instant(a.lue_le)}` : "")}${champ("Prise en charge", a.prise_en_charge_nom)}
        </div>`)}
      ${porteSurUnReseau(a) ? blocReseau(reseau) : ""}
      ${surface("Dispositions", `
        ${a.vigie_actions.length
          ? `<table class="table"><thead><tr><th>Disposition</th><th>Motif</th><th>Agent</th><th>Date</th></tr></thead><tbody>${[...a.vigie_actions]
              .sort((x, y) => x.horodatage.localeCompare(y.horodatage))
              .map((x) => `<tr><td>${e(x.libelle)}</td><td>${e(x.motif)}</td><td>${e(x.auteur_nom)}</td><td>${instant(x.horodatage)}</td></tr>`).join("")}</tbody></table>`
          : `<p>Aucune disposition prise.</p>`}
        <form id="disposition" style="display:grid;gap:var(--space-3);margin-top:var(--space-4);max-width:520px;">
          <label class="decision-field">Disposition
            <select class="select-control" id="code">${DISPOSITIONS.map((d) => `<option value="${d.code}" ${prises.has(d.code) ? "disabled" : ""}>${e(d.libelle)}${prises.has(d.code) ? " (déjà prise)" : d.effetReel ? " · mot de passe demandé" : ""}</option>`).join("")}</select></label>
          <label class="decision-field">Motif<textarea id="motif" rows="2" placeholder="Ce qui justifie cette disposition"></textarea></label>
          <label class="decision-field" id="zone-mdp" hidden>Votre mot de passe<input class="login__input" id="mdp" type="password" autocomplete="current-password" /></label>
          <div><button class="btn btn--primary" type="submit">Enregistrer la disposition</button></div>
        </form>`)}
      ${client ? blocsClient(client) : surface("Client", a.company_id ? "Chargement de la fiche…" : "Aucun client rattaché dans la base.")}`;

    if (reseau) brancherGraphe(racine, reseau);
    racine.querySelector("#retour")!.addEventListener("click", () => navigate("/alertes"));
    racine.querySelector("#fiche")!.addEventListener("click", () => {
      try {
        preparerInstruction(a, client!);
        navigate("/fiche-analyse");
      } catch (x) {
        erreur = texteErreur(x);
        dessiner();
      }
    });
    const code = racine.querySelector<HTMLSelectElement>("#code")!;
    code.value = DISPOSITIONS.find((d) => !prises.has(d.code))?.code ?? "";
    const effet = () => DISPOSITIONS.find((d) => d.code === code.value)?.effetReel === true;
    const zone = racine.querySelector<HTMLElement>("#zone-mdp")!;
    const majZone = () => (zone.hidden = !effet());
    code.addEventListener("change", majZone);
    majZone();
    racine.querySelector("#disposition")!.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const d = DISPOSITIONS.find((x) => x.code === code.value);
      const motif = racine.querySelector<HTMLTextAreaElement>("#motif")!.value.trim();
      const bouton = racine.querySelector<HTMLButtonElement>("#disposition button")!;
      if (bouton.disabled) return;
      bouton.disabled = true;
      info = "";
      try {
        if (!d) throw new Error("Toutes les dispositions ont déjà été prises.");
        if (!motif) throw new Error("Indiquez le motif de la disposition.");
        if (d.effetReel && !(await confirmerIdentite(racine.querySelector<HTMLInputElement>("#mdp")!.value))) {
          throw new Error("Mot de passe incorrect.");
        }
        await agir(a.id, d.code, d.libelle, motif);
        info = `« ${d.libelle} » enregistrée à votre nom, visible des autres agents.`;
        try {
          await charger();
        } catch (lecture) {
          racine.innerHTML = bandeau(info, "Relecture impossible. Ne renvoyez pas la disposition. " + texteErreur(lecture))
            + '<button class="btn" id="file">Revenir aux alertes</button>';
          racine.querySelector("#file")!.addEventListener("click", () => navigate("/alertes"));
          return;
        }
        erreur = "";
        dessiner();
      } catch (x) {
        // La saisie reste à l'écran : seul le message change.
        erreur = texteErreur(x);
        racine.querySelectorAll(".form-error").forEach((n) => n.remove());
        racine.querySelector("#disposition")?.insertAdjacentHTML("beforebegin", bandeau("", erreur));
        bouton.disabled = false;
      }
    });
  }

  racine.innerHTML = vide("Chargement…");
  void (async () => {
    try {
      await charger();
      if (!alerte || !racine.isConnected) return dessiner();
      // L'ouverture vaut accusé de lecture (art. 19) et est journalisée.
      await ouvrirAlerte(alerte.id);
      await charger();
      dessiner();
      if (alerte?.company_id) client = await lireClient(alerte.company_id);
      if (alerte && porteSurUnReseau(alerte)) {
        dessiner();
        reseau = await lireReseau(alerte.comptes);
      }
    } catch (x) {
      erreur = texteErreur(x);
    }
    dessiner();
  })();
}
