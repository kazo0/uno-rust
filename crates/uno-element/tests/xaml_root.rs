//! `XamlRoot` tests (LAYT-10): live rasterization scale, window-size changes and
//! `UIElement.XamlRoot`, plus the ported Uno `Given_XamlRoot` test.
//!
//! Expectations come from WinUI's `RootScale` (src/dxaml/xcp/components/scaling/RootScale.cpp)
//! and Uno's `XamlRoot` (src/Uno.UI/UI/Xaml/XamlRoot.cs, XamlRoot.mux.cs) at 14364e6c /
//! 2644c82a6f. Scale-dependent rounding numbers come from the committed Uno oracle JSON
//! (`fe-fixed-measure@1.00` and `@1.50`, D-02/D-03).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, Size, SizeF};

use uno_element::{
    Canvas, ContentControl, FrameworkElement, LayoutStorage, Panel, RoutedEventArgs, UIElement,
    UIElementCollection, XamlRoot, XamlRootChangedEventArgs,
};

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

thread_local! {
    static CHANGED_COUNT: Cell<u32> = const { Cell::new(0) };
    static MEASURE_CALLS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn on_changed(_ctx: *mut c_void, _sender: &XamlRoot, _args: &XamlRootChangedEventArgs) {
    CHANGED_COUNT.with(|count| count.set(count.get() + 1));
}

fn changed_count() -> u32 {
    CHANGED_COUNT.with(Cell::get)
}

fn reset_changed_count() {
    CHANGED_COUNT.with(|count| count.set(0));
}

// --- the fe-fixed-measure oracle element (same as tests/layout.rs) -------------------------

static FIXED_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(fixed_measure),
    arrange_override: Some(fixed_arrange),
    ..ClassVTable::EMPTY
};

fn fixed_measure(_element: &DependencyObject, _available: SizeF) -> SizeF {
    SizeF {
        width: 33.3,
        height: 17.7,
    }
}

fn fixed_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn fixed_element() -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &FIXED_VTABLE);
    // HorizontalAlignment.Center = 1, VerticalAlignment.Center = 1.
    set_enum(&element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
    set_enum(&element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
    element
}

fn assert_fixed_matches_oracle(element: &DependencyObject, scale: f32) {
    let oracle = support::oracle("fe-fixed-measure", scale);
    let expected = oracle.node("fixed");
    assert_eq!(
        UIElement::desired_size(element),
        SizeF {
            width: expected.desired[0] as f32,
            height: expected.desired[1] as f32,
        },
        "desired size at scale {scale}"
    );
    assert_eq!(
        UIElement::layout_slot(element).expect("arranged"),
        RectF {
            x: expected.layout_slot[0] as f32,
            y: expected.layout_slot[1] as f32,
            width: expected.layout_slot[2] as f32,
            height: expected.layout_slot[3] as f32,
        },
        "layout slot at scale {scale}"
    );
    assert_eq!(
        UIElement::render_size(element),
        SizeF {
            width: expected.render_size[0] as f32,
            height: expected.render_size[1] as f32,
        },
        "render size at scale {scale}"
    );
    let offset = UIElement::layout_offset(element);
    assert_eq!(
        (offset.x, offset.y),
        (
            expected.actual_offset[0] as f32,
            expected.actual_offset[1] as f32,
        ),
        "actual offset at scale {scale}"
    );
}

#[test]
fn scale_change_raises_changed_once_and_rounds_at_new_scale() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let element = fixed_element();
    root.set_content(&element);
    root.layout().expect("layout at 1.00");
    assert_fixed_matches_oracle(&element, 1.00);

    let xaml_root = root.content_root().xaml_root();
    assert_eq!(xaml_root.rasterization_scale(), 1.0);
    assert_eq!(
        xaml_root.size(),
        Size {
            width: 200.0,
            height: 100.0,
        }
    );
    assert!(xaml_root.is_host_visible());

    reset_changed_count();
    xaml_root.add_changed_handler(on_changed, std::ptr::null_mut(), None);
    root.content_root().set_rasterization_scale(1.5);
    assert_eq!(changed_count(), 1, "a scale change raises Changed exactly once");
    assert_eq!(xaml_root.rasterization_scale(), 1.5);

    root.layout().expect("layout at 1.50");
    assert_fixed_matches_oracle(&element, 1.50);
    assert_eq!(changed_count(), 1, "a layout pass does not raise Changed");
}

#[test]
fn size_change_raises_changed_once_and_rearranges_root() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let content = ContentControl::create();
    root.set_content(&content);
    root.layout().expect("initial layout");
    assert_eq!(
        UIElement::render_size(&content),
        SizeF {
            width: 200.0,
            height: 100.0,
        }
    );

    let xaml_root = root.content_root().xaml_root();
    let xaml_content = xaml_root.content().expect("XamlRoot.Content");
    assert!(xaml_content.ptr_eq(&content));
    assert_eq!(
        xaml_root.size(),
        Size {
            width: 200.0,
            height: 100.0,
        }
    );

    reset_changed_count();
    xaml_root.add_changed_handler(on_changed, std::ptr::null_mut(), None);
    root.content_root().set_size(SizeF {
        width: 320.0,
        height: 240.0,
    });
    assert_eq!(changed_count(), 1, "a size change raises Changed exactly once");
    assert_eq!(
        xaml_root.size(),
        Size {
            width: 320.0,
            height: 240.0,
        }
    );

    root.layout().expect("resize layout");
    assert_eq!(
        UIElement::render_size(&content),
        SizeF {
            width: 320.0,
            height: 240.0,
        }
    );
    assert_eq!(
        UIElement::layout_slot(&content),
        Some(RectF {
            x: 0.0,
            y: 0.0,
            width: 320.0,
            height: 240.0,
        })
    );
}

