//! Border layout tests (LAYT-02): oracle comparisons at the four scales (D-02, D-03) and the
//! layout tests translated from Uno's Border suites (D-12).

mod support;

use std::cell::RefCell;
use std::collections::HashMap;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_PADDING, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_MAXHEIGHT, PROP_FRAMEWORKELEMENT_MAXWIDTH,
    PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject};
use uno_types::{RectF, SizeF, Thickness};

use uno_element::{Border, FrameworkElement, UIElement};

const SCALES: [f32; 4] = [1.00, 1.25, 1.50, 1.75];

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

fn set_child(border: &Strong<DependencyObject>, child: Strong<DependencyObject>) {
    Border::set_child(border, Some(&child)).expect("set Child");
}

// --- Task 1 tracer: Border with thickness and padding around a child ---------------------

/// Builds the `border-thickness-padding` scene: the same tree as the C# oracle scene.
fn build_border_scene(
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

    let full = RectF {
        x: 0.0,
        y: 0.0,
        width: 200.0,
        height: 100.0,
    };
    let t = thickness(1.5);
    let p = thickness(2.25);

    let mut add_border = |name: &'static str,
                          border_thickness: Thickness,
                          border_padding: Thickness,
                          child: Option<(&'static str, Strong<DependencyObject>)>,
                          slot: RectF| {
        let border = Border::create();
        support::set_thickness(&border, PROP_BORDER_BORDERTHICKNESS, border_thickness);
        support::set_thickness(&border, PROP_BORDER_PADDING, border_padding);
        if let Some((child_name, child)) = child {
            set_child(&border, child.clone());
            nodes.insert(child_name, child);
        }
        nodes.insert(name, border.clone());
        support::slot_panel::add(
            &panel,
            border,
            SizeF {
                width: slot.width,
                height: slot.height,
            },
            slot,
        );
    };

    let aligned_child = |name: &'static str, ha: i64, va: i64| {
        let child = Border::create();
        support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
        support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
        support::set_enum(&child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, ha);
        support::set_enum(&child, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, va);
        (name, child)
    };

    // Center / Center, Left / Top, Right / Bottom (enum values 1/1, 0/0, 2/2).
    add_border(
        "thickness_padding",
        t,
        p,
        Some(aligned_child("center_child", 1, 1)),
        full,
    );
    add_border(
        "left_top",
        t,
        p,
        Some(aligned_child("left_top_child", 0, 0)),
        full,
    );
    add_border(
        "right_bottom",
        t,
        p,
        Some(aligned_child("right_bottom_child", 2, 2)),
        full,
    );

    let asym_child = Border::create();
    support::set_f64(&asym_child, PROP_FRAMEWORKELEMENT_WIDTH, 30.0);
    support::set_f64(&asym_child, PROP_FRAMEWORKELEMENT_HEIGHT, 15.0);
    add_border(
        "asymmetric",
        Thickness {
            left: 1.5,
            top: 2.5,
            right: 3.5,
            bottom: 4.5,
        },
        Thickness {
            left: 2.25,
            top: 1.25,
            right: 3.25,
            bottom: 0.75,
        },
        Some(("asym_child", asym_child)),
        RectF {
            x: 10.0,
            y: 20.0,
            width: 150.0,
            height: 80.0,
        },
    );
    add_border(
        "empty",
        t,
        p,
        None,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 80.0,
            height: 40.0,
        },
    );

    root.set_content(&panel);
    (root, nodes)
}

