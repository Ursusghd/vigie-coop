import {
  clearAiConversation,
  getAiHealth,
  listNetworkParties,
  sendAiMessage,
  startAiConversation,
  warmUpAi,
  type AiHealth,
  type CaseScope,
  type NetworkPartySummary,
} from "../../assistant-api";
import { sessionActive } from "../../auth";
import { clients, type Client } from "../../data/clients";
import { alertes } from "../../data/mock";
import { alerteCourante, clientCourant } from "../../selection";
import { navigate } from "../../router";
import { renderMarkdownLite } from "../../components/markdown-lite";

interface UiMessage {
  role: "user" | "assistant";
  content: string;
  tools?: string[];
  status?: string;
}

const SUGGESTIONS = [
  "Pourquoi cette alerte a-t-elle été générée ?",
  "Présente les opérations les plus importantes.",
  "Quelles actions immédiates recommandes-tu ?",
  "Quelles informations manquent pour poursuivre l'analyse ?",
];

const NETWORK_TOOL_LABELS: Record<string, string> = {
  client_profile: "Profil",
  client_accounts: "Comptes",
  compliance_alert: "Alerte",
  transactions: "Transactions",
  transaction_statistics: "Statistiques",
  counterparties: "Contreparties",
  detected_signals: "Signaux",
  network_relations: "Réseau",
};

