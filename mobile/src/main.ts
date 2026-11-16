import "./styles/app.css";
import { sessionActive, seConnecterDemo, seDeconnecter, verifierCode, type Session } from "./auth";
import {
  alertes,
  ACTIONS,
  formaterFCFA,
  formaterDuree,
  heureCourante,
  type Alerte,
  type Action,
} from "./data";
import { ecranFicheAnalyse, ficheRetientDeclarationCentif } from "./fiche-analyse";
import { ecranDeclaration } from "./declaration";
import { estNatif } from "./natif";
import {
  adressePosteEnregistree,
  arreterSynchronisationContinue,
  demarrerSynchronisationContinue,
  enregistrerAdressePoste,
  enregistrerJetonPoste,
  jetonPosteEnregistre,
} from "./network-api";

const app = document.getElementById("app")!;

// Seuil au delà duquel le compte à rebours passe en alerte visuelle.
const SEUIL_URGENCE_MINUTES = 120;

function echapper(t: string): string {
  return t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function badgeGravite(g: Alerte["gravite"]): string {
  const marques = { critique: "■", elevee: "▲", moderee: "●" };
  const mots = { critique: "CRITIQUE", elevee: "ÉLEVÉE", moderee: "MODÉRÉE" };
  return `<span class="gravite gravite--${g}"><span class="gravite__marque">${marques[g]}</span>${mots[g]}</span>`;
}

// --- Écran de connexion ------------------------------------------------------

// Identifiant retiré de cet écran pour la démonstration : le compte est
// unique (l'agent de conformité), seul le mot de passe (« demo », comme les
// autres comptes de démonstration du projet) reste demandé. La
// ré-authentification par code reste active plus loin, avant l'ouverture
// d'une alerte et pour toute disposition à effet réel : c'est elle qui
// protège l'écran exposé, pas cet écran d'accueil.
function ecranConnexion() {
  app.innerHTML = `
    <form class="centre" id="form">
      <img src="/icone.svg" alt="" class="logo" />
      <h1 style="text-align:center;font-size:19px;margin-bottom:4px;">VIGIE-Coop</h1>
      <p style="text-align:center;font-size:13px;color:var(--gray-500);margin-bottom:22px;">
        Alertes de conformité
      </p>
      <label class="champ" for="mdp">Mot de passe</label>
      <input class="saisie" id="mdp" type="password" autocomplete="current-password" autocapitalize="none" autocorrect="off" spellcheck="false" />
      <div class="erreur" id="err" hidden>Mot de passe incorrect.</div>
      <button class="btn btn--primaire" type="submit">Continuer</button>
    </form>
  `;
  const form = app.querySelector<HTMLFormElement>("#form")!;
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    const mdp = (app.querySelector("#mdp") as HTMLInputElement).value;
    if (verifierCode(mdp)) {
      ecranFile(seConnecterDemo());
    } else {
      app.querySelector<HTMLElement>("#err")!.hidden = false;
    }
  });
}

// --- File d'attente ----------------------------------------------------------
// Aucun nom de client n'apparaît ici : c'est l'écran consulté d'un coup d'oeil,
// au guichet ou dans la rue, donc celui qui reste exposé aux regards.

type StatutSync = "inconnu" | "direct" | "local";

/** Lance la synchronisation continue pour la file affichée. La file n'est
 * redessinée que si quelque chose a changé à l'écran (statut direct/local,
 * nombre d'alertes), et ce redessin ne relance PAS la synchronisation :
 * sinon chaque résultat redessine, chaque redessin relance une tentative,
 * et sans poste configuré (réponse immédiate) l'application se fige dans
 * une boucle sans fin dès la connexion. */
function suivreLePoste(session: Session, statutAffiche: StatutSync) {
  let statut = statutAffiche;
  let nombre = alertes.length;
  demarrerSynchronisationContinue((enDirect) => {
    if (!sessionActive()) return;
    const nouveau: StatutSync = enDirect ? "direct" : "local";
    if (nouveau === statut && alertes.length === nombre) return;
    statut = nouveau;
    nombre = alertes.length;
    ecranFile(session, nouveau, false);
  });
}

