//! 10-04-1: the browser input boundary (`uno_host_wasm::input`) validates DOM packets and routes
//! them once through `window_input` into real Fluent controls on the production host.
//!
//! These run natively against Desktop Skia (`UNO_SKIA_LIB`); the browser scenario
//! (`tools/wasm/test.mjs input-fonts --case routing`) drives the same boundary from DOM events.

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{EventIndex, FocusManager, FrameworkElement, RoutedEventArgs, UIElement};
use uno_host::input_event::{
    InputKind, UNO_INPUT_ACTIVATED, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_KEY_WAS_DOWN,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_KEY_DOWN, UNO_INPUT_KEY_UP, UNO_INPUT_POINTER_CANCEL,
    UNO_INPUT_POINTER_DOWN, UNO_INPUT_POINTER_HWHEEL, UNO_INPUT_POINTER_MOVE, UNO_INPUT_POINTER_UP,
    UNO_INPUT_POINTER_WHEEL,
};
use uno_host_wasm::BrowserHost;
use uno_host_wasm::input::{PointerPacket, STATE_PRIMARY, key_event, pointer_event, take_capture, window_event};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, PROP_SCROLLVIEWER_VERTICALOFFSET, PROP_SCROLLVIEWER_ZOOMFACTOR, PROP_SCROLLVIEWER_ZOOMMODE,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_xaml::XamlReader;

const OPEN_SANS: &[u8] = include_bytes!("../../../spikes/s01-skia-capi/assets/OpenSans-Regular.ttf");
const VK_TAB: u32 = 9;
const SHIFT: u32 = 4;

const SCENE: &str = r#"<Canvas xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Background="White">
    <Button x:Name="A" Canvas.Left="20" Canvas.Top="20" Width="160" Height="40" Content="A"/>
    <Button x:Name="B" Canvas.Left="20" Canvas.Top="80" Width="160" Height="40" Content="B"/>
    <ScrollViewer x:Name="S" Canvas.Left="220" Canvas.Top="20" Width="200" Height="150">
        <Border Width="180" Height="600" Background="Gray"/>
    </ScrollViewer>
</Canvas>"#;

thread_local! {
    static CLICKS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_click(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLICKS.with(|c| c.set(c.get() + 1));
}

fn clicks() -> u32 {
    CLICKS.with(Cell::get)
}

struct Scene {
    host: BrowserHost,
    root: Strong<DependencyObject>,
    now: f64,
}

impl Scene {
    fn new() -> Scene {
        uno_host_wasm::install_fonts(vec![OPEN_SANS.to_vec()]).expect("fonts");
        let host = BrowserHost::new(480.0, 240.0, 1.0).expect("host");
        let dictionary = uno_theme_fluent::install().expect("Fluent");
        ResourceDictionary::merge(&Application::resources(), &dictionary).expect("merge Fluent");
        let root = XamlReader::load(SCENE, None).expect("scene");
        let button = FrameworkElement::find_name(&root, "A").expect("A");
        UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), count_click, std::ptr::null_mut(), None, false);
        let mut scene = Scene { host, root, now: 0.0 };
        scene.host.set_content(scene.root.clone()).expect("content");
        scene.frames(8);
        while take_capture().is_some() {}
        scene
    }

    fn frames(&mut self, count: u32) {
        for _ in 0..count {
            self.now += 16.0;
            self.host.frame(self.now).expect("frame");
        }
    }

    fn send(&mut self, packet: PointerPacket) -> bool {
        self.now += 1.0;
        let event = pointer_event(&packet, 0).expect("valid packet");
        self.host.input(&event, self.now).expect("routed")
    }

    fn key(&mut self, key: u32, modifiers: u32) {
        for kind in [UNO_INPUT_KEY_DOWN, UNO_INPUT_KEY_UP] {
            self.now += 1.0;
            let event = key_event(kind, key, modifiers, 0, 0).expect("valid key");
            self.host.input(&event, self.now).expect("routed");
        }
        self.frames(4);
    }

    fn named(&self, name: &str) -> Strong<DependencyObject> {
        FrameworkElement::find_name(&self.root, name).expect(name)
    }

    fn focused_is(&self, name: &str) -> bool {
        let focused = FocusManager::get_focused_element(&self.host.content_root().xaml_root());
        focused.is_some_and(|f| f.ptr_eq(&self.named(name)))
    }

    fn offset(&self) -> f64 {
        self.number(PROP_SCROLLVIEWER_VERTICALOFFSET)
    }

    fn zoom(&self) -> f64 {
        self.number(PROP_SCROLLVIEWER_ZOOMFACTOR)
    }

    /// A number of the ScrollViewer.
    fn number(&self, property: u32) -> f64 {
        match self.named("S").get_value(PropertyIndex(property)) {
            Value::F64(v) => v,
            other => panic!("property {property}: {other:?}"),
        }
    }
}

