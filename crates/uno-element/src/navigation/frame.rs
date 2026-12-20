//! `Microsoft.UI.Xaml.Controls.Frame`: page navigation, history stacks, page cache, events and
//! page override dispatch (APP-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Frame_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/NavigationHistory.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/NavigationCache.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/NavigationHelpers.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Frame/Frame.partial.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Frame/Frame.cs
//! Implements: Microsoft.UI.Xaml.Controls.Frame
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/Frame/Given_Frame.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Frame.cs
//!
//! `Frame` derives `ContentControl`. `Frame::navigate` validates that the type is assignable to
//! `Page`, activates it through `activation::activate_type` (a host-registered foreign subclass
//! vtable runs its own `PageOverrides`), and follows WinUI's order (`Frame_Partial.cpp`):
//!
//! 1. `Navigating` is raised (cancellable); a cancellation raises `NavigationStopped` and leaves
//!    the current content alone. The current page's `OnNavigatingFrom` runs next (after the
//!    event) and may also cancel.
//! 2. The new page is activated or taken from the frame's `NavigationCache` (`Required` pages
//!    are always cached, `Enabled` pages up to `CacheSize` with LRU eviction, `Disabled` never),
//!    `Page.Frame` and the page descriptor are set, and `Content` becomes the new page. With the
//!    navigation stack enabled, `CommitNavigation` updates `SourcePageType`/
//!    `CurrentSourcePageType`, `CanGoBack`/`CanGoForward`, `BackStackDepth` and the back/forward
//!    stacks.
//! 3. `Navigated` is raised, then the old page's `OnNavigatedFrom`, then the new page's
//!    `OnNavigatedTo` (`When_NavigatingBetweenPages` pins that order).
//!
//! A failure while changing content raises `NavigationFailed` with a `NavigationFailedEventArgs`
//! payload; an unhandled failure returns the error, a handled one returns `Ok(false)`
//! (navigation did not happen).
//!
//! Re-entrant navigation (calling `Navigate`/`GoBack` from a `Navigating`/`Navigated` handler or
//! a page override) is ignored and returns `Ok(false)`, as WinUI's `m_isInNavigate` guard does
//! (Frame_Partial.cpp:243-247). No `FrameData` borrow is held across any handler, override or
//! activation call (ADR 0003, T-07-07).
//!
//! `BackStack`, `ForwardStack`, `SourcePageType` and `CurrentSourcePageType` are kept in class
//! data: the model types them `IVector` and `TypeName`, which the value system does not model
//! (RESEARCH Pitfall 7); the Rust accessors read and edit them through the tracker collection.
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
    PROP_CONTROL_VERTICALCONTENTALIGNMENT, PROP_FRAME_BACKSTACKDEPTH, PROP_FRAME_CACHESIZE,
    PROP_FRAME_CANGOBACK, PROP_FRAME_CANGOFORWARD, PROP_FRAME_ISNAVIGATIONSTACKENABLED,
    PROP_UIELEMENT_ISTABSTOP, TYPE_FRAME, TYPE_PAGE,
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
use crate::content_presenter::ContentPresenter;
use crate::control::{ControlData, control_drain_class_data, create_control_with};
use crate::control_template::ControlTemplate;
use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::navigation::navigation_cache::{CACHE_MODE_DISABLED, NavigationCache};
use crate::navigation::navigation_history::{self, NavigationHistory};
use crate::navigation::page_stack_entry::PageStackEntry;
use crate::navigation::page_stack_entry_tracker_collection::PageStackEntryTrackerCollection;
use crate::navigation::{
    FrameNavigationOptions, NavigatingCancelEventArgs, NavigationEventArgs,
    NavigationFailedEventArgs, NavigationMode,
};
use crate::page::{self, Page};

