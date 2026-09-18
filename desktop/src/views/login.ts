import { seConnecter, type Session } from "../auth";
import logoUrl from "../assets/icon-source.svg";

export function renderLogin(container: HTMLElement, onSuccess: (session: Session) => void) {
  container.innerHTML = `
    <div class="login">
      <form class="login__card" id="login-form" novalidate>
        <img src="${logoUrl}" alt="" class="login__logo" />
        <h1 class="login__titre">VIGIE-Coop</h1>
        <p class="login__soustitre">Connexion au poste de travail</p>

        <label class="login__label" for="identifiant">Identifiant</label>
        <input class="login__input" id="identifiant" name="identifiant" autocomplete="username" />

        <label class="login__label" for="mot-de-passe">Mot de passe</label>
        <input class="login__input" id="mot-de-passe" name="mot-de-passe" type="password" autocomplete="current-password" />

        <div class="login__erreur" id="login-erreur" hidden>Identifiant ou mot de passe incorrect.</div>

        <button class="btn btn--primary login__submit" type="submit">Se connecter</button>
      </form>
    </div>
  `;

  const form = container.querySelector<HTMLFormElement>("#login-form")!;
  const erreurEl = container.querySelector<HTMLElement>("#login-erreur")!;

  form.addEventListener("submit", (e) => {
    e.preventDefault();
    const identifiant = (form.elements.namedItem("identifiant") as HTMLInputElement).value;
    const motDePasse = (form.elements.namedItem("mot-de-passe") as HTMLInputElement).value;

    const session = seConnecter(identifiant, motDePasse);
    if (session) {
      onSuccess(session);
    } else {
      erreurEl.hidden = false;
    }
  });
}
