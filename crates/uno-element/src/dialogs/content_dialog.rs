//! `Microsoft.UI.Xaml.Controls.ContentDialog`: the in-window modal dialog with its three
//! command buttons, cancelable closing, deferrals, keyboard handling, focus trap and smoke
//! layer (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContentDialog_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContentDialogMetadata.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentDialog/ContentDialog.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentDialog/ContentDialog.Visuals.cs
//! Implements: Microsoft.UI.Xaml.Controls.ContentDialog
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentDialog.cs
//!
//! **Show.** `ShowAsyncWithPlacementImpl` (:658-833): a dialog outside the live tree is hosted
//! whole in a popup (`EntireControlInPopup`); a live dialog transplants its `LayoutRoot` part
//! into a popup that replaces the `Container` part's child (`TransplantedRootInPopup`), or shows
//! in place (`InPlace`). One popup dialog per XamlRoot, one in-place dialog per parent
//! (`ContentDialogMetadata`). `HostDialogWithinPopup`/`PreparePopup`/`PrepareSmokeLayer`
//! (:922-1054) build an `IsContentDialog` popup (`AutomationProperties.IsDialog`) and a second
//! popup holding the smoke layer (the `SmokeLayerBackground` template part when present, else a
//! window-sized `Rectangle`); `DeferredOpenPopup` (:1118-1142) opens both on the next dispatcher
//! tick. Every popup is in-window (D-10): `ContentDialogPlacement.UnconstrainedPopup` shows like
//! `Popup` (tracking/deviations/05-19-popups-in-window-only.md).
//!
//! **Buttons and closing.** `AttachButtonEvents`/`OnCommandButtonClicked` (:835-886, :1497-1560)
//! raise `PrimaryButtonClick`/`SecondaryButtonClick`/`CloseButtonClick` with a cancelable,
//! deferrable `ContentDialogButtonClickEventArgs`, then execute the command and `HideInternal`
//! with the mapped `ContentDialogResult`. `HideInternal`/`HideAfterDeferralWorker`
//! (:505-650) raise the cancelable, deferrable `Closing`, restore focus to the element focused
//! before the dialog showed and close the popups; `OnFinishedClosing` (:1431-1495) raises
//! `Closed` and completes the `ShowAsync` operation.
//!
//! **Keyboard and focus.** `ProcessLayoutRootKey` (:1753-1802): Escape runs `ExecuteCloseAction`
//! (:2084-2114, the enabled close button's click, else `Hide`), Enter clicks the enabled default
//! button. `OnLayoutRootProcessKeyboardAccelerators` (:1660-1706) invokes accelerators inside
//! the dialog and marks every other key handled (`HandledShouldNotImpedeTextInput`), so
//! background accelerators never fire while the dialog is modal. `SetInitialFocusElement`
//! (:2005-2082) focuses the first focusable content element, else the default button, else the
//! first focusable command button. Tab cycles inside the popup through the focus manager's
//! popup-subtree cycling; the smoke layer takes pointer input meant for the background.
//!
//! **States.** `ChangeVisualState` (:352-492): `ButtonsVisibilityStates`, `DefaultButtonStates`,
//! `DialogShowingStates`, `DialogSizingStates`, `DialogBorderStates`.
//!
//! Differences from WinUI (the port plays no open/close transitions):
//! - `OnPopupChildUnloaded` (:1387-1419) waits for the popup child's `Unloaded`, which WinUI
//!   raises after the close transition; the port reacts to the popup's synchronous `Closed`.
//! - In-place dialogs finish opening/closing right after `GoToState` instead of on the
//!   `DialogShowingStates.CurrentStateChanged` event.
//! - `SizeAndPositionContentInPopup` (:1197-1312) offsets an RTL parentless popup by the window
//!   width because WinUI mirrors its child around the offset; the port's popup root does not
//!   mirror a popup without a parent, so the offset stays 0 for `EntireControlInPopup`.
//! - `SetButtonPropertiesFromCommand` (:2143-2210) binds `XamlUICommand` label/accelerator/
//!   access-key/description properties; `XamlUICommand` is not in this port yet (`button.rs`).
//! - Back-button integration, element sounds, elevation shadows and the input-pane adjustment
//!   are platform services the port has no host seam for.
//! - WinUI has no `ContentDialogAutomationPeer` (no such file at the pin): the dialog is exposed
//!   through its popup's `PopupAutomationPeer` (Window control type and pattern, `IsDialog`)
//!   and its buttons' `ButtonAutomationPeer`s (tracking/deviations/08-12-content-dialog.md).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_CONTENTDIALOG_CLOSEBUTTONCLICK, EVENT_CONTENTDIALOG_CLOSED,
    EVENT_CONTENTDIALOG_CLOSING, EVENT_CONTENTDIALOG_OPENED,
    EVENT_CONTENTDIALOG_PRIMARYBUTTONCLICK, EVENT_CONTENTDIALOG_SECONDARYBUTTONCLICK,
    EVENT_FRAMEWORKELEMENT_LOADED, EVENT_FRAMEWORKELEMENT_SIZECHANGED, EVENT_POPUP_CLOSED,
    EVENT_POPUP_OPENED, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP,
    EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS, PROP_CONTENTCONTROL_CONTENT,
    PROP_CONTENTDIALOG_CLOSEBUTTONCOMMAND, PROP_CONTENTDIALOG_CLOSEBUTTONCOMMANDPARAMETER,
    PROP_CONTENTDIALOG_CLOSEBUTTONSTYLE, PROP_CONTENTDIALOG_CLOSEBUTTONTEXT,
    PROP_CONTENTDIALOG_DEFAULTBUTTON, PROP_CONTENTDIALOG_FULLSIZEDESIRED,
    PROP_CONTENTDIALOG_ISPRIMARYBUTTONENABLED, PROP_CONTENTDIALOG_ISSECONDARYBUTTONENABLED,
    PROP_CONTENTDIALOG_PRIMARYBUTTONCOMMAND, PROP_CONTENTDIALOG_PRIMARYBUTTONCOMMANDPARAMETER,
    PROP_CONTENTDIALOG_PRIMARYBUTTONSTYLE, PROP_CONTENTDIALOG_PRIMARYBUTTONTEXT,
    PROP_CONTENTDIALOG_SECONDARYBUTTONCOMMAND, PROP_CONTENTDIALOG_SECONDARYBUTTONCOMMANDPARAMETER,
    PROP_CONTENTDIALOG_SECONDARYBUTTONSTYLE, PROP_CONTENTDIALOG_SECONDARYBUTTONTEXT,
    PROP_CONTENTDIALOG_TITLE, PROP_CONTENTDIALOG_TITLETEMPLATE,
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_RESOURCES, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_SHAPE_FILL, PROP_UIELEMENT_ISHITTESTVISIBLE, PROP_UIELEMENT_VISIBILITY,
    TYPE_CONTENTDIALOG,
};
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::events::{
    self, EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value};
use uno_styling::{ResourceDictionary, ResourceKey};
use uno_types::{RectF, SizeF};

use crate::automation::automation_properties;
use crate::border::Border;
use crate::button::{ButtonBase, ICommand};
use crate::content_control::CONTENT_CONTROL_VTABLE;
use crate::content_root::{ContentRootState, most_recent_root_state, root_state_for_element};
use crate::control::{Control, ControlData, create_control_with};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::focus_events::FocusState;
use crate::focus_manager::focused_element_for;
use crate::focus_properties;
use crate::keyboard::KeyRoutedEventArgs;
use crate::keyboard_accelerator::ProcessKeyboardAcceleratorEventArgs;
use crate::keyboard_accelerator_utility::try_invoke_keyboard_accelerator;
use crate::live_tree;
use crate::panel::Panel;
use crate::popup::{self, Popup};
use crate::shapes::rectangle::Rectangle;
use crate::ui_element::{UIElement, is_self_or_ancestor};
use crate::ui_element_collection::UIElementCollection;
use crate::visual_state_manager::VisualStateManager;

/// `Windows.System.VirtualKey` values the dialog handles.
const VK_ENTER: u32 = 13;
const VK_ESCAPE: u32 = 27;
const VK_GAMEPAD_B: u32 = 196;

/// The theme brush `CreateSmokeLayerBrush` looks up in the dialog's own resources (:1100).
const SMOKE_LAYER_BRUSH_KEY: &str = "SystemControlPageBackgroundMediumAltMediumBrush";

pub(crate) static CONTENT_DIALOG_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTDIALOG),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_content_dialog),
    on_property_changed: Some(content_dialog_property_changed),
    arrange_override: Some(content_dialog_arrange),
    drain_class_data: Some(content_dialog_drain_class_data),
    on_apply_template: Some(content_dialog_on_apply_template),
    ..ClassVTable::EMPTY
};

// ---------------------------------------------------------------------------------------------
// Enums

/// `ContentDialogButton` (API-model values).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentDialogButton {
    #[default]
    None = 0,
    Primary = 1,
    Secondary = 2,
    Close = 3,
}

impl ContentDialogButton {
    fn from_i64(value: i64) -> Self {
        match value {
            1 => Self::Primary,
            2 => Self::Secondary,
            3 => Self::Close,
            _ => Self::None,
        }
    }
}

/// `ContentDialogResult` (API-model values).
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentDialogResult {
    #[default]
    None = 0,
    Primary = 1,
    Secondary = 2,
}

/// `ContentDialogPlacement` (API-model values).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentDialogPlacement {
    #[default]
    Popup = 0,
    InPlace = 1,
    UnconstrainedPopup = 2,
}

/// `ContentDialog::PlacementMode` (ContentDialog_Partial.h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PlacementMode {
    #[default]
    Undetermined,
    EntireControlInPopup,
    TransplantedRootInPopup,
    InPlace,
}

