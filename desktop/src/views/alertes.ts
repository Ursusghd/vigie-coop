import { alertes, type Gravite } from "../data/mock";
import { exemplesAutorises } from "../mode";
import { clientParAlerteId, clientParProfilageId } from "../data/clients";
import { severityBadge } from "../components/severity";
import { selectionnerAlerte, selectionnerClient } from "../selection";
import { navigate } from "../router";
import { detecterProfils, listerAlertesProfil, proposerReevaluations, type AlerteProfil } from "../profilage-api";
import { evaluerRegles, listerAlertesRegles, type AlerteRegle } from "../regles-api";
import { FAMILLES, familleDe, pastilleFamille, type Famille } from "../familles";

type Filtre = "toutes" | "non_lues" | "critique" | "elevee" | "reseau" | "profil" | "moi";
type SourceAlerte = "demo" | "profilage" | "regle";

interface AlerteFile {
  id: string;
  source: SourceAlerte;
  gravite: Gravite;
  client: string;
  categorie: "reseau" | "compte_mule" | "sanctions" | "profil";
  statut: string;
  assignee: string | null;
  motifs: string[];
  recueA: string;
  luePar: string | null;
  echeance?: string;
  typeReseau?: boolean;
  clientLocalId?: string;
  famille: Famille;
}

const FAMILLE_DEMO: Record<AlerteFile["categorie"], Famille> = {
  compte_mule: "compte_mule",
  reseau: "reseau",
  sanctions: "identification",
  profil: "comportement",
};

/** Famille d'une alerte du moteur de profilage, d'après son type. */
function familleProfil(alerte: AlerteProfil): Famille {
  if (alerte.typeAlerte.startsWith("juridiction")) return "pays_risque";
  if (alerte.etage === "reglementaire" || alerte.typeAlerte.includes("seuil")) return "seuil_legal";
  return familleDe(`${alerte.typeAlerte} ${alerte.motif}`.replace(/_/g, " ")) === "seuil_legal" ? "seuil_legal" : "comportement";
}

const FILTRES: { id: Filtre; label: string }[] = [
  { id: "toutes", label: "Toutes" },
  { id: "non_lues", label: "Non lues" },
  { id: "critique", label: "Critiques" },
  { id: "elevee", label: "Élevées" },
  { id: "reseau", label: "Réseau et mules" },
  { id: "profil", label: "Profilage" },
  { id: "moi", label: "Assignées à moi" },
];

function correspond(alerte: AlerteFile, filtre: Filtre): boolean {
  if (filtre === "toutes") return true;
  if (filtre === "non_lues") return !alerte.luePar;
  if (filtre === "reseau") return alerte.typeReseau === true;
  if (filtre === "profil") return alerte.categorie === "profil";
  if (filtre === "moi") return alerte.assignee === "Vous";
  return alerte.gravite === (filtre as Gravite);
}

function libelleCategorie(alerte: AlerteFile): string {
  if (alerte.source === "regle") return "Règle Coopec";
  if (alerte.source === "profilage") return alerte.categorie === "profil" ? "Profilage" : "Profilage réglementaire";
  return alerte.categorie === "compte_mule" ? "Compte mule" : alerte.categorie === "reseau" ? "Réseau" : alerte.categorie === "sanctions" ? "Sanctions / PPE" : "Profil inhabituel";
}

function depuisDemo(): AlerteFile[] {
  // Exemples écrits dans le code : jamais montrés hors démonstration.
  if (!exemplesAutorises()) return [];
  return alertes.map((alerte) => ({
    id: alerte.id,
    source: "demo",
    gravite: alerte.gravite,
    client: alerte.client,
    categorie: alerte.categorie,
    statut: alerte.statut,
    assignee: alerte.assignee,
    motifs: alerte.motifs,
    recueA: alerte.recueA,
    luePar: alerte.luePar,
    echeance: alerte.echeance,
    typeReseau: alerte.typeReseau,
    famille: FAMILLE_DEMO[alerte.categorie],
  }));
}

function graviteProfil(alerte: AlerteProfil): Gravite {
  if (alerte.etage === "reglementaire") return "critique";
  if (alerte.typeAlerte.includes("horaire") || alerte.typeAlerte.includes("beneficiaire")) return "elevee";
  return "moderee";
}

