//! The upstream flyout and menu rows that need a page, a binding or `ContextFlyout`, with the
//! Fluent templates (CTRL-02; plan 11-09).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyout_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::automation::uia_pattern_provider::{PATTERN_INVOKE, PATTERN_SCROLL, invoke};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer, window_root_children};
use uno_element::live_tree::is_live;
use uno_element::{
    Border, Button, ContentControl, EventIndex, Flyout, FlyoutBase, FlyoutBaseClosingEventArgs,
    FlyoutPresenter, FocusManager, FocusState, FrameworkElement, ItemCollection, MenuFlyout, Panel,
    Popup, StackPanel, TextBlock, UIElement, UIElementCollection, VisualTreeHelper,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_GOTFOCUS, PROP_BUTTON_FLYOUT, PROP_BUTTONBASE_COMMANDPARAMETER,
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_ISENABLED, PROP_FLYOUT_CONTENT,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_RESOURCES, PROP_MENUFLYOUTITEM_TEXT,
    PROP_SCROLLVIEWER_EXTENTHEIGHT, PROP_SCROLLVIEWER_VIEWPORTHEIGHT, PROP_UIELEMENT_CONTEXTFLYOUT,
    TYPE_BUTTON, TYPE_SCROLLVIEWER,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{DependencyObject, Value};
use uno_styling::{ResourceDictionary, ResourceKey};
use uno_xaml::uno_binding::binding_expression::set_binding;
use uno_xaml::uno_binding::{
    BindableObject, Binding, ExternalObjectReference, PropertyChangeFn, SourceError,
};

type Element = Strong<DependencyObject>;

const NAMESPACES: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
const WINDOW: (f32, f32) = (800.0, 600.0);

// ---- helpers ----

fn set(object: &DependencyObject, property: u32, value: Value) {
    object
        .set_value(PropertyIndex(property), value)
        .expect("set");
}

fn get(object: &DependencyObject, property: u32) -> Value {
    object.get_value(PropertyIndex(property))
}

fn object(owner: &DependencyObject, property: u32) -> Element {
    match get(owner, property) {
        Value::Object(object) => object,
        other => panic!("expected an object, got {other:?}"),
    }
}

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

fn named(root: &Element, name: &str) -> Element {
    FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("no {name}"))
}

fn button(content: &str) -> Element {
    let button = Button::create();
    ContentControl::set_content(&button, text(content)).expect("Content");
    button
}

fn append_child(panel: &Element, child: &Element) {
    let children = Panel::children(panel).expect("Children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
}

fn window(content: &Element) -> HeadlessHost {
    let mut host = HeadlessHost::new(WINDOW.0, WINDOW.1, 1.0).expect("headless host");
    support::install_fluent();
    host.set_content(content.clone()).expect("content");
    host.run_until_idle().expect("the page settles");
    host
}

/// `ButtonAutomationPeer.Invoke`, and what `RaiseClick` does upstream.
fn invoke(host: &mut HeadlessHost, button: &Element) {
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(button).expect("the peer");
    let pattern = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE)
        .expect("GetPattern")
        .expect("Invoke");
    invoke::invoke(&pattern).expect("Invoke");
    host.run_until_idle().expect("idle");
}

fn show_at(host: &mut HeadlessHost, flyout: &Element, target: &Element) {
    FlyoutBase::show_at(flyout, target).expect("ShowAt");
    host.run_until_idle().expect("idle");
    assert!(FlyoutBase::is_open(flyout), "ShowAt");
}

fn descendant(root: &Element, type_index: u32) -> Option<Element> {
    (0..VisualTreeHelper::get_children_count(root)).find_map(|index| {
        let child = VisualTreeHelper::get_child(root, index as i32)?;
        if child.type_index() == TypeIndex(type_index) {
            return Some(child);
        }
        descendant(&child, type_index)
    })
}

