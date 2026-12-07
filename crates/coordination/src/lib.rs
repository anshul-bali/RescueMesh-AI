use rescuemesh_ai_gateway::{AgentKind, AiGatewayClient, AiInvocationLog};
use rescuemesh_domain::{
    AssistanceRequestSummary, CoordinationAgentOutput, EmergencyResourceRecord,
    EvidenceAgentOutput, ProposedTaskDraft, ResponseTeamRecord,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DispatchProposal {
    pub incident_id: String,
    pub proposed_unit: String,
    pub requires_human_approval: bool,
    pub confidence_pct: u8,
}

pub fn draft_proposal(incident_id: &str, confidence_pct: u8, unit: &str) -> DispatchProposal {
    DispatchProposal {
        incident_id: incident_id.to_string(),
        proposed_unit: unit.to_string(),
        requires_human_approval: true,
        confidence_pct,
    }
}

#[derive(Debug, Deserialize)]
struct CoordinationLlmPlan {
    proposed_tasks: Vec<LlmTaskDraft>,
    decision_summary: String,
}

#[derive(Debug, Deserialize)]
struct LlmTaskDraft {
    title: String,
    description: String,
    priority: String,
}

pub struct CoordinationAgent;

impl CoordinationAgent {
    pub async fn run(
        gateway: &AiGatewayClient,
        evidence: &EvidenceAgentOutput,
        assistance_requests: &[AssistanceRequestSummary],
        teams: &[ResponseTeamRecord],
        resources: &[EmergencyResourceRecord],
    ) -> (CoordinationAgentOutput, Vec<AiInvocationLog>, String) {
        let pending_assistance_count = assistance_requests
            .iter()
            .filter(|a| a.status == "queued")
            .count();

        let ready_teams: Vec<&ResponseTeamRecord> = teams
            .iter()
            .filter(|t| t.readiness_status.eq_ignore_ascii_case("ready"))
            .collect();
        let deployed_or_offline: usize = teams.len().saturating_sub(ready_teams.len());

        let mut resource_conflicts = Vec::new();
        if ready_teams.is_empty() && !teams.is_empty() {
            resource_conflicts.push(format!(
                "No response teams currently in 'ready' state ({deployed_or_offline} deployed or offline)"
            ));
        }
        for res in resources {
            if res.quantity_available <= 0 || !res.status.eq_ignore_ascii_case("available") {
                resource_conflicts.push(format!(
                    "Resource {} ({}) depleted or unavailable in {}",
                    res.resource_code, res.resource_type, res.location_sector
                ));
            }
        }

        let priority = match evidence.severity.as_str() {
            "Critical" => "Urgent",
            "High" => "High",
            _ => "Advisory",
        }
        .to_string();

        let selected_team = ready_teams.first().map(|t| t.team_code.clone());
        let selected_team_label = ready_teams
            .first()
            .map(|t| format!("{} ({})", t.team_name, t.team_code))
            .unwrap_or_else(|| "Unassigned — awaiting ready unit".to_string());

        let mut proposed_tasks = vec![ProposedTaskDraft {
            title: format!(
                "{} Field Assessment & Support — {}",
                evidence.severity, evidence.sector
            ),
            description: format!(
                "Proposed assignment: {selected_team_label}. Queued resident assistance requests: {pending_assistance_count}. Conflicts detected: {}. Evidence confidence {:.1}%.",
                resource_conflicts.len(),
                evidence.confidence_pct
            ),
            priority: priority.clone(),
            recommended_team_code: selected_team.clone(),
            requires_human_approval: true,
        }];

        if pending_assistance_count > 0 {
            proposed_tasks.push(ProposedTaskDraft {
                title: format!(
                    "Process {pending_assistance_count} Queued Assistance Requests in {}",
                    evidence.sector
                ),
                description: "Triage queued assistance requests using encrypted coordinator dispatch workflow. Human sign-off mandatory prior to deployment.".to_string(),
                priority,
                recommended_team_code: ready_teams.get(1).or(ready_teams.first()).map(|t| t.team_code.clone()),
                requires_human_approval: true,
            });
        }

        let mut out = CoordinationAgentOutput {
            pending_assistance_count,
            resource_conflicts: resource_conflicts.clone(),
            proposed_tasks,
            requires_human_approval: true,
            decision_summary: format!(
                "Proposed {} coordination task(s) across {} ready team(s); {} conflict(s) detected; human approval mandatory.",
                if pending_assistance_count > 0 { 2 } else { 1 },
                ready_teams.len(),
                resource_conflicts.len()
            ),
        };

        if gateway.providers().is_empty() {
            return (out, Vec::new(), "rule_engine".to_string());
        }

        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "proposed_tasks": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "title": { "type": "string" },
                            "description": { "type": "string" },
                            "priority": { "type": "string" }
                        },
                        "required": ["title", "description", "priority"],
                        "additionalProperties": false
                    }
                },
                "decision_summary": { "type": "string" }
            },
            "required": ["proposed_tasks", "decision_summary"],
            "additionalProperties": false
        });

        // Minimised prompt: only aggregate counts and non-PII unit/resource status.
        let prompt = serde_json::json!({
            "sector": evidence.sector,
            "severity": evidence.severity,
            "pending_assistance_count": pending_assistance_count,
            "ready_teams": ready_teams.iter().map(|t| &t.team_code).collect::<Vec<_>>(),
            "resource_conflicts": resource_conflicts,
            "summary": evidence.decision_summary,
        })
        .to_string();

        let sys = "You are the RescueMesh Coordination Agent. Prioritize incident response tasks strictly within available resources and flag conflicts. Human coordinator approval is mandatory for every operational action.";

        match gateway
            .infer_structured::<CoordinationLlmPlan>(
                AgentKind::Coordination,
                "coordination_agent_output",
                &schema,
                sys,
                &prompt,
            )
            .await
        {
            Ok(res) => {
                if !res.value.proposed_tasks.is_empty() {
                    out.proposed_tasks = res
                        .value
                        .proposed_tasks
                        .into_iter()
                        .take(4)
                        .map(|t| ProposedTaskDraft {
                            title: t.title,
                            description: t.description,
                            priority: match t.priority.as_str() {
                                "Urgent" | "High" | "Advisory" => t.priority,
                                _ => "High".to_string(),
                            },
                            recommended_team_code: selected_team.clone(),
                            // Always enforce human approval regardless of model text.
                            requires_human_approval: true,
                        })
                        .collect();
                }
                out.decision_summary = res.value.decision_summary;
                out.requires_human_approval = true;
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
    async fn detects_resource_conflicts_and_enforces_human_approval() {
        let gw = AiGatewayClient::new(AiGatewayConfig::default(), reqwest::Client::new());
        let ev = EvidenceAgentOutput {
            sector: "Sector 7".to_string(),
            severity: "Critical".to_string(),
            confidence_pct: 90.0,
            source_ids: vec!["ev-1".to_string()],
            conflicting_sources: vec![],
            stale_sources: vec![],
            unavailable_sources: vec![],
            freshness_ok: true,
            decision_summary: "Flood crest".to_string(),
        };
        let teams = vec![ResponseTeamRecord {
            id: "t1".to_string(),
            organisation_id: "org-lower-basin".to_string(),
            team_code: "SW-B4".to_string(),
            team_name: "Swift-Water B4".to_string(),
            capability: "flood_rescue".to_string(),
            readiness_status: "deployed".to_string(),
        }];
        let resources = vec![EmergencyResourceRecord {
            id: "r1".to_string(),
            organisation_id: "org-lower-basin".to_string(),
            resource_code: "PUMP-1".to_string(),
            resource_type: "dewatering_pump".to_string(),
            quantity_available: 0,
            location_sector: "Sector 7".to_string(),
            status: "depleted".to_string(),
        }];

        let (out, _, _) = CoordinationAgent::run(&gw, &ev, &[], &teams, &resources).await;
        assert!(out.requires_human_approval);
        assert_eq!(out.resource_conflicts.len(), 2);
        assert!(out.proposed_tasks.iter().all(|t| t.requires_human_approval));
    }
}
