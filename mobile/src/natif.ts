// Pont vers l'enveloppe Android (Capacitor, dossier mobile/android).
//
// Le même code tourne dans un navigateur (PWA) et dans l'APK. Deux choses
// seulement diffèrent, et elles sont toutes ici :
//   - l'export PDF : window.print() ne fait rien dans la WebView d'une
//     application Android, il passe donc par le plugin natif « Impression »
//     (android/app/src/main/java/.../ImpressionPlugin.java) ;
//   - le Service Worker : inutile dans l'APK, dont les fichiers sont déjà
//     embarqués dans le paquet (voir main.ts).

import { App } from "@capacitor/app";
import { Capacitor, registerPlugin } from "@capacitor/core";

interface ImpressionPlugin {
  imprimer(options: { titre: string }): Promise<void>;
}

const Impression = registerPlugin<ImpressionPlugin>("Impression");

/** `true` dans l'APK Android, `false` dans un navigateur. */
export function estNatif(): boolean {
  return Capacitor.isNativePlatform();
}

/** Ouvre la boîte de dialogue d'impression (« Enregistrer au format PDF »)
 * sur le document affiché dans `.imprimable`. Le titre devient le nom
 * proposé pour le fichier PDF sous Android. */
export function imprimerDocument(titre: string) {
  if (!estNatif()) {
    window.print();
    return;
  }
  void Impression.imprimer({ titre }).catch(() => {
    // Plugin absent ou service d'impression désactivé : dernier recours.
    window.print();
  });
}

// --- Bouton retour d'Android -------------------------------------------------
//
// Sans ce branchement, la WebView n'a pas d'historique (l'application change
// d'écran sans changer d'adresse) et Android ferme l'application au premier
// appui sur « retour ». Ici, l'appui fait ce que ferait le doigt :
//   1. une fenêtre ouverte par-dessus l'écran (voile) : elle se ferme ;
//   2. un bouton « ← … » en haut de l'écran : il est actionné ;
//   3. sinon (premier écran de la session, ou écran de connexion) :
//      l'application passe en arrière-plan sans fermer la session, et
//      seulement au second appui dans les 2 secondes, avec un message entre
//      les deux. Pour se déconnecter, le bouton « Quitter » reste le seul
//      chemin : il est inscrit au journal.


/** Élément cliquable qui ramène à l'écran précédent, s'il y en a un. */
function cibleRetour(): HTMLElement | null {
  const voiles = document.querySelectorAll<HTMLElement>(".voile");
  const voile = voiles[voiles.length - 1];
  if (voile) {
    return voile.querySelector<HTMLElement>("#annuler, [data-retour]") ?? voile;
  }
  // Seuls les boutons « ← … » reviennent en arrière ; « Quitter » déconnecte
  // et n'est jamais actionné par le bouton retour.
  const boutons = Array.from(document.querySelectorAll<HTMLElement>("#app .barre__retour, #app [data-retour]"));
  return boutons.find((b) => b.hasAttribute("data-retour") || (b.textContent ?? "").trim().startsWith("←")) ?? null;
}

function bulle(texte: string) {
  const b = document.createElement("div");
  b.className = "bulle-info";
  b.textContent = texte;
  document.body.appendChild(b);
  setTimeout(() => b.remove(), 2000);
}

let dernierAppui = 0;

export function brancherBoutonRetour() {
  if (!estNatif()) return;
  void App.addListener("backButton", () => {
    // Fenêtre de déconnexion forcée : le retour ne la ferme pas, la personne
    // doit lire le message (main.ts).
    if (document.querySelector(".deconnexion-forcee")) return;
    const cible = cibleRetour();
    if (cible) {
      if (cible.classList.contains("voile")) cible.remove();
      else cible.click();
      return;
    }
    const maintenant = Date.now();
    if (maintenant - dernierAppui < 2000) {
      void App.minimizeApp();
      dernierAppui = 0;
    } else {
      dernierAppui = maintenant;
      bulle("Appuyez encore sur retour pour réduire l'application");
    }
  });
}
