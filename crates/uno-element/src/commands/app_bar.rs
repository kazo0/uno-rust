//! `Microsoft.UI.Xaml.Controls.AppBar`: the open/closed toolbar base of `CommandBar` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBar_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AppBar/AppBar.Partial.cs
//! Implements: Microsoft.UI.Xaml.Controls.AppBar
//!
//! A `ContentControl`. This port runs every AppBar in WinUI's `AppBarMode_Inline` mode: the
//! `Page.TopAppBar`/`BottomAppBar` placements and their `ApplicationBarService` (focus hand-off,
//! the dismiss layer, `Floating` mode) and back-button integration are not ported. CommandBar
//! uses an in-window input layer for inline light dismiss without layout-transition elements
//! or overlay animations — see `tracking/deviations/08-13-command-bar.md`.
//!
//! Ported: `PrepareState` (:94-111: `Loaded`/`Unloaded`/`SizeChanged` handlers and
//! `TemplateSettings`), `OnLoaded` (:113-166: an AppBar loaded open re-runs `OnIsOpenChanged`),
//! `OnSizeChanged` (:209-222), `OnPropertyChanged2` (:224-300: `IsOpen`, `ClosedDisplayMode`,
//! `IsEnabled`), `OnApplyTemplate` (:314-475: `LayoutRoot`, `ContentRoot`, the
//! `ExpandButton`/`MoreButton` click handler, the `AppBarThemeCompactHeight` /
//! `AppBarThemeMinimalHeight` heights resolved like Uno's `ResolveTopLevelResourceDouble`),
//! `MeasureOverride` (:477-543), `ArrangeOverride` (:545-563), `OnOpening`/`OnOpened`/
//! `OnClosing`/`OnClosed` (:566-731, inline branch, the virtuals [`AppBarOverrides`] lets
//! `CommandBar` extend), `ChangeVisualState` (:818-870: `Normal`/`Disabled`, `Undocked`, then
//! `g_displayModeVisualStateTable[ClosedDisplayMode][ShouldOpenUp][IsOpen]`), `OnPointerPressed`
//! (:872-906), `OnIsOpenChanged` (:977-1053, inline branch), `OnIsOpenChangedForAutomation`
//! (:1055-1097: the Toggle and ExpandCollapse property changes; the `MenuOpened`/`MenuClosed`
//! automation events have no event id in this port), `OnCreateAutomationPeer` (:1099-1117),
//! `OnKeyDown` (:1119-1189, Escape closes a non-sticky inline bar), `ContainsElement`,
//! `OnExpandButtonClick` (:1215-1229), `OnDisplayModesStateChanged` (:1231-1255: `Opened`/
//! `Closed` are raised when the `DisplayModeStates` group changes state, or at once when the
//! template has no such group), `OnContentRootSizeChanged` (:790-803), `UpdateTemplateSettings`
//! (:1257-1377), `GetShouldOpenUp` /
//! `HasSpaceForAppBarToOpenDown` (:1383-1457, against the root bounds), `TryDismissInlineAppBar`
//! (:1459-1489) and `RefreshContentHeight` (:1566-1589). The expand button's tool tip and
//! automation name (`SetExpandButtonToolTip`/`SetExpandButtonAutomationName`, localized strings)
//! and the focus save/restore of an opening inline bar (`SetFocusOnAppBar`/`RestoreSavedFocus`)
//! are not ported.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_APPBAR_CLOSED, EVENT_APPBAR_CLOSING, EVENT_APPBAR_OPENED, EVENT_APPBAR_OPENING, EVENT_BUTTONBASE_CLICK,
    EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_POINTERPRESSED, EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED,
    PROP_APPBAR_CLOSEDDISPLAYMODE, PROP_APPBAR_ISOPEN, PROP_APPBAR_ISSTICKY, PROP_APPBAR_TEMPLATESETTINGS,
    PROP_CONTROL_ISENABLED, TYPE_APPBAR,
};
use uno_props::events::{self, EventIndex, HandlerToken};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Theme, Value};
use uno_styling::ResourceKey;
use uno_types::{RectF, SizeF};

