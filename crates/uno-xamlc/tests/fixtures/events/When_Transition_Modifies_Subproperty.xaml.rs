use crate::generated::when_transition_modifies_subproperty::WhenTransitionModifiesSubProperty;
use uno_element::VisualStateManager;

impl WhenTransitionModifiesSubProperty {
    pub(crate) fn red_button_click(&self) {
        VisualStateManager::go_to_state(&self.control, "Red", true);
    }

    pub(crate) fn green_button_click(&self) {
        VisualStateManager::go_to_state(&self.control, "Green", true);
    }
}
