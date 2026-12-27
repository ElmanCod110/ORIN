use crate::{
    domain::{metrics::SystemSnapshot, process::ProcessInfo},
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
    pub usage_percent: f32,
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
    let snapshot = windows::collect_snapshot(&mut system);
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
pub fn get_process_list(state: State<'_, AppState>) -> Result<Vec<ProcessInfo>, String> {
    let mut system = windows::lock_system(&state)?;
    let processes = windows::collect_all_processes(&mut system);
    drop(system);
    let database = state
        .database
        .lock()
        .map_err(|_| "Intelligence database is unavailable".to_string())?;
    crate::storage::record_process_snapshot(&database, &Utc::now().to_rfc3339(), &processes)
        .map_err(|error| format!("Unable to record process activity: {error}"))?;
    Ok(processes)
}

#[tauri::command]
pub fn get_system_details(state: State<'_, AppState>) -> Result<SystemDetails, String> {
    let mut system = windows::lock_system(&state)?;
    Ok(windows::collect_system_details(&mut system))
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
