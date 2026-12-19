//! The Phase 7 stress runner (SC3, D-11): builds each of the four stress pages with
//! `--items` items (default 100,000), sweeps it with the scripted scroll in the headless host and
//! records, per layout, frame time p50/p95/max, peak allocated bytes, live containers and live
//! objects. `--record <path>` writes the JSON record (written by hand, no serde, D-18).
//!
//! The record is informational (D-12): it is not compared with anything and gates nothing.
//! Wall-clock timing and the counting allocator live only here, in a host-crate binary.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use uno_host_headless::HeadlessHost;
use uno_host_headless::stress_page::{StressLayout, build_stress_page, scroll_frame};

const FRAMES: u32 = 120;
const VIEWPORT: f32 = 400.0;

/// The system allocator with current and peak byte counters.
struct Counting;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(bytes: usize) {
    let now = CURRENT.fetch_add(bytes, Ordering::Relaxed) + bytes;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

// SAFETY: every call forwards to `System` with the caller's arguments unchanged, so the
// `GlobalAlloc` contract is `System`'s; the counters are relaxed atomics touched only after
// a successful call and never affect the returned pointer.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded unchanged (see the impl).
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            grew(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded unchanged (see the impl).
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            grew(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: forwarded unchanged (see the impl).
        unsafe { System.dealloc(ptr, layout) };
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: forwarded unchanged (see the impl).
        let new = unsafe { System.realloc(ptr, layout, new_size) };
        if !new.is_null() {
            CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
            grew(new_size);
        }
        new
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct LayoutRecord {
    layout: StressLayout,
    p50_ms: f64,
    p95_ms: f64,
    max_ms: f64,
    peak_alloc_bytes: usize,
    live_containers: u32,
    live_objects: usize,
}

/// Nearest-rank percentile of sorted `values`.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((p / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

fn measure(host: &mut HeadlessHost, layout: StressLayout, items: usize) -> Result<LayoutRecord, String> {
    PEAK.store(CURRENT.load(Ordering::Relaxed), Ordering::Relaxed);
    let page = build_stress_page(layout, items);
    host.set_content(page.root.clone()).map_err(|e| e.to_string())?;
    host.run_until_idle().map_err(|e| e.to_string())?;
    let mut times = Vec::with_capacity(FRAMES as usize);
    for frame in 1..=FRAMES {
        let start = Instant::now();
        scroll_frame(host, &page, frame, FRAMES).map_err(|e| format!("frame {frame}: {e}"))?;
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let record = LayoutRecord {
        layout,
        max_ms: times.iter().copied().fold(0.0, f64::max),
        p50_ms: 0.0,
        p95_ms: 0.0,
        peak_alloc_bytes: PEAK.load(Ordering::Relaxed),
        live_containers: page.live_containers(),
        live_objects: uno_base::live_objects(),
    };
    times.sort_by(f64::total_cmp);
    let record = LayoutRecord {
        p50_ms: percentile(&times, 50.0),
        p95_ms: percentile(&times, 95.0),
        ..record
    };
    // Unmount and let the unload work drain, so the next page starts from an empty tree and no
    // queued event outlives the thread's other thread-locals at exit.
    host.content_root().set_root_visual(None).map_err(|e| e.to_string())?;
    host.run_until_idle().map_err(|e| e.to_string())?;
    Ok(record)
}

/// The trimmed stdout of `program args`, or `None`.
fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

fn os_and_cpu() -> (String, String) {
    if cfg!(windows) {
        let ps = |query: &str| output("powershell", &["-NoProfile", "-Command", query]);
        let os = ps("$o = Get-CimInstance Win32_OperatingSystem; \"$($o.Caption) $($o.Version)\"");
        let cpu = ps("(Get-CimInstance Win32_Processor | Select-Object -First 1).Name");
        (
            os.unwrap_or_else(|| std::env::consts::OS.to_string()),
            cpu.unwrap_or_else(|| std::env::consts::ARCH.to_string()),
        )
    } else {
        let field = |path: &str, key: &str| {
            std::fs::read_to_string(path).ok().and_then(|text| {
                text.lines()
                    .find(|line| line.starts_with(key))
                    .and_then(|line| line.split_once(['=', ':']))
                    .map(|(_, value)| value.trim().trim_matches('"').to_string())
            })
        };
        (
            field("/etc/os-release", "PRETTY_NAME").unwrap_or_else(|| std::env::consts::OS.to_string()),
            field("/proc/cpuinfo", "model name").unwrap_or_else(|| std::env::consts::ARCH.to_string()),
        )
    }
}

/// A JSON string literal.
fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn record_json(items: usize, records: &[LayoutRecord]) -> String {
    let commit = output("git", &["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".to_string());
    let profile = if cfg!(debug_assertions) { "debug" } else { "release" };
    let (os, cpu) = os_and_cpu();
    let mut json = String::from("{\n");
    let _ = writeln!(json, "  \"commit\": {},", quoted(&commit));
    let _ = writeln!(json, "  \"profile\": {},", quoted(profile));
    let _ = writeln!(json, "  \"os\": {},", quoted(&os));
    let _ = writeln!(json, "  \"cpu\": {},", quoted(&cpu));
    let _ = writeln!(json, "  \"items\": {items},");
    let _ = writeln!(json, "  \"frames\": {FRAMES},");
    let _ = writeln!(json, "  \"viewport_dip\": {VIEWPORT},");
    json.push_str("  \"layouts\": {\n");
    for (index, record) in records.iter().enumerate() {
        let _ = writeln!(json, "    {}: {{", quoted(record.layout.name()));
        let _ = writeln!(json, "      \"frame_p50_median_ms\": {:.3},", record.p50_ms);
        let _ = writeln!(json, "      \"frame_p95_median_ms\": {:.3},", record.p95_ms);
        let _ = writeln!(json, "      \"frame_max_ms\": {:.3},", record.max_ms);
        let _ = writeln!(json, "      \"peak_alloc_bytes\": {},", record.peak_alloc_bytes);
        let _ = writeln!(json, "      \"live_containers\": {},", record.live_containers);
        let _ = writeln!(json, "      \"live_objects\": {}", record.live_objects);
        json.push_str(if index + 1 == records.len() { "    }\n" } else { "    },\n" });
    }
    json.push_str("  }\n}\n");
    json
}

fn run() -> Result<(), String> {
    let mut record_path = None;
    let mut items = 100_000;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--record" => record_path = Some(args.next().ok_or("--record needs a path")?),
            "--items" => {
                let value = args.next().ok_or("--items needs a count")?;
                items = value.parse().map_err(|_| format!("bad --items value {value}"))?;
            }
            other => return Err(format!("unknown flag {other}")),
        }
    }
    let mut host = HeadlessHost::new(VIEWPORT, VIEWPORT, 1.0).map_err(|e| e.to_string())?;
    let mut records = Vec::new();
    for layout in StressLayout::ALL {
        let record = measure(&mut host, layout, items)?;
        println!(
            "{}: p50 {:.3} ms, p95 {:.3} ms, max {:.3} ms, peak {} bytes, {} containers, {} objects",
            layout.name(),
            record.p50_ms,
            record.p95_ms,
            record.max_ms,
            record.peak_alloc_bytes,
            record.live_containers,
            record.live_objects
        );
        records.push(record);
    }
    let json = record_json(items, &records);
    match record_path {
        Some(path) => std::fs::write(&path, json).map_err(|e| format!("write {path}: {e}"))?,
        None => print!("{json}"),
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("stress: {error}");
        std::process::exit(1);
    }
}
