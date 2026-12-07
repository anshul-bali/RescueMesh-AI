use crate::config::ApiConfig;
use rescuemesh_ai_gateway::AiGatewayClient;
use rescuemesh_database::OracleRepository;
use rescuemesh_identity::IdentityService;
use rescuemesh_orchestration::AgentOrchestrator;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub config: ApiConfig,
    pub repo: OracleRepository,
    pub identity: IdentityService,
    pub orchestrator: Arc<AgentOrchestrator>,
    pub http: reqwest::Client,
}

impl AppState {
    pub fn new(config: ApiConfig) -> Self {
        let repo = OracleRepository::new(config.oracle.clone());
        let identity = IdentityService::new(repo.clone(), config.security.clone());
        let http = reqwest::Client::new();
        let gateway = AiGatewayClient::new(config.ai_gateway.clone(), http.clone());
        let orchestrator = Arc::new(AgentOrchestrator::new(gateway));

        Self {
            config,
            repo,
            identity,
            orchestrator,
            http,
        }
    }
}
