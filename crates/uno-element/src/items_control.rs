//! `Microsoft.UI.Xaml.Controls.ItemsControl`: the minimal non-virtualizing items host (TMPL-05).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemsControl_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ItemsControl.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ItemsControl/ItemsControl.cs
//! Implements: Microsoft.UI.Xaml.Controls.ItemsControl
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsControl.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/ItemsControlTests/Given_ItemsControl.cs
//!
//! The non-virtualizing items host (Phase 4, TMPL-05) generates a container for every item
//! eagerly through the four overridables below. Plan 07-07 adds WinUI's `IGeneratorHost` surface
//! (`ItemsControl_Partial.cpp:1568-2025`): the `View`/`CollectionView` accessors,
//! `GetContainerForItem` (with a recycled container), `PrepareItemContainer`,
//! `ClearContainerForItem`, `IsHostForItemContainer`, `GetGroupStyle`, `SetIsGrouping` and the
//! lazily created [`ItemContainerGenerator`] (`ItemContainerGenerator_Partial.cpp`), so a
//! virtualizing panel can drive container generation. Grouping data (`IsGrouping`, group
//! headers) and the virtualizing panels themselves are later Phase 7 plans (IVIC-*, LAYT-03).
//! What is ported:
//!
//! - `Items` (the [`ItemCollection`]) and `ItemsSource`: an `ItemsSource` must be null or an
//!   object exposing a collection (WinUI `OnItemsSourceChanged` refuses anything else with
//!   `E_INVALIDARG`); its contents are mirrored into `Items` (`ItemCollection::
//!   UpdateItemsSourceList`) and every later source change re-mirrors.
//! - Containers through the four overridables `IsItemItsOwnContainerOverride` (default: the
//!   item is a UIElement), `GetContainerForItemOverride` (default: a `ContentPresenter`),
//!   `PrepareContainerForItemOverride` (default: `Content`/`ContentTemplate`/
//!   `ContentTemplateSelector` on a ContentPresenter or ContentControl container, the
//!   `DisplayMemberPath` template, then `ApplyItemContainerStyle`) and
//!   `ClearContainerForItemOverride`, plus `OnItemsChanged`. A subclass supplies them in an
//!   [`ItemsControlOverrides`] table on its `ClassVTable::overrides` slot.
//! - The items host: the first `ItemsPresenter` templated by the control registers with it
//!   (`CItemsControl::RegisterItemsPresenter`); with no template the control creates a default
//!   presenter (`CItemsControl::ApplyTemplate`). The panel comes from `ItemsPanel`
//!   (`CItemsPanelTemplate::LoadContent`; a `StackPanel` by default) and is set through
//!   `ItemsPresenter::set_items_panel`.
//! - `ItemTemplate`/`ItemTemplateSelector`/`ItemContainerStyle`/`ItemContainerStyleSelector`/
//!   `DisplayMemberPath` changes regenerate the containers (`RefreshContainers`); an
//!   `ItemsPanel` change moves them to a new panel.
//! - `GroupStyle` is stored with `GetGroupStyle`'s level rule; `IsGrouping` stays false, so no
//!   group header is ever generated in Phase 4.
//!
//! Container sync never holds a class-data borrow across app code (ADR 0003): the entries are
//! taken out, reconciled against a snapshot of `Items`, and put back. A sync requested while
//! one runs (a recipe or selector mutating the items) is queued and runs after it (T-04-36).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTCONTROL_CONTENTTEMPLATE,
    PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR, PROP_CONTENTPRESENTER_CONTENT,
    PROP_CONTENTPRESENTER_CONTENTTEMPLATE, PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR,
    PROP_FRAMEWORKELEMENT_STYLE, PROP_ITEMSCONTROL_DISPLAYMEMBERPATH,
    PROP_ITEMSCONTROL_GROUPSTYLESELECTOR, PROP_ITEMSCONTROL_ISGROUPING,
    PROP_ITEMSCONTROL_ITEMCONTAINERGENERATOR, PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE,
    PROP_ITEMSCONTROL_ITEMCONTAINERSTYLESELECTOR, PROP_ITEMSCONTROL_ITEMS,
    PROP_ITEMSCONTROL_ITEMSPANEL, PROP_ITEMSCONTROL_ITEMSSOURCE, PROP_ITEMSCONTROL_ITEMTEMPLATE,
    PROP_ITEMSCONTROL_ITEMTEMPLATESELECTOR, PROP_TEXTBLOCK_TEXT, TYPE_CONTENTCONTROL,
    TYPE_FRAMEWORKELEMENT, TYPE_ITEMSCONTROL, TYPE_PANEL,
};
use uno_props::namescope;
use uno_props::{
    ClassVTable, CollectionChange, CollectionSource, DependencyObject, LocalValue,
    PropertyChange, PropertyError, Value,
};

use crate::content_presenter::{ContentPresenter, is_content_presenter};
use crate::control::{CONTROL_VTABLE, ControlData, add_template_child, control_drain_class_data};
use crate::data_template::DataTemplate;
use crate::dependency_object_collection::DependencyObjectCollection;
use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::item_collection::ItemCollection;
use crate::items_panel_template::ItemsPanelTemplate;
use crate::items_presenter::ItemsPresenter;
use crate::panel::Panel;
use crate::stack_panel::StackPanel;
use crate::group_style_selector::GroupStyleSelector;
use crate::style_selector::StyleSelector;
use crate::text_block::TextBlock;
use crate::ui_element::{UIElement, is_ui_element};
use crate::ui_element_collection::UIElementCollection;
use crate::virtualization::item_container_generator::{ItemContainerGenerator, link_container};
use crate::virtualization::virtualizing_panel::VirtualizingPanel;
use crate::virtualization::modern_collection_base_panel::ModernCollectionBasePanel;
use crate::virtualization::modern_collection_base_panel_iicg2;

/// `GetContainerForItemOverride()`.
pub type GetContainerForItemOverrideFn =
    fn(control: &Strong<DependencyObject>) -> Strong<DependencyObject>;
/// `PrepareContainerForItemOverride(element, item)` and `ClearContainerForItemOverride`.
pub type ContainerForItemOverrideFn =
    fn(control: &Strong<DependencyObject>, element: &Strong<DependencyObject>, item: &Value);
