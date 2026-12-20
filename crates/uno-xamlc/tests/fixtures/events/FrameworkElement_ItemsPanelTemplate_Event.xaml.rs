use crate::generated::framework_element_items_panel_template_event::FrameworkElementItemsPanelTemplateEvent;

thread_local! {
    pub static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl FrameworkElementItemsPanelTemplateEvent {
    pub(crate) fn stack_panel_loaded(&self) {
        COUNT.set(COUNT.get() + 1);
    }
}
