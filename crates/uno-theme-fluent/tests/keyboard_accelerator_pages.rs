//! Upstream `KeyboardAcceleratorTests` rows that need XAML-loaded pages (G9, CTRL-02): keyboard
//! accelerators defined inside a `Button.Flyout` / `ContextFlyout` (`Flyout` content, `MenuFlyout`
//! items and sub-items), run through `support::load_page` in a headless window.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Button_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/components/KeyboardAccelerator/KeyboardAcceleratorUtility.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs
//!
//! Keys go through the host's input path with their modifier set, the way
//! `KeyboardHelper.PressKeySequence("$d$_ctrlscan#$d$_1...")` reaches the accelerator search.
//! Upstream's `EventTester.Wait()` asserts the event fired; `WaitForNoThrow` with a failing
//! handler asserts it did not. An `Invoked` left unhandled runs the owner's automation action
//! (`KeyboardAutomationInvoker`), which handles the key, so each accelerator fires exactly once.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::flyout_base::FlyoutBase;
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL;
use uno_element::{
    FocusState, FrameworkElement, KeyboardAccelerator, KeyboardAcceleratorCollection,
    KeyboardAcceleratorInvokedEventArgs, UIElement,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_BUTTON_FLYOUT, PROP_UIELEMENT_CONTEXTFLYOUT};
use uno_props::{DependencyObject, RoutedEventArgs, Value};

const PAGE: (f32, f32) = (400.0, 400.0);
const VK_1: u32 = 49;
const VK_2: u32 = 50;
const VK_3: u32 = 51;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Invoked {
    accelerator: usize,
    element: usize,
    handled_before: bool,
}

thread_local! {
    static INVOKED: RefCell<Vec<Invoked>> = const { RefCell::new(Vec::new()) };
}

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn take_invoked() -> Vec<Invoked> {
    INVOKED.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn on_invoked(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let invoked = args
        .payload::<KeyboardAcceleratorInvokedEventArgs>()
        .expect("KeyboardAcceleratorInvokedEventArgs payload");
    INVOKED.with(|log| {
        log.borrow_mut().push(Invoked {
            accelerator: addr(sender),
            element: invoked.element().map(|e| addr(e)).unwrap_or(0),
            handled_before: invoked.handled(),
        })
    });
}

fn watch(accelerator: &Strong<DependencyObject>) {
    KeyboardAccelerator::add_invoked_handler(accelerator, on_invoked, std::ptr::null_mut(), None);
}

fn named(root: &Strong<DependencyObject>, name: &str) -> Strong<DependencyObject> {
    FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("no {name}"))
}

fn first_accelerator(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    KeyboardAcceleratorCollection::get(&UIElement::keyboard_accelerators(element), 0)
        .expect("the element's first KeyboardAccelerator")
}

fn object(value: Value) -> Strong<DependencyObject> {
    match value {
        Value::Object(object) => object,
        other => panic!("expected an object, got {other:?}"),
    }
}

/// `PressKeySequence("$d$_ctrlscan#$d$_<key>#$u$_<key>#$u$_ctrlscan")`: the key down with Control
/// held, then its key up.
fn press_ctrl(host: &mut HeadlessHost, key: u32) {
    for kind in [InputKind::KeyDown, InputKind::KeyUp] {
        let event = InputEvent::new(kind, 1_000_000)
            .with_key(key, 0x02, 1)
            .with_modifiers(VIRTUAL_KEY_MODIFIER_CONTROL);
        host.input(&event).expect("key input");
    }
    host.run_until_idle().expect("idle");
}

fn focus(host: &mut HeadlessHost, element: &Strong<DependencyObject>) {
    assert!(UIElement::focus(element, FocusState::Keyboard), "EnsureFocusAsync");
    host.run_until_idle().expect("idle");
}

