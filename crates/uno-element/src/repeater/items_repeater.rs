//! `Microsoft.UI.Xaml.Controls.ItemsRepeater`: a virtualizing items host driven by a `Layout`
//! (LAYT-04, D-07, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemsRepeater.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ItemsRepeater.common.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ItemsRepeater.cs
//! Implements: Microsoft.UI.Xaml.Controls.ItemsRepeater
//!
//! `ItemsRepeater` is a `FrameworkElement` whose children collection holds the elements the
//! layout realises. What is ported from `ItemsRepeater.cpp`:
//!
//! - The stored dependency properties (`ItemsSource`, `ItemTemplate`, `Layout`,
//!   `ItemTransitionProvider`, `Background`, `HorizontalCacheLength`/`VerticalCacheLength`
//!   defaulting to 2.0) and the read-only `ItemsSourceView` mirror of `ItemsSource`.
//! - `MeasureOverride` (`ItemsRepeater.cpp:72-156`): prune the pinned pool, delegate to the
//!   layout through a `RepeaterLayoutContext`, sweep auto-recycle candidates the layout did not
//!   keep alive (`:135-150`), and record the extent. `ArrangeOverride` (`:158-225`): delegate to
//!   the layout's `Arrange`, then reset the per-pass keep-alive flags and arrange pinned-pool
//!   elements off-screen.
//! - `OnLayoutChanged` (`:678-736`): uninitialize the old layout and revoke its invalidation
//!   handlers, clear the realised elements and the layout state, initialize the new layout and
//!   subscribe to `MeasureInvalidated`/`ArrangeInvalidated`, which re-invalidate the repeater.
//! - `OnDataSourcePropertyChanged` (`:529-588`): a new `ItemsSource` becomes the
//!   `ItemsSourceView` (an app collection is wrapped in an `InspectingDataSource`, `:379-392`),
//!   the repeater subscribes to its `CollectionChanged`, the layout's `OnItemsChangedCore` is
//!   called with a Reset, and measure is invalidated (a non-virtualizing layout clears every
//!   realised element instead, `:572-585`).
//! - `OnItemsSourceViewChanged` (`:743-777`): a collection change runs through
//!   `ViewManager::OnItemsSourceChanged` (index updates, `ElementIndexChanged`), then the
//!   virtualizing layout's `OnItemsChangedCore`, with the change recorded so `ClearElementImpl`
//!   knows a Remove/Replace/Reset clear is due to a collection change (`:268-281`).
//! - `OnElementPrepared` / `OnElementClearing` / `OnElementIndexChanged` (`:419-469`) raise
//!   `ElementPrepared` / `ElementClearing` / `ElementIndexChanged` with one reused args object
//!   each, only when a handler is attached.
//! - `GetElementImpl`/`ClearElementImpl`/`GetElementIndexImpl`/`GetElementFromIndexImpl`/
//!   `GetOrCreateElementImpl` (`:262-349`) over `ViewManager`.
//! - `OnItemTemplateChanged` (`:589-676`): the realised elements are reset through the layout
//!   while the old template is still current (so they recycle into it), then a `DataTemplate`
//!   or `DataTemplateSelector` is wrapped in an `ItemTemplateWrapper` and any other
//!   `IElementFactory` is used as is; the result is `ItemTemplateShim()`, which `ViewManager`
//!   realises and recycles through. The bug-3057 `LoadContent` append/remove (a COM reference
//!   workaround) has no counterpart.
//!
//! Deviations and deferred pieces:
//!
//! - **Collection changes during layout.** WinUI throws `E_FAIL` when the items source changes
//!   during a layout pass or during another change (`:745-753`). The port defers the change: it
//!   is queued and replayed, in order, as soon as the layout pass or the current change ends,
//!   and measure is invalidated (ADR 0003, T-07-40).
//! - **Re-entrancy.** WinUI throws `E_FAIL` when `MeasureOverride`/`ArrangeOverride` re-enters
//!   while a layout is in progress (`:76-79`, `:162-165`). The port has no exception channel: a
//!   re-entrant measure returns the previous desired size and a re-entrant arrange returns
//!   `finalSize`. A layout that calls `InvalidateMeasure` from inside `MeasureOverride`
//!   (e.g. the StackLayout cycle shortcut, `:92-100`) has its invalidation deferred to
//!   `ArrangeOverride`, because `UIElement::InvalidateMeasure` is a no-op while the element is
//!   on the measure stack; the layout loop then measures again (T-07-11).
//! - **Properties during layout.** WinUI throws when `Layout`, `ItemsSource` or a second
//!   `ItemTemplate` is set while the layout runs. The port applies them right after the pass, in the
//!   order of writing. A change in every pass is stopped after [`MAX_CHANGE_ROUNDS`]; from then on
//!   one later pass of the dispatcher applies what waits, so the window draws in between
//!   (tracking/deviations/28-04-repeater-changes-wait-for-the-pass.md).
//! - **Realisation window.** The visible and realization windows come from
//!   `ViewportManagerWithPlatformFeatures` (`viewport_manager_with_platform_features.rs`): the
//!   repeater's effective viewport, plus the cache buffer once a scroller exists (07-30).
//! - **Default layout.** A null `Layout` is a per-thread shared `StackLayout`
//!   (`GetEffectiveLayout`/`GetDefaultLayout`, `:820-840`), initialised for the repeater's
//!   context on first use (`EnsureDefaultLayoutState`, `:789-799`). The StackLayout cycle
//!   shortcut (`:87-100`) returns the last extent after 60 measures without a settled
//!   `LayoutUpdated`.
//! - **`ItemTransitionProvider` / `Background`.** `ItemTransitionProvider` (`:738-742`) and
//!   the `TransitionManager` (`transition_manager.rs`, 07-39) run item transitions through the
//!   provider; a layout's `CreateDefaultItemTransitionProvider` installs while no provider was
//!   set (`:728`). `Background` painting is not wired in the spine. An `ItemTemplate` value that
//!   is not an element factory throws `hresult_invalid_argument` in WinUI (`:671-674`) and
//!   leaves the repeater with no template here.
//! - **Not wired here.** `AutomationProperties`/tab focus/XY focus setup (`:34-36`), and the
//!   `Loaded`/`Unloaded` handlers (`:38-39`, `:494-521`), which reset the scrollers and the
//!   cache buffer when the repeater re-enters the tree: no scroller exists before 07-30, which
//!   wires them with `ItemsRepeaterScrollHost`.
//!
//! No class-data borrow is held while a layout override or an `ItemsSourceView` method runs
//! (ADR 0003): the layout and context handles are cloned out, then invoked.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_ITEMSREPEATER_ELEMENTCLEARING, EVENT_ITEMSREPEATER_ELEMENTINDEXCHANGED,
    EVENT_ITEMSREPEATER_ELEMENTPREPARED, PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH,
    PROP_ITEMSREPEATER_ITEMSSOURCE, PROP_ITEMSREPEATER_ITEMSSOURCEVIEW,
    PROP_ITEMSREPEATER_ITEMTEMPLATE, PROP_ITEMSREPEATER_ITEMTRANSITIONPROVIDER,
    PROP_ITEMSREPEATER_LAYOUT, PROP_ITEMSREPEATER_VERTICALCACHELENGTH, TYPE_ITEMSREPEATER,
};
use uno_props::events::{EventIndex, RoutedEventArgs, has_handler, raise_direct_event};
use uno_props::handler_nesting::{Raised, loop_stopped, without_app_listeners};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::{PointF, RectF, SizeF};

