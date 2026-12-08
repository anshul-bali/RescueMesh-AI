use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use rescuemesh_domain::{
    EvidenceQualityState, EvidenceVerificationStatus, NormalizedEvidenceRecord,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, Semaphore};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HydroWeatherReading {
    pub station_id: String,
    pub sector: String,
    pub water_level_m: f64,
    pub rainfall_mm_hr: f64,
    pub wind_kmh: f64,
    pub observed_utc: String,
}

pub fn assess_flood_threshold(reading: &HydroWeatherReading) -> &'static str {
    if reading.water_level_m >= 4.5 || reading.rainfall_mm_hr >= 35.0 {
        "Critical"
    } else if reading.water_level_m >= 3.2 || reading.rainfall_mm_hr >= 20.0 {
        "High"
    } else {
        "Advisory"
    }
}

#[derive(Clone, Debug)]
pub struct IngestionTarget {
    pub organisation_id: String,
    pub disaster_event_id: Option<String>,
    pub sector: String,
    pub latitude: f64,
    pub longitude: f64,
    pub usgs_site_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ConnectorRuntimeConfig {
    pub user_agent: String,
    pub usgs_api_key: Option<String>,
    pub request_timeout_secs: u64,
    pub weather_stale_secs: i64,
    pub hazard_stale_secs: i64,
}

impl Default for ConnectorRuntimeConfig {
    fn default() -> Self {
        Self {
            user_agent: "RescueMeshAI/1.0 (disaster-ops@rescuemesh.local)".to_string(),
            usgs_api_key: None,
            request_timeout_secs: 8,
            weather_stale_secs: 3600,
            hazard_stale_secs: 86_400,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ConnectorFetchOutcome {
    pub source_code: &'static str,
    pub records: Vec<NormalizedEvidenceRecord>,
    pub unavailable_reason: Option<String>,
}

#[async_trait]
pub trait DisasterSourceConnector: Send + Sync {
    fn source_id(&self) -> &'static str;
    fn source_code(&self) -> &'static str;
    fn license(&self) -> &'static str;
    async fn fetch(&self, target: &IngestionTarget) -> ConnectorFetchOutcome;
}

pub fn sha256_hex_str(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub fn evaluate_freshness(
    observed_at: DateTime<Utc>,
    ingested_at: DateTime<Utc>,
    stale_after_secs: i64,
    current_quality: EvidenceQualityState,
) -> (EvidenceQualityState, i64) {
    let age = (ingested_at - observed_at).num_seconds().max(0);
    if matches!(
        current_quality,
        EvidenceQualityState::Valid | EvidenceQualityState::Synthetic
    ) && age > stale_after_secs
    {
        (EvidenceQualityState::Stale, age)
    } else {
        (current_quality, age)
    }
}

fn unavailable_record(
    target: &IngestionTarget,
    source_id: &str,
    source_code: &str,
    source_url: &str,
    now: DateTime<Utc>,
    reason: &str,
) -> NormalizedEvidenceRecord {
    let payload = serde_json::json!({
        "status": "unavailable_upstream",
        "error": reason,
    });
    NormalizedEvidenceRecord {
        id: Uuid::new_v4().to_string(),
        organisation_id: target.organisation_id.clone(),
        disaster_event_id: target.disaster_event_id.clone(),
        source_id: source_id.to_string(),
        source_code: source_code.to_string(),
        source_url: source_url.to_string(),
        observed_at: now.to_rfc3339(),
        ingested_at: now.to_rfc3339(),
        geographic_scope: target.sector.clone(),
        measurement_units: "none".to_string(),
        quality_state: EvidenceQualityState::UnavailableUpstream,
        verification_status: EvidenceVerificationStatus::Unverified,
        content_checksum: sha256_hex_str(&payload.to_string()),
        confidence_pct: 0.0,
        summary: format!("{source_code} upstream unavailable: {reason}"),
        normalized_payload_json: payload,
        freshness_seconds: 0,
    }
}

/// Shared rate-limit & cooldown tracker so external public feeds are never hammered.
#[derive(Clone, Default)]
pub struct SourceCooldownRegistry {
    blocked_until: Arc<Mutex<HashMap<String, DateTime<Utc>>>>,
}

impl SourceCooldownRegistry {
    pub async fn remaining_cooldown_secs(&self, key: &str, now: DateTime<Utc>) -> Option<i64> {
        let guard = self.blocked_until.lock().await;
        guard.get(key).and_then(|until| {
            let rem = (*until - now).num_seconds();
            if rem > 0 {
                Some(rem)
            } else {
                None
            }
        })
    }

    pub async fn set_cooldown(&self, key: &str, seconds: i64, now: DateTime<Utc>) {
        let mut guard = self.blocked_until.lock().await;
        guard.insert(key.to_string(), now + Duration::seconds(seconds.max(1)));
    }
}

pub struct OpenMeteoConnector {
    http: reqwest::Client,
    cfg: ConnectorRuntimeConfig,
    cooldowns: SourceCooldownRegistry,
}

impl OpenMeteoConnector {
    pub fn new(
        http: reqwest::Client,
        cfg: ConnectorRuntimeConfig,
        cooldowns: SourceCooldownRegistry,
    ) -> Self {
        Self {
            http,
            cfg,
            cooldowns,
        }
    }
}

#[async_trait]
impl DisasterSourceConnector for OpenMeteoConnector {
    fn source_id(&self) -> &'static str {
        "src-open-meteo"
    }

    fn source_code(&self) -> &'static str {
        "OPEN_METEO"
    }

    fn license(&self) -> &'static str {
        "CC-BY-4.0 (Non-Commercial)"
    }

    async fn fetch(&self, target: &IngestionTarget) -> ConnectorFetchOutcome {
        let now = Utc::now();
        if let Some(rem) = self
            .cooldowns
            .remaining_cooldown_secs(self.source_code(), now)
            .await
        {
            let msg = format!("rate-limit cooldown active ({rem}s remaining)");
            return ConnectorFetchOutcome {
                source_code: self.source_code(),
                records: vec![unavailable_record(
                    target,
                    self.source_id(),
                    self.source_code(),
                    "https://api.open-meteo.com/v1/forecast",
                    now,
                    &msg,
                )],
                unavailable_reason: Some(msg),
            };
        }

        let forecast_url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,precipitation,rain,wind_speed_10m,wind_direction_10m&timezone=UTC",
            target.latitude, target.longitude
        );
        let flood_url = format!(
            "https://api.open-meteo.com/v1/flood?latitude={:.4}&longitude={:.4}&daily=river_discharge,river_discharge_max&forecast_days=2",
            target.latitude, target.longitude
        );

        let mut records = Vec::new();
        let mut errs = Vec::new();

        match self
            .http
            .get(&forecast_url)
            .header(reqwest::header::USER_AGENT, &self.cfg.user_agent)
            .timeout(std::time::Duration::from_secs(
                self.cfg.request_timeout_secs,
            ))
            .send()
            .await
        {
            Ok(resp) if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
                self.cooldowns
                    .set_cooldown(self.source_code(), 60, now)
                    .await;
                let msg = "HTTP 429 rate limited by Open-Meteo".to_string();
                errs.push(msg.clone());
                records.push(unavailable_record(
                    target,
                    self.source_id(),
                    self.source_code(),
                    &forecast_url,
                    now,
                    &msg,
                ));
            }
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(body) => {
                    records.push(parse_open_meteo_forecast(
                        &body,
                        &forecast_url,
                        target,
                        now,
                        self.cfg.weather_stale_secs,
                    ));
                }
                Err(e) => {
                    let msg = format!("Open-Meteo forecast body decode failed: {e}");
                    errs.push(msg.clone());
                    records.push(unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        &forecast_url,
                        now,
                        &msg,
                    ));
                }
            },
            Ok(resp) => {
                let msg = format!("Open-Meteo forecast HTTP {}", resp.status());
                errs.push(msg.clone());
                records.push(unavailable_record(
                    target,
                    self.source_id(),
                    self.source_code(),
                    &forecast_url,
                    now,
                    &msg,
                ));
            }
            Err(e) => {
                let msg = format!("Open-Meteo forecast transport error: {e}");
                errs.push(msg.clone());
                records.push(unavailable_record(
                    target,
                    self.source_id(),
                    self.source_code(),
                    &forecast_url,
                    now,
                    &msg,
                ));
            }
        }

        if errs.is_empty() {
            if let Ok(resp) = self
                .http
                .get(&flood_url)
                .header(reqwest::header::USER_AGENT, &self.cfg.user_agent)
                .timeout(std::time::Duration::from_secs(
                    self.cfg.request_timeout_secs,
                ))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(body) = resp.text().await {
                        if let Some(rec) = parse_open_meteo_flood(
                            &body,
                            &flood_url,
                            target,
                            now,
                            self.cfg.hazard_stale_secs,
                        ) {
                            records.push(rec);
                        }
                    }
                }
            }
        }

        ConnectorFetchOutcome {
            source_code: self.source_code(),
            records,
            unavailable_reason: if errs.is_empty() {
                None
            } else {
                Some(errs.join("; "))
            },
        }
    }
}

