//! `Microsoft.UI.Xaml.Controls.ListViewBaseHeaderItem`: the abstract base of the group header
//! containers `ListViewHeaderItem` and `GridViewHeaderItem` (CTRL-02, gap G10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBaseHeaderItem_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBaseHeaderItem_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:9413-9481 (default styles)
//! Implements: Microsoft.UI.Xaml.Controls.ListViewBaseHeaderItem
//!
//! Ported:
//! - `SetParent`/`GetParent`: a weak reference to the owning `ListViewBase` (the generator sets
//!   it when it realises a header; `None` once recycled).
//! - `ChangeVisualState` (:195-237): CommonStates `Disabled`/`Pressed`/`PointerOver`/`Normal`
//!   and FocusStates `Focused`/`PointerFocused`/`Unfocused`, from `m_IsPressed`,
//!   `m_IsPointerOver`, `IsEnabled` and `FocusState`.
//! - `OnApplyTemplate`, `OnGotFocus`/`OnLostFocus`, `OnPointerPressed`/`Released`/
//!   `CaptureLost`/`Entered`/`Exited` (:28-194): the state flags and the state refresh.
//! - The generic.xaml default styles of `ListViewHeaderItem` and `GridViewHeaderItem`
//!   (:9413-9481), code-built as `thumb.rs` does for Thumb because generic.xaml is not vendored
//!   (`tracking/deviations/08-33-header-items-generic-style.md`).
//!
//! Not yet ported (the owners are later gap-closure plans, recorded in the deviation file):
//! the parent callbacks `GroupHeaderItemFocused`/`Unfocused`, `OnGroupHeaderKeyDown`/`KeyUp`
//! and `OnHeaderItemTap` (ListViewBase has no group keyboard/tap handling yet: 08-47), and
//! `GetGroupBounds`, `CoerceStickyHeaderOffsets`, the layout-transition notifications and
//! `LeaveImpl`'s sticky-wrapper reset (they read the `ModernCollectionBasePanel` group cache:
//! 08-51, 08-47).

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, PROP_CONTENTCONTROL_CONTENT,
    PROP_CONTENTCONTROL_CONTENTTEMPLATE, PROP_CONTENTCONTROL_CONTENTTRANSITIONS,
    PROP_CONTENTPRESENTER_CONTENT, PROP_CONTENTPRESENTER_CONTENTTEMPLATE,
    PROP_CONTENTPRESENTER_CONTENTTRANSITIONS, PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT,
    PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT, PROP_CONTROL_BACKGROUND,
    PROP_CONTROL_BORDERBRUSH, PROP_CONTROL_BORDERTHICKNESS, PROP_CONTROL_CORNERRADIUS,
    PROP_CONTROL_FONTFAMILY, PROP_CONTROL_FONTSIZE, PROP_CONTROL_HORIZONTALCONTENTALIGNMENT,
    PROP_CONTROL_ISENABLED, PROP_CONTROL_PADDING, PROP_CONTROL_TEMPLATE,
    PROP_CONTROL_VERTICALCONTENTALIGNMENT, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_PANEL_BACKGROUND,
    PROP_SHAPE_STROKE, PROP_SHAPE_STROKETHICKNESS, PROP_STACKPANEL_BORDERBRUSH,
    PROP_STACKPANEL_BORDERTHICKNESS, PROP_STACKPANEL_CORNERRADIUS,
    PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, TYPE_LISTVIEWBASEHEADERITEM,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{BaseSource, ClassVTable, DependencyObject, StructValue, Value};
use uno_styling::{ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};
use uno_types::Thickness;

use crate::content_control::{CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set};
use crate::content_presenter::ContentPresenter;
use crate::control::{ControlData, control_drain_class_data, create_control_with};
use crate::control_template::ControlTemplate;
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::panel::Panel;
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::shapes::Rectangle;
use crate::stack_panel::StackPanel;
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;
use crate::visual_state_manager::VisualStateManager;

/// `m_wrParentListViewBase`, `m_IsPressed`, `m_IsPointerOver`, in `ControlData::extra`.
#[derive(Default)]
struct HeaderItemData {
    parent: Option<Weak<DependencyObject>>,
    pressed: bool,
    pointer_over: bool,
}

