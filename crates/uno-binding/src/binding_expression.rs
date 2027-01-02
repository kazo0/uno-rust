//! `BindingExpression` (BIND-01): attaches a `Binding` to one target property, resolves its
//! effective source, evaluates the path through a [`PropertyPathListener`] and writes the result
//! to the target at Local precedence.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Binder.cs
//! Implements: Microsoft.UI.Xaml.Data.BindingExpression
//!
//! The expression lives in the target's F-1 expression map: its own Local write reports
//! `is_own_write`, so the store does not detach it, and any other local set detaches it
//! (`on_detach` disconnects everything). A TwoWay binding accepts local sets
//! (`GetCanSetValue`) and pushes them to the source. Activation runs when the binding is set
//! (`OnAttach`) and again on live Enter (`on_enter`), which re-resolves sources that depend on
//! the tree (DataContext, ElementName, RelativeSource). A `DataContext` source follows the
//! target's inherited `DataContext` through a property observer (`DataContextChanged`).
//!
//! The value pipeline is WinUI's (`GetValue`, `ConvertToTarget`): a path that does not fully
//! resolve takes `FallbackValue` (else the target default); a resolved leaf goes through the
//! `Converter`, then a null result takes `TargetNullValue`, then the built-in
//! `DynamicValueConverter`; a failed conversion takes `FallbackValue`. TwoWay updates run the
//! reverse pipeline (`UpdateSourceInternal`).
//!
//! `UpdateSourceTrigger.LostFocus`, which is also what Default means for `TextBox.Text`
//! (BindingExpression_Partial.cpp:355-374), marks the binding dirty when the target property
//! changes. A target that is not the focused element is written back at once, a focused one on
//! its `LostFocus` (1567-1643). Default means PropertyChanged everywhere else.
//!
//! State is `Cell`/`RefCell` fields read and written in short scopes: no borrow is held while
//! the listener, a source, a converter or the target store runs (ADR 0003). Callbacks reach the
//! expression through a small integer id in a thread-local registry, never a raw pointer.
//! Re-entrancy follows `BEState`: a source notification raised by the expression's own source
//! write, and a target change raised by its own target write, are ignored (T-04-19, T-04-21).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::rc::{Rc, Weak as RcWeak};

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{
    PropertyIndex, TypeIndex, is_assignable_from, property_info, type_info,
};
use uno_meta::tables::{
    EVENT_UIELEMENT_LOSTFOCUS, PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_TEXTBOX_TEXT,
    PROP_UIELEMENT_FOCUSSTATE, TYPE_FRAMEWORKELEMENT, TYPE_UIELEMENT, VALUE_KIND_OBJECT,
};
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::inherited_properties::CHILD_DATA_CONTEXT;
use uno_props::{
    DependencyObject, EventIndex, HandlerToken, PropertyChange, PropertyExpression,
    RoutedEventArgs, Value, events, namescope,
};
use uno_styling::{Application, DebugSettings};

use crate::bindable_object::BindingSource;
use crate::binding::{Binding, BindingMode, UpdateSourceTrigger};
use crate::dynamic_value_converter;
use crate::property_path_listener::PropertyPathListener;
use crate::relative_source::{RelativeSource, RelativeSourceMode};

/// `AG_E_LOSTFOCUS_BINDING_REQUIRES_UIELEMENT` (CommonErrors.rc:178).
const LOST_FOCUS_REQUIRES_UI_ELEMENT: &str = "The Target of a two-way Binding using \
    UpdateSourceTrigger.LostFocus must be derived from UIElement.";

/// WinUI `BEState`: which direction the expression is currently transferring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BeState {
    Normal,
    SettingTarget,
    SettingSource,
}

/// The effective source (`m_tpEffectiveSource`).
enum EffectiveSource {
    Value(Value),
    /// The target itself or its templated parent. WinUI holds both through a `ValueWeakReference`:
    /// "We do not want to have a ref-cycle" (BindingExpression_Partial.cpp:667-740).
    Weak(Weak<DependencyObject>),
}

/// Where the effective source came from (`EffectiveSourceType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EffectiveSourceType {
    None,
    BindingSource,
    ElementName,
    Target,
    TemplatedParent,
    DataContext,
}

