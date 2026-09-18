import { clientParId, type Client, type Transaction } from "../../data/clients";
import { alertes } from "../../data/mock";
import { clientCourant, doitOuvrirReseauSurligne, ongletClientSouhaite, selectionnerAlerte } from "../../selection";
import { navigate } from "../../router";
import { rendreReseau, analyserReseau, brancherReseau, detailNoeud } from "../../components/reseau";
import { severityBadge } from "../../components/severity";
import { detecterProfils, getProfilDetail, type ProfilDetail } from "../../profilage-api";

type Onglet = "infos" | "transactions" | "profil" | "reseau" | "alertes" | "journal";

function formaterFCFA(montant: number): string {
  return `${montant.toLocaleString("fr-FR")} FCFA`;
}

function champ(label: string, valeur: string): string {
  return `<div class="detail-field"><span>${label}</span><strong>${valeur}</strong></div>`;
}

function listePuces(valeurs: string[]): string {
  return valeurs.length === 0 ? `<span class="muted">Non établi</span>` : valeurs.map((v) => `<span>${v}</span>`).join("");
}

export function renderFicheClient(container: HTMLElement) {
  const id = clientCourant();
  const client = id ? clientParId(id) : undefined;

  if (!client) {
    container.innerHTML = `<div class="empty"><div class="empty__title">Aucun client sélectionné</div><button class="btn" id="retour-clients">Ouvrir le répertoire</button></div>`;
    container.querySelector("#retour-clients")?.addEventListener("click", () => navigate("/clients"));
    return;
  }

  const ouvertureReseau = doitOuvrirReseauSurligne();
  const ongletPrefere = ongletClientSouhaite();
  let ongletActif: Onglet = ouvertureReseau
    ? "reseau"
    : ongletPrefere === "profil" || ongletPrefere === "transactions" || ongletPrefere === "alertes"
      ? ongletPrefere
      : "infos";
  let modePreuve = ouvertureReseau;
  let filtreTransactions = "toutes";
  const alerte = client.alerteId ? alertes.find((item) => item.id === client.alerteId) : undefined;
  let profilDetail: ProfilDetail | null = null;
  let profilCharge = false;
  let profilErreur: string | null = null;

  async function chargerProfilDetail() {
    if (profilCharge || !client?.profilageId) return;
    profilCharge = true;
    profilErreur = null;
    try {
      await detecterProfils();
      profilDetail = await getProfilDetail(client.profilageId);
    } catch (error) {
      profilErreur = error instanceof Error ? error.message : String(error);
    }
    if (ongletActif === "profil") repeindre();
  }

  function repeindre() {
    container.innerHTML = `
      <button class="lien back-link" id="retour-clients">← Répertoire clients</button>
      <div class="client-hero">
        <div class="client-identity">
          <span class="client-avatar">${client!.prenoms[0]}${client!.nom[0]}</span>
          <div>
            <span class="content__eyebrow">Client depuis ${client!.dateEntreeRelation}</span>
            <h1>${client!.nom} ${client!.prenoms}</h1>
            <div class="client-identity__meta"><span>${client!.comptes.join(" · ")}</span><span>${client!.telephone}</span><span>NPI ${client!.npi}</span></div>
          </div>
        </div>
        <div class="client-hero__summary">
          <div><span>Solde consolidé</span><strong>${formaterFCFA(client!.soldeGlobal)}</strong></div>
          <div><span>Seuil personnel</span><strong>${formaterFCFA(client!.profil.seuilActuel)}</strong></div>
          ${alerte ? severityBadge(alerte.gravite) : `<span class="client-clear">Suivi normal</span>`}
        </div>
      </div>

      ${
        alerte
          ? `<button class="client-alert-banner" id="voir-alerte">
              <span>${severityBadge(alerte.gravite)}</span>
              <span><strong>Alerte active · ${alerte.categorie.replace("_", " ")}</strong><small>${alerte.motifs[0]}</small></span>
              <span>${alerte.typeReseau ? "Voir le graphe et les transactions" : "Ouvrir le dossier"} →</span>
            </button>`
          : ""
      }

      <div class="tabs-shell">
        <div class="onglets">
          <button class="onglet" data-onglet="infos">Informations</button>
          <button class="onglet" data-onglet="transactions">Transactions</button>
          <button class="onglet" data-onglet="profil">Profil client</button>
          <button class="onglet" data-onglet="reseau">Réseau</button>
          <button class="onglet" data-onglet="alertes">Alertes et décisions</button>
          <button class="onglet" data-onglet="journal">Journal</button>
        </div>
      </div>
      <div id="contenu-onglet"></div>
    `;

    container.querySelector("#retour-clients")?.addEventListener("click", () => navigate("/clients"));
    container.querySelector("#voir-alerte")?.addEventListener("click", () => {
      if (!alerte) return;
      selectionnerAlerte(alerte.id);
      navigate("/alerte");
    });
    container.querySelectorAll<HTMLButtonElement>("[data-onglet]").forEach((button) => {
      button.classList.toggle("is-active", button.dataset.onglet === ongletActif);
      button.addEventListener("click", () => {
        ongletActif = button.dataset.onglet as Onglet;
        repeindre();
      });
    });

    const zone = container.querySelector("#contenu-onglet")!;
    if (ongletActif === "infos") zone.innerHTML = vueInfos(client!);
    if (ongletActif === "transactions") zone.innerHTML = vueTransactions(client!, alerte?.transactionIds ?? [], filtreTransactions);
    if (ongletActif === "profil") {
      zone.innerHTML = vueProfil(client!, profilDetail, profilCharge, profilErreur);
      void chargerProfilDetail();
    }
    if (ongletActif === "reseau") {
      zone.innerHTML = vueReseau(client!, modePreuve, Boolean(alerte?.typeReseau));
      const panneau = zone.querySelector<HTMLElement>("#noeud-detail");
      brancherReseau(zone as HTMLElement, (id) => {
        if (!panneau) return;
        panneau.innerHTML = detailNoeud(client!.reseau, id, client!.id);
        panneau.hidden = false;
      });
    }
    if (ongletActif === "alertes") zone.innerHTML = vueAlertes(alerte);
    if (ongletActif === "journal") zone.innerHTML = vueJournal(client!, Boolean(alerte));

    zone.querySelectorAll<HTMLButtonElement>("[data-network-mode]").forEach((button) => button.addEventListener("click", () => {
      modePreuve = button.dataset.networkMode === "preuve";
      repeindre();
    }));
    zone.querySelector<HTMLSelectElement>("#filtre-transactions")?.addEventListener("change", (event) => {
      filtreTransactions = (event.target as HTMLSelectElement).value;
      repeindre();
    });
    zone.querySelector("#ouvrir-alerte-onglet")?.addEventListener("click", () => {
      if (!alerte) return;
      selectionnerAlerte(alerte.id);
      navigate("/alerte");
    });
  }

  repeindre();
}

