import {
  analyserFichier,
  apercuFichier,
  importerFichierCore,
  lireFichier,
  type AnalyseFichier,
  type ApercuFichier,
  type Correspondance,
  type CoreImportKind,
  type CoreImportResult,
  type FichierLu,
} from "../../import-api";
import { lireEtatApi, lireEtatDepot, renouvelerJetonApi, renouvelerJetonIntegration, type EtatApi, type ResultatDepot } from "../../appairage-api";
import { openUrl } from "@tauri-apps/plugin-opener";

// Import en trois temps : choisir le fichier, dire quelle colonne contient
// quelle information, vérifier le résultat de la conversion. Rien n'est
// enregistré avant la dernière confirmation.

const SLOTS: { kind: CoreImportKind; title: string; meta: string }[] = [
  { kind: "accounts", title: "Nouveaux comptes", meta: "Titulaires et comptes de la caisse" },
  { kind: "transactions", title: "Opérations de la journée", meta: "Dépôts, retraits et virements" },
];

/** Import en cours de préparation. */
interface Preparation {
  kind: CoreImportKind;
  fichier: FichierLu;
  analyse: AnalyseFichier;
  choix: Correspondance;
  memorisee: boolean;
  apercu: ApercuFichier | null;
  erreur: string;
  occupe: string;
}

// Les fichiers d'une caisse ont les mêmes colonnes tous les jours : le dernier
// choix est repris pour un fichier aux mêmes en-têtes. Seuls les noms de
// colonnes sont retenus, jamais le contenu.
const cleMemoire = (kind: CoreImportKind, a: AnalyseFichier) =>
  `vigiecoop.import.${kind}.${JSON.stringify(a.colonnes.map((c) => c.nom))}`;

function choixMemorise(kind: CoreImportKind, a: AnalyseFichier): Correspondance | null {
  try {
    const brut = localStorage.getItem(cleMemoire(kind, a));
    return brut ? (JSON.parse(brut) as Correspondance) : null;
  } catch {
    return null;
  }
}

function memoriserChoix(p: Preparation) {
  try {
    localStorage.setItem(cleMemoire(p.kind, p.analyse), JSON.stringify(p.choix));
  } catch {
    /* stockage indisponible : la correspondance sera à refaire */
  }
}

const texteErreur = (erreur: unknown) => (erreur instanceof Error ? erreur.message : String(erreur));

function listeErreurs(erreurs: CoreImportResult["errors"], total: number): string {
  return `<div class="import-errors">
    <div class="surface__meta">Lignes rejetées affichées : ${erreurs.length}${total > erreurs.length ? ` sur ${total}` : ""}</div>
    ${erreurs
      .map(
        (e) => `<div class="import-error">
          <strong>Ligne ${e.rowNumber}</strong>
          <span>${echapper(e.message)}</span>
          <code>${echapper(e.rawRow)}</code>
        </div>`,
      )
      .join("")}
  </div>`;
}

function renderResult(result: CoreImportResult): string {
  return `
    <div class="import-result">
      <div><span>Lignes lues</span><strong>${result.totalRows}</strong></div>
      <div><span>Créées</span><strong>${result.insertedRows}</strong></div>
      <div><span>Mises à jour</span><strong>${result.updatedRows}</strong></div>
      <div><span>Rejetées</span><strong>${result.rejectedRows}</strong></div>
      <div><span>Liens réseau</span><strong>${result.projectionEdgeCount}</strong></div>
    </div>
    <div class="import-result">
      <div><span>Transmises au profilage</span><strong>${result.profilageTransactionsTransmises}</strong></div>
      <div><span>Écartées du profilage</span><strong>${result.profilageTransactionsEcartees}</strong></div>
      <div><span>Nouvelles alertes de profil</span><strong>${result.alertesProfilage}</strong></div>
      <div><span>Nouvelles alertes de règles locales</span><strong>${result.alertesReglesLocales}</strong></div>
    </div>
    ${
      result.profilageTransactionsRetirees > 0
        ? `<div class="screening-note">Opérations précédemment importées retirées des calculs : ${result.profilageTransactionsRetirees}. Profils recalculés. Les alertes antérieures sont conservées et restent à examiner.</div>`
        : ""
    }
    ${
      result.errors.length === 0
        ? `<div class="feedback-bar">Import terminé sans erreur bloquante.</div>`
        : listeErreurs(result.errors, result.rejectedRows)
    }
  `;
}

