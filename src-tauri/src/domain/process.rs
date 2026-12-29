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

const CPU_TELEMETRY_LIMIT: usize = 8;
const MEMORY_TELEMETRY_LIMIT: usize = 8;
const MEMORY_TELEMETRY_MIN_BYTES: u64 = 64 * 1024 * 1024;

/// Select a bounded set of processes that provide useful CPU or memory evidence.
///
/// CPU and memory are independent signals: a process can retain a large working set
/// while using almost no CPU. Missing CPU readings remain missing; they are never
/// converted to zero just to make the sample fit the storage schema.
pub fn telemetry_candidates(processes: &[ProcessInfo]) -> Vec<&ProcessInfo> {
    let mut selected = Vec::with_capacity(CPU_TELEMETRY_LIMIT + MEMORY_TELEMETRY_LIMIT);

    let mut cpu_candidates: Vec<&ProcessInfo> = processes
        .iter()
        .filter(|process| {
            process.has_stable_identity()
                && process
                    .cpu_usage_percent
                    .is_some_and(|usage| usage.is_finite() && (1.0..=100.0).contains(&usage))
        })
        .collect();
    cpu_candidates.sort_by(|left, right| {
        right
            .cpu_usage_percent
            .unwrap_or_default()
            .total_cmp(&left.cpu_usage_percent.unwrap_or_default())
            .then_with(|| left.pid.cmp(&right.pid))
    });
    selected.extend(cpu_candidates.into_iter().take(CPU_TELEMETRY_LIMIT));

    let mut memory_candidates: Vec<&ProcessInfo> = processes
        .iter()
        .filter(|process| {
            process.has_stable_identity() && process.memory_bytes >= MEMORY_TELEMETRY_MIN_BYTES
        })
        .collect();
    memory_candidates.sort_by(|left, right| {
        right
            .memory_bytes
            .cmp(&left.memory_bytes)
            .then_with(|| left.pid.cmp(&right.pid))
    });

    for process in memory_candidates.into_iter().take(MEMORY_TELEMETRY_LIMIT) {
        let already_selected = selected.iter().any(|selected| {
            selected.pid == process.pid
                && selected.started_at_epoch_seconds == process.started_at_epoch_seconds
        });
        if !already_selected {
            selected.push(process);
        }
    }

    selected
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

#[cfg(test)]
mod telemetry_selection_tests {
    use super::{telemetry_candidates, ProcessInfo};

    fn process(pid: u32, cpu: Option<f32>, memory_bytes: u64) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent_pid: None,
            name: format!("process-{pid}.exe"),
            cpu_usage_percent: cpu,
            memory_bytes,
            started_at_epoch_seconds: 1_000 + u64::from(pid),
        }
    }

    #[test]
    fn memory_heavy_processes_are_sampled_even_without_a_cpu_reading() {
        let processes = vec![
            process(10, None, 300 * 1024 * 1024),
            process(11, Some(0.5), 180 * 1024 * 1024),
            process(12, Some(22.0), 40 * 1024 * 1024),
        ];

        let selected = telemetry_candidates(&processes);
        assert_eq!(selected.len(), 2);
        assert!(selected.iter().any(|item| item.pid == 10));
        assert!(selected.iter().any(|item| item.pid == 12));
        assert_eq!(
            selected
                .iter()
                .find(|item| item.pid == 10)
                .unwrap()
                .cpu_usage_percent,
            None
        );
    }

    #[test]
    fn processes_selected_by_both_signals_are_stored_once() {
        let processes = vec![
            process(20, Some(35.0), 512 * 1024 * 1024),
            process(21, Some(18.0), 32 * 1024 * 1024),
        ];

        let selected = telemetry_candidates(&processes);
        assert_eq!(selected.len(), 2);
        assert_eq!(selected.iter().filter(|item| item.pid == 20).count(), 1);
    }

    #[test]
    fn low_signal_processes_are_not_added_to_the_history_set() {
        let processes = vec![
            process(30, Some(0.9), 12 * 1024 * 1024),
            process(31, None, 24 * 1024 * 1024),
        ];

        assert!(telemetry_candidates(&processes).is_empty());
    }
}