function vueInfos(client: Client): string {
  return `
    <div class="client-detail-layout">
      <div class="client-detail-main">
        <section class="surface">
          <div class="surface__header"><div class="surface__title">Identité et coordonnées</div><span class="surface__meta">Données du dossier KYC</span></div>
          <div class="surface__body detail-grid">
            ${champ("Nom", client.nom)}${champ("Prénoms", client.prenoms)}${champ("Date de naissance", client.dateNaissance)}
            ${champ("Lieu de naissance", client.lieuNaissance)}${champ("Nationalité", client.nationalite)}${champ("Sexe", client.sexe)}
            ${champ("NPI", client.npi)}${champ("Pièce d’identité", `${client.typePiece} · ${client.numeroPiece}`)}${champ("Téléphone", client.telephone)}
            ${champ("Adresse complète", client.adresse)}${champ("Profession", client.profession)}${champ("Activité", client.activite)}
          </div>
        </section>
        <section class="surface">
          <div class="surface__header"><div class="surface__title">Mandataires</div><span class="surface__meta">${client.mandataires.length} déclaré${client.mandataires.length > 1 ? "s" : ""}</span></div>
          <div class="surface__body--flush">
            ${client.mandataires.length === 0 ? `<div class="empty compact"><div class="empty__title">Aucun mandataire déclaré</div></div>` : client.mandataires.map((mandataire) => `<div class="proxy-row"><span class="avatar-initials">${mandataire.nom.split(" ").map((partie) => partie[0]).slice(0, 2).join("")}</span><span><strong>${mandataire.nom}</strong><small>${mandataire.lienParente} · NPI ${mandataire.npi}</small></span><span><strong>${mandataire.piece}</strong><small>Mandat depuis ${mandataire.depuis}</small></span><b>${mandataire.statut}</b></div>`).join("")}
          </div>
        </section>
      </div>
      <aside class="client-detail-side">
        <section class="surface">
          <div class="surface__header"><div class="surface__title">Relation d’affaires</div></div>
          <div class="surface__body stacked-fields">
            ${champ("Objet de la relation", client.objetRelation)}
            ${champ("Agence d’ouverture", client.agenceOuverture)}
            ${champ("Agent d’ouverture", client.agentOuverture)}
            ${champ("Entrée en relation", client.dateEntreeRelation)}
          </div>
        </section>
        <section class="surface">
          <div class="surface__header"><div class="surface__title">Comptes rattachés</div></div>
          <div class="surface__body account-list">${client.comptes.map((compte) => `<div><span>${compte}</span><strong>${formaterFCFA(Math.round(client.soldeGlobal / client.comptes.length))}</strong></div>`).join("")}</div>
        </section>
      </aside>
    </div>`;
}

