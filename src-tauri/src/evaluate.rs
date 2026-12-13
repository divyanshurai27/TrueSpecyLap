//! Turns raw facts into plain-language checks and a verdict.
//!
//! Rule of thumb for every check: a wrong "Fail" is worse than a "Not supported".
//! Fail only when the data is clear and comes from a reliable source.

use crate::facts::{Disk, Facts, Gpu, NvidiaGpu, RamModule};
use crate::model::{
    CheckResult, Mode, ScanReport, SpecSummary, Status, Verdict, VerdictLevel,
};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
/// Win32_VideoController.AdapterRAM is 32-bit: anything near this value may be capped.
const WMI_VRAM_CAP: u64 = 4_000_000_000;

pub fn evaluate(facts: &Facts, mode: Mode) -> ScanReport {
    let mut checks = Vec::new();

    checks.push(system_check(facts, mode));
    checks.push(cpu_check(facts));
    checks.extend(gpu_checks(facts));
    checks.extend(ram_checks(&facts.ram));
    checks.extend(disk_checks(&facts.disks));
    checks.extend(battery_checks(facts, mode));
    checks.push(display_check(&facts.gpus));
    checks.push(power_check(facts));
    checks.extend(not_tested_yet());

    let verdict = verdict(&checks, mode);
    ScanReport {
        mode,
        summary: summary(facts),
        checks,
        verdict,
    }
}

// ---------------------------------------------------------------- helpers

fn check(
    id: &str,
    category: &str,
    title: &str,
    status: Status,
    value: impl Into<String>,
    detail: impl Into<String>,
    source: &str,
) -> CheckResult {
    CheckResult {
        id: id.into(),
        category: category.into(),
        title: title.into(),
        status,
        value: value.into(),
        detail: detail.into(),
        recommendation: None,
        source: source.into(),
    }
}

fn with_rec(mut c: CheckResult, rec: impl Into<String>) -> CheckResult {
    c.recommendation = Some(rec.into());
    c
}

/// Binary gigabytes (RAM, VRAM), printed without a needless ".0".
fn fmt_gib(bytes: f64) -> String {
    let gib = bytes / GIB;
    if (gib - gib.round()).abs() < 0.05 {
        format!("{:.0} GB", gib.round())
    } else {
        format!("{gib:.1} GB")
    }
}

/// Decimal gigabytes, as disk makers label capacity.
fn fmt_disk(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1000.0 {
        format!("{:.1} TB", gb / 1000.0)
    } else {
        format!("{gb:.0} GB")
    }
}

fn text(s: &Option<String>) -> &str {
    s.as_deref().map(str::trim).unwrap_or("")
}

// ---------------------------------------------------------------- system, CPU

fn system_check(facts: &Facts, mode: Mode) -> CheckResult {
    let Some(sys) = &facts.system else {
        return check("system", "System", "Laptop model", Status::NotSupported, "Unknown",
            "Windows did not report the maker and model.", "WMI");
    };
    let name = format!("{} {}", text(&sys.manufacturer), text(&sys.model)).trim().to_string();
    let mut detail = String::new();
    if !text(&sys.serial).is_empty() {
        detail.push_str(&format!(
            "Serial number {}. Enter it on the maker's warranty page to check warranty status and the original configuration.",
            text(&sys.serial)
        ));
    }
    if let Some(os) = &facts.os {
        if let Some(date) = &os.install_date {
            let hint = match mode {
                Mode::New => " Windows was set up on this date; a date long before your purchase can mean the laptop was used before, but major Windows updates also change it, so treat it as a hint.",
                Mode::Used => "",
            };
            detail.push_str(&format!(" {} installed on {date}.{hint}", text(&os.caption)));
        }
    }
    check("system", "System", "Laptop model", Status::Info, name, detail.trim(), "WMI")
}

fn cpu_check(facts: &Facts) -> CheckResult {
    match &facts.cpu {
        Some(cpu) if !text(&cpu.name).is_empty() => {
            let cores = match (cpu.cores, cpu.threads) {
                (Some(c), Some(t)) => format!("{c} cores, {t} threads"),
                _ => String::new(),
            };
            check("cpu", "CPU", "Processor", Status::Info, text(&cpu.name),
                format!("{cores}. Check that this matches the listing exactly, including the generation and suffix (H, U, HX)."),
                "WMI Win32_Processor")
        }
        _ => check("cpu", "CPU", "Processor", Status::NotSupported, "Unknown",
            "Windows did not report the processor.", "WMI Win32_Processor"),
    }
}

