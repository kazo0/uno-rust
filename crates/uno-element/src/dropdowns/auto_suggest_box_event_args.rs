//! Event-argument payloads for `Microsoft.UI.Xaml.Controls.AutoSuggestBox` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/AutoSuggestBoxTextChangedEventArgs.g.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/AutoSuggestBoxQuerySubmittedEventArgs.g.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/AutoSuggestBoxSuggestionChosenEventArgs.g.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AutoSuggestBox/AutoSuggestBoxTextChangedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AutoSuggestBox/AutoSuggestBoxQuerySubmittedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AutoSuggestBox/AutoSuggestBoxSuggestionChosenEventArgs.cs
//!
//! These ride in the `RoutedEventArgs` payload slot of the control's `TextChanged`,
//! `QuerySubmitted` and `SuggestionChosen` events, the same plain-struct pattern as the other
//! event-argument payloads in `uno-element`.

use uno_base::Weak;
use uno_props::{DependencyObject, Value};

/// `Microsoft.UI.Xaml.Controls.AutoSuggestBoxTextChangedEventArgs` payload: the reason and the
/// text at the time of the change (`CheckCurrent`).
#[derive(Clone)]
pub struct AutoSuggestBoxTextChangedEventArgs {
    pub(super) reason: i64,
    pub(super) original_text: String,
    pub(super) owner: Option<Weak<DependencyObject>>,
}

impl AutoSuggestBoxTextChangedEventArgs {
    /// `AutoSuggestBoxTextChangedEventArgs.Reason`.
    pub fn reason(&self) -> i64 {
        self.reason
    }

    /// `AutoSuggestBoxTextChangedEventArgs.CheckCurrent`: whether `Text` is still the text this
    /// event reported.
    pub fn check_current(&self) -> bool {
        self.owner
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|owner| super::auto_suggest_box::text(&owner) == self.original_text)
    }
}

/// `Microsoft.UI.Xaml.Controls.AutoSuggestBoxQuerySubmittedEventArgs` payload.
#[derive(Clone)]
pub struct AutoSuggestBoxQuerySubmittedEventArgs {
    pub(super) chosen_suggestion: Value,
    pub(super) query_text: String,
}

impl AutoSuggestBoxQuerySubmittedEventArgs {
    /// `AutoSuggestBoxQuerySubmittedEventArgs.ChosenSuggestion` (`Null` when text was submitted).
    pub fn chosen_suggestion(&self) -> Value {
        self.chosen_suggestion.clone()
    }

    /// `AutoSuggestBoxQuerySubmittedEventArgs.QueryText`.
    pub fn query_text(&self) -> &str {
        &self.query_text
    }
}

/// `Microsoft.UI.Xaml.Controls.AutoSuggestBoxSuggestionChosenEventArgs` payload.
#[derive(Clone)]
pub struct AutoSuggestBoxSuggestionChosenEventArgs {
    pub(super) selected_item: Value,
}

impl AutoSuggestBoxSuggestionChosenEventArgs {
    /// `AutoSuggestBoxSuggestionChosenEventArgs.SelectedItem`.
    pub fn selected_item(&self) -> Value {
        self.selected_item.clone()
    }
}

