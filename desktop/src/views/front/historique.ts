import { dossiers, type Dossier, type StatutDossier } from "../../data/mock";
import { selectionnerMembre } from "../../selection";
import { navigate } from "../../router";
import { rendreBarreFiltres, brancherBarreFiltres, majResume } from "../../components/barre-filtres";

const LABELS: Record<"en_attente_validation" | "valide" | "renvoye", string> = {
  en_attente_validation: "En attente de validation",
  valide: "Validé",
  renvoye: "Renvoyé pour complément",
};

type Filtre = "tous" | "en_attente_validation" | "valide" | "renvoye";

function correspondTexte(d: Dossier, requete: string): boolean {
  if (!requete) return true;
  const champs = [
    `${d.recu.nom} ${d.recu.prenoms}`,
    d.recu.telephone,
    d.recu.numeroPiece,
  ].join(" ").toLowerCase();
  return champs.includes(requete.toLowerCase());
}

export function renderHistorique(container: HTMLElement) {
  const transmis = dossiers.filter((d) => d.statut !== "a_completer");
  const compte = (statut: StatutDossier) => transmis.filter((d) => d.statut === statut).length;

  container.innerHTML = `
    <div class="content__header">
      <div class="content__title">
        <span class="content__eyebrow">Front office</span>
        <h1>Mes dossiers transmis</h1>
        <p class="content__subtitle">Suivi opérationnel des dossiers déjà envoyés à la conformité, sans affichage des motifs sensibles.</p>
      </div>
    </div>

    ${rendreBarreFiltres({
      recherche: { placeholder: "Nom, téléphone ou numéro de pièce", libelle: "Rechercher un dossier", large: true },
      filtres: [
        { id: "tous", label: "Tous", compte: transmis.length },
        { id: "renvoye", label: "À corriger", compte: compte("renvoye") },
        { id: "en_attente_validation", label: "En attente", compte: compte("en_attente_validation") },
        { id: "valide", label: "Validés", compte: compte("valide") },
      ],
      filtreActif: "tous",
    })}

    <section class="surface">
      <div class="surface__body surface__body--flush" id="liste"></div>
    </section>
  `;

  const liste = container.querySelector("#liste")!;

  function repeindre(recherche: string, filtre: Filtre) {
    const resultats = transmis.filter(
      (d) => (filtre === "tous" || d.statut === filtre) && correspondTexte(d, recherche)
    );
    majResume(container, `${resultats.length} sur ${transmis.length}`);

    if (resultats.length === 0) {
      liste.innerHTML = `<div class="empty" style="padding: var(--space-8) var(--space-5);">
        <div class="empty__title">Aucun dossier ne correspond</div>
        <p>Modifiez la recherche ou revenez au filtre « Tous ».</p>
      </div>`;
      return;
    }

    liste.innerHTML = resultats
      .map(
        (d) => `
      <div class="dossier-card dossier-card--clic" data-id="${d.id}">
        <div class="dossier-card__main">
          <div class="dossier-card__nom">${d.recu.nom} ${d.recu.prenoms}</div>
          <div class="dossier-card__meta">
            <span>Transmis ${d.transmisLe}</span>
            <span class="dossier-card__dot"></span>
            <span>${d.recu.telephone}</span>
            <span class="dossier-card__dot"></span>
            <span>${d.recu.typePiece} ${d.recu.numeroPiece}</span>
          </div>
          ${d.statut === "renvoye" ? `<div class="dossier-card__detail dossier-card__manque">${d.motifRenvoi}</div>` : ""}
        </div>
        <span class="severity severity--${d.statut === "renvoye" ? "moderee" : "info"}">
          ${LABELS[d.statut as Exclude<StatutDossier, "a_completer">]}
        </span>
      </div>
    `
      )
      .join("");

    liste.querySelectorAll<HTMLElement>("[data-id]").forEach((row) => {
      row.addEventListener("click", () => {
        selectionnerMembre(row.dataset.id!);
        navigate("/front/membre");
      });
    });
  }

  brancherBarreFiltres(container, "tous", ({ recherche, filtre }) => repeindre(recherche, filtre as Filtre));
  repeindre("", "tous");
}
