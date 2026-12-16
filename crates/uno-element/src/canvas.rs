//! `Microsoft.UI.Xaml.Controls.Canvas`: a Panel that positions children by attached
//! `Left`/`Top`/`ZIndex` properties (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/canvas.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Canvas/Canvas.cs
//! Implements: Microsoft.UI.Xaml.Controls.Canvas
//!
//! Phase 2 lands the object-model slice: the class vtable chained to Panel (so it inherits the
//! `Children` collection and its parent/cycle rules) and activation by name. The attached
//! `Left`/`Top`/`ZIndex` properties are already in the generated property tables; arrange and
//! rendering are Phase 3.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_CANVAS;
use uno_props::{ClassVTable, DependencyObject};

use crate::panel::{
    PANEL_VTABLE, create_panel_object, drain_panel_class_data, panel_default_value,
    panel_for_each_child,
};

pub(crate) static CANVAS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CANVAS),
    base: Some(&PANEL_VTABLE),
    create: Some(create_canvas),
    validate_set: None,
    on_property_changed: None,
    // Canvas inherits Panel's `Children` default and class-data release explicitly.
    default_value: Some(panel_default_value),
    drain_class_data: Some(drain_panel_class_data),
    for_each_child: Some(panel_for_each_child),
};

fn create_canvas(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_panel_object(type_index, &CANVAS_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Canvas`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Canvas;

impl Canvas {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CANVAS_VTABLE
    }

    /// Creates an empty Canvas.
    pub fn create() -> Strong<DependencyObject> {
        create_canvas(TypeIndex(TYPE_CANVAS))
    }
}