function depuisProfilage(alertesProfil: AlerteProfil[]): AlerteFile[] {
  return alertesProfil.map((alerte) => {
    const client = clientParProfilageId(alerte.clientId);
    return {
      id: alerte.id,
      source: "profilage",
      gravite: graviteProfil(alerte),
      client: alerte.clientNomComplet,
      categorie: "profil",
      statut: alerte.statut,
      assignee: null,
      motifs: [alerte.motif],
      recueA: alerte.detecteLe,
      luePar: null,
      clientLocalId: client?.id,
      famille: familleProfil(alerte),
    };
  });
}

function depuisRegles(alertesRegles: AlerteRegle[]): AlerteFile[] {
  return alertesRegles.map((alerte) => {
    const client = clientParProfilageId(alerte.clientReference);
    const gravite: Gravite = alerte.severite === "grave" ? "critique" : alerte.severite === "a_verifier" ? "elevee" : "info";
    return {
      id: alerte.id,
      source: "regle",
      gravite,
      client: alerte.clientNomComplet,
      categorie: "profil",
      statut: alerte.statut,
      assignee: null,
      motifs: [alerte.motif],
      recueA: alerte.detecteLe,
      luePar: null,
      clientLocalId: client?.id,
      famille: familleDe(alerte.motif),
    };
  });
}

function ouvrirAlerte(alerte: AlerteFile) {
  if (alerte.source !== "demo") {
    if (alerte.clientLocalId && exemplesAutorises()) {
      selectionnerClient(alerte.clientLocalId, false, "profil");
      navigate("/client");
      return;
    }
    // Sans fiche d'exemple : l'écran du moteur qui a produit l'alerte,
    // où se lisent la baseline, le seuil et le motif calculés.
    navigate(alerte.source === "regle" ? "/regles" : "/profilage");
    return;
  }
  const alerteDemo = alertes.find((item) => item.id === alerte.id);
  if (!alerteDemo) return;
  const client = clientParAlerteId(alerteDemo.id);
  if (client) selectionnerClient(client.id, alerteDemo.typeReseau === true);
  selectionnerAlerte(alerteDemo.id);
  navigate("/alerte");
}

