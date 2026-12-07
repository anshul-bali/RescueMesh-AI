use rescuemesh_ai_gateway::AiGatewayConfig;
use rescuemesh_database::OracleConfig;
use rescuemesh_security::SecurityConfig;
use std::env;

#[derive(Clone, Debug)]
pub struct ApiConfig {
    pub app_env: String,
    pub host: String,
    pub port: u16,
    pub allowed_origins: Vec<String>,
    pub oracle: OracleConfig,
    pub security: SecurityConfig,
    pub ai_gateway: AiGatewayConfig,
}

impl ApiConfig {
    pub fn from_env() -> Self {
        let app_env = env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());
        let host = env::var("API_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = env::var("API_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8080);

        let allowed_origins = env::var("ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173".to_string())
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let oracle = OracleConfig {
            user: non_empty("ORACLE_USER"),
            password: non_empty("ORACLE_PASSWORD"),
            connect_string: non_empty("ORACLE_CONNECT_STRING"),
            schema: non_empty("ORACLE_SCHEMA"),
            tns_admin: non_empty("TNS_ADMIN"),
            pool_max: env::var("ORACLE_POOL_MAX")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(4),
        };

        let cookie_secure = env::var("COOKIE_SECURE")
            .map(|v| v == "true" || v == "1")
            .unwrap_or_else(|_| app_env != "development");

        let security = SecurityConfig {
            session_ttl_hours: env::var("SESSION_TTL_HOURS")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(24),
            cookie_secure,
            max_failed_logins: env::var("MAX_FAILED_LOGINS")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(5),
            lockout_minutes: env::var("LOCKOUT_MINUTES")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(15),
            turnstile_secret_key: non_empty("TURNSTILE_SECRET_KEY"),
        };

        let ai_gateway = AiGatewayConfig {
            gemini_api_key: non_empty("GEMINI_API_KEY"),
            groq_api_key: non_empty("GROQ_API_KEY"),
            openrouter_api_key: non_empty("OPENROUTER_API_KEY"),
        };

        Self {
            app_env,
            host,
            port,
            allowed_origins,
            oracle,
            security,
            ai_gateway,
        }
    }
}

fn non_empty(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