#[test]
fn border_thickness_padding_matches_oracle() {
    for scale in SCALES {
        let oracle = support::oracle("border-thickness-padding", scale);
        let (root, nodes) = build_border_scene(scale);
        root.layout().expect("layout pass");
        for name in [
            "root",
            "thickness_padding",
            "center_child",
            "left_top",
            "left_top_child",
            "right_bottom",
            "right_bottom_child",
            "empty",
        ] {
            support::assert_node(&nodes[name], &oracle, name, scale);
        }
        // D-02 deviations at two scales (tracking/deviations/03-09-border-stack-canvas.md):
        // the WinUI f32 chain rounds one device pixel differently from Uno's f64 arithmetic.
        let asymmetric_desired = if scale == 1.25 {
            // f32: combined height 9.2000003 + child 15.2 = 24.400001 -> round(24.400001 * 1.25) = 31 -> 31/1.25
            Some((40.8_f32, (31.0_f64 / 1.25) as f32))
        } else {
            None
        };
        support::assert_node_override(
            &nodes["asymmetric"],
            &oracle,
            "asymmetric",
            scale,
            asymmetric_desired,
            None,
            None,
        );
        let asym_child = oracle.node("asym_child");
        let (slot_override, offset_override) = if scale == 1.75 {
            // f32: inner height 80 - 6.857143 = 73.142853 - padding 2 = 71.142853 -> round(71.142853 * 1.75) = 124
            // -> 124/1.75; offset y = (124/1.75 - 14.857142)/2 + 3.4285715 -> round(... * 1.75) = 55 -> 55/1.75
            (
                Some(RectF {
                    x: asym_child.layout_slot[0] as f32,
                    y: asym_child.layout_slot[1] as f32,
                    width: asym_child.layout_slot[2] as f32,
                    height: (124.0_f64 / 1.75) as f32,
                }),
                Some((asym_child.actual_offset[0] as f32, (55.0_f64 / 1.75) as f32)),
            )
        } else {
            (None, None)
        };
        support::assert_node_override(
            &nodes["asym_child"],
            &oracle,
            "asym_child",
            scale,
            None,
            slot_override,
            offset_override,
        );
    }
}

#[test]
fn smoke_border_margin_matches_oracle() {
    for scale in SCALES {
        let oracle = support::oracle("smoke-border-margin", scale);
        let root = support::TestRoot::new(
            SizeF {
                width: 200.0,
                height: 100.0,
            },
            scale,
        );
        let child = Border::create();
        support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 50.5);
        support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 20.25);
        support::set_thickness(
            &child,
            PROP_FRAMEWORKELEMENT_MARGIN,
            Thickness {
                left: 3.3,
                top: 1.7,
                right: 0.0,
                bottom: 0.0,
            },
        );
        support::set_enum(&child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);

        let border = Border::create();
        support::set_thickness(
            &border,
            PROP_BORDER_BORDERTHICKNESS,
            Thickness {
                left: 3.3,
                top: 1.7,
                right: 0.0,
                bottom: 0.0,
            },
        );
        set_child(&border, child.clone());

        root.set_content(&border);
        root.layout().expect("layout pass");
        support::assert_node(&border, &oracle, "root", scale);
        support::assert_node(&child, &oracle, "child", scale);
    }
}

// --- Ported from Uno.UI.UnitTests/Windows_UI_XAML_Controls/BorderTests/Given_Border.cs ---

fn view() -> Strong<DependencyObject> {
    DependencyObject::with_type(
        TypeIndex(TYPE_FRAMEWORKELEMENT),
        FrameworkElement::class_vtable(),
    )
}

/// Ported from `Given_Border.When_Border_Has_Fixed_Size`.
#[test]
fn when_border_has_fixed_size() {
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    UIElement::measure(
        &sut,
        SizeF {
            width: 500.0,
            height: 500.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 100.0,
            height: 100.0
        }
    );
}

/// Ported from `Given_Border.When_Border_Has_Margin`.
#[test]
fn when_border_has_margin() {
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 120.0);
    support::set_thickness(
        &sut,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 10.0,
            top: 20.0,
            right: 30.0,
            bottom: 40.0,
        },
    );
    UIElement::measure(
        &sut,
        SizeF {
            width: 500.0,
            height: 500.0,
        },
    );
    assert_eq!(
        UIElement::desired_size(&sut),
        SizeF {
            width: 140.0,
            height: 180.0
        }
    );
}

/// Ported from `Given_Border.When_Child_Has_Fixed_Size_Smaller_than_Parent` (the original name
/// says "smaller" while the child is larger than the parent).
#[test]
fn when_child_has_fixed_size_smaller_than_parent() {
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let child = view();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    set_child(&sut, child.clone());

    UIElement::measure(
        &sut,
        SizeF {
            width: 100.0,
            height: 100.0,
        },
    );
    let measured = UIElement::desired_size(&sut);
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        },
    );

    assert_eq!(
        measured,
        SizeF {
            width: 100.0,
            height: 100.0
        }
    );
    assert_eq!(
        UIElement::layout_slot(&child).expect("child arranged"),
        RectF {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0
        }
    );
}

