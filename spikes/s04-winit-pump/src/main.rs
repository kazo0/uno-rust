//! SPIKE-04: a winit host driven only by uno-host's init/pump/next_wake/post,
//! measured during the Windows modal loops (drag-resize, title-bar hold).
//!
//! Flags: --frames N, --workaround none|paint|settimer, --auto-resize SECS,
//! --auto-caption-hold SECS, --log PATH (per-pump CSV).

use std::cell::RefCell;
use std::ffi::c_void;
use std::io::Write as _;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use uno_host::{Dispatcher, HostCallbacks, PumpResult, TimerCtx};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId, WindowLevel};

struct Wake;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Workaround {
    None,
    Paint,
    SetTimer,
}

// ---- clock and instrumentation shared with the helper thread (host side) ----

static START: OnceLock<Instant> = OnceLock::new();
fn now_ns() -> u64 {
    START.get().expect("start").elapsed().as_nanos() as u64
}

/// Core-side state the 16 ms timer touches (stands in for a DispatcherTimer).
static COUNTER: AtomicU64 = AtomicU64::new(0);
/// Delivery times of work posted from the helper thread.
static POSTS_DELIVERED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

struct Interaction {
    kind: &'static str,
    start_ns: u64,
    end_ns: u64,
    counter_start: u64,
    counter_end: u64,
    posts_sent: u32,
    note: String,
}
static INTERACTIONS: Mutex<Vec<Interaction>> = Mutex::new(Vec::new());

// ---- contract callbacks ----

extern "C" fn on_tick(_: *mut c_void, t: &mut TimerCtx) {
    COUNTER.fetch_add(1, Ordering::Relaxed);
    t.request_frame();
}

extern "C" fn on_posted(_: *mut c_void) {
    POSTS_DELIVERED.lock().unwrap().push(now_ns());
}

extern "C" fn host_wake(ctx: *mut c_void) {
    let proxy = unsafe { &*(ctx as *const EventLoopProxy<Wake>) };
    let _ = proxy.send_event(Wake);
}

extern "C" fn host_request_frame(_: *mut c_void) {}

// ---- UI-thread state; thread_local so the SetTimer proc can reach it ----

struct Core {
    disp: Dispatcher,
    workaround: Workaround,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    /// (t_ns, source, counter, width, height)
    pumps: Vec<(u64, &'static str, u64, u32, u32)>,
    /// (t_ns, width, height)
    frames: Vec<(u64, u32, u32)>,
    max_frames: Option<u64>,
}

thread_local! {
    static CORE: RefCell<Option<Core>> = const { RefCell::new(None) };
}

/// Borrow the core unless something up the stack already has it (re-entrancy
/// from a nested message loop): then skip, never panic.
fn with_core<R>(f: impl FnOnce(&mut Core) -> R) -> Option<R> {
    CORE.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

impl Core {
    fn pump(&mut self, source: &'static str) -> (u64, PumpResult) {
        let now = now_ns();
        let r = self.disp.pump(now);
        let (w, h) = self.window.as_ref().map_or((0, 0), |w| {
            let s = w.inner_size();
            (s.width, s.height)
        });
        self.pumps.push((now, source, COUNTER.load(Ordering::Relaxed), w, h));
        if let (true, Some(w)) = (r.needs_frame, &self.window) {
            w.request_redraw();
        }
        #[cfg(windows)]
        if self.workaround == Workaround::SetTimer {
            auto::arm_timer(now, r.next_wake_ns);
        }
        (now, r)
    }

    /// Returns true when the frame budget is used up.
    fn draw(&mut self) -> bool {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return false };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return false;
        };
        surface.resize(w, h).expect("surface resize");
        let mut buf = surface.buffer_mut().expect("buffer");
        let bar = (COUNTER.load(Ordering::Relaxed) % w.get() as u64) as usize;
        for row in buf.chunks_exact_mut(w.get() as usize) {
            row[..bar].fill(0x0050_A0F0);
            row[bar..].fill(0x0020_2020);
        }
        buf.present().expect("present");
        self.frames.push((now_ns(), size.width, size.height));
        self.max_frames.is_some_and(|n| self.frames.len() as u64 >= n)
    }
}

fn control_flow(now: u64, r: PumpResult) -> ControlFlow {
    let start = *START.get().expect("start");
    match r.next_wake_ns {
        Some(due) if due <= now => ControlFlow::Poll,
        Some(due) => ControlFlow::WaitUntil(start + Duration::from_nanos(due)),
        None => ControlFlow::Wait,
    }
}

struct App {
    auto_resize: Option<u64>,
    auto_caption: Option<u64>,
}

