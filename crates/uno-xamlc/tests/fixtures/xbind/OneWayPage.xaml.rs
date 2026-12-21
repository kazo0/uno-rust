#[derive(Default)]
pub struct OneWayPageCode {
    pub title: String,
    pub count: i32,
    pub current: Option<Strong<DependencyObject>>,
}

use uno_base::Strong;
use uno_props::DependencyObject;
use crate::OneWayPage;

impl OneWayPage {
    pub fn decorate(&self, title: String) -> String {
        format!("[{title}]")
    }
    pub fn save(&self, value: String) {
        self.set_title(value.to_uppercase());
    }
}
