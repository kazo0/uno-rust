//! StackPanel layout tests (LAYT-02): oracle comparisons at the four scales (D-02, D-03) and
//! the layout tests translated from Uno's StackPanel suites (D-12).

mod support;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MAXHEIGHT, PROP_FRAMEWORKELEMENT_MAXWIDTH,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_STACKPANEL_BORDERTHICKNESS, PROP_STACKPANEL_ORIENTATION, PROP_STACKPANEL_PADDING,
    PROP_STACKPANEL_SPACING, TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF, Thickness};

use uno_element::{
    Border, FrameworkElement, Panel, RoutedEventArgs, StackPanel, TextBlock, UIElement,
    UIElementCollection,
};

const SCALES: [f32; 4] = [1.00, 1.25, 1.50, 1.75];
const VERTICAL: i64 = 0;
const HORIZONTAL: i64 = 1;

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

fn thickness(all: f64) -> Thickness {
    Thickness {
        left: all,
        top: all,
        right: all,
        bottom: all,
    }
}

fn set_stack_props(panel: &DependencyObject, orientation: i64, spacing: f64) {
    support::set_enum(panel, PROP_STACKPANEL_ORIENTATION, orientation);
    support::set_f64(panel, PROP_STACKPANEL_SPACING, spacing);
}

fn fixed_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

// --- Oracle scene ------------------------------------------------------------------------

/// Builds the `stackpanel-orientation-spacing` scene: the same tree as the C# oracle scene.
fn build_stack_scene(
    scale: f32,
) -> (
    support::TestRoot,
    HashMap<&'static str, Strong<DependencyObject>>,
) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        scale,
    );
    let panel = support::slot_panel::create();
    let mut nodes: HashMap<&'static str, Strong<DependencyObject>> = HashMap::new();
    nodes.insert("root", panel.clone());

    let vertical = StackPanel::create();
    support::set_enum(&vertical, PROP_STACKPANEL_ORIENTATION, VERTICAL);
    support::set_f64(&vertical, PROP_STACKPANEL_SPACING, 3.3);
    let v_a = fixed_border(40.0, 20.0);
    support::append_child(&vertical, &v_a);
    nodes.insert("v_a", v_a);
    let v_stretch = fixed_element(SizeF {
        width: 10.0,
        height: 10.0,
    });
    support::append_child(&vertical, &v_stretch);
    nodes.insert("v_stretch", v_stretch);
    let v_collapsed = fixed_border(30.0, 12.0);
    support::set_visibility(&v_collapsed, false);
    support::append_child(&vertical, &v_collapsed);
    nodes.insert("v_collapsed", v_collapsed);
    let v_b = fixed_border(50.0, 15.0);
    support::append_child(&vertical, &v_b);
    nodes.insert("v_b", v_b);
    nodes.insert("vertical", vertical.clone());
    support::slot_panel::add(
        &panel,
        vertical,
        SizeF {
            width: 120.0,
            height: 100.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 120.0,
            height: 100.0,
        },
    );

    let horizontal = StackPanel::create();
    support::set_enum(&horizontal, PROP_STACKPANEL_ORIENTATION, HORIZONTAL);
    support::set_f64(&horizontal, PROP_STACKPANEL_SPACING, 3.3);
    let h_a = fixed_border(40.0, 20.0);
    support::append_child(&horizontal, &h_a);
    nodes.insert("h_a", h_a);
    let h_large = fixed_border(220.0, 25.0);
    support::append_child(&horizontal, &h_large);
    nodes.insert("h_large", h_large);
    let h_stretch = fixed_element(SizeF {
        width: 10.0,
        height: 10.0,
    });
    support::append_child(&horizontal, &h_stretch);
    nodes.insert("h_stretch", h_stretch);
    nodes.insert("horizontal", horizontal.clone());
    support::slot_panel::add(
        &panel,
        horizontal,
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 100.0,
        },
    );

    let padded = StackPanel::create();
    support::set_enum(&padded, PROP_STACKPANEL_ORIENTATION, VERTICAL);
    support::set_f64(&padded, PROP_STACKPANEL_SPACING, 3.3);
    support::set_thickness(&padded, PROP_STACKPANEL_PADDING, thickness(2.25));
    support::set_thickness(&padded, PROP_STACKPANEL_BORDERTHICKNESS, thickness(1.5));
    let p_a = fixed_border(20.0, 10.0);
    support::append_child(&padded, &p_a);
    nodes.insert("p_a", p_a);
    let p_b = fixed_border(30.0, 15.0);
    support::append_child(&padded, &p_b);
    nodes.insert("p_b", p_b);
    nodes.insert("padded", padded.clone());
    support::slot_panel::add(
        &panel,
        padded,
        SizeF {
            width: 100.0,
            height: 60.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 60.0,
        },
    );

    root.set_content(&panel);
    (root, nodes)
}

