//! `Microsoft.UI.Xaml.Controls.ComboBox`: the selection control with an in-window dropdown
//! (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ComboBox_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ComboBox/ComboBox.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ComboBox/ComboBox.custom.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ComboBox/ComboBox.partial.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ComboBox/ComboBox.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.ComboBox
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ComboBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_LightDismiss_UITest.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_ThemeResources.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs
//!
//! `ComboBox` extends `Selector` (08-07) and consumes the Phase 5 in-window popup layer
//! (`popup.rs`, D-07/D-10): the Fluent template's `Popup` part opens below the ComboBox (flipping
//! above when it does not fit), matches the ComboBox's width, bounds its height with
//! `MaxDropDownHeight`, takes light dismiss, and returns focus on close.
//!
//! **Properties.** `IsDropDownOpen`, `PlaceholderText`, `MaxDropDownHeight`, `IsEditable`,
//! `IsTextSearchEnabled` (default true), `SelectionChangedTrigger`, `Header`/`HeaderTemplate`,
//! `Description`, `PlaceholderForeground`, `TextBoxStyle`, `LightDismissOverlayMode`,
//! `IsSelectionBoxHighlighted`, `Text` and the read-only `SelectionBoxItem`,
//! `SelectionBoxItemTemplate` and `TemplateSettings` (`ComboBoxTemplateSettings`).
//!
//! **Dropdown.** `OnApplyTemplate` looks up `Popup`, `PopupBorder`, `ScrollViewer`,
//! `ContentPresenter`, `PlaceholderTextBlock` and the deferred (`x:Load="False"`)
//! `EditableText`, `DropDownOverlay` and `HeaderContentPresenter` stubs. Opening (`OnOpen`)
//! sets `PlacementTarget`/`DesiredPlacement`, light dismiss, the content width
//! (`TemplateSettings.DropDownContentMinWidth`, ComboBox width less the 1px PopupBorder border
//! on each side) and `MaxDropDownHeight`, opens the popup, materialises the items and focuses
//! the selected (or first) item; closing (`OnClose`) restores the cancelled index, closes the
//! popup and raises `DropDownClosed`. A popup closed externally (light dismiss, Escape, a
//! direct `Popup.IsOpen = false`) syncs `IsDropDownOpen` back to false and raises
//! `DropDownClosed` (`When_ComboBox_Popup_Dismissed`).
//!
//! **Keyboard and type-ahead.** Alt+Down/Up, F4, Space and Enter open; Up/Down/Home/End/
//! PageUp/PageDown move focus in the open dropdown (committing with Enter/Space, Ctrl+Enter
//! deselects), Escape closes and restores the index, Tab closes and lets focus leave; typing
//! characters searches the items (`IsTextSearchEnabled`, 1 s search-string timeout, dispatcher
//! clock only, D-18). Losing focus while open closes the dropdown.
//!
//! **Editable mode.** Typing searches the items and completes the text. Enter, Tab, losing the
//! focus and closing the list commit the text (`CommitRevertEditableSearch`): a matching item is
//! selected, any other text raises `TextSubmitted` and, unless a handler sets `Handled`, becomes
//! the `SelectedItem` with `SelectedIndex` -1. Escape, a press outside the open list and losing
//! the focus with the list open revert instead. A ComboBox that leaves the live tree gets no
//! LostFocus here, so [`on_element_leaving`] commits an edited text.
//! A click on the arrow (`DropDownOverlay`) opens the list, or closes it with a commit; a click
//! elsewhere goes to the text box.
//!
//! **Visual states.** `ChangeVisualState` ports `ComboBox::ChangeVisualState`
//! (`ComboBox_Partial.cpp:800-960`): `EditableModeStates`, `CommonStates`
//! (`Normal`/`PointerOver`/`Pressed`/`Disabled`), `FocusStates`
//! (`Unfocused`/`PointerFocused`/`Focused`/`FocusedPressed`/`FocusedDropDown`), `PresenterStates`
//! (`Full`) and `DropDownStates` (`Opened`/`Closed`).
//!
//! Not ported: inline mode (`IsInline`, the template lacks the inline parts), the
//! `CarouselPanel` items panel (deferred-v2; the port falls back to a `StackPanel`),
//! drag/scroll-into-view animation and the `Window` automation pattern. The other differences are
//! in `tracking/deviations/08-09-combo-box-deviations.md`.

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_COMBOBOX_DROPDOWNCLOSED, EVENT_COMBOBOX_DROPDOWNOPENED, EVENT_COMBOBOX_TEXTSUBMITTED,
    EVENT_FRAMEWORKELEMENT_UNLOADED, EVENT_POPUP_CLOSED,
    EVENT_SELECTOR_SELECTIONCHANGED, EVENT_UIELEMENT_CHARACTERRECEIVED, EVENT_UIELEMENT_GOTFOCUS,
    EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED,
    EVENT_UIELEMENT_POINTERWHEELCHANGED, EVENT_UIELEMENT_PREVIEWKEYDOWN, PROP_COMBOBOX_HEADER, PROP_COMBOBOX_HEADERTEMPLATE,
    PROP_COMBOBOX_ISDROPDOWNOPEN, PROP_COMBOBOX_ISEDITABLE,
    PROP_COMBOBOX_ISSELECTIONBOXHIGHLIGHTED, PROP_COMBOBOX_ISTEXTSEARCHENABLED,
    PROP_COMBOBOX_MAXDROPDOWNHEIGHT, PROP_COMBOBOX_PLACEHOLDERTEXT, PROP_COMBOBOX_SELECTIONBOXITEM,
    PROP_COMBOBOX_SELECTIONCHANGEDTRIGGER, PROP_COMBOBOX_TEMPLATESETTINGS, PROP_COMBOBOX_TEXT,
    PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNCLOSEDHEIGHT,
    PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNCONTENTMINWIDTH,
    PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOPENEDHEIGHT, PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOFFSET,
    PROP_COMBOBOXTEMPLATESETTINGS_SELECTEDITEMDIRECTION, PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MAXHEIGHT,
    PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_ITEMSCONTROL_DISPLAYMEMBERPATH, PROP_POPUP_DESIREDPLACEMENT, PROP_POPUP_ISLIGHTDISMISSENABLED,
    PROP_POPUP_SHOULDCONSTRAINTOROOTBOUNDS,
    PROP_SELECTORITEM_ISSELECTED, PROP_UIELEMENT_VISIBILITY, TYPE_COMBOBOX,
    TYPE_COMBOBOXITEM, TYPE_COMBOBOXTEMPLATESETTINGS, TYPE_CONTENTCONTROL, TYPE_CONTENTPRESENTER,
    TYPE_POPUP, TYPE_TEXTBOX,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::automation::automation_event_sink::EVENT_PROPERTY_CHANGED;
use crate::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use crate::content_control::ContentControl;
use crate::content_presenter::ContentPresenter;
use crate::control::Control;
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::dropdowns::combo_box_automation_peer;
pub use crate::dropdowns::combo_box_event_args::ComboBoxTextSubmittedEventArgs;
use crate::dropdowns::combo_box_item::ComboBoxItem;
use crate::event_manager::{add_handler_record, raise_routed_event};
use crate::focus_events::{FocusInputDeviceKind, FocusState};
use crate::focus_manager::focus_state_of;
use crate::host_driver::drop_dead;
use crate::items_control::{ItemsControl, ItemsControlOverrides};
use crate::keyboard::{CharacterReceivedRoutedEventArgs, KeyRoutedEventArgs};
use crate::pointer::PointerRoutedEventArgs;
use crate::popup;
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::selectors::selector::{self, SELECTOR_VTABLE};
use crate::selectors::selector_item;
use crate::text_editing::TextBox;
use crate::theme_layer;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// `PopupPlacementMode.BottomEdgeAlignedLeft` (`Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT`).
const DROPDOWN_PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT: i64 = 7;
/// `AnimationDirection.Top` and `.Bottom`.
const DIRECTION_TOP: i64 = 1;
const DIRECTION_BOTTOM: i64 = 3;
/// `ComboBoxSelectionChangedTrigger.Always`.
const SELECTION_CHANGED_TRIGGER_ALWAYS: i64 = 1;
/// The type-ahead search string timeout (1000 ms, `HasSearchStringTimedOut`).
const SEARCH_TIMEOUT_NS: u64 = 1_000_000_000;

const VK_BACK: u32 = 8;
const VK_TAB: u32 = 9;
const VK_ENTER: u32 = 13;
const VK_ESCAPE: u32 = 27;
const VK_SPACE: u32 = 32;
const VK_PAGE_UP: u32 = 33;
const VK_PAGE_DOWN: u32 = 34;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;
const VK_F4: u32 = 115;
const VK_GAMEPAD_A: u32 = 195;
const VK_GAMEPAD_B: u32 = 196;
const VK_GAMEPAD_DPAD_UP: u32 = 203;
const VK_GAMEPAD_DPAD_DOWN: u32 = 204;
const VK_GAMEPAD_LEFT_THUMBSTICK_UP: u32 = 211;
const VK_GAMEPAD_LEFT_THUMBSTICK_DOWN: u32 = 212;

/// Per-ComboBox state (`ComboBox` members, `ComboBox_Partial.h`).
#[derive(Default)]
struct ComboBoxData {
    popup: Option<Strong<DependencyObject>>,
    popup_border: Option<Strong<DependencyObject>>,
    scroll_viewer: Option<Strong<DependencyObject>>,
    content_presenter: Option<Strong<DependencyObject>>,
    placeholder_text_block: Option<Strong<DependencyObject>>,
    editable_text: Option<Strong<DependencyObject>>,
    drop_down_overlay: Option<Strong<DependencyObject>>,
    pointer_over_main: bool,
    pointer_over_popup: bool,
    pointer_over_overlay: bool,
    pressed: bool,
    /// `m_restoreIndexSet` / `m_indexToRestoreOnCancel`.
    restore_index_set: bool,
    index_to_restore_on_cancel: i32,
    /// `m_isClosingDueToCancel`.
    closing_due_to_cancel: bool,
    /// `m_shouldPerformActions` (pointer press released over the control).
    should_perform_actions: bool,
    /// `m_searchString` / `m_timeSinceLastCharacterReceived` / `m_isInSearchingMode`.
    search_string: String,
    last_search_ns: u64,
    in_searching_mode: bool,
    /// `m_searchResultIndex` (editable search), -1 when nothing matched. `None` is
    /// `m_isSearchResultIndexSet == false`.
    search_result_index: Option<i32>,
    /// `m_customValueRef`: the last custom value, kept after another item is selected so that a
    /// revert can go back to it.
    custom_value: Option<Value>,
    /// The text of the text box that needs no commit. Another text is an edit.
    committed_text: String,
    /// The list closes because of a press in the text box: neither commit nor revert.
    keep_edit_on_close: bool,
    /// The press on the arrow closed the list, so its release does not open it again.
    arrow_closed_list: bool,
    /// `m_shouldMoveFocusToTextBox`.
    should_move_focus_to_text_box: bool,
    /// The app handled the key in a preview event, so the text box part's own keys do nothing.
    preview_key_handled: bool,
    /// The index shown selected for keyboard navigation (`m_indexForcedToSelectedVisual`).
    forced_selected: Option<usize>,
    /// The index shown unselected while another item is forced selected.
    forced_unselected: Option<usize>,
    /// `m_isDropDownClosing`.
    closing_drop_down: bool,
    /// `m_bPopupHasBeenArrangedOnce`: the layout has placed the list since it opened.
    list_placed: bool,
    /// A guard around `IsDropDownOpen` handling (no re-entry while opening/closing).
    handling_open_change: bool,
}

