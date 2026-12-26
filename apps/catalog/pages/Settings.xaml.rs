use super::generated::settings::SettingsPage;
use uno_props::{DependencyObject, RoutedEventArgs};

impl SettingsPage {
    pub(crate) fn on_choice_checked(&self, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        crate::settings::choice_checked(sender);
    }
}
