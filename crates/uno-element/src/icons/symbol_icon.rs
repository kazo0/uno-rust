//! `Microsoft.UI.Xaml.Controls.SymbolIcon`: an icon drawn from a `Symbol` enum glyph (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/icon.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SymbolIcon_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/SymbolIcon.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/SymbolIcon.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/SymbolIcon.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/SymbolIcon.Uno.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/SymbolIcon.h.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/SymbolIcon.partial.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.SymbolIcon
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_SymbolIcon.cs
//!
//! `CSymbolIcon::ApplyTemplate` (icon.cpp:310-382) builds a `TextBlock` child with stretched
//! horizontal alignment, centred vertical alignment and text, font size 20, normal style and
//! weight, text scaling off, the symbols font family, the glyph text and
//! `AccessibilityView.Raw`. `UpdateChildTextBlockText` (icon.cpp:412-445) maps the `Symbol`
//! enum value through `ConvertSymbolValueToGlyph` (icon.cpp:447-655) to its Unicode code point;
//! `OnPropertyChanged` (icon.cpp:384-403) re-runs it when `Symbol` changes. Foreground is
//! inherited by the child TextBlock through the foreground text-formatting family.
//!
//! The internal `SetFontSize` (Uno `SymbolIcon.partial.mux.cs:31`, WinUI
//! `SymbolIcon_Partial.cpp:35-38`, `CSymbolIcon::SetFontSize` icon.cpp:656-661) is
//! [`SymbolIcon::set_font_size`]: AutoSuggestBox sets 0 so the child TextBlock inherits the
//! query button's FontSize (icon.cpp:346-353).

use std::cell::RefCell;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_STYLE,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_SYMBOLICON_SYMBOL, PROP_TEXTBLOCK_FONTFAMILY,
    PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FONTSTYLE, PROP_TEXTBLOCK_FONTWEIGHT,
    PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED, PROP_TEXTBLOCK_TEXT, PROP_TEXTBLOCK_TEXTALIGNMENT,
    TYPE_SYMBOLICON,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, StructValue, Value};
use uno_types::FontWeight;

use crate::automation::automation_properties as ap;
use crate::icons::font_icon::default_symbol_font_family;
use crate::icons::icon_element::{
    ICON_ELEMENT_VTABLE, icon_element_child, icon_element_drain_class_data,
    icon_element_for_each_child, init_icon_element_data, set_child_element,
};
use crate::text_block::TextBlock;

/// `HorizontalAlignment.Stretch` / `VerticalAlignment.Center` / `TextAlignment.Center`.
const HORIZONTAL_ALIGNMENT_STRETCH: i64 = 3;
const VERTICAL_ALIGNMENT_CENTER: i64 = 1;
const TEXT_ALIGNMENT_CENTER: i64 = 0;
/// `UIAXcp::AccessibilityView_Raw`.
const ACCESSIBILITY_VIEW_RAW: i64 = 0;
/// `g_ClientCoreFontSize` (icon.cpp:13).
const CLIENT_CORE_FONT_SIZE: f64 = 20.0;

pub(crate) static SYMBOL_ICON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SYMBOLICON),
    base: Some(&ICON_ELEMENT_VTABLE),
    create: Some(create_symbol_icon),
    drain_class_data: Some(icon_element_drain_class_data),
    for_each_child: Some(icon_element_for_each_child),
    on_property_changed: Some(symbol_icon_property_changed),
    on_apply_template: Some(symbol_icon_apply_template),
    ..ClassVTable::EMPTY
};

thread_local! {
    /// `CSymbolIcon::m_fontSize` for icons whose size was changed from `g_ClientCoreFontSize`
    /// through `SetFontSize` (only AutoSuggestBox's query icon does this).
    static FONT_SIZES: RefCell<Vec<(Weak<DependencyObject>, f64)>> = const { RefCell::new(Vec::new()) };
}

