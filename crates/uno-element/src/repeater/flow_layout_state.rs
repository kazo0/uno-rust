//! `Microsoft.UI.Xaml.Controls.FlowLayoutState`: the per-context state of a `FlowLayout`: its
//! flow algorithm and the line-size / items-per-line estimation buffers (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/FlowLayoutState.cpp
//!   winui@14364e6c src/controls/dev/Repeater/FlowLayoutState.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/FlowLayoutState.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.FlowLayoutState

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_FLOWLAYOUTSTATE;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::SizeF;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::flow_layout_algorithm::FlowLayoutAlgorithm;
use crate::repeater::layout_context::LayoutContext;
use crate::repeater::virtualizing_layout_context::VirtualizingLayoutContext;

/// `FlowLayoutState::BufferSize`.
const BUFFER_SIZE: usize = 100;

/// The fields of `FlowLayoutState` (FlowLayoutState.h:28-34).
#[derive(Default)]
pub struct FlowLayoutStateData {
    flow_algorithm: FlowLayoutAlgorithm,
    line_size_estimation_buffer: RefCell<Vec<f64>>,
    items_per_line_estimation_buffer: RefCell<Vec<f64>>,
    total_line_size: Cell<f64>,
    total_lines_measured: Cell<i32>,
    total_items_per_line: Cell<f64>,
    special_element_desired_size: Cell<SizeF>,
}

impl FlowLayoutStateData {
    /// `FlowAlgorithm`.
    pub fn flow_algorithm(&self) -> &FlowLayoutAlgorithm {
        &self.flow_algorithm
    }

    /// `TotalLineSize`.
    pub fn total_line_size(&self) -> f64 {
        self.total_line_size.get()
    }

    /// `TotalLinesMeasured`.
    pub fn total_lines_measured(&self) -> i32 {
        self.total_lines_measured.get()
    }

    /// `TotalItemsPerLine`.
    pub fn total_items_per_line(&self) -> f64 {
        self.total_items_per_line.get()
    }

    /// `SpecialElementDesiredSize`: item 0's size, measured for the first estimate.
    pub fn special_element_desired_size(&self) -> SizeF {
        self.special_element_desired_size.get()
    }

    pub fn set_special_element_desired_size(&self, value: SizeF) {
        self.special_element_desired_size.set(value);
    }

    fn ensure_buffers(&self) {
        let mut line_sizes = self.line_size_estimation_buffer.borrow_mut();
        if line_sizes.is_empty() {
            line_sizes.resize(BUFFER_SIZE, 0.0);
            self.items_per_line_estimation_buffer
                .borrow_mut()
                .resize(BUFFER_SIZE, 0.0);
        }
    }

    /// `OnLineArranged(startIndex, countInLine, lineSize, context)` (FlowLayoutState.cpp:
    /// 32-55): records the line for estimation, except the last line once some estimate exists
    /// (it is likely shorter and would skew the averages).
    pub fn on_line_arranged(
        &self,
        start_index: i32,
        count_in_line: i32,
        line_size: f64,
        context: &Strong<DependencyObject>,
    ) {
        if self.total_lines_measured.get() == 0
            || start_index + count_in_line != VirtualizingLayoutContext::item_count(context)
        {
            self.ensure_buffers();
            let mut line_sizes = self.line_size_estimation_buffer.borrow_mut();
            let mut items_per_line = self.items_per_line_estimation_buffer.borrow_mut();
            let slot = start_index.rem_euclid(line_sizes.len() as i32) as usize;
            let already_measured = line_sizes[slot] != 0.0;
            if !already_measured {
                self.total_lines_measured
                    .set(self.total_lines_measured.get() + 1);
            }

            self.total_line_size
                .set(self.total_line_size.get() - line_sizes[slot] + line_size);
            line_sizes[slot] = line_size;

            self.total_items_per_line.set(
                self.total_items_per_line.get() - items_per_line[slot] + count_in_line as f64,
            );
            items_per_line[slot] = count_in_line as f64;
        }
    }
}

static FLOW_LAYOUT_STATE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLOWLAYOUTSTATE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_flow_layout_state),
    ..ClassVTable::EMPTY
};

fn create_flow_layout_state(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &FLOW_LAYOUT_STATE_VTABLE);
    object.set_class_data(Rc::new(FlowLayoutStateData::default()));
    object
}

/// Entry points for `Microsoft.UI.Xaml.Controls.FlowLayoutState`.
pub struct FlowLayoutState;

impl FlowLayoutState {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FLOW_LAYOUT_STATE_VTABLE
    }

    /// Creates an empty state.
    pub fn create() -> Strong<DependencyObject> {
        create_flow_layout_state(TypeIndex(TYPE_FLOWLAYOUTSTATE))
    }

    /// The Rust state of a `FlowLayoutState` object, `None` for any other object.
    pub fn data(state: &DependencyObject) -> Option<Rc<FlowLayoutStateData>> {
        state.class_data::<Rc<FlowLayoutStateData>, _>(Rc::clone)
    }

    /// The `FlowLayoutState` stored as `context`'s `LayoutState`, if any.
    pub fn from_context(context: &DependencyObject) -> Option<Rc<FlowLayoutStateData>> {
        match LayoutContext::layout_state(context) {
            Value::Object(state) => Self::data(&state),
            _ => None,
        }
    }

    /// `InitializeForContext(context, callbacks)` (FlowLayoutState.cpp:12-25).
    pub fn initialize_for_context(state: &Strong<DependencyObject>, context: &Strong<DependencyObject>) {
        if let Some(data) = Self::data(state) {
            data.flow_algorithm.initialize_for_context(context);
            data.ensure_buffers();
        }
        LayoutContext::set_layout_state(context, Value::Object(state.clone()));
    }

    /// `UninitializeForContext(context)` (FlowLayoutState.cpp:27-30).
    pub fn uninitialize_for_context(state: &DependencyObject, context: &Strong<DependencyObject>) {
        if let Some(data) = Self::data(state) {
            data.flow_algorithm.uninitialize_for_context(context);
        }
    }
}
