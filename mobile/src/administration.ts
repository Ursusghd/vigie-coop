// Écrans du superadmin sur le téléphone, en plus du journal :
//   - Comptes : créer, suspendre (par exemple le temps d'une enquête),
//     réactiver, supprimer, redonner un mot de passe ou un nouveau QR code ;
//   - Rapport : ce que chaque agence a fait sur une période, en chiffres,
//     exportable en PDF.
// Le serveur revérifie le rôle à chaque appel et inscrit l'acte au journal.
// Chaque acte sur un compte redemande le mot de passe du superadmin.

import type { Session } from "./auth";
import {
  administrerCompte, dateHeure, ErreurCentrale, lireComptes, lireRapport, motDePasseConforme, REGLE_MOT_DE_PASSE, tracerActe, verifierMotDePasseCentral,
  type CompteCentral, type RapportActivite,
} from "./central";
import { FAMILLES } from "./familles";
import { imprimerDocument } from "./natif";
import { app, echapper, estEcranCourant, nouvelEcran } from "./ui";

export type Onglet = "journal" | "comptes" | "rapport";

export interface NavigationAdmin {
  session: Session;
  quitter: () => void;
  sessionPerdue: (message: string) => void;
  aller: (onglet: Onglet) => void;
}

/** Barre de titre et onglets communs aux trois écrans du superadmin. */
export function enteteAdmin(nav: NavigationAdmin, actif: Onglet, titre: string): string {
  const onglet = (id: Onglet, libelle: string) =>
    `<button type="button" data-onglet="${id}" aria-pressed="${id === actif}">${libelle}</button>`;
  return `
    <div class="barre">
      <div>
        <div class="barre__titre">${echapper(titre)}</div>
        <div class="barre__sous">${echapper(nav.session.nom)} · superadmin</div>
      </div>
      <button class="barre__retour" id="quitter">Quitter</button>
    </div>
    <div class="familles onglets" role="tablist">
      ${onglet("journal", "Journal")}${onglet("comptes", "Comptes")}${onglet("rapport", "Rapport")}
    </div>`;
}

export function brancherEnteteAdmin(nav: NavigationAdmin) {
  app.querySelector("#quitter")!.addEventListener("click", nav.quitter);
  app.querySelectorAll<HTMLButtonElement>("[data-onglet]").forEach((b) =>
    b.addEventListener("click", () => nav.aller(b.dataset.onglet as Onglet)));
}

function messageErreur(e: unknown, nav: NavigationAdmin): string | null {
  if (e instanceof ErreurCentrale && e.nature === "session") {
    nav.sessionPerdue(e.message);
    return null;
  }
  return e instanceof ErreurCentrale ? e.message : "Erreur inattendue.";
}

// --- Comptes ----------------------------------------------------------------------

const ROLES: Record<string, string> = { front: "Front officer", conformite: "Conformité", superadmin: "Superadmin" };
const STATUTS: Record<CompteCentral["statut"], string> = { actif: "Actif", suspendu: "Suspendu", supprime: "Supprimé" };

type Acte = "creer" | "suspendre" | "reactiver" | "supprimer" | "mot_de_passe" | "double_auth";

const ACTES: Record<Acte, { titre: string; texte: string; fonction: string }> = {
  creer: { titre: "Nouveau compte", fonction: "vigie_sa_creer_compte",
    texte: "La personne enregistrera son code à 6 chiffres à sa première connexion. Remettez-lui le mot de passe en main propre." },
  suspendre: { titre: "Suspendre", fonction: "vigie_sa_suspendre",
    texte: "Déconnexion immédiate sur le poste et le téléphone, plus aucune connexion jusqu'à la réactivation. Rien n'est effacé." },
  reactiver: { titre: "Réactiver", fonction: "vigie_sa_reactiver",
    texte: "La personne pourra de nouveau se connecter." },
  supprimer: { titre: "Supprimer", fonction: "vigie_sa_supprimer",
    texte: "Définitif. Le nom reste dans le journal et sur les dispositions prises. L'identifiant ne pourra pas être réutilisé." },
  mot_de_passe: { titre: "Nouveau mot de passe", fonction: "vigie_sa_nouveau_mot_de_passe",
    texte: "Pour un mot de passe oublié. Les sessions ouvertes sont fermées." },
  double_auth: { titre: "Nouveau QR code", fonction: "vigie_sa_reinitialiser_2fa",
    texte: "Pour un téléphone perdu ou changé. La personne scannera un nouveau QR code à sa prochaine connexion." },
};

