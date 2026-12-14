import { motDePasseConforme, REGLE_MOT_DE_PASSE } from "../../auth";
import { exigerInternet } from "../../mode";
import { invoke } from "@tauri-apps/api/core";
import {
  changerAgence, confirmerIdentite, creerCompte, exporterRapportActivite, lireAgences, lireComptes, lireRapportActivite, nouveauMotDePasse,
  reactiverCompte, reinitialiserDoubleAuth, supprimerCompte, suspendreCompte,
  type CompteCentral, type RapportActiviteCentral,
} from "../../central-api";
import { FAMILLES } from "../../familles";
import { LIBELLES } from "../conformite/journal";
import { bandeau, e, entete, instant, jour, nouvelleRacine, surface, texteErreur, vide } from "./commun";

// Écrans du superadmin, branchés sur la base centrale :
//   - Comptes : créer, suspendre (par exemple le temps d'une enquête),
//     réactiver, supprimer, redonner un mot de passe ou un nouveau QR code ;
//   - Rapport d'activité : ce que chaque agence a fait sur une période, en
//     chiffres, exportable en PDF.
// Le serveur revérifie le rôle à chaque appel et inscrit l'acte au journal.
// Le superadmin ne voit jamais le nom d'un client ni le contenu d'une alerte.

const ROLES: Record<CompteCentral["role"], string> = { front: "Front officer", conformite: "Conformité", superadmin: "Superadmin" };
const STATUTS: Record<CompteCentral["statut"], string> = { actif: "Actif", suspendu: "Suspendu", supprime: "Supprimé" };
const APPAREILS = { poste: "poste", telephone: "téléphone" };

type Action = "creer" | "agence" | "suspendre" | "reactiver" | "supprimer" | "mot_de_passe" | "double_auth";

const TITRES: Record<Action, string> = {
  creer: "Nouveau compte",
  agence: "Changer d'agence",
  suspendre: "Suspendre le compte",
  reactiver: "Réactiver le compte",
  supprimer: "Supprimer le compte",
  mot_de_passe: "Donner un nouveau mot de passe",
  double_auth: "Réinitialiser la double authentification",
};

const EXPLICATIONS: Record<Action, string> = {
  creer: "Choisissez l'agence du compte : un agent de conformité ne traitera que les dossiers des front officers de cette agence. La personne se connectera avec cet identifiant et ce mot de passe, puis enregistrera son code à 6 chiffres (QR code) à sa première connexion. Remettez-lui le mot de passe en main propre.",
  agence: "Un agent ne traite que les dossiers de son agence : à changer lors d'une mutation. Les alertes restent visibles par toute la conformité.",
  suspendre: "La personne est déconnectée tout de suite, sur le poste comme sur le téléphone, et ne peut plus se connecter jusqu'à ce que vous réactiviez le compte. Rien n'est effacé. Exemple : le temps d'une enquête interne.",
  reactiver: "La personne pourra de nouveau se connecter, avec son mot de passe et son code habituels.",
  supprimer: "Définitif : la personne ne pourra plus jamais se connecter avec ce compte. Son nom reste dans le journal et sur les dispositions qu'elle a prises (conservation obligatoire). L'identifiant ne pourra pas être réutilisé.",
  mot_de_passe: "Pour un mot de passe oublié. Les sessions ouvertes sont fermées. Remettez le nouveau mot de passe en main propre.",
  double_auth: "Pour un téléphone perdu ou changé. Les sessions ouvertes sont fermées ; à sa prochaine connexion, la personne scannera un nouveau QR code.",
};

// --- Comptes ----------------------------------------------------------------------