/// Why `ShowAsync` failed (the HRESULTs `ShowAsyncWithPlacementImpl` originates).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentDialogError {
    /// `ERROR_POPUP_XAMLROOT_NOT_SET`: no content root to show on.
    XamlRootNotSet,
    /// `ERROR_CONTENTDIALOG_MULTIPLE_OPEN`: a dialog is already open there.
    MultipleOpen,
    /// The applied template lacks the `Container`/`LayoutRoot` parts a live dialog needs
    /// (`IFCCHECK_RETURN`, :711).
    InvalidTemplate,
}

// ---------------------------------------------------------------------------------------------
// Deferrals (`DeferralManager<T>`: Prepare, GetDeferral, ContinueWith, Disconnect)

enum Continuation {
    Closing {
        dialog: Weak<DependencyObject>,
        result: ContentDialogResult,
    },
    ButtonClick {
        dialog: Weak<DependencyObject>,
        command: Option<Strong<DependencyObject>>,
        parameter: Value,
        result: ContentDialogResult,
    },
}

/// One deferral generation: outstanding deferrals, the `Cancel` flag the args share with their
/// handlers, and the continuation that runs once the raise finished and every deferral
/// completed.
#[derive(Default)]
struct DeferralState {
    pending: Cell<u32>,
    raised: Cell<bool>,
    disconnected: Cell<bool>,
    cancel: Cell<bool>,
    continuation: RefCell<Option<Continuation>>,
}

impl DeferralState {
    /// `ContinueWith`: run now when nothing is outstanding, else when the last deferral
    /// completes.
    fn continue_with(self: &Rc<Self>, continuation: Continuation) {
        *self.continuation.borrow_mut() = Some(continuation);
        self.raised.set(true);
        self.try_run();
    }

    fn try_run(&self) {
        if !self.raised.get() || self.pending.get() > 0 || self.disconnected.get() {
            return;
        }
        // Taken before running: no borrow is held across app code (ADR 0003).
        let continuation = self.continuation.borrow_mut().take();
        let cancel = self.cancel.get();
        if let Some(continuation) = continuation {
            run_continuation(continuation, cancel);
        }
    }

    fn in_use(&self) -> bool {
        !self.disconnected.get() && (!self.raised.get() || self.continuation.borrow().is_some())
    }

    fn disconnect(&self) {
        self.disconnected.set(true);
        self.continuation.borrow_mut().take();
    }

    fn deferral(self: &Rc<Self>) -> Deferral {
        self.pending.set(self.pending.get() + 1);
        Deferral {
            state: Rc::clone(self),
            completed: Rc::new(Cell::new(false)),
        }
    }
}

/// Shared deferral body for `ContentDialogClosingDeferral` / `ContentDialogButtonClickDeferral`.
#[derive(Clone)]
struct Deferral {
    state: Rc<DeferralState>,
    completed: Rc<Cell<bool>>,
}

impl Deferral {
    fn complete(&self) {
        if self.completed.replace(true) {
            return;
        }
        self.state
            .pending
            .set(self.state.pending.get().saturating_sub(1));
        self.state.try_run();
    }
}

/// `ContentDialogClosingDeferral`.
#[derive(Clone)]
pub struct ContentDialogClosingDeferral(Deferral);

impl ContentDialogClosingDeferral {
    /// `Complete()`: the dialog continues closing (or stays open when `Cancel` was set) once
    /// every deferral completed. A second call does nothing.
    pub fn complete(&self) {
        self.0.complete();
    }
}

/// `ContentDialogButtonClickDeferral`.
#[derive(Clone)]
pub struct ContentDialogButtonClickDeferral(Deferral);

impl ContentDialogButtonClickDeferral {
    /// `Complete()`.
    pub fn complete(&self) {
        self.0.complete();
    }
}

// ---------------------------------------------------------------------------------------------
// Event args

/// `ContentDialogOpenedEventArgs`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ContentDialogOpenedEventArgs;

/// `ContentDialogClosedEventArgs`.
#[derive(Clone, Copy, Debug)]
pub struct ContentDialogClosedEventArgs {
    result: ContentDialogResult,
}

impl ContentDialogClosedEventArgs {
    /// `Result`.
    pub fn result(&self) -> ContentDialogResult {
        self.result
    }
}

/// `ContentDialogClosingEventArgs`: `Cancel` is shared with the dialog, so a handler that
/// takes a deferral may set it before completing.
#[derive(Clone)]
pub struct ContentDialogClosingEventArgs {
    result: ContentDialogResult,
    state: Rc<DeferralState>,
}

impl ContentDialogClosingEventArgs {
    /// `Result`.
    pub fn result(&self) -> ContentDialogResult {
        self.result
    }

    /// `Cancel`.
    pub fn cancel(&self) -> bool {
        self.state.cancel.get()
    }

    /// Sets `Cancel`; true keeps the dialog open.
    pub fn set_cancel(&self, cancel: bool) {
        self.state.cancel.set(cancel);
    }

    /// `GetDeferral()`.
    pub fn get_deferral(&self) -> ContentDialogClosingDeferral {
        ContentDialogClosingDeferral(self.state.deferral())
    }
}

/// `ContentDialogButtonClickEventArgs`.
#[derive(Clone)]
pub struct ContentDialogButtonClickEventArgs {
    state: Rc<DeferralState>,
}

impl ContentDialogButtonClickEventArgs {
    /// `Cancel`.
    pub fn cancel(&self) -> bool {
        self.state.cancel.get()
    }

    /// Sets `Cancel`; true keeps the dialog open and skips the command.
    pub fn set_cancel(&self, cancel: bool) {
        self.state.cancel.set(cancel);
    }

    /// `GetDeferral()`.
    pub fn get_deferral(&self) -> ContentDialogButtonClickDeferral {
        ContentDialogButtonClickDeferral(self.state.deferral())
    }
}

// ---------------------------------------------------------------------------------------------
// ShowAsync operation (`ContentDialogShowAsyncOperation`)

/// `Windows.Foundation.AsyncStatus` values the operation reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncStatus {
    Started,
    Completed,
    Canceled,
}

/// Completion callback: `fn(ctx, result)` (function pointer + context, no stored closure).
pub type ShowAsyncCompletedFn = extern "C" fn(ctx: *mut c_void, result: ContentDialogResult);

struct OperationState {
    dialog: Weak<DependencyObject>,
    status: Cell<AsyncStatus>,
    result: Cell<ContentDialogResult>,
    completed: Cell<Option<(ShowAsyncCompletedFn, *mut c_void)>>,
    fired: Cell<bool>,
}

/// The `IAsyncOperation<ContentDialogResult>` `ShowAsync` returns.
#[derive(Clone)]
pub struct ContentDialogShowAsyncOperation(Rc<OperationState>);

impl ContentDialogShowAsyncOperation {
    /// `Status`.
    pub fn status(&self) -> AsyncStatus {
        self.0.status.get()
    }

    /// `GetResults()`: the result once completed (`None` while the dialog is showing).
    pub fn get_results(&self) -> Option<ContentDialogResult> {
        (self.0.fired.get()).then(|| self.0.result.get())
    }

    /// `Completed`: called once with the result; called immediately when already complete.
    pub fn set_completed(&self, handler: ShowAsyncCompletedFn, ctx: *mut c_void) {
        if self.0.fired.get() {
            self.call_completed(handler, ctx);
        } else {
            self.0.completed.set(Some((handler, ctx)));
        }
    }

    fn call_completed(&self, handler: ShowAsyncCompletedFn, ctx: *mut c_void) {
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of ContentDialog.ShowAsync.Completed keep calling each other."),
            handler as usize,
            ctx.addr(),
            None,
            Listener::App,
        ) {
            handler(ctx, self.0.result.get());
        }
    }

    /// `Cancel()`: the operation is canceled and the dialog hides without raising `Closing`
    /// (`ShouldFireClosing`, :1708-1735).
    pub fn cancel(&self) {
        if self.0.status.get() != AsyncStatus::Started {
            return;
        }
        self.0.status.set(AsyncStatus::Canceled);
        if let Some(dialog) = self.0.dialog.upgrade() {
            ContentDialog::hide(&dialog);
        }
    }

    fn fire_completion(&self) {
        if self.0.fired.replace(true) {
            return;
        }
        if self.0.status.get() == AsyncStatus::Started {
            self.0.status.set(AsyncStatus::Completed);
        }
        if let Some((handler, ctx)) = self.0.completed.take() {
            self.call_completed(handler, ctx);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// State

/// Template parts (`GetTemplateParts`, Uno ContentDialog.cs; WinUI `m_tp*Part`).
#[derive(Default)]
struct Parts {
    background_element: Option<Strong<DependencyObject>>,
    close_button: Option<Strong<DependencyObject>>,
    command_space: Option<Strong<DependencyObject>>,
    container: Option<Strong<DependencyObject>>,
    content: Option<Strong<DependencyObject>>,
    layout_root: Option<Strong<DependencyObject>>,
    primary_button: Option<Strong<DependencyObject>>,
    secondary_button: Option<Strong<DependencyObject>>,
    title: Option<Strong<DependencyObject>>,
}

#[derive(Default)]
struct ContentDialogData {
    /// Registry key: the context of every handler this dialog attaches.
    key: usize,
    parts: Parts,
    placement_mode: PlacementMode,
    is_template_applied: bool,
    is_showing: bool,
    hide_in_progress: bool,
    skip_closing_event_on_hide: bool,
    has_prepared_content: bool,
    is_layout_root_transplanted: bool,
    is_smoke_layer_a_template_part: bool,
    prepare_smoke_layer_and_popup: bool,
    is_processing_keyboard_accelerators: bool,
    popup: Option<Strong<DependencyObject>>,
    smoke_layer_popup: Option<Strong<DependencyObject>>,
    smoke_layer: Option<Strong<DependencyObject>>,
    /// `m_spFocusedElementBeforeContentDialogShows`.
    focused_before: Option<Weak<DependencyObject>>,
    operation: Option<ContentDialogShowAsyncOperation>,
    button_click_deferrals: Option<Rc<DeferralState>>,
    /// Handlers on template parts, detached on re-template (`DetachEventHandlers`).
    part_handlers: Vec<(Weak<DependencyObject>, HandlerToken)>,
}

thread_local! {
    /// Handler context -> dialog.
    static DIALOGS: RefCell<HashMap<usize, Weak<DependencyObject>>> = RefCell::new(HashMap::new());
    static NEXT_KEY: Cell<usize> = const { Cell::new(1) };
    /// `ContentDialogMetadata` (one list per XamlRoot): (content root address, dialog).
    static OPEN_DIALOGS: RefCell<Vec<(usize, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    /// Dialogs whose popups open on the next tick (`DeferredOpenPopup`).
    static PENDING_OPEN: RefCell<Vec<Weak<DependencyObject>>> = const { RefCell::new(Vec::new()) };
}

fn with_data_mut<R>(
    dialog: &DependencyObject,
    f: impl FnOnce(&mut ContentDialogData) -> R,
) -> Option<R> {
    dialog
        .class_data_mut::<ControlData, _>(|data| {
            data.extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<ContentDialogData>())
                .map(f)
        })
        .flatten()
}

fn with_data<R>(dialog: &DependencyObject, f: impl FnOnce(&ContentDialogData) -> R) -> Option<R> {
    dialog
        .class_data::<ControlData, _>(|data| {
            data.extra
                .as_ref()
                .and_then(|extra| extra.downcast_ref::<ContentDialogData>())
                .map(f)
        })
        .flatten()
}

fn part(
    dialog: &DependencyObject,
    f: impl FnOnce(&Parts) -> &Option<Strong<DependencyObject>>,
) -> Option<Strong<DependencyObject>> {
    with_data(dialog, |data| f(&data.parts).clone()).flatten()
}

fn dialog_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let key = ctx as usize;
    DIALOGS.with(|dialogs| dialogs.borrow().get(&key).and_then(Weak::upgrade))
}

fn key_of(dialog: &DependencyObject) -> *mut c_void {
    with_data(dialog, |data| data.key).unwrap_or(0) as *mut c_void
}

fn prop_bool(dialog: &DependencyObject, property: u32, default: bool) -> bool {
    match dialog.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => default,
    }
}

