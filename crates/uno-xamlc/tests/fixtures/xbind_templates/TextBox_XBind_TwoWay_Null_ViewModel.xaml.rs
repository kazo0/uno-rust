//! Port of: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/TextBox_XBind_TwoWay_Null_ViewModel.xaml.cs
use uno_base::Strong;
use uno_props::DependencyObject;

pub struct TextBoxXBindTwoWayNullViewModelCode {
    pub view_model: Option<Strong<DependencyObject>>,
}

impl Default for TextBoxXBindTwoWayNullViewModelCode {
    fn default() -> Self {
        let data = "Uno.UI.RuntimeTests.Tests.Windows_UI_Xaml_Controls.TextBox_XBind_TwoWay_Null_ViewModel_Data";
        Self {
            view_model: Some(uno_element::activate(data).unwrap()),
        }
    }
}