impl App {
    fn pump(&mut self, el: &ActiveEventLoop, source: &'static str) {
        if let Some((now, r)) = with_core(|c| c.pump(source)) {
            el.set_control_flow(control_flow(now, r));
        }
    }
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if with_core(|c| c.window.is_some()).unwrap_or(true) {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("s04-winit-pump")
            .with_inner_size(LogicalSize::new(640.0, 400.0))
            .with_position(PhysicalPosition::new(120, 120))
            .with_window_level(WindowLevel::AlwaysOnTop);
        let window = Rc::new(el.create_window(attrs).expect("window"));
        let ctx = softbuffer::Context::new(window.clone()).expect("softbuffer context");
        let surface = softbuffer::Surface::new(&ctx, window.clone()).expect("softbuffer surface");
        #[cfg(windows)]
        let hwnd = auto::hwnd_of(&window);
        let poster = with_core(|c| {
            c.window = Some(window);
            c.surface = Some(surface);
            #[cfg(windows)]
            if c.workaround == Workaround::SetTimer {
                auto::arm_timer(0, c.disp.next_wake());
            }
            c.disp.poster()
        })
        .expect("core");
        #[cfg(windows)]
        if self.auto_resize.is_some() || self.auto_caption.is_some() {
            let (r, c) = (self.auto_resize, self.auto_caption);
            std::thread::spawn(move || auto::drive(hwnd, poster, r, c));
        }
        #[cfg(not(windows))]
        let _ = poster;
    }

    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. } | StartCause::Poll) {
            self.pump(el, "loop");
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, _: Wake) {
        self.pump(el, "wake");
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(_) => {
                with_core(|c| c.window.as_ref().map(|w| w.request_redraw()));
            }
            WindowEvent::RedrawRequested => {
                let done = with_core(|c| {
                    let done = c.draw();
                    if c.workaround == Workaround::Paint {
                        // WM_PAINT keeps flowing inside the modal loop (winit #3272),
                        // so piggyback: pump here and keep a paint pending while the
                        // core has anything scheduled. ponytail: spins a paint per
                        // message-loop turn while a timer exists; gate on
                        // WM_ENTERSIZEMOVE/EXITSIZEMOVE if this becomes the host.
                        let (_, r) = c.pump("paint");
                        if let (Some(_), Some(w)) = (r.next_wake_ns, &c.window) {
                            w.request_redraw();
                        }
                    }
                    done
                });
                if done == Some(true) {
                    el.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.pump(el, "loop");
    }
}

// ---- Windows automation and the SetTimer workaround ----

#[cfg(windows)]
mod auto {
    use super::*;
    use std::cell::Cell;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub fn hwnd_of(w: &Window) -> usize {
        match w.window_handle().expect("handle").as_raw() {
            RawWindowHandle::Win32(h) => h.hwnd.get() as usize,
            _ => unreachable!("win32 handle"),
        }
    }

    thread_local! {
        static TIMER_ID: Cell<usize> = const { Cell::new(0) };
    }

    /// Thread timer (hwnd = NULL): its WM_TIMER is dispatched to the proc by
    /// whichever message loop runs, including the system's modal loops.
    pub fn arm_timer(now: u64, next_wake: Option<u64>) {
        let ms = match next_wake {
            Some(due) => (due.saturating_sub(now) / 1_000_000).clamp(1, 1000) as u32,
            None => 1000,
        };
        TIMER_ID.with(|id| {
            let new = unsafe { SetTimer(std::ptr::null_mut(), id.get(), ms, Some(timer_proc)) };
            id.set(new);
        });
    }

    unsafe extern "system" fn timer_proc(_: HWND, _: u32, _: usize, _: u32) {
        with_core(|c| c.pump("settimer"));
    }

    fn send_mouse(flags: MOUSE_EVENT_FLAGS, x: i32, y: i32) -> u32 {
        let (vx, vy, vw, vh) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2),
                GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2),
            )
        };
        let mut input = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
        input.Anonymous.mi = MOUSEINPUT {
            dx: ((x - vx) as i64 * 65535 / (vw - 1) as i64) as i32,
            dy: ((y - vy) as i64 * 65535 / (vh - 1) as i64) as i32,
            dwFlags: flags | MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
            ..Default::default()
        };
        unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) }
    }

    fn window_rect(hwnd: HWND) -> RECT {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetWindowRect(hwnd, &mut r) };
        r
    }

    fn cursor() -> (i32, i32) {
        let mut p = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut p) };
        (p.x, p.y)
    }

    /// Press at (x, y), run `motion(elapsed_fraction) -> (dx, dy)` for `secs`
    /// while posting work every 50 ms, release. The measured interval starts
    /// 100 ms after the press so it covers the modal loop, not its entry.
    fn interaction(
        kind: &'static str,
        poster: &uno_host::Poster,
        (x, y): (i32, i32),
        secs: u64,
        motion: impl Fn(f64) -> (i32, i32),
    ) {
        send_mouse(0, x, y);
        std::thread::sleep(Duration::from_millis(150));
        let at = cursor();
        let down_ok = send_mouse(MOUSEEVENTF_LEFTDOWN, x, y);
        std::thread::sleep(Duration::from_millis(100));
        let start_ns = now_ns();
        let counter_start = COUNTER.load(Ordering::Relaxed);
        let dur = Duration::from_secs(secs);
        let t0 = Instant::now();
        let mut posts_sent = 0;
        let mut last_post = Instant::now() - Duration::from_millis(50);
        let mut moves_ok = 0u32;
        while t0.elapsed() < dur {
            let (dx, dy) = motion(t0.elapsed().as_secs_f64() / dur.as_secs_f64());
            moves_ok += send_mouse(0, x + dx, y + dy);
            if last_post.elapsed() >= Duration::from_millis(50) {
                poster.post(on_posted, std::ptr::null_mut());
                posts_sent += 1;
                last_post = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(16));
        }
        let end_ns = now_ns();
        let counter_end = COUNTER.load(Ordering::Relaxed);
        let (ex, ey) = motion(1.0);
        let up_ok = send_mouse(MOUSEEVENTF_LEFTUP, x + ex, y + ey);
        INTERACTIONS.lock().unwrap().push(Interaction {
            kind,
            start_ns,
            end_ns,
            counter_start,
            counter_end,
            posts_sent,
            note: format!(
                "press=({x},{y}) cursor_before_press={at:?} sendinput_ok(down={down_ok},moves={moves_ok},up={up_ok})"
            ),
        });
        std::thread::sleep(Duration::from_millis(800));
    }

    pub fn drive(hwnd: usize, poster: uno_host::Poster, resize: Option<u64>, caption: Option<u64>) {
        let hwnd = hwnd as HWND;
        std::thread::sleep(Duration::from_millis(1500));
        unsafe { SetForegroundWindow(hwnd) };
        std::thread::sleep(Duration::from_millis(200));
        if let Some(secs) = resize {
            // Inside the (invisible) bottom-right resize border => HTBOTTOMRIGHT.
            let r = window_rect(hwnd);
            // Grow by up to 240x160 px over the first 2/3, then hold still for
            // the last 1/3 (a paused drag is where #3272 stalls show).
            interaction("resize", &poster, (r.right - 4, r.bottom - 4), secs, |f| {
                let g = (f / 0.667).min(1.0);
                ((240.0 * g) as i32, (160.0 * g) as i32)
            });
        }
        if let Some(secs) = caption {
            let r = window_rect(hwnd);
            let mut client = POINT { x: 0, y: 0 };
            unsafe { ClientToScreen(hwnd, &mut client) };
            // Middle of the caption band, left third (clear of the buttons).
            let p = (r.left + (r.right - r.left) / 3, (r.top + client.y) / 2 + 2);
            interaction("caption", &poster, p, secs, |_| (0, 0));
        }
        unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
        std::thread::sleep(Duration::from_secs(10));
        eprintln!("watchdog: window did not close");
        std::process::exit(3);
    }
}