/// A view model with named fields (`INotifyPropertyChanged`).
#[derive(Default)]
struct ViewModel {
    fields: RefCell<Vec<(String, Value)>>,
    subscribers: RefCell<Vec<(u64, String, PropertyChangeFn, *mut c_void)>>,
    next_token: Cell<u64>,
}

impl ViewModel {
    fn with(fields: &[(&str, Value)]) -> Rc<Self> {
        let model = Self::default();
        for (name, value) in fields {
            model.set(name, value.clone()).expect("a field");
        }
        Rc::new(model)
    }

    fn wrap(self: &Rc<Self>) -> Value {
        Value::Object(ExternalObjectReference::wrap(self.clone()))
    }
}

impl BindableObject for ViewModel {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        let fields = self.fields.borrow();
        let field = fields.iter().find(|(field, _)| field == name);
        Ok(field.map(|(_, value)| value.clone()))
    }

    fn set(&self, name: &str, value: Value) -> Result<(), SourceError> {
        self.fields.borrow_mut().retain(|(field, _)| field != name);
        self.fields.borrow_mut().push((name.into(), value));
        let subscribers = self.subscribers.borrow().clone();
        for (_, _, callback, ctx) in subscribers.iter().filter(|(_, field, ..)| field == name) {
            callback(*ctx);
        }
        Ok(())
    }

    fn subscribe(&self, name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64 {
        let token = self.next_token.get() + 1;
        self.next_token.set(token);
        let subscriber = (token, name.into(), callback, ctx);
        self.subscribers.borrow_mut().push(subscriber);
        token
    }

    fn unsubscribe(&self, _: &str, token: u64) {
        self.subscribers.borrow_mut().retain(|(t, ..)| *t != token);
    }
}

// ---- Given_Flyout: bindings ----

/// `CreateFlyoutWithBinding`: a TextBlock bound to the data context and `buttons` whose
/// `CommandParameter` is bound to the flyout.
fn flyout_with_binding(buttons: &[&str]) -> (Element, Element) {
    let flyout = support::load(&format!(
        r#"<Flyout {NAMESPACES}>
    <Flyout.FlyoutPresenterStyle>
        <Style TargetType="FlyoutPresenter">
            <Setter Property="Padding" Value="0" />
            <Setter Property="MinWidth" Value="0" />
            <Setter Property="MinHeight" Value="0" />
            <Setter Property="BorderThickness" Value="0" />
        </Style>
    </Flyout.FlyoutPresenterStyle>
    <StackPanel><TextBlock Text="{{Binding}}" /></StackPanel>
</Flyout>"#
    ));
    let content = object(&flyout, PROP_FLYOUT_CONTENT);
    for name in buttons {
        let button = button(name);
        let binding = Binding::create();
        Binding::set_source(&binding, Value::Object(flyout.clone())).expect("Source");
        let parameter = PropertyIndex(PROP_BUTTONBASE_COMMANDPARAMETER);
        set_binding(&button, parameter, &binding);
        append_child(&content, &button);
    }
    (flyout, content)
}

fn first_text(panel: &Element) -> Value {
    let children = Panel::children(panel).expect("Children");
    match UIElementCollection::get_at(&children, 0) {
        Ok(Value::Object(block)) => TextBlock::text(&block),
        other => panic!("no TextBlock: {other:?}"),
    }
}

#[test]
fn test_flyout_binding() {
    let (flyout, content) = flyout_with_binding(&["Button B"]);
    let owner = button("Button A");
    set(&owner, PROP_BUTTON_FLYOUT, Value::Object(flyout));
    set(
        &owner,
        PROP_FRAMEWORKELEMENT_DATACONTEXT,
        text("My Data Context"),
    );
    let mut host = window(&owner);
    invoke(&mut host, &owner);
    assert!(is_live(&content), "WaitForLoaded");
    assert_eq!(first_text(&content), text("My Data Context"));
}

