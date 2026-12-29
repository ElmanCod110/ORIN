pub mod diagnostics;

use crate::{
    commands::{
        BiosDetails, ComputerDetails, CpuCoreDetails, CpuDetails, DiskDetails, GraphicsDetails,
        MemoryDetails, MemoryModuleDetails, MotherboardDetails, NetworkDetails, OsDetails,
        PhysicalDiskDetails, ProcessorPackageDetails, SensorDetails, SystemDetails,
        WmiHardwareDetails,
    },
    domain::{
        cpu::{CpuTimes, CpuUsageTracker},
        metrics::{MetricStatus, MetricValue, SystemSnapshot},
        process::{ProcessInfo, ProcessSamplingState, ProcessSnapshot},
    },
    AppState,
};
use chrono::Utc;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CpuSourceError {
    UnsupportedProcessorGroups,
    ApiFailure,
}

#[cfg(target_os = "windows")]
#[repr(C)]
#[derive(Default)]
struct FileTime {
    low: u32,
    high: u32,
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GetActiveProcessorCount(group_number: u16) -> u32;
    fn GetTickCount64() -> u64;
}

#[cfg(target_os = "windows")]
fn windows_boot_time_epoch_seconds() -> Option<u64> {
    use std::time::{SystemTime, UNIX_EPOCH};

    let uptime_ms = unsafe { GetTickCount64() };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(now.saturating_sub(uptime_ms / 1000))
}

