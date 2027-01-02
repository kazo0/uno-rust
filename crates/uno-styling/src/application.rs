//! `Microsoft.UI.Xaml.Application` (RES-05, D-01a): the thread-local `Current`, `Resources`,
//! `RequestedTheme` and `DebugSettings` (D-04a).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkApplication_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Application.cs
//! Implements: Microsoft.UI.Xaml.Application
//!
//! D-01a: the public surface matches the WinUI IDL (`Current`, `Resources`, `RequestedTheme`,
//! `DebugSettings`, `FocusVisualKind`, `HighContrastAdjustment`). There is no public
//! `ActualTheme`, `ActualThemeChanged` or `HighContrast`: the application-level actual theme and
//! high-contrast state are internal (the provider's base theme plus `RequestedTheme`) and drive
//! each element's `ActualTheme`.
//!
//! D-13: setting `Application.RequestedTheme` at runtime is allowed (Uno behaviour; WinUI
//! returns `E_NOT_SUPPORTED` after app.xaml has loaded) and drives the theme walk. The
//! deviation is recorded in `tracking/deviations/04-05-application-requested-theme-runtime-set.md`.
//! `Application.Resources` is the application-level dictionary seam `resource_resolver` reads.
//!
//! Launch (APP-01, D-05/D-06): `Application::start_with_object` installs the app object as
//! `Current`, creates the app's `Window` through the constructor seam `uno-element` installs
//! (`install_window_factory`; this crate never depends on `uno-element`), then runs the app
//! subclass's `on_launched` slot (Uno `Application.InvokeOnLaunched`).
//! Every thread-local is copied out before a slot runs, so no borrow is held across it.
//!
//! `UnhandledException` (Uno `Application.RaiseRecoverableUnhandledException`): the app
//! subclass's `unhandled_exception` slot and then every subscriber see the args; the call
//! returns `Handled`. Handlers that were stopped because they start each other again without an end
//! (`uno_props::handler_nesting`) are reported this way too. A panic in `on_launched` is raised this way, and resumes unwinding when no
//! handler handled it (Uno `InvokeOnLaunched` rethrows).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_APPLICATION_DEBUGSETTINGS, PROP_APPLICATION_REQUESTEDTHEME, PROP_APPLICATION_RESOURCES,
    TYPE_APPLICATION, TYPE_DEPENDENCYOBJECT,
};
use uno_props::{
    ClassVTable, DependencyObject, LaunchActivatedEventArgs, LocalValue, PropertyChange,
    PropertyError, Theme, UnhandledExceptionEventArgs, Value, handler_nesting,
};

use crate::debug_settings::DebugSettings;
use crate::framework_theming;
use crate::resource_dictionary::{ResourceDictionary, XamlLoadError, load_xaml_uri};

/// `Microsoft.UI.Xaml.ApplicationTheme.Light` (0).
pub const APPLICATION_THEME_LIGHT: i64 = 0;
/// `Microsoft.UI.Xaml.ApplicationTheme.Dark` (1).
pub const APPLICATION_THEME_DARK: i64 = 1;

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static APPLICATION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPLICATION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_application),
    ..ClassVTable::EMPTY
};

/// The window constructor seam (D-06): `uno-element` owns `Window` and installs its
/// constructor and close entry here, so `Application` owns its window without a crate cycle.
#[derive(Clone, Copy)]
pub struct WindowFactory {
    /// Creates the app's `Window` (`Window()` constructor).
    pub create: fn() -> Strong<DependencyObject>,
    /// Closes a window created by `create` (`Window.Close`), used by `Application::exit`.
    pub close: fn(&Strong<DependencyObject>),
}

/// Why `Application::start` did not launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationError {
    /// No window constructor is installed: call `uno_element::window::install_window_factory`
    /// (or [`install_window_factory`]) before starting the app.
    NoWindowFactory,
    /// The app object is not an `Application` (or a subclass of it).
    NotApplication,
}

impl std::fmt::Display for ApplicationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApplicationError::NoWindowFactory => f.write_str("no window factory is installed"),
            ApplicationError::NotApplication => f.write_str("the app object is not an Application"),
        }
    }
}

