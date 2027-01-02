//! `Microsoft.UI.Xaml.Controls.TextCommandBarFlyout`: the Cut/Copy/Paste/Undo/Redo/Select All flyout
//! text controls use as their default `ContextFlyout` and `SelectionFlyout` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/CommandBarFlyout/TextCommandBarFlyout.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextControlFlyoutHelper.cpp
//! Implements: Microsoft.UI.Xaml.Controls.TextCommandBarFlyout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.ContextFlyout.cs
//!
//! **Buttons.** `Opening` runs `UpdateButtons`, which asks the placement target what it
//! supports (`GetButtonsToAdd`, TextCommandBarFlyout.cpp:322-510) and puts the buttons into the
//! command collections. The rules are WinUI's per target type:
//!
//! - `TextBox`: Cut (not read-only, selection), Paste (not read-only, `CanPasteClipboardContent`),
//!   Copy (selection), Undo and Redo (not read-only, `CanUndo`, `CanRedo`), Select All (non-empty
//!   text);
//! - `TextBlock`: Copy (non-empty `SelectedText`), Select All (non-empty text);
//! - `PasswordBox`: Paste (`CanPasteClipboardContent`), Select All (non-empty password); never
//!   Cut or Copy (T-08-07).
//!
//! Each button carries its keyboard accelerator (`TextCommandKeyboardAcceleratorKey*`: Ctrl+X,
//! C, V, Z, Y, A), which is how callers and the ported tests identify it.
//!
//! **Content.** The two command collections are the only source of what is shown, so a button
//! that an app adds in its own `Opening` handler is shown too. The `FlyoutPresenter` holds a row
//! for the primary commands and a `CommandBarOverflowPresenter` for the secondary ones, in place
//! of WinUI's `CommandBarFlyoutCommandBar` (`tracking/deviations/261227-vgp-text-context-menu.md`).
//!
//! Cut, Copy and Paste are primary commands when touch or pen opened the flyout, else secondary
//! ones, as Undo, Redo and Select All always are.
//!
//! **Execution.** `Execute*Command` runs the command on the target (TextBox and PasswordBox
//! through their command entry points, TextBlock through its selection manager). A click on a
//! secondary command closes the flyout. A primary command updates the buttons and leaves it open.
//!
//! **Defaults.** `TextBox`, `PasswordBox` and `TextBlock` report a `TextCommandBarFlyout` as the
//! default value of `ContextFlyout` and `SelectionFlyout` (`GetDefaultValue2`), created on first
//! read and cached per owner; the cache holds the owner weakly (the flyout never references its
//! owner, so no cycle) and drops entries whose owner is gone.

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_FLYOUTBASE_CLOSED, EVENT_FLYOUTBASE_OPENED, EVENT_FLYOUTBASE_OPENING,
    EVENT_TOGGLEBUTTON_CHECKED, EVENT_TOGGLEBUTTON_UNCHECKED, EVENT_UIELEMENT_KEYDOWN, PROP_APPBARBUTTON_LABEL,
    PROP_AUTOMATIONPROPERTIES_POSITIONINSET, PROP_AUTOMATIONPROPERTIES_SIZEOFSET, PROP_BUTTON_FLYOUT, PROP_CONTENTCONTROL_CONTENT,
    PROP_CONTENTPRESENTER_CONTENT, PROP_CONTROL_BACKGROUND, PROP_CONTROL_BORDERBRUSH, PROP_CONTROL_PADDING,
    PROP_CONTROL_TEMPLATE, PROP_FLYOUTBASE_PLACEMENT, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_STACKPANEL_ORIENTATION, PROP_SYMBOLICON_SYMBOL, PROP_TEXTBLOCK_TEXT, PROP_TEXTBOX_ISREADONLY,
    PROP_UIELEMENT_CONTEXTFLYOUT, PROP_UIELEMENT_ISTABSTOP, TYPE_PASSWORDBOX, TYPE_TEXTBLOCK, TYPE_TEXTBOX, TYPE_TEXTCOMMANDBARFLYOUT,
};
use uno_props::events::{self, EventIndex};
use uno_props::{
    BaseSource, ClassVTable, CollectionChange, DependencyObject, LocalValue, RoutedEventArgs, StructValue, Value,
};
use uno_types::Thickness;

