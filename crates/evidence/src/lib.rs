use rescuemesh_weather::{assess_flood_threshold, HydroWeatherReading};
use serde::{Deserialize, Serialize};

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
