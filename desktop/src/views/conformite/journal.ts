import { listerJournal, verifierJournal, type EntreeJournal, type VerificationJournal } from "../../journal-api";

// Journal d'audit (S11) : qui a fait quoi, quand, sur quel dossier. Les
// lignes sont inscrites par le backend et ne peuvent être ni modifiées ni
// supprimées ; la vérification recalcule le chaînage des empreintes.

const LIBELLES: Record<string, string> = {
  connexion: "Connexion",
  connexion_refusee: "Connexion refusée",
  deconnexion: "Déconnexion",
  verrouillage: "Verrouillage",
  deverrouillage: "Déverrouillage",
  deverrouillage_refuse: "Déverrouillage refusé",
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

export function renderJournal(container: HTMLElement) {
  let entrees: EntreeJournal[] = [];
  let verification: VerificationJournal | null = null;
  let erreur = "";

  function dessiner() {
    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Conformité</span>
          <h1>Journal d'audit</h1>
          <p class="content__subtitle">Chaque action est inscrite par le moteur au nom de l'agent connecté. Aucune ligne ne peut être modifiée ni supprimée.</p>
        </div>
        <div class="content__actions">
          <button class="btn" id="verifier-journal">Vérifier l'intégrité</button>
        </div>
      </div>
      <section class="surface">
        <div class="surface__header">
          <div><div class="surface__title">${entrees.length} dernières entrées</div>${bandeauVerification(verification, erreur)}</div>
        </div>
        <div class="surface__body table-scroll">
          <table class="table">
            <thead><tr><th>N°</th><th>Date</th><th>Agent</th><th>Origine</th><th>Action</th><th>Objet</th><th>Détails</th></tr></thead>
            <tbody>
              ${entrees
                .map(
                  (e) => `<tr>
                    <td>${e.seq}</td>
                    <td>${echapper(dateLocale(e.horodatage))}</td>
                    <td>${echapper(e.nom || e.identifiant)}<small>${echapper(e.role)}</small></td>
                    <td>${origine(e)}</td>
                    <td>${echapper(LIBELLES[e.action] ?? e.action)}</td>
                    <td>${echapper(e.objet)}</td>
                    <td>${echapper(e.details)}</td>
                  </tr>`,
                )
                .join("")}
            </tbody>
          </table>
        </div>
      </section>
    `;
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
  listerJournal()
    .then((resultat) => {
      entrees = resultat;
      dessiner();
    })
    .catch((cause) => {
      erreur = String(cause);
      dessiner();
    });
}
