use rescuemesh_domain::AppError;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AiProvider {
    Gemini,
    Groq,
    OpenRouter,
}

#[derive(Clone, Debug)]
pub struct AiGatewayConfig {
    pub gemini_api_key: Option<String>,
    pub groq_api_key: Option<String>,
    pub openrouter_api_key: Option<String>,
}

impl AiGatewayConfig {
    pub fn configured_providers(&self) -> Vec<AiProvider> {
        let mut out = Vec::new();
        if self.gemini_api_key.as_ref().is_some_and(|s| !s.is_empty()) {
            out.push(AiProvider::Gemini);
        }
        if self.groq_api_key.as_ref().is_some_and(|s| !s.is_empty()) {
            out.push(AiProvider::Groq);
        }
        if self
            .openrouter_api_key
            .as_ref()
            .is_some_and(|s| !s.is_empty())
        {
            out.push(AiProvider::OpenRouter);
        }
        out
    }
}

#[derive(Clone)]
pub struct AiGatewayClient {
    config: AiGatewayConfig,
    http: reqwest::Client,
}

impl AiGatewayClient {
    pub fn new(config: AiGatewayConfig, http: reqwest::Client) -> Self {
        Self { config, http }
    }

    pub fn providers(&self) -> Vec<AiProvider> {
        self.config.configured_providers()
    }

    pub async fn infer_with_failover(
        &self,
        prompt: &str,
    ) -> Result<(AiProvider, String), AppError> {
        let _ = (&self.http, prompt);
        let available = self.config.configured_providers();
        let primary = available.into_iter().next().ok_or_else(|| {
            AppError::DependencyUnavailable(
                "No AI provider API keys configured (GEMINI_API_KEY, GROQ_API_KEY, or OPENROUTER_API_KEY)."
                    .to_string(),
            )
        })?;
        Ok((
            primary,
            "AI gateway provider client initialized".to_string(),
        ))
    }
}
