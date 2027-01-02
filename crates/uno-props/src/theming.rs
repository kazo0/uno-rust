//! The per-object effective theme and the theme walk (OBJM-05).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp
//!   winui@14364e6c src/dxaml/xcp/components/theming/inc/Theme.h
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/depends.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Theming.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.Theming.cs
//! Implements: Microsoft.UI.Xaml.FrameworkElement
//!
//! `FrameworkElement.RequestedTheme` is not an inherited dependency property (XamlOM
//! `IsValueInherited` is false; RESEARCH Pitfall 3). Instead every object carries an effective
//! theme (`CDependencyObject::m_theme`, Theme.h:10-19) and `NotifyThemeChanged`
//! (Theming.cpp:110-157) walks the subtree: each element applies its own `RequestedTheme`
//! override (`GetRequestedThemeOverride`, framework.cpp:3269) to the incoming theme, stores
//! it when it changed, and notifies the subtree. Changing `RequestedTheme` starts the walk
//! from the element (`OnRequestedThemeChanged`, framework.cpp:3485), and an element entering
//! the live tree takes its parent's effective theme (`EnterImpl`, depends.cpp:1039-1048).
//!
//! The effective theme is per-object state, not a dependency property value. Theme resource
//! re-resolution is Phase 4; this module provides the walk and the listeners it will hook.
//! The walk is iterative (explicit stack) so a deep tree cannot overflow the stack (T-02-33).

use std::cell::Cell;
use std::collections::BTreeSet;
use std::ffi::c_void;

use uno_base::{ObjFlags, Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, TYPE_UIELEMENT};

use crate::handler_nesting::{self, Listener, Raised};
use crate::dependency_object::DependencyObject;
use crate::inherited_properties::children_of;
use crate::value::Value;

/// `Theming::Theme` (Theme.h:10-19): the effective theme of an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// No theme has been established yet (`Theme::None`).
    None = 0,
    /// The light base theme.
    Light = 1,
    /// The dark base theme.
    Dark = 2,
}

/// A per-object theme-change listener, called with the object's old and new effective theme
/// during a theme walk. Like a property-changed observer it runs with no borrow held.
pub type ThemeChangedFn =
    fn(ctx: *mut c_void, sender: &DependencyObject, old_theme: Theme, new_theme: Theme);

#[derive(Clone, Copy)]
pub(crate) struct ThemeListener {
    pub(crate) token: u64,
    pub(crate) callback: ThemeChangedFn,
    pub(crate) ctx: *mut c_void,
    /// Raised after the subtree walk (descendants first): the `FrameworkElement` theme
    /// listener that updates `ActualTheme` and raises `ActualThemeChanged`
    /// (WinUI `CFrameworkElement::NotifyThemeChangedCore` raises after the subtree walk).
    pub(crate) post_walk: bool,
}

/// Per-object theme state (`CDependencyObject::m_theme` and the walk guard).
pub(crate) struct ThemeState {
    pub(crate) theme: Theme,
    pub(crate) processing: bool,
    pub(crate) listeners: Vec<ThemeListener>,
}

impl Default for ThemeState {
    fn default() -> Self {
        ThemeState {
            theme: Theme::None,
            processing: false,
            listeners: Vec::new(),
        }
    }
}

thread_local! {
    static NEXT_THEME_TOKEN: Cell<u64> = const { Cell::new(1) };
    /// The application base theme (`FrameworkTheming::GetBaseTheme`): the fallback when an
    /// element's `RequestedTheme` returns to `Default` and there is no parent theme.
    static BASE_THEME: Cell<Theme> = const { Cell::new(Theme::Light) };
}

/// Sets the thread's application base theme (host/styling seam; `Light` by default).
pub fn set_base_theme(theme: Theme) {
    BASE_THEME.with(|cell| cell.set(match theme {
        Theme::Dark => Theme::Dark,
        _ => Theme::Light,
    }));
}

/// The thread's application base theme.
pub fn base_theme() -> Theme {
    BASE_THEME.with(Cell::get)
}

/// The object's current effective theme (`CDependencyObject::GetTheme`). `Theme::None` until a
/// theme walk reaches it.
pub fn effective_theme(object: &DependencyObject) -> Theme {
    object.theme.borrow().theme
}

/// Registers a listener notified when `object`'s effective theme changes, returning its token.
/// Normal listeners run pre-order, as the walk visits each node.
pub fn register_theme_changed_listener(
    object: &DependencyObject,
    callback: ThemeChangedFn,
    ctx: *mut c_void,
) -> u64 {
    register_theme_listener(object, callback, ctx, false)
}

