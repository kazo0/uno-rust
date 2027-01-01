//! `Microsoft.UI.Xaml.Controls.FontIcon`: an icon drawn from a glyph in a font (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/icon.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/FontIcon.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/FontIcon.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/FontIcon.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/FontIcon.Uno.cs
//! Implements: Microsoft.UI.Xaml.Controls.FontIcon
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_FontIcon.cs
//!
//! `CFontIcon::ApplyTemplate` (icon.cpp:749-799) creates a `TextBlock` child, stretches it
//! horizontally and centres it vertically with centred text, disables text scaling, copies the
//! icon's `Glyph` into `TextBlock.Text` and marks the block `AccessibilityView.Raw`.
//! `OnPropertyChanged` (icon.cpp:811-836) pushes `Glyph`, `FlowDirection` and
//! `MirroredWhenRightToLeft`; the font properties are pushed to the child as well (Uno
//! `FontIcon.Properties.cs`, where each property's change callback calls
//! `UpdateLinkedChildProperty`). `Foreground` is inherited by the child through the foreground
//! text-formatting family, so it is not pushed locally.
//!
//! `ApplyScaleTransformForFlowDirection` (icon.cpp:837-876) creates a `ScaleTransform` with
//! `RenderTransformOrigin = (0.5, 0.5)` the first time the icon is right-to-left with
//! `MirroredWhenRightToLeft` set, and sets `ScaleX` to -1 or 1 as the direction/mirroring
//! changes. `EnterImpl` (icon.cpp:675-685) runs it when the icon enters the live tree.
//!
//! `FontIcon.FontFamily` defaults to the theme's `SymbolThemeFontFamily` resource (falling back
//! to Uno's symbols font, `FeatureConfiguration.Font.SymbolsFont`, `SYMBOLS_FONT`);
//! `GetDefaultFontIconFontFamily` (xcpcore.cpp:1472-1477, Uno `FontIcon.Properties.cs:24-33`).

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FONTICON_FONTFAMILY, PROP_FONTICON_FONTSIZE, PROP_FONTICON_FONTSTYLE,
    PROP_FONTICON_FONTWEIGHT, PROP_FONTICON_GLYPH, PROP_FONTICON_ISTEXTSCALEFACTORENABLED,
    PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT,
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_STYLE, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_TEXTBLOCK_FONTFAMILY,
    PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FONTSTYLE, PROP_TEXTBLOCK_FONTWEIGHT,
    PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED, PROP_TEXTBLOCK_TEXT, PROP_TEXTBLOCK_TEXTALIGNMENT,
    PROP_UIELEMENT_RENDERTRANSFORM, PROP_UIELEMENT_RENDERTRANSFORMORIGIN, TYPE_FONTICON,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, StructValue, Value};
use uno_types::Point;

use crate::automation::automation_properties as ap;
use crate::font_family::FontFamily;
use crate::icons::icon_element::{
    ICON_ELEMENT_VTABLE, icon_element_child, icon_element_drain_class_data,
    icon_element_for_each_child, init_icon_element_data, is_right_to_left,
    render_scale_transform, resolution_theme, set_child_element, update_linked_child_property,
};
use crate::text_block::TextBlock;
use crate::transform::ScaleTransform;

/// `HorizontalAlignment.Stretch` / `VerticalAlignment.Center` / `TextAlignment.Center`.
const HORIZONTAL_ALIGNMENT_STRETCH: i64 = 3;
const VERTICAL_ALIGNMENT_CENTER: i64 = 1;
const TEXT_ALIGNMENT_CENTER: i64 = 0;
/// `UIAXcp::AccessibilityView_Raw` (`Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Raw`).
const ACCESSIBILITY_VIEW_RAW: i64 = 0;

pub(crate) static FONT_ICON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FONTICON),
    base: Some(&ICON_ELEMENT_VTABLE),
    create: Some(create_font_icon),
    default_value: Some(font_icon_default_value),
    drain_class_data: Some(icon_element_drain_class_data),
    for_each_child: Some(icon_element_for_each_child),
    on_property_changed: Some(font_icon_property_changed),
    on_apply_template: Some(font_icon_apply_template),
    on_enter_tree: Some(font_icon_enter_tree),
    ..ClassVTable::EMPTY
};

thread_local! {
    /// Cached fallback symbols `FontFamily` when the theme defines no `SymbolThemeFontFamily`.
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static SYMBOL_FONT_FALLBACK: ManuallyDrop<RefCell<Option<Strong<DependencyObject>>>> =
        const { ManuallyDrop::new(RefCell::new(None)) };
}

fn create_font_icon(type_index: TypeIndex) -> Strong<DependencyObject> {
    let icon = DependencyObject::with_type(type_index, &FONT_ICON_VTABLE);
    init_icon_element_data(&icon);
    icon
}

/// `GetDefaultFontIconFontFamily` (xcpcore.cpp:1472-1477): the theme's `SymbolThemeFontFamily`,
/// else Uno's symbols font.
pub(crate) fn default_symbol_font_family(element: &DependencyObject) -> Strong<DependencyObject> {
    if let Some(Value::Object(family)) = uno_styling::lookup(
        element,
        &uno_styling::ResourceKey::string("SymbolThemeFontFamily"),
        resolution_theme(element),
        false,
    ) {
        return family;
    }
    SYMBOL_FONT_FALLBACK.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(FontFamily::create(uno_text::SYMBOLS_FONT));
        }
        slot.clone().expect("fallback font family")
    })
}

