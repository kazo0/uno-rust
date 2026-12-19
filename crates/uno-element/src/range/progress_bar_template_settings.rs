//! `Microsoft.UI.Xaml.Controls.ProgressBarTemplateSettings`: the read-only values `ProgressBar`
//! computes for its template's indeterminate animations and clip (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ProgressBar/ProgressBarTemplateSettings.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ProgressBar/ProgressBarTemplateSettings.cs
//! Implements: Microsoft.UI.Xaml.Controls.ProgressBarTemplateSettings
//!
//! The IDL block (ProgressBar.idl:7-22) declares every member `{ get; }`: app code gets
//! `PropertyError::ReadOnly`, and `ProgressBar` writes them through `set_value_internal` so the
//! template's `{Binding TemplateSettings.X, RelativeSource={RelativeSource TemplatedParent}}`
//! keyframes follow (the `tool_tip_template_settings.rs` mechanism). The type has no public
//! constructor, so it is not registered for activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_PROGRESSBARTEMPLATESETTINGS_CLIPRECT, PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINER2ANIMATIONENDPOSITION,
    PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINER2ANIMATIONSTARTPOSITION,
    PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINERANIMATIONENDPOSITION,
    PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINERANIMATIONMIDPOSITION,
    PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINERANIMATIONSTARTPOSITION,
    PROP_PROGRESSBARTEMPLATESETTINGS_ELLIPSEANIMATIONENDPOSITION,
    PROP_PROGRESSBARTEMPLATESETTINGS_ELLIPSEANIMATIONWELLPOSITION, PROP_PROGRESSBARTEMPLATESETTINGS_ELLIPSEDIAMETER,
    PROP_PROGRESSBARTEMPLATESETTINGS_ELLIPSEOFFSET, PROP_PROGRESSBARTEMPLATESETTINGS_INDICATORLENGTHDELTA,
    TYPE_PROGRESSBARTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

static PROGRESS_BAR_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PROGRESSBARTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// The `Double` members' properties, read with [`ProgressBarTemplateSettings::get`].
pub const CONTAINER_ANIMATION_START_POSITION: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINERANIMATIONSTARTPOSITION;
pub const CONTAINER_ANIMATION_END_POSITION: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINERANIMATIONENDPOSITION;
pub const CONTAINER2_ANIMATION_START_POSITION: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINER2ANIMATIONSTARTPOSITION;
pub const CONTAINER2_ANIMATION_END_POSITION: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINER2ANIMATIONENDPOSITION;
pub const CONTAINER_ANIMATION_MID_POSITION: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINERANIMATIONMIDPOSITION;
pub const INDICATOR_LENGTH_DELTA: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_INDICATORLENGTHDELTA;
pub const ELLIPSE_ANIMATION_END_POSITION: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_ELLIPSEANIMATIONENDPOSITION;
pub const ELLIPSE_ANIMATION_WELL_POSITION: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_ELLIPSEANIMATIONWELLPOSITION;
pub const ELLIPSE_DIAMETER: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_ELLIPSEDIAMETER;
pub const ELLIPSE_OFFSET: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_ELLIPSEOFFSET;

/// Entry points for `ProgressBarTemplateSettings`; instances are `Strong<DependencyObject>`.
pub struct ProgressBarTemplateSettings;

impl ProgressBarTemplateSettings {
    /// The class vtable.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PROGRESS_BAR_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object with every value at its default (created by the owning ProgressBar).
    pub(crate) fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&PROGRESS_BAR_TEMPLATE_SETTINGS_VTABLE)
    }

    /// One of the `Double` members (`CONTAINER_ANIMATION_START_POSITION`, ...).
    pub fn get(settings: &DependencyObject, property: u32) -> f64 {
        match settings.get_value(PropertyIndex(property)) {
            Value::F64(value) => value,
            _ => 0.0,
        }
    }

    /// `ClipRect`: the `RectangleGeometry` clipping the indicators to the padded track.
    pub fn clip_rect(settings: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match settings.get_value(PropertyIndex(PROP_PROGRESSBARTEMPLATESETTINGS_CLIPRECT)) {
            Value::Object(geometry) => Some(geometry),
            _ => None,
        }
    }

    /// The owning ProgressBar's write of a member (read-only for app code).
    pub(crate) fn set(settings: &DependencyObject, property: u32, value: Value) {
        // Owner-computed finite doubles or a geometry: the internal write cannot fail validation.
        let _ = settings.set_value_internal(PropertyIndex(property), value);
    }

    /// `ClipRect`'s property, for [`ProgressBarTemplateSettings::set`].
    pub(crate) const CLIP_RECT: u32 = PROP_PROGRESSBARTEMPLATESETTINGS_CLIPRECT;
}
