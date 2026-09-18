import { clients } from "../../data/clients";
import { selectionnerClient } from "../../selection";
import { navigate } from "../../router";

type Filtre = "tous" | "alertes" | "ppe";

function formaterFCFA(montant: number): string {
  return `${montant.toLocaleString("fr-FR")} FCFA`;
}

export function renderRepertoire(container: HTMLElement) {
  let requete = "";
  let filtre: Filtre = "tous";

  function repeindre() {
    const resultats = clients.filter((client) => {
      const index = [client.nom, client.prenoms, client.npi, client.numeroPiece, client.telephone, client.adresse, ...client.comptes, ...client.mandataires.map((mandataire) => mandataire.nom)].join(" ").toLowerCase();
      const correspondRecherche = index.includes(requete.toLowerCase());
      const correspondFiltre = filtre === "tous" || (filtre === "alertes" && client.alerteId) || (filtre === "ppe" && client.ppe);
      return correspondRecherche && correspondFiltre;
    });

    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Base centrale</span>
          <h1>Répertoire clients</h1>
          <span class="content__subtitle">Accès conformité à l’ensemble des clients et de leurs relations.</span>
        </div>
        <div class="directory-total"><strong>${clients.length}</strong><span>clients enregistrés</span></div>
      </div>

      <div class="directory-toolbar">
        <label class="search-field search-field--wide">
          <span>Recherche globale</span>
          <input id="recherche" value="${requete}" placeholder="Nom, compte, NPI, pièce, téléphone ou mandataire" />
        </label>
        <div class="segmented">
          <button class="segmented__item${filtre === "tous" ? " is-active" : ""}" data-filtre="tous">Tous</button>
          <button class="segmented__item${filtre === "alertes" ? " is-active" : ""}" data-filtre="alertes">Avec alerte</button>
          <button class="segmented__item${filtre === "ppe" ? " is-active" : ""}" data-filtre="ppe">PPE</button>
        </div>
      </div>

      <section class="surface directory">
        <div class="directory-head"><span>Client</span><span>Comptes</span><span>Profil</span><span>Dernière activité</span><span>Statut</span><span></span></div>
        <div>
          ${
            resultats.length === 0
              ? `<div class="empty"><div class="empty__title">Aucun client ne correspond à cette recherche</div></div>`
              : resultats
                  .map(
                    (client) => `<button class="directory-row" data-id="${client.id}">
                      <span class="directory-person"><i>${client.prenoms[0]}${client.nom[0]}</i><span><strong>${client.nom} ${client.prenoms}</strong><small>${client.telephone} · NPI ${client.npi}</small></span></span>
                      <span><strong>${client.comptes[0]}</strong><small>${client.comptes.length} compte${client.comptes.length > 1 ? "s" : ""} · ${formaterFCFA(client.soldeGlobal)}</small></span>
                      <span><strong>${client.profil.segment}</strong><small>Seuil ${formaterFCFA(client.profil.seuilActuel)}</small></span>
                      <span><strong>${client.transactions[0]?.dateHeure ?? "Aucune"}</strong><small>${client.agenceOuverture}</small></span>
                      <span>${client.alerteId ? `<b class="client-alert">Alerte active</b>` : `<b class="client-clear">Suivi normal</b>`}</span>
                      <span class="directory-arrow">→</span>
                    </button>`
                  )
                  .join("")
          }
        </div>
      </section>
    `;

    const recherche = container.querySelector<HTMLInputElement>("#recherche")!;
    recherche.addEventListener("input", () => {
      requete = recherche.value;
      repeindre();
      container.querySelector<HTMLInputElement>("#recherche")?.focus();
    });
    container.querySelectorAll<HTMLButtonElement>("[data-filtre]").forEach((button) => button.addEventListener("click", () => {
      filtre = button.dataset.filtre as Filtre;
      repeindre();
    }));
    container.querySelectorAll<HTMLElement>("[data-id]").forEach((row) => row.addEventListener("click", () => {
      selectionnerClient(row.dataset.id!);
      navigate("/client");
    }));
  }

  repeindre();
}
