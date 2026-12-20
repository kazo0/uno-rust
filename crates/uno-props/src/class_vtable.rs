//! Per-class static vtable with base chaining (ARCHITECTURE §1, §7.7 rule 2).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/depends.h
//!   winui@14364e6c src/dxaml/xcp/core/inc/MetadataAPI.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.cs
//!
//! WinUI keeps one `CClassInfo` per class plus virtual overrides on `CDependencyObject`
//! (`OnPropertySetImpl`, `GetDefaultValueInternal`) that derived classes override and chain
//! explicitly. Uno's counterpart is `DependencyObject.GetDefaultValue2` and the per-class
//! overridable methods. This crate collapses the core and DXaml layers into one object
//! (D-08): a `ClassVTable` holds the override slots a class supplies, `base` names the
//! parent class's vtable, and a hook that wants the base behaviour calls it explicitly.

use std::any::Any;
use std::rc::Rc;

use uno_base::Strong;
use uno_gfx::{DrawingFactory, DrawingSession};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_types::{PointF, RectF, SizeF};

use crate::collection::CollectionSource;
use crate::dependency_object::DependencyObject;
use crate::dependency_property::{PropertyChange, PropertyError};
use crate::markup_service::ProvideValueFn;
use crate::value::Value;

/// Allocates an instance of a class for a given object type index.
pub type CreateFn = fn(TypeIndex) -> Strong<DependencyObject>;
/// Layout measure override (`CFrameworkElement::MeasureOverride`): returns the desired size for
/// the framework-constrained `available` size, in `f32` layout units (D-01).
pub type MeasureOverrideFn = fn(&DependencyObject, SizeF) -> SizeF;
/// Layout arrange override (`CFrameworkElement::ArrangeOverride`): positions children within
/// `final_size` and returns the final size, in `f32` layout units (D-01).
pub type ArrangeOverrideFn = fn(&DependencyObject, RectF) -> SizeF;
/// Class override invoked when a property's effective value changes.
pub type PropertyChangedHookFn = fn(&DependencyObject, &PropertyChange);
/// Class override that validates a property write before any store mutation.
pub type ValidateSetFn = fn(&DependencyObject, PropertyIndex, &Value) -> Result<(), PropertyError>;
/// Class override that rewrites a validated property write before the store mutates: returns
/// the value to store (WinUI's class `SetValue` overrides that store something other than the
/// requested value, e.g. `CRangeBase::SetValue` clamping `Value`). It may write other
/// properties first; it runs with no store borrow held.
pub type CoerceValueFn = fn(&DependencyObject, PropertyIndex, Value) -> Value;
/// Class override that supplies a default value for a property.
pub type DefaultValueHookFn = fn(&DependencyObject, PropertyIndex) -> Option<Value>;
/// Class override that moves class-specific owned references into the release worklist.
pub type DrainClassDataFn = fn(&DependencyObject, &mut Vec<Strong<DependencyObject>>);
/// Class override that enumerates the object's tree children, in order.
pub type ForEachChildFn = fn(&DependencyObject, &mut dyn FnMut(&Strong<DependencyObject>));
/// Paint-record override (plan 03-12): draws the element's own content into `session` in
/// visual-local coordinates (`BorderVisual.Paint` / Uno's element visual recording). `factory`
/// builds brush shaders for the recorded bounds (Uno `IDrawingSession.Factory`, plan 03-20).
pub type RecordFn = fn(&DependencyObject, &mut dyn DrawingSession, &dyn DrawingFactory);
/// `XamlCompositionBrushBase.OnConnected`/`OnDisconnected` (plan 03-20): the brush gained its
/// first on-screen owner or lost its last one.
pub type ConnectionFn = fn(&DependencyObject);
/// Live-tree enter hook (`EnterImpl` subclass work, e.g. `Control` applying its built-in style
/// and template): runs after the element's theme is applied and its expressions refresh.
pub type OnEnterTreeFn = fn(&Strong<DependencyObject>);
/// `OnApplyTemplate` hook (`Control.OnApplyTemplate`, plan 04-10): called once after a control's
/// template child is wired and its template bindings are refreshed (framework.cpp:1199-1237).
pub type OnApplyTemplateFn = fn(&Strong<DependencyObject>);
/// `VisualStateManager.GoToStateCore` (plan 04-11): a custom VSM (`CustomVisualStateManager`
/// attached on a template root) intercepts every state change of that root. Arguments:
/// `(vsm, control, template_root, state_name, group, state, use_transitions)`; `group`/`state`
/// are `None` when the name matched no state. Returns whether the state change happened.
pub type GoToStateCoreFn = fn(
    &Strong<DependencyObject>,
    &Strong<DependencyObject>,
    &Strong<DependencyObject>,
    &str,
    Option<&Strong<DependencyObject>>,
    Option<&Strong<DependencyObject>>,
    bool,
) -> bool;
/// `FrameworkElement.GoToElementStateCore` (plan 04-11): the template root's override of a state
/// change requested on `control` (`InvokeGoToElementStateWithControl`). Arguments:
/// `(template_root, control, state_name, use_transitions)`.
pub type GoToElementStateCoreFn =
    fn(&Strong<DependencyObject>, &Strong<DependencyObject>, &str, bool) -> bool;