fn prop_string(dialog: &DependencyObject, property: u32) -> String {
    match dialog.get_value(PropertyIndex(property)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

fn prop_object(dialog: &DependencyObject, property: u32) -> Option<Strong<DependencyObject>> {
    match dialog.get_value(PropertyIndex(property)) {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

fn default_button(dialog: &DependencyObject) -> ContentDialogButton {
    match dialog.get_value(PropertyIndex(PROP_CONTENTDIALOG_DEFAULTBUTTON)) {
        Value::Enum(value) => ContentDialogButton::from_i64(value),
        _ => ContentDialogButton::None,
    }
}

fn placement_mode(dialog: &DependencyObject) -> PlacementMode {
    with_data(dialog, |data| data.placement_mode).unwrap_or_default()
}

fn create_content_dialog(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_control_with(type_index, &CONTENT_DIALOG_VTABLE);
    let key = NEXT_KEY.with(|next| next.replace(next.get() + 1));
    DIALOGS.with(|dialogs| dialogs.borrow_mut().insert(key, object.downgrade()));
    object.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(ContentDialogData {
            key,
            ..ContentDialogData::default()
        }))
    });
    object
}

fn content_dialog_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    {
        let extra = object
            .class_data_mut::<ControlData, _>(|data| data.extra.take())
            .flatten();
        if let Some(Ok(data)) = extra.map(|extra| extra.downcast::<ContentDialogData>()) {
            // At thread exit the table may already be destroyed: nothing is left to remove then.
            let _ = DIALOGS.try_with(|dialogs| dialogs.borrow_mut().remove(&data.key));
            let parts = data.parts;
            out.extend(
                [
                    parts.background_element,
                    parts.close_button,
                    parts.command_space,
                    parts.container,
                    parts.content,
                    parts.layout_root,
                    parts.primary_button,
                    parts.secondary_button,
                    parts.title,
                    data.popup,
                    data.smoke_layer_popup,
                    data.smoke_layer,
                ]
                .into_iter()
                .flatten(),
            );
        }
    }
    crate::control::control_drain_class_data(object, out);
}

/// `ContentDialog::OnPropertyChanged2` (:90-176): reacts only while a shown dialog's content is
/// prepared.
fn content_dialog_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(dialog) = Weak::from_ref(object).upgrade() else {
        return;
    };
    let active = with_data(&dialog, |data| {
        data.operation.is_some() && data.has_prepared_content && !data.hide_in_progress
    })
    .unwrap_or(false);
    if !active {
        return;
    }
    match change.property.0 {
        PROP_CONTENTDIALOG_FULLSIZEDESIRED
        | PROP_CONTENTDIALOG_PRIMARYBUTTONTEXT
        | PROP_CONTENTDIALOG_SECONDARYBUTTONTEXT
        | PROP_CONTENTDIALOG_CLOSEBUTTONTEXT
        | PROP_CONTENTDIALOG_DEFAULTBUTTON => change_visual_state(&dialog, true),
        PROP_CONTENTDIALOG_TITLE | PROP_CONTENTDIALOG_TITLETEMPLATE => {
            update_title_space_visibility(&dialog);
            set_popup_automation_properties(&dialog);
        }
        PROP_FRAMEWORKELEMENT_FLOWDIRECTION
            if placement_mode(&dialog) != PlacementMode::InPlace =>
        {
            size_and_position_content_in_popup(&dialog);
        }
        _ => {}
    }
}

/// `ContentDialog::ArrangeOverride` (:335-350): a dialog that is not showing arranges to zero.
fn content_dialog_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    if with_data(element, |data| data.is_showing).unwrap_or(false)
        && let Some(base) = CONTENT_CONTROL_VTABLE.find_arrange_override()
    {
        return base(element, final_rect);
    }
    SizeF::default()
}

fn attach(
    dialog: &DependencyObject,
    target: &Strong<DependencyObject>,
    event: u32,
    handler: RoutedEventHandlerFn,
) {
    let token = add_handler_record(
        target,
        EventIndex(event),
        handler,
        key_of(dialog),
        None,
        false,
    );
    with_data_mut(dialog, |data| {
        data.part_handlers.push((target.downgrade(), token))
    });
}

/// `ContentDialog::DetachEventHandlers` (:1804-1869).
fn detach_event_handlers(dialog: &DependencyObject) {
    let handlers =
        with_data_mut(dialog, |data| std::mem::take(&mut data.part_handlers)).unwrap_or_default();
    for (target, token) in handlers {
        if let Some(target) = target.upgrade() {
            remove_handler_record(&target, token);
        }
    }
}

/// `ContentDialog::OnApplyTemplate` (:178-333).
fn content_dialog_on_apply_template(dialog: &Strong<DependencyObject>) {
    with_data_mut(dialog, |data| {
        if data.is_smoke_layer_a_template_part {
            data.is_smoke_layer_a_template_part = false;
            data.smoke_layer = None;
        }
    });
    detach_event_handlers(dialog);
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_on_apply_template() {
        base(dialog);
    }
    let get = |name: &str| Control::get_template_child(dialog, name);
    let parts = Parts {
        background_element: get("BackgroundElement"),
        close_button: get("CloseButton"),
        command_space: get("CommandSpace"),
        container: get("Container"),
        content: get("Content"),
        layout_root: get("LayoutRoot"),
        primary_button: get("PrimaryButton"),
        secondary_button: get("SecondaryButton"),
        title: get("Title"),
    };
    let entire = with_data_mut(dialog, |data| {
        data.parts = parts;
        data.is_layout_root_transplanted = false;
        data.is_template_applied = true;
        data.placement_mode == PlacementMode::EntireControlInPopup
    })
    .unwrap_or(false);

    // Dialogs shown while outside the tree prepare their content once the template exists.
    if entire {
        prepare_content(dialog);
    }

    if let Some(layout_root) = part(dialog, |p| &p.layout_root) {
        attach(
            dialog,
            &layout_root,
            EVENT_FRAMEWORKELEMENT_LOADED,
            on_layout_root_loaded,
        );
        attach(
            dialog,
            &layout_root,
            EVENT_UIELEMENT_KEYDOWN,
            on_layout_root_key_down,
        );
        attach(
            dialog,
            &layout_root,
            EVENT_UIELEMENT_KEYUP,
            on_layout_root_key_up,
        );
        attach(
            dialog,
            &layout_root,
            EVENT_UIELEMENT_GOTFOCUS,
            on_layout_root_got_focus,
        );
        attach(
            dialog,
            &layout_root,
            EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS,
            on_layout_root_process_keyboard_accelerators,
        );
    }
    if let Some(background) = part(dialog, |p| &p.background_element) {
        attach(
            dialog,
            &background,
            EVENT_FRAMEWORKELEMENT_SIZECHANGED,
            on_dialog_size_changed,
        );
    }
    // `AttachButtonEvents` (:1497-1560).
    for (button, handler) in [
        (
            part(dialog, |p| &p.primary_button),
            on_primary_button_click as RoutedEventHandlerFn,
        ),
        (
            part(dialog, |p| &p.secondary_button),
            on_secondary_button_click,
        ),
        (part(dialog, |p| &p.close_button), on_close_button_click),
    ] {
        if let Some(button) = button {
            attach(dialog, &button, EVENT_BUTTONBASE_CLICK, handler);
        }
    }

    // `SmokeLayerBackground` (:291-328): unparented from LayoutRoot in every placement; the
    // popup placements reuse it as the smoke layer.
    if let Some(layout_root) = part(dialog, |p| &p.layout_root)
        && let Some(smoke) = Control::get_template_child(dialog, "SmokeLayerBackground")
        && let Some(children) = Panel::children(&layout_root)
    {
        let index = UIElementCollection::index_of(&children, &Value::Object(smoke.clone()));
        if index >= 0 && UIElementCollection::remove_at(&children, index as u32).is_ok() {
            with_data_mut(dialog, |data| {
                if matches!(
                    data.placement_mode,
                    PlacementMode::TransplantedRootInPopup | PlacementMode::EntireControlInPopup
                ) {
                    data.prepare_smoke_layer_and_popup = data.smoke_layer.is_some();
                    data.smoke_layer = Some(smoke.clone());
                    data.is_smoke_layer_a_template_part = true;
                }
            });
        }
    }

    change_visual_state(dialog, false);
}

