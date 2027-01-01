//! The time of a property change and of an event, in nanoseconds for one call (OBJM-10).
//!
//! `cargo run --release -p uno-props --example handler_cost`
//!
//! Every property change and every event passes the guard against endless handlers
//! (`uno_props::handler_nesting`), so the same three cases are measured before and after a change
//! of it.

use std::ffi::c_void;
use std::hint::black_box;
use std::time::Instant;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{EVENT_UIELEMENT_TAPPED, PROP_UIELEMENT_OPACITY, TYPE_UIELEMENT};
use uno_props::events::{add_handler_record, raise_direct_event};
use uno_props::{
    ClassVTable, DependencyObject, EventIndex, PropertyChange, RoutedEventArgs, Value,
};

const CALLS: u32 = 1_000_000;
const ROUNDS: usize = 5;
const OPACITY: PropertyIndex = PropertyIndex(PROP_UIELEMENT_OPACITY);
const TAPPED: EventIndex = EventIndex(EVENT_UIELEMENT_TAPPED);

static CLASS: ClassVTable =
    ClassVTable { type_index: TypeIndex(TYPE_UIELEMENT), ..ClassVTable::EMPTY };

extern "C" fn observe(
    ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    black_box(ctx);
}

extern "C" fn handle(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    black_box(ctx);
}

fn write(object: &Strong<DependencyObject>, i: u32) {
    // Another value each time, because an equal one is no change.
    object.set_value(OPACITY, Value::F64(f64::from(i % 2) * 0.5 + 0.25)).expect("Opacity");
}

fn measure(name: &str, mut call: impl FnMut(u32)) {
    let mut rounds: Vec<f64> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            for i in 0..CALLS {
                call(i);
            }
            start.elapsed().as_nanos() as f64 / f64::from(CALLS)
        })
        .collect();
    rounds.sort_by(f64::total_cmp);
    println!("{name}: {:.1} ns", rounds[ROUNDS / 2]);
}

fn main() {
    let plain = DependencyObject::new(&CLASS);
    measure("set_value, no observer", |i| write(&plain, i));

    let observed = DependencyObject::new(&CLASS);
    observed.register_property_changed_callback(OPACITY, observe, std::ptr::null_mut());
    measure("set_value, one observer", |i| write(&observed, i));

    let raised = DependencyObject::new(&CLASS);
    add_handler_record(&raised, TAPPED, handle, std::ptr::null_mut(), None, false);
    measure("event, one handler", |_| {
        raise_direct_event(&raised, TAPPED, &mut RoutedEventArgs::new());
    });
}
