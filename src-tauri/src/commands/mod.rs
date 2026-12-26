use crate::{
    domain::{metrics::SystemSnapshot, process::ProcessInfo},
    platform::windows,
    AppState,
};
use tauri::State;

#[tauri::command]
pub fn get_system_snapshot(state: State<'_, AppState>) -> Result<SystemSnapshot, String> {
    let mut system = windows::lock_system(&state)?;
    Ok(windows::collect_snapshot(&mut system))
}

#[tauri::command]
pub fn get_processes(state: State<'_, AppState>) -> Result<Vec<ProcessInfo>, String> {
    let mut system = windows::lock_system(&state)?;
    Ok(windows::collect_processes(&mut system))
}