/// `IsItemItsOwnContainerOverride(item)`.
pub type IsItemItsOwnContainerOverrideFn =
    fn(control: &Strong<DependencyObject>, item: &Value) -> bool;
/// `OnItemsChanged(e)`: the `Items` vector change.
pub type OnItemsChangedFn =
    fn(control: &Strong<DependencyObject>, change: CollectionChange, index: u32);
/// `OnItemTemplateChanged`, `OnItemTemplateSelectorChanged`, `OnItemContainerStyleChanged`,
/// `OnItemContainerStyleSelectorChanged`, `OnGroupStyleSelectorChanged` (the model's
/// `ItemsControl` overridables): called with the old and new property values before the
/// base implementation refreshes the containers.
pub type OnItemsPropertyChangedFn =
    fn(control: &Strong<DependencyObject>, old_value: &Value, new_value: &Value);

/// The overridables of `ItemsControl`. A `None` slot inherits the base class's; a subclass
/// that wants the base behaviour calls the matching `ItemsControl::*_default` function.
pub struct ItemsControlOverrides {
    pub get_container_for_item_override: Option<GetContainerForItemOverrideFn>,
    pub prepare_container_for_item_override: Option<ContainerForItemOverrideFn>,
    pub clear_container_for_item_override: Option<ContainerForItemOverrideFn>,
    pub is_item_its_own_container_override: Option<IsItemItsOwnContainerOverrideFn>,
    pub on_items_changed: Option<OnItemsChangedFn>,
    pub on_item_template_changed: Option<OnItemsPropertyChangedFn>,
    pub on_item_template_selector_changed: Option<OnItemsPropertyChangedFn>,
    pub on_item_container_style_changed: Option<OnItemsPropertyChangedFn>,
    pub on_item_container_style_selector_changed: Option<OnItemsPropertyChangedFn>,
    pub on_group_style_selector_changed: Option<OnItemsPropertyChangedFn>,
}

impl ItemsControlOverrides {
    /// A table that overrides nothing (subclasses name their slots and finish with
    /// `..ItemsControlOverrides::NONE`).
    pub const NONE: ItemsControlOverrides = ItemsControlOverrides {
        get_container_for_item_override: None,
        prepare_container_for_item_override: None,
        clear_container_for_item_override: None,
        is_item_its_own_container_override: None,
        on_items_changed: None,
        on_item_template_changed: None,
        on_item_template_selector_changed: None,
        on_item_container_style_changed: None,
        on_item_container_style_selector_changed: None,
        on_group_style_selector_changed: None,
    };
}

static DEFAULT_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    get_container_for_item_override: Some(ItemsControl::get_container_for_item_override_default),
    prepare_container_for_item_override: Some(
        ItemsControl::prepare_container_for_item_override_default,
    ),
    clear_container_for_item_override: Some(
        ItemsControl::clear_container_for_item_override_default,
    ),
    is_item_its_own_container_override: Some(
        ItemsControl::is_item_its_own_container_override_default,
    ),
    on_items_changed: None,
    on_item_template_changed: None,
    on_item_template_selector_changed: None,
    on_item_container_style_changed: None,
    on_item_container_style_selector_changed: None,
    on_group_style_selector_changed: None,
};

pub(crate) static ITEMS_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSCONTROL),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_items_control),
    validate_set: Some(items_control_validate_set),
    on_property_changed: Some(items_control_property_changed),
    drain_class_data: Some(items_control_drain_class_data),
    for_each_child: Some(items_control_for_each_child),
    overrides: Some(&DEFAULT_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// One generated (or own) container and the item it shows.
struct Entry {
    item: Value,
    container: Strong<DependencyObject>,
}

/// The ItemsControl's state in `ControlData::extra`.
struct ItemsControlData {
    link: u64,
    source: Option<(Rc<dyn CollectionSource>, u64)>,
    presenter: Option<Weak<DependencyObject>>,
    entries: Vec<Entry>,
    /// Containers whose `Style` came from `ItemContainerStyle` (`m_isStyleSetFromItemsControl`).
    styled: Vec<Weak<DependencyObject>>,
    display_member_template: Option<(String, Strong<DependencyObject>)>,
    group_style: Strong<DependencyObject>,
    syncing: bool,
    /// A sync requested while one runs: `Some(regenerate)`.
    queued: Option<bool>,
    /// The next `Items` reset mirrors an incremental source change: keep the containers.
    mirroring: bool,
    /// The lazily created `ItemContainerGenerator` (`ItemsControl.ItemContainerGenerator`).
    generator: Option<Strong<DependencyObject>>,
    /// The items host is a `VirtualizingPanel` (`IsItemsHostVirtualizing`): the panel drives
    /// container generation through the generator, not the eager Phase 4 sync.
    virtualizing_host: bool,
}

thread_local! {
    static LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn control_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, control)| control.upgrade())
    })
}

fn create_items_control(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_items_control_with(type_index, &ITEMS_CONTROL_VTABLE)
}

fn create_items_control_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let control = crate::control::create_control_with(type_index, vtable);
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    LINKS.with(|links| links.borrow_mut().push((link, control.downgrade())));
    let items = ItemCollection::create();
    ItemCollection::add_framework_vector_changed(&items, on_items_vector_changed, link_ctx(link));
    let _ = control.set_value_internal(PropertyIndex(PROP_ITEMSCONTROL_ITEMS), Value::Object(items));
    control.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(ItemsControlData {
            link,
            source: None,
            presenter: None,
            entries: Vec::new(),
            styled: Vec::new(),
            display_member_template: None,
            group_style: DependencyObjectCollection::create(),
            syncing: false,
            queued: None,
            mirroring: false,
            generator: None,
            virtualizing_host: false,
        }));
    });
    control
}

fn with_data<R>(
    control: &DependencyObject,
    f: impl FnOnce(&mut ItemsControlData) -> R,
) -> Option<R> {
    control
        .class_data_mut::<ControlData, _>(|data| {
            data.extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<ItemsControlData>())
                .map(f)
        })
        .flatten()
}