static COMBO_BOX_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    get_container_for_item_override: Some(get_container_for_item),
    is_item_its_own_container_override: Some(is_item_its_own_container),
    prepare_container_for_item_override: Some(prepare_container),
    clear_container_for_item_override: Some(clear_container),
    ..ItemsControlOverrides::NONE
};

pub(crate) static COMBO_BOX_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMBOBOX),
    base: Some(&SELECTOR_VTABLE),
    create: Some(create_combo_box),
    validate_set: SELECTOR_VTABLE.validate_set,
    on_property_changed: Some(combo_box_property_changed),
    for_each_child: SELECTOR_VTABLE.for_each_child,
    drain_class_data: SELECTOR_VTABLE.drain_class_data,
    overrides: Some(&COMBO_BOX_OVERRIDES),
    on_apply_template: Some(combo_box_on_apply_template),
    on_create_automation_peer: Some(combo_box_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `ComboBoxTemplateSettings` (`Microsoft.UI.Xaml.Controls.Primitives.ComboBoxTemplateSettings`):
/// the read-only values the ComboBox computes for its template (the dropdown height/offset and
/// the content minimum width).
pub(crate) static COMBO_BOX_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMBOBOXTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn create_combo_box(type_index: TypeIndex) -> Strong<DependencyObject> {
    let control = selector::create_selector_derived(type_index, &COMBO_BOX_VTABLE);
    register_data(&control);
    // `ComboBox::ComboBox` (ComboBox_Partial.cpp:145-160): TemplateSettings is created with the
    // control and its SelectedItemDirection starts at Top.
    let settings = DependencyObject::new(&COMBO_BOX_TEMPLATE_SETTINGS_VTABLE);
    let _ = settings.set_value_internal(
        PropertyIndex(PROP_COMBOBOXTEMPLATESETTINGS_SELECTEDITEMDIRECTION),
        Value::Enum(DIRECTION_TOP),
    );
    let _ = control.set_value_internal(
        PropertyIndex(PROP_COMBOBOX_TEMPLATESETTINGS),
        Value::Object(settings),
    );
    for (event, handler) in [
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_CHARACTERRECEIVED, on_character_received as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERMOVED, on_pointer_moved as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERWHEELCHANGED, on_pointer_wheel_changed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn),
        (EVENT_SELECTOR_SELECTIONCHANGED, on_selection_changed as RoutedEventHandlerFn),
        (EVENT_FRAMEWORKELEMENT_UNLOADED, on_unloaded as RoutedEventHandlerFn),
    ] {
        add_handler_record(
            &control,
            EventIndex(event),
            handler,
            std::ptr::null_mut(),
            None,
            false,
        );
    }
    control
}

/// A control, held weakly, and its state.
type BoxEntry = (Weak<DependencyObject>, ComboBoxData);

thread_local! {
    /// Per-ComboBox state keyed by the control's identity (`ControlData::extra` belongs to the
    /// `ItemsControl` base).
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static COMBO_BOXES: ManuallyDrop<RefCell<Vec<BoxEntry>>> = const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// Drops the parts of controls that are gone, and says whether there was one.
pub(crate) fn drop_dead_data() -> bool {
    COMBO_BOXES.with(|list| drop_dead(list, |(control, _)| control))
}

fn register_data(control: &Strong<DependencyObject>) {
    COMBO_BOXES.with(|list| {
        list.borrow_mut().push((control.downgrade(), ComboBoxData::default()));
    });
}

fn with_data<R>(control: &DependencyObject, f: impl FnOnce(&ComboBoxData) -> R) -> Option<R> {
    drop_dead_data();
    COMBO_BOXES.with(|list| {
        let list = list.borrow();
        let (_, data) = list
            .iter()
            .find(|(weak, _)| weak.upgrade().is_some_and(|object| std::ptr::eq(&*object, control)))?;
        Some(f(data))
    })
}

fn with_data_mut<R>(control: &DependencyObject, f: impl FnOnce(&mut ComboBoxData) -> R) -> Option<R> {
    drop_dead_data();
    COMBO_BOXES.with(|list| {
        let mut list = list.borrow_mut();
        let (_, data) = list
            .iter_mut()
            .find(|(weak, _)| weak.upgrade().is_some_and(|object| std::ptr::eq(&*object, control)))?;
        Some(f(data))
    })
}

/// Whether `object` is a `ComboBox` (or derived).
pub(crate) fn is_combo_box(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_COMBOBOX), object.type_index())
}

fn prop_bool(control: &DependencyObject, property: u32) -> bool {
    matches!(control.get_value(PropertyIndex(property)), Value::Bool(true))
}

/// `ComboBox.IsDropDownOpen`.
pub fn is_drop_down_open(control: &DependencyObject) -> bool {
    prop_bool(control, PROP_COMBOBOX_ISDROPDOWNOPEN)
}

/// `ComboBox.IsEditable`.
pub(crate) fn is_editable(control: &DependencyObject) -> bool {
    prop_bool(control, PROP_COMBOBOX_ISEDITABLE)
}

/// The editable `TextBox` part, once materialised (`GetEditableTextPart`).
pub(crate) fn editable_text(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(control, |data| data.editable_text.clone()).flatten()
}

/// `ComboBox.GetSearchResultIndex` when a search result is set.
pub(crate) fn search_result_index(control: &DependencyObject) -> Option<i32> {
    with_data(control, |data| data.search_result_index).flatten()
}

/// The container factory (`ComboBox::GetContainerForItemOverride`): a `ComboBoxItem`.
fn get_container_for_item(_control: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    ComboBoxItem::create()
}

/// `ComboBox::IsItemItsOwnContainerOverride` (`ComboBox.partial.mux.cs:566`): a `ComboBoxItem`.
fn is_item_its_own_container(_control: &Strong<DependencyObject>, item: &Value) -> bool {
    matches!(item, Value::Object(object) if object.type_index() == TypeIndex(TYPE_COMBOBOXITEM))
}

fn prepare_container(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::prepare_container_for_item_override_default(control, container, item);
    selector::prepare_selector_container(control, container, item);
    selector_item::change_visual_state(container, false);
}

fn clear_container(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::clear_container_for_item_override_default(control, container, item);
    if is_assignable_from(TypeIndex(TYPE_COMBOBOXITEM), container.type_index()) {
        let _ = container.set_value(PropertyIndex(PROP_SELECTORITEM_ISSELECTED), Value::Bool(false));
    }
}

/// `ComboBox::OnApplyTemplate` (ComboBox_Partial.cpp:176-270).
fn combo_box_on_apply_template(control: &Strong<DependencyObject>) {
    // The base `Selector::OnApplyTemplate` looks up the ScrollViewer template child.
    if let Some(hook) = SELECTOR_VTABLE.on_apply_template {
        hook(control);
    }
    // The old parts first (ComboBox_Partial.cpp:177-183): this drops a custom value.
    disable_editable_mode(control);
    let popup = template_part(control, "Popup", TYPE_POPUP);
    let popup_border = template_part(control, "PopupBorder", TYPE_FRAMEWORKELEMENT_ANY);
    let scroll_viewer = Control::get_template_child(control, "ScrollViewer");
    let content_presenter = template_part(control, "ContentPresenter", TYPE_CONTENTPRESENTER);
    let placeholder_text_block = Control::get_template_child(control, "PlaceholderTextBlock");

    if let Some(popup) = &popup {
        popup::set_owner(popup, control);
        let _ = popup.set_value(
            PropertyIndex(PROP_POPUP_DESIREDPLACEMENT),
            Value::Enum(DROPDOWN_PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT),
        );
        let _ = popup.set_value(
            PropertyIndex(PROP_POPUP_ISLIGHTDISMISSENABLED),
            Value::Bool(true),
        );
        let _ = popup.set_value(
            PropertyIndex(PROP_POPUP_SHOULDCONSTRAINTOROOTBOUNDS),
            Value::Bool(true),
        );
        add_handler_record(
            popup,
            EventIndex(EVENT_POPUP_CLOSED),
            on_popup_closed as RoutedEventHandlerFn,
            std::ptr::null_mut(),
            None,
            false,
        );
    }

    with_data_mut(control, |data| {
        data.popup = popup;
        data.popup_border = popup_border;
        data.scroll_viewer = scroll_viewer;
        data.content_presenter = content_presenter;
        data.placeholder_text_block = placeholder_text_block;
        data.editable_text = None;
        data.drop_down_overlay = None;
    });

    if is_editable(control) {
        update_editable_mode(control);
    } else {
        // The deferred stubs stay unloaded until editable mode needs them.
        if let Some(stub) = with_data(control, |data| data.editable_text.clone()).flatten() {
            let _ = stub.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1));
        }
        if let Some(stub) = with_data(control, |data| data.drop_down_overlay.clone()).flatten() {
            let _ = stub.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1));
        }
    }
    update_header_visibility(control);
    update_content_presenter(control);
    change_visual_state(control, false);
}

/// A template part of `expected` type; a deferred (`x:Load="False"`) part is realized.
fn template_part(
    control: &Strong<DependencyObject>,
    name: &str,
    expected: u32,
) -> Option<Strong<DependencyObject>> {
    // `GetTemplateChild` realizes a deferred part.
    Control::get_template_child(control, name).filter(|child| {
        expected == TYPE_FRAMEWORKELEMENT_ANY || is_assignable_from(TypeIndex(expected), child.type_index())
    })
}

/// Any `FrameworkElement` type index (the PopupBorder part is a `Border`).
const TYPE_FRAMEWORKELEMENT_ANY: u32 = 16;

/// `ComboBox::UpdateHeaderPresenterVisibility`: show the header presenter when a `Header` or
/// `HeaderTemplate` is set.
fn update_header_visibility(control: &DependencyObject) {
    let has_header = control.get_value(PropertyIndex(PROP_COMBOBOX_HEADER)) != Value::Null
        || control.get_value(PropertyIndex(PROP_COMBOBOX_HEADERTEMPLATE)) != Value::Null;
    if Control::template_root(control).is_none() {
        return;
    }
    Control::conditionally_get_template_part_and_update_visibility(control, "HeaderContentPresenter", has_header);
}

