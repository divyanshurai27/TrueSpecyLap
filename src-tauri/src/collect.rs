//! Runs the read-only collector script and parses its JSON.

use crate::facts::Facts;

const SCRIPT: &str = include_str!("../scripts/collect.ps1");

/// The scan steps shown to the user, each with the script sections it runs. The steps run
/// side by side in separate PowerShell processes: about 2 seconds instead of 5–7 one after another.
pub const STEPS: &[(&str, &str)] = &[
    ("system", "os,system,power"),
    ("cpu", "cpu,ram"),
    ("graphics", "gpus,nvidia"),
    ("storage", "disks"),
    ("battery", "battery"),
];

/// Runs every step at once and calls `on_step` with each step's id as it finishes.
#[cfg(windows)]
pub fn collect(on_step: impl Fn(&str) + Sync) -> Result<Facts, String> {
    let path = std::env::temp_dir().join(format!("truespecylap-collect-{}.ps1", std::process::id()));
    // A UTF-8 BOM makes Windows PowerShell 5.1 read the script as UTF-8.
    std::fs::write(&path, format!("\u{feff}{SCRIPT}"))
        .map_err(|e| format!("Could not write the scan script: {e}"))?;

    let results: Vec<Result<serde_json::Value, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = STEPS
            .iter()
            .map(|(id, sections)| {
                let (path, on_step) = (&path, &on_step);
                scope.spawn(move || {
                    let r = run_script(path, sections);
                    on_step(id);
                    r
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("A scan step stopped.".into()))).collect()
    });
    let _ = std::fs::remove_file(&path);

    // A failed step leaves its sections empty ("Not supported"); only fail if nothing worked.
    let mut merged = serde_json::Map::new();
    let mut first_error = None;
    for r in results {
        match r {
            Ok(serde_json::Value::Object(m)) => merged.extend(m),
            Ok(_) => {}
            Err(e) => first_error = first_error.or(Some(e)),
        }
    }
    if merged.is_empty() {
        return Err(first_error.unwrap_or_else(|| "The scan returned nothing.".into()));
    }
    serde_json::from_value(serde_json::Value::Object(merged)).map_err(|e| format!("Could not read the scan results: {e}"))
}

#[cfg(windows)]
fn run_script(path: &std::path::Path, sections: &str) -> Result<serde_json::Value, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    /// Keeps PowerShell from flashing a console window.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(path)
        .args(["-Only", sections])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Could not start PowerShell: {e}"))?;
    if !output.status.success() {
        return Err(format!("The scan script failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(text.trim().trim_start_matches('\u{feff}')).map_err(|e| format!("Could not read the scan results: {e}"))
}

#[cfg(not(windows))]
pub fn collect(_on_step: impl Fn(&str) + Sync) -> Result<Facts, String> {
    Err("TrueSpecyLap currently supports Windows 10 and 11 only.".into())
}

#[cfg(test)]
pub fn parse(json: &str) -> Result<Facts, String> {
    serde_json::from_str(json.trim().trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Could not read the scan results: {e}"))
}

#[cfg(test)]
mod tests {
    /// Scans the machine running the tests. Run with `cargo test -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads real hardware"]
    fn scan_this_machine() {
        let t = std::time::Instant::now();
        let facts = super::collect(|step| println!("{step} done at {:?}", t.elapsed())).expect("collect");
        let report = crate::evaluate::evaluate(&facts, crate::model::Mode::Used);
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    }
}
