// Dossiers membres, sur la base centrale (central.ts).
//
// Deux rôles, deux parcours, jamais la même personne (séparation des tâches) :
//   - le front officer complète le dossier d'un membre (pièce d'identité,
//     justificatif, coordonnées, profession, revenu déclaré, mandataire) puis
//     le transmet à la conformité ;
//   - l'agent de conformité valide le dossier transmis, ou le renvoie au
//     front officer avec un motif.
//
// Le front officer ne voit ici aucune alerte : il ne doit pas savoir qu'un
// client fait l'objet d'un soupçon. C'est le serveur qui l'impose (règles
// d'accès de central/schema.sql), pas seulement cet écran.

import { conflitDossier, retirerConflit, dossierEnAttente, mettreEnAttente, nombreEnAttente } from "./attente";
import type { Session } from "./auth";
import type { BeneficiaireEffectif } from "./central";
import { copieServie, libelleCopie } from "./horsligne";
import {
  chargerDossier,
  chargerDossiers,
  dateHeure,
  deciderDossier,
  enregistrerDossier,
  ErreurCentrale,
  type ComplementsDossier,
  type Dossier,
  type StatutDossier,
  REPONSES_PPE,
  type ReponsePpe,
} from "./central";
import { ecranPieces } from "./clients";
import { formaterFCFA } from "./data";
import { actualiserRegulierement, app, echapper, estEcranCourant, nouvelEcran } from "./ui";

const LIBELLE_STATUT: Record<StatutDossier, string> = {
  a_completer: "À COMPLÉTER",
  renvoye: "RENVOYÉ",
  transmis: "TRANSMIS",
  valide: "VALIDÉ",
};

/** Appelée quand le serveur ne reconnaît plus la session : retour à l'écran
 * de connexion. Fournie par main.ts pour éviter une dépendance circulaire. */
let surSessionPerdue: (message: string) => void = () => {};
export function definirRetourConnexion(f: (message: string) => void) {
  surSessionPerdue = f;
}

function messageErreur(e: unknown): string {
  if (e instanceof ErreurCentrale) {
    if (e.nature === "session") surSessionPerdue(e.message);
    return e.message;
  }
  return "Erreur inattendue.";
}

function etat(s: StatutDossier): string {
  return `<span class="etat etat--${s}">${LIBELLE_STATUT[s]}</span>`;
}

function resume(d: Dossier, pourConformite: boolean): string {
  if (d.statut === "valide") return `Validé par ${echapper(d.decide_par_nom)}`;
  if (d.statut === "transmis") return `Transmis par ${echapper(d.transmis_par_nom)}${d.transmis_le ? ` le ${dateHeure(d.transmis_le)}` : ""}`;
  if (d.statut === "renvoye") return `Renvoyé : ${echapper(d.motif_renvoi)}`;
  if (pourConformite) return "";
  const n = d.vigie_manquants.length;
  return n === 0 ? "Complet, prêt à transmettre" : `${n} élément${n > 1 ? "s" : ""} manquant${n > 1 ? "s" : ""}`;
}

function carte(d: Dossier, pourConformite: boolean): string {
  return `
    <button class="carte" data-id="${d.id}">
      <div class="carte__haut">
        <span class="carte__titre">${echapper(d.nom)} ${echapper(d.prenoms)}</span>
        ${etat(d.statut)}
      </div>
      <div class="carte__bas">
        <span>${echapper(d.reference)} · ${echapper(d.agence)}</span>
      </div>
      <div class="carte__bas"><span>${!pourConformite && conflitDossier(d.id) ? "⚠ Saisie locale à comparer" : resume(d, pourConformite)}</span></div>
    </button>`;
}

// --- Liste ---------------------------------------------------------------------

interface OptionsListe {
  session: Session;
  /** Front officer : bouton « Quitter ». Conformité : retour à la file d'alertes. */
  sortie: { libelle: string; action: () => void };
}

