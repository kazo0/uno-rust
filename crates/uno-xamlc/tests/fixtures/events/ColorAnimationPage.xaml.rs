use crate::generated::color_animation_page::ColorAnimationPage;
use uno_element::{ContentControl, Page, RoutedEventArgs, VisualStateManager};
use uno_props::{DependencyObject, Value};

impl ColorAnimationPage {
    /// Goes to the state that the button is named after.
    pub(crate) fn set_page_state(&self, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        let mut parents = std::iter::successors(sender.parent(), |element| element.parent());
        if let Some(page) = parents.find(|element| Page::component(element).is_some())
            && let Value::Str(state) = ContentControl::content(sender)
        {
            VisualStateManager::go_to_state(&page, &state, true);
        }
    }
}
