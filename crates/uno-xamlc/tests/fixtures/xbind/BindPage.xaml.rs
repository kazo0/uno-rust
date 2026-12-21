pub struct BindPageCode {
    pub title: String,
}

impl Default for BindPageCode {
    fn default() -> Self {
        Self {
            title: "Welcome".into(),
        }
    }
}
