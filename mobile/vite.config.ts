import { defineConfig } from "vite";

// Pas de framework, pas de police embarquée : le budget est de 80 Ko pour
// l'ensemble, service worker compris, sur des téléphones d'entrée de gamme.
// (Dépassé depuis la liaison à la base centrale : environ 88 Ko, soit 26 Ko
// une fois compressés, seule taille qui compte sur le réseau.)
export default defineConfig({
  server: { port: 1421, host: true },
  build: {
    target: "es2020",
    cssMinify: true,
    reportCompressedSize: true,
  },
});