/// `E_FAIL` as the `NavigationFailedEventArgs.Exception` code for a failed content change.
const E_FAIL: i32 = 0x8000_4005u32 as i32;
/// `Frame::InitialTransientCacheSize` (Frame_Partial.cpp:27).
const INITIAL_TRANSIENT_CACHE_SIZE: u32 = 10;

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
    /// `Frame.SourcePageType` cannot be set to null (WinUI `ArgumentNullException`).
    NullSourcePageType,
    /// A stack edit was attempted while a navigation is pending (`ERROR_FRAME_NAVIGATING`).
    FrameNavigating,
    /// A stack edit tried to insert an entry owned by another frame.
    EntryOwnedByAnotherFrame,
    /// A stack vector operation failed (out of range, wrong value kind).
    Collection(crate::observable_vector::CollectionError),
    /// A frame property write failed.
    Property(PropertyError),
}

impl From<crate::observable_vector::CollectionError> for NavigationError {
    fn from(error: crate::observable_vector::CollectionError) -> Self {
        NavigationError::Collection(error)
    }
}

/// Frame state (`CFrame` members).
pub(crate) struct FrameData {
    pub(crate) history: NavigationHistory,
    pub(crate) cache: NavigationCache,
    /// `SourcePageType` / `CurrentSourcePageType` (the model's `TypeName` is not a `Value`).
    pub(crate) source_page_type: Option<TypeIndex>,
    pub(crate) current_source_page_type: Option<TypeIndex>,
    /// `m_tpNavigationTransitionInfo`: the transition override of the last navigation.
    pub(crate) navigation_transition_info: Option<Strong<DependencyObject>>,
    /// `m_isLastNavigationBack`.
    pub(crate) is_last_navigation_back: bool,
    /// `m_isInNavigate`: re-entrancy guard.
    pub(crate) is_in_navigate: bool,
    /// `m_isNavigationFromMethod`: a property-driven navigation is running.
    pub(crate) is_navigation_from_method: bool,
    /// `m_isNavigationStackEnabledForPage`: `NavigateToType`'s per-call stack setting.
    pub(crate) is_navigation_stack_enabled_for_page: bool,
}