function ecranFile(session: Session, statutSync: StatutSync = "inconnu", lancerSync = true) {
  const enAttente = alertes.filter((a) => !a.priseEnChargePar);
  const libelleStatut =
    statutSync === "direct"
      ? "Données en direct (poste de conformité)"
      : statutSync === "local"
        ? "Données locales (poste non joignable)"
        : "Données locales";

  app.innerHTML = `
    <div class="ecran">
      <div class="barre">
        <div>
          <div class="barre__titre">Alertes</div>
          <div class="barre__sous">${session.nom}</div>
        </div>
        <div style="display:flex; gap:6px;">
          <button class="barre__retour" id="poste" aria-label="Poste de conformité">⚙</button>
          <button class="barre__retour" id="quitter" aria-label="Se déconnecter">Quitter</button>
        </div>
      </div>
      <div class="corps">
        <div class="compteur">${enAttente.length} en attente sur ${alertes.length}</div>
        <div class="compteur" style="margin-top:-6px;">${echapper(libelleStatut)}</div>
        <div id="liste"></div>
      </div>
    </div>
  `;

  app.querySelector("#poste")!.addEventListener("click", () => ecranReglagesPoste(session));

  const liste = app.querySelector("#liste")!;
  if (alertes.length === 0) {
    liste.innerHTML = `<div class="vide"><div class="vide__titre">Aucune alerte</div><p>Rien ne vous attend.</p></div>`;
    app.querySelector("#quitter")!.addEventListener("click", () => {
      arreterSynchronisationContinue();
      seDeconnecter();
      ecranConnexion();
    });
    if (lancerSync) suivreLePoste(session, statutSync);
    return;
  }

  liste.innerHTML = alertes
    .map((a) => {
      const urgent = a.echeanceMinutes !== null && a.echeanceMinutes <= SEUIL_URGENCE_MINUTES;
      return `
      <button class="carte carte--${a.gravite}" data-id="${a.id}">
        <div class="carte__haut">
          <span class="carte__categorie">${echapper(a.categorie)}</span>
          ${badgeGravite(a.gravite)}
        </div>
        <div class="carte__bas">
          <span>Reçue il y a ${formaterDuree(a.recueIlYaMinutes)}</span>
          ${
            a.echeanceMinutes !== null
              ? `<span class="echeance ${urgent ? "echeance--urgent" : "echeance--normal"}">
                   Échéance dans ${formaterDuree(a.echeanceMinutes)}
                 </span>`
              : `<span>${a.priseEnChargePar ? "Prise en charge" : "Sans échéance"}</span>`
          }
        </div>
      </button>`;
    })
    .join("");

  liste.querySelectorAll<HTMLButtonElement>("[data-id]").forEach((b) => {
    b.addEventListener("click", () => demanderAcces(session, b.dataset.id!));
  });

  app.querySelector("#quitter")!.addEventListener("click", () => {
    arreterSynchronisationContinue();
    seDeconnecter();
    ecranConnexion();
  });

  // Synchronisation continue tant que cette file reste affichée (pas une
  // seule tentative au chargement) : un agent qui garde l'écran ouvert doit
  // voir apparaître une nouvelle alerte sans avoir à quitter et revenir. Le
  // statut (direct/local) est affiché à l'écran, jamais deviné
  // silencieusement : un agent qui croit voir les alertes du poste alors
  // qu'il ne voit que les siennes prendrait de mauvaises décisions.
  if (lancerSync) suivreLePoste(session, statutSync);
}

// --- Réglages du poste de conformité ------------------------------------------
// Adresse et jeton d'appairage (stocké dans <répertoire de données>/api-token.txt ;
// le desktop journalise seulement le chemin de ce fichier au démarrage) : sans les deux, aucune donnée en
// direct, et c'est volontaire, voir desktop/src-tauri/src/api.rs.