use crate::data_template::DataTemplate;
use crate::data_template_selector::DataTemplateSelector;
use crate::framework_element::{FRAMEWORK_ELEMENT_VTABLE, FrameworkElement};
use crate::observable_vector::Rounds;
use crate::repeater::element_factory::{ElementFactory, ElementFactoryError};
use crate::repeater::item_template_wrapper::ItemTemplateWrapper;
use crate::repeater::inspecting_data_source::InspectingDataSource;
use crate::repeater::item_collection_transition_provider::ItemCollectionTransitionProvider;
use crate::repeater::items_repeater_element_clearing_event_args::ItemsRepeaterElementClearingEventArgs;
use crate::repeater::items_repeater_element_index_changed_event_args::ItemsRepeaterElementIndexChangedEventArgs;
use crate::repeater::items_repeater_element_prepared_event_args::ItemsRepeaterElementPreparedEventArgs;
use crate::repeater::phaser;
use crate::repeater::items_source_view::{
    ItemsSourceView, NotifyCollectionChangedAction, NotifyCollectionChangedArgs,
    is_items_source_view,
};
use crate::repeater::layout::{Layout, is_layout, is_virtualizing_layout};
use crate::repeater::layout_context::LayoutContext;
use crate::repeater::repeater_layout_context;
use crate::repeater::stack_layout::StackLayout;
use crate::repeater::children_in_tab_focus_order_iterable;
use crate::repeater::repeater_automation_peer;
use crate::repeater::transition_manager::{self, TransitionManager};
use crate::repeater::viewport_manager_with_platform_features::{self as viewport_manager, ViewportManagerState};
use crate::repeater::view_manager::{self, ViewManagerState};
use crate::repeater::virtualization_info::VirtualizationInfo;
use crate::repeater::virtualizing_layout::VirtualizingLayout;
use crate::repeater::virtualizing_layout_context::VirtualizingLayoutContext;
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;

/// `ItemsRepeater::ClearedElementsArrangePosition` (ItemsRepeater.cpp:24).
pub(crate) const CLEARED_ELEMENTS_ARRANGE_POSITION: PointF = PointF {
    x: -10000.0,
    y: -10000.0,
};

/// `ItemTemplateShim()`: the element factory the view manager realises and recycles through.
#[derive(Clone)]
pub(crate) enum ItemTemplateShim {
    /// A `DataTemplate` or `DataTemplateSelector` wrapped by the repeater.
    Wrapper(ItemTemplateWrapper),
    /// Any other `IElementFactory` (an `ElementFactory` subclass), used as is.
    Factory(Strong<DependencyObject>),
}

impl ItemTemplateShim {
    /// `IElementFactory::GetElement(args)` with `args.Data()`/`args.Parent()`.
    pub(crate) fn get_element(
        &self,
        data: &Value,
        parent: &Strong<DependencyObject>,
    ) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
        match self {
            ItemTemplateShim::Wrapper(wrapper) => wrapper.get_element(data, Some(parent)).map(Some),
            ItemTemplateShim::Factory(factory) => ElementFactory::get_element(factory, data, Some(parent)),
        }
    }

    /// `IElementFactory::RecycleElement(args)` with `args.Element()`/`args.Parent()`.
    pub(crate) fn recycle_element(
        &self,
        element: &Strong<DependencyObject>,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Result<(), ElementFactoryError> {
        match self {
            ItemTemplateShim::Wrapper(wrapper) => wrapper.recycle_element(element, parent),
            ItemTemplateShim::Factory(factory) => {
                ElementFactory::recycle_element(factory, element, parent)
            }
        }
    }
}

/// Per-repeater state in the repeater's class data.
pub(crate) struct ItemsRepeaterData {
    /// Id of the repeater in the `LINKS` registry (the context of the layout invalidation
    /// handlers).
    pub(crate) link: u64,
    /// The `Children` collection holding the realised elements.
    pub(crate) children: Strong<DependencyObject>,
    /// The `ItemsSourceView` mirror of `ItemsSource`.
    pub(crate) items_source_view: Option<Strong<DependencyObject>>,
    /// The cached `RepeaterLayoutContext`.
    pub(crate) layout_context: Option<Strong<DependencyObject>>,
    pub(crate) layout_measure_token: Option<u64>,
    pub(crate) layout_arrange_token: Option<u64>,
    pub(crate) is_layout_in_progress: bool,
    /// The number of items at the start of the measure or arrange that runs.
    items_of_pass: i32,
    pub(crate) pending_invalidate_measure: bool,
    pub(crate) last_desired: SizeF,
    /// `LayoutOrigin()`.
    pub(crate) layout_origin: PointF,
    /// `m_viewportManager`: the visible/realization windows and anchor bookkeeping.
    pub(crate) viewport: ViewportManagerState,
    /// The layout initialized for this context. The Layout property may already name its successor.
    applied_layout: Option<Strong<DependencyObject>>,
    /// `m_stackLayoutMeasureCounter` (ItemsRepeater.h:190).
    pub(crate) stack_layout_measure_counter: u8,
    pub(crate) view: ViewManagerState,
    /// Token of the `ItemsSourceView.CollectionChanged` subscription.
    pub(crate) items_source_view_changed: Option<u64>,
    /// `m_processingItemsSourceChange`: the collection change being processed.
    pub(crate) processing_change: Option<NotifyCollectionChangedArgs>,
    /// `on_layout_changed` runs. Not a `processing_change`: `clear_element_impl` would then unpin the
    /// elements.
    changing_layout: bool,
    /// `flush_deferred_changes` runs.
    flushing: bool,
    /// The properties that changed while `is_busy`, with the value that the repeater still works with.
    pub(crate) deferred_properties: Vec<(PropertyIndex, Value)>,
    /// Passes in a row that end with such a change; see [`MAX_CHANGE_ROUNDS`].
    change_rounds: u8,
    /// The pass since the last arrange had such a change.
    changed_in_pass: bool,
    /// There were too many of them, so `deferred_properties` wait for a work item of the dispatcher.
    properties_held: bool,
    /// That work item waits.
    flush_posted: bool,
    /// The measure ended with such a change, so the layout knows nothing of it before the next one.
    layout_is_unmeasured: bool,
    /// The port sets the template of [`ensure_item_template`].
    setting_default_template: bool,
    /// Collection changes raised during layout or during another change, replayed in order.
    pub(crate) deferred_changes: VecDeque<(Strong<DependencyObject>, NotifyCollectionChangedArgs)>,
    /// The reused `ElementPrepared` / `ElementClearing` / `ElementIndexChanged` args.
    pub(crate) element_prepared_args: Option<Strong<DependencyObject>>,
    pub(crate) element_clearing_args: Option<Strong<DependencyObject>>,
    pub(crate) element_index_changed_args: Option<Strong<DependencyObject>>,
    /// `m_itemTemplateWrapper`.
    pub(crate) item_template_shim: Option<ItemTemplateShim>,
    /// `m_ownsTransitionProvider`: whether a layout's default provider may be installed.
    pub(crate) owns_transition_provider: bool,
    /// `m_transitionManager`: item-transition context and provider subscription.
    pub(crate) transition: TransitionManager,
    /// `m_loadedCounter` / `m_unloadedCounter` (ItemsRepeater.h:212-213): detect an
    /// unload/reload that skipped an Unloaded.
    pub(crate) loaded_counter: u64,
    pub(crate) unloaded_counter: u64,
    /// `ViewManager::m_phaser`: the pending x:Phase elements.
    pub(crate) phaser: phaser::PhaserState,
}

impl ItemsRepeaterData {
    /// A layout takes a change or is replaced. It clears elements, and app code that runs then may
    /// come back to the repeater, so every other change has to wait.
    fn is_changing(&self) -> bool {
        self.processing_change.is_some() || self.changing_layout
    }

    /// The layout measures or arranges, or it takes a change.
    fn is_busy(&self) -> bool {
        self.is_layout_in_progress || self.is_changing()
    }
}

thread_local! {
    static LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

pub(crate) fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

pub(crate) fn repeater_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, repeater)| repeater.upgrade())
    })
}

/// Reads or mutates the repeater's [`ItemsRepeaterData`]. Callers must not call app code or
/// other helpers that touch the repeater's class data while the closure runs (ADR 0003).
pub(crate) fn with_repeater_data<R>(
    repeater: &DependencyObject,
    f: impl FnOnce(&mut ItemsRepeaterData) -> R,
) -> Option<R> {
    repeater.class_data_mut::<ItemsRepeaterData, _>(f)
}