// ---------------------------------------------------------------------------------------------
// Visual states, content preparation, sizing

/// `ContentDialog::ChangeVisualState` (:352-492).
fn change_visual_state(dialog: &Strong<DependencyObject>, use_transitions: bool) {
    let Some((applied, mode, showing, hiding)) = with_data(dialog, |data| {
        (
            data.is_template_applied,
            data.placement_mode,
            data.is_showing,
            data.hide_in_progress,
        )
    }) else {
        return;
    };
    if !applied {
        return;
    }
    // ButtonsVisibilityStates.
    let has_primary = !prop_string(dialog, PROP_CONTENTDIALOG_PRIMARYBUTTONTEXT).is_empty();
    let has_secondary = !prop_string(dialog, PROP_CONTENTDIALOG_SECONDARYBUTTONTEXT).is_empty();
    let has_close = !prop_string(dialog, PROP_CONTENTDIALOG_CLOSEBUTTONTEXT).is_empty();
    let buttons = match (has_primary, has_secondary, has_close) {
        (true, true, true) => "AllVisible",
        (true, true, false) => "PrimaryAndSecondaryVisible",
        (true, false, true) => "PrimaryAndCloseVisible",
        (false, true, true) => "SecondaryAndCloseVisible",
        (true, false, false) => "PrimaryVisible",
        (false, true, false) => "SecondaryVisible",
        (false, false, true) => "CloseVisible",
        (false, false, false) => "NoneVisible",
    };
    VisualStateManager::go_to_state(dialog, buttons, use_transitions);

    // DefaultButtonStates: with focus in the command area, only the focused default button
    // shows as default.
    let default = default_button(dialog);
    let mut default_state = "NoDefaultButton";
    if default != ContentDialogButton::None {
        let focused = focused_element_for(dialog);
        let in_command_area = match (&focused, part(dialog, |p| &p.command_space)) {
            (Some(focused), Some(space)) => is_self_or_ancestor(focused, &space),
            _ => false,
        };
        let (button, state) = match default {
            ContentDialogButton::Primary => (
                part(dialog, |p| &p.primary_button),
                "PrimaryAsDefaultButton",
            ),
            ContentDialogButton::Secondary => (
                part(dialog, |p| &p.secondary_button),
                "SecondaryAsDefaultButton",
            ),
            _ => (part(dialog, |p| &p.close_button), "CloseAsDefaultButton"),
        };
        let button_focused = matches!((&button, &focused), (Some(b), Some(f)) if b.ptr_eq(f));
        if !in_command_area || button_focused {
            default_state = state;
        }
    }
    VisualStateManager::go_to_state(dialog, default_state, use_transitions);

    // DialogShowingStates.
    match mode {
        PlacementMode::InPlace => {
            let showing_now = showing && !hiding;
            let state = if showing_now {
                "DialogShowing"
            } else {
                "DialogHidden"
            };
            if !VisualStateManager::go_to_state(dialog, state, true)
                && let Some(layout_root) = part(dialog, |p| &p.layout_root)
            {
                // No DialogShowingStates group: brute force the visibility (:465-469).
                let _ = layout_root.set_value(
                    PropertyIndex(PROP_UIELEMENT_VISIBILITY),
                    Value::Enum(if showing_now { 0 } else { 1 }),
                );
            }
        }
        PlacementMode::Undetermined => {}
        _ => {
            VisualStateManager::go_to_state(dialog, "DialogShowingWithoutSmokeLayer", false);
        }
    }

    // DialogSizingStates and DialogBorderStates.
    let full_size = prop_bool(dialog, PROP_CONTENTDIALOG_FULLSIZEDESIRED, false);
    VisualStateManager::go_to_state(
        dialog,
        if full_size {
            "FullDialogSizing"
        } else {
            "DefaultDialogSizing"
        },
        use_transitions,
    );
    VisualStateManager::go_to_state(dialog, "NoBorder", use_transitions);
}

/// `ContentDialog::PrepareContent` (:1144-1195).
fn prepare_content(dialog: &Strong<DependencyObject>) {
    if with_data(dialog, |data| data.has_prepared_content).unwrap_or(true) {
        return;
    }
    let mode = placement_mode(dialog);
    match mode {
        PlacementMode::TransplantedRootInPopup => {
            // A zero-size container keeps the popup's inverse transform anchored top-left.
            if let Some(container) = part(dialog, |p| &p.container) {
                set_f64(&container, PROP_FRAMEWORKELEMENT_WIDTH, 0.0);
                set_f64(&container, PROP_FRAMEWORKELEMENT_HEIGHT, 0.0);
            }
        }
        PlacementMode::InPlace => {
            // A dialog previously shown in a popup gets its layout root back.
            if with_data(dialog, |data| data.is_layout_root_transplanted).unwrap_or(false) {
                if let (Some(container), Some(layout_root)) = (
                    part(dialog, |p| &p.container),
                    part(dialog, |p| &p.layout_root),
                ) {
                    if let Some(popup) = with_data(dialog, |data| data.popup.clone()).flatten() {
                        let _ = Popup::set_child(&popup, None);
                    }
                    let _ = Border::set_child(&container, Some(&layout_root));
                    set_f64(&container, PROP_FRAMEWORKELEMENT_WIDTH, f64::NAN);
                    set_f64(&container, PROP_FRAMEWORKELEMENT_HEIGHT, f64::NAN);
                }
                with_data_mut(dialog, |data| data.is_layout_root_transplanted = false);
            }
        }
        _ => {}
    }
    change_visual_state(dialog, true);
    update_title_space_visibility(dialog);
    if mode != PlacementMode::InPlace {
        size_and_position_content_in_popup(dialog);
    }
    with_data_mut(dialog, |data| data.has_prepared_content = true);
}

/// `ContentDialog::ResetAndPrepareContent` (:910-919).
fn reset_and_prepare_content(dialog: &Strong<DependencyObject>) {
    let reset = with_data_mut(dialog, |data| {
        let reset =
            data.is_template_applied && data.operation.is_some() && data.has_prepared_content;
        if reset {
            data.has_prepared_content = false;
        }
        reset
    })
    .unwrap_or(false);
    if reset {
        prepare_content(dialog);
    }
}

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    let _ = element.set_value(PropertyIndex(property), Value::F64(value));
}

/// `UpdateTitleSpaceVisibility` (Uno ContentDialog.Visuals.cs): the title part collapses when
/// neither `Title` nor `TitleTemplate` is set.
fn update_title_space_visibility(dialog: &Strong<DependencyObject>) {
    if let Some(title) = part(dialog, |p| &p.title) {
        let has_title = !matches!(
            dialog.get_value(PropertyIndex(PROP_CONTENTDIALOG_TITLE)),
            Value::Null
        ) || prop_object(dialog, PROP_CONTENTDIALOG_TITLETEMPLATE).is_some();
        let _ = title.set_value(
            PropertyIndex(PROP_UIELEMENT_VISIBILITY),
            Value::Enum(if has_title { 0 } else { 1 }),
        );
    }
}

/// The content root the dialog shows on: its live tree's, else the most recent one (the
/// window a parentless dialog's `XamlRoot` defaults to, Uno `Popup.Base.cs`).
fn dialog_root_state(dialog: &DependencyObject) -> Option<Rc<ContentRootState>> {
    root_state_for_element(dialog).or_else(most_recent_root_state)
}

fn window_bounds(dialog: &DependencyObject) -> SizeF {
    dialog_root_state(dialog)
        .map(|state| state.size())
        .unwrap_or_default()
}

/// `ContentDialog::SizeAndPositionContentInPopup` (:1197-1312).
fn size_and_position_content_in_popup(dialog: &Strong<DependencyObject>) {
    let Some((Some(popup), mode, smoke)) = with_data(dialog, |data| {
        (
            data.popup.clone(),
            data.placement_mode,
            data.smoke_layer.clone(),
        )
    }) else {
        return;
    };
    let (Some(_), Some(layout_root)) = (
        part(dialog, |p| &p.background_element),
        part(dialog, |p| &p.layout_root),
    ) else {
        return;
    };
    let bounds = window_bounds(dialog);
    let smoke_y = smoke
        .map(
            |smoke| match smoke.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
                Value::Struct(StructValue::Thickness(margin)) => margin.top,
                _ => 0.0,
            },
        )
        .unwrap_or(0.0);
    if mode == PlacementMode::EntireControlInPopup {
        set_f64(
            dialog,
            PROP_FRAMEWORKELEMENT_HEIGHT,
            f64::from(bounds.height),
        );
        set_f64(dialog, PROP_FRAMEWORKELEMENT_WIDTH, f64::from(bounds.width));
    } else {
        set_f64(
            &layout_root,
            PROP_FRAMEWORKELEMENT_HEIGHT,
            f64::from(bounds.height) - smoke_y,
        );
        set_f64(
            &layout_root,
            PROP_FRAMEWORKELEMENT_WIDTH,
            f64::from(bounds.width),
        );
    }
    let rtl = matches!(
        dialog.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
        Value::Enum(1)
    );
    let (mut x, mut y) = (0.0, 0.0);
    if mode == PlacementMode::TransplantedRootInPopup && live_tree::is_live(&popup) {
        // Subtract the popup's own root position so the dialog overlays the window.
        let matrix = UIElement::transform_to_visual(&popup, None);
        x = if rtl {
            -(f64::from(bounds.width) - matrix.offset_x)
        } else {
            -matrix.offset_x
        };
        y = -matrix.offset_y + smoke_y;
    }
    let _ = Popup::set_horizontal_offset(&popup, x);
    let _ = Popup::set_vertical_offset(&popup, y);
}