fn packet(kind: u32, device: u32, id: u32, x: f64, y: f64, buttons: u32, button: i32) -> PointerPacket {
    PointerPacket {
        kind,
        pointer_id: id,
        device,
        x,
        y,
        state: buttons | STATE_PRIMARY,
        button,
        pressure: if buttons != 0 { 0.5 } else { 0.0 },
        ..PointerPacket::default()
    }
}

fn captures() -> Vec<(u32, bool)> {
    std::iter::from_fn(take_capture).collect()
}

fn tap(scene: &mut Scene, device: u32, id: u32, x: f64, y: f64) {
    scene.send(packet(UNO_INPUT_POINTER_MOVE, device, id, x, y, 0, -1));
    scene.send(packet(UNO_INPUT_POINTER_DOWN, device, id, x, y, 1, 0));
    scene.send(packet(UNO_INPUT_POINTER_UP, device, id, x, y, 0, 0));
    scene.frames(2);
}

#[test]
fn mouse_down_maps_to_a_left_contact_press() {
    let event = pointer_event(&packet(UNO_INPUT_POINTER_DOWN, 2, 1, 10.5, 7.25, 1, 0), 5).expect("valid");
    assert_eq!(event.kind, InputKind::PointerDown);
    let want = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_LEFT_BUTTON;
    assert_eq!(event.flags, want);
    assert_eq!((event.update_kind, event.x, event.y, event.timestamp_ns), (1, 10.5, 7.25, 5));
}

#[test]
fn wheel_deltas_follow_win32_signs_in_every_delta_mode() {
    let wheel = |kind, delta, mode| {
        let p = PointerPacket { wheel: delta, delta_mode: mode, ..packet(kind, 2, 1, 1.0, 1.0, 0, -1) };
        pointer_event(&p, 0).expect("valid wheel").wheel_delta
    };
    // DOM deltaY > 0 scrolls down; Win32 WM_MOUSEWHEEL > 0 scrolls up.
    assert_eq!(wheel(UNO_INPUT_POINTER_WHEEL, 100.0, 0), -120);
    assert_eq!(wheel(UNO_INPUT_POINTER_WHEEL, -3.0, 1), 120);
    assert_eq!(wheel(UNO_INPUT_POINTER_HWHEEL, 100.0, 0), 120);
}

#[test]
fn invalid_packets_are_rejected() {
    let good = packet(UNO_INPUT_POINTER_MOVE, 2, 1, 1.0, 1.0, 0, -1);
    assert!(pointer_event(&good, 0).is_ok(), "control: the base packet is valid");
    for bad in [
        PointerPacket { kind: 99, ..good },
        PointerPacket { kind: 0, ..good },
        PointerPacket { device: 3, ..good },
        PointerPacket { x: f64::NAN, ..good },
        PointerPacket { y: f64::INFINITY, ..good },
        PointerPacket { x: 1e9, ..good },
        PointerPacket { pressure: 1.5, ..good },
        PointerPacket { tilt_x: 91.0, ..good },
        PointerPacket { twist: 360.0, ..good },
        PointerPacket { state: good.state | 1 << 7, ..good },
        PointerPacket { button: 9, ..good },
        PointerPacket { modifiers: 16, ..good },
        PointerPacket { pointer_id: u32::MAX, ..good },
        PointerPacket { kind: UNO_INPUT_POINTER_WHEEL, wheel: f64::NAN, ..good },
        PointerPacket { kind: UNO_INPUT_POINTER_WHEEL, wheel: 1.0, delta_mode: 3, ..good },
    ] {
        assert!(pointer_event(&bad, 0).is_err(), "{bad:?}");
    }
    assert!(key_event(UNO_INPUT_KEY_DOWN, VK_TAB, 0, 0, 0).is_ok(), "control: Tab is valid");
    assert!(key_event(UNO_INPUT_KEY_DOWN, 0, 0, 0, 0).is_err());
    assert!(key_event(UNO_INPUT_KEY_DOWN, 256, 0, 0, 0).is_err());
    assert!(key_event(UNO_INPUT_KEY_DOWN, VK_TAB, 16, 0, 0).is_err());
    assert!(key_event(UNO_INPUT_KEY_DOWN, VK_TAB, 0, 2, 0).is_err());
    assert!(key_event(UNO_INPUT_POINTER_DOWN, VK_TAB, 0, 0, 0).is_err());
    assert!(window_event(UNO_INPUT_ACTIVATED, 0).is_ok());
    assert!(window_event(UNO_INPUT_KEY_DOWN, 0).is_err());
}

