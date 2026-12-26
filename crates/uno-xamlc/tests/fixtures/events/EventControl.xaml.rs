use crate::generated::event_control::EventControl;
use uno_element::{SizeChangedEventArgs, TextBlock};
use uno_props::{DependencyObject, Value};

impl EventControl {
    pub(crate) fn on_size_changed(&self, _: &DependencyObject, args: &mut SizeChangedEventArgs) {
        args.new_size.width += 1.0;
    }

    pub(crate) fn on_action(&self) {
        let _ = TextBlock::set_text(&self.status, Value::Str("Clicked".into()));
    }

    pub fn set_note(&self, note: &str) {
        let _ = TextBlock::set_text(&self.status, Value::Str(note.into()));
    }
}
