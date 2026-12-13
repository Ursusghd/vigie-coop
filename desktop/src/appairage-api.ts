import { invoke } from "@tauri-apps/api/core";

// Jeton d'appairage de l'API mobile (src-tauri/src/api.rs, S02). Le backend
// ne renvoie jamais la valeur du jeton : seulement le chemin du fichier
// api-token.txt qui la contient, à lire sur le poste puis à saisir sur le
// mobile.

export function renouvelerJetonApi(): Promise<string> {
  return invoke<string>("renouveler_jeton_api");
}

/** État de l'API du poste : HTTPS, empreinte du certificat, fichiers des
 * jetons (jamais leur valeur). Réservé à la conformité. */
export interface EtatApi {
  port: number;
  https: boolean;
  empreinteCertificat: string | null;
  fichierJetonAppairage: string;
  fichierJetonIntegration: string;
}

export function lireEtatApi(): Promise<EtatApi> {
  return invoke<EtatApi>("etat_api");
}

/** Jeton du système d'information de la Coopec (filtrage, dépôt d'opérations). */
export function renouvelerJetonIntegration(): Promise<string> {
  return invoke<string>("renouveler_jeton_integration");
}

/** Superadmin : copie chiffrée de toutes les bases ; renvoie le dossier. */
export function sauvegarderBases(): Promise<string> {
  return invoke<string>("sauvegarder_bases");
}

/** Superadmin : nouvelle clé des bases, appliquée au prochain démarrage. */
export function renouvelerCleBases(): Promise<void> {
  return invoke<void>("renouveler_cle_bases");
}

/** Dossier de dépôt du core banking et derniers fichiers (ou extractions du
 * connecteur) traités automatiquement. */
export interface ResultatDepot {
  fichier: string;
  nature: string;
  reussi: boolean;
  message: string;
  lignes: number;
  rejetees: number;
  alertes: number;
  le: string;
}

export function lireEtatDepot(): Promise<{ dossier: string; derniers: ResultatDepot[] }> {
  return invoke<{ dossier: string; derniers: ResultatDepot[] }>("etat_depot");
}