/// `ContentDialog::SetPopupAutomationProperties` (:1974-2003): the popup is named after the
/// dialog (its `AutomationProperties.Name`, else the title or string content) and carries its
/// `AutomationId`.
fn set_popup_automation_properties(dialog: &Strong<DependencyObject>) {
    let Some(popup) = with_data(dialog, |data| data.popup.clone()).flatten() else {
        return;
    };
    let mut name = automation_properties::get_name(dialog);
    if name.is_empty() {
        name = match dialog.get_value(PropertyIndex(PROP_CONTENTDIALOG_TITLE)) {
            Value::Str(title) => title.to_string(),
            _ => prop_string(dialog, PROP_CONTENTCONTROL_CONTENT),
        };
    }
    let _ = automation_properties::set_name(&popup, &name);
    let _ = automation_properties::set_automation_id(
        &popup,
        &automation_properties::get_automation_id(dialog),
    );
}

// ---------------------------------------------------------------------------------------------
// Popups

/// `ContentDialog::PrepareSmokeLayer` (:1016-1054).
fn prepare_smoke_layer(dialog: &Strong<DependencyObject>) {
    if with_data(dialog, |data| data.smoke_layer_popup.is_none()).unwrap_or(false) {
        let popup = Popup::create();
        with_data_mut(dialog, |data| data.smoke_layer_popup = Some(popup));
    }
    let (smoke, is_part, smoke_popup) = with_data(dialog, |data| {
        (
            data.smoke_layer.clone(),
            data.is_smoke_layer_a_template_part,
            data.smoke_layer_popup.clone(),
        )
    })
    .unwrap_or_default();
    let smoke = match smoke {
        Some(smoke) if !is_part => smoke,
        smoke => {
            let smoke = smoke.unwrap_or_else(|| {
                let rectangle = Rectangle::create();
                with_data_mut(dialog, |data| data.smoke_layer = Some(rectangle.clone()));
                rectangle
            });
            let bounds = window_bounds(dialog);
            set_f64(&smoke, PROP_FRAMEWORKELEMENT_WIDTH, f64::from(bounds.width));
            set_f64(
                &smoke,
                PROP_FRAMEWORKELEMENT_HEIGHT,
                f64::from(bounds.height),
            );
            if let Some(smoke_popup) = &smoke_popup {
                let _ = Popup::set_child(smoke_popup, Some(&smoke));
            }
            smoke
        }
    };
    if !is_part {
        // `CreateSmokeLayerBrush` (:1080-1116): the dialog's own resource, when it has one.
        let brush = match dialog.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)) {
            Value::Object(resources) => ResourceDictionary::lookup_own(
                &resources,
                &ResourceKey::string(SMOKE_LAYER_BRUSH_KEY),
            ),
            _ => None,
        };
        let _ = smoke.set_value(PropertyIndex(PROP_SHAPE_FILL), brush.unwrap_or(Value::Null));
    }
}

/// `ContentDialog::PreparePopup` (:967-1014).
fn prepare_popup(dialog: &Strong<DependencyObject>, was_smoke_layer_found_as_template_part: bool) {
    if with_data(dialog, |data| data.popup.is_some()).unwrap_or(true)
        && !was_smoke_layer_found_as_template_part
    {
        return;
    }
    if was_smoke_layer_found_as_template_part {
        // Transitions only (not played in this port): nothing else to redo.
        return;
    }
    let popup = Popup::create();
    popup::set_is_content_dialog(&popup, true);
    let ctx = key_of(dialog);
    add_handler_record(
        &popup,
        EventIndex(EVENT_POPUP_OPENED),
        on_popup_opened,
        ctx,
        None,
        false,
    );
    add_handler_record(
        &popup,
        EventIndex(EVENT_POPUP_CLOSED),
        on_popup_closed,
        ctx,
        None,
        false,
    );
    let _ = automation_properties::set_is_dialog(&popup, true);
    with_data_mut(dialog, |data| data.popup = Some(popup));
}

/// `ContentDialog::HostDialogWithinPopup` (:922-965).
fn host_dialog_within_popup(
    dialog: &Strong<DependencyObject>,
    was_smoke_layer_found_as_template_part: bool,
) {
    prepare_smoke_layer(dialog);
    prepare_popup(dialog, was_smoke_layer_found_as_template_part);
    let Some(popup) = with_data(dialog, |data| data.popup.clone()).flatten() else {
        return;
    };
    let mode = placement_mode(dialog);
    if !was_smoke_layer_found_as_template_part {
        set_popup_automation_properties(dialog);
        if mode == PlacementMode::TransplantedRootInPopup
            && !with_data(dialog, |data| data.is_layout_root_transplanted).unwrap_or(true)
        {
            if let (Some(container), Some(layout_root)) = (
                part(dialog, |p| &p.container),
                part(dialog, |p| &p.layout_root),
            ) && Border::child(&container).is_some_and(|child| child.ptr_eq(&layout_root))
            {
                // The popup takes the layout root's place so inherited properties still flow.
                let _ = Border::set_child(&container, None);
                let _ = Border::set_child(&container, Some(&popup));
            }
            with_data_mut(dialog, |data| data.is_layout_root_transplanted = true);
        }
    }
    let child = if mode == PlacementMode::EntireControlInPopup {
        Some(dialog.clone())
    } else {
        part(dialog, |p| &p.layout_root)
    };
    let _ = Popup::set_child(&popup, child.as_ref());
}

extern "C" fn deferred_open_work(_ctx: *mut c_void) {
    let pending = PENDING_OPEN.with(|pending| std::mem::take(&mut *pending.borrow_mut()));
    for dialog in pending.iter().filter_map(Weak::upgrade) {
        deferred_open_popup(&dialog);
    }
}

/// `ContentDialog::DeferredOpenPopup` (:1118-1142): opens the smoke layer, then the dialog,
/// unless the dialog was hidden in the same tick.
fn deferred_open_popup(dialog: &Strong<DependencyObject>) {
    let Some((true, popup, smoke_popup)) = with_data(dialog, |data| {
        (
            data.is_showing,
            data.popup.clone(),
            data.smoke_layer_popup.clone(),
        )
    }) else {
        return;
    };
    let Some(root_state) = dialog_root_state(dialog) else {
        return;
    };
    if let Some(smoke_popup) = smoke_popup {
        popup::set_visual_tree_root(&smoke_popup, &root_state);
        let _ = Popup::set_is_open(&smoke_popup, true);
    }
    if let Some(popup) = popup {
        popup::set_visual_tree_root(&popup, &root_state);
        let _ = Popup::set_is_open(&popup, true);
    }
}

fn schedule_deferred_open(dialog: &Strong<DependencyObject>) {
    let queued = uno_dispatch::DispatcherQueue::get_for_current_thread().is_some_and(|queue| {
        let first = PENDING_OPEN.with(|pending| {
            let mut pending = pending.borrow_mut();
            pending.push(dialog.downgrade());
            pending.len() == 1
        });
        !first
            || queue.try_enqueue(
                uno_dispatch::DispatcherQueuePriority::Normal,
                deferred_open_work,
                std::ptr::null_mut(),
            )
    });
    if !queued {
        PENDING_OPEN.with(|pending| {
            pending
                .borrow_mut()
                .retain(|d| !d.upgrade().is_some_and(|d| d.ptr_eq(dialog)))
        });
        deferred_open_popup(dialog);
    }
}

// ---------------------------------------------------------------------------------------------
// Show / hide

fn root_key(state: &Rc<ContentRootState>) -> usize {
    Rc::as_ptr(state) as usize
}

/// `ContentDialogMetadata::HasOpenDialog` (ContentDialogMetadata.cpp:80-110): with a parent,
/// any open in-place dialog under it; without, any open popup dialog.
fn has_open_dialog(root: usize, parent: Option<&Strong<DependencyObject>>) -> bool {
    OPEN_DIALOGS.with(|open| {
        open.borrow()
            .iter()
            .filter(|(key, _)| *key == root)
            .filter_map(|(_, d)| d.upgrade())
            .any(|open| {
                let in_place = placement_mode(&open) == PlacementMode::InPlace;
                match parent {
                    Some(parent) => in_place && is_self_or_ancestor(&open, parent),
                    None => !in_place,
                }
            })
    })
}

fn remove_open_dialog(dialog: &DependencyObject) {
    OPEN_DIALOGS.with(|open| {
        open.borrow_mut()
            .retain(|(_, d)| d.upgrade().is_some_and(|d| !std::ptr::eq(&*d, dialog)));
    });
}