impl FrameData {
    fn new(frame: &Strong<DependencyObject>) -> FrameData {
        FrameData {
            history: NavigationHistory::new(frame),
            cache: NavigationCache::new(INITIAL_TRANSIENT_CACHE_SIZE),
            source_page_type: None,
            current_source_page_type: None,
            navigation_transition_info: None,
            is_last_navigation_back: false,
            is_in_navigate: false,
            is_navigation_from_method: false,
            is_navigation_stack_enabled_for_page: true,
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
    let data = Rc::new(RefCell::new(FrameData::new(&frame)));
    frame.class_data_mut::<ControlData, _>(|control| {
        control.extra = Some(Box::new(data));
    });
    frame
}

/// The frame's shared state, or `None` for a non-Frame object.
pub(crate) fn frame_data(frame: &DependencyObject) -> Option<Rc<RefCell<FrameData>>> {
    frame.class_data::<ControlData, _>(|data| {
        data.extra
            .as_ref()?
            .downcast_ref::<Rc<RefCell<FrameData>>>()
            .map(Rc::clone)
    })?
}

/// Whether a navigation is pending (`m_isNavigationPending`), for the stack-edit validation.
pub(crate) fn is_navigation_pending(frame: &DependencyObject) -> bool {
    frame_data(frame).is_some_and(|data| data.borrow().history.is_navigation_pending)
}

fn frame_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    // `Frame::OnPropertyChanged2` (`Frame_CacheSize`, Frame_Partial.cpp:144-147): resizing the
    // transient cache evicts the least-recently-used pages.
    if change.property == PropertyIndex(PROP_FRAME_CACHESIZE)
        && let Value::I32(size) = change.new_value
        && let Some(data) = frame_data(object)
    {
        let size = size.max(0) as u32;
        data.borrow_mut().cache.change_transient_cache_size(size);
    }
}

fn frame_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    control_drain_class_data(object, out);
    let extra = object.class_data_mut::<ControlData, _>(|data| data.extra.take()).flatten();
    if let Some(extra) = extra
        && let Ok(rc) = extra.downcast::<Rc<RefCell<FrameData>>>()
        && let Ok(data) = Rc::try_unwrap(*rc)
    {
        let mut data = data.into_inner();
        out.push(data.history.back_stack.clone());
        out.push(data.history.forward_stack.clone());
        if let Some(entry) = data.history.current_entry.take() {
            out.push(entry);
        }
        if let Some(entry) = data.history.pending_entry.take() {
            out.push(entry);
        }
        if let Some(transition) = data.navigation_transition_info.take() {
            out.push(transition);
        }
        data.cache.drain(out);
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
/// the content and border properties. The presenter is registered under the name
/// `ContentPresenter` so the template-contract suite can address it (generic.xaml leaves it
/// unnamed).
fn frame_default_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = ContentPresenter::create();
    let _ = cx.register_name("ContentPresenter", &presenter);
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

fn frame_bool(frame: &DependencyObject, property: u32, default: bool) -> bool {
    match frame.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => default,
    }
}

fn frame_i32(frame: &DependencyObject, property: u32, default: i32) -> i32 {
    match frame.get_value(PropertyIndex(property)) {
        Value::I32(value) => value,
        _ => default,
    }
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

    /// `Frame.CanGoBack`.
    pub fn can_go_back(frame: &DependencyObject) -> bool {
        frame_bool(frame, PROP_FRAME_CANGOBACK, false)
    }

    /// `Frame.CanGoForward`.
    pub fn can_go_forward(frame: &DependencyObject) -> bool {
        frame_bool(frame, PROP_FRAME_CANGOFORWARD, false)
    }

    /// `Frame.BackStackDepth`.
    pub fn back_stack_depth(frame: &DependencyObject) -> i32 {
        frame_i32(frame, PROP_FRAME_BACKSTACKDEPTH, 0)
    }

    /// `Frame.CacheSize` (default 10).
    pub fn cache_size(frame: &DependencyObject) -> i32 {
        frame_i32(frame, PROP_FRAME_CACHESIZE, INITIAL_TRANSIENT_CACHE_SIZE as i32)
    }

    /// Sets `Frame.CacheSize`; resizing evicts the least-recently-used transient entries.
    pub fn set_cache_size(frame: &DependencyObject, size: i32) -> Result<(), PropertyError> {
        frame.set_value(PropertyIndex(PROP_FRAME_CACHESIZE), Value::I32(size))
    }

    /// `Frame.IsNavigationStackEnabled` (default `true`).
    pub fn is_navigation_stack_enabled(frame: &DependencyObject) -> bool {
        frame_bool(frame, PROP_FRAME_ISNAVIGATIONSTACKENABLED, true)
    }

    /// Sets `Frame.IsNavigationStackEnabled`.
    pub fn set_is_navigation_stack_enabled(
        frame: &DependencyObject,
        enabled: bool,
    ) -> Result<(), PropertyError> {
        frame.set_value(
            PropertyIndex(PROP_FRAME_ISNAVIGATIONSTACKENABLED),
            Value::Bool(enabled),
        )
    }

    /// `Frame.BackStack`: the editable back-stack collection.
    pub fn back_stack(frame: &DependencyObject) -> Option<Strong<DependencyObject>> {
        frame_data(frame).map(|data| data.borrow().history.back_stack.clone())
    }

    /// `Frame.ForwardStack`: the editable forward-stack collection.
    pub fn forward_stack(frame: &DependencyObject) -> Option<Strong<DependencyObject>> {
        frame_data(frame).map(|data| data.borrow().history.forward_stack.clone())
    }

    /// Sets `Frame.SourcePageType` and navigates to it (`Frame::OnPropertyChanged2`,
    /// Frame_Partial.cpp:131-142). `None` is refused (WinUI `ArgumentNullException`).
    pub fn set_source_page_type(
        frame: &Strong<DependencyObject>,
        page_type: Option<TypeIndex>,
    ) -> Result<bool, NavigationError> {
        let Some(page_type) = page_type else {
            return Err(NavigationError::NullSourcePageType);
        };
        if let Some(data) = frame_data(frame) {
            data.borrow_mut().source_page_type = Some(page_type);
        }
        Frame::navigate(frame, page_type, None)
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

    /// `Frame.NavigateToType(sourcePageType, parameter, navigationOptions)`
    /// (`Frame_Partial.cpp:382-404`): a per-navigation `IsNavigationStackEnabled` and transition
    /// override.
    pub fn navigate_to_type(
        frame: &Strong<DependencyObject>,
        page_type: TypeIndex,
        parameter: Option<Value>,
        options: Option<&FrameNavigationOptions>,
    ) -> Result<bool, NavigationError> {
        if let Some(options) = options
            && let Some(data) = frame_data(frame)
        {
            data.borrow_mut().is_navigation_stack_enabled_for_page =
                options.is_navigation_stack_enabled;
        }
        let transition = options.and_then(|options| options.transition_info_override.clone());
        let result = Frame::navigate_with_transition_info(frame, page_type, parameter, transition);
        if let Some(data) = frame_data(frame) {
            data.borrow_mut().is_navigation_stack_enabled_for_page = true;
        }
        result
    }

    /// `Frame.GoBack` (`Frame_Partial.cpp:228-231`): navigates to the top of the back stack.
    pub fn go_back(frame: &Strong<DependencyObject>) -> Result<(), NavigationError> {
        Frame::go_back_with_transition_info(frame, None)
    }

    /// `Frame.GoBack(transitionInfoOverride)` (`Frame_Partial.cpp:233-275`).
    pub fn go_back_with_transition_info(
        frame: &Strong<DependencyObject>,
        transition_info: Option<Strong<DependencyObject>>,
    ) -> Result<(), NavigationError> {
        if !begin_navigation(frame) {
            return Ok(());
        }
        let result = go_back_inner(frame, transition_info);
        end_navigation(frame);
        result
    }

    /// `Frame.GoForward` (`Frame_Partial.cpp:277-308`).
    pub fn go_forward(frame: &Strong<DependencyObject>) -> Result<(), NavigationError> {
        if !begin_navigation(frame) {
            return Ok(());
        }
        let result = go_forward_inner(frame);
        end_navigation(frame);
        result
    }

    /// `Frame.GetNavigationState` (`Frame_Partial.cpp:709-723`): notifies the current page
    /// (`OnNavigatedFrom`, `NavigationMode.Forward`) and serializes the history.
    pub fn get_navigation_state(
        frame: &Strong<DependencyObject>,
    ) -> Result<String, NavigationError> {
        notify_get_or_set_navigation_state(frame, true)?;
        navigation_history::serialize(frame)
    }

    /// `Frame.SetNavigationState` (`Frame_Partial.cpp:734-740`): restores the history and
    /// navigates to the restored current page.
    pub fn set_navigation_state(
        frame: &Strong<DependencyObject>,
        navigation_state: &str,
    ) -> Result<(), NavigationError> {
        Frame::set_navigation_state_with_navigation_control(frame, navigation_state, false)
    }

    /// `Frame.SetNavigationStateWithNavigationControl(navigationState, suppressNavigate)`
    /// (`Frame_Partial.cpp:742-778`).
    pub fn set_navigation_state_with_navigation_control(
        frame: &Strong<DependencyObject>,
        navigation_state: &str,
        suppress_navigate: bool,
    ) -> Result<(), NavigationError> {
        navigation_history::parse_and_apply(frame, navigation_state, suppress_navigate)?;
        if suppress_navigate {
            set_content(frame, Value::Null).map_err(NavigationError::Property)?;
        } else {
            let current = {
                let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
                data.borrow().history.current_entry.clone()
            };
            if let Some(current) = current {
                if let Some(data) = frame_data(frame) {
                    data.borrow_mut().is_navigation_from_method = true;
                }
                let page = get_content(frame, &current)?;
                set_content(frame, Value::Object(page)).map_err(NavigationError::Property)?;
            }
            navigation_history::commit_set_navigation_state(frame)?;
        }
        notify_get_or_set_navigation_state(frame, false)?;
        Ok(())
    }
}

/// `Frame.SetContent` (Uno Frame.cs:113-120): moves focus out of the outgoing page, then sets
/// `Content`.
fn set_content(frame: &Strong<DependencyObject>, content: Value) -> Result<(), PropertyError> {
    move_focus_from_current_content(frame);
    ContentControl::set_content(frame, content)
}

/// Uno `Frame.MoveFocusFromCurrentContent` (Frame.cs:122-167). When the focused element is
/// inside the current page, focus moves to the next focusable element with the page marked as
/// leaving (`IsLeavingFrame`), so the new focus lands outside it: forward to the next focus stop
/// after the frame, wrapping to the first stop of the window, or nowhere (focus cleared) when the
/// page held the only stops; the new page's `Loaded` then gives it default focus
/// (`Page.OnLoaded`, page.rs). Focus outside the frame is left alone. WinUI gets the same result
/// from its focused-element-leaving-tree handling; Uno does it before the swap because its
/// unload runs in layers, and the port follows Uno so the next stop is found from the element's
/// own position while it is still in the tree. Nothing is stored across the swap, so there is no
/// reference to a removed element to restore (T-08-38).
fn move_focus_from_current_content(frame: &Strong<DependencyObject>) {
    let Value::Object(content) = Frame::content(frame) else {
        return;
    };
    if !crate::ui_element::is_ui_element(&content) {
        return;
    }
    let Some(focused) = crate::focus_manager::focused_element_for(frame) else {
        return;
    };
    if std::ptr::eq(&*focused, &**frame) || !crate::focus_manager::has_focused_element_in(frame, &focused) {
        return;
    }
    let Some(root_state) = crate::content_root::root_state_for_element(frame) else {
        return;
    };
    crate::focus_properties::with_leaving_frame_content(&content, || {
        crate::focus_manager::set_focus_on_next_focusable_element(&root_state, crate::focus_events::FocusState::Programmatic);
    });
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
    if type_info(page_type).is_none() {
        return Err(NavigationError::UnknownType);
    }
    if !is_assignable_from(TypeIndex(TYPE_PAGE), page_type) {
        return Err(NavigationError::NotAPage);
    }
    {
        let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
        let mut data = data.borrow_mut();
        data.navigation_transition_info = transition_info.clone();
        data.is_navigation_from_method = true;
        data.history.navigate_new(
            frame,
            page_type,
            parameter.unwrap_or(Value::Null),
            transition_info.as_ref(),
        )?;
    }
    let navigated = start_navigation(frame);
    if let Some(data) = frame_data(frame) {
        data.borrow_mut().is_navigation_from_method = false;
    }
    navigated
}

fn go_back_inner(
    frame: &Strong<DependencyObject>,
    transition_info: Option<Strong<DependencyObject>>,
) -> Result<(), NavigationError> {
    if let Some(transition) = transition_info {
        let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
        let current = data.borrow().history.current_entry.clone();
        let Some(current) = current else {
            return Err(NavigationError::InvalidState);
        };
        PageStackEntry::set_navigation_transition_info(&current, Some(&transition))
            .map_err(NavigationError::Property)?;
        data.borrow_mut().navigation_transition_info = Some(transition);
    }
    {
        let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
        data.borrow_mut().history.navigate_previous()?;
    }
    let _ = start_navigation(frame)?;
    Ok(())
}

fn go_forward_inner(frame: &Strong<DependencyObject>) -> Result<(), NavigationError> {
    {
        let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
        data.borrow_mut().history.navigate_next()?;
    }
    let _ = start_navigation(frame)?;
    Ok(())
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
            data.history.pending_entry.clone().ok_or(NavigationError::InvalidState)?,
            data.history.navigation_mode,
        )
    };

