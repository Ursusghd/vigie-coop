// Pont vers l'enveloppe Android (Capacitor, dossier mobile/android).
//
// Le même code tourne dans un navigateur (PWA) et dans l'APK. Deux choses
// seulement diffèrent, et elles sont toutes ici :
//   - l'export PDF : window.print() ne fait rien dans la WebView d'une
//     application Android, il passe donc par le plugin natif « Impression »
//     (android/app/src/main/java/.../ImpressionPlugin.java) ;
//   - le Service Worker : inutile dans l'APK, dont les fichiers sont déjà
//     embarqués dans le paquet (voir main.ts).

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