#[test]
fn verify_button_flyout_can_invoke_accelerators_defined_on_flyout_content() {
    let xaml = r#"<StackPanel xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
        <Button x:Name='focusButton1' Content='Click for Button Flyout'>
            <Button.Flyout>
                <Flyout x:Name='ButtonFlyout'>
                    <StackPanel x:Name='flyoutStackPanel'>
                        <Button x:Name='flyoutButton1' Content='flyoutButton1'>
                            <Button.KeyboardAccelerators>
                                <KeyboardAccelerator x:Name='flyoutAccelerator1' Modifiers='Control' Key='Number1' />
                            </Button.KeyboardAccelerators>
                        </Button>
                        <Button x:Name='flyoutButton2' Content='flyoutButton2'>
                            <Button.KeyboardAccelerators>
                                <KeyboardAccelerator x:Name='flyoutAccelerator2' Modifiers='Control' Key='Number2' />
                            </Button.KeyboardAccelerators>
                        </Button>
                    </StackPanel>
                </Flyout>
            </Button.Flyout>
        </Button>
        <Button x:Name='focusButton' Content='Focus Button' />
    </StackPanel>"#;
    let (mut host, root) = support::load_page(xaml, PAGE);
    let focus_button = named(&root, "focusButton");
    let focus_button1 = named(&root, "focusButton1");
    let button_flyout = object(focus_button1.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)));
    let flyout_button1 = named(&root, "flyoutButton1");
    let flyout_button2 = named(&root, "flyoutButton2");
    let ctrl1 = first_accelerator(&flyout_button1);
    KeyboardAccelerator::set_scope_owner(&ctrl1, Some(&button_flyout)).expect("ScopeOwner");
    let ctrl2 = first_accelerator(&flyout_button2);
    watch(&ctrl1);
    watch(&ctrl2);
    focus(&mut host, &focus_button);
    take_invoked();

    press_ctrl(&mut host, VK_1);
    assert!(
        take_invoked().iter().all(|entry| entry.accelerator != addr(&ctrl1)),
        "an accelerator scoped to the flyout is not invoked from outside it"
    );

    press_ctrl(&mut host, VK_2);
    assert_eq!(
        take_invoked(),
        vec![Invoked {
            accelerator: addr(&ctrl2),
            element: addr(&flyout_button2),
            handled_before: false,
        }],
        "the flyout content's global accelerator is invoked once (its Button's Invoke handles it)"
    );
    assert!(!FlyoutBase::is_open(&button_flyout));
}

#[test]
fn verify_button_context_flyout_with_flyout_can_invoke_accelerator_defined_on_flyout_content() {
    let xaml = r#"<StackPanel xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
        <Button x:Name='focusButton1' Content='Click for Button Flyout'>
            <Button.ContextFlyout>
                <Flyout x:Name='ButtonFlyout'>
                    <StackPanel x:Name='flyoutStackPanel'>
                        <Button x:Name='flyoutButton1' Content='flyoutButton1'>
                            <Button.KeyboardAccelerators>
                                <KeyboardAccelerator x:Name='flyoutAccelerator1' Modifiers='Control' Key='Number1' />
                            </Button.KeyboardAccelerators>
                        </Button>
                        <Button x:Name='flyoutButton2' Content='flyoutButton2'>
                            <Button.KeyboardAccelerators>
                                <KeyboardAccelerator x:Name='flyoutAccelerator2' Modifiers='Control' Key='Number2' />
                            </Button.KeyboardAccelerators>
                        </Button>
                    </StackPanel>
                </Flyout>
            </Button.ContextFlyout>
        </Button>
        <Button x:Name='focusButton' Content='Focus Button' />
    </StackPanel>"#;
    let (mut host, root) = support::load_page(xaml, PAGE);
    let focus_button = named(&root, "focusButton");
    let button1 = named(&root, "focusButton1");
    let button_flyout = object(button1.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)));
    let flyout_button1 = named(&root, "flyoutButton1");
    let flyout_button2 = named(&root, "flyoutButton2");
    let ctrl1 = first_accelerator(&flyout_button1);
    KeyboardAccelerator::set_scope_owner(&ctrl1, Some(&button_flyout)).expect("ScopeOwner");
    let ctrl2 = first_accelerator(&flyout_button2);
    watch(&ctrl1);
    watch(&ctrl2);
    focus(&mut host, &focus_button);
    take_invoked();

    press_ctrl(&mut host, VK_1);
    assert!(
        take_invoked().is_empty(),
        "an accelerator scoped to the flyout is not invoked from outside it"
    );

    press_ctrl(&mut host, VK_2);
    assert_eq!(
        take_invoked(),
        vec![Invoked {
            accelerator: addr(&ctrl2),
            element: addr(&flyout_button2),
            handled_before: false,
        }],
        "the flyout content's global accelerator is invoked once"
    );
}