export function renderAssistant(container: HTMLElement) {
  const session = sessionActive();
  if (!session || session.role !== "conformite") {
    container.innerHTML = `<div class="empty"><div class="empty__title">Accès réservé aux agents de conformité</div></div>`;
    return;
  }
  const complianceSession = session;

  let health: AiHealth | null = null;
  let networkParties: NetworkPartySummary[] = [];
  const selectedClientId = clientCourant() ?? "";
  let conversationId: string | null = null;
  let messages: UiMessage[] = [];
  let loading = false;
  let notice = "";

  function selectedClient(): Client | undefined {
    return clients.find((client) => client.id === selectedClientId);
  }

  function render() {
    const client = selectedClient();
    const operational = health?.operational === true;
    container.innerHTML = `
      <div class="content__header assistant-page-head">
        <div class="content__title">
          <button class="lien back-link" id="assistant-back">← Dossier d’alerte</button>
          <span class="content__eyebrow">Analyse locale · Données confinées au poste</span>
          <h1>Questions sur ${client ? escapeHtml(`${client.nom} ${client.prenoms}`) : "ce dossier"}</h1>
          <span class="content__subtitle">Explications et recommandations d’action pour le cas en cours.</span>
        </div>
        <div class="assistant-health assistant-health--${operational ? "ready" : "off"}">
          <span class="assistant-health__dot"></span>
          <div><strong>${operational ? "Assistant local prêt" : "Assistant local indisponible"}</strong><small>${escapeHtml(health?.configuredModel ?? "Vérification...")}</small></div>
        </div>
      </div>

      ${notice ? `<div class="feedback-bar">${escapeHtml(notice)}</div>` : ""}

      <div class="assistant-layout">
        <section class="assistant-chat surface">
          <div class="assistant-chat__top">
            <div class="assistant-case-title"><span>Cas analysé</span><strong>${client ? escapeHtml(`${client.nom} ${client.prenoms}`) : "Dossier indisponible"}</strong></div>
            <div class="assistant-chat__actions">
              <button class="btn btn--sm" id="assistant-new" ${!conversationId ? "disabled" : ""}>Nouvelle conversation</button>
            </div>
          </div>

          <div class="assistant-messages" id="assistant-messages">
            ${renderMessages(client)}
          </div>

          <div class="assistant-suggestions">
            ${SUGGESTIONS.map((suggestion) => `<button data-suggestion="${escapeAttribute(suggestion)}" ${!operational || loading ? "disabled" : ""}>${escapeHtml(suggestion)}</button>`).join("")}
          </div>

          <form class="assistant-composer" id="assistant-form">
            <textarea id="assistant-input" rows="2" maxlength="4000" placeholder="Posez une question sur ce dossier..." ${!operational || loading ? "disabled" : ""}></textarea>
            <button class="btn btn--primary" type="submit" ${!operational || loading ? "disabled" : ""}>${loading ? "Analyse en cours..." : "Envoyer"}</button>
          </form>
          <div class="assistant-disclaimer">Les réponses assistent l'analyse. Elles ne constituent ni une preuve ni une décision de conformité.</div>
        </section>

        <aside class="assistant-side">
          <section class="surface">
            <div class="surface__header"><div class="surface__title">Contexte actif</div></div>
            <div class="surface__body assistant-context">
              ${client ? `<div><span>Client</span><strong>${escapeHtml(`${client.nom} ${client.prenoms}`)}</strong></div><div><span>Profil</span><strong>${escapeHtml(client.profil.segment)}</strong></div><div><span>Comptes</span><strong>${client.comptes.length}</strong></div><div><span>Alerte</span><strong>${client.alerteId ? "Active" : "Aucune"}</strong></div>` : ""}
            </div>
          </section>
          <section class="surface">
            <div class="surface__header"><div class="surface__title">Moteur local</div><button class="lien" id="assistant-refresh">Actualiser</button></div>
            <div class="surface__body assistant-engine">
              <div><span>État</span><strong>${operational ? "Prêt" : "Indisponible"}</strong></div>
              <p>${escapeHtml(health?.message ?? "Vérification du moteur local...")}</p>
            </div>
          </section>
        </aside>
      </div>
    `;

    wireEvents();
    const messageArea = container.querySelector<HTMLElement>("#assistant-messages");
    if (messageArea) messageArea.scrollTop = messageArea.scrollHeight;
  }

  function renderMessages(client: Client | undefined): string {
    if (messages.length === 0) {
      return `<div class="assistant-welcome"><strong>${client ? `Dossier ${escapeHtml(`${client.nom} ${client.prenoms}`)}` : "Sélectionnez un dossier"}</strong><p>Aucune analyse lancée dans cette conversation.</p></div>`;
    }
    return messages.map((message) => `
      <article class="assistant-message assistant-message--${message.role}">
        <div class="assistant-message__author">${message.role === "user" ? "Vous" : "Assistant local"}</div>
        <div class="assistant-message__content">${message.role === "assistant" ? renderMarkdownLite(message.content) : `<p>${escapeHtml(message.content).replace(/\n/g, "<br>")}</p>`}</div>
        ${message.tools?.length ? `<div class="assistant-message__tools">${message.tools.map((tool) => `<span>${escapeHtml(NETWORK_TOOL_LABELS[tool] ?? tool)}</span>`).join("")}</div>` : ""}
      </article>`).join("");
  }

  function wireEvents() {
    container.querySelector("#assistant-back")?.addEventListener("click", () => navigate(alerteCourante() ? "/alerte" : "/clients"));
    container.querySelector("#assistant-new")?.addEventListener("click", startConversation);
    container.querySelector("#assistant-refresh")?.addEventListener("click", refreshHealth);
    container.querySelectorAll<HTMLButtonElement>("[data-suggestion]").forEach((button) => {
      button.addEventListener("click", () => sendMessage(button.dataset.suggestion!));
    });
    container.querySelector<HTMLFormElement>("#assistant-form")?.addEventListener("submit", (event) => {
      event.preventDefault();
      const input = container.querySelector<HTMLTextAreaElement>("#assistant-input")!;
      void sendMessage(input.value);
    });
  }

  async function startConversation() {
    const client = selectedClient();
    if (!client) return;
    if (conversationId) {
      await clearAiConversation(complianceSession, conversationId).catch(() => undefined);
    }
    try {
      const scope = buildScope(client, networkParties);
      const started = await startAiConversation(complianceSession, scope);
      conversationId = started.conversationId;
      messages = [];
      notice = "";
    } catch (error) {
      conversationId = null;
      notice = String(error);
    }
    render();
  }

  async function sendMessage(raw: string) {
    const message = raw.trim();
    if (!message || loading || !health?.operational) return;
    if (!conversationId) await startConversation();
    if (!conversationId) return;
    messages.push({ role: "user", content: message });
    loading = true;
    render();
    try {
      const reply = await sendAiMessage(complianceSession, conversationId, message);
      messages.push({
        role: "assistant",
        content: reply.status === "ready_on_fallback" ? `${reply.content}\n\n(Répondu par le modèle secondaire ${reply.model}, le modèle principal n'était pas disponible.)` : reply.content,
        tools: reply.usedTools,
        status: reply.status,
      });
    } catch (error) {
      messages.push({ role: "assistant", content: `L'assistant local n'a pas pu répondre : ${String(error)}`, status: "error" });
    } finally {
      loading = false;
      render();
    }
  }

  async function refreshHealth() {
    try {
      health = await getAiHealth();
    } catch (error) {
      health = {
        status: "backend_unavailable",
        ollamaAvailable: false,
        configuredModel: "gemma3:4b",
        modelAvailable: false,
        fallbackModel: "llama3.2:3b",
        fallbackModelAvailable: false,
        localOnly: true,
        endpoint: "http://localhost:11434",
        operational: false,
        message: String(error),
      };
    }
    render();
  }

  async function initialize() {
    // Précharge le modèle en tâche de fond dès l'ouverture de l'écran : le
    // temps que l'agent lise le contexte et formule sa question, le modèle
    // est déjà chargé en mémoire. Ne bloque jamais l'affichage : un échec de
    // préchargement n'est pas montré ici, seul un envoi de message réel
    // produit une erreur visible.
    void warmUpAi().catch(() => undefined);
    try {
      networkParties = await listNetworkParties();
      health = await getAiHealth();
      await startConversation();
    } catch (error) {
      notice = String(error);
      render();
    }
  }

  render();
  void initialize();
}