use super::app_bar_automation_peer;
use super::app_bar_template_settings::AppBarTemplateSettings;
use crate::content_control::{
    CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set,
};
use crate::control::{Control, ControlData, control_drain_class_data, create_control_with};
use crate::framework_element::FrameworkElement;
use crate::keyboard::KeyRoutedEventArgs;
use crate::ui_element::UIElement;
use crate::visual_state_group::VisualStateGroup;
use crate::visual_state_manager::VisualStateManager;

/// `AppBarClosedDisplayMode` values.
pub const CLOSED_DISPLAY_MODE_COMPACT: i64 = 0;
pub const CLOSED_DISPLAY_MODE_MINIMAL: i64 = 1;
pub const CLOSED_DISPLAY_MODE_HIDDEN: i64 = 2;

const VK_ESCAPE: u32 = 27;
const ELEMENT_THEME_DARK: i64 = 2;

/// `[ClosedDisplayMode][DoesOpenUp][IsOpen]` (AppBar_Partial.cpp:36-57).
const DISPLAY_MODE_VISUAL_STATE_TABLE: [[[&str; 2]; 2]; 3] = [
    [["CompactClosed", "CompactOpenDown"], ["CompactClosed", "CompactOpenUp"]],
    [["MinimalClosed", "MinimalOpenDown"], ["MinimalClosed", "MinimalOpenUp"]],
    [["HiddenClosed", "HiddenOpenDown"], ["HiddenClosed", "HiddenOpenUp"]],
];

/// The `AppBar` virtuals a subclass replaces, on the subclass's `overrides` slot. A `None`
/// slot is AppBar's own behaviour; an override that extends it calls the `*_base` function.
pub struct AppBarOverrides {
    /// `OnOpeningImpl`.
    pub on_opening: Option<fn(&Strong<DependencyObject>, &mut RoutedEventArgs)>,
    /// `OnClosingImpl`.
    pub on_closing: Option<fn(&Strong<DependencyObject>, &mut RoutedEventArgs)>,
    /// `OnClosedImpl`.
    pub on_closed: Option<fn(&Strong<DependencyObject>, &mut RoutedEventArgs)>,
    /// `ChangeVisualState`.
    pub change_visual_state: Option<fn(&Strong<DependencyObject>, bool)>,
    /// `UpdateTemplateSettings`.
    pub update_template_settings: Option<fn(&Strong<DependencyObject>)>,
    /// `GetShouldOpenUp`.
    pub get_should_open_up: Option<fn(&Strong<DependencyObject>) -> bool>,
    /// `HasRightLabelDynamicPrimaryCommand`.
    pub has_right_label_dynamic_primary_command: Option<fn(&DependencyObject) -> bool>,
    /// `HasNonLabeledDynamicPrimaryCommand`.
    pub has_non_labeled_dynamic_primary_command: Option<fn(&DependencyObject) -> bool>,
    /// `OnUnloaded` (CommandBar's own Unloaded handler runs after AppBar's).
    pub on_unloaded: Option<fn(&Strong<DependencyObject>)>,
}

impl AppBarOverrides {
    /// A table that overrides nothing.
    pub const NONE: AppBarOverrides = AppBarOverrides {
        on_opening: None,
        on_closing: None,
        on_closed: None,
        change_visual_state: None,
        update_template_settings: None,
        get_should_open_up: None,
        has_right_label_dynamic_primary_command: None,
        has_non_labeled_dynamic_primary_command: None,
        on_unloaded: None,
    };
}

fn overrides<T>(bar: &DependencyObject, pick: impl Fn(&AppBarOverrides) -> Option<T>) -> Option<T> {
    bar.class().overrides_chain::<AppBarOverrides>().find_map(pick)
}

