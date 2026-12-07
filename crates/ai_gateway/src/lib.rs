use chrono::{DateTime, Duration, Utc};
use rescuemesh_domain::AppError;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum AiProvider {
    Gemini,
    Groq,
    OpenRouter,
}

impl AiProvider {
    pub fn as_str(&self) -> &'static str {
        match self {
            AiProvider::Gemini => "gemini",
            AiProvider::Groq => "groq",
            AiProvider::OpenRouter => "openrouter",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    Evidence,
    Preparedness,
    Coordination,
    Verification,
}

#[derive(Clone, Debug)]
pub struct AgentRouteRule {
    pub provider_order: Vec<AiProvider>,
    pub gemini_model: Option<String>,
    pub groq_model: Option<String>,
    pub openrouter_model: Option<String>,
}

#[derive(Clone)]
pub struct AiGatewayConfig {
    pub gemini_api_key: Option<String>,
    pub groq_api_key: Option<String>,
    pub openrouter_api_key: Option<String>,
    pub gemini_model: String,
    pub groq_model: String,
    pub openrouter_model: String,
    pub timeout_secs: u64,
    pub circuit_failure_threshold: u32,
    pub circuit_open_secs: i64,
    pub openrouter_referer: String,
    pub openrouter_title: String,
    pub agent_routes: HashMap<AgentKind, AgentRouteRule>,
}

impl std::fmt::Debug for AiGatewayConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiGatewayConfig")
            .field("gemini_configured", &self.gemini_api_key.is_some())
            .field("groq_configured", &self.groq_api_key.is_some())
            .field("openrouter_configured", &self.openrouter_api_key.is_some())
            .field("gemini_model", &self.gemini_model)
            .field("groq_model", &self.groq_model)
            .field("openrouter_model", &self.openrouter_model)
            .field("timeout_secs", &self.timeout_secs)
            .finish()
    }
}

impl Default for AiGatewayConfig {
    fn default() -> Self {
        Self {
            gemini_api_key: None,
            groq_api_key: None,
            openrouter_api_key: None,
            gemini_model: "gemini-3.5-flash-lite".to_string(),
            groq_model: "llama-3.3-70b-versatile".to_string(),
            openrouter_model: "meta-llama/llama-3.3-70b-instruct".to_string(),
            timeout_secs: 15,
            circuit_failure_threshold: 3,
            circuit_open_secs: 60,
            openrouter_referer: "https://rescuemesh.local".to_string(),
            openrouter_title: "RescueMesh AI".to_string(),
            agent_routes: default_agent_routes(),
        }
    }
}

fn default_agent_routes() -> HashMap<AgentKind, AgentRouteRule> {
    let mut m = HashMap::new();
    m.insert(
        AgentKind::Evidence,
        AgentRouteRule {
            provider_order: vec![AiProvider::Gemini, AiProvider::Groq, AiProvider::OpenRouter],
            gemini_model: None,
            groq_model: None,
            openrouter_model: None,
        },
    );
    m.insert(
        AgentKind::Preparedness,
        AgentRouteRule {
            provider_order: vec![AiProvider::Groq, AiProvider::Gemini, AiProvider::OpenRouter],
            gemini_model: None,
            groq_model: None,
            openrouter_model: None,
        },
    );
    m.insert(
        AgentKind::Coordination,
        AgentRouteRule {
            provider_order: vec![AiProvider::Gemini, AiProvider::OpenRouter, AiProvider::Groq],
            gemini_model: None,
            groq_model: None,
            openrouter_model: None,
        },
    );
    m.insert(
        AgentKind::Verification,
        AgentRouteRule {
            provider_order: vec![AiProvider::OpenRouter, AiProvider::Gemini, AiProvider::Groq],
            gemini_model: None,
            groq_model: None,
            openrouter_model: None,
        },
    );
    m
}

