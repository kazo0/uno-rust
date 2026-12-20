//! `Microsoft.UI.Xaml.Controls.TextCommandBarFlyout`: the Cut/Copy/Paste/Select All flyout text
//! controls use as their default `ContextFlyout` and `SelectionFlyout` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/CommandBarFlyout/TextCommandBarFlyout.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextControlFlyoutHelper.cpp
//! Implements: Microsoft.UI.Xaml.Controls.TextCommandBarFlyout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.ContextFlyout.cs
//!
//! **Buttons.** `Opening` runs `UpdateButtons`, which asks the placement target what it
//! supports (`GetButtonsToAdd`, TextCommandBarFlyout.cpp:322-510) and lays the buttons out:
//! Mouse menus put Cut, Copy and Paste in overflow alongside Select All. The rules
//! are WinUI's per target type:
//!
//! - `TextBox`: Cut (not read-only, selection), Paste (not read-only, `CanPasteClipboardContent`),
//!   Copy (selection), Select All (non-empty text);
//! - `TextBlock`: Copy (non-empty `SelectedText`), Select All (non-empty text);
//! - `PasswordBox`: Paste (`CanPasteClipboardContent`), Select All (non-empty password); never
//!   Cut or Copy (T-08-07).
//!
//! Each button carries its keyboard accelerator (`TextCommandKeyboardAcceleratorKey*`: Ctrl+X,
//! C, V, Z, Y, A), which is how callers and the ported tests identify it. The TextBlock mouse
//! menu presents its secondary commands as an expanded list of AppBarButtons. Editable targets
//! still expose the typed [`TextControlButton`] list (`tracking/deviations/08-06-text-command-bar-flyout.md`).
//!
//! **Execution.** `Execute*Command` runs the command on the target (TextBox and PasswordBox
//! through their command entry points, TextBlock through its selection manager) and the flyout
//! closes, as a CommandBarFlyout does when a command is invoked.
//!
//! **Defaults.** `TextBox`, `PasswordBox` and `TextBlock` report a `TextCommandBarFlyout` as the
//! default value of `ContextFlyout` and `SelectionFlyout` (`GetDefaultValue2`), created on first
//! read and cached per owner; the cache holds the owner weakly (the flyout never references its
//! owner, so no cycle) and drops entries whose owner is gone.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_FLYOUTBASE_CLOSED, EVENT_FLYOUTBASE_OPENING, PROP_APPBARBUTTON_LABEL,
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTPRESENTER_CONTENT, PROP_CONTROL_TEMPLATE,
    PROP_TEXTBLOCK_TEXT, PROP_TEXTBOX_ISREADONLY, TYPE_PASSWORDBOX, TYPE_TEXTBLOCK,
    TYPE_TEXTBOX, TYPE_TEXTCOMMANDBARFLYOUT,
};
use uno_props::events::{self, EventIndex};
use uno_props::{BaseSource, ClassVTable, DependencyObject, RoutedEventArgs, Value};

use super::command_bar_flyout::{COMMAND_BAR_FLYOUT_VTABLE, CommandBarFlyout, create_command_bar_flyout_with};
use super::password_box::PasswordBox;
use super::text_box::{TextBox, TextCommand};
use super::text_selection;
use crate::commands::{AppBarButton, CommandBarOverflowPresenter};
use crate::flyout_base::flyout_base_drain_class_data;
use crate::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL;
use crate::{
    ContentControl, ContentPresenter, ControlTemplate, DependencyObjectCollection, FocusManager,
    FocusState, ItemsControl, KeyboardAccelerator, KeyboardAcceleratorCollection, TemplateContext,
    TemplateFactory, TextBlock, UIElement,
};

pub(crate) static TEXT_COMMAND_BAR_FLYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTCOMMANDBARFLYOUT),
    base: Some(&COMMAND_BAR_FLYOUT_VTABLE),
    create: Some(create_text_command_bar_flyout),
    drain_class_data: Some(flyout_base_drain_class_data),
    ..ClassVTable::EMPTY
};