function vueTransactions(client: Client, idsAlertes: string[], filtre: string): string {
  const transactions = client.transactions.filter((transaction) => filtre === "toutes" || (filtre === "alertees" && idsAlertes.includes(transaction.id)) || transaction.type === filtre);
  return `
    <div class="transaction-toolbar">
      <div><strong>${client.transactions.length} opérations</strong><span>Historique consolidé de tous les comptes</span></div>
      <select id="filtre-transactions" class="select-control">
        <option value="toutes" ${filtre === "toutes" ? "selected" : ""}>Toutes les opérations</option>
        <option value="alertees" ${filtre === "alertees" ? "selected" : ""}>Liées à une alerte</option>
        <option value="Dépôt espèces" ${filtre === "Dépôt espèces" ? "selected" : ""}>Dépôts espèces</option>
        <option value="Retrait" ${filtre === "Retrait" ? "selected" : ""}>Retraits</option>
      </select>
    </div>
    <section class="surface"><div class="table-scroll"><table class="table"><thead><tr><th>Date et heure</th><th>Compte</th><th>Opération</th><th>Opérant</th><th>Bénéficiaire</th><th>Agent · agence</th><th>Montant</th></tr></thead><tbody>
      ${transactions.map((transaction: Transaction) => `<tr class="${idsAlertes.includes(transaction.id) ? "is-flagged" : ""}"><td>${transaction.dateHeure}</td><td>${transaction.compteOperant}</td><td>${transaction.type}${idsAlertes.includes(transaction.id) ? `<small class="flag-label">Liée à l’alerte</small>` : ""}</td><td>${transaction.mandataire ?? "Titulaire"}</td><td>${transaction.destinataire}</td><td>${transaction.agent}<small>${transaction.agence}</small></td><td class="montant">${formaterFCFA(transaction.somme)}</td></tr>`).join("")}
    </tbody></table></div></section>`;
}

