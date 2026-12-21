//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.TwoWay.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/TextDecorationsBinding.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/UserControl_WriteOnlyProperty.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/UserControl_WriteOnlyProperty_UserControl.xaml.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/IFrameworkElement.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.TwoWay.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/Given_UserControl.cs

#[path = "fixtures/xbind_templates/TextDecorationsBinding.xaml.rs"]
mod decorations;
pub use decorations::TextDecorationsBindingCode;
#[path = "generated/xbind_templates/mod.rs"]
pub mod generated;
#[path = "fixtures/xbind_templates/UserControl_WriteOnlyProperty_UserControl.xaml.rs"]
mod write_only;
use std::{cell::Cell, rc::Rc};
use uno_base::Strong;
use uno_binding::{ExternalObjectReference, ValueConverter, ValueConverterObject};
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, Page, TextBlock, VisualTreeHelper, activate_type};
use uno_host::HostCallbacks;
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex, property_by_name},
    tables::*,
};
use uno_props::{DependencyObject, Value};

type Object = Strong<DependencyObject>;

fn queue() -> DispatcherQueue {
    extern "C" fn noop(_: *mut std::ffi::c_void) {}
    let q = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    generated::register_all();
    q
}

fn load(page: &Object, q: &DispatcherQueue) -> ContentRoot {
    let root = ContentRoot::new();
    root.set_size(uno_types::SizeF {
        width: 400.0,
        height: 300.0,
    });
    root.set_root_visual(Some(page.clone())).unwrap();
    uno_element::update_layout(&root).unwrap();
    q.pump(0).unwrap();
    root
}

#[derive(Default)]
struct StringToDoubleConverter {
    convert_count: Cell<usize>,
    convert_back_count: Cell<usize>,
}

impl ValueConverter for StringToDoubleConverter {
    fn convert(
        &self,
        value: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        self.convert_count.set(self.convert_count.get() + 1);
        match value {
            Value::F64(n) => Ok(Some(Value::Str(format!("${n:.2}").into()))),
            Value::Null => Ok(Some(Value::Null)),
            _ => Err("expected a double".into()),
        }
    }
    fn convert_back(
        &self,
        value: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        self.convert_back_count
            .set(self.convert_back_count.get() + 1);
        let number = match value {
            Value::Str(s) => s.parse().unwrap_or(0.0),
            _ => 0.0,
        };
        Ok(Some(Value::F64(number)))
    }
}

/// When_TwoWay_And_ConvertBack_Normal_xBind
#[test]
fn when_two_way_and_convert_back_normal_x_bind() {
    use generated::two_way_converter::{TwoWayConverter, register};
    let _queue = queue();
    let conv = Rc::new(StringToDoubleConverter::default());
    assert!(uno_styling::ResourceDictionary::insert(
        &uno_styling::Application::resources(),
        "Currency".into(),
        Value::Object(ValueConverterObject::wrap(conv.clone()))
    ));
    // Activating the page connects the generated link (ApplyXBind).
    let page = activate_type(register()).unwrap();
    let component = Page::component(&page)
        .unwrap()
        .downcast::<TwoWayConverter>()
        .unwrap();
    let (dp1, dp2) = (&component.dp1, &component.dp2);
    let my_string = property_by_name(dp2.type_index(), "MyString").unwrap();
    let my_double = property_by_name(dp1.type_index(), "MyDouble").unwrap();
    assert_eq!(dp2.get_value(my_string), Value::Str("$0.00".into()));
    assert_eq!(conv.convert_count.get(), 1);
    assert_eq!(conv.convert_back_count.get(), 0);

    dp2.set_value(my_string, Value::Str("42".into())).unwrap();
    assert_eq!(dp2.get_value(my_string), Value::Str("$42.00".into()));
    assert_eq!(dp1.get_value(my_double), Value::F64(42.0));
    assert_eq!(conv.convert_count.get(), 2);
    assert_eq!(conv.convert_back_count.get(), 1);
}

/// Check_TextDecorations_Binding
#[test]
fn check_text_decorations_binding() {
    use generated::text_decorations_binding::{TextDecorationsBinding, register};
    const NONE: Value = Value::Enum(0);
    const UNDERLINE: Value = Value::Enum(1);
    const STRIKETHROUGH: Value = Value::Enum(2);
    let q = queue();
    let page = activate_type(register()).unwrap();
    let sut = Page::component(&page)
        .unwrap()
        .downcast::<TextDecorationsBinding>()
        .unwrap();
    let context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    page.set_value(
        context,
        Value::Object(ExternalObjectReference::wrap(sut.clone())),
    )
    .unwrap();
    let _window = load(&page, &q);
    let decorations = PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS);
    assert_eq!(sut.text_block1.get_value(decorations), STRIKETHROUGH);
    assert_eq!(sut.text_block2.get_value(decorations), UNDERLINE);
    assert_eq!(sut.text_block3.get_value(decorations), STRIKETHROUGH);
    assert_eq!(sut.text_block4.get_value(decorations), NONE);
    assert_eq!(sut.text_block5.get_value(decorations), STRIKETHROUGH);
    assert_eq!(sut.text_block6.get_value(decorations), NONE);
    page.clear_value(context).unwrap();
}

// Uno IFrameworkElementHelper.FindName searches the loaded visual children
// across nested UserControl scopes. Prefer immediate matches, last child first.
fn find_name(element: &Object, name: &str) -> Option<Object> {
    let matches = |obj: &Object| {
        obj.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) == Value::Str(name.into())
    };
    if matches(element) {
        return Some(element.clone());
    }
    let children = || {
        (0..VisualTreeHelper::get_children_count(element))
            .rev()
            .filter_map(|i| VisualTreeHelper::get_child(element, i as i32))
    };
    children()
        .find(matches)
        .or_else(|| children().find_map(|c| find_name(&c, name)))
}

/// When_UserControl_WriteOnlyProperty_Binding
#[test]
fn when_user_control_write_only_property_binding() {
    use generated::user_control_write_only_property_user_control::UserControlWriteOnlyPropertyUserControl;
    let q = queue();
    uno_styling::ResourceDictionary::merge(
        &uno_styling::Application::resources(),
        &uno_theme_fluent::install().unwrap(),
    )
    .unwrap();
    let sut = activate_type(generated::user_control_write_only_property::register()).unwrap();
    let _window = load(&sut, &q);
    let text_block = find_name(&sut, "TextDisplay").unwrap();
    assert_eq!(text_block.type_index(), TypeIndex(TYPE_TEXTBLOCK));
    let uc02 = Page::component(&find_name(&sut, "uc02").unwrap())
        .unwrap()
        .downcast::<UserControlWriteOnlyPropertyUserControl>()
        .unwrap();
    assert_eq!(
        TextBlock::text(&text_block),
        Value::Str("Hello, World!".into())
    );
    uc02.set_text("Test");
    assert_eq!(TextBlock::text(&text_block), Value::Str("Test".into()));
}
