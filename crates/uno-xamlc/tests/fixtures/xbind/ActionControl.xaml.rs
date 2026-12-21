use crate::ActionControl;
use uno_element::RoutedEventArgs;
use uno_props::{DependencyObject, Value};

#[derive(Default)]
pub struct ActionControlCode {
    pub title: String,
    pub model: CommandModel,
    pub is_loaded: bool,
}

#[derive(Default)]
pub struct CommandModel {
    pub name: String,
}

impl ActionControl {
    pub fn format(&self, title: String, suffix: &str, number: f64) -> String {
        format!("{title}{suffix}{number}")
    }

    pub fn on_click(&self) {
        self.set_title("clicked".into());
    }
}

impl CommandModel {
    pub fn save(&self, sender: &DependencyObject, args: &mut RoutedEventArgs) {
        let _ = sender.set_value(
            uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_CONTENTCONTROL_CONTENT),
            Value::Str(self.name.clone().into()),
        );
        args.set_handled(true);
    }
}
