mod commands;
mod parser;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::run_store_update,
            commands::run_winget_upgrade,
            commands::run_windows_update_scan
        ])
        .run(tauri::generate_context!())
        .expect("error while running WinOps Agent");
}