pub(crate) static APP_BAR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBAR),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_app_bar),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(app_bar_property_changed),
    for_each_child: Some(content_control_for_each_child),
    measure_override: Some(app_bar_measure),
    arrange_override: Some(app_bar_arrange),
    drain_class_data: Some(app_bar_drain_class_data),
    on_apply_template: Some(app_bar_on_apply_template),
    on_create_automation_peer: Some(app_bar_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// Per-AppBar state (the `AppBar_Partial.h` members).
#[derive(Default)]
pub(crate) struct AppBarData {
    layout_root: Option<Weak<DependencyObject>>,
    /// `m_tpContentRoot` and its `SizeChanged` handler.
    content_root: Option<(Weak<DependencyObject>, HandlerToken)>,
    expand_button: Option<(Weak<DependencyObject>, HandlerToken)>,
    display_modes_state_group: Option<(Weak<DependencyObject>, HandlerToken)>,
    /// `m_isChangingOpenedState`.
    is_changing_opened_state: bool,
    /// `m_openedWithExpandButton`.
    pub(crate) opened_with_expand_button: bool,
    /// `m_hasUpdatedTemplateSettings`.
    has_updated_template_settings: bool,
    min_compact_height: f64,
    compact_height: f64,
    minimal_height: f64,
    content_height: f64,
    /// A subclass's own state (`CommandBar`'s collections).
    pub(crate) sub: Option<Box<dyn Any>>,
}

/// Runs `f` on the AppBar state; no callout may run inside `f` (ADR 0003).
pub(crate) fn with_data<R>(bar: &DependencyObject, f: impl FnOnce(&mut AppBarData) -> R) -> Option<R> {
    bar.class_data_mut::<ControlData, _>(|data| {
        data.extra.as_mut().and_then(|extra| extra.downcast_mut::<AppBarData>()).map(f)
    })
    .flatten()
}

/// The subclass state `T` (`AppBarData::sub`); no callout may run inside `f`.
pub(crate) fn with_sub_data<T: 'static, R>(bar: &DependencyObject, f: impl FnOnce(&mut T) -> R) -> Option<R> {
    with_data(bar, |data| data.sub.as_mut().and_then(|sub| sub.downcast_mut::<T>()).map(f)).flatten()
}

pub(crate) fn is_app_bar(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_APPBAR), object.type_index())
}

fn create_app_bar(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_app_bar_with(type_index, &APP_BAR_VTABLE, None)
}

/// `AppBar::PrepareState` (AppBar_Partial.cpp:94-111) for `vtable`'s class, with the subclass
/// state `sub`.
pub(crate) fn create_app_bar_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
    sub: Option<Box<dyn Any>>,
) -> Strong<DependencyObject> {
    let bar = create_control_with(type_index, vtable);
    bar.class_data_mut::<ControlData, _>(|data| data.extra = Some(Box::new(AppBarData { sub, ..AppBarData::default() })));
    let settings = AppBarTemplateSettings::create();
    // `put_TemplateSettings` is internal; the property is read-only to the app.
    let _ = bar.set_value_internal(PropertyIndex(PROP_APPBAR_TEMPLATESETTINGS), Value::Object(settings));
    for (event, handler) in [
        (FrameworkElement::LOADED, on_loaded as events::RoutedEventHandlerFn),
        (FrameworkElement::UNLOADED, on_unloaded as events::RoutedEventHandlerFn),
        (FrameworkElement::SIZE_CHANGED, on_size_changed as events::RoutedEventHandlerFn),
        (EventIndex(EVENT_UIELEMENT_KEYDOWN), on_key_down as events::RoutedEventHandlerFn),
        (EventIndex(EVENT_UIELEMENT_POINTERPRESSED), on_pointer_pressed as events::RoutedEventHandlerFn),
    ] {
        events::add_framework_handler_record(&bar, event, handler, std::ptr::null_mut(), None, false);
    }
    bar
}

pub(crate) fn app_bar_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    detach_template_handlers(object);
    control_drain_class_data(object, out);
}

fn sender_bar(sender: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(sender).upgrade()
}

fn flag(bar: &DependencyObject, property: u32) -> bool {
    matches!(bar.get_value(PropertyIndex(property)), Value::Bool(true))
}

/// `IsOpen`.
pub(crate) fn is_open(bar: &DependencyObject) -> bool {
    flag(bar, PROP_APPBAR_ISOPEN)
}

pub(crate) fn put_is_open(bar: &DependencyObject, open: bool) {
    // IsOpen accepts every bool; the set cannot fail validation.
    let _ = bar.set_value(PropertyIndex(PROP_APPBAR_ISOPEN), Value::Bool(open));
}

