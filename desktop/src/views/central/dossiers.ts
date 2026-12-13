import type { BeneficiaireEffectif } from "../../central-api";
import {
  deciderDossier, enregistrerDossier, lireDossiers, lirePieces, renouvelerPiece, REPONSES_PPE,
  type DossierCentral, type ReponsePpe, type PieceClient, type StatutDossier,
} from "../../central-api";
import { sessionActive } from "../../auth";
import { navigate } from "../../router";
import { actualiser, bandeau, champ, e, entete, instant, jour, montant, nouvelleRacine, selection, surface, texteErreur, vide } from "./commun";

// Dossiers membres et pièces des clients, communs au poste et aux téléphones.
// Le front officer complète et transmet ; la conformité valide ou renvoie.

const STATUT: Record<StatutDossier, string> = { a_completer: "À compléter", renvoye: "Renvoyé", transmis: "Transmis", valide: "Validé" };
const badge = (s: StatutDossier) => `<span class="severity severity--${s === "renvoye" ? "elevee" : s === "a_completer" ? "moderee" : "info"}">${STATUT[s]}</span>`;

const estFront = () => sessionActive()?.role === "front";
const routeListe = () => (estFront() ? "/front/tableau-bord" : "/validation");
const routeDetail = () => (estFront() ? "/front/membre" : "/validation/dossier");

export function renderDossiersCentraux(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  const front = estFront();
  let dossiers: DossierCentral[] | null = null;

  const dessiner = (erreur = "") => {
    if (!racine.isConnected) return;
    const aTraiter = (d: DossierCentral) => (front ? d.statut === "a_completer" || d.statut === "renvoye" : d.statut === "transmis");
    const groupe = (titre: string, liste: DossierCentral[]) => surface(`${titre} (${liste.length})`, liste.length
      ? liste.map((d) => `
        <div class="dossier-card">
          <div class="dossier-card__main">
            <div class="dossier-card__nom">${e(d.nom)} ${e(d.prenoms)}</div>
            <div class="dossier-card__meta"><span>${e(d.reference)}</span><span class="dossier-card__dot"></span><span>${e(d.agence)}</span><span class="dossier-card__dot"></span>
              <span>${d.statut === "renvoye" ? `Renvoyé : ${e(d.motif_renvoi)}` : d.statut === "transmis" ? `Transmis par ${e(d.transmis_par_nom)}` : d.statut === "valide" ? `Validé par ${e(d.decide_par_nom)}` : `${d.vigie_manquants.length} élément(s) manquant(s)`}</span></div>
          </div>
          <div class="dossier-card__actions">${badge(d.statut)}<button class="btn btn--sm" data-dossier="${e(d.id)}">Ouvrir</button></div>
        </div>`).join("")
      : vide("Rien ici"), true);
    racine.innerHTML = `${entete("Base centrale · partagée avec les téléphones", front ? "Dossiers membres" : "Validation des dossiers",
      front ? "Complétez les dossiers, puis transmettez-les à la conformité." : "Dossiers transmis par les front officers. Un dossier validé devient un client, avec un compte.")}
      ${bandeau("", erreur)}
      ${dossiers === null ? (erreur ? "" : vide("Chargement…")) : groupe("À traiter", dossiers.filter(aTraiter)) + groupe(front ? "Transmis à la conformité" : "Déjà décidés", dossiers.filter((d) => !aTraiter(d)))}`;
    racine.querySelectorAll<HTMLElement>("[data-dossier]").forEach((b) =>
      b.addEventListener("click", () => {
        selection.dossier = b.dataset.dossier!;
        navigate(routeDetail());
      }),
    );
  };
  let indisponible = false;
  const charger = async (fond = false) => {
    try {
      const recus = await lireDossiers(fond);
      if (fond && !indisponible && JSON.stringify(recus) === JSON.stringify(dossiers)) return;
      indisponible = false;
      dossiers = recus;
      dessiner();
    } catch (x) {
      indisponible = true;
      if (!(fond && /verrouillée/i.test(texteErreur(x)))) dessiner(texteErreur(x));
    }
  };
  dessiner();
  void charger();
  actualiser(racine, () => void charger(true));
}

