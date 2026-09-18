use super::AssistantConfig;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaMessage {
    pub role: String,
    pub content: String,
}

/// Un modèle GGUF de quelques giga-octets met souvent plus d'une minute à se
/// charger en mémoire au premier appel (mesuré : ~114 s pour gemma3:4b sur ce
/// poste). Sans préchargement, cette latence tombe sur le premier message de
/// l'agent et peut dépasser le timeout normal d'une conversation. Ce délai
/// est volontairement plus généreux que `timeout_seconds`, et ne sert qu'au
/// préchargement, jamais à une conversation réelle.
const WARM_UP_TIMEOUT_SECONDS: u64 = 240;

#[derive(Debug, Serialize)]
struct WarmUpRequest<'a> {
    model: &'a str,
    keep_alive: &'a str,
}

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [OllamaMessage],
    stream: bool,
    options: ChatOptions,
    keep_alive: &'a str,
}

#[derive(Debug, Serialize)]
struct ChatOptions {
    temperature: f32,
    num_predict: u32,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    message: OllamaMessage,
}

#[derive(Debug, Deserialize)]
struct TagsResponse {
    models: Vec<ModelInfo>,
}

#[derive(Debug, Deserialize)]
struct ModelInfo {
    name: String,
    #[serde(default)]
    model: String,
}

#[derive(Clone)]
pub struct OllamaClient {
    http: reqwest::Client,
}

impl OllamaClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    /// Force Ollama à charger `model` en mémoire sans rien générer, via
    /// `/api/generate` sans champ `prompt` (comportement documenté d'Ollama).
    /// Appelé en tâche de fond à l'ouverture de l'écran assistant : le temps
    /// que l'agent lise l'écran et formule sa question, le modèle est déjà
    /// chargé et `keep_alive` le maintient en mémoire pour les tours suivants.
    /// Best-effort : un échec ici ne doit jamais bloquer l'agent, seule la
    /// conversation réelle doit produire une erreur visible.
    pub async fn warm_up(&self, config: &AssistantConfig, model: &str) -> Result<(), String> {
        let base_url = validate_local_url(&config.ollama_url)?;
        let request = WarmUpRequest { model, keep_alive: &config.keep_alive };

        let response = self
            .http
            .post(endpoint(&base_url, "api/generate")?)
            .timeout(Duration::from_secs(WARM_UP_TIMEOUT_SECONDS))
            .json(&request)
            .send()
            .await
            .map_err(|error| format!("Impossible de joindre Ollama local pour le préchargement : {error}"))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!(
                "Ollama local a refusé le préchargement ({status}) : {}",
                truncate(&body, 300)
            ));
        }
        Ok(())
    }

    pub async fn list_models(&self, config: &AssistantConfig) -> Result<Vec<String>, String> {
        let base_url = validate_local_url(&config.ollama_url)?;
        let response = self
            .http
            .get(endpoint(&base_url, "api/tags")?)
            .timeout(Duration::from_secs(config.timeout_seconds.min(30)))
            .send()
            .await
            .map_err(|error| format!("Ollama local indisponible : {error}"))?;

        if !response.status().is_success() {
            return Err(format!(
                "Ollama local a répondu avec le statut {}",
                response.status()
            ));
        }

        let tags = response
            .json::<TagsResponse>()
            .await
            .map_err(|error| format!("Réponse Ollama invalide : {error}"))?;
        Ok(tags
            .models
            .into_iter()
            .flat_map(|item| [item.name, item.model])
            .filter(|name| !name.is_empty())
            .collect())
    }

    /// `model` est passé séparément de `config` : c'est ce qui permet au
    /// même appel de servir le modèle principal ou, en repli, le modèle
    /// secondaire — la configuration ne porte que ce qui leur est commun
    /// (timeout, température, keep-alive).
    pub async fn chat(
        &self,
        config: &AssistantConfig,
        model: &str,
        messages: &[OllamaMessage],
    ) -> Result<String, String> {
        let base_url = validate_local_url(&config.ollama_url)?;
        let request = ChatRequest {
            model,
            messages,
            stream: false,
            options: ChatOptions {
                temperature: config.temperature,
                num_predict: config.num_predict,
            },
            keep_alive: &config.keep_alive,
        };

        let response = self
            .http
            .post(endpoint(&base_url, "api/chat")?)
            .timeout(Duration::from_secs(config.timeout_seconds))
            .json(&request)
            .send()
            .await
            .map_err(|error| format!("Impossible de joindre Ollama local : {error}"))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!(
                "Ollama local a refusé la génération ({status}) : {}",
                truncate(&body, 300)
            ));
        }

        let answer = response
            .json::<ChatResponse>()
            .await
            .map_err(|error| format!("Réponse Ollama invalide : {error}"))?
            .message
            .content
            .trim()
            .to_string();

        if answer.is_empty() {
            return Err("Ollama local a retourné une réponse vide".to_string());
        }
        Ok(answer)
    }
}

pub fn validate_local_url(raw_url: &str) -> Result<Url, String> {
    let mut url = Url::parse(raw_url).map_err(|error| format!("URL Ollama invalide : {error}"))?;
    if url.scheme() != "http" {
        return Err("L'URL Ollama doit utiliser HTTP sur la machine locale".to_string());
    }

    let host = url
        .host_str()
        .ok_or_else(|| "L'URL Ollama ne contient aucun hôte".to_string())?;
    let normalized_host = host.trim_start_matches('[').trim_end_matches(']');
    let local = normalized_host.eq_ignore_ascii_case("localhost")
        || normalized_host
            .parse::<IpAddr>()
            .map(|ip| ip.is_loopback())
            .unwrap_or(false);
    if !local {
        return Err("Seule une adresse Ollama locale est autorisée".to_string());
    }

    url.set_path("/");
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}

fn endpoint(base_url: &Url, path: &str) -> Result<Url, String> {
    base_url
        .join(path)
        .map_err(|error| format!("URL Ollama invalide : {error}"))
}

fn truncate(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_ollama_urls_are_allowed() {
        assert!(validate_local_url("http://localhost:11434").is_ok());
        assert!(validate_local_url("http://127.0.0.1:11434").is_ok());
        assert!(validate_local_url("http://[::1]:11434").is_ok());
        assert!(validate_local_url("https://localhost:11434").is_err());
        assert!(validate_local_url("http://ollama.example.org").is_err());
    }
}