/// `ComboBox::SetupEditableMode` / `DisableEditableMode` (ComboBox.partial.mux.cs:76-210): the
/// `EditableText` and `DropDownOverlay` deferred parts are materialised and shown while
/// `IsEditable` is true.
fn update_editable_mode(control: &Strong<DependencyObject>) {
    if is_editable(control) {
        let editable = editable_text(control).or_else(|| {
            let materialized = template_part(control, "EditableText", TYPE_TEXTBOX)?;
            with_data_mut(control, |data| data.editable_text = Some(materialized.clone()));
            // Width and Height of 0 hide the part, and a minimum size would win over them. The
            // built-in TextBox style of WinUI (generic.xaml:21358-21376) sets no minimum; the one
            // of the port is the Fluent style, whose minimum is 64 by 32.
            let _ = materialized.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINWIDTH), Value::F64(0.0));
            let _ = materialized.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINHEIGHT), Value::F64(0.0));
            for (event, handler) in [
                (EVENT_UIELEMENT_PREVIEWKEYDOWN, on_text_box_preview_key_down as RoutedEventHandlerFn),
                (EVENT_UIELEMENT_KEYDOWN, on_text_box_key_down as RoutedEventHandlerFn),
                (EVENT_UIELEMENT_CHARACTERRECEIVED, on_text_box_character_received as RoutedEventHandlerFn),
            ] {
                // The TextBox marks its own keys and characters handled.
                add_handler_record(&materialized, EventIndex(event), handler, std::ptr::null_mut(), None, true);
            }
            Some(materialized)
        });
        if let Some(editable) = &editable {
            update_editable_text_box(control, &selector::selected_item(control), false, false);
            let _ = editable.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(0));
            let _ = editable.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(0.0));
            let _ = editable.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(0.0));
            selector::set_allow_custom_values(control, true);
            // Without a selection the box shows `Text`, which its binding may bring later.
            let text = match selector::selected_item(control) {
                Value::Null => ComboBox::text(control),
                _ => TextBox::text(editable),
            };
            with_data_mut(control, |data| data.committed_text = text);
        }
        let overlay = with_data(control, |data| data.drop_down_overlay.clone()).flatten().or_else(|| {
            let materialized = template_part(control, "DropDownOverlay", TYPE_FRAMEWORKELEMENT_ANY)?;
            with_data_mut(control, |data| data.drop_down_overlay = Some(materialized.clone()));
            for (event, handler) in [
                (EVENT_UIELEMENT_POINTERENTERED, on_overlay_pointer_entered as RoutedEventHandlerFn),
                (EVENT_UIELEMENT_POINTEREXITED, on_overlay_pointer_exited as RoutedEventHandlerFn),
            ] {
                add_handler_record(&materialized, EventIndex(event), handler, std::ptr::null_mut(), None, false);
            }
            Some(materialized)
        });
        if let Some(overlay) = overlay {
            let _ = overlay.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(0));
        }
        reset_editable_search(control);
    } else {
        disable_editable_mode(control);
    }
}

/// `ComboBox::DisableEditableMode` (ComboBox_Partial.cpp:422-484): a custom value cannot stay
/// selected without the text box.
fn disable_editable_mode(control: &Strong<DependencyObject>) {
    let Some(editable) = editable_text(control) else {
        return;
    };
    let _ = editable.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1));
    if let Some(overlay) = with_data(control, |data| data.drop_down_overlay.clone()).flatten() {
        let _ = overlay.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1));
    }
    reset_editable_search(control);
    let custom = with_data_mut(control, |data| data.custom_value.take()).flatten();
    if custom.is_some() {
        let _ = selector::set_selected_item(control, Value::Null);
    }
    selector::set_allow_custom_values(control, false);
    let _ = TextBox::set_text(&editable, "");
    // The text box covered the presenter while it had the focus.
    if let Some(presenter) = with_data(control, |data| data.content_presenter.clone()).flatten() {
        let _ = presenter.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(0));
    }
    update_content_presenter(control);
}

/// `ResetSearch`, `ResetSearchString` and the restore index (ComboBox_Partial.cpp:396-404).
fn reset_editable_search(control: &DependencyObject) {
    with_data_mut(control, |data| {
        data.search_string.clear();
        data.restore_index_set = false;
        data.index_to_restore_on_cancel = -1;
    });
    set_search_result_index(control, None);
}

