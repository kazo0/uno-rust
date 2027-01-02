//! `Microsoft.UI.Xaml.Controls.Page`: the minimal class vtable that makes `Page` a
//! subclassable base (ABI-02), plus the navigation overridables Frame calls (APP-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Page_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Page/Page.cs
//! Implements: Microsoft.UI.Xaml.Controls.Page
//!
//! A Page is a `UserControl` (WinUI `Page : UserControl`): it inherits Content handling and the
//! standard namescope from the UserControl vtable. Plan 07-05 adds the navigation surface:
//! `Page.Frame` (stored in the property store, `PROP_PAGE_FRAME`), `NavigationCacheMode`
//! (property store, `PROP_PAGE_NAVIGATIONCACHEMODE`; setting it to `Disabled` removes the page
//! from its frame's cache, Page_Partial.cpp:171-197) and the three navigation overridables
//! (`OnNavigatedTo`, `OnNavigatingFrom`, `OnNavigatedFrom`) dispatched through a
//! [`PageOverrides`] table on `ClassVTable::overrides`, read with `overrides_chain` so a
//! subclass overrides one method without copying the others.
//!
//! Page keeps no automation peer (`Page_Partial.cpp` has no `OnCreateAutomationPeer`; the
//! `on_create_automation_peer` slot stays empty).

use std::any::Any;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_gfx::{DrawingFactory, DrawingSession};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_LOADED, PROP_CONTROL_BACKGROUND, PROP_PAGE_FRAME,
    PROP_PAGE_NAVIGATIONCACHEMODE, PROP_USERCONTROL_CONTENT, TYPE_PAGE,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::content_control::validate_content;
use crate::control::{ControlData, create_control_with};
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::focus_manager::FocusManager;
use crate::focus_properties;
use crate::framework_element::framework_element_validate_set;
use crate::routed_event::EventIndex;
use crate::routed_event_args::RoutedEventArgs;
use crate::ui_element::UIElement;
use crate::namescope::ensure_name_scope;
use crate::navigation::{NavigatingCancelEventArgs, NavigationEventArgs};
use crate::user_control::USER_CONTROL_VTABLE;

/// `Page.OnNavigatedTo` / `Page.OnNavigatedFrom`.
pub type PageNavigatedHandler = fn(&Strong<DependencyObject>, &NavigationEventArgs);
/// `Page.OnNavigatingFrom`.
pub type PageNavigatingFromHandler =
    fn(&Strong<DependencyObject>, &mut NavigatingCancelEventArgs);

/// Runs once after the page's class data and namescope have been installed.
pub type PageInitializeFn = fn(&Strong<DependencyObject>);

/// The navigation overridables of `Page` (WinUI `IPage` overridables,
/// Page_Partial.cpp:221-325). A `None` slot inherits the base class's (no-op) implementation; a
/// subclass names its slots and finishes with `..PageOverrides::NONE`.
pub struct PageOverrides {
    pub on_navigated_to: Option<PageNavigatedHandler>,
    pub on_navigating_from: Option<PageNavigatingFromHandler>,
    pub on_navigated_from: Option<PageNavigatedHandler>,
    pub initialize_component: Option<PageInitializeFn>,
}

impl PageOverrides {
    /// A table that overrides nothing.
    pub const NONE: PageOverrides = PageOverrides {
        on_navigated_to: None,
        on_navigating_from: None,
        on_navigated_from: None,
        initialize_component: None,
    };
}

static DEFAULT_PAGE_OVERRIDES: PageOverrides = PageOverrides::NONE;

/// Per-page navigation state (`CPage` members): the page type descriptor, used to remove the
/// page from its frame's cache when `NavigationCacheMode` becomes `Disabled`.
#[derive(Clone, Default)]
pub(crate) struct PageData {
    pub(crate) descriptor: Option<TypeIndex>,
    component: Option<Rc<dyn Any>>,
}

pub(crate) static PAGE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PAGE),
    base: Some(&USER_CONTROL_VTABLE),
    create: Some(create_page),
    validate_set: Some(page_validate_set),
    on_property_changed: Some(page_property_changed),
    // Read directly (not chained): name the UserControl hooks this class inherits.
    for_each_child: USER_CONTROL_VTABLE.for_each_child,
    drain_class_data: USER_CONTROL_VTABLE.drain_class_data,
    overrides: Some(&DEFAULT_PAGE_OVERRIDES),
    record: Some(page_record),
    ..ClassVTable::EMPTY
};