thread_local! {
    /// `BindingFailedEventArgs.Message` of the `BindingFailed` raise in progress.
    static BINDING_FAILED_MESSAGE: RefCell<Option<Rc<str>>> = const { RefCell::new(None) };
    static EXPRESSIONS: RefCell<BTreeMap<u64, RcWeak<BindingExpression>>> =
        const { RefCell::new(BTreeMap::new()) };
    static NEXT_EXPRESSION: Cell<u64> = const { Cell::new(1) };
}

fn lookup(id: u64) -> Option<Rc<BindingExpression>> {
    EXPRESSIONS.with(|map| map.borrow().get(&id).and_then(RcWeak::upgrade))
}

fn ctx_id(ctx: *mut c_void) -> u64 {
    ctx as usize as u64
}

fn listener_changed(ctx: *mut c_void, value: Option<&Value>) {
    if let Some(expression) = lookup(ctx_id(ctx)) {
        expression.source_changed(value.cloned());
    }
}

extern "C" fn data_context_changed(
    ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    if let Some(expression) = lookup(ctx_id(ctx)) {
        expression.data_context_changed();
    }
}

extern "C" fn target_property_changed(
    ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    if let Some(expression) = lookup(ctx_id(ctx)) {
        expression.target_changed();
    }
}

extern "C" fn target_lost_focus(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(expression) = lookup(ctx_id(ctx)) {
        expression.write_pending_edit();
    }
}

/// A `Binding` attached to one property of one target.
pub struct BindingExpression {
    id: u64,
    binding: Strong<DependencyObject>,
    target: Weak<DependencyObject>,
    property: PropertyIndex,
    state: Cell<BeState>,
    attached: Cell<bool>,
    source_type: Cell<EffectiveSourceType>,
    listener: RefCell<Option<Rc<PropertyPathListener>>>,
    /// `None` when there is none.
    source: RefCell<Option<EffectiveSource>>,
    /// An empty or `.` path binds to the source itself (`SourceAccessPathStep`): no listener.
    source_access: Cell<bool>,
    /// Observer token on the `DataContext` owner (0 when not listening).
    data_context_token: Cell<u64>,
    /// The owner the `DataContext` observer was registered on, so cleanup does not depend on
    /// the current tree position (the owner may have been unparented or re-parented since).
    data_context_owner_ref: RefCell<Option<Weak<DependencyObject>>>,
    /// Observer token on the target property for TwoWay updates (0 when not listening).
    target_token: Cell<u64>,
    /// The target's `LostFocus` handler (`m_fListeningToLostFocus`), when the trigger is LostFocus.
    lost_focus_token: Cell<Option<HandlerToken>>,
    /// The target changed and the source was not written since (`TargetPropertyState::Dirty`).
    dirty: Cell<bool>,
    /// True while the expression itself re-points the listener (activation and DataContext
    /// changes): a OneTime binding transfers only then.
    refreshing: Cell<bool>,
}

impl BindingExpression {
    /// The `Binding` this expression evaluates (`BindingExpression.ParentBinding`).
    pub fn parent_binding(&self) -> &Strong<DependencyObject> {
        &self.binding
    }

    /// Uno `BindingExpression.IsExplicitlySourced` (widened to `RelativeSource`): the binding
    /// names its source (`Source`, `ElementName` or `RelativeSource`) instead of reading the
    /// target's inherited `DataContext`.
    pub fn is_explicitly_sourced(&self) -> bool {
        Binding::source(&self.binding).is_some()
            || Binding::element_name(&self.binding).is_some()
            || Binding::relative_source(&self.binding).is_some_and(|relative_source| {
                RelativeSource::mode(&relative_source) != RelativeSourceMode::None
            })
    }

    /// The target object, while it is alive.
    pub fn target(&self) -> Option<Strong<DependencyObject>> {
        self.target.upgrade()
    }

    /// The target property.
    pub fn target_property(&self) -> PropertyIndex {
        self.property
    }

    /// `BindingExpression.DataItem`: the effective source, if any
    /// (BindingExpression_Partial.cpp:270-272 unwraps the weak reference).
    pub fn data_item(&self) -> Option<Value> {
        match self.source.borrow().as_ref()? {
            EffectiveSource::Value(value) => Some(value.clone()),
            EffectiveSource::Weak(object) => object.upgrade().map(Value::Object),
        }
    }