fn display_text(value: &Value) -> String {
    match value {
        Value::Str(text) => text.to_string(),
        Value::I32(number) => number.to_string(),
        Value::I64(number) => number.to_string(),
        Value::F64(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Enum(number) => number.to_string(),
        Value::Object(object) => {
            if is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), object.type_index()) {
                display_text(&ContentControl::content(object))
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

/// `TryGetStringValue`: the text of an item, read through `DisplayMemberPath`.
fn item_text(control: &DependencyObject, item: &Value) -> String {
    let path = display_member_path(control);
    if path.is_empty() || !matches!(item, Value::Object(_)) {
        return display_text(item);
    }
    selector::resolve_path(item, &path).map_or_else(|| display_text(item), |value| display_text(&value))
}

fn display_member_path(control: &DependencyObject) -> String {
    match control.get_value(PropertyIndex(PROP_ITEMSCONTROL_DISPLAYMEMBERPATH)) {
        Value::Str(path) => path.to_string(),
        _ => String::new(),
    }
}

/// The selected item's content (`GetSelectionContent`: a `ComboBoxItem`'s `Content`, else the
/// item itself).
fn selection_content(item: &Value) -> Value {
    match item {
        Value::Object(object)
            if is_assignable_from(TypeIndex(TYPE_COMBOBOXITEM), object.type_index()) =>
        {
            ContentControl::content(object)
        }
        other => other.clone(),
    }
}

/// `ComboBox::UpdateEditableTextBox` (ComboBox_Partial.cpp:1495-1555): shows `item` in the text
/// box. With `select_text` all of it is selected, or only what the search added to the typed text.
/// No item leaves the text alone, and so does a text that differs only in case.
fn update_editable_text_box(control: &DependencyObject, item: &Value, select_text: bool, select_all: bool) {
    let Some(editable) = editable_text(control) else { return };
    if *item == Value::Null {
        return;
    }
    let text = item_text(control, item);
    with_data_mut(control, |data| data.search_string = text.clone());
    if eq_ignore_case(&text, &TextBox::text(&editable)) {
        return;
    }
    let start = TextBox::selection_start(&editable);
    // `BeforeTextChanging` may refuse the text.
    let _ = TextBox::set_text(&editable, &text);
    if !select_text {
        return;
    }
    if select_all {
        TextBox::select_all(&editable);
    } else {
        let length = text.encode_utf16().count() as i32;
        let _ = TextBox::select(&editable, start.min(length), (length - start).max(0));
    }
}

/// `AreStringsEqual` (`_wcsicmp`).
fn eq_ignore_case(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

/// `ComboBox::SetContentPresenter` / `UpdateContentPresenter` (ComboBox.custom.cs:294-360): the
/// `ContentPresenter` shows the selected item's content, or the `PlaceholderTextBlock` when
/// nothing is selected.
fn update_content_presenter(control: &DependencyObject) {
    let presenter = with_data(control, |data| data.content_presenter.clone()).flatten();
    let Some(presenter) = presenter else {
        return;
    };
    let selected = selector::selected_item(control);
    if selected == Value::Null {
        if let Some(placeholder) = with_data(control, |data| data.placeholder_text_block.clone()).flatten() {
            let _ = ContentPresenter::set_content(&presenter, Value::Object(placeholder));
        }
        let _ = control.set_value_internal(PropertyIndex(PROP_COMBOBOX_SELECTIONBOXITEM), Value::Null);
    } else {
        let content = selection_content(&selected);
        let text = Value::Str(item_text(control, &selected).into());
        let _ = control.set_value_internal(PropertyIndex(PROP_COMBOBOX_SELECTIONBOXITEM), content.clone());
        // Before the content, because the text of an editable ComboBox shows itself.
        let _ = control.set_value_internal(PropertyIndex(PROP_COMBOBOX_TEXT), text.clone());
        let shown = if display_member_path(control).is_empty() { content } else { text };
        let _ = ContentPresenter::set_content(&presenter, shown);
    }
}

/// `ComboBox::OnSelectionChanged` (ComboBox.partial.mux.cs:744-805): update the content
/// presenter, clear any forced-selected override and re-evaluate the visual states. It runs
/// before the app's handlers, which the constructor's subscription guarantees.
extern "C" fn on_selection_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    clear_selected_index_override(&control);
    if is_editable(&control) && editable_text(&control).is_some() {
        on_editable_selection_changed(&control);
    } else {
        update_content_presenter(&control);
        if selector::selected_item(&control) == Value::Null {
            let _ = control.set_value_internal(PropertyIndex(PROP_COMBOBOX_TEXT), Value::Str("".into()));
        }
    }
    change_visual_state(&control, false);
}

/// The `SelectedItem` change of an editable ComboBox (ComboBox_Partial.cpp:1326-1357), then the
/// restore index of `OnSelectionChanged` (:1474-1483).
fn on_editable_selection_changed(control: &Strong<DependencyObject>) {
    let index = selector::selected_index(control);
    let item = selector::selected_item(control);
    set_search_result_index(control, Some(index));
    if index == -1 && item != Value::Null {
        with_data_mut(control, |data| data.custom_value = Some(item.clone()));
    }
    update_editable_text_box(control, &item, true, true);
    if item != Value::Null {
        note_committed_text(control);
    }
    if is_drop_down_open(control) {
        // Closing the list commits.
        return;
    }
    if index > -1 {
        commit_revert_editable_search(control, false);
    } else {
        update_content_presenter(control);
    }
    let old_index = selector::old_selected_index(control);
    with_data_mut(control, |data| {
        if !data.restore_index_set {
            data.restore_index_set = true;
            data.index_to_restore_on_cancel = old_index;
        }
    });
}

/// `ComboBox::CommitRevertEditableSearch` (ComboBox_Partial.cpp:2441-2600): makes the text of the
/// text box the selection, or goes back to the last value (`restore`). A text outside the items
/// raises `TextSubmitted` and becomes a custom value unless a handler sets `Handled`.
///
/// It opens, closes and focuses nothing, so it is safe for a control that leaves the tree. The
/// handlers may change the items, the selection, the mode or the tree: no borrow is held over a
/// call, and everything is read again after the event.
pub(crate) fn commit_revert_editable_search(control: &Strong<DependencyObject>, restore: bool) {
    let Some(editable) = editable_text(control) else { return };
    // A handler below may take the ComboBox out of the tree, which must not commit again.
    note_committed_text(control);
    if restore {
        let (set, index, custom) = with_data(control, |data| {
            (data.restore_index_set, data.index_to_restore_on_cancel, data.custom_value.clone())
        })
        .unwrap_or((false, -1, None));
        if set {
            let _ = match custom {
                Some(custom) if index == -1 => selector::set_selected_item(control, custom),
                _ => selector::set_selected_index(control, index),
            };
        }
    } else {
        let index = editable_search_result(control, &editable);
        if index > -1 {
            select_index_from_text(control, index);
        } else {
            commit_custom_text(control, &editable);
        }
        // A handler of `TextSubmitted` turned the mode off or replaced the template.
        if !is_editable(control) || !editable_text(control).is_some_and(|part| part.ptr_eq(&editable)) {
            return;
        }
    }

    let item = selector::selected_item(control);
    if item == Value::Null {
        let _ = TextBox::set_text(&editable, "");
        TextBox::select_all(&editable);
    } else {
        update_editable_text_box(control, &item, true, true);
    }
    // Last, because the new text shows itself in the presenter (`PROP_COMBOBOX_TEXT`).
    update_content_presenter(control);
    note_committed_text(control);
    set_search_result_index(control, None);
    with_data_mut(control, |data| {
        data.restore_index_set = false;
        data.index_to_restore_on_cancel = -1;
    });
}

fn note_committed_text(control: &DependencyObject) {
    if let Some(editable) = editable_text(control) {
        let text = TextBox::text(&editable);
        with_data_mut(control, |data| data.committed_text = text);
    }
}

/// `element` leaves the live tree. WinUI raises its LostFocus one dispatcher pass later
/// (Control.cpp:372-396, eventmgr.cpp:1083-1107), which commits the text (:2381-2395). The port
/// drops that event, so an edited text is committed now, before the bindings of the ComboBox let
/// go of their sources.
pub(crate) fn on_element_leaving(element: &Strong<DependencyObject>) {
    if !is_combo_box(element) || !is_editable(element) {
        return;
    }
    let Some(editable) = editable_text(element) else { return };
    let text = TextBox::text(&editable);
    if with_data(element, |data| data.committed_text != text) == Some(true) {
        commit_revert_editable_search(element, false);
    }
}

fn select_index_from_text(control: &DependencyObject, index: i32) {
    let _ = selector::set_selected_index(control, index);
    with_data_mut(control, |data| data.custom_value = None);
}

/// The item that the text of the text box stands for, -1 when there is none. WinUI uses the last
/// search and searches only when there is none. This also looks at the text, because an edit
/// without a character event (Delete, Cut, Paste, IME) has not been searched: an exact match, so
/// that a deleted completion does not come back.
fn editable_search_result(control: &Strong<DependencyObject>, editable: &DependencyObject) -> i32 {
    let text = TextBox::text(editable);
    let (result, searched) = with_data(control, |data| {
        (data.search_result_index, eq_ignore_case(&data.search_string, &text))
    })
    .unwrap_or((None, false));
    if let Some(index) = result
        && searched
    {
        return index;
    }
    // The unchanged text of the selected item. WinUI finds no search result here and raises
    // `TextSubmitted` again.
    let selected = selector::selected_index(control);
    if selected > -1 && eq_ignore_case(&item_text(control, &selector::selected_item(control)), &text) {
        return selected;
    }
    let key = if result.is_some() { VK_BACK as u8 as char } else { ' ' };
    search_editable_text(control, editable, key);
    with_data(control, |data| data.search_result_index).flatten().unwrap_or(-1)
}

/// The part of `CommitRevertEditableSearch` for a text outside the items (:2483-2562).
fn commit_custom_text(control: &Strong<DependencyObject>, editable: &Strong<DependencyObject>) {
    let text = TextBox::text(editable);
    if text.trim_start_matches(' ').is_empty() {
        return;
    }
    let value = Value::Str(text.as_str().into());
    let current = with_data(control, |data| data.custom_value.clone()).flatten();
    if current.is_some_and(|current| eq_ignore_case(&display_text(&current), &text)) {
        // Still the custom value, unless another item was selected in between.
        if selector::selected_index(control) != -1 {
            let _ = selector::set_selected_item(control, value);
        }
        return;
    }
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(control.clone()));
    args.set_payload(ComboBoxTextSubmittedEventArgs { text, handled: false });
    raise_routed_event(control, EventIndex(EVENT_COMBOBOX_TEXTSUBMITTED), &mut args);
    let handled = args
        .payload::<ComboBoxTextSubmittedEventArgs>()
        .is_some_and(ComboBoxTextSubmittedEventArgs::handled);
    if handled || !is_editable(control) {
        return;
    }
    // The handler may have added the item, or changed the text.
    with_data_mut(control, |data| data.search_string = TextBox::text(editable));
    match search_item_source_index(control, ' ', false, true) {
        Some(index) => select_index_from_text(control, index as i32),
        None => {
            let _ = selector::set_selected_item(control, value);
        }
    }
}

/// `ComboBox::ChangeVisualState` (`ComboBox_Partial.cpp:800-960`).
pub fn change_visual_state(control: &Strong<DependencyObject>, use_transitions: bool) {
    let enabled = matches!(control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true));
    let (pointer_over_main, pointer_over_popup, pointer_over_overlay, pressed) =
        with_data(control, |data| {
            (
                data.pointer_over_main,
                data.pointer_over_popup,
                data.pointer_over_overlay,
                data.pressed,
            )
        })
        .unwrap_or((false, false, false, false));
    let is_pointer_over = pointer_over_main || pointer_over_popup;
    let is_drop_down_open = is_drop_down_open(control);
    let is_selection_active = selector::get_is_selection_active(control);
    let editable = is_editable(control);
    let mut ignore_pressed_visual = false;

    if editable {
        let editable_text_has_focus = editable_text(control).is_some_and(|editable| {
            crate::focus_manager::focused_element_for(control)
                .is_some_and(|focused| focused.ptr_eq(&editable))
        });
        if pointer_over_overlay {
            if pressed {
                ignore_pressed_visual = true;
                VisualStateManager::go_to_state(
                    control,
                    if editable_text_has_focus {
                        "TextBoxFocusedOverlayPressed"
                    } else {
                        "TextBoxOverlayPressed"
                    },
                    use_transitions,
                );
            } else {
                VisualStateManager::go_to_state(
                    control,
                    if editable_text_has_focus {
                        "TextBoxFocusedOverlayPointerOver"
                    } else {
                        "TextBoxOverlayPointerOver"
                    },
                    use_transitions,
                );
            }
        } else {
            VisualStateManager::go_to_state(
                control,
                if editable_text_has_focus {
                    "TextBoxFocused"
                } else {
                    "TextBoxUnfocused"
                },
                use_transitions,
            );
        }
    }

    if !enabled {
        VisualStateManager::go_to_state(control, "Disabled", use_transitions);
    } else if pressed && !ignore_pressed_visual {
        VisualStateManager::go_to_state(control, "Pressed", use_transitions);
    } else if is_pointer_over {
        VisualStateManager::go_to_state(control, "PointerOver", use_transitions);
    } else {
        VisualStateManager::go_to_state(control, "Normal", use_transitions);
    }

    if !is_selection_active || !enabled {
        VisualStateManager::go_to_state(control, "Unfocused", use_transitions);
    } else if is_drop_down_open {
        VisualStateManager::go_to_state(control, "FocusedDropDown", use_transitions);
    } else {
        let focus_visual_state = match focus_state_of(control) {
            FocusState::Unfocused => "Unfocused",
            FocusState::Pointer => "PointerFocused",
            _ if pressed => "FocusedPressed",
            _ => "Focused",
        };
        VisualStateManager::go_to_state(control, focus_visual_state, use_transitions);
    }

    // PresenterStates: the port has no inline mode.
    VisualStateManager::go_to_state(control, "Full", use_transitions);

    // DropDownStates.
    let (closing, placed) =
        with_data(control, |data| (data.closing_drop_down, data.list_placed)).unwrap_or_default();
    if closing {
        VisualStateManager::go_to_state(control, "Closed", use_transitions);
    } else if is_drop_down_open && placed {
        VisualStateManager::go_to_state(control, "Opened", use_transitions);
    }
}

fn combo_box_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(hook) = SELECTOR_VTABLE.on_property_changed {
        hook(object, change);
    }
    let Some(control) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_COMBOBOX_ISDROPDOWNOPEN => {
            let open = matches!(change.new_value, Value::Bool(true));
            on_drop_down_open_changed(&control, open);
        }
        PROP_COMBOBOX_ISEDITABLE => {
            update_editable_mode(&control);
            change_visual_state(&control, true);
        }
        // `UpdateEditableContentPresenterTextBlock` (ComboBox_Partial.cpp:1303-1311, 2418-2440):
        // the closed box shows the text itself.
        PROP_COMBOBOX_TEXT if is_editable(&control) && editable_text(&control).is_some() => {
            let text = ComboBox::text(&control);
            // The text box has a typed text before its binding brings it here, and a text from
            // code after that.
            if editable_text(&control).is_some_and(|editable| TextBox::text(&editable) != text) {
                with_data_mut(&control, |data| data.committed_text = text.clone());
            }
            if let Some(presenter) = with_data(&control, |data| data.content_presenter.clone()).flatten()
                && !text.is_empty()
            {
                let _ = ContentPresenter::set_content(&presenter, Value::Str(text.into()));
            }
        }
        PROP_CONTROL_ISENABLED | PROP_UIELEMENT_VISIBILITY => {
            if control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)) != Value::Bool(true)
                || control.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)) != Value::Enum(0)
            {
                clear_state_flags(&control);
            }
            change_visual_state(&control, true);
        }
        PROP_COMBOBOX_HEADER | PROP_COMBOBOX_HEADERTEMPLATE => update_header_visibility(&control),
        PROP_COMBOBOX_PLACEHOLDERTEXT => update_content_presenter(&control),
        _ => {}
    }
}

/// `ComboBox::ClearStateFlags` (ComboBox_Partial.cpp:1600-1610): a disabled or collapsed control gets
/// no PointerExited.
fn clear_state_flags(control: &Strong<DependencyObject>) {
    if is_drop_down_open(control) {
        let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
    }
    with_data_mut(control, |data| {
        data.pointer_over_main = false;
        data.pointer_over_popup = false;
        data.pointer_over_overlay = false;
        data.pressed = false;
    });
}

