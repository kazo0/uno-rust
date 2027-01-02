//! Shared test support for the layout tests: the committed Uno oracle JSON reader (D-02, D-03)
//! and a headless `ContentRoot` helper (the Rust counterpart of Uno's `UITestHelper.Load`).

// Each integration test binary includes this module but uses only the helpers it needs.
#![allow(dead_code)]

pub mod strict;

use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use serde::Deserialize;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, UIElement};
use uno_gfx_skia::SkiaFontProvider;
use uno_host::HostCallbacks;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_props::{DependencyObject, StructValue, Value};
use uno_text::{FontSource, install_font_provider, install_font_source, reset_font_cache};
use uno_types::{RectF, SizeF, Thickness};

/// The committed font files (D-08), in the oracle's registration order.
pub const COMMITTED_FONTS: [&str; 7] = [
    "spikes/s01-skia-capi/assets/OpenSans-Regular.ttf",
    "spikes/s05-text/fonts/NotoSans-Regular.ttf",
    "spikes/s05-text/fonts/NotoSansArabic-Regular.ttf",
    "spikes/s05-text/fonts/NotoSansDevanagari-Regular.ttf",
    "spikes/s05-text/fonts/NotoSansSC-VF.ttf",
    "spikes/s05-text/fonts/NotoSansThai-Regular.ttf",
    "spikes/s05-text/fonts/NotoColorEmoji-Regular.ttf",
];

thread_local! {
    static DEFINITIONS: std::cell::RefCell<Vec<Strong<DependencyObject>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The scope of a template that `dictionary` defines. The scope does not hold the dictionary, so the
/// test does, in place of the page or the application of an app.
pub fn scope_of(dictionary: Strong<DependencyObject>) -> uno_styling::ResourceScope {
    DEFINITIONS.with_borrow_mut(|held| held.push(dictionary.clone()));
    uno_styling::ResourceScope::from_dictionary(dictionary)
}

/// The repository root (the workspace root, where `tests/` and `spikes/` live).
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Installs the committed font collection and the Skia font provider on this test thread (D-08).
pub fn install_committed_fonts() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fonts = COMMITTED_FONTS
        .iter()
        .map(|relative| std::fs::read(repo_root.join(relative)).expect("committed font file"))
        .collect();
    let provider = SkiaFontProvider::load_default().expect("libSkiaSharp loads");
    reset_font_cache();
    install_font_provider(Arc::new(provider));
    install_font_source(FontSource::committed(fonts));
}

/// One named element's expected layout numbers from the oracle JSON.
#[derive(Debug, Deserialize)]
pub struct OracleNode {
    pub name: String,
    /// `DesiredSize` `[w, h]`.
    pub desired: [f64; 2],
    /// `LayoutInformation.GetLayoutSlot` `[x, y, w, h]`.
    pub layout_slot: [f64; 4],
    /// `RenderSize` `[w, h]`.
    pub render_size: [f64; 2],
    /// `ActualOffset` `[x, y]`.
    pub actual_offset: [f64; 2],
}

/// One committed expected-layout file (`tests/oracle/layout/<scene>@<scale>.json`).
#[derive(Debug, Deserialize)]
pub struct OracleScene {
    pub scene: String,
    pub scale: f64,
    pub window: [f64; 2],
    pub nodes: Vec<OracleNode>,
}

impl OracleScene {
    /// The named element's expected numbers; panics when the scene does not record it.
    pub fn node(&self, name: &str) -> &OracleNode {
        self.nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("oracle scene `{}` has no node `{name}`", self.scene))
    }
}

