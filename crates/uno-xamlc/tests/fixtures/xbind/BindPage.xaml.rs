use crate::generated::bind_page::BindPage;

pub struct Model {
    pub name: String,
}

pub struct BindPageCode {
    pub title: String,
    pub model: Model,
    pub count: i32,
}

impl Default for BindPageCode {
    fn default() -> Self {
        Self {
            title: "Welcome".into(),
            model: Model {
                name: "Nested title".into(),
            },
            count: 3,
        }
    }
}

impl BindPage {
    pub fn get_items(&self) -> Vec<Model> {
        (0..self.get_count())
            .map(|n| Model {
                name: format!("Item {n}"),
            })
            .collect()
    }

    pub fn format(&self, title: String, suffix: &str, number: f64) -> String {
        format!("{title}{suffix}{number}")
    }
}
