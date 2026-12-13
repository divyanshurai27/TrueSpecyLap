mod collect;
mod cputest;
mod evaluate;
mod facts;
mod model;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use model::{CheckResult, Mode, ScanReport};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

/// The last scan (so test results can be added to it) and the running test, if any.
#[derive(Default)]
struct AppState {
    report: Mutex<Option<ScanReport>>,
    base_mhz: Mutex<Option<u32>>,
    test_running: AtomicBool,
    stop: Arc<AtomicBool>,
}

/// Runs the read-only hardware scan and returns checks plus a verdict.
#[tauri::command]
async fn run_scan(mode: Mode, state: State<'_, AppState>) -> Result<ScanReport, String> {
    let (report, base) = tauri::async_runtime::spawn_blocking(move || {
        let facts = collect::collect()?;
        let base = facts.cpu.as_ref().and_then(|c| c.max_clock_mhz);
        Ok::<_, String>((evaluate::evaluate(&facts, mode), base))
    })
    .await
    .map_err(|e| format!("The scan stopped unexpectedly: {e}"))??;
    *state.report.lock().unwrap() = Some(report.clone());
    *state.base_mhz.lock().unwrap() = base;
    Ok(report)
}

/// Base clock from the last scan, for the test screen.
#[tauri::command]
fn cpu_base_mhz(state: State<'_, AppState>) -> Option<u32> {
    *state.base_mhz.lock().unwrap()
}

#[tauri::command]
fn power_status() -> cputest::PowerStatus {
    cputest::power_status()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CpuTestOutcome {
    check: CheckResult,
    stop_reason: cputest::StopReason,
    base_mhz: Option<u32>,
    /// The scan report with this result applied, if a scan was run.
    report: Option<ScanReport>,
}

/// Runs the CPU load test. Live samples arrive as "cpu-test-sample" events.
#[tauri::command]
async fn run_cpu_test(app: AppHandle, state: State<'_, AppState>) -> Result<CpuTestOutcome, String> {
    if state.test_running.swap(true, Ordering::SeqCst) {
        return Err("A test is already running.".into());
    }
    let base = *state.base_mhz.lock().unwrap();
    let stop = state.stop.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        cputest::run(base, stop, |s| {
            let _ = app.emit("cpu-test-sample", s);
        })
    })
    .await
    .map_err(|e| format!("The test stopped unexpectedly: {e}"));
    state.test_running.store(false, Ordering::SeqCst);
    let (samples, reason) = result??;

    let check = cputest::evaluate(&samples, base, reason);
    let report = state.report.lock().unwrap().as_mut().map(|r| {
        evaluate::apply_check(r, check.clone());
        r.clone()
    });
    Ok(CpuTestOutcome { check, stop_reason: reason, base_mhz: base, report })
}

#[tauri::command]
fn stop_cpu_test(state: State<'_, AppState>) {
    state.stop.store(true, Ordering::SeqCst);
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
        .manage(AppState::default())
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
        // Stop the load if the window closes mid-test.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<AppState>().stop.store(true, Ordering::SeqCst);
            }
        })
        .invoke_handler(tauri::generate_handler![
            run_scan,
            install_kind,
            power_status,
            cpu_base_mhz,
            run_cpu_test,
            stop_cpu_test
        ])
        .run(tauri::generate_context!())
        .expect("error while running TrueSpecyLap");
}
