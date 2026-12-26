use crate::LoadingPage;
use std::cell::RefCell;

thread_local! {
    /// What ran, in order.
    pub static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

#[derive(Default)]
pub struct LoadingPageCode {
    pub title: String,
    pub show_extra: bool,
    pub rename: bool,
}

impl LoadingPage {
    pub fn on_loading(&self) {
        LOG.with_borrow_mut(|log| log.push("page attribute"));
    }

    /// Changes a source that an earlier binding has read.
    pub fn evaluate(&self) -> String {
        LOG.with_borrow_mut(|log| log.push("page bindings"));
        if self.get_rename() {
            self.set_title("renamed".into());
        }
        self.get_title()
    }
}
