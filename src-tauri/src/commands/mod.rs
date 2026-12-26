use crate::{
    domain::{metrics::SystemSnapshot, process::ProcessInfo},
    platform::windows,
    AppState,
};
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct DashboardData {
    pub snapshot: SystemSnapshot,
    pub processes: Vec<ProcessInfo>,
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
    let processes = windows::collect_top_processes(&mut system, 8);
    Ok(DashboardData {
        snapshot,
        processes,
    })
}

#[tauri::command]
pub fn get_process_list(state: State<'_, AppState>) -> Result<Vec<ProcessInfo>, String> {
    let mut system = windows::lock_system(&state)?;
    Ok(windows::collect_all_processes(&mut system))
}

#[tauri::command]
pub fn get_system_details(state: State<'_, AppState>) -> Result<SystemDetails, String> {
    let mut system = windows::lock_system(&state)?;
    Ok(windows::collect_system_details(&mut system))
}
