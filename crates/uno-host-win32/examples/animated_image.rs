//! Plays one image file in an `Image` in a live Win32 window and measures the frames (phase 12.1,
//! D-01). Each frame of an animated file is a new picture that goes to the window or to the graphics
//! card; here that time shows, which `frame_time` of uno-imaging does not have.
//!
//! `cargo run --release -p uno-host-win32 --example animated_image -- FILE`; `frame_time` makes two
//! files in `target/animated-bench`.
//!
//! Flags: `--gl` (the graphics card in place of the software surface), `--decode-width N`
//! (`DecodePixelWidth`), `--seconds N` (close after N seconds; without it the window stays until it is
//! closed). The window draws at each refresh of the display, also when the image has not changed.
//!
//! The times need a display. In a remote session that nobody is connected to, Windows composes the
//! windows about four times a second, and each frame waits for that.

#[cfg(windows)]
mod app {
    use std::cell::RefCell;
    use std::rc::Rc;

    use uno_base::Strong;
    use uno_composition::FrameSnapshot;
    use uno_element::{Image, InputResult};
    use uno_host_win32::{ElementHost, ElementHostOptions, FrameInfo, HostConfig, InputEvent, run_with_input};
    use uno_imaging::BitmapImage;
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{PROP_BITMAPIMAGE_DECODEPIXELWIDTH, PROP_IMAGE_SOURCE};
    use uno_props::{DependencyObject, Value};
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

    #[derive(Default)]
    struct Measured {
        /// Changes of the frame that `Image` shows.
        shown: u32,
        /// ns between two frame callbacks, from the first change on.
        intervals: Vec<u64>,
        error: Option<String>,
    }

    struct App {
        host: ElementHost,
        source: Strong<DependencyObject>,
        image: Strong<DependencyObject>,
        /// The host window, once the first event has named it.
        window: u64,
        close_at_ns: Option<u64>,
        frame_index: usize,
        last_ns: u64,
        measured: Rc<RefCell<Measured>>,
    }

    fn frame(app: &mut App, info: FrameInfo) -> Option<FrameSnapshot> {
        let snapshot = app.host.frame(info);
        let mut measured = app.measured.borrow_mut();
        if measured.shown > 0 {
            measured.intervals.push(info.now_ns - app.last_ns);
        }
        app.last_ns = info.now_ns;
        let index = Image::frame_index(&app.image);
        measured.shown += u32::from(index != app.frame_index);
        app.frame_index = index;
        measured.error = match &snapshot {
            Ok(_) => BitmapImage::image_data(&app.source).error_message().map(str::to_string),
            Err(error) => Some(error.clone()),
        };
        let over = measured.error.is_some() || app.close_at_ns.is_some_and(|at| info.now_ns >= at);
        if over && app.window != 0 {
            // SAFETY: the window of this program, on its own thread; the message has no pointers.
            unsafe { PostMessageW(app.window as usize as *mut _, WM_CLOSE, 0, 0) };
        }
        snapshot.ok()
    }

    fn input(app: &mut App, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
        app.window = window;
        app.host.set_host_window(window);
        app.host.input(event)
    }

    fn number(name: &str, value: Option<String>) -> Result<u32, String> {
        let value = value.ok_or_else(|| format!("{name} needs a number"))?;
        value.parse().map_err(|_| format!("bad {name} value {value}"))
    }

    pub fn main() -> Result<(), String> {
        let mut file = None;
        let mut decode_width = None;
        let mut close_at_ns = None;
        // The next frame follows at once, so the time between two shows what a frame costs.
        let mut config = HostConfig { width: 1280, height: 720, continuous: true, ..HostConfig::default() };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--gl" => config.gl = true,
                "--decode-width" => {
                    let width = number("--decode-width", args.next())?;
                    decode_width = Some(i32::try_from(width).map_err(|_| "--decode-width is too large")?);
                }
                "--seconds" => {
                    close_at_ns = Some(u64::from(number("--seconds", args.next())?) * 1_000_000_000);
                }
                flag if flag.starts_with("--") => return Err(format!("unknown flag {flag}")),
                path if file.is_none() => file = Some(path.to_string()),
                other => return Err(format!("one file only, not also {other}")),
            }
        }
        let file = file.ok_or("which file? `cargo run --release -p uno-imaging --example frame_time` makes two")?;
        let bytes = std::fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
        config.title = format!("uno-host-win32 animated image: {file}");
        // The host says on the error output when it falls back to the software surface.
        let surface = if config.gl { "GL asked for" } else { "software" };

        let measured = Rc::new(RefCell::new(Measured::default()));
        let shared = Rc::clone(&measured);
        run_with_input(
            move || {
                let host = ElementHost::new(&ElementHostOptions::default())?;
                let source = BitmapImage::create();
                if let Some(width) = decode_width {
                    source
                        .set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELWIDTH), Value::I32(width))
                        .map_err(|e| format!("{e:?}"))?;
                }
                BitmapImage::set_source(&source, &bytes);
                let image = Image::create();
                image
                    .set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source.clone()))
                    .map_err(|e| format!("{e:?}"))?;
                host.set_content(image.clone())?;
                Ok(App { host, source, image, window: 0, close_at_ns, frame_index: 0, last_ns: 0, measured: shared })
            },
            frame,
            Some(input),
            config,
        )?;

        let mut measured = measured.borrow_mut();
        if let Some(error) = &measured.error {
            return Err(format!("{file}: {error}"));
        }
        println!("{file}, {surface}: {} GIF or WebP frames shown", measured.shown);
        measured.intervals.sort_unstable();
        let ms = |ns: &u64| *ns as f64 / 1e6;
        if let (Some(median), Some(highest)) =
            (measured.intervals.get(measured.intervals.len() / 2), measured.intervals.last())
        {
            println!(
                "between two frame callbacks: median {:.1} ms, highest {:.1} ms, {} times",
                ms(median),
                ms(highest),
                measured.intervals.len()
            );
        }
        Ok(())
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = app::main() {
        eprintln!("animated_image: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("animated_image: uno-host-win32 is a Windows host");
    std::process::exit(1);
}
