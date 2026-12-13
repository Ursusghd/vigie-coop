import { sessionActive } from "./auth";

const etats = new Map<string, boolean>();
function cle() {
  const s = sessionActive();
  return s ? "vigie.sync." + s.mode + "." + (s.identifiant ?? "demo") : "";
}

export function suivi(mode: "central" | "demo") {
  const id = cle();
  return (joignable: boolean, synchronise = false) => {
    if (!id || id !== cle() || sessionActive()?.mode !== mode) return;
    etats.set(id, joignable);
    if (synchronise) {
      try { localStorage.setItem(id, new Date().toISOString()); } catch { /* stockage indisponible */ }
    }
  };
}

export function bandeauSync(compter: () => number) {
  const zone = document.createElement("div");
  zone.id = "synchro-mobile";
  document.body.prepend(zone);
  function peindre() {
    const id = cle();
    zone.hidden = !id;
    if (!id) return;
    const enLigne = navigator.onLine && etats.get(id) !== false;
    let date = "";
    try { date = localStorage.getItem(id) ?? ""; } catch { /* indisponible */ }
    const heure = date ? new Date(date).toLocaleString("fr-FR", {day:"2-digit",month:"2-digit",hour:"2-digit",minute:"2-digit"}) : "jamais";
    zone.classList.toggle("hors-ligne", !enLigne);
    zone.textContent = [enLigne ? "En ligne" : "Hors ligne", compter()+" en attente", "Synchro "+heure].join(" · ");
  }
  window.addEventListener("offline", peindre);
  window.addEventListener("online", peindre);
  window.setInterval(peindre, 1000);
  peindre();
}