/// `ClosedDisplayMode`.
pub(crate) fn closed_display_mode(bar: &DependencyObject) -> i64 {
    match bar.get_value(PropertyIndex(PROP_APPBAR_CLOSEDDISPLAYMODE)) {
        Value::Enum(mode) => mode,
        _ => CLOSED_DISPLAY_MODE_COMPACT,
    }
}

/// `AppBar.TemplateSettings`.
pub(crate) fn template_settings(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match bar.get_value(PropertyIndex(PROP_APPBAR_TEMPLATESETTINGS)) {
        Value::Object(settings) => Some(settings),
        _ => None,
    }
}

pub(crate) fn content_root(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(bar, |data| data.content_root.as_ref().and_then(|(root, _)| root.upgrade())).flatten()
}

pub(crate) fn expand_button(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(bar, |data| data.expand_button.as_ref().and_then(|(button, _)| button.upgrade())).flatten()
}

pub(crate) fn content_height(bar: &DependencyObject) -> f64 {
    with_data(bar, |data| data.content_height).unwrap_or(0.0)
}

pub(crate) fn compact_height(bar: &DependencyObject) -> f64 {
    with_data(bar, |data| data.compact_height).unwrap_or(0.0)
}

/// `OnLoaded` (AppBar_Partial.cpp:113-166): an AppBar loaded open re-runs the open path.
extern "C" fn on_loaded(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(bar) = sender_bar(sender) else { return };
    if is_open(&bar) {
        on_is_open_changed(&bar, true);
    }
    update_visual_state(&bar, true);
}

/// `OnUnloaded` (AppBar_Partial.cpp:168-196, inline: nothing of AppBar's own to tear down),
/// then the subclass's.
extern "C" fn on_unloaded(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(bar) = sender_bar(sender) else { return };
    if let Some(hook) = overrides(&bar, |table| table.on_unloaded) {
        hook(&bar);
    }
}

/// `OnSizeChanged` (AppBar_Partial.cpp:209-222).
extern "C" fn on_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(bar) = sender_bar(sender) else { return };
    refresh_content_height(&bar);
    update_template_settings(&bar);
}

/// `OnContentRootSizeChanged` (AppBar_Partial.cpp:790-803): the content of an open bar grows
/// (labels below the icons), while the bar keeps its closed height.
extern "C" fn on_content_root_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(bar) = namescope_templated_parent(sender).filter(|bar| is_app_bar(bar)) else { return };
    if refresh_content_height(&bar) {
        update_template_settings(&bar);
    }
}

/// `RefreshContentHeight` (AppBar_Partial.cpp:1566-1589): the `ContentRoot` part's actual height.
pub(crate) fn refresh_content_height(bar: &DependencyObject) -> bool {
    let Some(root) = content_root(bar) else { return false };
    set_content_height(bar, UIElement::render_size(&root).height as f64)
}

/// Returns whether the height changed.
fn set_content_height(bar: &DependencyObject, height: f64) -> bool {
    with_data(bar, |data| std::mem::replace(&mut data.content_height, height) != height).unwrap_or(false)
}

/// `OnPropertyChanged2` (AppBar_Partial.cpp:224-300).
fn app_bar_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(bar) = Weak::from_ref(object).upgrade() else { return };
    match change.property.0 {
        PROP_APPBAR_ISOPEN => {
            let open = matches!(change.new_value, Value::Bool(true));
            on_is_open_changed(&bar, open);
            app_bar_automation_peer::on_is_open_changed_for_automation(&bar, &change.old_value, &change.new_value);
            update_visual_state(&bar, true);
        }
        PROP_APPBAR_CLOSEDDISPLAYMODE => {
            UIElement::invalidate_measure(&bar);
            update_visual_state(&bar, true);
        }
        PROP_CONTROL_ISENABLED => update_visual_state(&bar, true),
        _ => {}
    }
}

fn lookup_double(bar: &DependencyObject, key: &str) -> Option<f64> {
    let theme = if FrameworkElement::actual_theme(bar) == ELEMENT_THEME_DARK { Theme::Dark } else { Theme::Light };
    match uno_styling::resource_resolver::lookup(bar, &ResourceKey::string(key), theme, false) {
        Some(Value::F64(value)) => Some(value),
        _ => None,
    }
}

