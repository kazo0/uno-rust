use crate::{LOG, LoadingChild};

impl LoadingChild {
    pub fn on_loading(&self) {
        LOG.with_borrow_mut(|log| log.push("child x:Bind handler"));
    }

    pub fn evaluate(&self) -> String {
        LOG.with_borrow_mut(|log| log.push("child bindings"));
        "child".into()
    }
}
