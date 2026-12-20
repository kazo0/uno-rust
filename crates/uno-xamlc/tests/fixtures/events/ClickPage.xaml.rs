use crate::generated::click_page::ClickPage;
use uno_element::{RoutedEventArgs, TextBlock};
use uno_props::{DependencyObject, Value};

impl ClickPage {
    pub(crate) fn on_click(&self, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        let Value::Str(count) = TextBlock::text(&self.counter) else {
            return;
        };
        let count = if std::ptr::eq(sender, &*self.button) {
            (count.parse::<u32>().unwrap_or_default() + 1).to_string()
        } else {
            "wrong sender".into()
        };
        let _ = TextBlock::set_text(&self.counter, Value::Str(count.into()));
    }
}
