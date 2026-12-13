mod background;
mod collect;
mod cputest;
mod evaluate;
mod facts;
mod gpusensors;
mod gputest;
mod manual;
mod model;
mod ssdtest;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use model::{CheckResult, Mode, ScanReport};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Listener, Manager, State};

/// The last scan (so test results can be added to it) and the running test, if any.
#[derive(Default)]
struct AppState {
    report: Mutex<Option<ScanReport>>,
    base_mhz: Mutex<Option<u32>>,
    system_disk: Mutex<ssdtest::SystemDisk>,
    ssd_stop: Arc<AtomicBool>,
    test_running: AtomicBool,
    stop: Arc<AtomicBool>,
    gpu_stop: Arc<AtomicBool>,
    gpu_reset: Arc<AtomicBool>,
    /// Set by the load window when WebGPU is not available.
    gpu_unsupported: Mutex<Option<String>>,
}

const GPU_WINDOW: &str = "gpu-load";

/// Runs the read-only hardware scan and returns checks plus a verdict.
#[tauri::command]
async fn run_scan(app: tauri::AppHandle, mode: Mode, state: State<'_, AppState>) -> Result<ScanReport, String> {
    let (report, base, disk) = tauri::async_runtime::spawn_blocking(move || {
        // Each step is reported as it finishes, for the progress list.
        let facts = collect::collect(|step| {
            let _ = app.emit("scan-progress", step);
        })?;
        let base = facts.cpu.as_ref().and_then(|c| c.max_clock_mhz);
        // The drive Windows is on; with a single drive, that one.
        let disk = facts
            .disks
            .iter()
            .find(|d| d.is_system == Some(true))
            .or(if facts.disks.len() == 1 { facts.disks.first() } else { None })
            .map(|d| ssdtest::SystemDisk {
                name: d.name.clone().unwrap_or_default(),
                bus: d.bus_type.clone().unwrap_or_default(),
                media: d.media_type.clone().unwrap_or_default(),
            })
            .unwrap_or_default();
        Ok::<_, String>((evaluate::evaluate(&facts, mode), base, disk))
    })
    .await
    .map_err(|e| format!("The scan stopped unexpectedly: {e}"))??;
    *state.report.lock().unwrap() = Some(report.clone());
    *state.base_mhz.lock().unwrap() = base;
    *state.system_disk.lock().unwrap() = disk;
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GpuTestOutcome {
    check: CheckResult,
    stop_reason: Option<gputest::StopReason>,
    report: Option<ScanReport>,
}

/// Runs the GPU load test. The load runs in its own small window whose browser engine is
/// started on the high-performance GPU: on a laptop with two GPUs the main window keeps
/// using the power-saving one, and the dedicated GPU only wakes for these 60 seconds.
/// Live samples arrive as "gpu-test-sample" events.
#[tauri::command]
async fn run_gpu_test(app: AppHandle, theme: Option<String>) -> Result<GpuTestOutcome, String> {
    let state = app.state::<AppState>();
    if state.test_running.swap(true, Ordering::SeqCst) {
        return Err("A test is already running.".into());
    }
    let result = gpu_test_inner(&app, theme.as_deref() == Some("dark")).await;
    if let Some(w) = app.get_webview_window(GPU_WINDOW) {
        let _ = w.close();
    }
    state.test_running.store(false, Ordering::SeqCst);
    result
}

async fn gpu_test_inner(app: &AppHandle, dark: bool) -> Result<GpuTestOutcome, String> {
    let state = app.state::<AppState>();
    gputest::precheck()?;
    state.gpu_stop.store(false, Ordering::SeqCst);
    state.gpu_reset.store(false, Ordering::SeqCst);
    *state.gpu_unsupported.lock().unwrap() = None;

    let data_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("gpu-test-webview");
    tauri::WebviewWindowBuilder::new(app, GPU_WINDOW, tauri::WebviewUrl::App(if dark { "index.html#gpu-load-dark" } else { "index.html#gpu-load" }.into()))
        .title("TrueSpecyLap · GPU test")
        .inner_size(440.0, 300.0)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .center()
        // Tauri's default WebView2 flags, plus: run this window on the dedicated GPU.
        .additional_browser_args(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --force_high_performance_gpu",
        )
        .data_directory(data_dir)
        .build()
        .map_err(|e| format!("Could not open the GPU test window: {e}"))?;

    let (stop, reset) = (state.gpu_stop.clone(), state.gpu_reset.clone());
    let emitter = app.clone();
    let (samples, reason, setup) = tauri::async_runtime::spawn_blocking(move || {
        gputest::monitor(stop, reset, |s| {
            let _ = emitter.emit("gpu-test-sample", s);
        })
    })
    .await
    .map_err(|e| format!("The test stopped unexpectedly: {e}"))?;

    let unsupported = state.gpu_unsupported.lock().unwrap().take();
    let (check, stop_reason) = match unsupported {
        Some(msg) => (
            CheckResult {
                id: "test-gpu".into(),
                category: "GPU".into(),
                title: "GPU load test".into(),
                status: model::Status::NotSupported,
                value: "Not supported".into(),
                detail: format!("The graphics driver on this laptop does not support the GPU test ({msg}). Updating the graphics driver may help."),
                recommendation: None,
                source: "TrueSpecyLap load test (WebGPU)".into(),
            },
            None,
        ),
        None => (gputest::evaluate(&samples, reason, &setup), Some(reason)),
    };
    let report = state.report.lock().unwrap().as_mut().map(|r| {
        evaluate::apply_check(r, check.clone());
        r.clone()
    });
    Ok(GpuTestOutcome { check, stop_reason, report })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SsdTestOutcome {
    check: CheckResult,
    speeds: Option<ssdtest::Speeds>,
    report: Option<ScanReport>,
}

/// Runs the SSD speed test on a temporary file. Progress arrives as "ssd-test-progress".
#[tauri::command]
async fn run_ssd_test(app: AppHandle) -> Result<SsdTestOutcome, String> {
    let state = app.state::<AppState>();
    if state.test_running.swap(true, Ordering::SeqCst) {
        return Err("A test is already running.".into());
    }
    let stop = state.ssd_stop.clone();
    stop.store(false, Ordering::SeqCst);
    let emitter = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        ssdtest::run(stop, |p| {
            let _ = emitter.emit("ssd-test-progress", p);
        })
    })
    .await
    .map_err(|e| format!("The test stopped unexpectedly: {e}"));
    state.test_running.store(false, Ordering::SeqCst);
    let speeds = result??;

    let disk = state.system_disk.lock().unwrap().clone();
    let check = ssdtest::evaluate(speeds, &disk);
    let report = state.report.lock().unwrap().as_mut().map(|r| {
        evaluate::apply_check(r, check.clone());
        r.clone()
    });
    Ok(SsdTestOutcome { check, speeds, report })
}