pub fn parse_open_meteo_forecast(
    raw_json: &str,
    source_url: &str,
    target: &IngestionTarget,
    now: DateTime<Utc>,
    stale_after_secs: i64,
) -> NormalizedEvidenceRecord {
    let parsed: serde_json::Value = match serde_json::from_str(raw_json) {
        Ok(v) => v,
        Err(e) => {
            return unavailable_record(
                target,
                "src-open-meteo",
                "OPEN_METEO",
                source_url,
                now,
                &format!("invalid JSON: {e}"),
            );
        }
    };

    let current = parsed.get("current");
    let obs_str = current
        .and_then(|c| c.get("time"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let observed_dt = DateTime::parse_from_rfc3339(&format!("{obs_str}:00Z"))
        .or_else(|_| DateTime::parse_from_rfc3339(&format!("{obs_str}Z")))
        .or_else(|_| DateTime::parse_from_rfc3339(obs_str))
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or(now);

    let temp = current
        .and_then(|c| c.get("temperature_2m"))
        .and_then(|v| v.as_f64());
    let precip = current
        .and_then(|c| c.get("precipitation"))
        .and_then(|v| v.as_f64());
    let wind = current
        .and_then(|c| c.get("wind_speed_10m"))
        .and_then(|v| v.as_f64());
    let wind_dir = current
        .and_then(|c| c.get("wind_direction_10m"))
        .and_then(|v| v.as_f64());

    let missing = temp.is_none() || precip.is_none() || wind.is_none() || obs_str.is_empty();
    let initial_quality = if missing {
        EvidenceQualityState::MissingData
    } else {
        EvidenceQualityState::Valid
    };
    let (quality_state, freshness_seconds) =
        evaluate_freshness(observed_dt, now, stale_after_secs, initial_quality);

    let severity = if precip.unwrap_or(0.0) >= 35.0 || wind.unwrap_or(0.0) >= 75.0 {
        "Critical"
    } else if precip.unwrap_or(0.0) >= 15.0 || wind.unwrap_or(0.0) >= 45.0 {
        "High"
    } else {
        "Advisory"
    };

    let payload = serde_json::json!({
        "provider": "Open-Meteo",
        "license": "CC-BY-4.0",
        "severity": severity,
        "temperature_c": temp,
        "precipitation_mm": precip,
        "wind_kmh": wind,
        "wind_direction_deg": wind_dir,
    });

    NormalizedEvidenceRecord {
        id: Uuid::new_v4().to_string(),
        organisation_id: target.organisation_id.clone(),
        disaster_event_id: target.disaster_event_id.clone(),
        source_id: "src-open-meteo".to_string(),
        source_code: "OPEN_METEO".to_string(),
        source_url: source_url.to_string(),
        observed_at: observed_dt.to_rfc3339(),
        ingested_at: now.to_rfc3339(),
        geographic_scope: target.sector.clone(),
        measurement_units: "C, mm, km/h, deg".to_string(),
        quality_state,
        verification_status: if quality_state == EvidenceQualityState::Valid {
            EvidenceVerificationStatus::Verified
        } else {
            EvidenceVerificationStatus::Unverified
        },
        content_checksum: sha256_hex_str(raw_json),
        confidence_pct: if missing { 45.0 } else { 91.0 },
        summary: format!(
            "Open-Meteo forecast for {}: precip={:?} mm, wind={:?} km/h, temp={:?} C ({severity})",
            target.sector, precip, wind, temp
        ),
        normalized_payload_json: payload,
        freshness_seconds,
    }
}

pub fn parse_open_meteo_flood(
    raw_json: &str,
    source_url: &str,
    target: &IngestionTarget,
    now: DateTime<Utc>,
    stale_after_secs: i64,
) -> Option<NormalizedEvidenceRecord> {
    let parsed: serde_json::Value = serde_json::from_str(raw_json).ok()?;
    let daily = parsed.get("daily")?;
    let discharge = daily
        .get("river_discharge")
        .and_then(|a| a.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_f64());
    let discharge_max = daily
        .get("river_discharge_max")
        .and_then(|a| a.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_f64());

    let missing = discharge.is_none();
    let (quality_state, freshness_seconds) = evaluate_freshness(
        now,
        now,
        stale_after_secs,
        if missing {
            EvidenceQualityState::MissingData
        } else {
            EvidenceQualityState::Valid
        },
    );
    let q = discharge.unwrap_or(0.0);
    let severity = if q >= 1200.0 {
        "Critical"
    } else if q >= 400.0 {
        "High"
    } else {
        "Advisory"
    };

    Some(NormalizedEvidenceRecord {
        id: Uuid::new_v4().to_string(),
        organisation_id: target.organisation_id.clone(),
        disaster_event_id: target.disaster_event_id.clone(),
        source_id: "src-open-meteo".to_string(),
        source_code: "OPEN_METEO".to_string(),
        source_url: source_url.to_string(),
        observed_at: now.to_rfc3339(),
        ingested_at: now.to_rfc3339(),
        geographic_scope: target.sector.clone(),
        measurement_units: "m3/s (GloFAS river discharge)".to_string(),
        quality_state,
        verification_status: if missing {
            EvidenceVerificationStatus::Unverified
        } else {
            EvidenceVerificationStatus::Verified
        },
        content_checksum: sha256_hex_str(raw_json),
        confidence_pct: if missing { 40.0 } else { 86.0 },
        summary: format!(
            "GloFAS flood discharge for {}: mean={:?} m3/s, max={:?} m3/s ({severity})",
            target.sector, discharge, discharge_max
        ),
        normalized_payload_json: serde_json::json!({
            "provider": "Open-Meteo Flood (GloFAS)",
            "severity": severity,
            "river_discharge_m3s": discharge,
            "river_discharge_max_m3s": discharge_max,
        }),
        freshness_seconds,
    })
}

pub struct GdacsConnector {
    http: reqwest::Client,
    cfg: ConnectorRuntimeConfig,
    cooldowns: SourceCooldownRegistry,
}

impl GdacsConnector {
    pub fn new(
        http: reqwest::Client,
        cfg: ConnectorRuntimeConfig,
        cooldowns: SourceCooldownRegistry,
    ) -> Self {
        Self {
            http,
            cfg,
            cooldowns,
        }
    }
}

#[async_trait]
impl DisasterSourceConnector for GdacsConnector {
    fn source_id(&self) -> &'static str {
        "src-gdacs"
    }

    fn source_code(&self) -> &'static str {
        "GDACS"
    }

    fn license(&self) -> &'static str {
        "Public Humanitarian Open Data (EC JRC / UN)"
    }

    async fn fetch(&self, target: &IngestionTarget) -> ConnectorFetchOutcome {
        let now = Utc::now();
        let url = "https://www.gdacs.org/gdacsapi/api/events/geteventlist/SEARCH?eventlist=EQ,TC,FL,WF,VO&alertlevel=Green;Orange;Red&limit=10";
        if let Some(rem) = self
            .cooldowns
            .remaining_cooldown_secs(self.source_code(), now)
            .await
        {
            let msg = format!("cooldown active ({rem}s remaining)");
            return ConnectorFetchOutcome {
                source_code: self.source_code(),
                records: vec![unavailable_record(
                    target,
                    self.source_id(),
                    self.source_code(),
                    url,
                    now,
                    &msg,
                )],
                unavailable_reason: Some(msg),
            };
        }

        match self
            .http
            .get(url)
            .header(reqwest::header::USER_AGENT, &self.cfg.user_agent)
            .timeout(std::time::Duration::from_secs(
                self.cfg.request_timeout_secs,
            ))
            .send()
            .await
        {
            Ok(resp) if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
                self.cooldowns
                    .set_cooldown(self.source_code(), 60, now)
                    .await;
                let msg = "HTTP 429 from GDACS API".to_string();
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(body) => {
                    let recs =
                        parse_gdacs_geojson(&body, url, target, now, self.cfg.hazard_stale_secs);
                    ConnectorFetchOutcome {
                        source_code: self.source_code(),
                        records: recs,
                        unavailable_reason: None,
                    }
                }
                Err(e) => {
                    let msg = format!("GDACS body read failed: {e}");
                    ConnectorFetchOutcome {
                        source_code: self.source_code(),
                        records: vec![unavailable_record(
                            target,
                            self.source_id(),
                            self.source_code(),
                            url,
                            now,
                            &msg,
                        )],
                        unavailable_reason: Some(msg),
                    }
                }
            },
            Ok(resp) => {
                let msg = format!("GDACS HTTP {}", resp.status());
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
            Err(e) => {
                let msg = format!("GDACS transport error: {e}");
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
        }
    }
}