#[cfg(target_os = "windows")]
fn validate_processor_group_count(processor_count: u32) -> Result<(), CpuSourceError> {
    if processor_count == 0 {
        Err(CpuSourceError::ApiFailure)
    } else if processor_count > 64 {
        Err(CpuSourceError::UnsupportedProcessorGroups)
    } else {
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn read_system_cpu_times() -> Result<CpuTimes, CpuSourceError> {
    // GetSystemTimes aggregates all processors only when the machine has at most 64.
    // Above that, it reports the calling processor group, which is not a machine-wide total.
    const ALL_PROCESSOR_GROUPS: u16 = 0xffff;
    let processor_count = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    validate_processor_group_count(processor_count)?;

    let (mut idle, mut kernel, mut user) = (
        FileTime::default(),
        FileTime::default(),
        FileTime::default(),
    );
    let succeeded = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if succeeded == 0 {
        return Err(CpuSourceError::ApiFailure);
    }
    let to_u64 = |time: FileTime| (u64::from(time.high) << 32) | u64::from(time.low);
    Ok(CpuTimes {
        idle: to_u64(idle),
        kernel: to_u64(kernel),
        user: to_u64(user),
    })
}

#[cfg(not(target_os = "windows"))]
fn read_system_cpu_times() -> Result<CpuTimes, CpuSourceError> {
    Err(CpuSourceError::UnsupportedProcessorGroups)
}

fn collect_cpu_metric(tracker: &mut CpuUsageTracker) -> (MetricValue, Option<u64>) {
    match read_system_cpu_times() {
        Ok(times) => match tracker.observe(times, Instant::now()) {
            Some(reading) => (
                MetricValue::available(reading.utilization_percent, "%"),
                Some(reading.interval_ms),
            ),
            None => (MetricValue::unavailable("%"), None),
        },
        Err(CpuSourceError::UnsupportedProcessorGroups) => {
            tracker.reset();
            (MetricValue::unsupported("%"), None)
        }
        Err(CpuSourceError::ApiFailure) => {
            tracker.reset();
            (MetricValue::error("%"), None)
        }
    }
}
#[cfg(target_os = "windows")]
use serde::Deserialize;
use std::{
    sync::MutexGuard,
    time::{Duration, Instant},
};
use sysinfo::{
    Components, CpuRefreshKind, Disks, Networks, ProcessRefreshKind, ProcessesToUpdate, System,
};
#[cfg(target_os = "windows")]
use wmi::WMIConnection;

pub fn collect_snapshot(
    system: &mut MutexGuard<'_, System>,
    cpu_tracker: &mut CpuUsageTracker,
) -> SystemSnapshot {
    system.refresh_memory();
    let (cpu_usage_percent, cpu_sample_interval_ms) = collect_cpu_metric(cpu_tracker);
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
        cpu_usage_percent,
        cpu_sample_interval_ms,
        memory_total_bytes: memory_total,
        memory_used_bytes: memory_used,
        memory_usage_percent: memory_usage,
        process_count: system.processes().len(),
    }
}

#[cfg(target_os = "windows")]
#[link(name = "psapi")]
extern "system" {
    fn EnumProcesses(process_ids: *mut u32, bytes: u32, bytes_returned: *mut u32) -> i32;
}

#[cfg(target_os = "windows")]
fn enumerate_process_ids() -> Result<Vec<u32>, String> {
    let mut buffer = vec![0_u32; 4096];
    loop {
        let byte_capacity = u32::try_from(buffer.len() * std::mem::size_of::<u32>())
            .map_err(|_| "Process enumeration buffer exceeded the Windows API limit".to_string())?;
        let mut bytes_returned = 0_u32;
        let succeeded =
            unsafe { EnumProcesses(buffer.as_mut_ptr(), byte_capacity, &mut bytes_returned) };
        if succeeded == 0 {
            return Err("Windows process enumeration failed".to_string());
        }
        if bytes_returned % std::mem::size_of::<u32>() as u32 != 0 {
            return Err("Windows returned an invalid process enumeration size".to_string());
        }
        let count = bytes_returned as usize / std::mem::size_of::<u32>();
        if count < buffer.len() {
            buffer.truncate(count);
            buffer.retain(|pid| *pid != 0);
            buffer.sort_unstable();
            buffer.dedup();
            return Ok(buffer);
        }
        if buffer.len() >= 1_000_000 {
            return Err("Windows process enumeration exceeded the safety limit".to_string());
        }
        buffer.resize(buffer.len().saturating_mul(2), 0);
    }
}

fn normalize_process_cpu(raw_percent: f32, logical_cores: usize) -> Option<f32> {
    if !raw_percent.is_finite() || raw_percent < 0.0 || logical_cores == 0 {
        return None;
    }
    let normalized = raw_percent / logical_cores as f32;
    if !normalized.is_finite() || normalized < 0.0 || normalized > 100.5 {
        return None;
    }
    Some(normalized.min(100.0))
}

#[cfg(target_os = "windows")]
pub fn collect_all_processes(
    system: &mut MutexGuard<'_, System>,
    sampling: &mut ProcessSamplingState,
) -> ProcessSnapshot {
    use sysinfo::Pid;

    // sysinfo computes per-process CPU as a percentage of its own CPU list.
    // Initialize that list before refreshing processes; System::new() starts with it empty.
    if system.cpus().is_empty() {
        system.refresh_cpu_list(CpuRefreshKind::nothing());
    }
    let logical_cores = system.cpus().len();
    let boot_time_epoch_seconds = windows_boot_time_epoch_seconds();

    let mut last_partial = Vec::new();
    let mut last_error = "Windows process snapshot could not be completed".to_string();
    let mut had_process_refresh = false;
    let mut had_successful_enumeration = false;

    // Retry once when the process set changes during enumeration and detail collection.
    for _attempt in 0..2 {
        let process_ids = match enumerate_process_ids() {
            Ok(ids) if !ids.is_empty() => {
                had_successful_enumeration = true;
                ids
            }
            Ok(_) => {
                last_error = "Windows returned an empty process list".to_string();
                continue;
            }
            Err(error) => {
                last_error = error;
                continue;
            }
        };
        let pids: Vec<Pid> = process_ids.iter().copied().map(Pid::from_u32).collect();
        // sysinfo timestamps CPU deltas at the beginning of each refresh.
        let refresh_started_at = Instant::now();
        let updated = system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&pids),
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        // Advance the sampling clock for every sysinfo refresh, even if this snapshot
        // later proves incomplete. A retry is withheld as CPU evidence because sysinfo's
        // per-process baselines may now cover different intervals.
        let measured_interval_ms = sampling.record_refresh(refresh_started_at);
        let sample_interval_ms = if had_process_refresh {
            None
        } else {
            measured_interval_ms
        };
        had_process_refresh = true;

        let mut processes: Vec<ProcessInfo> = pids
            .iter()
            .filter_map(|pid| {
                let process = system.process(*pid)?;
                Some(ProcessInfo {
                    pid: pid.as_u32(),
                    parent_pid: process.parent().map(|parent| parent.as_u32()),
                    name: match pid.as_u32() {
                        0 => "System Idle Process".to_string(),
                        4 => "System".to_string(),
                        _ => process.name().to_string_lossy().into_owned(),
                    },
                    // PID 0 represents idle CPU capacity, not work performed by a process.
                    // Keep it visible but never attribute its idle percentage as process load.
                    cpu_usage_percent: if pid.as_u32() == 0 {
                        None
                    } else {
                        sample_interval_ms
                            .and_then(|_| normalize_process_cpu(process.cpu_usage(), logical_cores))
                    },
                    memory_bytes: process.memory(),
                    started_at_epoch_seconds: process.start_time(),
                })
            })
            .collect();

        processes.sort_by(|left, right| {
            right
                .cpu_usage_percent
                .unwrap_or(-1.0)
                .total_cmp(&left.cpu_usage_percent.unwrap_or(-1.0))
        });
        let resolved = processes.len();
        last_partial = processes;

        let after_ids = match enumerate_process_ids() {
            Ok(ids) => ids,
            Err(error) => {
                last_error =
                    format!("Unable to verify the process snapshot after refresh: {error}");
                continue;
            }
        };
        let process_set_stable = after_ids == process_ids;

        if updated == pids.len() && resolved == pids.len() && process_set_stable {
            let observed_at = Utc::now().to_rfc3339();
            return ProcessSnapshot::complete(last_partial)
                .with_sampling(observed_at, sample_interval_ms)
                .with_boot_time(boot_time_epoch_seconds);
        }

        last_error = format!(
            "Process snapshot was incomplete: Windows enumerated {} processes, sysinfo refreshed {} and resolved {}; process set stable: {}. Lifecycle events were not updated.",
            pids.len(),
            updated,
            resolved,
            process_set_stable
        );
    }

    if had_successful_enumeration {
        ProcessSnapshot::incomplete(last_partial, last_error)
    } else {
        ProcessSnapshot::failed(last_error)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn collect_all_processes(
    _system: &mut MutexGuard<'_, System>,
    _sampling: &mut ProcessSamplingState,
) -> ProcessSnapshot {
    ProcessSnapshot::failed("Process collection is supported only by the Windows backend")
}

pub fn collect_system_details(
    system: &mut MutexGuard<'_, System>,
    cpu_tracker: &mut CpuUsageTracker,
) -> SystemDetails {
    // Detailed inventory is on-demand; it never runs on the one-second overview timer.
    if system.cpus().is_empty() {
        system.refresh_cpu_list(CpuRefreshKind::nothing());
    }
    system.refresh_cpu_all();
    // Details and resource-inspector reads must not consume the dashboard sampling
    // baseline. They reuse a recent dashboard reading or report it unavailable.
    let cpu_usage = cpu_tracker
        .latest_reading(Instant::now(), Duration::from_secs(2))
        .map(|reading| MetricValue::available(reading.utilization_percent, "%"))
        .unwrap_or_else(|| MetricValue::unavailable("%"));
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
            usage_percent: cpu_usage.value,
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
        wmi: collect_wmi_hardware(),
    }
}

pub fn lock_system(state: &AppState) -> Result<MutexGuard<'_, System>, String> {
    state
        .system
        .lock()
        .map_err(|_| "System collector lock is unavailable".to_string())
}