impl AiGatewayConfig {
    pub fn from_env() -> Self {
        let mut cfg = Self {
            gemini_api_key: non_empty("GEMINI_API_KEY"),
            groq_api_key: non_empty("GROQ_API_KEY"),
            openrouter_api_key: non_empty("OPENROUTER_API_KEY"),
            ..Self::default()
        };
        if let Some(m) = non_empty("GEMINI_MODEL") {
            cfg.gemini_model = m;
        }
        if let Some(m) = non_empty("GROQ_MODEL") {
            cfg.groq_model = m;
        }
        if let Some(m) = non_empty("OPENROUTER_MODEL") {
            cfg.openrouter_model = m;
        }
        if let Some(t) = std::env::var("AI_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        {
            cfg.timeout_secs = t.clamp(3, 60);
        }
        cfg
    }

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

    pub fn route_for(&self, agent: AgentKind) -> Vec<(AiProvider, String)> {
        let rule = self.agent_routes.get(&agent);
        let order = rule
            .map(|r| r.provider_order.clone())
            .unwrap_or_else(|| vec![AiProvider::Gemini, AiProvider::Groq, AiProvider::OpenRouter]);

        order
            .into_iter()
            .filter_map(|p| {
                let key_ok = match p {
                    AiProvider::Gemini => {
                        self.gemini_api_key.as_ref().is_some_and(|s| !s.is_empty())
                    }
                    AiProvider::Groq => self.groq_api_key.as_ref().is_some_and(|s| !s.is_empty()),
                    AiProvider::OpenRouter => self
                        .openrouter_api_key
                        .as_ref()
                        .is_some_and(|s| !s.is_empty()),
                };
                if !key_ok {
                    return None;
                }
                let model = match p {
                    AiProvider::Gemini => rule
                        .and_then(|r| r.gemini_model.clone())
                        .unwrap_or_else(|| self.gemini_model.clone()),
                    AiProvider::Groq => rule
                        .and_then(|r| r.groq_model.clone())
                        .unwrap_or_else(|| self.groq_model.clone()),
                    AiProvider::OpenRouter => rule
                        .and_then(|r| r.openrouter_model.clone())
                        .unwrap_or_else(|| self.openrouter_model.clone()),
                };
                Some((p, model))
            })
            .collect()
    }
}