fn detach_template_handlers(bar: &DependencyObject) {
    let Some((content_root, expand, group)) = with_data(bar, |data| {
        (data.content_root.take(), data.expand_button.take(), data.display_modes_state_group.take())
    }) else {
        return;
    };
    for (part, token) in [content_root, expand].into_iter().flatten() {
        if let Some(part) = part.upgrade() {
            events::remove_handler_record(&part, token);
        }
    }
    if let Some((group, token)) = group
        && let Some(group) = group.upgrade()
    {
        VisualStateGroup::remove_handler(&group, token);
    }
}

/// `OnApplyTemplate` (AppBar_Partial.cpp:314-475).
pub(crate) fn app_bar_on_apply_template(bar: &Strong<DependencyObject>) {
    detach_template_handlers(bar);
    let layout_root = Control::get_template_child(bar, "LayoutRoot");
    let content_root = Control::get_template_child(bar, "ContentRoot").map(|root| {
        let token = events::add_framework_handler_record(
            &root,
            FrameworkElement::SIZE_CHANGED,
            on_content_root_size_changed,
            std::ptr::null_mut(),
            None,
            false,
        );
        (root.downgrade(), token)
    });
    let expand_button = Control::get_template_child(bar, "ExpandButton")
        .or_else(|| Control::get_template_child(bar, "MoreButton"))
        .filter(|button| is_assignable_from(TypeIndex(uno_meta::tables::TYPE_BUTTONBASE), button.type_index()));
    let expand = expand_button.map(|button| {
        let token = events::add_framework_handler_record(
            &button,
            EventIndex(EVENT_BUTTONBASE_CLICK),
            on_expand_button_click,
            std::ptr::null_mut(),
            None,
            false,
        );
        (button.downgrade(), token)
    });
    with_data(bar, |data| {
        data.layout_root = layout_root.as_ref().map(Strong::downgrade);
        data.content_root = content_root;
        data.expand_button = expand;
    });
    // The compact and minimal heights (Uno AppBar.Partial.cs:326-327 resolves the theme
    // resources from the top level, as the template's own dictionary rarely carries them).
    if let Some(compact) = lookup_double(bar, "AppBarThemeCompactHeight") {
        with_data(bar, |data| {
            data.compact_height = compact;
            data.min_compact_height = compact;
        });
    }
    if let Some(minimal) = lookup_double(bar, "AppBarThemeMinimalHeight") {
        with_data(bar, |data| data.minimal_height = minimal);
    }
    try_query_display_modes_states_group(bar);
}

/// `TryQueryDisplayModesStatesGroup` (AppBar_Partial.cpp:1896-1912): find the group and listen
/// for its state changes.
fn try_query_display_modes_states_group(bar: &Strong<DependencyObject>) {
    if with_data(bar, |data| data.display_modes_state_group.is_some()).unwrap_or(true) {
        return;
    }
    let Some(group) =
        Control::get_template_child(bar, "DisplayModeStates").filter(|part| VisualStateGroup::is_visual_state_group(part))
    else {
        return;
    };
    let id = next_listener_id();
    LISTENERS.with(|listeners| listeners.borrow_mut().push((id, bar.downgrade())));
    let token = crate::event_manager::add_handler_record(
        &group,
        EventIndex(EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED),
        on_display_modes_state_changed,
        listener_ctx(id),
        Some(release_listener),
        false,
    );
    with_data(bar, |data| data.display_modes_state_group = Some((group.downgrade(), token)));
}

thread_local! {
    static LISTENERS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LISTENER: Cell<u64> = const { Cell::new(1) };
}

fn next_listener_id() -> u64 {
    NEXT_LISTENER.with(|next| next.replace(next.get() + 1))
}

fn listener_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

extern "C" fn release_listener(ctx: *mut c_void) {
    let id = ctx.addr() as u64;
    let _ = LISTENERS.try_with(|listeners| listeners.borrow_mut().retain(|(listener, _)| *listener != id));
}

/// `OnDisplayModesStateChanged` (AppBar_Partial.cpp:1231-1255).
extern "C" fn on_display_modes_state_changed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let id = ctx.addr() as u64;
    let bar = LISTENERS.with(|listeners| {
        listeners.borrow().iter().find(|(listener, _)| *listener == id).and_then(|(_, bar)| bar.upgrade())
    });
    let Some(bar) = bar else { return };
    let changing = with_data(&bar, |data| std::mem::replace(&mut data.is_changing_opened_state, false)).unwrap_or(false);
    if changing {
        raise_opened_or_closed(&bar);
    }
}