use super::command_bar_flyout::{COMMAND_BAR_FLYOUT_VTABLE, CommandBarFlyout, create_command_bar_flyout_with};
use super::password_box::PasswordBox;
use super::text_box::{TextBox, TextCommand};
use super::text_selection;
use crate::automation::automation_properties;
use crate::commands::{
    AppBarButton, CommandBarOverflowPresenter, ElementKind, app_bar_button, app_bar_button_helpers,
    app_bar_toggle_button, element_kind, set_use_overflow_style,
};
use crate::dropdowns::combo_box;
use crate::flyout_base::flyout_base_drain_class_data;
use crate::focus_events::FocusInputDeviceKind;
use crate::flyout_base_placement::{PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT, PLACEMENT_TOP_EDGE_ALIGNED_LEFT};
use crate::host_driver::drop_dead;
use crate::keyboard::{KeyRoutedEventArgs, VIRTUAL_KEY_MODIFIER_CONTROL};
use crate::{
    ContentControl, ContentPresenter, ControlTemplate, DependencyObjectCollection, FocusManager,
    FocusState, ItemsControl, KeyboardAccelerator, KeyboardAcceleratorCollection, Panel, StackPanel, SymbolIcon,
    TemplateContext, TemplateFactory, TextBlock, UIElement, UIElementCollection,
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

/// `AutomationControlType.Menu`.
const CONTROL_TYPE_MENU: i64 = 9;
/// `AutomationControlType.MenuItem`.
const CONTROL_TYPE_MENU_ITEM: i64 = 11;
/// `Orientation.Horizontal`.
const ORIENTATION_HORIZONTAL: i64 = 1;
/// `FlowDirection.RightToLeft`.
const FLOW_DIRECTION_RIGHT_TO_LEFT: i64 = 1;
/// `HorizontalAlignment.Stretch`.
const HORIZONTAL_ALIGNMENT_STRETCH: i64 = 3;
/// The width of a primary command (`CommandBarFlyoutAppBarButtonStyleBase`).
const ROW_BUTTON_WIDTH: f64 = 40.0;
/// The minimum width of the list (`CommandBarFlyout_themeresources.xaml`:531).
const LIST_MIN_WIDTH: f64 = 136.0;

/// One cached default flyout: (owner, property, flyout). The owner is held weakly.
type DefaultFlyout = (Weak<DependencyObject>, u32, Strong<DependencyObject>);

thread_local! {
    /// The default `ContextFlyout`/`SelectionFlyout` of each text control.
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static DEFAULT_FLYOUTS: ManuallyDrop<RefCell<Vec<DefaultFlyout>>> =
        const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// Drops the default flyouts of controls that are gone, and says whether there was one.
pub(crate) fn drop_dead_flyouts() -> bool {
    DEFAULT_FLYOUTS.with(|table| drop_dead(table, |(owner, _, _)| owner))
}

fn create_text_command_bar_flyout(type_index: TypeIndex) -> Strong<DependencyObject> {
    let flyout = create_command_bar_flyout_with(type_index, &TEXT_COMMAND_BAR_FLYOUT_VTABLE);
    // Class handlers before app handlers: `Opening` lays out the buttons first.
    let handlers: [(u32, events::RoutedEventHandlerFn); 2] =
        [(EVENT_FLYOUTBASE_OPENING, on_opening), (EVENT_FLYOUTBASE_OPENED, on_opened)];
    for (event, handler) in handlers {
        events::add_framework_handler_record(&flyout, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    // Entries whose flyout is gone are dropped after the borrow ends (ADR 0003).
    drop_dead_menus();
    let id = MENUS.with(|menus| {
        let mut menus = menus.borrow_mut();
        // The ids only grow, so the last entry has the largest.
        let id = menus.last().map_or(1, |menu| menu.id + 1);
        menus.push(Menu {
            id,
            flyout: flyout.downgrade(),
            commands: Vec::new(),
            buttons: Vec::new(),
            hooked: Vec::new(),
            device: FocusInputDeviceKind::None,
        });
        id
    });
    let ctx = std::ptr::without_provenance_mut::<c_void>(id);
    DependencyObjectCollection::add_framework_vector_changed(
        &CommandBarFlyout::primary_commands(&flyout),
        on_primary_commands_changed,
        ctx,
    );
    DependencyObjectCollection::add_framework_vector_changed(
        &CommandBarFlyout::secondary_commands(&flyout),
        on_secondary_commands_changed,
        ctx,
    );
    flyout
}

/// The fields of a `TextCommandBarFlyout`. They live in a side table, as the class data slot of
/// the flyout is `FlyoutBaseState`.
struct Menu {
    /// The context of the `VectorChanged` handlers.
    id: usize,
    flyout: Weak<DependencyObject>,
    /// What the last `UpdateButtons` laid out.
    commands: Vec<TextControlButton>,
    /// `m_buttons`: the buttons created so far.
    buttons: Vec<(TextControlButton, Strong<DependencyObject>)>,
    /// The secondary commands that have the handler that closes the flyout.
    hooked: Vec<Weak<DependencyObject>>,
    /// The device that opened the flyout, also for the updates while it is open.
    device: FocusInputDeviceKind,
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static MENUS: ManuallyDrop<RefCell<Vec<Menu>>> = const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// Drops the buttons of flyouts that are gone, and says whether there was one.
pub(crate) fn drop_dead_menus() -> bool {
    MENUS.with(|menus| drop_dead(menus, |menu| &menu.flyout))
}

/// Runs `f` on the fields of `flyout`. `f` must not call out.
fn with_menu<R>(flyout: &DependencyObject, f: impl FnOnce(&mut Menu) -> R) -> Option<R> {
    MENUS.with(|menus| menus.borrow_mut().iter_mut().find(|menu| refers_to(&menu.flyout, flyout)).map(f))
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
        if !read_only && TextBox::can_undo(target) {
            buttons.push(TextControlButton::Undo);
        }
        if !read_only && TextBox::can_redo(target) {
            buttons.push(TextControlButton::Redo);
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
    let device = crate::flyout_base::target(sender).map(|target| combo_box::last_input_device(&target));
    with_menu(sender, |menu| menu.device = device.unwrap_or_default());
    // A button may change its place, so it leaves the old one first.
    DependencyObjectCollection::clear(&CommandBarFlyout::primary_commands(sender));
    DependencyObjectCollection::clear(&CommandBarFlyout::secondary_commands(sender));
    update_buttons(sender);
}

/// The `Opened` handler (TextCommandBarFlyout.cpp:28-46): a flyout with nothing to show closes,
/// so that it leaves no light dismiss layer. Handlers of `Opening` have added their commands.
extern "C" fn on_opened(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let is_empty = [CommandBarFlyout::primary_commands(sender), CommandBarFlyout::secondary_commands(sender)]
        .iter()
        .all(|commands| DependencyObjectCollection::size(commands) == 0);
    if is_empty && let Some(flyout) = Weak::from_ref(sender).upgrade() {
        crate::flyout_base::hide(&flyout);
    }
}

/// `UpdateButtons` (TextCommandBarFlyout.cpp:148-320): lays out the buttons for the current
/// placement target. WinUI clears both collections and appends. Here the buttons that stay are
/// not removed, so that the focus stays in the open flyout.
fn update_buttons(flyout: &DependencyObject) {
    let commands = crate::flyout_base::target(flyout).as_deref().map(buttons_for_target).unwrap_or_default();
    if let Some(presenter) = crate::flyout_base::presenter(flyout) {
        ensure_content(flyout, &presenter);
    }
    // `InputDevicePrefersPrimaryCommands` (FlyoutBase_partial.cpp:2144-2160).
    let device = with_menu(flyout, |menu| menu.device).unwrap_or_default();
    let prefers_primary = matches!(device, FocusInputDeviceKind::Touch | FocusInputDeviceKind::Pen);
    let (mut primary, mut secondary) = (Vec::new(), Vec::new());
    for &command in &commands {
        let button = button_for(flyout, command);
        if prefers_primary && command.is_primary() {
            // In the row, the text of the shortcut would become a tooltip.
            let _ = AppBarButton::set_keyboard_accelerator_text_override(&button, "");
            primary.push(button);
        } else {
            set_use_overflow_style(&button, true);
            let shortcut = format!("Ctrl+{}", command.accelerator_key() as u8 as char);
            let _ = AppBarButton::set_keyboard_accelerator_text_override(&button, &shortcut);
            secondary.push(button);
        }
    }
    with_menu(flyout, |menu| menu.commands = commands);
    let lists = [
        (CommandBarFlyout::primary_commands(flyout), primary),
        (CommandBarFlyout::secondary_commands(flyout), secondary),
    ];
    for (collection, wanted) in &lists {
        for (index, button) in wanted.iter().enumerate() {
            let button = Value::Object(button.clone());
            if DependencyObjectCollection::index_of(collection, &button) < 0 {
                let _ = DependencyObjectCollection::insert_at(collection, index as u32, button);
            }
        }
    }
    let is_wanted = |element: &Strong<DependencyObject>| {
        lists.iter().any(|(_, wanted)| wanted.iter().any(|button| button.ptr_eq(element)))
    };
    // The focus goes to the first command that is left, before its own command leaves the tree.
    // Otherwise Control::LeaveImpl can tab out of the flyout.
    let loses_focus = lists
        .iter()
        .flat_map(|(collection, _)| elements(collection))
        .any(|element| !is_wanted(&element) && UIElement::focus_state(&element) != FocusState::Unfocused);
    if loses_focus {
        // Not the state of the old button: `AllowFocusOnInteraction` refuses `Pointer`.
        let mut buttons = lists.iter().flat_map(|(_, wanted)| wanted);
        buttons.any(|button| UIElement::focus(button, FocusState::Programmatic));
    }
    for (collection, _) in &lists {
        for (index, element) in elements(collection).iter().enumerate().rev() {
            if !is_wanted(element) {
                let _ = DependencyObjectCollection::remove_at(collection, index as u32);
            }
        }
    }
}

/// The primary commands, and with `all` then the secondary ones.
fn commands_of(flyout: &DependencyObject, all: bool) -> Vec<Strong<DependencyObject>> {
    let mut commands = elements(&CommandBarFlyout::primary_commands(flyout));
    if all {
        commands.extend(elements(&CommandBarFlyout::secondary_commands(flyout)));
    }
    commands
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

fn set(object: &DependencyObject, property: u32, value: Value) {
    let _ = object.set_value(PropertyIndex(property), value);
}

/// Gives the presenter its content, once: the row of the primary commands above the list of the
/// secondary ones.
fn ensure_content(flyout: &DependencyObject, presenter: &DependencyObject) {
    if matches!(ContentControl::content(presenter), Value::Object(_)) {
        return;
    }
    if crate::Control::template(presenter).is_none() {
        fallback_template(presenter, TemplateFactory::new(presenter_template));
    }
    // `CommandBarFlyout::CreatePresenter`. The background and the border stay, because no
    // CommandBarFlyoutCommandBar draws them here.
    set(presenter, PROP_CONTROL_PADDING, Value::Struct(StructValue::Thickness(Thickness::default())));
    set(presenter, PROP_FRAMEWORKELEMENT_MINWIDTH, Value::F64(0.0));
    set(presenter, PROP_FRAMEWORKELEMENT_MINHEIGHT, Value::F64(0.0));
    // CommandBarOverflowPresenter has no peer, so the presenter is the menu.
    let _ = automation_properties::set_automation_control_type(presenter, CONTROL_TYPE_MENU);
    let row = StackPanel::create();
    set(&row, PROP_STACKPANEL_ORIENTATION, Value::Enum(ORIENTATION_HORIZONTAL));
    let list = CommandBarOverflowPresenter::create();
    set(&list, PROP_UIELEMENT_ISTABSTOP, Value::Bool(false));
    set(&list, PROP_CONTROL_BACKGROUND, Value::Null);
    set(&list, PROP_CONTROL_BORDERBRUSH, Value::Null);
    set(&list, PROP_FRAMEWORKELEMENT_MINWIDTH, Value::F64(LIST_MIN_WIDTH));
    let _ = ItemsControl::set_items_source(&list, Value::Object(CommandBarFlyout::secondary_commands(flyout)));
    let content = StackPanel::create();
    if let Some(children) = Panel::children(&content) {
        let _ = UIElementCollection::append(&children, Value::Object(row));
        let _ = UIElementCollection::append(&children, Value::Object(list));
    }
    let key_down = EventIndex(EVENT_UIELEMENT_KEYDOWN);
    events::add_framework_handler_record(&content, key_down, on_key_down, std::ptr::null_mut(), None, false);
    let _ = ContentControl::set_content(presenter, Value::Object(content));
}

/// The children of the row of primary commands.
fn row_children(flyout: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let Value::Object(content) = ContentControl::content(&*crate::flyout_base::presenter(flyout)?) else {
        return None;
    };
    match UIElementCollection::get_at(&*Panel::children(&content)?, 0) {
        Ok(Value::Object(row)) => Panel::children(&row),
        _ => None,
    }
}

/// `GetButton` (TextCommandBarFlyout.cpp:812-930): the button of `command`, created once, with
/// the en-us strings of its `StandardUICommand`.
fn button_for(flyout: &DependencyObject, command: TextControlButton) -> Strong<DependencyObject> {
    let known = with_menu(flyout, |menu| {
        menu.buttons.iter().find(|(known, _)| *known == command).map(|(_, button)| button.clone())
    });
    if let Some(button) = known.flatten() {
        return button;
    }
    let (label, help, symbol) = match command {
        TextControlButton::Cut => ("Cut", "Remove the selected content and put it on the clipboard", Some(57707)),
        TextControlButton::Copy => ("Copy", "Copy the selected content to the clipboard", Some(57711)),
        TextControlButton::Paste => {
            ("Paste", "Insert the contents of the clipboard at the current location", Some(57709))
        }
        TextControlButton::Undo => ("Undo", "Reverse the most recent action", Some(57614)),
        TextControlButton::Redo => ("Redo", "Repeat the most recently undone action", Some(57613)),
        TextControlButton::SelectAll => ("Select All", "Select all content", None),
    };
    let button = AppBarButton::create();
    fallback_template(&button, TemplateFactory::new(command_template));
    let _ = AppBarButton::set_label(&button, label);
    if let Some(symbol) = symbol {
        let icon = SymbolIcon::create();
        set(&icon, PROP_SYMBOLICON_SYMBOL, Value::Enum(symbol));
        let _ = AppBarButton::set_icon(&button, Value::Object(icon));
    }
    let _ = automation_properties::set_help_text(&button, help);
    let accelerator = KeyboardAccelerator::create();
    let _ = KeyboardAccelerator::set_key(&accelerator, command.accelerator_key());
    let _ = KeyboardAccelerator::set_modifiers(&accelerator, VIRTUAL_KEY_MODIFIER_CONTROL);
    let _ = KeyboardAcceleratorCollection::add(&UIElement::keyboard_accelerators(&button), &accelerator);
    let click = EventIndex(EVENT_BUTTONBASE_CLICK);
    events::add_framework_handler_record(&button, click, on_command_click, std::ptr::null_mut(), None, false);
    with_menu(flyout, |menu| menu.buttons.push((command, button.clone())));
    button
}

/// The flyout of the `VectorChanged` handler with the context `ctx`.
fn observed_flyout(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    MENUS.with(|menus| menus.borrow().iter().find(|menu| menu.id == ctx.addr()).and_then(|menu| menu.flyout.upgrade()))
}

fn elements(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    (0..DependencyObjectCollection::size(collection))
        .filter_map(|index| match DependencyObjectCollection::get_at(collection, index) {
            Ok(Value::Object(element)) => Some(element),
            _ => None,
        })
        .collect()
}

/// Forwards a change of `PrimaryCommands` to the row (`SharedHelpers::ForwardVectorChange`).
extern "C" fn on_primary_commands_changed(ctx: *mut c_void, change: CollectionChange, index: u32) {
    let Some(flyout) = observed_flyout(ctx) else { return };
    let Some(row) = row_children(&flyout) else { return };
    let primary = CommandBarFlyout::primary_commands(&flyout);
    let _ = match (change, DependencyObjectCollection::get_at(&primary, index)) {
        (CollectionChange::ItemRemoved, _) => UIElementCollection::remove_at(&row, index),
        (CollectionChange::ItemInserted, Ok(element)) => UIElementCollection::insert_at(&row, index, element),
        (CollectionChange::ItemChanged, Ok(element)) => UIElementCollection::set_at(&row, index, element),
        _ => UIElementCollection::replace_all(&row, elements(&primary).into_iter().map(Value::Object).collect()),
    };
    let elements = elements(&primary);
    for (index, element) in elements.iter().enumerate() {
        set_use_overflow_style(element, false);
        if matches!(element_kind(element), Some(ElementKind::Button | ElementKind::ToggleButton)) {
            app_bar_button_helpers::set_default_label_position(
                element,
                app_bar_button_helpers::DEFAULT_LABEL_POSITION_COLLAPSED,
            );
            set_width(element, ROW_BUTTON_WIDTH);
            set_menu_item(element);
            // `EnsureAutomationSetCountAndPosition` (CommandBarFlyoutCommandBar.cpp:930-985).
            let _ = automation_properties::set_position_in_set(element, index as i32 + 1);
            let _ = automation_properties::set_size_of_set(element, elements.len() as i32);
        }
    }
}

/// Gives the secondary commands the look of a list, as CommandBar does for its overflow menu
/// (`SetOverflowStyleParams`, CommandBar_Partial.cpp:1579-1668), and lets them close the flyout.
extern "C" fn on_secondary_commands_changed(ctx: *mut c_void, _: CollectionChange, _: u32) {
    let Some(flyout) = observed_flyout(ctx) else { return };
    let device = with_menu(&flyout, |menu| menu.device).unwrap_or_default();
    let elements = elements(&CommandBarFlyout::secondary_commands(&flyout));
    let buttons: Vec<_> = elements
        .iter()
        .filter_map(|element| match element_kind(element) {
            Some(ElementKind::Button) => Some((element, false)),
            Some(ElementKind::ToggleButton) => Some((element, true)),
            _ => None,
        })
        .collect();
    let icons = buttons.iter().any(|(button, _)| app_bar_button_helpers::has_icon(button));
    let toggles = buttons.iter().any(|(_, toggle)| *toggle);
    let shortcuts = buttons.iter().any(|(button, _)| {
        app_bar_button_helpers::keyboard_accelerator_text(button).is_some_and(|text| !text.is_empty())
    });
    for element in &elements {
        set_use_overflow_style(element, true);
    }
    for (button, toggle) in buttons {
        set_width(button, f64::NAN);
        set(button, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(HORIZONTAL_ALIGNMENT_STRETCH));
        if toggle {
            app_bar_toggle_button::set_overflow_style_params(button, icons, shortcuts);
        } else {
            app_bar_button::set_overflow_style_params(button, icons, toggles, shortcuts);
        }
        app_bar_button_helpers::set_input_mode(button, device as i64);
        set_menu_item(button);
        for property in [PROP_AUTOMATIONPROPERTIES_POSITIONINSET, PROP_AUTOMATIONPROPERTIES_SIZEOFSET] {
            let _ = button.clear_value(PropertyIndex(property));
        }
        close_when_executed(&flyout, button, toggle);
    }
}

/// Makes a screen reader read `button` as a menu item (`SetKnownCommandLocalizedControlTypes`).
fn set_menu_item(button: &DependencyObject) {
    let _ = automation_properties::set_automation_control_type(button, CONTROL_TYPE_MENU_ITEM);
    let _ = automation_properties::set_localized_control_type(button, "menu item");
}

/// Sets the width that the style of `CommandBarFlyoutCommandBar` gives a button. A width that
/// the app set stays.
fn set_width(button: &DependencyObject, width: f64) {
    let app_set = match button.read_local_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)) {
        LocalValue::Value(Value::F64(local)) => !local.is_nan() && local != ROW_BUTTON_WIDTH,
        LocalValue::Unset => false,
        _ => true,
    };
    if !app_set {
        set(button, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    }
}

/// `SetSecondaryCommandsToCloseWhenExecuted` for one button. An app can keep the button and add
/// it at each `Opening`, so it gets the handler only the first time.
fn close_when_executed(flyout: &DependencyObject, button: &Strong<DependencyObject>, toggle: bool) {
    let is_new = with_menu(flyout, |menu| {
        menu.hooked.retain(|known| known.upgrade().is_some());
        let is_new = !menu.hooked.iter().any(|known| refers_to(known, button));
        if is_new {
            menu.hooked.push(button.downgrade());
        }
        is_new
    });
    if is_new != Some(true) {
        return;
    }
    let events: &[u32] =
        if toggle { &[EVENT_TOGGLEBUTTON_CHECKED, EVENT_TOGGLEBUTTON_UNCHECKED] } else { &[EVENT_BUTTONBASE_CLICK] };
    for &event in events {
        events::add_framework_handler_record(button, EventIndex(event), on_secondary_command, std::ptr::null_mut(), None, false);
    }
}

/// The open TextCommandBarFlyout around `element`, through the weak association of the popup.
fn flyout_around(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut parent = element.parent();
    while let Some(node) = parent {
        if let Some(flyout) = crate::popup::associated_flyout(&node) {
            return TextCommandBarFlyout::is_text_command_bar_flyout(&flyout).then_some(flyout);
        }
        parent = node.parent();
    }
    None
}

extern "C" fn on_command_click(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    let Some(flyout) = flyout_around(sender) else { return };
    let command = with_menu(&flyout, |menu| {
        menu.buttons.iter().find(|(_, button)| std::ptr::eq(&**button, sender)).map(|(command, _)| *command)
    });
    if let Some(command) = command.flatten() {
        TextCommandBarFlyout::execute(&flyout, command);
    }
}

/// `closeFlyoutFunc` (CommandBarFlyout.cpp): a button with a flyout only opens that.
extern "C" fn on_secondary_command(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    let Some(flyout) = flyout_around(sender) else { return };
    let is_secondary = elements(&CommandBarFlyout::secondary_commands(&flyout))
        .iter()
        .any(|element| std::ptr::eq(&**element, sender));
    let has_flyout = element_kind(sender) == Some(ElementKind::Button)
        && matches!(sender.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)), Value::Object(_));
    if is_secondary && !has_flyout {
        close(&flyout);
    }
}

/// `CommandBarFlyoutCommandBar::OnKeyDown` (CommandBarFlyoutCommandBar.cpp:1098-1235), without
/// the More button. Tab goes through the commands too, because each stays a tab stop.
extern "C" fn on_key_down(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    const ESCAPE: u32 = 0x1B;
    const LEFT: u32 = 0x25;
    const UP: u32 = 0x26;
    const RIGHT: u32 = 0x27;
    const DOWN: u32 = 0x28;
    if args.handled() {
        return;
    }
    let Some(key) = args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::key) else { return };
    let Some(flyout) = flyout_around(sender) else { return };
    match key {
        ESCAPE => close(&flyout),
        LEFT | UP | RIGHT | DOWN => {
            let right_to_left = matches!(
                sender.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
                Value::Enum(FLOW_DIRECTION_RIGHT_TO_LEFT)
            );
            let vertical = matches!(key, UP | DOWN);
            let forward = key == DOWN || (!vertical && (key == RIGHT) != right_to_left);
            move_focus(&flyout, vertical, forward);
        }
        _ => return,
    }
    args.set_handled(true);
}

/// Moves the focus to the next command: `vertical` through all of them and around, else through
/// the row to its end.
fn move_focus(flyout: &DependencyObject, vertical: bool, forward: bool) {
    let mut commands = commands_of(flyout, vertical);
    let is_focused = |command: &Strong<DependencyObject>| UIElement::focus_state(command) != FocusState::Unfocused;
    if !forward {
        commands.reverse();
    }
    let Some(focused) = commands.iter().position(is_focused) else { return };
    let (before, after) = commands.split_at(focused);
    let around = if vertical { before } else { &[] };
    after[1..].iter().chain(around).any(|command| UIElement::focus(command, FocusState::Keyboard));
}

/// Hides the open `flyout` and gives the focus back to its target.
fn close(flyout: &Strong<DependencyObject>) {
    if !crate::flyout_base::is_open(flyout) {
        return;
    }
    // Return focus before removing the focused command from the tree. Otherwise
    // Control::LeaveImpl can tab to an unrelated control before Popup restores focus.
    // Respect a handler that already moved focus outside the menu.
    if let Some(target) = crate::flyout_base::target(flyout)
        && let Some(presenter) = crate::flyout_base::presenter(flyout)
        && let Some(root) = UIElement::xaml_root(&target)
        && let Some(focused) = FocusManager::get_focused_element(&root)
        && crate::ui_element::is_self_or_ancestor(&focused, &presenter)
    {
        UIElement::focus(&target, FocusState::Pointer);
    }
    crate::flyout_base::hide(flyout);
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
    drop_dead_flyouts();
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
        // DependencyProperty.cpp:253, 268.
        let placement = if property == PROP_UIELEMENT_CONTEXTFLYOUT {
            PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT
        } else {
            PLACEMENT_TOP_EDGE_ALIGNED_LEFT
        };
        set(&flyout, PROP_FLYOUTBASE_PLACEMENT, Value::Enum(placement));
        if is_type(owner, TYPE_TEXTBLOCK) {
            events::add_framework_handler_record(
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

    /// The buttons that the last `UpdateButtons` laid out.
    pub fn buttons(flyout: &DependencyObject) -> Vec<TextControlButton> {
        with_menu(flyout, |menu| menu.commands.clone()).unwrap_or_default()
    }

    /// Whether a laid-out button has `key` (with the command modifier) as its accelerator, the
    /// test the upstream `GetAvailableCommands` helpers use.
    pub fn has_command(flyout: &DependencyObject, key: u32) -> bool {
        Self::buttons(flyout).iter().any(|button| button.accelerator_key() == key)
    }

    /// `ExecuteCutCommand`/`ExecuteCopyCommand`/`ExecutePasteCommand`/`ExecuteSelectAllCommand`:
    /// runs `button` on the placement target. In the primary commands it then updates the buttons,
    /// else it closes the flyout. A button the target does not offer does nothing.
    pub fn execute(flyout: &Strong<DependencyObject>, button: TextControlButton) {
        let Some(target) = crate::flyout_base::target(flyout) else {
            return;
        };
        if !buttons_for_target(&target).contains(&button) {
            return;
        }
        if is_type(&target, TYPE_TEXTBOX) {
            let command = match button {
                TextControlButton::Cut => TextCommand::Cut,
                TextControlButton::Copy => TextCommand::Copy,
                TextControlButton::Paste => TextCommand::Paste,
                TextControlButton::Undo => TextCommand::Undo,
                TextControlButton::Redo => TextCommand::Redo,
                TextControlButton::SelectAll => TextCommand::SelectAll,
            };
            TextBox::execute_command(&target, command);
        } else if is_type(&target, TYPE_TEXTBLOCK) {
            match button {
                TextControlButton::Copy => {
                    text_selection::copy_selection_to_clipboard(&target);
                }
                TextControlButton::SelectAll => text_selection::select_all(&target),
                _ => {}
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
        let in_row = elements(&CommandBarFlyout::primary_commands(flyout))
            .iter()
            .any(|element| element.ptr_eq(&button_for(flyout, button)));
        if !in_row {
            close(flyout);
        } else if crate::flyout_base::is_open(flyout) {
            update_buttons(flyout);
        }
    }
}