const TEXTES: [keyof DossierCentral, string][] = [
  ["type_piece", "Type de pièce (CIP, passeport…)"], ["numero_piece", "Numéro de la pièce"], ["telephone", "Téléphone"], ["adresse", "Adresse"],
  ["profession", "Profession"], ["employeur", "Employeur (facultatif)"], ["revenu_mensuel_declare", "Revenu mensuel déclaré (FCFA)"],
  ["mandataire_nom", "Mandataire : nom et prénoms"], ["mandataire_npi", "Mandataire : NPI"], ["mandataire_lien", "Mandataire : lien avec le membre"],
];
const CASES: [keyof DossierCentral, string][] = [
  ["piece_identite_vue", "J'ai vu l'original de la pièce d'identité"], ["justificatif_domicile_vu", "J'ai vu un justificatif de domicile"],
  ["sans_mandataire", "Le membre ne désigne aucun mandataire"],
];

// Personne morale : identité de l'entité et de son représentant, à la place
// de la pièce d'identité d'une personne physique.
const TEXTES_MORALE: [keyof DossierCentral, string][] = [
  ["raison_sociale", "Raison sociale"], ["forme_juridique", "Forme juridique (association, GIE, SARL…)"],
  ["rccm", "N° RCCM ou de récépissé"], ["ifu", "IFU (facultatif)"], ["siege_social", "Siège social"],
  ["representant_nom", "Représentant légal : nom et prénoms"], ["representant_fonction", "Représentant légal : fonction"],
  ["telephone", "Téléphone"], ["adresse", "Adresse de contact"], ["profession", "Activité"],
  ["revenu_mensuel_declare", "Chiffre d'affaires mensuel déclaré (FCFA)"],
  ["mandataire_nom", "Mandataire : nom et prénoms"], ["mandataire_npi", "Mandataire : NPI"], ["mandataire_lien", "Mandataire : lien avec l'entité"],
];
const CASES_MORALE: [keyof DossierCentral, string][] = [
  ["statuts_vus", "J'ai vu les statuts et la pièce d'immatriculation"],
  ["sans_mandataire", "L'entité ne désigne aucun mandataire"],
];

const estMorale = (d: DossierCentral) => d.type_membre === "morale";
const textesDe = (d: DossierCentral) => (estMorale(d) ? TEXTES_MORALE : TEXTES);
const casesDe = (d: DossierCentral) => (estMorale(d) ? CASES_MORALE : CASES);

function ligneBeneficiaire(b: Partial<BeneficiaireEffectif>, i: number): string {
  const entree = (cle: keyof BeneficiaireEffectif, libelle: string, attributs = "") =>
    `<label class="field">${libelle}<input class="login__input" data-benef="${i}" data-cle="${cle}" value="${e(b[cle] === null || b[cle] === undefined ? "" : String(b[cle]))}" autocomplete="off" ${attributs} /></label>`;
  return `<div class="field-grid beneficiaire" data-ligne="${i}" style="margin-bottom:var(--space-3);">
    ${entree("nom", "Nom et prénoms")}${entree("npi", "NPI")}${entree("nationalite", "Nationalité")}
    ${entree("part", "Part détenue (%)", 'inputmode="decimal"')}${entree("controle", "Contrôle exercé (si pas de part)")}
    <label style="display:flex;gap:var(--space-2);align-items:center;"><input type="checkbox" data-benef="${i}" data-cle="ppe" ${b.ppe ? "checked" : ""} /> Personne politiquement exposée</label>
    <div><button class="btn" type="button" data-retirer="${i}">Retirer</button></div>
  </div>`;
}