/// `ComboBox::OnIsDropDownOpenChanged` (ComboBox.partial.mux.cs:615-743).
fn on_drop_down_open_changed(control: &Strong<DependencyObject>, open: bool) {
    let busy = with_data(control, |data| data.handling_open_change).unwrap_or(false);
    if busy {
        return;
    }
    let mut open = open;
    let mut reopened = false;
    loop {
        with_data_mut(control, |data| data.handling_open_change = true);
        if open {
            on_open(control);
        } else {
            on_close(control);
        }
        with_data_mut(control, |data| data.handling_open_change = false);

        // Notify accessibility clients of the expand/collapse state change (Uno parity).
        if AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED)
            && let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(control)
        {
            combo_box_automation_peer::raise_expand_collapse_automation_event(&peer, open);
        }
        // A handler of `TextSubmitted`, `DropDownOpened` or `DropDownClosed` set the property again.
        if is_drop_down_open(control) == open {
            break;
        }
        // Handlers that open and close the list in turn would never end, so it opens again once.
        if !open && std::mem::replace(&mut reopened, true) {
            with_data_mut(control, |data| data.handling_open_change = true);
            let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
            with_data_mut(control, |data| data.handling_open_change = false);
            break;
        }
        open = !open;
    }
}

/// `ComboBox::OnOpen` (ComboBox.partial.mux.cs:917-1033).
fn on_open(control: &Strong<DependencyObject>) {
    let selected_index = selector::selected_index(control);
    with_data_mut(control, |data| {
        if !data.restore_index_set {
            data.restore_index_set = true;
            data.index_to_restore_on_cancel = selected_index;
        }
        data.closing_due_to_cancel = false;
        data.list_placed = false;
    });

    let width = UIElement::render_size(control).width;
    let max_drop_down_height = match control.get_value(PropertyIndex(PROP_COMBOBOX_MAXDROPDOWNHEIGHT)) {
        Value::F64(height) => height,
        _ => f64::INFINITY,
    };
    if let Some(settings) = template_settings(control) {
        // `DropDownContentMinWidth`: the ComboBox width less the PopupBorder's 1px border on
        // each side (`ComboBoxDropdownBorderThickness` is 1).
        let content_min_width = (width - 2.0).max(0.0);
        let _ = settings.set_value_internal(
            PropertyIndex(PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNCONTENTMINWIDTH),
            Value::F64(content_min_width as f64),
        );
    }
    if let Some(border) = with_data(control, |data| data.popup_border.clone()).flatten() {
        if width > 0.0 {
            let _ = border.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width as f64));
        }
        if max_drop_down_height.is_finite() && max_drop_down_height > 0.0 {
            let _ = border.set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_MAXHEIGHT),
                Value::F64(max_drop_down_height),
            );
        }
    }

    if let Some(popup) = with_data(control, |data| data.popup.clone()).flatten() {
        let _ = popup.set_value(
            PropertyIndex(PROP_POPUP_DESIREDPLACEMENT),
            Value::Enum(DROPDOWN_PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT),
        );
        let _ = popup.set_value(
            PropertyIndex(PROP_POPUP_ISLIGHTDISMISSENABLED),
            Value::Bool(true),
        );
        popup::open_at_once(&popup);
        // `SetupEditableMode` (ComboBox_Partial.cpp:407): the text box stays usable. A popup of this
        // port forgets the element when it closes.
        popup::set_overlay_input_pass_through_element(&popup, is_editable(control).then_some(control));
        // Force the popup content through measure so the items panel attaches and containers
        // realise before focus moves (`UpdateLayout()` in Uno's `OnOpen`).
        if let Some(child) = popup::popup_child(&popup) {
            UIElement::measure(
                &child,
                uno_types::SizeF {
                    width: f32::INFINITY,
                    height: f32::INFINITY,
                },
            );
        }
    }

    // Focus the selected item, or the first item (selecting it when the trigger is Always).
    if is_editable(control) {
        if let Some(editable) = editable_text(control) {
            if !editable_text_has_focus(control) {
                let _ = UIElement::focus(&editable, FocusState::Programmatic);
            }
        } else {
            let _ = UIElement::focus(control, FocusState::Programmatic);
        }
    } else {
        let count = selector::item_values(control).len();
        if count > 0 {
            let target = if selected_index >= 0 && (selected_index as usize) < count {
                selected_index as usize
            } else {
                if selection_changed_trigger_always(control) {
                    let _ = selector::set_selected_index(control, 0);
                } else {
                    override_selected_index_for_visual_states(control, Some(0));
                }
                0
            };
            focus_item(control, target);
        } else {
            let _ = UIElement::focus(control, FocusState::Programmatic);
        }
    }

    change_visual_state(control, false);
    let _ = control.set_value_internal(
        PropertyIndex(PROP_COMBOBOX_ISSELECTIONBOXHIGHLIGHTED),
        Value::Bool(!is_editable(control)),
    );
    raise_combo_box_event(control, EVENT_COMBOBOX_DROPDOWNOPENED);
}

fn selection_changed_trigger_always(control: &DependencyObject) -> bool {
    matches!(
        control.get_value(PropertyIndex(PROP_COMBOBOX_SELECTIONCHANGEDTRIGGER)),
        Value::Enum(SELECTION_CHANGED_TRIGGER_ALWAYS)
    )
}

fn template_settings(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match control.get_value(PropertyIndex(PROP_COMBOBOX_TEMPLATESETTINGS)) {
        Value::Object(settings) => Some(settings),
        _ => None,
    }
}

/// The end of `ComboBox::ArrangePopup` (ComboBox_Partial.cpp:5494-5530), called when the layout has
/// placed the list `popup` of a ComboBox. The first time after the opening the ComboBox goes to
/// Opened, whose animation starts at the box: it reads the settings when it begins, so they come
/// first. WinUI waits for the second call, because its list has not its height in the first one.
pub(crate) fn on_list_placed(popup: &Strong<DependencyObject>) {
    let Some(control) = popup::owner(popup) else {
        return;
    };
    if !is_combo_box(&control) || !is_drop_down_open(&control) {
        return;
    }
    let state = with_data(&control, |data| {
        (data.popup.as_ref().is_some_and(|own| own.ptr_eq(popup)), data.list_placed)
    });
    let (Some((true, placed)), Some(list), Some(settings)) =
        (state, popup::popup_child(popup), template_settings(&control))
    else {
        return;
    };
    // `TransformComboBoxToVisual`: the box is the Background part, without the header.
    let closed = Control::get_template_child(&control, "Background").unwrap_or_else(|| control.clone());
    let closed_size = UIElement::render_size(&closed);
    let (width, closed_height) = (f64::from(closed_size.width), f64::from(closed_size.height));
    let height = f64::from(UIElement::render_size(&list).height);
    let to_list = UIElement::transform_to_visual(&closed, Some(&list));
    let middle = to_list.m12 * width / 2.0 + to_list.m22 * closed_height / 2.0 + to_list.offset_y;
    let offset = middle - height / 2.0;
    if height <= 0.0 || closed_height <= 0.0 || !offset.is_finite() {
        return;
    }
    let opened_height = PropertyIndex(PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOPENEDHEIGHT);
    let has_other_height = settings.get_value(opened_height) != Value::F64(height);
    let direction = if offset > 0.0 { DIRECTION_BOTTOM } else { DIRECTION_TOP };
    for (property, value) in [
        (PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOPENEDHEIGHT, Value::F64(height)),
        (PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNCLOSEDHEIGHT, Value::F64(closed_height)),
        (PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOFFSET, Value::F64(offset)),
        (PROP_COMBOBOXTEMPLATESETTINGS_SELECTEDITEMDIRECTION, Value::Enum(direction)),
    ] {
        let _ = settings.set_value_internal(PropertyIndex(property), value);
    }
    if !placed {
        with_data_mut(&control, |data| data.list_placed = true);
        VisualStateManager::go_to_state(&control, "Opened", true);
    } else if has_other_height {
        // The clip that the animation leaves fits the list of before. In WinUI the list covers the
        // box and the clip has room to spare. Here the list is beside the box, so a list that gets
        // shorter would lose its end. A list that only moves keeps its clip and opens on.
        // The animation clips `PopupBorder`, which a template can have deeper in the popup.
        let border = with_data(&control, |data| data.popup_border.clone()).flatten();
        theme_layer::remove_clip(&border.unwrap_or(list));
    }
}

fn focus_item(control: &Strong<DependencyObject>, index: usize) {
    if let Some(container) = ItemsControl::container_from_index(control, index as u32) {
        let _ = UIElement::focus(&container, FocusState::Keyboard);
    }
}

/// `ComboBox::OnClose` + `FinishClosingDropDown` (ComboBox.partial.mux.cs:1034-1137).
fn on_close(control: &Strong<DependencyObject>) {
    let (cancel, index_to_restore, keep_edit) = with_data_mut(control, |data| {
        data.closing_drop_down = true;
        (
            std::mem::take(&mut data.closing_due_to_cancel),
            data.index_to_restore_on_cancel,
            std::mem::take(&mut data.keep_edit_on_close),
        )
    })
    .unwrap_or((false, -1, false));

    if is_editable(control) && editable_text(control).is_some() {
        if !keep_edit {
            commit_revert_editable_search(control, cancel);
        }
    } else {
        with_data_mut(control, |data| {
            data.restore_index_set = false;
            data.index_to_restore_on_cancel = -1;
        });
        if cancel && index_to_restore != -1 {
            let _ = selector::set_selected_index(control, index_to_restore);
        }
        update_content_presenter(control);
    }
    clear_selected_index_override(control);

    if let Some(popup) = with_data(control, |data| data.popup.clone()).flatten()
        && popup::is_open(&popup)
    {
        popup::set_open(&popup, false);
    }

    with_data_mut(control, |data| {
        data.pointer_over_popup = false;
        data.pointer_over_main = false;
        data.pointer_over_overlay = false;
        data.pressed = false;
        data.should_move_focus_to_text_box = true;
    });
    change_visual_state(control, true);
    change_visual_state(control, false);
    with_data_mut(control, |data| data.closing_drop_down = false);
    let _ = control.set_value_internal(
        PropertyIndex(PROP_COMBOBOX_ISSELECTIONBOXHIGHLIGHTED),
        Value::Bool(false),
    );
    raise_combo_box_event(control, EVENT_COMBOBOX_DROPDOWNCLOSED);
}

