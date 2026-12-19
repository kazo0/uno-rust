//! `ScrollViewer` focus handling: XY-navigation key routing and focus-driven BringIntoView.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.focus.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/InputManager.cs (NotifyFocusChanged)
//!   winui@14364e6c src/dxaml/xcp/core/dll/focusmgr.cpp (UpdateFocus: shouldBringIntoView)
//! Implements: Microsoft.UI.Xaml.Controls.ScrollViewer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs
//!
//! `HandleKeyDownForXYNavigation` / `GetNextFocusCandidate` (ScrollViewer.focus.cs:10-180) decide
//! whether a navigation key scrolls the ScrollViewer or moves focus, and are called from
//! `ScrollViewer::OnKeyDown`. `bring_focused_element_into_view` is the focus-driven scroll:
//! `FocusManager::UpdateFocus` calls `InputManager.NotifyFocusChanged` for keyboard focus (or
//! `ForceBringIntoView`), which raises a `from_focus` `BringIntoViewRequested` so each
//! ScrollViewer on the route can honour its `BringIntoViewOnFocusChange` property.

use uno_base::Strong;
use uno_props::{DependencyObject, Value};
use uno_types::{Matrix, Rect};

use crate::focus_events::FocusNavigationDirection;
use crate::focus_manager::{FindNextElementOptions, FocusManager};
use crate::scrolling::scroll_viewer::presenter;
use crate::ui_element::{UIElement, is_framework_element};

/// `VirtualKey` values `OnKeyDown` reads.
pub(crate) const VK_PAGE_UP: u32 = 33;
pub(crate) const VK_PAGE_DOWN: u32 = 34;
pub(crate) const VK_END: u32 = 35;
pub(crate) const VK_HOME: u32 = 36;
pub(crate) const VK_LEFT: u32 = 37;
pub(crate) const VK_UP: u32 = 38;
pub(crate) const VK_RIGHT: u32 = 39;
pub(crate) const VK_DOWN: u32 = 40;
const VK_GAMEPAD_RIGHT_SHOULDER: u32 = 199;
const VK_GAMEPAD_LEFT_SHOULDER: u32 = 200;
const VK_GAMEPAD_LEFT_TRIGGER: u32 = 201;
const VK_GAMEPAD_RIGHT_TRIGGER: u32 = 202;
const VK_GAMEPAD_DPAD_UP: u32 = 203;
const VK_GAMEPAD_DPAD_DOWN: u32 = 204;
const VK_GAMEPAD_DPAD_LEFT: u32 = 205;
const VK_GAMEPAD_DPAD_RIGHT: u32 = 206;
const VK_GAMEPAD_LEFT_THUMBSTICK_UP: u32 = 211;
const VK_GAMEPAD_LEFT_THUMBSTICK_DOWN: u32 = 212;
const VK_GAMEPAD_LEFT_THUMBSTICK_RIGHT: u32 = 213;
const VK_GAMEPAD_LEFT_THUMBSTICK_LEFT: u32 = 214;

/// `FocusHelper.GetNavigationDirection` / `GetPageNavigationDirection`.
fn navigation_direction(key: u32) -> Option<FocusNavigationDirection> {
    match key {
        VK_GAMEPAD_DPAD_UP | VK_GAMEPAD_LEFT_THUMBSTICK_UP | VK_UP | VK_GAMEPAD_LEFT_TRIGGER => {
            Some(FocusNavigationDirection::Up)
        }
        VK_GAMEPAD_DPAD_DOWN | VK_GAMEPAD_LEFT_THUMBSTICK_DOWN | VK_DOWN | VK_GAMEPAD_RIGHT_TRIGGER => {
            Some(FocusNavigationDirection::Down)
        }
        VK_GAMEPAD_DPAD_LEFT | VK_GAMEPAD_LEFT_THUMBSTICK_LEFT | VK_LEFT | VK_GAMEPAD_LEFT_SHOULDER => {
            Some(FocusNavigationDirection::Left)
        }
        VK_GAMEPAD_DPAD_RIGHT | VK_GAMEPAD_LEFT_THUMBSTICK_RIGHT | VK_RIGHT | VK_GAMEPAD_RIGHT_SHOULDER => {
            Some(FocusNavigationDirection::Right)
        }
        _ => None,
    }
}

/// `FocusHelper.IsGamepadPageNavigationDirection`.
fn is_gamepad_page_navigation(key: u32) -> bool {
    matches!(key, VK_GAMEPAD_LEFT_SHOULDER | VK_GAMEPAD_RIGHT_SHOULDER | VK_GAMEPAD_LEFT_TRIGGER | VK_GAMEPAD_RIGHT_TRIGGER)
}