/// A Page paints its own `Background`; no other `UserControl` does (Page_Partial.cpp:532-533,
/// `BaseContentRenderer.cpp:1232-1270`). It is not hit there, so there is no `hit_test_local`.
fn page_record(
    element: &DependencyObject,
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
) {
    crate::panel::paint_background(element, PROP_CONTROL_BACKGROUND, session, factory);
}

/// Allocates a Page-shaped object (a Page or a subclass whose vtable chains here).
pub(crate) fn create_page_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = create_control_with(type_index, vtable);
    object.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(PageData::default()));
    });
    // `Page::PrepareState` (Page_Partial.cpp:59-77) registers the class Loaded handler; Uno's
    // `Page.OnLoaded` (Page.mux.cs:29-72) gives a focused window's new page default focus.
    add_handler_record(
        &object,
        EventIndex(EVENT_FRAMEWORKELEMENT_LOADED),
        page_on_loaded,
        std::ptr::null_mut(),
        None,
        false,
    );
    ensure_name_scope(&object);
    if let Some(init) = page_override_table(&object).find_map(|table| table.initialize_component) {
        init(&object);
    }
    object
}

/// Uno's `Page.OnLoaded` default focus (Page.mux.cs:29-72): when the window is active and no
/// element has focus, focus the page itself if focusable, else the page's first focusable
/// element. This is what makes a freshly navigated page take focus after the old page's focused
/// element leaves the tree (`Given_FocusManager.When_Page_Navigates_Focus_Without_Outer_Wrapper`).
extern "C" fn page_on_loaded(
    _ctx: *mut std::ffi::c_void,
    page: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(page_strong) = Weak::from_ref(page).upgrade() else {
        return;
    };
    let Some(root) = UIElement::xaml_root(&page_strong) else {
        return;
    };
    let activated = root.state().input_state().borrow().activated;
    if !activated || FocusManager::get_focused_element(&root).is_some() {
        return;
    }
    if focus_properties::is_focusable(page) {
        let _ = UIElement::focus(&page_strong, FocusState::Programmatic);
        return;
    }
    if let Some(candidate) = focus_properties::first_focusable_element(&page_strong) {
        let _ = UIElement::focus(&candidate, FocusState::Programmatic);
    }
}

fn create_page(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_page_with(type_index, &PAGE_VTABLE)
}

fn page_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    framework_element_validate_set(object, property, value)?;
    validate_content(
        object,
        property,
        PropertyIndex(PROP_USERCONTROL_CONTENT),
        value,
    )
}

fn page_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = USER_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    // `Page::OnPropertyChanged2` (`Page_NavigationCacheMode`, Page_Partial.cpp:171-197): setting
    // the mode to `Disabled` removes the page from the frame's cache.
    if change.property == PropertyIndex(PROP_PAGE_NAVIGATIONCACHEMODE)
        && matches!(change.new_value, Value::Enum(0))
        && let Some(frame) = Page::frame(object)
        && let Some(descriptor) = Page::descriptor(object)
    {
        crate::navigation::frame::remove_page_from_cache(&frame, descriptor);
    }
}