pub fn parse_gdacs_geojson(
    raw_json: &str,
    source_url: &str,
    target: &IngestionTarget,
    now: DateTime<Utc>,
    stale_after_secs: i64,
) -> Vec<NormalizedEvidenceRecord> {
    let parsed: serde_json::Value = match serde_json::from_str(raw_json) {
        Ok(v) => v,
        Err(e) => {
            return vec![unavailable_record(
                target,
                "src-gdacs",
                "GDACS",
                source_url,
                now,
                &format!("invalid GDACS JSON: {e}"),
            )];
        }
    };

    let features = parsed
        .get("features")
        .and_then(|f| f.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for feat in features.into_iter().take(5) {
        let props = feat
            .get("properties")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        let title = props
            .get("name")
            .or_else(|| props.get("eventname"))
            .and_then(|v| v.as_str())
            .unwrap_or("GDACS Hazard Event");
        let alert = props
            .get("alertlevel")
            .and_then(|v| v.as_str())
            .unwrap_or("Green");
        let event_type = props
            .get("eventtype")
            .and_then(|v| v.as_str())
            .unwrap_or("UNK");
        let country = props
            .get("country")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if target.sector.trim().is_empty() {
                    "Global / Offshore"
                } else {
                    target.sector.trim()
                }
            });
        let from_date = props
            .get("fromdate")
            .or_else(|| props.get("datemodified"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let observed_dt = DateTime::parse_from_rfc3339(from_date)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or(now);

        let severity = match alert.to_ascii_lowercase().as_str() {
            "red" => "Critical",
            "orange" => "High",
            _ => "Advisory",
        };
        let (quality_state, freshness_seconds) = evaluate_freshness(
            observed_dt,
            now,
            stale_after_secs,
            EvidenceQualityState::Valid,
        );
        let raw_feat = feat.to_string();

        out.push(NormalizedEvidenceRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: target.organisation_id.clone(),
            disaster_event_id: target.disaster_event_id.clone(),
            source_id: "src-gdacs".to_string(),
            source_code: "GDACS".to_string(),
            source_url: source_url.to_string(),
            observed_at: observed_dt.to_rfc3339(),
            ingested_at: now.to_rfc3339(),
            geographic_scope: country.to_string(),
            measurement_units: "GDACS AlertLevel".to_string(),
            quality_state,
            verification_status: EvidenceVerificationStatus::Verified,
            content_checksum: sha256_hex_str(&raw_feat),
            confidence_pct: 92.0,
            summary: format!("GDACS [{event_type}/{alert}] {title} ({country}) -> {severity}"),
            normalized_payload_json: serde_json::json!({
                "provider": "GDACS",
                "event_type": event_type,
                "alert_level": alert,
                "severity": severity,
                "country": country,
                "title": title,
            }),
            freshness_seconds,
        });
    }
    out
}

