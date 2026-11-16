import { defineConfig } from "vite";

// Pas de framework, pas de police embarquée : le budget est de 80 Ko pour
// l'ensemble, service worker compris, sur des téléphones d'entrée de gamme.
// (Avec la liaison à la base centrale : environ 78 Ko, il ne reste presque
// plus de marge.)
export default defineConfig({
  server: { port: 1421, host: true },
  build: {
    target: "es2020",
    cssMinify: true,
    reportCompressedSize: true,
  },
});
