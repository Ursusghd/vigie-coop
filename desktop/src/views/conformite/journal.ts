import { sessionActive } from "../../auth";
import { lireJournalCentral, type ActeCentral, type FiltresJournal, type PageJournal } from "../../central-api";
import { listerJournal, verifierJournal, type EntreeJournal, type VerificationJournal } from "../../journal-api";

// Journal des actions, réservé au superadmin : qui a fait quoi, quand, sur
// quel dossier. Deux journaux, en ajout seul :
//   - celui de la base centrale réunit tous les téléphones et tous les postes
//     (session ouverte avec un compte de la base centrale) ;
//   - celui de ce poste (S11) contient en plus les comptes locaux et les
//     connexions refusées ; la vérification recalcule le chaînage des
//     empreintes.

export const LIBELLES: Record<string, string> = {
  export_mesure: "Export de la performance du moteur",
  consultation_aide: "Consultation de l’aide locale",
  demande_annulation_fusion: "Demande d’annulation du rapprochement",
  annulation_fusion: "Rapprochement annulé",
  connexion: "Connexion",
  connexion_refusee: "Connexion refusée",
  deconnexion: "Déconnexion",
  verrouillage: "Verrouillage",
  deverrouillage: "Déverrouillage",
  deverrouillage_refuse: "Déverrouillage refusé",
  creation_agent_local: "Création d’un agent local",
  creation_premier_compte: "Création du premier compte",
  lecture_alerte: "Accusé de lecture",
  consultation_profil: "Consultation d'un profil",
  conversation_assistant: "Dossier transmis à l'assistant",
  decision_sanctions: "Décision sur une correspondance",
  decision_rapprochement: "Décision de rapprochement",
  approbation_ppe: "Approbation PPE",
  rejet_ppe: "Exclusion PPE",
  decision_reevaluation: "Réévaluation de seuil",
  consolidation_identites: "Consolidation d'identités",
  creation_regle_locale: "Création d'une règle locale",
  modification_regle_locale: "Modification d'une règle locale",
  statut_regle_locale: "Statut d'une règle locale",
  configuration_assistant: "Configuration de l'assistant",
  renouvellement_jeton_api: "Renouvellement du jeton mobile",
  import_core_banking: "Import core banking",
  import_liste_onu: "Import de la liste ONU",
  export_rapport_alerte: "Export du rapport d'alerte",
  export_fiche_analyse: "Export de la fiche d'analyse",
  export_declaration_soupcon: "Export de la déclaration de soupçon",
  recherche_criblage: "Criblage d'une identité",
  recherche_doublons: "Recherche de doublons",
  verification_reseau: "Recalcul du réseau",
  verification_sanctions: "Détection sanctions",
  verification_rapprochements: "Détection de rapprochements",
  verification_ppe: "Détection PPE",
  verification_profils: "Détection profilage",
  verification_reevaluations: "Proposition de réévaluations",
  verification_regles_locales: "Évaluation des règles locales",
  connexion_centrale_refusee: "Connexion refusée (base centrale)",
  code_refuse: "Code à 6 chiffres refusé",
  analyse_base_centrale: "Analyse des opérations",
  alerte_consultee: "Alerte consultée",
  disposition: "Disposition prise",
  client_consulte: "Fiche client consultée",
  dossier_complete: "Dossier complété",
  dossier_transmis: "Dossier transmis",
  dossier_valide: "Dossier validé",
  dossier_renvoye: "Dossier renvoyé",
  piece_renouvelee: "Pièce renouvelée",
  analyse_operations: "Alertes déposées par le moteur",
  impression_document: "Document imprimé ou exporté",
  journal_consulte: "Journal consulté",
  compte_enregistre: "Compte créé ou modifié",
  second_facteur_reinitialise: "Code à 6 chiffres réinitialisé",
  vigie_ouvrir_alerte: "Alerte consultée",
  vigie_agir: "Disposition prise",
  vigie_liste_clients: "Liste des clients consultée",
  vigie_client: "Fiche client consultée",
  vigie_decider_dossier: "Décision sur un dossier",
  vigie_enregistrer_dossier: "Dossier complété",
  vigie_transmettre_dossier: "Dossier transmis",
  vigie_pieces: "Pièces des clients consultées",
  vigie_renouveler_piece: "Pièce renouvelée",
  session_remplacee: "Session fermée par une connexion sur un autre appareil",
  compte_cree: "Compte créé",
  compte_suspendu: "Compte suspendu",
  compte_reactive: "Compte réactivé",
  compte_supprime: "Compte supprimé",
  mot_de_passe_reinitialise: "Mot de passe réinitialisé",
  rapport_genere: "Rapport d'activité généré",
  export_rapport_activite: "Rapport d'activité exporté en PDF",
  vigie_sa_creer_compte: "Compte créé",
  vigie_sa_suspendre: "Compte suspendu",
  vigie_sa_reactiver: "Compte réactivé",
  vigie_sa_supprimer: "Compte supprimé",
  vigie_sa_nouveau_mot_de_passe: "Mot de passe réinitialisé",
  vigie_sa_reinitialiser_2fa: "Code à 6 chiffres réinitialisé",
  vigie_sa_rapport: "Rapport d'activité généré",
};