function ecranReglagesPoste(session: Session) {
  const voile = document.createElement("div");
  voile.className = "voile";
  voile.innerHTML = `
    <form class="feuille" id="f">
      <div class="feuille__titre">Poste de conformité</div>
      <p class="feuille__texte">
        Reçoit en direct les correspondances de sanctions détectées sur le poste, tant que l'adresse saisie reste joignable (Wi-Fi de l'agence, ou toute exposition mise en place par l'institution). Le jeton se trouve dans le fichier api-token.txt du répertoire de données du desktop, dont le chemin est indiqué dans les journaux au démarrage.
      </p>
      <label class="champ" for="adresse">Adresse du poste</label>
      <input class="saisie" id="adresse" placeholder="http://192.168.1.x:4737" value="${echapper(adressePosteEnregistree())}" />
      <label class="champ" for="jeton">Jeton d'appairage</label>
      <input class="saisie" id="jeton" value="${echapper(jetonPosteEnregistre())}" />
      <div class="feuille__boutons">
        <button class="btn btn--primaire" type="submit">Enregistrer</button>
        <button class="btn" type="button" id="annuler">Fermer</button>
      </div>
    </form>
  `;
  document.body.appendChild(voile);

  voile.querySelector("#annuler")!.addEventListener("click", () => voile.remove());
  voile.querySelector<HTMLFormElement>("#f")!.addEventListener("submit", (e) => {
    e.preventDefault();
    enregistrerAdressePoste((voile.querySelector("#adresse") as HTMLInputElement).value);
    enregistrerJetonPoste((voile.querySelector("#jeton") as HTMLInputElement).value);
    voile.remove();
    ecranFile(session);
  });
}

// --- Ré-authentification avant ouverture -------------------------------------

function demanderAcces(session: Session, alerteId: string) {
  const voile = document.createElement("div");
  voile.className = "voile";
  voile.innerHTML = `
    <form class="feuille" id="f">
      <div class="feuille__titre">Confirmer votre identité</div>
      <p class="feuille__texte">
        Le détail d'une alerte nomme un client. Confirmez avant affichage.
      </p>
      <label class="champ" for="code">Code</label>
      <input class="saisie" id="code" type="password" autocomplete="current-password" autocapitalize="none" autocorrect="off" spellcheck="false" />
      <div class="erreur" id="e" hidden>Code incorrect.</div>
      <div class="feuille__boutons">
        <button class="btn btn--primaire" type="submit">Afficher l'alerte</button>
        <button class="btn" type="button" id="annuler">Annuler</button>
      </div>
    </form>
  `;
  document.body.appendChild(voile);
  const champ = voile.querySelector<HTMLInputElement>("#code")!;
  champ.focus();

  voile.querySelector("#annuler")!.addEventListener("click", () => voile.remove());
  voile.querySelector<HTMLFormElement>("#f")!.addEventListener("submit", (e) => {
    e.preventDefault();
    if (verifierCode(champ.value)) {
      arreterSynchronisationContinue();
      voile.remove();
      ecranAlerte(session, alerteId);
    } else {
      voile.querySelector<HTMLElement>("#e")!.hidden = false;
      champ.select();
    }
  });
}

// --- Détail d'une alerte -----------------------------------------------------

