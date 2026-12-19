//! The Phase 7 stress pages at small counts (SC3, D-12): the same builder as the 100k runner,
//! mounted in a 400 px headless host and swept top to bottom by the scripted scroll on the
//! fake clock. Each frame realizes no more than the viewport plus the host's cache buffer, and
//! the containers seen across the whole sweep stay bounded: they are recycled, not created per
//! item.

use uno_base::Strong;
use uno_host_headless::HeadlessHost;
use uno_host_headless::stress_page::{ITEM_HEIGHT, StressLayout, build_stress_page, scripted_scroll};
use uno_props::DependencyObject;

const VIEWPORT: f64 = 400.0;
const ITEMS: usize = 2_000;
const FRAMES: u32 = 40;

/// Sweeps the `layout` page and checks the realized and distinct container bounds. `cache` is
/// the host's cache length in viewports (both sides together), `per_line` the items per line.
fn check(layout: StressLayout, cache: f64, per_line: usize) {
    let mut host = HeadlessHost::new(VIEWPORT as f32, VIEWPORT as f32, 1.0).expect("host");
    let page = build_stress_page(layout, ITEMS);
    host.set_content(page.root.clone()).expect("content");
    host.run_until_idle().expect("idle");

    // The viewport plus the cache buffer in lines, plus the two lines touching its edges and
    // the line of the element the repeater keeps realized as its scroll anchor.
    let lines = (VIEWPORT * (1.0 + cache) / ITEM_HEIGHT).ceil() as usize + 3;
    let bound = lines * per_line;
    let initial = page.realized_containers().len();
    assert!(initial > 0 && initial <= bound, "{}: {initial} realized at rest (bound {bound})", layout.name());

    // Held, so a freed container's address cannot be reused by a new one and look recycled.
    let mut seen: Vec<Strong<DependencyObject>> = Vec::new();
    let mut max_realized = 0;
    let mut max_live = 0;
    scripted_scroll(&mut host, &page, FRAMES, |frame, page| {
        let realized = page.realized_containers();
        assert!(
            realized.len() <= bound,
            "{} frame {frame}: {} realized (bound {bound})",
            layout.name(),
            realized.len()
        );
        max_realized = max_realized.max(realized.len());
        max_live = max_live.max(page.live_containers() as usize);
        for container in realized {
            if !seen.iter().any(|known| known.ptr_eq(&container)) {
                seen.push(container);
            }
        }
    })
    .expect("scripted scroll");

    eprintln!("{} initial {initial} max_realized {max_realized} seen {} max_live {max_live} bound {bound}", layout.name(), seen.len());
    // The sweep shows every one of the 2,000 items; a few windows' worth of containers do it.
    assert!(max_realized > 0, "{}: nothing realized while scrolling", layout.name());
    assert!(
        seen.len() <= 2 * bound,
        "{}: {} distinct containers for windows of at most {max_realized} (bound {bound}): containers are reused",
        layout.name(),
        seen.len()
    );
    assert!(max_live <= 2 * bound, "{}: {max_live} live containers (bound {bound})", layout.name());
}

/// ItemsStackPanel: default `CacheLength` 4 (two viewports per side), one item per line.
#[test]
fn items_stack_panel_page_realizes_the_window_and_recycles() {
    check(StressLayout::ItemsStackPanel, 4.0, 1);
}

/// ItemsRepeater + StackLayout: default `VerticalCacheLength` 2 (one viewport per side).
#[test]
fn repeater_stack_page_realizes_the_window_and_recycles() {
    check(StressLayout::RepeaterStack, 2.0, 1);
}

/// ItemsRepeater + UniformGridLayout: four 90 px tiles per 400 px line.
#[test]
fn repeater_uniform_grid_page_realizes_the_window_and_recycles() {
    check(StressLayout::RepeaterUniformGrid, 2.0, 4);
}

/// ItemsRepeater + FlowLayout: four 90 px tiles per 400 px line.
#[test]
fn repeater_flow_page_realizes_the_window_and_recycles() {
    check(StressLayout::RepeaterFlow, 2.0, 4);
}