pub struct NoaaNwsConnector {
    http: reqwest::Client,
    cfg: ConnectorRuntimeConfig,
    cooldowns: SourceCooldownRegistry,
}

impl NoaaNwsConnector {
    pub fn new(
        http: reqwest::Client,
        cfg: ConnectorRuntimeConfig,
        cooldowns: SourceCooldownRegistry,
    ) -> Self {
        Self {
            http,
            cfg,
            cooldowns,
        }
    }
}

#[async_trait]
impl DisasterSourceConnector for NoaaNwsConnector {
    fn source_id(&self) -> &'static str {
        "src-noaa-nws"
    }

    fn source_code(&self) -> &'static str {
        "NOAA_NWS"
    }

    fn license(&self) -> &'static str {
        "US Public Domain (NOAA / National Weather Service)"
    }

    async fn fetch(&self, target: &IngestionTarget) -> ConnectorFetchOutcome {
        let now = Utc::now();
        let url = format!(
            "https://api.weather.gov/alerts/active?point={:.4},{:.4}",
            target.latitude, target.longitude
        );
        if let Some(rem) = self
            .cooldowns
            .remaining_cooldown_secs(self.source_code(), now)
            .await
        {
            let msg = format!("NWS polling cooldown active ({rem}s remaining)");
            return ConnectorFetchOutcome {
                source_code: self.source_code(),
                records: vec![unavailable_record(
                    target,
                    self.source_id(),
                    self.source_code(),
                    &url,
                    now,
                    &msg,
                )],
                unavailable_reason: Some(msg),
            };
        }

        // NWS asks callers not to poll more frequently than once per 30 seconds.
        self.cooldowns
            .set_cooldown(self.source_code(), 30, now)
            .await;

        match self
            .http
            .get(&url)
            .header(reqwest::header::USER_AGENT, &self.cfg.user_agent)
            .header(reqwest::header::ACCEPT, "application/geo+json")
            .timeout(std::time::Duration::from_secs(
                self.cfg.request_timeout_secs,
            ))
            .send()
            .await
        {
            Ok(resp) if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
                self.cooldowns
                    .set_cooldown(self.source_code(), 60, now)
                    .await;
                let msg = "HTTP 429 from NOAA/NWS API".to_string();
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        &url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(body) => ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: parse_nws_alerts(
                        &body,
                        &url,
                        target,
                        now,
                        self.cfg.weather_stale_secs,
                    ),
                    unavailable_reason: None,
                },
                Err(e) => {
                    let msg = format!("NWS decode error: {e}");
                    ConnectorFetchOutcome {
                        source_code: self.source_code(),
                        records: vec![unavailable_record(
                            target,
                            self.source_id(),
                            self.source_code(),
                            &url,
                            now,
                            &msg,
                        )],
                        unavailable_reason: Some(msg),
                    }
                }
            },
            Ok(resp) => {
                // Outside US lat/lon coordinates NWS returns 400 or 404; surface honestly as unavailable for point.
                let msg = format!(
                    "NWS API HTTP {} (geographic point may be outside US NWS coverage)",
                    resp.status()
                );
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        &url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
            Err(e) => {
                let msg = format!("NWS transport error: {e}");
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        &url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
        }
    }
}

