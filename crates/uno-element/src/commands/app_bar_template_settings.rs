//! `Microsoft.UI.Xaml.Controls.Primitives.AppBarTemplateSettings` and
//! `CommandBarTemplateSettings`: the values `AppBar` and `CommandBar` compute for their
//! templates' open/close animations and overflow layout (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/AppBarTemplateSettings.g.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/CommandBarTemplateSettings.g.cpp
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.AppBarTemplateSettings, Microsoft.UI.Xaml.Controls.Primitives.CommandBarTemplateSettings
//!
//! Every member is read-only to app code; the owner writes through the internal setter so the
//! template's `{Binding TemplateSettings.X, RelativeSource={RelativeSource TemplatedParent}}`
//! (and `CommandBarTemplateSettings.X`) follow (the `tool_tip_template_settings.rs` shape).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_APPBARTEMPLATESETTINGS_CLIPRECT, PROP_APPBARTEMPLATESETTINGS_COMPACTVERTICALDELTA,
    PROP_APPBARTEMPLATESETTINGS_HIDDENVERTICALDELTA, PROP_APPBARTEMPLATESETTINGS_MINIMALVERTICALDELTA,
    PROP_APPBARTEMPLATESETTINGS_NEGATIVECOMPACTVERTICALDELTA, PROP_APPBARTEMPLATESETTINGS_NEGATIVEHIDDENVERTICALDELTA,
    PROP_APPBARTEMPLATESETTINGS_NEGATIVEMINIMALVERTICALDELTA, PROP_COMMANDBARTEMPLATESETTINGS_CONTENTHEIGHT,
    PROP_COMMANDBARTEMPLATESETTINGS_EFFECTIVEOVERFLOWBUTTONVISIBILITY,
    PROP_COMMANDBARTEMPLATESETTINGS_NEGATIVEOVERFLOWCONTENTHEIGHT,
    PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTCLIPRECT,
    PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTCOMPACTYTRANSLATION,
    PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTHEIGHT,
    PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTHIDDENYTRANSLATION,
    PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTHORIZONTALOFFSET,
    PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMAXHEIGHT, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMAXWIDTH,
    PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMINIMALYTRANSLATION,
    PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMINWIDTH, TYPE_APPBARTEMPLATESETTINGS,
    TYPE_COMMANDBARTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_types::Rect;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

static APP_BAR_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBARTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

static COMMAND_BAR_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMMANDBARTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn f64_value(settings: &DependencyObject, property: u32) -> f64 {
    match settings.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn set_internal(settings: &DependencyObject, property: u32, value: Value) {
    // The owner's internal write of a read-only member; values come from the owner's layout.
    let _ = settings.set_value_internal(PropertyIndex(property), value);
}

/// Entry points for `AppBarTemplateSettings`.
pub struct AppBarTemplateSettings;

impl AppBarTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &APP_BAR_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object (created by the owning AppBar, `PrepareState`).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&APP_BAR_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `CompactVerticalDelta`.
    pub fn compact_vertical_delta(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_APPBARTEMPLATESETTINGS_COMPACTVERTICALDELTA)
    }

    /// `MinimalVerticalDelta`.
    pub fn minimal_vertical_delta(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_APPBARTEMPLATESETTINGS_MINIMALVERTICALDELTA)
    }

    /// `HiddenVerticalDelta`.
    pub fn hidden_vertical_delta(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_APPBARTEMPLATESETTINGS_HIDDENVERTICALDELTA)
    }

    /// The `AppBar::UpdateTemplateSettings` writes (AppBar_Partial.cpp:1257-1298).
    pub(crate) fn update(settings: &DependencyObject, width: f64, content_height: f64, compact: f64, minimal: f64) {
        set_internal(
            settings,
            PROP_APPBARTEMPLATESETTINGS_CLIPRECT,
            Value::Struct(StructValue::Rect(Rect { x: 0.0, y: 0.0, width, height: content_height })),
        );
        let compact_delta = compact - content_height;
        set_internal(settings, PROP_APPBARTEMPLATESETTINGS_COMPACTVERTICALDELTA, Value::F64(compact_delta));
        set_internal(settings, PROP_APPBARTEMPLATESETTINGS_NEGATIVECOMPACTVERTICALDELTA, Value::F64(-compact_delta));
        let minimal_delta = minimal - content_height;
        set_internal(settings, PROP_APPBARTEMPLATESETTINGS_MINIMALVERTICALDELTA, Value::F64(minimal_delta));
        set_internal(settings, PROP_APPBARTEMPLATESETTINGS_NEGATIVEMINIMALVERTICALDELTA, Value::F64(-minimal_delta));
        set_internal(settings, PROP_APPBARTEMPLATESETTINGS_HIDDENVERTICALDELTA, Value::F64(-content_height));
        set_internal(settings, PROP_APPBARTEMPLATESETTINGS_NEGATIVEHIDDENVERTICALDELTA, Value::F64(content_height));
    }
}