#[test]
fn key_repeat_sets_the_was_down_flag() {
    let event = key_event(UNO_INPUT_KEY_DOWN, VK_TAB, SHIFT, 1, 3).expect("valid");
    assert_eq!((event.kind, event.key, event.modifiers, event.repeat_count), (InputKind::KeyDown, VK_TAB, SHIFT, 1));
    assert_ne!(event.flags & UNO_INPUT_FLAG_KEY_WAS_DOWN, 0);
}

#[test]
fn mouse_pen_and_touch_taps_click_once_each() {
    let mut scene = Scene::new();
    for (device, id) in [(2, 1), (1, 2), (0, 7)] {
        let before = clicks();
        tap(&mut scene, device, id, 100.0, 40.0);
        assert_eq!(clicks() - before, 1, "device {device}");
        assert_eq!(captures(), vec![(id, true), (id, false)], "device {device}");
    }
}

#[test]
fn capture_survives_an_outside_drag_and_releases_without_a_click() {
    let mut scene = Scene::new();
    scene.send(packet(UNO_INPUT_POINTER_MOVE, 2, 1, 100.0, 40.0, 0, -1));
    scene.send(packet(UNO_INPUT_POINTER_DOWN, 2, 1, 100.0, 40.0, 1, 0));
    assert_eq!(captures(), vec![(1, true)]);
    scene.send(packet(UNO_INPUT_POINTER_MOVE, 2, 1, -50.0, 400.0, 1, -1));
    assert_eq!(captures(), vec![], "capture holds outside the window");
    scene.send(packet(UNO_INPUT_POINTER_UP, 2, 1, -50.0, 400.0, 0, 0));
    scene.frames(2);
    // The release outside still reaches the captured button: one release, never a stuck capture.
    assert_eq!(captures(), vec![(1, false)]);
    assert_eq!(clicks(), 0, "let go outside the button");
}

#[test]
fn touch_cancel_releases_capture_without_a_click() {
    let mut scene = Scene::new();
    scene.send(packet(UNO_INPUT_POINTER_DOWN, 0, 7, 100.0, 40.0, 1, 0));
    assert_eq!(captures(), vec![(7, true)]);
    scene.send(packet(UNO_INPUT_POINTER_CANCEL, 0, 7, 100.0, 40.0, 0, -1));
    scene.frames(2);
    assert_eq!(clicks(), 0);
    assert_eq!(captures(), vec![(7, false)]);
}