pub fn parse_nws_alerts(
    raw_json: &str,
    source_url: &str,
    target: &IngestionTarget,
    now: DateTime<Utc>,
    stale_after_secs: i64,
) -> Vec<NormalizedEvidenceRecord> {
    let parsed: serde_json::Value = match serde_json::from_str(raw_json) {
        Ok(v) => v,
        Err(e) => {
            return vec![unavailable_record(
                target,
                "src-noaa-nws",
                "NOAA_NWS",
                source_url,
                now,
                &format!("invalid NWS GeoJSON: {e}"),
            )];
        }
    };

    let features = parsed
        .get("features")
        .and_then(|f| f.as_array())
        .cloned()
        .unwrap_or_default();

    features
        .into_iter()
        .take(5)
        .map(|feat| {
            let props = feat
                .get("properties")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let event = props
                .get("event")
                .and_then(|v| v.as_str())
                .unwrap_or("Weather Alert");
            let headline = props
                .get("headline")
                .and_then(|v| v.as_str())
                .unwrap_or(event);
            let nws_sev = props
                .get("severity")
                .and_then(|v| v.as_str())
                .unwrap_or("Moderate");
            let sent = props.get("sent").and_then(|v| v.as_str()).unwrap_or("");
            let observed_dt = DateTime::parse_from_rfc3339(sent)
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or(now);

            let severity = match nws_sev.to_ascii_lowercase().as_str() {
                "extreme" | "severe" => "Critical",
                "moderate" => "High",
                _ => "Advisory",
            };
            let (quality_state, freshness_seconds) = evaluate_freshness(
                observed_dt,
                now,
                stale_after_secs,
                EvidenceQualityState::Valid,
            );

            NormalizedEvidenceRecord {
                id: Uuid::new_v4().to_string(),
                organisation_id: target.organisation_id.clone(),
                disaster_event_id: target.disaster_event_id.clone(),
                source_id: "src-noaa-nws".to_string(),
                source_code: "NOAA_NWS".to_string(),
                source_url: source_url.to_string(),
                observed_at: observed_dt.to_rfc3339(),
                ingested_at: now.to_rfc3339(),
                geographic_scope: target.sector.clone(),
                measurement_units: "CAP/NWS Severity".to_string(),
                quality_state,
                verification_status: EvidenceVerificationStatus::Verified,
                content_checksum: sha256_hex_str(&feat.to_string()),
                confidence_pct: 96.0,
                summary: format!("NWS {event}: {headline} ({severity})"),
                normalized_payload_json: serde_json::json!({
                    "provider": "NOAA NWS",
                    "authoritative": true,
                    "event": event,
                    "nws_severity": nws_sev,
                    "severity": severity,
                }),
                freshness_seconds,
            }
        })
        .collect()
}

