//! Activation by name tests (OBJM-01): static table lookups, clean refusals, dynamic types.

use uno_element::{
    ActivationError, Canvas, Panel, TextBlock, UserControl, VTABLES, activate, activate_type,
};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_PROGRESSBAR_ISINDETERMINATE, TYPE_BUTTON, TYPE_CALENDARVIEW, TYPE_PROGRESSBAR, TYPE_CANVAS, TYPE_CONTENTCONTROL, TYPE_CONTROL, TYPE_DEPENDENCYOBJECT,
    TYPE_DEPENDENCYOBJECTCOLLECTION, TYPE_FRAMEWORKELEMENT, TYPE_ITEMCOLLECTION, TYPE_PANEL,
    TYPE_SOLIDCOLORBRUSH, TYPE_TEXTBLOCK, TYPE_UIELEMENT, TYPE_USERCONTROL,
};
use uno_props::Value;

#[test]
fn activate_implemented_types_by_name() {
    let cases = [
        ("Microsoft.UI.Xaml.Controls.Canvas", TYPE_CANVAS),
        ("Microsoft.UI.Xaml.Controls.ContentControl", TYPE_CONTENTCONTROL),
        ("Microsoft.UI.Xaml.Controls.UserControl", TYPE_USERCONTROL),
        ("Microsoft.UI.Xaml.Controls.TextBlock", TYPE_TEXTBLOCK),
        ("Microsoft.UI.Xaml.Media.SolidColorBrush", TYPE_SOLIDCOLORBRUSH),
        (
            "Microsoft.UI.Xaml.DependencyObjectCollection",
            TYPE_DEPENDENCYOBJECTCOLLECTION,
        ),
        ("Microsoft.UI.Xaml.Controls.ItemCollection", TYPE_ITEMCOLLECTION),
    ];
    for (name, expected) in cases {
        let object = activate(name).expect("implemented type activates");
        assert_eq!(object.type_index(), TypeIndex(expected), "{name}");
    }
}

#[test]
fn activate_abstract_types_is_not_activatable() {
    // Abstract in the API model (TYPE_FLAG_ABSTRACT). Control is marked abstract by XamlOM
    // (WinUI's protected constructor), so it is refused like Panel, UIElement, FrameworkElement
    // and DependencyObject; derived controls (ContentControl, UserControl) activate.
    for name in [
        "Microsoft.UI.Xaml.UIElement",
        "Microsoft.UI.Xaml.FrameworkElement",
        "Microsoft.UI.Xaml.Controls.Panel",
        "Microsoft.UI.Xaml.Controls.Control",
        "Microsoft.UI.Xaml.DependencyObject",
    ] {
        assert_eq!(
            activate(name).err(),
            Some(ActivationError::NotActivatable),
            "{name}"
        );
    }
}

#[test]
fn activate_not_implemented_type_is_not_activatable() {
    // Button gained a vtable in 06-09 and Slider in 08-03; CalendarView (Tier 3) is table-only.
    assert_eq!(
        activate("Microsoft.UI.Xaml.Controls.CalendarView").err(),
        Some(ActivationError::NotActivatable),
        "CalendarView has no vtable yet"
    );
    assert_eq!(
        activate_type(TypeIndex(TYPE_CALENDARVIEW)).err(),
        Some(ActivationError::NotActivatable)
    );
    assert!(activate_type(TypeIndex(TYPE_BUTTON)).is_ok(), "06-09 Button");
}

#[test]
fn activate_unknown_names_is_unknown_type() {
    for name in ["", "Nope", "microsoft.ui.xaml.controls.canvas"] {
        assert_eq!(
            activate(name).err(),
            Some(ActivationError::UnknownType),
            "{name:?}"
        );
    }
    assert_eq!(
        activate_type(TypeIndex(0)).err(),
        Some(ActivationError::UnknownType)
    );
    assert_eq!(
        activate_type(TypeIndex(999_999)).err(),
        Some(ActivationError::UnknownType)
    );
}

#[test]
fn activate_dynamic_type_uses_base_create_and_own_type_index() {
    let control_index = register_type("App.MyControl.02_12", TypeIndex(TYPE_USERCONTROL))
        .expect("dynamic type registers");
    let control = activate("App.MyControl.02_12").expect("dynamic UserControl activates");
    assert_eq!(control.type_index(), control_index);
    assert_eq!(control.class().type_index, TypeIndex(TYPE_USERCONTROL));
    let child = Canvas::create();
    UserControl::set_content(&control, Value::Object(child.clone())).unwrap();
    assert!(child.parent().expect("parent").ptr_eq(&control));

    let panel_index = register_type("App.MyPanel.02_12", TypeIndex(TYPE_CANVAS))
        .expect("dynamic type registers");
    let panel = activate("App.MyPanel.02_12").expect("dynamic Canvas activates");
    assert_eq!(panel.type_index(), panel_index);
    assert_eq!(panel.class().type_index, TypeIndex(TYPE_CANVAS));
    let children = Panel::children(&panel).expect("dynamic Canvas has Children");
    let element = TextBlock::create();
    uno_element::UIElementCollection::append(&children, Value::Object(element.clone())).unwrap();
    assert!(element.parent().expect("parent").ptr_eq(&panel));
}