#[test]
fn verify_button_flyout_does_not_introduce_stack_overflow() {
    let xaml = r#"<StackPanel xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
        <Button x:Name='focusButton' Content='Click for Button Flyout'>
            <Button.ContextFlyout>
                <Flyout x:Name='ButtonFlyout'>
                    <StackPanel x:Name='flyoutStackPanel'>
                        <Button x:Name='flyoutButton1' Content='flyoutButton1'>
                            <Button.KeyboardAccelerators>
                                <KeyboardAccelerator x:Name='flyoutAccelerator1' Modifiers='Control' Key='Number1' />
                            </Button.KeyboardAccelerators>
                        </Button>
                    </StackPanel>
                </Flyout>
            </Button.ContextFlyout>
        </Button>
    </StackPanel>"#;
    let (mut host, root) = support::load_page(xaml, PAGE);
    let focus_button = named(&root, "focusButton");
    let button_flyout = object(focus_button.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)));
    let flyout_button1 = named(&root, "flyoutButton1");
    let ctrl1 = first_accelerator(&flyout_button1);
    KeyboardAccelerator::set_scope_owner(&ctrl1, Some(&button_flyout)).expect("ScopeOwner");
    watch(&ctrl1);
    focus(&mut host, &focus_button);
    take_invoked();

    press_ctrl(&mut host, VK_1);

    assert!(
        take_invoked().is_empty(),
        "the flyout-scoped accelerator is not invoked through the ContextFlyout descent"
    );
}

#[test]
fn verify_button_flyout_with_menu_flyout_can_invoke_accelerator_defined_on_menu_item() {
    let xaml = r#"<StackPanel xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
        <Button x:Name='focusButton' Content='Click for MenuFlyout'>
            <Button.Flyout>
                <MenuFlyout x:Name='MyMenuFlyout'>
                    <MenuFlyoutItem x:Name='FlyoutItem1' Text='FlyoutItem1'/>
                    <MenuFlyoutItem x:Name='FlyoutItem2' Text='FlyoutItem2'>
                        <MenuFlyoutItem.KeyboardAccelerators>
                            <KeyboardAccelerator x:Name='flyoutAccelerator' Modifiers='Control' Key='Number1' />
                        </MenuFlyoutItem.KeyboardAccelerators>
                    </MenuFlyoutItem>
                </MenuFlyout>
            </Button.Flyout>
        </Button>
    </StackPanel>"#;
    let (mut host, root) = support::load_page(xaml, PAGE);
    let focus_button = named(&root, "focusButton");
    let flyout_item2 = named(&root, "FlyoutItem2");
    let ctrl1 = first_accelerator(&flyout_item2);
    watch(&ctrl1);
    focus(&mut host, &focus_button);
    take_invoked();

    press_ctrl(&mut host, VK_1);

    assert_eq!(
        take_invoked(),
        vec![Invoked {
            accelerator: addr(&ctrl1),
            element: addr(&flyout_item2),
            handled_before: false,
        }],
        "the menu item's accelerator is invoked once from the Button"
    );
}

