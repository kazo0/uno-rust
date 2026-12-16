//! Value precedence (OBJM-02) and ReadLocalValue / ClearValue semantics (OBJM-03): the
//! precedence matrix with its exact callback sequence, the animation modifier, the
//! template-bound bit, and the ported Uno precedence tests of `Given_DependencyProperty.cs`.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;

use uno_base::live_objects;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::*;
use uno_props::{BaseSource, DependencyObject, PropertyChange, SolidColorBrush, Value};

thread_local! {
    static OBSERVED: RefCell<Vec<(Value, Value)>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_observer(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let change = unsafe { &*change };
    OBSERVED.with(|observed| {
        observed
            .borrow_mut()
            .push((change.old_value.clone(), change.new_value.clone()))
    });
}

fn take_observed() -> Vec<(Value, Value)> {
    OBSERVED.with(|observed| observed.borrow_mut().drain(..).collect())
}

// --- Task 1 tracer: the precedence matrix -------------------------------

/// (operation, effective, base source, animated, callbacks (old, new))
type Step = (Op, f64, BaseSource, bool, Vec<(f64, f64)>);

enum Op {
    Set(BaseSource, f64),
    Animate(f64),
    ClearAnimation,
    Clear(BaseSource),
}

#[test]
fn precedence_matrix_values_sources_and_callbacks() {
    take_observed();
    let baseline = live_objects();
    let brush = SolidColorBrush::create();
    let opacity = PropertyIndex(PROP_BRUSH_OPACITY);
    brush.register_property_changed_callback(opacity, record_observer, ptr::null_mut());

    assert_eq!(brush.get_value(opacity), Value::F64(1.0));
    assert_eq!(brush.base_value_source(opacity), BaseSource::Default);

    use BaseSource::*;
    let steps: Vec<Step> = vec![
        (
            Op::Set(BuiltInStyle, 0.2),
            0.2,
            BuiltInStyle,
            false,
            vec![(1.0, 0.2)],
        ),
        (Op::Set(Style, 0.4), 0.4, Style, false, vec![(0.2, 0.4)]),
        (Op::Set(Local, 0.6), 0.6, Local, false, vec![(0.4, 0.6)]),
        // A style write under a local value changes nothing visible.
        (Op::Set(Style, 0.45), 0.6, Local, false, vec![]),
        // Same-level writes replace; an equal value fires nothing.
        (Op::Set(Local, 0.6), 0.6, Local, false, vec![]),
        (Op::Animate(0.8), 0.8, Local, true, vec![(0.6, 0.8)]),
        (Op::Animate(0.8), 0.8, Local, true, vec![]),
        (Op::Animate(0.9), 0.9, Local, true, vec![(0.8, 0.9)]),
        (Op::ClearAnimation, 0.6, Local, false, vec![(0.9, 0.6)]),
        (Op::Clear(Local), 0.45, Style, false, vec![(0.6, 0.45)]),
        (
            Op::Clear(Style),
            0.2,
            BuiltInStyle,
            false,
            vec![(0.45, 0.2)],
        ),
        (
            Op::Clear(BuiltInStyle),
            1.0,
            Default,
            false,
            vec![(0.2, 1.0)],
        ),
        // Clearing an empty level is a no-op.
        (Op::Clear(Style), 1.0, Default, false, vec![]),
    ];
    assert!(steps.len() >= 9);

    for (index, (op, effective, source, animated, callbacks)) in steps.into_iter().enumerate() {
        match op {
            Op::Set(source, v) => brush
                .set_value_with_source(opacity, Value::F64(v), source)
                .unwrap(),
            Op::Animate(v) => brush.set_animated_value(opacity, Value::F64(v)).unwrap(),
            Op::ClearAnimation => brush.clear_animated_value(opacity).unwrap(),
            Op::Clear(source) => brush.clear_value_with_source(opacity, source).unwrap(),
        }
        assert_eq!(
            brush.get_value(opacity),
            Value::F64(effective),
            "step {index}"
        );
        assert_eq!(brush.base_value_source(opacity), source, "step {index}");
        assert_eq!(brush.is_animated(opacity), animated, "step {index}");
        let expected: Vec<(Value, Value)> = callbacks
            .into_iter()
            .map(|(old, new)| (Value::F64(old), Value::F64(new)))
            .collect();
        assert_eq!(take_observed(), expected, "step {index}");
    }

    drop(brush);
    assert_eq!(live_objects(), baseline);
}