#[cfg(target_os = "windows")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WmiComputer {
    manufacturer: Option<String>,
    model: Option<String>,
    system_type: Option<String>,
}

#[cfg(target_os = "windows")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WmiBoard {
    manufacturer: Option<String>,
    product: Option<String>,
    version: Option<String>,
}

#[cfg(target_os = "windows")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WmiBios {
    manufacturer: Option<String>,
    #[serde(rename = "SMBIOSBIOSVersion")]
    smbios_bios_version: Option<String>,
    version: Option<String>,
    release_date: Option<String>,
}

#[cfg(target_os = "windows")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WmiProcessor {
    name: Option<String>,
    manufacturer: Option<String>,
    socket_designation: Option<String>,
    number_of_cores: Option<u32>,
    number_of_logical_processors: Option<u32>,
    max_clock_speed: Option<u32>,
    current_clock_speed: Option<u32>,
    l2_cache_size: Option<u32>,
    l3_cache_size: Option<u32>,
}

#[cfg(target_os = "windows")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WmiGraphics {
    name: Option<String>,
    video_processor: Option<String>,
    driver_version: Option<String>,
    adapter_ram: Option<u32>,
    current_horizontal_resolution: Option<u32>,
    current_vertical_resolution: Option<u32>,
    current_refresh_rate: Option<u32>,
}

