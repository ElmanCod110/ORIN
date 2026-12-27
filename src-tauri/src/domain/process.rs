use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub name: String,
    pub cpu_usage_percent: Option<f32>,
    pub memory_bytes: u64,
    pub started_at_epoch_seconds: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotStatus {
    Complete,
    Incomplete,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessSnapshot {
    pub processes: Vec<ProcessInfo>,
    pub status: SnapshotStatus,
    pub message: Option<String>,
}

impl ProcessSnapshot {
    pub fn complete(processes: Vec<ProcessInfo>) -> Self {
        Self { processes, status: SnapshotStatus::Complete, message: None }
    }

    pub fn incomplete(processes: Vec<ProcessInfo>, message: impl Into<String>) -> Self {
        Self { processes, status: SnapshotStatus::Incomplete, message: Some(message.into()) }
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self { processes: Vec::new(), status: SnapshotStatus::Failed, message: Some(message.into()) }
    }

    pub fn is_complete(&self) -> bool {
        self.status == SnapshotStatus::Complete
    }
}