/// `ContentDialog::ShowAsyncWithPlacementImpl` (:658-833).
fn show_async(
    dialog: &Strong<DependencyObject>,
    placement: ContentDialogPlacement,
) -> Result<ContentDialogShowAsyncOperation, ContentDialogError> {
    let Some(root_state) = dialog_root_state(dialog) else {
        return Err(ContentDialogError::XamlRootNotSet);
    };
    with_data_mut(dialog, |data| data.focused_before = None);

    let was_undetermined = placement_mode(dialog) == PlacementMode::Undetermined;
    if was_undetermined {
        with_data_mut(dialog, |data| {
            data.placement_mode = PlacementMode::EntireControlInPopup
        });
        if live_tree::is_live(dialog) {
            let _ = Control::apply_template(dialog);
            let mode = if placement == ContentDialogPlacement::InPlace {
                PlacementMode::InPlace
            } else {
                PlacementMode::TransplantedRootInPopup
            };
            with_data_mut(dialog, |data| data.placement_mode = mode);
            if mode != PlacementMode::InPlace
                && (part(dialog, |p| &p.container).is_none()
                    || part(dialog, |p| &p.layout_root).is_none())
            {
                with_data_mut(dialog, |data| {
                    data.placement_mode = PlacementMode::Undetermined
                });
                return Err(ContentDialogError::InvalidTemplate);
            }
        }
    }

    let mode = placement_mode(dialog);
    let parent = if mode == PlacementMode::InPlace {
        dialog.parent()
    } else {
        None
    };
    let busy = with_data(dialog, |data| data.operation.is_some()).unwrap_or(false);
    if busy || has_open_dialog(root_key(&root_state), parent.as_ref()) {
        if was_undetermined {
            with_data_mut(dialog, |data| {
                data.placement_mode = PlacementMode::Undetermined
            });
        }
        return Err(ContentDialogError::MultipleOpen);
    }

    // The default result covers light-dismiss style closes.
    let operation = ContentDialogShowAsyncOperation(Rc::new(OperationState {
        dialog: dialog.downgrade(),
        status: Cell::new(AsyncStatus::Started),
        result: Cell::new(ContentDialogResult::None),
        completed: Cell::new(None),
        fired: Cell::new(false),
    }));
    let applied = with_data_mut(dialog, |data| {
        data.operation = Some(operation.clone());
        data.is_showing = true;
        data.hide_in_progress = false;
        data.skip_closing_event_on_hide = false;
        data.has_prepared_content = false;
        data.is_template_applied
    })
    .unwrap_or(false);
    OPEN_DIALOGS.with(|open| {
        open.borrow_mut()
            .push((root_key(&root_state), dialog.downgrade()))
    });

    if mode == PlacementMode::InPlace {
        prepare_content(dialog);
        // In place: opened right after the DialogShowing state (no CurrentStateChanged wait).
        set_initial_focus_element(dialog);
        raise_opened(dialog);
    } else {
        // Hide before the popup opened raises no Closing.
        with_data_mut(dialog, |data| data.skip_closing_event_on_hide = true);
        if applied {
            prepare_content(dialog);
        }
        let _ = Control::apply_template(dialog);
        host_dialog_within_popup(dialog, false);
        schedule_deferred_open(dialog);
    }
    Ok(operation)
}

/// `ContentDialog::HideInternal` (:505-556).
fn hide_internal(dialog: &Strong<DependencyObject>, result: ContentDialogResult) {
    let Some((Some(operation), false, skip)) = with_data(dialog, |data| {
        (
            data.operation.clone(),
            data.hide_in_progress,
            data.skip_closing_event_on_hide,
        )
    }) else {
        return;
    };
    let state = Rc::new(DeferralState::default());
    with_data_mut(dialog, |data| data.hide_in_progress = true);
    // `ShouldFireClosing`: not before the popup opened, not for a canceled operation.
    if !skip && operation.status() != AsyncStatus::Canceled {
        let mut args = RoutedEventArgs::new();
        args.set_original_source(Some(dialog.clone()));
        args.set_payload(ContentDialogClosingEventArgs {
            result,
            state: Rc::clone(&state),
        });
        events::raise_direct_event(dialog, EventIndex(EVENT_CONTENTDIALOG_CLOSING), &mut args);
    }
    state.continue_with(Continuation::Closing {
        dialog: dialog.downgrade(),
        result,
    });
}

fn run_continuation(continuation: Continuation, cancel: bool) {
    match continuation {
        Continuation::Closing { dialog, result } => {
            if let Some(dialog) = dialog.upgrade() {
                hide_after_deferral_worker(&dialog, cancel, result);
            }
        }
        Continuation::ButtonClick {
            dialog,
            command,
            parameter,
            result,
        } => {
            if cancel {
                return;
            }
            if let Some(command) = &command {
                // SYNC_CALL_TO_APP: `Execute` runs without a `CanExecute` check (:872-876).
                ICommand::execute(command, &parameter);
            }
            if let Some(dialog) = dialog.upgrade() {
                hide_internal(&dialog, result);
            }
        }
    }
}

/// `ContentDialog::HideAfterDeferralWorker` (:558-650).
fn hide_after_deferral_worker(
    dialog: &Strong<DependencyObject>,
    canceled: bool,
    result: ContentDialogResult,
) {
    let mode = placement_mode(dialog);
    let popup = with_data(dialog, |data| data.popup.clone()).flatten();
    let is_popup_open =
        mode != PlacementMode::InPlace && popup.as_ref().is_some_and(|p| Popup::is_open(p));

    if canceled && (is_popup_open || mode == PlacementMode::InPlace) {
        with_data_mut(dialog, |data| data.hide_in_progress = false);
    } else {
        remove_open_dialog(dialog);
        let (operation, focused_before) = with_data(dialog, |data| {
            (data.operation.clone(), data.focused_before.clone())
        })
        .unwrap_or_default();
        if let Some(operation) = &operation {
            operation.0.result.set(result);
        }
        // Focus goes back before the popup closes (:595-611).
        if let Some(previous) = focused_before.and_then(|weak| weak.upgrade())
            && focus_properties::is_focusable(&previous)
        {
            let _ = UIElement::focus(&previous, FocusState::Programmatic);
        }
        if mode == PlacementMode::InPlace {
            change_visual_state(dialog, true);
            with_data_mut(dialog, |data| data.hide_in_progress = false);
            on_finished_closing(dialog);
            return;
        }
        let (smoke, layout_root) = (
            with_data(dialog, |data| data.smoke_layer.clone()).flatten(),
            part(dialog, |p| &p.layout_root),
        );
        for element in [smoke, layout_root].into_iter().flatten() {
            let _ = element.set_value(
                PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE),
                Value::Bool(false),
            );
        }
        if let Some(popup) = &popup {
            // Raises Popup.Closed synchronously, which finishes closing (`on_popup_closed`).
            let _ = Popup::set_is_open(popup, false);
        }
    }
    if mode != PlacementMode::InPlace && !is_popup_open {
        on_finished_closing(dialog);
    }
}

/// `ContentDialog::OnFinishedClosing` (:1431-1495).
fn on_finished_closing(dialog: &Strong<DependencyObject>) {
    let Some(operation) = with_data(dialog, |data| data.operation.clone()).flatten() else {
        return;
    };
    with_data_mut(dialog, |data| data.is_showing = false);
    change_visual_state(dialog, true);
    let mode = placement_mode(dialog);
    if mode != PlacementMode::InPlace {
        let (smoke_popup, popup) = with_data(dialog, |data| {
            (data.smoke_layer_popup.clone(), data.popup.clone())
        })
        .unwrap_or_default();
        if let Some(smoke_popup) = smoke_popup {
            let _ = Popup::set_is_open(&smoke_popup, false);
        }
        if let Some(popup) = popup {
            let _ = Popup::set_child(&popup, None);
        }
    }

    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(dialog.clone()));
    args.set_payload(ContentDialogClosedEventArgs {
        result: operation.0.result.get(),
    });
    events::raise_direct_event(dialog, EventIndex(EVENT_CONTENTDIALOG_CLOSED), &mut args);

    // A fresh button-click deferral manager per show: a stale deferral completes into nothing.
    if let Some(deferrals) =
        with_data_mut(dialog, |data| data.button_click_deferrals.take()).flatten()
    {
        deferrals.disconnect();
    }
    if mode != PlacementMode::InPlace {
        let (smoke, layout_root) = (
            with_data(dialog, |data| data.smoke_layer.clone()).flatten(),
            part(dialog, |p| &p.layout_root),
        );
        for element in [smoke, layout_root].into_iter().flatten() {
            let _ = element.set_value(
                PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE),
                Value::Bool(true),
            );
        }
    }
    with_data_mut(dialog, |data| {
        data.placement_mode = PlacementMode::Undetermined;
        data.operation = None;
    });
    operation.fire_completion();
}

fn raise_opened(dialog: &Strong<DependencyObject>) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(dialog.clone()));
    args.set_payload(ContentDialogOpenedEventArgs);
    events::raise_direct_event(dialog, EventIndex(EVENT_CONTENTDIALOG_OPENED), &mut args);
}

/// `ContentDialog::SetInitialFocusElement` (:2005-2082).
fn set_initial_focus_element(dialog: &Strong<DependencyObject>) {
    if let Some(previous) = focused_element_for(dialog) {
        with_data_mut(dialog, |data| {
            data.focused_before = Some(previous.downgrade())
        });
    }
    let focus_first_in = |root: Option<Strong<DependencyObject>>| {
        root.and_then(|root| focus_properties::first_focusable_element(&root))
            .is_some_and(|target| UIElement::focus(&target, FocusState::Programmatic))
    };
    let mut focused = focus_first_in(part(dialog, |p| &p.content));
    if !focused && let Some(button) = default_button_part(dialog) {
        focused = UIElement::focus(&button, FocusState::Programmatic);
    }
    if !focused {
        focus_first_in(part(dialog, |p| &p.command_space));
    }
}

fn button_part(
    dialog: &DependencyObject,
    button: ContentDialogButton,
) -> Option<Strong<DependencyObject>> {
    match button {
        ContentDialogButton::Primary => part(dialog, |p| &p.primary_button),
        ContentDialogButton::Secondary => part(dialog, |p| &p.secondary_button),
        ContentDialogButton::Close => part(dialog, |p| &p.close_button),
        ContentDialogButton::None => None,
    }
}

/// `GetDefaultButtonHelper` (:1584-1594).
fn default_button_part(dialog: &DependencyObject) -> Option<Strong<DependencyObject>> {
    button_part(dialog, default_button(dialog))
}