export function ecranDossiers({ session, sortie }: OptionsListe) {
  const numero = nouvelEcran();
  const pourConformite = session.role === "conformite";
  let signature = "";

  const dessiner = (dossiers: Dossier[] | null, statut: string, erreur = "") => {
    const aTraiter = (dossiers ?? []).filter((d) => (pourConformite ? d.statut === "transmis" : d.statut === "a_completer" || d.statut === "renvoye"));
    const autres = (dossiers ?? []).filter((d) => !aTraiter.includes(d));
    app.innerHTML = `
      <div class="ecran">
        <div class="barre">
          ${
            pourConformite
              ? `<button class="barre__retour" id="sortie">← ${echapper(sortie.libelle)}</button>
                 <div class="barre__titre">Dossiers à valider</div>`
              : `<div>
                   <div class="barre__titre">Dossiers membres</div>
                   <div class="barre__sous">${echapper(session.nom)} · front officer · ${echapper(session.agence)}</div>
                 </div>
                 <button class="barre__retour" id="sortie">${echapper(sortie.libelle)}</button>`
          }
        </div>
        <div class="corps">
          <div class="compteur">${echapper(statut)}</div>
          ${nombreEnAttente() ? `<div class="info">${nombreEnAttente()} action(s) en attente. Les saisies refusées restent à comparer dans leur dossier.</div>` : ""}
          ${erreur ? `<div class="erreur">${echapper(erreur)}</div>` : ""}
          ${
            dossiers === null
              ? ""
              : `
            ${pourConformite ? "" : `<button class="carte" id="pieces"><div class="carte__haut"><span class="carte__titre">Pièces des clients à renouveler</span><span>›</span></div></button>`}
            <div class="section">${pourConformite ? "En attente de votre décision" : "À traiter"} (${aTraiter.length})</div>
            ${aTraiter.length ? aTraiter.map((d) => carte(d, pourConformite)).join("") : `<div class="vide"><div class="vide__titre">Rien à traiter</div></div>`}
            ${autres.length ? `<div class="section">${pourConformite ? "Déjà décidés" : "Transmis à la conformité"} (${autres.length})</div>${autres.map((d) => carte(d, pourConformite)).join("")}` : ""}
          `
          }
        </div>
      </div>`;
    app.querySelector("#sortie")!.addEventListener("click", sortie.action);
    app.querySelector("#pieces")?.addEventListener("click", () =>
      ecranPieces(session, () => ecranDossiers({ session, sortie }), surSessionPerdue)
    );
    app.querySelectorAll<HTMLButtonElement>("[data-id]").forEach((b) => {
      b.addEventListener("click", () => ecranDossier({ session, sortie }, b.dataset.id!));
    });
  };

  let dernier: Dossier[] | null = null;
  const actualiser = async () => {
    try {
      const dossiers = await chargerDossiers();
      if (!estEcranCourant(numero)) return;
      const s = JSON.stringify([dossiers, nombreEnAttente(), dossiers.filter(d=>conflitDossier(d.id)).map(d=>d.id)]);
      dernier = dossiers;
      if (s === signature) return;
      signature = s;
      const copieDu = copieServie();
      dessiner(dossiers, copieDu ? `Base centrale · ${libelleCopie(copieDu)}` : `Base centrale · à jour à ${new Date().toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}`);
    } catch (e) {
      const message = messageErreur(e);
      if (!estEcranCourant(numero)) return;
      signature = "";
      dessiner(dernier, "Base centrale", message);
    }
  };

  dessiner(null, "Connexion à la base centrale…");
  void actualiser();
  actualiserRegulierement(numero, () => void actualiser());
}

// --- Détail --------------------------------------------------------------------

function ligne(libelle: string, valeur: string | number | null | undefined): string {
  const v = valeur === null || valeur === undefined || valeur === "" ? "—" : String(valeur);
  return `<div class="ligne"><span>${echapper(libelle)}</span><span>${echapper(v)}</span></div>`;
}