export function renderComptes(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  let comptes: CompteCentral[] | null = null;
  let agences: string[] = [];
  let filtre: "tous" | CompteCentral["statut"] = "tous";
  let action: { type: Action; compte: CompteCentral | null } | null = null;
  let info = "";
  let erreur = "";

  const charger = async () => {
    try {
      comptes = await lireComptes();
      agences = await lireAgences().catch(() => agences);
      erreur = "";
    } catch (x) {
      erreur = texteErreur(x);
    }
    dessiner();
  };

  function ligne(c: CompteCentral): string {
    const bouton = (type: Action, libelle: string, danger = false) =>
      `<button class="btn btn--sm${danger ? " btn--danger" : ""}" data-action="${type}" data-compte="${e(c.identifiant)}">${libelle}</button>`;
    const actions = c.soi
      ? "<small>Votre compte</small>"
      : c.statut === "supprime"
        ? ""
        : [
            c.statut === "actif" ? bouton("suspendre", "Suspendre") : bouton("reactiver", "Réactiver"),
            bouton("agence", "Agence"),
            bouton("mot_de_passe", "Mot de passe"),
            bouton("double_auth", "Code 6 chiffres"),
            bouton("supprimer", "Supprimer", true),
          ].join(" ");
    const statut = `<strong>${STATUTS[c.statut]}</strong>${
      c.statut !== "actif" && c.motif
        ? `<small>${e(c.motif)}${c.statutLe ? ` · ${instant(c.statutLe)}` : ""}${c.statutPar ? ` · par ${e(c.statutPar)}` : ""}${c.suspenduJusqu ? ` · prévue jusqu'au ${jour(c.suspenduJusqu)}` : ""}</small>`
        : ""
    }`;
    const connecte = c.sessions.length
      ? c.sessions.map((s) => `${APPAREILS[s.appareil]} depuis ${instant(s.depuis)}`).join("<br>")
      : "—";
    return `<tr${c.statut === "actif" ? "" : ' class="is-flagged"'}>
      <td><strong>${e(c.nom)}</strong><small>${e(c.identifiant)}</small></td>
      <td>${ROLES[c.role]}</td><td>${e(c.agence)}</td><td>${statut}</td>
      <td>${c.secondFacteur ? "Enregistré" : "À enregistrer"}</td>
      <td>${connecte}</td><td>${instant(c.derniereConnexion)}</td>
      <td style="white-space:nowrap;">${actions}</td></tr>`;
  }

  function formulaire(): string {
    if (!action) return "";
    const { type, compte } = action;
    // Agences de la table `branches` (base centrale, vigie_sa_agences).
    const choixAgence = (actuelle: string | null) => `<label class="decision-field">Agence<select class="select-control" id="f-agence">
          <option value="">Choisir l'agence…</option>
          ${agences.map((a) => `<option value="${e(a)}" ${a === actuelle ? "selected" : ""}>${e(a)}</option>`).join("")}</select></label>`;
    const champTexte = (id: string, libelle: string, attributs = "") =>
      `<label class="decision-field">${libelle}<input class="login__input" id="${id}" ${attributs} /></label>`;
    let champs = "";
    if (type === "creer") {
      champs = `
        ${champTexte("f-identifiant", "Identifiant (ex. : prenom.nom)", 'autocomplete="off" autocapitalize="none"')}
        ${champTexte("f-nom", "Nom affiché (ex. : HOUNKPÈ Rose)")}
        <label class="decision-field">Rôle<select class="select-control" id="f-role">
          <option value="front">Front officer</option><option value="conformite">Agent de conformité</option><option value="superadmin">Superadmin</option></select></label>
        ${choixAgence(null)}
        ${champTexte("f-mdp-nouveau", "Mot de passe provisoire (8 caractères au moins : majuscule, minuscule, chiffre, caractère spécial)", 'type="text" autocomplete="off"')}`;
    } else if (type === "agence") {
      champs = choixAgence(compte?.agence ?? null);
    } else if (type === "mot_de_passe") {
      champs = champTexte("f-mdp-nouveau", "Nouveau mot de passe (8 caractères au moins : majuscule, minuscule, chiffre, caractère spécial)", 'type="text" autocomplete="off"');
    } else if (type !== "double_auth") {
      champs = `<label class="decision-field">Motif (inscrit au journal)<textarea id="f-motif" rows="2"></textarea></label>`;
      if (type === "suspendre") champs += champTexte("f-jusqu", "Fin prévue (facultatif, simple rappel)", 'type="date"');
      if (type === "supprimer") champs += champTexte("f-confirmation", `Pour confirmer, tapez l'identifiant « ${e(compte?.identifiant)} »`, 'autocomplete="off"');
    }
    return surface(`${TITRES[type]}${compte ? ` · ${compte.nom}` : ""}`, `
      <p class="fiche__aide" style="margin-top:0;">${EXPLICATIONS[type]}</p>
      <form id="form-action" style="display:grid;gap:var(--space-3);max-width:520px;">
        ${champs}
        <label class="decision-field">Votre mot de passe (confirmation)<input class="login__input" id="f-mdp" type="password" autocomplete="current-password" /></label>
        <div style="display:flex;gap:var(--space-2);">
          <button class="btn btn--primary${type === "supprimer" ? " btn--danger" : ""}" type="submit">${TITRES[type]}</button>
          <button class="btn" type="button" id="annuler">Annuler</button>
        </div>
      </form>`);
  }

  async function executer(type: Action, compte: CompteCentral | null) {
    const val = (id: string) => racine.querySelector<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(`#${id}`)?.value.trim() ?? "";
    if (!(await confirmerIdentite(val("f-mdp")))) throw new Error("Votre mot de passe est incorrect.");
    const id = compte?.identifiant ?? "";
    switch (type) {
      case "agence":
        if (!val("f-agence")) throw new Error("Choisissez l'agence.");
        await changerAgence(id, val("f-agence"));
        return `${compte!.nom} est maintenant rattaché(e) à l'agence ${val("f-agence")}.`;
      case "creer":
        if (!val("f-agence") && val("f-role") !== "superadmin") throw new Error("Choisissez l'agence du compte.");
        if (!motDePasseConforme(val("f-mdp-nouveau"))) throw new Error(REGLE_MOT_DE_PASSE);
        await creerCompte(val("f-identifiant"), val("f-nom"), val("f-role"), val("f-agence"), val("f-mdp-nouveau"));
        return `Compte « ${val("f-identifiant").toLowerCase()} » créé. Remettez le mot de passe en main propre.`;
      case "suspendre":
        await suspendreCompte(id, val("f-motif"), val("f-jusqu") || null);
        return `Compte de ${compte!.nom} suspendu : ses sessions sont fermées.`;
      case "reactiver":
        await reactiverCompte(id, val("f-motif"));
        return `Compte de ${compte!.nom} réactivé.`;
      case "supprimer":
        if (val("f-confirmation").toLowerCase() !== id) throw new Error("L'identifiant tapé ne correspond pas.");
        await supprimerCompte(id, val("f-motif"));
        return `Compte de ${compte!.nom} supprimé.`;
      case "mot_de_passe":
        if (!motDePasseConforme(val("f-mdp-nouveau"))) throw new Error(REGLE_MOT_DE_PASSE);
        await nouveauMotDePasse(id, val("f-mdp-nouveau"));
        return `Nouveau mot de passe enregistré pour ${compte!.nom}.`;
      case "double_auth":
        await reinitialiserDoubleAuth(id);
        return `${compte!.nom} scannera un nouveau QR code à sa prochaine connexion.`;
    }
  }

  function dessiner() {
    if (!racine.isConnected) return;
    const liste = (comptes ?? []).filter((c) => filtre === "tous" || c.statut === filtre);
    const nombre = (s: CompteCentral["statut"]) => (comptes ?? []).filter((c) => c.statut === s).length;
    const bouton = (id: typeof filtre, libelle: string, n: number) =>
      `<button class="filter${filtre === id ? " is-active" : ""}" data-filtre="${id}">${libelle}<span class="filter__compte">${n}</span></button>`;
    racine.innerHTML = `
      ${entete("Superadmin · données partagées", "Comptes", "Les comptes des agents, sur le poste comme sur le téléphone. Chaque acte est inscrit au journal.",
        `<button class="btn btn--primary" id="nouveau">Nouveau compte</button>`)}
      ${bandeau(info, erreur)}
      ${formulaire()}
      <div class="queue-toolbar"><div class="filters">
        ${bouton("tous", "Tous", comptes?.length ?? 0)}${bouton("actif", "Actifs", nombre("actif"))}${bouton("suspendu", "Suspendus", nombre("suspendu"))}${bouton("supprime", "Supprimés", nombre("supprime"))}
      </div></div>
      ${comptes === null
        ? vide(erreur ? "Comptes indisponibles" : "Chargement…")
        : surface(`${liste.length} compte${liste.length > 1 ? "s" : ""}`, `<table class="table">
            <thead><tr><th>Personne</th><th>Rôle</th><th>Agence</th><th>Statut</th><th>Code 6 chiffres</th><th>Connecté sur</th><th>Dernière connexion</th><th></th></tr></thead>
            <tbody>${liste.map(ligne).join("")}</tbody></table>
            <p class="fiche__aide">Un compte ne peut être ouvert que sur un poste et un téléphone à la fois : une nouvelle connexion ferme la précédente du même type.</p>`, true)}`;

    racine.querySelector("#nouveau")!.addEventListener("click", () => {
      action = { type: "creer", compte: null };
      info = "";
      dessiner();
    });
    racine.querySelectorAll<HTMLElement>("[data-filtre]").forEach((b) =>
      b.addEventListener("click", () => {
        filtre = b.dataset.filtre as typeof filtre;
        dessiner();
      }),
    );
    // Gestion des comptes : seulement avec la base centrale joignable.
    racine.querySelectorAll<HTMLButtonElement>("[data-action], #nouveau").forEach(exigerInternet);
    racine.querySelectorAll<HTMLElement>("[data-action]").forEach((b) =>
      b.addEventListener("click", () => {
        action = { type: b.dataset.action as Action, compte: comptes!.find((c) => c.identifiant === b.dataset.compte) ?? null };
        info = "";
        erreur = "";
        dessiner();
        racine.querySelector<HTMLElement>("#form-action input, #form-action textarea")?.focus();
      }),
    );
    racine.querySelector("#annuler")?.addEventListener("click", () => {
      action = null;
      dessiner();
    });
    racine.querySelector<HTMLFormElement>("#form-action")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const envoi = racine.querySelector<HTMLButtonElement>("#form-action button[type=submit]")!;
      envoi.disabled = true;
      try {
        info = (await executer(action!.type, action!.compte)) ?? "";
        erreur = "";
        action = null;
        await charger();
      } catch (x) {
        // La saisie reste à l'écran : seul le message change.
        racine.querySelectorAll(".form-error").forEach((n) => n.remove());
        racine.querySelector("#form-action")!.insertAdjacentHTML("beforebegin", bandeau("", texteErreur(x)));
        envoi.disabled = false;
      }
    });
  }

  racine.innerHTML = vide("Chargement…");
  void charger();
}

