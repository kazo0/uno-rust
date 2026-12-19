//! `Microsoft.UI.Xaml.Controls.Frame`: page navigation, events and page override dispatch
//! (APP-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Frame_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/NavigationHelpers.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Frame/Frame.partial.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Frame
//!
//! `Frame` derives `ContentControl`. `Frame::navigate` validates that the type is assignable to
//! `Page`, activates it through `activation::activate_type` (a host-registered foreign subclass
//! vtable runs its own `PageOverrides`), and follows WinUI's order (`Frame_Partial.cpp`):
//!
//! 1. `Navigating` is raised (cancellable); a cancellation raises `NavigationStopped` and leaves
//!    the current content alone. The current page's `OnNavigatingFrom` runs next (after the
//!    event) and may also cancel.
//! 2. The new page is activated, `Page.Frame` and the page descriptor are set, and `Content`
//!    becomes the new page. With the navigation stack enabled, `CommitNavigation` updates
//!    `SourcePageType`/`CurrentSourcePageType`, `CanGoBack`/`CanGoForward`, `BackStackDepth` and
//!    the back/forward stacks (task 2's `NavigationHistory`).
//! 3. `Navigated` is raised, then the old page's `OnNavigatedFrom`, then the new page's
//!    `OnNavigatedTo` (`When_NavigatingBetweenPages` pins that order).
//!
//! A failure while changing content raises `NavigationFailed` with a `NavigationFailedEventArgs`
//! payload; an unhandled failure restores the previous content and returns the error, a handled
//! one restores the content and returns `Ok(false)` (navigation did not happen).
//!
//! Re-entrant navigation (calling `Navigate`/`GoBack` from a `Navigating`/`Navigated` handler or
//! a page override) is ignored and returns `Ok(false)`, as WinUI's `m_isInNavigate` guard does
//! (Frame_Partial.cpp:243-247). No `FrameData` borrow is held across any handler, override or
//! activation call (ADR 0003, T-07-07).
//!
//! `Frame` has no automation peer (`Frame_Partial.cpp` does not override
//! `OnCreateAutomationPeer`; `FrameworkElement_partial.cpp:1468` yields no peer without an
//! `AutomationPeerFactoryIndex`), so the `on_create_automation_peer` slot stays empty and a peer
//! walk from the window root descends through the frame and its page to the content's peers.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, type_info};
use uno_meta::tables::{
    EVENT_FRAME_NAVIGATED, EVENT_FRAME_NAVIGATING, EVENT_FRAME_NAVIGATIONFAILED,
    EVENT_FRAME_NAVIGATIONSTOPPED, PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTCONTROL_CONTENTTEMPLATE,
    PROP_CONTENTCONTROL_CONTENTTRANSITIONS, PROP_CONTENTPRESENTER_BACKGROUND,
    PROP_CONTENTPRESENTER_BORDERBRUSH, PROP_CONTENTPRESENTER_BORDERTHICKNESS,
    PROP_CONTENTPRESENTER_CONTENT, PROP_CONTENTPRESENTER_CONTENTTEMPLATE,
    PROP_CONTENTPRESENTER_CONTENTTRANSITIONS, PROP_CONTENTPRESENTER_CORNERRADIUS,
    PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT, PROP_CONTENTPRESENTER_PADDING,
    PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT, PROP_CONTROL_BACKGROUND,
    PROP_CONTROL_BORDERBRUSH, PROP_CONTROL_BORDERTHICKNESS, PROP_CONTROL_CORNERRADIUS,
    PROP_CONTROL_HORIZONTALCONTENTALIGNMENT, PROP_CONTROL_PADDING, PROP_CONTROL_TEMPLATE,
    PROP_CONTROL_VERTICALCONTENTALIGNMENT, PROP_UIELEMENT_ISTABSTOP, TYPE_FRAME, TYPE_PAGE,
};
use uno_props::events::raise_direct_event;
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value,
};
use uno_styling::{ResourceKey, Setter, SetterBaseCollection, Style};

use crate::activation::{ActivationError, activate_type};
use crate::content_control::{
    CONTENT_CONTROL_VTABLE, ContentControl, content_control_for_each_child,
    content_control_validate_set,
};
use crate::control::{ControlData, control_drain_class_data, create_control_with};
use crate::content_presenter::ContentPresenter;
use crate::control_template::ControlTemplate;
use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::navigation::{
    NavigatingCancelEventArgs, NavigationEventArgs, NavigationFailedEventArgs, NavigationMode,
};
use crate::page::{self, Page};

