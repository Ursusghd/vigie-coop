import { invoke } from "@tauri-apps/api/core";
import { alerteCourante } from "../../selection";
import { nouvelleRacine, surface, texteErreur } from "../central/commun";

export async function afficherAide(zone: HTMLElement, reference: string, categorie = "") {
  zone.textContent = "Enregistrement de la consultation…";
  try {
    await invoke("consulter_aide", { reference });
    const conseil = /ppe|sanction/i.test(categorie)
      ? "Écartez les homonymes avec la date de naissance et la source officielle. Vérifiez les liens familiaux déclarés."
      : /réseau|reseau|mule/i.test(categorie)
      ? "Vérifiez la chronologie des transferts, les bénéficiaires communs et les liens économiques documentés."
      : "Comparez les flux à la médiane et au seuil personnel. Vérifiez la confiance du profil, la saison et les justificatifs d’origine des fonds.";
    zone.innerHTML = surface("Aide locale à l’analyse", "<p>" + conseil +
      "</p><p>Consignez les éléments vérifiés et le motif de votre décision. Aucun envoi à un modèle.</p>");
  } catch (erreur) {
    zone.textContent = texteErreur(erreur);
  }
}

export function renderAssistant(container: HTMLElement) {
  const zone = nouvelleRacine(container);
  const reference = alerteCourante();
  if (reference) void afficherAide(zone, reference);
  else zone.textContent = "Sélectionnez une alerte.";
}
