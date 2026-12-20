use crate::generated::framework_element_control_template_event::FrameworkElementControlTemplateEvent;

thread_local! {
    pub static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl FrameworkElementControlTemplateEvent {
    pub(crate) fn check_box_checked(&self) {
        COUNT.set(COUNT.get() + 1);
    }
}
