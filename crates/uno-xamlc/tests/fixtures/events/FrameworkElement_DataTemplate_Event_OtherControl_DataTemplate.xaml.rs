use crate::generated::framework_element_data_template_event_other_control_data_template::FrameworkElementDataTemplateEventOtherControlDataTemplate;
use uno_element::TextBlock;
use uno_props::Value;

impl FrameworkElementDataTemplateEventOtherControlDataTemplate {
    pub(crate) fn on_loaded(&self) {
        let _ = TextBlock::set_text(&self.test_text_block, Value::Str("Fired!".into()));
    }
}