// ---------------------------------------------------------------- GPU

pub(crate) fn is_dedicated(name: &str) -> bool {
    let n = name.to_lowercase();
    if n.contains("nvidia") {
        return true;
    }
    if n.contains("radeon") {
        // "AMD Radeon RX 7600S" is dedicated; "AMD Radeon(TM) Graphics" and "Radeon 780M" are integrated.
        return n.contains(" rx ") || n.contains("radeon pro");
    }
    if n.contains("intel") {
        // Intel Arc A-series laptop GPUs ("Arc(TM) A370M") are dedicated; UHD, Iris and plain "Arc Graphics" are not.
        return n.contains("arc(tm) a") || n.contains("arc a");
    }
    false
}

fn is_basic_adapter(name: &str) -> bool {
    name.to_lowercase().contains("microsoft basic")
}

/// "NVIDIA GeForce RTX 3050 6GB Laptop GPU" -> Some(6)
fn vram_in_name(name: &str) -> Option<f64> {
    let tokens: Vec<&str> = name.split_whitespace().collect();
    for (i, t) in tokens.iter().enumerate() {
        let upper = t.to_uppercase();
        if let Some(num) = upper.strip_suffix("GB") {
            if let Ok(v) = num.parse::<f64>() {
                return Some(v);
            }
        }
        if tokens.get(i + 1).map(|n| n.eq_ignore_ascii_case("GB")).unwrap_or(false) {
            if let Ok(v) = t.parse::<f64>() {
                return Some(v);
            }
        }
    }
    None
}

fn nvidia_for<'a>(facts: &'a Facts, gpu: &Gpu) -> Option<&'a NvidiaGpu> {
    let name = text(&gpu.name);
    facts.nvidia.iter().find(|n| text(&n.name) == name)
        .or_else(|| if name.to_lowercase().contains("nvidia") && facts.nvidia.len() == 1 {
            facts.nvidia.first()
        } else {
            None
        })
}

