use crate::generated::moved_item::MovedItem;
use uno_base::{Strong, Weak};
use uno_element::{Panel, StackPanel, UIElementCollection};
use uno_props::{DependencyObject, RoutedEventArgs, Value};

thread_local! {
    pub static OTHER_PARENT: Strong<DependencyObject> = StackPanel::create();
}

impl MovedItem {
    /// Runs while the page is built, before the sender has its place in it.
    pub(crate) fn on_checked(&self, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        let children = OTHER_PARENT.with(|parent| Panel::children(parent).unwrap());
        UIElementCollection::append(&children, Value::Object(Weak::from_ref(sender).upgrade().unwrap())).unwrap();
    }
}
