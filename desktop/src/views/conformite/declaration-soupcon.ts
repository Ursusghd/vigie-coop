import { alertes } from "../../data/mock";
import { clientParAlerteId } from "../../data/clients";
import { alerteCourante } from "../../selection";
import { navigate } from "../../router";
import { sessionActive } from "../../auth";
import {
  exporterDeclarationSoupconPdf,
  type CompteImplique,
  type DeclarationSoupconInput,
  type IndicesSoupcon,
  type StatutOperation,
  type SupportUtilise,
  type TypeClient,
  type TypeDeclaration,
} from "../../declaration-soupcon-api";

// Déclaration de Soupçon — reproduit à l'écran le formulaire officiel
// CENTIF-BENIN (article 79 de la loi n°2018-17). Proposée en projet dès
// qu'une fiche d'analyse retient « Déclaration à la CENTIF », pré-remplie
// depuis le dossier, entièrement modifiable avant export — ce document ne
// part jamais seul, l'agent le dépose lui-même à la CENTIF après validation.

const NB_LIGNES_SUPPORTS = 6;
const NB_LIGNES_COMPTES = 7;

function formaterFCFA(montant: number): string {
  return montant.toLocaleString("fr-FR");
}

function aujourdhui(): string {
  return new Date().toLocaleDateString("fr-FR");
}

function ligneVideSupport(): SupportUtilise {
  return { typeSupport: "", reference: "", description: "" };
}

function ligneVideCompte(): CompteImplique {
  return { typeCompte: "", intitule: "", numeroCompte: "" };
}

/** Devine les indices à cocher depuis le texte du dossier : point de départ
 * pour l'agent, jamais une conclusion — chaque case reste à confirmer. */
function indicesDepuisTexte(texte: string): IndicesSoupcon {
  const t = texte.toLowerCase();
  return {
    suspicionSommesInhabituelles: /inhabituel|hors norme|hors baseline/.test(t),
    transfertSuiviRetraits: /virement.*retrait|transfert.*retrait/.test(t),
    disproportionChiffreAffaires: /disproportion|revenu déclaré|hors de proportion/.test(t),
    changeFauxDocuments: /faux document|change/.test(t),
    fractionnementOperations: /fraction/.test(t),
    douteIdentiteBeneficiaire: /doute.*identité|bénéficiaire effectif|homonymie/.test(t),
    fauxBillets: /faux billet/.test(t),
    absenceCorrespondanceObjetSocial: /objet social/.test(t),
    arretBrusqueSurDemandePieces: /refus.*document|arrêt brusque/.test(t),
    moyensConfortablesSansRevenus: /sans revenus connus/.test(t),
    depotsInexpliquesOng: /ong|œuvre caritative|association/.test(t),
    chequesGainsDeJeux: /gain de jeux/.test(t),
    personneGelDeFonds: /gel de fonds|sanctionné|sanctions/.test(t),
    lienPaysARisque: /pays|juridiction|transfrontalier/.test(t),
    portefeuilleSansRapportRevenus: /portefeuille/.test(t),
    primeUniqueHorsProportion: /prime unique/.test(t),
    resiliationBrusqueSansSouciPenalites: /résiliation/.test(t),
    achatsImmobiliersImportants: /immobilier/.test(t),
    montagesJuridiquesSuccessifs: /montage juridique|société écran/.test(t),
    priseParticipationSocieteEnFaillite: /faillite/.test(t),
    autresMotifs: "",
  };
}