/// `TextControlButtons` (TextCommandBarFlyout.h), the buttons the flyout can lay out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextControlButton {
    /// Cut (primary).
    Cut,
    /// Copy (primary).
    Copy,
    /// Paste (primary).
    Paste,
    /// Undo (secondary).
    Undo,
    /// Redo (secondary).
    Redo,
    /// Select All (secondary).
    SelectAll,
}

impl TextControlButton {
    /// The button's keyboard accelerator key (`TextCommandKeyboardAcceleratorKey*`), with the
    /// platform command modifier (Ctrl).
    pub fn accelerator_key(self) -> u32 {
        match self {
            TextControlButton::Cut => 0x58,
            TextControlButton::Copy => 0x43,
            TextControlButton::Paste => 0x56,
            TextControlButton::Undo => 0x5A,
            TextControlButton::Redo => 0x59,
            TextControlButton::SelectAll => 0x41,
        }
    }

    /// Whether `UpdateButtons` puts the button in `PrimaryCommands` (`IsButtonInPrimaryCommands`).
    pub fn is_primary(self) -> bool {
        matches!(self, TextControlButton::Cut | TextControlButton::Copy | TextControlButton::Paste)
    }
}

/// One cached default flyout: (owner, property, flyout). The owner is held weakly.
type DefaultFlyout = (Weak<DependencyObject>, u32, Strong<DependencyObject>);

thread_local! {
    /// The default `ContextFlyout`/`SelectionFlyout` of each text control.
    static DEFAULT_FLYOUTS: RefCell<Vec<DefaultFlyout>> =
        const { RefCell::new(Vec::new()) };
}

fn create_text_command_bar_flyout(type_index: TypeIndex) -> Strong<DependencyObject> {
    let flyout = create_command_bar_flyout_with(type_index, &TEXT_COMMAND_BAR_FLYOUT_VTABLE);
    // Class handler before app handlers: `Opening` lays out the buttons first. The button list
    // lives in a side table keyed by the flyout, as the class data slot is `FlyoutBaseState`.
    events::add_handler_record(
        &flyout,
        EventIndex(EVENT_FLYOUTBASE_OPENING),
        on_opening,
        std::ptr::null_mut(),
        None,
        false,
    );
    flyout
}

thread_local! {
    /// The laid-out buttons per flyout (weak key), in `UpdateButtons` order, replaced on each
    /// `Opening`.
    static BUTTONS: RefCell<Vec<(Weak<DependencyObject>, Vec<TextControlButton>)>> =
        const { RefCell::new(Vec::new()) };
}

/// Whether `weak` still refers to `object`.
fn refers_to(weak: &Weak<DependencyObject>, object: &DependencyObject) -> bool {
    weak.upgrade().is_some_and(|strong| std::ptr::eq(&*strong, object))
}

fn is_type(object: &DependencyObject, type_index: u32) -> bool {
    is_assignable_from(TypeIndex(type_index), object.type_index())
}

/// `GetButtonsToAdd` (TextCommandBarFlyout.cpp:322-510) for `target`.
pub fn buttons_for_target(target: &DependencyObject) -> Vec<TextControlButton> {
    let mut buttons = Vec::new();
    if is_type(target, TYPE_TEXTBOX) {
        let read_only = matches!(
            target.get_value(PropertyIndex(PROP_TEXTBOX_ISREADONLY)),
            Value::Bool(true)
        );
        let has_selection = TextBox::selection_length(target) > 0;
        if !read_only && has_selection {
            buttons.push(TextControlButton::Cut);
        }
        if has_selection {
            buttons.push(TextControlButton::Copy);
        }
        if !read_only && TextBox::can_paste_clipboard_content(target) {
            buttons.push(TextControlButton::Paste);
        }
        if !TextBox::text(target).is_empty() {
            buttons.push(TextControlButton::SelectAll);
        }
    } else if is_type(target, TYPE_TEXTBLOCK) {
        if !text_selection::selected_text(target).is_empty() {
            buttons.push(TextControlButton::Copy);
        }
        if !crate::text_block::text_units(target).is_empty() {
            buttons.push(TextControlButton::SelectAll);
        }
    } else if is_type(target, TYPE_PASSWORDBOX) {
        if PasswordBox::can_paste_clipboard_content(target) {
            buttons.push(TextControlButton::Paste);
        }
        if !PasswordBox::password(target).is_empty() {
            buttons.push(TextControlButton::SelectAll);
        }
    }
    buttons
}

