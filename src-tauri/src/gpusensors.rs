//! Vendor-neutral GPU readings, no admin needed:
//! - D3DKMT (the interface Task Manager uses): adapters, temperature, fan, engine clock.
//!   Filled in by the graphics driver, so availability depends on the GPU and driver.
//! - Performance counters "GPU Engine": how busy each GPU's 3D engine is.

use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::System::Performance::*;

#[derive(Debug, Clone)]
pub struct Adapter {
    pub handle: u32,
    pub name: String,
    /// Matches the `luid_0x…_0x…` part of GPU Engine counter instance names.
    pub luid_key: String,
}

#[derive(Debug, Clone, Default)]
pub struct Reading {
    pub temp_c: Option<f64>,
    pub fan_rpm: Option<u32>,
    pub clock_mhz: Option<f64>,
}

fn query<T>(handle: u32, kind: KMTQUERYADAPTERINFOTYPE, data: &mut T) -> bool {
    let mut q = D3DKMT_QUERYADAPTERINFO {
        hAdapter: handle,
        Type: kind,
        pPrivateDriverData: data as *mut T as *mut _,
        PrivateDriverDataSize: std::mem::size_of::<T>() as u32,
    };
    unsafe { D3DKMTQueryAdapterInfo(&mut q) >= 0 }
}

fn wide(s: &[u16]) -> String {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..end]).trim().to_string()
}

/// Every GPU Windows knows, except the software "Basic Render" adapter.
pub fn adapters() -> Vec<Adapter> {
    unsafe {
        let mut e = D3DKMT_ENUMADAPTERS2::default();
        if D3DKMTEnumAdapters2(&mut e) < 0 || e.NumAdapters == 0 {
            return vec![];
        }
        let mut list = vec![std::mem::zeroed::<D3DKMT_ADAPTERINFO>(); e.NumAdapters as usize];
        e.pAdapters = list.as_mut_ptr();
        if D3DKMTEnumAdapters2(&mut e) < 0 {
            return vec![];
        }
        list.truncate(e.NumAdapters as usize);
        list.into_iter()
            .filter_map(|a| {
                let mut reg: D3DKMT_ADAPTERREGISTRYINFO = std::mem::zeroed();
                let name = if query(a.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut reg) {
                    wide(&reg.AdapterString)
                } else {
                    String::new()
                };
                if name.is_empty() || name.contains("Basic Render") {
                    D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter });
                    return None;
                }
                Some(Adapter {
                    handle: a.hAdapter,
                    name,
                    luid_key: format!(
                        "luid_0x{:08x}_0x{:08x}",
                        a.AdapterLuid.HighPart as u32, a.AdapterLuid.LowPart
                    ),
                })
            })
            .collect()
    }
}

pub fn close(adapters: &[Adapter]) {
    for a in adapters {
        unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.handle }) };
    }
}

/// Temperature, fan and 3D engine clock, where the driver reports them.
pub fn read(a: &Adapter) -> Reading {
    let mut r = Reading::default();
    let mut perf: D3DKMT_ADAPTER_PERFDATA = unsafe { std::mem::zeroed() };
    if query(a.handle, KMTQAITYPE_ADAPTERPERFDATA, &mut perf) {
        // Deci-degrees Celsius. 0 means "not reported".
        if perf.Temperature > 0 && perf.Temperature < 1500 {
            r.temp_c = Some(perf.Temperature as f64 / 10.0);
        }
        if perf.FanRPM > 0 {
            r.fan_rpm = Some(perf.FanRPM);
        }
    }
    // Node 0 is the 3D engine on every driver we know of.
    let mut node: D3DKMT_NODE_PERFDATA = unsafe { std::mem::zeroed() };
    node.NodeOrdinal = 0;
    if query(a.handle, KMTQAITYPE_NODEPERFDATA, &mut node) && node.Frequency > 0 {
        r.clock_mhz = Some(node.Frequency as f64 / 1e6);
    }
    r
}

/// Load per GPU (keyed by `luid_key`), 0–100: each engine (3D, Compute, Copy, …) is summed
/// over all processes, and the busiest engine counts, like Task Manager. NVIDIA runs WebGPU
/// compute work on a "Compute" engine, so 3D alone would read 0%.
pub struct EngineLoad {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl EngineLoad {
    pub fn open() -> Option<Self> {
        unsafe {
            let mut query = std::mem::zeroed();
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let path: Vec<u16> = r"\GPU Engine(*)\Utilization Percentage"
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let mut counter = std::mem::zeroed();
            if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                PdhCloseQuery(query);
                return None;
            }
            PdhCollectQueryData(query);
            Some(Self { query, counter })
        }
    }

    pub fn read(&self) -> Vec<(String, f64)> {
        let mut out: Vec<(String, f64)> = Vec::new();
        let mut engines: Vec<(String, f64)> = Vec::new();
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return out;
            }
            let (mut size, mut count) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut());
            if size == 0 {
                return out;
            }
            // u64 storage keeps the item array correctly aligned.
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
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
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, len)).to_lowercase();
                let Some(start) = name.find("luid_") else { continue };
                let luid: String = name[start..].chars().take(26).collect();
                let engine = name.find("engtype_").map(|i| &name[i + 8..]).unwrap_or("");
                let key = format!("{luid}|{engine}");
                let v = item.FmtValue.Anonymous.doubleValue;
                match engines.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, total)) => *total += v,
                    None => engines.push((key, v)),
                }
            }
        }
        for (key, v) in engines {
            let luid = key.split('|').next().unwrap_or_default().to_string();
            let v = v.clamp(0.0, 100.0);
            match out.iter_mut().find(|(k, _)| *k == luid) {
                Some((_, best)) => *best = best.max(v),
                None => out.push((luid, v)),
            }
        }
        out
    }
}

impl Drop for EngineLoad {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test probe_gpu_sensors -- --ignored --nocapture`
    #[test]
    #[ignore = "reads real hardware"]
    fn probe_gpu_sensors() {
        let list = adapters();
        let load = EngineLoad::open();
        for a in &list {
            println!("{} [{}] {:?}", a.name, a.luid_key, read(a));
        }
        let secs: u32 = std::env::var("PROBE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
        for _ in 0..secs {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let l = load.as_ref().map(|l| l.read()).unwrap_or_default();
            let r: Vec<String> = list.iter().map(|a| { let v = l.iter().find(|(k, _)| *k == a.luid_key).map(|x| x.1).unwrap_or(0.0); format!("{}: {:.0}% {:?}", a.name, v, read(a)) }).collect();
            println!("{}", r.join(" | "));
        }
        close(&list);
    }
}
