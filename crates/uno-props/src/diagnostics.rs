//! The strict diagnostics sink (F-2, D-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!     (`DebugSettings::BindingFailed` / missing template part and state fallbacks)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/VisualStateManager.cs (permissive missing state)
//!
//! D-06: strict diagnostics are a host-set policy, not a build feature. The sink is a
//! thread-local `strict: Cell<bool>` plus a `RefCell<Vec<DiagnosticRecord>>`, shaped like the
//! live-tree observer. With strict off (the WinUI-faithful default) `record` is a no-op and
//! behaviour is unchanged; with strict on every unresolved template part, visual state,
//! `TemplateBinding`, `ThemeResource` key, storyboard target, broken binding path, failed
//! conversion or failed setter records a diagnostic that tests drain with [`take_records`].
//! The core reads no environment or configuration for the flag.
//!
//! A record holds its target weakly so diagnostics never keep a dead object alive (T-04-04).
//!
//! XAML-07: a record carries the XAML `file:line:column` of the site that produced it. The
//! loader runs each node under [`with_position`], and `record` attaches the current position,
//! so the Phase 4 sites (theme resources, template bindings, storyboard targets, visual states)
//! report positions without knowing about XAML. The list is bounded
//! ([`MAX_DIAGNOSTIC_RECORDS`]) and strings are capped ([`MAX_DIAGNOSTIC_MESSAGE_BYTES`]) so a
//! hostile document cannot grow it without limit (T-06-08).

use std::cell::{Cell, RefCell};
use std::fmt;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::PropertyIndex;

use crate::dependency_object::DependencyObject;

/// Which unresolved thing was recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiagnosticKind {
    /// `GetTemplateChild` could not find a named template part.
    TemplatePartMissing,
    /// `VisualStateManager.GoToState` could not find the requested state.
    VisualStateMissing,
    /// A `TemplateBinding` could not resolve its source property.
    TemplateBindingUnresolved,
    /// A `ThemeResource` key could not be resolved.
    ThemeResourceUnresolved,
    /// A storyboard target (name or property) could not be resolved.
    StoryboardTargetUnresolved,
    /// A binding path could not be resolved.
    BindingPathBroken,
    /// A binding value converter failed.
    BindingConvertFailed,
    /// A binding could not set its target property.
    BindingSetterFailed,
    /// An `x:Uid` or `ms-resource:` key, or a package asset, could not be resolved.
    ResourceUnresolved,
    /// Code of the app that started itself again without an end was stopped
    /// (`crate::handler_nesting`).
    HandlersStopped,
    /// A number of the app that cannot be used was replaced.
    NumberReplaced,
}

/// Records kept per thread; further records are dropped until the next [`take_records`].
pub const MAX_DIAGNOSTIC_RECORDS: usize = 10_000;

/// `key_or_path` and `reason` are truncated to this many bytes (on a char boundary).
pub const MAX_DIAGNOSTIC_MESSAGE_BYTES: usize = 512;

/// A 1-based position in a XAML document.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct XamlPosition {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

impl fmt::Display for XamlPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.column)
    }
}

/// One recorded diagnostic. `target` is weak so the record does not keep the object alive.
#[derive(Clone)]
pub struct DiagnosticRecord {
    pub kind: DiagnosticKind,
    pub target: Weak<DependencyObject>,
    pub property: Option<PropertyIndex>,
    pub key_or_path: String,
    pub reason: String,
    /// The XAML site the diagnostic came from, when it came from loaded XAML.
    pub position: Option<XamlPosition>,
}

impl DiagnosticRecord {
    /// Upgrades the weak target, or `None` once the object has been released.
    pub fn upgrade_target(&self) -> Option<Strong<DependencyObject>> {
        self.target.upgrade()
    }
}

impl fmt::Debug for DiagnosticRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiagnosticRecord")
            .field("kind", &self.kind)
            .field("property", &self.property)
            .field("key_or_path", &self.key_or_path)
            .field("reason", &self.reason)
            .field("position", &self.position)
            .finish()
    }
}