/// `TextCommandBarFlyout`'s `Opening` handler: `UpdateButtons`.
extern "C" fn on_opening(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    update_buttons(sender);
}

/// `UpdateButtons`: clears and re-lays out the buttons for the current placement target.
fn update_buttons(flyout: &DependencyObject) {
    let target = crate::flyout_base::target(flyout);
    let buttons = target.as_deref().map(buttons_for_target).unwrap_or_default();
    if let Some(presenter) = crate::flyout_base::presenter(flyout) {
        let secondary = CommandBarFlyout::secondary_commands(flyout);
        DependencyObjectCollection::clear(&secondary);
        if target.is_some_and(|target| is_type(&target, TYPE_TEXTBLOCK)) {
            show_text_block_commands(&presenter, &secondary, &buttons);
        } else if matches!(ContentControl::content(&presenter), Value::Object(_)) {
            let _ = ContentControl::set_content(&presenter, Value::Null);
        }
    }
    let key = Weak::from_ref(flyout);
    BUTTONS.with(|table| {
        let mut table = table.borrow_mut();
        table.retain(|(weak, _)| weak.upgrade().is_some());
        match table.iter_mut().find(|(weak, _)| refers_to(weak, flyout)) {
            Some((_, laid_out)) => *laid_out = buttons,
            None => table.push((key, buttons)),
        }
    });
}

// The flyout measures before entering the live tree. Supply fallback templates at built-in
// precedence so the host's theme can replace them when the popup opens.
fn presenter_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let content = ContentPresenter::create();
    cx.template_bind(
        &content,
        PropertyIndex(PROP_CONTENTPRESENTER_CONTENT),
        PropertyIndex(PROP_CONTENTCONTROL_CONTENT),
    );
    content
}

fn command_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let label = TextBlock::create();
    cx.template_bind(
        &label,
        PropertyIndex(PROP_TEXTBLOCK_TEXT),
        PropertyIndex(PROP_APPBARBUTTON_LABEL),
    );
    label
}

fn fallback_template(control: &DependencyObject, factory: TemplateFactory) {
    let template = ControlTemplate::create_for_target(control.type_index(), factory);
    let _ = control.set_value_with_source(
        PropertyIndex(PROP_CONTROL_TEMPLATE),
        Value::Object(template),
        BaseSource::BuiltInStyle,
    );
}

/// A mouse-opened TextBlock menu places both Copy and Select All in SecondaryCommands.
/// Host the expanded list directly in the FlyoutPresenter in the absence of a
/// CommandBarFlyoutCommandBar template.
fn show_text_block_commands(
    presenter: &DependencyObject,
    secondary: &Strong<DependencyObject>,
    commands: &[TextControlButton],
) {
    if crate::Control::template(presenter).is_none() {
        fallback_template(presenter, TemplateFactory::new(presenter_template));
    }
    if !matches!(ContentControl::content(presenter), Value::Object(_)) {
        let overflow = CommandBarOverflowPresenter::create();
        let _ = ItemsControl::set_items_source(&overflow, Value::Object(secondary.clone()));
        let _ = ContentControl::set_content(presenter, Value::Object(overflow));
    }
    for &command in commands {
        let (label, click): (&str, uno_props::events::RoutedEventHandlerFn) = match command {
            TextControlButton::Copy => ("Copy", on_copy),
            TextControlButton::SelectAll => ("Select all", on_select_all),
            _ => continue,
        };
        let button = AppBarButton::create();
        fallback_template(&button, TemplateFactory::new(command_template));
        let _ = AppBarButton::set_label(&button, label);
        crate::commands::set_use_overflow_style(&button, true);
        let accelerator = KeyboardAccelerator::create();
        let _ = KeyboardAccelerator::set_key(&accelerator, command.accelerator_key());
        let _ = KeyboardAccelerator::set_modifiers(&accelerator, VIRTUAL_KEY_MODIFIER_CONTROL);
        let _ = KeyboardAcceleratorCollection::add(&UIElement::keyboard_accelerators(&button), &accelerator);
        events::add_handler_record(
            &button, EventIndex(EVENT_BUTTONBASE_CLICK), click, std::ptr::null_mut(), None, false,
        );
        let _ = DependencyObjectCollection::append(secondary, Value::Object(button));
    }
}