pub struct UsgsWaterConnector {
    http: reqwest::Client,
    cfg: ConnectorRuntimeConfig,
    cooldowns: SourceCooldownRegistry,
}

impl UsgsWaterConnector {
    pub fn new(
        http: reqwest::Client,
        cfg: ConnectorRuntimeConfig,
        cooldowns: SourceCooldownRegistry,
    ) -> Self {
        Self {
            http,
            cfg,
            cooldowns,
        }
    }
}

#[async_trait]
impl DisasterSourceConnector for UsgsWaterConnector {
    fn source_id(&self) -> &'static str {
        "src-usgs-water"
    }

    fn source_code(&self) -> &'static str {
        "USGS_WATER"
    }

    fn license(&self) -> &'static str {
        "US Public Domain (USGS)"
    }

    async fn fetch(&self, target: &IngestionTarget) -> ConnectorFetchOutcome {
        let now = Utc::now();
        let Some(ref site) = target.usgs_site_id else {
            let msg = "No USGS streamgauge site configured for target region".to_string();
            return ConnectorFetchOutcome {
                source_code: self.source_code(),
                records: Vec::new(),
                unavailable_reason: Some(msg),
            };
        };

        let mut url = format!(
            "https://waterservices.usgs.gov/nwis/iv/?format=json&sites={site}&parameterCd=00060,00065"
        );
        if let Some(ref key) = self.cfg.usgs_api_key {
            url.push_str(&format!("&api_key={key}"));
        }

        if let Some(rem) = self
            .cooldowns
            .remaining_cooldown_secs(self.source_code(), now)
            .await
        {
            let msg = format!("USGS cooldown active ({rem}s remaining)");
            return ConnectorFetchOutcome {
                source_code: self.source_code(),
                records: vec![unavailable_record(
                    target,
                    self.source_id(),
                    self.source_code(),
                    &url,
                    now,
                    &msg,
                )],
                unavailable_reason: Some(msg),
            };
        }

        match self
            .http
            .get(&url)
            .header(reqwest::header::USER_AGENT, &self.cfg.user_agent)
            .timeout(std::time::Duration::from_secs(
                self.cfg.request_timeout_secs,
            ))
            .send()
            .await
        {
            Ok(resp) if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
                self.cooldowns
                    .set_cooldown(self.source_code(), 60, now)
                    .await;
                let msg = "HTTP 429 from USGS Water Services".to_string();
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        &url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(body) => ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: parse_usgs_water_json(
                        &body,
                        &url,
                        target,
                        now,
                        self.cfg.weather_stale_secs,
                    ),
                    unavailable_reason: None,
                },
                Err(e) => {
                    let msg = format!("USGS body error: {e}");
                    ConnectorFetchOutcome {
                        source_code: self.source_code(),
                        records: vec![unavailable_record(
                            target,
                            self.source_id(),
                            self.source_code(),
                            &url,
                            now,
                            &msg,
                        )],
                        unavailable_reason: Some(msg),
                    }
                }
            },
            Ok(resp) => {
                let msg = format!("USGS HTTP {}", resp.status());
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        &url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
            Err(e) => {
                let msg = format!("USGS transport error: {e}");
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        &url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
        }
    }
}

