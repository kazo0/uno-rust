//! End a run without a native window or a return from winit.

use super::*;
use std::sync::{Mutex, mpsc};
use std::thread;

fn install(mut core: Core) {
    core.platform = &RECORDING;
    DRIVER.with(|it| it.replace(Some(core.driver.clone())));
    CORE.with(|it| it.replace(Some(core)));
}

#[test]
fn the_target_then_the_driver_then_the_app() {
    static ORDER: Mutex<Vec<(&str, thread::ThreadId)>> = Mutex::new(Vec::new());

    fn note(what: &'static str) {
        ORDER.lock().unwrap().push((what, thread::current().id()));
    }

    struct Target;

    impl RenderTarget for Target {
        fn resize(&mut self, _: u32, _: u32) -> Result<(), String> { unreachable!() }
        fn replay(&mut self, _: &FrameSnapshot, _: u32) -> Result<(), String> { unreachable!() }
        fn present(&mut self) -> Result<(), String> { unreachable!() }
        fn encode_png(&self) -> Result<Vec<u8>, String> { unreachable!() }
    }

    impl Drop for Target {
        fn drop(&mut self) {
            note("target");
        }
    }

    extern "C" fn last_work(_: *mut c_void) {
        note("driver");
    }

    struct App;

    impl Drop for App {
        fn drop(&mut self) {
            CORE.with(|it| assert!(it.borrow_mut().is_none()));
            note("app");
        }
    }

    let mut core = core_without_window(None);
    core.app = Box::new(AppAdapter { state: App, frame: |_, _| None, input: None });
    assert!(core.driver.queue().try_enqueue(uno_dispatch::DispatcherQueuePriority::Normal, last_work, std::ptr::null_mut()));
    let (send, receive) = mpsc::channel();
    let render = RenderThread::spawn(|_, _| {}, 0, None);
    render.attach(Box::new(move || {
        send.send(thread::current().id()).unwrap();
        Ok(Box::new(Target))
    }));
    let worker = receive.recv_timeout(Duration::from_secs(10)).unwrap();
    let ui = thread::current().id();
    assert_ne!(worker, ui);
    core.render = Some(render);
    install(core);
    finish_run(None);
    assert_eq!(*ORDER.lock().unwrap(), [("target", worker), ("driver", ui), ("app", ui)]);
    assert!(left_over().is_empty());
}

#[test]
fn a_second_finish_preserves_the_report_and_does_no_work() {
    let mut core = core_without_window(None);
    core.presented = 3;
    core.failed = Some("lost surface".into());
    install(core);
    finish_run(None);
    let report = RunReport { presented: 3, error: Some("lost surface".into()) };
    assert_eq!(last_run(), report);
    assert_eq!(WAKE.take(), Some((0, None)));
    finish_run(None);
    assert_eq!(WAKE.take(), None);
    assert_eq!(last_run(), report);
}

#[test]
fn the_last_capture_is_ready_at_exit() {
    let path = std::env::temp_dir().join(format!("uno-end-{}.png", std::process::id()));
    assert!(!path.exists());
    let mut core = core_with_app(1.0);
    core.config.capture_path = Some(path.clone());
    static EVENTS: std::sync::OnceLock<mpsc::Sender<RenderEvent>> = std::sync::OnceLock::new();
    let (send, receive) = mpsc::channel();
    EVENTS.set(send).unwrap();
    let render = RenderThread::spawn(|_, event| {
        EVENTS.get().unwrap().send(event).unwrap();
    }, 0, core.config.capture_path.clone());
    render.attach(Box::new(|| Ok(Box::new(RasterTarget::new()?))));
    core.render = Some(render);
    assert!(!core.draw(Some(WINDOW)));
    let event = receive.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(event, RenderEvent::Presented { .. }), "{event:?}");
    assert!(!core.on_render_event(event));
    install(core);
    finish_run(None);
    assert_eq!(last_run(), RunReport { presented: 1, error: None });
    let bytes = std::fs::read(&path).expect("last capture");
    std::fs::remove_file(path).unwrap();
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
}
