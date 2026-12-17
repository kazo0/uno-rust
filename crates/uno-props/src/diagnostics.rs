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
}

/// One recorded diagnostic. `target` is weak so the record does not keep the object alive.
#[derive(Clone)]
pub struct DiagnosticRecord {
    pub kind: DiagnosticKind,
    pub target: Weak<DependencyObject>,
    pub property: Option<PropertyIndex>,
    pub key_or_path: String,
    pub reason: String,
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
            .finish()
    }
}

thread_local! {
    static STRICT: Cell<bool> = const { Cell::new(false) };
    static RECORDS: RefCell<Vec<DiagnosticRecord>> = const { RefCell::new(Vec::new()) };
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
    if !strict() {
        return;
    }
    record_always(kind, target, property, key_or_path, reason);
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
    RECORDS.with(|records| {
        records.borrow_mut().push(DiagnosticRecord {
            kind,
            target: Weak::from_ref(target),
            property,
            key_or_path: key_or_path.to_string(),
            reason: reason.to_string(),
        });
    });
}

/// Drains and returns the diagnostics recorded on this thread since the last drain.
pub fn take_records() -> Vec<DiagnosticRecord> {
    RECORDS.with(|records| std::mem::take(&mut *records.borrow_mut()))
}