function renderSlot(slot: (typeof SLOTS)[number], state: string): string {
  return `
    <section class="surface import-card" data-kind="${slot.kind}">
      <div class="surface__header">
        <div>
          <div class="surface__title">${slot.title}</div>
          <div class="surface__meta">${slot.meta}</div>
        </div>
        <label class="btn btn--primary import-picker">
          Choisir un fichier
          <input class="import-input" type="file" accept=".csv,.txt,.xlsx,.xls,.json" data-file-kind="${slot.kind}" />
        </label>
      </div>
      <div class="surface__body">
        <div class="import-state" id="import-state-${slot.kind}">${state}</div>
      </div>
    </section>
  `;
}

function renderColonnes(p: Preparation): string {
  const { analyse, choix } = p;
  const utilisees = new Set(Object.values(choix));
  const ignorees = analyse.colonnes.filter((_, i) => !utilisees.has(i)).map((c) => c.nom);
  return `
    <section class="surface">
      <div class="surface__header">
        <div>
          <div class="surface__title">Quelle colonne contient quoi ?</div>
          <div class="surface__meta">${echapper(p.fichier.fileName)} · ${analyse.totalLignes} lignes · ${analyse.colonnes.length} colonnes. ${
            p.memorisee
              ? "Votre dernier choix pour ce type de fichier est repris."
              : "Les colonnes reconnues sont proposées : vérifiez-les et complétez."
          }</div>
        </div>
      </div>
      <div class="surface__body surface__body--flush table-scroll">
        <table class="table import-colonnes">
          <thead><tr><th>Information attendue</th><th>Colonne de votre fichier</th><th>Exemples lus dans cette colonne</th></tr></thead>
          <tbody>
            ${analyse.champs
              .map((c) => {
                const colonne = choix[c.code];
                const manque = c.obligatoire && colonne === undefined;
                return `<tr class="${manque ? "import-manque" : ""}">
                  <td><label for="champ-${c.code}"><strong>${echapper(c.libelle)}</strong>${c.obligatoire ? ` <span class="import-obligatoire">obligatoire</span>` : ""}</label>${c.aide ? `<small>${echapper(c.aide)}</small>` : ""}</td>
                  <td><select class="select-control" id="champ-${c.code}" data-champ="${c.code}">
                    <option value="">${c.obligatoire ? "Choisir une colonne" : "Aucune colonne"}</option>
                    ${analyse.colonnes.map((col, i) => `<option value="${i}" ${i === colonne ? "selected" : ""}>${echapper(col.nom)}</option>`).join("")}
                  </select></td>
                  <td>${colonne === undefined ? "" : echapper(analyse.colonnes[colonne].exemples.join("  ·  ") || "Colonne vide")}</td>
                </tr>`;
              })
              .join("")}
          </tbody>
        </table>
      </div>
      <div class="surface__body">
        ${ignorees.length ? `<p class="surface__meta">Colonnes non utilisées : ${ignorees.map(echapper).join(", ")}</p>` : ""}
        ${p.erreur ? `<div class="form-error">${echapper(p.erreur)}</div>` : ""}
        <div class="import-actions">
          <button class="btn" id="annuler-import" ${p.occupe ? "disabled" : ""}>Annuler</button>
          <button class="btn btn--primary" id="verifier-import" ${p.occupe ? "disabled" : ""}>${p.occupe || "Vérifier le résultat"}</button>
        </div>
      </div>
    </section>`;
}