function blocIdentite(d: Dossier): string {
  return `
    <div class="bloc">
      <div class="client">${echapper(d.nom)} ${echapper(d.prenoms)}</div>
      <div class="client__meta">${echapper(d.reference)} · ${echapper(d.agence)} · ${etat(d.statut)}</div>
      <div style="margin-top:10px;">
        ${ligne("Date de naissance", d.date_naissance ? new Date(d.date_naissance).toLocaleDateString("fr-FR") : null)}
        ${ligne("NPI", d.npi)}
      </div>
    </div>`;
}

function blocLecture(d: Dossier): string {
  return `
    ${d.type_membre === "morale" ? `<div class="bloc">
      <div class="bloc__titre">Personne morale</div>
      ${ligne("Raison sociale", d.raison_sociale ?? null)}
      ${ligne("Forme juridique", d.forme_juridique ?? null)}
      ${ligne("RCCM / récépissé", d.rccm ?? null)}
      ${ligne("IFU", d.ifu ?? null)}
      ${ligne("Siège social", d.siege_social ?? null)}
      ${ligne("Représentant légal", [d.representant_nom, d.representant_fonction].filter(Boolean).join(" · ") || null)}
      ${ligne("Statuts vus", d.statuts_vus ? "Oui" : "Non")}
      ${ligne("Bénéficiaires effectifs", (d.beneficiaires ?? []).map((b) => `${b.nom}${b.part !== null ? ` (${b.part} %)` : b.controle ? ` (${b.controle})` : ""}${b.ppe ? " · PPE" : ""}`).join(" ; ") || "Aucun déclaré")}
    </div>` : ""}
    <div class="bloc">
      <div class="bloc__titre">Compléments</div>
      ${ligne("Pièce d'identité", [d.type_piece, d.numero_piece].filter(Boolean).join(" ") || null)}
      ${ligne("Original de la pièce vu", d.piece_identite_vue ? "Oui" : "Non")}
      ${ligne("Justificatif de domicile vu", d.justificatif_domicile_vu ? "Oui" : "Non")}
      ${ligne("Téléphone", d.telephone)}
      ${ligne("Adresse", d.adresse)}
      ${ligne("Profession", d.profession)}
      ${ligne("Employeur", d.employeur)}
      ${ligne("Revenu mensuel déclaré", d.revenu_mensuel_declare === null ? null : formaterFCFA(Number(d.revenu_mensuel_declare)))}
      ${
        d.sans_mandataire
          ? ligne("Mandataire", "Aucun (déclaré)")
          : ligne("Mandataire", [d.mandataire_nom, d.mandataire_lien, d.mandataire_npi].filter(Boolean).join(" · ") || null)
      }
      ${ligne("PPE", !d.ppe_reponse ? "Question non posée" : d.ppe_reponse === "non" ? "Non (déclaré)"
        : `${REPONSES_PPE[d.ppe_reponse]} : ${[d.ppe_personne, d.ppe_lien && `(${d.ppe_lien})`, d.ppe_fonction, d.ppe_organisme].filter(Boolean).join(" ")}`)}
    </div>
    <div class="bloc">
      <div class="bloc__titre">Suivi</div>
      ${ligne("Dernière saisie", d.modifie_par_nom ? `${d.modifie_par_nom}${d.modifie_le ? `, ${dateHeure(d.modifie_le)}` : ""}` : null)}
      ${ligne("Transmission", d.transmis_par_nom ? `${d.transmis_par_nom}${d.transmis_le ? `, ${dateHeure(d.transmis_le)}` : ""}` : null)}
      ${ligne("Décision", d.decide_par_nom ? `${d.statut === "valide" ? "Validé" : "Renvoyé"} par ${d.decide_par_nom}${d.decide_le ? `, ${dateHeure(d.decide_le)}` : ""}` : null)}
      ${d.motif_renvoi ? ligne("Motif du renvoi", d.motif_renvoi) : ""}
    </div>`;
}