pub fn parse_usgs_water_json(
    raw_json: &str,
    source_url: &str,
    target: &IngestionTarget,
    now: DateTime<Utc>,
    stale_after_secs: i64,
) -> Vec<NormalizedEvidenceRecord> {
    let parsed: serde_json::Value = match serde_json::from_str(raw_json) {
        Ok(v) => v,
        Err(e) => {
            return vec![unavailable_record(
                target,
                "src-usgs-water",
                "USGS_WATER",
                source_url,
                now,
                &format!("invalid USGS JSON: {e}"),
            )];
        }
    };

    let series = parsed
        .get("value")
        .and_then(|v| v.get("timeSeries"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for item in series {
        let var_name = item
            .get("variable")
            .and_then(|v| v.get("variableName"))
            .and_then(|v| v.as_str())
            .unwrap_or("Stream gauge");
        let unit = item
            .get("variable")
            .and_then(|v| v.get("unit"))
            .and_then(|v| v.get("unitCode"))
            .and_then(|v| v.as_str())
            .unwrap_or("ft");
        let latest = item
            .get("values")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|v| v.get("value"))
            .and_then(|v| v.as_array())
            .and_then(|a| a.last());
        let val_num = latest
            .and_then(|v| v.get("value"))
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok());
        let dt_str = latest
            .and_then(|v| v.get("dateTime"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let observed_dt = DateTime::parse_from_rfc3339(dt_str)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or(now);

        let missing = val_num.is_none() || val_num.is_some_and(|v| v < -9000.0);
        let (quality_state, freshness_seconds) = evaluate_freshness(
            observed_dt,
            now,
            stale_after_secs,
            if missing {
                EvidenceQualityState::MissingData
            } else {
                EvidenceQualityState::Valid
            },
        );

        out.push(NormalizedEvidenceRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: target.organisation_id.clone(),
            disaster_event_id: target.disaster_event_id.clone(),
            source_id: "src-usgs-water".to_string(),
            source_code: "USGS_WATER".to_string(),
            source_url: source_url.to_string(),
            observed_at: observed_dt.to_rfc3339(),
            ingested_at: now.to_rfc3339(),
            geographic_scope: target.sector.clone(),
            measurement_units: unit.to_string(),
            quality_state,
            verification_status: if missing {
                EvidenceVerificationStatus::Unverified
            } else {
                EvidenceVerificationStatus::Verified
            },
            content_checksum: sha256_hex_str(&item.to_string()),
            confidence_pct: if missing { 40.0 } else { 95.0 },
            summary: format!("USGS {var_name}: {:?} {unit}", val_num),
            normalized_payload_json: serde_json::json!({
                "provider": "USGS Water Services",
                "variable": var_name,
                "value": val_num,
                "unit": unit,
                "severity": "Advisory",
            }),
            freshness_seconds,
        });
    }
    out
}

pub struct OsmOverpassConnector {
    http: reqwest::Client,
    cfg: ConnectorRuntimeConfig,
    cooldowns: SourceCooldownRegistry,
    concurrency_limit: Arc<Semaphore>,
}

impl OsmOverpassConnector {
    pub fn new(
        http: reqwest::Client,
        cfg: ConnectorRuntimeConfig,
        cooldowns: SourceCooldownRegistry,
    ) -> Self {
        Self {
            http,
            cfg,
            cooldowns,
            // Respect Overpass public API policy: max 2 concurrent queries per IP.
            concurrency_limit: Arc::new(Semaphore::new(2)),
        }
    }
}

#[async_trait]
impl DisasterSourceConnector for OsmOverpassConnector {
    fn source_id(&self) -> &'static str {
        "src-osm-overpass"
    }

    fn source_code(&self) -> &'static str {
        "OSM_OVERPASS"
    }

    fn license(&self) -> &'static str {
        "ODbL (OpenStreetMap)"
    }

    async fn fetch(&self, target: &IngestionTarget) -> ConnectorFetchOutcome {
        let now = Utc::now();
        let url = "https://overpass-api.de/api/interpreter";
        if let Some(rem) = self
            .cooldowns
            .remaining_cooldown_secs(self.source_code(), now)
            .await
        {
            let msg = format!("Overpass cooldown active ({rem}s remaining)");
            return ConnectorFetchOutcome {
                source_code: self.source_code(),
                records: vec![unavailable_record(
                    target,
                    self.source_id(),
                    self.source_code(),
                    url,
                    now,
                    &msg,
                )],
                unavailable_reason: Some(msg),
            };
        }

        let _permit = match self.concurrency_limit.acquire().await {
            Ok(p) => p,
            Err(_) => {
                let msg = "Overpass semaphore closed".to_string();
                return ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: Vec::new(),
                    unavailable_reason: Some(msg),
                };
            }
        };

        let query = format!(
            "[out:json][timeout:10];(node[\"amenity\"~\"hospital|shelter\"](around:8000,{:.4},{:.4}););out center 10;",
            target.latitude, target.longitude
        );

        match self
            .http
            .post(url)
            .header(reqwest::header::USER_AGENT, &self.cfg.user_agent)
            .form(&[("data", query.as_str())])
            .timeout(std::time::Duration::from_secs(
                self.cfg.request_timeout_secs,
            ))
            .send()
            .await
        {
            Ok(resp)
                if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
                    || resp.status() == reqwest::StatusCode::NOT_ACCEPTABLE =>
            {
                self.cooldowns
                    .set_cooldown(self.source_code(), 30, now)
                    .await;
                let msg = format!("Overpass HTTP {} — 30s backoff triggered", resp.status());
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(body) => ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: parse_overpass_pois(
                        &body,
                        url,
                        target,
                        now,
                        self.cfg.hazard_stale_secs,
                    ),
                    unavailable_reason: None,
                },
                Err(e) => {
                    let msg = format!("Overpass decode error: {e}");
                    ConnectorFetchOutcome {
                        source_code: self.source_code(),
                        records: vec![unavailable_record(
                            target,
                            self.source_id(),
                            self.source_code(),
                            url,
                            now,
                            &msg,
                        )],
                        unavailable_reason: Some(msg),
                    }
                }
            },
            Ok(resp) => {
                let msg = format!("Overpass HTTP {}", resp.status());
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
            Err(e) => {
                let msg = format!("Overpass transport error: {e}");
                ConnectorFetchOutcome {
                    source_code: self.source_code(),
                    records: vec![unavailable_record(
                        target,
                        self.source_id(),
                        self.source_code(),
                        url,
                        now,
                        &msg,
                    )],
                    unavailable_reason: Some(msg),
                }
            }
        }
    }
}