    let mut navigating = NavigatingCancelEventArgs {
        cancel: false,
        navigation_mode: mode,
        navigation_transition_info: PageStackEntry::navigation_transition_info(&entry),
        parameter: PageStackEntry::parameter(&entry),
        source_page_type: PageStackEntry::source_page_type(&entry),
    };
    let mut args = RoutedEventArgs::new();
    args.set_payload(navigating.clone());
    raise_direct_event(frame, crate::routed_event::EventIndex(EVENT_FRAME_NAVIGATING), &mut args);
    if let Some(updated) = args.payload::<NavigatingCancelEventArgs>() {
        navigating = updated.clone();
    }
    if navigating.cancel {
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
            navigation_transition_info: PageStackEntry::navigation_transition_info(&entry),
            parameter: PageStackEntry::parameter(&entry),
            source_page_type: PageStackEntry::source_page_type(&entry),
        };
        page::on_navigating_from(&old_content, &mut page_args);
        if page_args.cancel {
            raise_navigation_stopped(frame, &entry, mode);
            return Ok(true);
        }
    }
    Ok(false)
}

/// `Frame::PerformNavigation` (Frame_Partial.cpp:473-504).
fn perform_navigation(frame: &Strong<DependencyObject>) -> Result<bool, NavigationError> {
    let (entry, mode) = {
        let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
        let data = data.borrow();
        (
            data.history.pending_entry.clone().ok_or(NavigationError::InvalidState)?,
            data.history.navigation_mode,
        )
    };
    let old_content = match Frame::content(frame) {
        Value::Object(object) => Some(object),
        _ => None,
    };
    let page = get_content(frame, &entry)?;
    change_content(frame, old_content, page, &entry, mode)
}