/// 13-10: two fingers with two ids, as `input.js` sends them. Only the first one is primary.
#[test]
fn two_touch_packets_zoom_a_scroll_viewer() {
    const Y: f64 = 95.0; // the middle of the ScrollViewer, 75 DIPs below its top
    let mut scene = Scene::new();
    scene.named("S").set_value(PropertyIndex(PROP_SCROLLVIEWER_ZOOMMODE), Value::Enum(1)).expect("ZoomMode Enabled");
    scene.frames(2);
    let finger = |kind, id, x, y| {
        let buttons = u32::from(kind != UNO_INPUT_POINTER_UP && kind != UNO_INPUT_POINTER_CANCEL);
        let button = if kind == UNO_INPUT_POINTER_DOWN || kind == UNO_INPUT_POINTER_UP { 0 } else { -1 };
        let primary = if id == 8 { 0 } else { STATE_PRIMARY };
        PointerPacket { state: buttons | primary, ..packet(kind, 0, id, x, y, buttons, button) }
    };

    scene.send(finger(UNO_INPUT_POINTER_DOWN, 7, 290.0, Y));
    scene.send(finger(UNO_INPUT_POINTER_DOWN, 8, 330.0, Y));
    for step in 1..=8 {
        let way = f64::from(step) * 5.0;
        scene.send(finger(UNO_INPUT_POINTER_MOVE, 7, 290.0 - way, Y));
        scene.send(finger(UNO_INPUT_POINTER_MOVE, 8, 330.0 + way, Y));
        scene.frames(1);
    }
    let zoom = scene.zoom();
    assert!(zoom > 1.5, "the fingers went from 40 to 120 DIPs apart: {zoom}");
    let between = (scene.offset() + 75.0) / zoom;
    assert!((between - 75.0).abs() < 1.0, "the point between the fingers stays: {between}");

    // The browser takes one finger away, the other one lifts.
    scene.send(finger(UNO_INPUT_POINTER_CANCEL, 8, 370.0, Y));
    scene.send(finger(UNO_INPUT_POINTER_UP, 7, 250.0, Y));
    scene.frames(60);
    let held = captures().into_iter().fold(0, |held, (_, taken)| held + if taken { 1 } else { -1 });
    assert_eq!(held, 0, "each capture is released");

    // No finger is left: the next one is alone, so it pans, and a tap clicks.
    let (zoom, offset) = (scene.zoom(), scene.offset());
    scene.send(finger(UNO_INPUT_POINTER_DOWN, 9, 310.0, 130.0));
    for step in 1..=8 {
        scene.send(finger(UNO_INPUT_POINTER_MOVE, 9, 310.0, 130.0 - f64::from(step) * 10.0));
        scene.frames(1);
    }
    assert_eq!(scene.zoom(), zoom, "one finger does not zoom");
    assert!(scene.offset() > offset + 50.0, "one finger pans: {offset} to {}", scene.offset());
    scene.send(finger(UNO_INPUT_POINTER_UP, 9, 310.0, 50.0));
    scene.frames(60);
    let before = clicks();
    tap(&mut scene, 0, 10, 100.0, 40.0);
    assert_eq!(clicks() - before, 1);
}

#[test]
fn wheel_scrolls_in_the_dom_direction() {
    let mut scene = Scene::new();
    scene.send(packet(UNO_INPUT_POINTER_MOVE, 2, 1, 300.0, 80.0, 0, -1));
    let down = PointerPacket { wheel: 100.0, ..packet(UNO_INPUT_POINTER_WHEEL, 2, 1, 300.0, 80.0, 0, -1) };
    scene.send(down);
    scene.frames(30);
    let after_down = scene.offset();
    assert!(after_down > 0.0, "deltaY > 0 scrolls down: {after_down}");
    scene.send(PointerPacket { wheel: -100.0, ..down });
    scene.frames(30);
    assert!(scene.offset() < after_down, "deltaY < 0 scrolls back up: {}", scene.offset());
}

#[test]
fn tab_and_shift_tab_move_focus() {
    let mut scene = Scene::new();
    tap(&mut scene, 2, 1, 100.0, 40.0);
    scene.key(VK_TAB, 0);
    assert!(scene.focused_is("B"), "Tab from A reaches B");
    scene.key(VK_TAB, SHIFT);
    assert!(scene.focused_is("A"), "Shift+Tab returns to A");
}

#[test]
fn input_with_a_bad_time_changes_nothing() {
    let mut scene = Scene::new();
    let event = pointer_event(&packet(UNO_INPUT_POINTER_DOWN, 2, 1, 100.0, 40.0, 1, 0), 0).expect("valid");
    assert!(scene.host.input(&event, f64::NAN).is_err());
    assert!(scene.host.input(&event, -1.0).is_err());
    assert_eq!(captures(), vec![], "nothing was routed");
}
