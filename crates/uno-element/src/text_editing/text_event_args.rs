//! Event-argument payloads of `PasswordBox.PasswordChanging` and of the three
//! `TextBox.TextComposition*` events (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/TextCompositionEventArgs.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBoxCore/TextBoxCore.IME.cs
//!
//! They ride in the `RoutedEventArgs` payload slot, like the payloads in `text_box.rs`.

/// `Microsoft.UI.Xaml.Controls.PasswordBoxPasswordChangingEventArgs` payload. It never carries
/// the password (T-11-21).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PasswordBoxPasswordChangingEventArgs {
    pub(super) is_content_changing: bool,
}

impl PasswordBoxPasswordChangingEventArgs {
    /// `IsContentChanging`.
    pub fn is_content_changing(&self) -> bool {
        self.is_content_changing
    }
}

/// `Microsoft.UI.Xaml.Controls.TextCompositionStartedEventArgs` payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextCompositionStartedEventArgs {
    pub(super) start_index: i32,
    pub(super) length: i32,
}

impl TextCompositionStartedEventArgs {
    /// `StartIndex`: where the composition begins in `Text`, in UTF-16 code units.
    pub fn start_index(&self) -> i32 {
        self.start_index
    }

    /// `Length`: the selected UTF-16 code units that the composition replaces.
    pub fn length(&self) -> i32 {
        self.length
    }
}

/// `Microsoft.UI.Xaml.Controls.TextCompositionChangedEventArgs` payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextCompositionChangedEventArgs {
    pub(super) start_index: i32,
    pub(super) length: i32,
}

impl TextCompositionChangedEventArgs {
    /// `StartIndex`: where the composition begins in `Text`, in UTF-16 code units.
    pub fn start_index(&self) -> i32 {
        self.start_index
    }

    /// `Length`: the composed text in UTF-16 code units.
    pub fn length(&self) -> i32 {
        self.length
    }
}

/// `Microsoft.UI.Xaml.Controls.TextCompositionEndedEventArgs` payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextCompositionEndedEventArgs {
    pub(super) start_index: i32,
    pub(super) length: i32,
}

impl TextCompositionEndedEventArgs {
    /// `StartIndex`: where the composition began in `Text`, in UTF-16 code units.
    pub fn start_index(&self) -> i32 {
        self.start_index
    }

    /// `Length`: the committed UTF-16 code units, or 0 when nothing was committed.
    pub fn length(&self) -> i32 {
        self.length
    }
}
