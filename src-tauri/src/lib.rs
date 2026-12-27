mod commands;
mod domain;
mod platform;
mod storage;

use crate::domain::{cpu::CpuUsageTracker, process::ProcessSamplingState};
use crate::platform::windows::diagnostics::DiagnosticsCollectorState;
use rusqlite::Connection;
use std::sync::Mutex;
use sysinfo::System;
use tauri::Manager;

pub struct AppState {
    pub system: Mutex<System>,
    pub cpu: Mutex<CpuUsageTracker>,
    pub process_sampling: Mutex<ProcessSamplingState>,
    pub diagnostics: Mutex<DiagnosticsCollectorState>,
    pub database: Mutex<Connection>,
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let database = storage::initialize(&app_data_dir.join("orin.sqlite3"))
                .map_err(std::io::Error::other)?;
            app.manage(AppState {
                system: Mutex::new(System::new()),
                cpu: Mutex::new(CpuUsageTracker::default()),
                process_sampling: Mutex::new(ProcessSamplingState::default()),
                diagnostics: Mutex::new(DiagnosticsCollectorState::default()),
                database: Mutex::new(database),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard_data,
            commands::get_process_list,
            commands::get_system_details,
            commands::get_intelligence_feed,
            commands::get_resource_inspection,
            commands::terminate_process
        ])
        .run(tauri::generate_context!())
        .expect("error while running ORIN");
}