fn font_icon_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_FONTICON_FONTFAMILY => Some(Value::Object(default_symbol_font_family(object))),
        // Uno `FontIcon.Properties.cs:99-107`: `Glyph` defaults to the empty string.
        PROP_FONTICON_GLYPH => Some(Value::Str(Rc::from(""))),
        _ => None,
    }
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    let _ = element.set_value(PropertyIndex(property), Value::Enum(value));
}

/// `CFontIcon::ApplyTemplate` (icon.cpp:749-799): build the internal `TextBlock` and link the
/// icon's glyph and font properties to it.
fn font_icon_apply_template(icon: &Strong<DependencyObject>) {
    if icon_element_child(icon).is_some() {
        return;
    }
    let text_block = TextBlock::create();
    // "Set the TextBlock's style to null so an implicit style doesn't affect it."
    let _ = text_block.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Null);
    set_enum(
        &text_block,
        PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
        HORIZONTAL_ALIGNMENT_STRETCH,
    );
    set_enum(
        &text_block,
        PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
        VERTICAL_ALIGNMENT_CENTER,
    );
    set_enum(&text_block, PROP_TEXTBLOCK_TEXTALIGNMENT, TEXT_ALIGNMENT_CENTER);
    let _ = text_block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED),
        Value::Bool(false),
    );
    for (parent, child) in [
        (PROP_FONTICON_GLYPH, PROP_TEXTBLOCK_TEXT),
        (PROP_FONTICON_FONTFAMILY, PROP_TEXTBLOCK_FONTFAMILY),
        (PROP_FONTICON_FONTSIZE, PROP_TEXTBLOCK_FONTSIZE),
        (PROP_FONTICON_FONTSTYLE, PROP_TEXTBLOCK_FONTSTYLE),
        (PROP_FONTICON_FONTWEIGHT, PROP_TEXTBLOCK_FONTWEIGHT),
    ] {
        let _ = text_block.set_value(PropertyIndex(child), icon.get_value(PropertyIndex(parent)));
    }
    let _ = ap::set_accessibility_view(&text_block, ACCESSIBILITY_VIEW_RAW);
    set_child_element(icon, text_block);
}

/// `CFontIcon::EnterImpl` (icon.cpp:675-685): apply the mirroring transform on live enter.
fn font_icon_enter_tree(icon: &Strong<DependencyObject>) {
    apply_scale_transform_for_flow_direction(icon);
}

fn font_icon_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = FONT_ICON_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    match change.property.0 {
        PROP_FONTICON_GLYPH => {
            update_linked_child_property(object, PROP_FONTICON_GLYPH, PROP_TEXTBLOCK_TEXT);
        }
        PROP_FONTICON_FONTFAMILY => {
            update_linked_child_property(
                object,
                PROP_FONTICON_FONTFAMILY,
                PROP_TEXTBLOCK_FONTFAMILY,
            );
        }
        PROP_FONTICON_FONTSIZE => {
            update_linked_child_property(object, PROP_FONTICON_FONTSIZE, PROP_TEXTBLOCK_FONTSIZE);
        }
        PROP_FONTICON_FONTSTYLE => {
            update_linked_child_property(
                object,
                PROP_FONTICON_FONTSTYLE,
                PROP_TEXTBLOCK_FONTSTYLE,
            );
        }
        PROP_FONTICON_FONTWEIGHT => {
            update_linked_child_property(
                object,
                PROP_FONTICON_FONTWEIGHT,
                PROP_TEXTBLOCK_FONTWEIGHT,
            );
        }
        PROP_FRAMEWORKELEMENT_FLOWDIRECTION | PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT => {
            apply_scale_transform_for_flow_direction(object);
        }
        // The icon's own `IsTextScaleFactorEnabled` is read by its text formatting; the
        // internal TextBlock keeps text scaling off (icon.cpp:780-781), so nothing is linked.
        PROP_FONTICON_ISTEXTSCALEFACTORENABLED => {}
        _ => {}
    }
}

/// `CFontIcon::ApplyScaleTransformForFlowDirection` (icon.cpp:837-876).
fn apply_scale_transform_for_flow_direction(icon: &DependencyObject) {
    let mirrored = matches!(
        icon.get_value(PropertyIndex(PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT)),
        Value::Bool(true)
    );
    let rtl = is_right_to_left(icon);
    let transform = match render_scale_transform(icon) {
        Some(transform) => Some(transform),
        None if rtl && mirrored => {
            let transform = ScaleTransform::create();
            let _ = icon.set_value(
                PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
                Value::Struct(StructValue::Point(Point { x: 0.5, y: 0.5 })),
            );
            let _ = icon.set_value(
                PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
                Value::Object(transform.clone()),
            );
            Some(transform)
        }
        None => None,
    };
    if let Some(transform) = transform {
        let _ = ScaleTransform::set_scale_x(&transform, if rtl && mirrored { -1.0 } else { 1.0 });
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.FontIcon`.
pub struct FontIcon;

impl FontIcon {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FONT_ICON_VTABLE
    }

    /// Creates an empty `FontIcon`.
    pub fn create() -> Strong<DependencyObject> {
        create_font_icon(TypeIndex(TYPE_FONTICON))
    }
}