/// Ported from `Given_Border.When_Child_Is_Stretch`.
#[test]
fn when_child_is_stretch() {
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let child = view();
    set_child(&sut, child.clone());

    UIElement::measure(
        &sut,
        SizeF {
            width: 500.0,
            height: 500.0,
        },
    );
    let measured = UIElement::desired_size(&sut);
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 500.0,
            height: 500.0,
        },
    );

    assert_eq!(
        measured,
        SizeF {
            width: 500.0,
            height: 500.0
        }
    );
    assert_eq!(
        UIElement::layout_slot(&child).expect("child arranged"),
        RectF {
            x: 0.0,
            y: 0.0,
            width: 500.0,
            height: 500.0
        }
    );
}

/// Ported from `Given_Border.When_Top_Align_Nested_With_Margin`.
#[test]
fn when_top_align_nested_with_margin() {
    let border1 = Border::create();
    support::set_f64(&border1, PROP_FRAMEWORKELEMENT_HEIGHT, 34.0);
    let border2 = Border::create();
    support::set_enum(&border2, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        &border2,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 15.0,
            top: 5.0,
            right: 0.0,
            bottom: 7.0,
        },
    );
    let border3 = Border::create();
    support::set_f64(&border3, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border3, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    set_child(&border1, border2.clone());
    set_child(&border2, border3.clone());

    UIElement::measure(
        &border1,
        SizeF {
            width: 500.0,
            height: 500.0,
        },
    );
    let measured = UIElement::desired_size(&border1);
    UIElement::arrange(
        &border1,
        RectF {
            x: 0.0,
            y: 0.0,
            width: measured.width,
            height: measured.height,
        },
    );

    assert_eq!(
        measured,
        SizeF {
            width: 65.0,
            height: 34.0
        },
        "measuredSize"
    );
    assert_eq!(
        UIElement::layout_slot(&border1),
        Some(RectF {
            x: 0.0,
            y: 0.0,
            width: 65.0,
            height: 34.0
        }),
        "slot1"
    );
    assert_eq!(
        UIElement::layout_slot(&border2),
        Some(RectF {
            x: 0.0,
            y: 0.0,
            width: 65.0,
            height: 34.0
        }),
        "slot2"
    );
    assert_eq!(
        UIElement::layout_slot(&border3),
        Some(RectF {
            x: 0.0,
            y: 0.0,
            width: 50.0,
            height: 22.0
        }),
        "slot3"
    );
}

/// Ported from `Given_Border.When_Child_Is_Not_Stretch`.
#[test]
fn when_child_is_not_stretch() {
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let child = Border::create();
    support::set_enum(&child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&child, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    set_child(&sut, child.clone());

    UIElement::measure(
        &sut,
        SizeF {
            width: 500.0,
            height: 500.0,
        },
    );
    let measured = UIElement::desired_size(&sut);
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 500.0,
            height: 500.0,
        },
    );

    assert_eq!(
        measured,
        SizeF {
            width: 500.0,
            height: 500.0
        }
    );
    let rect = support::arranged_rect(&child);
    assert_eq!((rect.width, rect.height), (0.0, 0.0));
}

/// Ported from `Given_Border.When_Child_Is_Stretch_With_MaxSize`.
#[test]
fn when_child_is_stretch_with_max_size() {
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let child = Border::create();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_MAXWIDTH, 100.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_MAXHEIGHT, 100.0);
    set_child(&sut, child.clone());

    UIElement::measure(
        &sut,
        SizeF {
            width: 500.0,
            height: 500.0,
        },
    );
    let measured = UIElement::desired_size(&sut);
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 500.0,
            height: 500.0,
        },
    );

    assert_eq!(
        measured,
        SizeF {
            width: 500.0,
            height: 500.0
        }
    );
    assert_eq!(
        support::arranged_rect(&child),
        RectF {
            x: 200.0,
            y: 200.0,
            width: 100.0,
            height: 100.0
        }
    );
}

/// Ported from `Given_Border.When_Child_Is_Not_Stretch_With_MinSize`.
#[test]
fn when_child_is_not_stretch_with_min_size() {
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let child = view();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_MINWIDTH, 100.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_MINHEIGHT, 100.0);
    support::set_enum(&child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&child, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    set_child(&sut, child.clone());

    UIElement::measure(
        &sut,
        SizeF {
            width: 500.0,
            height: 500.0,
        },
    );
    let measured = UIElement::desired_size(&sut);
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 500.0,
            height: 500.0,
        },
    );

    assert_eq!(
        measured,
        SizeF {
            width: 500.0,
            height: 500.0
        }
    );
    let rect = support::arranged_rect(&child);
    assert_eq!((rect.width, rect.height), (100.0, 100.0));
}