/// Reads `tests/oracle/layout/<scene>@<scale formatted 0.00>.json` from the repository root.
pub fn oracle(scene: &str, scale: f32) -> OracleScene {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = repo_root.join(format!("tests/oracle/layout/{scene}@{scale:.2}.json"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let parsed: OracleScene = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("parse {}: {error}", path.display()));
    assert_eq!(parsed.scene, scene, "{} names scene `{scene}`", path.display());
    assert_eq!(
        parsed.scale as f32,
        scale,
        "{} records scale {scale}",
        path.display()
    );
    parsed
}

extern "C" fn noop(_: *mut c_void) {}

/// A headless content root on a test `DispatcherQueue`, mirroring the live tree setup in
/// `loaded_order.rs`.
pub struct TestRoot {
    // Before the queue: fields drop in this order, and a root leaves its live tree, with the
    // Unloaded events, only while the thread has a queue. The queue then goes with the work item
    // for them, and the next `TestRoot` of the thread raises them with its own.
    root: Rc<ContentRoot>,
    _queue: DispatcherQueue,
}

impl TestRoot {
    /// Builds a content root with the given logical window size and rasterization scale.
    pub fn new(window: SizeF, scale: f32) -> TestRoot {
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let root = Rc::new(ContentRoot::new());
        root.set_size(window);
        root.set_rasterization_scale(scale);
        TestRoot {
            root,
            _queue: queue,
        }
    }

    /// A handle to the content root (for tests that mutate it or call `update_layout` from an
    /// override).
    pub fn content_root(&self) -> Rc<ContentRoot> {
        Rc::clone(&self.root)
    }

    /// Attaches `content` as the root visual.
    pub fn set_content(&self, content: &Strong<DependencyObject>) {
        self.root
            .set_root_visual(Some(content.clone()))
            .expect("set root visual");
    }

    /// Runs one layout pass (`update_layout`).
    pub fn layout(&self) -> Result<(), uno_element::LayoutError> {
        uno_element::update_layout(&self.root)
    }

    /// Pumps the test `DispatcherQueue` once (`now_ns = 0`), raising deferred Loaded/Unloaded.
    pub fn pump(&self) {
        self._queue.pump(0).expect("pump on the UI thread");
    }

    /// Pumps the test `DispatcherQueue` once at host time `now_ns` (runs due timers).
    pub fn pump_at(&self, now_ns: u64) {
        self._queue.pump(now_ns).expect("pump on the UI thread");
    }

    /// Whether the test `DispatcherQueue` has posted work waiting (`next_wake == Some(0)`).
    pub fn has_posted_work(&self) -> bool {
        self._queue.next_wake() == Some(0)
    }
}

/// Runs the posted work of this thread's test `DispatcherQueue` at its current host time: the
/// dispatcher pass that raises the queued `LostFocus`/`GotFocus` (WinUI raises them
/// asynchronously, focusmgr.cpp:2222, 2353), as `WaitForIdle` does upstream.
pub fn drain_posted_work() {
    if let Some(queue) = DispatcherQueue::get_for_current_thread() {
        let now = queue.now_ns().unwrap_or(0);
        queue.pump(now).expect("pump on the UI thread");
    }
}

/// Sets a `f64` dependency property on `element`.
pub fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    element
        .set_value(PropertyIndex(property), Value::F64(value))
        .expect("f64 property");
}

/// Sets an enum dependency property on `element`.
pub fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

/// Sets a `Thickness` dependency property on `element`.
pub fn set_thickness(element: &DependencyObject, property: u32, thickness: Thickness) {
    element
        .set_value(
            PropertyIndex(property),
            Value::Struct(StructValue::Thickness(thickness)),
        )
        .expect("thickness property");
}

/// Sets `Visibility` (`Visible = 0`, `Collapsed = 1`).
pub fn set_visibility(element: &DependencyObject, visible: bool) {
    set_enum(element, uno_meta::tables::PROP_UIELEMENT_VISIBILITY, if visible { 0 } else { 1 });
}

/// Asserts `element`'s desired size, layout slot, render size and offset against the oracle
/// node `name` as `f32` (D-01).
pub fn assert_node(
    element: &DependencyObject,
    oracle: &OracleScene,
    name: &str,
    scale: f32,
) {
    assert_node_with_offset(element, oracle, name, scale, None);
}

/// `assert_node`, with `offset_override` supplying the WinUI C++ value where Uno's layout
/// disagrees by a sub-pixel amount (D-02).
pub fn assert_node_with_offset(
    element: &DependencyObject,
    oracle: &OracleScene,
    name: &str,
    scale: f32,
    offset_override: Option<(f32, f32)>,
) {
    assert_node_override(element, oracle, name, scale, None, None, offset_override);
}