fn create_items_repeater(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ITEMS_REPEATER_VTABLE);
    let children = UIElementCollection::create_with_owner(&object);
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    LINKS.with(|links| links.borrow_mut().push((link, object.downgrade())));
    object.set_class_data(ItemsRepeaterData {
        link,
        children,
        items_source_view: None,
        layout_context: None,
        layout_measure_token: None,
        layout_arrange_token: None,
        is_layout_in_progress: false,
        items_of_pass: 0,
        pending_invalidate_measure: false,
        last_desired: SizeF::default(),
        layout_origin: PointF::default(),
        viewport: ViewportManagerState::default(),
        applied_layout: None,
        stack_layout_measure_counter: 0,
        view: ViewManagerState::default(),
        items_source_view_changed: None,
        processing_change: None,
        changing_layout: false,
        flushing: false,
        deferred_properties: Vec::new(),
        change_rounds: 0,
        changed_in_pass: false,
        properties_held: false,
        flush_posted: false,
        layout_is_unmeasured: false,
        setting_default_template: false,
        deferred_changes: VecDeque::new(),
        element_prepared_args: None,
        element_clearing_args: None,
        element_index_changed_args: None,
        item_template_shim: None,
        owns_transition_provider: true,
        transition: TransitionManager::default(),
        loaded_counter: 0,
        unloaded_counter: 0,
        phaser: phaser::PhaserState::default(),
    });
    // ItemsRepeater.cpp:34-36: AccessibilityView Raw, TabFocusNavigation Once, XY focus enabled.
    let _ = object.set_value(
        PropertyIndex(uno_meta::tables::PROP_AUTOMATIONPROPERTIES_ACCESSIBILITYVIEW),
        Value::Enum(0),
    );
    let _ = object.set_value(
        PropertyIndex(uno_meta::tables::PROP_UIELEMENT_TABFOCUSNAVIGATION),
        Value::Enum(2),
    );
    let _ = object.set_value(
        PropertyIndex(uno_meta::tables::PROP_UIELEMENT_XYFOCUSKEYBOARDNAVIGATION),
        Value::Enum(1),
    );
    // The `LayoutUpdated` subscription (ItemsRepeater.cpp:40). `OnLoaded`/`OnUnloaded`
    // (ItemsRepeater.cpp:38-39) are the live-tree enter/leave hooks below: subscribing them as
    // `Loaded`/`Unloaded` event handlers made an unpumped Unloaded raise retain the repeater.
    UIElement::add_framework_handler(
        &object,
        FrameworkElement::LAYOUT_UPDATED,
        on_layout_updated,
        link_ctx(link),
        None,
        false,
    );
    object
}

pub(crate) static ITEMS_REPEATER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSREPEATER),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_items_repeater),
    on_property_changed: Some(items_repeater_property_changed),
    default_value: Some(items_repeater_default_value),
    drain_class_data: Some(items_repeater_drain_class_data),
    for_each_child: Some(items_repeater_for_each_child),
    measure_override: Some(items_repeater_measure),
    arrange_override: Some(items_repeater_arrange),
    on_bring_into_view_requested: Some(items_repeater_bring_into_view_requested),
    on_create_automation_peer: Some(repeater_automation_peer::on_create_automation_peer),
    children_in_tab_focus_order: Some(
        children_in_tab_focus_order_iterable::children_in_tab_focus_order,
    ),
    ..ClassVTable::EMPTY
};

fn items_repeater_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    match property.0 {
        PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH | PROP_ITEMSREPEATER_VERTICALCACHELENGTH => {
            Some(Value::F64(2.0))
        }
        _ => FRAMEWORK_ELEMENT_VTABLE
            .default_value
            .and_then(|hook| hook(object, property)),
    }
}

fn items_repeater_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    let Some(children) = object
        .class_data::<ItemsRepeaterData, _>(|data| data.children.clone())
    else {
        return;
    };
    for index in 0..UIElementCollection::size(&children) {
        if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) {
            f(&child);
        }
    }
}

fn items_repeater_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let link = object
        .class_data::<ItemsRepeaterData, _>(|data| data.link)
        .unwrap_or(0);
    let (measure_token, arrange_token) = object
        .class_data::<ItemsRepeaterData, _>(|data| {
            (data.layout_measure_token, data.layout_arrange_token)
        })
        .unwrap_or((None, None));
    if let Some(layout) = effective_layout(object) {
        if let Some(token) = measure_token {
            Layout::remove_measure_invalidated_handler(&layout, token);
        }
        if let Some(token) = arrange_token {
            Layout::remove_arrange_invalidated_handler(&layout, token);
        }
    }
    let view_subscription = object
        .class_data_mut::<ItemsRepeaterData, _>(|data| {
            data.items_source_view
                .clone()
                .zip(data.items_source_view_changed.take())
        })
        .flatten();
    if let Some((view, token)) = view_subscription {
        ItemsSourceView::remove_collection_changed(&view, token);
    }
    let shim = object
        .class_data_mut::<ItemsRepeaterData, _>(|data| data.item_template_shim.take())
        .flatten();
    drop(shim);
    // Unsubscribe the provider's TransitionCompleted; the provider itself is released outside
    // the class-data borrow.
    let transition_provider = transition_manager::detach(object);
    if let Some(provider) = transition_provider {
        out.push(provider);
    }
    object.class_data_mut::<ItemsRepeaterData, _>(|data| {
        data.phaser.pending.clear();
        data.phaser.registered_for_callback = false;
        out.push(data.children.clone());
        out.extend(data.view.records.drain(..).map(|record| record.element));
        out.extend(data.deferred_changes.drain(..).map(|(view, _)| view));
        out.extend(data.deferred_properties.drain(..).filter_map(|(_, old_value)| match old_value {
            Value::Object(object) => Some(object),
            _ => None,
        }));
        for slot in [
            data.applied_layout.take(),
            data.layout_context.take(),
            data.items_source_view.take(),
            data.element_prepared_args.take(),
            data.element_clearing_args.take(),
            data.element_index_changed_args.take(),
        ]
        .into_iter()
        .flatten()
        {
            out.push(slot);
        }
    });
    let _ = LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != link));
}

/// The `Layout` property value when it is a layout object.
fn property_layout(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match repeater.get_value(PropertyIndex(PROP_ITEMSREPEATER_LAYOUT)) {
        Value::Object(layout) if is_layout(&layout) => Some(layout),
        _ => None,
    }
}

fn layout_from_value(value: &Value) -> Option<Strong<DependencyObject>> {
    match value {
        Value::Object(layout) if is_layout(layout) => Some(layout.clone()),
        _ => None,
    }
}

thread_local! {
    /// `GetDefaultLayout()` (ItemsRepeater.cpp:833-840): one `StackLayout` per thread, shared by
    /// every repeater with no `Layout` (its state is per context). Never dropped, like WinUI's
    /// `static thread_local`: dropping it at thread exit would touch torn-down thread-locals.
    static DEFAULT_LAYOUT: std::mem::ManuallyDrop<Strong<DependencyObject>> =
        std::mem::ManuallyDrop::new(StackLayout::create());
}

fn default_layout() -> Strong<DependencyObject> {
    DEFAULT_LAYOUT.with(|layout| Strong::clone(layout))
}

/// Context operations keep using the applied layout until a deferred change takes effect.
fn effective_layout(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_repeater_data(repeater, |data| data.applied_layout.clone())
        .flatten()
        .or_else(|| DEFAULT_LAYOUT.try_with(|layout| Strong::clone(layout)).ok())
}

/// `EnsureDefaultLayoutState()` (ItemsRepeater.cpp:789-799): the first use of the default
/// layout initialises it for this repeater's context.
fn ensure_default_layout_state(repeater: &Strong<DependencyObject>) {
    if with_repeater_data(repeater, |data| data.applied_layout.is_none() && !data.changing_layout)
        .unwrap_or(false)
    {
        on_layout_changed(repeater, &Value::Null);
    }
}

