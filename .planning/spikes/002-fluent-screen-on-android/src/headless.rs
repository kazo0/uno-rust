//! `headless PACKAGE_DIR OUT_PREFIX`: the same renders on Windows and on Android, for a byte compare.
//! `headless PACKAGE_DIR bench`: what the core spends on a frame in which nothing changed.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    uno_host_wasm::assets::install_from_fs(&args[1]).expect("assets");
    if args[2] == "bench" {
        for (via, page) in [(None, "Buttons"), (None, "TextInput"), (Some("RangeProgress"), "Buttons")] {
            let (median, active, tick) = uno_android_spike::bench_unchanged_frame(via, page).expect(page);
            println!("bench {via:?} -> {page}: unchanged frame {median:?}, has_active_timelines={active}, next_tick={tick}");
        }
        return;
    }
    // Desktop window size, and the emulator phone's size in DIPs at its density.
    for (name, w, h, scale) in [("desktop", 1024.0, 720.0, 1.0), ("phone", 411.0, 914.0, 2.0)] {
        for page in ["Buttons", "TextInput", "RangeProgress"] {
            let start = std::time::Instant::now();
            let png = uno_android_spike::render_png(w, h, scale, page).expect(page);
            let out = format!("{}-{name}-{page}.png", args[2]);
            std::fs::write(&out, &png).expect("write");
            println!("{name} {page} {} bytes in {:?}", png.len(), start.elapsed());
        }
    }
}