/// A `Popup.Closed` raised from outside `ComboBox.IsDropDownOpen` (light dismiss, Escape, a
/// direct `Popup.IsOpen = false`): sync `IsDropDownOpen` back to false, which raises
/// `DropDownClosed` (`When_ComboBox_Popup_Dismissed`).
///
/// A press outside and Escape cancel (`OnElementOutsidePopupPointerPressed`,
/// ComboBox_Partial.cpp:3738-3742). A closed or resized window does not (`OnPopupClosed`, :3748).
/// In WinUI a press in the text box leaves the list open; here it closes the list and the edit
/// goes on. A press on the arrow closes the list as its release does in WinUI: with a commit.
extern "C" fn on_popup_closed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let mut current = sender.parent();
    while let Some(parent) = current {
        if is_combo_box(&parent) {
            if is_drop_down_open(&parent) {
                let dismissed_by = popup::focus_state_after_closing(sender);
                let pressed = is_editable(&parent) && dismissed_by == FocusState::Pointer;
                let overlay = with_data(&parent, |data| data.drop_down_overlay.clone()).flatten();
                let on_arrow = pressed && overlay.is_some_and(|overlay| is_pressed_over(&overlay));
                let on_control = pressed && is_pressed_over(&parent);
                with_data_mut(&parent, |data| {
                    data.arrow_closed_list = on_arrow;
                    data.keep_edit_on_close = on_control && !on_arrow;
                    data.closing_due_to_cancel = !on_control
                        && matches!(dismissed_by, FocusState::Pointer | FocusState::Keyboard);
                });
                let _ = parent.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
            }
            return;
        }
        current = parent.parent();
    }
}

/// Whether a pressed pointer is over `element`. The flags of the pointer events do not tell it while
/// the list closes: the last close reset them, and the mouse may not have moved since.
fn is_pressed_over(element: &Strong<DependencyObject>) -> bool {
    crate::content_root::root_state_for_element(element).is_some_and(|root| {
        root.input_state().borrow().pointers.values().any(|pointer| {
            pointer.pressed
                && pointer.over_chain.iter().filter_map(Weak::upgrade).any(|over| over.ptr_eq(element))
        })
    })
}

/// `ComboBox::OnUnloaded` (ComboBox_Partial.cpp:2145): the popup closed with the tree, silently.
extern "C" fn on_unloaded(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let _ = sender.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
}

fn raise_combo_box_event(control: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(control.clone()));
    raise_routed_event(control, EventIndex(event), &mut args);
}

/// `ComboBox::OverrideSelectedIndexForVisualStates` (ComboBox.partial.mux.cs:3063-3104): show
/// `index` selected and the real selection unselected while keyboard navigation moves through
/// the dropdown.
fn override_selected_index_for_visual_states(control: &DependencyObject, index: Option<usize>) {
    clear_selected_index_override(control);
    let selected_index = selector::selected_index(control);
    let selected = (selected_index >= 0).then_some(selected_index as usize);
    if index == selected {
        return;
    }
    if let Some(index) = index
        && let Some(container) = ItemsControl::container_from_index(control, index as u32)
    {
        selector_item::set_appear_selected(&container, Some(true));
        selector_item::change_visual_state(&container, true);
    }
    if let Some(selected) = selected
        && let Some(container) = ItemsControl::container_from_index(control, selected as u32)
    {
        selector_item::set_appear_selected(&container, Some(false));
        selector_item::change_visual_state(&container, true);
    }
    with_data_mut(control, |data| {
        data.forced_selected = index;
        data.forced_unselected = selected;
    });
}

fn clear_selected_index_override(control: &DependencyObject) {
    let (forced_selected, forced_unselected) = with_data(control, |data| {
        (data.forced_selected, data.forced_unselected)
    })
    .unwrap_or((None, None));
    for index in [forced_selected, forced_unselected].into_iter().flatten() {
        if let Some(container) = ItemsControl::container_from_index(control, index as u32) {
            selector_item::set_appear_selected(&container, None);
            selector_item::change_visual_state(&container, true);
        }
    }
    with_data_mut(control, |data| {
        data.forced_selected = None;
        data.forced_unselected = None;
    });
}

/// `ComboBox::OnItemClicked` (ComboBox.custom.cs:287-291): a click selects and closes the
/// dropdown.
pub(crate) fn on_item_clicked(control: &Strong<DependencyObject>) {
    // A click on the item that is selected already changes no selection, but it replaces the
    // typed text.
    let index = selector::selected_index(control);
    if is_editable(control) && index > -1 {
        update_editable_text_box(control, &selector::selected_item(control), true, true);
        set_search_result_index(control, Some(index));
    }
    let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
}

/// Whether the pointer event's original source is the ComboBox itself or a descendant outside
/// the popup (`ComboBox::IsEventSourceTarget`).
fn is_event_source_target(control: &DependencyObject, args: &RoutedEventArgs) -> bool {
    let Some(source) = args.original_source() else {
        return true;
    };
    let mut current: Option<Strong<DependencyObject>> = Some(source.clone());
    while let Some(element) = current {
        if std::ptr::eq(&*element, control) {
            return true;
        }
        if popup::is_popup(&element) {
            return false;
        }
        current = element.parent();
    }
    false
}

fn has_focus(control: &DependencyObject) -> bool {
    let Some(focused) = crate::focus_manager::focused_element_for(control) else {
        return false;
    };
    let mut current = Some(focused);
    while let Some(element) = current {
        if std::ptr::eq(&*element, control) {
            return true;
        }
        current = element.parent();
    }
    false
}

fn left_button_pressed(args: &RoutedEventArgs) -> bool {
    args.payload::<PointerRoutedEventArgs>()
        .is_some_and(|pointer| pointer.current_point().properties.is_left_button_pressed)
}

extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    if !matches!(control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true)) {
        return;
    }
    with_data_mut(&control, |data| {
        data.pointer_over_main = true;
        data.pressed = false;
    });
    change_visual_state(&control, true);
}

extern "C" fn on_pointer_moved(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    if is_event_source_target(&control, args) {
        let was_over = with_data(&control, |data| data.pointer_over_main).unwrap_or(false);
        if !was_over {
            with_data_mut(&control, |data| data.pointer_over_main = true);
            change_visual_state(&control, true);
        }
    } else if with_data(&control, |data| data.pointer_over_main).unwrap_or(false) {
        with_data_mut(&control, |data| {
            data.pointer_over_main = false;
            data.pressed = false;
        });
        change_visual_state(&control, true);
    }
}

extern "C" fn on_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    with_data_mut(&control, |data| {
        data.pointer_over_main = false;
        data.pressed = false;
        data.arrow_closed_list = false;
    });
    change_visual_state(&control, true);
}

/// `ComboBox::OnDropDownOverlayPointerEntered` (ComboBox_Partial.cpp:3616-3623).
extern "C" fn on_overlay_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    set_pointer_over_overlay(sender, true);
}

/// `ComboBox::OnDropDownOverlayPointerExited` (ComboBox_Partial.cpp:3625-3632).
extern "C" fn on_overlay_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    set_pointer_over_overlay(sender, false);
}

fn set_pointer_over_overlay(overlay: &DependencyObject, over: bool) {
    let Some(control) = editable_owner(overlay) else { return };
    with_data_mut(&control, |data| data.pointer_over_overlay = over);
    change_visual_state(&control, true);
}

extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    if !matches!(control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true)) {
        return;
    }
    if !is_event_source_target(&control, args) || !left_button_pressed(args) {
        return;
    }
    with_data_mut(&control, |data| data.pressed = true);
    change_visual_state(&control, false);
}

extern "C" fn on_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    let arrow_closed_list =
        with_data_mut(&control, |data| std::mem::take(&mut data.arrow_closed_list)).unwrap_or(false);
    if !matches!(control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true)) {
        return;
    }
    if !is_event_source_target(&control, args) {
        return;
    }
    let was_pressed = with_data(&control, |data| data.pressed).unwrap_or(false);
    let still_pressed = left_button_pressed(args);
    let perform = was_pressed && !still_pressed;
    with_data_mut(&control, |data| {
        if perform {
            data.pressed = false;
        }
        data.should_perform_actions = perform;
    });
    if !perform {
        return;
    }
    args.set_handled(true);
    let on_arrow = !arrow_closed_list && is_drop_down_overlay(&control, args);
    perform_pointer_up_action(&control, on_arrow);
}

/// `ComboBox::IsDropDownOverlay` (ComboBox_Partial.cpp:4529-4550).
fn is_drop_down_overlay(control: &DependencyObject, args: &RoutedEventArgs) -> bool {
    let overlay = with_data(control, |data| data.drop_down_overlay.clone()).flatten();
    overlay.is_some_and(|overlay| args.original_source().is_some_and(|source| source.ptr_eq(&overlay)))
}

extern "C" fn on_pointer_capture_lost(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    with_data_mut(&control, |data| {
        data.pressed = false;
        data.pointer_over_main = false;
    });
    change_visual_state(&control, true);
}

extern "C" fn on_pointer_wheel_changed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    if !matches!(control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true)) {
        return;
    }
    if !has_focus(&control) || is_drop_down_open(&control) {
        return;
    }
    let Some(pointer) = args.payload::<PointerRoutedEventArgs>() else { return };
    let delta = pointer.current_point().properties.mouse_wheel_delta;
    if delta == 0 {
        return;
    }
    let count = selector::item_values(&control).len();
    if count == 0 {
        return;
    }
    let current = selector::selected_index(&control);
    let next = if delta < 0 {
        if current + 1 < count as i32 { current + 1 } else { current }
    } else if current > 0 {
        current - 1
    } else {
        current
    };
    if next != current {
        let _ = selector::set_selected_index(&control, next);
    }
    args.set_handled(true);
}

/// `ComboBox::PerformPointerUpAction` (ComboBox.partial.mux.cs:2305-2335).
fn perform_pointer_up_action(control: &Strong<DependencyObject>, is_drop_down_overlay: bool) {
    let perform = with_data_mut(control, |data| std::mem::take(&mut data.should_perform_actions))
        .unwrap_or(false);
    if !perform {
        return;
    }
    let _ = UIElement::focus(control, FocusState::Pointer);
    if !is_editable(control) {
        let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(true));
    } else if is_drop_down_overlay {
        let open = is_drop_down_open(control);
        let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(!open));
    }
}

/// `ComboBox::OnGotFocus` (ComboBox_Partial.cpp:2301-2380).
extern "C" fn on_got_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    focus_changed(&control, has_focus(&control));
    if !is_editable(&control) {
        return;
    }
    let Some(editable) = editable_text(&control) else { return };
    let device = last_input_device(&control);
    if !editable_text_has_focus(&control) {
        // With a gamepad the text box shows only while the list is open.
        let hidden = [PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_HEIGHT]
            .iter()
            .all(|size| editable.get_value(PropertyIndex(*size)) == Value::F64(0.0));
        let move_focus =
            hidden || with_data(&control, |data| data.should_move_focus_to_text_box).unwrap_or(false);
        if device != FocusInputDeviceKind::GameController && move_focus {
            ensure_text_box_enabled(&control, &editable, true);
        }
        return;
    }
    ensure_text_box_enabled(&control, &editable, false);
    if device == FocusInputDeviceKind::Touch {
        let end = TextBox::text(&editable).encode_utf16().count() as i32;
        let _ = TextBox::set_selection_start(&editable, end);
    } else {
        TextBox::select_all(&editable);
        // The text may have changed while the control had no focus.
        process_search(&control, ' ');
    }
}