#[cfg(target_os = "windows")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WmiPhysicalDisk {
    model: Option<String>,
    manufacturer: Option<String>,
    interface_type: Option<String>,
    media_type: Option<String>,
    firmware_revision: Option<String>,
    size: Option<u64>,
}

#[cfg(target_os = "windows")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WmiMemoryModule {
    capacity: Option<u64>,
    manufacturer: Option<String>,
    part_number: Option<String>,
    device_locator: Option<String>,
    bank_label: Option<String>,
    speed: Option<u32>,
    configured_clock_speed: Option<u32>,
    form_factor: Option<u16>,
}

#[cfg(target_os = "windows")]
fn collect_wmi_hardware() -> WmiHardwareDetails {
    let connection = match WMIConnection::new() {
        Ok(connection) => connection,
        Err(_) => {
            return WmiHardwareDetails {
                status: "UNAVAILABLE".into(),
                ..WmiHardwareDetails::default()
            };
        }
    };

    let computer = connection
        .raw_query::<WmiComputer>(
            "SELECT Manufacturer, Model, SystemType FROM Win32_ComputerSystem",
        )
        .ok()
        .and_then(|mut rows| rows.pop())
        .map(|row| ComputerDetails {
            manufacturer: row.manufacturer,
            model: row.model,
            system_type: row.system_type,
        });

    let motherboard = connection
        .raw_query::<WmiBoard>("SELECT Manufacturer, Product, Version FROM Win32_BaseBoard")
        .ok()
        .and_then(|mut rows| rows.pop())
        .map(|row| MotherboardDetails {
            manufacturer: row.manufacturer,
            product: row.product,
            version: row.version,
        });

    let bios = connection
        .raw_query::<WmiBios>(
            "SELECT Manufacturer, SMBIOSBIOSVersion, Version, ReleaseDate FROM Win32_BIOS",
        )
        .ok()
        .and_then(|mut rows| rows.pop())
        .map(|row| BiosDetails {
            manufacturer: row.manufacturer,
            version: row.smbios_bios_version.or(row.version),
            release_date: row.release_date,
        });

    let processors = connection
        .raw_query::<WmiProcessor>("SELECT Name, Manufacturer, SocketDesignation, NumberOfCores, NumberOfLogicalProcessors, MaxClockSpeed, CurrentClockSpeed, L2CacheSize, L3CacheSize FROM Win32_Processor")
        .unwrap_or_default()
        .into_iter()
        .map(|row| ProcessorPackageDetails {
            name: row.name,
            manufacturer: row.manufacturer,
            socket: row.socket_designation,
            cores: row.number_of_cores,
            logical_processors: row.number_of_logical_processors,
            max_clock_mhz: row.max_clock_speed,
            current_clock_mhz: row.current_clock_speed,
            l2_cache_kb: row.l2_cache_size,
            l3_cache_kb: row.l3_cache_size,
        })
        .collect::<Vec<_>>();

    let graphics = connection
        .raw_query::<WmiGraphics>("SELECT Name, VideoProcessor, DriverVersion, AdapterRAM, CurrentHorizontalResolution, CurrentVerticalResolution, CurrentRefreshRate FROM Win32_VideoController")
        .unwrap_or_default()
        .into_iter()
        .map(|row| GraphicsDetails {
            name: row.name,
            video_processor: row.video_processor,
            driver_version: row.driver_version,
            adapter_memory_bytes: row.adapter_ram.map(u64::from),
            resolution: match (row.current_horizontal_resolution, row.current_vertical_resolution) {
                (Some(width), Some(height)) => Some(format!("{width} × {height}")),
                _ => None,
            },
            refresh_rate_hz: row.current_refresh_rate,
        })
        .collect::<Vec<_>>();

    let disk_devices = connection
        .raw_query::<WmiPhysicalDisk>("SELECT Model, Manufacturer, InterfaceType, MediaType, FirmwareRevision, Size FROM Win32_DiskDrive")
        .unwrap_or_default()
        .into_iter()
        .map(|row| PhysicalDiskDetails {
            model: row.model,
            manufacturer: row.manufacturer,
            interface_type: row.interface_type,
            media_type: row.media_type,
            firmware_revision: row.firmware_revision,
            size_bytes: row.size,
        })
        .collect::<Vec<_>>();

    let memory_modules = connection
        .raw_query::<WmiMemoryModule>("SELECT Capacity, Manufacturer, PartNumber, DeviceLocator, BankLabel, Speed, ConfiguredClockSpeed, FormFactor FROM Win32_PhysicalMemory")
        .unwrap_or_default()
        .into_iter()
        .map(|row| MemoryModuleDetails {
            capacity_bytes: row.capacity,
            manufacturer: row.manufacturer,
            part_number: row.part_number,
            device_locator: row.device_locator,
            bank_label: row.bank_label,
            speed_mhz: row.speed,
            configured_speed_mhz: row.configured_clock_speed,
            form_factor: row.form_factor,
        })
        .collect::<Vec<_>>();

    let populated = [
        computer.is_some(),
        motherboard.is_some(),
        bios.is_some(),
        !processors.is_empty(),
        !graphics.is_empty(),
        !memory_modules.is_empty(),
        !disk_devices.is_empty(),
    ]
    .into_iter()
    .filter(|available| *available)
    .count();
    let status = if populated == 0 {
        "UNAVAILABLE"
    } else if populated == 7 {
        "AVAILABLE"
    } else {
        "PARTIAL"
    };

    WmiHardwareDetails {
        status: status.into(),
        computer,
        motherboard,
        bios,
        processors,
        graphics,
        memory_modules,
        disk_devices,
    }
}

