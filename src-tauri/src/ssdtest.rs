//! SSD speed test on the Windows drive.
//!
//! Safety:
//! - Works only on a new temporary file in %TEMP%. No existing file is read or touched.
//! - The file is opened with FILE_FLAG_DELETE_ON_CLOSE: Windows deletes it when the test
//!   ends, fails, or the app is killed.
//! - Writes 1 GiB once. SSDs are rated for hundreds of terabytes of writes, so this is
//!   negligible wear. The test refuses to run with less than 5 GiB free.
//! - Reads and writes bypass the Windows cache (FILE_FLAG_NO_BUFFERING) so the numbers
//!   are the drive's, not memory's. Writes are flushed to flash before the clock stops,
//!   but not forced through one by one (write-through), which no real app does and which
//!   makes DRAM-less SSDs look several times slower than they are.

use std::alloc::{alloc_zeroed, dealloc, Layout};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::model::{CheckResult, Status};

const GIB: u64 = 1024 * 1024 * 1024;
pub const FILE_SIZE: u64 = GIB;
const MIN_FREE: u64 = 5 * GIB;
const SEQ_BLOCK: usize = 8 * 1024 * 1024;
const RAND_BLOCK: usize = 4096;
const RAND_THREADS: usize = 8;
const RAND_SECS: u64 = 5;
const SEQ_THREADS: usize = 4;

const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;

/// What the scan knows about the drive Windows is on.
#[derive(Debug, Clone, Default)]
pub struct SystemDisk {
    pub name: String,
    /// "NVMe", "SATA", "USB", …
    pub bus: String,
    /// "SSD", "HDD", "Unspecified"
    pub media: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// "prepare", "write", "read" or "random"
    pub phase: &'static str,
    /// 0–1 within the phase.
    pub done: f64,
    /// Speed so far in this phase, MB/s.
    pub mbps: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Speeds {
    pub seq_write: f64,
    pub seq_read: f64,
    pub random_read: f64,
    pub random_iops: f64,
    /// Free and total space on drive C:, bytes.
    pub free_bytes: u64,
    pub total_bytes: u64,
}

/// A page-aligned buffer, as unbuffered I/O requires.
struct Aligned {
    ptr: *mut u8,
    layout: Layout,
}
unsafe impl Send for Aligned {}
unsafe impl Sync for Aligned {}
impl Aligned {
    fn new(size: usize) -> Self {
        let layout = Layout::from_size_align(size, 4096).unwrap();
        let ptr = unsafe { alloc_zeroed(layout) };
        assert!(!ptr.is_null(), "out of memory");
        Self { ptr, layout }
    }
    fn slice(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.layout.size()) }
    }
}
impl Drop for Aligned {
    fn drop(&mut self) {
        unsafe { dealloc(self.ptr, self.layout) };
    }
}

/// (free, total) bytes on the drive holding `dir`.
fn free_space(dir: &std::path::Path) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = dir.as_os_str().encode_wide_null();
    let (mut free, mut total) = (0u64, 0u64);
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    (ok != 0).then_some((free, total))
}

trait WideNull {
    fn encode_wide_null(&self) -> Vec<u16>;
}
impl WideNull for std::ffi::OsStr {
    fn encode_wide_null(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(Some(0)).collect()
    }
}