function feuille(nav: NavigationAdmin, acte: Acte, compte: CompteCentral | null, apres: (message: string) => void) {
  const { titre, texte, fonction } = ACTES[acte];
  const saisie = (id: string, libelle: string, attributs = "") =>
    `<label class="champ" for="${id}">${libelle}</label><input class="saisie" id="${id}" autocapitalize="none" autocorrect="off" spellcheck="false" ${attributs} />`;
  let champs = "";
  if (acte === "creer") {
    champs = `${saisie("f-identifiant", "Identifiant (ex. : prenom.nom)")}${saisie("f-nom", "Nom affiché")}
      <label class="champ" for="f-role">Rôle</label>
      <select class="saisie" id="f-role"><option value="front">Front officer</option><option value="conformite">Agent de conformité</option><option value="superadmin">Superadmin</option></select>
      <label class="champ" for="f-agence">Agence (un agent ne traite que les dossiers de son agence)</label>
      <select class="saisie" id="f-agence"><option value="">Chargement des agences…</option></select>
      ${saisie("f-nouveau", "Mot de passe provisoire (8 caractères au moins : majuscule, minuscule, chiffre, caractère spécial)")}`;
  } else if (acte === "mot_de_passe") {
    champs = saisie("f-nouveau", "Nouveau mot de passe (8 caractères au moins : majuscule, minuscule, chiffre, caractère spécial)");
  } else if (acte !== "double_auth") {
    champs = `<label class="champ" for="f-motif">Motif (inscrit au journal)</label><textarea class="saisie" id="f-motif"></textarea>`;
    if (acte === "suspendre") champs += saisie("f-jusqu", "Fin prévue (facultatif)", 'type="date"');
    if (acte === "supprimer") champs += saisie("f-confirmation", `Tapez « ${echapper(compte?.identifiant)} » pour confirmer`);
  }
  const voile = document.createElement("div");
  voile.className = "voile";
  voile.innerHTML = `
    <form class="feuille" id="f">
      <div class="feuille__titre">${titre}${compte ? ` · ${echapper(compte.nom)}` : ""}</div>
      <p class="feuille__texte">${texte}</p>
      ${champs}
      <label class="champ" for="f-mdp">Votre mot de passe (confirmation)</label>
      <input class="saisie" id="f-mdp" type="password" autocomplete="current-password" autocapitalize="none" />
      <div class="erreur" id="e" hidden></div>
      <div class="feuille__boutons">
        <button class="btn btn--primaire" type="submit">${titre}</button>
        <button class="btn" type="button" id="annuler">Annuler</button>
      </div>
    </form>`;
  document.body.appendChild(voile);
  // Agences de la table `branches` (base centrale, vigie_sa_agences).
  const listeAgences = voile.querySelector<HTMLSelectElement>("#f-agence");
  if (listeAgences) {
    void administrerCompte("vigie_sa_agences", {})
      .then((agences) => {
        listeAgences.innerHTML = `<option value="">Choisir l'agence…</option>` +
          ((agences as string[]) ?? []).map((a) => `<option value="${echapper(a)}">${echapper(a)}</option>`).join("");
      })
      .catch(() => {
        listeAgences.innerHTML = `<option value="">Liste des agences indisponible</option>`;
      });
  }
  const val = (id: string) => voile.querySelector<HTMLInputElement>(`#${id}`)?.value.trim() ?? "";
  voile.querySelector("#annuler")!.addEventListener("click", () => voile.remove());
  voile.querySelector<HTMLFormElement>("#f")!.addEventListener("submit", (ev) => {
    ev.preventDefault();
    const erreur = voile.querySelector<HTMLElement>("#e")!;
    const bouton = voile.querySelector<HTMLButtonElement>("[type=submit]")!;
    bouton.disabled = true;
    erreur.hidden = true;
    void (async () => {
      try {
        if (!(await verifierMotDePasseCentral(nav.session, voile.querySelector<HTMLInputElement>("#f-mdp")!.value))) {
          throw new ErreurCentrale("Votre mot de passe est incorrect.", "refus");
        }
        const id = compte?.identifiant ?? "";
        if (acte === "creer" && !val("f-agence") && val("f-role") !== "superadmin") {
          throw new ErreurCentrale("Choisissez l'agence du compte.", "refus");
        }
        if ((acte === "creer" || acte === "mot_de_passe") && !motDePasseConforme(val("f-nouveau"))) {
          throw new ErreurCentrale(REGLE_MOT_DE_PASSE, "refus");
        }
        if (acte === "supprimer" && val("f-confirmation").toLowerCase() !== id) {
          throw new ErreurCentrale("L'identifiant tapé ne correspond pas.", "refus");
        }
        const parametres: Record<string, Record<string, unknown>> = {
          creer: { p_identifiant: val("f-identifiant"), p_nom: val("f-nom"), p_role: val("f-role"), p_agence: val("f-agence"), p_mot_de_passe: val("f-nouveau") },
          suspendre: { p_identifiant: id, p_motif: val("f-motif"), p_jusqu: val("f-jusqu") || null },
          reactiver: { p_identifiant: id, p_motif: val("f-motif") },
          supprimer: { p_identifiant: id, p_motif: val("f-motif") },
          mot_de_passe: { p_identifiant: id, p_mot_de_passe: val("f-nouveau") },
          double_auth: { p_identifiant: id },
        };
        await administrerCompte(fonction, parametres[acte]);
        voile.remove();
        apres(`${titre} : fait${compte ? ` pour ${compte.nom}` : ` (${val("f-identifiant").toLowerCase()})`}.`);
      } catch (e) {
        const m = messageErreur(e, nav);
        if (m === null) return voile.remove();
        erreur.textContent = m;
        erreur.hidden = false;
        bouton.disabled = false;
      }
    })();
  });
}