/// `ContentDialog::ExecuteCloseAction` (:2084-2114).
fn execute_close_action(dialog: &Strong<DependencyObject>) {
    if !prop_string(dialog, PROP_CONTENTDIALOG_CLOSEBUTTONTEXT).is_empty()
        && let Some(close) = part(dialog, |p| &p.close_button)
        && focus_properties::is_enabled(&close)
    {
        ButtonBase::programmatic_click(&close);
        return;
    }
    hide_internal(dialog, ContentDialogResult::None);
}

/// `ContentDialog::OnCommandButtonClicked` (:835-886).
fn on_command_button_clicked(
    dialog: &Strong<DependencyObject>,
    event: u32,
    command_property: u32,
    parameter_property: u32,
    result: ContentDialogResult,
) {
    if with_data(dialog, |data| {
        data.operation.is_none() || data.hide_in_progress
    })
    .unwrap_or(true)
    {
        return;
    }
    if with_data(dialog, |data| {
        data.button_click_deferrals
            .as_ref()
            .is_some_and(|d| d.in_use())
    })
    .unwrap_or(false)
    {
        return;
    }
    let state = Rc::new(DeferralState::default());
    with_data_mut(dialog, |data| {
        data.button_click_deferrals = Some(Rc::clone(&state))
    });
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(dialog.clone()));
    args.set_payload(ContentDialogButtonClickEventArgs {
        state: Rc::clone(&state),
    });
    events::raise_direct_event(dialog, EventIndex(event), &mut args);
    state.continue_with(Continuation::ButtonClick {
        dialog: dialog.downgrade(),
        command: prop_object(dialog, command_property),
        parameter: dialog.get_value(PropertyIndex(parameter_property)),
        result,
    });
}

// ---------------------------------------------------------------------------------------------
// Handlers (context = the dialog's registry key)

extern "C" fn on_primary_button_click(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(dialog) = dialog_for(ctx) {
        on_command_button_clicked(
            &dialog,
            EVENT_CONTENTDIALOG_PRIMARYBUTTONCLICK,
            PROP_CONTENTDIALOG_PRIMARYBUTTONCOMMAND,
            PROP_CONTENTDIALOG_PRIMARYBUTTONCOMMANDPARAMETER,
            ContentDialogResult::Primary,
        );
    }
}

extern "C" fn on_secondary_button_click(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(dialog) = dialog_for(ctx) {
        on_command_button_clicked(
            &dialog,
            EVENT_CONTENTDIALOG_SECONDARYBUTTONCLICK,
            PROP_CONTENTDIALOG_SECONDARYBUTTONCOMMAND,
            PROP_CONTENTDIALOG_SECONDARYBUTTONCOMMANDPARAMETER,
            ContentDialogResult::Secondary,
        );
    }
}

extern "C" fn on_close_button_click(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(dialog) = dialog_for(ctx) {
        on_command_button_clicked(
            &dialog,
            EVENT_CONTENTDIALOG_CLOSEBUTTONCLICK,
            PROP_CONTENTDIALOG_CLOSEBUTTONCOMMAND,
            PROP_CONTENTDIALOG_CLOSEBUTTONCOMMANDPARAMETER,
            ContentDialogResult::None,
        );
    }
}

/// `ContentDialog::OnPopupOpened` (:1358-1385).
extern "C" fn on_popup_opened(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(dialog) = dialog_for(ctx) else {
        return;
    };
    let Some(operation) = with_data(&dialog, |data| data.operation.clone()).flatten() else {
        return;
    };
    if operation.status() == AsyncStatus::Canceled {
        return;
    }
    change_visual_state(&dialog, true);
    with_data_mut(&dialog, |data| data.skip_closing_event_on_hide = false);
    raise_opened(&dialog);
}

/// The popup closed (`OnPopupChildUnloaded`, :1387-1419, keyed on the synchronous `Closed`):
/// a hide in progress finishes; an app that closed the popup itself gets the closing actions
/// with `Closing` skipped.
extern "C" fn on_popup_closed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(dialog) = dialog_for(ctx) else {
        return;
    };
    let Some((true, hiding)) = with_data(&dialog, |data| {
        (data.operation.is_some(), data.hide_in_progress)
    }) else {
        return;
    };
    if hiding {
        with_data_mut(&dialog, |data| data.hide_in_progress = false);
        on_finished_closing(&dialog);
    } else {
        with_data_mut(&dialog, |data| data.skip_closing_event_on_hide = true);
        hide_internal(&dialog, ContentDialogResult::None);
    }
}

/// `ContentDialog::OnLayoutRootLoaded` (:1642-1658).
extern "C" fn on_layout_root_loaded(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(dialog) = dialog_for(ctx) else {
        return;
    };
    let showing = with_data(&dialog, |data| data.is_showing).unwrap_or(false);
    if showing && placement_mode(&dialog) != PlacementMode::InPlace {
        set_initial_focus_element(&dialog);
        size_and_position_content_in_popup(&dialog);
    }
}

/// `m_epLayoutRootGotFocusHandler` (:247-253): the default-button visualization follows focus.
extern "C" fn on_layout_root_got_focus(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(dialog) = dialog_for(ctx) {
        change_visual_state(&dialog, true);
    }
}

/// `ContentDialog::OnDialogSizeChanged` (:1899-1921).
extern "C" fn on_dialog_size_changed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(dialog) = dialog_for(ctx) else {
        return;
    };
    if with_data_mut(&dialog, |data| {
        std::mem::take(&mut data.prepare_smoke_layer_and_popup)
    })
    .unwrap_or(false)
    {
        host_dialog_within_popup(&dialog, true);
    }
    change_visual_state(&dialog, true);
    reset_and_prepare_content(&dialog);
    if placement_mode(&dialog) != PlacementMode::InPlace {
        size_and_position_content_in_popup(&dialog);
    }
}

extern "C" fn on_layout_root_key_down(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    process_layout_root_key(ctx, true, args);
}

extern "C" fn on_layout_root_key_up(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    process_layout_root_key(ctx, false, args);
}

/// `ContentDialog::ProcessLayoutRootKey` (:1753-1802).
fn process_layout_root_key(ctx: *mut c_void, is_key_down: bool, args: &mut RoutedEventArgs) {
    let Some(dialog) = dialog_for(ctx) else {
        return;
    };
    let Some((key, original_key)) = args
        .payload::<KeyRoutedEventArgs>()
        .map(|key| (key.key(), key.original_key()))
    else {
        return;
    };
    match key {
        VK_ESCAPE => {
            if (!is_key_down && original_key == VK_GAMEPAD_B)
                || (is_key_down && original_key == VK_ESCAPE)
            {
                execute_close_action(&dialog);
                args.set_handled(true);
            }
        }
        VK_ENTER if is_key_down => {
            if let Some(button) = default_button_part(&dialog)
                && focus_properties::is_enabled(&button)
            {
                ButtonBase::programmatic_click(&button);
                args.set_handled(true);
            }
        }
        _ => {}
    }
}

/// `ContentDialog::OnLayoutRootProcessKeyboardAccelerators` (:1660-1706): accelerators inside
/// the dialog run; every other key except Escape/Enter is handled so nothing behind the modal
/// dialog sees it, without blocking text input.
extern "C" fn on_layout_root_process_keyboard_accelerators(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(dialog) = dialog_for(ctx) else {
        return;
    };
    if with_data(&dialog, |data| data.is_processing_keyboard_accelerators).unwrap_or(true) {
        return;
    }
    let Some(mut payload) = args
        .payload::<ProcessKeyboardAcceleratorEventArgs>()
        .copied()
    else {
        return;
    };
    let key = payload.key();
    if let Some(layout_root) = part(&dialog, |p| &p.layout_root) {
        // The re-entrancy flag keeps the nested raise on the layout root from looping.
        with_data_mut(&dialog, |data| {
            data.is_processing_keyboard_accelerators = true
        });
        try_invoke_keyboard_accelerator(&layout_root, &mut payload);
        with_data_mut(&dialog, |data| {
            data.is_processing_keyboard_accelerators = false
        });
    }
    if key != VK_ESCAPE && key != VK_ENTER && !payload.handled() {
        payload.set_handled_should_not_impede_text_input(true);
        payload.set_handled(true);
    }
    if let Some(slot) = args.payload_mut::<ProcessKeyboardAcceleratorEventArgs>() {
        *slot = payload;
    }
}

// ---------------------------------------------------------------------------------------------
// Public API

fn add_event_handler(
    dialog: &Strong<DependencyObject>,
    event: u32,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    events::add_handler_record(dialog, EventIndex(event), handler, ctx, release, false)
}

