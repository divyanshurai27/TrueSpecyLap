//! Before a load test: is something else already keeping the CPU, GPU or disk busy?
//! A busy background program steals from the test and can make a good laptop look bad.
//! Reads the same Windows performance counters as Task Manager; no admin needed.

use serde::Serialize;
use std::collections::HashMap;
use std::time::Duration;
use windows_sys::Win32::System::Performance::*;

use crate::gpusensors::EngineLoad;

/// Lets values go above 100 (a process on several cores); not exported by windows-sys.
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;
const WINDOW: Duration = Duration::from_millis(2000);

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestKind {
    Cpu,
    Gpu,
    Ssd,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    pub name: String,
    /// Share of the whole processor, like Task Manager's CPU column.
    pub cpu_pct: f64,
    pub gpu_pct: f64,
    pub disk_mbs: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub busy: bool,
    pub cpu_pct: f64,
    pub gpu_pct: Option<f64>,
    pub disk_mbs: f64,
    /// The programs using the most, busiest first.
    pub top: Vec<Program>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

struct Query(PDH_HQUERY);

impl Drop for Query {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.0) };
    }
}

impl Query {
    fn open() -> Option<Self> {
        let mut q = std::ptr::null_mut();
        (unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut q) } == 0).then_some(Self(q))
    }

    fn add(&self, path: &str) -> Option<PDH_HCOUNTER> {
        let mut c = std::ptr::null_mut();
        (unsafe { PdhAddEnglishCounterW(self.0, wide(path).as_ptr(), 0, &mut c) } == 0).then_some(c)
    }

    fn collect(&self) -> bool {
        unsafe { PdhCollectQueryData(self.0) == 0 }
    }
}

fn value(c: PDH_HCOUNTER) -> Option<f64> {
    let mut v: PDH_FMT_COUNTERVALUE = unsafe { std::mem::zeroed() };
    let ok = unsafe { PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100, std::ptr::null_mut(), &mut v) } == 0;
    (ok && v.CStatus == 0).then(|| unsafe { v.Anonymous.doubleValue })
}

/// Every instance of a wildcard counter, as (instance name, value).
fn values(c: PDH_HCOUNTER) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    unsafe {
        let fmt = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100;
        let (mut size, mut count) = (0u32, 0u32);
        PdhGetFormattedCounterArrayW(c, fmt, &mut size, &mut count, std::ptr::null_mut());
        if size == 0 {
            return out;
        }
        // u64 storage keeps the item array correctly aligned.
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(c, fmt, &mut size, &mut count, items) != 0 {
            return out;
        }
        for i in 0..count as usize {
            let item = &*items.add(i);
            if item.FmtValue.CStatus != 0 {
                continue;
            }
            let mut len = 0;
            while *item.szName.add(len) != 0 {
                len += 1;
            }
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, len));
            out.push((name, item.FmtValue.Anonymous.doubleValue));
        }
    }
    out
}

/// "chrome#4" → "chrome": several processes of one program count together.
fn program_name(instance: &str) -> &str {
    instance.split('#').next().unwrap_or(instance)
}

/// The id after "pid_" in a GPU engine instance name.
fn gpu_pid(instance: &str) -> Option<u32> {
    let rest = &instance[instance.find("pid_")? + 4..];
    rest.split('_').next()?.parse().ok()
}