extern "C" fn on_copy(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    execute_from_button(sender, TextControlButton::Copy);
}

extern "C" fn on_select_all(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    execute_from_button(sender, TextControlButton::SelectAll);
}

fn execute_from_button(sender: &DependencyObject, command: TextControlButton) {
    // Resolve the owning flyout through the popup's weak association, without retaining it
    // from the button or letting detached buttons invoke a later menu.
    let mut parent = sender.parent();
    while let Some(node) = parent {
        if let Some(flyout) = crate::popup::associated_flyout(&node) {
            if TextCommandBarFlyout::is_text_command_bar_flyout(&flyout) {
                TextCommandBarFlyout::execute(&flyout, command);
            }
            return;
        }
        parent = node.parent();
    }
}

// The popup clears Target before Closed. Resolve the default owner through the weak cache.
// If a handler moved focus elsewhere while the menu was open, the block gets no GotFocus
// to clear its forced highlight (TextBlock.ForceFocusLoss).
extern "C" fn on_block_menu_closed(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    let owner = DEFAULT_FLYOUTS.with(|table| {
        table.borrow().iter()
            .find(|(_, _, flyout)| std::ptr::eq(&**flyout, sender))
            .and_then(|(owner, _, _)| owner.upgrade())
    });
    if let Some(block) = owner
        && !is_open_flyout_of(&block)
    {
        text_selection::set_force_focused(&block, false);
    }
}

/// The default `ContextFlyout`/`SelectionFlyout` value of a text control (`GetDefaultValue2`):
/// one `TextCommandBarFlyout` per owner and property, created on first read.
pub(crate) fn default_flyout(owner: &DependencyObject, property: u32) -> Value {
    let key = Weak::from_ref(owner);
    // Entries whose owner is gone are dropped after the borrow ends (ADR 0003).
    let dead: Vec<_> = DEFAULT_FLYOUTS.with(|table| {
        let mut table = table.borrow_mut();
        let (alive, dead) = std::mem::take(&mut *table)
            .into_iter()
            .partition(|(weak, _, _)| weak.upgrade().is_some());
        *table = alive;
        dead
    });
    drop(dead);
    let cached = DEFAULT_FLYOUTS.with(|table| {
        table
            .borrow()
            .iter()
            .find(|(weak, known, _)| *known == property && refers_to(weak, owner))
            .map(|(_, _, flyout)| flyout.clone())
    });
    let flyout = cached.unwrap_or_else(|| {
        // Created with no table borrow held (ADR 0003).
        let flyout = TextCommandBarFlyout::create();
        if is_type(owner, TYPE_TEXTBLOCK) {
            events::add_handler_record(
                &flyout,
                EventIndex(EVENT_FLYOUTBASE_CLOSED),
                on_block_menu_closed,
                std::ptr::null_mut(),
                None,
                false,
            );
        }
        DEFAULT_FLYOUTS.with(|table| table.borrow_mut().push((key, property, flyout.clone())));
        flyout
    });
    Value::Object(flyout)
}

/// Whether one of `owner`'s default text flyouts is open (`TextControlFlyoutHelper::IsOpen`).
pub(crate) fn is_open_flyout_of(owner: &DependencyObject) -> bool {
    let flyouts: Vec<Strong<DependencyObject>> = DEFAULT_FLYOUTS.with(|table| {
        table
            .borrow()
            .iter()
            .filter(|(weak, _, _)| refers_to(weak, owner))
            .map(|(_, _, flyout)| flyout.clone())
            .collect()
    });
    flyouts.iter().any(|flyout| crate::flyout_base::is_open(flyout))
}

