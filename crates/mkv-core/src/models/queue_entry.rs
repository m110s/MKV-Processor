use super::AppState;

#[derive(Debug, Clone)]
pub struct QueueEntry {
    pub state_snapshot: AppState,
    pub display_name: String,
    pub operation_label: String,
    pub status: QueueStatus,
    pub error_message: Option<String>,
    pub processing_time: Option<String>,
    pub processing_duration_secs: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum QueueStatus {
    Pending,
    Processing,
    Completed,
    Failed,
}