/// Per-object construction hook (called once by `DependencyObject::with_type` after the
/// object is allocated, e.g. a `FrameworkElement` registering its theme listener). Not
/// chained automatically; [`ClassVTable::find_on_created`] finds the nearest override.
pub type CreatedFn = fn(&Strong<DependencyObject>);
/// Collection-access hook (binding indexers): returns the object's observable collection
/// interface when the class carries one (WinUI's `IObservableVector` QI), else `None`.
pub type CollectionFn = fn(&DependencyObject) -> Option<Rc<dyn CollectionSource>>;
/// Local-space hit test (`CUIElement::HitTestLocalInternal`): whether `point`, in the element's
/// own local coordinates, hits the element's own content (background, shape geometry, text
/// bounds). `None` means the element passes through to its children (the WinUI base
/// implementation returns false outside InvisibleHitTestMode).
pub type HitTestLocalFn = fn(&DependencyObject, PointF) -> bool;
/// Scroller viewport hook (WinUI's `CUIElement::IsScroller` plus the viewport rect the
/// effective-viewport walk reads, uielement.cpp:4645-4670): `Some` marks the object as a scroll
/// container and gives its viewport; `None` means it is not acting as one right now.
pub type ScrollerViewportFn = fn(&DependencyObject) -> Option<ScrollerViewport>;

/// `UIElement.OnBringIntoViewRequested(BringIntoViewRequestedEventArgs)` (LAYT-05): the class's
/// overridable, run on each element of the `BringIntoViewRequested` route before that element's
/// handlers (`CUIElement::OnBringIntoViewRequested`, uielement.cpp:12270-12288). The payload is
/// the element crate's `BringIntoViewRequestedEventArgs` in `RoutedEventArgs::payload`.
pub type BringIntoViewRequestedFn = fn(&Strong<DependencyObject>, &mut crate::events::RoutedEventArgs);

/// `UIElement.OnCreateAutomationPeer()` (A11Y-01, D-06): the element's peer factory, called once
/// by `FrameworkElementAutomationPeer::create_peer_for_element`, which caches the result. `None`
/// (or a `None` return) means the element has no peer (WinUI's `UIElement` default returns null,
/// UIElement_Partial.cpp:1641).
pub type OnCreateAutomationPeerFn = fn(&Strong<DependencyObject>) -> Option<Strong<DependencyObject>>;

/// `UIElement.GetChildrenInTabFocusOrder()` (CTRL-04): the element's children in tab order,
/// replacing the default `children_of` order during tab-stop searches
/// (`FocusProperties::GetFocusChildrenInTabOrderIterator`, FocusProperties.cpp:333). `None`
/// uses the default child order.
pub type ChildrenInTabFocusOrderFn = fn(&DependencyObject) -> Vec<Strong<DependencyObject>>;

/// A scroll container's viewport as the effective-viewport walk and BringIntoView see it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollerViewport {
    /// The visible rect in the scroller's own local space: WinUI uses the scroller's
    /// `RenderSize` intersected with its clip (`TransformToGlobalCoordinateSpaceThroughViewports`,
    /// uielement.cpp:4545-4565). Content is scrolled by the scroller arranging it at the
    /// negative offset, so the offset is not part of this rect.
    pub visible: RectF,
}
/// `Application.OnLaunched(LaunchActivatedEventArgs)` (APP-01, D-05): the app subclass's launch
/// override, called by `Application::start` after the framework created the app's `Window`.
pub type OnLaunchedFn = fn(&DependencyObject, &mut LaunchActivatedEventArgs);
/// `Application.UnhandledException` (APP-01): the app subclass's handler for a recoverable
/// exception; setting `handled` stops it from propagating.
pub type UnhandledExceptionFn = fn(&DependencyObject, &mut UnhandledExceptionEventArgs);