    /// `BindingExpression.UpdateSource`: pushes the target value to the source now (the
    /// `Explicit` trigger). Only a TwoWay binding with a resolved path updates its source.
    pub fn update_source(&self) {
        if self.attached.get() && self.mode() == BindingMode::TwoWay && self.full_path_exists() {
            self.update_source_internal();
            // Every attempt clears the mark, a failed one too (1497-1503).
            self.dirty.set(false);
        }
    }

    /// `TargetLostFocus` (1622-1643): writes a change that was waiting for the focus to leave.
    fn write_pending_edit(&self) {
        if self.dirty.get() {
            self.update_source();
        }
    }

    fn mode(&self) -> BindingMode {
        Binding::mode(&self.binding)
    }

    fn listener(&self) -> Option<Rc<PropertyPathListener>> {
        self.listener.borrow().clone()
    }

    /// `FullPathExists`: the listener reached the leaf (a source-access path needs a source;
    /// it cannot be written back).
    fn full_path_exists(&self) -> bool {
        !self.source_access.get() && self.listener().is_some_and(|listener| listener.value().is_some())
    }

    /// The target property's `(value_kind, value_type)` (`m_pDP->GetPropertyType()`).
    fn target_type(&self) -> (i32, u32) {
        property_info(self.property)
            .map_or((VALUE_KIND_OBJECT, 0), |info| (info.value_kind(), info.value_type()))
    }

    /// `OnAttach`: connect to the target (TwoWay), resolve the effective source, connect the
    /// listener and transfer once.
    fn attach(&self) {
        let Some(target) = self.target.upgrade() else {
            return;
        };
        self.attached.set(true);
        if !self.connect_to_target(&target) {
            // A failed attach detaches (184-190). The app's `BindingFailed` handler runs last.
            target.detach_expression(self.property);
            self.trace(&target, DiagnosticKind::BindingSetterFailed, LOST_FOCUS_REQUIRES_UI_ELEMENT);
            return;
        }
        let path = Binding::path(&self.binding);
        let path = path.trim();
        if path.is_empty() || path == "." {
            self.source_access.set(true);
            self.calculate_effective_source(&target);
            return;
        }
        match PropertyPathListener::from_path(
            path,
            listener_changed,
            self.id as usize as *mut c_void,
        ) {
            Ok(listener) => *self.listener.borrow_mut() = Some(listener),
            Err(error) => {
                // A malformed path never resolves: the target takes the fallback/default.
                self.trace(&target, DiagnosticKind::BindingPathBroken, &error.to_string());
                let value = self.converted_fallback_or_default(&target);
                self.write_target(&target, value);
                return;
            }
        }
        self.calculate_effective_source(&target);
    }

    /// `ConnectToTarget`: a TwoWay binding whose trigger is not Explicit observes its target
    /// property, and its `LostFocus` when the trigger is LostFocus (334-374). Returns `false`
    /// when that target is no `UIElement` (375-378).
    fn connect_to_target(&self, target: &Strong<DependencyObject>) -> bool {
        let trigger = Binding::update_source_trigger(&self.binding);
        if self.mode() != BindingMode::TwoWay
            || trigger == UpdateSourceTrigger::Explicit
            || self.target_token.get() != 0
        {
            return true;
        }
        let token = target.register_property_changed_callback(
            self.property,
            target_property_changed,
            self.id as usize as *mut c_void,
        );
        self.target_token.set(token);
        if trigger == UpdateSourceTrigger::LostFocus
            || (trigger == UpdateSourceTrigger::Default
                && self.property == PropertyIndex(PROP_TEXTBOX_TEXT))
        {
            if !is_assignable_from(TypeIndex(TYPE_UIELEMENT), target.type_index()) {
                return false;
            }
            // `handled_events_too`: WinUI's LostFocus args have no `Handled`.
            self.lost_focus_token.set(Some(events::add_handler_record(
                target,
                EventIndex(EVENT_UIELEMENT_LOSTFOCUS),
                target_lost_focus,
                self.id as usize as *mut c_void,
                None,
                true,
            )));
        }
        true
    }