/// `GetNextFocusCandidate` (ScrollViewer.focus.cs:126-180).
fn next_focus_candidate(
    presenter: &Strong<DependencyObject>,
    direction: FocusNavigationDirection,
    is_page_navigation: bool,
) -> Option<Strong<DependencyObject>> {
    let mut options = FindNextElementOptions::new();
    if let Some(content) = crate::content_presenter::hosted_ui_element_content(presenter) {
        options.search_root = Some(content);
    } else if let Value::Object(content) = crate::content_control::ContentControl::content(presenter) {
        options.search_root = Some(content);
    }
    let mut focus_direction = direction;
    if is_page_navigation {
        let size = UIElement::render_size(presenter);
        let global = transform_bounds(
            &UIElement::transform_to_visual(presenter, None),
            Rect { x: 0.0, y: 0.0, width: f64::from(size.width), height: f64::from(size.height) },
        );
        let look_ahead = 2.0;
        let mut hint = global;
        match direction {
            FocusNavigationDirection::Down => hint.y += global.height * look_ahead,
            FocusNavigationDirection::Up => hint.y -= global.height * look_ahead,
            FocusNavigationDirection::Left => hint.x -= global.width * look_ahead,
            _ => hint.x += global.width * look_ahead,
        }
        options = options.with_hint_rect(hint).with_exclusion_rect(hint);
        focus_direction = match direction {
            FocusNavigationDirection::Down => FocusNavigationDirection::Up,
            FocusNavigationDirection::Up => FocusNavigationDirection::Down,
            FocusNavigationDirection::Left => FocusNavigationDirection::Right,
            _ => FocusNavigationDirection::Left,
        };
    }
    FocusManager::find_next_element(focus_direction, Some(&options))
}

/// `HandleKeyDownForXYNavigation` (ScrollViewer.focus.cs:10-124): `(should_scroll, should_move_focus)`.
pub(crate) fn handle_key_down_for_xy_navigation(
    scroll_viewer: &Strong<DependencyObject>,
    original_key: u32,
) -> (bool, bool) {
    let Some(presenter) = presenter(scroll_viewer) else {
        return (false, false);
    };
    let Some(xaml_root) = UIElement::xaml_root(scroll_viewer) else {
        return (false, false);
    };
    let is_page_navigation = is_gamepad_page_navigation(original_key);
    let next = navigation_direction(original_key).and_then(|direction| {
        next_focus_candidate(&presenter, direction, is_page_navigation).map(|next| (direction, next))
    });
    let Some((direction, next)) = next else {
        // No focus candidate: scroll.
        return (true, false);
    };
    if FocusManager::get_focused_element(&xaml_root).is_some_and(|focused| focused.ptr_eq(&next)) {
        return (true, false);
    }
    if !is_framework_element(&next) {
        return (true, false);
    }
    let size = UIElement::render_size(&next);
    let bounds = transform_bounds(
        &UIElement::transform_to_visual(&next, Some(&presenter)),
        Rect { x: 0.0, y: 0.0, width: f64::from(size.width), height: f64::from(size.height) },
    );
    let presenter_size = UIElement::render_size(&presenter);
    let viewport = Rect { x: 0.0, y: 0.0, width: f64::from(presenter_size.width), height: f64::from(presenter_size.height) };
    // Extend the viewport in the direction of the move.
    let mut extended = viewport;
    match direction {
        FocusNavigationDirection::Down => extended.height += viewport.height,
        FocusNavigationDirection::Up => {
            extended.y -= viewport.height;
            extended.height += viewport.height;
        }
        FocusNavigationDirection::Left => {
            extended.x -= viewport.width;
            extended.width += viewport.width;
        }
        _ => extended.width += viewport.width,
    }
    let intersects = bounds.x < extended.x + extended.width
        && extended.x < bounds.x + bounds.width
        && bounds.y < extended.y + extended.height
        && extended.y < bounds.y + bounds.height;
    let fully_inside = bounds.x >= extended.x
        && bounds.y >= extended.y
        && bounds.x + bounds.width <= extended.x + extended.width
        && bounds.y + bounds.height <= extended.y + extended.height;
    if intersects {
        if is_page_navigation { (true, fully_inside) } else { (false, true) }
    } else {
        // Outside the extended viewport: scroll but do not focus.
        (true, false)
    }
}

/// `InputManager.NotifyFocusChanged` (Uno `InputManager.cs:82-97`) with `FocusManager.UpdateFocus`'s
/// `shouldBringIntoView` condition: the focused element requests BringIntoView (animated when
/// requested). A ScrollViewer with `BringIntoViewOnFocusChange` false skips a `from_focus` request
/// in its handler.
pub(crate) fn bring_focused_element_into_view(
    element: &Strong<DependencyObject>,
    animate_if_bring_into_view: bool,
) {
    if !crate::ui_element::is_ui_element(element) {
        return;
    }
    UIElement::start_bring_into_view_from_focus(element, animate_if_bring_into_view);
}

/// The bounds of `rect` under `matrix`; used by `ScrollViewer`'s BringIntoView handler too.
pub(crate) fn transform_bounds(matrix: &Matrix, rect: Rect) -> Rect {
    let corners = [(rect.x, rect.y), (rect.x + rect.width, rect.y), (rect.x, rect.y + rect.height), (rect.x + rect.width, rect.y + rect.height)]
        .map(|(x, y)| (matrix.m11 * x + matrix.m21 * y + matrix.offset_x, matrix.m12 * x + matrix.m22 * y + matrix.offset_y));
    let (min_x, max_x) = corners.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| (lo.min(c.0), hi.max(c.0)));
    let (min_y, max_y) = corners.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| (lo.min(c.1), hi.max(c.1)));
    Rect { x: min_x, y: min_y, width: max_x - min_x, height: max_y - min_y }
}