/// Reads or writes the whole file in SEQ_BLOCK blocks from SEQ_THREADS threads.
/// Returns MB/s, or None if stopped.
fn parallel_seq(
    open: &(dyn Fn() -> Result<File, String> + Sync),
    pattern: &Aligned,
    write: bool,
    stop: &AtomicBool,
    on_progress: &mut impl FnMut(&Progress),
) -> Result<Option<f64>, String> {
    let blocks = FILE_SIZE / SEQ_BLOCK as u64;
    let next = AtomicU64::new(0);
    let done = AtomicU64::new(0);
    let error = std::sync::Mutex::new(None::<String>);
    let handles = (0..SEQ_THREADS).map(|_| open()).collect::<Result<Vec<_>, _>>()?;
    let phase = if write { "write" } else { "read" };
    let start = Instant::now();
    std::thread::scope(|s| {
        for file in &handles {
            let (next, done, error) = (&next, &done, &error);
            s.spawn(move || {
                let mut b = Aligned::new(SEQ_BLOCK);
                b.slice().copy_from_slice(unsafe { std::slice::from_raw_parts(pattern.ptr, SEQ_BLOCK) });
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= blocks || stop.load(Ordering::Relaxed) || error.lock().unwrap().is_some() {
                        return;
                    }
                    let offset = i * SEQ_BLOCK as u64;
                    let r = if write { file.seek_write(b.slice(), offset) } else { file.seek_read(b.slice(), offset) };
                    match r {
                        Ok(n) if n == SEQ_BLOCK => {
                            done.fetch_add(1, Ordering::Relaxed);
                        }
                        Ok(_) => {
                            *error.lock().unwrap() = Some("The test file returned less data than expected.".into());
                            return;
                        }
                        Err(e) => {
                            *error.lock().unwrap() = Some(format!("The speed test could not {} the test file: {e}", phase));
                            return;
                        }
                    }
                }
            });
        }
        while done.load(Ordering::Relaxed) < blocks && !stop.load(Ordering::SeqCst) && error.lock().unwrap().is_none() {
            std::thread::sleep(Duration::from_millis(150));
            let d = done.load(Ordering::Relaxed);
            on_progress(&Progress { phase, done: d as f64 / blocks as f64, mbps: mbps(d * SEQ_BLOCK as u64, start.elapsed().as_secs_f64()) });
        }
    });
    if let Some(e) = error.into_inner().unwrap() {
        return Err(e);
    }
    if stop.load(Ordering::SeqCst) {
        return Ok(None);
    }
    // Writes count once the drive has them on flash, not in its small cache.
    if write {
        for f in &handles {
            f.sync_all().map_err(|e| format!("Flushing the test file failed: {e}"))?;
        }
    }
    Ok(Some(mbps(FILE_SIZE, start.elapsed().as_secs_f64())))
}

fn mbps(bytes: u64, secs: f64) -> f64 {
    bytes as f64 / 1_000_000.0 / secs.max(1e-6)
}