/// `CSymbolIcon::m_fontSize` (icon.cpp:315, 656-661).
fn font_size(icon: &DependencyObject) -> f64 {
    FONT_SIZES.with(|sizes| {
        sizes
            .borrow()
            .iter()
            .find(|(weak, _)| weak.upgrade().is_some_and(|other| std::ptr::eq(&*other, icon)))
            .map_or(CLIENT_CORE_FONT_SIZE, |(_, size)| *size)
    })
}

fn create_symbol_icon(type_index: TypeIndex) -> Strong<DependencyObject> {
    let icon = DependencyObject::with_type(type_index, &SYMBOL_ICON_VTABLE);
    init_icon_element_data(&icon);
    icon
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    let _ = element.set_value(PropertyIndex(property), Value::Enum(value));
}

/// `CSymbolIcon::ApplyTemplate` (icon.cpp:310-382).
fn symbol_icon_apply_template(icon: &Strong<DependencyObject>) {
    if icon_element_child(icon).is_some() {
        return;
    }
    let text_block = TextBlock::create();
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
    // A zero `m_fontSize` (AutoSuggestBox) leaves FontSize to inheritance (icon.cpp:346-353).
    let size = font_size(icon);
    if size > 0.0 {
        let _ = text_block.set_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE), Value::F64(size));
    }
    set_enum(&text_block, PROP_TEXTBLOCK_FONTSTYLE, 0);
    let _ = text_block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_FONTWEIGHT),
        Value::Struct(StructValue::FontWeight(FontWeight { weight: 400 })),
    );
    let _ = text_block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED),
        Value::Bool(false),
    );
    let _ = text_block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY),
        Value::Object(default_symbol_font_family(icon)),
    );
    let _ = text_block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_TEXT),
        Value::Str(Rc::from(symbol_glyph_string(icon))),
    );
    let _ = ap::set_accessibility_view(&text_block, ACCESSIBILITY_VIEW_RAW);
    set_child_element(icon, text_block);
}

fn symbol_icon_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = SYMBOL_ICON_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property.0 == PROP_SYMBOLICON_SYMBOL
        && let Some(child) = icon_element_child(object)
    {
        let _ = child.set_value(
            PropertyIndex(PROP_TEXTBLOCK_TEXT),
            Value::Str(Rc::from(symbol_glyph_string(object))),
        );
    }
}

fn symbol_glyph_string(icon: &DependencyObject) -> String {
    let symbol = match icon.get_value(PropertyIndex(PROP_SYMBOLICON_SYMBOL)) {
        Value::Enum(value) => value as u32,
        _ => 0,
    };
    let glyph = convert_symbol_value_to_glyph(symbol);
    char::from_u32(glyph).map(String::from).unwrap_or_default()
}

