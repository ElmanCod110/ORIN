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
    pub lifecycle_safe: bool,
}

impl ProcessSnapshot {
    pub fn complete(processes: Vec<ProcessInfo>) -> Self {
        let lifecycle_safe = processes
            .iter()
            .all(|process| process.started_at_epoch_seconds > 0);
        let message = (!lifecycle_safe)
            .then(|| "Lifecycle events are withheld because one or more process start times are unavailable.".to_string());
        Self {
            processes,
            status: SnapshotStatus::Complete,
            message,
            lifecycle_safe,
        }
    }

    pub fn incomplete(processes: Vec<ProcessInfo>, message: impl Into<String>) -> Self {
        Self {
            processes,
            status: SnapshotStatus::Incomplete,
            message: Some(message.into()),
            lifecycle_safe: false,
        }
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self {
            processes: Vec::new(),
            status: SnapshotStatus::Failed,
            message: Some(message.into()),
            lifecycle_safe: false,
        }
    }

    pub fn can_reconcile_lifecycle(&self) -> bool {
        self.status == SnapshotStatus::Complete && self.lifecycle_safe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_process_start_time_disables_lifecycle_reconciliation() {
        let snapshot = ProcessSnapshot::complete(vec![ProcessInfo {
            pid: 42,
            parent_pid: None,
            name: "unknown.exe".into(),
            cpu_usage_percent: None,
            memory_bytes: 0,
            started_at_epoch_seconds: 0,
        }]);
        assert_eq!(snapshot.status, SnapshotStatus::Complete);
        assert!(!snapshot.can_reconcile_lifecycle());
        assert!(snapshot.message.is_some());
    }
}
