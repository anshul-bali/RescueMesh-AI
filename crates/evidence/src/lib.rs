use rescuemesh_ai_gateway::{AgentKind, AiGatewayClient, AiInvocationLog};
use rescuemesh_domain::{
    EvidenceAgentOutput, EvidenceQualityState, EvidenceVerificationStatus, NormalizedEvidenceRecord,
};
use rescuemesh_weather::{assess_flood_threshold, HydroWeatherReading};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CorrelatedEvidence {
    pub incident_id: String,
    pub severity: String,
    pub source_refs: Vec<String>,
    pub confidence_pct: u8,
}

pub fn correlate_reading(incident_id: &str, reading: &HydroWeatherReading) -> CorrelatedEvidence {
    CorrelatedEvidence {
        incident_id: incident_id.to_string(),
        severity: assess_flood_threshold(reading).to_string(),
        source_refs: vec![reading.station_id.clone()],
        confidence_pct: 94,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReconciledEvidenceBatch {
    pub records: Vec<NormalizedEvidenceRecord>,
    pub conflicting_sources: Vec<String>,
    pub stale_sources: Vec<String>,
    pub unavailable_sources: Vec<String>,
    pub highest_severity: String,
    pub freshness_ok: bool,
    pub confidence_pct: f64,
}

/// Validates provenance, flags stale/unavailable observations, and detects cross-source conflicts.
pub fn reconcile_observations(
    mut records: Vec<NormalizedEvidenceRecord>,
) -> ReconciledEvidenceBatch {
    let mut severities_by_scope: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut stale_set = HashSet::new();
    let mut unavailable_set = HashSet::new();

    for rec in &records {
        match rec.quality_state {
            EvidenceQualityState::Stale => {
                stale_set.insert(rec.source_code.clone());
            }
            EvidenceQualityState::UnavailableUpstream => {
                unavailable_set.insert(rec.source_code.clone());
            }
            EvidenceQualityState::Valid | EvidenceQualityState::Synthetic => {
                let sev = rec
                    .normalized_payload_json
                    .get("severity")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Advisory")
                    .to_string();
                severities_by_scope
                    .entry(rec.geographic_scope.to_ascii_lowercase())
                    .or_default()
                    .push((rec.source_code.clone(), sev));
            }
            _ => {}
        }
    }

    let mut conflict_set = HashSet::new();
    for (scope, pairs) in &severities_by_scope {
        let has_critical = pairs.iter().any(|(_, s)| s == "Critical");
        let has_advisory_only = pairs.iter().any(|(_, s)| s == "Advisory");
        if has_critical && has_advisory_only && pairs.len() >= 2 {
            for (src, _) in pairs {
                conflict_set.insert(src.clone());
            }
            for rec in &mut records {
                if rec.geographic_scope.eq_ignore_ascii_case(scope)
                    && rec.quality_state == EvidenceQualityState::Valid
                {
                    rec.quality_state = EvidenceQualityState::Contradictory;
                    rec.verification_status = EvidenceVerificationStatus::Conflicting;
                }
            }
        }
    }

    let mut highest_rank = 0_u8;
    let mut conf_sum = 0.0_f64;
    let mut valid_count = 0_usize;

    for rec in &records {
        if !matches!(
            rec.quality_state,
            EvidenceQualityState::UnavailableUpstream | EvidenceQualityState::MissingData
        ) {
            let sev = rec
                .normalized_payload_json
                .get("severity")
                .and_then(|v| v.as_str())
                .unwrap_or("Advisory");
            let rank = match sev {
                "Critical" => 3,
                "High" => 2,
                _ => 1,
            };
            highest_rank = highest_rank.max(rank);
            conf_sum += rec.confidence_pct;
            valid_count += 1;
        }
    }

    let highest_severity = match highest_rank {
        3 => "Critical",
        2 => "High",
        _ => "Advisory",
    }
    .to_string();

    let mut avg_conf = if valid_count > 0 {
        conf_sum / valid_count as f64
    } else {
        0.0
    };
    if !conflict_set.is_empty() {
        avg_conf = (avg_conf - 18.0).max(25.0);
    }
    if !stale_set.is_empty() {
        avg_conf = (avg_conf - 10.0).max(20.0);
    }

    let mut conflicting_sources: Vec<String> = conflict_set.into_iter().collect();
    conflicting_sources.sort();
    let mut stale_sources: Vec<String> = stale_set.into_iter().collect();
    stale_sources.sort();
    let mut unavailable_sources: Vec<String> = unavailable_set.into_iter().collect();
    unavailable_sources.sort();

    let freshness_ok = valid_count > 0 && stale_sources.is_empty();

    ReconciledEvidenceBatch {
        records,
        conflicting_sources,
        stale_sources,
        unavailable_sources,
        highest_severity,
        freshness_ok,
        confidence_pct: (avg_conf * 10.0).round() / 10.0,
    }
}

#[derive(Debug, Deserialize)]
struct EvidenceLlmSynthesis {
    severity: String,
    decision_summary: String,
    confidence_pct: f64,
}

pub struct EvidenceAgent;

impl EvidenceAgent {
    pub async fn run(
        gateway: &AiGatewayClient,
        sector: &str,
        records: Vec<NormalizedEvidenceRecord>,
    ) -> (EvidenceAgentOutput, Vec<AiInvocationLog>, String) {
        let batch = reconcile_observations(records);
        let source_ids: Vec<String> = batch.records.iter().map(|r| r.id.clone()).collect();

        let fallback_summary = format!(
            "Evidence evaluation for {sector}: {} records inspected, highest={}, freshness_ok={}, conflicts={}, stale={}, unavailable={}.",
            batch.records.len(),
            batch.highest_severity,
            batch.freshness_ok,
            batch.conflicting_sources.len(),
            batch.stale_sources.len(),
            batch.unavailable_sources.len()
        );

        let mut output = EvidenceAgentOutput {
            sector: sector.to_string(),
            severity: batch.highest_severity.clone(),
            confidence_pct: batch.confidence_pct,
            source_ids,
            conflicting_sources: batch.conflicting_sources.clone(),
            stale_sources: batch.stale_sources.clone(),
            unavailable_sources: batch.unavailable_sources.clone(),
            freshness_ok: batch.freshness_ok,
            decision_summary: fallback_summary,
        };

        if gateway.providers().is_empty() || batch.records.is_empty() {
            return (output, Vec::new(), "rule_engine".to_string());
        }

        let compact_records: Vec<serde_json::Value> = batch
            .records
            .iter()
            .take(12)
            .map(|r| {
                serde_json::json!({
                    "source": r.source_code,
                    "observed_at": r.observed_at,
                    "quality": r.quality_state.as_str(),
                    "verification": r.verification_status.as_str(),
                    "summary": r.summary,
                    "confidence_pct": r.confidence_pct,
                })
            })
            .collect();

        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "severity": { "type": "string" },
                "decision_summary": { "type": "string" },
                "confidence_pct": { "type": "number" }
            },
            "required": ["severity", "decision_summary", "confidence_pct"],
            "additionalProperties": false
        });

        let prompt = serde_json::json!({
            "sector": sector,
            "conflicts": batch.conflicting_sources,
            "stale": batch.stale_sources,
            "unavailable": batch.unavailable_sources,
            "observations": compact_records
        })
        .to_string();

        let sys = "You are the RescueMesh Evidence Agent. Summarise normalized environmental evidence strictly from supplied observations. Never invent readings for unavailable sources. Return structured JSON only.";

        match gateway
            .infer_structured::<EvidenceLlmSynthesis>(
                AgentKind::Evidence,
                "evidence_agent_output",
                &schema,
                sys,
                &prompt,
            )
            .await
        {
            Ok(res) => {
                if matches!(
                    res.value.severity.as_str(),
                    "Critical" | "High" | "Advisory"
                ) {
                    output.severity = res.value.severity;
                }
                output.decision_summary = res.value.decision_summary;
                output.confidence_pct = res.value.confidence_pct.clamp(0.0, 100.0);
                (output, res.logs, format!("{}:{}", res.provider, res.model))
            }
            Err((_err, logs)) => (output, logs, "rule_engine_fallback".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use rescuemesh_weather::sha256_hex_str;

    fn sample_rec(
        source: &str,
        severity: &str,
        quality: EvidenceQualityState,
    ) -> NormalizedEvidenceRecord {
        let now = Utc::now().to_rfc3339();
        NormalizedEvidenceRecord {
            id: format!("ev-{source}"),
            organisation_id: "org-lower-basin".to_string(),
            disaster_event_id: Some("evt-inc-0841".to_string()),
            source_id: format!("src-{source}"),
            source_code: source.to_string(),
            source_url: "https://example.org".to_string(),
            observed_at: now.clone(),
            ingested_at: now,
            geographic_scope: "Sector 7".to_string(),
            measurement_units: "unit".to_string(),
            quality_state: quality,
            verification_status: EvidenceVerificationStatus::Verified,
            content_checksum: sha256_hex_str(source),
            confidence_pct: 90.0,
            summary: format!("{source} {severity}"),
            normalized_payload_json: serde_json::json!({ "severity": severity }),
            freshness_seconds: 10,
        }
    }

    #[test]
    fn detects_conflicting_sources_and_downgrades_confidence() {
        let recs = vec![
            sample_rec("OPEN_METEO", "Critical", EvidenceQualityState::Valid),
            sample_rec("USGS_WATER", "Advisory", EvidenceQualityState::Valid),
            sample_rec(
                "NOAA_NWS",
                "Advisory",
                EvidenceQualityState::UnavailableUpstream,
            ),
        ];
        let batch = reconcile_observations(recs);
        assert_eq!(batch.conflicting_sources.len(), 2);
        assert_eq!(batch.unavailable_sources, vec!["NOAA_NWS".to_string()]);
        assert_eq!(
            batch.records[0].quality_state,
            EvidenceQualityState::Contradictory
        );
        assert_eq!(
            batch.records[0].verification_status,
            EvidenceVerificationStatus::Conflicting
        );
        assert!(batch.confidence_pct < 80.0);
    }
}