export function renderAlertes(container: HTMLElement) {
  let filtreActif: Filtre = "toutes";
  let famille: Famille | "toutes" = "toutes";
  let recherche = "";
  let dynamiques: AlerteFile[] = [];
  let chargement = true;
  let erreur: string | null = null;

  async function charger(relancer = false) {
    chargement = true;
    erreur = null;
    repeindre();
    try {
      if (relancer) {
        await detecterProfils();
        await proposerReevaluations();
        await evaluerRegles();
      } else {
        await detecterProfils();
      }
      const [profil, regles] = await Promise.all([listerAlertesProfil(), listerAlertesRegles()]);
      dynamiques = [...depuisProfilage(profil), ...depuisRegles(regles)];
    } catch (e) {
      erreur = e instanceof Error ? e.message : String(e);
    }
    chargement = false;
    repeindre();
  }

  function repeindre() {
    const toutes = [...depuisDemo(), ...dynamiques];
    const visibles = toutes.filter((alerte) => {
      const texte = `${alerte.client} ${alerte.categorie} ${alerte.motifs.join(" ")}`.toLowerCase();
      return correspond(alerte, filtreActif) && (famille === "toutes" || alerte.famille === famille) && texte.includes(recherche.toLowerCase());
    });
    const parFamille = (f: Famille) => toutes.filter((a) => a.famille === f).length;
    const boutonFamille = (id: string, libelle: string, n: number, aide = "") =>
      `<button class="filter${famille === id ? " is-active" : ""}" data-famille="${id}" title="${aide}">${libelle}<span class="filter__compte">${n}</span></button>`;

    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Centre de vigilance</span>
          <h1>File des alertes</h1>
          <span class="content__subtitle">Priorisez, instruisez et tracez chaque signal détecté.</span>
        </div>
        <div class="queue-summary">
          <strong>${toutes.filter((alerte) => !alerte.luePar).length}</strong>
          <span>non lues</span>
        </div>
      </div>

      ${erreur ? `<div class="form-error">${erreur}</div>` : ""}

      <div class="queue-toolbar">
        <label class="search-field">
          <span>Recherche</span>
          <input id="recherche-alertes" value="${recherche}" placeholder="Client, motif ou type d'alerte" />
        </label>
        <div class="filters" id="filters">
          ${FILTRES.map((filtre) => `<button class="filter${filtre.id === filtreActif ? " is-active" : ""}" data-filtre="${filtre.id}">${filtre.label}</button>`).join("")}
        </div>
        <button class="btn" id="actualiser-alertes">${chargement ? "Actualisation..." : "Actualiser moteurs"}</button>
      </div>
      <div class="queue-toolbar"><div class="filters filters--familles" aria-label="Familles d'alertes">
        ${boutonFamille("toutes", "Toutes les familles", toutes.length)}${FAMILLES.filter((f) => parFamille(f.id)).map((f) => boutonFamille(f.id, f.libelle, parFamille(f.id), f.aide)).join("")}
      </div></div>

      <div class="queue-head">
        <span>${visibles.length} alerte${visibles.length > 1 ? "s" : ""}</span>
        <span>Triées par priorité et échéance</span>
      </div>
      <div class="alert-queue">
        ${
          visibles.length === 0
            ? `<div class="empty"><div class="empty__title">Aucune alerte dans cette vue</div></div>`
            : visibles
                .map(
                  (alerte) => `
                    <article class="queue-row queue-row--${alerte.gravite}${!alerte.luePar ? " is-unread" : ""}" data-ouvrir="${alerte.id}">
                      <div class="queue-row__priority">${severityBadge(alerte.gravite)}</div>
                      <div class="queue-row__body">
                        <div class="queue-row__top">
                          <strong>${alerte.client}</strong>
                          ${pastilleFamille(alerte.famille)}
                          <span>${libelleCategorie(alerte)}</span>
                        </div>
                        <p>${alerte.motifs[0]}</p>
                        <div class="queue-row__meta">
                          <span>Reçue ${alerte.recueA}</span>
                          <span>${alerte.assignee ? `Assignée à ${alerte.assignee}` : "Non assignée"}</span>
                          <span>${alerte.luePar ? "Lue" : "Non lue"}</span>
                        </div>
                      </div>
                      <div class="queue-row__deadline">
                        ${alerte.echeance ? `<strong>${alerte.echeance}</strong><span>avant échéance</span>` : `<strong>Sans délai</strong><span>réglementaire</span>`}
                      </div>
                      <button class="btn btn--sm" data-button="${alerte.id}" data-source="${alerte.source}">${alerte.source === "demo" ? "Instruire" : "Voir profil"}</button>
                    </article>`
                )
                .join("")
        }
      </div>
    `;

    const champ = container.querySelector<HTMLInputElement>("#recherche-alertes")!;
    champ.addEventListener("input", () => {
      recherche = champ.value;
      repeindre();
      container.querySelector<HTMLInputElement>("#recherche-alertes")?.focus();
    });
    container.querySelectorAll<HTMLButtonElement>("[data-filtre]").forEach((button) => {
      button.addEventListener("click", () => {
        filtreActif = button.dataset.filtre as Filtre;
        repeindre();
      });
    });
    container.querySelectorAll<HTMLElement>("[data-ouvrir]").forEach((row) => {
      row.addEventListener("click", () => {
        const alerte = [...depuisDemo(), ...dynamiques].find((item) => item.id === row.dataset.ouvrir);
        if (alerte) ouvrirAlerte(alerte);
      });
    });
    container.querySelectorAll<HTMLButtonElement>("[data-button]").forEach((button) => {
      button.addEventListener("click", (event) => {
        event.stopPropagation();
        const alerte = [...depuisDemo(), ...dynamiques].find((item) => item.id === button.dataset.button);
        if (alerte) ouvrirAlerte(alerte);
      });
    });
    container.querySelectorAll<HTMLButtonElement>("[data-famille]").forEach((button) => {
      button.addEventListener("click", () => {
        famille = button.dataset.famille as Famille | "toutes";
        repeindre();
      });
    });
    container.querySelector("#actualiser-alertes")?.addEventListener("click", () => void charger(true));
  }

  repeindre();
  void charger(false);
}
