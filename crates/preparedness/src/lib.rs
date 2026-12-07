use rescuemesh_ai_gateway::{AgentKind, AiGatewayClient, AiInvocationLog};
use rescuemesh_domain::{EvidenceAgentOutput, PreparednessAgentOutput, ShelterRecord};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreparednessAdvisory {
    pub incident_id: String,
    pub headline: String,
    pub checklist_steps: Vec<String>,
}

pub fn draft_advisory(incident_id: &str, severity: &str) -> PreparednessAdvisory {
    PreparednessAdvisory {
        incident_id: incident_id.to_string(),
        headline: format!("{severity} Hazard Preparedness Brief"),
        checklist_steps: vec![
            "Pack 72-hour drinking water and prescription medications".to_string(),
            "Charge emergency power bank and save nearest verified shelter route".to_string(),
            "Move vehicles and ground-floor valuables above 1.5 m elevation".to_string(),
        ],
    }
}

#[derive(Debug, Deserialize)]
struct PreparednessLlmDraft {
    headline: String,
    vulnerable_groups: Vec<String>,
    safety_actions: Vec<String>,
    uncertainty_note: String,
}

pub struct PreparednessAgent;

impl PreparednessAgent {
    pub async fn run(
        gateway: &AiGatewayClient,
        evidence: &EvidenceAgentOutput,
        shelters: &[ShelterRecord],
    ) -> (PreparednessAgentOutput, Vec<AiInvocationLog>, String) {
        let open_beds: i32 = shelters
            .iter()
            .filter(|s| s.status.eq_ignore_ascii_case("Open"))
            .map(|s| s.available_beds)
            .sum();

        let uncertainty_note = if !evidence.conflicting_sources.is_empty()
            || !evidence.unavailable_sources.is_empty()
            || !evidence.freshness_ok
        {
            format!(
                "Uncertainty advisory: stale={:?}, conflicting={:?}, unavailable={:?}. Guidance below is informational preparedness advice only—not an official municipal evacuation order.",
                evidence.stale_sources,
                evidence.conflicting_sources,
                evidence.unavailable_sources
            )
        } else {
            format!(
                "Preparedness guidance grounded in fresh multi-source observations (confidence {:.1}%). Not an official civil authority evacuation order.",
                evidence.confidence_pct
            )
        };

        let mut out = PreparednessAgentOutput {
            headline: format!("{} Preparedness Guidance — {}", evidence.severity, evidence.sector),
            risk_level: evidence.severity.clone(),
            vulnerable_groups: vec![
                "Ground-floor and basement households in flood-prone sectors".to_string(),
                "Residents requiring powered medical equipment or mobility assistance".to_string(),
                "Older adults and isolated caregivers without private transport".to_string(),
            ],
            safety_actions: vec![
                "Prepare a 72-hour household emergency kit with medications, drinking water, and charged backup power.".to_string(),
                format!("Review nearest open shelters ({} total available beds across {} listed facilities).", open_beds, shelters.len()),
                "Follow official local emergency management broadcasts before relocating; never drive or walk through floodwater.".to_string(),
            ],
            uncertainty_note,
            // Hard invariant: AI agent must NEVER invent an official evacuation order.
            is_official_evacuation_order: false,
            cited_evidence_ids: evidence.source_ids.clone(),
        };

        if gateway.providers().is_empty() {
            return (out, Vec::new(), "rule_engine".to_string());
        }

        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "headline": { "type": "string" },
                "vulnerable_groups": { "type": "array", "items": { "type": "string" } },
                "safety_actions": { "type": "array", "items": { "type": "string" } },
                "uncertainty_note": { "type": "string" }
            },
            "required": ["headline", "vulnerable_groups", "safety_actions", "uncertainty_note"],
            "additionalProperties": false
        });

        let prompt = serde_json::json!({
            "sector": evidence.sector,
            "severity": evidence.severity,
            "confidence_pct": evidence.confidence_pct,
            "freshness_ok": evidence.freshness_ok,
            "conflicts": evidence.conflicting_sources,
            "unavailable_sources": evidence.unavailable_sources,
            "open_shelter_beds": open_beds,
            "summary": evidence.decision_summary,
        })
        .to_string();

        let sys = "You are the RescueMesh Preparedness Agent. Create practical, accessible safety recommendations linked to validated evidence, highlight vulnerable populations, and explicitly state uncertainty. NEVER issue or invent official evacuation orders.";

        match gateway
            .infer_structured::<PreparednessLlmDraft>(
                AgentKind::Preparedness,
                "preparedness_agent_output",
                &schema,
                sys,
                &prompt,
            )
            .await
        {
            Ok(res) => {
                out.headline = res.value.headline;
                if !res.value.vulnerable_groups.is_empty() {
                    out.vulnerable_groups = res.value.vulnerable_groups;
                }
                if !res.value.safety_actions.is_empty() {
                    out.safety_actions = res.value.safety_actions;
                }
                out.uncertainty_note = res.value.uncertainty_note;
                out.is_official_evacuation_order = false;
                (out, res.logs, format!("{}:{}", res.provider, res.model))
            }
            Err((_err, logs)) => (out, logs, "rule_engine_fallback".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rescuemesh_ai_gateway::AiGatewayConfig;

    #[tokio::test]
    async fn never_invents_official_evacuation_order_and_surfaces_uncertainty() {
        let gw = AiGatewayClient::new(AiGatewayConfig::default(), reqwest::Client::new());
        let ev = EvidenceAgentOutput {
            sector: "Sector 7".to_string(),
            severity: "High".to_string(),
            confidence_pct: 64.0,
            source_ids: vec!["ev-1".to_string()],
            conflicting_sources: vec!["OPEN_METEO".to_string()],
            stale_sources: vec![],
            unavailable_sources: vec!["NOAA_NWS".to_string()],
            freshness_ok: false,
            decision_summary: "Mixed signals".to_string(),
        };
        let (out, _logs, mode) = PreparednessAgent::run(&gw, &ev, &[]).await;
        assert_eq!(mode, "rule_engine");
        assert!(!out.is_official_evacuation_order);
        assert!(out.uncertainty_note.contains("not an official"));
        assert_eq!(out.cited_evidence_ids, vec!["ev-1".to_string()]);
    }
}
