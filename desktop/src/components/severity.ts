import type { Gravite } from "../data/mock";

const LABELS: Record<Gravite, string> = {
  critique: "Critique",
  elevee: "Élevée",
  moderee: "Modérée",
  info: "Info",
};

const MARKS: Record<Gravite, string> = {
  critique: "■",
  elevee: "▲",
  moderee: "●",
  info: "○",
};

/** Badge de gravité : forme + mot + intensité de l'accent. Jamais la couleur seule. */
export function severityBadge(gravite: Gravite): string {
  return `<span class="severity severity--${gravite}">
    <span class="severity__mark">${MARKS[gravite]}</span>${LABELS[gravite].toUpperCase()}
  </span>`;
}
