//! The text formatting family: one inherited value shared across the font and foreground
//! dependency properties of different owner types (OBJM-05).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/common/TextFormatting.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/InheritedProperties.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/depends.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Control/Control.cs
//! Implements: Microsoft.UI.Xaml.DependencyObject
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs
//!
//! In WinUI the font, foreground and text scale properties are stored in the `TextFormatting`
//! storage group (`EnsureTextFormatting`/`UpdateTextFormatting`, depends.cpp:3184-3250):
//! Control.FontSize and TextBlock.FontSize are different DPs, but they share one family slot,
//! and a read pulls the value from the nearest ancestor that sets any owner's property in the
//! same family (`GetCorrespondingInheritedProperty`, InheritedProperties.cpp:502-680). The
//! family includes `IsTextScaleFactorEnabled` (Control.cpp:179,
//! framework.cpp:529). The mapping here is the same switch: a family ID for each owner's
//! property, and the corresponding property on a given element for a family slot.

use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CONTENTPRESENTER_CHARACTERSPACING, PROP_CONTENTPRESENTER_FONTFAMILY,
    PROP_CONTENTPRESENTER_FONTSIZE, PROP_CONTENTPRESENTER_FONTSTRETCH,
    PROP_CONTENTPRESENTER_FONTSTYLE, PROP_CONTENTPRESENTER_FONTWEIGHT,
    PROP_CONTENTPRESENTER_FOREGROUND, PROP_CONTENTPRESENTER_ISTEXTSCALEFACTORENABLED,
    PROP_CONTROL_CHARACTERSPACING, PROP_CONTROL_FONTFAMILY, PROP_CONTROL_FONTSIZE,
    PROP_ICONELEMENT_FOREGROUND,
    PROP_CONTROL_FONTSTRETCH, PROP_CONTROL_FONTSTYLE, PROP_CONTROL_FONTWEIGHT,
    PROP_CONTROL_FOREGROUND, PROP_CONTROL_ISTEXTSCALEFACTORENABLED,
    PROP_RICHTEXTBLOCK_CHARACTERSPACING, PROP_RICHTEXTBLOCK_FONTFAMILY,
    PROP_RICHTEXTBLOCK_FONTSIZE, PROP_RICHTEXTBLOCK_FONTSTRETCH,
    PROP_RICHTEXTBLOCK_FONTSTYLE, PROP_RICHTEXTBLOCK_FONTWEIGHT,
    PROP_RICHTEXTBLOCK_FOREGROUND, PROP_RICHTEXTBLOCK_ISTEXTSCALEFACTORENABLED,
    PROP_RICHTEXTBLOCK_TEXTDECORATIONS, PROP_TEXTBLOCK_TEXTDECORATIONS, PROP_TEXTELEMENT_TEXTDECORATIONS,
    TYPE_ICONELEMENT,
    PROP_TEXTBLOCK_CHARACTERSPACING,
    PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FONTSTRETCH,
    PROP_TEXTBLOCK_FONTSTYLE, PROP_TEXTBLOCK_FONTWEIGHT, PROP_TEXTBLOCK_FOREGROUND,
    PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED, PROP_TEXTELEMENT_CHARACTERSPACING,
    PROP_TEXTELEMENT_FONTFAMILY, PROP_TEXTELEMENT_FONTSIZE, PROP_TEXTELEMENT_FONTSTRETCH,
    PROP_TEXTELEMENT_FONTSTYLE, PROP_TEXTELEMENT_FONTWEIGHT, PROP_TEXTELEMENT_FOREGROUND,
    PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED, TYPE_CONTENTPRESENTER, TYPE_CONTROL,
    TYPE_RICHTEXTBLOCK, TYPE_TEXTBLOCK, TYPE_TEXTELEMENT,
};

use std::cell::RefCell;
use std::mem::ManuallyDrop;

use uno_base::Weak;

use crate::dependency_object::DependencyObject;
use crate::value::Value;

/// `defaultFontSize` of `TextFormatting::CreateDefault` (TextFormatting.cpp:124).
pub const DEFAULT_FONT_SIZE: f64 = 14.0;

