use rescuemesh_evidence::CorrelatedEvidence;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreparednessAdvisory {
    pub incident_id: String,
    pub headline: String,
    pub checklist_steps: Vec<String>,
}

pub fn draft_advisory(evidence: &CorrelatedEvidence) -> PreparednessAdvisory {
    PreparednessAdvisory {
        incident_id: evidence.incident_id.clone(),
        headline: format!("{} Hazard Preparedness Brief", evidence.severity),
        checklist_steps: vec![
            "Pack 72-hour drinking water and prescription medications".to_string(),
            "Charge emergency power bank and save nearest verified shelter route".to_string(),
            "Move vehicles and ground-floor valuables above 1.5 m elevation".to_string(),
        ],
    }
}