function ecranAlerte(session: Session, alerteId: string) {
  const alerte = alertes.find((a) => a.id === alerteId)!;

  // L'ouverture vaut accusé de lecture : c'est ce qui rend la diligence
  // démontrable au titre de l'article 19.
  let messageLecture = "";
  if (!alerte.luePar) {
    alerte.luePar = `${session.nom} à ${heureCourante()}`;
    messageLecture = `Lecture enregistrée à ${heureCourante()} et portée au journal.`;
  }

  const dejaPrises = new Set(alerte.actionsPrises.map((a) => a.code));

  app.innerHTML = `
    <div class="ecran">
      <div class="barre">
        <button class="barre__retour" id="retour">← Alertes</button>
        ${badgeGravite(alerte.gravite)}
      </div>
      <div class="corps">
        ${
          messageLecture
            ? `<div class="bloc" style="background:var(--accent-50);border-color:var(--accent-100);">
                 <div style="font-size:13px;color:var(--accent-800);">${messageLecture}</div>
               </div>`
            : ""
        }

        <div class="bloc">
          <div class="client">${echapper(alerte.client)}</div>
          <div class="client__meta">${echapper(alerte.comptes)} · ${echapper(alerte.categorie)}</div>
          <div class="montant" style="margin-top:10px;">${formaterFCFA(alerte.montant)}</div>
          ${
            alerte.echeanceMinutes !== null
              ? `<div class="client__meta" style="margin-top:6px;">
                   Échéance réglementaire dans
                   <span class="echeance ${alerte.echeanceMinutes <= SEUIL_URGENCE_MINUTES ? "echeance--urgent" : "echeance--normal"}">${formaterDuree(alerte.echeanceMinutes)}</span>
                 </div>`
              : ""
          }
        </div>

        <div class="bloc">
          <div class="bloc__titre">Pourquoi cette alerte</div>
          ${alerte.motifs
            .map((m, i) => `<div class="motif"><span class="motif__rang">${i + 1}</span><span>${echapper(m)}</span></div>`)
            .join("")}
          <div class="fondement" style="margin-top:12px;">${echapper(alerte.fondement)}</div>
        </div>

        ${
          alerte.actionsPrises.length > 0
            ? `<div class="bloc">
                 <div class="bloc__titre">Dispositions déjà prises</div>
                 ${alerte.actionsPrises
                   .map(
                     (a) => `<div class="motif"><span>✓</span><span>${echapper(a.libelle)}<br>
                       <span style="font-size:12px;color:var(--gray-500);">${a.horodatage} · ${echapper(a.motif)}</span></span></div>`
                   )
                   .join("")}
               </div>`
            : ""
        }

        <div class="bloc">
          <div class="bloc__titre">Instruction du dossier</div>
          <div class="actions">
            <button class="action" id="ouvrir-fiche-analyse">
              <span>Fiche d'analyse de soupçon<span class="action__note">Formulaire FECECAM, pré-rempli, modifiable</span></span>
              <span>›</span>
            </button>
            ${
              ficheRetientDeclarationCentif(alerte.id)
                ? `<button class="action" id="ouvrir-declaration">
                     <span>Déclaration CENTIF<span class="action__note">Retenue par la fiche d'analyse — article 79</span></span>
                     <span>›</span>
                   </button>`
                : ""
            }
          </div>
        </div>

        <div class="bloc">
          <div class="bloc__titre">Dispositions à effet immédiat</div>
          <div class="actions">
            ${ACTIONS.filter((a) => a.effetReel)
              .map(
                (a) => `<button class="action action--effet" data-action="${a.code}" ${dejaPrises.has(a.code) ? "disabled" : ""}>
                  <span>${a.libelle}<span class="action__note">${a.note}</span></span>
                  <span>›</span>
                </button>`
              )
              .join("")}
          </div>
        </div>

        <div class="bloc">
          <div class="bloc__titre">Conduite du dossier</div>
          <div class="actions">
            ${ACTIONS.filter((a) => !a.effetReel)
              .map(
                (a) => `<button class="action" data-action="${a.code}" ${dejaPrises.has(a.code) ? "disabled" : ""}>
                  <span>${a.libelle}<span class="action__note">${a.note}</span></span>
                  <span>›</span>
                </button>`
              )
              .join("")}
          </div>
        </div>
      </div>
    </div>
  `;

  app.querySelector("#retour")!.addEventListener("click", () => ecranFile(session));
  app.querySelectorAll<HTMLButtonElement>("[data-action]").forEach((b) => {
    b.addEventListener("click", () => {
      const action = ACTIONS.find((a) => a.code === b.dataset.action)!;
      confirmerAction(session, alerte, action);
    });
  });
  app.querySelector("#ouvrir-fiche-analyse")?.addEventListener("click", () => ouvrirFicheAnalyse(session, alerte));
  app.querySelector("#ouvrir-declaration")?.addEventListener("click", () => ouvrirDeclaration(session, alerte));
}

// Navigation entre les trois écrans du dossier (alerte → fiche d'analyse →
// déclaration), chacun revenant au précédent — jamais en cascade.
function ouvrirFicheAnalyse(session: Session, alerte: Alerte) {
  ecranFicheAnalyse(
    session,
    alerte,
    () => ecranAlerte(session, alerte.id),
    () => ouvrirDeclaration(session, alerte)
  );
}

function ouvrirDeclaration(session: Session, alerte: Alerte) {
  ecranDeclaration(session, alerte, () => ouvrirFicheAnalyse(session, alerte));
}

// --- Confirmation en deux temps ---------------------------------------------

const MOTIFS_COURANTS = [
  "Correspondance de sanctions à vérifier",
  "Schéma de collecte caractérisé",
  "Écart majeur avec le profil déclaré",
  "Dossier incomplet ou incohérent",
];

