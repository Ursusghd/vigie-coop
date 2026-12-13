import {
  abandonnerConnexionCentrale,
  comptesExistent,
  connexionCentraleDisponible,
  creerPremierCompte,
  seConnecter,
  seConnecterCentral,
  validerCodeCentral,
  type EtapeCode,
  type Session,
} from "../auth";
import logoUrl from "../assets/icon-source.svg";

type Mode = "central" | "local";

function echapper(texte: string): string {
  return texte.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export async function renderLogin(container: HTMLElement, onSuccess: (session: Session) => void, mode?: Mode, avis = "") {
  // Deux sortes de comptes quand la base centrale est configurée :
  // - le compte personnel de la base centrale (le même que sur le téléphone),
  //   avec double authentification : c'est le choix par défaut ;
  // - un compte local du poste, en secours quand Internet manque.
  const centrale = await connexionCentraleDisponible();
  const modeCourant: Mode = mode ?? (centrale ? "central" : "local");
  const enCentral = centrale && modeCourant === "central";
  // Installation sans données de démo : aucun compte local, on propose de
  // créer le premier administrateur local au lieu d'un formulaire sans issue.
  const premierCompte = !enCentral && !(await comptesExistent().catch(() => true));

  container.innerHTML = `
    <div class="login">
      <form class="login__card" id="login-form" novalidate>
        <img src="${logoUrl}" alt="" class="login__logo" />
        <h1 class="login__titre">VIGIE-Coop</h1>
        <p class="login__soustitre">${
          premierCompte
            ? "Premier lancement · créer l’administrateur local"
            : enCentral
              ? "Compte personnel · base centrale"
              : centrale
                ? "Compte local du poste · hors ligne"
                : "Connexion au poste de travail"
        }</p>

        ${avis ? `<div class="login__erreur" role="alert">${echapper(avis)}</div>` : ""}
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

        ${premierCompte ? `<label class="login__label" for="confirmation">Confirmer le mot de passe</label>
          <input class="login__input" id="confirmation" name="confirmation" type="password" autocomplete="new-password" required />
          <small>Créez ensuite un agent de conformité dans Comptes.</small>` : ""}
        <button class="btn btn--primary login__submit" type="submit">${premierCompte ? "Créer le compte" : "Se connecter"}</button>
        ${
          centrale
            ? `<button class="btn btn--ghost login__submit" type="button" id="changer-mode" style="margin-top:var(--space-3);">
                 ${enCentral ? "Pas d'Internet ? Compte local du poste" : "Compte personnel (base centrale)"}
               </button>`
            : ""
        }
      </form>
    </div>
  `;

  const form = container.querySelector<HTMLFormElement>("#login-form")!;
  const erreurEl = container.querySelector<HTMLElement>("#login-erreur")!;
  const bouton = form.querySelector<HTMLButtonElement>("button[type=submit]")!;
  const champ = (nom: string) => (form.elements.namedItem(nom) as HTMLInputElement | null)?.value ?? "";
  container.querySelector("#changer-mode")?.addEventListener("click", () => {
    void renderLogin(container, onSuccess, enCentral ? "local" : "central");
  });

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    bouton.disabled = true;
    erreurEl.hidden = true;
    try {
      if (enCentral) {
        const etape = await seConnecterCentral(champ("identifiant"), champ("mot-de-passe"));
        renderCode(container, etape, onSuccess);
        return;
      }
      if (premierCompte && champ("confirmation") !== champ("mot-de-passe")) throw new Error("Les mots de passe diffèrent.");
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

// Étape 2 : code à 6 chiffres d'une application d'authentification (Google
// Authenticator, Microsoft Authenticator, FreeOTP…). Au premier passage, le
// QR code à scanner. C'est la base centrale qui vérifie le code.
function renderCode(container: HTMLElement, etape: EtapeCode, onSuccess: (session: Session) => void) {
  const cleGroupee = (etape.cle ?? "").replace(/(.{4})/g, "$1 ").trim();
  container.innerHTML = `
    <div class="login">
      <form class="login__card" id="code-form" novalidate style="${etape.nouveau ? "width:380px;" : ""}">
        <img src="${logoUrl}" alt="" class="login__logo" />
        <h1 class="login__titre">Double authentification</h1>
        ${
          etape.nouveau
            ? `<p class="login__soustitre" style="text-align:left;">
                 Première connexion : dans une application d'authentification (Google Authenticator,
                 Microsoft Authenticator, FreeOTP…), ajoutez un compte en scannant ce QR code, puis
                 saisissez le code à 6 chiffres qu'elle affiche.
               </p>
               <img src="${echapper(etape.qrCode ?? "")}" alt="QR code à scanner"
                    style="width:200px;height:200px;margin:0 auto var(--space-3);background:#fff;" />
               <p class="login__soustitre" style="margin-bottom:var(--space-1);">Scan impossible ? Clé à saisir :</p>
               <p style="font-family:monospace;text-align:center;word-break:break-all;user-select:all;margin-bottom:var(--space-4);">${echapper(cleGroupee)}</p>`
            : `<p class="login__soustitre">Saisissez le code à 6 chiffres affiché par votre application d'authentification.</p>`
        }
        <label class="login__label" for="code">Code à 6 chiffres</label>
        <input class="login__input" id="code" inputmode="numeric" autocomplete="one-time-code" maxlength="7"
               style="font-size:20px;letter-spacing:6px;text-align:center;" />
        <div class="login__erreur" id="code-erreur" hidden></div>
        <button class="btn btn--primary login__submit" type="submit">Valider</button>
        <button class="btn btn--ghost login__submit" type="button" id="annuler" style="margin-top:var(--space-3);">Annuler</button>
      </form>
    </div>
  `;
  const champ = container.querySelector<HTMLInputElement>("#code")!;
  const erreurEl = container.querySelector<HTMLElement>("#code-erreur")!;
  const bouton = container.querySelector<HTMLButtonElement>("button[type=submit]")!;
  champ.focus();
  container.querySelector("#annuler")!.addEventListener("click", () => {
    abandonnerConnexionCentrale();
    void renderLogin(container, onSuccess, "central");
  });
  container.querySelector<HTMLFormElement>("#code-form")!.addEventListener("submit", async (e) => {
    e.preventDefault();
    bouton.disabled = true;
    erreurEl.hidden = true;
    try {
      onSuccess(await validerCodeCentral(champ.value));
    } catch (erreur) {
      const texte = String(erreur);
      if (texte.includes("Délai dépassé")) {
        void renderLogin(container, onSuccess, "central");
        return;
      }
      erreurEl.textContent = texte;
      erreurEl.hidden = false;
      bouton.disabled = false;
      champ.select();
    }
  });
}