    /// `CalculateEffectiveSource` + `ConnectToEffectiveSource`: explicit `Source`, then
    /// `ElementName`, then `RelativeSource`, then the inherited `DataContext`.
    fn calculate_effective_source(&self, target: &Strong<DependencyObject>) {
        if let Some(source) = Binding::source(&self.binding) {
            self.source_type.set(EffectiveSourceType::BindingSource);
            self.stop_listening_for_data_context();
            self.set_source(Some(source));
            return;
        }
        if let Some(name) = Binding::element_name(&self.binding) {
            self.source_type.set(EffectiveSourceType::ElementName);
            let element = namescope::find_name(target, &name);
            if element.is_none() {
                self.trace(
                    target,
                    DiagnosticKind::BindingPathBroken,
                    &format!("cannot find source element with ElementName '{name}'"),
                );
            }
            self.set_source(element.map(Value::Object));
            return;
        }
        if let Some(relative_source) = Binding::relative_source(&self.binding) {
            match RelativeSource::mode(&relative_source) {
                RelativeSourceMode::Self_ => {
                    // `AttachToTarget` (BindingExpression_Partial.cpp:667-690).
                    self.source_type.set(EffectiveSourceType::Target);
                    self.set_source(Some(Value::Object(target.clone())));
                    return;
                }
                RelativeSourceMode::TemplatedParent => {
                    self.source_type.set(EffectiveSourceType::TemplatedParent);
                    let parent = namescope::templated_parent(target);
                    self.set_source(parent.map(Value::Object));
                    return;
                }
                RelativeSourceMode::None => {}
            }
        }
        self.source_type.set(EffectiveSourceType::DataContext);
        self.listen_for_data_context(target);
        let data_context = self.data_context(target);
        self.set_source(data_context);
    }

    /// Sets the effective source and re-evaluates (`ConnectToEffectiveSource` +
    /// `RefreshBindingValue`). An element source that can hold the target is held weakly: Self,
    /// TemplatedParent, and a named element, which may be an ancestor (Uno: `ElementNameSubject`).
    fn set_source(&self, source: Option<Value>) {
        let weak = match &source {
            Some(Value::Object(object))
                if matches!(
                    self.source_type.get(),
                    EffectiveSourceType::ElementName
                        | EffectiveSourceType::Target
                        | EffectiveSourceType::TemplatedParent
                ) =>
            {
                Some(object)
            }
            _ => None,
        };
        *self.source.borrow_mut() = match weak {
            Some(object) => Some(EffectiveSource::Weak(object.downgrade())),
            None => source.clone().map(EffectiveSource::Value),
        };
        self.refreshing.set(true);
        if self.source_access.get() {
            self.source_changed(source);
        } else if let Some(listener) = self.listener() {
            match weak {
                Some(object) => listener.set_source_weak(object),
                None => listener.set_source(source.as_ref().and_then(BindingSource::from_value)),
            }
        }
        self.refreshing.set(false);
    }