/// `InputManager::GetLastInputDeviceType` of the root of `control`.
pub(crate) fn last_input_device(control: &DependencyObject) -> FocusInputDeviceKind {
    crate::content_root::root_state_for_element(control)
        .map(|root| root.input_state().borrow().last_input_device)
        .unwrap_or_default()
}

fn editable_text_has_focus(control: &DependencyObject) -> bool {
    editable_text(control).is_some_and(|editable| {
        crate::focus_manager::focused_element_for(control).is_some_and(|focused| focused.ptr_eq(&editable))
    })
}

/// `ComboBox::OnLostFocus` (ComboBox_Partial.cpp:2381-2412): leaving an editable ComboBox commits
/// its text.
extern "C" fn on_lost_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    let has_focus = has_focus(&control);
    focus_changed(&control, has_focus);
    if has_focus || !is_editable(&control) {
        return;
    }
    commit_revert_editable_search(&control, false);
    if let Some(editable) = editable_text(&control) {
        let _ = editable.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(0.0));
        let _ = editable.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(0.0));
        if let Some(presenter) = with_data(&control, |data| data.content_presenter.clone()).flatten() {
            let _ = presenter.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(0));
        }
        with_data_mut(&control, |data| data.should_move_focus_to_text_box = true);
    }
}

/// `ComboBox::EnsureTextBoxIsEnabled` (ComboBox.partial.mux.cs:1199-1216).
fn ensure_text_box_enabled(control: &Strong<DependencyObject>, editable: &Strong<DependencyObject>, move_focus: bool) {
    let _ = editable.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(f64::NAN));
    let _ = editable.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(f64::NAN));
    if let Some(presenter) = with_data(control, |data| data.content_presenter.clone()).flatten() {
        let _ = presenter.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1));
    }
    with_data_mut(control, |data| data.should_move_focus_to_text_box = false);
    if move_focus {
        let _ = UIElement::focus(editable, FocusState::Programmatic);
    }
}

/// `ComboBox::FocusChanged` (ComboBox.partial.mux.cs:1154-1170).
fn focus_changed(control: &Strong<DependencyObject>, has_focus: bool) {
    if !has_focus && is_drop_down_open(control) {
        with_data_mut(control, |data| data.closing_due_to_cancel = true);
        let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
    }
    change_visual_state(control, true);
}

// --- Keyboard -------------------------------------------------------------------------------

extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    key_down(&control, args);
}

/// `ComboBox::OnKeyDownPrivate` (ComboBox_Partial.cpp:2648-2752).
fn key_down(control: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    if !matches!(control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true)) {
        return;
    }
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>() else { return };
    let key = key_args.key();
    let modifiers = key_args.modifiers();
    let handled = if is_drop_down_open(control) {
        popup_key_down(control, key, modifiers)
    } else {
        main_key_down(control, key, modifiers)
    };
    if handled {
        args.set_handled(true);
    }
}

/// The editable ComboBox that `text_box` is a part of.
fn editable_owner(text_box: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = text_box.parent();
    while let Some(parent) = current {
        if is_combo_box(&parent) {
            return Some(parent).filter(|control| is_editable(control));
        }
        current = parent.parent();
    }
    None
}

fn key_of(args: &RoutedEventArgs) -> u32 {
    args.payload::<KeyRoutedEventArgs>().map_or(0, KeyRoutedEventArgs::key)
}

/// `ComboBox::OnTextBoxPreviewKeyDown`: the arrow keys belong to the list, not to the caret.
extern "C" fn on_text_box_preview_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(control) = editable_owner(sender) else { return };
    with_data_mut(&control, |data| data.preview_key_handled = args.handled());
    if !args.handled() && matches!(key_of(args), VK_UP | VK_DOWN) {
        key_down(&control, args);
        args.set_handled(true);
        with_data_mut(&control, |data| data.preview_key_handled = true);
    }
}

/// The keys that the TextBox handles itself: Enter still commits, and Backspace searches the
/// remaining text (WinUI gets a character for it). All other keys bubble to the ComboBox.
extern "C" fn on_text_box_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    // It ran in place of the key (14-07).
    if args.handled() && crate::keyboard::accelerator_ran(args) {
        return;
    }
    let Some(control) = editable_owner(sender) else { return };
    if with_data(&control, |data| data.preview_key_handled).unwrap_or(false) {
        return;
    }
    match key_of(args) {
        VK_ENTER => key_down(&control, args),
        VK_BACK if prop_bool(&control, PROP_COMBOBOX_ISTEXTSEARCHENABLED) => {
            process_search(&control, VK_BACK as u8 as char);
        }
        _ => {}
    }
}

/// The text box handles its characters, so the search listens here.
extern "C" fn on_text_box_character_received(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if let Some(control) = editable_owner(sender) {
        character_received(&control, args);
    }
}

/// `ComboBox::MainKeyDown` (ComboBox.partial.mux.cs:1901-2060).
fn main_key_down(control: &Strong<DependencyObject>, key: u32, modifiers: u32) -> bool {
    let alt = modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_MENU != 0;
    match key {
        VK_ESCAPE => {
            if is_editable(control) {
                commit_revert_editable_search(control, true);
                clear_selected_index_override(control);
                return true;
            }
            false
        }
        VK_ENTER => {
            if is_editable(control) {
                commit_revert_editable_search(control, false);
                return true;
            }
            if !is_in_searching_mode(control) {
                let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(true));
            }
            true
        }
        VK_GAMEPAD_A => {
            if let Some(editable) = editable_text(control).filter(|_| is_editable(control)) {
                ensure_text_box_enabled(control, &editable, true);
            }
            let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(true));
            true
        }
        // Leaves the text box for the ComboBox, so that the pad can move on.
        VK_GAMEPAD_B if is_editable(control) && editable_text_has_focus(control) => {
            let _ = UIElement::focus(control, FocusState::Programmatic);
            true
        }
        VK_TAB => {
            if is_editable(control) {
                commit_revert_editable_search(control, false);
            }
            false
        }
        VK_SPACE => {
            if is_editable(control) {
                false
            } else if is_in_searching_mode(control) {
                process_search(control, ' ');
                true
            } else {
                let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(true));
                true
            }
        }
        VK_DOWN | VK_UP => {
            if is_editable(control) || alt {
                let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(true));
                return true;
            }
            let count = selector::item_values(control).len();
            if count == 0 {
                return false;
            }
            let current = selector::selected_index(control);
            let next = if key == VK_DOWN {
                if current < 0 { 0 } else if (current as usize) + 1 < count { current + 1 } else { current }
            } else if current > 0 {
                current - 1
            } else {
                current
            };
            if next >= 0 && next != current {
                let _ = selector::set_selected_index(control, next);
            }
            true
        }
        // The caret is at that end already.
        VK_HOME | VK_END if editable_text_has_focus(control) => false,
        VK_HOME | VK_END => {
            let count = selector::item_values(control).len();
            if count == 0 {
                return false;
            }
            let next = if key == VK_HOME { 0 } else { count as i32 - 1 };
            let _ = selector::set_selected_index(control, next);
            true
        }
        VK_F4 if !alt => {
            let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(true));
            true
        }
        _ => false,
    }
}

/// `ComboBox::PopupKeyDown` (ComboBox.partial.mux.cs:1640-1900).
fn popup_key_down(control: &Strong<DependencyObject>, key: u32, modifiers: u32) -> bool {
    let alt = modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_MENU != 0;
    let ctrl = modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL != 0;
    let count = selector::item_values(control).len();
    let focused_index = focused_item_index(control);
    let mut new_focused_index: Option<usize> = None;
    let gamepad = last_input_device(control) == FocusInputDeviceKind::GameController;
    // The text box, or the gamepad on an item, moves the search result instead of the focus.
    let moves_search = is_editable(control) && (gamepad || editable_text_has_focus(control));

    match navigation_key(key) {
        VK_ESCAPE => {
            let _ = UIElement::focus(control, FocusState::Programmatic);
            with_data_mut(control, |data| data.closing_due_to_cancel = true);
            let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
            return true;
        }
        VK_TAB => {
            let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
            return false;
        }
        VK_SPACE => {
            if !gamepad && (is_editable(control) || is_in_searching_mode(control)) {
                return false;
            }
            return commit_focused_item(control, focused_index, ctrl);
        }
        VK_ENTER => {
            // Also the text box: closing commits its text.
            return commit_focused_item(control, focused_index, ctrl);
        }
        VK_UP | VK_DOWN => {
            let up = navigation_key(key) == VK_UP;
            if moves_search {
                let current = search_result_index(control)
                    .unwrap_or_else(|| selector::selected_index(control));
                let next = if up { current - 1 } else { current + 1 };
                if gamepad
                    && next == -1
                    && let Some(editable) = editable_text(control)
                {
                    let _ = UIElement::focus(&editable, FocusState::Programmatic);
                    return true;
                }
                if count > 0 {
                    move_search_result(control, (next.max(0) as usize).min(count - 1), gamepad);
                }
                return true;
            }
            if alt {
                let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
                return true;
            }
            let current = focused_index
                .map(|index| index as i32)
                .unwrap_or_else(|| selector::selected_index(control).max(0));
            let next = if up { (current - 1).max(0) } else { current + 1 };
            if count > 0 && next < count as i32 {
                new_focused_index = Some(next as usize);
            }
        }
        // The caret is at that end already.
        VK_HOME | VK_END if editable_text_has_focus(control) => return false,
        VK_HOME | VK_END | VK_PAGE_UP | VK_PAGE_DOWN => {
            if count == 0 {
                return true;
            }
            let current = focused_index
                .map(|index| index as i32)
                .unwrap_or_else(|| selector::selected_index(control).max(0));
            let next = match key {
                VK_HOME => 0,
                VK_END => count as i32 - 1,
                _ => selector::page_target(control, current, count as i32, key == VK_PAGE_DOWN).unwrap_or(current),
            };
            new_focused_index = Some(next as usize);
        }
        VK_LEFT | VK_RIGHT => return true,
        VK_F4 => {
            if !alt && !ctrl {
                let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
                return true;
            }
            return false;
        }
        _ => return false,
    }

    if let Some(index) = new_focused_index {
        if moves_search {
            move_search_result(control, index, gamepad);
        } else {
            focus_item(control, index);
            show_or_select(control, index);
        }
        return true;
    }
    false
}

/// Moves the search result of an editable ComboBox to `index` and shows its text
/// (ComboBox_Partial.cpp:2919-2967).
fn move_search_result(control: &Strong<DependencyObject>, index: usize, gamepad: bool) {
    set_search_result_index(control, Some(index as i32));
    if let Some(item) = selector::item_values(control).get(index) {
        update_editable_text_box(control, item, true, true);
    }
    if gamepad {
        focus_item(control, index);
    }
    show_or_select(control, index);
}