/// `CUIElement::LayoutRound` (uielement.cpp:4759-4794) at the given scale, for computing the
/// WinUI value of the collapsed child's rounded slot.
fn layout_round(value: f32, scale: f32) -> f32 {
    if !value.is_finite() {
        return value;
    }
    let v = value as f64;
    let s = scale as f64;
    let rounded = if s != 1.0 {
        (v * s + 0.5).floor() / s
    } else {
        (v + 0.5).floor()
    };
    rounded as f32
}

#[test]
fn stackpanel_orientation_spacing_matches_oracle() {
    for scale in SCALES {
        let oracle = support::oracle("stackpanel-orientation-spacing", scale);
        let (root, nodes) = build_stack_scene(scale);
        root.layout().expect("layout pass");
        for name in [
            "root", "vertical", "v_a", "v_stretch", "v_b", "horizontal", "h_a", "h_large",
            "h_stretch", "padded", "p_a", "p_b",
        ] {
            support::assert_node(&nodes[name], &oracle, name, scale);
        }
        // The collapsed child's slot: Uno's Arrange returns before layout rounding for a
        // collapsed element, so the oracle records the unrounded (0, 36.6, 120, 0). WinUI rounds
        // the slot before the IsLayoutSuspended check (uielement.cpp:4233 vs :4365); D-02 asserts
        // the WinUI value (tracking/deviations/03-09-border-stack-canvas.md).
        let oracle_slot = oracle.node("v_collapsed").layout_slot;
        let expected_slot = RectF {
            x: oracle_slot[0] as f32,
            y: layout_round(oracle_slot[1] as f32, scale),
            width: oracle_slot[2] as f32,
            height: oracle_slot[3] as f32,
        };
        support::assert_node_override(
            &nodes["v_collapsed"],
            &oracle,
            "v_collapsed",
            scale,
            None,
            Some(expected_slot),
            None,
        );
    }
}

// --- Test view with a configurable desired size (Given_StackPanel.Layout.cs) --------------

#[derive(Default, Clone)]
struct ViewState {
    requested: SizeF,
    available: Option<SizeF>,
    final_size: Option<SizeF>,
}

thread_local! {
    static VIEWS: RefCell<HashMap<usize, ViewState>> = RefCell::new(HashMap::new());
}

static VIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(view_measure),
    arrange_override: Some(view_arrange),
    ..ClassVTable::EMPTY
};

fn view_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let requested = VIEWS.with(|views| {
        let mut views = views.borrow_mut();
        let state = views.entry(address(element)).or_default();
        state.available = Some(available);
        state.requested
    });
    requested
}

fn view_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    VIEWS.with(|views| {
        let mut views = views.borrow_mut();
        let state = views.entry(address(element)).or_default();
        state.final_size = Some(SizeF {
            width: final_size.width,
            height: final_size.height,
        });
    });
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn layout_view(requested: SizeF) -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &VIEW_VTABLE);
    VIEWS.with(|views| {
        views.borrow_mut().insert(
            address(&element),
            ViewState {
                requested,
                ..ViewState::default()
            },
        );
    });
    element
}

fn view_available(element: &DependencyObject) -> SizeF {
    VIEWS.with(|views| {
        views
            .borrow()
            .get(&address(element))
            .and_then(|state| state.available)
            .expect("view measured")
    })
}

/// A FrameworkElement with a fixed measured size and optional explicit Width/Height: the Rust
/// counterpart of the oracle scenes' `FixedElement`.
fn fixed_element(measured: SizeF) -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &FIXED_VTABLE);
    FIXED.with(|sizes| sizes.borrow_mut().insert(address(&element), measured));
    element
}

thread_local! {
    static FIXED: RefCell<HashMap<usize, SizeF>> = RefCell::new(HashMap::new());
}

static FIXED_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(fixed_measure),
    arrange_override: Some(fixed_arrange),
    ..ClassVTable::EMPTY
};