fn gpu_checks(facts: &Facts) -> Vec<CheckResult> {
    let mut out = Vec::new();

    if facts.gpus.is_empty() {
        out.push(check("gpu", "GPU", "Graphics", Status::NotSupported, "Unknown",
            "Windows did not report any graphics adapter.", "WMI Win32_VideoController"));
        return out;
    }

    if facts.gpus.iter().any(|g| is_basic_adapter(text(&g.name))) {
        out.push(with_rec(
            check("gpu-driver", "GPU", "Graphics driver", Status::Fail, "Not installed",
                "Windows is using its basic display driver, so a graphics chip has no proper driver. Games and video will be slow or fail.",
                "WMI Win32_VideoController"),
            "Install the graphics driver from the laptop maker or NVIDIA/AMD/Intel, then scan again before deciding.",
        ));
    }

    let dedicated: Vec<&Gpu> = facts.gpus.iter().filter(|g| is_dedicated(text(&g.name))).collect();
    if dedicated.is_empty() {
        out.push(with_rec(
            check("gpu", "GPU", "Dedicated graphics", Status::Info, "None found",
                "Only integrated graphics were found. That is fine for office work, study and video, not for modern games.",
                "WMI Win32_VideoController"),
            "If the listing says this laptop has an NVIDIA or AMD graphics card, it is missing or disabled: do not buy until that is explained.",
        ));
        return out;
    }

    for (i, gpu) in dedicated.iter().enumerate() {
        let name = text(&gpu.name);
        let id = |base: &str| if i == 0 { base.to_string() } else { format!("{base}-{i}") };
        let nv = nvidia_for(facts, gpu);

        // VRAM: most reliable source first.
        let (vram, source, reliable) = if let Some(mib) = nv.and_then(|n| n.memory_mib) {
            (Some(mib * 1024.0 * 1024.0), "nvidia-smi", true)
        } else if let Some(b) = gpu.registry_vram_bytes {
            (Some(b as f64), "display driver registry", true)
        } else if let Some(b) = gpu.wmi_vram_bytes {
            (Some(b as f64), "WMI (capped at 4 GB)", b < WMI_VRAM_CAP)
        } else {
            (None, "", false)
        };

        let mut c = match vram {
            None => check(&id("gpu"), "GPU", "Dedicated graphics", Status::NotSupported, name,
                "The graphics chip was found but its memory size could not be read.", "WMI"),
            Some(_) if !reliable => check(&id("gpu"), "GPU", "Dedicated graphics", Status::Info,
                format!("{name}, at least 4 GB"),
                "Windows cannot report graphics memory above 4 GB through this source, so the exact size is unknown. This is not a fault.",
                source),
            Some(bytes) => {
                let gb = bytes / GIB;
                match vram_in_name(name) {
                    Some(claimed) if (gb - claimed).abs() > 0.5 => with_rec(
                        check(&id("gpu"), "GPU", "Dedicated graphics", Status::Warning,
                            format!("{name}, {} reported", fmt_gib(bytes)),
                            format!("The model name says {claimed:.0} GB but the driver reports {}.", fmt_gib(bytes)),
                            source),
                        "Update the graphics driver and scan again; if it still differs, ask the seller.",
                    ),
                    _ => check(&id("gpu"), "GPU", "Dedicated graphics", Status::Pass,
                        format!("{name}, {}", fmt_gib(bytes)),
                        "The graphics chip is detected with a working driver and its memory size is confirmed.",
                        source),
                }
            }
        };
        // NVIDIA's own version ("621.24") is the one users and download pages recognise.
        if let Some(v) = nv.and_then(|n| n.driver_version.as_ref()).or(gpu.driver_version.as_ref()) {
            c.detail.push_str(&format!(" Driver {v}."));
        }
        out.push(c);

        if let Some(nv) = nv {
            if let Some(default_w) = nv.default_power_w.or(nv.power_limit_w) {
                let value = match nv.max_power_w {
                    Some(max) if max > default_w + 0.5 => format!("{default_w:.0} W (up to {max:.0} W)"),
                    _ => format!("{default_w:.0} W"),
                };
                out.push(check(&id("gpu-power"), "GPU", "Graphics power limit (TGP)", Status::Info, value,
                    "The same graphics chip ships at very different power limits, and a higher limit usually means more gaming performance. Compare this with the listing or reviews of this exact model.",
                    "nvidia-smi"));
            }
            if let Some(t) = nv.temperature_c {
                let c = if t >= 75.0 {
                    with_rec(
                        check(&id("gpu-temp"), "GPU", "Graphics temperature", Status::Warning, format!("{t:.0} °C"),
                            "The graphics chip is hot even though no test is running.",
                            "nvidia-smi"),
                        "Close games and heavy apps and scan again. If it stays hot, the fans or vents may be clogged.",
                    )
                } else {
                    check(&id("gpu-temp"), "GPU", "Graphics temperature", Status::Pass, format!("{t:.0} °C"),
                        "Normal for a laptop that is not under heavy load.", "nvidia-smi")
                };
                out.push(c);
            }
        }
    }
    out
}

// ---------------------------------------------------------------- RAM

/// "Controller0-ChannelA-DIMM0" -> "Controller0-ChannelA"
fn channel_key(slot: &str) -> String {
    slot.split("-DIMM").next().unwrap_or(slot).to_string()
}