fn non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[derive(Clone, Debug, Default)]
struct CircuitState {
    consecutive_failures: u32,
    open_until: Option<DateTime<Utc>>,
    rate_limited_until: Option<DateTime<Utc>>,
    total_calls: u64,
    total_failures: u64,
    total_rate_limits: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProviderHealthMetric {
    pub provider: String,
    pub circuit_open: bool,
    pub consecutive_failures: u32,
    pub total_calls: u64,
    pub total_failures: u64,
    pub total_rate_limits: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AiInvocationLog {
    pub provider: String,
    pub model_name: String,
    pub latency_ms: i64,
    pub retry_count: i32,
    pub prompt_tokens: i32,
    pub completion_tokens: i32,
    pub status: String,
    pub error_message: Option<String>,
}

#[derive(Clone, Debug)]
pub struct StructuredInferenceResult<T> {
    pub value: T,
    pub provider: String,
    pub model: String,
    pub logs: Vec<AiInvocationLog>,
}

#[derive(Clone)]
pub struct AiGatewayClient {
    config: AiGatewayConfig,
    http: reqwest::Client,
    circuits: Arc<Mutex<HashMap<AiProvider, CircuitState>>>,
}

impl AiGatewayClient {
    pub fn new(config: AiGatewayConfig, http: reqwest::Client) -> Self {
        Self {
            config,
            http,
            circuits: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn providers(&self) -> Vec<AiProvider> {
        self.config.configured_providers()
    }

    pub async fn metrics_snapshot(&self) -> Vec<ProviderHealthMetric> {
        let now = Utc::now();
        let guard = self.circuits.lock().await;
        [AiProvider::Gemini, AiProvider::Groq, AiProvider::OpenRouter]
            .into_iter()
            .map(|p| {
                let st = guard.get(&p).cloned().unwrap_or_default();
                let open = st.open_until.is_some_and(|u| u > now)
                    || st.rate_limited_until.is_some_and(|u| u > now);
                ProviderHealthMetric {
                    provider: p.as_str().to_string(),
                    circuit_open: open,
                    consecutive_failures: st.consecutive_failures,
                    total_calls: st.total_calls,
                    total_failures: st.total_failures,
                    total_rate_limits: st.total_rate_limits,
                }
            })
            .collect()
    }

    async fn is_blocked(&self, provider: AiProvider, now: DateTime<Utc>) -> bool {
        let guard = self.circuits.lock().await;
        if let Some(st) = guard.get(&provider) {
            if st.open_until.is_some_and(|u| u > now)
                || st.rate_limited_until.is_some_and(|u| u > now)
            {
                return true;
            }
        }
        false
    }

    async fn record_success(&self, provider: AiProvider) {
        let mut guard = self.circuits.lock().await;
        let st = guard.entry(provider).or_default();
        st.total_calls += 1;
        st.consecutive_failures = 0;
        st.open_until = None;
    }

    async fn record_failure(
        &self,
        provider: AiProvider,
        rate_limit_secs: Option<i64>,
        now: DateTime<Utc>,
    ) {
        let mut guard = self.circuits.lock().await;
        let st = guard.entry(provider).or_default();
        st.total_calls += 1;
        st.total_failures += 1;
        st.consecutive_failures += 1;
        if let Some(secs) = rate_limit_secs {
            st.total_rate_limits += 1;
            st.rate_limited_until = Some(now + Duration::seconds(secs.max(5)));
        }
        if st.consecutive_failures >= self.config.circuit_failure_threshold {
            st.open_until = Some(now + Duration::seconds(self.config.circuit_open_secs));
        }
    }

    pub async fn infer_structured<T: DeserializeOwned>(
        &self,
        agent: AgentKind,
        schema_name: &str,
        json_schema: &serde_json::Value,
        system_prompt: &str,
        user_payload: &str,
    ) -> Result<StructuredInferenceResult<T>, (AppError, Vec<AiInvocationLog>)> {
        let route = self.config.route_for(agent);
        if route.is_empty() {
            return Err((
                AppError::DependencyUnavailable(
                    "No AI provider keys configured (GEMINI_API_KEY, GROQ_API_KEY, or OPENROUTER_API_KEY)".to_string(),
                ),
                Vec::new(),
            ));
        }

        let sanitized_user = minimize_sensitive_prompt_data(user_payload);
        let mut logs = Vec::new();
        let mut last_err = "All configured AI providers failed".to_string();

        for (idx, (provider, model)) in route.into_iter().enumerate() {
            let now = Utc::now();
            if self.is_blocked(provider, now).await {
                logs.push(AiInvocationLog {
                    provider: provider.as_str().to_string(),
                    model_name: model,
                    latency_ms: 0,
                    retry_count: idx as i32,
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    status: "circuit_open".to_string(),
                    error_message: Some(
                        "Skipped due to open circuit breaker or rate limit".to_string(),
                    ),
                });
                continue;
            }

            let t0 = Instant::now();
            let raw_res = match provider {
                AiProvider::Gemini => {
                    self.call_gemini(&model, json_schema, system_prompt, &sanitized_user)
                        .await
                }
                AiProvider::Groq => {
                    self.call_openai_compat(
                        "https://api.groq.com/openai/v1/chat/completions",
                        self.config.groq_api_key.as_deref().unwrap_or_default(),
                        None,
                        &model,
                        schema_name,
                        json_schema,
                        system_prompt,
                        &sanitized_user,
                    )
                    .await
                }
                AiProvider::OpenRouter => {
                    self.call_openai_compat(
                        "https://openrouter.ai/api/v1/chat/completions",
                        self.config
                            .openrouter_api_key
                            .as_deref()
                            .unwrap_or_default(),
                        Some((
                            &self.config.openrouter_referer,
                            &self.config.openrouter_title,
                        )),
                        &model,
                        schema_name,
                        json_schema,
                        system_prompt,
                        &sanitized_user,
                    )
                    .await
                }
            };
            let latency_ms = t0.elapsed().as_millis() as i64;

            match raw_res {
                Ok((text, pt, ct)) => {
                    let json_val: Result<serde_json::Value, _> = serde_json::from_str(&text);
                    match json_val {
                        Ok(val) => {
                            if let Err(schema_err) = validate_json_against_schema(&val, json_schema)
                            {
                                self.record_failure(provider, None, Utc::now()).await;
                                last_err =
                                    format!("{} schema mismatch: {schema_err}", provider.as_str());
                                logs.push(AiInvocationLog {
                                    provider: provider.as_str().to_string(),
                                    model_name: model,
                                    latency_ms,
                                    retry_count: idx as i32,
                                    prompt_tokens: pt,
                                    completion_tokens: ct,
                                    status: "schema_invalid".to_string(),
                                    error_message: Some(last_err.clone()),
                                });
                                continue;
                            }

                            match serde_json::from_value::<T>(val) {
                                Ok(typed) => {
                                    self.record_success(provider).await;
                                    logs.push(AiInvocationLog {
                                        provider: provider.as_str().to_string(),
                                        model_name: model.clone(),
                                        latency_ms,
                                        retry_count: idx as i32,
                                        prompt_tokens: pt,
                                        completion_tokens: ct,
                                        status: "success".to_string(),
                                        error_message: None,
                                    });
                                    return Ok(StructuredInferenceResult {
                                        value: typed,
                                        provider: provider.as_str().to_string(),
                                        model,
                                        logs,
                                    });
                                }
                                Err(e) => {
                                    self.record_failure(provider, None, Utc::now()).await;
                                    last_err =
                                        format!("{} deserialization error: {e}", provider.as_str());
                                    logs.push(AiInvocationLog {
                                        provider: provider.as_str().to_string(),
                                        model_name: model,
                                        latency_ms,
                                        retry_count: idx as i32,
                                        prompt_tokens: pt,
                                        completion_tokens: ct,
                                        status: "decode_error".to_string(),
                                        error_message: Some(last_err.clone()),
                                    });
                                }
                            }
                        }
                        Err(e) => {
                            self.record_failure(provider, None, Utc::now()).await;
                            last_err = format!("{} returned non-JSON: {e}", provider.as_str());
                            logs.push(AiInvocationLog {
                                provider: provider.as_str().to_string(),
                                model_name: model,
                                latency_ms,
                                retry_count: idx as i32,
                                prompt_tokens: pt,
                                completion_tokens: ct,
                                status: "invalid_json".to_string(),
                                error_message: Some(last_err.clone()),
                            });
                        }
                    }
                }
                Err((rate_secs, err_msg)) => {
                    self.record_failure(provider, rate_secs, Utc::now()).await;
                    last_err = err_msg.clone();
                    logs.push(AiInvocationLog {
                        provider: provider.as_str().to_string(),
                        model_name: model,
                        latency_ms,
                        retry_count: idx as i32,
                        prompt_tokens: 0,
                        completion_tokens: 0,
                        status: if rate_secs.is_some() {
                            "rate_limited".to_string()
                        } else {
                            "error".to_string()
                        },
                        error_message: Some(err_msg),
                    });
                }
            }
        }

        Err((AppError::DependencyUnavailable(last_err), logs))
    }

    async fn call_gemini(
        &self,
        model: &str,
        schema: &serde_json::Value,
        system_prompt: &str,
        user_payload: &str,
    ) -> Result<(String, i32, i32), (Option<i64>, String)> {
        let key = self.config.gemini_api_key.as_deref().unwrap_or_default();
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
        );
        let body = serde_json::json!({
            "system_instruction": { "parts": [{ "text": system_prompt }] },
            "contents": [{ "role": "user", "parts": [{ "text": user_payload }] }],
            "generationConfig": {
                "temperature": 0.1,
                "responseMimeType": "application/json",
                "responseJsonSchema": schema
            }
        });

        let resp = self
            .http
            .post(&url)
            .header("x-goog-api-key", key)
            .json(&body)
            .timeout(std::time::Duration::from_secs(self.config.timeout_secs))
            .send()
            .await
            .map_err(|e| (None, format!("Gemini request failed: {e}")))?;

        let status = resp.status();
        let retry_after = parse_retry_after(resp.headers());
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err((
                Some(retry_after.unwrap_or(60)),
                "Gemini HTTP 429 rate limited".to_string(),
            ));
        }
        if !status.is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err((
                None,
                format!("Gemini HTTP {status}: {}", truncate(&txt, 240)),
            ));
        }

        let json: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| (None, format!("Gemini decode failed: {e}")))?;

        let text = json
            .get("candidates")
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(|p| p.as_array())
            .and_then(|arr| arr.first())
            .and_then(|p| p.get("text"))
            .and_then(|t| t.as_str())
            .map(ToString::to_string)
            .ok_or_else(|| (None, "Gemini response missing text candidate".to_string()))?;

        let pt = json
            .get("usageMetadata")
            .and_then(|u| u.get("promptTokenCount"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i32;
        let ct = json
            .get("usageMetadata")
            .and_then(|u| u.get("candidatesTokenCount"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i32;

        Ok((text, pt, ct))
    }

    #[allow(clippy::too_many_arguments)]
    async fn call_openai_compat(
        &self,
        url: &str,
        bearer_key: &str,
        openrouter_headers: Option<(&str, &str)>,
        model: &str,
        schema_name: &str,
        schema: &serde_json::Value,
        system_prompt: &str,
        user_payload: &str,
    ) -> Result<(String, i32, i32), (Option<i64>, String)> {
        let body = serde_json::json!({
            "model": model,
            "temperature": 0.1,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_payload }
            ],
            "response_format": {
                "type": "json_schema",
                "json_schema": {
                    "name": schema_name,
                    "strict": true,
                    "schema": schema
                }
            }
        });

        let mut req = self
            .http
            .post(url)
            .bearer_auth(bearer_key)
            .json(&body)
            .timeout(std::time::Duration::from_secs(self.config.timeout_secs));
        if let Some((referer, title)) = openrouter_headers {
            req = req.header("HTTP-Referer", referer).header("X-Title", title);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| (None, format!("Provider {model} transport failed: {e}")))?;

        let status = resp.status();
        let retry_after = parse_retry_after(resp.headers());
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err((
                Some(retry_after.unwrap_or(60)),
                format!("HTTP 429 rate limited on {model}"),
            ));
        }
        if !status.is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err((
                None,
                format!("HTTP {status} on {model}: {}", truncate(&txt, 240)),
            ));
        }

        let json: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| (None, format!("Response decode error on {model}: {e}")))?;

