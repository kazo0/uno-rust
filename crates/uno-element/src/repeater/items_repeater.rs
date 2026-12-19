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
//! - `OnDataSourcePropertyChanged` (`:530-589`): a new `ItemsSource` becomes the
//!   `ItemsSourceView`, the layout's `OnItemsChangedCore` is called with a Reset, and measure is
//!   invalidated (a non-virtualizing layout clears every realised element instead, `:572-585`).
//! - `GetElementImpl`/`ClearElementImpl`/`GetElementIndexImpl`/`GetElementFromIndexImpl`/
//!   `GetOrCreateElementImpl` (`:236-349`) over `ViewManager`.
//!
//! Deviations and deferred pieces:
//!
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
//! - **No `ItemTemplate` / `ItemTransitionProvider` / `Background` behaviour.** `ItemTemplate`
//!   wrapping (`:591-676`) lands in 07-34; `ItemTransitionProvider` (`:738-742`) and the
//!   `TransitionManager` in 07-39; `Background` painting is not wired in the spine.
//! - **Viewport manager, events and ElementManager.** `ViewportManagerWithPlatformFeatures`
//!   (07-31), `ElementPrepared`/`ElementClearing`/`ElementIndexChanged` and `ElementManager`
//!   (07-33), `StartBringIntoView` forwarding (`:63-66`, with 07-30), `AutomationProperties`/
//!   tab focus/XY focus setup (`:34-36`) and `Loaded`/`Unloaded`/`LayoutUpdated` subscriptions
//!   (`:38-40`, `:494-528`) are not wired here.
//!
//! No class-data borrow is held while a layout override or an `ItemsSourceView` method runs
//! (ADR 0003): the layout and context handles are cloned out, then invoked.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, PROP_ITEMSREPEATER_ITEMSSOURCE,
    PROP_ITEMSREPEATER_ITEMSSOURCEVIEW, PROP_ITEMSREPEATER_LAYOUT,
    PROP_ITEMSREPEATER_VERTICALCACHELENGTH, TYPE_ITEMSREPEATER,
};
use uno_props::{
    ClassVTable, CollectionChange, DependencyObject, PropertyChange, PropertyError, Value,
};
use uno_types::{PointF, RectF, SizeF};

use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::repeater::items_source_view::{ItemsSourceView, is_items_source_view};
use crate::repeater::layout::{Layout, is_layout, is_virtualizing_layout};
use crate::repeater::layout_context::LayoutContext;
use crate::repeater::repeater_layout_context;
use crate::repeater::view_manager::{self, ViewManagerState};
use crate::repeater::virtualizing_layout::VirtualizingLayout;
use crate::repeater::virtualizing_layout_context::VirtualizingLayoutContext;
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;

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
    object.class_data_mut::<ItemsRepeaterData, _>(|data| {
        out.push(data.children.clone());
        if let Some(context) = data.layout_context.take() {
            out.push(context);
        }
        if let Some(view) = data.items_source_view.take() {
            out.push(view);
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
        view_manager::clear_all(repeater);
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

/// `OnDataSourcePropertyChanged` (ItemsRepeater.cpp:530-589).
fn on_items_source_changed(repeater: &Strong<DependencyObject>, new_value: &Value) {
    if with_repeater_data(repeater, |data| data.is_layout_in_progress).unwrap_or(false) {
        return;
    }
    let new_view = match new_value {
        Value::Object(object) if is_items_source_view(object) => Some(object.clone()),
        _ => None,
    };
    with_repeater_data(repeater, |data| data.items_source_view = new_view.clone());
    let view_value = new_view.map_or(Value::Null, Value::Object);
    let _ = repeater.set_value_internal(
        PropertyIndex(PROP_ITEMSREPEATER_ITEMSSOURCEVIEW),
        view_value,
    );

    if let Some(layout) = property_layout(repeater) {
        if is_virtualizing_layout(&layout) {
            let context = get_layout_context(repeater);
            VirtualizingLayout::on_items_changed(
                &layout,
                &context,
                new_value,
                CollectionChange::Reset,
                0,
            );
        } else {
            // NonVirtualizingLayout: clear every realised element (`:572-585`).
            view_manager::clear_all(repeater);
        }
    }
    UIElement::invalidate_measure(repeater);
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
    view_manager::on_owner_arranged(&repeater);

    let pending = with_repeater_data(element, |data| {
        let pending = data.pending_invalidate_measure;
        data.pending_invalidate_measure = false;
        data.is_layout_in_progress = false;
        pending
    })
    .unwrap_or(false);
    if pending {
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

/// `ItemsRepeater::ClearElementImpl` (ItemsRepeater.cpp:269-282).
pub(crate) fn clear_element_impl(
    repeater: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
) {
    view_manager::clear_element(repeater, element);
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

    /// Sets `ItemsSource`: an `ItemsSourceView` object (InspectingDataSource over app
    /// collections lands in 07-33).
    pub fn set_items_source(
        repeater: &DependencyObject,
        source: Value,
    ) -> Result<(), PropertyError> {
        repeater.set_value(PropertyIndex(PROP_ITEMSREPEATER_ITEMSSOURCE), source)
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

    /// `TryGetElement(index)`: the realised element for `index`, if any.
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

    /// `IRepeater.PinElement` (ItemsRepeater.cpp:246-249): pins `element` against auto-recycle.
    pub fn pin_element(repeater: &Strong<DependencyObject>, element: &DependencyObject) {
        view_manager::update_pin(repeater, element, true);
    }

    /// `IRepeater.UnpinElement` (ItemsRepeater.cpp:251-254): removes one pin; the last pin
    /// removed invalidates measure so the next pass can clear the element.
    pub fn unpin_element(repeater: &Strong<DependencyObject>, element: &DependencyObject) {
        view_manager::update_pin(repeater, element, false);
    }
}
