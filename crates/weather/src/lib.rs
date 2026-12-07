use serde::{Deserialize, Serialize};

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
