//! CPU load and throttling test.
//!
//! Loads every logical CPU for a fixed time and samples the real clock speed once a
//! second. A laptop with healthy cooling holds at least its base clock under full
//! load; one with clogged fans or dried thermal paste falls below it.
//!
//! Safety:
//! - Short (60 s) and needs the charger, like any game or video export would.
//! - Stops at once on: Stop button, charger removed, battery below 20 %.
//! - CPUs protect themselves from heat in hardware; the test never changes clocks,
//!   power limits or fan settings. It only does arithmetic.
//! - Load threads run at below-normal priority so Windows and the app stay responsive.
//!
//! CPU temperature cannot be read without admin rights or a driver, so the verdict is
//! based on clock speed, which is what heat actually costs the user.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::model::{CheckResult, Status};

pub const DURATION_SECS: u32 = 60;
/// Seconds at the end of the run that count as "sustained".
const SUSTAINED_WINDOW: usize = 20;
/// Seconds at the start in which the boost peak is looked for.
const PEAK_WINDOW: usize = 15;
const MIN_BATTERY_PERCENT: u8 = 20;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Seconds since the load started.
    pub t: u32,
    /// Effective clock in MHz (base clock × "% Processor Performance").
    pub mhz: Option<f64>,
    /// Overall CPU load, 0–100.
    pub load: Option<f64>,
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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerStatus {
    pub on_ac: bool,
    pub battery: Option<u8>,
    pub has_battery: bool,
}

pub fn power_status() -> PowerStatus {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        // Unknown: don't block the test on a reading we could not take.
        return PowerStatus { on_ac: true, battery: None, has_battery: false };
    }
    let has_battery = s.BatteryFlag != 128 && s.BatteryFlag != 255;
    PowerStatus {
        // 0 = on battery, 1 = on AC, 255 = unknown (treated as AC).
        on_ac: s.ACLineStatus != 0,
        battery: (has_battery && s.BatteryLifePercent <= 100).then_some(s.BatteryLifePercent),
        has_battery,
    }
}

// ------------------------------------------------------------------ PDH counters

/// Minimal wrapper over Windows performance counters (no admin needed).
struct Counters {
    query: windows_sys::Win32::System::Performance::PDH_HQUERY,
    perf: windows_sys::Win32::System::Performance::PDH_HCOUNTER,
    load: windows_sys::Win32::System::Performance::PDH_HCOUNTER,
}

impl Counters {
    fn open() -> Option<Self> {
        use windows_sys::Win32::System::Performance::*;
        unsafe {
            let mut query = std::mem::zeroed();
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let add = |path: &str| {
                let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
                let mut c = std::mem::zeroed();
                (PdhAddEnglishCounterW(query, wide.as_ptr(), 0, &mut c) == 0).then_some(c)
            };
            let perf = add(r"\Processor Information(_Total)\% Processor Performance");
            let load = add(r"\Processor Information(_Total)\% Processor Time");
            match (perf, load) {
                (Some(perf), Some(load)) => {
                    // Rate counters need a first collection to compare against.
                    PdhCollectQueryData(query);
                    Some(Self { query, perf, load })
                }
                _ => {
                    PdhCloseQuery(query);
                    None
                }
            }
        }
    }

    /// (% processor performance, % processor time) since the last call.
    fn read(&self) -> (Option<f64>, Option<f64>) {
        use windows_sys::Win32::System::Performance::*;
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return (None, None);
            }
            let get = |c| {
                let mut v: PDH_FMT_COUNTERVALUE = std::mem::zeroed();
                let ok = PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE, std::ptr::null_mut(), &mut v) == 0;
                (ok && v.CStatus == 0).then(|| v.Anonymous.doubleValue)
            };
            (get(self.perf), get(self.load))
        }
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::System::Performance::PdhCloseQuery(self.query) };
    }
}

// ------------------------------------------------------------------ load

fn load_worker(stop: Arc<AtomicBool>) {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
    let mut x = [1.0f64, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7];
    while !stop.load(Ordering::Relaxed) {
        // ~1 ms of floating-point work between stop checks.
        for _ in 0..20_000 {
            for v in x.iter_mut() {
                *v = (*v * 1.000_000_1 + 0.000_001).sqrt() + 0.5;
            }
        }
        std::hint::black_box(&x);
    }
}

// ------------------------------------------------------------------ run

