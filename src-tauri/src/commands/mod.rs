use crate::{
    domain::{
        metrics::SystemSnapshot,
        process::ProcessSnapshot,
    },
    platform::windows,
    AppState,
};
use chrono::Utc;
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct DashboardData {
    pub snapshot: SystemSnapshot,
}

#[derive(Debug, Serialize)]
pub struct SystemDetails {
    pub collected_at: String,
    pub os: OsDetails,
    pub cpu: CpuDetails,
    pub memory: MemoryDetails,
    pub disks: Vec<DiskDetails>,
    pub networks: Vec<NetworkDetails>,
    pub sensors: Vec<SensorDetails>,
    pub wmi: WmiHardwareDetails,
}

#[derive(Debug, Serialize)]
pub struct OsDetails {
    pub name: String,
    pub version: String,
    pub kernel: String,
    pub host_name: String,
    pub architecture: String,
}

#[derive(Debug, Serialize)]
pub struct CpuDetails {
    pub brand: String,
    pub vendor_id: String,
    pub logical_processors: usize,
    pub physical_cores: Option<usize>,
    pub frequency_mhz: u64,
    pub usage_percent: Option<f64>,
    pub cores: Vec<CpuCoreDetails>,
}

#[derive(Debug, Serialize)]
pub struct CpuCoreDetails {
    pub name: String,
    pub brand: String,
    pub vendor_id: String,
    pub frequency_mhz: u64,
    pub usage_percent: f32,
}

