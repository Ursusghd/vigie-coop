// Déclaration de Soupçon — formulaire officiel CENTIF-BENIN (article 79 de la
// loi n°2018-17 du 25 juillet 2018), condensé pour un écran de téléphone.
// Pré-remplie depuis l'alerte et la fiche d'analyse qui la précède, entièrement
// modifiable, exportée via l'impression du navigateur. Jamais transmise
// automatiquement : l'agent dépose lui-même le PDF obtenu à la CENTIF.

import type { Alerte } from "./data";
import type { Session } from "./auth";
import { tracerActe } from "./central";
import { imprimerDocument } from "./natif";

interface DeclarationMobile {
  secteurActivite: string;
  numeroIfu: string;
  libelleOrganisme: string;
  adresseComplete: string;
  ville: string;
  telephoneOrganisme: string;
  nomDeclarant: string;
  prenomsDeclarant: string;
  fonctionDeclarant: string;
  telephoneDeclarant: string;
  dateDeclaration: string;
  referenceInterne: string;
  datePeriode: string;
  natureOperation: string;
  nombreOperations: string;
  lieu: string;
  montant: string;
  devise: string;
  indices: Record<string, boolean>;
  autresMotifs: string;
  nomClient: string;
  numeroCompte: string;
  activiteProfessionnelle: string;
  personneMorale: string;
  elementsCles: string;
  typeClient: string;
  liensExistants: string;
  descriptionAnalyse: string;
  faitA: string;
  dateSignature: string;
}

const LIBELLES_INDICES: [string, string][] = [
  ["suspicionSommesInhabituelles", "Suspicion portant sur des sommes ou opérations inhabituelles"],
  ["transfertSuiviRetraits", "Transfert important suivi immédiatement de retraits/transferts"],
  ["disproportionChiffreAffaires", "Disproportion entre le chiffre d'affaires déclaré et les opérations"],
  ["changeFauxDocuments", "Autorisations de change justifiées par de faux documents commerciaux"],
  ["fractionnementOperations", "Fractionnement des opérations sous le seuil d'identification"],
  ["douteIdentiteBeneficiaire", "Doute sur l'identité du donneur d'ordre ou du bénéficiaire effectif"],
  ["fauxBillets", "Détection de faux billets ou de billets maculés"],
  ["absenceCorrespondanceObjetSocial", "Absence de correspondance entre l'objet social et l'activité"],
  ["arretBrusqueSurDemandePieces", "Arrêt brusque des opérations lors d'une demande de pièces"],
  ["moyensConfortablesSansRevenus", "Moyens de subsistance confortables sans revenus connus"],
  ["depotsInexpliquesOng", "Dépôts inexpliqués par des membres d'ONG ou œuvres caritatives"],
  ["chequesGainsDeJeux", "Remise de chèques représentant un « gain de jeux »"],
  ["personneGelDeFonds", "Personne ou entité concernée par une procédure de gel de fonds"],
  ["lienPaysARisque", "Opérations liées à des pays à haut risque ou non coopératifs"],
  ["portefeuilleSansRapportRevenus", "Portefeuille de titres sans rapport avec les revenus connus"],
  ["primeUniqueHorsProportion", "Prime unique hors de proportion avec les revenus du souscripteur"],
  ["resiliationBrusqueSansSouciPenalites", "Résiliation brusque d'un contrat sans souci des pénalités"],
  ["achatsImmobiliersImportants", "Achats successifs de biens immobiliers importants en espèces/chèques"],
  ["montagesJuridiquesSuccessifs", "Montages juridiques successifs de sociétés de valeurs importantes"],
  ["prisePaticipationSocieteEnFaillite", "Prise de participation ou acquisition de sociétés en faillite"],
];

const brouillons = new Map<string, DeclarationMobile>();

function aujourdhui(): string {
  return new Date().toLocaleDateString("fr-FR");
}