function champTexte(id: keyof ComplementsDossier, libelle: string, valeur: string | number | null, attributs = ""): string {
  return `
    <label class="champ" for="${id}">${echapper(libelle)}</label>
    <input class="saisie" id="${id}" value="${echapper(valeur)}" autocomplete="off" ${attributs} />`;
}

function caseACocher(id: keyof ComplementsDossier, libelle: string, coche: boolean): string {
  return `<label class="case"><input type="checkbox" id="${id}" ${coche ? "checked" : ""} /><span>${echapper(libelle)}</span></label>`;
}

/** Une ligne par bénéficiaire effectif : Nom ; NPI ; nationalité ; part % ou contrôle ; PPE (oui/non). */
function beneficiairesEnTexte(liste: BeneficiaireEffectif[] | undefined): string {
  return (liste ?? [])
    .map((b) => [b.nom, b.npi, b.nationalite, b.part !== null ? String(b.part) : b.controle, b.ppe ? "oui" : "non"].join(" ; "))
    .join("\n");
}

function beneficiairesDepuisTexte(texte: string): BeneficiaireEffectif[] | string {
  const liste: BeneficiaireEffectif[] = [];
  for (const [i, brut] of texte.split("\n").map((l) => l.trim()).filter(Boolean).entries()) {
    const [nom = "", npi = "", nationalite = "", partOuControle = "", ppe = ""] = brut.split(";").map((x) => x.trim());
    const nombre = partOuControle.replace(",", ".").replace("%", "").trim();
    const estPart = /^\d+(\.\d+)?$/.test(nombre);
    if (estPart && Number(nombre) > 100) return `Bénéficiaire ${i + 1} : la part doit être comprise entre 0 et 100.`;
    liste.push({
      nom, npi, nationalite,
      part: estPart ? Number(nombre) : null,
      controle: estPart ? "" : partOuControle,
      ppe: /^(oui|o|yes|1)$/i.test(ppe),
    });
  }
  return liste;
}

function blocMorale(d: Dossier): string {
  return `
    <div class="bloc">
      <div class="bloc__titre">Personne morale</div>
      ${champTexte("raison_sociale", "Raison sociale", d.raison_sociale ?? null)}
      ${champTexte("forme_juridique", "Forme juridique (association, GIE, SARL…)", d.forme_juridique ?? null)}
      ${champTexte("rccm", "N° RCCM ou de récépissé", d.rccm ?? null, 'autocapitalize="characters"')}
      ${champTexte("ifu", "IFU (facultatif)", d.ifu ?? null)}
      ${champTexte("siege_social", "Siège social", d.siege_social ?? null)}
      ${champTexte("representant_nom", "Représentant légal : nom et prénoms", d.representant_nom ?? null)}
      ${champTexte("representant_fonction", "Représentant légal : fonction", d.representant_fonction ?? null)}
      ${caseACocher("statuts_vus", "J'ai vu les statuts et la pièce d'immatriculation", d.statuts_vus ?? false)}
    </div>
    <div class="bloc">
      <div class="bloc__titre">Bénéficiaires effectifs</div>
      <label class="champ" for="beneficiaires">Un par ligne : Nom ; NPI ; nationalité ; part en % (ou contrôle exercé) ; PPE oui/non</label>
      <textarea class="saisie" id="beneficiaires" rows="4" placeholder="HOUNKPATIN Afiavi ; 1234567890 ; Béninoise ; 40 ; non">${echapper(beneficiairesEnTexte(d.beneficiaires))}</textarea>
      <div class="client__meta" style="margin-top:8px;">Toute personne qui détient plus de 25 % ou contrôle l'entité (loi 2024-01, art. 2).</div>
    </div>`;
}

function formulaire(d: Dossier): string {
  if (d.type_membre === "morale") return blocMorale(d) + formulaireCommun(d, false);
  return formulaireCommun(d, true);
}