/// `E_FAIL` as the `NavigationFailedEventArgs.Exception` code for a failed content change.
const E_FAIL: i32 = 0x8000_4005u32 as i32;

/// Why a Frame navigation operation did not succeed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationError {
    /// The type is not assignable to `Page` (`PageStackEntry` / `Frame` reject non-page types).
    NotAPage,
    /// No API-model type has that name.
    UnknownType,
    /// Activation of the page type failed (`activation::activate_type`).
    Activation(ActivationError),
    /// `GoBack` with an empty back stack (WinUI returns a failure code from `GoBack`).
    CannotGoBack,
    /// `GoForward` with an empty forward stack.
    CannotGoForward,
    /// A malformed, truncated, unknown-type or oversized navigation state string.
    InvalidState,
    /// `GetNavigationState` was asked to serialize a parameter type WinUI does not accept.
    UnsupportedParameter,
    /// The frame's content is not a `Page` when `GetNavigationState` needs it to be.
    ContentNotAPage,
    /// A frame property write failed.
    Property(PropertyError),
}

/// One pending or current navigation (task 1: replaced by `PageStackEntry` in task 2).
#[derive(Clone)]
struct Entry {
    source_page_type: TypeIndex,
    parameter: Value,
    transition_info: Option<Strong<DependencyObject>>,
    descriptor: String,
}

/// Frame state (`CFrame` members).
struct FrameData {
    pending: Option<Entry>,
    current: Option<Entry>,
    navigation_mode: NavigationMode,
    is_navigation_pending: bool,
    is_in_navigate: bool,
    is_navigation_from_method: bool,
    /// `SourcePageType` / `CurrentSourcePageType` (the model's `TypeName` is not a `Value`, so
    /// both live in class data, RESEARCH Pitfall 7).
    source_page_type: Option<TypeIndex>,
    current_source_page_type: Option<TypeIndex>,
}

impl FrameData {
    fn new() -> FrameData {
        FrameData {
            pending: None,
            current: None,
            navigation_mode: NavigationMode::New,
            is_navigation_pending: false,
            is_in_navigate: false,
            is_navigation_from_method: false,
            source_page_type: None,
            current_source_page_type: None,
        }
    }
}

pub(crate) static FRAME_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAME),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_frame),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(frame_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(frame_drain_class_data),
    ..ClassVTable::EMPTY
};

fn create_frame(type_index: TypeIndex) -> Strong<DependencyObject> {
    ensure_frame_default_style();
    let frame = create_control_with(type_index, &FRAME_VTABLE);
    frame.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(Rc::new(RefCell::new(FrameData::new()))));
    });
    frame
}

fn frame_data(frame: &DependencyObject) -> Option<Rc<RefCell<FrameData>>> {
    frame.class_data::<ControlData, _>(|data| {
        data.extra
            .as_ref()?
            .downcast_ref::<Rc<RefCell<FrameData>>>()
            .map(Rc::clone)
    })?
}

fn frame_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let _ = change;
}

fn frame_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    control_drain_class_data(object, out);
    let extra = object.class_data_mut::<ControlData, _>(|data| data.extra.take()).flatten();
    if let Some(extra) = extra
        && let Ok(rc) = extra.downcast::<Rc<RefCell<FrameData>>>()
        && let Ok(data) = Rc::try_unwrap(*rc)
    {
        let data = data.into_inner();
        for entry in [data.pending, data.current].into_iter().flatten() {
            if let Some(transition) = entry.transition_info {
                out.push(transition);
            }
        }
    }
}

thread_local! {
    static FRAME_STYLE_REGISTERED: Cell<bool> = const { Cell::new(false) };
}

/// Registers the code-built `Frame` default style (`generic.xaml:11929-11950`) in the framework
/// generic dictionary, once per thread: `HorizontalContentAlignment=Stretch`, `IsTabStop=False`,
/// `VerticalContentAlignment=Stretch`, and a `ControlTemplate` holding one `ContentPresenter`
/// bound to the control's content properties. The Fluent theme corpus carries no Frame style
/// (WinUI ships it in `generic.xaml`), so the template-contract suite resolves this entry.
fn ensure_frame_default_style() {
    if FRAME_STYLE_REGISTERED.with(|flag| flag.replace(true)) {
        return;
    }
    let style = Style::create_for_target(TypeIndex(TYPE_FRAME));
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_FRAME),
        TemplateFactory::new(frame_default_template),
    );
    let setters = Style::setters(&style);
    for (property, value) in [
        (
            PROP_CONTROL_HORIZONTALCONTENTALIGNMENT,
            Value::Enum(ALIGNMENT_STRETCH),
        ),
        (PROP_UIELEMENT_ISTABSTOP, Value::Bool(false)),
        (
            PROP_CONTROL_VERTICALCONTENTALIGNMENT,
            Value::Enum(ALIGNMENT_STRETCH),
        ),
        (PROP_CONTROL_TEMPLATE, Value::Object(template)),
    ] {
        let setter = Setter::create_with(PropertyIndex(property), value);
        let _ = SetterBaseCollection::add(&setters, &setter);
    }
    uno_styling::ResourceDictionary::insert(
        &uno_styling::framework_generic(),
        ResourceKey::type_key(TypeIndex(TYPE_FRAME)),
        Value::Object(style),
    );
}