macro_rules! handler_adders {
    ($($(#[$doc:meta])* $name:ident => $event:ident;)*) => {
        $(
            $(#[$doc])*
            pub fn $name(
                dialog: &Strong<DependencyObject>,
                handler: RoutedEventHandlerFn,
                ctx: *mut c_void,
                release: Option<ReleaseFn>,
            ) -> HandlerToken {
                add_event_handler(dialog, $event, handler, ctx, release)
            }
        )*
    };
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ContentDialog`.
pub struct ContentDialog;

impl ContentDialog {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CONTENT_DIALOG_VTABLE
    }

    /// Creates a hidden `ContentDialog`.
    pub fn create() -> Strong<DependencyObject> {
        create_content_dialog(TypeIndex(TYPE_CONTENTDIALOG))
    }

    /// `ShowAsync()`: shows the dialog in a popup over the window.
    pub fn show_async(
        dialog: &Strong<DependencyObject>,
    ) -> Result<ContentDialogShowAsyncOperation, ContentDialogError> {
        show_async(dialog, ContentDialogPlacement::Popup)
    }

    /// `ShowAsync(ContentDialogPlacement)`.
    pub fn show_async_with_placement(
        dialog: &Strong<DependencyObject>,
        placement: ContentDialogPlacement,
    ) -> Result<ContentDialogShowAsyncOperation, ContentDialogError> {
        show_async(dialog, placement)
    }

    /// `Hide()` (`HideImpl`, :494-503): closes with `ContentDialogResult::None`.
    pub fn hide(dialog: &Strong<DependencyObject>) {
        if with_data(dialog, |data| data.is_showing).unwrap_or(false) {
            hide_internal(dialog, ContentDialogResult::None);
        }
    }

    /// Whether the dialog is showing (`m_isShowing`).
    pub fn is_showing(dialog: &DependencyObject) -> bool {
        with_data(dialog, |data| data.is_showing).unwrap_or(false)
    }

    /// The popup hosting the dialog (`_popup` in Uno, the `IsContentDialog` popup in WinUI).
    pub fn popup(dialog: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(dialog, |data| data.popup.clone()).flatten()
    }

    /// The smoke-layer popup shown behind the dialog.
    pub fn smoke_layer_popup(dialog: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(dialog, |data| data.smoke_layer_popup.clone()).flatten()
    }

    /// `Title`.
    pub fn title(dialog: &DependencyObject) -> Value {
        dialog.get_value(PropertyIndex(PROP_CONTENTDIALOG_TITLE))
    }

    /// Sets `Title`.
    pub fn set_title(dialog: &DependencyObject, title: Value) -> Result<(), PropertyError> {
        dialog.set_value(PropertyIndex(PROP_CONTENTDIALOG_TITLE), title)
    }

    /// `PrimaryButtonText`.
    pub fn primary_button_text(dialog: &DependencyObject) -> String {
        prop_string(dialog, PROP_CONTENTDIALOG_PRIMARYBUTTONTEXT)
    }

    /// Sets `PrimaryButtonText`.
    pub fn set_primary_button_text(
        dialog: &DependencyObject,
        text: &str,
    ) -> Result<(), PropertyError> {
        dialog.set_value(
            PropertyIndex(PROP_CONTENTDIALOG_PRIMARYBUTTONTEXT),
            Value::Str(text.into()),
        )
    }

    /// `SecondaryButtonText`.
    pub fn secondary_button_text(dialog: &DependencyObject) -> String {
        prop_string(dialog, PROP_CONTENTDIALOG_SECONDARYBUTTONTEXT)
    }

    /// Sets `SecondaryButtonText`.
    pub fn set_secondary_button_text(
        dialog: &DependencyObject,
        text: &str,
    ) -> Result<(), PropertyError> {
        dialog.set_value(
            PropertyIndex(PROP_CONTENTDIALOG_SECONDARYBUTTONTEXT),
            Value::Str(text.into()),
        )
    }

    /// `CloseButtonText`.
    pub fn close_button_text(dialog: &DependencyObject) -> String {
        prop_string(dialog, PROP_CONTENTDIALOG_CLOSEBUTTONTEXT)
    }

    /// Sets `CloseButtonText`.
    pub fn set_close_button_text(
        dialog: &DependencyObject,
        text: &str,
    ) -> Result<(), PropertyError> {
        dialog.set_value(
            PropertyIndex(PROP_CONTENTDIALOG_CLOSEBUTTONTEXT),
            Value::Str(text.into()),
        )
    }

    /// The command of `button` (`PrimaryButtonCommand`/`SecondaryButtonCommand`/
    /// `CloseButtonCommand`); `None` for `ContentDialogButton::None`.
    pub fn button_command(
        dialog: &DependencyObject,
        button: ContentDialogButton,
    ) -> Option<Strong<DependencyObject>> {
        command_properties(button).and_then(|(command, _)| prop_object(dialog, command))
    }

    /// Sets the command of `button`.
    pub fn set_button_command(
        dialog: &DependencyObject,
        button: ContentDialogButton,
        command: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let (property, _) = command_properties(button).ok_or(PropertyError::InvalidValue)?;
        dialog.set_value(
            PropertyIndex(property),
            command.map_or(Value::Null, |c| Value::Object(c.clone())),
        )
    }

    /// Sets the command parameter of `button`.
    pub fn set_button_command_parameter(
        dialog: &DependencyObject,
        button: ContentDialogButton,
        parameter: Value,
    ) -> Result<(), PropertyError> {
        let (_, property) = command_properties(button).ok_or(PropertyError::InvalidValue)?;
        dialog.set_value(PropertyIndex(property), parameter)
    }

    /// Sets the `Style` of `button` (`PrimaryButtonStyle`/`SecondaryButtonStyle`/
    /// `CloseButtonStyle`).
    pub fn set_button_style(
        dialog: &DependencyObject,
        button: ContentDialogButton,
        style: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let property = match button {
            ContentDialogButton::Primary => PROP_CONTENTDIALOG_PRIMARYBUTTONSTYLE,
            ContentDialogButton::Secondary => PROP_CONTENTDIALOG_SECONDARYBUTTONSTYLE,
            ContentDialogButton::Close => PROP_CONTENTDIALOG_CLOSEBUTTONSTYLE,
            ContentDialogButton::None => return Err(PropertyError::InvalidValue),
        };
        dialog.set_value(
            PropertyIndex(property),
            style.map_or(Value::Null, |s| Value::Object(s.clone())),
        )
    }

    /// `IsPrimaryButtonEnabled` (default true).
    pub fn is_primary_button_enabled(dialog: &DependencyObject) -> bool {
        prop_bool(dialog, PROP_CONTENTDIALOG_ISPRIMARYBUTTONENABLED, true)
    }

    /// Sets `IsPrimaryButtonEnabled`.
    pub fn set_is_primary_button_enabled(
        dialog: &DependencyObject,
        enabled: bool,
    ) -> Result<(), PropertyError> {
        dialog.set_value(
            PropertyIndex(PROP_CONTENTDIALOG_ISPRIMARYBUTTONENABLED),
            Value::Bool(enabled),
        )
    }

    /// `IsSecondaryButtonEnabled` (default true).
    pub fn is_secondary_button_enabled(dialog: &DependencyObject) -> bool {
        prop_bool(dialog, PROP_CONTENTDIALOG_ISSECONDARYBUTTONENABLED, true)
    }

    /// Sets `IsSecondaryButtonEnabled`.
    pub fn set_is_secondary_button_enabled(
        dialog: &DependencyObject,
        enabled: bool,
    ) -> Result<(), PropertyError> {
        dialog.set_value(
            PropertyIndex(PROP_CONTENTDIALOG_ISSECONDARYBUTTONENABLED),
            Value::Bool(enabled),
        )
    }

    /// `DefaultButton` (default `None`).
    pub fn default_button(dialog: &DependencyObject) -> ContentDialogButton {
        default_button(dialog)
    }

    /// Sets `DefaultButton`.
    pub fn set_default_button(
        dialog: &DependencyObject,
        button: ContentDialogButton,
    ) -> Result<(), PropertyError> {
        dialog.set_value(
            PropertyIndex(PROP_CONTENTDIALOG_DEFAULTBUTTON),
            Value::Enum(button as i64),
        )
    }

    /// `FullSizeDesired` (default false).
    pub fn full_size_desired(dialog: &DependencyObject) -> bool {
        prop_bool(dialog, PROP_CONTENTDIALOG_FULLSIZEDESIRED, false)
    }

    /// Sets `FullSizeDesired`.
    pub fn set_full_size_desired(
        dialog: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        dialog.set_value(
            PropertyIndex(PROP_CONTENTDIALOG_FULLSIZEDESIRED),
            Value::Bool(value),
        )
    }

    handler_adders! {
        /// `Opened += handler` (payload [`ContentDialogOpenedEventArgs`]).
        add_opened_handler => EVENT_CONTENTDIALOG_OPENED;
        /// `Closing += handler` (payload [`ContentDialogClosingEventArgs`]).
        add_closing_handler => EVENT_CONTENTDIALOG_CLOSING;
        /// `Closed += handler` (payload [`ContentDialogClosedEventArgs`]).
        add_closed_handler => EVENT_CONTENTDIALOG_CLOSED;
        /// `PrimaryButtonClick += handler` (payload [`ContentDialogButtonClickEventArgs`]).
        add_primary_button_click_handler => EVENT_CONTENTDIALOG_PRIMARYBUTTONCLICK;
        /// `SecondaryButtonClick += handler` (payload [`ContentDialogButtonClickEventArgs`]).
        add_secondary_button_click_handler => EVENT_CONTENTDIALOG_SECONDARYBUTTONCLICK;
        /// `CloseButtonClick += handler` (payload [`ContentDialogButtonClickEventArgs`]).
        add_close_button_click_handler => EVENT_CONTENTDIALOG_CLOSEBUTTONCLICK;
    }

    /// Removes a handler added by one of the `add_*_handler` functions.
    pub fn remove_handler(dialog: &DependencyObject, token: HandlerToken) -> bool {
        events::remove_handler_record(dialog, token).is_some()
    }
}

fn command_properties(button: ContentDialogButton) -> Option<(u32, u32)> {
    match button {
        ContentDialogButton::Primary => Some((
            PROP_CONTENTDIALOG_PRIMARYBUTTONCOMMAND,
            PROP_CONTENTDIALOG_PRIMARYBUTTONCOMMANDPARAMETER,
        )),
        ContentDialogButton::Secondary => Some((
            PROP_CONTENTDIALOG_SECONDARYBUTTONCOMMAND,
            PROP_CONTENTDIALOG_SECONDARYBUTTONCOMMANDPARAMETER,
        )),
        ContentDialogButton::Close => Some((
            PROP_CONTENTDIALOG_CLOSEBUTTONCOMMAND,
            PROP_CONTENTDIALOG_CLOSEBUTTONCOMMANDPARAMETER,
        )),
        ContentDialogButton::None => None,
    }
}
