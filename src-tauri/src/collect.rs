//! Runs the read-only collector script and parses its JSON.

use crate::facts::Facts;

const SCRIPT: &str = include_str!("../scripts/collect.ps1");

#[cfg(windows)]
pub fn collect() -> Result<Facts, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    /// Keeps PowerShell from flashing a console window.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let path = std::env::temp_dir().join(format!("truespecylap-collect-{}.ps1", std::process::id()));
    // A UTF-8 BOM makes Windows PowerShell 5.1 read the script as UTF-8.
    std::fs::write(&path, format!("\u{feff}{SCRIPT}"))
        .map_err(|e| format!("Could not write the scan script: {e}"))?;

    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&path)
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = std::fs::remove_file(&path);

    let output = output.map_err(|e| format!("Could not start PowerShell: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "The scan script failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    parse(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(not(windows))]
pub fn collect() -> Result<Facts, String> {
    Err("TrueSpecyLap currently supports Windows 10 and 11 only.".into())
}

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
        let facts = super::collect().expect("collect");
        let report = crate::evaluate::evaluate(&facts, crate::model::Mode::Used);
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    }
}
