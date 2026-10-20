import { invoke } from "@tauri-apps/api/core";

// Jeton d'appairage de l'API mobile (src-tauri/src/api.rs, S02). Le backend
// ne renvoie jamais la valeur du jeton : seulement le chemin du fichier
// api-token.txt qui la contient, à lire sur le poste puis à saisir sur le
// mobile.

export function renouvelerJetonApi(): Promise<string> {
  return invoke<string>("renouveler_jeton_api");
}