/// Runs the test, calling `on_sample` once a second. `stop` is set by the Stop button.
/// Returns every sample and why the test ended.
pub fn run(
    base_mhz: Option<u32>,
    stop: Arc<AtomicBool>,
    mut on_sample: impl FnMut(&Sample),
) -> Result<(Vec<Sample>, StopReason), String> {
    let power = power_status();
    if !power.on_ac {
        return Err("Plug in the charger first. On battery, Windows limits the CPU on purpose, so the result would not mean anything.".into());
    }
    if power.battery.is_some_and(|b| b < MIN_BATTERY_PERCENT) {
        return Err(format!("Charge the battery above {MIN_BATTERY_PERCENT}% first."));
    }
    let counters = Counters::open()
        .ok_or("Windows performance counters are not available on this laptop.")?;

    stop.store(false, Ordering::SeqCst);
    let workers = thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let handles: Vec<_> = (0..workers)
        .map(|_| {
            let s = stop.clone();
            thread::spawn(move || load_worker(s))
        })
        .collect();

    let start = Instant::now();
    let mut samples = Vec::with_capacity(DURATION_SECS as usize);
    let mut reason = StopReason::Completed;

    for t in 1..=DURATION_SECS {
        // Sleep in small steps so Stop reacts within 100 ms.
        let due = start + Duration::from_secs(t as u64);
        while Instant::now() < due {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        if stop.load(Ordering::SeqCst) {
            reason = StopReason::UserStopped;
            break;
        }

        let (perf, load) = counters.read();
        let power = power_status();
        let sample = Sample {
            t,
            // The counter occasionally reads 0 for one sample; that is a glitch, not a clock.
            mhz: match (perf, base_mhz) {
                (Some(p), Some(b)) if p > 5.0 => Some(b as f64 * p / 100.0),
                _ => None,
            },
            load: load.map(|l| l.clamp(0.0, 100.0)),
            on_ac: power.on_ac,
            battery: power.battery,
        };
        on_sample(&sample);
        samples.push(sample);

        if !power.on_ac {
            reason = StopReason::ChargerRemoved;
            break;
        }
        if power.battery.is_some_and(|b| b < MIN_BATTERY_PERCENT) {
            reason = StopReason::BatteryLow;
            break;
        }
    }

    stop.store(true, Ordering::SeqCst);
    for h in handles {
        let _ = h.join();
    }
    Ok((samples, reason))
}

// ------------------------------------------------------------------ verdict

fn ghz(mhz: f64) -> String {
    format!("{:.2} GHz", mhz / 1000.0)
}

fn mean(v: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, n) = v.fold((0.0, 0usize), |(s, n), x| (s + x, n + 1));
    (n > 0).then(|| sum / n as f64)
}

