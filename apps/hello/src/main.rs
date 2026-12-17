//! `hello`: draws the combined criterion-3 scene (plan 03-23), and is the size subject for
//! TOOL-05 (it grows only when the framework it links grows).
//!
//! `hello --headless --out PATH [--scale S]` renders the scene through the headless host and
//! writes a PNG.

mod scene;

#[cfg(feature = "size-canary")]
#[allow(long_running_const_eval)] // bounded 256 Ki-iteration fill
static CANARY: [u8; 262144] = {
    let mut t = [0u8; 262144];
    let mut i = 0;
    while i < t.len() {
        // Non-uniform bytes so the table cannot be folded into .bss.
        t[i] = (i as u32).wrapping_mul(2654435761).rotate_right(13) as u8;
        i += 1;
    }
    t
};

/// Renders the combined scene headlessly at `scale` and writes the PNG to `out`.
fn run_headless(out: &str, scale: f32) -> Result<(), String> {
    let (width, height) = scene::WINDOW;
    let mut host = uno_host_headless::HeadlessHost::new(width, height, scale).map_err(|e| e.to_string())?;
    host.set_content(scene::combined_scene().0).map_err(|e| e.to_string())?;
    host.run_until_idle().map_err(|e| e.to_string())?;
    host.write_png(out).map_err(|e| e.to_string())
}

fn run(args: &[String]) -> Result<(), String> {
    let mut headless = false;
    let mut out = None;
    let mut scale = 1.0_f32;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--headless" => headless = true,
            "--out" => out = Some(args.next().ok_or("--out needs a path")?.clone()),
            "--scale" => {
                let value = args.next().ok_or("--scale needs a value")?;
                scale = value.parse().map_err(|_| format!("bad --scale value {value}"))?;
                if !scale.is_finite() || scale <= 0.0 {
                    return Err(format!("bad --scale value {value}"));
                }
            }
            other => return Err(format!("unknown flag {other}")),
        }
    }
    if headless {
        return run_headless(out.as_deref().ok_or("--headless needs --out PATH")?, scale);
    }
    println!("hello from uno-rust");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "size-canary")]
    {
        // Runtime-derived index through black_box keeps the whole table alive past LTO and linker GC.
        let table = std::hint::black_box(&CANARY);
        let i = std::hint::black_box(args.len()) % table.len();
        println!("canary {}", table[i]);
    }
    if let Err(error) = run(&args) {
        eprintln!("hello: {error}");
        std::process::exit(1);
    }
}