#[cfg(not(target_os = "windows"))]
fn collect_wmi_hardware() -> WmiHardwareDetails {
    WmiHardwareDetails {
        status: "UNSUPPORTED".into(),
        ..WmiHardwareDetails::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{normalize_process_cpu, validate_processor_group_count};

    #[test]
    fn cpu_counter_api_rejects_unsupported_processor_group_totals() {
        assert_eq!(
            validate_processor_group_count(0),
            Err(super::CpuSourceError::ApiFailure)
        );
        assert_eq!(validate_processor_group_count(64), Ok(()));
        assert_eq!(
            validate_processor_group_count(128),
            Err(super::CpuSourceError::UnsupportedProcessorGroups)
        );
    }

    #[test]
    fn process_cpu_is_normalized_to_total_machine_capacity() {
        assert!((normalize_process_cpu(200.0, 8).unwrap() - 25.0).abs() < f32::EPSILON);
        assert_eq!(normalize_process_cpu(400.0, 4), Some(100.0));
        assert_eq!(normalize_process_cpu(900.0, 4), None);
        assert_eq!(normalize_process_cpu(25.0, 0), None);
        assert_eq!(normalize_process_cpu(f32::NAN, 8), None);
        assert_eq!(normalize_process_cpu(f32::INFINITY, 8), None);
    }
}
