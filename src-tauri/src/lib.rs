mod collect;
mod evaluate;
mod facts;
mod model;

use model::{Mode, ScanReport};

/// Runs the read-only hardware scan and returns checks plus a verdict.
#[tauri::command]
async fn run_scan(mode: Mode) -> Result<ScanReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let facts = collect::collect()?;
        Ok(evaluate::evaluate(&facts, mode))
    })
    .await
    .map_err(|e| format!("The scan stopped unexpectedly: {e}"))?
}

/// "installed" when running from the NSIS install folder (it holds uninstall.exe),
/// otherwise "portable". Only installed copies update themselves; the portable exe
/// is often run on someone else's laptop and only points to the download page.
#[tauri::command]
fn install_kind() -> &'static str {
    let installed = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("uninstall.exe").exists()))
        .unwrap_or(false);
    if installed { "installed" } else { "portable" }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![run_scan, install_kind])
        .run(tauri::generate_context!())
        .expect("error while running TrueSpecyLap");
}