function origine(e: EntreeJournal): string {
  if (!e.agence) return `<small>${e.format === 1 ? "antérieur au rattachement" : "inconnue"}</small>`;
  return `${echapper(e.agence)}<small>${echapper(e.coopec)} · ${echapper(e.reseau)}</small>`;
}

function echapper(texte: string): string {
  return texte.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

function dateLocale(horodatage: string): string {
  const date = new Date(horodatage);
  return Number.isNaN(date.getTime())
    ? horodatage
    : date.toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "medium" });
}

function bandeauVerification(verification: VerificationJournal | null, erreur: string): string {
  if (erreur) return `<p class="login__erreur">${echapper(erreur)}</p>`;
  if (!verification) return "";
  return verification.intact
    ? `<p class="surface__meta"><span class="statusbar__dot statusbar__dot--ok"></span> Chaîne intègre : ${verification.entrees} entrées vérifiées.</p>`
    : `<p class="login__erreur">Chaîne rompue à l'entrée n° ${verification.premiereRupture} : le fichier du journal a été modifié hors de l'application.</p>`;
}

const libelle = (action: string) => LIBELLES[action] ?? action;

const ORIGINES: Record<string, string> = { poste: "Poste", telephone: "Téléphone" };

function detailCentral(a: ActeCentral): string {
  const { origine: _origine, texte, ...autres } = a.detail;
  if (typeof texte === "string") return texte;
  return Object.entries(autres)
    .filter(([, v]) => v !== null && v !== "")
    .map(([cle, v]) => `${cle} : ${typeof v === "object" ? JSON.stringify(v) : String(v)}`)
    .join(" ; ");
}

const LIGNE_VIDE = `<tr><td colspan="7">Aucune action ne correspond.</td></tr>`;

const tableau = (entetes: string[], lignes: string) => `
  <div class="surface__body surface__body--flush table-scroll">
    <table class="table">
      <thead><tr>${entetes.map((t) => `<th>${t}</th>`).join("")}</tr></thead>
      <tbody>${lignes || LIGNE_VIDE}</tbody>
    </table>
  </div>`;

