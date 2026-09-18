// Rendu Markdown minimal pour les réponses de l'assistant local : gras,
// italique, code en ligne, listes à puces et numérotées, paragraphes.
// Volontairement sans dépendance externe (cohérent avec le reste du projet,
// sans framework) et sans jamais interpréter de HTML : le texte est échappé
// avant toute reconnaissance de syntaxe, donc aucune balise fournie par le
// modèle ne peut s'exécuter — seules les balises que cette fonction construit
// elle-même apparaissent dans le résultat.

function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/g, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#039;" })[character]!);
}

function renderInline(escapedLine: string): string {
  return escapedLine
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/(?<![*\w])\*([^*\n]+)\*(?!\w)/g, "<em>$1</em>")
    .replace(/(?<![*\w])_([^_\n]+)_(?!\w)/g, "<em>$1</em>");
}

function isBulletLine(line: string): boolean {
  return /^[-*]\s+/.test(line);
}

function isNumberedLine(line: string): boolean {
  return /^\d+[.)]\s+/.test(line);
}

/** Convertit un texte Markdown restreint en HTML sûr à insérer via innerHTML. */
export function renderMarkdownLite(source: string): string {
  const blocks = source.replace(/\r\n/g, "\n").split(/\n{2,}/);

  return blocks
    .map((block) => {
      const lines = block.split("\n").filter((line) => line.trim().length > 0);
      if (lines.length === 0) return "";

      if (lines.every(isBulletLine)) {
        const items = lines.map((line) => `<li>${renderInline(escapeHtml(line.replace(/^[-*]\s+/, "")))}</li>`).join("");
        return `<ul>${items}</ul>`;
      }
      if (lines.every(isNumberedLine)) {
        const items = lines.map((line) => `<li>${renderInline(escapeHtml(line.replace(/^\d+[.)]\s+/, "")))}</li>`).join("");
        return `<ol>${items}</ol>`;
      }

      const paragraph = lines.map((line) => renderInline(escapeHtml(line))).join("<br>");
      return `<p>${paragraph}</p>`;
    })
    .filter(Boolean)
    .join("");
}
