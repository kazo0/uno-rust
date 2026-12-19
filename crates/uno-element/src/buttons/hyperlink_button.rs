//! `Microsoft.UI.Xaml.Controls.HyperlinkButton`: a button that navigates to `NavigateUri` when
//! clicked and underlines its plain-text content (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/HyperLinkButton_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Button/HyperlinkButton.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.HyperlinkButton
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/HyperlinkButtonTests/Given_HyperlinkButton.cs
//!
//! Ported: `OnPropertyChanged2` (a `Content`/`ContentTemplate` change invalidates measure so the
//! underline is re-evaluated, :37-55), `ChangeVisualState` (CommonStates then the focus group,
//! :57-111), `OnCreateAutomationPeer` (:114-133, `hyperlink_button_automation_peer.rs`),
//! `MeasureOverride` (:135-146), `OnClick` (the `InvokePatternOnInvoked` event, `ButtonBase::
//! OnClick`, then `Launcher::TryInvokeLauncher(NavigateUri)` through the host's
//! `launcher_launch_uri` service, :149-177) and `UpdateContentPresenterTextUnderline` (:179-218:
//! when the `ContentPresenter` part shows its generated default `TextBlock`, that TextBlock gets
//! `TextDecorations.Underline` when the `HyperlinkUnderlineVisible` theme resource is true or
//! missing (`CHyperlink::UnderlineVisibleResourceDirective`, Hyperlink.cpp:150-165), else `None`).
//! The directive is re-read on each measure rather than cached once per process, so a resource
//! change applies to later measures (the Uno test relies on it).
//!
//! `NavigateUri` is a `Windows.Foundation.Uri`, which is not a `DependencyObject` here; the
//! control keeps it as class data ([`HyperlinkButton::set_navigate_uri`]), as `BitmapImage` keeps
//! `UriSource`. Not ported: the hand cursor (`SetCursor(MouseCursorHand)`, :28-35; there is no
//! per-element default-cursor seam yet) and the high-contrast back-plate foreground override
//! (`SetHyperlinkForegroundOverrideForBackPlate`, :220-274; back plates are not rendered).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BUTTONBASE_ISPOINTEROVER, PROP_BUTTONBASE_ISPRESSED, PROP_CONTENTCONTROL_CONTENT,
    PROP_CONTENTCONTROL_CONTENTTEMPLATE, PROP_TEXTBLOCK_TEXTDECORATIONS, TYPE_HYPERLINKBUTTON, TYPE_TEXTBLOCK,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Theme, Value};
use uno_styling::ResourceKey;
use uno_types::{SizeF, Uri};

use super::hyperlink_button_automation_peer;
use crate::button::{
    BUTTON_BASE_VTABLE, ButtonBase, ButtonBaseOverrides, button_base_drain_class_data, button_base_property_changed,
    create_with_handlers, go_to_focus_state, init_button_data, is_enabled, raise_invoke_pattern_on_invoked,
    with_sub_data,
};
use crate::content_control::{CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set};
use crate::content_presenter::ContentPresenter;
use crate::control::Control;
use crate::framework_element::FrameworkElement;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// `c_ContentPresenterName`.
const CONTENT_PRESENTER_PART: &str = "ContentPresenter";

/// `TextDecorations` values (`ENUM_TEXTDECORATIONS_*` are member ids, not values).
const TEXT_DECORATIONS_NONE: i64 = 0;
const TEXT_DECORATIONS_UNDERLINE: i64 = 1;

/// `ElementTheme.Dark`.
const ELEMENT_THEME_DARK: i64 = 2;

static HYPERLINK_BUTTON_OVERRIDES: ButtonBaseOverrides = ButtonBaseOverrides {
    on_click: Some(hyperlink_button_on_click),
    change_visual_state: Some(change_visual_state),
    ..ButtonBaseOverrides::NONE
};