/// `Microsoft.UI.Xaml.LaunchActivatedEventArgs` as the `on_launched` slot sees it. The model
/// type is metadata-only (no Rust object), so the slot carries this plain value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaunchActivatedEventArgs {
    /// `LaunchActivatedEventArgs.Arguments`: the launch command-line arguments.
    pub arguments: String,
    /// `Windows.ApplicationModel.Activation.ActivationKind` (`Launch` = 0).
    pub kind: i32,
}

/// `Microsoft.UI.Xaml.UnhandledExceptionEventArgs` as the `unhandled_exception` slot sees it
/// (`Message` and `Handled`; `Exception` is an HRESULT the core does not produce).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnhandledExceptionEventArgs {
    /// `UnhandledExceptionEventArgs.Message`.
    pub message: String,
    /// `UnhandledExceptionEventArgs.Handled`: `true` stops the exception from propagating.
    pub handled: bool,
}

/// Static per-class table of overrides and construction hooks.
///
/// Tables are `static` values: no per-type registration at startup (PROJECT.md binary-size
/// rule). Slots are plain function pointers, never boxed closures.
pub struct ClassVTable {
    /// API-model type index of the class this vtable belongs to.
    pub type_index: TypeIndex,
    /// Parent class's vtable, for explicit chaining.
    pub base: Option<&'static ClassVTable>,
    /// Allocates an instance of the class (`type_index` is the object's type, which may be a
    /// derived dynamic type when a host subclass supplies this vtable).
    pub create: Option<CreateFn>,
    /// Called before any store mutation for every base-level and animated write. Returning
    /// `Err` refuses the write: nothing changes and nothing fires. A derived hook chains to
    /// `base` explicitly, like `on_property_changed`.
    pub validate_set: Option<ValidateSetFn>,
    /// Called after a property's effective value changes, after the property's metadata
    /// callback and before `RegisterPropertyChangedCallback` observers. A derived hook chains
    /// to `base` explicitly.
    pub on_property_changed: Option<PropertyChangedHookFn>,
    /// Supplies a per-class default value for a property (WinUI's
    /// `DependencyObject::GetDefaultValueInternal` override / Uno's `GetDefaultValue2`).
    /// Returning `None` falls through to the property's registered or generated default; a
    /// derived hook chains to `base` explicitly.
    pub default_value: Option<DefaultValueHookFn>,
    /// Moves class-specific owned references (stored in `class_data`) into the release
    /// worklist when the object is freed.
    pub drain_class_data: Option<DrainClassDataFn>,
    /// Enumerates the children the live-tree walks visit (WinUI's `EnterImpl`/`LeaveImpl`
    /// "work on the children" step): a Panel's `Children`, a content host's `Content`. The
    /// callback must not mutate the tree; callers collect the children first. Not chained
    /// automatically: a derived vtable names the hook it inherits.
    pub for_each_child: Option<ForEachChildFn>,
    /// `FrameworkElement.MeasureOverride`: returns the desired size for the constrained
    /// available size. A derived hook chains to `base` explicitly.
    pub measure_override: Option<MeasureOverrideFn>,
    /// `FrameworkElement.ArrangeOverride`: positions children within the final size and returns
    /// the final size. A derived hook chains to `base` explicitly.
    pub arrange_override: Option<ArrangeOverrideFn>,
    /// Paint-record hook: draws the element's own content into a drawing session in
    /// visual-local coordinates. The frame pipeline calls it only for render-dirty elements
    /// (plan 03-12); a derived hook chains to `base` explicitly.
    pub record: Option<RecordFn>,
    /// `XamlCompositionBrushBase.OnConnected`: the brush is first used by a live element. Not
    /// chained automatically; [`ClassVTable::find_on_connected`] finds the nearest override.
    pub on_connected: Option<ConnectionFn>,
    /// `XamlCompositionBrushBase.OnDisconnected`: the last live element using the brush left.
    pub on_disconnected: Option<ConnectionFn>,
    /// Live-tree enter hook: called by `uno-element`'s live-tree Enter walk after the element's
    /// theme is applied and its expressions refresh. [`ClassVTable::find_on_enter_tree`] finds
    /// the nearest override on the base chain.
    pub on_enter_tree: Option<OnEnterTreeFn>,
    /// `OnApplyTemplate`: called after the control's template is applied. Not chained
    /// automatically; [`ClassVTable::find_on_apply_template`] finds the nearest override, and a
    /// derived hook that wants the base behaviour calls it explicitly.
    pub on_apply_template: Option<OnApplyTemplateFn>,
    /// `VisualStateManager.GoToStateCore` (a `VisualStateManager` class or subclass). Not
    /// chained automatically; [`ClassVTable::find_go_to_state_core`] finds the nearest override.
    pub go_to_state_core: Option<GoToStateCoreFn>,
    /// `FrameworkElement.GoToElementStateCore` (an element class). Not chained automatically;
    /// [`ClassVTable::find_go_to_element_state_core`] finds the nearest override.
    pub go_to_element_state_core: Option<GoToElementStateCoreFn>,
    /// Per-object construction hook: runs once when an instance of this class (or a subclass
    /// whose vtable chains here) is allocated.
    pub on_created: Option<CreatedFn>,
    /// Collection-access hook: exposes the object's observable collection to binding indexers.
    /// Not chained automatically; [`ClassVTable::find_collection`] finds the nearest override
    /// on the base chain.
    pub collection: Option<CollectionFn>,
    /// A class's own table of overridables that are not generic hooks (for example
    /// `ItemsControl.GetContainerForItemOverride` or `DataTemplateSelector.SelectTemplateCore`).
    /// The crate that defines the class owns the table type and reads it with
    /// [`ClassVTable::overrides_chain`], so the generic vtable gains one slot, not one per
    /// overridable.
    pub overrides: Option<&'static (dyn Any + Send + Sync)>,
    /// `UIElement.HitTestLocalInternal` (TREE-07): tests a point in element-local coordinates
    /// against the element's own content. Not chained automatically;
    /// [`ClassVTable::find_hit_test_local`] finds the nearest override on the base chain.
    pub hit_test_local: Option<HitTestLocalFn>,
    /// Scroller viewport hook (LAYT-05): a scroll container (ScrollViewer's presenter) fills it
    /// so the effective-viewport walk clips to its viewport and BringIntoView retargets through
    /// it. Not chained automatically; [`ClassVTable::find_scroller_viewport`] finds the nearest
    /// override on the base chain.
    pub scroller_viewport: Option<ScrollerViewportFn>,
    /// `UIElement.OnBringIntoViewRequested` (LAYT-05). The WinUI base implementation does
    /// nothing, so `None` is the default. Not chained automatically;
    /// [`ClassVTable::find_on_bring_into_view_requested`] finds the nearest override.
    pub on_bring_into_view_requested: Option<BringIntoViewRequestedFn>,
    /// `MarkupExtension.ProvideValue(IXamlServiceProvider)` (XAML-02): a `MarkupExtension`
    /// subclass provides its value from a minimal service provider. Not chained automatically;
    /// [`ClassVTable::find_provide_value`] finds the nearest override on the base chain.
    pub provide_value: Option<ProvideValueFn>,
    /// `Application.OnLaunched` (APP-01): an `Application` subclass's launch override. Not
    /// chained automatically; [`ClassVTable::find_on_launched`] finds the nearest override.
    pub on_launched: Option<OnLaunchedFn>,
    /// `Application.UnhandledException` (APP-01): an `Application` subclass's handler. Not
    /// chained automatically; [`ClassVTable::find_unhandled_exception`] finds the nearest one.
    pub unhandled_exception: Option<UnhandledExceptionFn>,
    /// `UIElement.OnCreateAutomationPeer` (A11Y-01). Not chained automatically;
    /// [`ClassVTable::find_on_create_automation_peer`] finds the nearest override.
    pub on_create_automation_peer: Option<OnCreateAutomationPeerFn>,
    /// `UIElement.GetChildrenInTabFocusOrder` (CTRL-04). Not chained automatically;
    /// [`ClassVTable::find_children_in_tab_focus_order`] finds the nearest override.
    pub children_in_tab_focus_order: Option<ChildrenInTabFocusOrderFn>,
    /// Value coercion before the store mutates (`CRangeBase::SetValue`). The nearest hook on
    /// the base chain runs (a derived hook chains to `base` explicitly); see
    /// [`CoerceValueFn`].
    pub coerce_value: Option<CoerceValueFn>,
}

