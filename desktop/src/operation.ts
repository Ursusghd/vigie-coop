import { invoke as executer, type InvokeArgs } from "@tauri-apps/api/core";

// Un indicateur par appel lent. Un résultat rapide ne fait pas clignoter l’écran.
export async function invoke<T>(commande: string, args?: InvokeArgs): Promise<T> {
  const libelle = /pdf|exporter_rapport/.test(commande) ? "Création du document…"
    : /import/.test(commande) ? "Import en cours…"
    : /^(detect_|evaluer_|central_synchroniser|refresh_network|performance_moteur)/.test(commande) ? "Analyse en cours…" : "";
  if (!libelle) return executer<T>(commande,args);
  const statut = document.createElement("div");
  statut.setAttribute("role","status");
  statut.className = "avertissement-global";
  statut.style.pointerEvents = "none";
  statut.textContent = libelle;
  const delai = window.setTimeout(()=>document.body.appendChild(statut),300);
  try { return await executer<T>(commande,args); }
  finally { window.clearTimeout(delai); statut.remove(); }
}
