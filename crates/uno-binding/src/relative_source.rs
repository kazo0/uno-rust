//! `Microsoft.UI.Xaml.Data.RelativeSource` (BIND-01): the `Mode` holder a `Binding` uses to
//! bind to its own target (`Self`) or the target's templated parent (`TemplatedParent`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/RelativeSource.g.cpp
//! Implements: Microsoft.UI.Xaml.Data.RelativeSource
//!
//! WinUI's `RelativeSource` is a generated DXaml class with one `Mode` property; the binding
//! expression reads the mode in `AttachToEffectiveSource` (`BindingExpression_Partial.cpp`).
//! `TemplatedParent` resolves through the namescope root's templated-parent map
//! (`uno_props::namescope::templated_parent`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_RELATIVESOURCE_MODE, TYPE_DEPENDENCYOBJECT, TYPE_RELATIVESOURCE};
use uno_props::{ClassVTable, DependencyObject, Value};

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static RELATIVE_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RELATIVESOURCE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_relative_source),
    ..ClassVTable::EMPTY
};

fn create_relative_source(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &RELATIVE_SOURCE_VTABLE)
}

/// `Microsoft.UI.Xaml.Data.RelativeSourceMode` (API-model values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelativeSourceMode {
    None = 0,
    TemplatedParent = 1,
    Self_ = 2,
}

impl RelativeSourceMode {
    /// Maps the stored enum value; unknown values read as `None`.
    pub fn from_i64(value: i64) -> Self {
        match value {
            1 => RelativeSourceMode::TemplatedParent,
            2 => RelativeSourceMode::Self_,
            _ => RelativeSourceMode::None,
        }
    }
}

/// Entry points for `RelativeSource`; instances are `Strong<DependencyObject>`.
pub struct RelativeSource;

impl RelativeSource {
    /// The class vtable.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RELATIVE_SOURCE_VTABLE
    }

    /// Creates a `RelativeSource` with `mode`.
    pub fn create(mode: RelativeSourceMode) -> Strong<DependencyObject> {
        let object = create_relative_source(TypeIndex(TYPE_RELATIVESOURCE));
        // The generated property accepts every RelativeSourceMode value.
        let _ = object.set_value(PropertyIndex(PROP_RELATIVESOURCE_MODE), Value::Enum(mode as i64));
        object
    }

    /// `RelativeSource.Mode`.
    pub fn mode(object: &DependencyObject) -> RelativeSourceMode {
        match object.get_value(PropertyIndex(PROP_RELATIVESOURCE_MODE)) {
            Value::Enum(value) => RelativeSourceMode::from_i64(value),
            _ => RelativeSourceMode::None,
        }
    }
}