// --- Rapport d'activité -------------------------------------------------------------

const aujourdhui = () => new Date().toISOString().slice(0, 10);
const ilYa = (jours: number) => new Date(Date.now() - jours * 86_400_000).toISOString().slice(0, 10);
const FAMILLE = Object.fromEntries(FAMILLES.map((f) => [f.id, f.libelle]));
const GRAVITE: Record<string, string> = { critique: "Critique", elevee: "Élevée", moderee: "Modérée" };
const DOSSIER: Record<string, string> = { a_completer: "À compléter", transmis: "Transmis", valide: "Validés", renvoye: "Renvoyés" };

/** Le rapport, section par section : sert à l'écran et au PDF. */
function sections(r: RapportActiviteCentral): { titre: string; colonnes?: string[]; lignes: string[][] }[] {
  const comptes = Object.entries(r.comptes).map(([cle, n]) => {
    const [role, statut] = cle.split(":");
    return [ROLES[role as CompteCentral["role"]] ?? role, STATUTS[statut as CompteCentral["statut"]] ?? statut, String(n)];
  });
  return [
    {
      titre: "Activité par agence",
      colonnes: ["Agence", "Personnes", "Actes", "Connexions", "Alertes consultées", "Dispositions", "Dossiers complétés / transmis / validés / renvoyés", "Fiches clients", "Analyses", "Exports"],
      lignes: r.agences.map((a) => [
        a.agence, String(a.personnes), String(a.actes), String(a.connexions), String(a.alertesConsultees), String(a.dispositions),
        `${a.dossiersCompletes} / ${a.dossiersTransmis} / ${a.dossiersValides} / ${a.dossiersRenvoyes}`, String(a.fichesClients), String(a.analyses), String(a.exports),
      ]),
    },
    {
      titre: "Activité par personne",
      colonnes: ["Personne", "Rôle", "Agence", "Actes", "Premier acte", "Dernier acte"],
      lignes: r.parPersonne.map((p) => [p.nom, ROLES[p.role as CompteCentral["role"]] ?? p.role, p.agence, String(p.actes), instant(p.premier), instant(p.dernier)]),
    },
    {
      titre: "File d'alertes (en chiffres, sans nom de client)",
      lignes: [
        [`Alertes reçues sur la période : ${r.alertes.recues}`],
        [`Non prises en charge aujourd'hui : ${r.alertes.enCours} ; jamais ouvertes : ${r.alertes.nonLues}`],
        [`Délai moyen avant la première lecture : ${r.alertes.delaiMoyenLectureHeures === null ? "—" : `${r.alertes.delaiMoyenLectureHeures} h`}`],
        [`Par famille : ${Object.entries(r.alertes.parFamille).map(([f, n]) => `${FAMILLE[f] ?? f} ${n}`).join(" ; ") || "aucune"}`],
        [`Par gravité : ${Object.entries(r.alertes.parGravite).map(([g, n]) => `${GRAVITE[g] ?? g} ${n}`).join(" ; ") || "aucune"}`],
      ],
    },
    {
      titre: "Dispositions prises sur la période",
      colonnes: ["Disposition", "Nombre"],
      lignes: r.dispositions.map((d) => [d.libelle, String(d.nombre)]),
    },
    {
      titre: "Dossiers membres (état actuel)",
      lignes: [[Object.entries(r.dossiers).map(([s, n]) => `${DOSSIER[s] ?? s} : ${n}`).join(" ; ") || "aucun"]],
    },
    { titre: "Comptes des agents (état actuel)", colonnes: ["Rôle", "Statut", "Nombre"], lignes: comptes },
    {
      titre: "Événements sensibles",
      colonnes: ["Date", "Auteur", "Agence", "Événement", "Objet"],
      lignes: r.evenementsSensibles.map((x) => [instant(x.horodatage), x.auteur, x.agence || "—", LIBELLES[x.type] ?? x.type, x.objet]),
    },
  ];
}