export function renderJournal(conteneur: HTMLElement) {
  // Conteneur propre à cet affichage : une réponse arrivée après un changement
  // d'écran ne redessine rien.
  const container = document.createElement("div");
  conteneur.replaceChildren(container);

  const centrale = sessionActive()?.centrale ?? false;
  let onglet: "commun" | "poste" = centrale ? "commun" : "poste";
  let erreur = "";

  const filtres: FiltresJournal = { auteur: "", type: "", texte: "", du: "", au: "" };
  let page: PageJournal | null = null;
  let demande = 0;

  let entrees: EntreeJournal[] = [];
  let verification: VerificationJournal | null = null;
  let recherche = "";

  async function charger(suite = false) {
    const numero = ++demande;
    erreur = "";
    try {
      if (onglet === "poste") {
        entrees = await listerJournal(1000);
      } else {
        const recue = await lireJournalCentral(filtres, suite ? (page?.lignes[page.lignes.length - 1] ?? null) : null);
        if (numero !== demande) return;
        page = suite && page ? { ...recue, lignes: [...page.lignes, ...recue.lignes] } : recue;
      }
    } catch (cause) {
      erreur = cause instanceof Error ? cause.message : String(cause);
    }
    if (numero === demande) dessiner();
  }

  function vueCommune(): string {
    const option = (valeur: string, texte: string, choisi: string) =>
      `<option value="${echapper(valeur)}" ${valeur === choisi ? "selected" : ""}>${echapper(texte)}</option>`;
    const lignes = page?.lignes ?? [];
    return `
      <form class="journal-filtres" id="filtres">
        <label>Personne<select class="select-control" name="auteur">${option("", "Toutes", filtres.auteur)}${(page?.auteurs ?? []).map((a) => option(a, a, filtres.auteur)).join("")}</select></label>
        <label>Action<select class="select-control" name="type">${option("", "Toutes", filtres.type)}${(page?.types ?? []).map((t) => option(t, libelle(t), filtres.type)).join("")}</select></label>
        <label>Du<input class="login__input" type="date" name="du" value="${filtres.du}" /></label>
        <label>Au<input class="login__input" type="date" name="au" value="${filtres.au}" /></label>
        <label>Recherche<input class="login__input" name="texte" value="${echapper(filtres.texte)}" placeholder="Référence, détail…" /></label>
        <button class="btn btn--primary" type="submit">Filtrer</button>
      </form>
      <section class="surface">
        <div class="surface__header"><div class="surface__title">${page ? `${page.total} action${page.total > 1 ? "s" : ""}` : erreur ? "Journal indisponible" : "Lecture du journal…"}</div></div>
        ${
          page
            ? tableau(
                ["Date", "Personne", "Agence", "Action", "Objet", "Détails", "Depuis"],
                lignes
                  .map(
                    (a) => `<tr>
                      <td>${echapper(dateLocale(a.horodatage))}</td>
                      <td>${echapper(a.auteur_nom)}<small>${echapper(a.role)}</small></td>
                      <td>${echapper(a.agence)}</td>
                      <td>${echapper(libelle(a.type))}</td>
                      <td>${echapper(a.objet)}</td>
                      <td class="journal-detail">${echapper(detailCentral(a))}</td>
                      <td>${ORIGINES[String(a.detail.origine ?? "")] ?? "Base centrale"}</td>
                    </tr>`,
                  )
                  .join(""),
              )
            : ""
        }
        ${page && lignes.length < page.total ? `<div class="surface__body"><button class="btn" id="suite">Afficher les actions plus anciennes</button></div>` : ""}
      </section>`;
  }

  function vuePoste(): string {
    const cherche = recherche.toLowerCase();
    const visibles = entrees.filter(
      (e) => !cherche || [e.nom, e.identifiant, libelle(e.action), e.objet, e.details].join(" ").toLowerCase().includes(cherche),
    );
    return `
      <form class="journal-filtres" id="filtres-poste">
        <label>Recherche<input class="login__input" name="texte" value="${echapper(recherche)}" placeholder="Personne, action, détail…" /></label>
        <button class="btn btn--primary" type="submit">Filtrer</button>
        <button class="btn" type="button" id="verifier-journal">Vérifier l'intégrité</button>
      </form>
      <section class="surface">
        <div class="surface__header">
          <div><div class="surface__title">${visibles.length} action${visibles.length > 1 ? "s" : ""}${entrees.length === 1000 ? " parmi les 1 000 dernières" : ""}</div>${bandeauVerification(verification, "")}</div>
        </div>
        ${tableau(
          ["N°", "Date", "Personne", "Origine", "Action", "Objet", "Détails"],
          visibles
            .map(
              (e) => `<tr>
                <td>${e.seq}</td>
                <td>${echapper(dateLocale(e.horodatage))}</td>
                <td>${echapper(e.nom || e.identifiant)}<small>${echapper(e.role)}</small></td>
                <td>${origine(e)}</td>
                <td>${echapper(libelle(e.action))}</td>
                <td>${echapper(e.objet)}</td>
                <td class="journal-detail">${echapper(e.details)}</td>
              </tr>`,
            )
            .join(""),
        )}
      </section>`;
  }

  function dessiner() {
    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Superadmin</span>
          <h1>Journal des actions</h1>
          <p class="content__subtitle">Chaque action est inscrite au nom de la personne connectée. Aucune ligne ne peut être modifiée ni supprimée depuis l'application.</p>
        </div>
      </div>
      ${
        centrale
          ? `<div class="segmented journal-onglets">
              <button class="segmented__item ${onglet === "commun" ? "is-active" : ""}" data-onglet="commun">Tous les téléphones et postes</button>
              <button class="segmented__item ${onglet === "poste" ? "is-active" : ""}" data-onglet="poste">Ce poste</button>
            </div>`
          : ""
      }
      ${erreur ? `<div class="form-error">${echapper(erreur)}</div>` : ""}
      ${onglet === "commun" ? vueCommune() : vuePoste()}
    `;
    container.querySelectorAll<HTMLElement>("[data-onglet]").forEach((bouton) =>
      bouton.addEventListener("click", () => {
        onglet = bouton.dataset.onglet as typeof onglet;
        dessiner();
        void charger();
      }),
    );
    container.querySelector<HTMLFormElement>("#filtres")?.addEventListener("submit", (evenement) => {
      evenement.preventDefault();
      const saisie = new FormData(evenement.currentTarget as HTMLFormElement);
      for (const cle of Object.keys(filtres) as (keyof FiltresJournal)[]) filtres[cle] = String(saisie.get(cle) ?? "");
      void charger();
    });
    container.querySelector("#suite")?.addEventListener("click", () => void charger(true));
    container.querySelector<HTMLFormElement>("#filtres-poste")?.addEventListener("submit", (evenement) => {
      evenement.preventDefault();
      recherche = String(new FormData(evenement.currentTarget as HTMLFormElement).get("texte") ?? "").trim();
      dessiner();
    });
    container.querySelector("#verifier-journal")?.addEventListener("click", async () => {
      try {
        verification = await verifierJournal();
        erreur = "";
      } catch (cause) {
        erreur = String(cause);
      }
      dessiner();
    });
  }

  dessiner();
  void charger();
}