/// `NavigationCache::GetContent` (NavigationCache.cpp:68-122) + `PageStackEntry::PrepareContent`:
/// returns the cached page instance for the entry's type or activates and caches a new one.
fn get_content(
    frame: &Strong<DependencyObject>,
    entry: &Strong<DependencyObject>,
) -> Result<Strong<DependencyObject>, NavigationError> {
    let key = PageStackEntry::source_page_type(entry).ok_or(NavigationError::InvalidState)?;
    let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
    let cached = data.borrow_mut().cache.get_cached(key);
    if let Some(page) = cached {
        PageStackEntry::prepare_content(frame, entry, &page)?;
        return Ok(page);
    }
    if !is_assignable_from(TypeIndex(TYPE_PAGE), key) {
        return Err(NavigationError::NotAPage);
    }
    let page = activate_type(key).map_err(NavigationError::Activation)?;
    if !is_assignable_from(TypeIndex(TYPE_PAGE), page.type_index()) {
        return Err(NavigationError::NotAPage);
    }
    let mode = Page::navigation_cache_mode(&page);
    let transient_size = data.borrow().cache.transient_cache_size();
    if transient_size >= 1 && mode != CACHE_MODE_DISABLED {
        data.borrow_mut().cache.cache_content(mode, key, &page);
    }
    PageStackEntry::prepare_content(frame, entry, &page)?;
    Ok(page)
}

