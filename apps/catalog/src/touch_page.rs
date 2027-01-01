//! The page "Touch", on which the owner tries phase 13 with a finger (D-05). It exists only with the
//! feature `touch-page` (D-06): its markup stands outside of `pages/`, which goes into every build.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_element::{
    ContentControl, EventIndex, FrameworkElement, ItemCollection, ItemsControl, MenuFlyout, MenuFlyoutItem,
    RoutedEventArgs, UIElement,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_MENUFLYOUTITEM_CLICK, PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_CONTEXTFLYOUT,
    TYPE_MENUFLYOUTITEM,
};
use uno_props::{DependencyObject, Value};

/// The page in the package, and its markup.
pub const PATH: &str = "catalog/pages/Touch.xaml";
pub const XAML: &str = include_str!("../touch/Touch.xaml");

/// What the page shown last has counted.
struct State {
    status: Weak<DependencyObject>,
    /// Counted too, so that the same item twice changes the text.
    ran: u32,
    clicks: u32,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Fills the list and the picture, and connects the handlers.
pub fn populate(page: &Strong<DependencyObject>) -> Result<(), String> {
    let named = |name: &str| FrameworkElement::find_name(page, name).ok_or_else(|| format!("Touch.xaml has no {name}"));
    let status = Strong::downgrade(&named("TouchStatus")?);
    STATE.set(Some(State { status, ran: 0, clicks: 0 }));

    let (list, numbers) = (named("TouchList")?, named("TouchNumbers")?);
    let rows = ItemsControl::items(&list);
    for row in 1..=1000 {
        ItemCollection::append(&rows, Value::Str(format!("Row {row}").into()));
    }
    let numbers = ItemsControl::items(&numbers);
    for number in 1..=24 {
        ItemCollection::append(&numbers, Value::Str(number.to_string().into()));
    }

    let connect = |element: &Strong<DependencyObject>, event, handler| {
        UIElement::add_handler(element, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    };
    connect(&named("TouchButton")?, EVENT_BUTTONBASE_CLICK, on_count);
    for name in ["TouchButtonA", "TouchButtonB", "TouchButtonC"] {
        connect(&named(name)?, EVENT_BUTTONBASE_CLICK, on_ran);
    }
    for name in ["TouchHoldPlain", "TouchHoldInside"] {
        let Value::Object(flyout) = named(name)?.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) else {
            return Err(format!("{name} has no ContextFlyout"));
        };
        let items = MenuFlyout::items(&flyout);
        for index in 0..ItemCollection::size(&items) {
            if let Ok(Value::Object(item)) = ItemCollection::get_at(&items, index) {
                connect(&item, EVENT_MENUFLYOUTITEM_CLICK, on_ran);
            }
        }
    }
    Ok(())
}

/// A menu item or a button in the picture: the text at the top names it.
extern "C" fn on_ran(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let label = if sender.type_index().0 == TYPE_MENUFLYOUTITEM {
        MenuFlyoutItem::text(sender)
    } else if let Value::Str(content) = ContentControl::content(sender) {
        content.to_string()
    } else {
        return;
    };
    let shown = STATE.with_borrow_mut(|state| {
        let state = state.as_mut()?;
        state.ran += 1;
        Some((state.status.upgrade()?, format!("{}: {label}", state.ran)))
    });
    if let Some((status, text)) = shown {
        let _ = status.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), Value::Str(text.into()));
    }
}

extern "C" fn on_count(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let clicks = STATE.with_borrow_mut(|state| {
        state.as_mut().map_or(0, |state| {
            state.clicks += 1;
            state.clicks
        })
    });
    let _ = ContentControl::set_content(sender, Value::Str(format!("Clicked {clicks} times").into()));
}