function formulaireCommun(d: Dossier, physique: boolean): string {
  return `
    ${physique ? `<div class="bloc">
      <div class="bloc__titre">Pièce d'identité</div>
      <label class="champ" for="type_piece">Type de pièce</label>
      <select class="saisie" id="type_piece">
        ${["", "CIP", "Carte d'identité", "Passeport", "Carte d'électeur"]
          .map((t) => `<option value="${echapper(t)}" ${t === (d.type_piece ?? "") ? "selected" : ""}>${t ? echapper(t) : "Choisir…"}</option>`)
          .join("")}
      </select>
      ${champTexte("numero_piece", "Numéro de la pièce", d.numero_piece, 'autocapitalize="characters"')}
      ${caseACocher("piece_identite_vue", "J'ai vu l'original de la pièce d'identité", d.piece_identite_vue)}
      ${caseACocher("justificatif_domicile_vu", "J'ai vu un justificatif de domicile", d.justificatif_domicile_vu)}
    </div>` : ""}
    <div class="bloc">
      <div class="bloc__titre">Coordonnées et activité</div>
      ${champTexte("telephone", "Téléphone", d.telephone, 'inputmode="tel"')}
      ${champTexte("adresse", "Adresse", d.adresse)}
      ${champTexte("profession", physique ? "Profession" : "Activité", d.profession)}
      ${physique ? champTexte("employeur", "Employeur (facultatif)", d.employeur) : ""}
      ${champTexte("revenu_mensuel_declare", physique ? "Revenu mensuel déclaré (FCFA)" : "Chiffre d'affaires mensuel déclaré (FCFA)", d.revenu_mensuel_declare, 'inputmode="numeric"')}
    </div>
    <div class="bloc">
      <div class="bloc__titre">Mandataire</div>
      ${caseACocher("sans_mandataire", "Le membre ne désigne aucun mandataire", d.sans_mandataire)}
      <div id="zone-mandataire" style="margin-top:12px;" ${d.sans_mandataire ? "hidden" : ""}>
        ${champTexte("mandataire_nom", "Nom et prénoms du mandataire", d.mandataire_nom)}
        ${champTexte("mandataire_npi", "NPI du mandataire", d.mandataire_npi, 'autocapitalize="characters"')}
        ${champTexte("mandataire_lien", "Lien avec le membre (conjoint, frère, associé…)", d.mandataire_lien)}
      </div>
    </div>
    <div class="bloc">
      <div class="bloc__titre">Personne politiquement exposée</div>
      <label class="champ" for="ppe_reponse">Le membre, un membre de sa famille ou un proche associé exerce-t-il, ou a-t-il exercé, une fonction publique importante ?</label>
      <select class="saisie" id="ppe_reponse">
        <option value="" ${d.ppe_reponse ? "" : "selected"}>Choisir…</option>
        ${(Object.keys(REPONSES_PPE) as ReponsePpe[]).map((k) => `<option value="${k}" ${d.ppe_reponse === k ? "selected" : ""}>${echapper(REPONSES_PPE[k])}</option>`).join("")}
      </select>
      <div id="zone-ppe" style="margin-top:12px;" ${d.ppe_reponse && d.ppe_reponse !== "non" ? "" : "hidden"}>
        ${champTexte("ppe_fonction", "Fonction exercée (ministre, député, directeur général…)", d.ppe_fonction)}
        ${champTexte("ppe_organisme", "Organisme (ministère, entreprise publique, parti…)", d.ppe_organisme)}
        <div id="zone-ppe-proche" ${d.ppe_reponse === "lui_meme" ? "hidden" : ""}>
          ${champTexte("ppe_personne", "Nom de la personne exposée", d.ppe_personne)}
          ${champTexte("ppe_lien", "Lien avec le membre (père, épouse, associé…)", d.ppe_lien)}
        </div>
      </div>
      <div class="client__meta" style="margin-top:8px;">Une réponse « oui » ne bloque pas l'ouverture : la conformité examine le cas.</div>
    </div>`;
}