function brouillonInitial(): DeclarationSoupconInput | null {
  const id = alerteCourante();
  const alerte = alertes.find((item) => item.id === id);
  if (!alerte) return null;
  const client = clientParAlerteId(alerte.id);
  const session = sessionActive();
  // Personne morale : ses informations vont dans la rubrique société, pas dans
  // celle de la personne physique.
  const societe = client?.societe;
  const personne = societe ? undefined : client;

  const liees = client ? client.transactions.filter((t) => alerte.transactionIds.includes(t.id)) : [];
  const total = liees.reduce((somme, t) => somme + t.somme, 0);
  const dates = liees.map((t) => t.dateHeure.split(" ")[0]);
  const datePeriode = dates.length ? [...new Set(dates)].join(", ") : alerte.declencheeLe;
  const natures = [...new Set(liees.map((t) => t.type))].join(", ");

  const supports: SupportUtilise[] = liees.slice(0, NB_LIGNES_SUPPORTS).map((t) => ({
    typeSupport: t.type,
    reference: t.compteOperant,
    description: `${t.dateHeure} — ${formaterFCFA(t.somme)} FCFA`,
  }));
  while (supports.length < NB_LIGNES_SUPPORTS) supports.push(ligneVideSupport());

  const comptes: CompteImplique[] = (client?.comptes ?? []).slice(0, NB_LIGNES_COMPTES).map((numero) => ({
    typeCompte: "Compte courant",
    intitule: client ? `${client.nom} ${client.prenoms}`.trim() : "",
    numeroCompte: numero,
  }));
  while (comptes.length < NB_LIGNES_COMPTES) comptes.push(ligneVideCompte());

  return {
    alerteId: alerte.id,
    organisme: {
      secteurActivite: "Établissement de microfinance",
      numeroIfu: "",
      libelleOrganisme: "FECECAM-BENIN",
      adresseComplete: "",
      bp: "",
      ville: client?.agenceOuverture ?? "",
      telephone: "",
      email: "",
    },
    declarant: {
      nom: session?.role === "conformite" ? session.nom : "",
      prenoms: "",
      fonction: session?.role === "conformite" ? "Agent de conformité" : "",
      telephone: "",
      email: "",
    },
    informationsGenerales: {
      dateDeclaration: aujourdhui(),
      referenceInterne: alerte.id,
      typeDeclaration: "nouvelle",
      referenceAnterieure: "",
      piecesComplementaires: false,
      listePieces: "",
    },
    detailsOperation: {
      statut: "executee",
      dateStatut: dates[dates.length - 1] ?? "",
      motifDeclaration: alerte.fondement,
      datePeriode,
      natureOperation: natures,
      nombreOperations: String(liees.length),
      lieu: client?.agenceOuverture ?? "",
      montant: liees.length ? formaterFCFA(total) : "",
      devise: "FCFA",
      supports,
    },
    indices: indicesDepuisTexte(`${alerte.explication} ${alerte.motifs.join(" ")} ${alerte.fondement}`),
    personnePhysique: {
      nom: societe ? "" : (personne?.nom ?? alerte.client),
      prenoms: personne?.prenoms ?? "",
      pere: "",
      mere: "",
      dateNaissance: client?.dateNaissance ?? "",
      lieuNaissance: client?.lieuNaissance ?? "",
      nationalite: client?.nationalite ?? "",
      situationMatrimoniale: "",
      conjoint: "",
      activiteProfessionnelle: personne?.profession ?? "",
      employeur: "",
      document: {
        typeDocument: client?.typePiece ?? "",
        numero: client?.numeroPiece ?? "",
        valideDu: "",
        valideAu: "",
        delivrePar: "",
      },
      adresse: personne?.adresse ?? "",
      bp: "",
      domicile: personne?.adresse ?? "",
      telephone: personne?.telephone ?? "",
      fax: "",
      mobile: "",
      email: "",
    },
    personneMorale: {
      raisonSociale: societe ? client!.nom : "",
      sigle: "",
      formeJuridique: societe?.formeJuridique ?? "",
      numeroIfu: "",
      registreCommerce: societe?.rccm ?? "",
      dateInscription: "",
      secteurActivite: societe ? client!.activite : "",
      adresse: societe ? client!.adresse : "",
      bp: "",
      siegeSocial: "",
      telephone: "",
      fax: "",
      mobile: "",
      email: "",
      siteWeb: "",
    },
    dirigeant: {
      nom: "",
      prenoms: "",
      pere: "",
      mere: "",
      qualite: "",
      dateNaissance: "",
      lieuNaissance: "",
      nationalite: "",
      situationMatrimoniale: "",
      conjoint: "",
      activiteProfessionnelle: "",
      employeur: "",
      document: { typeDocument: "", numero: "", valideDu: "", valideAu: "", delivrePar: "" },
    },
    relations: {
      elementsCles: client ? `${client.objetRelation}. Segment : ${client.profil.segment}.` : "",
      typeClient: "habituel",
      dateEntreeRelation: client?.dateEntreeRelation ?? "",
      dateArretRelation: "",
    },
    personnesImpliquees: {
      personnesPhysiquesConcernees: !societe,
      nombrePhysiques: societe ? "0" : "1",
      personnesMoralesConcernees: !!societe,
      nombreMorales: societe ? "1" : "0",
      comptes,
      liensExistants: "",
      autresInformations: "",
    },
    descriptionAnalyse: alerte.explication,
    faitA: client?.agenceOuverture ?? "",
    dateSignature: aujourdhui(),
  };
}