fn raise_opened_or_closed(bar: &Strong<DependencyObject>) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(bar.clone()));
    if is_open(bar) {
        on_opened(bar, &mut args);
    } else {
        on_closed(bar, &mut args);
    }
}

/// `MeasureOverride` (AppBar_Partial.cpp:477-543), inline mode.
pub(crate) fn app_bar_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let mut desired = CONTENT_CONTROL_VTABLE.find_measure_override().map_or_else(SizeF::default, |base| base(element, available));
    match closed_display_mode(element) {
        CLOSED_DISPLAY_MODE_COMPACT => {
            let old = compact_height(element);
            let dynamic = overrides(element, |table| table.has_right_label_dynamic_primary_command)
                .is_some_and(|hook| hook(element))
                || overrides(element, |table| table.has_non_labeled_dynamic_primary_command).is_some_and(|hook| hook(element));
            let open = is_open(element);
            with_data(element, |data| {
                if dynamic {
                    if !open {
                        data.compact_height = data.min_compact_height.max(desired.height as f64);
                    }
                } else {
                    data.compact_height = data.min_compact_height;
                }
            });
            let new = compact_height(element);
            if old != new
                && let Some(bar) = Weak::from_ref(element).upgrade()
            {
                update_template_settings(&bar);
            }
            desired.height = new as f32;
        }
        CLOSED_DISPLAY_MODE_MINIMAL => {
            desired.height = with_data(element, |data| data.minimal_height).unwrap_or(0.0) as f32;
        }
        _ => desired.height = 0.0,
    }
    desired
}

/// `ArrangeOverride` (AppBar_Partial.cpp:545-563): the template is arranged at its full desired
/// height (the open bar overflows the closed height), and the bar reports the arranged height.
pub(crate) fn app_bar_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let layout_height = with_data(element, |data| data.layout_root.as_ref().and_then(Weak::upgrade))
        .flatten()
        .map_or(final_size.height, |root| UIElement::desired_size(&root).height);
    let inner = RectF { height: layout_height, ..final_size };
    let mut size = CONTENT_CONTROL_VTABLE.find_arrange_override().map_or(SizeF { width: inner.width, height: inner.height }, |base| base(element, inner));
    size.height = final_size.height;
    size
}

/// `OnIsOpenChanged` (AppBar_Partial.cpp:977-1053), inline branch.
fn on_is_open_changed(bar: &Strong<DependencyObject>, open: bool) {
    if !crate::live_tree::is_live(bar) {
        return;
    }
    with_data(bar, |data| data.is_changing_opened_state = true);
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(bar.clone()));
    if open {
        on_opening(bar, &mut args);
    } else {
        on_closing(bar, &mut args);
    }
    try_query_display_modes_states_group(bar);
    let has_group = with_data(bar, |data| data.display_modes_state_group.is_some()).unwrap_or(false);
    if !has_group {
        with_data(bar, |data| data.is_changing_opened_state = false);
        if open {
            on_opened(bar, &mut args);
        } else {
            on_closed(bar, &mut args);
        }
    }
}

fn raise(bar: &Strong<DependencyObject>, event: u32, args: &mut RoutedEventArgs) {
    events::raise_direct_event(bar, EventIndex(event), args);
}

fn on_opening(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    match overrides(bar, |table| table.on_opening) {
        Some(hook) => hook(bar, args),
        None => on_opening_base(bar, args),
    }
}

fn on_closing(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    match overrides(bar, |table| table.on_closing) {
        Some(hook) => hook(bar, args),
        None => on_closing_base(bar, args),
    }
}

fn on_closed(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    match overrides(bar, |table| table.on_closed) {
        Some(hook) => hook(bar, args),
        None => on_closed_base(bar, args),
    }
}

/// `OnOpeningImpl` (AppBar_Partial.cpp:566-650), inline branch: raises `Opening`.
pub(crate) fn on_opening_base(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    raise(bar, EVENT_APPBAR_OPENING, args);
}

