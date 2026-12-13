//! GPU load test: monitoring and verdict. The load itself runs in a separate webview
//! window (WebGPU compute, see `src/gpuLoad.ts`) that is started on the dedicated GPU.
//!
//! Safety:
//! - 60 seconds, charger required, like a short gaming session.
//! - Stops at once on: Stop / window closed, charger removed, battery below 20 %,
//!   GPU at TEMP_LIMIT_C or hotter, or the graphics driver resetting the GPU.
//! - GPUs also protect themselves in hardware; nothing is overclocked or changed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::cputest::power_status;
use crate::gpusensors::{self, Adapter, EngineLoad};
use crate::model::{CheckResult, Status};

pub const DURATION_SECS: u32 = 60;
/// The test stops here. Laptop GPUs usually slow themselves down at 87–93 °C.
pub const TEMP_LIMIT_C: f64 = 93.0;
/// Peak temperature from which a laptop GPU is "running hot".
const HOT_C: f64 = 87.0;
const MIN_BATTERY_PERCENT: u8 = 20;
const PEAK_WINDOW: usize = 15;
const SUSTAINED_WINDOW: usize = 20;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuSample {
    pub t: u32,
    /// The GPU doing the work (the busiest one so far).
    pub gpu: String,
    pub load: Option<f64>,
    pub temp_c: Option<f64>,
    pub clock_mhz: Option<f64>,
    pub on_ac: bool,
    pub battery: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StopReason {
    Completed,
    UserStopped,
    ChargerRemoved,
    BatteryLow,
    TooHot,
    DriverReset,
}

/// What the test needs to know about the laptop's GPUs, for the verdict.
#[derive(Debug, Clone, Default)]
pub struct GpuSetup {
    pub dedicated: Vec<String>,
}

pub fn precheck() -> Result<(), String> {
    let power = power_status();
    if !power.on_ac {
        return Err("Plug in the charger first. On battery, Windows limits the graphics card on purpose, so the result would not mean anything.".into());
    }
    if power.battery.is_some_and(|b| b < MIN_BATTERY_PERCENT) {
        return Err(format!("Charge the battery above {MIN_BATTERY_PERCENT}% first."));
    }
    Ok(())
}

/// Samples once a second while the load window runs. `stop` is set by Stop, the load
/// window closing, or `driver_reset`.
pub fn monitor(
    stop: Arc<AtomicBool>,
    driver_reset: Arc<AtomicBool>,
    mut on_sample: impl FnMut(&GpuSample),
) -> (Vec<GpuSample>, StopReason, GpuSetup) {
    let adapters = gpusensors::adapters();
    let setup = GpuSetup {
        dedicated: adapters
            .iter()
            .filter(|a| crate::evaluate::is_dedicated(&a.name))
            .map(|a| a.name.clone())
            .collect(),
    };
    let engine = EngineLoad::open();
    let mut total_load = vec![0.0f64; adapters.len()];

    let start = Instant::now();
    let mut samples = Vec::with_capacity(DURATION_SECS as usize);
    let mut reason = StopReason::Completed;

    for t in 1..=DURATION_SECS {
        let due = start + Duration::from_secs(t as u64);
        while Instant::now() < due && !stop.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(100));
        }
        if driver_reset.load(Ordering::SeqCst) {
            reason = StopReason::DriverReset;
            break;
        }
        if stop.load(Ordering::SeqCst) {
            reason = StopReason::UserStopped;
            break;
        }

        let loads = engine.as_ref().map(|e| e.read()).unwrap_or_default();
        let load_of = |a: &Adapter| loads.iter().find(|(k, _)| *k == a.luid_key).map(|x| x.1);
        for (i, a) in adapters.iter().enumerate() {
            total_load[i] += load_of(a).unwrap_or(0.0);
        }
        // The busiest GPU so far; before any load shows, prefer a dedicated one.
        let pick = (0..adapters.len()).max_by(|&a, &b| {
            let key = |i: usize| (total_load[i], crate::evaluate::is_dedicated(&adapters[i].name));
            key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
        });
        let power = power_status();
        let sample = match pick.map(|i| &adapters[i]) {
            Some(a) => {
                let r = gpusensors::read(a);
                GpuSample {
                    t,
                    gpu: a.name.clone(),
                    load: load_of(a),
                    temp_c: r.temp_c,
                    clock_mhz: r.clock_mhz,
                    on_ac: power.on_ac,
                    battery: power.battery,
                }
            }
            None => GpuSample { t, gpu: String::new(), load: None, temp_c: None, clock_mhz: None, on_ac: power.on_ac, battery: power.battery },
        };
        on_sample(&sample);
        let hot = sample.temp_c.is_some_and(|c| c >= TEMP_LIMIT_C);
        samples.push(sample);

        if hot {
            reason = StopReason::TooHot;
            break;
        }
        if !power.on_ac {
            reason = StopReason::ChargerRemoved;
            break;
        }
        if power.battery.is_some_and(|b| b < MIN_BATTERY_PERCENT) {
            reason = StopReason::BatteryLow;
            break;
        }
    }
    gpusensors::close(&adapters);
    (samples, reason, setup)
}