function echapper(texte: string): string {
  return texte.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

const INDICES_LIBELLES: { id: keyof IndicesSoupcon; label: string }[] = [
  { id: "suspicionSommesInhabituelles", label: "Suspicion portant sur des sommes ou opérations inhabituelles" },
  { id: "transfertSuiviRetraits", label: "Transfert important de fonds suivi immédiatement de retraits/transferts" },
  { id: "disproportionChiffreAffaires", label: "Disproportion excessive entre le chiffre d'affaires déclaré et les opérations" },
  { id: "changeFauxDocuments", label: "Autorisations de change justifiées par de faux documents commerciaux" },
  { id: "fractionnementOperations", label: "Fractionnement des opérations sous le seuil d'identification" },
  { id: "douteIdentiteBeneficiaire", label: "Doute sur l'identité du donneur d'ordre ou du bénéficiaire effectif" },
  { id: "fauxBillets", label: "Détection de faux billets ou de billets maculés" },
  { id: "absenceCorrespondanceObjetSocial", label: "Absence de correspondance entre l'objet social et l'activité générant les fonds" },
  { id: "arretBrusqueSurDemandePieces", label: "Arrêt brusque des opérations lors d'une demande de pièces justificatives" },
  { id: "moyensConfortablesSansRevenus", label: "Moyens de subsistance confortables sans revenus connus" },
  { id: "depotsInexpliquesOng", label: "Dépôts en espèces inexpliqués par des membres d'ONG ou œuvres caritatives" },
  { id: "chequesGainsDeJeux", label: "Remise de chèques importants représentant un « gain de jeux »" },
  { id: "personneGelDeFonds", label: "Personne ou entité concernée par une procédure de gel de fonds" },
  { id: "lienPaysARisque", label: "Opérations ayant un lien avec des pays à haut risque ou non coopératifs" },
  { id: "portefeuilleSansRapportRevenus", label: "Portefeuille de titres sans rapport avec les revenus connus" },
  { id: "primeUniqueHorsProportion", label: "Prime unique hors de proportion avec les revenus du souscripteur" },
  { id: "resiliationBrusqueSansSouciPenalites", label: "Résiliation brusque d'un contrat sans souci des pénalités" },
  { id: "achatsImmobiliersImportants", label: "Achats successifs de biens immobiliers importants en espèces ou par chèques" },
  { id: "montagesJuridiquesSuccessifs", label: "Montages juridiques successifs de sociétés de valeurs importantes" },
  { id: "priseParticipationSocieteEnFaillite", label: "Prise de participation ou acquisition de sociétés en faillite" },
];

export function renderDeclarationSoupcon(container: HTMLElement) {
  let d = brouillonInitial();
  let message: { texte: string; erreur: boolean } | null = null;
  let exportEnCours = false;

  function champ(chemin: string, label: string): string {
    const valeur = String(lire(chemin) ?? "");
    return `
      <label class="decision-field">${label}
        <input class="login__input" id="champ-${chemin}" value="${echapper(valeur)}" />
      </label>`;
  }

  function zone(chemin: string, label: string, lignes = 3): string {
    const valeur = String(lire(chemin) ?? "");
    return `
      <label class="decision-field">${label}
        <textarea id="champ-${chemin}" rows="${lignes}">${echapper(valeur)}</textarea>
      </label>`;
  }

  function choix(chemin: string, label: string, options: { valeur: string; libelle: string }[]): string {
    const retenu = String(lire(chemin) ?? "");
    return `
      <label class="decision-field">${label}
        <select class="select-control" id="champ-${chemin}">
          ${options.map((o) => `<option value="${o.valeur}"${o.valeur === retenu ? " selected" : ""}>${o.libelle}</option>`).join("")}
        </select>
      </label>`;
  }

  function caseACocher(chemin: string, label: string): string {
    const cochee = Boolean(lire(chemin));
    return `
      <label class="fiche-flag">
        <input type="checkbox" id="champ-${chemin}" ${cochee ? "checked" : ""} />
        <span>${label}</span>
      </label>`;
  }

  function lire(chemin: string): unknown {
    return chemin.split(".").reduce<unknown>((objet, cle) => (objet as Record<string, unknown> | undefined)?.[cle], d);
  }

  function ecrire(chemin: string, valeur: unknown) {
    const parties = chemin.split(".");
    const derniere = parties.pop()!;
    const cible = parties.reduce<Record<string, unknown>>((objet, cle) => objet[cle] as Record<string, unknown>, d as unknown as Record<string, unknown>);
    cible[derniere] = valeur;
  }

  function tableSupports(): string {
    return `
      <table class="table">
        <thead><tr><th>Type</th><th>Référence</th><th>Description, modalités, observations</th></tr></thead>
        <tbody>
          ${d!.detailsOperation.supports
            .map(
              (_, i) => `<tr>
                <td><input class="login__input" id="champ-detailsOperation.supports.${i}.typeSupport" value="${echapper(d!.detailsOperation.supports[i].typeSupport)}" /></td>
                <td><input class="login__input" id="champ-detailsOperation.supports.${i}.reference" value="${echapper(d!.detailsOperation.supports[i].reference)}" /></td>
                <td><input class="login__input" id="champ-detailsOperation.supports.${i}.description" value="${echapper(d!.detailsOperation.supports[i].description)}" /></td>
              </tr>`
            )
            .join("")}
        </tbody>
      </table>`;
  }

  function tableComptes(): string {
    return `
      <table class="table">
        <thead><tr><th>Type de compte</th><th>Intitulé</th><th>Numéro de compte</th></tr></thead>
        <tbody>
          ${d!.personnesImpliquees.comptes
            .map(
              (_, i) => `<tr>
                <td><input class="login__input" id="champ-personnesImpliquees.comptes.${i}.typeCompte" value="${echapper(d!.personnesImpliquees.comptes[i].typeCompte)}" /></td>
                <td><input class="login__input" id="champ-personnesImpliquees.comptes.${i}.intitule" value="${echapper(d!.personnesImpliquees.comptes[i].intitule)}" /></td>
                <td><input class="login__input" id="champ-personnesImpliquees.comptes.${i}.numeroCompte" value="${echapper(d!.personnesImpliquees.comptes[i].numeroCompte)}" /></td>
              </tr>`
            )
            .join("")}
        </tbody>
      </table>`;
  }

  function dessiner() {
    if (!d) {
      container.innerHTML = `
        <div class="empty">
          <div class="empty__title">Aucune alerte sélectionnée</div>
          <p>Ouvrez un dossier depuis la file des alertes, établissez la fiche d'analyse, puis retenez « Déclaration à la CENTIF ».</p>
          <button class="btn" id="retour-alertes">Revenir aux alertes</button>
        </div>`;
      container.querySelector("#retour-alertes")?.addEventListener("click", () => navigate("/alertes"));
      return;
    }

    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <button class="lien back-link" id="retour-fiche">← Fiche d'analyse</button>
          <span class="content__eyebrow">CENTIF-BENIN · Article 79, loi n°2018-17</span>
          <h1>Déclaration de Soupçon</h1>
          <p class="content__subtitle">Projet pré-rempli depuis le dossier, entièrement modifiable. Aucune transmission automatique : c'est vous qui déposez le PDF exporté auprès de la CENTIF.</p>
        </div>
        <button class="btn btn--primary" id="exporter-declaration">${exportEnCours ? "Export..." : "Exporter en PDF"}</button>
      </div>

      ${message ? `<div class="${message.erreur ? "alerte-inline" : "feedback-bar"}">${echapper(message.texte)}</div>` : ""}

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Organisme déclarant</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${champ("organisme.secteurActivite", "Secteur d'activité")}
            ${champ("organisme.numeroIfu", "Numéro IFU")}
          </div>
          ${champ("organisme.libelleOrganisme", "Libellé de l'organisme")}
          ${champ("organisme.adresseComplete", "Adresse complète")}
          <div class="regle-form__ligne">
            ${champ("organisme.bp", "BP")}
            ${champ("organisme.ville", "Ville")}
            ${champ("organisme.telephone", "Téléphone")}
            ${champ("organisme.email", "Email")}
          </div>
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Personne physique déclarante</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${champ("declarant.nom", "Nom")}
            ${champ("declarant.prenoms", "Prénoms")}
            ${champ("declarant.fonction", "Fonction")}
          </div>
          <div class="regle-form__ligne">
            ${champ("declarant.telephone", "Téléphone")}
            ${champ("declarant.email", "Email")}
          </div>
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Informations générales</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${champ("informationsGenerales.dateDeclaration", "Date de la déclaration")}
            ${champ("informationsGenerales.referenceInterne", "Référence interne")}
            ${choix("informationsGenerales.typeDeclaration", "Type", [
              { valeur: "nouvelle" satisfies TypeDeclaration, libelle: "Nouvelle déclaration" },
              { valeur: "complement" satisfies TypeDeclaration, libelle: "Complément à une déclaration antérieure" },
            ])}
          </div>
          ${d.informationsGenerales.typeDeclaration === "complement" ? champ("informationsGenerales.referenceAnterieure", "Référence de la déclaration antérieure") : ""}
          ${caseACocher("informationsGenerales.piecesComplementaires", "Cette déclaration comporte des pièces complémentaires")}
          ${d.informationsGenerales.piecesComplementaires ? zone("informationsGenerales.listePieces", "Énumérer les pièces jointes", 3) : ""}
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Détails de l'opération suspecte</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${choix("detailsOperation.statut", "Statut de l'opération", [
              { valeur: "executee" satisfies StatutOperation, libelle: "Exécutée(s)" },
              { valeur: "a_executer" satisfies StatutOperation, libelle: "À exécuter" },
              { valeur: "annulee" satisfies StatutOperation, libelle: "Annulée(s) par le client" },
              { valeur: "refusee" satisfies StatutOperation, libelle: "Refusée(s) par l'organisme déclarant" },
            ])}
            ${champ("detailsOperation.dateStatut", "Date")}
          </div>
          ${champ("detailsOperation.motifDeclaration", "Motif de la déclaration")}
          <div class="regle-form__ligne">
            ${champ("detailsOperation.datePeriode", "Date ou période")}
            ${champ("detailsOperation.natureOperation", "Nature de l'opération")}
            ${champ("detailsOperation.nombreOperations", "Nombre d'opérations")}
          </div>
          <div class="regle-form__ligne">
            ${champ("detailsOperation.lieu", "Lieu")}
            ${champ("detailsOperation.montant", "Montant")}
            ${champ("detailsOperation.devise", "Devise")}
          </div>
          <div class="surface__meta" style="margin: var(--space-3) 0 var(--space-2);">Supports utilisés</div>
          ${tableSupports()}
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header">
          <div>
            <div class="surface__title">Indices de soupçons de blanchiment de capitaux et de financement du terrorisme</div>
            <div class="surface__meta">Pré-cochés depuis le dossier, à confirmer</div>
          </div>
        </div>
        <div class="surface__body fiche-flags">
          ${INDICES_LIBELLES.map((item) => caseACocher(`indices.${item.id}`, item.label)).join("")}
          ${zone("indices.autresMotifs", "Autres motifs, à préciser", 2)}
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Identification de la personne physique</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${champ("personnePhysique.nom", "Nom")}
            ${champ("personnePhysique.prenoms", "Prénoms")}
            ${champ("personnePhysique.pere", "Père")}
            ${champ("personnePhysique.mere", "Mère")}
          </div>
          <div class="regle-form__ligne">
            ${champ("personnePhysique.dateNaissance", "Date de naissance")}
            ${champ("personnePhysique.lieuNaissance", "Lieu de naissance")}
            ${champ("personnePhysique.nationalite", "Nationalité")}
          </div>
          <div class="regle-form__ligne">
            ${champ("personnePhysique.situationMatrimoniale", "Situation matrimoniale")}
            ${champ("personnePhysique.conjoint", "Conjoint(e)")}
          </div>
          <div class="regle-form__ligne">
            ${champ("personnePhysique.activiteProfessionnelle", "Activité professionnelle")}
            ${champ("personnePhysique.employeur", "Employeur")}
          </div>
          <div class="surface__meta" style="margin: var(--space-3) 0 var(--space-2);">Document d'identité</div>
          <div class="regle-form__ligne">
            ${champ("personnePhysique.document.typeDocument", "Type")}
            ${champ("personnePhysique.document.numero", "N°")}
            ${champ("personnePhysique.document.delivrePar", "Délivré par")}
          </div>
          <div class="regle-form__ligne">
            ${champ("personnePhysique.document.valideDu", "Valide du")}
            ${champ("personnePhysique.document.valideAu", "au")}
          </div>
          <div class="surface__meta" style="margin: var(--space-3) 0 var(--space-2);">Coordonnées</div>
          <div class="regle-form__ligne">
            ${champ("personnePhysique.adresse", "Adresse")}
            ${champ("personnePhysique.bp", "BP")}
            ${champ("personnePhysique.domicile", "Domicile")}
          </div>
          <div class="regle-form__ligne">
            ${champ("personnePhysique.telephone", "Tél.")}
            ${champ("personnePhysique.fax", "Fax")}
            ${champ("personnePhysique.mobile", "Mobile")}
            ${champ("personnePhysique.email", "Email")}
          </div>
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header">
          <div>
            <div class="surface__title">Identification de la personne morale</div>
            <div class="surface__meta">À remplir seulement si un organisme est impliqué</div>
          </div>
        </div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${champ("personneMorale.raisonSociale", "Raison sociale")}
            ${champ("personneMorale.sigle", "Sigle")}
            ${champ("personneMorale.formeJuridique", "Forme juridique")}
          </div>
          <div class="regle-form__ligne">
            ${champ("personneMorale.numeroIfu", "N° Identifiant fiscal unique")}
            ${champ("personneMorale.registreCommerce", "N° Registre de commerce")}
            ${champ("personneMorale.dateInscription", "Date d'inscription")}
          </div>
          ${champ("personneMorale.secteurActivite", "Secteur d'activité")}
          <div class="regle-form__ligne">
            ${champ("personneMorale.adresse", "Adresse")}
            ${champ("personneMorale.bp", "BP")}
            ${champ("personneMorale.siegeSocial", "Siège social")}
          </div>
          <div class="regle-form__ligne">
            ${champ("personneMorale.telephone", "Tél.")}
            ${champ("personneMorale.fax", "Fax")}
            ${champ("personneMorale.mobile", "Mobile")}
          </div>
          <div class="regle-form__ligne">
            ${champ("personneMorale.email", "Email")}
            ${champ("personneMorale.siteWeb", "Site web")}
          </div>
          <div class="surface__meta" style="margin: var(--space-3) 0 var(--space-2);">Dirigeant déclaré</div>
          <div class="regle-form__ligne">
            ${champ("dirigeant.nom", "Nom")}
            ${champ("dirigeant.prenoms", "Prénoms")}
            ${champ("dirigeant.qualite", "Qualité")}
          </div>
          <div class="regle-form__ligne">
            ${champ("dirigeant.dateNaissance", "Date de naissance")}
            ${champ("dirigeant.lieuNaissance", "Lieu de naissance")}
            ${champ("dirigeant.nationalite", "Nationalité")}
          </div>
          <div class="regle-form__ligne">
            ${champ("dirigeant.document.typeDocument", "Pièce : type")}
            ${champ("dirigeant.document.numero", "N°")}
            ${champ("dirigeant.document.delivrePar", "Délivré par")}
          </div>
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Relations d'affaires</div></div>
        <div class="surface__body">
          ${zone("relations.elementsCles", "Éléments clés de la relation (profil du client, patrimoine connu)", 3)}
          <div class="regle-form__ligne">
            ${choix("relations.typeClient", "Type de client", [
              { valeur: "occasionnel" satisfies TypeClient, libelle: "Occasionnel" },
              { valeur: "habituel" satisfies TypeClient, libelle: "Habituel" },
              { valeur: "connu" satisfies TypeClient, libelle: "Connu du déclarant" },
              { valeur: "termine" satisfies TypeClient, libelle: "Relation client terminée" },
            ])}
            ${champ("relations.dateEntreeRelation", "Date d'entrée en relation")}
            ${champ("relations.dateArretRelation", "Date d'arrêt de la relation")}
          </div>
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Personnes impliquées</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${caseACocher("personnesImpliquees.personnesPhysiquesConcernees", "Personnes physiques concernées")}
            ${champ("personnesImpliquees.nombrePhysiques", "Nombre")}
            ${caseACocher("personnesImpliquees.personnesMoralesConcernees", "Personnes morales concernées")}
            ${champ("personnesImpliquees.nombreMorales", "Nombre")}
          </div>
          <div class="surface__meta" style="margin: var(--space-3) 0 var(--space-2);">Comptes</div>
          ${tableComptes()}
          ${zone("personnesImpliquees.liensExistants", "Liens existants entre les personnes impliquées", 2)}
          ${zone("personnesImpliquees.autresInformations", "Autres informations", 2)}
        </div>
      </section>

      <section class="surface" style="margin-bottom: var(--space-4);">
        <div class="surface__header"><div class="surface__title">Description / Analyse</div></div>
        <div class="surface__body">
          <p class="fiche__aide">Décrire tous les éléments permettant d'identifier clairement le soupçon qui motive la déclaration.</p>
          ${zone("descriptionAnalyse", "Description / Analyse", 8)}
        </div>
      </section>

      <section class="surface">
        <div class="surface__header"><div class="surface__title">Signature</div></div>
        <div class="surface__body">
          <div class="regle-form__ligne">
            ${champ("faitA", "Fait à")}
            ${champ("dateSignature", "Le")}
          </div>
          <p class="fiche__aide">La signature manuscrite se porte sur le document exporté, avant dépôt à la CENTIF.</p>
        </div>
      </section>
    `;

    brancher();
  }

  function brancher() {
    if (!d) return;

    container.querySelector("#retour-fiche")?.addEventListener("click", () => navigate("/fiche-analyse"));

    container.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(
      "[id^='champ-']"
    ).forEach((element) => {
      const chemin = element.id.replace(/^champ-/, "");
      const evenement = element.tagName === "SELECT" ? "change" : "input";
      element.addEventListener(evenement, () => {
        if (element instanceof HTMLInputElement && element.type === "checkbox") {
          ecrire(chemin, element.checked);
        } else {
          ecrire(chemin, element.value);
        }
        // Certains champs conditionnent l'affichage d'autres champs
        // (complément de déclaration, pièces jointes) : redessiner au
        // changement de sélection/case, se contenter d'écrire à la saisie
        // libre pour ne pas perdre le focus au fil des caractères.
        if (evenement === "change") dessiner();
      });
    });

    container.querySelector("#exporter-declaration")?.addEventListener("click", async () => {
      const session = sessionActive();
      if (!session) {
        message = { texte: "Session expirée : reconnectez-vous avant l'export.", erreur: true };
        dessiner();
        return;
      }
      exportEnCours = true;
      dessiner();
      try {
        const resultat = await exporterDeclarationSoupconPdf(d!);
        message = { texte: `Déclaration exportée en PDF : ${resultat.path}`, erreur: false };
      } catch (erreur) {
        message = { texte: erreur instanceof Error ? erreur.message : String(erreur), erreur: true };
      }
      exportEnCours = false;
      dessiner();
    });
  }

  dessiner();
}
