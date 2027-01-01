//! 10-04-2: composition, text and clipboard commands cross the browser boundary exactly once.
//!
//! Native (Desktop Skia, `UNO_SKIA_LIB`) runs of the same boundary `input.js` drives in the
//! `input-fonts --case editing` browser scenario.

use uno_base::Strong;
use uno_element::FrameworkElement;
use uno_element::text_editing::text_box::TextBox;
use uno_host::input_event::{
    UNO_INPUT_CHARACTER, UNO_INPUT_COMPOSITION_CANCEL, UNO_INPUT_COMPOSITION_COMMIT, UNO_INPUT_COMPOSITION_START,
    UNO_INPUT_COMPOSITION_UPDATE, UNO_INPUT_KEY_DOWN, UNO_INPUT_KEY_UP, UNO_INPUT_POINTER_DOWN, UNO_INPUT_POINTER_UP,
};
use uno_host_wasm::BrowserHost;
use uno_host_wasm::input::{
    CLIPBOARD_COPY, CLIPBOARD_CUT, CLIPBOARD_PASTE, MAX_TEXT_UNITS, PointerPacket, STATE_PRIMARY, ime_state, key_event,
    pointer_event, text_event,
};
use uno_props::DependencyObject;
use uno_styling::{Application, ResourceDictionary};
use uno_xaml::XamlReader;

const OPEN_SANS: &[u8] = include_bytes!("../../../spikes/s01-skia-capi/assets/OpenSans-Regular.ttf");
const VK_A: u32 = 65;
const CTRL: u32 = 1;

const SCENE: &str = r#"<Canvas xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Background="White">
    <TextBox x:Name="T" Canvas.Left="20" Canvas.Top="20" Width="300" Height="36"/>
    <Button x:Name="B" Canvas.Left="20" Canvas.Top="80" Width="160" Height="40" Content="B"/>
</Canvas>"#;

struct Scene {
    host: BrowserHost,
    root: Strong<DependencyObject>,
    now: f64,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

impl Scene {
    fn new() -> Scene {
        uno_host_wasm::install_fonts(vec![OPEN_SANS.to_vec()]).expect("fonts");
        let host = BrowserHost::new(480.0, 240.0, 1.0).expect("host");
        let dictionary = uno_theme_fluent::install().expect("Fluent");
        ResourceDictionary::merge(&Application::resources(), &dictionary).expect("merge Fluent");
        let root = XamlReader::load(SCENE, None).expect("scene");
        let mut scene = Scene { host, root, now: 0.0 };
        scene.host.set_content(scene.root.clone()).expect("content");
        scene.frames(8);
        scene
    }

    fn frames(&mut self, count: u32) {
        for _ in 0..count {
            self.now += 16.0;
            self.host.frame(self.now).expect("frame");
        }
    }

    fn tap(&mut self, x: f64, y: f64) {
        for (kind, buttons) in [(UNO_INPUT_POINTER_DOWN, 1), (UNO_INPUT_POINTER_UP, 0)] {
            self.now += 1.0;
            let packet = PointerPacket { kind, pointer_id: 1, device: 2, x, y, state: buttons | STATE_PRIMARY, button: 0, ..PointerPacket::default() };
            let event = pointer_event(&packet, 0).expect("valid");
            self.host.input(&event, self.now).expect("routed");
        }
        self.frames(2);
    }

    fn focus_text(&mut self) {
        self.tap(170.0, 38.0);
    }

    fn text(&mut self, kind: u32, text: &str, caret: u32) -> bool {
        self.now += 1.0;
        let units = units(text);
        self.host.text_input(kind, &units, caret, 0, self.now).expect("valid text packet")
    }

    fn key(&mut self, key: u32, modifiers: u32) {
        for kind in [UNO_INPUT_KEY_DOWN, UNO_INPUT_KEY_UP] {
            self.now += 1.0;
            let event = key_event(kind, key, modifiers, 0, 0).expect("valid key");
            self.host.input(&event, self.now).expect("routed");
        }
    }