/// The root text formatting value of `property`'s family, read when no ancestor sets it
/// (`TextFormatting::CreateDefault`, TextFormatting.cpp:113-170): the core's default
/// `TextFormatting` that every element's storage group inherits from at the root.
///
/// Only FontSize differs from the metadata default: the metadata (and
/// `GetDefaultInheritedPropertyValue`, xcpcore.cpp:1518) say 11, but a text element reads its
/// font size through the `TextFormatting` chain, whose root is 14. The other members
/// (CharacterSpacing 0, Normal weight/style/stretch, IsTextScaleFactorEnabled true) equal the
/// metadata defaults, and FontFamily/Foreground come from the class default hooks (ultimate
/// font, `GetDefaultTextBrush`), so they return `None` here.
pub fn root_default(property: PropertyIndex) -> Option<Value> {
    match family_of(property)? {
        TextFamily::FontSize => Some(Value::F64(DEFAULT_FONT_SIZE)),
        _ => None,
    }
}

/// The address of an object, the object and the value that is frozen there.
type FrozenSlot = (usize, Weak<DependencyObject>, Value);

thread_local! {
    /// The frozen `Foreground` slots (`TextFormatting::m_pForeground` with `m_freezeForeground`
    /// set): the theme's `DefaultTextForegroundThemeBrush` stored at a theme root or a
    /// `RequestedTheme` subtree root by `CFrameworkElement::NotifyThemeChangedForInheritedProperties`
    /// (framework.cpp:3386-3470). Keyed by address and held weakly, like the theme roots.
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static FROZEN_FOREGROUND: ManuallyDrop<RefCell<Vec<FrozenSlot>>> =
        const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

fn address(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

/// The `Foreground` frozen at `object`'s level, if any: the value an unset Foreground of
/// `object` and of its descendants inherits instead of an ancestor's.
pub fn frozen_foreground(object: &DependencyObject) -> Option<Value> {
    let key = address(object);
    FROZEN_FOREGROUND.with(|slots| {
        slots
            .borrow()
            .iter()
            .find(|(slot, weak, _)| *slot == key && weak.upgrade().is_some_and(|o| address(&o) == key))
            .map(|(_, _, value)| value.clone())
    })
}

/// Takes out the slot of `key` and those of objects that are gone, one of which can have the address of
/// a new object. Drop them without a borrow: a brush can have something of the app.
fn take_slots(key: usize) -> Vec<FrozenSlot> {
    FROZEN_FOREGROUND.with(|slots| {
        slots.borrow_mut().extract_if(.., |(slot, weak, _)| *slot == key || weak.upgrade().is_none()).collect()
    })
}

/// Lets go of the brushes of objects that are gone, for an app that ends.
pub fn drop_dead_foregrounds() {
    drop(take_slots(0)); // no object has the address 0
}

fn set_frozen(object: &DependencyObject, value: Option<Value>) {
    let key = address(object);
    let _old = take_slots(key);
    if let Some(value) = value {
        FROZEN_FOREGROUND.with(|slots| slots.borrow_mut().push((key, Weak::from_ref(object), value)));
    }
    // Descendants inherit the slot without a value of their own.
    crate::visual_sync::mark_force(object);
}

/// The `Control.Foreground` family member every inherited-foreground snapshot is keyed on.
const FOREGROUND: PropertyIndex = PropertyIndex(PROP_CONTROL_FOREGROUND);

/// Freezes `brush` as `object`'s inherited `Foreground` (the freeze branch of
/// `NotifyThemeChangedForInheritedProperties`, framework.cpp:3418-3452): `object` and every
/// descendant without its own Foreground now inherit `brush` instead of an ancestor's value,
/// and each whose effective Foreground changed is notified (`MarkInheritedPropertyDirty`). An
/// element whose own Foreground is set locally, by a style or by an animation keeps it, and
/// nothing is frozen.
pub fn freeze_foreground(object: &DependencyObject, brush: Value) {
    if corresponding_property(TextFamily::Foreground, object)
        .is_some_and(|property| crate::inherited_properties::has_own_value(object, property))
    {
        return;
    }
    if frozen_foreground(object).as_ref() == Some(&brush) {
        return;
    }
    let snapshot = crate::inherited_properties::snapshot_parent_change(object, &[FOREGROUND]);
    set_frozen(object, Some(brush));
    crate::inherited_properties::apply_parent_change(object, snapshot);
}

/// Clears the frozen `Foreground` at `object`'s level (the unfreeze branch,
/// framework.cpp:3454-3465: `RequestedTheme` returned to `Default`), so the subtree inherits
/// from `object`'s ancestors again.
pub fn unfreeze_foreground(object: &DependencyObject) {
    if frozen_foreground(object).is_none() {
        return;
    }
    let snapshot = crate::inherited_properties::snapshot_parent_change(object, &[FOREGROUND]);
    set_frozen(object, None);
    crate::inherited_properties::apply_parent_change(object, snapshot);
}

/// One text formatting family slot (`TextFormatting`'s fields): every owner type's DP in the
/// family reads and writes the same slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFamily {
    CharacterSpacing,
    FontFamily,
    FontSize,
    FontStretch,
    FontStyle,
    FontWeight,
    Foreground,
    IsTextScaleFactorEnabled,
    TextDecorations,
}

/// The family slot of a text formatting dependency property, or `None` when `property` is
/// not in the text formatting family.
pub fn family_of(property: PropertyIndex) -> Option<TextFamily> {
    let family = match property.0 {
        PROP_CONTROL_CHARACTERSPACING
        | PROP_TEXTBLOCK_CHARACTERSPACING
        | PROP_RICHTEXTBLOCK_CHARACTERSPACING
        | PROP_TEXTELEMENT_CHARACTERSPACING
        | PROP_CONTENTPRESENTER_CHARACTERSPACING => TextFamily::CharacterSpacing,
        PROP_CONTROL_FONTFAMILY
        | PROP_TEXTBLOCK_FONTFAMILY
        | PROP_RICHTEXTBLOCK_FONTFAMILY
        | PROP_TEXTELEMENT_FONTFAMILY
        | PROP_CONTENTPRESENTER_FONTFAMILY => TextFamily::FontFamily,
        PROP_CONTROL_FONTSIZE
        | PROP_TEXTBLOCK_FONTSIZE
        | PROP_RICHTEXTBLOCK_FONTSIZE
        | PROP_TEXTELEMENT_FONTSIZE
        | PROP_CONTENTPRESENTER_FONTSIZE => TextFamily::FontSize,
        PROP_CONTROL_FONTSTRETCH
        | PROP_TEXTBLOCK_FONTSTRETCH
        | PROP_RICHTEXTBLOCK_FONTSTRETCH
        | PROP_TEXTELEMENT_FONTSTRETCH
        | PROP_CONTENTPRESENTER_FONTSTRETCH => TextFamily::FontStretch,
        PROP_CONTROL_FONTSTYLE
        | PROP_TEXTBLOCK_FONTSTYLE
        | PROP_RICHTEXTBLOCK_FONTSTYLE
        | PROP_TEXTELEMENT_FONTSTYLE
        | PROP_CONTENTPRESENTER_FONTSTYLE => TextFamily::FontStyle,
        PROP_CONTROL_FONTWEIGHT
        | PROP_TEXTBLOCK_FONTWEIGHT
        | PROP_RICHTEXTBLOCK_FONTWEIGHT
        | PROP_TEXTELEMENT_FONTWEIGHT
        | PROP_CONTENTPRESENTER_FONTWEIGHT => TextFamily::FontWeight,
        PROP_CONTROL_FOREGROUND
        | PROP_TEXTBLOCK_FOREGROUND
        | PROP_RICHTEXTBLOCK_FOREGROUND
        | PROP_TEXTELEMENT_FOREGROUND
        | PROP_CONTENTPRESENTER_FOREGROUND
        | PROP_ICONELEMENT_FOREGROUND => TextFamily::Foreground,
        PROP_CONTROL_ISTEXTSCALEFACTORENABLED
        | PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED
        | PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED
        | PROP_CONTENTPRESENTER_ISTEXTSCALEFACTORENABLED
        | PROP_RICHTEXTBLOCK_ISTEXTSCALEFACTORENABLED => TextFamily::IsTextScaleFactorEnabled,
        PROP_TEXTBLOCK_TEXTDECORATIONS
        | PROP_RICHTEXTBLOCK_TEXTDECORATIONS
        | PROP_TEXTELEMENT_TEXTDECORATIONS => TextFamily::TextDecorations,
        _ => return None,
    };
    Some(family)
}

/// The corresponding property of `family` on `object` (`GetCorrespondingInheritedProperty`,
/// InheritedProperties.cpp:502): the element's own owner-type DP for the family, or `None`
/// when the element carries no text formatting properties.
pub fn corresponding_property(
    family: TextFamily,
    object: &DependencyObject,
) -> Option<PropertyIndex> {
    let ty = object.type_index();
    let is_text_block = is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), ty);
    let is_rich_text_block = is_assignable_from(TypeIndex(TYPE_RICHTEXTBLOCK), ty);
    let is_control = is_assignable_from(TypeIndex(TYPE_CONTROL), ty);
    let is_content_presenter = is_assignable_from(TypeIndex(TYPE_CONTENTPRESENTER), ty);
    let is_text_element = is_assignable_from(TypeIndex(TYPE_TEXTELEMENT), ty);
    let is_icon_element = is_assignable_from(TypeIndex(TYPE_ICONELEMENT), ty);

    let property = match family {
        TextFamily::CharacterSpacing => {
            if is_text_block {
                PROP_TEXTBLOCK_CHARACTERSPACING
            } else if is_rich_text_block {
                PROP_RICHTEXTBLOCK_CHARACTERSPACING
            } else if is_control {
                PROP_CONTROL_CHARACTERSPACING
            } else if is_content_presenter {
                PROP_CONTENTPRESENTER_CHARACTERSPACING
            } else if is_text_element {
                PROP_TEXTELEMENT_CHARACTERSPACING
            } else {
                return None;
            }
        }
        TextFamily::FontFamily => {
            if is_text_block {
                PROP_TEXTBLOCK_FONTFAMILY
            } else if is_rich_text_block {
                PROP_RICHTEXTBLOCK_FONTFAMILY
            } else if is_control {
                PROP_CONTROL_FONTFAMILY
            } else if is_content_presenter {
                PROP_CONTENTPRESENTER_FONTFAMILY
            } else if is_text_element {
                PROP_TEXTELEMENT_FONTFAMILY
            } else {
                return None;
            }
        }
        TextFamily::FontSize => {
            if is_text_block {
                PROP_TEXTBLOCK_FONTSIZE
            } else if is_rich_text_block {
                PROP_RICHTEXTBLOCK_FONTSIZE
            } else if is_control {
                PROP_CONTROL_FONTSIZE
            } else if is_content_presenter {
                PROP_CONTENTPRESENTER_FONTSIZE
            } else if is_text_element {
                PROP_TEXTELEMENT_FONTSIZE
            } else {
                return None;
            }
        }
        TextFamily::FontStretch => {
            if is_text_block {
                PROP_TEXTBLOCK_FONTSTRETCH
            } else if is_rich_text_block {
                PROP_RICHTEXTBLOCK_FONTSTRETCH
            } else if is_control {
                PROP_CONTROL_FONTSTRETCH
            } else if is_content_presenter {
                PROP_CONTENTPRESENTER_FONTSTRETCH
            } else if is_text_element {
                PROP_TEXTELEMENT_FONTSTRETCH
            } else {
                return None;
            }
        }
        TextFamily::FontStyle => {
            if is_text_block {
                PROP_TEXTBLOCK_FONTSTYLE
            } else if is_rich_text_block {
                PROP_RICHTEXTBLOCK_FONTSTYLE
            } else if is_control {
                PROP_CONTROL_FONTSTYLE
            } else if is_content_presenter {
                PROP_CONTENTPRESENTER_FONTSTYLE
            } else if is_text_element {
                PROP_TEXTELEMENT_FONTSTYLE
            } else {
                return None;
            }
        }
        TextFamily::FontWeight => {
            if is_text_block {
                PROP_TEXTBLOCK_FONTWEIGHT
            } else if is_rich_text_block {
                PROP_RICHTEXTBLOCK_FONTWEIGHT
            } else if is_control {
                PROP_CONTROL_FONTWEIGHT
            } else if is_content_presenter {
                PROP_CONTENTPRESENTER_FONTWEIGHT
            } else if is_text_element {
                PROP_TEXTELEMENT_FONTWEIGHT
            } else {
                return None;
            }
        }
        TextFamily::Foreground => {
            if is_text_block {
                PROP_TEXTBLOCK_FOREGROUND
            } else if is_rich_text_block {
                PROP_RICHTEXTBLOCK_FOREGROUND
            } else if is_control {
                PROP_CONTROL_FOREGROUND
            } else if is_content_presenter {
                PROP_CONTENTPRESENTER_FOREGROUND
            } else if is_text_element {
                PROP_TEXTELEMENT_FOREGROUND
            } else if is_icon_element {
                PROP_ICONELEMENT_FOREGROUND
            } else {
                return None;
            }
        }
        TextFamily::TextDecorations => {
            if is_text_block {
                PROP_TEXTBLOCK_TEXTDECORATIONS
            } else if is_rich_text_block {
                PROP_RICHTEXTBLOCK_TEXTDECORATIONS
            } else if is_text_element {
                PROP_TEXTELEMENT_TEXTDECORATIONS
            } else {
                return None;
            }
        }
        TextFamily::IsTextScaleFactorEnabled => {
            if is_text_block {
                PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED
            } else if is_rich_text_block {
                PROP_RICHTEXTBLOCK_ISTEXTSCALEFACTORENABLED
            } else if is_control {
                PROP_CONTROL_ISTEXTSCALEFACTORENABLED
            } else if is_content_presenter {
                PROP_CONTENTPRESENTER_ISTEXTSCALEFACTORENABLED
            } else if is_text_element {
                PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED
            } else {
                return None;
            }
        }
    };
    Some(PropertyIndex(property))
}