#[test]
fn when_loaded_and_unloaded_check_binding() {
    let (flyout, content) = flyout_with_binding(&["Button A", "Button B", "Button C", "Button D"]);
    let border = Border::create();
    set(
        &border,
        PROP_FRAMEWORKELEMENT_DATACONTEXT,
        text("My Data Context"),
    );
    let owner = button("Main Button");
    set(&owner, PROP_BUTTON_FLYOUT, Value::Object(flyout.clone()));
    Border::set_child(&border, Some(&owner)).expect("Border.Child");
    let mut host = window(&border);
    invoke(&mut host, &owner);
    assert!(is_live(&content), "WaitForLoaded");
    FlyoutBase::hide(&flyout);
    host.run_until_idle().expect("idle");

    Border::set_child(&border, None).expect("Border.Child");
    host.run_until_idle().expect("idle");
    set(
        &border,
        PROP_FRAMEWORKELEMENT_DATACONTEXT,
        text("A New Context"),
    );
    Border::set_child(&border, Some(&owner)).expect("Border.Child");
    host.run_until_idle().expect("idle");
    invoke(&mut host, &owner);
    assert!(is_live(&content), "WaitForLoaded");
    assert_eq!(first_text(&content), text("A New Context"));
}

/// `When_PlacementTarget_Binding.xaml`.
const PLACEMENT_TARGET_BINDING: &str = r#"
    <Page.Resources>
        <MenuFlyout x:Key="contextFlyout" x:Name="contextFlyout" Placement="LeftEdgeAlignedTop">
            <MenuFlyoutItem x:Name="ctxMenuFirst" Text="First" IsHitTestVisible="False" />
            <MenuFlyoutSeparator />
            <MenuFlyoutItem x:Name="ctxMenuSecond" Text="Second" />
        </MenuFlyout>
    </Page.Resources>
    <Grid>
        <Button x:Name="myButton" Content="{Binding}" />
    </Grid>"#;

#[test]
fn when_placement_target_binding() {
    let page = support::load(&format!(
        "<Page {NAMESPACES}>{PLACEMENT_TARGET_BINDING}</Page>"
    ));
    let mut host = window(&page);
    let button = named(&page, "myButton");
    // Upstream reads the field that the compiler generates for the resource's x:Name.
    let resources = object(&page, PROP_FRAMEWORKELEMENT_RESOURCES);
    let key = ResourceKey::string("contextFlyout");
    let Some(Value::Object(flyout)) = ResourceDictionary::lookup_own(&resources, &key) else {
        panic!("no contextFlyout");
    };
    set(&page, PROP_FRAMEWORKELEMENT_DATACONTEXT, Value::I32(42));
    assert_eq!(get(&button, PROP_CONTENTCONTROL_CONTENT), Value::I32(42));

    show_at(&mut host, &flyout, &button);
    assert_eq!(get(&button, PROP_CONTENTCONTROL_CONTENT), Value::I32(42));
    FlyoutBase::hide(&flyout);
}

/// The second headless window opens while the first is still there, as upstream. The dispatcher
/// is then the second window's, so the first cannot run any more.
#[test]
fn when_shared_context_flyout_opened_in_second_window() {
    let flyout = support::load(&format!(
        r#"<Flyout {NAMESPACES}><TextBlock Text="Shared" /></Flyout>"#
    ));
    let mut hosts = Vec::new();
    for name in ["W1", "W2"] {
        let button = button(name);
        let shared = Value::Object(flyout.clone());
        set(&button, PROP_UIELEMENT_CONTEXTFLYOUT, shared);
        let mut host = window(&button);
        show_at(&mut host, &flyout, &button);
        assert!(
            FlyoutBase::is_open(&flyout),
            "Flyout should be open in {name}"
        );
        let popups = VisualTreeHelper::get_open_popups(host.content_root());
        assert_eq!(popups.len(), 1, "the popup is in {name}");
        FlyoutBase::hide(&flyout);
        host.run_until_idle().expect("idle");
        hosts.push(host);
    }
}

