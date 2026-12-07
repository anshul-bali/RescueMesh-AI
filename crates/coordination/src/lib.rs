use rescuemesh_evidence::CorrelatedEvidence;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DispatchProposal {
    pub incident_id: String,
    pub proposed_unit: String,
    pub requires_human_approval: bool,
    pub confidence_pct: u8,
}

pub fn draft_proposal(evidence: &CorrelatedEvidence, unit: &str) -> DispatchProposal {
    DispatchProposal {
        incident_id: evidence.incident_id.clone(),
        proposed_unit: unit.to_string(),
        requires_human_approval: true,
        confidence_pct: evidence.confidence_pct,
    }
}
