//! `Microsoft.UI.Xaml.Controls.StackLayoutState`: the per-context state of a `StackLayout`, so
//! one layout instance can serve several repeaters (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/StackLayoutState.cpp
//!   winui@14364e6c src/controls/dev/Repeater/StackLayoutState.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/StackLayoutState.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.StackLayoutState
//!
//! The object holds the context's [`FlowLayoutAlgorithm`] and the element-size estimation
//! buffer (the last 100 measured major sizes, indexed by `index % 100`) the layout averages to
//! estimate its extent and anchors. The Rust state sits behind an `Rc` in the object's class
//! data, cloned out before use, so no class-data borrow is held while the algorithm measures
//! elements (ADR 0003).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_STACKLAYOUTSTATE;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::flow_layout_algorithm::FlowLayoutAlgorithm;
use crate::repeater::layout_context::LayoutContext;

/// `StackLayoutState::BufferSize`.
const BUFFER_SIZE: usize = 100;

/// The fields of `StackLayoutState` (StackLayoutState.h:25-34).
#[derive(Default)]
pub struct StackLayoutStateData {
    flow_algorithm: FlowLayoutAlgorithm,
    estimation_buffer: RefCell<Vec<f64>>,
    total_element_size: Cell<f64>,
    /// The largest arrange bound in the non-virtualizing direction seen in this measure pass,
    /// used for the extent.
    max_arrange_bounds: Cell<f64>,
    total_elements_measured: Cell<i32>,
}

impl StackLayoutStateData {
    /// `FlowAlgorithm`.
    pub fn flow_algorithm(&self) -> &FlowLayoutAlgorithm {
        &self.flow_algorithm
    }

    /// `TotalElementSize`.
    pub fn total_element_size(&self) -> f64 {
        self.total_element_size.get()
    }

    /// `MaxArrangeBounds`.
    pub fn max_arrange_bounds(&self) -> f64 {
        self.max_arrange_bounds.get()
    }

    /// `TotalElementsMeasured`.
    pub fn total_elements_measured(&self) -> i32 {
        self.total_elements_measured.get()
    }

    /// `OnElementMeasured(elementIndex, majorSize, minorSize)` (StackLayoutState.cpp:30-44).
    pub fn on_element_measured(&self, element_index: i32, major_size: f64, minor_size: f64) {
        let mut buffer = self.estimation_buffer.borrow_mut();
        if buffer.is_empty() {
            buffer.resize(BUFFER_SIZE, 0.0);
        }
        let slot = element_index.rem_euclid(buffer.len() as i32) as usize;
        let already_measured = buffer[slot] != 0.0;
        if !already_measured {
            self.total_elements_measured
                .set(self.total_elements_measured.get() + 1);
        }
        self.total_element_size
            .set(self.total_element_size.get() - buffer[slot] + major_size);
        buffer[slot] = major_size;
        self.max_arrange_bounds
            .set(self.max_arrange_bounds.get().max(minor_size));
    }

    /// `OnMeasureStart` (StackLayoutState.cpp:46-49).
    pub fn on_measure_start(&self) {
        self.max_arrange_bounds.set(0.0);
    }
}

static STACK_LAYOUT_STATE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STACKLAYOUTSTATE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_stack_layout_state),
    ..ClassVTable::EMPTY
};

fn create_stack_layout_state(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &STACK_LAYOUT_STATE_VTABLE);
    object.set_class_data(Rc::new(StackLayoutStateData::default()));
    object
}

/// Entry points for `Microsoft.UI.Xaml.Controls.StackLayoutState`.
pub struct StackLayoutState;

impl StackLayoutState {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &STACK_LAYOUT_STATE_VTABLE
    }

    /// Creates an empty state.
    pub fn create() -> Strong<DependencyObject> {
        create_stack_layout_state(TypeIndex(TYPE_STACKLAYOUTSTATE))
    }

    /// The Rust state of a `StackLayoutState` object, `None` for any other object.
    pub fn data(state: &DependencyObject) -> Option<Rc<StackLayoutStateData>> {
        state.class_data::<Rc<StackLayoutStateData>, _>(Rc::clone)
    }

    /// The `StackLayoutState` stored as `context`'s `LayoutState`, if any.
    pub fn from_context(context: &DependencyObject) -> Option<Rc<StackLayoutStateData>> {
        match LayoutContext::layout_state(context) {
            Value::Object(state) => Self::data(&state),
            _ => None,
        }
    }

    /// `InitializeForContext(context, callbacks)` (StackLayoutState.cpp:12-23): binds the flow
    /// algorithm to `context` and stores `state` as the context's `LayoutState`.
    pub fn initialize_for_context(state: &Strong<DependencyObject>, context: &Strong<DependencyObject>) {
        if let Some(data) = Self::data(state) {
            data.flow_algorithm.initialize_for_context(context);
            let mut buffer = data.estimation_buffer.borrow_mut();
            if buffer.is_empty() {
                buffer.resize(BUFFER_SIZE, 0.0);
            }
        }
        LayoutContext::set_layout_state(context, Value::Object(state.clone()));
    }

    /// `UninitializeForContext(context)` (StackLayoutState.cpp:25-28).
    pub fn uninitialize_for_context(state: &DependencyObject, context: &Strong<DependencyObject>) {
        if let Some(data) = Self::data(state) {
            data.flow_algorithm.uninitialize_for_context(context);
        }
    }
}
