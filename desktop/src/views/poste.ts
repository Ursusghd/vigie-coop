import { renouvelerCleBases, sauvegarderBases } from "../appairage-api";
import { messageUtilisateur } from "../erreurs";
import { etatApplication } from "../mode";

// Superadmin : entretien du poste, sans accès aux données (il ne lit ni
// clients ni alertes). Sauvegarde chiffrée des bases et renouvellement de la
// clé de chiffrement.

function echapper(texte: string): string {
  return texte.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export function renderPoste(container: HTMLElement) {
  let message = "";
  let erreur = "";
  let occupe = false;

  function dessiner() {
    const etat = etatApplication();
    container.innerHTML = `
      <div class="content__header"><div><h1>Poste</h1>
        <div class="surface__meta">VIGIE-Coop ${echapper(etat.version || "")} · ${etat.donneesDemo ? "mode démonstration" : "production"}</div></div></div>
      ${message ? `<div class="feedback-bar">${echapper(message)}</div>` : ""}
      ${erreur ? `<div class="form-error">${echapper(erreur)}</div>` : ""}
      <section class="surface" style="margin-bottom:var(--space-4);">
        <div class="surface__header"><div>
          <div class="surface__title">Sauvegarde des bases</div>
          <div class="surface__meta">Copie de toutes les bases du poste, ${etat.basesChiffrees ? "chiffrée avec la clé de ce poste" : "non chiffrée (construction sans chiffrement)"}.</div>
        </div><button class="btn btn--primary" id="sauvegarder" ${occupe ? "disabled" : ""}>Sauvegarder maintenant</button></div>
        <div class="surface__body"><p class="surface__meta">Restauration : fermer VIGIE-Coop, recopier les fichiers du dossier de sauvegarde dans le répertoire de données, relancer. Une sauvegarde chiffrée ne se relit que sur ce poste, avec ce compte Windows.</p></div>
      </section>
      <section class="surface">
        <div class="surface__header"><div>
          <div class="surface__title">Clé de chiffrement des bases</div>
          <div class="surface__meta">${etat.basesChiffrees ? "Bases chiffrées (SQLCipher, AES-256), clé protégée par le compte Windows." : "Cette construction ne chiffre pas les bases."}</div>
        </div><button class="btn" id="rotation" ${occupe || !etat.basesChiffrees ? "disabled" : ""}>Renouveler la clé</button></div>
        <div class="surface__body"><p class="surface__meta">La nouvelle clé est appliquée au prochain démarrage du poste, avant l'ouverture des bases. Faites d'abord une sauvegarde.</p></div>
      </section>`;

    container.querySelector("#sauvegarder")?.addEventListener("click", async () => {
      occupe = true;
      message = erreur = "";
      dessiner();
      try {
        message = `Sauvegarde enregistrée dans ${await sauvegarderBases()}.`;
      } catch (x) {
        erreur = messageUtilisateur(x);
      }
      occupe = false;
      dessiner();
    });
    container.querySelector("#rotation")?.addEventListener("click", async () => {
      if (!window.confirm("Renouveler la clé de chiffrement au prochain démarrage du poste ?")) return;
      message = erreur = "";
      try {
        await renouvelerCleBases();
        message = "Renouvellement demandé : il sera appliqué au prochain démarrage de VIGIE-Coop.";
      } catch (x) {
        erreur = messageUtilisateur(x);
      }
      dessiner();
    });
  }
  dessiner();
}