fn get_layout_context(repeater: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    if let Some(context) = with_repeater_data(repeater, |data| data.layout_context.clone()).flatten()
    {
        return context;
    }
    let context = repeater_layout_context::create(repeater);
    with_repeater_data(repeater, |data| data.layout_context = Some(context.clone()));
    context
}

fn items_repeater_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = FRAMEWORK_ELEMENT_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(repeater) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_ITEMSREPEATER_LAYOUT | PROP_ITEMSREPEATER_ITEMSSOURCE | PROP_ITEMSREPEATER_ITEMTEMPLATE => {
            if with_repeater_data(&repeater, |data| std::mem::take(&mut data.setting_default_template))
                .unwrap_or(false)
            {
                return;
            }
            // App code that runs while the layout works may come here. The layout is still busy with
            // the elements, so the change follows, see `flush_deferred_changes`. What waits already
            // comes first.
            let waits = with_repeater_data(&repeater, |data| {
                let is_busy = data.is_busy() || data.flushing;
                let deferred = &mut data.deferred_properties;
                let waits = is_busy || !deferred.is_empty();
                if waits && deferred.iter().all(|entry| entry.0 != change.property) {
                    deferred.push((change.property, change.old_value.clone()));
                }
                data.properties_held &= is_busy;
                waits
            });
            if waits.unwrap_or(false) {
                flush_deferred_changes(&repeater);
            } else {
                on_items_property_changed(&repeater, change.property, &change.old_value, &change.new_value);
            }
        }
        PROP_ITEMSREPEATER_ITEMTRANSITIONPROVIDER => {
            on_transition_provider_changed(&repeater, &change.new_value);
        }
        PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH => {
            if let Value::F64(value) = change.new_value {
                viewport_manager::set_horizontal_cache_length(&repeater, value);
            }
        }
        PROP_ITEMSREPEATER_VERTICALCACHELENGTH => {
            if let Value::F64(value) = change.new_value {
                viewport_manager::set_vertical_cache_length(&repeater, value);
            }
        }
        _ => {}
    }
}

fn on_items_property_changed(
    repeater: &Strong<DependencyObject>,
    property: PropertyIndex,
    old_value: &Value,
    new_value: &Value,
) {
    match property.0 {
        PROP_ITEMSREPEATER_LAYOUT => on_layout_changed(repeater, new_value),
        PROP_ITEMSREPEATER_ITEMSSOURCE => on_items_source_changed(repeater, new_value),
        _ => on_item_template_changed(repeater, old_value, new_value),
    }
}

/// `OnTransitionProviderChanged` (ItemsRepeater.cpp:738-742): an app-supplied provider (or
/// null) stops the layout's default provider from being installed.
fn on_transition_provider_changed(repeater: &Strong<DependencyObject>, new_value: &Value) {
    with_repeater_data(repeater, |data| data.owns_transition_provider = false);
    let provider = match new_value {
        Value::Object(provider) if ItemCollectionTransitionProvider::is_provider(provider) => {
            Some(provider.clone())
        }
        _ => None,
    };
    transition_manager::on_transition_provider_changed(repeater, provider);
}

/// `OnLayoutChanged` (ItemsRepeater.cpp:678-736).
fn on_layout_changed(repeater: &Strong<DependencyObject>, new_value: &Value) {
    // The elements are cleared below, and app code runs then. The new layout would find the state of
    // the old one, which still holds its elements.
    with_repeater_data(repeater, |data| data.changing_layout = true);
    view_manager::on_layout_changing(repeater);
    transition_manager::on_layout_changing(repeater);
    // A null layout is the default StackLayout (`:691-698`).
    let new_layout = layout_from_value(new_value).unwrap_or_else(default_layout);
    let context = get_layout_context(repeater);
    let (old_layout, measure_token, arrange_token) = with_repeater_data(repeater, |data| {
        (data.applied_layout.take(), data.layout_measure_token.take(), data.layout_arrange_token.take())
    })
    .unwrap_or_default();

    if let Some(old_layout) = old_layout {
        Layout::uninitialize_for_context(&old_layout, &context);
        if let Some(token) = measure_token {
            Layout::remove_measure_invalidated_handler(&old_layout, token);
        }
        if let Some(token) = arrange_token {
            Layout::remove_arrange_invalidated_handler(&old_layout, token);
        }
        with_repeater_data(repeater, |data| data.stack_layout_measure_counter = 0);
        // Walk through all the elements and make sure they are cleared (`:705-714`).
        for element in view_manager::realized_elements(repeater) {
            clear_element_impl(repeater, &element);
        }
    }
    // `m_layoutState.set(nullptr)` (`:718`): the new layout starts with no state.
    LayoutContext::set_layout_state(&context, Value::Null);

    Layout::initialize_for_context(&new_layout, &context);
    let link = with_repeater_data(repeater, |data| data.link).unwrap_or(0);
    let measure_token = Layout::add_measure_invalidated_handler(
        &new_layout,
        on_layout_measure_invalidated,
        link_ctx(link),
    );
    let arrange_token = Layout::add_arrange_invalidated_handler(
        &new_layout,
        on_layout_arrange_invalidated,
        link_ctx(link),
    );
    with_repeater_data(repeater, |data| {
        data.applied_layout = Some(new_layout.clone());
        data.layout_measure_token = Some(measure_token);
        data.layout_arrange_token = Some(arrange_token);
    });
    // The layout's default transition provider installs while no provider was set (`:728`).
    if with_repeater_data(repeater, |data| data.owns_transition_provider).unwrap_or(false) {
        let provider = Layout::create_default_item_transition_provider(&new_layout);
        transition_manager::on_transition_provider_changed(repeater, provider);
    }
    viewport_manager::on_layout_changed(repeater, is_virtualizing_layout(&new_layout));
    with_repeater_data(repeater, |data| data.changing_layout = false);
    UIElement::invalidate_measure(repeater);
    flush_deferred_changes(repeater);
}

/// `OnItemTemplateChanged` (ItemsRepeater.cpp:589-676).
fn on_item_template_changed(
    repeater: &Strong<DependencyObject>,
    old_value: &Value,
    new_value: &Value,
) {
    if matches!(old_value, Value::Null) {
        // `ensure_item_template` may have set one since. The elements from before did not come from it.
        drop(with_repeater_data(repeater, |data| data.item_template_shim.take()));
    }
    ensure_default_layout_state(repeater);
    // Re-evaluate the realised elements with a reset before the template changes, so the
    // cleared elements go back into the old template (`:600-627`).
    if let Some(layout) = effective_layout(repeater) {
        let args = NotifyCollectionChangedArgs::RESET;
        with_repeater_data(repeater, |data| data.processing_change = Some(args));
        if is_virtualizing_layout(&layout) {
            let context = get_layout_context(repeater);
            VirtualizingLayout::on_items_changed(&layout, &context, new_value, &args);
        } else {
            for element in view_manager::realized_elements(repeater) {
                clear_element_impl(repeater, &element);
            }
        }
        with_repeater_data(repeater, |data| data.processing_change = None);
    }

    let shim = shim_of(new_value);
    drop(with_repeater_data(repeater, |data| std::mem::replace(&mut data.item_template_shim, shim)));
    UIElement::invalidate_measure(repeater);
    flush_deferred_changes(repeater);
}

fn shim_of(template: &Value) -> Option<ItemTemplateShim> {
    match template {
        Value::Object(template) if DataTemplate::is_data_template(template) => Some(
            ItemTemplateShim::Wrapper(ItemTemplateWrapper::from_template(template.clone())),
        ),
        Value::Object(selector) if DataTemplateSelector::is_data_template_selector(selector) => Some(
            ItemTemplateShim::Wrapper(ItemTemplateWrapper::from_selector(selector.clone())),
        ),
        Value::Object(factory) if ElementFactory::is_element_factory(factory) => {
            Some(ItemTemplateShim::Factory(factory.clone()))
        }
        _ => None,
    }
}

