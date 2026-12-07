use rescuemesh_ai_gateway::AiGatewayClient;
use rescuemesh_coordination::{draft_proposal, DispatchProposal};
use rescuemesh_evidence::{correlate_reading, CorrelatedEvidence};
use rescuemesh_preparedness::{draft_advisory, PreparednessAdvisory};
use rescuemesh_verification::{verify_proposal, VerificationReport};
use rescuemesh_weather::HydroWeatherReading;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct PipelineRunResult {
    pub evidence: CorrelatedEvidence,
    pub advisory: PreparednessAdvisory,
    pub proposal: DispatchProposal,
    pub verification: VerificationReport,
}

pub struct AgentOrchestrator {
    pub gateway: AiGatewayClient,
}

impl AgentOrchestrator {
    pub fn new(gateway: AiGatewayClient) -> Self {
        Self { gateway }
    }

    pub fn evaluate_reading(
        &self,
        incident_id: &str,
        reading: &HydroWeatherReading,
    ) -> PipelineRunResult {
        let evidence = correlate_reading(incident_id, reading);
        let advisory = draft_advisory(&evidence);
        let proposal = draft_proposal(&evidence, "Swift-Water Unit B4");
        let verification = verify_proposal(&evidence, &proposal);
        PipelineRunResult {
            evidence,
            advisory,
            proposal,
            verification,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rescuemesh_ai_gateway::AiGatewayConfig;

    #[test]
    fn four_agent_pipeline_enforces_human_gate() {
        let gateway = AiGatewayClient::new(
            AiGatewayConfig {
                gemini_api_key: None,
                groq_api_key: None,
                openrouter_api_key: None,
            },
            reqwest::Client::new(),
        );
        let orchestrator = AgentOrchestrator::new(gateway);
        let result = orchestrator.evaluate_reading(
            "INC-0841",
            &HydroWeatherReading {
                station_id: "RG-402".to_string(),
                sector: "Sector 7".to_string(),
                water_level_m: 4.82,
                rainfall_mm_hr: 38.0,
                wind_kmh: 34.0,
                observed_utc: "2026-12-07T02:10:00Z".to_string(),
            },
        );
        assert_eq!(result.evidence.severity, "Critical");
        assert!(result.proposal.requires_human_approval);
        assert!(result.verification.passed);
    }
}