/// Selects `index` with the trigger `Always`, else only shows it selected.
fn show_or_select(control: &Strong<DependencyObject>, index: usize) {
    if selection_changed_trigger_always(control) {
        let _ = selector::set_selected_index(control, index as i32);
    } else {
        override_selected_index_for_visual_states(control, Some(index));
    }
}

/// `KeyRoutedEventArgs.Key` of a gamepad key, which WinUI maps to a keyboard key.
fn navigation_key(key: u32) -> u32 {
    match key {
        VK_GAMEPAD_A => VK_SPACE,
        VK_GAMEPAD_B => VK_ESCAPE,
        VK_GAMEPAD_DPAD_UP | VK_GAMEPAD_LEFT_THUMBSTICK_UP => VK_UP,
        VK_GAMEPAD_DPAD_DOWN | VK_GAMEPAD_LEFT_THUMBSTICK_DOWN => VK_DOWN,
        _ => key,
    }
}

fn focused_item_index(control: &DependencyObject) -> Option<usize> {
    let focused = crate::focus_manager::focused_element_for(control)?;
    if !is_assignable_from(TypeIndex(TYPE_COMBOBOXITEM), focused.type_index()) {
        return None;
    }
    let index = ItemsControl::index_from_container(control, &focused);
    (index >= 0).then_some(index as usize)
}

fn commit_focused_item(control: &Strong<DependencyObject>, focused_index: Option<usize>, ctrl: bool) -> bool {
    let Some(index) = focused_index else {
        let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
        return true;
    };
    if ctrl && selector::selected_index(control) == index as i32 {
        let _ = selector::set_selected_index(control, -1);
    } else {
        let _ = selector::set_selected_index(control, index as i32);
    }
    let _ = control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
    true
}

// --- Type-ahead -----------------------------------------------------------------------------

extern "C" fn on_character_received(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else { return };
    // `on_text_box_character_received` did it.
    if !(is_editable(&control) && editable_text_has_focus(&control)) {
        character_received(&control, args);
    }
}

fn character_received(control: &Strong<DependencyObject>, args: &RoutedEventArgs) {
    if !prop_bool(control, PROP_COMBOBOX_ISTEXTSEARCHENABLED) {
        return;
    }
    let Some(char_args) = args.payload::<CharacterReceivedRoutedEventArgs>() else { return };
    let Some(character) = char::from_u32(char_args.character() as u32) else { return };
    if should_ignore_key_code(character) {
        return;
    }
    process_search(control, character);
}

fn should_ignore_key_code(character: char) -> bool {
    (character as u32) < 0x20 || character == '\u{7f}'
}

fn now_ns() -> u64 {
    uno_dispatch::DispatcherQueue::get_for_current_thread()
        .and_then(|queue| queue.now_ns())
        .unwrap_or(0)
}

fn has_search_string_timed_out(control: &DependencyObject) -> bool {
    let last = with_data(control, |data| data.last_search_ns).unwrap_or(0);
    now_ns().saturating_sub(last) > SEARCH_TIMEOUT_NS
}

fn is_in_searching_mode(control: &DependencyObject) -> bool {
    if has_search_string_timed_out(control) {
        with_data_mut(control, |data| data.in_searching_mode = false);
    }
    prop_bool(control, PROP_COMBOBOX_ISTEXTSEARCHENABLED)
        && with_data(control, |data| data.in_searching_mode).unwrap_or(false)
}

fn append_char_to_search_string(control: &DependencyObject, ch: char) -> bool {
    let created_new = has_search_string_timed_out(control);
    if created_new {
        with_data_mut(control, |data| data.search_string.clear());
    }
    with_data_mut(control, |data| {
        data.last_search_ns = now_ns();
        if data.search_string.chars().count() <= 256 {
            data.search_string.push(ch);
        }
        data.in_searching_mode = true;
    });
    created_new
}

/// `ComboBox::ProcessSearch` (ComboBox.partial.mux.cs:2600-2670).
fn process_search(control: &Strong<DependencyObject>, key_code: char) {
    if is_editable(control) {
        let Some(editable) = editable_text(control) else { return };
        let text = TextBox::text(&editable);
        if with_data(control, |data| eq_ignore_case(&data.search_string, &text)).unwrap_or(false) {
            return;
        }
        search_editable_text(control, &editable, key_code);
    } else {
        let found = search_item_source_index(control, key_code, true, false);
        if let Some(index) = found {
            let _ = selector::set_selected_index(control, index as i32);
            if is_drop_down_open(control) {
                focus_item(control, index);
                override_selected_index_for_visual_states(control, Some(index));
            }
        }
    }
}

/// The editable part of `ProcessSearch`: finds the text in the items and completes it. After a
/// Backspace only a whole match counts, or the completion would undo the key.
fn search_editable_text(control: &Strong<DependencyObject>, editable: &DependencyObject, key_code: char) {
    let text = TextBox::text(editable);
    let exact = key_code as u32 == VK_BACK;
    with_data_mut(control, |data| data.search_string = text.clone());
    let found = if text.is_empty() {
        None
    } else {
        search_item_source_index(control, key_code, false, exact)
    };
    if let Some(index) = found
        && !exact
        && let Some(item) = selector::item_values(control).get(index)
    {
        update_editable_text_box(control, item, true, false);
    }
    let index = found.map_or(-1, |index| index as i32);
    set_search_result_index(control, Some(index));
    if selection_changed_trigger_always(control) && index > -1 {
        let _ = selector::set_selected_index(control, index);
    }
    if is_drop_down_open(control) {
        override_selected_index_for_visual_states(control, found);
    }
}

/// `ComboBox::SearchItemSourceIndex` (ComboBox.partial.mux.cs:2672-2800).
fn search_item_source_index(
    control: &DependencyObject,
    key_code: char,
    start_from_current: bool,
    exact_match: bool,
) -> Option<usize> {
    let items = selector::item_values(control);
    let item_count = items.len();
    if item_count == 0 {
        return None;
    }
    let new_string_created = if is_editable(control) {
        false
    } else {
        append_char_to_search_string(control, key_code)
    };
    let search_string =
        with_data(control, |data| data.search_string.to_lowercase()).unwrap_or_default();
    let mut search_index = if start_from_current {
        let current = selector::selected_index(control);
        if new_string_created {
            if current >= 0 && (current as usize) < item_count - 1 {
                current as usize + 1
            } else {
                0
            }
        } else if current >= 0 {
            current as usize
        } else {
            0
        }
    } else {
        0
    };

    for _ in 0..item_count {
        let text = item_text(control, &items[search_index]);
        let trimmed = text.trim_start_matches(' ');
        let matches = if exact_match {
            eq_ignore_case(trimmed, &search_string)
        } else {
            trimmed.to_lowercase().starts_with(&search_string)
        };
        if matches {
            return Some(search_index);
        }
        search_index += 1;
        if search_index == item_count {
            search_index = 0;
        }
    }
    None
}

fn set_search_result_index(control: &DependencyObject, index: Option<i32>) {
    with_data_mut(control, |data| data.search_result_index = index);
    refresh_item_visual_states(control);
}

fn refresh_item_visual_states(control: &DependencyObject) {
    let count = selector::item_values(control).len() as u32;
    for index in 0..count {
        if let Some(container) = ItemsControl::container_from_index(control, index) {
            selector_item::change_visual_state(&container, false);
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ComboBox`; instances are
/// `Strong<DependencyObject>`.
pub struct ComboBox;

impl ComboBox {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COMBO_BOX_VTABLE
    }

    /// Creates an empty `ComboBox`.
    pub fn create() -> Strong<DependencyObject> {
        create_combo_box(TypeIndex(TYPE_COMBOBOX))
    }

    /// `ComboBox.IsDropDownOpen`.
    pub fn is_drop_down_open(control: &DependencyObject) -> bool {
        is_drop_down_open(control)
    }

    /// Sets `ComboBox.IsDropDownOpen`.
    pub fn set_is_drop_down_open(control: &DependencyObject, open: bool) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(open))
    }

    /// `ComboBox.IsEditable`.
    pub fn is_editable(control: &DependencyObject) -> bool {
        is_editable(control)
    }

    /// Sets `ComboBox.IsEditable`.
    pub fn set_is_editable(control: &DependencyObject, editable: bool) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_COMBOBOX_ISEDITABLE), Value::Bool(editable))
    }

    /// `ComboBox.PlaceholderText`.
    pub fn placeholder_text(control: &DependencyObject) -> String {
        match control.get_value(PropertyIndex(PROP_COMBOBOX_PLACEHOLDERTEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `ComboBox.PlaceholderText`.
    pub fn set_placeholder_text(control: &DependencyObject, text: &str) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_COMBOBOX_PLACEHOLDERTEXT),
            Value::Str(text.into()),
        )
    }

    /// `ComboBox.MaxDropDownHeight`.
    pub fn max_drop_down_height(control: &DependencyObject) -> f64 {
        match control.get_value(PropertyIndex(PROP_COMBOBOX_MAXDROPDOWNHEIGHT)) {
            Value::F64(height) => height,
            _ => f64::INFINITY,
        }
    }

    /// Sets `ComboBox.MaxDropDownHeight`.
    pub fn set_max_drop_down_height(control: &DependencyObject, height: f64) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_COMBOBOX_MAXDROPDOWNHEIGHT), Value::F64(height))
    }

    /// `ComboBox.IsTextSearchEnabled`.
    pub fn is_text_search_enabled(control: &DependencyObject) -> bool {
        prop_bool(control, PROP_COMBOBOX_ISTEXTSEARCHENABLED)
    }

    /// Sets `ComboBox.IsTextSearchEnabled`.
    pub fn set_is_text_search_enabled(control: &DependencyObject, enabled: bool) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_COMBOBOX_ISTEXTSEARCHENABLED), Value::Bool(enabled))
    }

    /// `ComboBox.SelectionBoxItem`.
    pub fn selection_box_item(control: &DependencyObject) -> Value {
        control.get_value(PropertyIndex(PROP_COMBOBOX_SELECTIONBOXITEM))
    }

    /// `ComboBox.Text`.
    pub fn text(control: &DependencyObject) -> String {
        match control.get_value(PropertyIndex(PROP_COMBOBOX_TEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `ComboBox.Text`.
    pub fn set_text(control: &DependencyObject, text: &str) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_COMBOBOX_TEXT), Value::Str(text.into()))
    }

    /// `ComboBox.Header`.
    pub fn set_header(control: &DependencyObject, header: Value) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_COMBOBOX_HEADER), header)
    }

    /// `ComboBox.TemplateSettings`.
    pub fn template_settings(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
        template_settings(control)
    }

    /// The `ComboBox`'s visual-state update (`ChangeVisualState`).
    pub fn change_visual_state(control: &Strong<DependencyObject>, use_transitions: bool) {
        change_visual_state(control, use_transitions);
    }
}