/// `OnOpenedImpl` (AppBar_Partial.cpp:652-666): raises `Opened`.
fn on_opened(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    raise(bar, EVENT_APPBAR_OPENED, args);
}

/// `OnClosingImpl` (AppBar_Partial.cpp:668-713), inline branch: raises `Closing`.
pub(crate) fn on_closing_base(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    with_data(bar, |data| data.opened_with_expand_button = false);
    raise(bar, EVENT_APPBAR_CLOSING, args);
}

/// `OnClosedImpl` (AppBar_Partial.cpp:715-731): raises `Closed`.
pub(crate) fn on_closed_base(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    raise(bar, EVENT_APPBAR_CLOSED, args);
}

/// The height that `ContentRoot` gets in the next layout, for a decision before it.
pub(crate) fn measure_content_height(bar: &Strong<DependencyObject>) {
    let Some(root) = content_root(bar) else { return };
    UIElement::measure(&root, SizeF { width: UIElement::render_size(bar).width, height: f32::INFINITY });
    set_content_height(bar, UIElement::desired_size(&root).height as f64);
}

/// `UpdateVisualState` -> the class's `ChangeVisualState`.
pub(crate) fn update_visual_state(bar: &Strong<DependencyObject>, use_transitions: bool) {
    match overrides(bar, |table| table.change_visual_state) {
        Some(hook) => hook(bar, use_transitions),
        None => change_visual_state_base(bar, use_transitions),
    }
}

/// `ChangeVisualState` (AppBar_Partial.cpp:818-870), inline mode.
pub(crate) fn change_visual_state_base(bar: &Strong<DependencyObject>, use_transitions: bool) {
    let enabled = !matches!(bar.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false));
    let open = is_open(bar);
    let should_open_up = open && get_should_open_up(bar);
    VisualStateManager::go_to_state(bar, if enabled { "Normal" } else { "Disabled" }, use_transitions);
    VisualStateManager::go_to_state(bar, "Undocked", use_transitions);
    let mode = closed_display_mode(bar).clamp(0, 2) as usize;
    let state = DISPLAY_MODE_VISUAL_STATE_TABLE[mode][usize::from(should_open_up)][usize::from(open)];
    VisualStateManager::go_to_state(bar, state, use_transitions);
}

/// `UpdateTemplateSettings`: the class's override, else AppBar's.
pub(crate) fn update_template_settings(bar: &Strong<DependencyObject>) {
    match overrides(bar, |table| table.update_template_settings) {
        Some(hook) => hook(bar),
        None => update_template_settings_base(bar),
    }
}

/// `UpdateTemplateSettings` (AppBar_Partial.cpp:1257-1377). From the second call on, the storyboard
/// of the current display-mode state skips to its end again, because it holds the bound values it
/// read when it ended.
pub(crate) fn update_template_settings_base(bar: &Strong<DependencyObject>) {
    let Some(settings) = template_settings(bar) else { return };
    let width = UIElement::render_size(bar).width as f64;
    let Some((content, compact, minimal)) =
        with_data(bar, |data| (data.content_height, data.compact_height, data.minimal_height))
    else {
        return;
    };
    AppBarTemplateSettings::update(&settings, width, content, compact, minimal);
    if !with_data(bar, |data| std::mem::replace(&mut data.has_updated_template_settings, true)).unwrap_or(false) {
        return;
    }
    try_query_display_modes_states_group(bar);
    let storyboard = with_data(bar, |data| data.display_modes_state_group.as_ref().and_then(|(group, _)| group.upgrade()))
        .flatten()
        .and_then(|group| VisualStateGroup::current_state(&group))
        .and_then(|state| crate::VisualState::storyboard(&state));
    if let Some(storyboard) = storyboard {
        let _ = uno_anim::Storyboard::skip_to_fill(&storyboard);
    }
}

/// `GetShouldOpenUp`: the class's override, else `HasSpaceForAppBarToOpenDown`.
pub(crate) fn get_should_open_up(bar: &Strong<DependencyObject>) -> bool {
    match overrides(bar, |table| table.get_should_open_up) {
        Some(hook) => hook(bar),
        None => !has_space_for_app_bar_to_open_down(bar),
    }
}