/// Entry points for `Microsoft.UI.Xaml.Controls.TextCommandBarFlyout`.
pub struct TextCommandBarFlyout;

impl TextCommandBarFlyout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TEXT_COMMAND_BAR_FLYOUT_VTABLE
    }

    /// Creates an empty TextCommandBarFlyout (`new TextCommandBarFlyout()`).
    pub fn create() -> Strong<DependencyObject> {
        create_text_command_bar_flyout(TypeIndex(TYPE_TEXTCOMMANDBARFLYOUT))
    }

    /// Whether `object` is a `TextCommandBarFlyout`.
    pub fn is_text_command_bar_flyout(object: &DependencyObject) -> bool {
        is_type(object, TYPE_TEXTCOMMANDBARFLYOUT)
    }

    /// The buttons the last `Opening` laid out (`PrimaryCommands` then `SecondaryCommands`).
    pub fn buttons(flyout: &DependencyObject) -> Vec<TextControlButton> {
        BUTTONS.with(|table| {
            table
                .borrow()
                .iter()
                .find(|(weak, _)| refers_to(weak, flyout))
                .map(|(_, buttons)| buttons.clone())
                .unwrap_or_default()
        })
    }

    /// Whether a laid-out button has `key` (with the command modifier) as its accelerator, the
    /// test the upstream `GetAvailableCommands` helpers use.
    pub fn has_command(flyout: &DependencyObject, key: u32) -> bool {
        Self::buttons(flyout).iter().any(|button| button.accelerator_key() == key)
    }

    /// `ExecuteCutCommand`/`ExecuteCopyCommand`/`ExecutePasteCommand`/`ExecuteSelectAllCommand`:
    /// runs `button` on the placement target, then closes the flyout. A button the target does
    /// not offer does nothing.
    pub fn execute(flyout: &Strong<DependencyObject>, button: TextControlButton) {
        let Some(target) = crate::flyout_base::target(flyout) else {
            return;
        };
        if !buttons_for_target(&target).contains(&button) {
            return;
        }
        if is_type(&target, TYPE_TEXTBOX) {
            let command = match button {
                TextControlButton::Cut => Some(TextCommand::Cut),
                TextControlButton::Copy => Some(TextCommand::Copy),
                TextControlButton::Paste => Some(TextCommand::Paste),
                TextControlButton::SelectAll => Some(TextCommand::SelectAll),
                TextControlButton::Undo | TextControlButton::Redo => None,
            };
            if let Some(command) = command {
                TextBox::execute_command(&target, command);
            }
        } else if is_type(&target, TYPE_TEXTBLOCK) {
            match button {
                TextControlButton::Copy => {
                    text_selection::copy_selection_to_clipboard(&target);
                }
                TextControlButton::SelectAll => text_selection::select_all(&target),
                _ => {}
            }
            // Return focus before removing the focused command from the tree. Otherwise
            // Control::LeaveImpl can tab to an unrelated control before Popup restores focus.
            // Respect a SelectionChanged handler that already moved focus outside the menu.
            if let Some(presenter) = crate::flyout_base::presenter(flyout)
                && let Some(root) = UIElement::xaml_root(&target)
                && let Some(focused) = FocusManager::get_focused_element(&root)
                && crate::ui_element::is_self_or_ancestor(&focused, &presenter)
            {
                UIElement::focus(&target, FocusState::Pointer);
            }
        } else if is_type(&target, TYPE_PASSWORDBOX) {
            match button {
                TextControlButton::Paste => {
                    PasswordBox::paste_from_clipboard(&target);
                }
                TextControlButton::SelectAll => PasswordBox::select_all(&target),
                _ => {}
            }
        }
        crate::flyout_base::hide(flyout);
    }
}
