use crate::{
    commands::{
        CpuCoreDetails, CpuDetails, DiskDetails, MemoryDetails, NetworkDetails, OsDetails,
        SensorDetails, SystemDetails,
    },
    domain::{
        metrics::{MetricStatus, MetricValue, SystemSnapshot},
        process::ProcessInfo,
    },
    AppState,
};
use chrono::Utc;
use std::sync::MutexGuard;
use sysinfo::{Components, Disks, Networks, ProcessRefreshKind, ProcessesToUpdate, System};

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

pub fn collect_top_processes(
    system: &mut MutexGuard<'_, System>,
    limit: usize,
) -> Vec<ProcessInfo> {
    let logical_cores = system.cpus().len().max(1) as f32;
    let mut processes: Vec<ProcessInfo> = system
        .processes()
        .iter()
        .map(|(pid, process)| ProcessInfo {
            pid: pid.as_u32(),
            name: process.name().to_string_lossy().into_owned(),
            cpu_usage_percent: normalize_process_cpu(process.cpu_usage(), logical_cores),
            memory_bytes: process.memory(),
            started_at_epoch_seconds: process.start_time(),
        })
        .collect();

    processes.sort_by(|left, right| right.cpu_usage_percent.total_cmp(&left.cpu_usage_percent));
    processes.truncate(limit);
    processes
}

pub fn collect_all_processes(system: &mut MutexGuard<'_, System>) -> Vec<ProcessInfo> {
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
    collect_top_processes(system, usize::MAX)
}

pub fn collect_system_details(system: &mut MutexGuard<'_, System>) -> SystemDetails {
    // Detailed inventory is on-demand; it never runs on the one-second overview timer.
    system.refresh_cpu_all();
    system.refresh_memory();

    let cpus = system.cpus();
    let first_cpu = cpus.first();
    let cpu_brand = first_cpu
        .map(|cpu| cpu.brand().trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Unavailable")
        .to_string();
    let cpu_vendor = first_cpu
        .map(|cpu| cpu.vendor_id().trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Unavailable")
        .to_string();

    let cores = cpus
        .iter()
        .map(|cpu| CpuCoreDetails {
            name: cpu.name().to_string(),
            brand: cpu.brand().to_string(),
            vendor_id: cpu.vendor_id().to_string(),
            frequency_mhz: cpu.frequency(),
            usage_percent: cpu.cpu_usage(),
        })
        .collect();

    let disks = Disks::new_with_refreshed_list()
        .iter()
        .map(|disk| DiskDetails {
            name: disk.name().to_string_lossy().into_owned(),
            mount_point: disk.mount_point().to_string_lossy().into_owned(),
            file_system: disk.file_system().to_string_lossy().into_owned(),
            total_bytes: disk.total_space(),
            available_bytes: disk.available_space(),
            removable: disk.is_removable(),
        })
        .collect();

    let networks = Networks::new_with_refreshed_list()
        .iter()
        .map(|(name, data)| NetworkDetails {
            name: name.to_string(),
            received_bytes: data.received(),
            transmitted_bytes: data.transmitted(),
            total_received_bytes: data.total_received(),
            total_transmitted_bytes: data.total_transmitted(),
        })
        .collect();

    let sensors = Components::new_with_refreshed_list()
        .iter()
        .map(|sensor| SensorDetails {
            label: sensor.label().to_string(),
            temperature_celsius: sensor.temperature(),
            max_temperature_celsius: sensor.max(),
        })
        .collect();

    SystemDetails {
        collected_at: Utc::now().to_rfc3339(),
        os: OsDetails {
            name: System::name().unwrap_or_else(|| "Unavailable".into()),
            version: System::os_version().unwrap_or_else(|| "Unavailable".into()),
            kernel: System::kernel_version().unwrap_or_else(|| "Unavailable".into()),
            host_name: System::host_name().unwrap_or_else(|| "Unavailable".into()),
            architecture: System::cpu_arch(),
        },
        cpu: CpuDetails {
            brand: cpu_brand,
            vendor_id: cpu_vendor,
            logical_processors: cpus.len(),
            physical_cores: system.physical_core_count(),
            frequency_mhz: first_cpu.map(|cpu| cpu.frequency()).unwrap_or(0),
            usage_percent: system.global_cpu_usage(),
            cores,
        },
        memory: MemoryDetails {
            total_bytes: system.total_memory(),
            used_bytes: system.used_memory(),
            available_bytes: system.available_memory(),
            swap_total_bytes: system.total_swap(),
            swap_used_bytes: system.used_swap(),
        },
        disks,
        networks,
        sensors,
    }
}

fn normalize_process_cpu(raw_percent: f32, logical_cores: f32) -> f32 {
    (raw_percent / logical_cores.max(1.0)).clamp(0.0, 100.0)
}

pub fn lock_system(state: &AppState) -> Result<MutexGuard<'_, System>, String> {
    state
        .system
        .lock()
        .map_err(|_| "System collector lock is unavailable".to_string())
}

#[cfg(test)]
mod tests {
    use super::normalize_process_cpu;

    #[test]
    fn process_cpu_is_normalized_to_total_machine_capacity() {
        assert!((normalize_process_cpu(200.0, 8.0) - 25.0).abs() < f32::EPSILON);
        assert_eq!(normalize_process_cpu(900.0, 4.0), 100.0);
        assert_eq!(normalize_process_cpu(25.0, 0.0), 25.0);
    }
}