/// Runs write, read and random-read phases. Returns `None` if stopped.
pub fn run(stop: Arc<AtomicBool>, mut on_progress: impl FnMut(&Progress)) -> Result<Option<Speeds>, String> {
    let dir = std::env::temp_dir();
    let space = free_space(&dir);
    if let Some((free, _)) = space {
        if free < MIN_FREE {
            return Err(format!(
                "Drive C: has only {:.1} GB free. The test needs at least 5 GB free, so it did not run.",
                free as f64 / 1e9
            ));
        }
    }
    let path = dir.join(format!("truespecylap-ssd-{}.tmp", std::process::id()));
    let mut file: File = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_DELETE_ON_CLOSE)
        .open(&path)
        .map_err(|e| format!("Could not create the test file: {e}"))?;

    let mut speeds = Speeds::default();
    if let Some((free, total)) = space {
        speeds.free_bytes = free;
        speeds.total_bytes = total;
    }
    let mut buf = Aligned::new(SEQ_BLOCK);
    // Incompressible data, so drives that compress cannot cheat.
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for chunk in buf.slice().chunks_exact_mut(8) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        chunk.copy_from_slice(&x.to_le_bytes());
    }
    let blocks = FILE_SIZE / SEQ_BLOCK as u64;

    // Sequential write: the file is written once, in order, and flushed to flash. This
    // first write is the one measured: a second pass would land after the drive's fast
    // SLC cache is full and show a slower speed than people see when copying files.
    let start = Instant::now();
    for i in 0..blocks {
        if stop.load(Ordering::SeqCst) {
            return Ok(None);
        }
        file.write_all(buf.slice()).map_err(|e| format!("Writing the test file failed: {e}"))?;
        if i % 8 == 7 {
            let mb = mbps((i + 1) * SEQ_BLOCK as u64, start.elapsed().as_secs_f64());
            on_progress(&Progress { phase: "write", done: (i + 1) as f64 / blocks as f64, mbps: mb });
        }
    }
    file.sync_all().map_err(|e| format!("Flushing the test file failed: {e}"))?;
    speeds.seq_write = mbps(FILE_SIZE, start.elapsed().as_secs_f64());
    let pattern = buf;

    // Measured phases: SEQ_THREADS threads, each with its own handle (Windows runs
    // operations on one synchronous handle one at a time).
    let open = || {
        OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(FILE_FLAG_NO_BUFFERING)
            .open(&path)
            .map_err(|e| format!("Could not open the test file: {e}"))
    };
    speeds.seq_read = match parallel_seq(&open, &pattern, false, &stop, &mut on_progress)? {
        Some(v) => v,
        None => return Ok(None),
    };

    // Random 4 KiB reads from 8 threads (similar to many small app and Windows reads).
    let ops = AtomicU64::new(0);
    let failed = AtomicBool::new(false);
    let start = Instant::now();
    let deadline = start + Duration::from_secs(RAND_SECS);
    let handles = (0..RAND_THREADS).map(|_| open()).collect::<Result<Vec<_>, _>>()?;
    std::thread::scope(|s| {
        for (t, file) in handles.iter().enumerate() {
            let (ops, failed, stop) = (&ops, &failed, &stop);
            s.spawn(move || {
                let mut b = Aligned::new(RAND_BLOCK);
                let mut r: u64 = 0x2545_F491_4F6C_DD1D ^ (t as u64 + 1).wrapping_mul(0x9E37_79B9);
                let slots = FILE_SIZE / RAND_BLOCK as u64;
                while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
                    r ^= r << 13;
                    r ^= r >> 7;
                    r ^= r << 17;
                    if file.seek_read(b.slice(), (r % slots) * RAND_BLOCK as u64).is_err() {
                        failed.store(true, Ordering::Relaxed);
                        return;
                    }
                    ops.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
        while Instant::now() < deadline && !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(250));
            let secs = start.elapsed().as_secs_f64();
            let n = ops.load(Ordering::Relaxed);
            on_progress(&Progress { phase: "random", done: (secs / RAND_SECS as f64).min(1.0), mbps: mbps(n * RAND_BLOCK as u64, secs) });
        }
    });
    if stop.load(Ordering::SeqCst) {
        return Ok(None);
    }
    if failed.load(Ordering::Relaxed) {
        return Err("Reading from the test file failed.".into());
    }
    let secs = start.elapsed().as_secs_f64();
    let n = ops.load(Ordering::Relaxed);
    speeds.random_iops = n as f64 / secs;
    speeds.random_read = mbps(n * RAND_BLOCK as u64, secs);

    drop(handles);
    drop(file); // the last handle with delete-on-close: Windows deletes the test file
    Ok(Some(speeds))
}

// ------------------------------------------------------------------ verdict

/// Minimum sequential read and write (MB/s) for a drive of this kind to pass, and the
/// read speed under which it is clearly faulty.
fn expectations(disk: &SystemDisk) -> Option<(&'static str, f64, f64, f64)> {
    let bus = disk.bus.to_ascii_lowercase();
    let media = disk.media.to_ascii_lowercase();
    if bus == "nvme" {
        Some(("NVMe SSD", 1000.0, 300.0, 300.0))
    } else if media == "hdd" {
        Some(("hard drive", 80.0, 60.0, 30.0))
    } else if media == "ssd" && (bus == "sata" || bus == "ata" || bus == "raid") {
        Some(("SATA SSD", 350.0, 150.0, 120.0))
    } else {
        None
    }
}

