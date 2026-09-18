import { dossiers, elementsManquants, tauxCompletude, type Dossier } from "../../data/mock";
import { selectionnerMembre } from "../../selection";
import { navigate } from "../../router";
import { rendreBarreFiltres, brancherBarreFiltres, majResume } from "../../components/barre-filtres";

type Filtre = "tous" | "presque" | "mandataire" | "aucune_piece";

function mandataireIncomplet(d: Dossier): boolean {
  return d.mandataires.some((m) => m.fichierPiece === null || !m.npi);
}

function aucunePiece(d: Dossier): boolean {
  return d.piecesRequises.every((p) => p.fichier === null);
}

function correspondFiltre(d: Dossier, filtre: Filtre): boolean {
  if (filtre === "tous") return true;
  if (filtre === "presque") return elementsManquants(d).length === 1;
  if (filtre === "mandataire") return mandataireIncomplet(d);
  return aucunePiece(d);
}

function correspondTexte(d: Dossier, requete: string): boolean {
  if (!requete) return true;
  const champs = [
    `${d.recu.nom} ${d.recu.prenoms}`,
    d.recu.telephone,
    d.recu.numeroPiece,
    d.recu.activite,
    d.recu.profession,
  ].join(" ").toLowerCase();
  return champs.includes(requete.toLowerCase());
}

export function renderListeMembres(container: HTMLElement) {
  const aCompleter = dossiers.filter((d) => d.statut === "a_completer");

  const filtres = [
    { id: "tous", label: "Tous", compte: aCompleter.length },
    { id: "presque", label: "Presque complets", compte: aCompleter.filter((d) => elementsManquants(d).length === 1).length },
    { id: "mandataire", label: "Mandataire à identifier", compte: aCompleter.filter(mandataireIncomplet).length },
    { id: "aucune_piece", label: "Aucune pièce", compte: aCompleter.filter(aucunePiece).length },
  ];

  container.innerHTML = `
    <div class="content__header">
      <div class="content__title">
        <span class="content__eyebrow">Front office</span>
        <h1>Nouveaux membres</h1>
        <p class="content__subtitle">${aCompleter.length} dossiers reçus du système existant attendent des pièces ou l'identification complète d'un mandataire.</p>
      </div>
    </div>

    ${rendreBarreFiltres({
      recherche: { placeholder: "Nom, téléphone, pièce ou activité", libelle: "Rechercher un dossier", large: true },
      filtres,
      filtreActif: "tous",
    })}

    <section class="surface">
      <div class="surface__body surface__body--flush" id="liste"></div>
    </section>
  `;

  const liste = container.querySelector("#liste")!;

  function repeindre(recherche: string, filtre: Filtre) {
    const resultats = aCompleter.filter((d) => correspondFiltre(d, filtre) && correspondTexte(d, recherche));
    majResume(container, `${resultats.length} sur ${aCompleter.length}`);

    if (resultats.length === 0) {
      liste.innerHTML = `<div class="empty" style="padding: var(--space-8) var(--space-5);">
        <div class="empty__title">Aucun dossier ne correspond</div>
        <p>Modifiez la recherche ou revenez au filtre « Tous ».</p>
      </div>`;
      return;
    }

    liste.innerHTML = resultats
      .map((d) => {
        const manque = elementsManquants(d);
        const taux = tauxCompletude(d);
        return `
      <div class="work-item">
        <div class="work-item__main">
          <div class="work-item__name">${d.recu.nom} ${d.recu.prenoms}</div>
          <div class="dossier-card__meta">
            <span>${d.recu.profession}</span>
            <span class="dossier-card__dot"></span>
            <span>${d.recu.telephone}</span>
            <span class="dossier-card__dot"></span>
            <span>Reçu ${d.recuLe}</span>
          </div>
          <div class="work-item__missing">Il manque : ${manque.join(" · ")}</div>
        </div>
        <div class="work-item__status">
          <div class="progress">
            <div class="progress__track"><div class="progress__bar" style="width: ${taux}%"></div></div>
            <div class="progress__label">${taux}% complet</div>
          </div>
        </div>
        <div class="dossier-card__actions">
          <button class="btn btn--sm" data-id="${d.id}">Compléter</button>
        </div>
      </div>
    `;
      })
      .join("");

    liste.querySelectorAll<HTMLButtonElement>("[data-id]").forEach((btn) => {
      btn.addEventListener("click", () => {
        selectionnerMembre(btn.dataset.id!);
        navigate("/front/membre");
      });
    });
  }

  brancherBarreFiltres(container, "tous", ({ recherche, filtre }) => repeindre(recherche, filtre as Filtre));
  repeindre("", "tous");
}