fn items_control_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    control_drain_class_data(object, out);
    let extra = object
        .class_data_mut::<ControlData, _>(|data| data.extra.take())
        .flatten();
    let Some(Ok(data)) = extra.map(|extra| extra.downcast::<ItemsControlData>()) else {
        return;
    };
    let data = *data;
    let _ = LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != data.link));
    if let Some((source, token)) = data.source {
        source.remove_vector_changed(token);
    }
    out.extend(data.entries.into_iter().map(|entry| entry.container));
    out.push(data.group_style);
    if let Some(generator) = data.generator {
        out.push(generator);
    }
    if let Some((_, template)) = data.display_member_template {
        out.push(template);
    }
}

/// The template child (the items presenter): the inherited-property walk follows it into the
/// header, footer and containers.
fn items_control_for_each_child(object: &DependencyObject, f: &mut dyn FnMut(&Strong<DependencyObject>)) {
    if let Some(child) = crate::control::template_child(object) {
        f(&child);
    }
}

/// Whether `object` is an `ItemsControl` (or derived).
pub(crate) fn is_items_control(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_ITEMSCONTROL), object.type_index())
}

/// The collection an `ItemsSource` value exposes, if any.
fn collection_of(value: &Value) -> Option<Rc<dyn CollectionSource>> {
    let Value::Object(object) = value else {
        return None;
    };
    object.class().find_collection().and_then(|hook| hook(object))
}

/// `OnItemsSourceChanged`'s `E_INVALIDARG`: an `ItemsSource` is null or a collection.
fn items_control_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    if property == PropertyIndex(PROP_ITEMSCONTROL_ITEMSSOURCE)
        && *value != Value::Null
        && collection_of(value).is_none()
    {
        return Err(PropertyError::InvalidValue);
    }
    Ok(())
}

fn items_control_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ITEMS_CONTROL_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let Some(control) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_ITEMSCONTROL_ITEMSSOURCE => on_items_source_changed(&control, &change.new_value),
        PROP_ITEMSCONTROL_ITEMTEMPLATE => {
            call_property_changed_override(
                &control,
                |table| table.on_item_template_changed,
                change,
            );
            refresh_containers(&control);
        }
        PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE => {
            call_property_changed_override(
                &control,
                |table| table.on_item_container_style_changed,
                change,
            );
            refresh_containers(&control);
        }
        PROP_ITEMSCONTROL_DISPLAYMEMBERPATH => refresh_containers(&control),
        PROP_ITEMSCONTROL_GROUPSTYLESELECTOR => {
            call_property_changed_override(
                &control,
                |table| table.on_group_style_selector_changed,
                change,
            );
            refresh_containers(&control);
        }
        // `OnItemTemplateSelectorChangedImpl` / `OnItemContainerStyleSelectorChangedImpl`:
        // only when the non-selector property is unset.
        PROP_ITEMSCONTROL_ITEMTEMPLATESELECTOR => {
            call_property_changed_override(
                &control,
                |table| table.on_item_template_selector_changed,
                change,
            );
            if object.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMTEMPLATE)) == Value::Null {
                refresh_containers(&control);
            }
        }
        PROP_ITEMSCONTROL_ITEMCONTAINERSTYLESELECTOR => {
            call_property_changed_override(
                &control,
                |table| table.on_item_container_style_selector_changed,
                change,
            );
            if object.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE)) == Value::Null
            {
                refresh_containers(&control);
            }
        }
        PROP_ITEMSCONTROL_ITEMSPANEL => on_items_panel_changed(&control),
        _ => {}
    }
}

/// Runs the `ItemsControlOverrides` slot for an `On*Changed` overridable when a subclass
/// supplies one (WinUI calls the override after the base `On*ChangedImpl` logic).
fn call_property_changed_override(
    control: &Strong<DependencyObject>,
    pick: impl Fn(&ItemsControlOverrides) -> Option<OnItemsPropertyChangedFn>,
    change: &PropertyChange,
) {
    if let Some(hook) = control
        .class()
        .overrides_chain::<ItemsControlOverrides>()
        .find_map(pick)
    {
        hook(control, &change.old_value, &change.new_value);
    }
}

/// `OnItemsSourceChanged` -> `ItemCollection::UpdateItemsSourceList`.
fn on_items_source_changed(control: &Strong<DependencyObject>, value: &Value) {
    let old = with_data(control, |data| data.source.take()).flatten();
    if let Some((source, token)) = old {
        source.remove_vector_changed(token);
    }
    let source = collection_of(value);
    if let Some(source) = &source {
        let link = with_data(control, |data| data.link).unwrap_or(0);
        let token = source.add_framework_vector_changed(on_source_vector_changed, link_ctx(link));
        with_data(control, |data| data.source = Some((Rc::clone(source), token)));
    }
    let items = ItemsControl::items(control);
    match source {
        Some(source) => ItemCollection::replace_all(&items, snapshot(&*source)),
        None => ItemCollection::clear(&items),
    }
}

fn snapshot(source: &dyn CollectionSource) -> Vec<Value> {
    (0..source.size()).filter_map(|index| source.get_at(index)).collect()
}

/// The source changed: re-mirror it into `Items`. Only a source reset regenerates every
/// container; an incremental change keeps the containers of unchanged items.
extern "C" fn on_source_vector_changed(ctx: *mut c_void, change: CollectionChange, _index: u32) {
    let Some(control) = control_for(ctx) else {
        return;
    };
    let Some(source) = with_data(&control, |data| data.source.as_ref().map(|(s, _)| Rc::clone(s)))
        .flatten()
    else {
        return;
    };
    with_data(&control, |data| data.mirroring = change != CollectionChange::Reset);
    ItemCollection::replace_all(&ItemsControl::items(&control), snapshot(&*source));
    with_data(&control, |data| data.mirroring = false);
}