function vueProfil(client: Client, detail: ProfilDetail | null, charge: boolean, erreur: string | null): string {
  const profil = client.profil;
  const ratio = Math.round(profil.volumeObserve / profil.revenuDeclare);
  const progression = Math.min(100, Math.round((profil.seuilActuel / profil.plafondLegal) * 100));
  const baseline = detail?.baseline;
  const transactionsRecentes = detail?.transactions.slice(0, 8) ?? [];
  return `
    <div class="profile-grid">
      <section class="surface profile-primary">
        <div class="surface__header"><div><div class="surface__title">Profil comportemental actuel</div><div class="surface__meta">Mis à jour le ${profil.derniereMiseAJour}</div></div><span class="profile-confidence">${profil.confiance === "etabli" ? "Profil établi" : "En construction"}</span></div>
        <div class="surface__body">
          <span class="profile-segment">${profil.segment}</span>
          <div class="threshold-value"><span>Seuil personnel actuel</span><strong>${formaterFCFA(profil.seuilActuel)}</strong><small>Calculé sur ${profil.nombreOperations} opérations</small></div>
          <div class="threshold-bar"><span style="width: ${progression}%"></span></div>
          <div class="threshold-scale"><span>0 FCFA</span><span>Plafond légal ${formaterFCFA(profil.plafondLegal)}</span></div>
          <p class="profile-note">Le seuil personnel aide à détecter les écarts. Il ne constitue pas, seul, une preuve de soupçon et ne dépasse jamais le plafond légal.</p>
        </div>
      </section>
      <div class="profile-side">
        <section class="surface"><div class="surface__header"><div class="surface__title">Activité observée</div></div><div class="surface__body profile-stat"><strong>${formaterFCFA(profil.volumeObserve)}</strong><span>Volume récent observé</span><b class="${ratio >= 10 ? "risk-text" : ""}">${ratio} × le revenu déclaré</b></div></section>
        <section class="surface"><div class="surface__header"><div class="surface__title">Évolution du seuil</div></div><div class="surface__body mini-trend"><div><span style="height: 38%"></span><small>Précédent</small></div><div><span style="height: 64%"></span><small>Actuel</small></div><strong>+${Math.round(((profil.seuilActuel - profil.seuilPrecedent) / profil.seuilPrecedent) * 100)} %</strong></div></section>
      </div>
    </div>
    ${
      !client.profilageId
        ? `<div class="feedback-bar">Ce client n'est pas encore rattaché au moteur de profilage local.</div>`
        : erreur
          ? `<div class="form-error">${erreur}</div>`
          : !detail
            ? `<section class="surface"><div class="surface__body"><div class="import-progress">Chargement du profil moteur...</div></div></section>`
            : `
              <div class="profil-detail-layout">
                <section class="surface">
                  <div class="surface__header">
                    <div><div class="surface__title">Baseline statistique</div><div class="surface__meta">Calculée par le moteur local de profilage</div></div>
                    <span class="profile-confidence">${detail.client.confiance === "etabli" ? "Profil établi" : "En construction"}</span>
                  </div>
                  <div class="surface__body profil-engine-grid">
                    ${champ("Médiane opération", baseline ? formaterFCFA(baseline.mediane) : "Non établi")}
                    ${champ("Q1 / Q3", baseline ? `${formaterFCFA(baseline.q1)} / ${formaterFCFA(baseline.q3)}` : "Non établi")}
                    ${champ("IQR", baseline ? formaterFCFA(baseline.iqr) : "Non établi")}
                    ${champ("Seuil opération", baseline ? formaterFCFA(baseline.seuilOperation) : "Non établi")}
                    ${champ("Seuil journalier", baseline ? formaterFCFA(baseline.seuilJournalier) : "Non établi")}
                    ${champ("Fréquence mensuelle", baseline ? `${baseline.frequenceMensuelle.toFixed(1)} opération(s)` : "Non établi")}
                  </div>
                </section>

                <section class="surface">
                  <div class="surface__header">
                    <div><div class="surface__title">Comptes consolidés</div><div class="surface__meta">${detail.comptes.length} dossier${detail.comptes.length > 1 ? "s" : ""} rattaché${detail.comptes.length > 1 ? "s" : ""}</div></div>
                  </div>
                  <div class="surface__body profile-list">
                    ${detail.comptes.map((compte) => `<div><strong>${compte.compteNumero ?? compte.clientId}</strong><span>${compte.nomComplet} · ouverture ${compte.dateOuvertureCompte}</span></div>`).join("")}
                  </div>
                </section>

                <section class="surface">
                  <div class="surface__header">
                    <div><div class="surface__title">Comportement de virement</div><div class="surface__meta">Les virements internes ne gonflent pas le cumul légal</div></div>
                  </div>
                  <div class="surface__body transfer-grid">
                    <div><span>Virements internes</span><strong>${detail.virements.nbInternes}</strong><small>${formaterFCFA(detail.virements.montantInterne)}</small></div>
                    <div><span>Virements externes</span><strong>${detail.virements.nbExternes}</strong><small>${formaterFCFA(detail.virements.montantExterne)}</small></div>
                    <div><span>Bénéficiaires distincts</span><strong>${detail.virements.beneficiairesDistincts}</strong><small>hors comptes propres</small></div>
                  </div>
                </section>

                <section class="surface">
                  <div class="surface__header">
                    <div><div class="surface__title">Habitudes apprises</div><div class="surface__meta">Données utilisées pour contextualiser les écarts</div></div>
                  </div>
                  <div class="surface__body profile-tags">
                    <div><strong>Villes</strong>${listePuces(baseline?.villesHabituelles ?? [])}</div>
                    <div><strong>Canaux</strong>${listePuces(baseline?.canauxHabituels ?? [])}</div>
                    <div><strong>Bénéficiaires de virement</strong>${listePuces(baseline?.beneficiairesHabituels ?? [])}</div>
                  </div>
                </section>
              </div>

              ${
                detail.alertes.length > 0
                  ? `<section class="surface" style="margin-top: var(--space-4);">
                      <div class="surface__header"><div><div class="surface__title">Alertes du profilage</div><div class="surface__meta">${detail.alertes.length} signal${detail.alertes.length > 1 ? "aux" : ""} rattaché${detail.alertes.length > 1 ? "s" : ""}</div></div></div>
                      <div class="surface__body profile-alerts">${detail.alertes.map((a) => `<div><strong>${a.typeAlerte.replaceAll("_", " ")}</strong><span>${a.motif}</span><small>${a.referenceLegale ?? "Indicateur comportemental"} · ${a.detecteLe}</small></div>`).join("")}</div>
                    </section>`
                  : ""
              }

              ${
                detail.reevaluation
                  ? `<section class="surface" style="margin-top: var(--space-4);">
                      <div class="surface__header"><div><div class="surface__title">Réévaluation proposée</div><div class="surface__meta">Validation humaine requise</div></div></div>
                      <div class="surface__body"><p class="profile-note">${detail.reevaluation.motif}</p></div>
                    </section>`
                  : ""
              }

              <section class="surface" style="margin-top: var(--space-4);">
                <div class="surface__header"><div><div class="surface__title">Dernières opérations moteur</div><div class="surface__meta">${detail.transactions.length} opération${detail.transactions.length > 1 ? "s" : ""} consolidée${detail.transactions.length > 1 ? "s" : ""}</div></div></div>
                <div class="table-scroll"><table class="table"><thead><tr><th>Date</th><th>Compte</th><th>Type</th><th>Contrepartie</th><th>Ville</th><th>Montant</th></tr></thead><tbody>
                  ${transactionsRecentes.map((t) => `<tr class="${t.interne ? "is-flagged" : ""}"><td>${t.horodatage}</td><td>${t.compteNumero ?? "-"}</td><td>${t.typeOperation}${t.interne ? `<small class="flag-label">Virement interne, hors cumul</small>` : ""}</td><td>${t.compteContrepartie ?? "-"}</td><td>${t.ville}</td><td class="montant">${formaterFCFA(t.montant)}</td></tr>`).join("")}
                </tbody></table></div>
              </section>
            `
    }
    ${charge && !detail && !erreur ? "" : ""}`;
}

function vueReseau(client: Client, modePreuve: boolean, alerteReseau: boolean): string {
  return `
    <section class="surface">
      <div class="surface__header network-head"><div><div class="surface__title">Réseau relationnel</div><div class="surface__meta">Relations directes et de second niveau</div></div>
        <div class="segmented"><button class="segmented__item${modePreuve ? " is-active" : ""}" data-network-mode="preuve" ${!alerteReseau ? "disabled" : ""}>Mode preuve</button><button class="segmented__item${!modePreuve ? " is-active" : ""}" data-network-mode="complet">Réseau complet</button></div>
      </div>
      <div class="surface__body network-evidence"><div class="reseau">${rendreReseau(client.reseau, client.id, { surligner: alerteReseau, modePreuve })}</div><div class="network-legend"><span><i class="legend-dot legend-dot--client"></i> Client sélectionné</span><span><i class="legend-dot legend-dot--alert"></i> Portion alertée</span><span><i class="legend-dot legend-dot--compte"></i> Compte</span><span><i class="legend-line"></i> Lien déclaré</span><span><i class="legend-line legend-line--flux"></i> Flux de fonds</span></div>
        <p class="fiche__aide">Cliquez sur une entité du graphe pour afficher sa fiche.</p>
        <div class="noeud-detail" id="noeud-detail" hidden></div>
      </div>
      <div class="surface__header"><div><div class="surface__title">Lecture des mouvements</div><div class="surface__meta">Analyse générée à partir des liens affichés</div></div></div>
      <div class="surface__body analyse">${analyserReseau(client.reseau)}</div>
    </section>`;
}

function vueAlertes(alerte: (typeof alertes)[number] | undefined): string {
  if (!alerte) return `<div class="empty"><div class="empty__title">Aucune alerte enregistrée pour ce client</div><p>Le suivi actuel ne présente aucun signal actif.</p></div>`;
  return `<section class="surface"><div class="surface__header"><div><div class="surface__title">Alerte active</div><div class="surface__meta">Historique et décision disponibles dans le dossier</div></div>${severityBadge(alerte.gravite)}</div><div class="surface__body alert-record"><div><span>Type</span><strong>${alerte.categorie.replace("_", " ")}</strong></div><div><span>Émise le</span><strong>${alerte.declencheeLe}</strong></div><div><span>Statut</span><strong>${alerte.statut.replace("_", " ")}</strong></div><div><span>Agent</span><strong>${alerte.assignee ?? "Non assignée"}</strong></div><p>${alerte.explication}</p><button class="btn btn--primary" id="ouvrir-alerte-onglet">Ouvrir le dossier d’investigation</button></div></section>`;
}

function vueJournal(client: Client, avecAlerte: boolean): string {
  const entrees = [
    { date: "17/09/2026 · 09:42", acteur: "Système", texte: avecAlerte ? "Alerte émise et notification conformité envoyée." : "Profil comportemental recalculé." },
    { date: "16/09/2026 · 16:20", acteur: "Moteur de profil", texte: `Seuil personnel mis à jour à ${formaterFCFA(client.profil.seuilActuel)}.` },
    { date: "10/09/2026 · 11:08", acteur: "AHOUANSOU R.", texte: "Consultation de la fiche client depuis l’agence Cotonou-Dantokpa." },
    { date: client.dateEntreeRelation, acteur: client.agentOuverture, texte: "Entrée en relation et création du dossier client." },
  ];
  return `<section class="surface"><div class="surface__header"><div><div class="surface__title">Journal du dossier</div><div class="surface__meta">Historique non modifiable</div></div></div><div class="surface__body audit-log">${entrees.map((entree) => `<div class="audit-entry"><span></span><time>${entree.date}</time><div><strong>${entree.acteur}</strong><p>${entree.texte}</p></div></div>`).join("")}</div></section>`;
}
