//! First opening of the Fluent NavigationView pane at phone sizes.

mod support;

use uno_element::navigation::{NavigationView, NavigationViewItem};
use uno_element::repeater::ItemsRepeater;
use uno_element::scrolling::ScrollBar;
use uno_element::{ContentControl, Control, ItemCollection, UIElement};
use uno_host_headless::HeadlessHost;
use uno_props::Value;

#[test]
fn the_first_opening_shows_all_items() {
    support::install_fluent();
    for (width, height) in [(360.0, 640.0), (390.0, 844.0), (360.0, 1500.0)] {
        for count in [3, 10] {
            for selected in [false, true] {
                for animations in [true, false] {
                    ScrollBar::set_animations_enabled(animations);
                    let mut host = HeadlessHost::new(width, height, 1.0).expect("host");
                    let nav = NavigationView::create();
                    let menu = NavigationView::menu_items(&nav).expect("menu");
                    for i in 0..count {
                        let item = NavigationViewItem::create();
                        ContentControl::set_content(&item, Value::Str(format!("Item {i}").into())).expect("label");
                        ItemCollection::append(&menu, Value::Object(item));
                    }
                    if selected {
                        let first = ItemCollection::get_at(&menu, 0).expect("first");
                        NavigationView::set_selected_item(&nav, first).expect("select");
                    }
                    host.set_content(nav.clone()).expect("content");
                    host.run_until_idle().expect("closed");
                    assert!(!NavigationView::is_pane_open(&nav));
                    NavigationView::set_is_pane_open(&nav, true).expect("open");
                    host.pump_frames(60).expect("opening animation");
                    host.run_until_idle().expect("opening settles");
                    let repeater = Control::get_template_child(&nav, "MenuItemsHost").expect("repeater");
                    let made = (0..count).filter_map(|i| ItemsRepeater::try_get_element(&repeater, i))
                        .filter(|item| {
                            let size = UIElement::render_size(item);
                            size.width > 0.0 && size.height > 0.0
                        }).count();
                    assert_eq!(made, count as usize, "{width}x{height}, selected={selected}, animations={animations}");
                }
            }
        }
    }
    ScrollBar::set_animations_enabled(true);
}

#[test]
fn a_viewport_handler_can_request_three_more_frames_and_stop() {
    use std::cell::Cell;
    use uno_element::{Border, FrameworkElement, RoutedEventArgs, TranslateTransform};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::PROP_UIELEMENT_RENDERTRANSFORM;
    use uno_props::DependencyObject;

    thread_local! { static CHANGES: Cell<u32> = const { Cell::new(0) }; }
    extern "C" fn moved(_: *mut std::ffi::c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        let n = CHANGES.get() + 1;
        CHANGES.set(n);
        if n <= 3 {
            let transform = TranslateTransform::create();
            TranslateTransform::set_x(&transform, f64::from(n)).unwrap();
            sender.set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(transform)).unwrap();
        }
    }

    let mut host = HeadlessHost::new(360.0, 640.0, 1.0).unwrap();
    let child = Border::create();
    UIElement::add_handler(&child, FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED, moved,
        std::ptr::null_mut(), None, false);
    host.set_content(child).unwrap();
    for tick in 0..4 {
        host.run_due(tick * 16_666_667).unwrap();
        assert_eq!(CHANGES.get(), tick as u32 + 1);
    }
    host.run_until_idle().expect("the handler stopped");
    assert_eq!(CHANGES.get(), 4);
}