function indicesInitiaux(texte: string): Record<string, boolean> {
  const t = texte.toLowerCase();
  const valeurs: Record<string, boolean> = {};
  for (const [id] of LIBELLES_INDICES) valeurs[id] = false;
  valeurs.suspicionSommesInhabituelles = /inhabituel/.test(t);
  valeurs.fractionnementOperations = /fraction/.test(t);
  valeurs.douteIdentiteBeneficiaire = /aucun lien familial|doute/.test(t);
  valeurs.lienPaysARisque = /pays|juridiction/.test(t);
  valeurs.personneGelDeFonds = /sanction|gel de fonds/.test(t);
  return valeurs;
}

function brouillonInitial(session: Session, alerte: Alerte): DeclarationMobile {
  return {
    secteurActivite: "Établissement de microfinance",
    numeroIfu: "",
    libelleOrganisme: "FECECAM-BENIN",
    adresseComplete: "",
    ville: "",
    telephoneOrganisme: "",
    nomDeclarant: session.nom,
    prenomsDeclarant: "",
    fonctionDeclarant: "Agent de conformité",
    telephoneDeclarant: "",
    dateDeclaration: aujourdhui(),
    referenceInterne: alerte.id,
    datePeriode: "",
    natureOperation: alerte.categorie,
    nombreOperations: String(alerte.motifs.length || 1),
    lieu: "",
    montant: `${alerte.montant.toLocaleString("fr-FR")}`,
    devise: "FCFA",
    indices: indicesInitiaux(`${alerte.fondement} ${alerte.motifs.join(" ")}`),
    autresMotifs: "",
    nomClient: alerte.client,
    numeroCompte: alerte.comptes,
    activiteProfessionnelle: "",
    personneMorale: "",
    elementsCles: alerte.fondement,
    typeClient: "habituel",
    liensExistants: "",
    descriptionAnalyse: `${alerte.fondement} ${alerte.motifs.join(" ; ")}`,
    faitA: "",
    dateSignature: aujourdhui(),
  };
}

function obtenirBrouillon(session: Session, alerte: Alerte): DeclarationMobile {
  if (!brouillons.has(alerte.id)) brouillons.set(alerte.id, brouillonInitial(session, alerte));
  return brouillons.get(alerte.id)!;
}