#[test]
fn when_button_context_flyout_xaml_root() {
    let flyout = Flyout::create();
    let button = button("Asd");
    set(&button, PROP_UIELEMENT_CONTEXTFLYOUT, Value::Object(flyout.clone()));
    let _host = window(&button);
    let expected = UIElement::xaml_root(&button);
    assert!(expected.is_some(), "the button is in the window");
    assert!(FlyoutBase::xaml_root(&flyout) == expected);
}

/// The owner of a `ContextFlyout` follows the property as the one of `Button.Flyout` does: a
/// replaced or cleared flyout has none, a shared one has the element that was set last, and the
/// link keeps neither side alive.
#[test]
fn a_context_flyout_has_the_xaml_root_of_its_last_owner_only() {
    let page = StackPanel::create();
    let (first, second) = (Border::create(), Border::create());
    append_child(&page, &first);
    append_child(&page, &second);
    let _host = window(&page);
    let root = UIElement::xaml_root(&page);
    assert!(root.is_some());
    let flyout = |element: &Element, flyout: &Element| {
        set(element, PROP_UIELEMENT_CONTEXTFLYOUT, Value::Object(flyout.clone()));
    };

    let (old, new) = (Flyout::create(), Flyout::create());
    flyout(&first, &old);
    assert!(FlyoutBase::xaml_root(&old) == root);
    flyout(&first, &new);
    assert!(FlyoutBase::xaml_root(&old).is_none(), "replaced");
    assert!(FlyoutBase::xaml_root(&new) == root);
    first.clear_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)).expect("ClearValue");
    assert!(FlyoutBase::xaml_root(&new).is_none(), "cleared");

    let detached = Border::create();
    flyout(&detached, &new);
    assert!(FlyoutBase::xaml_root(&new).is_none(), "its owner is in no window");
    flyout(&second, &new);
    assert!(FlyoutBase::xaml_root(&new) == root, "shared: the last owner");

    let weak_owner = detached.downgrade();
    flyout(&detached, &old);
    drop(detached);
    assert!(weak_owner.upgrade().is_none(), "the flyout keeps its owner alive");
    assert!(FlyoutBase::xaml_root(&old).is_none());
    let weak_flyout = old.downgrade();
    drop(old);
    assert!(weak_flyout.upgrade().is_none(), "the link keeps the flyout alive");
}

// ---- Given_Flyout: placement ----

fn on_screen(element: &Element) -> (f64, f64, f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    let (x, y) = (matrix.offset_x, matrix.offset_y);
    (x, y, x + f64::from(size.width), y + f64::from(size.height))
}

#[test]
fn when_flyout_fits_on_no_side_then_resized_inside_window() {
    let (width, height) = (f64::from(WINDOW.0), f64::from(WINDOW.1));
    let flyout = support::load(&format!(
        r#"<Flyout {NAMESPACES} Placement="Top">
    <Flyout.FlyoutPresenterStyle>
        <Style TargetType="FlyoutPresenter"><Setter Property="MaxHeight" Value="{}" /></Style>
    </Flyout.FlyoutPresenterStyle>
    <Border Width="200" Height="{}" Background="Tomato" />
</Flyout>"#,
        height * 2.0,
        height * 1.5
    ));
    let button = support::load(&format!(
        r#"<Button {NAMESPACES} Content="Open" HorizontalAlignment="Stretch" VerticalAlignment="Center" />"#
    ));
    let mut host = window(&button);
    show_at(&mut host, &flyout, &button);

    let content = object(&flyout, PROP_FLYOUT_CONTENT);
    let presenter = std::iter::successors(Some(content), |element| {
        VisualTreeHelper::get_parent(element)
    })
    .find(|element| FlyoutPresenter::is_flyout_presenter(element))
    .expect("the flyout presenter");
    let (left, top, right, bottom) = on_screen(&presenter);
    let (_, button_top, _, button_bottom) = on_screen(&button);
    assert!(
        top >= -0.5 && bottom <= height + 0.5 && left >= -0.5 && right <= width + 0.5,
        "The flyout ({left}, {top}, {right}, {bottom}) was not shrunk inside the window"
    );
    assert!(
        bottom <= button_top + 0.5 || top >= button_bottom - 0.5,
        "The flyout ({top} to {bottom}) is not next to its button ({button_top} to {button_bottom})"
    );

    let viewer = descendant(&presenter, TYPE_SCROLLVIEWER).expect("the presenter's ScrollViewer");
    let (Value::F64(extent), Value::F64(viewport)) = (
        get(&viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT),
        get(&viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT),
    ) else {
        panic!("no extent or viewport");
    };
    assert!(
        extent > viewport + 1.0,
        "The flyout content must scroll once shrunk: extent {extent}, viewport {viewport}"
    );
}

