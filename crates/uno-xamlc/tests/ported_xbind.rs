//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.TwoWay.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/TextDecorationsBinding.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/TextBox_XBind_TwoWay_Null_ViewModel.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/When_TwoWay_Text_Binding.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/UserControl_WriteOnlyProperty.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/UserControl_WriteOnlyProperty_UserControl.xaml.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/IFrameworkElement.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.TwoWay.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/Given_UserControl.cs

#[path = "fixtures/xbind_templates/TextDecorationsBinding.xaml.rs"]
mod decorations;
pub use decorations::TextDecorationsBindingCode;
#[path = "generated/xbind_templates/mod.rs"]
pub mod generated;
#[path = "fixtures/xbind_templates/TextBox_XBind_TwoWay_Null_ViewModel.xaml.rs"]
mod null_view_model;
#[path = "fixtures/xbind_templates/UserControl_WriteOnlyProperty_UserControl.xaml.rs"]
mod write_only;
pub use null_view_model::TextBoxXBindTwoWayNullViewModelCode;
#[path = "fixtures/xbind_templates/When_TwoWay_Text_Binding.xaml.rs"]
mod two_way_text;
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    rc::Rc,
};
pub use two_way_text::{Vm, WhenTwoWayTextBindingCode};
use uno_base::Strong;
use uno_binding::{
    BindableObject, ExternalObjectReference, PropertyChangeFn, SourceError, UpdateSourceTrigger,
    ValueConverter, ValueConverterObject,
};
use uno_dispatch::DispatcherQueue;
use uno_element::{
    ContentRoot, FocusManager, FocusState, Page, TextBlock, UIElement, VisualTreeHelper,
    activate_type,
};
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
    let page = activate_type(register()).unwrap();
    let component = Page::component(&page)
        .unwrap()
        .downcast::<TwoWayConverter>()
        .unwrap();
    // ApplyXBind.
    component.update_bindings();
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

fn merge_theme() {
    uno_styling::ResourceDictionary::merge(
        &uno_styling::Application::resources(),
        &uno_theme_fluent::install().unwrap(),
    )
    .unwrap();
}

const TEXT: PropertyIndex = PropertyIndex(PROP_TEXTBOX_TEXT);

fn set_text(text_box: &Object, text: &str) {
    text_box.set_value(TEXT, Value::Str(text.into())).unwrap();
}

/// When_XBind_TwoWay_PropertyChanged_ViewModel_Nulled
#[test]
fn when_xbind_two_way_property_changed_view_model_nulled() {
    use generated::text_box_x_bind_two_way_null_view_model::{
        TextBoxXBindTwoWayNullViewModel, register,
    };
    let q = queue();
    merge_theme();
    let sut = activate_type(register()).unwrap();
    let page = Page::component(&sut)
        .unwrap()
        .downcast::<TextBoxXBindTwoWayNullViewModel>()
        .unwrap();
    let _window = load(&sut, &q);
    let view_model = page.get_view_model().unwrap();
    let vm_text = property_by_name(view_model.type_index(), "Text").unwrap();

    set_text(&page.text_box, "Something");
    assert_eq!(
        view_model.get_value(vm_text),
        Value::Str("Something".into())
    );

    // A plain assignment: the upstream property raises no change notification.
    page.code.borrow_mut().view_model = None;
    page.update_bindings();

    set_text(&page.text_box, "Something else");
    assert_eq!(
        page.text_box.get_value(TEXT),
        Value::Str("Something else".into())
    );
    assert_eq!(
        view_model.get_value(vm_text),
        Value::Str("Something".into()),
        "The detached ViewModel must not receive updates."
    );
}

/// The `VM` class of When_TwoWay_Text_Binding.xaml.cs, as a `{Binding}` source.
struct BindingVm {
    vm_property: RefCell<Value>,
    set_count: Rc<Cell<usize>>,
    subscribers: RefCell<Vec<(u64, PropertyChangeFn, *mut c_void)>>,
}

impl BindableObject for BindingVm {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok((name == "VMProperty").then(|| self.vm_property.borrow().clone()))
    }
    fn set(&self, _: &str, value: Value) -> Result<(), SourceError> {
        *self.vm_property.borrow_mut() = value;
        self.set_count.set(self.set_count.get() + 1);
        let subscribers = self.subscribers.borrow().clone();
        for (_, callback, ctx) in subscribers {
            callback(ctx);
        }
        Ok(())
    }
    fn subscribe(&self, _: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64 {
        let mut subscribers = self.subscribers.borrow_mut();
        let token = subscribers.last().map_or(1, |s| s.0 + 1);
        subscribers.push((token, callback, ctx));
        token
    }
    fn unsubscribe(&self, _: &str, token: u64) {
        self.subscribers.borrow_mut().retain(|s| s.0 != token);
    }
}