/// Watches the system for a couple of seconds. Blocks.
pub fn measure() -> Result<Activity, String> {
    let q = Query::open().ok_or("Windows performance counters are not available.")?;
    // % Processor Time, the same measure as the per-program numbers below. (% Processor
    // Utility, Task Manager's total, also counts turbo speed and reads higher.)
    let total_cpu = q.add(r"\Processor Information(_Total)\% Processor Time")
        .ok_or("Windows performance counters are not available.")?;
    let disk = q.add(r"\PhysicalDisk(_Total)\Disk Bytes/sec");
    let proc_cpu = q.add(r"\Process(*)\% Processor Time");
    let proc_io = q.add(r"\Process(*)\IO Data Bytes/sec");
    let proc_pid = q.add(r"\Process(*)\ID Process");
    let gpu_proc = q.add(r"\GPU Engine(*)\Utilization Percentage");
    let gpu = EngineLoad::open();

    q.collect();
    std::thread::sleep(WINDOW);
    if !q.collect() {
        return Err("Could not read Windows performance counters.".into());
    }

    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let me = std::process::id();
    let mut programs: HashMap<String, Program> = HashMap::new();
    let mut pid_name: HashMap<u32, String> = HashMap::new();
    let mut own: Vec<String> = Vec::new();
    let skip = |n: &str| matches!(n, "_Total" | "Idle");

    if let Some(c) = proc_pid {
        for (inst, pid) in values(c) {
            if pid as u32 == me {
                own.push(inst);
            } else if !skip(&inst) {
                pid_name.insert(pid as u32, program_name(&inst).to_string());
            }
        }
    }
    // This app's own process is left out.
    let mine = |inst: &str| own.iter().any(|o| o == inst);
    if let Some(c) = proc_cpu {
        for (inst, v) in values(c) {
            if skip(&inst) || mine(&inst) {
                continue;
            }
            entry(&mut programs, program_name(&inst)).cpu_pct += v / cpus;
        }
    }
    if let Some(c) = proc_io {
        for (inst, v) in values(c) {
            if skip(&inst) || mine(&inst) {
                continue;
            }
            entry(&mut programs, program_name(&inst)).disk_mbs += v / 1e6;
        }
    }
    if let Some(c) = gpu_proc {
        // Per program, the busiest single engine (Task Manager's GPU column works the same way).
        let mut per: HashMap<(u32, String), f64> = HashMap::new();
        for (inst, v) in values(c) {
            let Some(pid) = gpu_pid(&inst) else { continue };
            let engine = inst.find("engtype_").map(|i| inst[i..].to_string()).unwrap_or_default();
            *per.entry((pid, engine)).or_default() += v;
        }
        for ((pid, _), v) in per {
            if let Some(name) = pid_name.get(&pid).cloned() {
                let p = entry(&mut programs, &name);
                p.gpu_pct = p.gpu_pct.max(v.min(100.0));
            }
        }
    }

    let cpu_pct = value(total_cpu).unwrap_or(0.0).clamp(0.0, 100.0);
    let disk_mbs = disk.and_then(value).unwrap_or(0.0) / 1e6;
    let gpu_pct = gpu.map(|g| g.read().into_iter().map(|(_, v)| v).fold(0.0, f64::max));

    let mut top: Vec<Program> = programs
        .into_values()
        .filter(|p| p.cpu_pct >= 3.0 || p.gpu_pct >= 5.0 || p.disk_mbs >= 5.0)
        .collect();
    // Rank by how much of a test's resource each one takes: rough, but matches what a person sees.
    top.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    top.truncate(4);

    Ok(Activity { busy: false, cpu_pct, gpu_pct, disk_mbs, top })
}

fn entry<'a>(programs: &'a mut HashMap<String, Program>, name: &str) -> &'a mut Program {
    programs.entry(name.to_string()).or_insert_with(|| Program { name: name.to_string(), ..Default::default() })
}

fn weight(p: &Program) -> f64 {
    p.cpu_pct + p.gpu_pct + p.disk_mbs / 2.0
}

/// Busy enough to skew this test? An idle laptop sits at 2–15% CPU.
/// The CPU test measures clock speed with every core loaded anyway, so only heavy background
/// work matters to it; the GPU and SSD tests share their device directly.
pub fn judge(mut a: Activity, kind: TestKind) -> Activity {
    let gpu = a.gpu_pct.unwrap_or(0.0);
    a.busy = match kind {
        TestKind::Cpu => a.cpu_pct >= 35.0,
        TestKind::Gpu => gpu >= 20.0 || a.cpu_pct >= 40.0,
        TestKind::Ssd => a.disk_mbs >= 20.0 || a.cpu_pct >= 50.0,
    };
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn activity(cpu: f64, gpu: f64, disk: f64) -> Activity {
        Activity { busy: false, cpu_pct: cpu, gpu_pct: Some(gpu), disk_mbs: disk, top: vec![] }
    }

    #[test]
    fn each_test_cares_about_its_own_resource() {
        assert!(judge(activity(40.0, 0.0, 0.0), TestKind::Cpu).busy);
        assert!(!judge(activity(20.0, 0.0, 0.0), TestKind::Cpu).busy);
        assert!(!judge(activity(20.0, 0.0, 0.0), TestKind::Gpu).busy);
        assert!(!judge(activity(20.0, 0.0, 0.0), TestKind::Ssd).busy);
        assert!(judge(activity(3.0, 30.0, 0.0), TestKind::Gpu).busy);
        assert!(judge(activity(3.0, 0.0, 50.0), TestKind::Ssd).busy);
        assert!(!judge(activity(4.0, 3.0, 1.0), TestKind::Cpu).busy);
    }

    #[test]
    fn names_and_ids_are_parsed() {
        assert_eq!(program_name("chrome#12"), "chrome");
        assert_eq!(gpu_pid("pid_1234_luid_0x00000000_0x0000d6a9_phys_0_eng_0_engtype_3D"), Some(1234));
        assert_eq!(gpu_pid("luid_0x0"), None);
    }

    /// cargo test real_background -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_background() {
        let a = measure().unwrap();
        println!("{a:#?}");
        assert!(a.cpu_pct >= 0.0 && a.cpu_pct <= 100.0);
    }
}
