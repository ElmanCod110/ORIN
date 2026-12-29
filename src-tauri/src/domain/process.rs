use serde::Serialize;
use std::time::{Duration, Instant};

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
    pub observed_at: String,
    pub sample_interval_ms: Option<u64>,
    pub boot_time_epoch_seconds: Option<u64>,
}

impl ProcessInfo {
    pub fn has_stable_identity(&self) -> bool {
        if self.started_at_epoch_seconds > 0 || matches!(self.pid, 0 | 4) {
            return true;
        }

        // These protected Windows processes may deny creation-time access under
        // normal user privileges and are not ordinary restartable applications.
        [
            "csrss.exe",
            "lsass.exe",
            "smss.exe",
            "secure system",
            "registry",
            "memory compression",
            "memcompression",
        ]
        .iter()
        .any(|name| self.name.eq_ignore_ascii_case(name))
    }
}

#[derive(Debug, Default)]
pub struct ProcessSamplingState {
    previous: Option<Instant>,
}

impl ProcessSamplingState {
    /// Track every sysinfo process refresh, including incomplete snapshots and retries.
    /// sysinfo needs at least 200 ms between CPU refreshes for a meaningful delta.
    pub fn record_refresh(&mut self, now: Instant) -> Option<u64> {
        let previous = self.previous.replace(now)?;
        let elapsed = now.checked_duration_since(previous)?;
        if !(Duration::from_millis(200)..=Duration::from_secs(5)).contains(&elapsed) {
            return None;
        }
        Some(elapsed.as_millis().min(u128::from(u64::MAX)) as u64)
    }
}

impl ProcessSnapshot {
    pub fn complete(processes: Vec<ProcessInfo>) -> Self {
        // Windows reserves PID 0 for the synthetic Idle process and PID 4 for
        // System. Other protected Windows processes may also deny creation-time access.
        // Their fixed kernel roles or protected identities are safe to track by PID/name.
        let lifecycle_safe = processes.iter().all(ProcessInfo::has_stable_identity);
        let message = (!lifecycle_safe).then_some(
            "Lifecycle events for processes without a reliable identity are withheld.".to_string(),
        );
        Self {
            processes,
            status: SnapshotStatus::Complete,
            message,
            lifecycle_safe,
            observed_at: String::new(),
            sample_interval_ms: None,
            boot_time_epoch_seconds: None,
        }
    }

    pub fn incomplete(processes: Vec<ProcessInfo>, message: impl Into<String>) -> Self {
        Self {
            processes,
            status: SnapshotStatus::Incomplete,
            message: Some(message.into()),
            lifecycle_safe: false,
            observed_at: String::new(),
            sample_interval_ms: None,
            boot_time_epoch_seconds: None,
        }
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self {
            processes: Vec::new(),
            status: SnapshotStatus::Failed,
            message: Some(message.into()),
            lifecycle_safe: false,
            observed_at: String::new(),
            sample_interval_ms: None,
            boot_time_epoch_seconds: None,
        }
    }

    pub fn is_complete(&self) -> bool {
        self.status == SnapshotStatus::Complete
    }

    pub fn with_sampling(mut self, observed_at: String, sample_interval_ms: Option<u64>) -> Self {
        self.observed_at = observed_at;
        self.sample_interval_ms = sample_interval_ms;
        self
    }

    pub fn with_boot_time(mut self, boot_time_epoch_seconds: Option<u64>) -> Self {
        self.boot_time_epoch_seconds = boot_time_epoch_seconds;
        self
    }

    pub fn can_reconcile_lifecycle(&self) -> bool {
        self.status == SnapshotStatus::Complete
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_snapshot_has_explicit_empty_sampling_metadata() {
        let snapshot = ProcessSnapshot::failed("collector unavailable");
        assert_eq!(snapshot.status, SnapshotStatus::Failed);
        assert!(snapshot.processes.is_empty());
        assert_eq!(snapshot.observed_at, "");
        assert_eq!(snapshot.sample_interval_ms, None);
        assert!(!snapshot.can_reconcile_lifecycle());
    }

    #[test]
    fn reserved_windows_kernel_pids_are_stable_without_creation_times() {
        let idle = ProcessInfo {
            pid: 0,
            parent_pid: None,
            name: "System Idle Process".into(),
            cpu_usage_percent: None,
            memory_bytes: 0,
            started_at_epoch_seconds: 0,
        };
        let system = ProcessInfo {
            pid: 4,
            parent_pid: None,
            name: "System".into(),
            cpu_usage_percent: None,
            memory_bytes: 0,
            started_at_epoch_seconds: 0,
        };

        let csrss = ProcessInfo {
            pid: 896,
            parent_pid: None,
            name: "csrss.exe".into(),
            cpu_usage_percent: None,
            memory_bytes: 0,
            started_at_epoch_seconds: 0,
        };
        let registry = ProcessInfo {
            pid: 164,
            parent_pid: None,
            name: "Registry".into(),
            cpu_usage_percent: None,
            memory_bytes: 0,
            started_at_epoch_seconds: 0,
        };

        let snapshot = ProcessSnapshot::complete(vec![idle, system, csrss, registry]);
        assert!(snapshot.can_reconcile_lifecycle());
    }

    #[test]
    fn unknown_process_identity_is_withheld_without_blocking_complete_snapshot() {
        let snapshot = ProcessSnapshot::complete(vec![ProcessInfo {
            pid: 42,
            parent_pid: None,
            name: "unknown.exe".into(),
            cpu_usage_percent: None,
            memory_bytes: 0,
            started_at_epoch_seconds: 0,
        }]);
        assert_eq!(snapshot.status, SnapshotStatus::Complete);
        assert!(!snapshot.lifecycle_safe);
        assert!(snapshot.can_reconcile_lifecycle());
        assert!(snapshot.message.is_some());
    }
}

#[cfg(test)]
mod sampling_tests {
    use super::ProcessSamplingState;
    use std::time::{Duration, Instant};

    #[test]
    fn process_sampling_interval_uses_monotonic_time() {
        let start = Instant::now();
        let mut sampling = ProcessSamplingState::default();
        assert_eq!(sampling.record_refresh(start), None);
        assert_eq!(
            sampling.record_refresh(start + Duration::from_millis(2100)),
            Some(2100)
        );
    }

    #[test]
    fn process_cpu_samples_shorter_than_sysinfo_minimum_are_unavailable() {
        let start = Instant::now();
        let mut sampling = ProcessSamplingState::default();
        assert_eq!(sampling.record_refresh(start), None);
        assert_eq!(
            sampling.record_refresh(start + Duration::from_millis(150)),
            None
        );
        assert_eq!(
            sampling.record_refresh(start + Duration::from_millis(400)),
            Some(250)
        );
    }

    #[test]
    fn long_process_sampling_gap_requires_a_new_baseline() {
        let start = Instant::now();
        let mut sampling = ProcessSamplingState::default();
        assert_eq!(sampling.record_refresh(start), None);
        assert_eq!(
            sampling.record_refresh(start + Duration::from_secs(30)),
            None
        );
        assert_eq!(
            sampling.record_refresh(start + Duration::from_secs(32)),
            Some(2_000)
        );
    }

    #[test]
    fn zero_elapsed_process_sample_is_unavailable() {
        let now = Instant::now();
        let mut sampling = ProcessSamplingState::default();
        sampling.record_refresh(now);
        assert_eq!(sampling.record_refresh(now), None);
    }
}
