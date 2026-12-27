//! Event-argument payload for `Microsoft.UI.Xaml.Controls.ComboBox` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/ComboBoxTextSubmittedEventArgs.g.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ComboBox/ComboBoxTextSubmittedEventArgs.cs
//!
//! It rides in the `RoutedEventArgs` payload slot of the control's `TextSubmitted` event, like
//! the payloads in `auto_suggest_box_event_args.rs`.

/// `Microsoft.UI.Xaml.Controls.ComboBoxTextSubmittedEventArgs` payload.
#[derive(Clone, Debug)]
pub struct ComboBoxTextSubmittedEventArgs {
    pub(super) text: String,
    pub(super) handled: bool,
}

impl ComboBoxTextSubmittedEventArgs {
    /// `ComboBoxTextSubmittedEventArgs.Text`: the text as the user typed it.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// `ComboBoxTextSubmittedEventArgs.Handled`.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `ComboBoxTextSubmittedEventArgs.Handled`: the text does not become the selected value.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }
}
