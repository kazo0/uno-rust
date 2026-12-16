//! FrameworkElement layout tests (LAYT-01). Expected numbers come from the committed Uno
//! oracle JSON in `tests/oracle/layout` (D-02, D-03), never from this implementation.

mod support;

use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use uno_element::{FrameworkElement, UIElement};

/// A custom `FrameworkElement` with fixed measure/arrange overrides: the Rust counterpart of
/// the oracle scene's `FixedElement`.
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

fn fixed_element() -> uno_base::Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &FIXED_VTABLE);
    // HorizontalAlignment.Center = 1, VerticalAlignment.Center = 1 (the oracle scene's values).
    element
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT),
            Value::Enum(1),
        )
        .expect("HorizontalAlignment");
    element
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT),
            Value::Enum(1),
        )
        .expect("VerticalAlignment");
    element
}

#[test]
fn fe_fixed_measure_matches_oracle_at_four_scales() {
    for scale in [1.00_f32, 1.25, 1.50, 1.75] {
        let oracle = support::oracle("fe-fixed-measure", scale);
        let window = SizeF {
            width: oracle.window[0] as f32,
            height: oracle.window[1] as f32,
        };
        let root = support::TestRoot::new(window, scale);
        let fixed = fixed_element();
        root.set_content(&fixed);
        root.layout().expect("layout pass");

        let expected = oracle.node("fixed");
        assert_eq!(
            UIElement::desired_size(&fixed),
            SizeF {
                width: expected.desired[0] as f32,
                height: expected.desired[1] as f32,
            },
            "desired size at scale {scale}"
        );
        assert_eq!(
            UIElement::layout_slot(&fixed).expect("arranged"),
            RectF {
                x: expected.layout_slot[0] as f32,
                y: expected.layout_slot[1] as f32,
                width: expected.layout_slot[2] as f32,
                height: expected.layout_slot[3] as f32,
            },
            "layout slot at scale {scale}"
        );
        assert_eq!(
            UIElement::render_size(&fixed),
            SizeF {
                width: expected.render_size[0] as f32,
                height: expected.render_size[1] as f32,
            },
            "render size at scale {scale}"
        );
        let offset = UIElement::layout_offset(&fixed);
        assert_eq!(
            (offset.x, offset.y),
            (
                expected.actual_offset[0] as f32,
                expected.actual_offset[1] as f32,
            ),
            "actual offset at scale {scale}"
        );
    }
}