fn ram_checks(ram: &[RamModule]) -> Vec<CheckResult> {
    let source = "WMI Win32_PhysicalMemory";
    if ram.is_empty() {
        return vec![check("ram", "Memory", "Memory (RAM)", Status::NotSupported, "Unknown",
            "Windows did not report the memory modules.", source)];
    }
    let mut out = Vec::new();

    let total: u64 = ram.iter().filter_map(|m| m.capacity_bytes).sum();
    let sizes: Vec<String> = ram.iter().filter_map(|m| m.capacity_bytes).map(|b| fmt_gib(b as f64)).collect();
    let maker = ram.iter().filter_map(|m| m.manufacturer.as_deref()).find(|s| !s.trim().is_empty()).unwrap_or("");
    out.push(check("ram", "Memory", "Memory (RAM)", Status::Info, fmt_gib(total as f64),
        format!("{} module(s): {} {}", ram.len(), sizes.join(" + "), maker).trim().to_string(), source));

    let channels: std::collections::HashSet<String> = ram.iter()
        .filter_map(|m| m.slot.as_deref()).map(channel_key).collect();
    out.push(if ram.len() >= 2 || channels.len() >= 2 {
        check("ram-channels", "Memory", "Memory channels", Status::Pass, "Dual channel",
            "Memory is spread over two channels, which gives the best speed for games and integrated graphics.", source)
    } else {
        with_rec(
            check("ram-channels", "Memory", "Memory channels", Status::Warning, "Likely single channel",
                "Only one memory module was found. Single-channel memory noticeably slows games and integrated graphics. (Some laptops with soldered memory report it as one module.)",
                source),
            "If the laptop has a free slot, adding a matching second module enables dual channel.",
        )
    });

    let rated = ram.iter().filter_map(|m| m.rated_mts).filter(|&v| v > 0).min();
    let running = ram.iter().filter_map(|m| m.running_mts).filter(|&v| v > 0).min();
    if let (Some(rated), Some(running)) = (rated, running) {
        out.push(if running < rated {
            check("ram-speed", "Memory", "Memory speed", Status::Info,
                format!("{running} of {rated} MT/s"),
                "The memory runs below its module rating. This is normal: it runs at the fastest speed the processor and laptop support.",
                source)
        } else {
            check("ram-speed", "Memory", "Memory speed", Status::Pass, format!("{running} MT/s"),
                "The memory runs at its full rated speed.", source)
        });
    }
    out
}

// ---------------------------------------------------------------- storage

fn disk_checks(disks: &[Disk]) -> Vec<CheckResult> {
    let source = "Windows Storage (Get-PhysicalDisk)";
    if disks.is_empty() {
        return vec![check("disk", "Storage", "Storage health", Status::NotSupported, "Unknown",
            "Windows did not report any drives.", source)];
    }
    disks.iter().enumerate().map(|(i, d)| {
        let id = if i == 0 { "disk".to_string() } else { format!("disk-{i}") };
        let kind = format!("{} {}", text(&d.bus_type), text(&d.media_type)).trim().to_string();
        let size = d.size_bytes.map(fmt_disk).unwrap_or_default();
        let label = format!("{} {kind}", size).trim().to_string();
        let title = if disks.len() > 1 { format!("Storage health: {}", text(&d.name)) } else { "Storage health".into() };
        let is_hdd = text(&d.media_type).eq_ignore_ascii_case("HDD");

        let c = match text(&d.health) {
            "Healthy" if is_hdd => with_rec(
                check(&id, "Storage", &title, Status::Warning, format!("Healthy, {label}"),
                    format!("{} reports no problems, but it is a hard disk, which makes the laptop much slower than an SSD.", text(&d.name)),
                    source),
                "Budget for an SSD upgrade, or ask for a lower price.",
            ),
            "Healthy" => check(&id, "Storage", &title, Status::Pass, format!("Healthy, {label}"),
                format!("{} reports no health problems.", text(&d.name)), source),
            "Warning" => with_rec(
                check(&id, "Storage", &title, Status::Warning, format!("Warning, {label}"),
                    format!("{} reports a health warning: it may be wearing out or have errors.", text(&d.name)),
                    source),
                "Back up data and check the drive with the maker's tool before buying.",
            ),
            "Unhealthy" => with_rec(
                check(&id, "Storage", &title, Status::Fail, format!("Unhealthy, {label}"),
                    format!("{} reports that it is failing.", text(&d.name)),
                    source),
                "Do not trust this drive with data. Avoid the laptop or budget for a new drive.",
            ),
            _ => check(&id, "Storage", &title, Status::NotSupported, label,
                format!("{} did not report its health.", text(&d.name)), source),
        };
        c
    }).collect()
}

// ---------------------------------------------------------------- battery

