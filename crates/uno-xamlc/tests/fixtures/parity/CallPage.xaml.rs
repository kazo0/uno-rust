use crate::generated::call_page::CallPage;

pub struct CallPageCode {
    pub title: String,
}

impl Default for CallPageCode {
    fn default() -> Self {
        Self {
            title: "Title".into(),
        }
    }
}

impl CallPage {
    pub fn join(&self, first: String, second: &str) -> String {
        format!("{first}{second}")
    }
}