/// `HasSpaceForAppBarToOpenDown` (AppBar_Partial.cpp:1422-1457): the bottom of the expanded bar
/// fits in the root's layout bounds. It may exceed them by one pixel, for the rounding.
pub(crate) fn has_space_for_app_bar_to_open_down(bar: &Strong<DependencyObject>) -> bool {
    has_space_to_open_down(bar, content_height(bar), 1.0)
}

/// Whether the point `height` below the top of the bar is at most `tolerance` below the root's
/// layout bounds.
pub(crate) fn has_space_to_open_down(bar: &Strong<DependencyObject>, height: f64, tolerance: f64) -> bool {
    let Some(root) = crate::content_root::root_state_for_element(bar) else { return true };
    let m = UIElement::transform_to_visual(bar, None);
    let bottom = m.m22 * height + m.offset_y;
    bottom <= root.size().height as f64 + tolerance
}

/// `OnPointerPressed` (AppBar_Partial.cpp:872-906).
extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(bar) = sender_bar(sender) else { return };
    if is_open(&bar) {
        if !flag(&bar, PROP_APPBAR_ISSTICKY) {
            args.set_handled(true);
        }
    } else if closed_display_mode(&bar) == CLOSED_DISPLAY_MODE_MINIMAL {
        put_is_open(&bar, true);
        args.set_handled(true);
    }
}

/// `OnKeyDown` (AppBar_Partial.cpp:1119-1189), inline branch: Escape closes a non-sticky bar.
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(bar) = sender_bar(sender) else { return };
    if args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::key) == Some(VK_ESCAPE) {
        let dismissed = try_dismiss_inline_app_bar(&bar);
        args.set_handled(dismissed);
    }
}

/// `TryDismissInlineAppBar` (AppBar_Partial.cpp:1468-1489).
pub(crate) fn try_dismiss_inline_app_bar(bar: &Strong<DependencyObject>) -> bool {
    if flag(bar, PROP_APPBAR_ISSTICKY) || !is_open(bar) {
        return false;
    }
    put_is_open(bar, false);
    true
}

/// `OnExpandButtonClick` (AppBar_Partial.cpp:1215-1229).
extern "C" fn on_expand_button_click(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(button) = sender_bar(sender) else { return };
    let Some(bar) = namescope_templated_parent(&button).filter(|bar| is_app_bar(bar)) else { return };
    let open = is_open(&bar);
    if !open {
        with_data(&bar, |data| data.opened_with_expand_button = true);
    }
    put_is_open(&bar, !open);
}

fn namescope_templated_parent(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    uno_props::namescope::templated_parent(element)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.AppBar`.
pub struct AppBar;

impl AppBar {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &APP_BAR_VTABLE
    }

    /// Creates an AppBar (`new AppBar()`).
    pub fn create() -> Strong<DependencyObject> {
        create_app_bar(TypeIndex(TYPE_APPBAR))
    }

    /// `IsOpen`.
    pub fn is_open(bar: &DependencyObject) -> bool {
        is_open(bar)
    }

    /// Sets `IsOpen`.
    pub fn set_is_open(bar: &DependencyObject, open: bool) -> Result<(), PropertyError> {
        bar.set_value(PropertyIndex(PROP_APPBAR_ISOPEN), Value::Bool(open))
    }

    /// `IsSticky`.
    pub fn is_sticky(bar: &DependencyObject) -> bool {
        flag(bar, PROP_APPBAR_ISSTICKY)
    }

    /// Sets `IsSticky`.
    pub fn set_is_sticky(bar: &DependencyObject, sticky: bool) -> Result<(), PropertyError> {
        bar.set_value(PropertyIndex(PROP_APPBAR_ISSTICKY), Value::Bool(sticky))
    }

    /// `ClosedDisplayMode` (`CLOSED_DISPLAY_MODE_*`).
    pub fn closed_display_mode(bar: &DependencyObject) -> i64 {
        closed_display_mode(bar)
    }

    /// Sets `ClosedDisplayMode`.
    pub fn set_closed_display_mode(bar: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
        bar.set_value(PropertyIndex(PROP_APPBAR_CLOSEDDISPLAYMODE), Value::Enum(mode))
    }

    /// `TemplateSettings`.
    pub fn template_settings(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        template_settings(bar)
    }
}
