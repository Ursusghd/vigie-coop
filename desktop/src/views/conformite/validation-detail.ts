import { sessionActive } from "../../auth";
import { dossiers, attribuerNumeroCompte } from "../../data/mock";
import { membreCourant } from "../../selection";
import { navigate } from "../../router";

function tailleLisible(octets: number): string {
  if (octets < 1_000_000) return `${Math.round(octets / 1000)} Ko`;
  return `${(octets / 1_000_000).toFixed(1)} Mo`;
}

export function renderValidationDetail(container: HTMLElement) {
  const id = membreCourant();
  const dossier = dossiers.find((d) => d.id === id);

  if (!dossier) {
    container.innerHTML = `<div class="empty"><div class="empty__title">Aucun dossier sélectionné</div></div>`;
    return;
  }

  function repeindre() {
    let modeRenvoi = false;

    function dessiner() {
      container.innerHTML = `
        <div class="content__header">
          <h1>${dossier!.recu.nom} ${dossier!.recu.prenoms}</h1>
        </div>

        <div class="section">
          <div class="section__header"><span class="section__title">Identité reçue</span></div>
          <div class="card fiche__grille">
            <div><span class="fiche__label">Date de naissance</span>${dossier!.recu.dateNaissance}</div>
            <div><span class="fiche__label">Lieu de naissance</span>${dossier!.recu.lieuNaissance}</div>
            <div><span class="fiche__label">Nationalité</span>${dossier!.recu.nationalite}</div>
            <div><span class="fiche__label">Pièce d'identité</span>${dossier!.recu.typePiece} · ${dossier!.recu.numeroPiece}</div>
            <div><span class="fiche__label">Téléphone</span>${dossier!.recu.telephone}</div>
            <div><span class="fiche__label">Adresse</span>${dossier!.recu.adresse}</div>
            <div><span class="fiche__label">Profession</span>${dossier!.recu.profession}</div>
            <div><span class="fiche__label">Revenu mensuel estimé</span>${dossier!.recu.revenuMensuelEstime}</div>
          </div>
        </div>

        <div class="section">
          <div class="section__header"><span class="section__title">Pièces déposées</span></div>
          <div class="card">
            ${dossier!.piecesRequises
              .map(
                (p) => `
              <div class="dossier-card">
                <div class="dossier-card__nom">${p.label}</div>
                <div class="dossier-card__detail">${p.fichier ? `${p.fichier.nom} · ${tailleLisible(p.fichier.taille)}` : "Absente"}</div>
              </div>
            `
              )
              .join("")}
          </div>
        </div>

        ${
          dossier!.mandataires.length > 0
            ? `<div class="section">
                 <div class="section__header"><span class="section__title">Mandataires</span></div>
                 <div class="card">
                   ${dossier!.mandataires
                     .map(
                       (m) => `
                     <div class="dossier-card">
                       <div>
                         <div class="dossier-card__nom">${m.nom}</div>
                         <div class="dossier-card__detail">${m.lienParente} · NPI ${m.npi ?? "non renseigné"}</div>
                       </div>
                     </div>
                   `
                     )
                     .join("")}
                 </div>
               </div>`
            : ""
        }

        <div class="section">
          <div class="section__header"><span class="section__title">Contrôles automatiques</span></div>
          <div class="card fiche__grille">
            <div><span class="fiche__label">Listes de sanctions</span>Aucune correspondance</div>
            <div><span class="fiche__label">Personne politiquement exposée</span>Non</div>
            <div><span class="fiche__label">Résolution d'identité</span>Aucun doublon détecté</div>
          </div>
        </div>

        <div class="section" id="zone-renvoi"></div>

        <div class="fiche__bas">
          ${
            dossier!.statut === "en_attente_validation"
              ? `<p class="fiche__ok">En attente de votre décision.</p>
                 <div style="display:flex; gap: var(--space-3);">
                   <button class="btn btn--sm" id="renvoyer">Renvoyer au front officer</button>
                   <button class="btn btn--primary" id="valider">Valider et attribuer un compte</button>
                 </div>`
              : `<div>
                   <p class="fiche__ok">${
                     dossier!.statut === "valide"
                       ? `Compte ouvert${dossier!.numeroCompte ? ` sous le numéro ${dossier!.numeroCompte}` : ""}.`
                       : "Dossier renvoyé au front office, en attente de sa correction."
                   }</p>
                   ${
                     dossier!.statut === "valide" && dossier!.valideLe
                       ? `<p class="fiche__aide">Validé ${dossier!.valideLe} par ${dossier!.validePar}. Décision tracée et conservée dix ans.</p>`
                       : ""
                   }
                 </div>
                 <button class="btn btn--sm" id="retour-liste">Retour à la liste</button>`
          }
        </div>
      `;

      const zoneRenvoi = container.querySelector("#zone-renvoi")!;
      if (modeRenvoi) {
        zoneRenvoi.innerHTML = `
          <div class="card">
            <label class="login__label">Motif de renvoi transmis au front officer</label>
            <textarea class="login__input" id="motif" rows="3" style="resize: vertical;" placeholder="Ex. Acte de naissance illisible, merci de déposer un nouveau scan."></textarea>
            <p class="fiche__aide" style="margin: calc(-1 * var(--space-2)) 0 var(--space-3);">Ce motif doit rester opérationnel : pièce absente, illisible ou information à compléter.</p>
            <button class="btn btn--primary btn--sm" id="confirmer-renvoi" style="margin-top: var(--space-2);">Confirmer le renvoi</button>
          </div>
        `;
        container.querySelector("#confirmer-renvoi")?.addEventListener("click", () => {
          const motif = (container.querySelector("#motif") as HTMLTextAreaElement).value.trim();
          if (!motif) return;
          dossier!.statut = "renvoye";
          dossier!.motifRenvoi = motif;
          navigate("/validation");
        });
      }

      container.querySelector("#retour-liste")?.addEventListener("click", () => navigate("/validation"));

      container.querySelector("#renvoyer")?.addEventListener("click", () => {
        modeRenvoi = true;
        dessiner();
      });

      container.querySelector("#valider")?.addEventListener("click", () => {
        dossier!.numeroCompte = attribuerNumeroCompte();
        dossier!.statut = "valide";
        dossier!.valideLe = "à l'instant";
        dossier!.validePar = sessionActive()?.nom ?? "";
        dessiner();
      });
    }

    dessiner();
  }

  repeindre();
}