fn fixed_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    FIXED.with(|sizes| sizes.borrow().get(&address(element)).copied().unwrap_or_default())
}

fn fixed_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn measure_and_arrange(element: &Strong<DependencyObject>, available: SizeF, slot: RectF) {
    UIElement::measure(element, available);
    UIElement::arrange(element, slot);
}

fn assert_arranged(element: &DependencyObject, expected: RectF) {
    assert_eq!(support::arranged_rect(element), expected);
}

// --- Ported from Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.Layout.cs

/// Ported from `Given_StackPanel.When_Vertical_And_SimpleLayout`.
#[test]
fn when_vertical_and_simple_layout() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, VERTICAL);
    let c1 = layout_view(SizeF {
        width: 10.0,
        height: 8.0,
    });
    let c2 = layout_view(SizeF {
        width: 10.0,
        height: 7.0,
    });
    support::append_child(&sut, &c1);
    support::append_child(&sut, &c2);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 10.0,
            height: 15.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 8.0,
        },
    );
    assert_arranged(
        &c2,
        RectF {
            x: 0.0,
            y: 8.0,
            width: 20.0,
            height: 7.0,
        },
    );
    assert_eq!(UIElementCollection::size(&Panel::children(&sut).unwrap()), 2);
}

/// Ported from `Given_StackPanel.When_Horizontal_And_SimpleLayout`.
#[test]
fn when_horizontal_and_simple_layout() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, HORIZONTAL);
    let c1 = layout_view(SizeF {
        width: 5.0,
        height: 8.0,
    });
    let c2 = layout_view(SizeF {
        width: 12.0,
        height: 7.0,
    });
    support::append_child(&sut, &c1);
    support::append_child(&sut, &c2);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 17.0,
            height: 8.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 5.0,
            height: 20.0,
        },
    );
    assert_arranged(
        &c2,
        RectF {
            x: 5.0,
            y: 0.0,
            width: 12.0,
            height: 20.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Vertical_And_SimpleLayout_With_Spacing`.
#[test]
fn when_vertical_and_simple_layout_with_spacing() {
    let sut = StackPanel::create();
    set_stack_props(&sut, VERTICAL, 5.0);
    let c1 = layout_view(SizeF {
        width: 10.0,
        height: 8.0,
    });
    let c2 = layout_view(SizeF {
        width: 10.0,
        height: 7.0,
    });
    support::append_child(&sut, &c1);
    support::append_child(&sut, &c2);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 10.0,
            height: 20.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 8.0,
        },
    );
    assert_arranged(
        &c2,
        RectF {
            x: 0.0,
            y: 13.0,
            width: 20.0,
            height: 7.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Vertical_And_Three_With_Spacing`.
#[test]
fn when_vertical_and_three_with_spacing() {
    let sut = StackPanel::create();
    set_stack_props(&sut, VERTICAL, 5.0);
    let c1 = layout_view(SizeF {
        width: 10.0,
        height: 8.0,
    });
    let c2 = layout_view(SizeF {
        width: 10.0,
        height: 7.0,
    });
    let c3 = layout_view(SizeF {
        width: 10.0,
        height: 11.0,
    });
    support::append_child(&sut, &c1);
    support::append_child(&sut, &c2);
    support::append_child(&sut, &c3);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 10.0,
            height: 20.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 8.0,
        },
    );
    assert_arranged(
        &c2,
        RectF {
            x: 0.0,
            y: 13.0,
            width: 20.0,
            height: 7.0,
        },
    );
    assert_arranged(
        &c3,
        RectF {
            x: 0.0,
            y: 25.0,
            width: 20.0,
            height: 11.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Horizontal_And_SimpleLayout_With_Spacing`.
#[test]
fn when_horizontal_and_simple_layout_with_spacing() {
    let sut = StackPanel::create();
    set_stack_props(&sut, HORIZONTAL, 5.0);
    let c1 = layout_view(SizeF {
        width: 5.0,
        height: 8.0,
    });
    let c2 = layout_view(SizeF {
        width: 12.0,
        height: 7.0,
    });
    support::append_child(&sut, &c1);
    support::append_child(&sut, &c2);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 20.0,
            height: 8.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 5.0,
            height: 20.0,
        },
    );
    assert_arranged(
        &c2,
        RectF {
            x: 10.0,
            y: 0.0,
            width: 12.0,
            height: 20.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Horizontal_And_Three_With_Spacing`.
#[test]
fn when_horizontal_and_three_with_spacing() {
    let sut = StackPanel::create();
    set_stack_props(&sut, HORIZONTAL, 5.0);
    let c1 = layout_view(SizeF {
        width: 5.0,
        height: 8.0,
    });
    let c2 = layout_view(SizeF {
        width: 12.0,
        height: 7.0,
    });
    let c3 = layout_view(SizeF {
        width: 12.0,
        height: 5.0,
    });
    support::append_child(&sut, &c1);
    support::append_child(&sut, &c2);
    support::append_child(&sut, &c3);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 20.0,
            height: 8.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 5.0,
            height: 20.0,
        },
    );
    assert_arranged(
        &c2,
        RectF {
            x: 10.0,
            y: 0.0,
            width: 12.0,
            height: 20.0,
        },
    );
    assert_arranged(
        &c3,
        RectF {
            x: 27.0,
            y: 0.0,
            width: 12.0,
            height: 20.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Vertical_And_ArrangeIsBiggerThanMeasure`.
#[test]
fn when_vertical_and_arrange_is_bigger_than_measure() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, VERTICAL);
    let c1 = layout_view(SizeF {
        width: 10.0,
        height: 10.0,
    });
    support::append_child(&sut, &c1);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 10.0,
            height: 10.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 10.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Horizontal_And_ArrangeIsBiggerThanMeasure`.
#[test]
fn when_horizontal_and_arrange_is_bigger_than_measure() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, HORIZONTAL);
    let c1 = layout_view(SizeF {
        width: 10.0,
        height: 10.0,
    });
    support::append_child(&sut, &c1);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 10.0,
            height: 10.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 20.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Vertical_And_Fixed_Height_Item_With_Margin`.
#[test]
fn when_vertical_and_fixed_height_item_with_margin() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, VERTICAL);
    let c1 = layout_view(SizeF {
        width: 10.0,
        height: 10.0,
    });
    let c2 = Border::create();
    support::set_f64(&c2, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    support::set_thickness(&c2, PROP_FRAMEWORKELEMENT_MARGIN, thickness(10.0));
    support::append_child(&sut, &c1);
    support::append_child(&sut, &c2);

    UIElement::measure(
        &sut,
        SizeF {
            width: 40.0,
            height: f32::INFINITY,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 20.0,
            height: 40.0
        }
    );
    assert_eq!(
        UIElement::desired_size(&c1),
        SizeF {
            width: 10.0,
            height: 10.0
        }
    );
    assert_eq!(
        UIElement::desired_size(&c2),
        SizeF {
            width: 20.0,
            height: 30.0
        }
    );

    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 30.0,
            height: 40.0,
        },
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 30.0,
            height: 10.0,
        },
    );
    assert_arranged(
        &c2,
        RectF {
            x: 10.0,
            y: 20.0,
            width: 10.0,
            height: 10.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Vertical_And_Fixed_Width_Item`.
#[test]
fn when_vertical_and_fixed_width_item() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, VERTICAL);
    let c1 = layout_view(SizeF {
        width: 10.0,
        height: 8.0,
    });
    support::set_f64(&c1, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    support::append_child(&sut, &c1);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 10.0,
            height: 8.0
        }
    );
    assert_eq!(
        UIElement::desired_size(&c1),
        SizeF {
            width: 10.0,
            height: 8.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 5.0,
            y: 0.0,
            width: 10.0,
            height: 8.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Vertical_And_Fixed_MaxWidth_UnderSized`.
#[test]
fn when_vertical_and_fixed_max_width_under_sized() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, VERTICAL);
    let c1 = layout_view(SizeF {
        width: 10.0,
        height: 8.0,
    });
    support::set_f64(&c1, PROP_FRAMEWORKELEMENT_MAXWIDTH, 20.0);
    support::append_child(&sut, &c1);

    UIElement::measure(
        &sut,
        SizeF {
            width: 10.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 10.0,
            height: 8.0
        }
    );
    assert_eq!(
        UIElement::desired_size(&c1),
        SizeF {
            width: 10.0,
            height: 8.0
        }
    );

    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 30.0,
            height: 20.0,
        },
    );
    assert_arranged(
        &c1,
        RectF {
            x: 5.0,
            y: 0.0,
            width: 20.0,
            height: 8.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Vertical_And_Fixed_MaxWidth_Oversized`.
#[test]
fn when_vertical_and_fixed_max_width_oversized() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, VERTICAL);
    let c1 = layout_view(SizeF {
        width: 10.0,
        height: 8.0,
    });
    support::set_f64(&c1, PROP_FRAMEWORKELEMENT_MAXWIDTH, 20.0);
    support::append_child(&sut, &c1);

    UIElement::measure(
        &sut,
        SizeF {
            width: 25.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 10.0,
            height: 8.0
        }
    );
    assert_eq!(
        view_available(&c1),
        SizeF {
            width: 20.0,
            height: f32::INFINITY
        }
    );
    assert_eq!(
        UIElement::desired_size(&c1),
        SizeF {
            width: 10.0,
            height: 8.0
        }
    );

    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 30.0,
            height: 20.0,
        },
    );
    assert_arranged(
        &c1,
        RectF {
            x: 5.0,
            y: 0.0,
            width: 20.0,
            height: 8.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Horizontal_And_Fixed_Height_Item`.
#[test]
fn when_horizontal_and_fixed_height_item() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, HORIZONTAL);
    let c1 = layout_view(SizeF {
        width: 8.0,
        height: 10.0,
    });
    support::set_f64(&c1, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    support::append_child(&sut, &c1);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 8.0,
            height: 10.0
        }
    );
    assert_eq!(
        UIElement::desired_size(&c1),
        SizeF {
            width: 8.0,
            height: 10.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 5.0,
            width: 8.0,
            height: 10.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Horizontal_And_Fixed_Width_Item_And_Measured_Height_is_Valid`.
#[test]
fn when_horizontal_and_fixed_width_item_and_measured_height_is_valid() {
    let sut = StackPanel::create();
    support::set_enum(&sut, PROP_STACKPANEL_ORIENTATION, HORIZONTAL);
    let c1 = layout_view(SizeF {
        width: 8.0,
        height: 10.0,
    });
    support::set_f64(&c1, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    support::append_child(&sut, &c1);

    measure_and_arrange(
        &sut,
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        },
    );
    assert_eq!(
        view_available(&c1).height, 10.0,
        "the explicit Height constrains the measured height"
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 8.0,
            height: 10.0
        }
    );
    assert_eq!(
        UIElement::desired_size(&c1),
        SizeF {
            width: 8.0,
            height: 10.0
        }
    );
    assert_arranged(
        &c1,
        RectF {
            x: 0.0,
            y: 5.0,
            width: 8.0,
            height: 10.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_Vertical_And_Fixed_Height_Item_ArrangeOverride`.
#[test]
fn when_vertical_and_fixed_height_item_arrange_override() {
    let sut = StackPanel::create();
    let child = fixed_border(112.0, 47.0);
    support::append_child(&sut, &child);

    UIElement::measure(
        &sut,
        SizeF {
            width: 1000.0,
            height: 1000.0,
        },
    );
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 1000.0,
        },
    );
    assert_eq!(
        UIElement::render_size(&sut),
        SizeF {
            width: 1000.0,
            height: 1000.0
        }
    );

    UIElement::measure(
        &sut,
        SizeF {
            width: 2000.0,
            height: 2000.0,
        },
    );
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 2000.0,
            height: 2000.0,
        },
    );
    assert_eq!(
        UIElement::render_size(&sut),
        SizeF {
            width: 2000.0,
            height: 2000.0
        }
    );
}

// --- Ported from Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.cs --------

#[derive(Default)]
struct StackCounts {
    measures: u32,
    arranges: u32,
    last_measure: SizeF,
    last_arrange: SizeF,
}

thread_local! {
    static STACK_COUNTS: RefCell<HashMap<usize, StackCounts>> = RefCell::new(HashMap::new());
}

static COUNTING_STACK_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(uno_meta::tables::TYPE_STACKPANEL),
    base: Some(StackPanel::class_vtable()),
    create: Some(create_counting_stack),
    for_each_child: Some(counting_stack_children),
    measure_override: Some(counting_stack_measure),
    arrange_override: Some(counting_stack_arrange),
    ..ClassVTable::EMPTY
};

fn counting_stack_children(
    element: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Some(children) = Panel::children(element) {
        for index in 0..UIElementCollection::size(&children) {
            if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) {
                f(&child);
            }
        }
    }
}

fn create_counting_stack(type_index: TypeIndex) -> Strong<DependencyObject> {
    Panel::create_with_vtable(type_index, &COUNTING_STACK_VTABLE)
}

fn counting_stack_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let base = StackPanel::class_vtable()
        .find_measure_override()
        .expect("StackPanel measure override");
    let size = base(element, available);
    STACK_COUNTS.with(|counts| {
        let mut counts = counts.borrow_mut();
        let entry = counts.entry(address(element)).or_default();
        entry.measures += 1;
        entry.last_measure = size;
    });
    size
}

fn counting_stack_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let base = StackPanel::class_vtable()
        .find_arrange_override()
        .expect("StackPanel arrange override");
    let size = base(element, final_size);
    STACK_COUNTS.with(|counts| {
        let mut counts = counts.borrow_mut();
        let entry = counts.entry(address(element)).or_default();
        entry.arranges += 1;
        entry.last_arrange = size;
    });
    size
}

fn stack_counts(element: &DependencyObject) -> (u32, u32, f32, f32) {
    STACK_COUNTS.with(|counts| {
        let counts = counts.borrow();
        let entry = counts.get(&address(element));
        entry.map_or((0, 0, 0.0, 0.0), |c| {
            (c.measures, c.arranges, c.last_measure.height, c.last_arrange.height)
        })
    })
}

/// Ported from `Given_StackPanel.When_Adding_Or_Removing_Child_Should_Re_Measure`: adding,
/// removing and clearing children re-measures and re-arranges the panel once per change.
#[test]
fn when_adding_or_removing_child_should_re_measure() {
    let sut = Panel::create_with_vtable(
        TypeIndex(uno_meta::tables::TYPE_STACKPANEL),
        &COUNTING_STACK_VTABLE,
    );
    // Left/Top alignment arranges the panel at its desired size, so the arrange override return
    // (and render height) follows the children.
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);

    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&sut);
    let children = Panel::children(&sut).expect("stack children");

    UIElementCollection::append(&children, Value::Object(fixed_border(50.0, 50.0)))
        .expect("append");
    root.layout().expect("layout pass");
    assert_eq!(
        stack_counts(&sut),
        (1, 1, 50.0, 50.0),
        "first layout"
    );

    UIElementCollection::append(&children, Value::Object(fixed_border(50.0, 50.0)))
        .expect("append");
    root.layout().expect("layout pass");
    assert_eq!(stack_counts(&sut), (2, 2, 100.0, 100.0), "after append");

    UIElementCollection::remove_at(&children, 1).expect("remove at");
    root.layout().expect("layout pass");
    assert_eq!(stack_counts(&sut), (3, 3, 50.0, 50.0), "after remove at");

    let remaining = UIElementCollection::get_at(&children, 0).expect("first child");
    UIElementCollection::remove(&children, &remaining);
    root.layout().expect("layout pass");
    assert_eq!(stack_counts(&sut), (4, 4, 0.0, 0.0), "after remove last");

    UIElementCollection::append(&children, Value::Object(fixed_border(50.0, 50.0)))
        .expect("append");
    root.layout().expect("layout pass");
    assert_eq!(stack_counts(&sut), (5, 5, 50.0, 50.0), "after re-add");

    UIElementCollection::clear(&children).expect("clear");
    root.layout().expect("layout pass");
    assert_eq!(stack_counts(&sut), (6, 6, 0.0, 0.0), "after clear");
}

/// Ported from `Given_StackPanel.When_Padding_Set_In_SizeChanged`: a SizeChanged handler that
/// sets `Padding` re-measures and re-arranges with the new padding.
#[test]
fn when_padding_set_in_size_changed() {
    let sut = StackPanel::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let child = Border::create();
    let inner = Border::create();
    Border::set_child(&child, Some(&inner)).expect("child");
    support::append_child(&sut, &child);

    UIElement::add_handler(
        &sut,
        FrameworkElement::SIZE_CHANGED,
        on_padding_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );

    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&sut);
    root.layout().expect("layout pass");

    assert_eq!(
        UIElement::layout_offset(&child).y,
        200.0,
        "the child is pushed down by the padding set in SizeChanged"
    );
}

extern "C" fn on_padding_size_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    support::set_thickness(
        sender,
        PROP_STACKPANEL_PADDING,
        Thickness {
            left: 0.0,
            top: 200.0,
            right: 0.0,
            bottom: 0.0,
        },
    );
}

/// Ported from `Given_StackPanel.When_InsertingChildren_Then_ResultIsInRightOrder`.
/// The original uses Button/TextBlock/TextBox; Button and TextBox are Phase 7, so a Border and
/// a ContentControl stand in for them and the order of the inserted children is asserted.
#[test]
fn when_inserting_children_then_result_is_in_right_order() {
    let panel = StackPanel::create();
    let children = Panel::children(&panel).expect("children");
    let first = Border::create();
    let second = TextBlock::create();
    let third = uno_element::ContentControl::create();
    UIElementCollection::append(&children, Value::Object(first.clone())).expect("append");
    UIElementCollection::insert_at(&children, 0, Value::Object(second.clone())).expect("insert");
    UIElementCollection::insert_at(&children, 0, Value::Object(third.clone())).expect("insert");

    let names: Vec<TypeIndex> = (0..3)
        .map(|index| {
            match UIElementCollection::get_at(&children, index).expect("child") {
                Value::Object(child) => child.type_index(),
                _ => panic!("child is an object"),
            }
        })
        .collect();
    assert_eq!(
        names,
        vec![
            third.type_index(),
            second.type_index(),
            first.type_index()
        ]
    );
}

fn max_sizing_test(max_width: Option<f64>, max_height: Option<f64>) -> usize {
    let mut cases = 0;
    for orientation in [VERTICAL, HORIZONTAL] {
        cases += 1;
        let outer = StackPanel::create();
        support::set_enum(&outer, PROP_STACKPANEL_ORIENTATION, orientation);
        let constrained = StackPanel::create();
        support::set_enum(&constrained, PROP_STACKPANEL_ORIENTATION, orientation);
        if let Some(width) = max_width {
            support::set_f64(&constrained, PROP_FRAMEWORKELEMENT_MAXWIDTH, width);
        }
        if let Some(height) = max_height {
            support::set_f64(&constrained, PROP_FRAMEWORKELEMENT_MAXHEIGHT, height);
        }
        let child = fixed_border(1000.0, 1000.0);
        support::append_child(&constrained, &child);
        support::append_child(&outer, &constrained);

        let root = support::TestRoot::new(
            SizeF {
                width: 2000.0,
                height: 2000.0,
            },
            1.0,
        );
        root.set_content(&outer);
        root.layout().expect("layout pass");

        let render = UIElement::render_size(&constrained);
        let desired = UIElement::desired_size(&constrained);
        if let Some(width) = max_width {
            let expected_actual = if orientation == HORIZONTAL { 1000.0 } else { width };
            assert_eq!(
                render.width, expected_actual as f32,
                "constrained ActualWidth ({orientation})"
            );
            assert_eq!(desired.width, width as f32, "constrained DesiredSize.Width");
        }
        if let Some(height) = max_height {
            let expected_actual = if orientation == VERTICAL { 1000.0 } else { height };
            assert_eq!(
                render.height, expected_actual as f32,
                "constrained ActualHeight ({orientation})"
            );
            assert_eq!(desired.height, height as f32, "constrained DesiredSize.Height");
        }
    }
    cases
}

/// Ported from `Given_StackPanel.When_MaxWidth_IsApplied`.
#[test]
fn when_max_width_is_applied() {
    assert_eq!(max_sizing_test(Some(300.0), None), 2);
}

/// Ported from `Given_StackPanel.When_MaxHeight_IsApplied`.
#[test]
fn when_max_height_is_applied() {
    assert_eq!(max_sizing_test(None, Some(200.0)), 2);
}

/// Ported from `Given_StackPanel.When_Both_Max_Constraints_Are_Applied`.
#[test]
fn when_both_max_constraints_are_applied() {
    assert_eq!(max_sizing_test(Some(300.0), Some(200.0)), 2);
}

fn validate_spacing_positions(
    orientation: i64,
    stack: &Strong<DependencyObject>,
    item_spacing: f32,
    item_size: f32,
) {
    let mut expected_position = 0.0_f32;
    let children = Panel::children(stack).expect("children");
    for index in 0..UIElementCollection::size(&children) {
        let Value::Object(child) = UIElementCollection::get_at(&children, index).unwrap() else {
            panic!("child is an object");
        };
        if matches!(
            child.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)),
            Value::Enum(1)
        ) {
            continue;
        }
        let position = UIElement::layout_offset(&child);
        if orientation == VERTICAL {
            assert_eq!(position.y, expected_position);
            assert_eq!(position.x, 0.0);
        } else {
            assert_eq!(position.x, expected_position);
            assert_eq!(position.y, 0.0);
        }
        expected_position += item_size + item_spacing;
    }
}

fn spacing_scene(
    orientation: i64,
    visible: &[bool],
) -> (support::TestRoot, Strong<DependencyObject>) {
    const ITEM_SPACING: f64 = 12.0;
    const ITEM_SIZE: f64 = 20.0;
    let stack = StackPanel::create();
    support::set_enum(&stack, PROP_STACKPANEL_ORIENTATION, orientation);
    support::set_f64(&stack, PROP_STACKPANEL_SPACING, ITEM_SPACING);
    support::set_enum(&stack, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&stack, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    for is_visible in visible {
        let border = fixed_border(ITEM_SIZE, ITEM_SIZE);
        if !is_visible {
            support::set_visibility(&border, false);
        }
        support::append_child(&stack, &border);
    }
    let root = support::TestRoot::new(
        SizeF {
            width: 500.0,
            height: 500.0,
        },
        1.0,
    );
    root.set_content(&stack);
    root.layout().expect("layout pass");
    validate_spacing_positions(orientation, &stack, ITEM_SPACING as f32, ITEM_SIZE as f32);
    (root, stack)
}

fn stacking_extent(orientation: i64, stack: &DependencyObject) -> f32 {
    let size = UIElement::render_size(stack);
    if orientation == VERTICAL {
        size.height
    } else {
        size.width
    }
}

fn desired_extent(orientation: i64, stack: &DependencyObject) -> f32 {
    let size = UIElement::desired_size(stack);
    if orientation == VERTICAL {
        size.height
    } else {
        size.width
    }
}

/// Ported from `Given_StackPanel.When_Spacing_All_Visible`.
#[test]
fn when_spacing_all_visible() {
    const ITEM_SPACING: f32 = 12.0;
    const ITEM_SIZE: f32 = 20.0;
    for orientation in [VERTICAL, HORIZONTAL] {
        let (_root, stack) = spacing_scene(orientation, &[true, true, true]);
        assert_eq!(
            stacking_extent(orientation, &stack),
            ITEM_SIZE * 3.0 + ITEM_SPACING * 2.0
        );
    }
}

/// Ported from `Given_StackPanel.When_Spacing_All_Collapsed`.
#[test]
fn when_spacing_all_collapsed() {
    for orientation in [VERTICAL, HORIZONTAL] {
        let (_root, stack) = spacing_scene(orientation, &[false, false, false]);
        assert_eq!(stacking_extent(orientation, &stack), 0.0);
    }
}

/// Ported from `Given_StackPanel.When_Spacing_Middle_Collapsed`.
#[test]
fn when_spacing_middle_collapsed() {
    const ITEM_SPACING: f32 = 12.0;
    const ITEM_SIZE: f32 = 20.0;
    for orientation in [VERTICAL, HORIZONTAL] {
        let (_root, stack) = spacing_scene(orientation, &[true, false, true]);
        assert_eq!(
            stacking_extent(orientation, &stack),
            ITEM_SIZE * 2.0 + ITEM_SPACING
        );
    }
}

/// Ported from `Given_StackPanel.When_Spacing_Last_Two_Collapsed`.
#[test]
fn when_spacing_last_two_collapsed() {
    const ITEM_SIZE: f32 = 20.0;
    for orientation in [VERTICAL, HORIZONTAL] {
        let (_root, stack) = spacing_scene(orientation, &[true, false, false]);
        assert_eq!(desired_extent(orientation, &stack), ITEM_SIZE);
    }
}

/// Ported from `Given_StackPanel.When_Spacing_Outer_Collapsed`.
#[test]
fn when_spacing_outer_collapsed() {
    const ITEM_SIZE: f32 = 20.0;
    for orientation in [VERTICAL, HORIZONTAL] {
        let (_root, stack) = spacing_scene(orientation, &[false, true, false]);
        assert_eq!(stacking_extent(orientation, &stack), ITEM_SIZE);
    }
}

/// Ported from `Given_StackPanel.When_Spacing_Multiple_Collapsed`.
#[test]
fn when_spacing_multiple_collapsed() {
    const ITEM_SPACING: f32 = 12.0;
    const ITEM_SIZE: f32 = 20.0;
    for orientation in [VERTICAL, HORIZONTAL] {
        let (_root, stack) = spacing_scene(orientation, &[true, false, false, true]);
        assert_eq!(
            stacking_extent(orientation, &stack),
            ITEM_SIZE * 2.0 + ITEM_SPACING
        );
    }
}