#[test]
fn when_two_way_text_binding() {
    use UpdateSourceTrigger::*;
    for (trigger, x_bind, sets) in [
        (Default, false, 2),
        (PropertyChanged, false, 2),
        (Explicit, false, 0),
        (LostFocus, false, 2),
        (Default, true, 1),
        (LostFocus, true, 1),
    ] {
        let case = format!("{trigger:?}, x:Bind {x_bind}");
        assert_eq!(two_way_text_case(trigger, x_bind), sets, "{case}");
    }
}

/// Runs one data row and returns how often the source was set.
fn two_way_text_case(trigger: UpdateSourceTrigger, x_bind: bool) -> usize {
    use generated::when_two_way_text_binding::{WhenTwoWayTextBinding, register};
    let case = format!("{trigger:?}, x:Bind {x_bind}");
    // Declared before the page, so that it is dropped after it.
    let sets = Rc::new(Cell::new(0));
    let q = queue();
    merge_theme();
    let page = activate_type(register()).unwrap();
    let sut = Page::component(&page)
        .unwrap()
        .downcast::<WhenTwoWayTextBinding>()
        .unwrap();
    let tb = match (trigger, x_bind) {
        (UpdateSourceTrigger::Default, false) => &sut.tb_two_way_trigger_default,
        (UpdateSourceTrigger::PropertyChanged, false) => &sut.tb_two_way_trigger_property_changed,
        (UpdateSourceTrigger::Explicit, false) => &sut.tb_two_way_trigger_explicit,
        (UpdateSourceTrigger::LostFocus, false) => &sut.tb_two_way_trigger_lost_focus,
        (UpdateSourceTrigger::Default, true) => &sut.tb_two_way_trigger_default_x_bind,
        (UpdateSourceTrigger::LostFocus, true) => &sut.tb_two_way_trigger_lost_focus_x_bind,
        _ => unreachable!("{case}"),
    };
    if x_bind {
        // The view model is a plain struct, replaced through its setter on every write.
        extern "C" fn count(ctx: *mut c_void) {
            // SAFETY: `ctx` is the `sets` cell, which outlives the page.
            let sets = unsafe { &*ctx.cast::<Cell<usize>>() };
            sets.set(sets.get() + 1);
        }
        sut.subscribe("vm_for_x_bind", count, Rc::as_ptr(&sets) as *mut c_void);
    } else {
        let vm = Rc::new(BindingVm {
            vm_property: RefCell::new(Value::Null),
            set_count: sets.clone(),
            subscribers: RefCell::default(),
        });
        tb.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
            Value::Object(ExternalObjectReference::wrap(vm)),
        )
        .unwrap();
    }
    let _window = load(&page, &q);
    let root = UIElement::xaml_root(&page).unwrap();
    let focused = |element: &Object| {
        FocusManager::get_focused_element(&root).is_some_and(|f| f.ptr_eq(element))
    };
    let text = || tb.get_value(TEXT);
    let mut expected = 0;
    assert!(!focused(tb), "{case}");
    assert_eq!(sets.get(), expected, "{case}: loaded");
    assert_eq!(text(), Value::Str("".into()), "{case}");

    // Change text while not focused
    set_text(tb, "Hello");
    if trigger == UpdateSourceTrigger::PropertyChanged
        || (trigger != UpdateSourceTrigger::Explicit && !x_bind)
    {
        expected += 1;
    }
    assert_eq!(sets.get(), expected, "{case}: not focused");
    assert_eq!(text(), Value::Str("Hello".into()), "{case}");

    UIElement::focus(tb, FocusState::Programmatic);
    assert!(focused(tb), "{case}");

    // Change text while focused
    set_text(tb, "Hello2");
    if trigger == UpdateSourceTrigger::PropertyChanged {
        expected += 1;
    }
    assert_eq!(sets.get(), expected, "{case}: focused");
    assert_eq!(text(), Value::Str("Hello2".into()), "{case}");

    // To unfocus TextBox.
    UIElement::focus(&sut.dummy_button, FocusState::Programmatic);
    assert!(focused(&sut.dummy_button), "{case}");
    if matches!(
        trigger,
        UpdateSourceTrigger::Default | UpdateSourceTrigger::LostFocus
    ) {
        expected += 1;
    }
    q.pump(0).unwrap();
    assert_eq!(sets.get(), expected, "{case}: focus lost");
    assert_eq!(text(), Value::Str("Hello2".into()), "{case}");
    sets.get()
}