pub(crate) static HYPERLINK_BUTTON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_HYPERLINKBUTTON),
    base: Some(&BUTTON_BASE_VTABLE),
    create: Some(create_hyperlink_button),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(hyperlink_button_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(button_base_drain_class_data),
    measure_override: Some(hyperlink_button_measure),
    overrides: Some(&HYPERLINK_BUTTON_OVERRIDES),
    on_create_automation_peer: Some(hyperlink_button_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// The HyperlinkButton state beyond ButtonBase's: `NavigateUri`.
#[derive(Default)]
struct HyperlinkButtonData {
    navigate_uri: Option<Uri>,
}

fn create_hyperlink_button(type_index: TypeIndex) -> Strong<DependencyObject> {
    let button = create_with_handlers(type_index, &HYPERLINK_BUTTON_VTABLE);
    init_button_data(&button, true, Some(Box::new(HyperlinkButtonData::default())));
    button
}

/// `OnPropertyChanged2` (HyperLinkButton_Partial.cpp:37-55).
fn hyperlink_button_property_changed(object: &DependencyObject, change: &PropertyChange) {
    button_base_property_changed(object, change);
    if matches!(change.property.0, PROP_CONTENTCONTROL_CONTENT | PROP_CONTENTCONTROL_CONTENTTEMPLATE) {
        UIElement::invalidate_measure(object);
    }
}

/// `ChangeVisualState` (HyperLinkButton_Partial.cpp:57-111).
fn change_visual_state(button: &Strong<DependencyObject>, use_transitions: bool) {
    let flag = |property| matches!(button.get_value(PropertyIndex(property)), Value::Bool(true));
    let state = if !is_enabled(button) {
        "Disabled"
    } else if flag(PROP_BUTTONBASE_ISPRESSED) {
        "Pressed"
    } else if flag(PROP_BUTTONBASE_ISPOINTEROVER) {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(button, state, use_transitions);
    go_to_focus_state(button, use_transitions);
}

/// `MeasureOverride` (HyperLinkButton_Partial.cpp:135-146): the ContentControl measure, then the
/// underline (which also runs on theme changes, as each re-measures).
fn hyperlink_button_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let desired = CONTENT_CONTROL_VTABLE.find_measure_override().map_or_else(SizeF::default, |base| base(element, available));
    if let Some(button) = Weak::from_ref(element).upgrade() {
        update_content_presenter_text_underline(&button);
    }
    desired
}

/// `CHyperlink::UnderlineVisibleResourceDirective` (Hyperlink.cpp:150-165): the
/// `HyperlinkUnderlineVisible` theme resource, true when missing.
fn underline_visible_resource_directive(element: &DependencyObject) -> bool {
    let theme = if FrameworkElement::actual_theme(element) == ELEMENT_THEME_DARK { Theme::Dark } else { Theme::Light };
    match uno_styling::resource_resolver::lookup(element, &ResourceKey::string("HyperlinkUnderlineVisible"), theme, false) {
        Some(Value::Bool(visible)) => visible,
        _ => true,
    }
}

/// `UpdateContentPresenterTextUnderline` (HyperLinkButton_Partial.cpp:179-218). The high-contrast
/// term of the condition is false: high-contrast themes are not active in this port's hosts.
fn update_content_presenter_text_underline(button: &Strong<DependencyObject>) {
    let Some(presenter) = Control::get_template_child(button, CONTENT_PRESENTER_PART) else { return };
    if !ContentPresenter::has_generated_text_block(&presenter) {
        return;
    }
    let Some(text_block) = ContentPresenter::child(&presenter).filter(|child| child.type_index() == TypeIndex(TYPE_TEXTBLOCK)) else {
        return;
    };
    let decorations =
        if underline_visible_resource_directive(button) { TEXT_DECORATIONS_UNDERLINE } else { TEXT_DECORATIONS_NONE };
    if text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS)) != Value::Enum(decorations) {
        // TextDecorations is a plain enum property of TextBlock; the set cannot fail validation.
        let _ = text_block.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS), Value::Enum(decorations));
    }
}

/// `OnClick` (HyperLinkButton_Partial.cpp:149-177).
fn hyperlink_button_on_click(button: &Strong<DependencyObject>) {
    raise_invoke_pattern_on_invoked(button);
    ButtonBase::on_click_base(button);
    if let Some(uri) = HyperlinkButton::navigate_uri(button) {
        // `TryInvokeLauncher` ignores a launch failure; a host without the service launches nothing.
        let _ = uno_host::services::launch_uri(&uri.to_string());
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.HyperlinkButton`.
pub struct HyperlinkButton;

impl HyperlinkButton {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &HYPERLINK_BUTTON_VTABLE
    }

    /// Creates a HyperlinkButton (`new HyperlinkButton()`).
    pub fn create() -> Strong<DependencyObject> {
        create_hyperlink_button(TypeIndex(TYPE_HYPERLINKBUTTON))
    }

    /// `NavigateUri`.
    pub fn navigate_uri(button: &DependencyObject) -> Option<Uri> {
        with_sub_data::<HyperlinkButtonData, _>(button, |data| data.navigate_uri.clone()).flatten()
    }

    /// Sets `NavigateUri` (`None` clears it).
    pub fn set_navigate_uri(button: &DependencyObject, uri: Option<Uri>) {
        with_sub_data::<HyperlinkButtonData, _>(button, |data| data.navigate_uri = uri);
    }
}
