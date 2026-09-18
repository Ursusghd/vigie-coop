import { invoke } from "@tauri-apps/api/core";
import type { Session } from "./auth";

export interface AiHealth {
  status: string;
  ollamaAvailable: boolean;
  configuredModel: string;
  modelAvailable: boolean;
  fallbackModel: string;
  fallbackModelAvailable: boolean;
  localOnly: boolean;
  endpoint: string;
  operational: boolean;
  message: string;
}

export interface AssistantConfig {
  enabled: boolean;
  ollama_url: string;
  model: string;
  fallback_model: string;
  timeout_seconds: number;
  history_messages: number;
  max_transactions_per_tool: number;
  temperature: number;
  num_predict: number;
  keep_alive: string;
}

export interface CaseScope {
  profile: {
    clientId: string;
    displayName: string;
    clientType: string;
    npiOrRccm: string;
    professionOrActivity: string;
    declaredIncome: number;
    behavioralSegment: string;
    personalThreshold: number;
    legalCeiling: number;
    observedVolume: number;
    profileConfidence: string;
    profileOperations: number;
    lastProfileUpdate: string;
  };
  accounts: Array<{ accountNumber: string; balance: number; status: string }>;
  alert: null | {
    id: string;
    severity: string;
    category: string;
    status: string;
    triggeredAt: string;
    explanation: string;
    basis: string;
    signals: string[];
    transactionIds: string[];
  };
  transactions: Array<{
    id: string;
    occurredAt: string;
    accountNumber: string;
    operationType: string;
    direction: string;
    amount: number;
    counterparty: string | null;
    agent: string;
    branch: string;
    linkedToAlert: boolean;
  }>;
  networkPartyId: string | null;
}

export interface ConversationStarted {
  conversationId: string;
  clientId: string;
  clientName: string;
  model: string;
}

export interface AssistantReply {
  conversationId: string;
  status: string;
  content: string;
  usedTools: string[];
  periodDays: number;
  model: string;
}

export interface NetworkPartySummary {
  id: string;
  partyType: string;
  displayName: string;
  nationalIdentifier: string;
}

function actor(session: Session) {
  return { name: session.nom, role: session.role };
}

export function getAiHealth(): Promise<AiHealth> {
  return invoke("ai_health");
}

/** Précharge le modèle en tâche de fond. Best-effort : jamais d'erreur à traiter côté écran. */
export function warmUpAi(): Promise<void> {
  return invoke("warm_up_ai");
}

export function getAiConfig(): Promise<AssistantConfig> {
  return invoke("get_ai_config");
}

export function updateAiConfig(session: Session, config: AssistantConfig): Promise<AssistantConfig> {
  return invoke("update_ai_config", { actor: actor(session), config });
}

export function startAiConversation(session: Session, scope: CaseScope): Promise<ConversationStarted> {
  return invoke("start_ai_conversation", { actor: actor(session), scope });
}

export function sendAiMessage(
  session: Session,
  conversationId: string,
  message: string,
): Promise<AssistantReply> {
  return invoke("send_ai_message", { actor: actor(session), conversationId, message });
}

export function clearAiConversation(session: Session, conversationId: string): Promise<void> {
  return invoke("clear_ai_conversation", { actor: actor(session), conversationId });
}

export function listNetworkParties(): Promise<NetworkPartySummary[]> {
  return invoke("list_network_parties");
}
