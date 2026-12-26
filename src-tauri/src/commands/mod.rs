use crate::{
    domain::metrics::SystemSnapshot, domain::process::ProcessInfo, platform::windows, AppState,
};
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct DashboardData {
    pub snapshot: SystemSnapshot,
    pub processes: Vec<ProcessInfo>,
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
