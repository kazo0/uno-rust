use crate::generated::framework_element_data_template_event::FrameworkElementDataTemplateEvent;

thread_local! {
    pub static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl FrameworkElementDataTemplateEvent {
    pub(crate) fn check_box_checked(&self) {
        COUNT.set(COUNT.get() + 1);
    }
}
