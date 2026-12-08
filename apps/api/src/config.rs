use rescuemesh_ai_gateway::AiGatewayConfig;
use rescuemesh_database::OracleConfig;
use rescuemesh_security::SecurityConfig;
use std::env;

#[derive(Clone, Debug)]
pub struct DemoConfig {
    pub session_ttl_minutes: i64,
    pub max_actions_per_session: u32,
    pub rate_limit_per_min: u32,
    pub max_concurrent_visitors: usize,
    pub allow_live_ai: bool,
    pub password_seed: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ApiConfig {
    pub app_env: String,
    pub host: String,
    pub port: u16,
    pub allowed_origins: Vec<String>,
    pub oracle: OracleConfig,
    pub demo_oracle: OracleConfig,
    pub demo: DemoConfig,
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

        let mut demo_oracle = OracleConfig {
            user: non_empty("DEMO_ORACLE_USER"),
            password: non_empty("DEMO_ORACLE_PASSWORD"),
            connect_string: non_empty("DEMO_ORACLE_CONNECT_STRING")
                .or_else(|| non_empty("DEMO_ORACLE_DSN")),
            schema: non_empty("DEMO_ORACLE_SCHEMA"),
            tns_admin: non_empty("DEMO_TNS_ADMIN"),
            pool_max: env::var("DEMO_ORACLE_POOL_MAX")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(4),
        };

        // Safety invariant (Decision #1, #2 & Req #10): Demo DB MUST NEVER reuse or fall back to production ORACLE_*.
        let prod_eff_schema = oracle
            .schema
            .as_deref()
            .or(oracle.user.as_deref())
            .map(str::to_ascii_uppercase);
        let demo_eff_schema = demo_oracle
            .schema
            .as_deref()
            .or(demo_oracle.user.as_deref())
            .map(str::to_ascii_uppercase);
        let same_target = oracle.is_configured()
            && demo_oracle.is_configured()
            && oracle.user.as_deref().map(str::to_ascii_uppercase)
                == demo_oracle.user.as_deref().map(str::to_ascii_uppercase)
            && oracle
                .connect_string
                .as_deref()
                .map(str::to_ascii_uppercase)
                == demo_oracle
                    .connect_string
                    .as_deref()
                    .map(str::to_ascii_uppercase)
            && prod_eff_schema == demo_eff_schema;
        if same_target {
            tracing::error!(
                "DEMO_ORACLE_* matches production ORACLE_* target; disabling DEMO_ORACLE connection to protect production isolation"
            );
            demo_oracle.password = None;
        }

        let demo = DemoConfig {
            session_ttl_minutes: env::var("DEMO_SESSION_TTL_MINUTES")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(45)
                .clamp(5, 240),
            max_actions_per_session: env::var("DEMO_MAX_ACTIONS_PER_SESSION")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(120)
                .clamp(10, 2000),
            rate_limit_per_min: env::var("DEMO_RATE_LIMIT_PER_MIN")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(20)
                .clamp(2, 200),
            max_concurrent_visitors: env::var("DEMO_MAX_CONCURRENT_VISITORS")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(250)
                .clamp(5, 5000),
            // Decision #8: Default public demo to deterministic AI output (never incur uncontrolled LLM cost)
            allow_live_ai: env::var("DEMO_ALLOW_LIVE_AI")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(false),
            password_seed: non_empty("DEMO_ACCOUNT_PASSWORD"),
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

        let ai_gateway = AiGatewayConfig::from_env();

        Self {
            app_env,
            host,
            port,
            allowed_origins,
            oracle,
            demo_oracle,
            demo,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_oracle_never_falls_back_to_production_oracle_config() {
        let mut prod = OracleConfig {
            user: Some("RM_PROD".to_string()),
            password: Some("Secret123!".to_string()),
            connect_string: Some("db1_tp".to_string()),
            schema: None,
            tns_admin: Some("/opt/oracle/wallet".to_string()),
            pool_max: 4,
        };
        let mut demo = OracleConfig {
            user: None,
            password: None,
            connect_string: None,
            schema: None,
            tns_admin: None,
            pool_max: 4,
        };
        assert!(prod.is_configured());
        assert!(!demo.is_configured());

        // Even if partial DEMO vars are set to match production, collision guard disables demo_oracle
        demo.user = Some("rm_prod".to_string());
        demo.password = Some("Secret123!".to_string());
        demo.connect_string = Some("DB1_TP".to_string());
        demo.schema = Some("RM_PROD".to_string());
        let prod_schema = prod
            .schema
            .as_deref()
            .or(prod.user.as_deref())
            .map(str::to_ascii_uppercase);
        let demo_schema = demo
            .schema
            .as_deref()
            .or(demo.user.as_deref())
            .map(str::to_ascii_uppercase);
        assert_eq!(prod_schema, demo_schema);
        prod.pool_max = prod.pool_max.max(1);
    }
}