export function ecranComptes(nav: NavigationAdmin, message = "") {
  const numero = nouvelEcran();
  let comptes: CompteCentral[] | null = null;
  let erreur = "";

  const dessiner = () => {
    app.innerHTML = `
      <div class="ecran">
        ${enteteAdmin(nav, "comptes", "Comptes")}
        <div class="corps">
          ${message ? `<div class="bloc" role="status">${echapper(message)}</div>` : ""}
          ${erreur ? `<div class="erreur">${echapper(erreur)}</div>` : ""}
          <button class="btn btn--primaire" id="nouveau">Nouveau compte</button>
          <div class="compteur">${comptes === null ? "Chargement…" : `${comptes.length} comptes · un poste et un téléphone à la fois par compte`}</div>
          ${(comptes ?? []).map((c) => `
            <div class="bloc">
              <div class="bloc__titre">${echapper(c.nom)} <span class="etat">${STATUTS[c.statut]}</span></div>
              <div class="ligne"><span>Identifiant</span><span>${echapper(c.identifiant)}</span></div>
              <div class="ligne"><span>Rôle</span><span>${ROLES[c.role] ?? c.role} · ${echapper(c.agence)}</span></div>
              ${c.statut !== "actif" && c.motif ? `<div class="ligne"><span>Motif</span><span>${echapper(c.motif)}${c.statutPar ? ` (${echapper(c.statutPar)})` : ""}</span></div>` : ""}
              <div class="ligne"><span>Connecté sur</span><span>${c.sessions.length ? c.sessions.map((s) => `${s.appareil === "poste" ? "poste" : "téléphone"} depuis ${dateHeure(s.depuis)}`).join("<br>") : "—"}</span></div>
              <div class="ligne"><span>Code 6 chiffres</span><span>${c.secondFacteur ? "Enregistré" : "À enregistrer"}</span></div>
              ${c.soi || c.statut === "supprime" ? "" : `
                <div class="actions-compte">
                  ${c.statut === "actif"
                    ? `<button class="btn" data-acte="suspendre" data-id="${echapper(c.identifiant)}">Suspendre</button>`
                    : `<button class="btn" data-acte="reactiver" data-id="${echapper(c.identifiant)}">Réactiver</button>`}
                  <button class="btn" data-acte="mot_de_passe" data-id="${echapper(c.identifiant)}">Mot de passe</button>
                  <button class="btn" data-acte="double_auth" data-id="${echapper(c.identifiant)}">QR code</button>
                  <button class="btn btn--danger" data-acte="supprimer" data-id="${echapper(c.identifiant)}">Supprimer</button>
                </div>`}
            </div>`).join("")}
        </div>
      </div>`;
    brancherEnteteAdmin(nav);
    const apres = (m: string) => ecranComptes(nav, m);
    app.querySelector("#nouveau")!.addEventListener("click", () => feuille(nav, "creer", null, apres));
    app.querySelectorAll<HTMLButtonElement>("[data-acte]").forEach((b) =>
      b.addEventListener("click", () =>
        feuille(nav, b.dataset.acte as Acte, comptes!.find((c) => c.identifiant === b.dataset.id) ?? null, apres)));
  };

  dessiner();
  void (async () => {
    try {
      const recus = await lireComptes();
      if (!estEcranCourant(numero)) return;
      comptes = recus;
    } catch (e) {
      if (!estEcranCourant(numero)) return;
      const m = messageErreur(e, nav);
      if (m === null) return;
      erreur = m;
    }
    dessiner();
  })();
}