#[test]
fn verify_accelerators_defined_on_sub_menu_item_in_menu_flyout_on_button() {
    let xaml = r#"<StackPanel xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
        <Button x:Name='ButtonWithFlyout' Content='Click for MenuFlyout'>
            <Button.Flyout>
                <MenuFlyout>
                    <MenuFlyoutItem x:Name='MenuItem' Text='MenuItem'>
                        <MenuFlyoutItem.KeyboardAccelerators>
                            <KeyboardAccelerator x:Name='MenuItem_KA' Modifiers='Control' Key='Number1' />
                        </MenuFlyoutItem.KeyboardAccelerators>
                    </MenuFlyoutItem>
                    <MenuFlyoutSubItem Text='Sub-Menu'>
                        <MenuFlyoutSubItem Text='Sub-Sub-Menu'>
                            <MenuFlyoutItem x:Name='SubSubMenuItem' Text='SubSubMenuItem'>
                                <MenuFlyoutItem.KeyboardAccelerators>
                                    <KeyboardAccelerator x:Name='Sub_Sub_MenuItem_KA' Modifiers='Control' Key='Number3' />
                                </MenuFlyoutItem.KeyboardAccelerators>
                            </MenuFlyoutItem>
                        </MenuFlyoutSubItem>
                        <MenuFlyoutItem x:Name='SubMenuItem' Text='SubMenuItem'>
                            <MenuFlyoutItem.KeyboardAccelerators>
                                <KeyboardAccelerator x:Name='Sub_MenuItem_KA' Modifiers='Control' Key='Number2' />
                            </MenuFlyoutItem.KeyboardAccelerators>
                        </MenuFlyoutItem>
                    </MenuFlyoutSubItem>
                </MenuFlyout>
            </Button.Flyout>
        </Button>
    </StackPanel>"#;
    let (mut host, root) = support::load_page(xaml, PAGE);
    let button = named(&root, "ButtonWithFlyout");
    let menu_item_ka = first_accelerator(&named(&root, "MenuItem"));
    let sub_menu_item_ka = first_accelerator(&named(&root, "SubMenuItem"));
    let sub_sub_menu_item_ka = first_accelerator(&named(&root, "SubSubMenuItem"));
    for accelerator in [&menu_item_ka, &sub_menu_item_ka, &sub_sub_menu_item_ka] {
        watch(accelerator);
    }
    focus(&mut host, &button);
    take_invoked();

    for (key, accelerator) in [
        (VK_1, &menu_item_ka),
        (VK_2, &sub_menu_item_ka),
        (VK_3, &sub_sub_menu_item_ka),
    ] {
        press_ctrl(&mut host, key);
        // Upstream waits for at least one `Invoked`. `MenuFlyout::OnProcessKeyboardAcceleratorsImpl`
        // runs `TryInvokeKeyboardAccelerator` on every item and each call overwrites `Handled`, so
        // a match on the first item is reset by the sub-item after it and the global pass invokes
        // the (dead-entered, global) accelerator again; WinUI and Uno behave the same.
        let log = take_invoked();
        assert!(!log.is_empty(), "Ctrl+{} invokes its menu accelerator", key - 48);
        assert!(log.iter().all(|entry| entry.accelerator == addr(accelerator)));
    }
}

#[test]
fn verify_button_context_flyout_with_menu_flyout_can_invoke_accelerator_defined_on_menu_flyout() {
    let xaml = r#"<StackPanel xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
        <Button x:Name='focusButton1' Content='Click for MenuFlyout'>
            <Button.ContextFlyout>
                <MenuFlyout x:Name='MyMenuFlyout'>
                    <MenuFlyoutItem x:Name='FlyoutItem1' Text='FlyoutItem1'/>
                    <MenuFlyoutItem x:Name='FlyoutItem2' Text='FlyoutItem2'>
                        <MenuFlyoutItem.KeyboardAccelerators>
                            <KeyboardAccelerator x:Name='flyoutAccelerator' Modifiers='Control' Key='Number1' />
                        </MenuFlyoutItem.KeyboardAccelerators>
                    </MenuFlyoutItem>
                </MenuFlyout>
            </Button.ContextFlyout>
        </Button>
        <Button x:Name='focusButton' Content='FocusButton' />
    </StackPanel>"#;
    let (mut host, root) = support::load_page(xaml, PAGE);
    let flyout_item2 = named(&root, "FlyoutItem2");
    let ctrl1 = first_accelerator(&flyout_item2);
    watch(&ctrl1);
    focus(&mut host, &named(&root, "focusButton"));
    take_invoked();

    press_ctrl(&mut host, VK_1);
    assert_eq!(
        take_invoked(),
        vec![Invoked {
            accelerator: addr(&ctrl1),
            element: addr(&flyout_item2),
            handled_before: false,
        }],
        "the menu item's accelerator is invoked once from another Button"
    );
}

