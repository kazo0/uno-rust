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
//!   while a layout is in progress (`:76-79`, `:162-165`) and when `Layout` changes during
//!   layout. The port has no exception channel: a re-entrant measure returns the previous
//!   desired size, a re-entrant arrange returns `finalSize`, and a `Layout` change during
//!   layout is ignored. A layout that calls `InvalidateMeasure` from inside `MeasureOverride`
//!   (e.g. the StackLayout cycle shortcut, `:92-100`) has its invalidation deferred to
//!   `ArrangeOverride`, because `UIElement::InvalidateMeasure` is a no-op while the element is
//!   on the measure stack; the layout loop then measures again (T-07-11).
//! - **Realisation window.** Until `ViewportManagerWithPlatformFeatures` lands (07-31) the
//!   visible and realization windows are the owner's measure size, the window WinUI uses when
//!   no scroller viewport is known (`ViewportManagerWithPlatformFeatures.cpp:109-149`).
//! - **Default layout.** WinUI defaults a null `Layout` to a shared `StackLayout`
//!   (`:833-840`); `StackLayout` is 07-31, so a repeater with no `Layout` measures to 0x0 and
//!   realises nothing until then.
//! - **No `ItemTransitionProvider` / `Background` behaviour.** `ItemTransitionProvider`
//!   (`:738-742`) and the `TransitionManager` land in 07-39; `Background` painting is not wired
//!   in the spine. An `ItemTemplate` value that is not an element factory throws
//!   `hresult_invalid_argument` in WinUI (`:671-674`) and leaves the repeater with no template
//!   here.
//! - **Viewport manager.** `ViewportManagerWithPlatformFeatures` (07-31; its
//!   `OnElementPrepared`/`OnElementCleared`/`OnMakeAnchor` hooks), `StartBringIntoView`
//!   forwarding (`:63-66`, with 07-30), `AutomationProperties`/
//!   tab focus/XY focus setup (`:34-36`) and `Loaded`/`Unloaded`/`LayoutUpdated` subscriptions
//!   (`:38-40`, `:494-528`) are not wired here.
//!
//! No class-data borrow is held while a layout override or an `ItemsSourceView` method runs
//! (ADR 0003): the layout and context handles are cloned out, then invoked.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_ITEMSREPEATER_ELEMENTCLEARING, EVENT_ITEMSREPEATER_ELEMENTINDEXCHANGED,
    EVENT_ITEMSREPEATER_ELEMENTPREPARED, PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH,
    PROP_ITEMSREPEATER_ITEMSSOURCE, PROP_ITEMSREPEATER_ITEMSSOURCEVIEW,
    PROP_ITEMSREPEATER_ITEMTEMPLATE, PROP_ITEMSREPEATER_LAYOUT,
    PROP_ITEMSREPEATER_VERTICALCACHELENGTH, TYPE_ITEMSREPEATER,
};
use uno_props::events::{EventIndex, RoutedEventArgs, has_handler, raise_direct_event};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::{PointF, RectF, SizeF};

