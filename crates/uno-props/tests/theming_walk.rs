//! Theme walk over property-held objects (F-4, RES-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp
//!     (`NotifyThemeChangedCoreImpl` visits object-valued sparse properties)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Theming.cs

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr;

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{TYPE_UIELEMENT, VALUE_KIND_OBJECT};
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, PropertyMetadata, SolidColorBrush, Theme,
    Value, notify_theme_changed, register_theme_changed_listener,
    unregister_theme_changed_listener,
};

thread_local! {
    static CHANGES: Cell<u32> = const { Cell::new(0) };
}

fn record_change(_ctx: *mut c_void, _sender: &DependencyObject, old_theme: Theme, new_theme: Theme) {
    assert_eq!(old_theme, Theme::None);
    assert_eq!(new_theme, Theme::Dark);
    CHANGES.with(|c| c.set(c.get() + 1));
}

static EMPTY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENT),
    ..ClassVTable::EMPTY
};

fn object_property_holder() -> (Strong<DependencyObject>, PropertyIndex) {
    let ty = register_type("Uno.Props.ThemingWalkTests.Holder", TypeIndex(TYPE_UIELEMENT))
        .expect("type registered once");
    let p = DependencyProperty::register(
        ty,
        "Brush",
        VALUE_KIND_OBJECT,
        PropertyMetadata {
            default: Value::Null,
            ..PropertyMetadata::default()
        },
        0,
    )
    .unwrap();
    (DependencyObject::with_type(ty, &EMPTY_VTABLE), p)
}

#[test]
fn brush_held_in_a_property_receives_theme_change() {
    let (holder, property) = object_property_holder();
    let brush = SolidColorBrush::create();
    holder
        .set_value(property, Value::Object(brush.clone()))
        .unwrap();
    let token = register_theme_changed_listener(&brush, record_change, ptr::null_mut());

    notify_theme_changed(&holder, Theme::Dark);

    assert_eq!(CHANGES.with(Cell::get), 1, "property-held brush is visited");
    assert_eq!(uno_props::effective_theme(&brush), Theme::Dark);

    // A second walk with the same theme is a no-op.
    notify_theme_changed(&holder, Theme::Dark);
    assert_eq!(CHANGES.with(Cell::get), 1);

    unregister_theme_changed_listener(&brush, token);
    notify_theme_changed(&holder, Theme::Light);
    assert_eq!(CHANGES.with(Cell::get), 1, "unregistered listener stops firing");
}