fn page_data(object: &DependencyObject) -> Option<PageData> {
    object.class_data::<ControlData, _>(|data| {
        data.extra
            .as_ref()?
            .downcast_ref::<PageData>()
            .cloned()
    })?
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Page`.
pub struct Page;

impl Page {
    /// Stores the generated component. Its reference back to this page must be weak.
    pub fn set_component(page: &DependencyObject, component: Rc<dyn Any>) {
        page.class_data_mut::<ControlData, _>(|data| {
            if let Some(data) = data.extra.as_mut().and_then(|d| d.downcast_mut::<PageData>()) {
                data.component = Some(component);
            }
        });
    }

    /// Returns the generated component for a Page or UserControl subclass.
    pub fn component(page: &DependencyObject) -> Option<Rc<dyn Any>> {
        page_data(page)?.component
    }

    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PAGE_VTABLE
    }

    /// Creates an empty Page.
    pub fn create() -> Strong<DependencyObject> {
        create_page(TypeIndex(TYPE_PAGE))
    }

    /// `Page.Frame`: the frame hosting this page, if any. The frame holds the page (`Content`, the
    /// page cache), so the property store holds the frame weakly (WinUI
    /// `IsDependencyPropertyWeakRef`), and a page that outlives its frame answers null.
    pub fn frame(page: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match page.get_value(PropertyIndex(PROP_PAGE_FRAME)) {
            Value::Object(frame) => Some(frame),
            _ => None,
        }
    }

    /// Sets `Page.Frame` (WinUI `PageStackEntry::PrepareContent` sets it when the page is
    /// navigated to; the frame holds the page through `Content`).
    pub fn set_frame(
        page: &DependencyObject,
        frame: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match frame {
            Some(frame) => Value::Object(frame.clone()),
            None => Value::Null,
        };
        page.set_value(PropertyIndex(PROP_PAGE_FRAME), value)
    }

    /// `Page.NavigationCacheMode` (`Disabled` = 0, `Required` = 1, `Enabled` = 2).
    pub fn navigation_cache_mode(page: &DependencyObject) -> i64 {
        match page.get_value(PropertyIndex(PROP_PAGE_NAVIGATIONCACHEMODE)) {
            Value::Enum(mode) => mode,
            _ => 0,
        }
    }

    /// Sets `Page.NavigationCacheMode`.
    pub fn set_navigation_cache_mode(
        page: &DependencyObject,
        mode: i64,
    ) -> Result<(), PropertyError> {
        page.set_value(PropertyIndex(PROP_PAGE_NAVIGATIONCACHEMODE), Value::Enum(mode))
    }

    /// The page type descriptor (`CPage::m_descriptor`): the `SourcePageType` this page was
    /// navigated to with.
    pub(crate) fn descriptor(page: &DependencyObject) -> Option<TypeIndex> {
        page_data(page).and_then(|data| data.descriptor)
    }

    /// Sets the page type descriptor (`Page::SetDescriptor`, Page_Partial.cpp:328-336).
    pub(crate) fn set_descriptor(page: &DependencyObject, descriptor: TypeIndex) {
        page.class_data_mut::<ControlData, _>(|data| {
            if let Some(page_data) = data
                .extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<PageData>())
            {
                page_data.descriptor = Some(descriptor);
            }
        });
    }
}

fn page_override_table(
    page: &DependencyObject,
) -> impl Iterator<Item = &'static PageOverrides> {
    page.class().overrides_chain::<PageOverrides>()
}

/// `Page::InvokeOnNavigatedTo` (`Page_Partial.cpp:276-301`): dispatches `OnNavigatedTo` to the
/// page's class override (a no-op when the class does not override it).
pub(crate) fn on_navigated_to(page: &Strong<DependencyObject>, args: &NavigationEventArgs) {
    for table in page_override_table(page) {
        if let Some(handler) = table.on_navigated_to {
            handler(page, args);
            return;
        }
    }
}

/// `Page::InvokeOnNavigatedFrom` (`Page_Partial.cpp:255-273`).
pub(crate) fn on_navigated_from(page: &Strong<DependencyObject>, args: &NavigationEventArgs) {
    for table in page_override_table(page) {
        if let Some(handler) = table.on_navigated_from {
            handler(page, args);
            return;
        }
    }
}

/// `Page::InvokeOnNavigatingFrom` (`Page_Partial.cpp:304-325`): runs the page's
/// `OnNavigatingFrom` override; a handler that sets `cancel` stops the navigation.
pub(crate) fn on_navigating_from(
    page: &Strong<DependencyObject>,
    args: &mut NavigatingCancelEventArgs,
) {
    for table in page_override_table(page) {
        if let Some(handler) = table.on_navigating_from {
            handler(page, args);
            return;
        }
    }
}

/// Whether `object` is a `Page` (or a subclass): used by Frame to dispatch the page overrides.
pub(crate) fn is_page(object: &DependencyObject) -> bool {
    uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_PAGE), object.type_index())
}