/// Ported from `Given_Border.When_Child_Is_Stretch_With_MaxSize_And_MinSize`.
#[test]
fn when_child_is_stretch_with_max_size_and_min_size() {
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let child = Border::create();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_MAXWIDTH, 100.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_MAXHEIGHT, 100.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_MINWIDTH, 50.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_MINHEIGHT, 50.0);
    set_child(&sut, child.clone());

    UIElement::measure(
        &sut,
        SizeF {
            width: 500.0,
            height: 500.0,
        },
    );
    let measured1 = UIElement::desired_size(&sut);
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 500.0,
            height: 500.0,
        },
    );
    assert_eq!(
        support::arranged_rect(&child),
        RectF {
            x: 200.0,
            y: 200.0,
            width: 100.0,
            height: 100.0
        }
    );

    support::set_enum(&child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&child, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    UIElement::measure(
        &sut,
        SizeF {
            width: 500.0,
            height: 500.0,
        },
    );
    let measured2 = UIElement::desired_size(&sut);
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 500.0,
            height: 500.0,
        },
    );

    assert_eq!(
        measured1,
        SizeF {
            width: 500.0,
            height: 500.0
        },
        "measuredSize1"
    );
    assert_eq!(
        measured2,
        SizeF {
            width: 500.0,
            height: 500.0
        },
        "measuredSize2"
    );
    let rect = support::arranged_rect(&child);
    assert_eq!(
        (rect.width, rect.height),
        (50.0, 50.0),
        "arranged at MinSize"
    );
}

// --- Ported from Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs -----------

thread_local! {
    static CUSTOM_CHILD: RefCell<HashMap<usize, Strong<DependencyObject>>> =
        RefCell::new(HashMap::new());
}

static CUSTOM_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(custom_control_measure),
    arrange_override: Some(custom_control_arrange),
    ..ClassVTable::EMPTY
};

fn custom_child(element: &DependencyObject) -> Strong<DependencyObject> {
    CUSTOM_CHILD.with(|children| {
        children
            .borrow()
            .get(&address(element))
            .cloned()
            .expect("custom control child")
    })
}

fn custom_control_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let child = custom_child(element);
    UIElement::measure(&child, available);
    UIElement::desired_size(&child)
}

fn custom_control_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let child = custom_child(element);
    UIElement::arrange(
        &child,
        RectF {
            x: 0.0,
            y: 0.0,
            width: final_size.width,
            height: final_size.height,
        },
    );
    UIElement::render_size(&child)
}