export function renderRapportActivite(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  let du = ilYa(30);
  let au = aujourdhui();
  let rapport: RapportActiviteCentral | null = null;
  let info = "";
  let erreur = "";
  let enCours = false;

  const generer = async () => {
    enCours = true;
    dessiner();
    try {
      rapport = await lireRapportActivite(du, au);
      erreur = "";
    } catch (x) {
      erreur = texteErreur(x);
    }
    enCours = false;
    dessiner();
  };

  const exporter = async () => {
    if (!rapport) return;
    try {
      const r = rapport;
      const fichier = await exporterRapportActivite({
        titre: "Rapport d'activité des agences - VIGIE-Coop",
        sousTitre: `${r.coopec} · période du ${jour(r.du)} au ${jour(r.au)} · actualisé le ${instant(r.genereLe)}`,
        sections: sections(r).map((s) => ({
          titre: s.titre,
          lignes: s.lignes.length
            ? s.lignes.map((l) => (s.colonnes ? l.map((v, i) => `${s.colonnes![i]} : ${v}`).join(" · ") : l.join(" ")))
            : ["Rien sur la période."],
        })),
      });
      // null : la fenêtre « Enregistrer sous » a été fermée sans choisir.
      info = fichier ? `Rapport enregistré : ${fichier.path}` : "Export annulé : aucun fichier enregistré.";
      erreur = "";
    } catch (x) {
      erreur = texteErreur(x);
    }
    dessiner();
  };

  function tableau(s: ReturnType<typeof sections>[number]): string {
    if (!s.lignes.length) return `<p>Rien sur la période.</p>`;
    if (!s.colonnes) return s.lignes.map((l) => `<p style="margin:0 0 var(--space-2);">${e(l.join(" "))}</p>`).join("");
    return `<table class="table"><thead><tr>${s.colonnes.map((c) => `<th>${e(c)}</th>`).join("")}</tr></thead>
      <tbody>${s.lignes.map((l) => `<tr>${l.map((v) => `<td>${e(v)}</td>`).join("")}</tr>`).join("")}</tbody></table>`;
  }

  function dessiner() {
    if (!racine.isConnected) return;
    racine.innerHTML = `
      ${entete("Superadmin · données partagées", "Rapport d'activité", "Ce que chaque agence a fait sur la période, d'après le journal commun. Aucun nom de client n'y figure.",
        `<button class="btn" id="exporter" ${rapport ? "" : "disabled"}>Exporter en PDF</button>`)}
      ${bandeau(info, erreur)}
      <form id="periode" class="queue-toolbar" style="align-items:flex-end;gap:var(--space-3);">
        <label class="decision-field">Du<input class="login__input" id="du" type="date" value="${du}" /></label>
        <label class="decision-field">Au<input class="login__input" id="au" type="date" value="${au}" /></label>
        <div class="filters">
          <button class="filter" type="button" data-jours="0">Aujourd'hui</button>
          <button class="filter" type="button" data-jours="7">7 jours</button>
          <button class="filter" type="button" data-jours="30">30 jours</button>
        </div>
        <button class="btn btn--primary" type="submit" ${enCours ? "disabled" : ""}>${enCours ? "Lecture…" : "Générer le rapport"}</button>
      </form>
      ${rapport
        ? `<p class="fiche__aide">Période du ${jour(rapport.du)} au ${jour(rapport.au)} · ${e(rapport.coopec)} · généré le ${instant(rapport.genereLe)} par ${e(rapport.generePar)} (inscrit au journal).</p>
           ${sections(rapport).map((s) => surface(s.titre, tableau(s), !!s.colonnes && s.lignes.length > 0)).join("")}`
        : vide(enCours ? "Lecture du journal…" : "Choisissez une période")}`;
    const form = racine.querySelector<HTMLFormElement>("#periode")!;
    form.addEventListener("submit", (ev) => {
      ev.preventDefault();
      du = racine.querySelector<HTMLInputElement>("#du")!.value;
      au = racine.querySelector<HTMLInputElement>("#au")!.value;
      void generer();
    });
    racine.querySelectorAll<HTMLElement>("[data-jours]").forEach((b) =>
      b.addEventListener("click", () => {
        du = ilYa(Number(b.dataset.jours));
        au = aujourdhui();
        void generer();
      }),
    );
    racine.querySelector("#exporter")!.addEventListener("click", () => void exporter());
  }

  dessiner();
  void generer();
}

