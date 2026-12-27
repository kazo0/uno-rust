//! Raises `ContextRequested` for the pointer and the keyboard, and opens the `ContextFlyout` of
//! the element that hears it.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/ContextMenuProcessor.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp (OnContextRequested)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/ContextMenuProcessor.cs

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_UIELEMENT_CONTEXTREQUESTED, PROP_UIELEMENT_CONTEXTFLYOUT, TYPE_PASSWORDBOX,
    TYPE_TEXTBLOCK, TYPE_TEXTBOX,
};
use uno_props::events::{EventIndex, RoutedEventArgs, invoke_handlers};
use uno_props::{BaseSource, DependencyObject, PropertyError, Value};
use uno_types::{Point, PointF};

use crate::flyout_base::FlyoutBase;
use crate::flyout_show_options::FlyoutShowOptions;
use crate::gesture_events::ContextRequestedEventArgs;
use crate::hit_test::is_hit_test_visible;
use crate::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
use crate::live_tree::{is_live, is_live_object};
use crate::text_editing::text_selection;
use crate::ui_element::is_ui_element;

/// `FlyoutShowMode.Standard`.
const SHOW_MODE_STANDARD: i64 = 1;
const VIRTUAL_KEY_APPLICATION: u32 = 0x5D;
const VIRTUAL_KEY_F10: u32 = 0x79;
const VIRTUAL_KEY_GAMEPAD_MENU: u32 = 0xCF;

/// `ProcessContextRequestOnKeyboardInput` (ContextMenuProcessor.cpp:28-44): Shift+F10, the menu
/// key and the gamepad's menu button.
pub(crate) fn process_key_down(source: &Strong<DependencyObject>, key: u32, modifiers: u32) {
    if (key == VIRTUAL_KEY_F10 && modifiers & VIRTUAL_KEY_MODIFIER_SHIFT != 0)
        || key == VIRTUAL_KEY_APPLICATION
        || key == VIRTUAL_KEY_GAMEPAD_MENU
    {
        raise_context_requested(source, None, None);
    }
}

/// `RaiseContextRequestedEvent` (ContextMenuProcessor.cpp:46-76). `point` is the window position,
/// or `None` for WinUI's `(-1, -1)`. Returns whether the request was handled.
///
/// Each element on the route shows its `ContextFlyout` before its own handlers run, unless an
/// element below it handled the request. An element that cannot be hit is skipped
/// (`bIgnoreVisibility` is false, eventmgr.cpp:1361-1366). No borrow is held here: a handler may
/// change the tree.
pub(crate) fn raise_context_requested(
    source: &Strong<DependencyObject>,
    original_source: Option<Strong<DependencyObject>>,
    point: Option<Point>,
) -> bool {
    // An earlier handler of the same input may have removed the element.
    if !is_live_object(source) {
        return false;
    }
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(original_source.unwrap_or_else(|| source.clone())));
    args.set_payload(ContextRequestedEventArgs::new(point));
    let mut current = Some(source.clone());
    while let Some(element) = current {
        if is_ui_element(&element) && is_hit_test_visible(&element) {
            if !args.handled() {
                on_context_requested(&element, &mut args);
            }
            let event = EventIndex(EVENT_UIELEMENT_CONTEXTREQUESTED);
            invoke_handlers(&element, event, &mut args);
        }
        current = element.parent();
    }
    args.handled()
}

/// `CUIElement::OnContextRequested` (uielement.cpp:12516-12522), the class handler.
fn on_context_requested(element: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    if is_a(element, TYPE_TEXTBLOCK) {
        if text_selection::is_text_selection_enabled(element) {
            return text_selection::on_context_requested(element, args);
        }
        // uielement.cpp:12564-12569: the default menu is only for text that can be selected.
        // The check comes first, because reading the default creates the menu.
        let property = PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT);
        if element.base_value_source(property) == BaseSource::Default {
            return;
        }
    }
    show_context_flyout(element, element, args);
}

/// `CUIElement::OnContextRequestedCore` (uielement.cpp:12527-12605): shows the `ContextFlyout`
/// of `flyout_owner` on `target` and marks the request handled.
fn show_context_flyout(
    target: &Strong<DependencyObject>,
    flyout_owner: &Strong<DependencyObject>,
    args: &mut RoutedEventArgs,
) {
    // A flyout does not open on an element that is not in the tree.
    if !is_live(target) {
        return;
    }
    let flyout = match flyout_owner.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) {
        Value::Object(flyout) if FlyoutBase::is_flyout_base(&flyout) => flyout,
        _ => return,
    };
    // The menu of an editable text control is placed at the control, not at the pointer.
    let is_text_edit = is_a(target, TYPE_TEXTBOX) || is_a(target, TYPE_PASSWORDBOX);
    let point = args
        .payload::<ContextRequestedEventArgs>()
        .filter(|_| !is_text_edit)
        .and_then(|request| request.try_get_position(Some(target)));
    let shown = match point {
        Some(point) => show_at_point(&flyout, target, point),
        None => FlyoutBase::show_at(&flyout, target),
    };
    if shown.is_ok() {
        args.set_handled(true);
    }
}

fn show_at_point(
    flyout: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    point: Point,
) -> Result<(), PropertyError> {
    let position = PointF {
        x: point.x as f32,
        y: point.y as f32,
    };
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_position(&options, Some(position))?;
    FlyoutShowOptions::set_show_mode(&options, SHOW_MODE_STANDARD)?;
    FlyoutBase::show_at_with_options(flyout, Some(target), Some(&options))
}

fn is_a(element: &DependencyObject, ty: u32) -> bool {
    is_assignable_from(TypeIndex(ty), element.type_index())
}