    fn value(&self) -> String {
        TextBox::text(&FrameworkElement::find_name(&self.root, "T").expect("T"))
    }
}

#[test]
fn text_packets_validate_utf16_and_ranges() {
    let emoji = units("a\u{1F600}");
    assert!(text_event(UNO_INPUT_COMPOSITION_UPDATE, &emoji, 3, 0).is_ok(), "control: caret at the end");
    assert!(text_event(UNO_INPUT_COMPOSITION_UPDATE, &emoji, 2, 0).is_err(), "caret inside a surrogate pair");
    assert!(text_event(UNO_INPUT_COMPOSITION_UPDATE, &emoji, 2, 2).is_err(), "caret past the end");
    assert!(text_event(UNO_INPUT_CHARACTER, &[0xD800], 0, 0).is_err(), "lone surrogate");
    assert!(text_event(UNO_INPUT_CHARACTER, &[], 0, 0).is_err(), "empty character");
    assert!(text_event(UNO_INPUT_COMPOSITION_START, &units("x"), 0, 0).is_err(), "start carries no text");
    assert!(text_event(UNO_INPUT_KEY_DOWN, &units("x"), 0, 0).is_err(), "not a text kind");
    let oversized = vec![0x61u16; MAX_TEXT_UNITS + 1];
    assert!(text_event(UNO_INPUT_CHARACTER, &oversized, 0, 0).is_err(), "over 1 MiB");
}

#[test]
fn plain_text_and_emoji_insert_once() {
    let mut scene = Scene::new();
    scene.focus_text();
    scene.text(UNO_INPUT_CHARACTER, "ab", 0);
    scene.text(UNO_INPUT_CHARACTER, "\u{1F600}", 0);
    assert_eq!(scene.value(), "ab\u{1F600}");
}

#[test]
fn composition_commits_once_and_cancel_changes_nothing() {
    let mut scene = Scene::new();
    scene.focus_text();
    scene.text(UNO_INPUT_CHARACTER, "a", 0);
    scene.text(UNO_INPUT_COMPOSITION_START, "", 0);
    scene.text(UNO_INPUT_COMPOSITION_UPDATE, "k", 1);
    scene.text(UNO_INPUT_COMPOSITION_UPDATE, "\u{304B}", 1);
    scene.text(UNO_INPUT_COMPOSITION_COMMIT, "\u{304B}", 1);
    assert_eq!(scene.value(), "a\u{304B}");
    scene.text(UNO_INPUT_COMPOSITION_START, "", 0);
    scene.text(UNO_INPUT_COMPOSITION_UPDATE, "x", 1);
    scene.text(UNO_INPUT_COMPOSITION_CANCEL, "", 0);
    assert_eq!(scene.value(), "a\u{304B}", "cancel leaves the text");
}

#[test]
fn malformed_text_never_reaches_the_control() {
    let mut scene = Scene::new();
    scene.focus_text();
    scene.text(UNO_INPUT_CHARACTER, "ok", 0);
    assert!(scene.host.text_input(UNO_INPUT_CHARACTER, &[0xDC00], 0, 0, 100.0).is_err());
    assert!(scene.host.text_input(UNO_INPUT_COMPOSITION_UPDATE, &units("ab"), 1, 5, 100.0).is_err());
    assert!(scene.host.text_input(UNO_INPUT_CHARACTER, &units("z"), 0, 0, f64::NAN).is_err());
    assert_eq!(scene.value(), "ok");
}

#[test]
fn the_ime_follows_the_focused_text_box() {
    let mut scene = Scene::new();
    scene.focus_text();
    let focused = ime_state();
    assert!(focused.enabled && focused.width > 0.0 && focused.height > 0.0, "{focused:?}");
    assert!(focused.x > 0.0 && focused.y > 0.0, "inside the box: {focused:?}");
    // An edit moves the caret, and the frame reports it, once.
    scene.text(UNO_INPUT_CHARACTER, "a", 0);
    assert_eq!(ime_state().generation, focused.generation, "not before the layout");
    scene.frames(2);
    let typed = ime_state();
    assert!(typed.enabled && typed.generation == focused.generation + 1, "{typed:?}");
    assert!(typed.x > focused.x && typed.y == focused.y && typed.height == focused.height, "{focused:?} {typed:?}");
    scene.tap(100.0, 100.0);
    let off = ime_state();
    assert!(!off.enabled && off.generation > typed.generation, "{off:?}");
}

/// The core ends a composition with "off" and "on" in one call, and the page reads the state after it.
#[test]
fn an_off_shows_behind_the_on_that_follows_it() {
    let mut scene = Scene::new();
    scene.focus_text();
    let focused = ime_state();
    scene.text(UNO_INPUT_CHARACTER, "a", 0);
    scene.frames(2);
    let moved = ime_state();
    assert!(moved.x > focused.x && moved.offs == focused.offs, "the caret moved: {focused:?} {moved:?}");
    scene.text(UNO_INPUT_COMPOSITION_START, "", 0);
    scene.text(UNO_INPUT_COMPOSITION_UPDATE, "k", 1);
    scene.frames(2);
    assert_eq!(ime_state().offs, moved.offs, "a composition is open");
    TextBox::set_text(&FrameworkElement::find_name(&scene.root, "T").expect("T"), "b").expect("other code sets the text");
    let restarted = ime_state();
    assert!(restarted.enabled && restarted.offs == moved.offs + 1, "off and on: {moved:?} {restarted:?}");
    scene.tap(100.0, 100.0);
    let off = ime_state();
    assert!(!off.enabled && off.offs == restarted.offs + 1, "the Button has the focus: {off:?}");
}

#[test]
fn copy_cut_and_paste_use_one_event_scoped_buffer() {
    let mut scene = Scene::new();
    scene.focus_text();
    scene.text(UNO_INPUT_CHARACTER, "hello", 0);
    scene.key(VK_A, CTRL);
    let copy = scene.host.clipboard_command(CLIPBOARD_COPY, None, scene.now + 1.0).expect("copy");
    assert_eq!(copy.as_deref(), Some("hello"));
    assert_eq!(scene.value(), "hello", "copy keeps the text");
    let cut = scene.host.clipboard_command(CLIPBOARD_CUT, None, scene.now + 2.0).expect("cut");
    assert_eq!(cut.as_deref(), Some("hello"));
    assert_eq!(scene.value(), "");
    let paste = units("XY");
    scene.host.clipboard_command(CLIPBOARD_PASTE, Some(&paste), scene.now + 3.0).expect("paste");
    assert_eq!(scene.value(), "XY");
    // Outside a scope the host clipboard is empty and writes are dropped: nothing stale leaks.
    assert_eq!(uno_host::services::clipboard_get(), None);
    assert!(uno_host::services::clipboard_set("leak"));
    assert_eq!(uno_host::services::clipboard_get(), None);
}

#[test]
fn a_denied_or_oversized_paste_changes_nothing() {
    let mut scene = Scene::new();
    scene.focus_text();
    scene.text(UNO_INPUT_CHARACTER, "keep", 0);
    scene.key(VK_A, CTRL);
    // The core's own clipboard now holds "keep" (stale local data for a later paste).
    scene.host.clipboard_command(CLIPBOARD_COPY, None, scene.now + 1.0).expect("copy");
    assert!(scene.host.clipboard_command(CLIPBOARD_PASTE, None, scene.now + 2.0).is_err(), "denied paste");
    let oversized = vec![0x61u16; MAX_TEXT_UNITS + 1];
    assert!(scene.host.clipboard_command(CLIPBOARD_PASTE, Some(&oversized), scene.now + 3.0).is_err());
    assert!(scene.host.clipboard_command(9, None, scene.now + 4.0).is_err(), "unknown command");
    assert_eq!(scene.value(), "keep");
}