/// `assert_node` with per-field WinUI-value overrides (D-02).
pub fn assert_node_override(
    element: &DependencyObject,
    oracle: &OracleScene,
    name: &str,
    scale: f32,
    desired_override: Option<(f32, f32)>,
    slot_override: Option<RectF>,
    offset_override: Option<(f32, f32)>,
) {
    let expected = oracle.node(name);
    let expected_desired = desired_override.unwrap_or((
        expected.desired[0] as f32,
        expected.desired[1] as f32,
    ));
    assert_eq!(
        UIElement::desired_size(element),
        SizeF {
            width: expected_desired.0,
            height: expected_desired.1,
        },
        "{name} desired size at scale {scale}"
    );
    let expected_slot = slot_override.unwrap_or(RectF {
        x: expected.layout_slot[0] as f32,
        y: expected.layout_slot[1] as f32,
        width: expected.layout_slot[2] as f32,
        height: expected.layout_slot[3] as f32,
    });
    assert_eq!(
        UIElement::layout_slot(element).expect("arranged"),
        expected_slot,
        "{name} layout slot at scale {scale}"
    );
    assert_eq!(
        UIElement::render_size(element),
        SizeF {
            width: expected.render_size[0] as f32,
            height: expected.render_size[1] as f32,
        },
        "{name} render size at scale {scale}"
    );
    let offset = UIElement::layout_offset(element);
    let expected_offset = offset_override.unwrap_or((
        expected.actual_offset[0] as f32,
        expected.actual_offset[1] as f32,
    ));
    assert_eq!(
        (offset.x, offset.y),
        expected_offset,
        "{name} actual offset at scale {scale}"
    );
}

/// Uno's `LayoutSlotWithMarginsAndAlignments`: the arranged rect in the parent's coordinates,
/// `(ActualOffset, RenderSize)` (`FrameworkElement.Layout.cs:1007`).
pub fn arranged_rect(element: &DependencyObject) -> RectF {
    let offset = UIElement::layout_offset(element);
    let render = UIElement::render_size(element);
    RectF {
        x: offset.x,
        y: offset.y,
        width: render.width,
        height: render.height,
    }
}

/// Builds a pointer `InputEvent` at window position `(x, y)` (D-02: tests feed the same
/// `window_input` entry the Win32 host uses).
pub fn pointer_event(
    kind: uno_host::input_event::InputKind,
    pointer_id: u32,
    device: uno_host::input_event::PointerDeviceKind,
    x: f64,
    y: f64,
    timestamp_ns: u64,
) -> uno_host::input_event::InputEvent<'static> {
    uno_host::input_event::InputEvent::new(kind, timestamp_ns).with_pointer(pointer_id, device, x, y)
}

/// The fingers that are down: only the first one is the primary pointer, as the hosts say it.
#[derive(Default)]
pub struct FingersDown {
    ids: std::cell::RefCell<Vec<u32>>,
    primary: std::cell::Cell<Option<u32>>,
}

impl FingersDown {
    /// The flag of the next event of the finger `id`.
    pub fn primary_flag(&self, kind: uno_host::input_event::InputKind, id: u32) -> u32 {
        use uno_host::input_event::{InputKind, UNO_INPUT_FLAG_PRIMARY};
        if kind == InputKind::PointerDown {
            if self.ids.borrow().is_empty() {
                self.primary.set(Some(id));
            } else if self.primary.get() == Some(id) && !self.ids.borrow().contains(&id) {
                // It comes back beside another one.
                self.primary.set(None);
            }
            self.ids.borrow_mut().push(id);
        }
        if matches!(kind, InputKind::PointerUp | InputKind::PointerCancel) {
            self.lift(id);
        }
        if self.primary.get() == Some(id) { UNO_INPUT_FLAG_PRIMARY } else { 0 }
    }

    /// The finger is gone.
    pub fn lift(&self, id: u32) {
        self.ids.borrow_mut().retain(|down| *down != id);
    }
}

/// Appends `child` to a panel's `Children` collection.
pub fn append_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = uno_element::Panel::children(parent).expect("panel children");
    uno_element::UIElementCollection::append(&children, Value::Object(child.clone()))
        .expect("append child");
}

/// A minimal Panel mirroring the oracle scenes' `TextMeasurePanel`: measures each child at a
/// fixed available width and unbounded height, stacks them vertically, and arranges each at
/// `(0, y, width, desired height)`.
pub mod measure_panel {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use uno_element::{Panel, UIElementCollection};
    use uno_meta::tables::TYPE_PANEL;
    use uno_props::ClassVTable;

    thread_local! {
        static WIDTHS: RefCell<HashMap<usize, f32>> = RefCell::new(HashMap::new());
    }

    fn address(element: &DependencyObject) -> usize {
        element as *const DependencyObject as usize
    }