#[test]
fn vtable_table_is_sorted_by_type_index() {
    assert!(
        VTABLES.windows(2).all(|pair| pair[0].type_index < pair[1].type_index),
        "VTABLES must be sorted by TypeIndex for binary search"
    );
    assert!(VTABLES.len() >= 12);
    assert!(VTABLES.iter().any(|v| v.type_index == TypeIndex(TYPE_CANVAS)));
    assert!(
        VTABLES
            .iter()
            .all(|v| v.type_index != TypeIndex(TYPE_CALENDARVIEW)),
        "unimplemented types stay table-only"
    );
    // The abstract vtable slots exist for base chaining but are never activated.
    for abstract_type in [
        TYPE_UIELEMENT,
        TYPE_FRAMEWORKELEMENT,
        TYPE_PANEL,
        TYPE_CONTROL,
        TYPE_DEPENDENCYOBJECT,
    ] {
        assert!(
            VTABLES
                .iter()
                .any(|v| v.type_index == TypeIndex(abstract_type)),
            "base vtable {abstract_type} is present"
        );
    }
}

#[test]
fn family_vtable_slices_are_sorted_and_disjoint() {
    use uno_props::ClassVTable;
    let slices: [(&str, &[&ClassVTable]); 16] = [
        ("VTABLES", VTABLES),
        ("automation", uno_element::automation::vtables()),
        ("scrolling", uno_element::scrolling::vtables()),
        ("virtualization", uno_element::virtualization::vtables()),
        ("repeater", uno_element::repeater::vtables()),
        ("navigation", uno_element::navigation::vtables()),
        ("icons", uno_element::icons::vtables()),
        ("documents", uno_element::documents::vtables()),
        ("range", uno_element::range::vtables()),
        ("buttons", uno_element::buttons::vtables()),
        ("text_editing", uno_element::text_editing::vtables()),
        ("selectors", uno_element::selectors::vtables()),
        ("dropdowns", uno_element::dropdowns::vtables()),
        ("commands", uno_element::commands::vtables()),
        ("layout_controls", uno_element::layout_controls::vtables()),
        ("tabs", uno_element::tabs::vtables()),
    ];
    let mut seen: std::collections::HashMap<TypeIndex, &str> = std::collections::HashMap::new();
    for (name, slice) in slices {
        assert!(
            slice
                .windows(2)
                .all(|pair| pair[0].type_index < pair[1].type_index),
            "{name} must be sorted by TypeIndex for binary search"
        );
        for vtable in slice {
            if let Some(previous) = seen.insert(vtable.type_index, name) {
                panic!(
                    "TypeIndex {} appears in both {previous} and {name}",
                    vtable.type_index.0
                );
            }
        }
    }
}

#[test]
fn activate_progress_bar_by_name_through_range_registry() {
    // 08-01: ProgressBar is an API-model type (ProgressBar.idl:26) registered in the range family.
    let type_index = TypeIndex(TYPE_PROGRESSBAR);
    assert!(uno_element::range::vtables().iter().any(|v| v.type_index == type_index));
    let bar = activate("Microsoft.UI.Xaml.Controls.ProgressBar").expect("ProgressBar activates");
    assert_eq!(bar.type_index(), type_index);
    assert_eq!(activate_type(type_index).expect("by index").type_index(), type_index);

    let is_indeterminate = PropertyIndex(PROP_PROGRESSBAR_ISINDETERMINATE);
    assert_eq!(bar.get_value(is_indeterminate), Value::Bool(false));
    bar.set_value(is_indeterminate, Value::Bool(true)).expect("IsIndeterminate is writable");
    assert_eq!(bar.get_value(is_indeterminate), Value::Bool(true));
}

#[test]
fn activate_type_matches_activate_by_name() {
    let by_name = activate("Microsoft.UI.Xaml.Controls.TextBlock").expect("TextBlock activates");
    let by_type = activate_type(TypeIndex(TYPE_TEXTBLOCK)).expect("TextBlock activates by index");
    assert_eq!(by_name.type_index(), by_type.type_index());
    assert_eq!(by_name.class().type_index, by_type.class().type_index);
}