function lireFormulaire(): ComplementsDossier | string {
  const texte = (id: string) => {
    const champ = app.querySelector(`#${id}`) as HTMLInputElement | HTMLSelectElement | null;
    const v = champ?.value.trim() ?? "";
    return v === "" ? null : v;
  };
  const coche = (id: string) => (app.querySelector(`#${id}`) as HTMLInputElement | null)?.checked ?? false;
  const zoneBenef = app.querySelector<HTMLTextAreaElement>("#beneficiaires");
  let morale: Partial<ComplementsDossier> = {};
  if (zoneBenef) {
    const beneficiaires = beneficiairesDepuisTexte(zoneBenef.value);
    if (typeof beneficiaires === "string") return beneficiaires;
    morale = {
      raison_sociale: texte("raison_sociale"), forme_juridique: texte("forme_juridique"), rccm: texte("rccm"),
      ifu: texte("ifu"), siege_social: texte("siege_social"), representant_nom: texte("representant_nom"),
      representant_fonction: texte("representant_fonction"), statuts_vus: coche("statuts_vus"), beneficiaires,
    };
  }
  const revenuBrut = (texte("revenu_mensuel_declare") ?? "").replace(/[\s  .]/g, "");
  if (revenuBrut && !/^\d+$/.test(revenuBrut)) return "Le revenu mensuel doit être un nombre entier de FCFA.";
  const sansMandataire = coche("sans_mandataire");
  const ppe = texte("ppe_reponse") as ReponsePpe | null;
  return {
    type_piece: texte("type_piece"),
    numero_piece: texte("numero_piece"),
    piece_identite_vue: coche("piece_identite_vue"),
    justificatif_domicile_vu: coche("justificatif_domicile_vu"),
    telephone: texte("telephone"),
    adresse: texte("adresse"),
    profession: texte("profession"),
    employeur: texte("employeur"),
    revenu_mensuel_declare: revenuBrut ? Number(revenuBrut) : null,
    sans_mandataire: sansMandataire,
    mandataire_nom: sansMandataire ? null : texte("mandataire_nom"),
    mandataire_npi: sansMandataire ? null : texte("mandataire_npi"),
    mandataire_lien: sansMandataire ? null : texte("mandataire_lien"),
    ppe_reponse: ppe,
    ppe_fonction: ppe && ppe !== "non" ? texte("ppe_fonction") : null,
    ppe_organisme: ppe && ppe !== "non" ? texte("ppe_organisme") : null,
    ppe_personne: ppe === "famille" || ppe === "proche" ? texte("ppe_personne") : null,
    ppe_lien: ppe === "famille" || ppe === "proche" ? texte("ppe_lien") : null,
    ...morale,
  };
}

