//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/ModifiedValue.h
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/ModifiedValue.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyPropertyValuePrecedences.cs
//!
//! The base-value source of a property and the animation modifier (`CModifiedValue`) that sits
//! on top of it (OBJM-02, D-07: Animation > Local > Style > BuiltInStyle > Inherited > Default;
//! Uno's coerced-value level has no WinUI counterpart and is dropped).
//!
//! WinUI's `CModifiedValue` caches the base value next to the animated value because the core
//! reads style values from the `Style` object. Here the store entry keeps every base level
//! itself, so the base is resolved from the entry and the modifier holds only the animated
//! value and its flags.

use crate::value::Value;

/// Where a property's base value comes from (`BaseValueSource`), weakest first. The animation
/// modifier is reported separately (`DependencyObject::is_animated`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BaseSource {
    /// The property's default value.
    Default,
    /// A value inherited from an ancestor (plan 02-15).
    Inherited,
    /// A setter of the control's built-in (default) style.
    BuiltInStyle,
    /// A setter of the element's explicit style.
    Style,
    /// A local value (including a template-bound one).
    Local,
}

/// The animation modifier of one property (`CModifiedValue` with `fvsIsAnimated`).
pub(crate) struct ModifiedValue {
    /// The animated value.
    pub(crate) animated: Value,
    /// `fvsLocalValueNewerThanAnimatedValue`: a local value was set after the animated value,
    /// so the local value is effective until the animation writes again
    /// (`CModifiedValue::GetEffectiveValue`, ModifiedValue.cpp:255-282).
    pub(crate) local_newer: bool,
    /// `m_stopTemplateBinding`: an explicit local value was set during the animation, so the
    /// template binding is removed once the animation ends (framework.cpp:430-460).
    pub(crate) stop_template_binding: bool,
}
