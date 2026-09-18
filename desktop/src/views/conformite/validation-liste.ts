import { dossiers, type Dossier, type StatutDossier } from "../../data/mock";
import { selectionnerMembre } from "../../selection";
import { navigate } from "../../router";
import { rendreBarreFiltres, brancherBarreFiltres, majResume } from "../../components/barre-filtres";

// L'écran ne se limite pas à la file en attente : l'agent doit pouvoir
// retrouver ce qu'il a déjà validé ou renvoyé, sans changer d'écran.
type Filtre = "en_attente_validation" | "valide" | "renvoye" | "tous";

const LABELS: Record<Exclude<StatutDossier, "a_completer">, string> = {
  en_attente_validation: "En attente",
  valide: "Validé",
  renvoye: "Renvoyé",
};

function correspondTexte(d: Dossier, requete: string): boolean {
  if (!requete) return true;
  const champs = [
    `${d.recu.nom} ${d.recu.prenoms}`,
    d.recu.telephone,
    d.recu.numeroPiece,
    d.recu.profession,
  ].join(" ").toLowerCase();
  return champs.includes(requete.toLowerCase());
}

export function renderValidationListe(container: HTMLElement) {
  const instruisables = dossiers.filter((d) => d.statut !== "a_completer");
  const compte = (statut: StatutDossier) => instruisables.filter((d) => d.statut === statut).length;

  container.innerHTML = `
    <div class="content__header">
      <div class="content__title">
        <span class="content__eyebrow">Conformité</span>
        <h1>Validation des comptes</h1>
        <p class="content__subtitle">Instruire les dossiers transmis par le front office avant l'ouverture effective du compte.</p>
      </div>
    </div>

    ${rendreBarreFiltres({
      recherche: { placeholder: "Nom, téléphone, pièce ou profession", libelle: "Rechercher un dossier", large: true },
      filtres: [
        { id: "en_attente_validation", label: "À instruire", compte: compte("en_attente_validation") },
        { id: "renvoye", label: "Renvoyés", compte: compte("renvoye") },
        { id: "valide", label: "Validés", compte: compte("valide") },
        { id: "tous", label: "Tous", compte: instruisables.length },
      ],
      filtreActif: "en_attente_validation",
    })}

    <section class="surface">
      <div class="surface__body surface__body--flush" id="liste"></div>
    </section>
  `;

  const liste = container.querySelector("#liste")!;

  function repeindre(recherche: string, filtre: Filtre) {
    const resultats = instruisables.filter(
      (d) => (filtre === "tous" || d.statut === filtre) && correspondTexte(d, recherche)
    );
    majResume(container, `${resultats.length} sur ${instruisables.length}`);

    if (resultats.length === 0) {
      liste.innerHTML = `<div class="empty" style="padding: var(--space-8) var(--space-5);">
        <div class="empty__title">Aucun dossier ne correspond</div>
        <p>Modifiez la recherche ou changez de filtre.</p>
      </div>`;
      return;
    }

    liste.innerHTML = resultats
      .map((d) => {
        const enAttente = d.statut === "en_attente_validation";
        return `
      <div class="dossier-card">
        <div class="dossier-card__main">
          <div class="dossier-card__nom">${d.recu.nom} ${d.recu.prenoms}</div>
          <div class="dossier-card__meta">
            <span>Transmis ${d.transmisLe}</span>
            <span class="dossier-card__dot"></span>
            <span>${d.recu.profession}</span>
            <span class="dossier-card__dot"></span>
            <span>${d.mandataires.length} mandataire${d.mandataires.length > 1 ? "s" : ""}</span>
          </div>
        </div>
        <div class="dossier-card__actions">
          <span class="severity severity--${d.statut === "renvoye" ? "moderee" : "info"}">
            ${LABELS[d.statut as Exclude<StatutDossier, "a_completer">]}
          </span>
          <button class="btn btn--sm${enAttente ? " btn--primary" : ""}" data-id="${d.id}">
            ${enAttente ? "Instruire" : "Consulter"}
          </button>
        </div>
      </div>
    `;
      })
      .join("");

    liste.querySelectorAll<HTMLButtonElement>("[data-id]").forEach((btn) => {
      btn.addEventListener("click", () => {
        selectionnerMembre(btn.dataset.id!);
        navigate("/validation/dossier");
      });
    });
  }

  brancherBarreFiltres(container, "en_attente_validation", ({ recherche, filtre }) =>
    repeindre(recherche, filtre as Filtre)
  );
  repeindre("", "en_attente_validation");
}