    /// The target's effective `DataContext` (`GetDataContext`). A binding on `DataContext`
    /// itself reads the parent's (`GetEffectiveDataContext`), so it does not bind to its own
    /// result.
    fn data_context(&self, target: &Strong<DependencyObject>) -> Option<Value> {
        let owner = self.data_context_owner(target)?;
        match owner.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)) {
            Value::Null => None,
            value => Some(value),
        }
    }

    fn data_context_owner(
        &self,
        target: &Strong<DependencyObject>,
    ) -> Option<Strong<DependencyObject>> {
        if !is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), target.type_index()) {
            return None;
        }
        if self.property == PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT) {
            target.parent()
        } else {
            Some(target.clone())
        }
    }

    /// What to observe on the owner: a binding on `DataContext` follows its parent only where the
    /// parent passes its change on (`FrameworkElement_partial.cpp` 493-512, `Handled`).
    fn data_context_event(&self) -> PropertyIndex {
        if self.property == PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT) {
            CHILD_DATA_CONTEXT
        } else {
            PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)
        }
    }

    fn listen_for_data_context(&self, target: &Strong<DependencyObject>) {
        self.stop_listening_for_data_context();
        let Some(owner) = self.data_context_owner(target) else {
            return;
        };
        let token = owner.register_property_changed_callback(
            self.data_context_event(),
            data_context_changed,
            self.id as usize as *mut c_void,
        );
        self.data_context_token.set(token);
        *self.data_context_owner_ref.borrow_mut() = Some(owner.downgrade());
    }

    fn stop_listening_for_data_context(&self) {
        let token = self.data_context_token.replace(0);
        let owner = self.data_context_owner_ref.borrow_mut().take();
        if token == 0 {
            return;
        }
        if let Some(owner) = owner.and_then(|weak| weak.upgrade()) {
            owner.unregister_property_changed_callback(self.data_context_event(), token);
        }
    }

    /// `DataContextChanged`: re-point the listener at the new DataContext when it changed.
    fn data_context_changed(&self) {
        if !self.attached.get() || self.source_type.get() != EffectiveSourceType::DataContext {
            return;
        }
        let Some(target) = self.target.upgrade() else {
            return;
        };
        let new_source = self.data_context(&target);
        if self.data_item() != new_source {
            self.set_source(new_source);
        }
    }

    /// `SourceChanged` / `UpdateTarget`: the listener delivered a new leaf value (`None` when
    /// the full path does not exist).
    fn source_changed(&self, value: Option<Value>) {
        if !self.attached.get() || self.state.get() != BeState::Normal {
            return;
        }
        // A OneTime binding transfers on activation and DataContext changes only.
        if self.mode() == BindingMode::OneTime && !self.refreshing.get() {
            return;
        }
        let Some(target) = self.target.upgrade() else {
            return;
        };
        let converted = match value {
            Some(value) => self.convert_to_target(&target, value, true),
            None => {
                let broken = self.listener().and_then(|listener| listener.broken_reason());
                if let Some(reason) = broken {
                    self.trace(&target, DiagnosticKind::BindingPathBroken, &reason);
                }
                self.converted_fallback_or_default(&target)
            }
        };
        // A re-entrant converter may have detached the binding (a local set of the target).
        if self.attached.get() {
            self.write_target(&target, converted);
        }
    }

    /// `GetConvertedFallbackOrDefaultValue`.
    fn converted_fallback_or_default(&self, target: &DependencyObject) -> Value {
        let (kind, value_type) = self.target_type();
        Binding::fallback_value(&self.binding)
            .and_then(|fallback| dynamic_value_converter::convert(&fallback, kind, value_type).ok())
            .unwrap_or_else(|| target.default_value_for(self.property))
    }

    /// `GetConvertedTargetNullOrDefaultValue`.
    fn converted_target_null_or_default(&self, target: &DependencyObject) -> Value {
        match Binding::target_null_value(&self.binding) {
            Some(target_null) => self.convert_to_target(target, target_null, false),
            None => target.default_value_for(self.property),
        }
    }

    /// `ConvertToTarget`: Converter, then TargetNullValue for null, then the built-in
    /// conversion; a failed conversion falls back.
    fn convert_to_target(&self, target: &DependencyObject, value: Value, use_target_null: bool) -> Value {
        let (kind, value_type) = self.target_type();
        let mut converted = value;
        if let Some(converter) = Binding::converter(&self.binding) {
            let parameter = Binding::converter_parameter(&self.binding);
            let language = Binding::converter_language(&self.binding);
            match converter.convert(&converted, TypeIndex(value_type), &parameter, &language) {
                Ok(Some(value)) => converted = value,
                // UnsetValue: the fallback or the target default.
                Ok(None) => converted = self.converted_fallback_or_default(target),
                Err(reason) => {
                    self.trace(target, DiagnosticKind::BindingConvertFailed, &reason);
                    return self.converted_fallback_or_default(target);
                }
            }
        }
        if matches!(converted, Value::Null) {
            if use_target_null {
                converted = self.converted_target_null_or_default(target);
            }
        } else if dynamic_value_converter::is_instance_of(&converted, kind, value_type) {
            return converted;
        }
        match dynamic_value_converter::convert(&converted, kind, value_type) {
            Ok(value) => value,
            Err(_) => {
                self.trace(
                    target,
                    DiagnosticKind::BindingConvertFailed,
                    &format!(
                        "cannot convert value '{converted:?}' to target type '{}'",
                        type_name(value_type)
                    ),
                );
                self.converted_fallback_or_default(target)
            }
        }
    }

    /// Writes the target at Local with the own-write guard held (`RefreshExpression`).
    fn write_target(&self, target: &DependencyObject, value: Value) {
        self.state.set(BeState::SettingTarget);
        let result = target.set_value(self.property, value);
        self.state.set(BeState::Normal);
        if let Err(error) = result {
            self.trace(target, DiagnosticKind::BindingSetterFailed, &format!("cannot set target: {error}"));
        }
    }

    /// `TargetChanged` (1567-1611): the target property changed.
    fn target_changed(&self) {
        if !self.attached.get() || self.state.get() != BeState::Normal {
            return;
        }
        if self.lost_focus_token.get().is_some() {
            if !self.full_path_exists() {
                return;
            }
            self.dirty.set(true);
            // `GetFocusedElementNoRef() == target`: only the focused element has a FocusState
            // other than Unfocused (0). The write waits for its LostFocus.
            let focus_state = self
                .target
                .upgrade()
                .map(|target| target.get_value(PropertyIndex(PROP_UIELEMENT_FOCUSSTATE)));
            if matches!(focus_state, Some(Value::Enum(state)) if state != 0) {
                return;
            }
        }
        self.update_source();
    }

    /// `UpdateSourceInternal`: the reverse pipeline, target value -> TargetNullValue check ->
    /// ConvertBack -> built-in conversion to the leaf type -> source write.
    fn update_source_internal(&self) {
        let (Some(target), Some(listener)) = (self.target.upgrade(), self.listener()) else {
            return;
        };
        let mut value = target.get_value(self.property);

        // A target value equal to TargetNullValue writes null to the source.
        if let Some(target_null) = Binding::target_null_value(&self.binding)
            && self.convert_to_target(&target, target_null, true) == value
        {
            value = Value::Null;
        }

        let leaf = listener.leaf_property().and_then(property_info);
        if let Some(converter) = Binding::converter(&self.binding) {
            let parameter = Binding::converter_parameter(&self.binding);
            let language = Binding::converter_language(&self.binding);
            let source_type = TypeIndex(leaf.as_ref().map_or(0, |info| info.value_type()));
            match converter.convert_back(&value, source_type, &parameter, &language) {
                Ok(Some(converted)) => value = converted,
                // UnsetValue stops the transfer silently.
                Ok(None) => return,
                Err(reason) => {
                    self.trace(&target, DiagnosticKind::BindingConvertFailed, &reason);
                    return;
                }
            }
        }

        if let Some(info) = leaf {
            match dynamic_value_converter::convert_back(&value, info.value_kind(), info.value_type()) {
                Ok(converted) => value = converted,
                Err(_) => {
                    self.trace(
                        &target,
                        DiagnosticKind::BindingConvertFailed,
                        &format!(
                            "cannot convert value '{value:?}' back to source type '{}'",
                            type_name(info.value_type())
                        ),
                    );
                    return;
                }
            }
        }

        self.state.set(BeState::SettingSource);
        let result = listener.set_value(value);
        self.state.set(BeState::Normal);
        if let Err(error) = result {
            self.trace(
                &target,
                DiagnosticKind::BindingSetterFailed,
                &format!("cannot save value from target back to source: {error}"),
            );
        }
    }

    /// `TraceSetterFailed` / `TraceConvertFailed` / path errors: always records a structured
    /// diagnostic (BIND-04), and when an application exists with
    /// `DebugSettings.IsBindingTracingEnabled` raises `DebugSettings.BindingFailed`
    /// (`DebugOutput::LogBindingErrorMessage`, D-04a). The core cannot see a debugger, so the
    /// tracing flag alone is the policy (research Pattern 8).
    fn trace(&self, target: &DependencyObject, kind: DiagnosticKind, reason: &str) {
        let path = Binding::path(&self.binding);
        diagnostics::record_always(kind, target, Some(self.property), &path, reason);
        if Application::existing().is_none() {
            return;
        }
        let settings = Application::debug_settings();
        if !DebugSettings::is_binding_tracing_enabled(&settings)
            || !events::has_handler(&settings, DebugSettings::BINDING_FAILED)
        {
            return;
        }
        let message = format!(
            "Error: {prefix}: {reason}. BindingExpression: Path='{path}' DataItem='{item}'; target \
             element is '{element}'; target property is '{property}'",
            prefix = match kind {
                DiagnosticKind::BindingPathBroken => "BindingExpression path error",
                DiagnosticKind::BindingConvertFailed => "Converter failed to convert value",
                _ => "Cannot set value",
            },
            item = self
                .data_item()
                .map_or_else(|| "null".to_string(), |item| value_type_name(&item)),
            element = type_info(target.type_index()).map_or_else(String::new, |t| t.name().to_string()),
            property = property_info(self.property).map_or_else(String::new, |p| p.name().to_string()),
        );
        BINDING_FAILED_MESSAGE.with(|cell| *cell.borrow_mut() = Some(Rc::from(message)));
        let mut args = RoutedEventArgs::new();
        events::raise_direct_event(&settings, DebugSettings::BINDING_FAILED, &mut args);
        BINDING_FAILED_MESSAGE.with(|cell| *cell.borrow_mut() = None);
    }

    /// `OnDetach`: disconnect the listener and every observer.
    fn disconnect(&self) {
        self.attached.set(false);
        self.stop_listening_for_data_context();
        if let Some(target) = self.target.upgrade() {
            let token = self.target_token.replace(0);
            if token != 0 {
                target.unregister_property_changed_callback(self.property, token);
            }
            if let Some(token) = self.lost_focus_token.take() {
                events::remove_handler_record(&target, token);
            }
        }
        let listener = self.listener.borrow_mut().take();
        if let Some(listener) = listener {
            listener.stop();
        }
        *self.source.borrow_mut() = None;
    }
}