fn battery_checks(facts: &Facts, mode: Mode) -> Vec<CheckResult> {
    let source = "powercfg /batteryreport";
    let Some(b) = &facts.battery else {
        return vec![with_rec(
            check("battery", "Battery", "Battery health", Status::NotSupported, "No battery found",
                "Windows did not produce a battery report.", source),
            "If this is a laptop, make sure the battery is present and charges.",
        )];
    };
    let mut out = Vec::new();

    match (b.design_mwh, b.full_mwh) {
        (Some(design), Some(full)) if design > 0 => {
            let pct = full as f64 * 100.0 / design as f64;
            let value = format!("{pct:.1}% ({:.1} of {:.1} Wh)", full as f64 / 1000.0, design as f64 / 1000.0);
            let (pass, warn) = match mode {
                Mode::New => (95.0, 88.0),
                Mode::Used => (80.0, 60.0),
            };
            out.push(if pct >= pass {
                check("battery", "Battery", "Battery health", Status::Pass, value,
                    "The battery holds most of its original charge.", source)
            } else if pct >= warn {
                with_rec(
                    check("battery", "Battery", "Battery health", Status::Warning, value,
                        "The battery has lost some of its original capacity, so it will last less on a charge.", source),
                    match mode {
                        Mode::New => "A new battery should be close to 100%. Ask the seller, or check it again after a few full charges.",
                        Mode::Used => "Expect shorter battery life. Use it to negotiate the price.",
                    },
                )
            } else {
                with_rec(
                    check("battery", "Battery", "Battery health", Status::Fail, value,
                        "The battery has lost much of its original capacity.", source),
                    "Plan for a battery replacement and include its cost in the price.",
                )
            });
        }
        _ => out.push(check("battery", "Battery", "Battery health", Status::NotSupported, "Unknown",
            "The battery did not report its design capacity.", source)),
    }

    out.push(match (b.cycles, mode) {
        (None, _) => check("battery-cycles", "Battery", "Charge cycles", Status::NotSupported, "Not reported",
            "This battery does not report how many times it has been charged.", source),
        (Some(c), Mode::New) if c > 20 => with_rec(
            check("battery-cycles", "Battery", "Charge cycles", Status::Warning, c.to_string(),
                format!("A new laptop usually shows fewer than 20 cycles. {c} cycles suggests it was used before, refurbished or returned."),
                source),
            "Ask the seller whether this is an open-box or refurbished unit.",
        ),
        (Some(c), Mode::Used) if c > 800 => with_rec(
            check("battery-cycles", "Battery", "Charge cycles", Status::Warning, c.to_string(),
                "The battery has been through many charge cycles and is near the end of a typical lifespan.", source),
            "Expect to replace the battery soon.",
        ),
        (Some(c), _) => check("battery-cycles", "Battery", "Charge cycles", Status::Pass, c.to_string(),
            "Normal for this kind of laptop.", source),
    });
    out
}

// ---------------------------------------------------------------- display, power

fn display_check(gpus: &[Gpu]) -> CheckResult {
    let source = "WMI Win32_VideoController";
    let active = gpus.iter().find(|g| g.horizontal_res.is_some() && g.refresh_hz.is_some());
    match active {
        Some(g) => {
            let hz = g.refresh_hz.unwrap_or(0);
            let value = format!("{} × {} at {hz} Hz", g.horizontal_res.unwrap_or(0), g.vertical_res.unwrap_or(0));
            let detail = if hz <= 60 {
                "If the listing promises a 120 Hz or 144 Hz screen, set it in Settings > System > Display > Advanced display; it may only be set to 60 Hz."
            } else {
                "Resolution and refresh rate of the current screen. Check that they match the listing."
            };
            check("display", "Display", "Screen", Status::Info, value, detail, source)
        }
        None => check("display", "Display", "Screen", Status::NotSupported, "Unknown",
            "Windows did not report the current screen mode.", source),
    }
}

fn power_check(facts: &Facts) -> CheckResult {
    match facts.power.as_ref().and_then(|p| p.on_ac) {
        Some(true) => check("power", "Power", "Charger", Status::Pass, "Connected",
            "The charger is connected, so performance tests will run at full power.", "WMI BatteryStatus"),
        Some(false) => with_rec(
            check("power", "Power", "Charger", Status::Info, "Running on battery",
                "Laptops slow down on battery to save power.", "WMI BatteryStatus"),
            "Connect the charger before running performance tests, and check that it charges the laptop.",
        ),
        None => check("power", "Power", "Charger", Status::NotSupported, "Unknown",
            "Windows did not report the power source.", "WMI BatteryStatus"),
    }
}