// ---- closing: focus and nested flyouts ----

thread_local! {
    static KEEP_OPENING: Cell<bool> = const { Cell::new(true) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static FLYOUTS: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn open_on_got_focus(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    LOG.with_borrow_mut(|log| log.push("host got focus".into()));
    let (flyout, target) = FLYOUTS.with_borrow(|slots| (slots[0].clone(), slots[1].clone()));
    if !FlyoutBase::is_open(&flyout) && KEEP_OPENING.get() {
        FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    }
}

extern "C" fn log_opened(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    LOG.with_borrow_mut(|log| log.push("opened".into()));
}

extern "C" fn log_closed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    LOG.with_borrow_mut(|log| log.push("closed".into()));
}

/// Upstream's `When_Open_In_GotFocus` without its last step. There the owner's handler still finds
/// the flyout open when the focus comes back, which is so in Uno only: `IsOpen` is that of the
/// popup (FlyoutBase_partial.cpp:3989-3999), so in WinUI and here the handler would open it again.
/// The focus goes to the element that had it and not to the first button of the page.
#[test]
fn a_flyout_opened_in_got_focus_takes_the_focus_and_gives_it_back() {
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(button("Test"))).expect("Flyout.Content");
    let owner = button("Asd");
    set(&owner, PROP_BUTTON_FLYOUT, Value::Object(flyout.clone()));
    let unfocus = Button::create();
    let container = StackPanel::create();
    append_child(&container, &unfocus);
    append_child(&container, &owner);
    let mut host = window(&container);
    assert!(UIElement::focus(&unfocus, FocusState::Programmatic));
    host.run_until_idle().expect("idle");

    FLYOUTS.with_borrow_mut(|slots| *slots = vec![flyout.clone(), owner.clone()]);
    UIElement::add_handler(
        &owner,
        EventIndex(EVENT_UIELEMENT_GOTFOCUS),
        open_on_got_focus,
        std::ptr::null_mut(),
        None,
        false,
    );
    FlyoutBase::add_opened_handler(&flyout, log_opened, std::ptr::null_mut(), None);
    FlyoutBase::add_closed_handler(&flyout, log_closed, std::ptr::null_mut(), None);
    assert!(UIElement::focus(&owner, FocusState::Programmatic));
    host.run_until_idle().expect("idle");
    assert_eq!(LOG.take(), ["host got focus", "opened"]);
    let root = UIElement::xaml_root(&owner).expect("XamlRoot");
    let focused = FocusManager::get_focused_element(&root).expect("a focused element");
    assert!(!focused.ptr_eq(&owner), "the flyout took the focus");

    KEEP_OPENING.set(false);
    FlyoutBase::hide(&flyout);
    host.run_until_idle().expect("idle");
    assert_eq!(LOG.take(), ["closed", "host got focus"]);
    let focused = FocusManager::get_focused_element(&root).expect("a focused element");
    assert!(focused.ptr_eq(&owner), "the focus went back to the owner");
    assert!(!FlyoutBase::is_open(&flyout));
}