/// `ItemTemplateShim()`.
pub(crate) fn item_template_shim(repeater: &DependencyObject) -> Option<ItemTemplateShim> {
    with_repeater_data(repeater, |data| data.item_template_shim.clone()).flatten()
}

/// The factory for an item that is no element (ViewManager.cpp:745-755): without a template the
/// repeater gets `default`. The layout asks for the element, so this cannot wait for its end.
pub(crate) fn ensure_item_template(
    repeater: &Strong<DependencyObject>,
    default: impl FnOnce() -> Strong<DependencyObject>,
) -> Option<ItemTemplateShim> {
    let property = PropertyIndex(PROP_ITEMSREPEATER_ITEMTEMPLATE);
    if let Some(shim) = item_template_shim(repeater) {
        return Some(shim);
    }
    if !is_layout_busy(repeater) {
        let _ = ItemsRepeater::set_item_template(repeater, Some(&default()));
        return item_template_shim(repeater);
    }
    // A handler may have set the first template in this pass; then that one counts already.
    let shim = match shim_of(&repeater.get_value(property)) {
        Some(shim) => shim,
        None => {
            let template = default();
            with_repeater_data(repeater, |data| data.setting_default_template = true);
            let _ = ItemsRepeater::set_item_template(repeater, Some(&template));
            let has_elements = !view_manager::realized_elements(repeater).is_empty();
            with_repeater_data(repeater, |data| {
                data.setting_default_template = false;
                // The items before this one are elements themselves. WinUI clears them here, in the
                // middle of the pass; after it they get the template too.
                if has_elements && data.deferred_properties.iter().all(|entry| entry.0 != property) {
                    data.deferred_properties.push((property, Value::Null));
                }
            });
            shim_of(&Value::Object(template))?
        }
    };
    with_repeater_data(repeater, |data| data.item_template_shim = Some(shim.clone()));
    Some(shim)
}

/// `OnPropertyChanged(ItemsSource)` -> `OnDataSourcePropertyChanged` (ItemsRepeater.cpp:
/// 383-392, 529-588).
fn on_items_source_changed(repeater: &Strong<DependencyObject>, new_value: &Value) {
    ensure_default_layout_state(repeater);
    let new_view = match new_value {
        Value::Object(object) if is_items_source_view(object) => Some(object.clone()),
        Value::Null => None,
        other => InspectingDataSource::create(other),
    };
    let old = with_repeater_data(repeater, |data| {
        let old_view = std::mem::replace(&mut data.items_source_view, new_view.clone());
        // The changes that wait are those of the old source, and everything is cleared below.
        (old_view.zip(data.items_source_view_changed.take()), std::mem::take(&mut data.deferred_changes))
    });
    if let Some((Some((old_view, token)), _)) = &old {
        ItemsSourceView::remove_collection_changed(old_view, *token);
    }
    drop(old);
    if let Some(view) = &new_view {
        let link = with_repeater_data(repeater, |data| data.link).unwrap_or(0);
        let token = ItemsSourceView::add_collection_changed(
            view,
            on_items_source_view_changed,
            link_ctx(link),
        );
        with_repeater_data(repeater, |data| data.items_source_view_changed = Some(token));
    }
    let view_value = new_view.map_or(Value::Null, Value::Object);
    let _ = repeater.set_value_internal(
        PropertyIndex(PROP_ITEMSREPEATER_ITEMSSOURCEVIEW),
        view_value.clone(),
    );

    if let Some(layout) = effective_layout(repeater) {
        let args = NotifyCollectionChangedArgs::RESET;
        with_repeater_data(repeater, |data| data.processing_change = Some(args));
        if is_virtualizing_layout(&layout) {
            // After a data source change the cache buffer regrows from scratch (`:566-567`).
            viewport_manager::reset_layout_realization_window_cache_buffer(repeater);
            let context = get_layout_context(repeater);
            VirtualizingLayout::on_items_changed(&layout, &context, &view_value, &args);
        } else {
            // NonVirtualizingLayout: clear every realised element without an owner, then the
            // children (`:572-585`; Uno `ViewManager.RecycleWithoutOwner`).
            with_repeater_data(repeater, |data| data.view.recycle_without_owner = true);
            for element in view_manager::realized_elements(repeater) {
                clear_element_impl(repeater, &element);
            }
            with_repeater_data(repeater, |data| data.view.recycle_without_owner = false);
            view_manager::clear_children(repeater);
        }
        with_repeater_data(repeater, |data| data.processing_change = None);
    }
    UIElement::invalidate_measure(repeater);
    flush_deferred_changes(repeater);
}

/// `ItemsSourceView.CollectionChanged` handler -> `OnItemsSourceViewChanged`
/// (ItemsRepeater.cpp:743-777). A change raised during layout or during another change is
/// deferred (WinUI throws `E_FAIL`).
extern "C" fn on_items_source_view_changed(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &NotifyCollectionChangedArgs,
) {
    let Some(repeater) = repeater_for(ctx) else {
        return;
    };
    let Some(sender) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    with_repeater_data(&repeater, |data| {
        data.deferred_changes.push_back((sender, *args));
    });
    flush_deferred_changes(&repeater);
}

fn begin_layout(repeater: &Strong<DependencyObject>) {
    let count = item_count(repeater);
    with_repeater_data(repeater, |data| {
        data.items_of_pass = count;
        data.is_layout_in_progress = true;
    });
}

/// How many items the layout has to place. A collection change that a handler makes during a pass waits
/// for the end of it, and until then the layout counts the items as they were.
pub(crate) fn item_count(repeater: &DependencyObject) -> i32 {
    let (view, waits) = with_repeater_data(repeater, |data| {
        let waits = data.is_layout_in_progress && !data.deferred_changes.is_empty();
        (data.items_source_view.clone(), waits.then_some(data.items_of_pass))
    })
    .unwrap_or_default();
    waits.unwrap_or_else(|| view.map_or(0, |view| ItemsSourceView::count(&view)))
}

/// Where the item that the layout calls `index` stands in `view` now. `None`: a change that still waits
/// took it out.
pub(crate) fn index_in_source(repeater: &DependencyObject, view: &DependencyObject, index: i32) -> Option<i32> {
    let index = with_repeater_data(repeater, |data| {
        let waiting = data.deferred_changes.iter().filter(|(sender, _)| std::ptr::eq(&**sender, view));
        waiting.map(|(_, args)| args).try_fold(index, index_after)
    })
    .flatten()?;
    (0..ItemsSourceView::count(view)).contains(&index).then_some(index)
}

/// The index of an item after a change. A reset says nothing about single items.
fn index_after(index: i32, args: &NotifyCollectionChangedArgs) -> Option<i32> {
    let (removed, added) = (args.old_items_count, args.new_items_count);
    let place = index - args.old_starting_index;
    if (0..removed).contains(&place) {
        let stays = args.action != NotifyCollectionChangedAction::Remove && place < added;
        return stays.then_some(args.new_starting_index + place);
    }
    let index = if place >= removed { index - removed } else { index };
    Some(if added > 0 && index >= args.new_starting_index { index + added } else { index })
}

/// How many passes in a row may end with another `ItemTemplate`, `ItemsSource` or `Layout`. Each one
/// costs two rounds of the layout manager, which gives up after 250.
const MAX_CHANGE_ROUNDS: u8 = 30;

const ENDLESS_CHANGES: Raised = Raised::Text(
    "The ItemTemplate, ItemsSource or Layout of an ItemsRepeater changes in every layout pass, so each change waits for the next frame.",
);

