use crate::generated::late_steps::LateSteps;
use std::cell::Cell;
use uno_base::Strong;
use uno_props::DependencyObject;

pub type Early = fn(&LateSteps, &Strong<DependencyObject>);

thread_local! {
    /// Runs while the page is built, before any of its named elements has its members.
    pub static EARLY: Cell<Early> = const { Cell::new(|_, _| ()) };
    /// Runs once while the DataTemplate is built, before the elements after the CheckBox.
    pub static IN_TEMPLATE: Cell<fn(&LateSteps)> = const { Cell::new(|_| ()) };
}

impl LateSteps {
    pub(crate) fn on_checked(&self) {
        EARLY.get()(self, &self.whole.upgrade().unwrap());
    }

    pub(crate) fn on_template_checked(&self) {
        IN_TEMPLATE.replace(|_| ())(self);
    }
}