function echapper(t: string): string {
  return t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

export function ecranDeclaration(session: Session, alerte: Alerte, retour: () => void) {
  const app = document.getElementById("app")!;
  const d = obtenirBrouillon(session, alerte);

  function champ(id: keyof DeclarationMobile, label: string): string {
    return `<label class="champ" for="d-${id}">${label}</label>
      <input class="saisie" id="d-${id}" value="${echapper(String(d[id]))}" />`;
  }

  function zone(id: keyof DeclarationMobile, label: string): string {
    return `<label class="champ" for="d-${id}">${label}</label>
      <textarea class="saisie" id="d-${id}" rows="4" style="min-height:88px;">${echapper(String(d[id]))}</textarea>`;
  }

  function choix(id: keyof DeclarationMobile, label: string, options: { v: string; l: string }[]): string {
    return `<label class="champ" for="d-${id}">${label}</label>
      <select class="saisie" id="d-${id}">
        ${options.map((o) => `<option value="${o.v}" ${d[id] === o.v ? "selected" : ""}>${o.l}</option>`).join("")}
      </select>`;
  }

  app.innerHTML = `
    <div class="ecran">
      <div class="barre no-print">
        <button class="barre__retour" id="retour">← Fiche d'analyse</button>
        <div class="barre__titre">Déclaration CENTIF</div>
      </div>
      <div class="corps no-print">
        <div class="bloc" style="background:var(--accent-50);border-color:var(--accent-100);">
          <div style="font-size:12px;color:var(--accent-800);">Article 79, loi n°2018-17 — projet modifiable, jamais transmis automatiquement.</div>
        </div>

        <div class="bloc"><div class="bloc__titre">Organisme déclarant</div>
          ${champ("libelleOrganisme", "Libellé de l'organisme")}
          ${champ("secteurActivite", "Secteur d'activité")}
          ${champ("numeroIfu", "Numéro IFU")}
          ${champ("adresseComplete", "Adresse complète")}
          ${champ("ville", "Ville")}
          ${champ("telephoneOrganisme", "Téléphone")}
        </div>

        <div class="bloc"><div class="bloc__titre">Personne physique déclarante</div>
          ${champ("nomDeclarant", "Nom")}
          ${champ("prenomsDeclarant", "Prénoms")}
          ${champ("fonctionDeclarant", "Fonction")}
          ${champ("telephoneDeclarant", "Téléphone")}
        </div>

        <div class="bloc"><div class="bloc__titre">Informations générales</div>
          ${champ("dateDeclaration", "Date de la déclaration")}
          ${champ("referenceInterne", "Référence interne")}
        </div>

        <div class="bloc"><div class="bloc__titre">Détails de l'opération suspecte</div>
          ${champ("datePeriode", "Date ou période")}
          ${champ("natureOperation", "Nature de l'opération")}
          ${champ("nombreOperations", "Nombre d'opérations")}
          ${champ("lieu", "Lieu")}
          <div style="display:flex;gap:8px;">
            <div style="flex:1;">${champ("montant", "Montant")}</div>
            <div style="flex:1;">${champ("devise", "Devise")}</div>
          </div>
        </div>

        <div class="bloc"><div class="bloc__titre">Indices de soupçon (GAFI)</div>
          ${LIBELLES_INDICES.map(
            ([id, libelle]) => `<label class="case"><input type="checkbox" id="i-${id}" ${d.indices[id] ? "checked" : ""} /><span>${libelle}</span></label>`
          ).join("")}
          ${champ("autresMotifs", "Autres motifs, à préciser")}
        </div>

        <div class="bloc"><div class="bloc__titre">Identification de la personne physique</div>
          ${champ("nomClient", "Nom et prénoms")}
          ${champ("numeroCompte", "Numéro de compte")}
          ${champ("activiteProfessionnelle", "Activité professionnelle")}
        </div>

        <div class="bloc"><div class="bloc__titre">Personne morale (si applicable)</div>
          ${zone("personneMorale", "Raison sociale, forme juridique, IFU — laisser vide si aucune")}
        </div>

        <div class="bloc"><div class="bloc__titre">Relations d'affaires</div>
          ${zone("elementsCles", "Éléments clés de la relation")}
          ${choix("typeClient", "Type de client", [
            { v: "occasionnel", l: "Occasionnel" },
            { v: "habituel", l: "Habituel" },
            { v: "connu", l: "Connu du déclarant" },
            { v: "termine", l: "Relation terminée" },
          ])}
        </div>

        <div class="bloc"><div class="bloc__titre">Personnes impliquées</div>
          ${zone("liensExistants", "Liens existants entre les personnes impliquées")}
        </div>

        <div class="bloc"><div class="bloc__titre">Description / Analyse</div>
          ${zone("descriptionAnalyse", "Décrire tous les éléments identifiant clairement le soupçon")}
        </div>

        <div class="bloc"><div class="bloc__titre">Signature</div>
          ${champ("faitA", "Fait à")}
          ${champ("dateSignature", "Le")}
        </div>

        <button class="btn btn--primaire" id="exporter">Exporter en PDF</button>
      </div>
      <div class="imprimable">${rendreImprimable(d, alerte)}</div>
    </div>
  `;

  function lire() {
    const val = (id: string) => app.querySelector<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(`#d-${id}`)?.value ?? "";
    (Object.keys(d) as (keyof DeclarationMobile)[]).forEach((id) => {
      if (id === "indices") return;
      (d as any)[id] = val(id);
    });
    for (const [id] of LIBELLES_INDICES) {
      d.indices[id] = app.querySelector<HTMLInputElement>(`#i-${id}`)?.checked ?? false;
    }
  }

  app.querySelector("#retour")!.addEventListener("click", () => {
    lire();
    retour();
  });
  app.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>("input, textarea, select").forEach((el) => {
    const evt = el.tagName === "SELECT" || (el as HTMLInputElement).type === "checkbox" ? "change" : "input";
    el.addEventListener(evt, lire);
  });
  app.querySelector("#exporter")!.addEventListener("click", () => {
    lire();
    app.querySelector(".imprimable")!.innerHTML = rendreImprimable(d, alerte);
    tracerActe("impression_document", `alerte:${alerte.id}`, "Déclaration de soupçon CENTIF");
    imprimerDocument("Déclaration de soupçon CENTIF");
  });
}

function rendreImprimable(d: DeclarationMobile, alerte: Alerte): string {
  const c = (v: boolean) => (v ? "☑" : "☐");
  return `
    <h1>CELLULE NATIONALE DE TRAITEMENT DES INFORMATIONS FINANCIERES</h1>
    <p>A envoyer à : CENTIF-BENIN, Lot 40 C4 Zone Résidentielle ZONGO, 01 BP 8255 Cotonou</p>
    <h2>DECLARATION DE SOUPCON</h2>
    <p>Article 79 de la loi n°2018-17 du 25 juillet 2018 relative à la LBC/FT en République du Bénin</p>

    <h3>Organisme déclarant</h3>
    <p>${echapper(d.libelleOrganisme)}<br>${echapper(d.secteurActivite)} — IFU ${echapper(d.numeroIfu)}<br>
    ${echapper(d.adresseComplete)}, ${echapper(d.ville)}<br>Tél. ${echapper(d.telephoneOrganisme)}</p>

    <h3>Personne physique déclarante</h3>
    <p>${echapper(d.nomDeclarant)} ${echapper(d.prenomsDeclarant)} — ${echapper(d.fonctionDeclarant)}<br>Tél. ${echapper(d.telephoneDeclarant)}</p>

    <h3>Informations générales</h3>
    <p>Date : ${echapper(d.dateDeclaration)} — Référence interne : ${echapper(d.referenceInterne)}</p>

    <h3>Détails de l'opération suspecte</h3>
    <p>Date ou période : ${echapper(d.datePeriode)}<br>
    Nature : ${echapper(d.natureOperation)} — Nombre d'opérations : ${echapper(d.nombreOperations)}<br>
    Lieu : ${echapper(d.lieu)}<br>
    Montant : ${echapper(d.montant)} ${echapper(d.devise)}</p>

    <h3>Indices de soupçon</h3>
    <p>${LIBELLES_INDICES.map(([id, libelle]) => `${c(d.indices[id])} ${echapper(libelle)}`).join("<br>")}<br>
    Autres motifs : ${echapper(d.autresMotifs || "—")}</p>

    <h3>Identification de la personne physique</h3>
    <p>${echapper(d.nomClient)} — Compte ${echapper(d.numeroCompte)}<br>Activité : ${echapper(d.activiteProfessionnelle || "—")}</p>

    ${d.personneMorale.trim() ? `<h3>Personne morale</h3><p>${echapper(d.personneMorale)}</p>` : ""}

    <h3>Relations d'affaires</h3>
    <p>${echapper(d.elementsCles)}<br>Type de client : ${echapper(d.typeClient)}</p>

    <h3>Personnes impliquées</h3>
    <p>${echapper(d.liensExistants || "—")}</p>

    <h3>Description / Analyse</h3>
    <p>${echapper(d.descriptionAnalyse)}</p>

    <p><strong>Fait à ${echapper(d.faitA)}, le ${echapper(d.dateSignature)}</strong><br>Signature du déclarant : ______________________</p>

    <p style="font-size:11px;color:#555;">Article 82, alinéa 1 et 2 de la loi 2018-17 : cette déclaration est confidentielle.<br>Alerte source : ${echapper(alerte.id)}</p>
  `;
}
