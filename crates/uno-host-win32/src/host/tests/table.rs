//! Exercise the platform rows and the real render thread without a native window.

use super::*;
use std::sync::{OnceLock, mpsc};
use uno_host_winit::GpuSurface;

thread_local! {
    static REDRAWS: Cell<u32> = const { Cell::new(0) };
    static FORMATS: RefCell<Vec<Option<u32>>> = const { RefCell::new(Vec::new()) };
}

static TABLE: DesktopPlatform = DesktopPlatform {
    first_scale: || Some(1.5),
    window_metrics: |window| {
        assert!(window.is_none());
        Some(((1050, 750), 1.5))
    },
    ask_redraw: |window| {
        assert!(window.is_none());
        REDRAWS.set(REDRAWS.get() + 1);
    },
    gpu: &[
        GpuSurface { name: "unavailable", make: |_| Err("no device".into()) },
        GpuSurface {
            name: "test",
            make: |request| {
                assert!(request.window.is_none());
                let format = &mut request.config.format;
                FORMATS.with_borrow_mut(|seen| {
                    seen.push(format.as_ref().map(|it| *it.downcast_ref::<u32>().expect("format")));
                });
                format.get_or_insert_with(|| Box::new(42_u32));
                let ui = std::thread::current().id();
                Ok(Box::new(move || {
                    assert_ne!(ui, std::thread::current().id());
                    Ok(Box::new(RasterTarget::new()?))
                }))
            },
        },
    ],
    ..RECORDING
};

#[test]
fn the_table_can_draw_without_a_window() {
    static EVENTS: OnceLock<mpsc::Sender<RenderEvent>> = OnceLock::new();
    let (send, receive) = mpsc::channel();
    EVENTS.set(send).unwrap();
    let mut core = core_with_app((TABLE.first_scale)().unwrap());
    core.platform = &TABLE;
    core.render = Some(RenderThread::spawn(|_, event| {
        EVENTS.get().unwrap().send(event).unwrap();
    }, 0, None));
    assert!(!core.change_surface(Step::Gl));
    assert_eq!(REDRAWS.take(), 1);
    assert!(!core.redraw());
    let event = receive.recv_timeout(Duration::from_secs(10)).expect("render event");
    assert!(matches!(event, RenderEvent::Presented { frame_id: 1 }), "{event:?}");
    let pixels = core.render.as_ref().unwrap().take_pixels().expect("replayed picture");
    assert_eq!((pixels.width, pixels.height), (1050, 750));
    assert_eq!(core.last_snapshot.as_ref().unwrap().scale, 1.5);
    assert!(!core.on_render_event(event));
    assert_eq!(core.presented, 1);
    end_app(core);
}

#[test]
fn a_replacement_surface_gets_the_first_pixel_format() {
    let mut core = core_at_rest(ignores(|_, _| None));
    core.platform = &TABLE;
    core.render = Some(RenderThread::spawn(|_, _| {}, 0, None));
    core.config.log_presents = true;
    core.attach_gl().expect("first target");
    assert!(core.gpu_config.log_reset);
    assert!(!core.finish_frame(Ok(2)));
    assert!(!core.surface_failed("lost".into()));
    assert!(!core.gpu_config.log_reset);
    assert_eq!(FORMATS.take(), [None, Some(42)]);
}

#[test]
fn resize_uses_current_metrics_instead_of_the_queued_size() {
    let mut core = core_with_app(1.0);
    core.platform = &TABLE;
    CORE.with(|it| it.replace(Some(core)));
    let window = WindowId::from(1);
    let mut handler = Handler { window: Some(window), ..Handler::default() };
    assert!(!handler.on_window_event(window, WindowEvent::Resized(PhysicalSize::new(9, 9))));
    assert_eq!(HEARD.take(), [
        "SizeChanged 700x500", "XamlRoot.Changed 1.5 700x500", "DpiChanged 700x500", "Resize 700x500"
    ]);
    end_app(CORE.with(|it| it.take()).unwrap());
}

#[test]
fn the_empty_table_offers_no_gpu() {
    let mut core = core_without_window(None);
    core.render = Some(RenderThread::spawn(|_, _| {}, 0, None));
    assert_eq!(core.attach_gl().unwrap_err(), "no GPU surface on this system");
}

#[test]
fn the_render_hook_sees_failure_to_make_the_parts() {
    static FAILED: DesktopPlatform = DesktopPlatform {
        gpu: &[GpuSurface { name: "test", make: |_| Err("no parts".into()) }],
        ..TABLE
    };
    static RESULT: OnceLock<mpsc::Sender<(std::thread::ThreadId, u32, String)>> = OnceLock::new();
    let (send, receive) = mpsc::channel();
    RESULT.set(send).unwrap();
    let mut core = core_without_window(None);
    core.platform = &FAILED;
    core.render = Some(RenderThread::spawn(|_, _| {}, 0, None));
    core.config.gl_target = Some(|attempt, result| {
        let error = result.err().expect("creation failed");
        RESULT.get().unwrap().send((std::thread::current().id(), attempt, error.clone())).unwrap();
        Err(error)
    });
    core.attach_gl().expect("hook attached");
    let (thread, attempt, message) = receive.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_ne!(thread, std::thread::current().id());
    assert_eq!((attempt, message.as_str()), (1, "no parts"));
}