fn not_tested_yet() -> Vec<CheckResult> {
    [
        ("test-cpu", "CPU", "CPU load and throttling test"),
        ("test-gpu", "GPU", "GPU load test"),
        ("test-ssd", "Storage", "SSD speed test"),
        ("test-manual", "Manual", "Screen, keyboard, ports, camera and audio"),
    ]
    .into_iter()
    .map(|(id, cat, title)| {
        let detail = if id == "test-cpu" {
            "Open Tests and run the CPU test. It takes one minute with the charger in."
        } else if id == "test-gpu" {
            "Open Tests and run the GPU test. It takes one minute with the charger in."
        } else if id == "test-ssd" {
            "Open Tests and run the SSD speed test. It takes about 15 seconds."
        } else {
            "This test is planned for the next TrueSpecyLap build."
        };
        check(id, cat, title, Status::NotTested, "Not run yet", detail, "TrueSpecyLap")
    })
    .collect()
}

/// Puts a test result into the report (replacing the check with the same id) and
/// recomputes the verdict.
pub fn apply_check(report: &mut ScanReport, result: CheckResult) {
    match report.checks.iter_mut().find(|c| c.id == result.id) {
        Some(c) => *c = result,
        None => report.checks.push(result),
    }
    report.verdict = verdict(&report.checks, report.mode);
}

// ---------------------------------------------------------------- summary, verdict

fn summary(facts: &Facts) -> SpecSummary {
    let laptop = facts.system.as_ref()
        .map(|s| format!("{} {}", text(&s.manufacturer), text(&s.model)).trim().to_string())
        .unwrap_or_else(|| "Unknown laptop".into());
    let cpu = facts.cpu.as_ref().map(|c| text(&c.name).to_string()).unwrap_or_default();
    let gpus: Vec<&str> = facts.gpus.iter().map(|g| text(&g.name)).filter(|n| !n.is_empty()).collect();
    let dedicated: Vec<&str> = gpus.iter().copied().filter(|n| is_dedicated(n)).collect();
    let gpu = if dedicated.is_empty() { gpus.join(", ") } else { dedicated.join(", ") };
    let ram_total: u64 = facts.ram.iter().filter_map(|m| m.capacity_bytes).sum();
    let ram = if ram_total > 0 { fmt_gib(ram_total as f64) } else { String::new() };
    let storage = facts.disks.iter()
        .map(|d| format!("{} {} {}", d.size_bytes.map(fmt_disk).unwrap_or_default(), text(&d.bus_type), text(&d.media_type)).trim().to_string())
        .collect::<Vec<_>>().join(", ");
    let os = facts.os.as_ref().map(|o| text(&o.caption).to_string()).unwrap_or_default();
    SpecSummary { laptop, cpu, gpu, ram, storage, os }
}