/// Before a load test: is another program already keeping the CPU, GPU or disk busy?
#[tauri::command]
async fn background_activity(kind: background::TestKind) -> Result<background::Activity, String> {
    tauri::async_runtime::spawn_blocking(background::measure)
        .await
        .map_err(|e| e.to_string())?
        .map(|a| background::judge(a, kind))
}

/// Records a hands-on check ("ok", "problem" or "missing") in the report.
#[tauri::command]
fn apply_manual(id: String, outcome: String, note: String, state: State<'_, AppState>) -> Result<ScanReport, String> {
    let mut guard = state.report.lock().unwrap();
    let report = guard.as_mut().ok_or("Run a scan first.")?;
    let check = manual::result(&id, &outcome, &note, report.mode)?;
    evaluate::apply_check(report, check);
    Ok(report.clone())
}

/// Drive letters present now, for spotting a USB drive being plugged in.
#[tauri::command]
fn drive_letters() -> Vec<String> {
    manual::drive_letters()
}

#[tauri::command]
fn stop_ssd_test(state: State<'_, AppState>) {
    state.ssd_stop.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn stop_gpu_test(state: State<'_, AppState>) {
    state.gpu_stop.store(true, Ordering::SeqCst);
}

/// Called by the load window: "unsupported" (no WebGPU) or "lost" (driver reset the GPU).
#[tauri::command]
fn gpu_load_failed(kind: String, message: String, state: State<'_, AppState>) {
    if kind == "lost" {
        state.gpu_reset.store(true, Ordering::SeqCst);
    } else {
        *state.gpu_unsupported.lock().unwrap() = Some(message);
    }
    state.gpu_stop.store(true, Ordering::SeqCst);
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

async fn tokio_sleep(secs: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(std::time::Duration::from_secs(secs))).await;
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // The camera and microphone checks ask for access only after the user presses Start
        // on a check that says nothing is recorded, so the browser prompt (which names
        // "tauri.localhost") is skipped for the main window. Windows privacy settings still
        // apply. Only the app's own bundled pages load in it.
        .on_permission_request(|webview, kind| {
            use tauri::webview::{PermissionKind, PermissionResponse};
            match kind {
                PermissionKind::Camera | PermissionKind::Microphone if webview.label() == "main" => {
                    PermissionResponse::Allow
                }
                _ => PermissionResponse::Default,
            }
        })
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
            // Self-test for checking the GPU test on real laptops without clicking:
            // TRUESPECYLAP_SELFTEST_GPU=<output.json> runs it once, writes the result, exits.
            if let Ok(out) = std::env::var("TRUESPECYLAP_SELFTEST_GPU") {
                let app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio_sleep(2).await;
                    let samples = Arc::new(Mutex::new(Vec::new()));
                    let log = samples.clone();
                    let id = app.listen("gpu-test-sample", move |e| log.lock().unwrap().push(e.payload().to_string()));
                    let result = run_gpu_test(app.clone(), None).await;
                    app.unlisten(id);
                    let json = serde_json::json!({
                        "result": result.as_ref().ok().map(|o| serde_json::to_value(o).ok()),
                        "error": result.as_ref().err(),
                        "samples": samples.lock().unwrap().iter().filter_map(|s| serde_json::from_str::<serde_json::Value>(s).ok()).collect::<Vec<_>>(),
                    });
                    let _ = std::fs::write(&out, serde_json::to_string_pretty(&json).unwrap_or_default());
                    app.exit(0);
                });
            }
            Ok(())
        })
        // Closing the GPU test window stops that test. Closing the main window stops
        // every test and closes the GPU test window, so nothing keeps running.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                let state = window.state::<AppState>();
                state.gpu_stop.store(true, Ordering::SeqCst);
                if window.label() != GPU_WINDOW {
                    state.stop.store(true, Ordering::SeqCst);
                    state.ssd_stop.store(true, Ordering::SeqCst);
                    if let Some(w) = window.app_handle().get_webview_window(GPU_WINDOW) {
                        let _ = w.close();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            run_scan,
            install_kind,
            power_status,
            cpu_base_mhz,
            run_cpu_test,
            stop_cpu_test,
            run_gpu_test,
            stop_gpu_test,
            gpu_load_failed,
            run_ssd_test,
            stop_ssd_test,
            apply_manual,
            background_activity,
            drive_letters
        ])
        .run(tauri::generate_context!())
        .expect("error while running TrueSpecyLap");
}
