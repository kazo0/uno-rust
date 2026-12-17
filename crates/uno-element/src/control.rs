//! `Microsoft.UI.Xaml.Controls.Control`: the base of templated controls (TREE-01, RES-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Control_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Control/Control.cs
//! Implements: Microsoft.UI.Xaml.Controls.Control
//!
//! Phase 2 lands the object-model slice: the class vtable chained to FrameworkElement. The
//! API model marks `Control` abstract (XamlOM reads WinUI's protected constructor), so
//! `activate` refuses the static type; derived controls such as `ContentControl` and
//! `UserControl` chain to this vtable. Template application and measure/arrange are Phase 4
//! and Phase 3.
//!
//! Plan 04-08 extends the live-tree enter hook (`CControl::EnterImpl`): after the
//! FrameworkElement step (implicit style), a live control that supports built-in styles
//! (`!UserControl`) resolves its `DefaultStyleKey` through the generic-dictionary registry and
//! applies the style at `BaseSource::BuiltInStyle`, once per object (`m_fIsBuiltInStyleApplied`).
//! The StateTriggers initialisation (`CVisualStateManager2::InitializeStateTriggers`) sits at
//! the end of the same hook; plan 04-11 adds the trigger engine there.

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{TYPE_CONTROL, TYPE_USERCONTROL};
use uno_props::{BaseSource, ClassVTable, DependencyObject, Theme, Value};

use crate::framework_element::{FRAMEWORK_ELEMENT_VTABLE, framework_element_enter_tree};
use crate::live_tree::is_live;

pub(crate) static CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTROL),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_control),
    on_enter_tree: Some(control_enter_tree),
    ..ClassVTable::EMPTY
};

fn create_control(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &CONTROL_VTABLE)
}

/// `CControl::EnterImpl`: the FrameworkElement enter step first, then `ApplyBuiltInStyle` when
/// the control is live, supports built-in styles and has not had one applied yet.
fn control_enter_tree(element: &Strong<DependencyObject>) {
    framework_element_enter_tree(element);
    if !is_live(element) {
        return;
    }
    // `CControl::SupportsBuiltInStyles`: UserControl does not get a built-in style.
    if is_assignable_from(TypeIndex(TYPE_USERCONTROL), element.type_index()) {
        return;
    }
    if uno_styling::Style::built_in_applied(element) {
        return;
    }
    // `CControl::ApplyBuiltInStyle` sets the flag even when no style is found.
    uno_styling::Style::mark_built_in_applied(element);

    // Apply under the element's effective theme (WinUI's theme guard around ApplyBuiltInStyle).
    let theme = match uno_props::theming::effective_theme(element) {
        Theme::None => uno_styling::framework_theming::effective_base_theme(),
        theme => theme,
    };
    let high_contrast = uno_styling::framework_theming::high_contrast();
    let key = uno_styling::default_style_key(element);
    if let Some(Value::Object(style)) =
        uno_styling::get_built_in_style_for_key(&key, theme, high_contrast)
        && uno_styling::Style::is_style(&style)
        && let Ok(application) = uno_styling::Style::apply_with_source(
            &style,
            element,
            BaseSource::BuiltInStyle,
        )
    {
        for (property, binding) in application.bindings {
            let _ = uno_binding::set_binding(element, property, &binding);
        }
    }

    // `CVisualStateManager2::InitializeStateTriggers(this, true /*forceUpdate*/)` runs here in
    // WinUI; the trigger engine lands in plan 04-11, which extends this hook.
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Control`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Control;

impl Control {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CONTROL_VTABLE
    }
}