function renderApercu(p: Preparation, a: ApercuFichier): string {
  return `
    <section class="surface">
      <div class="surface__header">
        <div>
          <div class="surface__title">Vérifiez avant d'importer</div>
          <div class="surface__meta">${echapper(p.fichier.fileName)} · rien n'est encore enregistré</div>
        </div>
      </div>
      <div class="surface__body">
        <div class="import-result import-result--trois">
          <div><span>Lignes lues</span><strong>${a.totalLignes}</strong></div>
          <div><span>Prêtes à importer</span><strong>${a.lignesValides}</strong></div>
          <div><span>Rejetées</span><strong>${a.lignesRejetees}</strong></div>
        </div>
        ${a.avertissements.map((t) => `<div class="screening-note">${echapper(t)}</div>`).join("")}
      </div>
      ${
        a.lignes.length
          ? `<div class="surface__body surface__body--flush table-scroll"><table class="table">
              <thead><tr><th>Ligne</th>${a.enTetes.map((t) => `<th>${echapper(t)}</th>`).join("")}</tr></thead>
              <tbody>${a.lignes.map((l) => `<tr><td>${l.numero}</td>${l.valeurs.map((v) => `<td>${echapper(v)}</td>`).join("")}</tr>`).join("")}</tbody>
            </table></div>`
          : ""
      }
      <div class="surface__body">
        ${a.erreurs.length ? listeErreurs(a.erreurs, a.lignesRejetees) : ""}
        ${p.erreur ? `<div class="form-error">${echapper(p.erreur)}</div>` : ""}
        <div class="import-actions">
          <button class="btn" id="modifier-colonnes" ${p.occupe ? "disabled" : ""}>Modifier les colonnes</button>
          <button class="btn btn--primary" id="confirmer-import" ${p.occupe || a.lignesValides === 0 ? "disabled" : ""}>${
            p.occupe || `Importer ${a.lignesValides} ligne${a.lignesValides > 1 ? "s" : ""}`
          }</button>
        </div>
      </div>
    </section>`;
}