    static MEASURE_PANEL_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        create: Some(create_measure_panel),
        for_each_child: Some(measure_panel_for_each_child),
        measure_override: Some(measure_panel_measure),
        arrange_override: Some(measure_panel_arrange),
        ..ClassVTable::EMPTY
    };

    fn create_measure_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
        Panel::create_with_vtable(type_index, &MEASURE_PANEL_VTABLE)
    }

    /// Clears the per-address width table (a test thread reuses element addresses across cases).
    pub fn clear() {
        WIDTHS.with(|widths| widths.borrow_mut().clear());
    }

    /// Creates a panel whose children are measured at `(measure_width, +inf)`.
    pub fn create(measure_width: f32) -> Strong<DependencyObject> {
        let panel = create_measure_panel(TypeIndex(TYPE_PANEL));
        WIDTHS.with(|widths| {
            widths.borrow_mut().insert(address(&panel), measure_width);
        });
        panel
    }

    /// Appends `child` to the panel's `Children` collection.
    pub fn add(panel: &Strong<DependencyObject>, child: Strong<DependencyObject>) {
        append_child(panel, &child);
    }

    fn width_of(element: &DependencyObject) -> f32 {
        WIDTHS.with(|widths| widths.borrow().get(&address(element)).copied().unwrap_or(0.0))
    }

    fn measure_panel_for_each_child(
        element: &DependencyObject,
        f: &mut dyn FnMut(&Strong<DependencyObject>),
    ) {
        let Some(children) = Panel::children(element) else {
            return;
        };
        for index in 0..UIElementCollection::size(&children) {
            if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) {
                f(&child);
            }
        }
    }

    fn measure_panel_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
        let width = width_of(element);
        let mut height = 0.0f32;
        let mut max_width = 0.0f32;
        let Some(children) = Panel::children(element) else {
            return SizeF::default();
        };
        for index in 0..UIElementCollection::size(&children) {
            let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) else {
                continue;
            };
            UIElement::measure(
                &child,
                SizeF {
                    width,
                    height: f32::INFINITY,
                },
            );
            let desired = UIElement::desired_size(&child);
            height += desired.height;
            max_width = max_width.max(desired.width);
        }
        SizeF {
            width: max_width,
            height,
        }
    }

    fn measure_panel_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
        let width = width_of(element);
        let Some(children) = Panel::children(element) else {
            return SizeF {
                width: final_size.width,
                height: final_size.height,
            };
        };
        let mut y = 0.0f32;
        for index in 0..UIElementCollection::size(&children) {
            let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) else {
                continue;
            };
            let desired = UIElement::desired_size(&child);
            UIElement::arrange(
                &child,
                RectF {
                    x: 0.0,
                    y,
                    width,
                    height: desired.height,
                },
            );
            y += desired.height;
        }
        SizeF {
            width: final_size.width,
            height: final_size.height,
        }
    }
}
pub mod slot_panel {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use uno_element::{Panel, UIElementCollection};
    use uno_meta::tables::TYPE_PANEL;
    use uno_props::ClassVTable;

    thread_local! {
        static SLOTS: RefCell<HashMap<usize, Vec<(SizeF, RectF)>>> = RefCell::new(HashMap::new());
    }

    fn address(element: &DependencyObject) -> usize {
        element as *const DependencyObject as usize
    }

    static SLOT_PANEL_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        create: Some(create_slot_panel),
        // `for_each_child` is read from the object's own class only: without it the children
        // never enter the live tree and a dirty child is never re-measured through the panel.
        for_each_child: Some(slot_panel_for_each_child),
        measure_override: Some(slot_panel_measure),
        arrange_override: Some(slot_panel_arrange),
        ..ClassVTable::EMPTY
    };

    fn create_slot_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
        Panel::create_with_vtable(type_index, &SLOT_PANEL_VTABLE)
    }

    /// Creates an empty SlotPanel.
    pub fn create() -> Strong<DependencyObject> {
        create_slot_panel(TypeIndex(TYPE_PANEL))
    }

    /// Clears the per-address slot table (a test thread reuses element addresses across scales).
    pub fn clear() {
        SLOTS.with(|slots| slots.borrow_mut().clear());
    }

    /// Appends `child` to `panel` with the available size and slot it is measured and arranged in.
    pub fn add(
        panel: &Strong<DependencyObject>,
        child: Strong<DependencyObject>,
        available: SizeF,
        slot: RectF,
    ) {
        append_child(panel, &child);
        let ptr = address(panel);
        SLOTS.with(|slots| {
            slots
                .borrow_mut()
                .entry(ptr)
                .or_default()
                .push((available, slot))
        });
    }

    fn slots_for(element: &DependencyObject) -> Vec<(SizeF, RectF)> {
        let ptr = address(element);
        SLOTS.with(|slots| slots.borrow().get(&ptr).cloned().unwrap_or_default())
    }

    fn slot_panel_for_each_child(
        element: &DependencyObject,
        f: &mut dyn FnMut(&Strong<DependencyObject>),
    ) {
        let Some(children) = Panel::children(element) else {
            return;
        };
        for index in 0..UIElementCollection::size(&children) {
            if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) {
                f(&child);
            }
        }
    }

    fn slot_panel_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
        let slots = slots_for(element);
        if let Some(children) = Panel::children(element) {
            for (index, (available, _)) in slots.iter().enumerate() {
                if let Ok(Value::Object(child)) =
                    UIElementCollection::get_at(&children, index as u32)
                {
                    UIElement::measure(&child, *available);
                }
            }
        }
        SizeF::default()
    }

    fn slot_panel_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
        let slots = slots_for(element);
        if let Some(children) = Panel::children(element) {
            for (index, (_, slot)) in slots.iter().enumerate() {
                if let Ok(Value::Object(child)) =
                    UIElementCollection::get_at(&children, index as u32)
                {
                    UIElement::arrange(&child, *slot);
                }
            }
        }
        SizeF {
            width: final_size.width,
            height: final_size.height,
        }
    }
}

