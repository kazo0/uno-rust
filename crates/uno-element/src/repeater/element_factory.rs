//! `Microsoft.UI.Xaml.Controls.ElementFactory` and the `IElementFactory` call surface the
//! repeater uses (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ElementFactory.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ElementFactory.cs

/// The errors WinUI's element factories and pools throw (`hresult_error`); the core has no
/// exception channel, so the factory calls return them (T-07-42).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElementFactoryError {
    /// `RecyclePool`: "owner must to be a Panel or null." (RecyclePool.cpp:131).
    OwnerNotPanel,
    /// `RecyclePool`: "ItemsRepeater's child not found in its Children collection."
    ChildNotFound,
    /// `ItemTemplateWrapper`: "Null encountered as data template." (ItemTemplateWrapper.cpp:64).
    NullTemplate,
    /// `RecyclingElementFactory`: "Templates property cannot be null or empty."
    NoTemplates,
    /// `RecyclingElementFactory`: "Template key cannot be empty or null." / "Please provide a
    /// valid template identifier in the handler for the SelectTemplateKey event."
    EmptyTemplateKey,
    /// `RecyclingElementFactory`: "No templates of key {key} were found in the templates
    /// collection."
    UnknownTemplateKey(String),
    /// `RecyclingElementFactory` used with no `RecyclePool` (WinUI dereferences null).
    NoRecyclePool,
}
