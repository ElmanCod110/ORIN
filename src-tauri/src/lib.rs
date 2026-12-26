mod commands;
mod domain;
mod platform;
mod storage;

use std::sync::Mutex;
use sysinfo::System;
use tauri::Manager;

pub struct AppState {
    pub system: Mutex<System>,
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            storage::initialize(&app_data_dir.join("orin.sqlite3"))
                .map_err(std::io::Error::other)?;
            app.manage(AppState {
                system: Mutex::new(System::new()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard_data,
            commands::get_process_list,
            commands::get_system_details
        ])
        .run(tauri::generate_context!())
        .expect("error while running ORIN");
}
