use crate::config::ApiConfig;
use crate::demo::DemoService;
use rescuemesh_ai_gateway::{AiGatewayClient, AiGatewayConfig};
use rescuemesh_cryptography::EnvelopeKeyManager;
use rescuemesh_database::{
    DemoSandboxRepository, OracleRepository, RescueMeshRepository,
};
use rescuemesh_identity::IdentityService;
use rescuemesh_orchestration::{AgentOrchestrator, IngestionService};
use rescuemesh_weather::ConnectorRuntimeConfig;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub config: ApiConfig,
    pub repo: Arc<dyn RescueMeshRepository>,
    pub demo_repo: Arc<dyn RescueMeshRepository>,
    pub identity: IdentityService,
    pub demo_identity: IdentityService,
    pub orchestrator: Arc<AgentOrchestrator>,
    pub demo_orchestrator: Arc<AgentOrchestrator>,
    pub ingestion: Arc<IngestionService>,
    pub demo_service: Arc<DemoService>,
    pub http: reqwest::Client,
}

fn demo_deterministic_gateway_config(base: &AiGatewayConfig, allow_live: bool) -> AiGatewayConfig {
    let mut cfg = base.clone();
    if !allow_live {
        // Decision #8: Default public demo to deterministic AI output cleanly without paid LLM calls
        cfg.gemini_api_key = None;
        cfg.groq_api_key = None;
        cfg.openrouter_api_key = None;
    }
    cfg
}

fn ephemeral_demo_crypto() -> Option<EnvelopeKeyManager> {
    let mut keys = HashMap::new();
    keys.insert("v1".to_string(), [0xDE_u8; 32]);
    EnvelopeKeyManager::from_key_map("v1".to_string(), keys).ok()
}

impl AppState {
    pub fn new(config: ApiConfig) -> Self {
        let repo: Arc<dyn RescueMeshRepository> =
            Arc::new(OracleRepository::new(config.oracle.clone()));
        let dedicated_demo_oracle = config.demo_oracle.is_configured();
        let demo_repo: Arc<dyn RescueMeshRepository> = if dedicated_demo_oracle {
            Arc::new(OracleRepository::new(config.demo_oracle.clone()))
        } else {
            Arc::new(DemoSandboxRepository::new())
        };
        let crypto = EnvelopeKeyManager::from_env().unwrap_or(None);
        let expose_dev = config.app_env == "development";
        Self::with_repos(
            config,
            repo,
            demo_repo,
            dedicated_demo_oracle,
            crypto,
            expose_dev,
        )
    }

    pub fn with_repo(
        config: ApiConfig,
        repo: Arc<dyn RescueMeshRepository>,
        crypto: Option<EnvelopeKeyManager>,
        expose_dev_tokens: bool,
    ) -> Self {
        let demo_repo: Arc<dyn RescueMeshRepository> = Arc::new(DemoSandboxRepository::new());
        Self::with_repos(config, repo, demo_repo, false, crypto, expose_dev_tokens)
    }

    pub fn with_repos(
        config: ApiConfig,
        repo: Arc<dyn RescueMeshRepository>,
        demo_repo: Arc<dyn RescueMeshRepository>,
        dedicated_demo_oracle: bool,
        crypto: Option<EnvelopeKeyManager>,
        expose_dev_tokens: bool,
    ) -> Self {
        let identity = IdentityService::new(
            Arc::clone(&repo),
            config.security.clone(),
            crypto.clone(),
            expose_dev_tokens,
        );
        let demo_crypto = crypto.or_else(ephemeral_demo_crypto);
        let demo_identity = IdentityService::new(
            Arc::clone(&demo_repo),
            config.security.clone(),
            demo_crypto,
            false,
        );
        let http = reqwest::Client::new();
        let gateway = AiGatewayClient::new(config.ai_gateway.clone(), http.clone());
        let orchestrator = Arc::new(AgentOrchestrator::new(gateway));

        let demo_gw_cfg =
            demo_deterministic_gateway_config(&config.ai_gateway, config.demo.allow_live_ai);
        let demo_gateway = AiGatewayClient::new(demo_gw_cfg, http.clone());
        let demo_orchestrator = Arc::new(AgentOrchestrator::new(demo_gateway));

        let ingestion = Arc::new(IngestionService::with_default_connectors(
            http.clone(),
            ConnectorRuntimeConfig::default(),
        ));
        let demo_service = Arc::new(DemoService::new(
            &config,
            Arc::clone(&demo_repo),
            Arc::clone(&demo_orchestrator),
            dedicated_demo_oracle,
        ));

        Self {
            config,
            repo,
            demo_repo,
            identity,
            demo_identity,
            orchestrator,
            demo_orchestrator,
            ingestion,
            demo_service,
            http,
        }
    }

    pub fn repo_for(
        &self,
        is_demo: bool,
        user: &rescuemesh_domain::PublicUser,
    ) -> Result<&Arc<dyn RescueMeshRepository>, rescuemesh_domain::AppError> {
        let org = user.organisation_id.as_deref().unwrap_or("");
        if is_demo {
            if !user.role.is_demo() || !org.starts_with("demo-") {
                return Err(rescuemesh_domain::AppError::Forbidden(
                    "Demo session attempted access outside isolated demo sandbox".to_string(),
                ));
            }
            Ok(&self.demo_repo)
        } else {
            if user.role.is_demo() || org.starts_with("demo-") {
                return Err(rescuemesh_domain::AppError::Forbidden(
                    "Demo identities are prohibited from production repositories".to_string(),
                ));
            }
            Ok(&self.repo)
        }
    }

    pub fn identity_for(
        &self,
        is_demo: bool,
        user: &rescuemesh_domain::PublicUser,
    ) -> Result<&IdentityService, rescuemesh_domain::AppError> {
        let _ = self.repo_for(is_demo, user)?;
        if is_demo {
            Ok(&self.demo_identity)
        } else {
            Ok(&self.identity)
        }
    }

    pub fn orchestrator_for(
        &self,
        is_demo: bool,
        user: &rescuemesh_domain::PublicUser,
    ) -> Result<&Arc<AgentOrchestrator>, rescuemesh_domain::AppError> {
        let _ = self.repo_for(is_demo, user)?;
        if is_demo {
            Ok(&self.demo_orchestrator)
        } else {
            Ok(&self.orchestrator)
        }
    }
}