/// Ported from `Given_Border.Check_Border_Margin` (`[DataRow(true), DataRow(false)]`): an inner
/// Border with Width/Height 50 and Margin 30 inside a 300x300 outer Border, optionally wrapped
/// in a custom FrameworkElement that measures/arranges its Child.
#[test]
fn check_border_margin() {
    for use_custom_control in [false, true] {
        CUSTOM_CHILD.with(|children| children.borrow_mut().clear());
        let inner = Border::create();
        support::set_f64(&inner, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
        support::set_f64(&inner, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
        support::set_thickness(&inner, PROP_FRAMEWORKELEMENT_MARGIN, thickness(30.0));

        let outer = Border::create();
        support::set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
        support::set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
        support::set_thickness(&outer, PROP_FRAMEWORKELEMENT_MARGIN, thickness(2.0));

        let custom = if use_custom_control {
            let custom = DependencyObject::with_type(
                TypeIndex(TYPE_FRAMEWORKELEMENT),
                &CUSTOM_CONTROL_VTABLE,
            );
            CUSTOM_CHILD.with(|children| {
                children.borrow_mut().insert(address(&custom), inner.clone());
            });
            set_child(&outer, custom.clone());
            Some(custom)
        } else {
            set_child(&outer, inner.clone());
            None
        };

        let root = support::TestRoot::new(
            SizeF {
                width: 600.0,
                height: 600.0,
            },
            1.0,
        );
        root.set_content(&outer);
        root.layout().expect("layout pass");

        let expected_inner = SizeF {
            width: 110.0,
            height: 110.0,
        };
        if let Some(custom) = &custom {
            assert_eq!(
                UIElement::desired_size(custom),
                expected_inner,
                "custom control desired"
            );
            assert_eq!(
                UIElement::render_size(custom),
                SizeF {
                    width: 50.0,
                    height: 50.0
                },
                "custom control render size"
            );
        }
        assert_eq!(
            UIElement::render_size(&inner),
            SizeF {
                width: 50.0,
                height: 50.0
            },
            "inner border render size"
        );
        assert_eq!(
            UIElement::desired_size(&inner),
            expected_inner,
            "inner border desired size"
        );
    }
}

/// Ported from `Given_Border.When_Border_Centered_With_Margin_Inside_Tall_Rectangle`.
#[test]
fn when_border_centered_with_margin_inside_tall_rectangle() {
    const CONTENT_HEIGHT: f64 = 300.0;
    const CONTENT_MARGIN: f64 = 10.0;
    let content = Border::create();
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, CONTENT_HEIGHT);
    support::set_thickness(&content, PROP_FRAMEWORKELEMENT_MARGIN, thickness(CONTENT_MARGIN));

    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
    set_child(&sut, content);

    let root = support::TestRoot::new(
        SizeF {
            width: 500.0,
            height: 500.0,
        },
        1.0,
    );
    root.set_content(&sut);
    root.layout().expect("layout pass");

    assert_eq!(
        UIElement::render_size(&sut).height,
        (CONTENT_HEIGHT + 2.0 * CONTENT_MARGIN) as f32
    );
}

/// Ported from `Given_Border.When_Border_Centered_With_Margin_Inside_Wide_Rectangle`.
#[test]
fn when_border_centered_with_margin_inside_wide_rectangle() {
    const CONTENT_WIDTH: f64 = 300.0;
    const CONTENT_MARGIN: f64 = 10.0;
    let content = Border::create();
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, CONTENT_WIDTH);
    support::set_thickness(&content, PROP_FRAMEWORKELEMENT_MARGIN, thickness(CONTENT_MARGIN));

    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
    set_child(&sut, content);

    let root = support::TestRoot::new(
        SizeF {
            width: 500.0,
            height: 500.0,
        },
        1.0,
    );
    root.set_content(&sut);
    root.layout().expect("layout pass");

    assert_eq_render_width(&sut, (CONTENT_WIDTH + 2.0 * CONTENT_MARGIN) as f32);
}

fn assert_eq_render_width(element: &DependencyObject, expected: f32) {
    assert_eq!(UIElement::render_size(element).width, expected);
}

thread_local! {
    static COUNTERS: RefCell<HashMap<usize, (u32, u32)>> = RefCell::new(HashMap::new());
}

static COUNTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(counter_measure),
    arrange_override: Some(counter_arrange),
    ..ClassVTable::EMPTY
};

fn counter_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    COUNTERS.with(|counters| {
        let mut counters = counters.borrow_mut();
        let entry = counters.entry(address(element)).or_insert((0, 0));
        entry.0 += 1;
    });
    SizeF {
        width: 10.0,
        height: 10.0,
    }
}

fn counter_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    COUNTERS.with(|counters| {
        let mut counters = counters.borrow_mut();
        let entry = counters.entry(address(element)).or_insert((0, 0));
        entry.1 += 1;
    });
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn counter_counts(element: &DependencyObject) -> (u32, u32) {
    COUNTERS.with(|counters| counters.borrow().get(&address(element)).copied().unwrap_or((0, 0)))
}

/// Ported from `Given_Border.When_Child_Set_Same_Reference`: setting `Child` to the same
/// reference removes and re-adds it, so the child is measured and arranged again.
#[test]
fn when_child_set_same_reference() {
    COUNTERS.with(|counters| counters.borrow_mut().clear());
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&sut);
    root.layout().expect("layout pass");

    let child = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &COUNTER_VTABLE);
    set_child(&sut, child.clone());
    root.layout().expect("layout pass");
    let (measure_before, arrange_before) = counter_counts(&child);
    assert_eq!(
        (measure_before, arrange_before),
        (1, 1),
        "initial layout measures and arranges the child once"
    );

    set_child(&sut, child.clone());
    root.layout().expect("layout pass");
    let (measure_after, arrange_after) = counter_counts(&child);
    assert!(
        measure_after > measure_before,
        "setting Child to the same reference re-measures the child"
    );
    assert!(
        arrange_after > arrange_before,
        "setting Child to the same reference re-arranges the child"
    );
}