#[cfg(test)]
mod tests {
    use uno_base::Strong;
    use uno_meta::tables::*;

    use super::*;
    use crate::class_vtable::ClassVTable;

    static TEST_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
        ..ClassVTable::EMPTY
    };

    fn object_of(ty: u32) -> Strong<DependencyObject> {
        DependencyObject::with_type(TypeIndex(ty), &TEST_VTABLE)
    }

    #[test]
    fn is_text_scale_factor_enabled_maps_every_owner() {
        let owners = [
            PROP_CONTROL_ISTEXTSCALEFACTORENABLED,
            PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED,
            PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED,
            PROP_CONTENTPRESENTER_ISTEXTSCALEFACTORENABLED,
            PROP_RICHTEXTBLOCK_ISTEXTSCALEFACTORENABLED,
        ];
        for property in owners {
            assert_eq!(
                family_of(PropertyIndex(property)),
                Some(TextFamily::IsTextScaleFactorEnabled),
                "property {property} is in the IsTextScaleFactorEnabled family"
            );
        }

        let expected = [
            (TYPE_TEXTBLOCK, PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED),
            (TYPE_USERCONTROL, PROP_CONTROL_ISTEXTSCALEFACTORENABLED),
            (TYPE_CONTENTPRESENTER, PROP_CONTENTPRESENTER_ISTEXTSCALEFACTORENABLED),
            (TYPE_RICHTEXTBLOCK, PROP_RICHTEXTBLOCK_ISTEXTSCALEFACTORENABLED),
            (TYPE_RUN, PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED),
        ];
        for (ty, property) in expected {
            let object = object_of(ty);
            assert_eq!(
                corresponding_property(TextFamily::IsTextScaleFactorEnabled, &object),
                Some(PropertyIndex(property)),
                "type {ty} maps to its own IsTextScaleFactorEnabled DP"
            );
        }

        let canvas = object_of(TYPE_CANVAS);
        assert_eq!(
            corresponding_property(TextFamily::IsTextScaleFactorEnabled, &canvas),
            None,
            "Canvas carries no text formatting properties"
        );
    }

    #[test]
    fn text_element_subtypes_resolve_family_properties() {
        let run = object_of(TYPE_RUN);
        assert_eq!(
            corresponding_property(TextFamily::FontSize, &run),
            Some(PropertyIndex(PROP_TEXTELEMENT_FONTSIZE))
        );
        assert_eq!(
            corresponding_property(TextFamily::Foreground, &run),
            Some(PropertyIndex(PROP_TEXTELEMENT_FOREGROUND))
        );
    }

    #[test]
    fn rich_text_block_resolves_all_family_properties() {
        let rich_text_block = object_of(TYPE_RICHTEXTBLOCK);
        let expected = [
            (TextFamily::CharacterSpacing, PROP_RICHTEXTBLOCK_CHARACTERSPACING),
            (TextFamily::FontFamily, PROP_RICHTEXTBLOCK_FONTFAMILY),
            (TextFamily::FontSize, PROP_RICHTEXTBLOCK_FONTSIZE),
            (TextFamily::FontStretch, PROP_RICHTEXTBLOCK_FONTSTRETCH),
            (TextFamily::FontStyle, PROP_RICHTEXTBLOCK_FONTSTYLE),
            (TextFamily::FontWeight, PROP_RICHTEXTBLOCK_FONTWEIGHT),
            (TextFamily::Foreground, PROP_RICHTEXTBLOCK_FOREGROUND),
            (TextFamily::TextDecorations, PROP_RICHTEXTBLOCK_TEXTDECORATIONS),
            (
                TextFamily::IsTextScaleFactorEnabled,
                PROP_RICHTEXTBLOCK_ISTEXTSCALEFACTORENABLED,
            ),
        ];
        for (family, property) in expected {
            assert_eq!(
                corresponding_property(family, &rich_text_block),
                Some(PropertyIndex(property)),
                "RichTextBlock maps {family:?} to its own DP"
            );
            assert_eq!(
                family_of(PropertyIndex(property)),
                Some(family),
                "RichTextBlock DP {property} maps back to {family:?}"
            );
        }
    }
}