// --- Rapport d'activité ---------------------------------------------------------------

const jourIso = (decalage: number) => new Date(Date.now() - decalage * 86_400_000).toISOString().slice(0, 10);
const jourFr = (iso: string) => iso.split("-").reverse().join("/");
const FAMILLE = Object.fromEntries(FAMILLES.map((f) => [f.id, f.libelle]));
const GRAVITE: Record<string, string> = { critique: "Critique", elevee: "Élevée", moderee: "Modérée" };
const DOSSIER: Record<string, string> = { a_completer: "À compléter", transmis: "Transmis", valide: "Validés", renvoye: "Renvoyés" };
const EVENEMENTS: Record<string, string> = {
  compte_cree: "Compte créé", compte_suspendu: "Compte suspendu", compte_reactive: "Compte réactivé", compte_supprime: "Compte supprimé",
  compte_enregistre: "Compte créé ou modifié (administration)", mot_de_passe_reinitialise: "Mot de passe réinitialisé",
  second_facteur_reinitialise: "Code à 6 chiffres réinitialisé", session_remplacee: "Session fermée par une autre connexion",
  connexion_refusee: "Connexion refusée", verrouillage: "Verrouillage",
};

/** Corps du rapport, à l'écran comme à l'impression. */
function corpsRapport(r: RapportActivite): string {
  const ligne = (a: string, b: string | number) => `<div class="ligne"><span>${a}</span><span>${typeof b === "number" ? b : b}</span></div>`;
  const liste = (o: Record<string, number>, noms: Record<string, string>) =>
    Object.entries(o).map(([k, n]) => `${echapper(noms[k] ?? k)} : ${n}`).join(" ; ") || "aucune";
  return `
    <div class="bloc"><div class="bloc__titre">File d'alertes (sans nom de client)</div>
      ${ligne("Reçues sur la période", r.alertes.recues)}${ligne("Non prises en charge", r.alertes.enCours)}${ligne("Jamais ouvertes", r.alertes.nonLues)}
      ${ligne("Délai moyen de lecture", r.alertes.delaiMoyenLectureHeures === null ? "—" : `${r.alertes.delaiMoyenLectureHeures} h`)}
      ${ligne("Par famille", liste(r.alertes.parFamille, FAMILLE))}${ligne("Par gravité", liste(r.alertes.parGravite, GRAVITE))}
    </div>
    ${r.agences.map((a) => `<div class="bloc"><div class="bloc__titre">${echapper(a.agence)}</div>
      ${ligne("Personnes actives", a.personnes)}${ligne("Actes au journal", a.actes)}${ligne("Connexions", a.connexions)}
      ${ligne("Alertes consultées", a.alertesConsultees)}${ligne("Dispositions prises", a.dispositions)}
      ${ligne("Dossiers complétés / transmis", `${a.dossiersCompletes} / ${a.dossiersTransmis}`)}
      ${ligne("Dossiers validés / renvoyés", `${a.dossiersValides} / ${a.dossiersRenvoyes}`)}
      ${ligne("Fiches clients ouvertes", a.fichesClients)}${ligne("Analyses du moteur", a.analyses)}${ligne("Documents exportés", a.exports)}
    </div>`).join("") || `<div class="bloc">Aucune activité sur la période.</div>`}
    <div class="bloc"><div class="bloc__titre">Par personne</div>
      ${r.parPersonne.map((p) => ligne(`${echapper(p.nom)}<br><small>${echapper(ROLES[p.role] ?? p.role)} · ${echapper(p.agence)}</small>`, `${p.actes} actes<br><small>dernier : ${dateHeure(p.dernier)}</small>`)).join("") || "—"}
    </div>
    <div class="bloc"><div class="bloc__titre">Dispositions prises</div>
      ${r.dispositions.map((d) => ligne(echapper(d.libelle), d.nombre)).join("") || "Aucune."}
    </div>
    <div class="bloc"><div class="bloc__titre">Dossiers membres (état actuel)</div>${liste(r.dossiers, DOSSIER)}</div>
    <div class="bloc"><div class="bloc__titre">Événements sensibles</div>
      ${r.evenementsSensibles.map((x) => ligne(dateHeure(x.horodatage), `${echapper(EVENEMENTS[x.type] ?? x.type)} · ${echapper(x.objet)}<br><small>par ${echapper(x.auteur)}</small>`)).join("") || "Aucun."}
    </div>`;
}

