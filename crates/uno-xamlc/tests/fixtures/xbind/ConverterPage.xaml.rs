pub struct ConverterPageCode {
    pub title: String,
    pub refused: String,
}

impl Default for ConverterPageCode {
    fn default() -> Self {
        Self {
            title: "text".into(),
            refused: "refuse".into(),
        }
    }
}