// ---- summary ----

const BUCKET_NS: u64 = 100_000_000;

/// Prints bucket counts and the four bar values per interaction; returns pass.
fn summarize(core: &Core, workaround: Workaround) -> bool {
    let posts = POSTS_DELIVERED.lock().unwrap();
    let interactions = INTERACTIONS.lock().unwrap();
    let mut pass = !interactions.is_empty();
    println!("workaround={workaround:?} pumps_total={} frames_total={}", core.pumps.len(), core.frames.len());
    for i in interactions.iter() {
        let inside = |t: u64| t >= i.start_ns && t < i.end_ns;
        let n_buckets = (i.end_ns - i.start_ns) / BUCKET_NS;
        let mut buckets = vec![0u32; n_buckets as usize];
        let mut by_source = std::collections::BTreeMap::<&str, u32>::new();
        // "wake" pumps happen only because the helper posts every 50 ms; they
        // would mask a stalled timer, so the bucket bar counts the other sources.
        for &(t, src, ..) in &core.pumps {
            if inside(t) {
                let b = ((t - i.start_ns) / BUCKET_NS) as usize;
                if b < buckets.len() && src != "wake" {
                    buckets[b] += 1;
                }
                *by_source.entry(src).or_default() += 1;
            }
        }
        let min = buckets.iter().copied().min().unwrap_or(0);
        let advance = i.counter_end - i.counter_start;
        let expected = (i.end_ns - i.start_ns) / 16_000_000;
        let delivered = posts.iter().filter(|&&t| inside(t)).count();
        let size_before = core.frames.iter().rev().find(|f| f.0 < i.start_ns).map(|f| (f.1, f.2));
        let frames_new = core
            .frames
            .iter()
            .filter(|f| inside(f.0))
            // caption hold does not change the size: count frames rendered during the hold
            .filter(|f| i.kind == "caption" || Some((f.1, f.2)) != size_before)
            .count();
        let last_size = core.frames.iter().rev().find(|f| inside(f.0)).map(|f| (f.1, f.2));
        println!(
            "interaction={} start_ms={} end_ms={} {}",
            i.kind,
            i.start_ns / 1_000_000,
            i.end_ns / 1_000_000,
            i.note
        );
        println!("  pumps_per_100ms_excl_wake[M]={buckets:?}");
        println!("  pumps_by_source={by_source:?} size_before={size_before:?} last_size_in_interval={last_size:?}");
        println!(
            "  {kind} MODAL_PUMP_MIN_PER_100MS={min} COUNTER_ADVANCE_DURING_MODAL={advance} (16ms-timer expected {expected}) POSTS_DELIVERED_DURING_MODAL={delivered} (sent {sent}) FRAMES_AT_NEW_SIZE={frames_new}",
            kind = i.kind,
            sent = i.posts_sent,
        );
        // Timer must keep at least half its rate, so post-driven catch-up alone cannot pass.
        pass &= min > 0 && advance * 2 >= expected && delivered > 0 && frames_new > 0;
    }
    println!("RESULT workaround={workaround:?} {}", if pass { "PASS" } else { "FAIL" });
    pass
}