// ------------------------------------------------------------------ verdict

fn mean(v: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, n) = v.fold((0.0, 0usize), |(s, n), x| (s + x, n + 1));
    (n > 0).then(|| sum / n as f64)
}

/// Turns samples into the `test-gpu` check. Pure, so it is unit-tested.
pub fn evaluate(samples: &[GpuSample], reason: StopReason, setup: &GpuSetup) -> CheckResult {
    let mut c = CheckResult {
        id: "test-gpu".into(),
        category: "GPU".into(),
        title: "GPU load test".into(),
        status: Status::NotTested,
        value: String::new(),
        detail: String::new(),
        recommendation: None,
        source: "TrueSpecyLap load test (WebGPU), Windows graphics driver readings".into(),
    };
    let gpu = samples.last().map(|s| s.gpu.clone()).unwrap_or_default();
    let peak_temp = samples.iter().filter_map(|s| s.temp_c).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));

    match reason {
        StopReason::Completed => {}
        StopReason::TooHot => {
            c.status = Status::Fail;
            c.value = format!("{:.0}°C, stopped", peak_temp.unwrap_or(TEMP_LIMIT_C));
            c.detail = format!(
                "The {gpu} reached {TEMP_LIMIT_C:.0}°C within {} seconds, so the test stopped to protect it. A healthy laptop stays cooler than this.",
                samples.len()
            );
            c.recommendation = Some("The cooling needs service (cleaning and new thermal paste) before gaming or heavy work. Use it to negotiate the price.".into());
            return c;
        }
        StopReason::DriverReset => {
            c.status = Status::Warning;
            c.value = "Driver reset".into();
            c.detail = "The graphics driver reset the GPU while it was under load. This can be a driver problem or a hardware fault.".into();
            c.recommendation = Some("Update the graphics driver and run the test again. If it happens again, the graphics card may be faulty.".into());
            return c;
        }
        other => {
            c.value = "Stopped early".into();
            c.detail = match other {
                StopReason::ChargerRemoved => "The charger was removed, so the test stopped. Run it again with the charger in.",
                StopReason::BatteryLow => "The battery ran low, so the test stopped. Charge the laptop and run it again.",
                _ => "The test was stopped before it finished, so there is no result.",
            }
            .into();
            return c;
        }
    }

    let load = mean(samples.iter().rev().take(SUSTAINED_WINDOW).filter_map(|s| s.load)).unwrap_or(0.0);
    if load < 70.0 {
        c.status = Status::Info;
        c.value = "Not fully loaded".into();
        c.detail = format!("The {gpu} only reached {load:.0}% load, so this result is not reliable.");
        c.recommendation = Some("Keep the test window open and in front, close games and video apps, and run the test again.".into());
        return c;
    }
    if !setup.dedicated.is_empty() && !setup.dedicated.contains(&gpu) {
        c.status = Status::Info;
        c.value = "Ran on integrated graphics".into();
        c.detail = format!(
            "Windows ran the test on the {gpu} instead of the {}, so the dedicated graphics card was not tested.",
            setup.dedicated.join(", ")
        );
        c.recommendation = Some("Open Windows Settings > System > Display > Graphics, set TrueSpecyLap to High performance, and run the test again.".into());
        return c;
    }

    let Some(peak) = peak_temp else {
        c.status = Status::Pass;
        c.value = "Stable".into();
        c.detail = format!(
            "The {gpu} ran at full load for {DURATION_SECS} seconds without errors. This graphics driver does not report temperature, so heat was not checked."
        );
        return c;
    };

    let clocks: Vec<f64> = samples.iter().filter_map(|s| s.clock_mhz).collect();
    let clock_peak = clocks.iter().take(PEAK_WINDOW).copied().fold(0.0f64, f64::max);
    let clock_sustained = mean(clocks.iter().rev().take(SUSTAINED_WINDOW).copied()).unwrap_or(0.0);
    let clock_drop = if clock_peak > 0.0 && clocks.len() >= SUSTAINED_WINDOW + 10 {
        (1.0 - clock_sustained / clock_peak).max(0.0) * 100.0
    } else {
        0.0
    };
    let clock_text = if clock_peak > 0.0 {
        format!(" Clock: {clock_peak:.0} MHz at the start, {clock_sustained:.0} MHz at the end.")
    } else {
        String::new()
    };

    c.value = format!("{peak:.0}°C max");
    let numbers = format!("At full load for {DURATION_SECS} seconds the {gpu} reached {peak:.0}°C.{clock_text}");
    if peak >= HOT_C {
        c.status = Status::Warning;
        c.detail = format!("{numbers} That is hot for one minute of load: in long games it will slow down to protect itself.");
        c.recommendation = Some("The fans or heatsink may be dusty, or the thermal paste dried out. Budget for a cleaning, or use it to negotiate the price.".into());
    } else if clock_drop > 25.0 && peak >= 80.0 {
        c.status = Status::Warning;
        c.detail = format!("{numbers} The clock fell by {clock_drop:.0}% as it heated up, which means heat is slowing it down.");
        c.recommendation = Some("Clean the fans and check the thermal paste before long gaming sessions.".into());
    } else {
        c.status = Status::Pass;
        c.detail = format!("{numbers} The cooling keeps the graphics card at a safe temperature under load.");
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(gpu: &str, temp: impl Fn(u32) -> Option<f64>, load: f64) -> Vec<GpuSample> {
        (1..=DURATION_SECS)
            .map(|t| GpuSample { t, gpu: gpu.into(), load: Some(load), temp_c: temp(t), clock_mhz: Some(1900.0), on_ac: true, battery: Some(80) })
            .collect()
    }
    const RTX: &str = "NVIDIA GeForce RTX 3050 6GB Laptop GPU";
    fn setup() -> GpuSetup {
        GpuSetup { dedicated: vec![RTX.into()] }
    }

    #[test]
    fn cool_gpu_passes_hot_gpu_warns() {
        let ok = evaluate(&run(RTX, |t| Some(45.0 + t as f64 * 0.4), 99.0), StopReason::Completed, &setup());
        assert_eq!((ok.status, ok.value.as_str()), (Status::Pass, "69°C max"));
        let hot = evaluate(&run(RTX, |_| Some(89.0), 99.0), StopReason::Completed, &setup());
        assert_eq!(hot.status, Status::Warning);
    }

    #[test]
    fn safety_stop_at_limit_fails() {
        let c = evaluate(&run(RTX, |_| Some(93.5), 99.0)[..20], StopReason::TooHot, &setup());
        assert_eq!(c.status, Status::Fail);
    }

    #[test]
    fn integrated_gpu_on_a_gaming_laptop_is_not_judged() {
        let c = evaluate(&run("Intel(R) UHD Graphics", |_| None, 99.0), StopReason::Completed, &setup());
        assert_eq!(c.status, Status::Info);
        assert_eq!(c.value, "Ran on integrated graphics");
    }

    #[test]
    fn no_temperature_means_stability_only() {
        let c = evaluate(&run("AMD Radeon(TM) Graphics", |_| None, 97.0), StopReason::Completed, &GpuSetup::default());
        assert_eq!((c.status, c.value.as_str()), (Status::Pass, "Stable"));
    }

    #[test]
    fn low_load_or_user_stop_never_counts_against_the_laptop() {
        let low = evaluate(&run(RTX, |_| Some(60.0), 30.0), StopReason::Completed, &setup());
        assert_eq!(low.status, Status::Info);
        let stopped = evaluate(&run(RTX, |_| Some(60.0), 99.0)[..5], StopReason::UserStopped, &setup());
        assert_eq!(stopped.status, Status::NotTested);
    }
}