/// A synthetic scroll container (a stand-in for ScrollViewer's presenter until 07-18): a Panel
/// that arranges its children at the negative scroll offset and reports its render bounds as
/// its viewport through the `scroller_viewport` hook, like WinUI's `IsScroller` elements.
pub mod scroller {
    use std::cell::Cell;

    use uno_base::Strong;
    use uno_element::{Panel, UIElement, UIElementCollection};
    use uno_meta::metadata_api::TypeIndex;
    use uno_meta::tables::TYPE_PANEL;
    use uno_props::{ClassVTable, DependencyObject, ScrollerViewport, Value};
    use uno_types::{RectF, SizeF};

    thread_local! {
        static OFFSET: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
        static OVERRIDE_CALLS: Cell<u32> = const { Cell::new(0) };
    }

    static SCROLLER_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        for_each_child: Some(for_each_child),
        measure_override: Some(measure),
        arrange_override: Some(arrange),
        scroller_viewport: Some(viewport),
        on_bring_into_view_requested: Some(on_bring_into_view_requested),
        ..ClassVTable::EMPTY
    };

    pub fn create() -> Strong<DependencyObject> {
        OFFSET.with(|offset| offset.set((0.0, 0.0)));
        OVERRIDE_CALLS.with(|calls| calls.set(0));
        Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &SCROLLER_VTABLE)
    }

    /// How many times the class's `OnBringIntoViewRequested` override ran.
    pub fn override_calls() -> u32 {
        OVERRIDE_CALLS.with(Cell::get)
    }

    fn on_bring_into_view_requested(
        _element: &Strong<DependencyObject>,
        _args: &mut uno_element::RoutedEventArgs,
    ) {
        OVERRIDE_CALLS.with(|calls| calls.set(calls.get() + 1));
    }

    /// Scrolls to `(x, y)`; the caller invalidates arrange, as a presenter does.
    pub fn set_offset(x: f32, y: f32) {
        OFFSET.with(|offset| offset.set((x, y)));
    }

    fn children(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        let Some(children) = Panel::children(element) else {
            return Vec::new();
        };
        (0..UIElementCollection::size(&children))
            .filter_map(|index| match UIElementCollection::get_at(&children, index) {
                Ok(Value::Object(child)) => Some(child),
                _ => None,
            })
            .collect()
    }

    fn for_each_child(element: &DependencyObject, f: &mut dyn FnMut(&Strong<DependencyObject>)) {
        for child in children(element) {
            f(&child);
        }
    }

    fn measure(element: &DependencyObject, _available: SizeF) -> SizeF {
        for child in children(element) {
            UIElement::measure(
                &child,
                SizeF {
                    width: f32::INFINITY,
                    height: f32::INFINITY,
                },
            );
        }
        SizeF::default()
    }

    fn arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
        let (x, y) = OFFSET.with(Cell::get);
        for child in children(element) {
            let desired = UIElement::desired_size(&child);
            UIElement::arrange(
                &child,
                RectF {
                    x: -x,
                    y: -y,
                    width: desired.width,
                    height: desired.height,
                },
            );
        }
        SizeF {
            width: final_size.width,
            height: final_size.height,
        }
    }

    fn viewport(element: &DependencyObject) -> Option<ScrollerViewport> {
        let size = UIElement::render_size(element);
        Some(ScrollerViewport {
            visible: RectF {
                x: 0.0,
                y: 0.0,
                width: size.width,
                height: size.height,
            },
        })
    }
}