/// `OnItemsChanged`: the subclass override, then the containers follow the items.
extern "C" fn on_items_vector_changed(ctx: *mut c_void, change: CollectionChange, index: u32) {
    let Some(control) = control_for(ctx) else {
        return;
    };
    // `NotifyOfSourceChanged` -> `NotifyOfItemsChanging` on a ModernCollectionBasePanel host
    // (ItemsControl_Partial.cpp:1031-1063), before the `OnItemsChanged` override.
    let modern_host = items_host(&control).filter(|panel| ModernCollectionBasePanel::is_modern_collection_base_panel(panel));
    if let Some(panel) = &modern_host {
        modern_collection_base_panel_iicg2::notify_of_items_changing(panel, change, index as i32);
    }
    if let Some(hook) = control
        .class()
        .overrides_chain::<ItemsControlOverrides>()
        .find_map(|table| table.on_items_changed)
    {
        hook(&control, change, index);
    }
    // The base `OnItemsChanged` (`:1066-1112`) -> `NotifyOfItemsChanged`.
    if let Some(panel) = &modern_host {
        modern_collection_base_panel_iicg2::notify_of_items_changed(panel, change, index as i32);
    }
    let mirroring = with_data(&control, |data| data.mirroring).unwrap_or(false);
    if !is_virtualizing_host(&control) {
        sync_containers(&control, change == CollectionChange::Reset && !mirroring);
    }
}

/// Whether the control's items host is a `VirtualizingPanel` (WinUI's `IsItemsHostVirtualizing`):
/// the panel generates containers through the generator, so the eager Phase 4 sync stays off.
fn is_virtualizing_host(control: &DependencyObject) -> bool {
    with_data(control, |data| data.virtualizing_host).unwrap_or(false)
}

/// `RefreshContainers` (`ItemsControl_Partial.cpp:719-737`): the generator refreshes when it
/// exists (raising `ItemsChanged(Reset)` and removing every container), otherwise the Phase 4
/// path regenerates every container.
fn refresh_containers(control: &Strong<DependencyObject>) {
    if let Some(generator) = with_data(control, |data| data.generator.clone()).flatten() {
        ItemContainerGenerator::refresh(&generator);
        return;
    }
    sync_containers(control, true);
}

/// The items host panel: the registered presenter's panel.
fn items_host(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let presenter = with_data(control, |data| data.presenter.as_ref().and_then(Weak::upgrade))
        .flatten()?;
    ItemsPresenter::items_panel(&presenter)
}

/// Reconciles the containers with `Items` and the host panel's children. With `regenerate`
/// every container is cleared and generated again; otherwise a container is kept for an item
/// that is still present.
fn sync_containers(control: &Strong<DependencyObject>, regenerate: bool) {
    if is_virtualizing_host(control) {
        return;
    }
    let busy = with_data(control, |data| {
        if data.syncing {
            data.queued = Some(data.queued.unwrap_or(false) || regenerate);
            return true;
        }
        data.syncing = true;
        false
    });
    if busy != Some(false) {
        return;
    }
    let mut regenerate = regenerate;
    loop {
        sync_once(control, regenerate);
        let next = with_data(control, |data| {
            let next = data.queued.take();
            if next.is_none() {
                data.syncing = false;
            }
            next
        })
        .flatten();
        match next {
            Some(again) => regenerate = again,
            None => break,
        }
    }
}

fn sync_once(control: &Strong<DependencyObject>, regenerate: bool) {
    let Some(panel) = items_host(control) else {
        return;
    };
    let items = ItemsControl::items(control);
    let wanted: Vec<Value> = (0..ItemCollection::size(&items))
        .filter_map(|index| ItemCollection::get_at(&items, index).ok())
        .collect();
    let mut old = with_data(control, |data| std::mem::take(&mut data.entries)).unwrap_or_default();
    if regenerate {
        for entry in old.drain(..) {
            clear_container(control, &entry);
        }
    }
    // ponytail: O(n^2) item matching; the Phase 7 generator keys containers by index.
    let mut entries = Vec::with_capacity(wanted.len());
    for item in wanted {
        match old.iter().position(|entry| entry.item == item) {
            Some(position) => entries.push(old.remove(position)),
            None => entries.push(generate_container(control, item)),
        }
    }
    for entry in &old {
        clear_container(control, entry);
    }
    if let Some(children) = Panel::children(&panel) {
        place_containers(&panel, &children, &entries, &old);
    }
    with_data(control, |data| data.entries = entries);
}

/// Makes the panel's children exactly `entries`' containers, in order, touching only the ones
/// that moved, arrived or left.
fn place_containers(
    panel: &Strong<DependencyObject>,
    children: &Strong<DependencyObject>,
    entries: &[Entry],
    removed: &[Entry],
) {
    for entry in removed {
        let _ = UIElementCollection::remove(children, &Value::Object(entry.container.clone()));
    }
    // Children the control did not generate (none in practice) or stale ones go too.
    let mut index = UIElementCollection::size(children);
    while index > 0 {
        index -= 1;
        if let Ok(Value::Object(child)) = UIElementCollection::get_at(children, index)
            && !entries.iter().any(|entry| entry.container.ptr_eq(&child))
        {
            let _ = UIElementCollection::remove_at(children, index);
        }
    }
    for (position, entry) in entries.iter().enumerate() {
        let position = position as u32;
        let value = Value::Object(entry.container.clone());
        if UIElementCollection::get_at(children, position).is_ok_and(|child| child == value) {
            continue;
        }
        let current = UIElementCollection::index_of(children, &value);
        if current >= 0 {
            let _ = UIElementCollection::remove_at(children, current as u32);
        } else if let Some(parent) = entry.container.parent()
            && !parent.ptr_eq(panel)
            && let Some(other) = Panel::children(&parent)
        {
            // A container still hosted by an earlier panel (ItemsPanel or template swap).
            let _ = UIElementCollection::remove(&other, &value);
        }
        let _ = UIElementCollection::insert_at(children, position, value);
    }
}

/// `ItemContainerGenerator` for one item: own container or `GetContainerForItemOverride`,
/// then `LinkContainerToItem` and `PrepareContainerForItemOverride`.
fn generate_container(control: &Strong<DependencyObject>, item: Value) -> Entry {
    let container = ItemsControl::get_container_for_item_for(control, &item, None);
    link_container(&container, &item);
    ItemsControl::prepare_item_container(control, &container, &item);
    Entry { item, container }
}

