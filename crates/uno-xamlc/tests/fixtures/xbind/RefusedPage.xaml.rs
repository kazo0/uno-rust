use crate::RefusedPage;

#[derive(Default)]
pub struct RefusedPageCode {
    pub wait: i32,
    pub title: String,
}

impl RefusedPage {
    /// Ends the tracking while a binding is evaluated, before it reads its second argument.
    pub fn probe(&self, title: String) -> String {
        if title == "stop" {
            self.stop_tracking();
        }
        title
    }

    pub fn join(&self, first: String, second: String) -> String {
        format!("{first} {second}")
    }
}