function blocBeneficiaires(d: DossierCentral): string {
  const liste = d.beneficiaires ?? [];
  return surface("Bénéficiaires effectifs", `
    <p class="fiche__aide">Toute personne physique qui détient plus de 25 % du capital ou des droits de vote, ou qui contrôle l'entité (loi 2024-01, art. 2). Chacun est comparé aux listes PPE et de sanctions après la validation.</p>
    <div id="liste-beneficiaires">${liste.map(ligneBeneficiaire).join("")}</div>
    <button class="btn" type="button" id="ajouter-beneficiaire">+ Ajouter un bénéficiaire effectif</button>`);
}

function lectureBeneficiaires(d: DossierCentral): string {
  const liste = d.beneficiaires ?? [];
  if (!liste.length) return champ("Bénéficiaires effectifs", "Aucun déclaré");
  return champ("Bénéficiaires effectifs", liste.map((b) =>
    `${b.nom}${b.part !== null && b.part !== undefined ? ` (${b.part} %)` : b.controle ? ` (${b.controle})` : ""}${b.ppe ? " · PPE" : ""}`).join(" ; "));
}

function lireBeneficiaires(racine: HTMLElement): BeneficiaireEffectif[] {
  return [...racine.querySelectorAll<HTMLElement>(".beneficiaire")].map((ligne) => {
    const v = (cle: string) => ligne.querySelector<HTMLInputElement>(`[data-cle="${cle}"]`)?.value.trim() ?? "";
    const part = v("part").replace(",", ".");
    if (part && !/^\d+(\.\d+)?$/.test(part)) throw new Error("La part d'un bénéficiaire effectif doit être un nombre (par exemple 40).");
    return {
      nom: v("nom"), npi: v("npi"), nationalite: v("nationalite"),
      part: part ? Number(part) : null, controle: v("controle"),
      ppe: ligne.querySelector<HTMLInputElement>('[data-cle="ppe"]')?.checked ?? false,
    };
  });
}

const CHAMPS_PPE: [keyof DossierCentral, string][] = [
  ["ppe_fonction", "Fonction exercée (ministre, député, directeur général…)"],
  ["ppe_organisme", "Organisme (ministère, entreprise publique, parti…)"],
  ["ppe_personne", "Nom de la personne exposée"],
  ["ppe_lien", "Lien avec le membre (père, épouse, associé…)"],
];

/** Question PPE du dossier : posée au membre, obligatoire avant transmission. */
function blocPpe(d: DossierCentral): string {
  const r = d.ppe_reponse;
  return surface("Personne politiquement exposée", `
    <label class="field">Le membre, un membre de sa famille ou un proche associé exerce-t-il, ou a-t-il exercé, une fonction publique importante ?
      <select class="login__input" data-champ="ppe_reponse" id="ppe_reponse">
        <option value="" ${r ? "" : "selected"}>Choisir…</option>
        ${(Object.keys(REPONSES_PPE) as ReponsePpe[]).map((k) => `<option value="${k}" ${r === k ? "selected" : ""}>${e(REPONSES_PPE[k])}</option>`).join("")}
      </select>
    </label>
    <div class="field-grid" id="zone-ppe" style="margin-top:var(--space-3);" ${r && r !== "non" ? "" : "hidden"}>
      ${CHAMPS_PPE.map(([c, l]) => `<label class="field" data-ppe-proche="${c === "ppe_personne" || c === "ppe_lien"}" ${(c === "ppe_personne" || c === "ppe_lien") && r === "lui_meme" ? "hidden" : ""}>${e(l)}<input class="login__input" data-champ="${c}" value="${e(d[c])}" autocomplete="off" /></label>`).join("")}
    </div>
    <p class="fiche__aide" style="margin-top:var(--space-3);">Une réponse « oui » ne bloque pas l'ouverture : la conformité examine le cas et applique une vigilance renforcée.</p>`);
}