fn verdict(checks: &[CheckResult], mode: Mode) -> Verdict {
    let fails: Vec<&CheckResult> = checks.iter().filter(|c| c.status == Status::Fail).collect();
    let warnings: Vec<&CheckResult> = checks.iter().filter(|c| c.status == Status::Warning).collect();
    let partial = checks.iter().any(|c| c.status == Status::NotTested);

    let level = if !fails.is_empty() {
        VerdictLevel::Bad
    } else if !warnings.is_empty() {
        VerdictLevel::Caution
    } else {
        VerdictLevel::Good
    };
    let headline = match (mode, level) {
        (Mode::Used, VerdictLevel::Good) => "Looks healthy: OK to buy",
        (Mode::Used, VerdictLevel::Caution) => "Some issues: negotiate the price",
        (Mode::Used, VerdictLevel::Bad) => "Problems found: avoid, or buy only at a big discount",
        (Mode::New, VerdictLevel::Good) => "Everything checks out",
        (Mode::New, VerdictLevel::Caution) => "Check these points before the return window closes",
        (Mode::New, VerdictLevel::Bad) => "Problems found: contact the seller or return it",
    };
    let reasons = fails.iter().chain(warnings.iter())
        .map(|c| format!("{}: {}", c.title, c.value))
        .collect();
    Verdict { level, headline: headline.into(), reasons, partial }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect::parse;

    /// Real collector output from the development laptop (serial redacted).
    const DEV_LAPTOP: &str = include_str!("../fixtures/dev-laptop.json");

    fn find<'a>(r: &'a ScanReport, id: &str) -> &'a CheckResult {
        r.checks.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no check {id}"))
    }

    #[test]
    fn parses_single_objects_as_lists() {
        let f = parse(DEV_LAPTOP).unwrap();
        assert_eq!(f.disks.len(), 1, "one disk printed as a bare object");
        assert_eq!(f.nvidia.len(), 1, "one NVIDIA GPU printed as a bare object");
        assert_eq!(f.gpus.len(), 2);
    }

    #[test]
    fn reads_cpu_base_clock_for_the_load_test() {
        // The CPU load test turns "% Processor Performance" into GHz with this value.
        let f = parse(DEV_LAPTOP).unwrap();
        assert_eq!(f.cpu.and_then(|c| c.max_clock_mhz), Some(2000));
    }

    #[test]
    fn vram_uses_reliable_source_not_capped_wmi() {
        let r = evaluate(&parse(DEV_LAPTOP).unwrap(), Mode::Used);
        let gpu = find(&r, "gpu");
        assert_eq!(gpu.status, Status::Pass);
        assert!(gpu.value.contains("6 GB"), "{}", gpu.value);
    }

    #[test]
    fn capped_wmi_vram_is_never_a_failure() {
        let mut f = parse(DEV_LAPTOP).unwrap();
        f.nvidia.clear();
        for g in &mut f.gpus {
            g.registry_vram_bytes = None;
        }
        let r = evaluate(&f, Mode::Used);
        let gpu = find(&r, "gpu");
        assert_eq!(gpu.status, Status::Info);
        assert!(gpu.value.contains("at least 4 GB"));
    }

    #[test]
    fn ram_below_rating_is_normal() {
        let r = evaluate(&parse(DEV_LAPTOP).unwrap(), Mode::Used);
        assert_eq!(find(&r, "ram-channels").status, Status::Pass);
        let speed = find(&r, "ram-speed");
        assert_eq!(speed.status, Status::Info);
        assert_eq!(speed.value, "4800 of 5600 MT/s");
    }

    #[test]
    fn battery_thresholds_depend_on_mode() {
        let f = parse(DEV_LAPTOP).unwrap();
        let used = evaluate(&f, Mode::Used);
        assert_eq!(find(&used, "battery").status, Status::Warning); // 79.6%
        assert_eq!(find(&used, "battery-cycles").status, Status::Pass); // 408
        let new = evaluate(&f, Mode::New);
        assert_eq!(find(&new, "battery").status, Status::Fail);
        assert_eq!(find(&new, "battery-cycles").status, Status::Warning);
    }

    #[test]
    fn missing_sections_are_not_supported_not_failed() {
        let r = evaluate(&parse("{}").unwrap(), Mode::Used);
        assert!(r.checks.iter().all(|c| c.status != Status::Fail));
        assert_eq!(find(&r, "battery").status, Status::NotSupported);
        assert_eq!(find(&r, "disk").status, Status::NotSupported);
    }

    #[test]
    fn basic_display_driver_fails() {
        let mut f = parse(DEV_LAPTOP).unwrap();
        f.gpus[0].name = Some("Microsoft Basic Display Adapter".into());
        let r = evaluate(&f, Mode::Used);
        assert_eq!(find(&r, "gpu-driver").status, Status::Fail);
        assert_eq!(r.verdict.level, VerdictLevel::Bad);
    }

    #[test]
    fn verdict_for_dev_laptop() {
        let r = evaluate(&parse(DEV_LAPTOP).unwrap(), Mode::Used);
        assert_eq!(r.verdict.level, VerdictLevel::Caution);
        assert!(r.verdict.partial);
        assert_eq!(r.summary.storage, "512 GB NVMe SSD");
    }

    #[test]
    fn gpu_name_parsing() {
        assert_eq!(vram_in_name("NVIDIA GeForce RTX 3050 6GB Laptop GPU"), Some(6.0));
        assert_eq!(vram_in_name("NVIDIA GeForce RTX 4060 8 GB"), Some(8.0));
        assert_eq!(vram_in_name("NVIDIA GeForce RTX 4060 Laptop GPU"), None);
        assert!(is_dedicated("AMD Radeon RX 7600S"));
        assert!(!is_dedicated("AMD Radeon(TM) Graphics"));
        assert!(!is_dedicated("Intel(R) UHD Graphics"));
        assert!(is_dedicated("Intel(R) Arc(TM) A370M Graphics"));
    }
}