/// Entry points for `CommandBarTemplateSettings`.
pub struct CommandBarTemplateSettings;

impl CommandBarTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COMMAND_BAR_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object (created by the owning CommandBar, `PrepareState`).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&COMMAND_BAR_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `EffectiveOverflowButtonVisibility` (`Visibility`: 0 `Visible`, 1 `Collapsed`).
    pub fn effective_overflow_button_visibility(settings: &DependencyObject) -> i64 {
        match settings.get_value(PropertyIndex(PROP_COMMANDBARTEMPLATESETTINGS_EFFECTIVEOVERFLOWBUTTONVISIBILITY)) {
            Value::Enum(visibility) => visibility,
            _ => 0,
        }
    }

    pub(crate) fn set_effective_overflow_button_visibility(settings: &DependencyObject, visible: bool) {
        set_internal(
            settings,
            PROP_COMMANDBARTEMPLATESETTINGS_EFFECTIVEOVERFLOWBUTTONVISIBILITY,
            Value::Enum(if visible { 0 } else { 1 }),
        );
    }

    /// `ContentHeight`.
    pub fn content_height(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_CONTENTHEIGHT)
    }

    pub(crate) fn set_content_height(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_CONTENTHEIGHT, Value::F64(value));
    }

    /// `OverflowContentMinWidth`.
    pub fn overflow_content_min_width(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMINWIDTH)
    }

    pub(crate) fn set_overflow_content_min_width(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMINWIDTH, Value::F64(value));
    }

    /// `OverflowContentMaxWidth`.
    pub fn overflow_content_max_width(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMAXWIDTH)
    }

    pub(crate) fn set_overflow_content_max_width(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMAXWIDTH, Value::F64(value));
    }

    /// `OverflowContentMaxHeight`.
    pub fn overflow_content_max_height(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMAXHEIGHT)
    }

    pub(crate) fn set_overflow_content_max_height(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMAXHEIGHT, Value::F64(value));
    }

    /// `OverflowContentClipRect`.
    pub fn overflow_content_clip_rect(settings: &DependencyObject) -> Rect {
        match settings.get_value(PropertyIndex(PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTCLIPRECT)) {
            Value::Struct(StructValue::Rect(rect)) => rect,
            _ => Rect::default(),
        }
    }

    pub(crate) fn set_overflow_content_clip_rect(settings: &DependencyObject, value: Rect) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTCLIPRECT, Value::Struct(StructValue::Rect(value)));
    }

    /// `OverflowContentCompactYTranslation`.
    pub fn overflow_content_compact_y_translation(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTCOMPACTYTRANSLATION)
    }

    pub(crate) fn set_overflow_content_compact_y_translation(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTCOMPACTYTRANSLATION, Value::F64(value));
    }

    /// `OverflowContentMinimalYTranslation`.
    pub fn overflow_content_minimal_y_translation(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMINIMALYTRANSLATION)
    }

    pub(crate) fn set_overflow_content_minimal_y_translation(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTMINIMALYTRANSLATION, Value::F64(value));
    }

    /// `OverflowContentHiddenYTranslation`.
    pub fn overflow_content_hidden_y_translation(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTHIDDENYTRANSLATION)
    }

    pub(crate) fn set_overflow_content_hidden_y_translation(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTHIDDENYTRANSLATION, Value::F64(value));
    }

    /// `OverflowContentHeight`.
    pub fn overflow_content_height(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTHEIGHT)
    }

    pub(crate) fn set_overflow_content_height(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTHEIGHT, Value::F64(value));
    }

    /// `NegativeOverflowContentHeight`.
    pub fn negative_overflow_content_height(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_NEGATIVEOVERFLOWCONTENTHEIGHT)
    }

    pub(crate) fn set_negative_overflow_content_height(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_NEGATIVEOVERFLOWCONTENTHEIGHT, Value::F64(value));
    }

    /// `OverflowContentHorizontalOffset`.
    pub fn overflow_content_horizontal_offset(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTHORIZONTALOFFSET)
    }

    pub(crate) fn set_overflow_content_horizontal_offset(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_COMMANDBARTEMPLATESETTINGS_OVERFLOWCONTENTHORIZONTALOFFSET, Value::F64(value));
    }
}
