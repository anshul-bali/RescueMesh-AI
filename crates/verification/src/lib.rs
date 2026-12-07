use rescuemesh_coordination::DispatchProposal;
use rescuemesh_evidence::CorrelatedEvidence;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VerificationReport {
    pub incident_id: String,
    pub passed: bool,
    pub reason: String,
}

pub fn verify_proposal(
    evidence: &CorrelatedEvidence,
    proposal: &DispatchProposal,
) -> VerificationReport {
    let passed = !evidence.source_refs.is_empty() && proposal.requires_human_approval;
    VerificationReport {
        incident_id: proposal.incident_id.clone(),
        passed,
        reason: if passed {
            "Evidence references verified and human sign-off gate enforced".to_string()
        } else {
            "Missing evidence attribution or human sign-off requirement".to_string()
        },
    }
}