export function renderAdministrationLocale(container: HTMLElement) {
  if (location.hash === "#/rapport-activite") {
    container.innerHTML = vide("Le rapport d’activité inter-agences nécessite un compte central.");
    return;
  }
  const racine = nouvelleRacine(container);
  racine.innerHTML = entete("Administration locale", "Créer un agent de conformité",
    "L’agent sera rattaché au même réseau, à la même caisse et à la même agence que vous.") +
    surface("Nouveau compte local", `<form id="agent">
      <div class="field-grid">${["Identifiant","Nom complet","Mot de passe · 12 caractères minimum","Confirmation"].map((l,i)=>
        `<label class="field">${l}<input class="login__input" required name="f${i}" ${i>1?'type="password" minlength="12" autocomplete="new-password"':""}></label>`).join("")}</div>
      <button class="btn btn--primary">Créer le compte</button><p role="status"></p></form>`);
  const form = racine.querySelector("form")!;
  form.onsubmit = async ev => {
    ev.preventDefault();
    const valeurs = new FormData(form);
    const statut = form.querySelector("p")!;
    const btn = form.querySelector("button")!;
    if (btn.disabled) return;
    btn.disabled = true;
    try {
      if (valeurs.get("f2") !== valeurs.get("f3")) throw new Error("Les mots de passe diffèrent.");
      await invoke("creer_agent_local", {identifiant: valeurs.get("f0"), nom: valeurs.get("f1"), secret: valeurs.get("f2")});
      form.reset();
      statut.textContent = "Compte créé. Déconnectez-vous pour ouvrir la session de conformité.";
    } catch (x) { statut.textContent = texteErreur(x); }
    finally { btn.disabled = false; }
  };
}