impl PropertyExpression for BindingExpression {
    fn on_detach(&self) {
        self.disconnect();
        // At thread exit the registry may already be destroyed; nothing is left to remove then.
        let _ = EXPRESSIONS.try_with(|map| {
            map.borrow_mut().remove(&self.id);
        });
    }

    fn on_enter(&self) {
        let Some(target) = self.target.upgrade() else {
            return;
        };
        if !self.attached.get() {
            self.attach();
            return;
        }
        match self.source_type.get() {
            EffectiveSourceType::DataContext => {
                self.listen_for_data_context(&target);
                self.data_context_changed();
            }
            // Tree-dependent sources re-resolve on Enter (ARCHITECTURE §2).
            EffectiveSourceType::ElementName
            | EffectiveSourceType::Target
            | EffectiveSourceType::TemplatedParent => self.calculate_effective_source(&target),
            EffectiveSourceType::BindingSource | EffectiveSourceType::None => {}
        }
    }

    fn on_leave(&self) {
        // WinUI still delivers the LostFocus of a focused control that leaves the tree
        // (Control.cpp:372-396, eventmgr.cpp:1083-1107). Here a queued LostFocus is dropped with
        // the live flag, so the edit is written now, while the source is still connected.
        self.write_pending_edit();
        // Disconnect Self/TemplatedParent sources while the element is out of the tree;
        // `on_enter` resolves them again. The target keeps its last value. This is not what
        // releases the source: it is held weakly, and a target that is no element never leaves.
        if matches!(
            self.source_type.get(),
            EffectiveSourceType::Target | EffectiveSourceType::TemplatedParent
        ) {
            *self.source.borrow_mut() = None;
            if let Some(listener) = self.listener() {
                listener.stop();
            }
        }
    }

