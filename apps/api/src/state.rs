use crate::config::ApiConfig;
use rescuemesh_ai_gateway::AiGatewayClient;
use rescuemesh_cryptography::EnvelopeKeyManager;
use rescuemesh_database::{OracleRepository, RescueMeshRepository};
use rescuemesh_identity::IdentityService;
use rescuemesh_orchestration::{AgentOrchestrator, IngestionService};
use rescuemesh_weather::ConnectorRuntimeConfig;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub config: ApiConfig,
    pub repo: Arc<dyn RescueMeshRepository>,
    pub identity: IdentityService,
    pub orchestrator: Arc<AgentOrchestrator>,
    pub ingestion: Arc<IngestionService>,
    pub http: reqwest::Client,
}

impl AppState {
    pub fn new(config: ApiConfig) -> Self {
        let repo: Arc<dyn RescueMeshRepository> =
            Arc::new(OracleRepository::new(config.oracle.clone()));
        let crypto = EnvelopeKeyManager::from_env().unwrap_or(None);
        let expose_dev = config.app_env == "development";
        Self::with_repo(config, repo, crypto, expose_dev)
    }

    pub fn with_repo(
        config: ApiConfig,
        repo: Arc<dyn RescueMeshRepository>,
        crypto: Option<EnvelopeKeyManager>,
        expose_dev_tokens: bool,
    ) -> Self {
        let identity = IdentityService::new(
            Arc::clone(&repo),
            config.security.clone(),
            crypto,
            expose_dev_tokens,
        );
        let http = reqwest::Client::new();
        let gateway = AiGatewayClient::new(config.ai_gateway.clone(), http.clone());
        let orchestrator = Arc::new(AgentOrchestrator::new(gateway));
        let ingestion = Arc::new(IngestionService::with_default_connectors(
            http.clone(),
            ConnectorRuntimeConfig::default(),
        ));

        Self {
            config,
            repo,
            identity,
            orchestrator,
            ingestion,
            http,
        }
    }
}