pub(crate) static LIST_VIEW_BASE_HEADER_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWBASEHEADERITEM),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_list_view_base_header_item),
    validate_set: Some(content_control_validate_set),
    on_property_changed: CONTENT_CONTROL_VTABLE.on_property_changed,
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(header_item_on_apply_template),
    ..ClassVTable::EMPTY
};

fn create_list_view_base_header_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_header_item_derived(type_index, &LIST_VIEW_BASE_HEADER_ITEM_VTABLE)
}

/// Allocates a `ListViewBaseHeaderItem` subclass instance with `vtable` and installs its
/// pointer/focus class handlers.
pub(crate) fn create_header_item_derived(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let item = create_control_with(type_index, vtable);
    item.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(HeaderItemData::default()));
    });
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_focus_changed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_focus_changed as RoutedEventHandlerFn),
    ] {
        add_handler_record(&item, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    item
}

fn with_data<R>(item: &DependencyObject, f: impl FnOnce(&mut HeaderItemData) -> R) -> Option<R> {
    item.class_data_mut::<ControlData, _>(|data| {
        data.extra
            .as_mut()
            .and_then(|extra| extra.downcast_mut::<HeaderItemData>())
            .map(f)
    })
    .flatten()
}


/// `ChangeVisualState(useTransitions)` (:195-237).
fn change_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
    let enabled = matches!(item.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true));
    let (pressed, pointer_over) =
        with_data(item, |data| (data.pressed, data.pointer_over)).unwrap_or((false, false));
    let common = if !enabled {
        "Disabled"
    } else if pressed {
        "Pressed"
    } else if pointer_over {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(item, common, use_transitions);
    let focus = match UIElement::focus_state(item) {
        FocusState::Keyboard | FocusState::Programmatic => "Focused",
        FocusState::Pointer => "PointerFocused",
        FocusState::Unfocused => "Unfocused",
    };
    VisualStateManager::go_to_state(item, focus, use_transitions);
}

/// `OnApplyTemplate` (:28-35).
fn header_item_on_apply_template(item: &Strong<DependencyObject>) {
    change_visual_state(item, false);
}

fn upgrade(sender: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(sender).upgrade()
}

/// `OnGotFocus` (:36-50, `ChangeVisualState(false)`) and `OnLostFocus` (:51-65,
/// `ChangeVisualState(true)`).
extern "C" fn on_focus_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(item) = upgrade(sender) else {
        return;
    };
    let lost = UIElement::focus_state(&item) == FocusState::Unfocused;
    change_visual_state(&item, lost);
}

/// `OnPointerPressed` (:126-138).
extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(item) = upgrade(sender) else {
        return;
    };
    if with_data(&item, |data| !std::mem::replace(&mut data.pressed, true)).unwrap_or(false) {
        change_visual_state(&item, true);
    }
}

/// `OnPointerReleased` (:139-162). The semantic-zoom `Handled` marking needs
/// `ListViewBase.SemanticZoomOwner`, which is not ported (no SemanticZoom).
extern "C" fn on_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(item) = upgrade(sender) else {
        return;
    };
    with_data(&item, |data| data.pressed = false);
    change_visual_state(&item, true);
}

/// `OnPointerCaptureLost` (:163-173) and `OnPointerExited` (:184-194).
extern "C" fn on_pointer_capture_lost(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = upgrade(sender) else {
        return;
    };
    with_data(&item, |data| {
        data.pressed = false;
        data.pointer_over = false;
    });
    change_visual_state(&item, true);
}

extern "C" fn on_pointer_exited(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    on_pointer_capture_lost(ctx, sender, args);
}

/// `OnPointerEntered` (:174-183).
extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(item) = upgrade(sender) else {
        return;
    };
    with_data(&item, |data| data.pointer_over = true);
    change_visual_state(&item, true);
}

// ---------------------------------------------------------------------------------------------
// The generic.xaml default styles (:9413-9481). `ListViewHeaderItem` and `GridViewHeaderItem`
// share one shape; only the TargetType and the `{ListView|GridView}HeaderItem*` keys differ.

/// The `{prefix}HeaderItem*` resource keys of one header type.
struct HeaderStyleKeys {
    font_size: &'static str,
    background: &'static str,
    min_height: &'static str,
    divider_stroke: &'static str,
}