fn write_log(path: &str, core: &Core) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    for i in INTERACTIONS.lock().unwrap().iter() {
        writeln!(f, "# interaction,{},{},{}", i.kind, i.start_ns / 1_000_000, i.end_ns / 1_000_000)?;
    }
    writeln!(f, "t_ms,source,counter,width,height")?;
    for &(t, src, c, w, h) in &core.pumps {
        writeln!(f, "{:.3},{src},{c},{w},{h}", t as f64 / 1e6)?;
    }
    for &(t, w, h) in &core.frames {
        writeln!(f, "{:.3},frame,,{w},{h}", t as f64 / 1e6)?;
    }
    for &t in POSTS_DELIVERED.lock().unwrap().iter() {
        writeln!(f, "{:.3},post_delivered,,,", t as f64 / 1e6)?;
    }
    Ok(())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut max_frames, mut workaround, mut log) = (None, Workaround::None, None);
    let (mut auto_resize, mut auto_caption) = (None, None);
    let num = |v: Option<String>| -> Option<u64> { v.and_then(|v| v.trim_end_matches('s').parse().ok()) };
    while let Some(a) = args.next() {
        match a.as_str() {
            "--frames" => max_frames = num(args.next()),
            "--auto-resize" => auto_resize = num(args.next()),
            "--auto-caption-hold" => auto_caption = num(args.next()),
            "--log" => log = args.next(),
            "--workaround" => {
                workaround = match args.next().as_deref() {
                    Some("none") => Workaround::None,
                    Some("paint") => Workaround::Paint,
                    Some("settimer") => Workaround::SetTimer,
                    other => panic!("--workaround none|paint|settimer, got {other:?}"),
                }
            }
            other => panic!("unknown flag {other}"),
        }
    }

    START.set(Instant::now()).unwrap();
    let event_loop = EventLoop::<Wake>::with_user_event().build().expect("event loop");
    // Leaked: lives as long as the process, which is the dispatcher's lifetime.
    let proxy: &'static EventLoopProxy<Wake> = Box::leak(Box::new(event_loop.create_proxy()));
    let mut disp = Dispatcher::init(HostCallbacks {
        ctx: proxy as *const _ as *mut c_void,
        wake: host_wake,
        request_frame: host_request_frame,
    });
    disp.add_timer(16_000_000, on_tick, std::ptr::null_mut());
    CORE.with(|c| {
        *c.borrow_mut() = Some(Core {
            disp,
            workaround,
            window: None,
            surface: None,
            pumps: Vec::new(),
            frames: Vec::new(),
            max_frames,
        })
    });

    let mut app = App { auto_resize, auto_caption };
    event_loop.run_app(&mut app).expect("run");

    let core = CORE.with(|c| c.borrow_mut().take()).expect("core");
    println!(
        "FRAMES={} COUNTER={} PUMPS={}",
        core.frames.len(),
        COUNTER.load(Ordering::Relaxed),
        core.pumps.len()
    );
    if let Some(path) = &log {
        write_log(path, &core).expect("write log");
    }
    if auto_resize.is_some() || auto_caption.is_some() {
        let pass = summarize(&core, workaround);
        std::process::exit(if pass { 0 } else { 1 });
    }
}
