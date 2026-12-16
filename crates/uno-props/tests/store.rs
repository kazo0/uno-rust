use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;

use uno_base::live_objects;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_BRUSH_OPACITY, PROP_SOLIDCOLORBRUSH_COLOR};
use uno_props::{
    DependencyObject, PropertyChange, SolidColorBrush, StructValue, Value,
};
use uno_types::Color;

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

#[test]
fn tracer_solid_color_brush_local_default_observer_and_from_string() {
    let baseline = live_objects();
    let brush = SolidColorBrush::create();

    // Brush.Opacity defaults to 1.0 from the generated WinUI-sourced defaults.
    assert_eq!(
        brush.get_value(PropertyIndex(PROP_BRUSH_OPACITY)),
        Value::F64(1.0)
    );

    let color = PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR);
    let _token = brush.register_property_changed_callback(color, record_observer, ptr::null_mut());

    let red = Color {
        a: 255,
        r: 255,
        g: 0,
        b: 0,
    };
    brush
        .set_value(color, Value::Struct(StructValue::Color(red)))
        .unwrap();

    OBSERVED.with(|observed| {
        let observed = observed.borrow();
        assert_eq!(observed.len(), 1);
        assert_eq!(
            observed[0].0,
            Value::Struct(StructValue::Color(Color {
                a: 0,
                r: 0,
                g: 0,
                b: 0
            }))
        );
        assert_eq!(observed[0].1, Value::Struct(StructValue::Color(red)));
    });
    assert_eq!(
        brush.get_value(color),
        Value::Struct(StructValue::Color(red))
    );

    let from_string = SolidColorBrush::from_string("Red").unwrap();
    assert_eq!(
        SolidColorBrush::color(&from_string),
        Some(Color {
            a: 255,
            r: 255,
            g: 0,
            b: 0
        })
    );

    drop(brush);
    drop(from_string);
    assert_eq!(live_objects(), baseline);
}
