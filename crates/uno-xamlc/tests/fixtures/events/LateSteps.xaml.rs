use crate::generated::late_steps::LateSteps;
use std::cell::Cell;

type Hook = Cell<fn(&LateSteps)>;

thread_local! {
    /// Runs while the page is built, before any of its named elements has its members.
    pub static EARLY: Hook = const { Cell::new(|_| ()) };
    /// Runs once while the DataTemplate is built, before the elements after the CheckBox.
    pub static IN_TEMPLATE: Hook = const { Cell::new(|_| ()) };
}

impl LateSteps {
    pub(crate) fn on_checked(&self) {
        EARLY.get()(self);
    }

    pub(crate) fn on_template_checked(&self) {
        IN_TEMPLATE.replace(|_| ())(self);
    }
}