/// Turns speeds into the `test-ssd` check. Pure, so it is unit-tested.
pub fn evaluate(speeds: Option<Speeds>, disk: &SystemDisk) -> CheckResult {
    let mut c = CheckResult {
        id: "test-ssd".into(),
        category: "Storage".into(),
        title: "SSD speed test".into(),
        status: Status::NotTested,
        value: "Stopped early".into(),
        detail: "The test was stopped before it finished, so there is no result.".into(),
        recommendation: None,
        source: "TrueSpecyLap speed test on a temporary file in %TEMP% (deleted afterwards)".into(),
    };
    let Some(s) = speeds else { return c };

    let drive = if disk.name.is_empty() { "The Windows drive".to_string() } else { format!("The Windows drive ({})", disk.name) };
    let numbers = format!(
        "{drive} read {:.0} MB/s and wrote {:.0} MB/s in large files, and read small random blocks at {:.0} MB/s ({:.0} operations per second).",
        s.seq_read, s.seq_write, s.random_read, s.random_iops
    );
    c.value = format!("{:.0} MB/s read", s.seq_read);
    // A nearly full SSD has little room for its fast write cache, so writes slow down.
    let full = s.total_bytes > 0 && (s.free_bytes as f64) < s.total_bytes as f64 * 0.10;
    let full_note = if full {
        format!(
            " Drive C: is almost full ({:.0} GB free of {:.0} GB), which slows down writes on most SSDs.",
            s.free_bytes as f64 / 1e9,
            s.total_bytes as f64 / 1e9
        )
    } else {
        String::new()
    };
    let numbers = format!("{numbers}{full_note}");

    let Some((kind, min_read, min_write, faulty_read)) = expectations(disk) else {
        c.status = Status::Info;
        c.detail = format!("{numbers} Windows does not say what kind of drive this is, so the speed is shown without a judgement.");
        return c;
    };

    if s.seq_read < faulty_read {
        c.status = Status::Fail;
        c.detail = format!("{numbers} That is far below what any working {kind} does.");
        c.recommendation = Some("The drive may be failing, or it is not the drive the listing promised. Check its health with the maker's tool, or avoid the laptop.".into());
    } else if s.seq_read < min_read || s.seq_write < min_write {
        c.status = Status::Warning;
        c.detail = format!("{numbers} That is slow for a {kind}.");
        c.recommendation = Some(if kind == "NVMe SSD" {
            "This can be a budget drive, a nearly full drive, or one that is wearing out. Free up space and run the test again; if it is still slow, factor a drive upgrade into the price."
        } else {
            "Free up space, close other apps and run the test again. If it stays slow, factor a drive upgrade into the price."
        }
        .into());
    } else {
        c.status = Status::Pass;
        c.detail = format!("{numbers} That is normal for a {kind}.");
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(bus: &str, media: &str) -> SystemDisk {
        SystemDisk { name: "Test drive".into(), bus: bus.into(), media: media.into() }
    }
    fn speeds(read: f64, write: f64) -> Option<Speeds> {
        Some(Speeds { seq_read: read, seq_write: write, random_read: 40.0, random_iops: 10_000.0, free_bytes: 200_000_000_000, total_bytes: 512_000_000_000 })
    }

    #[test]
    fn thresholds_depend_on_drive_type() {
        assert_eq!(evaluate(speeds(3000.0, 2000.0), &disk("NVMe", "SSD")).status, Status::Pass);
        assert_eq!(evaluate(speeds(700.0, 500.0), &disk("NVMe", "SSD")).status, Status::Warning);
        assert_eq!(evaluate(speeds(150.0, 100.0), &disk("NVMe", "SSD")).status, Status::Fail);
        // The same 500 MB/s is a pass for SATA.
        assert_eq!(evaluate(speeds(520.0, 450.0), &disk("SATA", "SSD")).status, Status::Pass);
        assert_eq!(evaluate(speeds(120.0, 110.0), &disk("SATA", "HDD")).status, Status::Pass);
    }

    #[test]
    fn unknown_drive_or_stop_is_never_judged() {
        assert_eq!(evaluate(speeds(50.0, 50.0), &disk("USB", "Unspecified")).status, Status::Info);
        assert_eq!(evaluate(None, &disk("NVMe", "SSD")).status, Status::NotTested);
    }

    /// `cargo test --release real_ssd_test -- --ignored --nocapture`
    #[test]
    #[ignore = "writes and reads a 1 GiB temporary file"]
    fn real_ssd_test() {
        let s = run(Arc::new(AtomicBool::new(false)), |_| {}).unwrap().unwrap();
        println!("{s:?}");
        let path = std::env::temp_dir().join(format!("truespecylap-ssd-{}.tmp", std::process::id()));
        assert!(!path.exists(), "the test file must be gone");
        println!("{:?}", evaluate(Some(s), &disk("NVMe", "SSD")));
    }
}