function echapper(texte: string): string {
  return texte.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export function renderImports(container: HTMLElement) {
  // Résultat du dernier renouvellement du jeton mobile : le chemin du
  // fichier (jamais la valeur du jeton), ou l'erreur.
  let etatJeton = "";
  let etatApi: EtatApi | null = null;
  let depot: { dossier: string; derniers: ResultatDepot[] } | null = null;
  let preparation: Preparation | null = null;
  const states: Record<CoreImportKind, string> = {
    accounts: `<div class="empty empty--compact"><div class="empty__title">Aucun fichier de comptes importé</div></div>`,
    transactions: `<div class="empty empty--compact"><div class="empty__title">Aucun fichier de transactions importé</div></div>`,
  };

  function repeindre() {
    container.innerHTML = `
      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Alimentation locale</span>
          <h1>Import core banking</h1>
          <p class="content__subtitle">Pour les structures sans API, Vigie Coop accepte des fichiers batch. Après chaque import, le graphe réseau est recalculé, les opérations sont versées au profilage comportemental, dont la détection est relancée, puis les règles locales sont réévaluées.</p>
        </div>
      </div>

      ${
        preparation
          ? preparation.apercu
            ? renderApercu(preparation, preparation.apercu)
            : renderColonnes(preparation)
          : `<div class="import-layout">${SLOTS.map((slot) => renderSlot(slot, states[slot.kind])).join("")}</div>`
      }

      <section class="surface import-guide">
        <div class="surface__header">
          <div>
            <div class="surface__title">Règles d'intégration</div>
            <div class="surface__meta">Ce que fait l'application avec votre fichier</div>
          </div>
        </div>
        <div class="surface__body">
          <div class="import-guide__grid">
            <div><strong>Formats</strong><span>CSV, Excel (XLSX, XLS) et JSON. Séparateur, accents et ligne d'en-têtes sont reconnus automatiquement.</span></div>
            <div><strong>Colonnes</strong><span>Vous indiquez quelle colonne contient quelle information. Votre choix est repris au prochain fichier identique.</span></div>
            <div><strong>Conversion</strong><span>Un montant écrit en texte (« 1 500 000 FCFA ») devient un nombre, les dates sont mises au même format. Une valeur incomprise fait rejeter sa ligne, avec le motif.</span></div>
            <div><strong>Réseau</strong><span>Les transactions importées alimentent les liens E1, E2 et E3.</span></div>
            <div><strong>Profilage</strong><span>Un dossier par compte. Dépôt rattaché au compte crédité, retrait et virement au compte débité ; sans type_operation, l'opération est lue comme un virement. Les alertes apparaissent dans Profilage et Alertes.</span></div>
            <div><strong>Temps réel</strong><span>Sans API core banking, les traitements démarrent dès que le fichier est reçu.</span></div>
          </div>
        </div>
      </section>

      <section class="surface import-guide">
        <div class="surface__header">
          <div>
            <div class="surface__title">Import automatique depuis le core banking</div>
            <div class="surface__meta">Les fichiers déposés dans ce dossier sont importés tout seuls (toutes les 30 secondes) ; la lecture directe de la base du core banking se règle dans connecteur.json.</div>
          </div>
        </div>
        <div class="surface__body">
          ${depot ? `<p>Dossier de dépôt : <code style="word-break:break-all;">${echapper(depot.dossier)}</code><br><span class="surface__meta">Sous-dossiers <code>comptes</code> et <code>transactions</code> ; les fichiers traités passent dans <code>traites</code>, les illisibles dans <code>rejetes</code> avec un rapport.</span></p>
          ${depot.derniers.length ? `<table class="table"><thead><tr><th>Fichier</th><th>Nature</th><th>Résultat</th><th>Reçu</th></tr></thead><tbody>${depot.derniers.map((r) => `<tr><td>${echapper(r.fichier)}</td><td>${echapper(r.nature)}</td><td>${r.reussi ? "" : "❌ "}${echapper(r.message)}</td><td>${echapper(new Date(r.le).toLocaleString("fr-FR"))}</td></tr>`).join("")}</tbody></table>` : `<p class="surface__meta">Aucun fichier reçu depuis le démarrage.</p>`}` : "Lecture de l'état…"}
        </div>
      </section>

      <section class="surface import-guide">
        <div class="surface__header">
          <div>
            <div class="surface__title">API du poste : téléphone et système d'information</div>
            <div class="surface__meta">${etatApi ? `${etatApi.https ? "HTTPS (ouverte au réseau)" : "HTTP, boucle locale seulement"} · port ${etatApi.port}` : "État de l'API en cours de lecture…"}</div>
          </div>
          <div>
            <button class="btn" id="doc-api">Documentation (Swagger)</button>
            <button class="btn" id="renouveler-jeton-api">Renouveler le jeton du téléphone</button>
            <button class="btn" id="renouveler-jeton-integration">Renouveler le jeton d'intégration</button>
          </div>
        </div>
        <div class="surface__body">
          ${etatApi?.empreinteCertificat ? `<p><strong>Empreinte du certificat (SHA-256)</strong>, à comparer sur le téléphone avant d'accepter le certificat :<br><code style="word-break:break-all;">${echapper(etatApi.empreinteCertificat)}</code></p>` : ""}
          ${etatApi ? `<p class="surface__meta">Jeton du téléphone (lecture seule) : ${echapper(etatApi.fichierJetonAppairage)}<br>Jeton d'intégration du système d'information (filtrage d'identité, dépôt d'opérations) : ${echapper(etatApi.fichierJetonIntegration)}</p>` : ""}
          <p class="surface__meta">À renouveler après la perte d'un téléphone appairé, le départ d'un agent ou un changement de prestataire : l'ancien jeton est refusé immédiatement.</p>
          ${etatJeton}
        </div>
      </section>
    `;

    container.querySelector("#doc-api")?.addEventListener("click", () => {
      const schema = etatApi?.https ? "https" : "http";
      void openUrl(`${schema}://127.0.0.1:${etatApi?.port ?? 4737}/api/docs`).catch(() => undefined);
    });
    container.querySelector("#renouveler-jeton-integration")?.addEventListener("click", async () => {
      try {
        const chemin = await renouvelerJetonIntegration();
        etatJeton = `<div class="feedback-bar">Nouveau jeton d'intégration écrit dans ${echapper(chemin)}.</div>`;
      } catch (error) {
        etatJeton = `<div class="form-error">${echapper(error instanceof Error ? error.message : String(error))}</div>`;
      }
      repeindre();
    });
    container.querySelector("#renouveler-jeton-api")?.addEventListener("click", async () => {
      try {
        const chemin = await renouvelerJetonApi();
        etatJeton = `<div class="feedback-bar">Nouveau jeton écrit dans ${echapper(chemin)}.</div>`;
      } catch (error) {
        etatJeton = `<div class="form-error">${echapper(error instanceof Error ? error.message : String(error))}</div>`;
      }
      repeindre();
    });

    container.querySelectorAll<HTMLInputElement>(".import-input").forEach((input) => {
      input.addEventListener("change", async () => {
        const file = input.files?.[0];
        const kind = input.dataset.fileKind as CoreImportKind;
        if (!file) return;
        container.querySelector<HTMLElement>(`#import-state-${kind}`)!.innerHTML =
          `<div class="import-progress">Lecture de ${echapper(file.name)}…</div>`;
        try {
          const fichier = await lireFichier(file);
          const analyse = await analyserFichier(kind, fichier);
          const memorise = choixMemorise(kind, analyse);
          const propose = Object.fromEntries(
            analyse.champs.flatMap((c) => (c.proposition === null ? [] : [[c.code, c.proposition] as const])),
          );
          preparation = { kind, fichier, analyse, choix: memorise ?? propose, memorisee: memorise !== null, apercu: null, erreur: "", occupe: "" };
        } catch (error) {
          states[kind] = `<div class="form-error">${echapper(texteErreur(error))}</div>`;
        }
        repeindre();
      });
    });

    const p = preparation;
    if (!p) return;

    /** Exécute une étape en bloquant les boutons, et affiche son erreur. */
    const etape = async (libelle: string, tache: () => Promise<void>) => {
      p.occupe = libelle;
      p.erreur = "";
      repeindre();
      try {
        await tache();
      } catch (error) {
        p.erreur = texteErreur(error);
      }
      p.occupe = "";
      repeindre();
      // Étape suivante ou compte rendu : à lire depuis le haut.
      if (!p.erreur) container.scrollIntoView({ block: "start" });
    };

    container.querySelectorAll<HTMLSelectElement>("[data-champ]").forEach((select) => {
      select.addEventListener("change", () => {
        const code = select.dataset.champ!;
        if (select.value === "") delete p.choix[code];
        else p.choix[code] = Number(select.value);
        p.erreur = "";
        repeindre();
        container.querySelector<HTMLElement>(`#champ-${code}`)?.focus();
      });
    });
    container.querySelector("#annuler-import")?.addEventListener("click", () => {
      preparation = null;
      repeindre();
    });
    container.querySelector("#modifier-colonnes")?.addEventListener("click", () => {
      p.apercu = null;
      p.erreur = "";
      repeindre();
    });
    container.querySelector("#verifier-import")?.addEventListener("click", () =>
      etape("Vérification…", async () => {
        p.apercu = await apercuFichier(p.kind, p.fichier, p.choix);
      }),
    );
    container.querySelector("#confirmer-import")?.addEventListener("click", () =>
      etape("Import en cours…", async () => {
        const resultat = await importerFichierCore(p.kind, p.fichier, p.choix, texte => {
          if (preparation === p && p.occupe) { p.occupe = texte; repeindre(); }
        });
        memoriserChoix(p);
        states[p.kind] = renderResult(resultat);
        preparation = null;
      }),
    );
  }

  repeindre();
  void lireEtatApi()
    .then((etat) => {
      etatApi = etat;
      if (container.isConnected) repeindre();
    })
    .catch(() => undefined);
  const suivreDepot = () =>
    void lireEtatDepot()
      .then((etat) => {
        const change = JSON.stringify(etat) !== JSON.stringify(depot);
        depot = etat;
        if (container.isConnected && change && !preparation) repeindre();
      })
      .catch(() => undefined);
  suivreDepot();
  const minuterieDepot = window.setInterval(() => {
    if (!container.isConnected) return window.clearInterval(minuterieDepot);
    suivreDepot();
  }, 15_000);
}
