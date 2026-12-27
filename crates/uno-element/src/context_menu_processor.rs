//! Raises `ContextRequested` for the pointer and the keyboard.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/ContextMenuProcessor.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/ContextMenuProcessor.cs

use uno_base::Strong;
use uno_meta::tables::EVENT_UIELEMENT_CONTEXTREQUESTED;
use uno_props::DependencyObject;
use uno_props::events::{EventIndex, RoutedEventArgs, invoke_handlers};
use uno_types::Point;

use crate::gesture_events::ContextRequestedEventArgs;
use crate::hit_test::is_hit_test_visible;
use crate::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
use crate::live_tree::is_live_object;
use crate::ui_element::is_ui_element;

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
/// The route skips the handlers of an element that cannot be hit (`bIgnoreVisibility` is false,
/// eventmgr.cpp:1361-1366). No borrow is held here: a handler may change the tree.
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
            invoke_handlers(
                &element,
                EventIndex(EVENT_UIELEMENT_CONTEXTREQUESTED),
                &mut args,
            );
        }
        current = element.parent();
    }
    args.handled()
}