/// Turns samples into the `test-cpu` check. Pure, so it is unit-tested.
pub fn evaluate(samples: &[Sample], base_mhz: Option<u32>, reason: StopReason) -> CheckResult {
    let mut c = CheckResult {
        id: "test-cpu".into(),
        category: "CPU".into(),
        title: "CPU load and throttling test".into(),
        status: Status::NotTested,
        value: String::new(),
        detail: String::new(),
        recommendation: None,
        source: "TrueSpecyLap load test, Windows performance counters".into(),
    };

    if reason != StopReason::Completed {
        c.value = "Stopped early".into();
        c.detail = match reason {
            StopReason::UserStopped => "The test was stopped before it finished, so there is no result.",
            StopReason::ChargerRemoved => "The charger was removed, so the test stopped. Run it again with the charger in.",
            StopReason::BatteryLow => "The battery ran low, so the test stopped. Charge the laptop and run it again.",
            StopReason::Completed => unreachable!(),
        }
        .into();
        return c;
    }

    let Some(base) = base_mhz.filter(|&b| b > 0).map(f64::from) else {
        c.status = Status::NotSupported;
        c.value = "No result".into();
        c.detail = "Windows does not report this processor's base clock, so the speed under load cannot be judged.".into();
        return c;
    };

    let clocks: Vec<f64> = samples.iter().filter_map(|s| s.mhz).collect();
    if clocks.len() < SUSTAINED_WINDOW + 10 {
        c.status = Status::NotSupported;
        c.value = "No result".into();
        c.detail = "Windows did not report the CPU clock during the test.".into();
        return c;
    }

    let peak = clocks
        .iter()
        .take(PEAK_WINDOW)
        .collect::<Vec<_>>()
        .windows(3)
        .map(|w| (w[0] + w[1] + w[2]) / 3.0)
        .fold(0.0f64, f64::max);
    let sustained = mean(clocks.iter().rev().take(SUSTAINED_WINDOW).copied()).unwrap_or(0.0);
    let load = mean(samples.iter().rev().take(SUSTAINED_WINDOW).filter_map(|s| s.load)).unwrap_or(100.0);
    let of_base = sustained / base;
    let drop = if peak > 0.0 { (1.0 - sustained / peak).max(0.0) * 100.0 } else { 0.0 };

    c.value = format!("{} sustained", ghz(sustained));
    let numbers = format!(
        "Under full load for {DURATION_SECS} seconds the CPU held {} (base clock {}, peak {}, {:.0}% below peak).",
        ghz(sustained), ghz(base), ghz(peak), drop
    );

    if load < 80.0 {
        c.status = Status::Info;
        c.detail = format!("{numbers} The CPU only reached {load:.0}% load, so this result is not reliable.");
        c.recommendation = Some("Close other apps and run the test again.".into());
    } else if of_base >= 0.95 {
        c.status = Status::Pass;
        c.detail = format!("{numbers} Staying at or above base clock means the cooling keeps up. Dropping from the short boost peak is normal.");
    } else if of_base >= 0.6 {
        c.status = Status::Warning;
        c.detail = format!("{numbers} It fell below its base clock, which usually means it is getting too hot.");
        c.recommendation = Some("Set Windows power mode to Best performance and run the test again. If it still slows down, the fan may be clogged or the thermal paste dried out: budget for a cleaning, or negotiate the price.".into());
    } else {
        c.status = Status::Fail;
        c.detail = format!("{numbers} That is far below its base clock: the laptop slows down heavily under load.");
        c.recommendation = Some("Expect poor performance in games and heavy work. Unless the power mode was set to save battery, the cooling needs service (cleaning and new thermal paste).".into());
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_of(mhz: impl Fn(u32) -> f64, load: f64) -> Vec<Sample> {
        (1..=DURATION_SECS)
            .map(|t| Sample { t, mhz: Some(mhz(t)), load: Some(load), on_ac: true, battery: Some(80) })
            .collect()
    }

    #[test]
    fn holds_base_clock_passes_even_after_boost_drop() {
        // Boosts to 4.0 GHz, settles at 2.9 GHz on a 2.0 GHz base: normal laptop behaviour.
        let s = run_of(|t| if t < 10 { 4000.0 } else { 2900.0 }, 100.0);
        let c = evaluate(&s, Some(2000), StopReason::Completed);
        assert_eq!(c.status, Status::Pass);
        assert_eq!(c.value, "2.90 GHz sustained");
    }

    #[test]
    fn below_base_is_a_warning_far_below_is_a_fail() {
        let warn = evaluate(&run_of(|_| 1600.0, 100.0), Some(2000), StopReason::Completed);
        assert_eq!(warn.status, Status::Warning);
        let fail = evaluate(&run_of(|_| 1000.0, 100.0), Some(2000), StopReason::Completed);
        assert_eq!(fail.status, Status::Fail);
    }

    #[test]
    fn low_load_is_not_judged() {
        let c = evaluate(&run_of(|_| 1000.0, 50.0), Some(2000), StopReason::Completed);
        assert_eq!(c.status, Status::Info);
    }

    #[test]
    fn stopped_or_unknown_base_never_counts_against_the_laptop() {
        let s = run_of(|_| 1000.0, 100.0);
        for r in [StopReason::UserStopped, StopReason::ChargerRemoved, StopReason::BatteryLow] {
            assert_eq!(evaluate(&s[..10], Some(2000), r).status, Status::NotTested);
        }
        assert_eq!(evaluate(&s, None, StopReason::Completed).status, Status::NotSupported);
    }

    #[test]
    fn power_status_reads() {
        let p = power_status();
        assert!(p.battery.is_none_or(|b| b <= 100));
    }
}

#[cfg(test)]
mod real {
    /// Runs the real 60 s test on this machine: `cargo test real_cpu_test -- --ignored --nocapture`
    #[test]
    #[ignore = "loads the CPU for 60 seconds"]
    fn real_cpu_test() {
        use std::sync::{atomic::AtomicBool, Arc};
        let base = std::env::var("BASE_MHZ").ok().and_then(|s| s.parse().ok()).or(Some(2000));
        let (samples, reason) = super::run(base, Arc::new(AtomicBool::new(false)), |s| {
            println!("{:>2}s {:>6.0} MHz load {:>3.0}% ac={} bat={:?}", s.t, s.mhz.unwrap_or(0.0), s.load.unwrap_or(0.0), s.on_ac, s.battery);
        })
        .expect("test could not start");
        let c = super::evaluate(&samples, base, reason);
        println!("{:?} | {} | {}", c.status, c.value, c.detail);
    }
}
