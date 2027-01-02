//! `Microsoft.UI.Xaml.Window`: the core-owned window a host binds to its surface (APP-01, D-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Window_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Window/Window.cs
//! Implements: Microsoft.UI.Xaml.Window
//!
//! The core owns the `Window` (title, content, `Activate`, `Close`, `Closed`, `SizeChanged`,
//! `Activated`, `VisibilityChanged`, `Bounds`, `Visible`, `DispatcherQueue`); a host binds it to
//! the `ContentRoot` it draws (`bind_content_root`): the headless host on its fake clock, the
//! Win32 host on its winit `HWND`. `Content` set before binding is applied when the root binds.
//! `Application` (in `uno-styling`) creates the window through the constructor seam
//! [`install_window_factory`] installs, so the crate graph stays acyclic.
//!
//! `Closed` follows WinUI 3: a handler that sets `Handled` cancels the close
//! (`Window_Partial.cpp` `OnClosed` / Uno `Window.Close` -> `WindowEventArgs.Handled`).

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::DispatcherQueue;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_WINDOW_ACTIVATED, EVENT_WINDOW_CLOSED, EVENT_WINDOW_SIZECHANGED,
    EVENT_WINDOW_VISIBILITYCHANGED, PROP_WINDOW_BOUNDS, PROP_WINDOW_CONTENT, PROP_WINDOW_TITLE,
    PROP_WINDOW_VISIBLE, TYPE_WINDOW,
};
use uno_props::events::{self, EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, StructValue, Value};
use uno_types::{Rect, Size, SizeF};

use crate::content_root::ContentRoot;
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::live_tree::LiveTreeError;

/// `Microsoft.UI.Xaml.WindowActivationState.CodeActivated` (0).
pub const WINDOW_ACTIVATION_STATE_CODE_ACTIVATED: i32 = 0;
/// `Microsoft.UI.Xaml.WindowActivationState.Deactivated` (1).
pub const WINDOW_ACTIVATION_STATE_DEACTIVATED: i32 = 1;

/// `WindowActivatedEventArgs`: the payload of `Window.Activated`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowActivatedEventArgs {
    /// `WindowActivatedEventArgs.WindowActivationState`.
    pub window_activation_state: i32,
}

/// `WindowSizeChangedEventArgs`: the payload of `Window.SizeChanged`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSizeChangedEventArgs {
    /// `WindowSizeChangedEventArgs.Size`, in DIPs.
    pub size: Size,
}

/// `WindowVisibilityChangedEventArgs`: the payload of `Window.VisibilityChanged`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowVisibilityChangedEventArgs {
    /// `WindowVisibilityChangedEventArgs.Visible`.
    pub visible: bool,
}

/// Per-window state: the content root a host bound and whether the window closed.
#[derive(Default)]
struct WindowState {
    content_root: Option<Rc<ContentRoot>>,
    closed: bool,
}

static WINDOW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_WINDOW),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_window_of_type),
    on_property_changed: Some(window_property_changed),
    ..ClassVTable::EMPTY
};

fn create_window_of_type(type_index: TypeIndex) -> Strong<DependencyObject> {
    let window = DependencyObject::with_type(type_index, &WINDOW_VTABLE);
    window.set_class_data(WindowState::default());
    window
}

/// Creates a `Window` (`Window()` constructor); the [`install_window_factory`] constructor.
pub fn create_window() -> Strong<DependencyObject> {
    create_window_of_type(TypeIndex(TYPE_WINDOW))
}

fn close_window(window: &Strong<DependencyObject>) {
    Window::close(window);
}

/// Installs this crate's `Window` constructor as `Application`'s window seam (D-06). Every
/// host and test that starts an `Application` calls it first; calling it again is harmless.
pub fn install_window_factory() {
    uno_styling::application::install_window_factory(uno_styling::application::WindowFactory {
        create: create_window,
        close: close_window,
    });
}

fn window_property_changed(window: &DependencyObject, change: &PropertyChange) {
    if change.property == PropertyIndex(PROP_WINDOW_CONTENT) {
        // Push the new content into the bound root; an unbound window keeps it until a host
        // binds (`bind_content_root`). A refused root visual leaves the property set, as WinUI
        // reports the failure on the next layout rather than at the property write.
        if let Some(root) = bound_root(window) {
            let _ = root.set_root_visual(object_value(&change.new_value));
        }
    }
}

fn object_value(value: &Value) -> Option<Strong<DependencyObject>> {
    match value {
        Value::Object(object) => Some(object.clone()),
        _ => None,
    }
}

fn bound_root(window: &DependencyObject) -> Option<Rc<ContentRoot>> {
    window
        .class_data::<WindowState, _>(|state| state.content_root.clone())
        .flatten()
}

