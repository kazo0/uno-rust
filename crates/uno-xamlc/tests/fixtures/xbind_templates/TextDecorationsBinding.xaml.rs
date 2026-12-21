//! Port of: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/TextDecorationsBinding.xaml.cs
use uno_base::Strong;
use uno_props::{DependencyObject, Value};

pub struct TextDecorationsBindingCode {
    pub p1: i32,
    pub p2: u32,
    pub p3: Value,
    pub p4: Option<Strong<DependencyObject>>,
    pub p5: String,
    pub p6: String,
}

impl Default for TextDecorationsBindingCode {
    fn default() -> Self {
        Self {
            p1: 2,
            p2: 1,
            p3: Value::Enum(2),
            p4: None,
            p5: "Strikethrough".into(),
            p6: "InvalidValue".into(),
        }
    }
}