    /// `FxCallbacks::DependencyObject_RefreshExpressionsOnThemeChange` (Theming.cpp:233-235;
    /// Uno `UpdateBindingPropertiesFromThemeResources`): a `{ThemeResource}` TargetNullValue or
    /// FallbackValue on the Binding re-resolves for the new theme, and when one changed the
    /// target value is transferred again.
    fn on_theme_changed(&self, theme: uno_props::Theme) {
        let before = (
            Binding::target_null_value(&self.binding),
            Binding::fallback_value(&self.binding),
        );
        uno_props::theming::notify_theme_changed_force_refresh(&self.binding, theme);
        let after = (
            Binding::target_null_value(&self.binding),
            Binding::fallback_value(&self.binding),
        );
        if before != after && self.attached.get() {
            let value = self.listener().and_then(|listener| listener.value());
            self.refreshing.set(true);
            self.source_changed(value);
            self.refreshing.set(false);
        }
    }

    fn is_own_write(&self) -> bool {
        self.state.get() == BeState::SettingTarget
    }

    fn can_set_value(&self) -> bool {
        self.attached.get() && self.mode() == BindingMode::TwoWay
    }
}

impl Drop for BindingExpression {
    fn drop(&mut self) {
        // borrow-safe: drain_owned drops expressions outside the store borrow
        self.disconnect();
        // At thread exit the registry may already be destroyed; nothing is left to remove then.
        let _ = EXPRESSIONS.try_with(|map| {
            map.borrow_mut().remove(&self.id);
        });
    }
}