const LIST_VIEW_KEYS: HeaderStyleKeys = HeaderStyleKeys {
    font_size: "ListViewHeaderItemThemeFontSize",
    background: "ListViewHeaderItemBackground",
    min_height: "ListViewHeaderItemMinHeight",
    divider_stroke: "ListViewHeaderItemDividerStroke",
};

const GRID_VIEW_KEYS: HeaderStyleKeys = HeaderStyleKeys {
    font_size: "GridViewHeaderItemThemeFontSize",
    background: "GridViewHeaderItemBackground",
    min_height: "GridViewHeaderItemMinHeight",
    divider_stroke: "GridViewHeaderItemDividerStroke",
};

/// `HorizontalAlignment.Left` / `VerticalAlignment.Top`.
const ALIGNMENT_LEFT_OR_TOP: i64 = 0;
/// `VerticalAlignment.Bottom`.
const ALIGNMENT_BOTTOM: i64 = 2;
/// `HorizontalAlignment.Stretch`.
const ALIGNMENT_STRETCH: i64 = 3;

fn thickness(left: f64, top: f64, right: f64, bottom: f64) -> Value {
    Value::Struct(StructValue::Thickness(Thickness { left, top, right, bottom }))
}

/// The header `ControlTemplate`: a `StackPanel` holding the `ContentPresenter` and the divider
/// `Rectangle`.
fn header_template(cx: &mut TemplateContext, keys: &HeaderStyleKeys) -> Strong<DependencyObject> {
    let root = StackPanel::create();
    for (target, source) in [
        (PROP_PANEL_BACKGROUND, PROP_CONTROL_BACKGROUND),
        (PROP_STACKPANEL_BORDERBRUSH, PROP_CONTROL_BORDERBRUSH),
        (PROP_STACKPANEL_BORDERTHICKNESS, PROP_CONTROL_BORDERTHICKNESS),
        (PROP_STACKPANEL_CORNERRADIUS, PROP_CONTROL_CORNERRADIUS),
    ] {
        cx.template_bind(&root, PropertyIndex(target), PropertyIndex(source));
    }

    let presenter = ContentPresenter::create();
    let _ = cx.register_name("ContentPresenter", &presenter);
    for (target, source) in [
        (PROP_FRAMEWORKELEMENT_MARGIN, PROP_CONTROL_PADDING),
        (PROP_CONTENTPRESENTER_CONTENT, PROP_CONTENTCONTROL_CONTENT),
        (PROP_CONTENTPRESENTER_CONTENTTEMPLATE, PROP_CONTENTCONTROL_CONTENTTEMPLATE),
        (PROP_CONTENTPRESENTER_CONTENTTRANSITIONS, PROP_CONTENTCONTROL_CONTENTTRANSITIONS),
        (PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT, PROP_CONTROL_HORIZONTALCONTENTALIGNMENT),
        (PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT, PROP_CONTROL_VERTICALCONTENTALIGNMENT),
    ] {
        cx.template_bind(&presenter, PropertyIndex(target), PropertyIndex(source));
    }

    let divider = Rectangle::create();
    cx.set_theme_resource(
        &divider,
        PropertyIndex(PROP_SHAPE_STROKE),
        ResourceKey::string(keys.divider_stroke),
        BaseSource::Local,
    );
    for (property, value) in [
        (PROP_SHAPE_STROKETHICKNESS, Value::F64(0.5)),
        (PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(1.0)),
        (PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(ALIGNMENT_BOTTOM)),
        (PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(ALIGNMENT_STRETCH)),
        (PROP_FRAMEWORKELEMENT_MARGIN, thickness(12.0, 8.0, 12.0, 0.0)),
    ] {
        let _ = divider.set_value(PropertyIndex(property), value);
    }

    let children = Panel::children(&root).expect("StackPanel has Children");
    let _ = UIElementCollection::append(&children, Value::Object(presenter));
    let _ = UIElementCollection::append(&children, Value::Object(divider));
    root
}

fn list_view_header_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    header_template(cx, &LIST_VIEW_KEYS)
}

fn grid_view_header_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    header_template(cx, &GRID_VIEW_KEYS)
}