function confirmerAction(session: Session, alerte: Alerte, action: Action) {
  const voile = document.createElement("div");
  voile.className = "voile";
  voile.innerHTML = `
    <form class="feuille" id="f">
      <div class="feuille__titre">${action.libelle}</div>
      <p class="feuille__texte">
        ${action.effetReel ? `Effet : ${action.note.toLowerCase()}.` : action.note + "."}
        ${action.fondement ? `<br><strong>${action.fondement}</strong>` : ""}
      </p>

      <label class="champ" for="motif">Motif</label>
      <select class="saisie" id="motif">
        ${MOTIFS_COURANTS.map((m) => `<option>${m}</option>`).join("")}
      </select>

      ${
        action.effetReel
          ? `<label class="champ" for="code">Confirmez votre identité</label>
             <input class="saisie" id="code" type="password" autocomplete="current-password" autocapitalize="none" autocorrect="off" spellcheck="false" />
             <div class="erreur" id="e" hidden>Code incorrect.</div>`
          : ""
      }

      <div class="feuille__boutons">
        <button class="btn ${action.effetReel ? "btn--danger" : "btn--primaire"}" type="submit">
          ${action.effetReel ? "Confirmer la disposition" : "Confirmer"}
        </button>
        <button class="btn" type="button" id="annuler">Annuler</button>
      </div>
    </form>
  `;
  document.body.appendChild(voile);

  voile.querySelector("#annuler")!.addEventListener("click", () => voile.remove());
  voile.querySelector<HTMLFormElement>("#f")!.addEventListener("submit", (e) => {
    e.preventDefault();

    if (action.effetReel) {
      const code = voile.querySelector<HTMLInputElement>("#code")!;
      if (!verifierCode(code.value)) {
        voile.querySelector<HTMLElement>("#e")!.hidden = false;
        code.select();
        return;
      }
    }

    const motif = voile.querySelector<HTMLSelectElement>("#motif")!.value;
    const horodatage = heureCourante();
    alerte.actionsPrises.push({ code: action.code, libelle: action.libelle, horodatage, motif });
    if (action.code === "prendre_en_charge") alerte.priseEnChargePar = session.nom;

    voile.remove();
    ecranConfirmation(session, alerte, action, horodatage, motif);
  });
}

// --- Confirmation ------------------------------------------------------------

function ecranConfirmation(
  session: Session,
  alerte: Alerte,
  action: Action,
  horodatage: string,
  motif: string
) {
  app.innerHTML = `
    <div class="ecran">
      <div class="barre">
        <div class="barre__titre">Disposition enregistrée</div>
      </div>
      <div class="corps">
        <div class="recu">
          <div class="recu__marque">✓</div>
          <div class="recu__titre">${action.libelle}</div>
          <div class="recu__texte">${echapper(alerte.client)}</div>
          <div class="recu__texte">${echapper(motif)}</div>
          <div class="recu__trace">
            ${horodatage} · ${session.nom}<br>
            Mention « prise depuis mobile » portée au journal du dossier
            ${action.fondement ? `<br>${action.fondement}` : ""}
          </div>
        </div>
        <div style="display:grid;gap:8px;">
          <button class="btn btn--primaire" id="revenir">Revenir à l'alerte</button>
          <button class="btn" id="file">Retour à la file</button>
        </div>
      </div>
    </div>
  `;
  app.querySelector("#revenir")!.addEventListener("click", () => ecranAlerte(session, alerte.id));
  app.querySelector("#file")!.addEventListener("click", () => ecranFile(session));
}

// --- Démarrage ---------------------------------------------------------------

const session = sessionActive();
if (session) ecranFile(session);
else ecranConnexion();

// Dans l'APK Android, les fichiers de l'application sont déjà dans le paquet :
// elle s'ouvre hors ligne sans Service Worker, et la WebView ne lui laisserait
// de toute façon pas intercepter les requêtes.
if ("serviceWorker" in navigator && !estNatif()) {
  window.addEventListener("load", () => {
    navigator.serviceWorker.register("/sw.js").catch(() => {
      /* l'application reste utilisable sans installation */
    });
  });
}