/// The end of a measure or of an arrange: applies what changed in it. Returns whether the repeater
/// needs another measure.
fn apply_changes_of_pass(repeater: &Strong<DependencyObject>) -> bool {
    let (properties, collection, stopped) = with_repeater_data(repeater, |data| {
        let properties = !data.deferred_properties.is_empty();
        let mut stopped = false;
        if properties {
            data.changed_in_pass = true;
            if data.change_rounds >= MAX_CHANGE_ROUNDS {
                stopped = data.change_rounds == MAX_CHANGE_ROUNDS;
                data.properties_held = true;
            }
            data.change_rounds = (data.change_rounds + 1).min(MAX_CHANGE_ROUNDS + 1);
        }
        (properties && !data.properties_held, !data.deferred_changes.is_empty(), stopped)
    })
    .unwrap_or_default();
    if properties || collection {
        flush_deferred_changes(repeater);
    }
    post_held_changes(repeater);
    if stopped {
        loop_stopped(Some(repeater), ENDLESS_CHANGES);
    }
    properties || collection
}

/// Asks the dispatcher to apply the changes that are held. Without one the next measure does it.
fn post_held_changes(repeater: &DependencyObject) {
    let link = with_repeater_data(repeater, |data| {
        (data.properties_held && !data.flush_posted).then_some(data.link)
    })
    .flatten();
    if let Some(link) = link
        && let Some(queue) = DispatcherQueue::get_for_current_thread()
        && queue.try_enqueue(DispatcherQueuePriority::Normal, apply_held_changes, link_ctx(link))
    {
        with_repeater_data(repeater, |data| data.flush_posted = true);
    }
}

extern "C" fn apply_held_changes(ctx: *mut c_void) {
    let Some(repeater) = repeater_for(ctx) else {
        return;
    };
    with_repeater_data(&repeater, |data| {
        data.flush_posted = false;
        data.properties_held = false;
    });
    flush_deferred_changes(&repeater);
}

/// Replays the deferred property changes, then the collection changes, in order, unless a layout
/// pass or another change is in progress. Each change ends with a call of this; the loop of the first
/// call takes what is left. Properties that are held stay.
fn flush_deferred_changes(repeater: &Strong<DependencyObject>) {
    let Some(mut properties_left) = with_repeater_data(repeater, |data| {
        if data.is_busy() || data.flushing {
            return None;
        }
        data.flushing = true;
        // Once held, replay only the properties already waiting when the dispatcher called us.
        Some(if data.change_rounds > MAX_CHANGE_ROUNDS {
            data.deferred_properties.len()
        } else {
            usize::MAX
        })
    })
    .flatten() else {
        return;
    };
    // Both queues can refill one another after the original vector dispatch has returned.
    let mut rounds = Rounds::default();
    loop {
        let waiting = with_repeater_data(repeater, |data| {
            if properties_left == 0 && !data.deferred_properties.is_empty() {
                data.properties_held = true;
            }
            let properties = if data.properties_held { 0 } else { data.deferred_properties.len() };
            data.deferred_changes.len() + properties
        })
        .unwrap_or(0);
        if waiting == 0 {
            break;
        }
        if !rounds.go_on(waiting) {
            return stop_deferred_changes(repeater);
        }
        let property = with_repeater_data(repeater, |data| {
            if data.properties_held || data.deferred_properties.is_empty() {
                return None;
            }
            // The elements are cleared, so the StackLayout must not give up before it made new ones.
            data.stack_layout_measure_counter = 0;
            // A replay may apply one layout and hold its successor in the same flush.
            data.layout_is_unmeasured = true;
            Some(data.deferred_properties.remove(0))
        })
        .flatten();
        if let Some((property, old_value)) = property {
            properties_left -= 1;
            on_items_property_changed(repeater, property, &old_value, &repeater.get_value(property));
            continue;
        }
        let next = with_repeater_data(repeater, |data| data.deferred_changes.pop_front()).flatten();
        let Some((sender, args)) = next else {
            break;
        };
        process_items_source_view_change(repeater, &sender, &args);
    }
    with_repeater_data(repeater, |data| data.flushing = false);
    if properties_left == 0 {
        post_held_changes(repeater);
    }
}

/// A reset supersedes all the pending indices. Property writes are already coalesced by property,
/// so keep their order and apply the latest values on the next dispatcher pass.
fn stop_deferred_changes(repeater: &Strong<DependencyObject>) {
    let quiet = without_app_listeners();
    let pending = with_repeater_data(repeater, |data| std::mem::take(&mut data.deferred_changes))
        .unwrap_or_default();
    if let Some((sender, _)) = pending.front() {
        process_items_source_view_change(repeater, sender, &NotifyCollectionChangedArgs::RESET);
        UIElement::invalidate_measure(repeater);
    }
    drop(pending);
    // A custom layout may edit the source even during Reset. The next measure reads its final state.
    drop(with_repeater_data(repeater, |data| std::mem::take(&mut data.deferred_changes)));
    let report = with_repeater_data(repeater, |data| {
        let report = data.change_rounds <= MAX_CHANGE_ROUNDS;
        if !data.deferred_properties.is_empty() {
            data.properties_held = true;
            data.change_rounds = MAX_CHANGE_ROUNDS + 1;
        }
        data.flushing = false;
        report
    })
    .unwrap_or(false);
    post_held_changes(repeater);
    if report {
        loop_stopped(
            Some(repeater),
            Raised::Text("The handlers of an ItemsRepeater keep changing its items or properties while changes are applied."),
        );
    }
    drop(quiet);
}

fn process_items_source_view_change(
    repeater: &Strong<DependencyObject>,
    sender: &Strong<DependencyObject>,
    args: &NotifyCollectionChangedArgs,
) {
    with_repeater_data(repeater, |data| data.processing_change = Some(*args));
    transition_manager::on_items_source_changed(repeater, args);
    view_manager::on_items_source_changed(repeater, args);
    if let Some(layout) = effective_layout(repeater) {
        if is_virtualizing_layout(&layout) {
            let context = get_layout_context(repeater);
            VirtualizingLayout::on_items_changed(
                &layout,
                &context,
                &Value::Object(sender.clone()),
                args,
            );
        } else {
            UIElement::invalidate_measure(repeater);
        }
    }
    with_repeater_data(repeater, |data| data.processing_change = None);
}

/// Raises `event` on `repeater` with `args` as the payload when a handler is attached.
fn raise_element_event(repeater: &DependencyObject, event: u32, args: Strong<DependencyObject>) {
    let mut routed = RoutedEventArgs::new();
    routed.set_payload(args);
    raise_direct_event(repeater, EventIndex(event), &mut routed);
}

/// `OnElementPrepared(element, index)` (ItemsRepeater.cpp:419-435).
pub(crate) fn on_element_prepared(
    repeater: &DependencyObject,
    element: &Strong<DependencyObject>,
    index: i32,
) {
    viewport_manager::on_element_prepared(repeater, element);
    if !has_handler(repeater, EventIndex(EVENT_ITEMSREPEATER_ELEMENTPREPARED)) {
        return;
    }
    let cached = with_repeater_data(repeater, |data| data.element_prepared_args.clone()).flatten();
    let args = match cached {
        Some(args) => {
            ItemsRepeaterElementPreparedEventArgs::update(&args, element, index);
            args
        }
        None => {
            let args = ItemsRepeaterElementPreparedEventArgs::create(element, index);
            with_repeater_data(repeater, |data| data.element_prepared_args = Some(args.clone()));
            args
        }
    };
    raise_element_event(repeater, EVENT_ITEMSREPEATER_ELEMENTPREPARED, args);
}

/// `OnElementClearing(element)` (ItemsRepeater.cpp:437-452).
pub(crate) fn on_element_clearing(repeater: &DependencyObject, element: &Strong<DependencyObject>) {
    if !has_handler(repeater, EventIndex(EVENT_ITEMSREPEATER_ELEMENTCLEARING)) {
        return;
    }
    let cached = with_repeater_data(repeater, |data| data.element_clearing_args.clone()).flatten();
    let args = match cached {
        Some(args) => {
            ItemsRepeaterElementClearingEventArgs::update(&args, element);
            args
        }
        None => {
            let args = ItemsRepeaterElementClearingEventArgs::create(element);
            with_repeater_data(repeater, |data| data.element_clearing_args = Some(args.clone()));
            args
        }
    };
    raise_element_event(repeater, EVENT_ITEMSREPEATER_ELEMENTCLEARING, args);
}

