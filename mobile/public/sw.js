// Service worker minimal : il rend l'application installable et évite de
// retélécharger les ressources à chaque ouverture. L'agent paie sa connexion,
// une application qui se recharge sans cesse lui coûte de l'argent.

// v2 : purge des caches v1, qui ont pu stocker des réponses de l'API
// (correspondances de sanctions nominatives) avant l'exclusion ci-dessous.
const VERSION = "vigie-coop-mobile-v2";
const COQUE = ["/", "/index.html", "/manifest.webmanifest", "/icone.svg"];

self.addEventListener("install", (e) => {
  e.waitUntil(caches.open(VERSION).then((c) => c.addAll(COQUE)).then(() => self.skipWaiting()));
});

self.addEventListener("activate", (e) => {
  e.waitUntil(
    caches
      .keys()
      .then((cles) => Promise.all(cles.filter((c) => c !== VERSION).map((c) => caches.delete(c))))
      .then(() => self.clients.claim())
  );
});

// Le réseau d'abord : les alertes doivent être fraîches. Le cache ne sert que
// de secours, pour que l'application s'ouvre malgré une coupure.
//
// Les appels à l'API du poste (/api/…) et toute requête vers une autre
// origine (le poste de conformité en est une) ne passent JAMAIS par le
// cache : ils portent des données de sanctions nominatives protégées par
// jeton, qui n'ont pas à rester en clair dans le stockage du téléphone.
// Sans respondWith, le navigateur les envoie directement au réseau.
self.addEventListener("fetch", (e) => {
  if (e.request.method !== "GET") return;
  const url = new URL(e.request.url);
  if (url.origin !== self.location.origin || url.pathname.startsWith("/api/")) return;
  e.respondWith(
    fetch(e.request)
      .then((reponse) => {
        const copie = reponse.clone();
        caches.open(VERSION).then((c) => c.put(e.request, copie));
        return reponse;
      })
      .catch(() => caches.match(e.request).then((r) => r ?? caches.match("/index.html")))
  );
});

// Notification poussée : la charge utile ne porte ni nom de client ni motif.
self.addEventListener("push", (e) => {
  let contenu = { gravite: "critique", categorie: "alerte", echeance: "" };
  try {
    contenu = e.data ? e.data.json() : contenu;
  } catch {
    /* charge utile illisible : on notifie quand même */
  }
  e.waitUntil(
    self.registration.showNotification("VIGIE-Coop", {
      body: `Alerte ${contenu.gravite}${contenu.echeance ? ` · échéance dans ${contenu.echeance}` : ""}`,
      icon: "/icone-192.png",
      badge: "/icone-192.png",
      tag: "vigie-alerte",
      requireInteraction: contenu.gravite === "critique",
    })
  );
});

self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  e.waitUntil(self.clients.openWindow("/"));
});
