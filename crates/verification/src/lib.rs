use rescuemesh_ai_gateway::{AgentKind, AiGatewayClient, AiInvocationLog};
use rescuemesh_domain::{EvidenceAgentOutput, VerificationAgentOutput, VerificationOutcome};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VerificationReport {
    pub incident_id: String,
    pub passed: bool,
    pub reason: String,
}

pub fn verify_proposal(
    incident_id: &str,
    has_evidence: bool,
    requires_human_approval: bool,
) -> VerificationReport {
    let passed = has_evidence && requires_human_approval;
    VerificationReport {
        incident_id: incident_id.to_string(),
        passed,
        reason: if passed {
            "Evidence references verified and human sign-off gate enforced".to_string()
        } else {
            "Missing evidence attribution or human sign-off requirement".to_string()
        },
    }
}

#[derive(Clone, Debug)]
pub struct TaskVerificationInput {
    pub task_id: String,
    pub human_approval_recorded: bool,
    pub completion_notes: String,
    pub supplied_evidence_ids: Vec<String>,
    pub has_resource_conflicts: bool,
}

#[derive(Debug, Deserialize)]
struct VerificationLlmReview {
    decision_summary: String,
    follow_up_recommendations: Vec<String>,
}

pub struct VerificationAgent;

impl VerificationAgent {
    pub async fn run(
        gateway: &AiGatewayClient,
        evidence: &EvidenceAgentOutput,
        input: &TaskVerificationInput,
    ) -> (VerificationAgentOutput, Vec<AiInvocationLog>, String) {
        let mut criteria = Vec::new();
        let mut follow_ups = Vec::new();

        let has_notes = input.completion_notes.trim().len() >= 8;
        let has_evidence =
            !input.supplied_evidence_ids.is_empty() || !evidence.source_ids.is_empty();
        let has_conflicts =
            !evidence.conflicting_sources.is_empty() || input.has_resource_conflicts;

        criteria.push(format!(
            "human_approval_recorded={}",
            input.human_approval_recorded
        ));
        criteria.push(format!("completion_notes_sufficient={has_notes}"));
        criteria.push(format!("evidence_attributed={has_evidence}"));
        criteria.push(format!("freshness_ok={}", evidence.freshness_ok));
        criteria.push(format!("conflicts_absent={}", !has_conflicts));

        let outcome = if !input.human_approval_recorded || !has_evidence {
            if !input.human_approval_recorded {
                follow_ups.push("Obtain coordinator/administrator approval record in TASK_APPROVALS before closing.".to_string());
            }
            if !has_evidence {
                follow_ups.push("Attach at least one verified evidence record ID.".to_string());
            }
            VerificationOutcome::Failed
        } else if !has_notes || has_conflicts || !evidence.freshness_ok {
            if !has_notes {
                follow_ups.push("Submit detailed field completion notes (>= 8 chars).".to_string());
            }
            if has_conflicts {
                follow_ups.push(
                    "Resolve conflicting evidence or resource allocation issues.".to_string(),
                );
            }
            if !evidence.freshness_ok {
                follow_ups.push(
                    "Refresh stale environmental observations before final verification."
                        .to_string(),
                );
            }
            VerificationOutcome::Unresolved
        } else {
            VerificationOutcome::Verified
        };

        let passed = outcome == VerificationOutcome::Verified;
        let confidence_pct = match outcome {
            VerificationOutcome::Verified => evidence.confidence_pct.max(85.0),
            VerificationOutcome::Unresolved => (evidence.confidence_pct * 0.7).min(72.0),
            VerificationOutcome::Failed => 20.0,
        };

        let mut out = VerificationAgentOutput {
            task_id: input.task_id.clone(),
            outcome,
            passed,
            confidence_pct,
            criteria_results: criteria.clone(),
            follow_up_recommendations: follow_ups.clone(),
            decision_summary: format!(
                "Verification status for task {}: {:?} ({} criteria evaluated).",
                input.task_id,
                outcome,
                criteria.len()
            ),
        };

        if gateway.providers().is_empty() {
            return (out, Vec::new(), "rule_engine".to_string());
        }

        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "decision_summary": { "type": "string" },
                "follow_up_recommendations": { "type": "array", "items": { "type": "string" } }
            },
            "required": ["decision_summary", "follow_up_recommendations"],
            "additionalProperties": false
        });

        let prompt = serde_json::json!({
            "task_id": input.task_id,
            "outcome": outcome.as_str(),
            "criteria_results": criteria,
            "deterministic_follow_ups": follow_ups,
        })
        .to_string();

        let sys = "You are the RescueMesh Verification Agent. Do not override deterministic verification outcomes (Verified/Unresolved/Failed); summarize criteria alignment and concise follow-up steps.";

        match gateway
            .infer_structured::<VerificationLlmReview>(
                AgentKind::Verification,
                "verification_agent_output",
                &schema,
                sys,
                &prompt,
            )
            .await
        {
            Ok(res) => {
                out.decision_summary = res.value.decision_summary;
                if outcome != VerificationOutcome::Verified
                    && !res.value.follow_up_recommendations.is_empty()
                {
                    out.follow_up_recommendations = res.value.follow_up_recommendations;
                }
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
    async fn enforces_verified_unresolved_and_failed_states() {
        let gw = AiGatewayClient::new(AiGatewayConfig::default(), reqwest::Client::new());
        let ev = EvidenceAgentOutput {
            sector: "Sector 7".to_string(),
            severity: "High".to_string(),
            confidence_pct: 90.0,
            source_ids: vec!["ev-1".to_string()],
            conflicting_sources: vec![],
            stale_sources: vec![],
            unavailable_sources: vec![],
            freshness_ok: true,
            decision_summary: "Fresh".to_string(),
        };

        let failed_in = TaskVerificationInput {
            task_id: "TASK-1".to_string(),
            human_approval_recorded: false,
            completion_notes: "Done".to_string(),
            supplied_evidence_ids: vec!["ev-1".to_string()],
            has_resource_conflicts: false,
        };
        let (res_fail, _, _) = VerificationAgent::run(&gw, &ev, &failed_in).await;
        assert_eq!(res_fail.outcome, VerificationOutcome::Failed);
        assert!(!res_fail.passed);

        let unresolved_in = TaskVerificationInput {
            task_id: "TASK-2".to_string(),
            human_approval_recorded: true,
            completion_notes: "short".to_string(),
            supplied_evidence_ids: vec!["ev-1".to_string()],
            has_resource_conflicts: true,
        };
        let (res_unres, _, _) = VerificationAgent::run(&gw, &ev, &unresolved_in).await;
        assert_eq!(res_unres.outcome, VerificationOutcome::Unresolved);
        assert!(!res_unres.follow_up_recommendations.is_empty());

        let verified_in = TaskVerificationInput {
            task_id: "TASK-3".to_string(),
            human_approval_recorded: true,
            completion_notes: "Levee sandbagging completed and inspected".to_string(),
            supplied_evidence_ids: vec!["ev-1".to_string()],
            has_resource_conflicts: false,
        };
        let (res_ok, _, _) = VerificationAgent::run(&gw, &ev, &verified_in).await;
        assert_eq!(res_ok.outcome, VerificationOutcome::Verified);
        assert!(res_ok.passed);
    }
}