#[test]
fn verify_list_view_context_flyout_can_invoke_hidden_accelerator() {
    let xaml = r#"<StackPanel xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
        <ListView x:Name='listView'>
            <ListView.ContextFlyout>
                <MenuFlyout x:Name='flyout'>
                    <MenuFlyoutItem x:Name='action1' Text= 'Action1'>
                        <MenuFlyoutItem.KeyboardAccelerators>
                            <KeyboardAccelerator x:Name='flyoutAccelerator' Modifiers='Control' Key='Number1' />
                        </MenuFlyoutItem.KeyboardAccelerators>
                    </MenuFlyoutItem>
                </MenuFlyout>
            </ListView.ContextFlyout>
            <ListViewItem x:Name='lvItem'>Uno</ListViewItem>
        </ListView>
    </StackPanel>"#;
    let (mut host, root) = support::load_page(xaml, PAGE);
    let action1 = named(&root, "action1");
    let ctrl1 = first_accelerator(&action1);
    watch(&ctrl1);
    focus(&mut host, &named(&root, "lvItem"));
    take_invoked();

    press_ctrl(&mut host, VK_1);
    assert_eq!(
        take_invoked(),
        vec![Invoked {
            accelerator: addr(&ctrl1),
            element: addr(&action1),
            handled_before: false,
        }],
        "the closed menu of the ListView is searched from its item"
    );
}

#[test]
fn verify_list_view_context_flyout_can_not_invoke_hidden_locally_scoped_accelerator() {
    let xaml = r#"<StackPanel xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
        <ListView x:Name='listView'>
            <ListView.ContextFlyout>
                <MenuFlyout x:Name='flyout'>
                    <MenuFlyoutItem x:Name='action1' Text= 'Action1'>
                        <MenuFlyoutItem.KeyboardAccelerators>
                            <KeyboardAccelerator x:Name='flyoutAccelerator' Modifiers='Control' Key='Number1' />
                            <KeyboardAccelerator x:Name='listViewAccelerator' Modifiers='Control' Key='Number1' />
                        </MenuFlyoutItem.KeyboardAccelerators>
                    </MenuFlyoutItem>
                </MenuFlyout>
            </ListView.ContextFlyout>
            <ListViewItem x:Name='lvItem'>Uno</ListViewItem>
        </ListView>
    </StackPanel>"#;
    let (mut host, root) = support::load_page(xaml, PAGE);
    let action1 = named(&root, "action1");
    let scoped_to_flyout = first_accelerator(&action1);
    let context_flyout = named(&root, "flyout");
    KeyboardAccelerator::set_scope_owner(&scoped_to_flyout, Some(&context_flyout)).expect("ScopeOwner");
    let accelerators = UIElement::keyboard_accelerators(&action1);
    let scoped_to_list = KeyboardAcceleratorCollection::get(&accelerators, 1).expect("the second accelerator");
    let list_view = named(&root, "listView");
    KeyboardAccelerator::set_scope_owner(&scoped_to_list, Some(&list_view)).expect("ScopeOwner");
    watch(&scoped_to_flyout);
    watch(&scoped_to_list);
    focus(&mut host, &named(&root, "lvItem"));
    take_invoked();

    press_ctrl(&mut host, VK_1);
    assert_eq!(
        take_invoked(),
        vec![Invoked {
            accelerator: addr(&scoped_to_list),
            element: addr(&action1),
            handled_before: false,
        }],
        "only the accelerator that is scoped to the ListView is invoked, once"
    );
}