fn clear_container(control: &Strong<DependencyObject>, entry: &Entry) {
    ItemsControl::clear_container_for_item(control, &entry.container, &entry.item);
}

/// `ItemsPanel` changed: a host with a panel gets the new panel, then the containers move.
fn on_items_panel_changed(control: &Strong<DependencyObject>) {
    let Some(presenter) = with_data(control, |data| data.presenter.as_ref().and_then(Weak::upgrade))
        .flatten()
    else {
        return;
    };
    if let Some(old) = ItemsPresenter::items_panel(&presenter)
        && let Some(children) = Panel::children(&old)
    {
        let _ = UIElementCollection::clear(&children);
    }
    load_panel(control, &presenter);
    if !is_virtualizing_host(control) {
        sync_containers(control, false);
    }
}

/// `CItemsPanelTemplate::LoadContent` into `presenter`: the `ItemsPanel` recipe's panel, or a
/// `StackPanel` when there is none (or the template is invalid). A `VirtualizingPanel` host
/// switches the control to generator-driven generation (creating its generator lazily).
fn load_panel(control: &Strong<DependencyObject>, presenter: &Strong<DependencyObject>) {
    let panel = match control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMSPANEL)) {
        Value::Object(template) => ItemsPanelTemplate::load_content(&template, control).ok(),
        _ => None,
    }
    .unwrap_or_else(|| {
        let panel = StackPanel::create();
        namescope::set_templated_parent(&panel, control);
        panel
    });
    let virtualizing = VirtualizingPanel::is_virtualizing_panel(&panel);
    // A ModernCollectionBasePanel (ItemsStackPanel) generates through the IGeneratorHost
    // itself (`ModernCollectionBasePanel::RegisterItemsHostImpl`).
    let modern = ModernCollectionBasePanel::is_modern_collection_base_panel(&panel);
    with_data(control, |data| data.virtualizing_host = virtualizing || modern);
    if modern {
        ModernCollectionBasePanel::register_items_host(&panel, control);
    }
    ItemsPresenter::set_items_panel(presenter, Some(panel));
    if virtualizing {
        let _ = ItemsControl::item_container_generator(control);
    }
}

/// `CItemsControl::RegisterItemsPresenter` (first presenter wins) + the panel load and the
/// first container generation.
pub(crate) fn attach_presenter(control: &Strong<DependencyObject>, presenter: &Strong<DependencyObject>) {
    let registered = with_data(control, |data| {
        match data.presenter.as_ref().and_then(Weak::upgrade) {
            Some(existing) => existing.ptr_eq(presenter),
            None => {
                data.presenter = Some(presenter.downgrade());
                true
            }
        }
    })
    .unwrap_or(false);
    if !registered {
        return;
    }
    load_panel(control, presenter);
    sync_containers(control, false);
}

/// `CItemsControl::ApplyTemplate`: a control with no template visuals gets an `ItemsPresenter`
/// templated by it as its only child.
pub(crate) fn add_default_presenter(control: &Strong<DependencyObject>) -> bool {
    let presenter = ItemsPresenter::create();
    namescope::set_templated_parent(&presenter, control);
    add_template_child(control, &presenter);
    true
}

/// `DisplayMemberTemplate`: `<TextBlock Text="{Binding path}"/>` (`BindDefaultTextBlock`).
fn display_member_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let path = cx
        .ctx()
        .and_then(|ctx| ctx.downcast_ref::<String>())
        .cloned()
        .unwrap_or_default();
    let text_block = TextBlock::create();
    let binding = uno_binding::Binding::with_path(&path);
    uno_binding::set_binding(&text_block, PropertyIndex(PROP_TEXTBLOCK_TEXT), &binding);
    text_block
}

/// The control's shared display-member template for `path`.
fn display_member_template(control: &DependencyObject, path: &str) -> Strong<DependencyObject> {
    if let Some(template) = with_data(control, |data| {
        data.display_member_template
            .as_ref()
            .filter(|(cached, _)| cached == path)
            .map(|(_, template)| template.clone())
    })
    .flatten()
    {
        return template;
    }
    let template = DataTemplate::create(TemplateFactory::with_context(
        display_member_recipe,
        Rc::new(path.to_string()),
    ));
    with_data(control, |data| {
        data.display_member_template = Some((path.to_string(), template.clone()));
    });
    template
}

