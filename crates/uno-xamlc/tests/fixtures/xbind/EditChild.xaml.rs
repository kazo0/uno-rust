use crate::{EditChild, edit_page::save};

#[derive(Default)]
pub struct EditChildCode {
    pub name: String,
}

impl EditChild {
    pub fn show(&self, value: String) -> String {
        value
    }

    pub fn save_name(&self, value: String) {
        save("Child", &value);
        self.set_name(value);
    }
}
