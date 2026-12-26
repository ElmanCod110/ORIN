use crate::{
    domain::{
        metrics::{MetricStatus, MetricValue, SystemSnapshot},
        process::ProcessInfo,
    },
    AppState,
};
use chrono::Utc;
use std::sync::MutexGuard;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

pub fn collect_snapshot(system: &mut MutexGuard<'_, System>) -> SystemSnapshot {
    system.refresh_cpu_usage();
    system.refresh_memory();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );

    let memory_total = system.total_memory();
    let memory_used = system.used_memory();
    let memory_usage = if memory_total > 0 {
        MetricValue::available(memory_used as f64 / memory_total as f64 * 100.0, "%")
    } else {
        MetricValue {
            value: None,
            unit: "%",
            status: MetricStatus::Unavailable,
        }
    };

    SystemSnapshot {
        schema_version: 1,
        observed_at: Utc::now().to_rfc3339(),
        cpu_usage_percent: MetricValue::available(system.global_cpu_usage() as f64, "%"),
        memory_total_bytes: memory_total,
        memory_used_bytes: memory_used,
        memory_usage_percent: memory_usage,
        process_count: system.processes().len(),
    }
}

pub fn collect_processes(system: &mut MutexGuard<'_, System>) -> Vec<ProcessInfo> {
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );

    let mut processes: Vec<ProcessInfo> = system
        .processes()
        .iter()
        .map(|(pid, process)| ProcessInfo {
            pid: pid.as_u32(),
            name: process.name().to_string_lossy().into_owned(),
            cpu_usage_percent: process.cpu_usage(),
            memory_bytes: process.memory(),
            started_at_epoch_seconds: process.start_time(),
        })
        .collect();

    processes.sort_by(|left, right| {
        right.cpu_usage_percent.total_cmp(&left.cpu_usage_percent)
    });
    processes
}

pub fn lock_system(state: &AppState) -> Result<MutexGuard<'_, System>, String> {
    state
        .system
        .lock()
        .map_err(|_| "System collector lock is unavailable".to_string())
}