        let text = json
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|t| t.as_str())
            .map(ToString::to_string)
            .ok_or_else(|| {
                (
                    None,
                    format!("Response missing choices[0].message.content from {model}"),
                )
            })?;

        let pt = json
            .get("usage")
            .and_then(|u| u.get("prompt_tokens"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i32;
        let ct = json
            .get("usage")
            .and_then(|u| u.get("completion_tokens"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i32;

        Ok((text, pt, ct))
    }

    pub async fn infer_with_failover(
        &self,
        prompt: &str,
    ) -> Result<(AiProvider, String), AppError> {
        let _ = prompt;
        let available = self.config.configured_providers();
        let primary = available.into_iter().next().ok_or_else(|| {
            AppError::DependencyUnavailable(
                "No AI provider API keys configured (GEMINI_API_KEY, GROQ_API_KEY, or OPENROUTER_API_KEY)."
                    .to_string(),
            )
        })?;
        Ok((primary, "AI gateway provider client ready".to_string()))
    }
}

fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<i64> {
    headers
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<i64>().ok())
}

fn truncate(s: &str, max: usize) -> &str {
    if s.len() <= max {
        s
    } else {
        &s[..max]
    }
}

/// Validates JSON output against a strict object JSON schema before typed deserialization.
pub fn validate_json_against_schema(
    value: &serde_json::Value,
    schema: &serde_json::Value,
) -> Result<(), String> {
    let expected_type = schema
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("object");
    match expected_type {
        "object" => {
            let obj = value
                .as_object()
                .ok_or_else(|| "Expected JSON object".to_string())?;
            if let Some(reqs) = schema.get("required").and_then(|v| v.as_array()) {
                for r in reqs {
                    if let Some(key) = r.as_str() {
                        if !obj.contains_key(key) {
                            return Err(format!("Missing required key '{key}'"));
                        }
                    }
                }
            }
            if let Some(props) = schema.get("properties").and_then(|v| v.as_object()) {
                for (k, prop_schema) in props {
                    if let Some(val) = obj.get(k) {
                        if let Some(ptype) = prop_schema.get("type").and_then(|v| v.as_str()) {
                            let ok = match ptype {
                                "string" => val.is_string(),
                                "number" => val.is_number(),
                                "integer" => val.is_i64() || val.is_u64(),
                                "boolean" => val.is_boolean(),
                                "array" => val.is_array(),
                                "object" => val.is_object(),
                                _ => true,
                            };
                            if !ok {
                                return Err(format!("Property '{k}' expected type '{ptype}'"));
                            }
                        }
                    }
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Minimises PII before prompts leave the backend boundary to external AI providers.
pub fn minimize_sensitive_prompt_data(input: &str) -> String {
    let mut tokens: Vec<String> = Vec::new();
    for raw in input.split_whitespace() {
        if raw.contains('@') && raw.contains('.') {
            tokens.push("[REDACTED_EMAIL]".to_string());
        } else {
            let digit_count = raw.chars().filter(|c| c.is_ascii_digit()).count();
            if digit_count >= 7 && !raw.contains('-') && !raw.contains('T') {
                tokens.push("[REDACTED_PHONE]".to_string());
            } else {
                tokens.push(raw.to_string());
            }
        }
    }
    tokens.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_validation_enforces_required_fields_and_types() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "severity": { "type": "string" },
                "confidence_pct": { "type": "number" },
                "requires_human_approval": { "type": "boolean" }
            },
            "required": ["severity", "confidence_pct", "requires_human_approval"],
            "additionalProperties": false
        });

        let valid = serde_json::json!({
            "severity": "Critical",
            "confidence_pct": 91.5,
            "requires_human_approval": true
        });
        assert!(validate_json_against_schema(&valid, &schema).is_ok());

        let missing = serde_json::json!({ "severity": "Critical" });
        assert!(validate_json_against_schema(&missing, &schema).is_err());

        let wrong_type = serde_json::json!({
            "severity": "Critical",
            "confidence_pct": "high",
            "requires_human_approval": true
        });
        assert!(validate_json_against_schema(&wrong_type, &schema).is_err());
    }

    #[test]
    fn prompt_minimization_strips_emails_and_phones() {
        let cleaned = minimize_sensitive_prompt_data(
            "Resident jane.doe@example.com phone +14155551234 at Sector 7 observed at 2026-12-07T15:00:00Z",
        );
        assert!(!cleaned.contains("jane.doe@example.com"));
        assert!(!cleaned.contains("14155551234"));
        assert!(cleaned.contains("[REDACTED_EMAIL]"));
        assert!(cleaned.contains("[REDACTED_PHONE]"));
        assert!(cleaned.contains("2026-12-07T15:00:00Z"));
    }

    #[tokio::test]
    async fn circuit_breaker_opens_after_threshold_failures() {
        let cfg = AiGatewayConfig {
            circuit_failure_threshold: 2,
            circuit_open_secs: 60,
            ..Default::default()
        };
        let gw = AiGatewayClient::new(cfg, reqwest::Client::new());
        let now = Utc::now();
        assert!(!gw.is_blocked(AiProvider::Gemini, now).await);
        gw.record_failure(AiProvider::Gemini, None, now).await;
        assert!(!gw.is_blocked(AiProvider::Gemini, now).await);
        gw.record_failure(AiProvider::Gemini, Some(30), now).await;
        assert!(gw.is_blocked(AiProvider::Gemini, now).await);
    }
}
