//! Android spike: the unmodified core, Skia adapter and catalog shell. `render_png` is the
//! off-screen check (spike 001); `android` is the NativeActivity host (spikes 002 and 003).
#![allow(unexpected_cfgs)] // the catalog modules' `compiled` feature is not declared here

#[path = "../../../../apps/catalog/src/pages.rs"]
mod pages;
#[path = "../../../../apps/catalog/src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../../../../apps/catalog/src/shell.rs"]
#[allow(dead_code)]
mod shell;

#[cfg(target_os = "android")]
mod android;

use uno_composition::frame_snapshot::replay;
use uno_element::composition_target;
use uno_gfx::DrawingFactory;
use uno_host_wasm::BrowserHost;

/// Renders one catalog page off screen, on the deterministic case clock, to a PNG.
/// `assets::install_from_fs` must have run.
pub fn render_png(width: f64, height: f64, scale: f64, page: &str) -> Result<Vec<u8>, String> {
    let mut host = BrowserHost::new(width, height, scale).map_err(|e| e.to_string())?;
    host.set_content(shell::startup()?).map_err(|e| e.to_string())?;
    shell::navigate(page)?;
    // RangeProgress animates forever, so it never settles: 30 frames of the case clock instead.
    if page == "RangeProgress" { host.case_frames(30) } else { host.case_settle() }.map_err(|e| e.to_string())?;
    let factory = host.drawing_factory();
    let snapshot = composition_target::frame(host.content_root(), factory, host.clock_ns()).map_err(|e| e.to_string())?;
    let (w, h) = host.frame_size();
    let mut target = factory.create_software_target(w, h).map_err(|e| e.to_string())?;
    let session = target.session();
    session.clear(0xFFFF_FFFF);
    replay(&snapshot, session);
    target.encode_png().map_err(|e| e.to_string())
}

/// Median time of `composition_target::frame` on a page in which nothing changes: tick, layout
/// check, visual sync and snapshot, without replaying (rasterising) the snapshot. `via` is a page
/// to visit for 30 frames first. Also what the time manager says once settled:
/// (`has_active_timelines`, `next_tick_ns().is_some()`).
pub fn bench_unchanged_frame(via: Option<&str>, page: &str) -> Result<(std::time::Duration, bool, bool), String> {
    let mut host = BrowserHost::new(411.0, 918.0, 2.625).map_err(|e| e.to_string())?;
    host.set_content(shell::startup()?).map_err(|e| e.to_string())?;
    if let Some(via) = via {
        shell::navigate(via)?;
        host.case_frames(30).map_err(|e| e.to_string())?;
    }
    shell::navigate(page)?;
    host.case_frames(300).map_err(|e| e.to_string())?;
    let mut times = Vec::new();
    for _ in 0..200 {
        let start = std::time::Instant::now();
        composition_target::frame(host.content_root(), host.drawing_factory(), host.clock_ns()).map_err(|e| e.to_string())?;
        times.push(start.elapsed());
    }
    times.sort();
    use uno_anim::time_manager::{has_active_timelines, next_tick_ns};
    Ok((times[100], has_active_timelines(), next_tick_ns().is_some()))
}