use crate::data_template::DataTemplate;
use crate::data_template_selector::DataTemplateSelector;
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::repeater::element_factory::{ElementFactory, ElementFactoryError};
use crate::repeater::item_template_wrapper::ItemTemplateWrapper;
use crate::repeater::inspecting_data_source::InspectingDataSource;
use crate::repeater::items_repeater_element_clearing_event_args::ItemsRepeaterElementClearingEventArgs;
use crate::repeater::items_repeater_element_index_changed_event_args::ItemsRepeaterElementIndexChangedEventArgs;
use crate::repeater::items_repeater_element_prepared_event_args::ItemsRepeaterElementPreparedEventArgs;
use crate::repeater::items_source_view::{
    ItemsSourceView, NotifyCollectionChangedAction, NotifyCollectionChangedArgs,
    is_items_source_view,
};
use crate::repeater::layout::{Layout, is_layout, is_virtualizing_layout};
use crate::repeater::layout_context::LayoutContext;
use crate::repeater::repeater_layout_context;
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
        parent: &Strong<DependencyObject>,
    ) -> Result<(), ElementFactoryError> {
        match self {
            ItemTemplateShim::Wrapper(wrapper) => wrapper.recycle_element(element, Some(parent)),
            ItemTemplateShim::Factory(factory) => {
                ElementFactory::recycle_element(factory, element, Some(parent))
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
    pub(crate) pending_invalidate_measure: bool,
    pub(crate) last_desired: SizeF,
    /// `VisibleWindow()` (ViewportManagerWithPlatformFeatures.cpp:95-107).
    pub(crate) visible_window: RectF,
    /// `RealizationWindow()` (:137-149).
    pub(crate) realization_window: RectF,
    /// `LayoutOrigin()`.
    pub(crate) layout_origin: PointF,
    /// `SuggestedAnchor()`: the element made the anchor by `GetOrCreateElement`.
    pub(crate) suggested_anchor: Option<Weak<DependencyObject>>,
    pub(crate) view: ViewManagerState,
    /// Token of the `ItemsSourceView.CollectionChanged` subscription.
    pub(crate) items_source_view_changed: Option<u64>,
    /// `m_processingItemsSourceChange`: the collection change being processed.
    pub(crate) processing_change: Option<NotifyCollectionChangedArgs>,
    /// Collection changes raised during layout or during another change, replayed in order.
    pub(crate) deferred_changes: VecDeque<(Strong<DependencyObject>, NotifyCollectionChangedArgs)>,
    /// The reused `ElementPrepared` / `ElementClearing` / `ElementIndexChanged` args.
    pub(crate) element_prepared_args: Option<Strong<DependencyObject>>,
    pub(crate) element_clearing_args: Option<Strong<DependencyObject>>,
    pub(crate) element_index_changed_args: Option<Strong<DependencyObject>>,
    /// `m_itemTemplateWrapper`.
    pub(crate) item_template_shim: Option<ItemTemplateShim>,
}

thread_local! {
    static LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn repeater_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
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
        pending_invalidate_measure: false,
        last_desired: SizeF::default(),
        visible_window: RectF::default(),
        realization_window: RectF::default(),
        layout_origin: PointF::default(),
        suggested_anchor: None,
        view: ViewManagerState::default(),
        items_source_view_changed: None,
        processing_change: None,
        deferred_changes: VecDeque::new(),
        element_prepared_args: None,
        element_clearing_args: None,
        element_index_changed_args: None,
        item_template_shim: None,
    });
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
    if let Some(layout) = property_layout(object) {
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
    object.class_data_mut::<ItemsRepeaterData, _>(|data| {
        out.push(data.children.clone());
        out.extend(data.view.records.drain(..).map(|record| record.element));
        out.extend(data.deferred_changes.drain(..).map(|(view, _)| view));
        for slot in [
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
        PROP_ITEMSREPEATER_LAYOUT => {
            on_layout_changed(&repeater, &change.old_value, &change.new_value);
        }
        PROP_ITEMSREPEATER_ITEMSSOURCE => {
            on_items_source_changed(&repeater, &change.new_value);
        }
        PROP_ITEMSREPEATER_ITEMTEMPLATE => {
            on_item_template_changed(&repeater, &change.old_value, &change.new_value);
        }
        _ => {}
    }
}

/// `OnLayoutChanged` (ItemsRepeater.cpp:678-736).
fn on_layout_changed(repeater: &Strong<DependencyObject>, old_value: &Value, new_value: &Value) {
    if with_repeater_data(repeater, |data| data.is_layout_in_progress).unwrap_or(false) {
        // WinUI throws E_FAIL ("Layout cannot be changed during layout."); the port ignores the
        // change while the layout pass runs.
        return;
    }
    view_manager::on_layout_changing(repeater);
    let old_layout = layout_from_value(old_value);
    let new_layout = layout_from_value(new_value);
    let context = get_layout_context(repeater);
    let (measure_token, arrange_token) = with_repeater_data(repeater, |data| {
        (data.layout_measure_token.take(), data.layout_arrange_token.take())
    })
    .unwrap_or((None, None));

    if let Some(old_layout) = old_layout {
        Layout::uninitialize_for_context(&old_layout, &context);
        if let Some(token) = measure_token {
            Layout::remove_measure_invalidated_handler(&old_layout, token);
        }
        if let Some(token) = arrange_token {
            Layout::remove_arrange_invalidated_handler(&old_layout, token);
        }
        // Walk through all the elements and make sure they are cleared (`:705-714`).
        for element in view_manager::realized_elements(repeater) {
            clear_element_impl(repeater, &element);
        }
    }
    // `m_layoutState.set(nullptr)` (`:718`): the new layout starts with no state.
    LayoutContext::set_layout_state(&context, Value::Null);
    with_repeater_data(repeater, |data| {
        data.suggested_anchor = None;
    });

    if let Some(new_layout) = new_layout {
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
            data.layout_measure_token = Some(measure_token);
            data.layout_arrange_token = Some(arrange_token);
        });
    }
    UIElement::invalidate_measure(repeater);
}

/// `OnItemTemplateChanged` (ItemsRepeater.cpp:589-676).
fn on_item_template_changed(
    repeater: &Strong<DependencyObject>,
    old_value: &Value,
    new_value: &Value,
) {
    if with_repeater_data(repeater, |data| data.is_layout_in_progress).unwrap_or(false)
        && !matches!(old_value, Value::Null)
    {
        // WinUI throws E_FAIL ("ItemTemplate cannot be changed during layout.").
        return;
    }
    // Re-evaluate the realised elements with a reset before the template changes, so the
    // cleared elements go back into the old template (`:600-627`).
    if let Some(layout) = property_layout(repeater) {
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

    let shim = match new_value {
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
    };
    with_repeater_data(repeater, |data| data.item_template_shim = shim);
    UIElement::invalidate_measure(repeater);
    flush_deferred_changes(repeater);
}

/// `ItemTemplateShim()`.
pub(crate) fn item_template_shim(repeater: &DependencyObject) -> Option<ItemTemplateShim> {
    with_repeater_data(repeater, |data| data.item_template_shim.clone()).flatten()
}

/// `OnPropertyChanged(ItemsSource)` -> `OnDataSourcePropertyChanged` (ItemsRepeater.cpp:
/// 383-392, 529-588).
fn on_items_source_changed(repeater: &Strong<DependencyObject>, new_value: &Value) {
    if with_repeater_data(repeater, |data| data.is_layout_in_progress).unwrap_or(false) {
        // WinUI throws E_FAIL ("Cannot set ItemsSourceView during layout.").
        return;
    }
    let new_view = match new_value {
        Value::Object(object) if is_items_source_view(object) => Some(object.clone()),
        Value::Null => None,
        other => InspectingDataSource::create(other),
    };
    let old_subscription = with_repeater_data(repeater, |data| {
        let old = data.items_source_view.clone().zip(data.items_source_view_changed.take());
        data.items_source_view = new_view.clone();
        old
    })
    .flatten();
    if let Some((old_view, token)) = old_subscription {
        ItemsSourceView::remove_collection_changed(&old_view, token);
    }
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

    if let Some(layout) = property_layout(repeater) {
        let args = NotifyCollectionChangedArgs::RESET;
        with_repeater_data(repeater, |data| data.processing_change = Some(args));
        if is_virtualizing_layout(&layout) {
            let context = get_layout_context(repeater);
            VirtualizingLayout::on_items_changed(&layout, &context, &view_value, &args);
        } else {
            // NonVirtualizingLayout: clear every realised element, then the children (`:572-585`).
            for element in view_manager::realized_elements(repeater) {
                clear_element_impl(repeater, &element);
            }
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

/// Replays the deferred collection changes, in order, unless a layout pass or another change
/// is in progress.
fn flush_deferred_changes(repeater: &Strong<DependencyObject>) {
    loop {
        let next = with_repeater_data(repeater, |data| {
            if data.is_layout_in_progress || data.processing_change.is_some() {
                None
            } else {
                data.deferred_changes.pop_front()
            }
        })
        .flatten();
        let Some((sender, args)) = next else {
            return;
        };
        process_items_source_view_change(repeater, &sender, &args);
    }
}

fn process_items_source_view_change(
    repeater: &Strong<DependencyObject>,
    sender: &Strong<DependencyObject>,
    args: &NotifyCollectionChangedArgs,
) {
    with_repeater_data(repeater, |data| data.processing_change = Some(*args));
    view_manager::on_items_source_changed(repeater, args);
    if let Some(layout) = property_layout(repeater) {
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

/// `ItemsRepeater::MeasureOverride` (ItemsRepeater.cpp:72-156).
fn items_repeater_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let Some(repeater) = Weak::from_ref(element).upgrade() else {
        return SizeF::default();
    };
    if with_repeater_data(element, |data| data.is_layout_in_progress).unwrap_or(false) {
        // WinUI throws E_FAIL ("Reentrancy detected during layout.", :76-79); the port returns
        // the previous desired size instead.
        return with_repeater_data(element, |data| data.last_desired).unwrap_or_default();
    }
    // The owner's measure size stands in for the viewport until the viewport manager lands
    // (07-31); the windows are current before the layout's MeasureOverride runs.
    let window = RectF {
        x: 0.0,
        y: 0.0,
        width: available.width,
        height: available.height,
    };
    with_repeater_data(element, |data| {
        data.visible_window = window;
        data.realization_window = window;
        data.is_layout_in_progress = true;
    });

    view_manager::prune_pinned_elements(&repeater);
    let mut desired = SizeF::default();
    if let Some(layout) = property_layout(element) {
        let context = get_layout_context(&repeater);
        desired = Layout::measure(&layout, &context, available);
        view_manager::auto_recycle_unkept(&repeater);
    }

    with_repeater_data(element, |data| {
        data.last_desired = desired;
        data.is_layout_in_progress = false;
    });
    // Changes deferred during the pass run now; this element is still on the measure stack,
    // so the re-measure they need is requested from ArrangeOverride.
    let deferred = with_repeater_data(element, |data| !data.deferred_changes.is_empty())
        .unwrap_or(false);
    if deferred {
        flush_deferred_changes(&repeater);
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
    if with_repeater_data(element, |data| data.is_layout_in_progress).unwrap_or(false) {
        return size;
    }
    with_repeater_data(element, |data| data.is_layout_in_progress = true);

    let mut arrange_size = size;
    if let Some(layout) = property_layout(element) {
        let context = get_layout_context(&repeater);
        arrange_size = Layout::arrange(&layout, &context, size);
    }
    // The view manager may clear elements here, so it runs before cleared elements are
    // arranged off-screen (`:179-183`).
    view_manager::on_owner_arranged_reset_pool(&repeater);
    view_manager::on_owner_arranged(&repeater);

    let pending = with_repeater_data(element, |data| {
        let pending = data.pending_invalidate_measure;
        data.pending_invalidate_measure = false;
        data.is_layout_in_progress = false;
        pending
    })
    .unwrap_or(false);
    let deferred = with_repeater_data(element, |data| !data.deferred_changes.is_empty())
        .unwrap_or(false);
    if deferred {
        flush_deferred_changes(&repeater);
    }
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
        let element = match Self::try_get_element(repeater, index) {
            Some(element) => element,
            None => {
                let _layout = property_layout(repeater)?;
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
        with_repeater_data(repeater, |data| {
            data.suggested_anchor = Some(element.downgrade());
        });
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
