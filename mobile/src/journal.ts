// Journal des actions, seul écran du superadmin : qui a fait quoi, quand, sur
// tous les téléphones et tous les postes. Lecture seule.

import type { Session } from "./auth";
import { chargerJournal, dateHeure, ErreurCentrale, type Acte } from "./central";
import { app, echapper, estEcranCourant, nouvelEcran } from "./ui";

const LIBELLES: Record<string, string> = {
  connexion: "Connexion",
  deconnexion: "Déconnexion",
  verrouillage: "Verrouillage",
  deverrouillage: "Déverrouillage",
  alerte_consultee: "Alerte consultée",
  disposition: "Disposition prise",
  client_consulte: "Fiche client consultée",
  dossier_complete: "Dossier complété",
  dossier_transmis: "Dossier transmis",
  dossier_valide: "Dossier validé",
  dossier_renvoye: "Dossier renvoyé",
  piece_renouvelee: "Pièce renouvelée",
  analyse_operations: "Alertes déposées par le moteur",
  analyse_base_centrale: "Analyse des opérations",
  import_core_banking: "Import d'un fichier",
  impression_document: "Document imprimé ou exporté",
  journal_consulte: "Journal consulté",
  compte_enregistre: "Compte créé ou modifié",
  second_facteur_reinitialise: "Code à 6 chiffres réinitialisé",
};

// Un code inconnu de cette version reste lisible : « import_liste_onu ».
const libelle = (type: string) => LIBELLES[type] ?? type.replace(/_/g, " ");

function detail(a: Acte): string {
  if (typeof a.detail.texte === "string") return a.detail.texte;
  return Object.entries(a.detail)
    .filter(([, v]) => v !== null && v !== "")
    .map(([cle, v]) => `${cle} : ${typeof v === "object" ? JSON.stringify(v) : String(v)}`)
    .join(" ; ");
}

export function ecranJournal(session: Session, quitter: () => void, sessionPerdue: (message: string) => void) {
  const numero = nouvelEcran();
  let actes: Acte[] = [];
  let total = 0;
  let texte = "";
  let statut = "Lecture du journal…";
  let erreur = "";

  const dessiner = () => {
    app.innerHTML = `
      <div class="ecran">
        <div class="barre">
          <div>
            <div class="barre__titre">Journal des actions</div>
            <div class="barre__sous">${echapper(session.nom)} · superadmin</div>
          </div>
          <button class="barre__retour" id="quitter">Quitter</button>
        </div>
        <div class="corps">
          <form id="recherche">
            <label class="champ" for="texte">Personne, référence ou détail</label>
            <input class="saisie" id="texte" type="search" value="${echapper(texte)}" />
            <button class="btn" type="submit">Rechercher</button>
          </form>
          <div class="compteur">${echapper(statut)}</div>
          ${erreur ? `<div class="erreur">${echapper(erreur)}</div>` : ""}
          ${actes
            .map(
              (a) => `<div class="bloc">
                <div class="bloc__titre">${echapper(libelle(a.type))}</div>
                <div class="ligne"><span>Par</span><span>${echapper(a.auteur_nom)}${a.agence ? ` · ${echapper(a.agence)}` : ""}</span></div>
                <div class="ligne"><span>Le</span><span>${dateHeure(a.horodatage)}</span></div>
                <div class="ligne"><span>Objet</span><span>${echapper(a.objet)}</span></div>
                ${detail(a) ? `<div class="ligne"><span>Détail</span><span style="overflow-wrap:anywhere;">${echapper(detail(a))}</span></div>` : ""}
              </div>`
            )
            .join("")}
          ${actes.length < total ? `<button class="btn" id="suite">Actions plus anciennes</button>` : ""}
        </div>
      </div>`;
    app.querySelector("#quitter")!.addEventListener("click", quitter);
    app.querySelector("#suite")?.addEventListener("click", () => void charger(true));
    app.querySelector("#recherche")!.addEventListener("submit", (e) => {
      e.preventDefault();
      texte = app.querySelector<HTMLInputElement>("#texte")!.value.trim();
      void charger(false);
    });
  };

  let demande = 0;
  const charger = async (suite: boolean) => {
    const rang = ++demande;
    erreur = "";
    try {
      const page = await chargerJournal(texte, suite ? (actes[actes.length - 1] ?? null) : null);
      if (rang !== demande || !estEcranCourant(numero)) return;
      actes = suite ? [...actes, ...page.lignes] : page.lignes;
      total = page.total;
      statut = `${total} action${total > 1 ? "s" : ""}`;
    } catch (e) {
      if (rang !== demande || !estEcranCourant(numero)) return;
      if (e instanceof ErreurCentrale && e.nature === "session") return sessionPerdue(e.message);
      erreur = e instanceof ErreurCentrale ? e.message : "Erreur inattendue.";
      statut = "Journal indisponible";
    }
    dessiner();
  };

  dessiner();
  void charger(false);
}