impl std::error::Error for ApplicationError {}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static CURRENT: ManuallyDrop<RefCell<Option<Strong<DependencyObject>>>> = const { ManuallyDrop::new(RefCell::new(None)) };
    /// The installed window constructor seam (append-only: a later install replaces it).
    static WINDOW_FACTORY: Cell<Option<WindowFactory>> = const { Cell::new(None) };
    /// The window the running app owns (`Application::window`).
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static WINDOW: ManuallyDrop<RefCell<Option<Strong<DependencyObject>>>> = const { ManuallyDrop::new(RefCell::new(None)) };
    /// `Application.UnhandledException` subscribers, in registration order.
    static UNHANDLED_HANDLERS: RefCell<UnhandledHandlers> = const { RefCell::new(UnhandledHandlers { next: 0, handlers: Vec::new() }) };
}

/// An `Application.UnhandledException` subscriber (function pointer plus context).
pub type UnhandledExceptionHandlerFn =
    extern "C" fn(ctx: *mut c_void, args: &mut UnhandledExceptionEventArgs);

struct UnhandledHandlers {
    next: u64,
    handlers: Vec<(u64, UnhandledExceptionHandlerFn, *mut c_void)>,
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unhandled exception".to_string())
}

/// Installs the window constructor seam on this thread. `uno-element`'s
/// `window::install_window_factory()` calls this; tests may install their own factory.
pub fn install_window_factory(factory: WindowFactory) {
    WINDOW_FACTORY.with(|slot| slot.set(Some(factory)));
}

fn create_application(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_application_with(type_index, &APPLICATION_VTABLE)
}

fn create_application_with(
    type_index: TypeIndex,
    class: &'static ClassVTable,
) -> Strong<DependencyObject> {
    handler_nesting::set_reporter(Application::raise_recoverable_unhandled_exception);
    let application = DependencyObject::with_type(type_index, class);
    // A runtime `RequestedTheme` set drives the theme walk (D-13). The observer runs after the
    // store mutation with no borrow held.
    application.register_framework_callback(
        PropertyIndex(PROP_APPLICATION_REQUESTEDTHEME),
        application_requested_theme_changed,
        std::ptr::null_mut(),
    );
    application
}

extern "C" fn application_requested_theme_changed(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    uno_props::theming::set_base_theme(framework_theming::effective_base_theme());
    framework_theming::notify_theme_changed_roots();
}

