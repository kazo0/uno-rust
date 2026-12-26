use crate::EditPage;
use std::cell::RefCell;

type Hook = Option<Box<dyn FnOnce()>>;

thread_local! {
    /// Every write to a source, as the name of the target and its text.
    pub static SAVED: RefCell<Vec<(&'static str, String)>> = const { RefCell::new(Vec::new()) };
    /// Runs once inside the next setter.
    pub static ON_SAVE: RefCell<Hook> = const { RefCell::new(None) };
}

pub fn save(target: &'static str, value: &str) {
    SAVED.with_borrow_mut(|saved| saved.push((target, value.to_owned())));
    if let Some(hook) = ON_SAVE.take() {
        hook();
    }
}

#[derive(Default)]
pub struct EditPageCode {
    pub title: String,
    pub choice: String,
}

impl EditPage {
    pub fn show(&self, value: String) -> String {
        value
    }

    pub fn save_title(&self, value: String) {
        save("Editor", &value);
        self.set_title(value);
    }

    pub fn save_live(&self, value: String) {
        save("Live", &value);
        self.set_title(value);
    }

    pub fn save_choice(&self, value: String) {
        save("Combo", &value);
        self.set_choice(value);
    }
}
