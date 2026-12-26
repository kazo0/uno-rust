//! Port of: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/When_TwoWay_Text_Binding.xaml.cs
#[derive(Default)]
pub struct Vm {
    pub vm_property: String,
}

#[derive(Default)]
pub struct WhenTwoWayTextBindingCode {
    pub vm_for_x_bind: Vm,
}
