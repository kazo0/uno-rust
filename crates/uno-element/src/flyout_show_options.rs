//! `Microsoft.UI.Xaml.Controls.Primitives.FlyoutShowOptions`: the options passed to
//! `FlyoutBase.ShowAt(target, options)` (TREE-08).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlyoutShowOptions_partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutShowOptions.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.FlyoutShowOptions
//!
//! `Position` and `ExclusionRect` are nullable in WinUI (`IReference<Point>` /
//! `IReference<Rect>`); in the model they are struct properties, so the port distinguishes
//! "not set" from a zero value by the local value's presence (`LocalValue::Unset`). The
//! finite-value validation of `Position` and `ExclusionRect` runs at the entry point,
//! `FlyoutBase::ShowAtWithOptions` (T-05-45).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FLYOUTSHOWOPTIONS_EXCLUSIONRECT, PROP_FLYOUTSHOWOPTIONS_PLACEMENT,
    PROP_FLYOUTSHOWOPTIONS_POSITION, PROP_FLYOUTSHOWOPTIONS_SHOWMODE, TYPE_FLYOUTSHOWOPTIONS,
};
use uno_props::{ClassVTable, DependencyObject, LocalValue, PropertyError, StructValue, Value};
use uno_types::{Point, PointF, Rect, RectF};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::flyout_base_placement::PLACEMENT_AUTO;

pub(crate) static FLYOUT_SHOW_OPTIONS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLYOUTSHOWOPTIONS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_flyout_show_options),
    ..ClassVTable::EMPTY
};

/// `FlyoutShowOptions::FlyoutShowOptions` (FlyoutShowOptions_partial.cpp:16): `Placement` starts
/// as `Auto`, which leaves it to the flyout. The default of its type is `Top`.
fn create_flyout_show_options(type_index: TypeIndex) -> Strong<DependencyObject> {
    let options = DependencyObject::with_type(type_index, &FLYOUT_SHOW_OPTIONS_VTABLE);
    let _ = options.set_value(PropertyIndex(PROP_FLYOUTSHOWOPTIONS_PLACEMENT), Value::Enum(PLACEMENT_AUTO));
    options
}

fn has_local_value(options: &DependencyObject, property: u32) -> bool {
    matches!(
        options.read_local_value(PropertyIndex(property)),
        LocalValue::Value(_) | LocalValue::TemplateBound
    )
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.FlyoutShowOptions`.
pub struct FlyoutShowOptions;

impl FlyoutShowOptions {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FLYOUT_SHOW_OPTIONS_VTABLE
    }

    /// Creates options with every property unset (`Placement` and `ShowMode` `Auto`).
    pub fn create() -> Strong<DependencyObject> {
        create_flyout_show_options(TypeIndex(TYPE_FLYOUTSHOWOPTIONS))
    }

    /// `FlyoutShowOptions.Position`, or `None` when not set.
    pub fn position(options: &DependencyObject) -> Option<PointF> {
        if !has_local_value(options, PROP_FLYOUTSHOWOPTIONS_POSITION) {
            return None;
        }
        match options.get_value(PropertyIndex(PROP_FLYOUTSHOWOPTIONS_POSITION)) {
            Value::Struct(StructValue::Point(point)) => Some(PointF {
                x: point.x as f32,
                y: point.y as f32,
            }),
            _ => None,
        }
    }

    /// Sets `FlyoutShowOptions.Position` (`None` clears it).
    pub fn set_position(
        options: &DependencyObject,
        position: Option<PointF>,
    ) -> Result<(), PropertyError> {
        match position {
            Some(position) => options.set_value(
                PropertyIndex(PROP_FLYOUTSHOWOPTIONS_POSITION),
                Value::Struct(StructValue::Point(Point {
                    x: f64::from(position.x),
                    y: f64::from(position.y),
                })),
            ),
            None => options.clear_value(PropertyIndex(PROP_FLYOUTSHOWOPTIONS_POSITION)),
        }
    }

    /// `FlyoutShowOptions.ExclusionRect`, or `None` when not set.
    pub fn exclusion_rect(options: &DependencyObject) -> Option<RectF> {
        if !has_local_value(options, PROP_FLYOUTSHOWOPTIONS_EXCLUSIONRECT) {
            return None;
        }
        match options.get_value(PropertyIndex(PROP_FLYOUTSHOWOPTIONS_EXCLUSIONRECT)) {
            Value::Struct(StructValue::Rect(rect)) => Some(RectF {
                x: rect.x as f32,
                y: rect.y as f32,
                width: rect.width as f32,
                height: rect.height as f32,
            }),
            _ => None,
        }
    }

    /// Sets `FlyoutShowOptions.ExclusionRect` (`None` clears it).
    pub fn set_exclusion_rect(
        options: &DependencyObject,
        rect: Option<RectF>,
    ) -> Result<(), PropertyError> {
        match rect {
            Some(rect) => options.set_value(
                PropertyIndex(PROP_FLYOUTSHOWOPTIONS_EXCLUSIONRECT),
                Value::Struct(StructValue::Rect(Rect {
                    x: f64::from(rect.x),
                    y: f64::from(rect.y),
                    width: f64::from(rect.width),
                    height: f64::from(rect.height),
                })),
            ),
            None => options.clear_value(PropertyIndex(PROP_FLYOUTSHOWOPTIONS_EXCLUSIONRECT)),
        }
    }

    /// `FlyoutShowOptions.Placement` (`FlyoutPlacementMode`, default `Auto` = 13).
    pub fn placement(options: &DependencyObject) -> i64 {
        match options.get_value(PropertyIndex(PROP_FLYOUTSHOWOPTIONS_PLACEMENT)) {
            Value::Enum(value) => value,
            _ => PLACEMENT_AUTO,
        }
    }

    /// Sets `FlyoutShowOptions.Placement`.
    pub fn set_placement(options: &DependencyObject, placement: i64) -> Result<(), PropertyError> {
        options.set_value(
            PropertyIndex(PROP_FLYOUTSHOWOPTIONS_PLACEMENT),
            Value::Enum(placement),
        )
    }

    /// `FlyoutShowOptions.ShowMode` (`FlyoutShowMode`, default `Auto` = 0).
    pub fn show_mode(options: &DependencyObject) -> i64 {
        match options.get_value(PropertyIndex(PROP_FLYOUTSHOWOPTIONS_SHOWMODE)) {
            Value::Enum(value) => value,
            _ => 0,
        }
    }

    /// Sets `FlyoutShowOptions.ShowMode`.
    pub fn set_show_mode(options: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
        options.set_value(
            PropertyIndex(PROP_FLYOUTSHOWOPTIONS_SHOWMODE),
            Value::Enum(mode),
        )
    }
}