/// `OnElementIndexChanged(element, oldIndex, newIndex)` (ItemsRepeater.cpp:454-469).
pub(crate) fn on_element_index_changed(
    repeater: &DependencyObject,
    element: &Strong<DependencyObject>,
    old_index: i32,
    new_index: i32,
) {
    if !has_handler(repeater, EventIndex(EVENT_ITEMSREPEATER_ELEMENTINDEXCHANGED)) {
        return;
    }
    let cached =
        with_repeater_data(repeater, |data| data.element_index_changed_args.clone()).flatten();
    let args = match cached {
        Some(args) => {
            ItemsRepeaterElementIndexChangedEventArgs::update(&args, element, old_index, new_index);
            args
        }
        None => {
            let args = ItemsRepeaterElementIndexChangedEventArgs::create(element, old_index, new_index);
            with_repeater_data(repeater, |data| {
                data.element_index_changed_args = Some(args.clone());
            });
            args
        }
    };
    raise_element_event(repeater, EVENT_ITEMSREPEATER_ELEMENTINDEXCHANGED, args);
}

extern "C" fn on_layout_measure_invalidated(ctx: *mut c_void) {
    let Some(repeater) = repeater_for(ctx) else {
        return;
    };
    if with_repeater_data(&repeater, |data| data.is_layout_in_progress).unwrap_or(false) {
        with_repeater_data(&repeater, |data| data.pending_invalidate_measure = true);
        return;
    }
    UIElement::invalidate_measure(&repeater);
}

extern "C" fn on_layout_arrange_invalidated(ctx: *mut c_void) {
    let Some(repeater) = repeater_for(ctx) else {
        return;
    };
    UIElement::invalidate_arrange(&repeater);
}

/// `s_maxStackLayoutIterations` (ItemsRepeater.h:29).
const MAX_STACK_LAYOUT_ITERATIONS: u8 = 60;

/// `OnLoaded` (ItemsRepeater.cpp:494-508): a reload that skipped an Unloaded resets the
/// scrollers and cache buffer now, and invalidates measure so the new layout pass hooks up
/// the scrollers again. Called from the live-tree enter walk (`live_tree::enter`).
pub(crate) fn on_enter_live_tree(element: &Strong<DependencyObject>) {
    if !is_assignable_from(TypeIndex(TYPE_ITEMSREPEATER), element.type_index()) {
        return;
    }
    let skipped_unload = with_repeater_data(element, |data| {
        let skipped = data.loaded_counter > data.unloaded_counter;
        data.loaded_counter = data.loaded_counter.saturating_add(1);
        skipped
    })
    .unwrap_or(false);
    if skipped_unload {
        UIElement::invalidate_measure(element);
        viewport_manager::reset_scrollers(element);
        viewport_manager::reset_layout_realization_window_cache_buffer(element);
    }
}

/// `OnUnloaded` (ItemsRepeater.cpp:510-521): reset the scrollers only when the unload is
/// in sync with the load counter. Called from the live-tree leave walk (`live_tree::leave`).
pub(crate) fn on_leave_live_tree(element: &Strong<DependencyObject>) {
    if !is_assignable_from(TypeIndex(TYPE_ITEMSREPEATER), element.type_index()) {
        return;
    }
    let in_sync = with_repeater_data(element, |data| {
        data.stack_layout_measure_counter = 0;
        data.unloaded_counter = data.unloaded_counter.saturating_add(1);
        data.unloaded_counter == data.loaded_counter
    })
    .unwrap_or(false);
    if in_sync {
        viewport_manager::reset_scrollers(element);
        viewport_manager::reset_layout_realization_window_cache_buffer(element);
    }
}

/// `OnLayoutUpdated` (ItemsRepeater.cpp:523-529): the layout settled, so the StackLayout cycle
/// counter restarts.
extern "C" fn on_layout_updated(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(repeater) = repeater_for(ctx) else {
        return;
    };
    with_repeater_data(&repeater, |data| data.stack_layout_measure_counter = 0);
    ensure_default_layout_state(&repeater);
}

/// `OnBringIntoViewRequested` (ItemsRepeater.cpp:62-65).
fn items_repeater_bring_into_view_requested(repeater: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    viewport_manager::on_bring_into_view_requested(repeater, args);
}

/// App code may run a layout pass while the layout is busy. A change invalidates the measure at its
/// end.
fn is_layout_busy(repeater: &DependencyObject) -> bool {
    with_repeater_data(repeater, |data| data.is_busy()).unwrap_or(false)
}

/// `ItemsRepeater::MeasureOverride` (ItemsRepeater.cpp:72-156).
fn items_repeater_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let Some(repeater) = Weak::from_ref(element).upgrade() else {
        return SizeF::default();
    };
    if is_layout_busy(element) {
        // WinUI throws E_FAIL ("Reentrancy detected during layout.", :76-79); the port returns
        // the previous desired size instead.
        return with_repeater_data(element, |data| data.last_desired).unwrap_or_default();
    }
    let held = with_repeater_data(element, |data| {
        !data.flush_posted && std::mem::take(&mut data.properties_held)
    });
    if held.unwrap_or(false) {
        flush_deferred_changes(&repeater);
    }
    with_repeater_data(element, |data| data.layout_is_unmeasured = false);
    let layout = effective_layout(element);
    if let Some(layout) = &layout
        && StackLayout::is_stack_layout(layout)
        && with_repeater_data(element, |data| {
            data.stack_layout_measure_counter = data.stack_layout_measure_counter.saturating_add(1);
            data.stack_layout_measure_counter >= MAX_STACK_LAYOUT_ITERATIONS
        })
        .unwrap_or(false)
    {
        // Shortcut the apparent layout cycle with the previous desired size: children with
        // variable sizes can keep the desired size from settling (`:87-100`).
        let extent = viewport_manager::layout_extent(element);
        return SizeF {
            width: extent.width - extent.x,
            height: extent.height - extent.y,
        };
    }

    viewport_manager::on_owner_measuring(&repeater);
    begin_layout(&repeater);

    view_manager::prune_pinned_elements(&repeater);
    let mut desired = SizeF::default();
    let mut extent = RectF::default();
    if let Some(layout) = layout {
        let context = get_layout_context(&repeater);
        desired = Layout::measure(&layout, &context, available);
        let origin = with_repeater_data(element, |data| data.layout_origin).unwrap_or_default();
        extent = RectF {
            x: origin.x,
            y: origin.y,
            width: desired.width,
            height: desired.height,
        };
        view_manager::auto_recycle_unkept(&repeater);
    }

    with_repeater_data(element, |data| {
        data.last_desired = desired;
        data.is_layout_in_progress = false;
    });
    viewport_manager::set_layout_extent(&repeater, extent);
    // Changes deferred during the pass run now; this element is still on the measure stack,
    // so the re-measure they need is requested from ArrangeOverride.
    if apply_changes_of_pass(&repeater) {
        with_repeater_data(element, |data| data.pending_invalidate_measure = true);
    }
    desired
}

/// `ItemsRepeater::ArrangeOverride` (ItemsRepeater.cpp:158-225).
fn items_repeater_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let size = SizeF {
        width: final_size.width,
        height: final_size.height,
    };
    let Some(repeater) = Weak::from_ref(element).upgrade() else {
        return size;
    };
    if is_layout_busy(element) {
        return size;
    }
    begin_layout(&repeater);

    let mut arrange_size = size;
    let is_measured = with_repeater_data(element, |data| !data.layout_is_unmeasured).unwrap_or(true);
    if is_measured && let Some(layout) = effective_layout(element) {
        let context = get_layout_context(&repeater);
        arrange_size = Layout::arrange(&layout, &context, size);
    }
    // The view manager may clear elements here, so it runs before cleared elements are
    // arranged off-screen (`:179-183`).
    view_manager::on_owner_arranged_reset_pool(&repeater);
    view_manager::on_owner_arranged(&repeater);
    viewport_manager::on_owner_arranged(&repeater);
    transition_manager::on_owner_arranged(&repeater);

    let pending = with_repeater_data(element, |data| {
        let pending = data.pending_invalidate_measure;
        data.pending_invalidate_measure = false;
        data.is_layout_in_progress = false;
        pending
    })
    .unwrap_or(false);
    let deferred = apply_changes_of_pass(&repeater);
    with_repeater_data(element, |data| {
        if !std::mem::take(&mut data.changed_in_pass) && data.deferred_properties.is_empty() {
            data.change_rounds = 0;
        }
    });
    if pending || deferred {
        UIElement::invalidate_measure(element);
    }
    arrange_size
}