fn log_nested(event: &str, ctx: *mut c_void, cancel: Option<bool>) {
    let name = |value: bool| if value { "True" } else { "False" };
    let flyouts = FLYOUTS.with_borrow(Clone::clone);
    let mut parts = vec![format!("{event}{}", ctx as usize)];
    parts.extend(
        flyouts
            .iter()
            .map(|flyout| name(FlyoutBase::is_open(flyout)).to_string()),
    );
    let root = FlyoutBase::xaml_root(&flyouts[0]).expect("XamlRoot");
    let popups = VisualTreeHelper::get_open_popups_for_xaml_root(&root);
    let open: Vec<_> = popups
        .iter()
        .map(|popup| name(Popup::is_open(popup)))
        .collect();
    parts.push(open.join(" "));
    parts.extend(cancel.map(|cancel| name(cancel).to_string()));
    LOG.with_borrow_mut(|log| log.push(parts.join(" ")));
}

extern "C" fn nested_closing(ctx: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
    let cancel = args
        .payload::<FlyoutBaseClosingEventArgs>()
        .map(FlyoutBaseClosingEventArgs::cancel);
    log_nested("closing", ctx, cancel);
}

extern "C" fn nested_closed(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    log_nested("closed", ctx, None);
}

/// Upstream's `When_Opening_And_Closing_Nested_Flyouts` up to the first `Closed`: each flyout
/// hides its child first (FlyoutBase_partial.cpp:1207-1223), so every `Closing` comes while all
/// five are open. What upstream expects after that differs between its own platforms.
#[test]
fn hiding_a_flyout_first_hides_the_flyouts_opened_from_it() {
    let flyouts: Vec<_> = (0..5).map(|_| Flyout::create()).collect();
    let buttons: Vec<_> = (1..=5).map(|n| button(&format!("button{n}"))).collect();
    for (index, flyout) in flyouts.iter().enumerate() {
        set(
            &buttons[index],
            PROP_BUTTON_FLYOUT,
            Value::Object(flyout.clone()),
        );
        let content = match buttons.get(index + 1) {
            Some(button) => button.clone(),
            None => support::load(&format!(r#"<TextBox {NAMESPACES} Text="text" />"#)),
        };
        Flyout::set_content(flyout, Value::Object(content)).expect("Flyout.Content");
        let ctx = std::ptr::without_provenance_mut(index + 1);
        FlyoutBase::add_closing_handler(flyout, nested_closing, ctx, None);
        FlyoutBase::add_closed_handler(flyout, nested_closed, ctx, None);
    }
    FLYOUTS.with_borrow_mut(|slots| *slots = flyouts.clone());
    let mut host = window(&buttons[0]);
    for (flyout, button) in flyouts.iter().zip(&buttons) {
        FlyoutBase::show_at(flyout, button).expect("ShowAt");
        host.pump_frames(5).expect("frames");
    }
    FlyoutBase::hide(&flyouts[0]);
    host.pump_frames(5).expect("frames");
    let log = LOG.take();
    let all_open = ["True"; 10].join(" ");
    let closing: Vec<_> = (1..=5)
        .map(|n| format!("closing{n} {all_open} False"))
        .collect();
    assert_eq!(log[..5], closing);
    let closed: Vec<_> = log[5..].iter().map(|line| &line[..7]).collect();
    assert_eq!(
        closed,
        ["closed5", "closed4", "closed3", "closed2", "closed1"]
    );
    assert!(VisualTreeHelper::get_open_popups(host.content_root()).is_empty());
}

// ---- Given_MenuFlyout ----

fn menu_item(menu: &Element, index: u32) -> Element {
    match ItemCollection::get_at(&MenuFlyout::items(menu), index) {
        Ok(Value::Object(item)) => item,
        other => panic!("no item {index}: {other:?}"),
    }
}

/// `When_MenuFlyout_DataContext_Changes_In_Opening.xaml`; its `Opening` handler is empty.
const SHARED_FLYOUT: &str = r#"
    <UserControl.Resources>
        <MenuFlyout x:Key="sharedFlyout">
            <MenuFlyoutItem Text="{Binding Text}" />
        </MenuFlyout>
    </UserControl.Resources>
    <StackPanel>
        <Button x:Name="btn" Content="1" Flyout="{StaticResource sharedFlyout}" />
        <Button x:Name="btn2" Content="2" Flyout="{StaticResource sharedFlyout}" />
    </StackPanel>"#;

#[test]
fn when_menu_flyout_data_context_changes_in_opening() {
    let control = support::load(&format!(
        "<UserControl {NAMESPACES}>{SHARED_FLYOUT}</UserControl>"
    ));
    for (name, value) in [("btn", "1"), ("btn2", "2")] {
        let model = ViewModel::with(&[("Text", text(value))]);
        let button = named(&control, name);
        set(&button, PROP_FRAMEWORKELEMENT_DATACONTEXT, model.wrap());
    }
    let mut host = window(&control);
    let button = descendant(&control, TYPE_BUTTON).expect("the first Button");
    let flyout = object(&button, PROP_BUTTON_FLYOUT);
    show_at(&mut host, &flyout, &button);
    let item = menu_item(&flyout, 0);
    assert_eq!(get(&item, PROP_MENUFLYOUTITEM_TEXT), text("1"));
    FlyoutBase::hide(&flyout);
}

/// `Flyout_ToggleMenu_IsEnabled.xaml`.
const TOGGLE_MENU: &str = r#"
    <StackPanel Orientation="Vertical" Spacing="10" Margin="10">
        <Button FontSize="24" Content="Click me">
            <Button.Flyout>
                <MenuFlyout Placement="Bottom">
                    <ToggleMenuFlyoutItem
                        IsChecked="{x:Bind ViewModel.IsChecked1, Mode=OneWay}"
                        IsEnabled="{x:Bind ViewModel.AreItemsEnabled, Mode=OneWay}"
                        Text="Toggle 1" />
                    <ToggleMenuFlyoutItem
                        IsChecked="{x:Bind ViewModel.IsChecked2, Mode=OneWay}"
                        IsEnabled="{x:Bind ViewModel.AreItemsEnabled, Mode=OneWay}"
                        Text="Toggle 2" />
                    <ToggleMenuFlyoutItem
                        IsChecked="{x:Bind ViewModel.IsChecked3, Mode=OneWay}"
                        IsEnabled="{x:Bind ViewModel.AreItemsEnabled, Mode=OneWay}"
                        Text="Toggle 3" />
                    <MenuFlyoutItem
                        Text="Basic item 1"
                        IsEnabled="{x:Bind ViewModel.AreItemsEnabled, Mode=OneWay}" />
                    <MenuFlyoutItem
                        Text="Basic item 2"
                        IsEnabled="{x:Bind ViewModel.AreItemsEnabled, Mode=OneWay}" />
                </MenuFlyout>
            </Button.Flyout>
            <ToolTipService.ToolTip>
                <ToolTip Content="View" />
            </ToolTipService.ToolTip>
        </Button>
        <CheckBox IsChecked="{x:Bind ViewModel.AreItemsEnabled, Mode=OneWay}" Content="Enabled?" />
    </StackPanel>"#;

/// The page has no code-behind here, and `x:Bind` needs compiled markup, so its bindings are
/// `{Binding}` to the same view model.
fn toggle_menu_page() -> Element {
    let page = TOGGLE_MENU.replace("{x:Bind ViewModel.", "{Binding ");
    support::load(&format!("<Page {NAMESPACES}>{page}</Page>"))
}

#[test]
fn when_toggle_is_enabled_via_binding() {
    let page = toggle_menu_page();
    let model = ViewModel::with(&[
        ("AreItemsEnabled", Value::Bool(false)),
        ("IsChecked1", Value::Bool(false)),
        ("IsChecked2", Value::Bool(false)),
        ("IsChecked3", Value::Bool(false)),
    ]);
    set(&page, PROP_FRAMEWORKELEMENT_DATACONTEXT, model.wrap());
    let mut host = window(&page);
    let button = descendant(&page, TYPE_BUTTON).expect("the Button");
    let menu = object(&button, PROP_BUTTON_FLYOUT);
    for expected in [false, true, false] {
        model
            .set("AreItemsEnabled", Value::Bool(expected))
            .expect("ViewModel.AreItemsEnabled");
        invoke(&mut host, &button);
        let popups = VisualTreeHelper::get_open_popups(host.content_root());
        assert!(!popups.is_empty(), "a popup is open");
        for index in 0..5 {
            let enabled = get(&menu_item(&menu, index), PROP_CONTROL_ISENABLED);
            assert_eq!(enabled, Value::Bool(expected), "item {index}");
        }
        Popup::set_is_open(&popups[0], false).expect("IsOpen");
        host.run_until_idle().expect("idle");
    }
}

// ---- automation ----

/// The Fluent menu template puts the items in a `ScrollViewer`: the items are the menu's own
/// children, and the scrolling is the menu's Scroll pattern (`ItemsControlAutomationPeer::
/// GetPatternCore`, ItemsControlAutomationPeer_Partial.cpp:122-181). `x:Name` in markup is the
/// automation id of the flyout.
#[test]
fn a_fluent_menu_has_its_items_as_children_and_the_scroll_pattern() {
    let page = support::load(&format!(
        r#"<Page {NAMESPACES}>
            <StackPanel>
                <Button x:Name="host">
                    <Button.Flyout>
                        <MenuFlyout x:Name="EditMenu">
                            <MenuFlyoutItem Text="Cut" />
                            <MenuFlyoutSeparator />
                            <MenuFlyoutItem Text="Paste" />
                        </MenuFlyout>
                    </Button.Flyout>
                </Button>
                <ListView x:Name="list">
                    <ListViewItem Content="One" />
                </ListView>
            </StackPanel>
        </Page>"#
    ));
    let mut host = window(&page);
    let button = named(&page, "host");
    show_at(&mut host, &object(&button, PROP_BUTTON_FLYOUT), &button);

    let popups: Vec<Element> = window_root_children(host.content_root())
        .into_iter()
        .filter(|peer| AutomationPeer::get_class_name(peer).expect("class") == "Popup")
        .collect();
    assert_eq!(popups.len(), 1);
    let contents = AutomationPeer::get_children(&popups[0]).expect("GetChildren");
    let [menu] = &contents[..] else { panic!("one menu, got {}", contents.len()) };
    assert_eq!(AutomationPeer::get_class_name(menu).expect("class"), "MenuFlyout");
    assert_eq!(AutomationPeer::get_automation_id(menu).expect("id"), "EditMenu");
    let names: Vec<String> = AutomationPeer::get_children(menu)
        .expect("GetChildren")
        .iter()
        .map(|item| AutomationPeer::get_name(item).expect("Name"))
        .collect();
    assert_eq!(names, ["Cut", "Paste"]);

    let list = FrameworkElementAutomationPeer::create_peer_for_element(&named(&page, "list")).expect("the peer");
    for peer in [menu, &list] {
        let scroll = AutomationPeer::get_pattern(peer, PATTERN_SCROLL).expect("GetPattern").expect("Scroll");
        let viewer = FrameworkElementAutomationPeer::owner(&scroll).expect("the ScrollViewer");
        assert_eq!(viewer.type_index(), TypeIndex(TYPE_SCROLLVIEWER));
    }
}
