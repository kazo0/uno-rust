//! Dependency property system (OBJM-02/03/04/05): non-generic `Value`, `DependencyProperty`,
//! `DependencyObject`, `ClassVTable`, sparse store, WinUI value precedence, inheritance resolution.
//!
//! Filled by plans 02-09, 02-10, 02-12, 02-13 and 02-15. Plan 02-09 lands the core: `Value`,
//! `ClassVTable`, `DependencyObject`, the sparse store with Local and Default resolution, the
//! change-callout pipeline with observers, host-defined custom DPs with `PropertyMetadata`
//! (default, `CreateDefaultValueCallback`, changed), `Foreign` values and `SolidColorBrush`.
//! Plan 02-10 adds the precedence stack: style and built-in style levels, the animation
//! modifier, the template-bound bit and `GetAnimationBaseValue`.

#![forbid(unsafe_code)]

pub mod class_vtable;
pub mod collection;
pub mod dependency_object;
pub mod dependency_property;
pub mod diagnostics;
pub mod events;
pub mod expression;
pub mod handler_nesting;
pub mod inherited_properties;
pub mod markup_service;
pub mod modified_value;
pub mod namescope;
pub mod property_system;
pub mod solid_color_brush;
pub mod text_formatting;
pub mod theming;
pub mod value;
mod value_buffer;
#[doc(hidden)]
pub mod visual_sync;

pub use class_vtable::{
    BringIntoViewRequestedFn, ClassVTable, CollectionFn, ConnectionFn, GoToElementStateCoreFn, GoToStateCoreFn,
    LaunchActivatedEventArgs, OnApplyTemplateFn, OnCreateAutomationPeerFn, OnLaunchedFn, ScrollerViewport,
    ScrollerViewportFn, UnhandledExceptionEventArgs, UnhandledExceptionFn,
};
pub use collection::{CollectionChange, CollectionSource, VectorChangedFn};
pub use dependency_object::{ANY_PROPERTY, DependencyObject, LocalValue, PropertyChangedCallbackFn};
pub use diagnostics::{DiagnosticKind, DiagnosticRecord};
pub use events::{EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn};
pub use expression::PropertyExpression;
pub use dependency_property::{
    ChangedFn, CreateDefaultFn, DependencyProperty, PropertyChange, PropertyError, PropertyMetadata,
};
pub use inherited_properties::{get_value_inherited, property_inherits};
pub use markup_service::{MarkupExtensionError, MarkupServiceProvider, ProvideValueFn};
pub use modified_value::BaseSource;
pub use solid_color_brush::{Brush, SolidColorBrush};
pub use text_formatting::{TextFamily, corresponding_property, family_of};
pub use theming::{
    Theme, ThemeChangedFn, effective_theme, notify_theme_changed, notify_theme_changed_force_refresh,
    register_post_theme_changed_listener, register_theme_changed_listener,
    unregister_theme_changed_listener,
};
pub use value::{StructValue, Value};