/// Builds and registers the default style of `target` in the framework generic dictionary.
fn register_default_style(target: TypeIndex, keys: &HeaderStyleKeys, factory: TemplateFactory) {
    let style = Style::create_for_target(target);
    let template = ControlTemplate::create_for_target(target, factory);
    let setters = Style::setters(&style);
    for (property, value) in [
        (
            PROP_CONTROL_FONTFAMILY,
            uno_styling::theme_resource_value(ResourceKey::string("ContentControlThemeFontFamily")),
        ),
        (PROP_CONTROL_FONTSIZE, uno_styling::theme_resource_value(ResourceKey::string(keys.font_size))),
        (PROP_CONTROL_BACKGROUND, uno_styling::theme_resource_value(ResourceKey::string(keys.background))),
        (PROP_FRAMEWORKELEMENT_MARGIN, thickness(0.0, 0.0, 0.0, 4.0)),
        (PROP_CONTROL_PADDING, thickness(12.0, 8.0, 12.0, 0.0)),
        (PROP_CONTROL_HORIZONTALCONTENTALIGNMENT, Value::Enum(ALIGNMENT_LEFT_OR_TOP)),
        (PROP_CONTROL_VERTICALCONTENTALIGNMENT, Value::Enum(ALIGNMENT_LEFT_OR_TOP)),
        (
            PROP_FRAMEWORKELEMENT_MINHEIGHT,
            uno_styling::theme_resource_value(ResourceKey::string(keys.min_height)),
        ),
        // `{StaticResource UseSystemFocusVisuals}` is `True` in every theme dictionary
        // (Common_themeresources.xaml); a static resource is resolved once, at load.
        (PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, Value::Bool(true)),
        (PROP_CONTROL_TEMPLATE, Value::Object(template)),
    ] {
        let setter = Setter::create_with(PropertyIndex(property), value);
        let _ = SetterBaseCollection::add(&setters, &setter);
    }
    ResourceDictionary::insert(
        &uno_styling::framework_generic(),
        ResourceKey::type_key(target),
        Value::Object(style),
    );
}

thread_local! {
    static LIST_VIEW_STYLE_REGISTERED: Cell<bool> = const { Cell::new(false) };
    static GRID_VIEW_STYLE_REGISTERED: Cell<bool> = const { Cell::new(false) };
}

/// Registers the generic.xaml `ListViewHeaderItem` default style (:9447-9481), once per thread.
pub(crate) fn ensure_list_view_header_default_style(target: TypeIndex) {
    if !LIST_VIEW_STYLE_REGISTERED.with(|flag| flag.replace(true)) {
        register_default_style(target, &LIST_VIEW_KEYS, TemplateFactory::new(list_view_header_template));
    }
}

/// Registers the generic.xaml `GridViewHeaderItem` default style (:9413-9446), once per thread.
pub(crate) fn ensure_grid_view_header_default_style(target: TypeIndex) {
    if !GRID_VIEW_STYLE_REGISTERED.with(|flag| flag.replace(true)) {
        register_default_style(target, &GRID_VIEW_KEYS, TemplateFactory::new(grid_view_header_template));
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ListViewBaseHeaderItem`; instances are
/// `Strong<DependencyObject>`.
pub struct ListViewBaseHeaderItem;

impl ListViewBaseHeaderItem {
    /// The class vtable, for base chaining by the header containers.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_BASE_HEADER_ITEM_VTABLE
    }

    /// `SetParent(pParent)`: the owning `ListViewBase` (held weakly), or `None` on recycle.
    pub fn set_parent(item: &DependencyObject, parent: Option<&DependencyObject>) {
        with_data(item, |data| data.parent = parent.map(Weak::from_ref));
    }

    /// `GetParent()`: the owning `ListViewBase`, if it is still alive.
    pub fn parent(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(item, |data| data.parent.as_ref().and_then(Weak::upgrade)).flatten()
    }

    /// `ChangeVisualState(useTransitions)`.
    pub fn change_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
        change_visual_state(item, use_transitions);
    }

    /// The pointer flags `(m_IsPressed, m_IsPointerOver)`.
    pub fn pointer_state(item: &DependencyObject) -> (bool, bool) {
        with_data(item, |data| (data.pressed, data.pointer_over)).unwrap_or((false, false))
    }
}