/// `CSymbolIcon::ConvertSymbolValueToGlyph` (icon.cpp:447-655): legacy E0-/E1- symbols map to
/// their recommended Unicode points in the E7+ range.
fn convert_symbol_value_to_glyph(symbol_value: u32) -> u32 {
    match symbol_value {
        0xE10B => 0xE8FB, 0xE168 => 0xE910, 0xE109 => 0xE710, 0xE1E2 => 0xE8FA,
        0xE1A7 => 0xE7EF, 0xE1A1 => 0xE8E3, 0xE1A2 => 0xE8E4, 0xE1A0 => 0xE8E2,
        0xE179 => 0xE71D, 0xE16C => 0xE723, 0xE12D => 0xE8A2, 0xE189 => 0xE8D6,
        0xE112 => 0xE72B, 0xE1D8 => 0xE73F, 0xE1E0 => 0xE8F8, 0xE19B => 0xE8DD,
        0xE12F => 0xE8A4, 0xE155 => 0xE7C5, 0xE133 => 0xE8FD, 0xE1D0 => 0xE8EF,
        0xE163 => 0xE787, 0xE161 => 0xE8BF, 0xE1DB => 0xE8F5, 0xE162 => 0xE8C0,
        0xE114 => 0xE722, 0xE10A => 0xE711, 0xE15A => 0xE8BA, 0xE1C9 => 0xE8EA,
        0xE164 => 0xE8C1, 0xE106 => 0xE894, 0xE1C5 => 0xE8E6, 0xE121 => 0xE823,
        0xE190 => 0xE7F0, 0xE127 => 0xE89F, 0xE134 => 0xE90A, 0xE13D => 0xE77B,
        0xE187 => 0xE8D4, 0xE136 => 0xE779, 0xE181 => 0xE8CF, 0xE16F => 0xE8C8,
        0xE123 => 0xE7A8, 0xE16B => 0xE8C6, 0xE107 => 0xE74D, 0xE1D1 => 0xE8F0,
        0xE194 => 0xE8D8, 0xE17A => 0xE8CD, 0xE19E => 0xE8E0, 0xE147 => 0xE90E,
        0xE145 => 0xE90C, 0xE146 => 0xE90D, 0xE130 => 0xE8A5, 0xE118 => 0xE896,
        0xE104 => 0xE70F, 0xE11D => 0xE899, 0xE170 => 0xE76E, 0xE113 => 0xE734,
        0xE16E => 0xE71C, 0xE11A => 0xE721, 0xE129 => 0xE7C1, 0xE188 => 0xE8B7,
        0xE185 => 0xE8D2, 0xE186 => 0xE8D3, 0xE1C6 => 0xE8E7, 0xE1C7 => 0xE8E8,
        0xE1C8 => 0xE8E9, 0xE111 => 0xE72A, 0xE1E9 => 0xE908, 0xE1D9 => 0xE740,
        0xE700 => 0xE700, 0xE12B => 0xE774, 0xE143 => 0xE8AD, 0xE1E4 => 0xE8FC,
        0xE184 => 0xE8D1, 0xE137 => 0xE778, 0xE11B => 0xE897, 0xE16A => 0xE8C5,
        0xE193 => 0xE7E6, 0xE10F => 0xE80F, 0xE150 => 0xE8B5, 0xE151 => 0xE8B6,
        0xE171 => 0xE8C9, 0xE199 => 0xE8DB, 0xE144 => 0xE765, 0xE11F => 0xE89B,
        0xE1D3 => 0xE8F1, 0xE19F => 0xE8E1, 0xE19D => 0xE8DF, 0xE167 => 0xE71B,
        0xE14C => 0xEA37, 0xE119 => 0xE715, 0xE135 => 0xE8A8, 0xE120 => 0xE89C,
        0xE172 => 0xE8CA, 0xE165 => 0xE8C2, 0xE178 => 0xE912, 0xE1C4 => 0xE707,
        0xE17B => 0xE8CE, 0xE139 => 0xE7B7, 0xE1D5 => 0xE77C, 0xE15F => 0xE8BD,
        0xE1D6 => 0xE720, 0xE10C => 0xE712, 0xE19C => 0xE8DE, 0xE142 => 0xE90B,
        0xE198 => 0xE74F, 0xE1DA => 0xE8F4, 0xE17C => 0xE78B, 0xE101 => 0xE893,
        0xE1E6 => 0xE905, 0xE1A5 => 0xE8E5, 0xE197 => 0xE8DA, 0xE126 => 0xE8A0,
        0xE17D => 0xE7AC, 0xE14F => 0xE8B4, 0xE1A6 => 0xE7EE, 0xE1CE => 0xE734,
        0xE132 => 0xE729, 0xE160 => 0xE7C3, 0xE16D => 0xE77F, 0xE103 => 0xE769,
        0xE125 => 0xE716, 0xE192 => 0xE8D7, 0xE13A => 0xE717, 0xE1D4 => 0xE780,
        0xE158 => 0xE8B9, 0xE141 => 0xE718, 0xE18A => 0xE18A, 0xE102 => 0xE768,
        0xE1D7 => 0xE8F3, 0xE295 => 0xE8FF, 0xE12A => 0xE8A1, 0xE100 => 0xE892,
        0xE749 => 0xE749, 0xE182 => 0xE8D0, 0xE131 => 0xE8A6, 0xE166 => 0xE8C3,
        0xE10D => 0xE7A6, 0xE149 => 0xE72C, 0xE148 => 0xE8AF, 0xE108 => 0xE738,
        0xE13E => 0xE8AC, 0xE15E => 0xE90F, 0xE1CD => 0xE8EE, 0xE1CC => 0xE8ED,
        0xE1DE => 0xE730, 0xE1CA => 0xE8EB, 0xE14A => 0xE7AD, 0xE124 => 0xE89E,
        0xE105 => 0xE74E, 0xE159 => 0xE78C, 0xE294 => 0xE8FE, 0xE14E => 0xE8B3,
        0xE122 => 0xE724, 0xE18C => 0xE7B5, 0xE18D => 0xE97B, 0xE115 => 0xE713,
        0xE72D => 0xE72D, 0xE14D => 0xE719, 0xE169 => 0xE8C4, 0xE15C => 0xE8BC,
        0xE14B => 0xE8B1, 0xE173 => 0xE786, 0xE1CF => 0xE735, 0xE174 => 0xE8CB,
        0xE15B => 0xE71A, 0xE191 => 0xE620, 0xE1C3 => 0xE913, 0xE13C => 0xE8AB,
        0xE1E1 => 0xE8F9, 0xE117 => 0xE895, 0xE1DF => 0xE8F7, 0xE1CB => 0xE8EC,
        0xE1D2 => 0xF5F0, 0xE1E8 => 0xE907, 0xE1E3 => 0xE7C9, 0xE12C => 0xE78A,
        0xE1E7 => 0xE906, 0xE11E => 0xE89A, 0xE19A => 0xE8DC, 0xE10E => 0xE7A7,
        0xE195 => 0xE8D9, 0xE196 => 0xE77A, 0xE1DD => 0xE8F6, 0xE110 => 0xE74A,
        0xE11C => 0xE898, 0xE116 => 0xE714, 0xE13B => 0xE8AA, 0xE18B => 0xE890,
        0xE138 => 0xE8A9, 0xE15D => 0xE767, 0xE156 => 0xE8B8, 0xE128 => 0xE909,
        0xE990 => 0xE990, 0xE1E5 => 0xE904, 0xE1A3 => 0xE71E, 0xE12E => 0xE8A3,
        0xE1A4 => 0xE71F,
        _ => symbol_value,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.SymbolIcon`.
pub struct SymbolIcon;

impl SymbolIcon {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SYMBOL_ICON_VTABLE
    }

    /// `SymbolIcon::SetFontSize` (internal; `CSymbolIcon::SetFontSize`, icon.cpp:656-661): the
    /// FontSize the template's TextBlock gets; 0 lets it inherit.
    pub fn set_font_size(icon: &Strong<DependencyObject>, size: f64) {
        FONT_SIZES.with(|sizes| {
            let mut sizes = sizes.borrow_mut();
            sizes.retain(|(weak, _)| weak.upgrade().is_some_and(|other| !other.ptr_eq(icon)));
            if size != CLIENT_CORE_FONT_SIZE {
                sizes.push((Strong::downgrade(icon), size));
            }
        });
        if let Some(child) = icon_element_child(icon) {
            if size > 0.0 {
                let _ = child.set_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE), Value::F64(size));
            } else {
                let _ = child.clear_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE));
            }
        }
        crate::ui_element::UIElement::invalidate_measure(icon);
    }

    /// Creates a `SymbolIcon` showing `Symbol.Emoji` (the default).
    pub fn create() -> Strong<DependencyObject> {
        create_symbol_icon(TypeIndex(TYPE_SYMBOLICON))
    }
}