static COUNTING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(counting_measure),
    arrange_override: Some(counting_arrange),
    ..ClassVTable::EMPTY
};

fn counting_measure(_element: &DependencyObject, _available: SizeF) -> SizeF {
    MEASURE_CALLS.with(|calls| calls.set(calls.get() + 1));
    SizeF {
        width: 10.0,
        height: 10.0,
    }
}

fn counting_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

#[test]
fn same_value_scale_or_size_raises_nothing_and_does_not_dirty_layout() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &COUNTING_VTABLE);
    root.set_content(&element);
    root.layout().expect("initial layout");

    let xaml_root = root.content_root().xaml_root();
    reset_changed_count();
    xaml_root.add_changed_handler(on_changed, std::ptr::null_mut(), None);
    MEASURE_CALLS.with(|calls| calls.set(0));

    root.content_root().set_rasterization_scale(1.0);
    root.content_root().set_size(SizeF {
        width: 200.0,
        height: 100.0,
    });
    assert_eq!(changed_count(), 0, "setting the same values raises nothing");
    let dirty = element
        .layout_storage::<LayoutStorage, _>(|state| {
            state.measure_dirty || state.measure_dirty_path || state.arrange_dirty || state.arrange_dirty_path
        })
        .unwrap_or(true);
    assert!(!dirty, "setting the same values does not dirty layout");
    root.layout().expect("no-op layout");
    assert_eq!(
        MEASURE_CALLS.with(Cell::get),
        0,
        "no measure override runs after a no-op set"
    );
}

#[test]
fn invalid_scale_is_rejected_and_keeps_previous_value() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.25,
    );
    let xaml_root = root.content_root().xaml_root();
    reset_changed_count();
    xaml_root.add_changed_handler(on_changed, std::ptr::null_mut(), None);

    for invalid in [0.0_f32, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        root.content_root().set_rasterization_scale(invalid);
        assert_eq!(
            xaml_root.rasterization_scale(),
            1.25,
            "invalid scale {invalid} keeps the previous value"
        );
    }
    assert_eq!(changed_count(), 0, "rejected scales raise nothing");
}

#[test]
fn xaml_root_of_live_element_returns_root_xaml_root() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.25,
    );
    let canvas = Canvas::create();
    let child = ContentControl::create();
    let children = Panel::children(&canvas).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
    root.set_content(&canvas);

    let from_canvas = UIElement::xaml_root(&canvas).expect("live root has a XamlRoot");
    let from_child = UIElement::xaml_root(&child).expect("live child has a XamlRoot");
    assert_eq!(from_canvas.rasterization_scale(), 1.25);
    assert_eq!(from_child.rasterization_scale(), 1.25);
    assert_eq!(
        from_child.size(),
        Size {
            width: 200.0,
            height: 100.0,
        }
    );
    let content = from_canvas.content().expect("XamlRoot.Content");
    assert!(content.ptr_eq(&canvas));
}

#[test]
fn xaml_root_of_detached_element_is_none() {
    let detached = ContentControl::create();
    assert!(
        UIElement::xaml_root(&detached).is_none(),
        "a detached element has no XamlRoot"
    );

    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let content = ContentControl::create();
    root.set_content(&content);
    assert!(UIElement::xaml_root(&content).is_some());
    root.content_root()
        .set_root_visual(None)
        .expect("clear root visual");
    assert!(
        UIElement::xaml_root(&content).is_none(),
        "a removed root is no longer in the live tree"
    );
}

thread_local! {
    static LOADED_FIRED: RefCell<bool> = const { RefCell::new(false) };
}

extern "C" fn on_loaded(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    LOADED_FIRED.with(|fired| *fired.borrow_mut() = true);
}

/// Ported from Uno `Given_XamlRoot.When_Loaded_Matches_Window_Root`
/// (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_XamlRoot.cs:15-37): after Loaded, the
/// element's `XamlRoot.Content` is the window content and `XamlRoot.Size` equals the content's
/// `RenderSize`. `Window.Current` is the headless `TestRoot` (D-12). Loaded follows
/// layout (winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:6166-6177).
#[test]
fn when_loaded_matches_window_root() {
    LOADED_FIRED.with(|fired| *fired.borrow_mut() = false);
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let content = ContentControl::create();
    UIElement::add_handler(
        &content,
        FrameworkElement::LOADED,
        on_loaded,
        std::ptr::null_mut(),
        None,
        false,
    );
    root.set_content(&content);
    root.layout().expect("layout pass");
    root.pump();
    assert!(
        LOADED_FIRED.with(|fired| *fired.borrow()),
        "Loaded fired on the pump"
    );

    let xaml_root = UIElement::xaml_root(&content).expect("loaded element has a XamlRoot");
    let xaml_content = xaml_root.content().expect("XamlRoot.Content");
    assert!(xaml_content.ptr_eq(&content));
    let render = UIElement::render_size(&content);
    assert_eq!(
        xaml_root.size(),
        Size {
            width: f64::from(render.width),
            height: f64::from(render.height),
        }
    );
}
