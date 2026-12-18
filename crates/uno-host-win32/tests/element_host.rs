//! `ElementHost` (plan 03-23, APP-03): window metrics reach the content root.
#![cfg(windows)]

use std::cell::Cell;
use std::ffi::c_void;

use uno_dispatch::{DispatcherQueue, HostCallbacks};
use uno_element::{Border, XamlRoot, XamlRootChangedEventArgs, composition_target};
use uno_host_win32::{ElementHost, ElementHostOptions, FrameInfo};

extern "C" fn noop(_: *mut c_void) {}

thread_local! {
    static CHANGED: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_changed(_: *mut c_void, _: &XamlRoot, _: &XamlRootChangedEventArgs) {
    CHANGED.with(|count| count.set(count.get() + 1));
}

/// A winit `ScaleFactorChanged` to 1.5 (the window's physical size follows, the logical size
/// stays) raises `XamlRoot.Changed` once and the next frame lays out and commits at 1.5.
#[test]
fn scale_factor_change_relayouts_at_the_new_scale() {
    let _queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let host = ElementHost::new(&ElementHostOptions {
        committed_fonts: true,
        package_root: Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/assets/package").into()),
    })
    .expect("element host");
    host.set_content(Border::create()).expect("content");
    let first = host
        .frame(FrameInfo {
            now_ns: 0,
            size_px: (320, 240),
            scale: 1.0,
        })
        .expect("frame at 1.0");
    assert_eq!(first.size_px, (320, 240));
    host.root()
        .xaml_root()
        .add_changed_handler(count_changed, std::ptr::null_mut(), None);

    host.apply_window_metrics((480, 360), 1.5);
    assert_eq!(CHANGED.with(Cell::get), 1, "XamlRoot.Changed raised once");
    assert!(!composition_target::layout_is_clean(host.root()), "the scale change invalidates layout");

    let second = host
        .frame(FrameInfo {
            now_ns: 16_666_667,
            size_px: (480, 360),
            scale: 1.5,
        })
        .expect("frame at 1.5");
    assert_eq!(second.size_px, (480, 360));
    assert_eq!(host.root().rasterization_scale(), 1.5);
    assert!(composition_target::layout_is_clean(host.root()));
    assert_eq!(CHANGED.with(Cell::get), 1, "an unchanged frame raises nothing");

    // T-03-52: a broken OS scale is ignored.
    host.apply_window_metrics((480, 360), f32::NAN);
    host.apply_window_metrics((480, 360), 0.0);
    assert_eq!(host.root().rasterization_scale(), 1.5);
}

/// Resize and ScaleChanged through `ElementHost::input` (the `window_input` entry) set the root's
/// DIP size and rasterization scale, and the next frame commits at the new metrics.
#[test]
fn resize_and_scale_events_through_input_update_the_root() {
    let _queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let host = ElementHost::new(&ElementHostOptions {
        committed_fonts: true,
        package_root: Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/assets/package").into()),
    })
    .expect("element host");
    host.set_content(Border::create()).expect("content");
    host.frame(FrameInfo {
        now_ns: 0,
        size_px: (320, 240),
        scale: 1.0,
    })
    .expect("frame at 1.0");

    let resize = uno_host_win32::key_map::resize_event(1200, 800, 1.5, 1).expect("resize event");
    host.input(&resize).expect("resize input");
    assert!((host.root().size().width - 800.0).abs() < 0.01, "width {}", host.root().size().width);
    assert!((host.root().size().height - 533.3333).abs() < 0.01);
    // A Resize carries the DIP size; the scale change itself is the ScaleChanged event.
    assert_eq!(host.root().rasterization_scale(), 1.0);
    assert_eq!(uno_imaging::display_scale(), 1.5);

    let scale = uno_host_win32::key_map::scale_event(2.0, 2).expect("scale event");
    host.input(&scale).expect("scale input");
    assert_eq!(host.root().rasterization_scale(), 2.0);
    assert_eq!(uno_imaging::display_scale(), 2.0);

    let resize_at_2 = uno_host_win32::key_map::resize_event(1200, 800, 2.0, 3).expect("resize at 2");
    host.input(&resize_at_2).expect("resize input at 2");
    assert!((host.root().size().width - 600.0).abs() < 0.01);

    let snapshot = host
        .frame(FrameInfo {
            now_ns: 16_666_667,
            size_px: (1200, 800),
            scale: 2.0,
        })
        .expect("frame at 2.0");
    assert_eq!(snapshot.size_px, (1200, 800));
}
