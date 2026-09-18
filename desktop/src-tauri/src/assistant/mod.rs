mod ollama;
mod prompt;
mod tools;

use crate::network::NetworkState;
use ollama::{validate_local_url, OllamaClient, OllamaMessage};
use prompt::{build_user_prompt, SYSTEM_PROMPT};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use tools::{execute_tools, plan_tools, ToolMemory};
use uuid::Uuid;

const DEFAULT_CONFIG: &str = include_str!("../../../../config/assistant.yaml");

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssistantConfig {
    pub enabled: bool,
    pub ollama_url: String,
    pub model: String,
    /// Modèle de repli, utilisé uniquement si le modèle principal ne répond
    /// pas (indisponible, non installé, ou en échec de génération). Vide =
    /// aucun repli configuré. Jamais utilisé pour la santé seule : c'est le
    /// modèle principal qui reste la cible normale.
    #[serde(default)]
    pub fallback_model: String,
    pub timeout_seconds: u64,
    pub history_messages: usize,
    pub max_transactions_per_tool: usize,
    pub temperature: f32,
    pub num_predict: u32,
    pub keep_alive: String,
}

impl AssistantConfig {
    fn validate(&self) -> Result<(), String> {
        validate_local_url(&self.ollama_url)?;
        if self.model.trim().is_empty() {
            return Err("Le modèle Ollama doit être renseigné".to_string());
        }
        if !(5..=600).contains(&self.timeout_seconds) {
            return Err("Le timeout doit être compris entre 5 et 600 secondes".to_string());
        }
        if !(2..=12).contains(&self.history_messages) {
            return Err("L'historique compact doit contenir entre 2 et 12 messages".to_string());
        }
        if !(1..=100).contains(&self.max_transactions_per_tool) {
            return Err("La limite de transactions doit être comprise entre 1 et 100".to_string());
        }
        if !(0.0..=1.0).contains(&self.temperature) {
            return Err("La température doit être comprise entre 0 et 1".to_string());
        }
        if !(100..=2000).contains(&self.num_predict) {
            return Err(
                "La limite de génération doit être comprise entre 100 et 2000 tokens".to_string(),
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantActor {
    pub name: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiHealth {
    pub status: String,
    pub ollama_available: bool,
    pub configured_model: String,
    pub model_available: bool,
    pub fallback_model: String,
    pub fallback_model_available: bool,
    pub local_only: bool,
    pub endpoint: String,
    pub operational: bool,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationStarted {
    pub conversation_id: String,
    pub client_id: String,
    pub client_name: String,
    pub model: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantReply {
    pub conversation_id: String,
    pub status: String,
    pub content: String,
    pub used_tools: Vec<String>,
    pub period_days: i64,
    pub model: String,
}

#[derive(Debug, Clone)]
struct ConversationTurn {
    role: String,
    content: String,
}

struct Conversation {
    owner_name: String,
    scope: CaseScope,
    history: VecDeque<ConversationTurn>,
    tool_memory: ToolMemory,
}

pub struct AssistantState {
    config_path: PathBuf,
    config: RwLock<AssistantConfig>,
    ollama: OllamaClient,
    conversations: Mutex<HashMap<String, Conversation>>,
}

impl AssistantState {
    pub fn open(config_path: PathBuf) -> Result<Self, String> {
        if !config_path.exists() {
            if let Some(parent) = config_path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| {
                    format!("Création du dossier de configuration impossible : {error}")
                })?;
            }
            std::fs::write(&config_path, DEFAULT_CONFIG)
                .map_err(|error| format!("Création de la configuration IA impossible : {error}"))?;
        }
        let config = load_config(&config_path)?;
        config.validate()?;
        Ok(Self {
            config_path,
            config: RwLock::new(config),
            ollama: OllamaClient::new(),
            conversations: Mutex::new(HashMap::new()),
        })
    }

    pub fn disabled(config_path: PathBuf) -> Self {
        Self {
            config_path,
            config: RwLock::new(AssistantConfig {
                enabled: false,
                ollama_url: "http://localhost:11434".to_string(),
                model: "gemma3:4b".to_string(),
                fallback_model: "llama3.2:3b".to_string(),
                timeout_seconds: 120,
                history_messages: 6,
                max_transactions_per_tool: 50,
                temperature: 0.1,
                num_predict: 700,
                keep_alive: "5m".to_string(),
            }),
            ollama: OllamaClient::new(),
            conversations: Mutex::new(HashMap::new()),
        }
    }

    pub fn config(&self) -> Result<AssistantConfig, String> {
        self.config
            .read()
            .map(|config| config.clone())
            .map_err(|_| "Configuration IA indisponible".to_string())
    }

    pub fn update_config(&self, mut config: AssistantConfig) -> Result<AssistantConfig, String> {
        config.ollama_url = config.ollama_url.trim_end_matches('/').to_string();
        config.model = config.model.trim().to_string();
        config.fallback_model = config.fallback_model.trim().to_string();
        config.validate()?;
        let serialized = serde_yaml::to_string(&config)
            .map_err(|error| format!("Sérialisation de la configuration impossible : {error}"))?;
        std::fs::write(&self.config_path, serialized)
            .map_err(|error| format!("Enregistrement de la configuration impossible : {error}"))?;
        let mut current = self
            .config
            .write()
            .map_err(|_| "Configuration IA indisponible".to_string())?;
        *current = config.clone();
        Ok(config)
    }

    /// Précharge le(s) modèle(s) en mémoire avant que l'agent ne pose sa
    /// première question. Ne renvoie jamais d'erreur exploitée par
    /// l'appelant : c'est un confort de latence, pas une fonction dont
    /// l'échec doit être signalé — seule une vraie conversation doit
    /// produire une erreur visible par l'agent.
    pub async fn warm_up(&self) {
        let Ok(config) = self.config() else { return };
        if !config.enabled {
            return;
        }
        if let Err(error) = self.ollama.warm_up(&config, &config.model).await {
            eprintln!("Préchargement du modèle principal impossible : {error}");
        }
        let fallback = config.fallback_model.trim();
        if !fallback.is_empty() && fallback != config.model {
            if let Err(error) = self.ollama.warm_up(&config, fallback).await {
                eprintln!("Préchargement du modèle de repli impossible : {error}");
            }
        }
    }

    pub async fn health(&self) -> AiHealth {
        let config = match self.config() {
            Ok(config) => config,
            Err(error) => return unavailable_health("invalide", "", "", "", error),
        };
        if !config.enabled {
            return unavailable_health(
                "disabled",
                &config.model,
                &config.fallback_model,
                &config.ollama_url,
                "Assistant désactivé dans la configuration locale".to_string(),
            );
        }
        if let Err(error) = validate_local_url(&config.ollama_url) {
            return unavailable_health(
                "invalid_config",
                &config.model,
                &config.fallback_model,
                &config.ollama_url,
                error,
            );
        }

        match self.ollama.list_models(&config).await {
            Ok(models) => {
                let model_available = models
                    .iter()
                    .any(|model| model_matches(model, &config.model));
                let fallback_configured = !config.fallback_model.trim().is_empty();
                let fallback_model_available = fallback_configured
                    && models
                        .iter()
                        .any(|model| model_matches(model, &config.fallback_model));
                // Opérationnel dès que l'un des deux modèles répond : c'est
                // exactement ce que `send_message` fait ensuite (bascule sur
                // le repli si le principal échoue).
                let operational = model_available || fallback_model_available;
                let message = if model_available {
                    "Ollama local et le modèle principal sont disponibles.".to_string()
                } else if fallback_model_available {
                    format!(
                        "Le modèle principal {} n'est pas installé ; le modèle de repli {} est disponible et sera utilisé.",
                        config.model, config.fallback_model
                    )
                } else if fallback_configured {
                    format!(
                        "Ollama répond, mais ni le modèle principal {} ni le modèle de repli {} ne sont installés.",
                        config.model, config.fallback_model
                    )
                } else {
                    format!("Ollama répond, mais le modèle {} n'est pas installé.", config.model)
                };
                AiHealth {
                    status: if model_available {
                        "ready"
                    } else if fallback_model_available {
                        "ready_on_fallback"
                    } else {
                        "model_missing"
                    }
                    .to_string(),
                    ollama_available: true,
                    configured_model: config.model.clone(),
                    model_available,
                    fallback_model: config.fallback_model.clone(),
                    fallback_model_available,
                    local_only: true,
                    endpoint: config.ollama_url.clone(),
                    operational,
                    message,
                }
            }
            Err(error) => unavailable_health(
                "ollama_unavailable",
                &config.model,
                &config.fallback_model,
                &config.ollama_url,
                error,
            ),
        }
    }

    pub fn start_conversation(
        &self,
        actor: &AssistantActor,
        scope: CaseScope,
    ) -> Result<ConversationStarted, String> {
        authorize(actor)?;
        scope.validate()?;
        let config = self.config()?;
        let conversation_id = Uuid::new_v4().to_string();
        let started = ConversationStarted {
            conversation_id: conversation_id.clone(),
            client_id: scope.profile.client_id.clone(),
            client_name: scope.profile.display_name.clone(),
            model: config.model,
        };
        let conversation = Conversation {
            owner_name: actor.name.clone(),
            scope,
            history: VecDeque::new(),
            tool_memory: ToolMemory::default(),
        };
        self.conversations
            .lock()
            .map_err(|_| "Conversations IA indisponibles".to_string())?
            .insert(conversation_id, conversation);
        Ok(started)
    }

    pub fn clear_conversation(
        &self,
        actor: &AssistantActor,
        conversation_id: &str,
    ) -> Result<(), String> {
        authorize(actor)?;
        let mut conversations = self
            .conversations
            .lock()
            .map_err(|_| "Conversations IA indisponibles".to_string())?;
        let owned = conversations
            .get(conversation_id)
            .map(|conversation| conversation.owner_name == actor.name)
            .unwrap_or(false);
        if !owned {
            return Err("Conversation inconnue ou non autorisée".to_string());
        }
        conversations.remove(conversation_id);
        Ok(())
    }

    pub async fn send_message(
        &self,
        network: &NetworkState,
        actor: &AssistantActor,
        conversation_id: &str,
        message: &str,
    ) -> Result<AssistantReply, String> {
        authorize(actor)?;
        let message = message.trim();
        if message.is_empty() || message.chars().count() > 4000 {
            return Err("Le message doit contenir entre 1 et 4 000 caractères".to_string());
        }
        let config = self.config()?;
        if !config.enabled {
            return Ok(degraded_reply(
                conversation_id,
                &config.model,
                "L'assistant local est désactivé. Les autres fonctions de VIGIE-Coop restent disponibles.",
            ));
        }

        let (scope, history, memory) = {
            let conversations = self
                .conversations
                .lock()
                .map_err(|_| "Conversations IA indisponibles".to_string())?;
            let conversation = conversations
                .get(conversation_id)
                .ok_or_else(|| "Conversation inconnue".to_string())?;
            if conversation.owner_name != actor.name {
                return Err("Cette conversation appartient à un autre agent".to_string());
            }
            (
                conversation.scope.clone(),
                conversation.history.clone(),
                conversation.tool_memory.clone(),
            )
        };

        let plan = plan_tools(message, &memory);
        let tool_results = execute_tools(&plan, &scope, network, config.max_transactions_per_tool);
        let used_tools = tool_results
            .iter()
            .map(|result| result.tool.clone())
            .collect::<Vec<_>>();
        let tool_context = serde_json::to_string_pretty(&tool_results)
            .map_err(|error| format!("Contexte métier invalide : {error}"))?;

        let mut messages = vec![OllamaMessage {
            role: "system".to_string(),
            content: SYSTEM_PROMPT.to_string(),
        }];
        messages.push(OllamaMessage {
            role: "system".to_string(),
            content: format!(
                "Paramètres contrôlés par le backend : fenêtre d'analyse = {} jours ; outils utilisés au tour précédent = {}.",
                plan.window_days,
                if memory.last_tools.is_empty() { "aucun".to_string() } else { memory.last_tools.join(", ") }
            ),
        });
        for turn in history.iter().rev().take(config.history_messages).rev() {
            messages.push(OllamaMessage {
                role: turn.role.clone(),
                content: truncate(&turn.content, 3000),
            });
        }
        messages.push(OllamaMessage {
            role: "user".to_string(),
            content: build_user_prompt(message, &tool_context),
        });

        // Modèle principal d'abord ; en cas d'échec (non installé, en panne,
        // délai dépassé...), un seul repli sur le modèle secondaire s'il est
        // configuré. Jamais plus d'un repli : au delà, ce n'est plus une
        // bascule technique mais une génération incertaine.
        let fallback = config.fallback_model.trim();
        let (answer, model_used) = match self.ollama.chat(&config, &config.model, &messages).await {
            Ok(answer) => (answer, config.model.clone()),
            Err(primary_error) => {
                if fallback.is_empty() || fallback == config.model {
                    return Ok(AssistantReply {
                        conversation_id: conversation_id.to_string(),
                        status: "unavailable".to_string(),
                        content: format!(
                            "L'assistant local ne peut pas répondre pour le moment. {primary_error} Les autres fonctions de VIGIE-Coop restent disponibles."
                        ),
                        used_tools,
                        period_days: plan.window_days,
                        model: config.model,
                    });
                }
                match self.ollama.chat(&config, fallback, &messages).await {
                    Ok(answer) => (answer, fallback.to_string()),
                    Err(fallback_error) => {
                        return Ok(AssistantReply {
                            conversation_id: conversation_id.to_string(),
                            status: "unavailable".to_string(),
                            content: format!(
                                "L'assistant local ne peut pas répondre pour le moment (modèle principal : {primary_error} ; modèle de repli : {fallback_error}). Les autres fonctions de VIGIE-Coop restent disponibles."
                            ),
                            used_tools,
                            period_days: plan.window_days,
                            model: config.model,
                        })
                    }
                }
            }
        };

        {
            let mut conversations = self
                .conversations
                .lock()
                .map_err(|_| "Conversations IA indisponibles".to_string())?;
            let conversation = conversations
                .get_mut(conversation_id)
                .ok_or_else(|| "Conversation fermée pendant la génération".to_string())?;
            conversation.history.push_back(ConversationTurn {
                role: "user".to_string(),
                content: message.to_string(),
            });
            conversation.history.push_back(ConversationTurn {
                role: "assistant".to_string(),
                content: answer.clone(),
            });
            while conversation.history.len() > config.history_messages {
                conversation.history.pop_front();
            }
            conversation.tool_memory = ToolMemory {
                last_tools: used_tools.clone(),
                window_days: Some(plan.window_days),
            };
        }

        Ok(AssistantReply {
            conversation_id: conversation_id.to_string(),
            status: if model_used == config.model { "ready" } else { "ready_on_fallback" }.to_string(),
            content: answer,
            used_tools,
            period_days: plan.window_days,
            model: model_used,
        })
    }
}

fn load_config(path: &Path) -> Result<AssistantConfig, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|error| format!("Lecture de la configuration IA impossible : {error}"))?;
    serde_yaml::from_str(&raw).map_err(|error| format!("Configuration IA invalide : {error}"))
}

fn authorize(actor: &AssistantActor) -> Result<(), String> {
    if actor.role != "conformite" || actor.name.trim().is_empty() {
        return Err("L'assistant est réservé aux agents de conformité authentifiés".to_string());
    }
    Ok(())
}

fn model_matches(installed: &str, configured: &str) -> bool {
    installed == configured
        || installed.strip_suffix(":latest") == Some(configured)
        || configured.strip_suffix(":latest") == Some(installed)
}

fn unavailable_health(
    status: &str,
    model: &str,
    fallback_model: &str,
    endpoint: &str,
    message: String,
) -> AiHealth {
    AiHealth {
        status: status.to_string(),
        ollama_available: false,
        configured_model: model.to_string(),
        model_available: false,
        fallback_model: fallback_model.to_string(),
        fallback_model_available: false,
        local_only: true,
        endpoint: endpoint.to_string(),
        operational: false,
        message,
    }
}

fn degraded_reply(conversation_id: &str, model: &str, message: &str) -> AssistantReply {
    AssistantReply {
        conversation_id: conversation_id.to_string(),
        status: "disabled".to_string(),
        content: message.to_string(),
        used_tools: Vec::new(),
        period_days: 0,
        model: model.to_string(),
    }
}

fn truncate(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

pub use tools::CaseScope;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_compliance_roles() {
        let actor = AssistantActor {
            name: "Agent front".to_string(),
            role: "front".to_string(),
        };
        assert!(authorize(&actor).is_err());
    }

    #[test]
    fn accepts_compliance_role() {
        let actor = AssistantActor {
            name: "Agent conformité".to_string(),
            role: "conformite".to_string(),
        };
        assert!(authorize(&actor).is_ok());
    }

    #[test]
    fn le_modele_de_repli_survit_a_la_serialisation() {
        let config = AssistantConfig {
            enabled: true,
            ollama_url: "http://localhost:11434".to_string(),
            model: "gemma3:4b".to_string(),
            fallback_model: "llama3.2:3b".to_string(),
            timeout_seconds: 120,
            history_messages: 6,
            max_transactions_per_tool: 50,
            temperature: 0.1,
            num_predict: 700,
            keep_alive: "5m".to_string(),
        };
        let serialise = serde_yaml::to_string(&config).expect("sérialisable");
        let relu: AssistantConfig = serde_yaml::from_str(&serialise).expect("désérialisable");
        assert_eq!(relu.fallback_model, "llama3.2:3b");
    }

    #[test]
    fn une_configuration_sans_champ_fallback_reste_lisible() {
        // Compatibilité ascendante : un fichier assistant.yaml écrit avant
        // l'ajout du repli ne doit pas empêcher le démarrage de l'assistant.
        let sans_repli = "enabled: true\nollama_url: \"http://localhost:11434\"\nmodel: \"gemma3:4b\"\n\
                           timeout_seconds: 120\nhistory_messages: 6\nmax_transactions_per_tool: 50\n\
                           temperature: 0.1\nnum_predict: 700\nkeep_alive: \"5m\"\n";
        let config: AssistantConfig = serde_yaml::from_str(sans_repli).expect("désérialisable sans le champ");
        assert_eq!(config.fallback_model, "");
    }

    #[test]
    fn model_names_accept_latest_alias() {
        assert!(model_matches("gemma3:4b", "gemma3:4b"));
        assert!(model_matches("gemma3:latest", "gemma3"));
    }
}