export function ecranRapport(nav: NavigationAdmin) {
  const numero = nouvelEcran();
  let jours = 30;
  let rapport: RapportActivite | null = null;
  let erreur = "";
  let enCours = false;

  const dessiner = () => {
    app.innerHTML = `
      <div class="ecran no-print">
        ${enteteAdmin(nav, "rapport", "Rapport d'activité")}
        <div class="corps">
          <div class="familles" role="group" aria-label="Période">
            ${[[0, "Aujourd'hui"], [7, "7 jours"], [30, "30 jours"], [90, "90 jours"]]
              .map(([j, l]) => `<button type="button" data-jours="${j}" aria-pressed="${j === jours}">${l}</button>`).join("")}
          </div>
          ${erreur ? `<div class="erreur">${echapper(erreur)}</div>` : ""}
          <div class="compteur">${enCours ? "Lecture du journal…" : rapport ? `Du ${jourFr(rapport.du)} au ${jourFr(rapport.au)} · ${echapper(rapport.coopec)}` : ""}</div>
          ${rapport ? `<button class="btn btn--primaire" id="pdf">Exporter en PDF</button>${corpsRapport(rapport)}` : ""}
        </div>
      </div>
      <div class="imprimable"></div>`;
    brancherEnteteAdmin(nav);
    app.querySelectorAll<HTMLButtonElement>("[data-jours]").forEach((b) =>
      b.addEventListener("click", () => {
        jours = Number(b.dataset.jours);
        void charger();
      }));
    app.querySelector("#pdf")?.addEventListener("click", () => {
      const r = rapport!;
      app.querySelector(".imprimable")!.innerHTML = `
        <h1>Rapport d'activité des agences - VIGIE-Coop</h1>
        <p>${echapper(r.coopec)} · période du ${jourFr(r.du)} au ${jourFr(r.au)} · généré le ${dateHeure(r.genereLe)} par ${echapper(r.generePar)}</p>
        ${corpsRapport(r)}`;
      tracerActe("impression_document", "rapport d'activité", `du ${r.du} au ${r.au}`);
      imprimerDocument("Rapport d'activité VIGIE-Coop");
    });
  };

  const charger = async () => {
    enCours = true;
    dessiner();
    try {
      const r = await lireRapport(jourIso(jours), jourIso(0));
      if (!estEcranCourant(numero)) return;
      rapport = r;
      erreur = "";
    } catch (e) {
      if (!estEcranCourant(numero)) return;
      const m = messageErreur(e, nav);
      if (m === null) return;
      erreur = m;
    }
    enCours = false;
    dessiner();
  };

  void charger();
}