function buildScope(client: Client, networkParties: NetworkPartySummary[]): CaseScope {
  const alert = client.alerteId ? alertes.find((item) => item.id === client.alerteId) : undefined;
  const networkParty = networkParties.find((party) => party.nationalIdentifier === `NPI-${client.npi}`);
  const accountBalance = Math.round(client.soldeGlobal / Math.max(1, client.comptes.length));
  return {
    profile: {
      clientId: client.id,
      displayName: `${client.nom} ${client.prenoms}`,
      clientType: "personne_physique",
      npiOrRccm: client.npi,
      professionOrActivity: `${client.profession} · ${client.activite}`,
      declaredIncome: client.profil.revenuDeclare,
      behavioralSegment: client.profil.segment,
      personalThreshold: client.profil.seuilActuel,
      legalCeiling: client.profil.plafondLegal,
      observedVolume: client.profil.volumeObserve,
      profileConfidence: client.profil.confiance,
      profileOperations: client.profil.nombreOperations,
      lastProfileUpdate: client.profil.derniereMiseAJour,
    },
    accounts: client.comptes.map((accountNumber) => ({ accountNumber, balance: accountBalance, status: "actif" })),
    alert: alert ? {
      id: alert.id,
      severity: alert.gravite,
      category: alert.categorie,
      status: alert.statut,
      triggeredAt: alert.declencheeLe,
      explanation: alert.explication,
      basis: alert.fondement,
      signals: alert.motifs,
      transactionIds: alert.transactionIds,
    } : null,
    transactions: client.transactions.map((transaction) => ({
      id: transaction.id,
      occurredAt: transactionDateToIso(transaction.dateHeure),
      accountNumber: transaction.compteOperant,
      operationType: transaction.type,
      direction: transaction.type === "Retrait" || transaction.type === "Virement sortant" ? "sortant" : "entrant",
      amount: transaction.somme,
      counterparty: transaction.destinataire === "Guichet" ? null : transaction.destinataire,
      agent: transaction.agent,
      branch: transaction.agence,
      linkedToAlert: alert?.transactionIds.includes(transaction.id) ?? false,
    })),
    networkPartyId: networkParty?.id ?? null,
  };
}

function transactionDateToIso(value: string): string {
  const match = value.match(/^(\d{1,2})\/(\d{1,2})\s+(\d{2}:\d{2})$/);
  if (!match) return new Date().toISOString();
  const [, day, month, time] = match;
  return `2026-${month.padStart(2, "0")}-${day.padStart(2, "0")}T${time}:00+01:00`;
}

function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/g, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#039;" })[character]!);
}

function escapeAttribute(value: string): string {
  return escapeHtml(value);
}