impl ClassVTable {
    /// An empty table: type index 0, no base and every slot `None`. Static literals name only
    /// their non-`None` slots and finish with `..ClassVTable::EMPTY`, so a new slot is added in
    /// this one file.
    pub const EMPTY: ClassVTable = ClassVTable {
        type_index: TypeIndex(0),
        base: None,
        create: None,
        validate_set: None,
        on_property_changed: None,
        default_value: None,
        drain_class_data: None,
        for_each_child: None,
        measure_override: None,
        arrange_override: None,
        record: None,
        on_connected: None,
        on_disconnected: None,
        on_enter_tree: None,
        on_apply_template: None,
        go_to_state_core: None,
        go_to_element_state_core: None,
        on_created: None,
        collection: None,
        overrides: None,
        hit_test_local: None,
        scroller_viewport: None,
        on_bring_into_view_requested: None,
        provide_value: None,
        on_launched: None,
        unhandled_exception: None,
        on_create_automation_peer: None,
        children_in_tab_focus_order: None,
        coerce_value: None,
    };

    /// Every `T` overrides table on this class and its base chain, most derived first. A
    /// caller takes the first table that fills the slot it needs, so a subclass overrides one
    /// method without copying the others.
    pub fn overrides_chain<T: Any>(&'static self) -> impl Iterator<Item = &'static T> {
        std::iter::successors(Some(self), |class| class.base)
            .filter_map(|class| class.overrides.and_then(|table| table.downcast_ref::<T>()))
    }

    /// The first non-`None` child enumeration on this class or its base chain: a control
    /// class that sets no `for_each_child` of its own (ToggleSwitch, TextBox, ...) enumerates
    /// its template root through `Control`'s.
    pub fn find_for_each_child(&self) -> Option<ForEachChildFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.for_each_child {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` measure override on this class or its base chain.
    pub fn find_measure_override(&self) -> Option<MeasureOverrideFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.measure_override {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` arrange override on this class or its base chain.
    pub fn find_arrange_override(&self) -> Option<ArrangeOverrideFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.arrange_override {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` paint-record hook on this class or its base chain.
    pub fn find_record(&self) -> Option<RecordFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.record {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `on_connected` hook on this class or its base chain.
    pub fn find_on_connected(&self) -> Option<ConnectionFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.on_connected {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `on_disconnected` hook on this class or its base chain.
    pub fn find_on_disconnected(&self) -> Option<ConnectionFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.on_disconnected {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` construction hook on this class or its base chain.
    pub fn find_on_created(&self) -> Option<CreatedFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.on_created {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `on_enter_tree` hook on this class or its base chain.
    pub fn find_on_enter_tree(&self) -> Option<OnEnterTreeFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.on_enter_tree {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `on_apply_template` hook on this class or its base chain.
    pub fn find_on_apply_template(&self) -> Option<OnApplyTemplateFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.on_apply_template {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `go_to_state_core` hook on this class or its base chain.
    pub fn find_go_to_state_core(&self) -> Option<GoToStateCoreFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.go_to_state_core {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `go_to_element_state_core` hook on this class or its base chain.
    pub fn find_go_to_element_state_core(&self) -> Option<GoToElementStateCoreFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.go_to_element_state_core {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` local hit-test hook on this class or its base chain.
    pub fn find_hit_test_local(&self) -> Option<HitTestLocalFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.hit_test_local {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `on_create_automation_peer` slot on this class or its base chain.
    pub fn find_on_create_automation_peer(&self) -> Option<OnCreateAutomationPeerFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.on_create_automation_peer {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `GetChildrenInTabFocusOrder` override on this class or its base
    /// chain.
    pub fn find_children_in_tab_focus_order(&self) -> Option<ChildrenInTabFocusOrderFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.children_in_tab_focus_order {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` scroller viewport hook on this class or its base chain.
    pub fn find_scroller_viewport(&self) -> Option<ScrollerViewportFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.scroller_viewport {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `on_bring_into_view_requested` override on this class or its base
    /// chain.
    pub fn find_on_bring_into_view_requested(&self) -> Option<BringIntoViewRequestedFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.on_bring_into_view_requested {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `provide_value` slot on this class or its base chain.
    pub fn find_provide_value(&self) -> Option<ProvideValueFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.provide_value {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `on_launched` slot on this class or its base chain.
    pub fn find_on_launched(&self) -> Option<OnLaunchedFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.on_launched {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `unhandled_exception` slot on this class or its base chain.
    pub fn find_unhandled_exception(&self) -> Option<UnhandledExceptionFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.unhandled_exception {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` collection hook on this class or its base chain.
    pub fn find_collection(&self) -> Option<CollectionFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.collection {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// The first non-`None` `on_property_changed` hook on this class or its base chain
    /// (WinUI's `OnPropertySetImpl` is virtual, so a class that does not override inherits the
    /// base implementation). A derived hook that overrides it chains to the base explicitly.
    pub fn find_property_changed(&self) -> Option<PropertyChangedHookFn> {
        let mut class = self;
        loop {
            if let Some(hook) = class.on_property_changed {
                return Some(hook);
            }
            class = class.base?;
        }
    }

    /// Instantiates this class through its `create` hook, or with a plain `DependencyObject`
    /// when no hook is present.
    pub fn create_object(&'static self) -> Strong<DependencyObject> {
        match self.create {
            Some(create) => create(self.type_index),
            None => DependencyObject::with_type(self.type_index, self),
        }
    }
}
