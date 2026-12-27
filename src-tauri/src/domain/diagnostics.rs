#[derive(Debug, Clone)]
pub struct WindowsDiagnosticEvent {
    pub channel: String,
    pub record_id: u64,
    pub occurred_at: String,
    pub provider: String,
    pub event_id: u32,
    pub kind: String,
    pub severity: String,
    pub summary: String,
    pub detail: String,
}
