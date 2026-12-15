//! SPIKE-04: a winit host driven only by uno-host's init/pump/next_wake/post.

use std::ffi::c_void;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use uno_host::{Dispatcher, HostCallbacks, TimerCtx};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

struct Wake;

/// Core-side state the 16 ms timer touches (stands in for a DispatcherTimer).
static COUNTER: AtomicU64 = AtomicU64::new(0);

extern "C" fn on_tick(_: *mut c_void, t: &mut TimerCtx) {
    COUNTER.fetch_add(1, Ordering::Relaxed);
    t.request_frame();
}

extern "C" fn host_wake(ctx: *mut c_void) {
    let proxy = unsafe { &*(ctx as *const EventLoopProxy<Wake>) };
    let _ = proxy.send_event(Wake);
}

extern "C" fn host_request_frame(_: *mut c_void) {}

struct Gfx {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

struct App {
    start: Instant,
    disp: Dispatcher,
    gfx: Option<Gfx>,
    max_frames: Option<u64>,
    frames: u64,
    pumps: u64,
}

impl App {
    fn now_ns(&self) -> u64 {
        self.start.elapsed().as_nanos() as u64
    }

    fn pump(&mut self, el: &ActiveEventLoop) {
        let now = self.now_ns();
        let r = self.disp.pump(now);
        self.pumps += 1;
        if r.needs_frame {
            if let Some(g) = &self.gfx {
                g.window.request_redraw();
            }
        }
        el.set_control_flow(match r.next_wake_ns {
            Some(due) if due <= now => ControlFlow::Poll,
            Some(due) => ControlFlow::WaitUntil(self.start + Duration::from_nanos(due)),
            None => ControlFlow::Wait,
        });
    }

    fn draw(&mut self, el: &ActiveEventLoop) {
        let Some(g) = &mut self.gfx else { return };
        let size = g.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        g.surface.resize(w, h).expect("surface resize");
        let mut buf = g.surface.buffer_mut().expect("buffer");
        let bar = (COUNTER.load(Ordering::Relaxed) % w.get() as u64) as u32;
        for y in 0..h.get() {
            for x in 0..w.get() {
                buf[(y * w.get() + x) as usize] = if x < bar { 0x0050_A0F0 } else { 0x0020_2020 };
            }
        }
        buf.present().expect("present");
        self.frames += 1;
        if self.max_frames.is_some_and(|n| self.frames >= n) {
            el.exit();
        }
    }
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let window = Rc::new(
            el.create_window(Window::default_attributes().with_title("s04-winit-pump"))
                .expect("window"),
        );
        let ctx = softbuffer::Context::new(window.clone()).expect("softbuffer context");
        let surface = softbuffer::Surface::new(&ctx, window.clone()).expect("softbuffer surface");
        self.gfx = Some(Gfx { window, surface });
    }

    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. } | StartCause::Poll) {
            self.pump(el);
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, _: Wake) {
        self.pump(el);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(_) => {
                if let Some(g) = &self.gfx {
                    g.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.draw(el),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.pump(el);
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut max_frames = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--frames" => max_frames = args.next().and_then(|v| v.parse().ok()),
            other => panic!("unknown flag {other}"),
        }
    }

    let event_loop = EventLoop::<Wake>::with_user_event().build().expect("event loop");
    // Leaked: lives as long as the process, which is the dispatcher's lifetime.
    let proxy: &'static EventLoopProxy<Wake> = Box::leak(Box::new(event_loop.create_proxy()));
    let mut disp = Dispatcher::init(HostCallbacks {
        ctx: proxy as *const _ as *mut c_void,
        wake: host_wake,
        request_frame: host_request_frame,
    });
    disp.add_timer(16_000_000, on_tick, std::ptr::null_mut());

    let mut app = App { start: Instant::now(), disp, gfx: None, max_frames, frames: 0, pumps: 0 };
    event_loop.run_app(&mut app).expect("run");
    println!("FRAMES={} COUNTER={} PUMPS={}", app.frames, COUNTER.load(Ordering::Relaxed), app.pumps);
}