pub fn parse_overpass_pois(
    raw_json: &str,
    source_url: &str,
    target: &IngestionTarget,
    now: DateTime<Utc>,
    stale_after_secs: i64,
) -> Vec<NormalizedEvidenceRecord> {
    let parsed: serde_json::Value = match serde_json::from_str(raw_json) {
        Ok(v) => v,
        Err(e) => {
            return vec![unavailable_record(
                target,
                "src-osm-overpass",
                "OSM_OVERPASS",
                source_url,
                now,
                &format!("invalid Overpass JSON: {e}"),
            )];
        }
    };

    let count = parsed
        .get("elements")
        .and_then(|e| e.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let (quality_state, freshness_seconds) =
        evaluate_freshness(now, now, stale_after_secs, EvidenceQualityState::Valid);

    vec![NormalizedEvidenceRecord {
        id: Uuid::new_v4().to_string(),
        organisation_id: target.organisation_id.clone(),
        disaster_event_id: target.disaster_event_id.clone(),
        source_id: "src-osm-overpass".to_string(),
        source_code: "OSM_OVERPASS".to_string(),
        source_url: source_url.to_string(),
        observed_at: now.to_rfc3339(),
        ingested_at: now.to_rfc3339(),
        geographic_scope: target.sector.clone(),
        measurement_units: "POI count".to_string(),
        quality_state,
        verification_status: EvidenceVerificationStatus::Verified,
        content_checksum: sha256_hex_str(raw_json),
        confidence_pct: 85.0,
        summary: format!(
            "OSM Overpass civic facilities near {}: {count} hospital/shelter POIs",
            target.sector
        ),
        normalized_payload_json: serde_json::json!({
            "provider": "OpenStreetMap Overpass",
            "license": "ODbL",
            "poi_count": count,
            "severity": "Advisory",
        }),
        freshness_seconds,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target() -> IngestionTarget {
        IngestionTarget {
            organisation_id: "org-lower-basin".to_string(),
            disaster_event_id: Some("evt-inc-0841".to_string()),
            sector: "Sector 7".to_string(),
            latitude: 17.4065,
            longitude: 78.4772,
            usgs_site_id: Some("01646500".to_string()),
        }
    }

    #[test]
    fn normalizes_open_meteo_and_flags_stale_observations() {
        let now = DateTime::parse_from_rfc3339("2026-12-07T15:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let stale_payload = r#"{
            "current": {
                "time": "2026-12-07T10:00",
                "temperature_2m": 26.5,
                "precipitation": 41.2,
                "wind_speed_10m": 32.0,
                "wind_direction_10m": 180.0
            }
        }"#;

        let rec = parse_open_meteo_forecast(
            stale_payload,
            "https://api.open-meteo.com/v1/forecast",
            &target(),
            now,
            3600,
        );
        assert_eq!(rec.source_code, "OPEN_METEO");
        assert_eq!(rec.quality_state, EvidenceQualityState::Stale);
        assert_eq!(
            rec.verification_status,
            EvidenceVerificationStatus::Unverified
        );
        assert_eq!(rec.freshness_seconds, 18_000);
        assert_eq!(rec.content_checksum.len(), 64);
    }

    #[test]
    fn flags_missing_open_meteo_fields_without_faking_numbers() {
        let now = Utc::now();
        let partial = r#"{"current": {"time": ""}}"#;
        let rec = parse_open_meteo_forecast(
            partial,
            "https://api.open-meteo.com/v1/forecast",
            &target(),
            now,
            3600,
        );
        assert_eq!(rec.quality_state, EvidenceQualityState::MissingData);
        assert_eq!(
            rec.verification_status,
            EvidenceVerificationStatus::Unverified
        );
    }

    #[test]
    fn parses_gdacs_geojson_and_nws_alerts() {
        let now = Utc::now();
        let gdacs = r#"{
            "type": "FeatureCollection",
            "features": [{
                "properties": {
                    "eventtype": "FL",
                    "name": "River Basin Flood",
                    "alertlevel": "Red",
                    "country": "Test Basin",
                    "fromdate": "2026-12-07T14:30:00Z"
                }
            }]
        }"#;
        let recs = parse_gdacs_geojson(
            gdacs,
            "https://www.gdacs.org/gdacsapi",
            &target(),
            now,
            86400,
        );
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].normalized_payload_json["severity"], "Critical");

        let nws = r#"{
            "features": [{
                "properties": {
                    "event": "Flash Flood Warning",
                    "headline": "Flash Flood Warning for Lower Basin",
                    "severity": "Severe",
                    "sent": "2026-12-07T14:50:00Z"
                }
            }]
        }"#;
        let nws_recs = parse_nws_alerts(
            nws,
            "https://api.weather.gov/alerts/active",
            &target(),
            now,
            3600,
        );
        assert_eq!(nws_recs.len(), 1);
        assert_eq!(nws_recs[0].normalized_payload_json["authoritative"], true);
    }
}
