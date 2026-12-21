//! Port of: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/UserControl_WriteOnlyProperty_UserControl.xaml.cs
use crate::generated::user_control_write_only_property_user_control::UserControlWriteOnlyPropertyUserControl;
use uno_element::TextBlock;

impl UserControlWriteOnlyPropertyUserControl {
    pub fn set_text(&self, value: &str) {
        TextBlock::set_text(&self.text_display, uno_props::Value::Str(value.into())).unwrap();
    }
}