/// `BindingFailedEventArgs.Message` for the `DebugSettings.BindingFailed` handler currently
/// running, or `None` outside a raise. Handlers receive the shared `RoutedEventArgs`; the
/// message travels beside it, valid for the duration of the handler call.
pub fn binding_failed_message() -> Option<Rc<str>> {
    BINDING_FAILED_MESSAGE.with(|cell| cell.borrow().clone())
}

fn type_name(value_type: u32) -> String {
    type_info(TypeIndex(value_type)).map_or_else(|| "Object".to_string(), |t| t.name().to_string())
}

fn value_type_name(value: &Value) -> String {
    match value {
        Value::Object(object) => type_info(object.type_index())
            .map_or_else(|| "Object".to_string(), |t| t.name().to_string()),
        other => format!("{other:?}"),
    }
}

/// Attaches `binding` to `property` of `target` (`FrameworkElement.SetBinding` /
/// `BindingOperations.SetBinding`), replacing any expression already on the property, and
/// transfers the initial value.
pub fn set_binding(
    target: &Strong<DependencyObject>,
    property: PropertyIndex,
    binding: &Strong<DependencyObject>,
) -> Rc<BindingExpression> {
    let id = NEXT_EXPRESSION.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1));
        id
    });
    let expression = Rc::new(BindingExpression {
        id,
        binding: binding.clone(),
        target: target.downgrade(),
        property,
        state: Cell::new(BeState::Normal),
        attached: Cell::new(false),
        source_type: Cell::new(EffectiveSourceType::None),
        listener: RefCell::new(None),
        source: RefCell::new(None),
        source_access: Cell::new(false),
        data_context_token: Cell::new(0),
        data_context_owner_ref: RefCell::new(None),
        target_token: Cell::new(0),
        lost_focus_token: Cell::new(None),
        dirty: Cell::new(false),
        refreshing: Cell::new(false),
    });
    EXPRESSIONS.with(|map| {
        map.borrow_mut().insert(id, Rc::downgrade(&expression));
    });
    target.set_expression(property, expression.clone());
    expression.attach();
    expression
}

/// Re-resolves `RelativeSource TemplatedParent` bindings attached to `element`, a template
/// member that has just been recorded as a member of its templated parent. A binding attaches
/// while the template is built, before `mark_template_members` records the templated parent, so
/// its first source pass found none; this runs that pass again.
pub fn resolve_templated_parent_bindings(element: &DependencyObject) {
    let expressions: Vec<Rc<BindingExpression>> = EXPRESSIONS.with(|map| {
        map.borrow().values().filter_map(RcWeak::upgrade).collect()
    });
    for expression in expressions {
        if expression.source_type.get() != EffectiveSourceType::TemplatedParent {
            continue;
        }
        let Some(target) = expression.target.upgrade() else {
            continue;
        };
        if std::ptr::eq(&*target, element) {
            expression.calculate_effective_source(&target);
        }
    }
}

/// The binding expression attached to `property` of `target`
/// (`FrameworkElement.GetBindingExpression`).
pub fn get_binding_expression(
    target: &DependencyObject,
    property: PropertyIndex,
) -> Option<Rc<BindingExpression>> {
    if !target.has_expression(property) {
        return None;
    }
    // ponytail: linear scan of the live expressions; key by (target, property) if it shows up
    // in a profile.
    let expressions: Vec<Rc<BindingExpression>> = EXPRESSIONS.with(|map| {
        map.borrow().values().filter_map(RcWeak::upgrade).collect()
    });
    expressions.into_iter().find(|expression| {
        expression.property == property
            && expression.attached.get()
            && expression
                .target
                .upgrade()
                .is_some_and(|candidate| std::ptr::eq(&*candidate, target))
    })
}
