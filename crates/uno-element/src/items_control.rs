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
//! This is the Phase 4 boundary of research Open Question 6: every item gets a container, there
//! is no virtualization, recycling or `ItemContainerGenerator`, and grouping data is Phase 7
//! (IVIC-*). What is ported:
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
    PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE, PROP_ITEMSCONTROL_ITEMCONTAINERSTYLESELECTOR,
    PROP_ITEMSCONTROL_ITEMS, PROP_ITEMSCONTROL_ITEMSPANEL, PROP_ITEMSCONTROL_ITEMSSOURCE,
    PROP_ITEMSCONTROL_ITEMTEMPLATE, PROP_ITEMSCONTROL_ITEMTEMPLATESELECTOR,
    PROP_TEXTBLOCK_TEXT, TYPE_CONTENTCONTROL, TYPE_FRAMEWORKELEMENT, TYPE_ITEMSCONTROL,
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
use crate::style_selector::StyleSelector;
use crate::text_block::TextBlock;
use crate::ui_element::{UIElement, is_ui_element};
use crate::ui_element_collection::UIElementCollection;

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

/// The overridables of `ItemsControl`. A `None` slot inherits the base class's; a subclass
/// that wants the base behaviour calls the matching `ItemsControl::*_default` function.
pub struct ItemsControlOverrides {
    pub get_container_for_item_override: Option<GetContainerForItemOverrideFn>,
    pub prepare_container_for_item_override: Option<ContainerForItemOverrideFn>,
    pub clear_container_for_item_override: Option<ContainerForItemOverrideFn>,
    pub is_item_its_own_container_override: Option<IsItemItsOwnContainerOverrideFn>,
    pub on_items_changed: Option<OnItemsChangedFn>,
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
    ItemCollection::add_vector_changed(&items, on_items_vector_changed, link_ctx(link));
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
        PROP_ITEMSCONTROL_ITEMTEMPLATE
        | PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE
        | PROP_ITEMSCONTROL_DISPLAYMEMBERPATH
        | PROP_ITEMSCONTROL_GROUPSTYLESELECTOR => refresh_containers(&control),
        // `OnItemTemplateSelectorChangedImpl` / `OnItemContainerStyleSelectorChangedImpl`:
        // only when the non-selector property is unset.
        PROP_ITEMSCONTROL_ITEMTEMPLATESELECTOR => {
            if object.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMTEMPLATE)) == Value::Null {
                refresh_containers(&control);
            }
        }
        PROP_ITEMSCONTROL_ITEMCONTAINERSTYLESELECTOR => {
            if object.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE)) == Value::Null
            {
                refresh_containers(&control);
            }
        }
        PROP_ITEMSCONTROL_ITEMSPANEL => on_items_panel_changed(&control),
        _ => {}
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
        let token = source.add_vector_changed(on_source_vector_changed, link_ctx(link));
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
    if let Some(hook) = control
        .class()
        .overrides_chain::<ItemsControlOverrides>()
        .find_map(|table| table.on_items_changed)
    {
        hook(&control, change, index);
    }
    let mirroring = with_data(&control, |data| data.mirroring).unwrap_or(false);
    sync_containers(&control, change == CollectionChange::Reset && !mirroring);
}

/// `RefreshContainers`: every container is regenerated.
fn refresh_containers(control: &Strong<DependencyObject>) {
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
/// then `PrepareContainerForItemOverride`.
fn generate_container(control: &Strong<DependencyObject>, item: Value) -> Entry {
    let own = match &item {
        Value::Object(object) if ItemsControl::is_item_its_own_container(control, &item) => {
            Some(object.clone())
        }
        _ => None,
    };
    let container = own.unwrap_or_else(|| ItemsControl::get_container_for_item(control));
    if let Some(prepare) = control
        .class()
        .overrides_chain::<ItemsControlOverrides>()
        .find_map(|table| table.prepare_container_for_item_override)
    {
        prepare(control, &container, &item);
    }
    Entry { item, container }
}

fn clear_container(control: &Strong<DependencyObject>, entry: &Entry) {
    if let Some(clear) = control
        .class()
        .overrides_chain::<ItemsControlOverrides>()
        .find_map(|table| table.clear_container_for_item_override)
    {
        clear(control, &entry.container, &entry.item);
    }
    with_data(control, |data| {
        data.styled
            .retain(|styled| styled.upgrade().is_some_and(|c| !c.ptr_eq(&entry.container)));
    });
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
    sync_containers(control, false);
}

/// `CItemsPanelTemplate::LoadContent` into `presenter`: the `ItemsPanel` recipe's panel, or a
/// `StackPanel` when there is none (or the template is invalid).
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
    ItemsPresenter::set_items_panel(presenter, Some(panel));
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

    /// `ContainerFromIndex`.
    pub fn container_from_index(control: &DependencyObject, index: u32) -> Option<Strong<DependencyObject>> {
        with_data(control, |data| {
            data.entries
                .get(index as usize)
                .map(|entry| entry.container.clone())
        })
        .flatten()
    }

    /// `ContainerFromItem`.
    pub fn container_from_item(control: &DependencyObject, item: &Value) -> Option<Strong<DependencyObject>> {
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
