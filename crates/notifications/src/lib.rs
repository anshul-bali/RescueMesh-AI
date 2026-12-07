use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum NotificationChannel {
    Sms,
    Push,
    Email,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdvisoryDispatch {
    pub channel: NotificationChannel,
    pub recipient_group: String,
    pub severity: String,
    pub message: String,
}
