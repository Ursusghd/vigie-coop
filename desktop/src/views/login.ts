import { comptesExistent, creerPremierCompte, seConnecter, type Session } from "../auth";
import logoUrl from "../assets/icon-source.svg";

export async function renderLogin(container: HTMLElement, onSuccess: (session: Session) => void) {
  // Installation sans données de démo : aucun compte, on propose de créer
  // le premier agent de conformité au lieu d'un formulaire sans issue.
  const premierCompte = !(await comptesExistent().catch(() => true));

  container.innerHTML = `
    <div class="login">
      <form class="login__card" id="login-form" novalidate>
        <img src="${logoUrl}" alt="" class="login__logo" />
        <h1 class="login__titre">VIGIE-Coop</h1>
        <p class="login__soustitre">${premierCompte ? "Création du premier compte de conformité" : "Connexion au poste de travail"}</p>

        <label class="login__label" for="identifiant">Identifiant</label>
        <input class="login__input" id="identifiant" name="identifiant" autocomplete="username" />

        ${premierCompte ? `
        <label class="login__label" for="nom">Nom affiché</label>
        <input class="login__input" id="nom" name="nom" autocomplete="name" />
        <label class="login__label" for="reseau">Réseau</label>
        <input class="login__input" id="reseau" name="reseau" />
        <label class="login__label" for="coopec">Coopec</label>
        <input class="login__input" id="coopec" name="coopec" />
        <label class="login__label" for="agence">Agence</label>
        <input class="login__input" id="agence" name="agence" />` : ""}

        <label class="login__label" for="mot-de-passe">Mot de passe${premierCompte ? " (12 caractères minimum)" : ""}</label>
        <input class="login__input" id="mot-de-passe" name="mot-de-passe" type="password" autocomplete="${premierCompte ? "new-password" : "current-password"}" />

        <div class="login__erreur" id="login-erreur" hidden></div>

        <button class="btn btn--primary login__submit" type="submit">${premierCompte ? "Créer le compte" : "Se connecter"}</button>
      </form>
    </div>
  `;

  const form = container.querySelector<HTMLFormElement>("#login-form")!;
  const erreurEl = container.querySelector<HTMLElement>("#login-erreur")!;
  const bouton = form.querySelector<HTMLButtonElement>("button[type=submit]")!;
  const champ = (nom: string) => (form.elements.namedItem(nom) as HTMLInputElement | null)?.value ?? "";

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    bouton.disabled = true;
    erreurEl.hidden = true;
    try {
      const session = premierCompte
        ? await creerPremierCompte(
            champ("identifiant"),
            champ("nom"),
            { reseau: champ("reseau"), coopec: champ("coopec"), agence: champ("agence") },
            champ("mot-de-passe"),
          )
        : await seConnecter(champ("identifiant"), champ("mot-de-passe"));
      onSuccess(session);
    } catch (erreur) {
      erreurEl.textContent = String(erreur);
      erreurEl.hidden = false;
      bouton.disabled = false;
    }
  });
}