/// Registers a listener raised after the subtree walk, descendants before ancestors: an
/// ancestor's handler then observes its descendants' new effective theme (WinUI raises
/// `FrameworkElement.ActualThemeChanged` after `CUIElement::NotifyThemeChangedCore` has
/// notified the subtree).
pub fn register_post_theme_changed_listener(
    object: &DependencyObject,
    callback: ThemeChangedFn,
    ctx: *mut c_void,
) -> u64 {
    register_theme_listener(object, callback, ctx, true)
}

fn register_theme_listener(
    object: &DependencyObject,
    callback: ThemeChangedFn,
    ctx: *mut c_void,
    post_walk: bool,
) -> u64 {
    let token = NEXT_THEME_TOKEN.with(|counter| {
        let token = counter.get();
        counter.set(token.wrapping_add(1));
        token
    });
    object.theme.borrow_mut().listeners.push(ThemeListener {
        token,
        callback,
        ctx,
        post_walk,
    });
    token
}

/// Removes the theme-change listener registered under `token`.
pub fn unregister_theme_changed_listener(object: &DependencyObject, token: u64) {
    object
        .theme
        .borrow_mut()
        .listeners
        .retain(|listener| listener.token != token);
}

/// `CFrameworkElement::GetRequestedThemeOverride` (framework.cpp:3269): an element's own
/// `RequestedTheme` replaces the base theme; `Default` keeps the incoming theme.
fn requested_theme_override(object: &DependencyObject, theme: Theme) -> Theme {
    match object.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME)) {
        Value::Enum(1) => Theme::Light,
        Value::Enum(2) => Theme::Dark,
        _ => theme,
    }
}

/// `CDependencyObject::NotifyThemeChanged` (Theming.cpp:110): walks `object`'s subtree with
/// `theme`, applying each element's `RequestedTheme` override, and notifies listeners of every
/// object whose effective theme changed, in pre-order, once each.
pub fn notify_theme_changed(object: &DependencyObject, theme: Theme) {
    notify_theme_changed_inner(object, theme, false);
}

/// `NotifyThemeChanged(theme, fForceRefresh = true)`: the walk `CCoreServices::NotifyThemeChange`
/// runs on a system theme change (winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:7745-7786).
/// Every node re-resolves its theme references even when its effective theme is unchanged, so a
/// high-contrast flip at the same base theme picks up the HighContrast dictionary values.
pub fn notify_theme_changed_force_refresh(object: &DependencyObject, theme: Theme) {
    notify_theme_changed_inner(object, theme, true);
}

fn notify_theme_changed_inner(object: &DependencyObject, theme: Theme, force_refresh: bool) {
    // A node already inside a walk is skipped (WinUI's IsProcessingThemeWalk guard).
    if object.theme.borrow().processing {
        return;
    }
    let theme = requested_theme_override(object, theme);
    if theme == object.theme.borrow().theme && !force_refresh {
        return;
    }

    object.theme.borrow_mut().processing = true;
    let mut visited: Vec<Strong<DependencyObject>> = Vec::new();
    // Nodes whose effective theme changed, with their old theme; listeners are raised after the
    // walk so every descendant is updated before an ancestor's ActualThemeChanged
    // (WinUI CFrameworkElement::NotifyThemeChangedCore raises after CUIElement::NotifyThemeChangedCore
    // has notified the subtree).
    let mut changed: Vec<(Strong<DependencyObject>, Theme)> = Vec::new();
    let mut stack: Vec<(Strong<DependencyObject>, Theme)> = Vec::new();
    // Cycle guard: every node is queued at most once, whether reached as a tree child or as an
    // object held in a sparse property (T-04-02).
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    seen.insert(ptr_key(object));

    if let Some(old_theme) = apply_theme_to_node(object, theme, force_refresh) {
        notify_theme_listeners(object, old_theme, theme, false);
        if let Some(root) = Weak::from_ref(object).upgrade() {
            changed.push((root, old_theme));
        }
    }
    push_children(object, theme, &mut stack, &mut seen);
    while let Some((node, incoming)) = stack.pop() {
        let effective = requested_theme_override(&node, incoming);
        node.theme.borrow_mut().processing = true;
        visited.push(node.clone());
        if let Some(old_theme) = apply_theme_to_node(&node, effective, force_refresh) {
            notify_theme_listeners(&node, old_theme, effective, false);
            changed.push((node.clone(), old_theme));
        }
        push_children(&node, effective, &mut stack, &mut seen);
    }

    object.theme.borrow_mut().processing = false;
    for node in visited {
        node.theme.borrow_mut().processing = false;
    }

    // Post-walk listeners (ActualTheme/ActualThemeChanged) run descendants first so an
    // ancestor's handler observes the subtree's new effective theme. The walk is over by then, as
    // in WinUI, whose event comes from the queue: a handler may ask for another theme.
    for (node, old_theme) in changed.into_iter().rev() {
        let new_theme = node.theme.borrow().theme;
        notify_theme_listeners(&node, old_theme, new_theme, true);
    }
}

