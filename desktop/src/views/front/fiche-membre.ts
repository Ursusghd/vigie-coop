import {
  dossiers,
  estComplet,
  elementsManquants,
  tauxCompletude,
  totalElementsAttendus,
  totalElementsCompletes,
  type FichierJoint,
} from "../../data/mock";
import { membreCourant } from "../../selection";
import { navigate } from "../../router";

const TYPES_ACCEPTES = ".pdf,.jpg,.jpeg,.png";

const LABEL_STATUT: Record<string, string> = {
  en_attente_validation: "En attente de validation par l'agent de conformité",
  valide: "Compte validé",
};

function tailleLisible(octets: number): string {
  if (octets < 1_000_000) return `${Math.round(octets / 1000)} Ko`;
  return `${(octets / 1_000_000).toFixed(1)} Mo`;
}

function versFichierJoint(fichier: File): FichierJoint {
  return { nom: fichier.name, taille: fichier.size, type: fichier.type };
}

export function renderFicheMembre(container: HTMLElement) {
  const id = membreCourant();
  const dossier = dossiers.find((d) => d.id === id);

  if (!dossier) {
    container.innerHTML = `<div class="empty"><div class="empty__title">Aucun membre sélectionné</div></div>`;
    return;
  }

  function repeindre() {
    container.innerHTML = "";
    const wrap = document.createElement("div");
    const manque = elementsManquants(dossier!);
    const complet = estComplet(dossier!);
    const actionRequise = dossier!.statut === "a_completer" || dossier!.statut === "renvoye";
    const taux = tauxCompletude(dossier!);
    const completes = totalElementsCompletes(dossier!);
    const attendus = totalElementsAttendus(dossier!);

    wrap.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Dossier membre</span>
          <h1>${dossier!.recu.nom} ${dossier!.recu.prenoms}</h1>
          <p class="content__subtitle">Compléments documentaires avant transmission à la conformité.</p>
        </div>
        <div class="content__actions">
          <button class="btn btn--ghost" id="retour-front">Retour</button>
        </div>
      </div>

      ${
        dossier!.statut === "renvoye"
          ? `<div class="alerte-inline">
               <div class="alerte-inline__titre">Dossier renvoyé par l'agent de conformité</div>
               <div>${dossier!.motifRenvoi}</div>
             </div>`
          : ""
      }

      <div class="member-layout">
        <div class="member-main">
          <section class="surface">
            <div class="surface__header">
              <div>
                <div class="surface__title">Données reçues du système existant</div>
                <div class="surface__meta">Lecture seule</div>
              </div>
            </div>
            <div class="surface__body field-grid">
              <div class="field"><span class="field__label">Date de naissance</span><span class="field__value">${dossier!.recu.dateNaissance}</span></div>
              <div class="field"><span class="field__label">Lieu de naissance</span><span class="field__value">${dossier!.recu.lieuNaissance}</span></div>
              <div class="field"><span class="field__label">Nationalité</span><span class="field__value">${dossier!.recu.nationalite}</span></div>
              <div class="field"><span class="field__label">Pièce d'identité</span><span class="field__value">${dossier!.recu.typePiece} · ${dossier!.recu.numeroPiece}</span></div>
              <div class="field"><span class="field__label">Téléphone</span><span class="field__value">${dossier!.recu.telephone}</span></div>
              <div class="field"><span class="field__label">Adresse</span><span class="field__value">${dossier!.recu.adresse}</span></div>
              <div class="field"><span class="field__label">Profession</span><span class="field__value">${dossier!.recu.profession}</span></div>
              <div class="field"><span class="field__label">Activité</span><span class="field__value">${dossier!.recu.activite}</span></div>
              <div class="field"><span class="field__label">Revenu mensuel estimé</span><span class="field__value">${dossier!.recu.revenuMensuelEstime}</span></div>
            </div>
          </section>

          <section class="surface">
            <div class="surface__header">
              <div>
                <div class="surface__title">Pièces du titulaire</div>
                <div class="surface__meta">PDF, JPG ou PNG</div>
              </div>
            </div>
            <div class="surface__body">
              <div class="doc-grid" id="pieces"></div>
            </div>
          </section>

          <section class="surface">
            <div class="surface__header">
              <div>
                <div class="surface__title">Mandataires déclarés</div>
                <div class="surface__meta">${dossier!.mandataires.length} personne(s)</div>
              </div>
            </div>
            <div class="surface__body" id="mandataires"></div>
          </section>

          <div class="action-footer">
            ${
              actionRequise
                ? complet
                  ? `<p class="fiche__ok">Dossier complet, prêt à transmettre.</p>`
                  : `<p class="fiche__manque">Il manque encore : ${manque.join(" · ")}</p>`
                : `<p class="fiche__ok">${LABEL_STATUT[dossier!.statut]}</p>`
            }
            ${
              actionRequise
                ? `<button class="btn btn--primary" id="transmettre" ${complet ? "" : "disabled"}>
                     ${dossier!.statut === "renvoye" ? "Retransmettre" : "Transmettre"} à l'agent de conformité
                   </button>`
                : ""
            }
          </div>
        </div>

        <aside class="member-side">
          <section class="surface summary-rail">
            <div class="surface__header">
              <div class="surface__title">Complétude</div>
              <span class="severity severity--${complet ? "info" : "moderee"}">${complet ? "Prêt" : "À compléter"}</span>
            </div>
            <div class="surface__body">
              <div class="summary-rail__score">
                <span class="summary-rail__value">${taux}%</span>
                <span class="summary-rail__label">${completes}/${attendus} éléments</span>
              </div>
              <div class="progress" style="margin-bottom: var(--space-5);">
                <div class="progress__track"><div class="progress__bar" style="width: ${taux}%"></div></div>
              </div>
              ${
                manque.length > 0
                  ? `<ul class="quick-list">${manque
                      .map(
                        (m, i) => `
                    <li class="quick-list__item">
                      <span class="quick-list__mark">${i + 1}</span>
                      <div>
                        <div class="quick-list__title">${m}</div>
                        <div class="quick-list__text">Requis avant transmission.</div>
                      </div>
                    </li>
                  `
                      )
                      .join("")}</ul>`
                  : `<p class="fiche__ok">Toutes les pièces nécessaires sont présentes.</p>`
              }
            </div>
          </section>
        </aside>
      </div>
    `;
    container.appendChild(wrap);
    wrap.querySelector("#retour-front")?.addEventListener("click", () => navigate("/front/tableau-bord"));

    // --- Pièces ---
    const piecesEl = wrap.querySelector("#pieces")!;
    piecesEl.innerHTML = dossier!.piecesRequises
      .map(
        (p) => `
      <div class="doc-tile${p.fichier ? "" : " doc-tile--missing"}">
        <div class="doc-tile__top">
          <div class="doc-tile__name">${p.label}</div>
          ${p.fichier ? `<span class="severity severity--info">Déposée</span>` : `<span class="severity severity--moderee">Manquante</span>`}
        </div>
        <div>
          ${
            p.fichier
              ? `<div class="doc-tile__meta">${p.fichier.nom} · ${tailleLisible(p.fichier.taille)}</div>`
              : `<div class="doc-tile__meta">Aucun fichier joint</div>`
          }
        </div>
        <div class="fiche__action-fichier">
          <input type="file" accept="${TYPES_ACCEPTES}" data-input-piece="${p.id}" class="fiche__input-fichier" />
          <button class="btn btn--sm" data-choisir-piece="${p.id}">${p.fichier ? "Remplacer" : "Joindre un fichier"}</button>
        </div>
      </div>
    `
      )
      .join("");

    piecesEl.querySelectorAll<HTMLButtonElement>("[data-choisir-piece]").forEach((btn) => {
      btn.addEventListener("click", () => {
        piecesEl.querySelector<HTMLInputElement>(`[data-input-piece="${btn.dataset.choisirPiece}"]`)!.click();
      });
    });

    piecesEl.querySelectorAll<HTMLInputElement>("[data-input-piece]").forEach((input) => {
      input.addEventListener("change", () => {
        const fichier = input.files?.[0];
        if (!fichier) return;
        const piece = dossier!.piecesRequises.find((p) => p.id === input.dataset.inputPiece)!;
        piece.fichier = versFichierJoint(fichier);
        repeindre();
      });
    });

    // --- Mandataires ---
    const mandatairesEl = wrap.querySelector("#mandataires")!;
    mandatairesEl.innerHTML =
      dossier!.mandataires.length === 0
        ? `<p class="fiche__vide">Aucun mandataire déclaré.</p>`
        : dossier!.mandataires
            .map(
              (m, i) => `
      <div class="mandataire">
        <div class="mandataire__entete">
          <div>
            <div class="dossier-card__nom">${m.nom}</div>
            <div class="dossier-card__detail">${m.lienParente}</div>
          </div>
          ${m.fichierPiece && m.npi ? `<span class="severity severity--info">✓ Complet</span>` : ""}
        </div>
        ${
          m.fichierPiece && m.npi
            ? ""
            : `
          <div class="mandataire__form">
            <label class="login__label">Numéro personnel d'identification</label>
            <input class="login__input" data-npi="${i}" value="${m.npi ?? ""}" placeholder="NPI" />
            <label class="login__label">Type de pièce</label>
            <input class="login__input" data-type="${i}" value="${m.typePiece ?? ""}" placeholder="Ex. Carte nationale d'identité" />
            <label class="login__label">Numéro de pièce</label>
            <input class="login__input" data-numero="${i}" value="${m.numeroPiece ?? ""}" placeholder="Numéro" />

            <label class="login__label">Pièce d'identité (fichier numérique ou scan)</label>
            <div class="fiche__action-fichier fiche__action-fichier--bloc">
              ${m.fichierPiece ? `<span class="dossier-card__detail">${m.fichierPiece.nom} · ${tailleLisible(m.fichierPiece.taille)}</span>` : ""}
              <input type="file" accept="${TYPES_ACCEPTES}" data-input-mandataire="${i}" class="fiche__input-fichier" />
              <button class="btn btn--sm" type="button" data-choisir-mandataire="${i}">
                ${m.fichierPiece ? "Remplacer" : "Joindre un fichier"}
              </button>
            </div>

            <button class="btn btn--sm btn--primary" data-enregistrer-mandataire="${i}" style="margin-top: var(--space-3);">
              Enregistrer
            </button>
          </div>
        `
        }
      </div>
    `
            )
            .join("");

    mandatairesEl.querySelectorAll<HTMLButtonElement>("[data-choisir-mandataire]").forEach((btn) => {
      btn.addEventListener("click", () => {
        mandatairesEl.querySelector<HTMLInputElement>(`[data-input-mandataire="${btn.dataset.choisirMandataire}"]`)!.click();
      });
    });

    // Fichier de mandataire choisi en mémoire tant que "Enregistrer" n'a pas été cliqué
    const fichiersMandatairesEnAttente = new Map<number, FichierJoint>();

    mandatairesEl.querySelectorAll<HTMLInputElement>("[data-input-mandataire]").forEach((input) => {
      input.addEventListener("change", () => {
        const fichier = input.files?.[0];
        if (!fichier) return;
        const i = Number(input.dataset.inputMandataire);
        fichiersMandatairesEnAttente.set(i, versFichierJoint(fichier));

        const bouton = mandatairesEl.querySelector<HTMLButtonElement>(`[data-choisir-mandataire="${i}"]`)!;
        bouton.textContent = `${fichier.name} · Remplacer`;
      });
    });

    mandatairesEl.querySelectorAll<HTMLButtonElement>("[data-enregistrer-mandataire]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const i = Number(btn.dataset.enregistrerMandataire);
        const m = dossier!.mandataires[i];
        const npi = (wrap.querySelector(`[data-npi="${i}"]`) as HTMLInputElement).value.trim();
        const type = (wrap.querySelector(`[data-type="${i}"]`) as HTMLInputElement).value.trim();
        const numero = (wrap.querySelector(`[data-numero="${i}"]`) as HTMLInputElement).value.trim();
        const fichier = fichiersMandatairesEnAttente.get(i) ?? m.fichierPiece;

        if (!npi || !type || !numero || !fichier) return;

        m.npi = npi;
        m.typePiece = type;
        m.numeroPiece = numero;
        m.fichierPiece = fichier;
        repeindre();
      });
    });

    // Transmission (ou retransmission après correction)
    wrap.querySelector("#transmettre")?.addEventListener("click", () => {
      dossier!.statut = "en_attente_validation";
      dossier!.transmisLe = "à l'instant";
      dossier!.motifRenvoi = undefined;
      navigate("/front/tableau-bord");
    });
  }

  repeindre();
}