/// `HorizontalAlignment.Stretch` / `VerticalAlignment.Stretch` (3).
const ALIGNMENT_STRETCH: i64 = 3;

/// The `Frame` default template (`generic.xaml:11935-11947`): one `ContentPresenter` bound to
/// the content and border properties.
fn frame_default_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = ContentPresenter::create();
    for (target, source) in [
        (PROP_CONTENTPRESENTER_CONTENT, PROP_CONTENTCONTROL_CONTENT),
        (PROP_CONTENTPRESENTER_BACKGROUND, PROP_CONTROL_BACKGROUND),
        (PROP_CONTENTPRESENTER_BORDERBRUSH, PROP_CONTROL_BORDERBRUSH),
        (
            PROP_CONTENTPRESENTER_BORDERTHICKNESS,
            PROP_CONTROL_BORDERTHICKNESS,
        ),
        (PROP_CONTENTPRESENTER_CORNERRADIUS, PROP_CONTROL_CORNERRADIUS),
        (
            PROP_CONTENTPRESENTER_CONTENTTEMPLATE,
            PROP_CONTENTCONTROL_CONTENTTEMPLATE,
        ),
        (
            PROP_CONTENTPRESENTER_CONTENTTRANSITIONS,
            PROP_CONTENTCONTROL_CONTENTTRANSITIONS,
        ),
        (PROP_CONTENTPRESENTER_PADDING, PROP_CONTROL_PADDING),
        (
            PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT,
            PROP_CONTROL_HORIZONTALCONTENTALIGNMENT,
        ),
        (
            PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT,
            PROP_CONTROL_VERTICALCONTENTALIGNMENT,
        ),
    ] {
        cx.template_bind(&presenter, PropertyIndex(target), PropertyIndex(source));
    }
    presenter
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Frame`.
pub struct Frame;

impl Frame {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FRAME_VTABLE
    }

    /// Creates an empty Frame.
    pub fn create() -> Strong<DependencyObject> {
        create_frame(TypeIndex(TYPE_FRAME))
    }

    /// `Frame.Content` (the current page or `Value::Null`).
    pub fn content(frame: &DependencyObject) -> Value {
        ContentControl::content(frame)
    }

    /// `Frame.SourcePageType`.
    pub fn source_page_type(frame: &DependencyObject) -> Option<TypeIndex> {
        frame_data(frame).and_then(|data| data.borrow().source_page_type)
    }

    /// `Frame.CurrentSourcePageType`.
    pub fn current_source_page_type(frame: &DependencyObject) -> Option<TypeIndex> {
        frame_data(frame).and_then(|data| data.borrow().current_source_page_type)
    }

    /// `Frame.Navigate(sourcePageType, parameter)`: navigates to a new page of `page_type`
    /// (`Frame_Partial.cpp:310-333`). Returns `Ok(false)` when the call is ignored because a
    /// navigation is already running; `Ok(true)` when the navigation ran or was canceled.
    pub fn navigate(
        frame: &Strong<DependencyObject>,
        page_type: TypeIndex,
        parameter: Option<Value>,
    ) -> Result<bool, NavigationError> {
        Frame::navigate_with_transition_info(frame, page_type, parameter, None)
    }

    /// `Frame.Navigate(sourcePageType, parameter, infoOverride)`
    /// (`Frame_Partial.cpp:335-380`).
    pub fn navigate_with_transition_info(
        frame: &Strong<DependencyObject>,
        page_type: TypeIndex,
        parameter: Option<Value>,
        transition_info: Option<Strong<DependencyObject>>,
    ) -> Result<bool, NavigationError> {
        if !begin_navigation(frame) {
            return Ok(false);
        }
        let result = navigate_inner(frame, page_type, parameter, transition_info);
        end_navigation(frame);
        result
    }
}

/// Marks the frame as navigating; returns `false` when a navigation is already running
/// (`m_isInNavigate`, Frame_Partial.cpp:243-247, 353-357).
fn begin_navigation(frame: &DependencyObject) -> bool {
    let Some(data) = frame_data(frame) else {
        return false;
    };
    let mut data = data.borrow_mut();
    if data.is_in_navigate {
        return false;
    }
    data.is_in_navigate = true;
    true
}

fn end_navigation(frame: &DependencyObject) {
    if let Some(data) = frame_data(frame) {
        let mut data = data.borrow_mut();
        data.is_in_navigate = false;
        data.is_navigation_from_method = false;
    }
}

fn navigate_inner(
    frame: &Strong<DependencyObject>,
    page_type: TypeIndex,
    parameter: Option<Value>,
    transition_info: Option<Strong<DependencyObject>>,
) -> Result<bool, NavigationError> {
    let Some(info) = type_info(page_type) else {
        return Err(NavigationError::UnknownType);
    };
    if !is_assignable_from(TypeIndex(TYPE_PAGE), page_type) {
        return Err(NavigationError::NotAPage);
    }
    let descriptor = info.name().to_string();
    let entry = Entry {
        source_page_type: page_type,
        parameter: parameter.unwrap_or(Value::Null),
        transition_info,
        descriptor,
    };
    if let Some(data) = frame_data(frame) {
        let mut data = data.borrow_mut();
        data.navigation_mode = NavigationMode::New;
        data.pending = Some(entry);
        data.is_navigation_pending = true;
        data.is_navigation_from_method = true;
    }
    let navigated = start_navigation(frame);
    if let Some(data) = frame_data(frame) {
        data.borrow_mut().is_navigation_from_method = false;
    }
    navigated
}

fn start_navigation(frame: &Strong<DependencyObject>) -> Result<bool, NavigationError> {
    let canceled = notify_navigation(frame)?;
    if canceled {
        return Ok(true);
    }
    perform_navigation(frame)
}

/// `Frame::NotifyNavigation` (Frame_Partial.cpp:423-470): raises `Navigating`, then the current
/// page's `OnNavigatingFrom`; a cancellation raises `NavigationStopped`.
fn notify_navigation(frame: &Strong<DependencyObject>) -> Result<bool, NavigationError> {
    let (entry, mode) = {
        let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
        let data = data.borrow();
        (
            data.pending.clone().ok_or(NavigationError::InvalidState)?,
            data.navigation_mode,
        )
    };

    let mut navigating = NavigatingCancelEventArgs {
        cancel: false,
        navigation_mode: mode,
        navigation_transition_info: entry.transition_info.clone(),
        parameter: entry.parameter.clone(),
        source_page_type: Some(entry.source_page_type),
    };
    let mut args = RoutedEventArgs::new();
    args.set_payload(navigating.clone());
    raise_direct_event(frame, crate::routed_event::EventIndex(EVENT_FRAME_NAVIGATING), &mut args);
    if let Some(updated) = args.payload::<NavigatingCancelEventArgs>() {
        navigating = updated.clone();
    }
    let mut canceled = navigating.cancel;

    if canceled {
        raise_navigation_stopped(frame, &entry, mode);
        return Ok(true);
    }

    // `Page::InvokeOnNavigatingFrom` on the current content (Frame_Partial.cpp:452-464).
    if let Value::Object(old_content) = Frame::content(frame)
        && page::is_page(&old_content)
    {
        let mut page_args = NavigatingCancelEventArgs {
            cancel: false,
            navigation_mode: mode,
            navigation_transition_info: entry.transition_info.clone(),
            parameter: entry.parameter.clone(),
            source_page_type: Some(entry.source_page_type),
        };
        page::on_navigating_from(&old_content, &mut page_args);
        canceled = page_args.cancel;
        if canceled {
            raise_navigation_stopped(frame, &entry, mode);
        }
    }
    Ok(canceled)
}

/// `Frame::PerformNavigation` (Frame_Partial.cpp:473-504).
fn perform_navigation(frame: &Strong<DependencyObject>) -> Result<bool, NavigationError> {
    let (entry, mode) = {
        let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
        let data = data.borrow();
        (
            data.pending.clone().ok_or(NavigationError::InvalidState)?,
            data.navigation_mode,
        )
    };
    let old_content = match Frame::content(frame) {
        Value::Object(object) => Some(object),
        _ => None,
    };
    let page = get_content(frame, &entry)?;
    change_content(frame, old_content, page, &entry, mode)
}

/// `NavigationCache::GetContent` (task 1: activate directly; task 2 adds the cache).
fn get_content(
    frame: &Strong<DependencyObject>,
    entry: &Entry,
) -> Result<Strong<DependencyObject>, NavigationError> {
    let page = activate_type(entry.source_page_type).map_err(NavigationError::Activation)?;
    if !is_assignable_from(TypeIndex(TYPE_PAGE), page.type_index()) {
        return Err(NavigationError::NotAPage);
    }
    Page::set_frame(&page, Some(frame)).map_err(NavigationError::Property)?;
    Page::set_descriptor(&page, entry.source_page_type);
    Ok(page)
}

/// `Frame::ChangeContent` (Frame_Partial.cpp:594-679).
fn change_content(
    frame: &Strong<DependencyObject>,
    old_content: Option<Strong<DependencyObject>>,
    new_page: Strong<DependencyObject>,
    entry: &Entry,
    mode: NavigationMode,
) -> Result<bool, NavigationError> {
    if !is_assignable_from(TypeIndex(TYPE_PAGE), new_page.type_index()) {
        return failed_navigation(frame, entry.source_page_type, NavigationError::NotAPage);
    }
    if let Err(error) = ContentControl::set_content(frame, Value::Object(new_page.clone())) {
        return failed_navigation(frame, entry.source_page_type, NavigationError::Property(error));
    }

    // CommitNavigation (Frame_Partial.cpp:648-651): updates the source page types and the
    // history stacks.
    {
        let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
        let mut data = data.borrow_mut();
        data.source_page_type = Some(entry.source_page_type);
        data.current_source_page_type = Some(entry.source_page_type);
        data.current = Some(entry.clone());
        data.pending = None;
        data.is_navigation_pending = false;
    }

    let args = NavigationEventArgs {
        content: Some(new_page.clone()),
        navigation_mode: mode,
        navigation_transition_info: entry.transition_info.clone(),
        parameter: entry.parameter.clone(),
        source_page_type: Some(entry.source_page_type),
    };

    // RaiseNavigated, then the old page's OnNavigatedFrom, then the new page's OnNavigatedTo
    // (Frame_Partial.cpp:653-660).
    let mut event_args = RoutedEventArgs::new();
    event_args.set_payload(args.clone());
    raise_direct_event(
        frame,
        crate::routed_event::EventIndex(EVENT_FRAME_NAVIGATED),
        &mut event_args,
    );

    if let Some(old_page) = old_content.filter(|page| page::is_page(page)) {
        page::on_navigated_from(&old_page, &args);
    }
    page::on_navigated_to(&new_page, &args);
    Ok(true)
}

/// Raises `NavigationFailed`; a handled failure restores the previous content and returns
/// `Ok(false)`, an unhandled one returns the error.
fn failed_navigation(
    frame: &Strong<DependencyObject>,
    source_page_type: TypeIndex,
    error: NavigationError,
) -> Result<bool, NavigationError> {
    let handled = raise_navigation_failed(frame, source_page_type, E_FAIL);
    if handled {
        Ok(false)
    } else {
        Err(error)
    }
}

fn raise_navigation_stopped(
    frame: &Strong<DependencyObject>,
    entry: &Entry,
    mode: NavigationMode,
) {
    let args = NavigationEventArgs {
        content: None,
        navigation_mode: mode,
        navigation_transition_info: entry.transition_info.clone(),
        parameter: entry.parameter.clone(),
        source_page_type: Some(entry.source_page_type),
    };
    let mut event_args = RoutedEventArgs::new();
    event_args.set_payload(args);
    raise_direct_event(
        frame,
        crate::routed_event::EventIndex(EVENT_FRAME_NAVIGATIONSTOPPED),
        &mut event_args,
    );
}

/// `Frame::RaiseNavigationFailed` (Frame_Partial.cpp:862-893): returns `Handled`.
fn raise_navigation_failed(
    frame: &Strong<DependencyObject>,
    source_page_type: TypeIndex,
    exception: i32,
) -> bool {
    let mut event_args = RoutedEventArgs::new();
    event_args.set_payload(NavigationFailedEventArgs {
        exception,
        handled: false,
        source_page_type: Some(source_page_type),
    });
    raise_direct_event(
        frame,
        crate::routed_event::EventIndex(EVENT_FRAME_NAVIGATIONFAILED),
        &mut event_args,
    );
    event_args
        .payload::<NavigationFailedEventArgs>()
        .is_some_and(|args| args.handled)
}

/// Removes the cached page for `descriptor` (`Frame::RemovePageFromCache`, task 2 adds the cache).
pub(crate) fn remove_page_from_cache(_frame: &DependencyObject, _descriptor: TypeIndex) {}