/// `Frame::ChangeContent` (Frame_Partial.cpp:594-679).
fn change_content(
    frame: &Strong<DependencyObject>,
    old_content: Option<Strong<DependencyObject>>,
    new_page: Strong<DependencyObject>,
    entry: &Strong<DependencyObject>,
    mode: NavigationMode,
) -> Result<bool, NavigationError> {
    let source_page_type = PageStackEntry::source_page_type(entry);
    if !is_assignable_from(TypeIndex(TYPE_PAGE), new_page.type_index()) {
        return failed_navigation(frame, source_page_type, NavigationError::NotAPage);
    }
    let is_navigation_stack_enabled = Frame::is_navigation_stack_enabled(frame);

    // If this is a back navigation, remember the mode and take the transition that navigated
    // away from the page (Frame_Partial.cpp:621-639).
    if let Some(data) = frame_data(frame) {
        let mut data = data.borrow_mut();
        data.is_last_navigation_back = mode == NavigationMode::Back;
        if mode == NavigationMode::Back
            && let Some(current) = &data.history.current_entry
        {
            data.navigation_transition_info = PageStackEntry::navigation_transition_info(current);
        }
    }

    if let Err(error) = set_content(frame, Value::Object(new_page.clone())) {
        return failed_navigation(frame, source_page_type, NavigationError::Property(error));
    }

    let stack_enabled_for_page = frame_data(frame)
        .is_none_or(|data| data.borrow().is_navigation_stack_enabled_for_page);
    if is_navigation_stack_enabled && stack_enabled_for_page {
        commit_navigation(frame)?;
    } else if let Some(data) = frame_data(frame) {
        // Stack disabled: the pending entry still ends the navigation.
        data.borrow_mut().history.pending_entry = None;
    }

    let parameter = PageStackEntry::parameter(entry);
    let transition_info = PageStackEntry::navigation_transition_info(entry);
    let args = NavigationEventArgs {
        content: Some(new_page.clone()),
        navigation_mode: mode,
        navigation_transition_info: transition_info,
        parameter,
        source_page_type,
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

/// `NavigationHistory::CommitNavigation` (NavigationHistory.cpp:257-380): updates
/// `CanGoBack`/`CanGoForward`/`BackStackDepth`, the source page types, and moves the stacks.
fn commit_navigation(frame: &Strong<DependencyObject>) -> Result<(), NavigationError> {
    let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
    let (mode, pending, new_source, new_can_go_back, new_can_go_forward) = {
        let data = data.borrow();
        let history = &data.history;
        if !history.is_navigation_pending {
            return Err(NavigationError::InvalidState);
        }
        let pending = history.pending_entry.clone().ok_or(NavigationError::InvalidState)?;
        let mode = history.navigation_mode;
        let back_len = PageStackEntryTrackerCollection::size(&history.back_stack);
        let forward_len = PageStackEntryTrackerCollection::size(&history.forward_stack);
        let (can_back, can_forward) = match mode {
            NavigationMode::New => (history.current_entry.is_some(), false),
            NavigationMode::Back => {
                if back_len < 1 {
                    return Err(NavigationError::InvalidState);
                }
                (back_len >= 2, true)
            }
            NavigationMode::Forward => {
                if forward_len < 1 {
                    return Err(NavigationError::InvalidState);
                }
                (true, forward_len >= 2)
            }
            NavigationMode::Refresh => (back_len >= 1, forward_len >= 1),
        };
        let source = PageStackEntry::source_page_type(&pending);
        (mode, pending, source, can_back, can_forward)
    };

    // Set the frame properties before mutating history (no FrameData borrow is held; the
    // property-changed hook may run).
    frame
        .set_value(PropertyIndex(PROP_FRAME_CANGOBACK), Value::Bool(new_can_go_back))
        .map_err(NavigationError::Property)?;
    frame
        .set_value(PropertyIndex(PROP_FRAME_CANGOFORWARD), Value::Bool(new_can_go_forward))
        .map_err(NavigationError::Property)?;

    // The stacks raise VectorChanged to outside observers (bindings, an ItemsControl bound to
    // BackStack, app handlers), so they are mutated with no FrameData borrow held (ADR 0003).
    let (back_stack, forward_stack, current) = {
        let mut data = data.borrow_mut();
        data.source_page_type = new_source;
        data.current_source_page_type = new_source;
        let history = &data.history;
        (history.back_stack.clone(), history.forward_stack.clone(), history.current_entry.clone())
    };
    match mode {
        NavigationMode::New => {
            if let Some(current) = &current {
                PageStackEntryTrackerCollection::append_internal(&back_stack, current);
            }
            data.borrow_mut().history.is_navigation_pending = false;
            PageStackEntryTrackerCollection::clear_internal(&forward_stack);
        }
        NavigationMode::Back => {
            if let Some(current) = &current {
                PageStackEntryTrackerCollection::append_internal(&forward_stack, current);
            }
            PageStackEntryTrackerCollection::remove_at_end_internal(&back_stack);
        }
        NavigationMode::Forward => {
            if let Some(current) = &current {
                PageStackEntryTrackerCollection::append_internal(&back_stack, current);
            }
            PageStackEntryTrackerCollection::remove_at_end_internal(&forward_stack);
        }
        NavigationMode::Refresh => {}
    }
    // The displaced entry drops after the borrow ends.
    let _old_current = {
        let mut data = data.borrow_mut();
        let history = &mut data.history;
        history.pending_entry = None;
        history.is_navigation_pending = false;
        history.current_entry.replace(pending)
    };
    let back_depth = PageStackEntryTrackerCollection::size(&back_stack);
    frame
        .set_value(PropertyIndex(PROP_FRAME_BACKSTACKDEPTH), Value::I32(back_depth as i32))
        .map_err(NavigationError::Property)?;
    Ok(())
}

/// Raises `NavigationFailed`; a handled failure restores the previous content and returns
/// `Ok(false)`, an unhandled one returns the error.
fn failed_navigation(
    frame: &Strong<DependencyObject>,
    source_page_type: Option<TypeIndex>,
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
    entry: &Strong<DependencyObject>,
    mode: NavigationMode,
) {
    let args = NavigationEventArgs {
        content: None,
        navigation_mode: mode,
        navigation_transition_info: PageStackEntry::navigation_transition_info(entry),
        parameter: PageStackEntry::parameter(entry),
        source_page_type: PageStackEntry::source_page_type(entry),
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
    source_page_type: Option<TypeIndex>,
    exception: i32,
) -> bool {
    let mut event_args = RoutedEventArgs::new();
    event_args.set_payload(NavigationFailedEventArgs {
        exception,
        handled: false,
        source_page_type,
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

/// `Frame::NotifyGetOrSetNavigationState` (Frame_Partial.cpp:541-591): before serialising
/// (`Get`), the current page gets `OnNavigatedFrom` with `NavigationMode.Forward`; after
/// restoring (`Set`), `OnNavigatedTo` with `NavigationMode.Back`.
fn notify_get_or_set_navigation_state(
    frame: &Strong<DependencyObject>,
    is_get: bool,
) -> Result<(), NavigationError> {
    let Some(data) = frame_data(frame) else {
        return Ok(());
    };
    let current = data.borrow().history.current_entry.clone();
    let Some(entry) = current else {
        return Ok(());
    };
    let content = navigation_history::content_page(frame)?;
    let args = NavigationEventArgs {
        content: Some(content.clone()),
        navigation_mode: if is_get {
            NavigationMode::Forward
        } else {
            NavigationMode::Back
        },
        navigation_transition_info: PageStackEntry::navigation_transition_info(&entry),
        parameter: PageStackEntry::parameter(&entry),
        source_page_type: PageStackEntry::source_page_type(&entry),
    };
    if is_get {
        page::on_navigated_from(&content, &args);
    } else {
        page::on_navigated_to(&content, &args);
    }
    Ok(())
}

/// `Frame::RemovePageFromCache`: removes the cached page for `descriptor`
/// (Frame_Partial.cpp:507-515; called by `Page::OnPropertyChanged2` when
/// `NavigationCacheMode` becomes `Disabled`).
pub(crate) fn remove_page_from_cache(frame: &DependencyObject, descriptor: TypeIndex) {
    if let Some(data) = frame_data(frame) {
        data.borrow_mut().cache.uncache_page(descriptor);
    }
}