fn application_theme_to_theme(theme: i64) -> Theme {
    match theme {
        APPLICATION_THEME_DARK => Theme::Dark,
        _ => Theme::Light,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Application`; instances are `Strong<DependencyObject>`.
pub struct Application;

impl Application {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &APPLICATION_VTABLE
    }

    /// Creates an instance of an `Application` subclass whose vtable is `class` (its `base`
    /// chain must reach [`Application::class_vtable`]); the subclass supplies `on_launched`.
    pub fn create_subclass(class: &'static ClassVTable) -> Strong<DependencyObject> {
        create_application_with(class.type_index, class)
    }

    /// `Application.Start(callback)` (D-05): creates the app object with `create` and launches
    /// it through [`Application::start_with_object`], the single launch path.
    pub fn start(create: fn() -> Strong<DependencyObject>) -> Result<(), ApplicationError> {
        Self::start_with_object(create())
    }

    /// Launches `app` (an `Application` subclass instance): `app` becomes `Current`, the
    /// framework creates and owns its `Window` through the installed factory, then the app's
    /// `on_launched` slot runs once (`FrameworkApplication::StartOnCurrentThread`, Uno
    /// `Application.InvokeOnLaunched`). No borrow is held across the factory or the slot.
    pub fn start_with_object(app: Strong<DependencyObject>) -> Result<(), ApplicationError> {
        let is_application = std::iter::successors(Some(app.class()), |class| class.base)
            .any(|class| std::ptr::eq(class, &APPLICATION_VTABLE));
        if !is_application {
            return Err(ApplicationError::NotApplication);
        }
        let factory = WINDOW_FACTORY
            .with(Cell::get)
            .ok_or(ApplicationError::NoWindowFactory)?;
        CURRENT.with(|cell| *cell.borrow_mut() = Some(app.clone()));
        let window = (factory.create)();
        WINDOW.with(|cell| *cell.borrow_mut() = Some(window));
        if let Some(on_launched) = app.class().find_on_launched() {
            let mut args = LaunchActivatedEventArgs { arguments: String::new(), kind: 0 };
            let launched = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                on_launched(&app, &mut args);
            }));
            if let Err(payload) = launched
                && !Self::raise_recoverable_unhandled_exception(&panic_message(&*payload))
            {
                std::panic::resume_unwind(payload);
            }
        }
        Ok(())
    }

    /// The window the running app owns (created by `start`), if any.
    pub fn window() -> Option<Strong<DependencyObject>> {
        WINDOW.with(|cell| cell.borrow().clone())
    }

    /// `Application.Exit`: closes the app's window through the installed factory's `close`
    /// entry and releases it. The window's `Closed` handlers run with no borrow held.
    pub fn exit() {
        let window = WINDOW.with(|cell| cell.borrow_mut().take());
        let factory = WINDOW_FACTORY.with(Cell::get);
        if let (Some(window), Some(factory)) = (window, factory) {
            (factory.close)(&window);
        }
    }

    /// `Application.UnhandledException += handler`; returns a token for
    /// [`Application::remove_unhandled_exception`].
    pub fn add_unhandled_exception(handler: UnhandledExceptionHandlerFn, ctx: *mut c_void) -> u64 {
        // A subscriber hears of stopped handlers without an `Application` too.
        handler_nesting::set_reporter(Self::raise_recoverable_unhandled_exception);
        UNHANDLED_HANDLERS.with(|list| {
            let mut list = list.borrow_mut();
            list.next += 1;
            let token = list.next;
            list.handlers.push((token, handler, ctx));
            token
        })
    }

    /// `Application.UnhandledException -= token`; returns whether a handler was removed.
    pub fn remove_unhandled_exception(token: u64) -> bool {
        UNHANDLED_HANDLERS.with(|list| {
            let mut list = list.borrow_mut();
            let before = list.handlers.len();
            list.handlers.retain(|(t, _, _)| *t != token);
            list.handlers.len() != before
        })
    }

    /// `Application.RaiseRecoverableUnhandledException`: raises `UnhandledException` with
    /// `message` (the app subclass's `unhandled_exception` slot first, then the subscribers)
    /// and returns `Handled`. A caller propagates the exception when this returns `false`. No
    /// borrow is held while a handler runs (T-06-12).
    pub fn raise_recoverable_unhandled_exception(message: &str) -> bool {
        use handler_nesting::{Listener, Raised};

        // An explicit raise can recurse through either entry point. When reporting a
        // guard stop, handler_nesting already suppresses a second report of that stop.
        const RAISED: Raised = Raised::Text("The handlers of Application.UnhandledException keep raising exceptions.");
        let mut args = UnhandledExceptionEventArgs { message: message.to_string(), handled: false };
        if let Some(app) = Self::existing()
            && let Some(slot) = app.class().find_unhandled_exception()
            && let Some(_nested) = handler_nesting::enter(RAISED, slot as usize, 0, Some(&app), Listener::App)
        {
            slot(&app, &mut args);
        }
        // While the thread ends the list may be gone already.
        let handlers: Vec<_> =
            UNHANDLED_HANDLERS.try_with(|list| list.borrow().handlers.clone()).unwrap_or_default();
        for (_, handler, ctx) in handlers {
            if let Some(_nested) = handler_nesting::enter(RAISED, handler as usize, ctx.addr(), None, Listener::App) {
                handler(ctx, &mut args);
            }
        }
        args.handled
    }

    /// `Application.Current`: the thread's application, created lazily on first access.
    pub fn current() -> Strong<DependencyObject> {
        CURRENT.with(|cell| {
            if let Some(application) = cell.borrow().as_ref() {
                return application.clone();
            }
            let application = create_application(TypeIndex(TYPE_APPLICATION));
            *cell.borrow_mut() = Some(application.clone());
            application
        })
    }

    /// The thread's application when one already exists (`FrameworkApplication::GetCurrentNoRef`);
    /// never creates one.
    pub fn existing() -> Option<Strong<DependencyObject>> {
        CURRENT.try_with(|cell| cell.borrow().clone()).ok().flatten()
    }

    /// `Application.Resources`: the application resource dictionary, created on first access.
    /// This is the application-level seam `resource_resolver` reads.
    pub fn resources() -> Strong<DependencyObject> {
        let application = Self::current();
        match application.get_value(PropertyIndex(PROP_APPLICATION_RESOURCES)) {
            Value::Object(dictionary) if ResourceDictionary::is_resource_dictionary(&dictionary) => {
                dictionary
            }
            _ => {
                let dictionary = ResourceDictionary::create();
                let _ = application.set_value(
                    PropertyIndex(PROP_APPLICATION_RESOURCES),
                    Value::Object(dictionary.clone()),
                );
                dictionary
            }
        }
    }

    /// Replaces `Application.Resources` with `dictionary` (a `ResourceDictionary`).
    pub fn set_resources(dictionary: &Strong<DependencyObject>) -> Result<(), PropertyError> {
        let application = Self::current();
        application.set_value(
            PropertyIndex(PROP_APPLICATION_RESOURCES),
            Value::Object(dictionary.clone()),
        )
    }

    /// The application's `Resources` when an `Application` already exists and has a dictionary
    /// (the resolver's fallback; never creates an `Application`).
    pub fn existing_resources() -> Option<Strong<DependencyObject>> {
        CURRENT.with(|cell| {
            let borrow = cell.borrow();
            let application = borrow.as_ref()?;
            match application.get_value(PropertyIndex(PROP_APPLICATION_RESOURCES)) {
                Value::Object(dictionary)
                    if ResourceDictionary::is_resource_dictionary(&dictionary) =>
                {
                    Some(dictionary)
                }
                _ => None,
            }
        })
    }

    /// `Application.RequestedTheme` (`ApplicationTheme`: `Light` = 0, `Dark` = 1).
    pub fn requested_theme() -> i64 {
        match Self::current().get_value(PropertyIndex(PROP_APPLICATION_REQUESTEDTHEME)) {
            Value::Enum(theme) => theme,
            _ => APPLICATION_THEME_LIGHT,
        }
    }

    /// Sets `Application.RequestedTheme` at runtime (allowed per D-13, Uno behaviour) and walks
    /// the open popups and the theme roots with the new effective theme.
    pub fn set_requested_theme(theme: i64) -> Result<(), PropertyError> {
        Self::current().set_value(
            PropertyIndex(PROP_APPLICATION_REQUESTEDTHEME),
            Value::Enum(theme),
        )
    }

    /// `Application.DebugSettings`: the application's `DebugSettings`, created on first access.
    pub fn debug_settings() -> Strong<DependencyObject> {
        let application = Self::current();
        match application.get_value(PropertyIndex(PROP_APPLICATION_DEBUGSETTINGS)) {
            Value::Object(settings) if DebugSettings::is_debug_settings(&settings) => settings,
            _ => {
                let settings = DebugSettings::create();
                // `DebugSettings` is read-only in the model: store it through the internal
                // setter (F-6) so later reads return the same instance.
                let _ = application.set_value_internal(
                    PropertyIndex(PROP_APPLICATION_DEBUGSETTINGS),
                    Value::Object(settings.clone()),
                );
                settings
            }
        }
    }

    /// `Application.LoadComponent(uri)`: loads the XAML file at `uri` and returns its new root
    /// object, through the installed XAML loader seam (`install_xaml_loader`).
    pub fn load_component(uri: &str) -> Result<Strong<DependencyObject>, XamlLoadError> {
        load_xaml_uri(uri, None)
    }

    /// `Application.LoadComponent(component, uri)`: loads `uri` into the existing `component`
    /// (the `x:Class` pattern): the document root's members and children are applied to
    /// `component`, whose type must be the root element's type or derive from it.
    pub fn load_component_into(
        component: &Strong<DependencyObject>,
        uri: &str,
    ) -> Result<(), XamlLoadError> {
        load_xaml_uri(uri, Some(component)).map(drop)
    }

    /// The application-level requested theme when `RequestedTheme` was explicitly set at
    /// runtime, else `None` (follow the provider's base theme).
    pub fn explicit_requested_theme() -> Option<Theme> {
        CURRENT.with(|cell| {
            let borrow = cell.borrow();
            let application = borrow.as_ref()?;
            match application.read_local_value(PropertyIndex(PROP_APPLICATION_REQUESTEDTHEME)) {
                LocalValue::Value(Value::Enum(theme)) => Some(application_theme_to_theme(theme)),
                _ => None,
            }
        })
    }

    /// Forgets the app that ended on this thread: the application, its window and the handlers of
    /// `UnhandledException`. The base theme is that of the system again.
    pub fn reset() {
        // Dropped at the end, without a borrow: the app may have code that runs then.
        let _app = (CURRENT.with(|it| it.take()), WINDOW.with(|it| it.take()));
        UNHANDLED_HANDLERS.with_borrow_mut(|list| list.handlers.clear());
        uno_props::theming::set_base_theme(framework_theming::effective_base_theme());
    }
}