fn object_value(value: Value) -> Option<Strong<DependencyObject>> {
    match value {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// `ApplyItemContainerStyle`: `ItemContainerStyle`, else the selector's style, on a container
/// whose own `Style` is unset or was set by the control.
fn apply_item_container_style(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    if !is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), container.type_index()) {
        return;
    }
    let style_property = PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE);
    let from_control = with_data(control, |data| {
        data.styled
            .iter()
            .any(|styled| styled.upgrade().is_some_and(|c| c.ptr_eq(container)))
    })
    .unwrap_or(false);
    if container.read_local_value(style_property) != LocalValue::Unset && !from_control {
        return;
    }
    let style = object_value(control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE)))
        .or_else(|| {
            object_value(
                control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMCONTAINERSTYLESELECTOR)),
            )
            .and_then(|selector| StyleSelector::select_style(&selector, item, Some(container)))
        });
    match style {
        Some(style) => {
            if container.set_value(style_property, Value::Object(style)).is_ok() && !from_control {
                with_data(control, |data| data.styled.push(container.downgrade()));
            }
        }
        None => {
            let _ = container.clear_value(style_property);
            with_data(control, |data| {
                data.styled
                    .retain(|styled| styled.upgrade().is_some_and(|c| !c.ptr_eq(container)));
            });
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsControl`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct ItemsControl;

impl ItemsControl {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_CONTROL_VTABLE
    }

    /// Creates an empty ItemsControl.
    pub fn create() -> Strong<DependencyObject> {
        create_items_control(TypeIndex(TYPE_ITEMSCONTROL))
    }

    /// An ItemsControl subclass instance: `vtable` chains to [`Self::class_vtable`] and may
    /// carry an [`ItemsControlOverrides`] table.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
    ) -> Strong<DependencyObject> {
        create_items_control_with(type_index, vtable)
    }

    /// `Items`.
    pub fn items(control: &DependencyObject) -> Strong<DependencyObject> {
        match control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMS)) {
            Value::Object(items) => items,
            _ => unreachable!("an ItemsControl is created with its ItemCollection"),
        }
    }

    /// Sets `ItemsSource` (null or an object exposing a collection).
    pub fn set_items_source(control: &DependencyObject, source: Value) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMSSOURCE), source)
    }

    /// Sets `ItemTemplate`.
    pub fn set_item_template(
        control: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_ITEMSCONTROL_ITEMTEMPLATE),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// Sets `ItemTemplateSelector`.
    pub fn set_item_template_selector(
        control: &DependencyObject,
        selector: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_ITEMSCONTROL_ITEMTEMPLATESELECTOR),
            selector.map_or(Value::Null, |selector| Value::Object(selector.clone())),
        )
    }

    /// Sets `ItemContainerStyle`.
    pub fn set_item_container_style(
        control: &DependencyObject,
        style: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE),
            style.map_or(Value::Null, |style| Value::Object(style.clone())),
        )
    }

    /// Sets `ItemContainerStyleSelector`.
    pub fn set_item_container_style_selector(
        control: &DependencyObject,
        selector: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_ITEMSCONTROL_ITEMCONTAINERSTYLESELECTOR),
            selector.map_or(Value::Null, |selector| Value::Object(selector.clone())),
        )
    }

    /// Sets `ItemsPanel`.
    pub fn set_items_panel(
        control: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_ITEMSCONTROL_ITEMSPANEL),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// Sets `DisplayMemberPath`.
    pub fn set_display_member_path(control: &DependencyObject, path: &str) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_ITEMSCONTROL_DISPLAYMEMBERPATH),
            Value::Str(Rc::from(path)),
        )
    }

    /// The registered `ItemsPresenter` (Uno's internal `ItemsPresenter`).
    pub fn items_presenter(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(control, |data| data.presenter.as_ref().and_then(Weak::upgrade)).flatten()
    }

    /// `ItemsPanelRoot`: the panel hosting the containers, once realised.
    pub fn items_panel_root(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
        items_host(control)
    }

    /// `IsGrouping` (always false in Phase 4: grouping data is Phase 7).
    pub fn is_grouping(control: &DependencyObject) -> bool {
        control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ISGROUPING)) == Value::Bool(true)
    }

    /// `GroupStyle`: the collection of `GroupStyle` objects.
    pub fn group_style(control: &DependencyObject) -> Strong<DependencyObject> {
        with_data(control, |data| data.group_style.clone())
            .expect("an ItemsControl is created with its GroupStyle collection")
    }

    /// `GetGroupStyle(group, level)` without a selector: the entry at `level`, the last entry
    /// for deeper levels, `None` when the collection is empty.
    pub fn group_style_for_level(control: &DependencyObject, level: u32) -> Option<Strong<DependencyObject>> {
        let styles = Self::group_style(control);
        let count = DependencyObjectCollection::size(&styles);
        if count == 0 {
            return None;
        }
        object_value(DependencyObjectCollection::get_at(&styles, level.min(count - 1)).ok()?)
    }

    /// `ItemContainerGenerator` (`ItemsControl_Partial.cpp:1568-1588`): the control's lazily
    /// created generator.
    pub fn item_container_generator(control: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        if let Some(generator) = with_data(control, |data| data.generator.clone()).flatten() {
            return generator;
        }
        let generator = ItemContainerGenerator::create(control);
        let _ = control.set_value_internal(
            PropertyIndex(PROP_ITEMSCONTROL_ITEMCONTAINERGENERATOR),
            Value::Object(generator.clone()),
        );
        with_data(control, |data| data.generator = Some(generator.clone()));
        generator
    }

    /// `IGeneratorHost::View`: the `Items` collection.
    pub fn view(control: &DependencyObject) -> Strong<DependencyObject> {
        Self::items(control)
    }

    /// `IGeneratorHost::CollectionView`: the `ItemsSource` when it is an object exposing a
    /// collection, else `None` (`ItemsControl_Partial.cpp:1640-1662`).
    pub fn collection_view(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMSSOURCE)) {
            Value::Object(source) if source.class().find_collection().is_some() => Some(source),
            _ => None,
        }
    }

    /// `IGeneratorHost::GetContainerForItem(item, recycledContainer)`
    /// (`ItemsControl_Partial.cpp:1721-1780`): an own container is the item itself; otherwise a
    /// recycled container is reused when it is a UIElement, else
    /// `GetContainerForItemOverride`.
    pub fn get_container_for_item_for(
        control: &Strong<DependencyObject>,
        item: &Value,
        recycled: Option<&Strong<DependencyObject>>,
    ) -> Strong<DependencyObject> {
        if let Value::Object(object) = item
            && Self::is_item_its_own_container(control, item)
        {
            return object.clone();
        }
        if let Some(recycled) = recycled
            && is_ui_element(recycled)
        {
            return recycled.clone();
        }
        Self::get_container_for_item(control)
    }

    /// `IGeneratorHost::PrepareItemContainer(container, item)`
    /// (`ItemsControl_Partial.cpp:1811-1848`): runs `PrepareContainerForItemOverride`.
    pub fn prepare_item_container(
        control: &Strong<DependencyObject>,
        container: &Strong<DependencyObject>,
        item: &Value,
    ) {
        if let Some(prepare) = control
            .class()
            .overrides_chain::<ItemsControlOverrides>()
            .find_map(|table| table.prepare_container_for_item_override)
        {
            prepare(control, container, item);
        }
    }

    /// `IGeneratorHost::ClearContainerForItem(container, item)`
    /// (`ItemsControl_Partial.cpp:1850-1876`): runs `ClearContainerForItemOverride` and drops
    /// the `ItemContainerStyle` the control applied.
    pub fn clear_container_for_item(
        control: &Strong<DependencyObject>,
        container: &Strong<DependencyObject>,
        item: &Value,
    ) {
        if let Some(clear) = control
            .class()
            .overrides_chain::<ItemsControlOverrides>()
            .find_map(|table| table.clear_container_for_item_override)
        {
            clear(control, container, item);
        }
        with_data(control, |data| {
            data.styled
                .retain(|styled| styled.upgrade().is_some_and(|c| !c.ptr_eq(container)));
        });
    }

    /// `IGeneratorHost::IsHostForItemContainer(container)` (`ItemsControl_Partial.cpp:1882-1936`):
    /// whether `container` belongs to this control's generator or is an unparented own container
    /// present in `Items`.
    pub fn is_host_for_item_container(
        control: &Strong<DependencyObject>,
        container: &DependencyObject,
    ) -> bool {
        if let Some(generator) = with_data(control, |data| data.generator.clone()).flatten()
            && ItemContainerGenerator::index_from_container(&generator, container) >= 0
        {
            return true;
        }
        if with_data(control, |data| {
            data.entries
                .iter()
                .any(|entry| std::ptr::eq(&*entry.container, container))
        })
        .unwrap_or(false)
        {
            return true;
        }
        if container.parent().is_some() {
            return false;
        }
        let Some(object) = Weak::from_ref(container).upgrade() else {
            return false;
        };
        let value = Value::Object(object);
        ItemsControl::is_item_its_own_container(control, &value)
            && ItemCollection::index_of(&ItemsControl::items(control), &value) >= 0
    }

    /// `IGeneratorHost::GetGroupStyle(group, level)` (`ItemsControl_Partial.cpp:1967-2023`):
    /// a. the `GroupStyleSelector`'s `SelectGroupStyle(group, level)`; b. when that is unset or
    /// null, the `GroupStyle` at `level` (the last entry for deeper levels).
    pub fn get_group_style(
        control: &DependencyObject,
        group: &Value,
        level: u32,
    ) -> Option<Strong<DependencyObject>> {
        object_value(control.get_value(PropertyIndex(PROP_ITEMSCONTROL_GROUPSTYLESELECTOR)))
            .and_then(|selector| GroupStyleSelector::select_group_style(&selector, group, level))
            .or_else(|| Self::group_style_for_level(control, level))
    }

    /// Sets `GroupStyleSelector`.
    pub fn set_group_style_selector(
        control: &DependencyObject,
        selector: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_ITEMSCONTROL_GROUPSTYLESELECTOR),
            selector.map_or(Value::Null, |selector| Value::Object(selector.clone())),
        )
    }

    /// `IGeneratorHost::SetIsGrouping(isGrouping)` (`ItemsControl_Partial.cpp:2026-2040`): the
    /// internal `IsGrouping` write.
    pub fn set_is_grouping(control: &DependencyObject, is_grouping: bool) {
        let _ = control.set_value_internal(
            PropertyIndex(PROP_ITEMSCONTROL_ISGROUPING),
            Value::Bool(is_grouping),
        );
    }

    /// `ItemsControl::GetItemsOwner(element)` (`ItemsControl_Partial.cpp:1447-1559`): the
    /// `ItemsControl` whose items host is `element` (a panel templated by an `ItemsControl`,
    /// directly or through an `ItemsPresenter`).
    pub fn get_items_owner(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
        if !is_assignable_from(TypeIndex(TYPE_PANEL), element.type_index()) {
            return None;
        }
        if let Some(templated_parent) = namescope::templated_parent(element) {
            if is_items_control(&templated_parent) {
                return Some(templated_parent);
            }
            if crate::items_presenter::is_items_presenter(&templated_parent) {
                if let Some(owner) = namescope::templated_parent(&templated_parent)
                    && is_items_control(&owner)
                {
                    return Some(owner);
                }
                let mut node = templated_parent.parent();
                while let Some(current) = node {
                    if is_items_control(&current) {
                        return Some(current);
                    }
                    node = current.parent();
                }
            }
        }
        let mut node = element.parent();
        while let Some(current) = node {
            if is_items_control(&current) {
                return Some(current);
            }
            node = current.parent();
        }
        None
    }

    /// `ContainerFromIndex`.
    pub fn container_from_index(control: &DependencyObject, index: u32) -> Option<Strong<DependencyObject>> {
        // A ModernCollectionBasePanel host maps its own containers (`IItemContainerMapping`).
        if let Some(panel) = items_host(control)
            && ModernCollectionBasePanel::is_modern_collection_base_panel(&panel)
        {
            return ModernCollectionBasePanel::container_from_index(&panel, index as i32);
        }
        if let Some(generator) = with_data(control, |data| data.generator.clone()).flatten()
            && let Some(container) =
                ItemContainerGenerator::container_from_index(&generator, index as i32)
        {
            return Some(container);
        }
        with_data(control, |data| {
            data.entries
                .get(index as usize)
                .map(|entry| entry.container.clone())
        })
        .flatten()
    }

    /// `ContainerFromItem`.
    pub fn container_from_item(control: &DependencyObject, item: &Value) -> Option<Strong<DependencyObject>> {
        // A ModernCollectionBasePanel host maps its own containers (`IItemContainerMapping`).
        if let Some(panel) = items_host(control)
            && ModernCollectionBasePanel::is_modern_collection_base_panel(&panel)
        {
            return ModernCollectionBasePanel::container_from_item(&panel, item);
        }
        if let Some(generator) = with_data(control, |data| data.generator.clone()).flatten()
            && let Some(container) = ItemContainerGenerator::container_from_item(&generator, item)
        {
            return Some(container);
        }
        with_data(control, |data| {
            data.entries
                .iter()
                .find(|entry| entry.item == *item)
                .map(|entry| entry.container.clone())
        })
        .flatten()
    }

    /// `IndexFromContainer` (-1 when `container` is not one of the control's).
    pub fn index_from_container(control: &DependencyObject, container: &DependencyObject) -> i32 {
        // A ModernCollectionBasePanel host maps its own containers (`IItemContainerMapping`).
        if let Some(panel) = items_host(control)
            && ModernCollectionBasePanel::is_modern_collection_base_panel(&panel)
        {
            return ModernCollectionBasePanel::index_from_container(&panel, container);
        }
        if let Some(generator) = with_data(control, |data| data.generator.clone()).flatten() {
            let index = ItemContainerGenerator::index_from_container(&generator, container);
            if index >= 0 {
                return index;
            }
        }
        with_data(control, |data| {
            data.entries
                .iter()
                .position(|entry| std::ptr::eq(&*entry.container, container))
                .map_or(-1, |index| index as i32)
        })
        .unwrap_or(-1)
    }

    /// `ItemFromContainer`.
    pub fn item_from_container(control: &DependencyObject, container: &DependencyObject) -> Value {
        // A ModernCollectionBasePanel host maps its own containers (`IItemContainerMapping`).
        if let Some(panel) = items_host(control)
            && ModernCollectionBasePanel::is_modern_collection_base_panel(&panel)
        {
            return ModernCollectionBasePanel::item_from_container(&panel, container);
        }
        if let Some(generator) = with_data(control, |data| data.generator.clone()).flatten() {
            let item = ItemContainerGenerator::item_from_container(&generator, container);
            if item != Value::Null {
                return item;
            }
        }
        with_data(control, |data| {
            data.entries
                .iter()
                .find(|entry| std::ptr::eq(&*entry.container, container))
                .map(|entry| entry.item.clone())
        })
        .flatten()
        .unwrap_or(Value::Null)
    }

    /// `IsItemItsOwnContainerOverride` through the class's overrides.
    pub fn is_item_its_own_container(control: &Strong<DependencyObject>, item: &Value) -> bool {
        control
            .class()
            .overrides_chain::<ItemsControlOverrides>()
            .find_map(|table| table.is_item_its_own_container_override)
            .is_some_and(|hook| hook(control, item))
    }

    /// `IGeneratorHost::CanRecycleContainer` (`ItemsControl_Partial.cpp:869-876`): an
    /// ItemsControl lets every container recycle. ListViewBase's override (a container being
    /// dragged) lands with 08-04.
    pub(crate) fn can_recycle_container(_control: &Strong<DependencyObject>, _container: &DependencyObject) -> bool {
        true
    }

    /// `GetContainerForItemOverride` through the class's overrides.
    pub fn get_container_for_item(control: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        control
            .class()
            .overrides_chain::<ItemsControlOverrides>()
            .find_map(|table| table.get_container_for_item_override)
            .map_or_else(ContentPresenter::create, |hook| hook(control))
    }

    /// `ItemsControl::IsItemItsOwnContainerOverrideImpl`: the item is a UIElement.
    pub fn is_item_its_own_container_override_default(
        _control: &Strong<DependencyObject>,
        item: &Value,
    ) -> bool {
        matches!(item, Value::Object(object) if is_ui_element(object))
    }

    /// `ItemsControl::GetContainerForItemOverrideImpl`: a new `ContentPresenter`.
    pub fn get_container_for_item_override_default(
        _control: &Strong<DependencyObject>,
    ) -> Strong<DependencyObject> {
        ContentPresenter::create()
    }

    /// `ItemsControl::PrepareContainerForItemOverrideImpl`. A non-UIElement item with no
    /// `ItemTemplate`/`ItemTemplateSelector` gets the `DisplayMemberPath` template only when a
    /// path is set; otherwise the presenter's own selection (implicit `DataTemplateKey`, then
    /// the text default) applies, so the implicit key keeps its place in the precedence order.
    pub fn prepare_container_for_item_override_default(
        control: &Strong<DependencyObject>,
        container: &Strong<DependencyObject>,
        item: &Value,
    ) {
        let item_is_container = matches!(item, Value::Object(object) if object.ptr_eq(container));
        if !item_is_container {
            let (content, template, selector) = if is_content_presenter(container) {
                (
                    PROP_CONTENTPRESENTER_CONTENT,
                    PROP_CONTENTPRESENTER_CONTENTTEMPLATE,
                    PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR,
                )
            } else if is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), container.type_index()) {
                (
                    PROP_CONTENTCONTROL_CONTENT,
                    PROP_CONTENTCONTROL_CONTENTTEMPLATE,
                    PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR,
                )
            } else {
                // "We only know how to initialize ContentPresenters and ContentControls".
                apply_item_container_style(control, container, item);
                return;
            };
            let mut item_template = control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMTEMPLATE));
            let item_selector =
                control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMTEMPLATESELECTOR));
            let item_is_ui = matches!(item, Value::Object(object) if is_ui_element(object));
            if !item_is_ui && item_template == Value::Null && item_selector == Value::Null
                && let Value::Str(path) =
                    control.get_value(PropertyIndex(PROP_ITEMSCONTROL_DISPLAYMEMBERPATH))
                && !path.is_empty()
            {
                item_template = Value::Object(display_member_template(control, &path));
            }
            // Template and selector first, so the content realises once with its template.
            let _ = container.set_value(PropertyIndex(template), item_template);
            let _ = container.set_value(PropertyIndex(selector), item_selector);
            let _ = container.set_value(PropertyIndex(content), item.clone());
        }
        apply_item_container_style(control, container, item);
    }

    /// `ItemsControl::ClearContainerForItemOverrideImpl`: an own container loses the style the
    /// control gave it; a generated container hosting a FrameworkElement item drops its
    /// templates.
    pub fn clear_container_for_item_override_default(
        control: &Strong<DependencyObject>,
        container: &Strong<DependencyObject>,
        item: &Value,
    ) {
        let own = matches!(item, Value::Object(object) if object.ptr_eq(container));
        if own {
            let from_control = with_data(control, |data| {
                data.styled
                    .iter()
                    .any(|styled| styled.upgrade().is_some_and(|c| c.ptr_eq(container)))
            })
            .unwrap_or(false);
            if from_control {
                let _ = container.clear_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE));
            }
        } else if matches!(item, Value::Object(object)
            if is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), object.type_index()))
        {
            let (template, selector) = if is_content_presenter(container) {
                (
                    PROP_CONTENTPRESENTER_CONTENTTEMPLATE,
                    PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR,
                )
            } else {
                (
                    PROP_CONTENTCONTROL_CONTENTTEMPLATE,
                    PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR,
                )
            };
            let _ = container.set_value(PropertyIndex(template), Value::Null);
            let _ = container.set_value(PropertyIndex(selector), Value::Null);
        }
        UIElement::invalidate_measure(container);
    }
}