/// `ItemsRepeater::GetElementImpl` (ItemsRepeater.cpp:263-267).
pub(crate) fn get_element_impl(
    repeater: &Strong<DependencyObject>,
    index: i32,
    force_create: bool,
    suppress_auto_recycle: bool,
) -> Option<Strong<DependencyObject>> {
    view_manager::get_element(repeater, index, force_create, suppress_auto_recycle)
}

/// `ItemsRepeater::ClearElementImpl` (ItemsRepeater.cpp:268-281): a clear during a Remove,
/// Replace or Reset collection change forcibly unpins and returns the element to the factory.
pub(crate) fn clear_element_impl(
    repeater: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
) {
    let is_cleared_due_to_collection_change = with_repeater_data(repeater, |data| {
        data.processing_change.is_some_and(|change| {
            matches!(
                change.action,
                NotifyCollectionChangedAction::Remove
                    | NotifyCollectionChangedAction::Replace
                    | NotifyCollectionChangedAction::Reset
            )
        })
    })
    .unwrap_or(false);
    view_manager::clear_element(repeater, element, is_cleared_due_to_collection_change);
    viewport_manager::on_element_cleared(repeater, element);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsRepeater`.
pub struct ItemsRepeater;

impl ItemsRepeater {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_REPEATER_VTABLE
    }

    /// Creates an empty `ItemsRepeater`.
    pub fn create() -> Strong<DependencyObject> {
        create_items_repeater(TypeIndex(TYPE_ITEMSREPEATER))
    }

    /// `ItemsSourceView`: the view over `ItemsSource`, or `None` when `ItemsSource` is unset.
    pub fn items_source_view(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_repeater_data(repeater, |data| data.items_source_view.clone()).flatten()
    }

    /// `Layout`: the attached layout, or `None` when unset.
    pub fn layout(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
        property_layout(repeater)
    }

    /// Sets `ItemsSource`: an `ItemsSourceView`, or an object exposing a collection (wrapped in
    /// an `InspectingDataSource`).
    pub fn set_items_source(
        repeater: &DependencyObject,
        source: Value,
    ) -> Result<(), PropertyError> {
        repeater.set_value(PropertyIndex(PROP_ITEMSREPEATER_ITEMSSOURCE), source)
    }

    /// `ItemTemplate`: the `DataTemplate`, `DataTemplateSelector` or element factory, if any.
    pub fn item_template(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match repeater.get_value(PropertyIndex(PROP_ITEMSREPEATER_ITEMTEMPLATE)) {
            Value::Object(template) => Some(template),
            _ => None,
        }
    }

    /// Sets `ItemTemplate`: a `DataTemplate`, a `DataTemplateSelector` or an element factory.
    pub fn set_item_template(
        repeater: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        repeater.set_value(
            PropertyIndex(PROP_ITEMSREPEATER_ITEMTEMPLATE),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// Sets `Layout`.
    pub fn set_layout(
        repeater: &DependencyObject,
        layout: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        repeater.set_value(
            PropertyIndex(PROP_ITEMSREPEATER_LAYOUT),
            layout.map_or(Value::Null, |layout| Value::Object(layout.clone())),
        )
    }

    /// `ItemTransitionProvider`: the provider animating the repeater's item transitions, if any.
    pub fn item_transition_provider(
        repeater: &DependencyObject,
    ) -> Option<Strong<DependencyObject>> {
        match repeater.get_value(PropertyIndex(PROP_ITEMSREPEATER_ITEMTRANSITIONPROVIDER)) {
            Value::Object(provider) if ItemCollectionTransitionProvider::is_provider(&provider) => {
                Some(provider)
            }
            _ => None,
        }
    }

    /// Sets `ItemTransitionProvider`: an `ItemCollectionTransitionProvider` subclass, or `None`
    /// to clear it. Setting it stops a layout's default provider from being installed.
    pub fn set_item_transition_provider(
        repeater: &DependencyObject,
        provider: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        repeater.set_value(
            PropertyIndex(PROP_ITEMSREPEATER_ITEMTRANSITIONPROVIDER),
            provider.map_or(Value::Null, |provider| Value::Object(provider.clone())),
        )
    }

    /// The `Children` collection holding the realised elements.
    pub fn children(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_repeater_data(repeater, |data| data.children.clone())
    }

    /// `TryGetElement(index)`: the realised element (held by the layout or in the pinned pool)
    /// for `index`, if any.
    pub fn try_get_element(
        repeater: &Strong<DependencyObject>,
        index: i32,
    ) -> Option<Strong<DependencyObject>> {
        view_manager::try_get_element(repeater, index)
    }

    /// `GetElementIndex(element)`: the element's data index when it is a child of this
    /// repeater, else -1.
    pub fn get_element_index(repeater: &Strong<DependencyObject>, element: &DependencyObject) -> i32 {
        view_manager::get_element_index(repeater, element)
    }

    /// `GetOrCreateElement(index)` (ItemsRepeater.cpp:314-349): the realised element, realising
    /// it through the layout's context when needed, then making it the suggested anchor.
    pub fn get_or_create_element(
        repeater: &Strong<DependencyObject>,
        index: i32,
    ) -> Option<Strong<DependencyObject>> {
        let view = with_repeater_data(repeater, |data| data.items_source_view.clone()).flatten()?;
        if index < 0 || index >= ItemsSourceView::count(&view) {
            return None;
        }
        if with_repeater_data(repeater, |data| data.is_layout_in_progress).unwrap_or(false) {
            return None;
        }
        let realized = Self::try_get_element(repeater, index);
        let is_anchor_outside_realized_range = realized.is_none();
        let element = match realized {
            Some(element) => element,
            None => {
                let _layout = effective_layout(repeater)?;
                let context = get_layout_context(repeater);
                let element = VirtualizingLayoutContext::get_or_create_element_at(&context, index)?;
                UIElement::measure(
                    &element,
                    SizeF {
                        width: f32::INFINITY,
                        height: f32::INFINITY,
                    },
                );
                element
            }
        };
        viewport_manager::on_make_anchor(repeater, Some(&element), is_anchor_outside_realized_range);
        UIElement::invalidate_measure(repeater);
        Some(element)
    }

    /// `IRepeater.PinElement` (ItemsRepeater.cpp:245-248): pins `element` in every ancestor
    /// repeater; a pinned element cleared by layout moves to the pinned pool.
    pub fn pin_element(_repeater: &Strong<DependencyObject>, element: &DependencyObject) {
        view_manager::update_pin(element, true);
    }

    /// `IRepeater.UnpinElement` (ItemsRepeater.cpp:250-253): removes one pin; the last pin
    /// removed invalidates measure so the next pass can clear the element.
    pub fn unpin_element(_repeater: &Strong<DependencyObject>, element: &DependencyObject) {
        view_manager::update_pin(element, false);
    }

    /// `TryGetVirtualizationInfo(element)` (ItemsRepeater.cpp:351-356): a copy of the
    /// bookkeeping this repeater keeps for `element`, `None` when it is not one of its elements.
    pub fn virtualization_info(
        repeater: &DependencyObject,
        element: &DependencyObject,
    ) -> Option<VirtualizationInfo> {
        view_manager::try_get_virtualization_info(repeater, element)
    }
}