/// Entry points for `Microsoft.UI.Xaml.Window`; instances are `Strong<DependencyObject>`.
pub struct Window;

impl Window {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &WINDOW_VTABLE
    }

    /// Whether `object` is a `Window`.
    pub fn is_window(object: &DependencyObject) -> bool {
        std::ptr::eq(object.class(), &WINDOW_VTABLE)
    }

    /// `Window.Title`.
    pub fn title(window: &DependencyObject) -> String {
        match window.get_value(PropertyIndex(PROP_WINDOW_TITLE)) {
            Value::Str(title) => title.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `Window.Title`.
    pub fn set_title(window: &DependencyObject, title: &str) {
        let _ = window.set_value(PropertyIndex(PROP_WINDOW_TITLE), Value::Str(Rc::from(title)));
    }

    /// `Window.Content`.
    pub fn content(window: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object_value(&window.get_value(PropertyIndex(PROP_WINDOW_CONTENT)))
    }

    /// Sets `Window.Content`; with a bound root the content becomes its root visual.
    pub fn set_content(
        window: &DependencyObject,
        content: Option<Strong<DependencyObject>>,
    ) -> Result<(), LiveTreeError> {
        if let (Some(root), Some(content)) = (bound_root(window), &content) {
            // Validate first so a refused root visual changes nothing.
            root.set_root_visual(Some(content.clone()))?;
        }
        let value = content.map_or(Value::Null, Value::Object);
        let _ = window.set_value(PropertyIndex(PROP_WINDOW_CONTENT), value);
        Ok(())
    }

    /// Binds `window` to the host's `root`: the root takes the window's content and size
    /// changes, and `Activate` asks the host for a frame for the root's host window.
    pub fn bind_content_root(
        window: &DependencyObject,
        root: Rc<ContentRoot>,
    ) -> Result<(), LiveTreeError> {
        root.set_root_visual(Self::content(window))?;
        let size = root.size();
        root.input_state().borrow_mut().window = Some(Weak::from_ref(window));
        window.class_data_mut::<WindowState, _>(|state| state.content_root = Some(root));
        Self::store_bounds(window, size);
        Ok(())
    }

    /// The content root a host bound, if any (the window's `XamlRoot` owner).
    pub fn content_root(window: &DependencyObject) -> Option<Rc<ContentRoot>> {
        bound_root(window)
    }

    /// `Window.Bounds`, in DIPs.
    pub fn bounds(window: &DependencyObject) -> Rect {
        match window.get_value(PropertyIndex(PROP_WINDOW_BOUNDS)) {
            Value::Struct(StructValue::Rect(rect)) => rect,
            _ => Rect::default(),
        }
    }

    /// `Window.Visible`.
    pub fn visible(window: &DependencyObject) -> bool {
        matches!(window.get_value(PropertyIndex(PROP_WINDOW_VISIBLE)), Value::Bool(true))
    }

    /// `Window.DispatcherQueue`: the UI thread's queue.
    pub fn dispatcher_queue() -> Option<DispatcherQueue> {
        DispatcherQueue::get_for_current_thread()
    }

    /// `Window.Activate`: shows the window (raising `VisibilityChanged` the first time), raises
    /// `Activated` (`CodeActivated`) and asks the host for a frame. A closed window ignores it.
    pub fn activate(window: &DependencyObject) {
        if Self::is_closed(window) {
            return;
        }
        Self::set_visible(window, true);
        Self::raise_activated(window, WINDOW_ACTIVATION_STATE_CODE_ACTIVATED);
        if let Some(root) = bound_root(window) {
            uno_host::services::request_frame(root.host_window());
        }
    }

    /// The window that is bound to `root`. A closed or rebound window no longer owns this root. No
    /// borrow is open when this returns, so the caller can run code of the app.
    fn of_root(root: &ContentRoot) -> Option<Strong<DependencyObject>> {
        let window = root.input_state().borrow().window.as_ref().and_then(Weak::upgrade)?;
        bound_root(&window).is_some_and(|bound| std::ptr::eq(&*bound, root)).then_some(window)
    }

    pub(crate) fn on_host_deactivated(root: &ContentRoot) {
        if let Some(window) = Self::of_root(root) {
            Self::raise_activated(&window, WINDOW_ACTIVATION_STATE_DEACTIVATED);
        }
    }

    fn raise_activated(window: &DependencyObject, window_activation_state: i32) {
        let mut args = RoutedEventArgs::new();
        args.set_payload(WindowActivatedEventArgs { window_activation_state });
        events::raise_direct_event(window, EventIndex(EVENT_WINDOW_ACTIVATED), &mut args);
    }

    /// `Window.Close`: raises `Closed`; unless a handler sets `Handled`, hides the window and
    /// detaches its content from the bound root. Returns whether the window closed.
    pub fn close(window: &DependencyObject) -> bool {
        if Self::is_closed(window) {
            return true;
        }
        let mut args = RoutedEventArgs::new();
        if events::raise_direct_event(window, EventIndex(EVENT_WINDOW_CLOSED), &mut args) {
            return false;
        }
        window.class_data_mut::<WindowState, _>(|state| state.closed = true);
        Self::set_visible(window, false);
        if let Some(root) = window
            .class_data_mut::<WindowState, _>(|state| state.content_root.take())
            .flatten()
        {
            let _ = root.set_root_visual(None);
        }
        true
    }

    /// Whether `Close` completed on `window`.
    pub fn is_closed(window: &DependencyObject) -> bool {
        window
            .class_data::<WindowState, _>(|state| state.closed)
            .unwrap_or(false)
    }

    /// Host entry: the window's client area changed to `size` DIPs. With a bound root the rest
    /// comes out of [`ContentRoot::set_size`], and the size of before does nothing; a window without
    /// one updates `Bounds` and raises `SizeChanged`.
    pub fn on_host_size_changed(window: &DependencyObject, size: SizeF) {
        if let Some(root) = bound_root(window) {
            root.set_size(size);
            return;
        }
        Self::store_bounds(window, size);
        Self::raise_size_changed(window, size);
    }

    /// The bound window of `root` takes its new size as `Bounds`, before any event.
    pub(crate) fn store_bounds_of(root: &ContentRoot) {
        if let Some(window) = Self::of_root(root) {
            Self::store_bounds(&window, root.size());
        }
    }

    /// `SizeChanged` of the bound window of `root`.
    pub(crate) fn on_root_size_changed(root: &ContentRoot) {
        if let Some(window) = Self::of_root(root) {
            Self::raise_size_changed(&window, root.size());
        }
    }

    fn raise_size_changed(window: &DependencyObject, size: SizeF) {
        let mut args = RoutedEventArgs::new();
        args.set_payload(WindowSizeChangedEventArgs {
            size: Size {
                width: f64::from(size.width),
                height: f64::from(size.height),
            },
        });
        events::raise_direct_event(window, EventIndex(EVENT_WINDOW_SIZECHANGED), &mut args);
    }

    fn store_bounds(window: &DependencyObject, size: SizeF) {
        let _ = window.set_value_internal(
            PropertyIndex(PROP_WINDOW_BOUNDS),
            Value::Struct(StructValue::Rect(Rect {
                x: 0.0,
                y: 0.0,
                width: f64::from(size.width),
                height: f64::from(size.height),
            })),
        );
    }

    fn set_visible(window: &DependencyObject, visible: bool) {
        if Self::visible(window) == visible {
            return;
        }
        let _ = window.set_value_internal(PropertyIndex(PROP_WINDOW_VISIBLE), Value::Bool(visible));
        let mut args = RoutedEventArgs::new();
        args.set_payload(WindowVisibilityChangedEventArgs { visible });
        events::raise_direct_event(window, EventIndex(EVENT_WINDOW_VISIBILITYCHANGED), &mut args);
    }

    fn add_handler(
        window: &Strong<DependencyObject>,
        event: u32,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        events::add_handler_record(window, EventIndex(event), handler, ctx, release, false)
    }

    /// `Window.Activated += handler` (payload [`WindowActivatedEventArgs`]).
    pub fn add_activated_handler(
        window: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        Self::add_handler(window, EVENT_WINDOW_ACTIVATED, handler, ctx, release)
    }

    /// `Window.Closed += handler`; setting `Handled` cancels the close.
    pub fn add_closed_handler(
        window: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        Self::add_handler(window, EVENT_WINDOW_CLOSED, handler, ctx, release)
    }

    /// `Window.SizeChanged += handler` (payload [`WindowSizeChangedEventArgs`]).
    pub fn add_size_changed_handler(
        window: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        Self::add_handler(window, EVENT_WINDOW_SIZECHANGED, handler, ctx, release)
    }

    /// `Window.VisibilityChanged += handler` (payload [`WindowVisibilityChangedEventArgs`]).
    pub fn add_visibility_changed_handler(
        window: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        Self::add_handler(window, EVENT_WINDOW_VISIBILITYCHANGED, handler, ctx, release)
    }

    /// Removes a handler added by one of the `add_*_handler` functions.
    pub fn remove_handler(window: &DependencyObject, token: HandlerToken) -> bool {
        events::remove_handler_record(window, token).is_some()
    }
}
