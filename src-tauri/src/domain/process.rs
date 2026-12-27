use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub name: String,
    pub cpu_usage_percent: f32,
    pub memory_bytes: u64,
    pub started_at_epoch_seconds: u64,
}