fn ptr_key(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

fn push_children(
    object: &DependencyObject,
    theme: Theme,
    stack: &mut Vec<(Strong<DependencyObject>, Theme)>,
    seen: &mut BTreeSet<usize>,
) {
    let mut children = Vec::new();
    for child in children_of(object) {
        if seen.insert(ptr_key(&child)) {
            children.push(child);
        }
    }
    // WinUI `NotifyThemeChangedCoreImpl` also visits object-valued sparse properties (a
    // `SolidColorBrush` held in a property is notified), skipping objects already pushed as
    // tree children. A live UIElement hears the change from its own place in the tree, where its
    // parent may have another theme (Theming.cpp:215-226, 246-252): the content of an open flyout
    // is reached through `Button.Flyout` too.
    let is_live_element = |value: &Strong<DependencyObject>| {
        value.header().flags().contains(ObjFlags::IN_LIVE_TREE)
            && is_assignable_from(TypeIndex(TYPE_UIELEMENT), value.type_index())
    };
    for value in object.stored_object_values() {
        if !is_live_element(&value) && seen.insert(ptr_key(&value)) {
            children.push(value);
        }
    }
    for child in children.into_iter().rev() {
        stack.push((child, theme));
    }
}

/// Applies the new effective theme and re-resolves property expressions; returns the old theme
/// when the theme changed so the caller can raise listeners after the subtree walk.
fn apply_theme_to_node(
    object: &DependencyObject,
    theme: Theme,
    force_refresh: bool,
) -> Option<Theme> {
    let old_theme = object.theme.borrow().theme;
    if old_theme == theme && !force_refresh {
        return None;
    }
    object.theme.borrow_mut().theme = theme;
    // A default value may come from the theme without a property change.
    crate::visual_sync::mark_self(object);
    // Property expressions (ThemeResource references) re-resolve on the new theme first
    // (`UpdateAllThemeReferences` before property/event notification, Theming.cpp:310); the
    // helper snapshots the map first so no borrow is held while they run.
    crate::expression::on_theme_changed_all(object, theme);
    Some(old_theme)
}

/// Raises `object`'s theme-change listeners of one phase (`post_walk == false`: pre-order
/// listeners; `true`: listeners raised after the subtree walk).
fn notify_theme_listeners(
    object: &DependencyObject,
    old_theme: Theme,
    new_theme: Theme,
    post_walk: bool,
) {
    let listeners: Vec<ThemeListener> = object
        .theme
        .borrow()
        .listeners
        .iter()
        .copied()
        .filter(|listener| listener.post_walk == post_walk)
        .collect();
    for listener in listeners {
        let still_registered = object
            .theme
            .borrow()
            .listeners
            .iter()
            .any(|current| current.token == listener.token);
        if still_registered
            && let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of ThemeChanged keep calling each other."),
                listener.callback as usize,
                listener.ctx.addr(),
                Some(object),
                Listener::Framework,
            )
        {
            (listener.callback)(listener.ctx, object, old_theme, new_theme);
        }
    }
}

/// `CFrameworkElement::OnRequestedThemeChanged` (framework.cpp:3485): a `RequestedTheme`
/// change starts the theme walk at the element. `Dark`/`Light` apply directly; `Default`
/// falls back to the parent's effective theme, or the base (Light) theme when there is none.
pub fn on_requested_theme_changed(object: &DependencyObject) {
    let theme = match object.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME)) {
        Value::Enum(1) => Theme::Light,
        Value::Enum(2) => Theme::Dark,
        _ => {
            let parent_theme = object
                .parent()
                .map(|parent| effective_theme(&parent))
                .unwrap_or(Theme::None);
            // `RequestedTheme` was cleared: unfreeze the theme-related inherited properties at
            // this level (`NotifyThemeChangedForInheritedProperties(theme, false)`,
            // framework.cpp:3517-3520).
            crate::text_formatting::unfreeze_foreground(object);
            if parent_theme == Theme::None {
                base_theme()
            } else {
                parent_theme
            }
        }
    };
    notify_theme_changed_inner(object, theme, false);
}

/// The `EnterImpl` theme block (depends.cpp:1039-1048): an element entering the live tree
/// takes its parent's effective theme when the parent has one and it differs.
pub fn apply_enter_theme(object: &DependencyObject) {
    let Some(parent) = object.parent() else {
        return;
    };
    let parent_theme = effective_theme(&parent);
    if parent_theme != Theme::None && parent_theme != object.theme.borrow().theme {
        notify_theme_changed_inner(object, parent_theme, false);
    }
}