/// `file:line:column: Kind: key_or_path: reason` (`<unknown>` when there is no position).
impl fmt::Display for DiagnosticRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.position {
            Some(position) => write!(f, "{position}: ")?,
            None => f.write_str("<unknown>: ")?,
        }
        write!(f, "{:?}: {}: {}", self.kind, self.key_or_path, self.reason)
    }
}

thread_local! {
    static STRICT: Cell<bool> = const { Cell::new(false) };
    static RECORDS: RefCell<Vec<DiagnosticRecord>> = const { RefCell::new(Vec::new()) };
    static POSITION: RefCell<Option<XamlPosition>> = const { RefCell::new(None) };
}

/// Runs `f` with `pos` as this thread's current XAML position; the previous position is
/// restored afterwards, also when `f` panics.
pub fn with_position<R>(pos: Option<XamlPosition>, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<XamlPosition>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let previous = self.0.take();
            POSITION.with(|current| *current.borrow_mut() = previous);
        }
    }
    let _restore = Restore(POSITION.with(|current| current.replace(pos)));
    f()
}

/// The current XAML position (set by [`with_position`]).
pub fn current_position() -> Option<XamlPosition> {
    POSITION.try_with(|current| current.borrow().clone()).ok().flatten()
}

/// Sets this thread's strict-diagnostics flag. Off (permissive) by default.
pub fn set_strict(strict: bool) {
    STRICT.with(|cell| cell.set(strict));
}

/// Whether strict diagnostics are currently on for this thread.
pub fn strict() -> bool {
    STRICT.with(Cell::get)
}

/// Records a diagnostic when strict mode is on. A no-op when strict is off.
pub fn record(
    kind: DiagnosticKind,
    target: &DependencyObject,
    property: Option<PropertyIndex>,
    key_or_path: &str,
    reason: &str,
) {
    record_positioned(kind, target, property, key_or_path, reason, None);
}

/// [`record`] at an explicit position; `None` uses the current [`with_position`] position.
pub fn record_positioned(
    kind: DiagnosticKind,
    target: &DependencyObject,
    property: Option<PropertyIndex>,
    key_or_path: &str,
    reason: &str,
    pos: Option<XamlPosition>,
) {
    if !strict() {
        return;
    }
    push(kind, target, property, key_or_path, reason, pos);
}

/// Records a diagnostic regardless of the strict flag. Binding failures use this: WinUI
/// always traces a failed binding (BIND-04, research Pattern 8), so the structured record is
/// written in permissive mode too; behaviour is otherwise unchanged.
pub fn record_always(
    kind: DiagnosticKind,
    target: &DependencyObject,
    property: Option<PropertyIndex>,
    key_or_path: &str,
    reason: &str,
) {
    push(kind, target, property, key_or_path, reason, None);
}

fn push(
    kind: DiagnosticKind,
    target: &DependencyObject,
    property: Option<PropertyIndex>,
    key_or_path: &str,
    reason: &str,
    pos: Option<XamlPosition>,
) {
    // While the thread ends the list may be gone already.
    let _ = RECORDS.try_with(|records| {
        let mut records = records.borrow_mut();
        if records.len() >= MAX_DIAGNOSTIC_RECORDS {
            return;
        }
        records.push(DiagnosticRecord {
            kind,
            target: Weak::from_ref(target),
            property,
            key_or_path: capped(key_or_path),
            reason: capped(reason),
            position: pos.or_else(current_position),
        });
    });
}

fn capped(text: &str) -> String {
    let mut end = text.len().min(MAX_DIAGNOSTIC_MESSAGE_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

/// Drains and returns the diagnostics recorded on this thread since the last drain.
pub fn take_records() -> Vec<DiagnosticRecord> {
    RECORDS.with(|records| std::mem::take(&mut *records.borrow_mut()))
}