function ecranDossier(options: OptionsListe, id: string, message = "") {
  const numero = nouvelEcran();
  const { session } = options;
  const retour = () => ecranDossiers(options);

  app.innerHTML = `
    <div class="ecran">
      <div class="barre"><button class="barre__retour" id="retour">← Dossiers</button></div>
      <div class="corps"><div class="compteur">Chargement du dossier…</div></div>
    </div>`;
  app.querySelector("#retour")!.addEventListener("click", retour);

  const dessiner = (d: Dossier, info: string, erreur = "") => {
    const conflit = session.role === "front" && conflitDossier(d.id);
    const differences = conflit ? Object.entries(conflit.parametres.p_champs ?? {}).filter(([k,v]) =>
      k in d && d[k as keyof Dossier] !== v) : [];
    const modifiable = session.role === "front" && (d.statut === "a_completer" || d.statut === "renvoye");
    const aDecider = session.role === "conformite" && d.statut === "transmis";
    app.innerHTML = `
      <div class="ecran">
        <div class="barre">
          <button class="barre__retour" id="retour">← Dossiers</button>
          ${etat(d.statut)}
        </div>
        <div class="corps">
          ${info ? `<div class="info">${echapper(info)}</div>` : ""}
          ${erreur ? `<div class="erreur">${echapper(erreur)}</div>` : ""}
          ${d.statut === "renvoye" && modifiable ? `<div class="erreur">Renvoyé par ${echapper(d.decide_par_nom)} : ${echapper(d.motif_renvoi)}</div>` : ""}
          ${blocIdentite(d)}
          ${conflit ? `<div class="erreur">Saisie locale refusée. Le formulaire affiche la version centrale. Reportez les valeurs à garder puis retirez la copie avant de sauvegarder.
            ${differences.map(([k,v])=>`<p><strong>${echapper(k.replace(/_/g," "))}</strong> · téléphone ${echapper(String(v??"—"))} · centrale ${echapper(String(d[k as keyof Dossier]??"—"))}</p>`).join("") || "<p>Valeurs identiques.</p>"}
            <button class="btn" id="ecarter-copie">Retirer la copie locale</button></div>` : ""}
          ${
            modifiable
              ? `${formulaire(d)}
                 <div class="bloc">
                   <div class="bloc__titre">Reste à fournir</div>
                   ${
                     d.vigie_manquants.length
                       ? d.vigie_manquants.map((m) => `<div class="motif"><span>•</span><span>${echapper(m)}</span></div>`).join("")
                       : `<div class="motif"><span>✓</span><span>Dossier complet, prêt à transmettre.</span></div>`
                   }
                 </div>
                 <div style="display:grid;gap:8px;">
                   <button class="btn btn--primaire" id="enregistrer">Enregistrer</button>
                   <button class="btn" id="transmettre">Enregistrer et transmettre à la conformité</button>
                 </div>`
              : blocLecture(d)
          }
          ${
            aDecider
              ? `<div class="bloc">
                   <div class="bloc__titre">Votre décision</div>
                   <label class="champ" for="motif">Motif (obligatoire pour un renvoi)</label>
                   <textarea class="saisie" id="motif" placeholder="Ex. : justificatif de domicile illisible"></textarea>
                   <div style="display:grid;gap:8px;">
                     <button class="btn btn--primaire" id="valider">Valider le dossier</button>
                     <button class="btn btn--danger" id="renvoyer">Renvoyer au front officer</button>
                   </div>
                 </div>`
              : ""
          }
        </div>
      </div>`;
    app.querySelector("#retour")!.addEventListener("click", retour);

    const occupe = (b: boolean) => app.querySelectorAll<HTMLButtonElement>(".btn").forEach((x) => (x.disabled = b));
    // Recharge depuis le serveur : c'est lui qui dit ce qui manque encore.
    const recharger = async (texteInfo: string) => {
      let frais;
      try {
        frais = await chargerDossier(d.id);
      } catch {
        if (!estEcranCourant(numero)) return;
        app.innerHTML = `<div class="corps"><p>${echapper(texteInfo)}</p>
          <p>Confirmation reçue, mais relecture impossible. Ne répétez pas cette action.</p>
          <button class="btn" id="liste">Revenir aux dossiers</button></div>`;
        app.querySelector("#liste")!.addEventListener("click", retour);
        return;
      }
      if (!estEcranCourant(numero)) return;
      if (frais) dessiner(frais, texteInfo);
      else retour();
    };
    let enCours = false;
    const tenter = async (tache: () => Promise<void>, saisie?: ComplementsDossier) => {
      if (enCours) return;
      enCours = true;
      occupe(true);
      try {
        await tache();
      } catch (e) {
        const texte = messageErreur(e);
        if (!estEcranCourant(numero)) return;
        // On garde à l'écran ce que la personne vient de saisir.
        dessiner(saisie ? { ...d, ...saisie } : d, "", texte);
      }
    };

    app.querySelector("#ecarter-copie")?.addEventListener("click", ev => {
      if (confirm("Retirer définitivement la copie locale ? Les champs à l’écran restent inchangés.")) {
        if (retirerConflit(d.id)) (ev.currentTarget as HTMLElement).parentElement?.remove();
        else alert("Stockage indisponible.");
      }
    });
    if (modifiable) {
      app.querySelector<HTMLInputElement>("#sans_mandataire")!.addEventListener("change", (e) => {
        app.querySelector<HTMLElement>("#zone-mandataire")!.hidden = (e.target as HTMLInputElement).checked;
      });
      app.querySelector<HTMLSelectElement>("#ppe_reponse")!.addEventListener("change", (e) => {
        const r = (e.target as HTMLSelectElement).value;
        app.querySelector<HTMLElement>("#zone-ppe")!.hidden = !r || r === "non";
        app.querySelector<HTMLElement>("#zone-ppe-proche")!.hidden = r === "lui_meme";
      });
      const soumettre = (transmettre: boolean) => {
        const saisie = lireFormulaire();
        if (typeof saisie === "string") {
          dessiner(d, "", saisie);
          return;
        }
        void tenter(async () => {
          if (dossierEnAttente(d.id)) throw new Error("Une saisie attend déjà pour ce dossier. Vérifiez son envoi avant toute nouvelle modification.");
          const parametres = {p_dossier:d.id, p_version:d.modifie_le, p_decision:d.decide_le, p_champs:saisie, p_transmettre:transmettre};
          try {
            await enregistrerDossier(parametres);
          } catch (e) {
            if (!(e instanceof ErreurCentrale && e.nature === "reseau")) throw e;
            // Pas de réseau : la saisie attend sur le téléphone et partira
            // seule au retour du réseau (attente.ts).
            const ref = `Dossier ${d.reference}`;
            const gardee = mettreEnAttente(
              { fonction: "vigie_saisir_dossier", parametres, libelle: ref }, undefined,
              session.identifiant,
            );
            if (!gardee) throw new Error("Saisie non sauvegardée. Vérifiez la session et l’espace disponible avant de quitter cet écran.");
            if (!estEcranCourant(numero)) return;
            dessiner({ ...d, ...saisie }, transmettre
              ? "Pas de réseau : la saisie et la transmission sont gardées sur ce téléphone. Elles partiront toutes seules dès le retour du réseau."
              : "Pas de réseau : la saisie est gardée sur ce téléphone. Elle partira toute seule dès le retour du réseau.");
            return;
          }
          if (transmettre) {
            await recharger("Dossier transmis à la conformité. Il n'est plus modifiable.");
          } else {
            await recharger("Enregistré.");
          }
        }, saisie);
      };
      app.querySelector("#enregistrer")!.addEventListener("click", () => soumettre(false));
      app.querySelector("#transmettre")!.addEventListener("click", () => soumettre(true));
    }

    if (aDecider) {
      const motif = () => (app.querySelector("#motif") as HTMLTextAreaElement).value.trim();
      app.querySelector("#valider")!.addEventListener("click", () => {
        void tenter(async () => {
          await deciderDossier(d.id, "valide", null);
          await recharger("Dossier validé. Décision portée au journal.");
        });
      });
      app.querySelector("#renvoyer")!.addEventListener("click", () => {
        if (!motif()) {
          dessiner(d, "", "Indiquez le motif du renvoi.");
          return;
        }
        const m = motif();
        void tenter(async () => {
          await deciderDossier(d.id, "renvoye", m);
          await recharger("Dossier renvoyé au front officer.");
        });
      });
    }
  };

  void (async () => {
    try {
      const d = await chargerDossier(id);
      if (!estEcranCourant(numero)) return;
      if (d) dessiner(d, message);
      else retour();
    } catch (e) {
      const texte = messageErreur(e);
      if (!estEcranCourant(numero)) return;
      app.querySelector(".corps")!.innerHTML = `<div class="erreur">${echapper(texte)}</div>`;
    }
  })();
}