#[derive(Debug, Serialize)]
pub struct MemoryDetails {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct DiskDetails {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub removable: bool,
}

#[derive(Debug, Serialize)]
pub struct NetworkDetails {
    pub name: String,
    pub received_bytes: u64,
    pub transmitted_bytes: u64,
    pub total_received_bytes: u64,
    pub total_transmitted_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct SensorDetails {
    pub label: String,
    pub temperature_celsius: Option<f32>,
    pub max_temperature_celsius: Option<f32>,
}

#[derive(Debug, Default, Serialize)]
pub struct WmiHardwareDetails {
    pub status: String,
    pub computer: Option<ComputerDetails>,
    pub motherboard: Option<MotherboardDetails>,
    pub bios: Option<BiosDetails>,
    pub processors: Vec<ProcessorPackageDetails>,
    pub graphics: Vec<GraphicsDetails>,
    pub memory_modules: Vec<MemoryModuleDetails>,
    pub disk_devices: Vec<PhysicalDiskDetails>,
}

#[derive(Debug, Serialize)]
pub struct ComputerDetails {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub system_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MotherboardDetails {
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BiosDetails {
    pub manufacturer: Option<String>,
    pub version: Option<String>,
    pub release_date: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ProcessorPackageDetails {
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub socket: Option<String>,
    pub cores: Option<u32>,
    pub logical_processors: Option<u32>,
    pub max_clock_mhz: Option<u32>,
    pub current_clock_mhz: Option<u32>,
    pub l2_cache_kb: Option<u32>,
    pub l3_cache_kb: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct GraphicsDetails {
    pub name: Option<String>,
    pub video_processor: Option<String>,
    pub driver_version: Option<String>,
    pub adapter_memory_bytes: Option<u64>,
    pub resolution: Option<String>,
    pub refresh_rate_hz: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct PhysicalDiskDetails {
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    pub interface_type: Option<String>,
    pub media_type: Option<String>,
    pub firmware_revision: Option<String>,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct MemoryModuleDetails {
    pub capacity_bytes: Option<u64>,
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
    pub device_locator: Option<String>,
    pub bank_label: Option<String>,
    pub speed_mhz: Option<u32>,
    pub configured_speed_mhz: Option<u32>,
    pub form_factor: Option<u16>,
}

#[tauri::command]
pub fn get_dashboard_data(state: State<'_, AppState>) -> Result<DashboardData, String> {
    let mut system = windows::lock_system(&state)?;
    let mut cpu_tracker = state.cpu.lock().map_err(|_| "CPU collector is unavailable".to_string())?;
    let snapshot = windows::collect_snapshot(&mut system, &mut cpu_tracker);
    let database = state
        .database
        .lock()
        .map_err(|_| "Intelligence database is unavailable".to_string())?;
    crate::storage::record_snapshot(
        &database,
        &snapshot.observed_at,
        snapshot.cpu_usage_percent.value,
        snapshot.memory_total_bytes,
        snapshot.memory_used_bytes,
        snapshot.memory_usage_percent.value,
        snapshot.process_count as u64,
    )
    .map_err(|error| format!("Unable to store system event: {error}"))?;
    Ok(DashboardData { snapshot })
}

#[tauri::command]
pub fn get_process_list(state: State<'_, AppState>) -> Result<ProcessSnapshot, String> {
    let mut system = windows::lock_system(&state)?;
    let mut sampling = state
        .process_sampling
        .lock()
        .map_err(|_| "Process sampling state is unavailable".to_string())?;
    let snapshot = windows::collect_all_processes(&mut system, &mut sampling);
    drop(system);
    let database = state
        .database
        .lock()
        .map_err(|_| "Intelligence database is unavailable".to_string())?;
    crate::storage::record_process_snapshot(&database, &snapshot.observed_at, &snapshot)
        .map_err(|error| format!("Unable to record process activity: {error}"))?;
    Ok(snapshot)
}

#[tauri::command]
pub fn get_system_details(state: State<'_, AppState>) -> Result<SystemDetails, String> {
    let mut system = windows::lock_system(&state)?;
    let mut cpu_tracker = state.cpu.lock().map_err(|_| "CPU collector is unavailable".to_string())?;
    Ok(windows::collect_system_details(&mut system, &mut cpu_tracker))
}

#[derive(Debug, Serialize)]
pub struct IntelligenceEvent {
    pub id: i64,
    pub occurred_at: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub process_pid: Option<u32>,
    pub severity: String,
}

#[derive(Debug, Serialize)]
pub struct CorrelationInsight {
    pub id: String,
    pub occurred_at: String,
    pub title: String,
    pub explanation: String,
    pub confidence: String,
    pub evidence: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct IntelligenceFeed {
    pub events: Vec<IntelligenceEvent>,
    pub correlations: Vec<CorrelationInsight>,
}

#[tauri::command]
pub fn get_intelligence_feed(state: State<'_, AppState>) -> Result<IntelligenceFeed, String> {
    let database = state
        .database
        .lock()
        .map_err(|_| "Intelligence database is unavailable".to_string())?;
    let mut statement = database.prepare(
        "SELECT id, occurred_at, kind, title, detail, process_pid, severity FROM intelligence_events ORDER BY id DESC LIMIT 100"
    )
    .map_err(|error| error.to_string())?;
    let events = statement
        .query_map([], |row| {
            Ok(IntelligenceEvent {
                id: row.get(0)?,
                occurred_at: row.get(1)?,
                kind: row.get(2)?,
                title: row.get(3)?,
                detail: row.get(4)?,
                process_pid: row.get(5)?,
                severity: row.get(6)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    drop(statement);

    let mut correlations = Vec::new();
    let mut pairs = database.prepare(
        "SELECT started.id, started.occurred_at, started.title, started.detail, started.process_pid, spike.occurred_at, spike.title, (julianday(spike.occurred_at)-julianday(started.occurred_at))*86400.0 AS gap_seconds FROM intelligence_events started JOIN intelligence_events spike ON spike.kind='cpu_spike' AND started.kind='process_started' WHERE gap_seconds BETWEEN 0 AND 30 ORDER BY spike.id DESC LIMIT 12"
    ).map_err(|error| error.to_string())?;
    let rows = pairs
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<u32>>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, f64>(7)?,
            ))
        })
        .map_err(|error| error.to_string())?;
    for row in rows {
        let (id, started_at, process_title, process_detail, pid, spike_at, spike_title, gap) =
            row.map_err(|error| error.to_string())?;
        let seconds = gap.round() as u64;
        correlations.push(CorrelationInsight {
            id: format!("process-cpu-{id}"),
            occurred_at: spike_at.clone(),
            title: format!(
                "{} preceded a CPU spike",
                process_title.trim_end_matches(" started")
            ),
            explanation: format!(
                "{} A CPU spike was recorded about {} seconds later. Timing suggests a possible connection, but does not prove this process caused the increase.",
                process_detail, seconds
            ),
            confidence: if seconds <= 10 {
                "moderate".into()
            } else {
                "low".into()
            },
            evidence: vec![
                format!(
                    "Process appeared at {started_at} (PID {}).",
                    pid.map(|value| value.to_string())
                        .unwrap_or_else(|| "unknown".into())
                ),
                format!("{} was recorded at {}.", spike_title, spike_at),
            ],
        });
    }
    Ok(IntelligenceFeed {
        events,
        correlations,
    })
}

#[derive(Debug, Serialize)]
pub struct ResourceMetric {
    pub label: String,
    pub value: String,
    pub detail: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ResourceItem {
    pub title: String,
    pub subtitle: Option<String>,
    pub metrics: Vec<ResourceMetric>,
}

#[derive(Debug, Serialize)]
pub struct ResourceInspection {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub collected_at: String,
    pub status: String,
    pub metrics: Vec<ResourceMetric>,
    pub items: Vec<ResourceItem>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TerminatedProcess {
    pub pid: u32,
    pub name: String,
}

fn resource_metric(label: &str, value: String) -> ResourceMetric {
    ResourceMetric {
        label: label.to_string(),
        value,
        detail: None,
    }
}

fn resource_item(
    title: String,
    subtitle: Option<String>,
    metrics: Vec<ResourceMetric>,
) -> ResourceItem {
    ResourceItem {
        title,
        subtitle,
        metrics,
    }
}

fn format_resource_bytes(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn optional_resource_text(value: &Option<String>) -> String {
    value
        .as_deref()
        .filter(|text| !text.trim().is_empty())
        .unwrap_or("Unavailable")
        .to_string()
}

#[tauri::command]
pub fn get_resource_inspection(
    resource: String,
    state: State<'_, AppState>,
) -> Result<ResourceInspection, String> {
    let mut system = windows::lock_system(&state)?;
    let mut cpu_tracker = state.cpu.lock().map_err(|_| "CPU collector is unavailable".to_string())?;
    let details = windows::collect_system_details(&mut system, &mut cpu_tracker);
    build_resource_inspection(&resource, details)
}

fn build_resource_inspection(
    resource: &str,
    details: SystemDetails,
) -> Result<ResourceInspection, String> {
    let collected_at = details.collected_at.clone();
    let (title, summary, status, metrics, items, note) = match resource {
        "cpu" => {
            let status = if details.cpu.brand == "Unavailable" {
                "partial"
            } else {
                "available"
            };
            let metrics = vec![
                resource_metric("Processor", details.cpu.brand.clone()),
                resource_metric("Vendor", details.cpu.vendor_id.clone()),
                resource_metric(
                    "Logical processors",
                    details.cpu.logical_processors.to_string(),
                ),
                resource_metric(
                    "Physical cores",
                    details
                        .cpu
                        .physical_cores
                        .map_or_else(|| "Unavailable".to_string(), |value| value.to_string()),
                ),
                resource_metric(
                    "Reported frequency",
                    if details.cpu.frequency_mhz == 0 {
                        "Unavailable".to_string()
                    } else {
                        format!("{} MHz", details.cpu.frequency_mhz)
                    },
                ),
                resource_metric(
                    "Current utilization",
                    details.cpu.usage_percent.map_or_else(|| "Unavailable".to_string(), |value| format!("{value:.1}%")),
                ),
            ];
            let items = details
                .cpu
                .cores
                .iter()
                .enumerate()
                .map(|(index, core)| {
                    resource_item(
                        if core.name.trim().is_empty() {
                            format!("Logical processor {}", index + 1)
                        } else {
                            core.name.clone()
                        },
                        Some(core.brand.clone()),
                        vec![
                            resource_metric("Utilization", format!("{:.1}%", core.usage_percent)),
                            resource_metric(
                                "Frequency",
                                if core.frequency_mhz == 0 {
                                    "Unavailable".to_string()
                                } else {
                                    format!("{} MHz", core.frequency_mhz)
                                },
                            ),
                        ],
                    )
                })
                .collect();
            (
                "Processor",
                "Processor inventory and current system reading",
                status,
                metrics,
                items,
                Some("Per-core readings are supplied by Windows through the system collector. Frequency is the value reported by the operating system, not a guaranteed instantaneous clock.".to_string()),
            )
        }
        "memory" => {
            let memory = &details.memory;
            let status = if memory.total_bytes == 0 {
                "unavailable"
            } else {
                "available"
            };
            let usage = if memory.total_bytes == 0 {
                "Unavailable".to_string()
            } else {
                format!(
                    "{:.1}%",
                    memory.used_bytes as f64 / memory.total_bytes as f64 * 100.0
                )
            };
            let metrics = vec![
                resource_metric(
                    "Installed / visible",
                    format_resource_bytes(memory.total_bytes),
                ),
                resource_metric("In use", format_resource_bytes(memory.used_bytes)),
                resource_metric("Available", format_resource_bytes(memory.available_bytes)),
                resource_metric("Utilization", usage),
                resource_metric("Swap total", format_resource_bytes(memory.swap_total_bytes)),
                resource_metric("Swap in use", format_resource_bytes(memory.swap_used_bytes)),
            ];
            let items = details
                .wmi
                .memory_modules
                .iter()
                .enumerate()
                .map(|(index, module)| {
                    resource_item(
                        module
                            .device_locator
                            .clone()
                            .or_else(|| module.bank_label.clone())
                            .unwrap_or_else(|| format!("Memory module {}", index + 1)),
                        Some(optional_resource_text(&module.manufacturer)),
                        vec![
                            resource_metric(
                                "Capacity",
                                module.capacity_bytes.map_or_else(
                                    || "Unavailable".to_string(),
                                    format_resource_bytes,
                                ),
                            ),
                            resource_metric(
                                "Configured speed",
                                module.configured_speed_mhz.map_or_else(
                                    || "Unavailable".to_string(),
                                    |value| format!("{value} MHz"),
                                ),
                            ),
                        ],
                    )
                })
                .collect();
            (
                "Memory",
                "Physical memory usage and module inventory",
                status,
                metrics,
                items,
                Some("Memory module details depend on what the firmware exposes through Windows WMI. The used and available figures come from the live system collector.".to_string()),
            )
        }
        "storage" => {
            let total = details
                .disks
                .iter()
                .map(|disk| disk.total_bytes)
                .sum::<u64>();
            let available = details
                .disks
                .iter()
                .map(|disk| disk.available_bytes)
                .sum::<u64>();
            let occupied = total.saturating_sub(available);
            let status = if details.disks.is_empty() && details.wmi.disk_devices.is_empty() {
                "unavailable"
            } else if details.disks.is_empty() {
                "partial"
            } else {
                "available"
            };
            let metrics = vec![
                resource_metric("Mounted volumes", details.disks.len().to_string()),
                resource_metric("Total capacity", format_resource_bytes(total)),
                resource_metric("Used capacity", format_resource_bytes(occupied)),
                resource_metric("Available space", format_resource_bytes(available)),
                resource_metric(
                    "Physical drives",
                    details.wmi.disk_devices.len().to_string(),
                ),
            ];
            let mut items = details
                .disks
                .iter()
                .enumerate()
                .map(|(index, disk)| {
                    resource_item(
                        if disk.name.is_empty() {
                            format!("Volume {}", index + 1)
                        } else {
                            disk.name.clone()
                        },
                        Some(disk.mount_point.clone()),
                        vec![
                            resource_metric("File system", disk.file_system.clone()),
                            resource_metric("Capacity", format_resource_bytes(disk.total_bytes)),
                            resource_metric(
                                "Used",
                                format_resource_bytes(
                                    disk.total_bytes.saturating_sub(disk.available_bytes),
                                ),
                            ),
                            resource_metric(
                                "Available",
                                format_resource_bytes(disk.available_bytes),
                            ),
                            resource_metric(
                                "Removable",
                                if disk.removable { "Yes" } else { "No" }.to_string(),
                            ),
                        ],
                    )
                })
                .collect::<Vec<_>>();
            items.extend(
                details
                    .wmi
                    .disk_devices
                    .iter()
                    .enumerate()
                    .map(|(index, disk)| {
                        resource_item(
                            disk.model
                                .clone()
                                .unwrap_or_else(|| format!("Physical drive {}", index + 1)),
                            Some(optional_resource_text(&disk.manufacturer)),
                            vec![
                                resource_metric(
                                    "Interface",
                                    optional_resource_text(&disk.interface_type),
                                ),
                                resource_metric("Media", optional_resource_text(&disk.media_type)),
                                resource_metric(
                                    "Capacity",
                                    disk.size_bytes.map_or_else(
                                        || "Unavailable".to_string(),
                                        format_resource_bytes,
                                    ),
                                ),
                                resource_metric(
                                    "Firmware",
                                    optional_resource_text(&disk.firmware_revision),
                                ),
                            ],
                        )
                    }),
            );
            (
                "Storage",
                "Mounted volume capacity and physical drive inventory",
                status,
                metrics,
                items,
                Some("Volume capacity is reported by the filesystem and physical drive details by WMI. These are separate views and may not map one-to-one.".to_string()),
            )
        }
        "network" => {
            let received = details
                .networks
                .iter()
                .map(|network| network.total_received_bytes)
                .sum::<u64>();
            let sent = details
                .networks
                .iter()
                .map(|network| network.total_transmitted_bytes)
                .sum::<u64>();
            let status = if details.networks.is_empty() {
                "unavailable"
            } else {
                "available"
            };
            let metrics = vec![
                resource_metric("Interfaces", details.networks.len().to_string()),
                resource_metric("Received total", format_resource_bytes(received)),
                resource_metric("Sent total", format_resource_bytes(sent)),
            ];
            let items = details
                .networks
                .iter()
                .map(|network| {
                    resource_item(
                        network.name.clone(),
                        None,
                        vec![
                            resource_metric(
                                "Received total",
                                format_resource_bytes(network.total_received_bytes),
                            ),
                            resource_metric(
                                "Sent total",
                                format_resource_bytes(network.total_transmitted_bytes),
                            ),
                        ],
                    )
                })
                .collect();
            (
                "Network",
                "Network interfaces and cumulative transfer counters",
                status,
                metrics,
                items,
                Some("Transfer counters are cumulative values exposed by Windows. Live throughput and per-process network rates are not currently sampled, so no Mbps estimate is displayed.".to_string()),
            )
        }
        "gpu" => {
            let status = if details.wmi.graphics.is_empty() {
                "unavailable"
            } else {
                "partial"
            };
            let metrics = vec![
                resource_metric("Graphics adapters", details.wmi.graphics.len().to_string()),
                resource_metric("Live utilization", "Unavailable".to_string()),
                resource_metric("WMI inventory", details.wmi.status.clone()),
            ];
            let items = details
                .wmi
                .graphics
                .iter()
                .enumerate()
                .map(|(index, adapter)| {
                    resource_item(
                        adapter
                            .name
                            .clone()
                            .unwrap_or_else(|| format!("Graphics adapter {}", index + 1)),
                        adapter.video_processor.clone(),
                        vec![
                            resource_metric(
                                "Reported adapter memory",
                                adapter.adapter_memory_bytes.map_or_else(
                                    || "Unavailable".to_string(),
                                    format_resource_bytes,
                                ),
                            ),
                            resource_metric(
                                "Driver",
                                optional_resource_text(&adapter.driver_version),
                            ),
                            resource_metric(
                                "Resolution",
                                optional_resource_text(&adapter.resolution),
                            ),
                            resource_metric(
                                "Refresh rate",
                                adapter.refresh_rate_hz.map_or_else(
                                    || "Unavailable".to_string(),
                                    |value| format!("{value} Hz"),
                                ),
                            ),
                        ],
                    )
                })
                .collect();
            (
                "Graphics",
                "Graphics adapter inventory reported by Windows",
                status,
                metrics,
                items,
                Some("This build does not collect GPU utilization. Adapter memory is read through WMI and can be incomplete on some systems, especially above 4 GB. Missing values are intentionally shown as unavailable.".to_string()),
            )
        }
        _ => return Err(format!("Unsupported resource: {resource}")),
    };

    Ok(ResourceInspection {
        id: resource.to_string(),
        title: title.to_string(),
        summary: summary.to_string(),
        collected_at,
        status: status.to_string(),
        metrics,
        items,
        note,
    })
}

#[tauri::command]
pub fn terminate_process(
    pid: u32,
    started_at_epoch_seconds: u64,
    state: State<'_, AppState>,
) -> Result<TerminatedProcess, String> {
    if started_at_epoch_seconds == 0 {
        return Err("The process start time is unavailable, so its identity cannot be verified safely.".to_string());
    }
    if pid <= 4 || pid == std::process::id() {
        return Err("Windows protected processes cannot be ended from ORIN.".to_string());
    }

    let mut system = windows::lock_system(&state)?;
    let process_id = sysinfo::Pid::from_u32(pid);
    let targets = [process_id];
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::Some(&targets),
        true,
        sysinfo::ProcessRefreshKind::nothing(),
    );

    let process = system
        .process(process_id)
        .ok_or_else(|| "The process is no longer running.".to_string())?;
    if process.start_time() != started_at_epoch_seconds {
        return Err(
            "The process ID now belongs to a different process. Refresh the list and try again."
                .to_string(),
        );
    }

    let name = process.name().to_string_lossy().into_owned();
    if !process.kill() {
        return Err("Windows did not confirm that the process was terminated.".to_string());
    }

    Ok(TerminatedProcess { pid, name })
}
