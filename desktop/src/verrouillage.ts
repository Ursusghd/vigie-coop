import { sessionActive, seConnecter, type Session } from "./auth";

// Verrouillage après inactivité. Un poste de conformité laissé ouvert expose
// des motifs de soupçon à quiconque passe devant, ce que l'article 25 interdit
// précisément de laisser filtrer. Le travail en cours n'est jamais détruit :
// l'écran se superpose, il ne recharge rien.

const DELAI_INACTIVITE_MS = 5 * 60 * 1000;
const ID_VOILE = "voile-verrouillage";

let minuteur: number | undefined;
let verrouille = false;

function identifiantDe(session: Session): string {
  return session.role === "front" ? "front.dantokpa" : "conformite.dantokpa";
}

function afficherVoile(session: Session) {
  if (document.getElementById(ID_VOILE)) return;
  verrouille = true;

  const voile = document.createElement("div");
  voile.id = ID_VOILE;
  voile.className = "verrouillage";
  voile.innerHTML = `
    <form class="verrouillage__carte" id="form-deverrouillage">
      <div class="verrouillage__titre">Session verrouillée</div>
      <p class="verrouillage__texte">
        Le poste s'est verrouillé après cinq minutes sans activité. Votre travail en cours est
        conservé.
      </p>
      <div class="verrouillage__identite">
        <span class="sidebar__user-name">${session.nom}</span>
        <span class="sidebar__user-role">${session.role === "front" ? "Front officer" : "Conformité"}</span>
      </div>
      <label class="login__label" for="mdp-verrou">Mot de passe</label>
      <input class="login__input" id="mdp-verrou" type="password" autocomplete="current-password" />
      <div class="login__erreur" id="erreur-verrou" hidden>Mot de passe incorrect.</div>
      <button class="btn btn--primary login__submit" type="submit">Déverrouiller</button>
    </form>
  `;
  document.body.appendChild(voile);

  const champ = voile.querySelector<HTMLInputElement>("#mdp-verrou")!;
  champ.focus();

  voile.querySelector<HTMLFormElement>("#form-deverrouillage")!.addEventListener("submit", (e) => {
    e.preventDefault();
    if (seConnecter(identifiantDe(session), champ.value)) {
      voile.remove();
      verrouille = false;
      armer();
    } else {
      voile.querySelector<HTMLElement>("#erreur-verrou")!.hidden = false;
      champ.select();
    }
  });
}

function armer() {
  window.clearTimeout(minuteur);
  if (verrouille) return;
  minuteur = window.setTimeout(() => {
    const session = sessionActive();
    if (session) afficherVoile(session);
  }, DELAI_INACTIVITE_MS);
}

export function surveillerInactivite() {
  ["pointerdown", "keydown", "wheel", "touchstart"].forEach((evenement) =>
    window.addEventListener(evenement, armer, { passive: true })
  );
  armer();
}

export function arreterSurveillance() {
  window.clearTimeout(minuteur);
  document.getElementById(ID_VOILE)?.remove();
  verrouille = false;
}
