//! SPIKE-03 tracer: a Rust-owned `wasm32-unknown-emscripten` module driven by requestAnimationFrame.
//!
//! The browser owns the loop; `main` returns immediately and JS calls `uno_frame(ts)` per frame.
//! Built with `-Zbuild-std` + `panic=abort`, so the Rust objects carry no wasm EH instructions.

static mut FRAMES: u32 = 0;

/// Called once per requestAnimationFrame. Returns the running frame count.
#[unsafe(no_mangle)]
pub extern "C" fn uno_frame(_ts: f64) -> u32 {
    // SAFETY: single-threaded wasm; the browser calls this on the one thread.
    unsafe {
        FRAMES += 1;
        FRAMES
    }
}

fn main() {}
