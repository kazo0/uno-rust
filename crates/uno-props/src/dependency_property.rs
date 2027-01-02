//! `DependencyProperty`: metadata, defaults and host-defined custom dependency properties.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp
//!   winui@14364e6c src/dxaml/xcp/components/metadata/MetadataAPI.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyMetadata_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DependencyObject.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyProperty.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/PropertyMetadata.cs
//! Implements: Microsoft.UI.Xaml.DependencyProperty
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.TypeDefaultValue.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DefaultValueProvider.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs
//!
//! Generated properties are addressed by their `PropertyIndex` straight from the const tables
//! (`uno_meta`). Host-defined ("custom") dependency properties register through
//! [`DependencyProperty::register`]: `uno_meta::dynamic_metadata` allocates an ID above
//! `DYNAMIC_BASE` (ABI-03) and the property's [`PropertyMetadata`] — default value, optional
//! `CreateDefaultValueCallback` and optional changed callback — lives in a thread-local side
//! table keyed by that index, mirroring WinUI's `CCustomDependencyProperty` metadata.

use std::cell::RefCell;
use std::fmt;
use std::mem::ManuallyDrop;

use uno_meta::dynamic_metadata::{DYNAMIC_BASE, MetaError, register_property};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_by_name};

use crate::dependency_object::DependencyObject;
use crate::value::Value;

/// WinUI `ICreateDefaultValueCallback::Invoke`: takes no arguments and returns the default
/// value for one instance. Called on every default resolution, never cached.
pub type CreateDefaultFn = fn() -> Value;

/// A property's changed callback (`PropertyMetadata.PropertyChangedCallback`). Rust callbacks
/// are plain function pointers; the C ABI wraps an `extern "C"` callback in plan 02-14.
pub type ChangedFn = fn(&DependencyObject, &PropertyChange);

/// `Microsoft.UI.Xaml.PropertyMetadata`: default value, create-default callback and changed
/// callback (`PropertyMetadata_Partial.cpp` create overloads).
#[derive(Clone)]
pub struct PropertyMetadata {
    /// Static default value, returned by every instance that has no local value.
    pub default: Value,
    /// `CreateDefaultValueCallback` (`PropertyMetadata_Partial.cpp:136-173`): when present it
    /// is invoked on every default resolution instead of `default`.
    pub create_default: Option<CreateDefaultFn>,
    /// `PropertyChangedCallback`.
    pub changed: Option<ChangedFn>,
}

impl Default for PropertyMetadata {
    fn default() -> Self {
        Self {
            default: Value::Null,
            create_default: None,
            changed: None,
        }
    }
}

/// The old and new effective values passed to property-changed callbacks.
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyChange {
    pub property: PropertyIndex,
    pub old_value: Value,
    pub new_value: Value,
}

/// Why a property operation was refused. A refused operation leaves the store unchanged and
/// fires nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyError {
    /// The value's kind (or struct/object type) does not match the property's declared kind.
    TypeMismatch,
    /// The property is read-only (`PROP_FLAG_READ_ONLY`).
    ReadOnly,
    /// The property is not declared on the object's type chain and is not an attached property.
    NotOnType,
    /// No property exists with that index.
    UnknownProperty,
    /// A custom property with the same name is already registered on the owner or a base.
    Duplicate,
    /// The dynamic ID range above `DYNAMIC_BASE` is exhausted.
    Exhausted,
    /// The base-value source cannot be set or cleared directly (`Default`, `Inherited`).
    InvalidSource,
    /// The element is already the child of another element (WinUI
    /// `AG_E_MANAGED_ELEMENT_ASSOCIATED`).
    AlreadyParented,
    /// The element is the host itself or one of its ancestors.
    Cycle,
    /// The value's range is invalid for this property (WinUI `ValidateFloatValue`,
    /// `E_INVALIDARG`): e.g. NaN or a negative Min/Max width/height.
    InvalidValue,
}

impl fmt::Display for PropertyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            PropertyError::TypeMismatch => "value kind does not match the property kind",
            PropertyError::ReadOnly => "property is read-only",
            PropertyError::NotOnType => "property is not declared on this type",
            PropertyError::UnknownProperty => "unknown property",
            PropertyError::Duplicate => "a property with this name already exists",
            PropertyError::Exhausted => "dynamic property ID range exhausted",
            PropertyError::InvalidSource => "base value source cannot be set directly",
            PropertyError::AlreadyParented => "element is already the child of another element",
            PropertyError::Cycle => "element is the host or one of its ancestors",
            PropertyError::InvalidValue => "value is not valid for this property",
        };
        f.write_str(text)
    }
}

impl std::error::Error for PropertyError {}

thread_local! {
    /// Metadata of runtime-registered custom properties, keyed by their dynamic
    /// `PropertyIndex` (WinUI keeps the same data on `CCustomDependencyProperty`).
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static METADATA: ManuallyDrop<RefCell<Vec<(PropertyIndex, PropertyMetadata)>>> =
        const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// Runs `f` with the metadata of a custom property, releasing the borrow before returning.
pub(crate) fn with_metadata<R>(
    index: PropertyIndex,
    f: impl FnOnce(&PropertyMetadata) -> R,
) -> Option<R> {
    METADATA.with(|m| {
        m.borrow()
            .iter()
            .find(|(candidate, _)| *candidate == index)
            .map(|(_, metadata)| f(metadata))
    })
}

/// Static entry points mirroring `Microsoft.UI.Xaml.DependencyProperty`.
pub struct DependencyProperty;

impl DependencyProperty {
    /// Registers a host-defined dependency property of `value_kind` on `owner` and returns its
    /// index (at or above [`DYNAMIC_BASE`]). `value_type` is 0 (any value of the kind); use
    /// [`DependencyProperty::register_with_type`] to pin a struct or enum type.
    pub fn register(
        owner: TypeIndex,
        name: &str,
        value_kind: i32,
        metadata: PropertyMetadata,
        flags: u32,
    ) -> Result<PropertyIndex, PropertyError> {
        Self::register_with_type(owner, name, value_kind, 0, metadata, flags)
    }

    /// Registers a host-defined dependency property whose struct/enum values are checked
    /// against `value_type` (an API-model struct or enum type id).
    pub fn register_with_type(
        owner: TypeIndex,
        name: &str,
        value_kind: i32,
        value_type: u32,
        metadata: PropertyMetadata,
        flags: u32,
    ) -> Result<PropertyIndex, PropertyError> {
        let index = register_property(owner, name, value_kind, value_type, flags).map_err(|e| {
            match e {
                MetaError::DuplicateName => PropertyError::Duplicate,
                MetaError::UnknownType => PropertyError::NotOnType,
                MetaError::Exhausted => PropertyError::Exhausted,
            }
        })?;
        METADATA.with(|m| m.borrow_mut().push((index, metadata)));
        Ok(index)
    }

    /// The registered metadata of a custom property, or `None` for a generated property.
    pub fn get_metadata(index: PropertyIndex) -> Option<PropertyMetadata> {
        with_metadata(index, |metadata| metadata.clone())
    }

    /// Resolves a property declared on `owner` or one of its bases by name.
    pub fn find(owner: TypeIndex, name: &str) -> Option<PropertyIndex> {
        property_by_name(owner, name)
    }

    /// The first ID of the runtime-registered property range.
    pub const DYNAMIC_BASE: u32 = DYNAMIC_BASE;
}