function lecturePpe(d: DossierCentral): string {
  if (!d.ppe_reponse) return champ("PPE", "Question non posée");
  if (d.ppe_reponse === "non") return champ("PPE", "Non (déclaré)");
  return champ("PPE", `${REPONSES_PPE[d.ppe_reponse]} : ${[d.ppe_personne, d.ppe_lien && `(${d.ppe_lien})`, d.ppe_fonction, d.ppe_organisme].filter(Boolean).join(" ")}`);
}

export function renderDossierCentral(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  const id = selection.dossier;
  let dossier: DossierCentral | undefined;

  const charger = async () => {
    dossier = (await lireDossiers()).find((d) => d.id === id);
  };

  function dessiner(info = "", erreur = "") {
    if (!racine.isConnected) return;
    if (!dossier) {
      racine.innerHTML = bandeau(info, erreur) + vide("Dossier introuvable") + `<button class="btn" id="retour">Retour</button>`;
      racine.querySelector("#retour")!.addEventListener("click", () => navigate(routeListe()));
      return;
    }
    const d = dossier;
    const modifiable = estFront() && (d.statut === "a_completer" || d.statut === "renvoye");
    const aDecider = !estFront() && d.statut === "transmis";
    racine.innerHTML = `
      ${entete(`${d.reference} · ${d.agence}`, estMorale(d) ? (d.raison_sociale || d.nom) : `${d.nom} ${d.prenoms}`, estMorale(d) ? `Personne morale${d.forme_juridique ? ` · ${d.forme_juridique}` : ""}${d.rccm ? ` · ${d.rccm}` : ""}` : `Né(e) le ${jour(d.date_naissance)} · ${d.npi ?? ""}`, `${badge(d.statut)} <button class="btn" id="retour">← Dossiers</button>`)}
      ${bandeau(info, erreur)}
      ${d.statut === "renvoye" ? bandeau("", `Renvoyé par ${d.decide_par_nom} : ${d.motif_renvoi}`) : ""}
      ${modifiable
        ? `<form id="saisie">${surface("Compléments", `<div class="field-grid">
              ${textesDe(d).map(([c, l]) => `<label class="field">${e(l)}<input class="login__input" data-champ="${c}" value="${e(d[c] as string | null)}" autocomplete="off" ${c === "revenu_mensuel_declare" ? 'inputmode="numeric"' : ""} /></label>`).join("")}
            </div>${casesDe(d).map(([c, l]) => `<label style="display:flex;gap:var(--space-2);margin-top:var(--space-3);"><input type="checkbox" data-case="${c}" ${d[c] ? "checked" : ""} /> ${e(l)}</label>`).join("")}`)}
           ${estMorale(d) ? blocBeneficiaires(d) : ""}
           ${blocPpe(d)}
           ${surface("Reste à fournir", d.vigie_manquants.length ? `<ul style="margin:0;padding-left:1.2em;">${d.vigie_manquants.map((m) => `<li>${e(m)}</li>`).join("")}</ul>` : "Dossier complet, prêt à transmettre.")}
           <button class="btn btn--primary" type="submit" data-suite="enregistrer">Enregistrer</button>
           <button class="btn" type="submit" data-suite="transmettre">Enregistrer et transmettre à la conformité</button></form>`
        : surface("Dossier", `<div class="field-grid">
            ${textesDe(d).map(([c, l]) => champ(l.replace(/ \(.*/, ""), c === "revenu_mensuel_declare" && d[c] !== null && d[c] !== undefined ? montant(Number(d[c])) : (d[c] as string | null))).join("")}
            ${casesDe(d).map(([c, l]) => champ(l.replace("J'ai vu", "Vu :"), d[c] ? "Oui" : "Non")).join("")}
            ${estMorale(d) ? lectureBeneficiaires(d) : ""}
            ${lecturePpe(d)}
            ${champ("Transmis", d.transmis_par_nom ? `${d.transmis_par_nom}, ${instant(d.transmis_le)}` : "")}${champ("Décision", d.decide_par_nom ? `${STATUT[d.statut]} par ${d.decide_par_nom}, ${instant(d.decide_le)}` : "")}
          </div>`)}
      ${aDecider ? surface("Votre décision", `<label class="decision-field">Motif (obligatoire pour un renvoi)<textarea id="motif" rows="2"></textarea></label>
          <div style="margin-top:var(--space-3);"><button class="btn btn--primary" id="valider">Valider et ouvrir le compte</button> <button class="btn" id="renvoyer">Renvoyer au front officer</button></div>`) : ""}`;

    racine.querySelector("#retour")!.addEventListener("click", () => navigate(routeListe()));

    let enCours = false;
    const tenter = async (tache: () => Promise<string>, saisie?: Partial<DossierCentral>) => {
      if (enCours) return;
      enCours = true;
      racine.querySelectorAll<HTMLButtonElement>(".btn").forEach((b) => (b.disabled = true));
      try {
        const message = await tache();
        try {
          await charger();
        } catch (lecture) {
          racine.innerHTML = bandeau(message, "Mise à jour confirmée. Relecture impossible, ne répétez pas l’action. " + texteErreur(lecture))
            + '<button class="btn" id="liste">Revenir aux dossiers</button>';
          racine.querySelector("#liste")!.addEventListener("click", () => navigate(routeListe()));
          return;
        }
        dessiner(message);
      } catch (x) {
        if (saisie) dossier = { ...d, ...saisie };
        dessiner("", texteErreur(x));
      }
    };

    let prochaineLigne = (d.beneficiaires ?? []).length;
    const brancherRetraits = () =>
      racine.querySelectorAll<HTMLButtonElement>("[data-retirer]").forEach((b) => {
        b.onclick = () => racine.querySelector(`[data-ligne="${b.dataset.retirer}"]`)?.remove();
      });
    racine.querySelector("#ajouter-beneficiaire")?.addEventListener("click", () => {
      racine.querySelector("#liste-beneficiaires")!.insertAdjacentHTML("beforeend", ligneBeneficiaire({}, prochaineLigne++));
      brancherRetraits();
    });
    brancherRetraits();

    racine.querySelector<HTMLSelectElement>("#ppe_reponse")?.addEventListener("change", (ev) => {
      const r = (ev.target as HTMLSelectElement).value;
      racine.querySelector<HTMLElement>("#zone-ppe")!.hidden = !r || r === "non";
      racine.querySelectorAll<HTMLElement>('[data-ppe-proche="true"]').forEach((l) => (l.hidden = r === "lui_meme"));
    });
    racine.querySelector("#saisie")?.addEventListener("submit", (ev) => {
      ev.preventDefault();
      const transmettre = ((ev as SubmitEvent).submitter as HTMLElement | null)?.dataset.suite === "transmettre";
      const champs: Record<string, unknown> = {};
      racine.querySelectorAll<HTMLInputElement>("[data-champ]").forEach((i) => (champs[i.dataset.champ!] = i.value.trim() || null));
      racine.querySelectorAll<HTMLInputElement>("[data-case]").forEach((i) => (champs[i.dataset.case!] = i.checked));
      const revenu = String(champs.revenu_mensuel_declare ?? "").replace(/[\s.]/g, "");
      if (estMorale(d)) {
        try {
          champs.beneficiaires = lireBeneficiaires(racine);
        } catch (x) {
          return dessiner("", texteErreur(x));
        }
      }
      if (champs.sans_mandataire) champs.mandataire_nom = champs.mandataire_npi = champs.mandataire_lien = null;
      if (champs.ppe_reponse === "non") champs.ppe_fonction = champs.ppe_organisme = champs.ppe_personne = champs.ppe_lien = null;
      if (champs.ppe_reponse === "lui_meme") champs.ppe_personne = champs.ppe_lien = null;
      void tenter(async () => {
        if (revenu && !/^\d+$/.test(revenu)) throw new Error("Le revenu mensuel doit être un nombre entier de FCFA.");
        champs.revenu_mensuel_declare = revenu ? Number(revenu) : null;
        await enregistrerDossier(d, champs, transmettre);
        if (!transmettre) return "Enregistré.";
        return "Dossier transmis à la conformité. Il n'est plus modifiable.";
      }, champs as Partial<DossierCentral>);
    });
    racine.querySelector("#valider")?.addEventListener("click", () =>
      void tenter(async () => {
        await deciderDossier(d.id, "valide", null);
        return `Dossier validé : ${d.nom} ${d.prenoms} est maintenant client, compte CPT-${d.reference}.`;
      }),
    );
    racine.querySelector("#renvoyer")?.addEventListener("click", () => {
      const motif = racine.querySelector<HTMLTextAreaElement>("#motif")!.value.trim();
      if (!motif) return dessiner("", "Indiquez le motif du renvoi.");
      void tenter(async () => {
        await deciderDossier(d.id, "renvoye", motif);
        return "Dossier renvoyé au front officer.";
      });
    });
  }

  racine.innerHTML = vide("Chargement…");
  charger().then(() => dessiner(), (x) => dessiner("", texteErreur(x)));
}

// --- Pièces des clients (front officer) ------------------------------------------

const PIECE = { valid: "Valide", expired: "Expirée", missing: "Manquante", rejected: "Rejetée" };

export function renderPiecesCentrales(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  let pieces: PieceClient[] = [];
  let toutes = false;

  const dessiner = (info = "", erreur = "") => {
    if (!racine.isConnected) return;
    const vues = pieces.filter((p) => toutes || p.statut !== "valid");
    racine.innerHTML = `${entete("Base centrale", "Pièces des clients", "Renouvelez une pièce expirée ou manquante après avoir vu l'original.",
      `<button class="btn" id="bascule">${toutes ? "Seulement à renouveler" : `Voir toutes (${pieces.length})`}</button>`)}
      ${bandeau(info, erreur)}
      ${surface(toutes ? "Toutes les pièces" : `À renouveler (${vues.length})`, vues.length ? `<table class="table"><thead><tr><th>Client</th><th>Pièce</th><th>Statut</th><th>Expire le</th><th>Nouvelle pièce</th></tr></thead><tbody>${vues
        .map((p) => `<tr><td>${e(p.client)}<small>${e(p.numero)}</small></td><td>${e(p.type)}</td><td>${PIECE[p.statut]}</td><td>${jour(p.expire)}</td><td>${p.statut === "valid" ? "" : `
          <form data-piece="${p.id}" style="display:flex;gap:var(--space-2);flex-wrap:wrap;align-items:end;">
            <label>Émise le<br><input type="date" name="emise" required /></label><label>Expire le<br><input type="date" name="expire" required /></label>
            <button class="btn btn--sm btn--primary">Enregistrer</button></form>`}</td></tr>`).join("")}</tbody></table>` : vide("Toutes les pièces sont à jour"), true)}`;
    racine.querySelector("#bascule")!.addEventListener("click", () => {
      toutes = !toutes;
      dessiner();
    });
    racine.querySelectorAll<HTMLFormElement>("[data-piece]").forEach((f) =>
      f.addEventListener("submit", async (ev) => {
        ev.preventDefault();
        const valeur = (n: string) => (f.elements.namedItem(n) as HTMLInputElement).value;
        try {
          await renouvelerPiece(Number(f.dataset.piece), valeur("emise"), valeur("expire"));
          pieces = await lirePieces();
          dessiner("Pièce renouvelée, inscrite au journal à votre nom.");
        } catch (x) {
          dessiner("", texteErreur(x));
        }
      }),
    );
  };
  racine.innerHTML = vide("Chargement…");
  lirePieces().then((p) => { pieces = p; dessiner(); }, (x) => dessiner("", texteErreur(x)));
}
