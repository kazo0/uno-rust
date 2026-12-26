use crate::{generated::event_order::EventOrder, log_checked};
use uno_element::RoutedEventArgs;
use uno_props::DependencyObject;

impl EventOrder {
    pub fn on_template(&self, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        log_checked("OnTemplate", sender);
    }

    pub fn on_entry(&self, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        log_checked("OnEntry", sender);
    }

    pub fn on_property_first(&self, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        log_checked("OnPropertyFirst", sender);
    }

    pub fn on_event_first(&self, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        log_checked("OnEventFirst", sender);
    }

    pub fn on_lazy(&self, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        log_checked("OnLazy", sender);
    }
}
