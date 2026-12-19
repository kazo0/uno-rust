//! `Microsoft.UI.Xaml.Documents.Hyperlink`: an inline `Span` that lays out with the TextBlock's
//! text, takes focus, raises `Click` and navigates to `NavigateUri` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/HyperLink_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/TextBlock/Hyperlink.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/Hyperlink.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/Hyperlink.mux.cs
//! Implements: Microsoft.UI.Xaml.Documents.Hyperlink
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager_DetachedElements.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs
//!
//! **Layout.** A Hyperlink is a `Span`: its runs are flattened into the TextBlock's
//! `UnicodeText` like any span's, so it shapes, wraps, aligns and follows the paragraph
//! direction with the surrounding text. `UnderlineStyle` defaults to `Single`, which the inline
//! reads as `TextDecorations.Underline` (`CHyperlink::UnderlineVisibleResourceDirective`).
//!
//! **Hit-testing.** The owning TextBlock finds the hyperlink under a point through
//! `ParsedText.GetHyperlinkAt` (`parsed_text.rs`); a press and release on the same hyperlink
//! clicks it (`Hyperlink.SetPointerPressed` / `ReleasePointerPressed`).
//!
//! **Focus.** WinUI's `CHyperlink` is an `IFocusable` that is not a `UIElement`: it is
//! focusable while its owning TextBlock is live and visible and `IsTabStop` is set, it keeps
//! its own `FocusState`, `IsTabStop` and `TabIndex` properties, and the focus manager raises
//! `Hyperlink.GotFocus`/`LostFocus` before the routed `UIElement` events
//! (`CFocusManager::RaiseGotFocusEvent`, focusmgr.cpp:2374). The owning TextBlock reports its
//! hyperlinks as its tab-focus children (`CTextBlock::GetFocusableChildren`). Removing the
//! hyperlink from its `InlineCollection`, or its TextBlock from the tree, moves focus on
//! (uno#23750). Enter on a focused hyperlink clicks it (`CHyperlink::OnKeyUp`).
//!
//! **Click.** `OnClick` (HyperLink_Partial.cpp) raises `Click`, then launches `NavigateUri`
//! through the host launcher; a host without the service launches nothing.

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_HYPERLINK_CLICK, EVENT_UIELEMENT_KEYDOWN, PROP_HYPERLINK_FOCUSSTATE,
    PROP_HYPERLINK_ISTABSTOP, PROP_HYPERLINK_TABINDEX, PROP_HYPERLINK_UNDERLINESTYLE,
    PROP_TEXTELEMENT_TEXTDECORATIONS, TYPE_HYPERLINK,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, RoutedEventArgs, Value};
use uno_types::Uri;

use super::hyperlink_automation_peer;
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::keyboard::KeyRoutedEventArgs;
use crate::routed_event::EventIndex;
use crate::run::Run;
use crate::span::{SPAN_VTABLE, Span, create_span_object};

const VK_RETURN: u32 = 13;
/// `UnderlineStyle.Single`.
const UNDERLINE_STYLE_SINGLE: i64 = 1;
/// `TextDecorations.Underline`.
const TEXT_DECORATIONS_UNDERLINE: i64 = 1;

pub(crate) static HYPERLINK_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_HYPERLINK),
    base: Some(&SPAN_VTABLE),
    create: Some(create_hyperlink),
    default_value: Some(hyperlink_default_value),
    on_create_automation_peer: Some(hyperlink_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// The Hyperlink state beyond Span's: `NavigateUri` (a `Uri` is not a dependency object here,
/// as for `HyperlinkButton.NavigateUri`).
#[derive(Default)]
struct HyperlinkData {
    navigate_uri: Option<Uri>,
}

fn create_hyperlink(type_index: TypeIndex) -> Strong<DependencyObject> {
    let hyperlink = create_span_object(type_index, &HYPERLINK_VTABLE);
    hyperlink.set_class_data(HyperlinkData::default());
    add_handler_record(
        &hyperlink,
        EventIndex(EVENT_UIELEMENT_KEYDOWN),
        on_key_down,
        std::ptr::null_mut(),
        None,
        false,
    );
    hyperlink
}

/// The Hyperlink defaults (`Hyperlink.cs` metadata): `IsTabStop` true, `TabIndex` max,
/// `FocusState` Unfocused, `UnderlineStyle` Single, and the underline that style draws.
fn hyperlink_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_HYPERLINK_ISTABSTOP => Some(Value::Bool(true)),
        PROP_HYPERLINK_TABINDEX => Some(Value::I32(i32::MAX)),
        PROP_HYPERLINK_FOCUSSTATE => Some(Value::Enum(FocusState::Unfocused.as_enum_value())),
        PROP_HYPERLINK_UNDERLINESTYLE => Some(Value::Enum(UNDERLINE_STYLE_SINGLE)),
        PROP_TEXTELEMENT_TEXTDECORATIONS
            if matches!(
                object.get_value(PropertyIndex(PROP_HYPERLINK_UNDERLINESTYLE)),
                Value::Enum(UNDERLINE_STYLE_SINGLE)
            ) =>
        {
            Some(Value::Enum(TEXT_DECORATIONS_UNDERLINE))
        }
        _ => None,
    }
}

/// Whether `object` is a `Hyperlink`.
pub(crate) fn is_hyperlink(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_HYPERLINK), object.type_index())
}

/// `CHyperlink::IsFocusable`: live (its TextBlock is in the live tree), `IsTabStop`, and every
/// ancestor visible.
pub(crate) fn is_focusable(hyperlink: &DependencyObject) -> bool {
    crate::live_tree::is_live_object(hyperlink)
        && is_tab_stop(hyperlink)
        && crate::focus_properties::are_all_ancestors_visible(hyperlink)
}

/// `Hyperlink.IsTabStop`.
pub(crate) fn is_tab_stop(hyperlink: &DependencyObject) -> bool {
    matches!(
        hyperlink.get_value(PropertyIndex(PROP_HYPERLINK_ISTABSTOP)),
        Value::Bool(true)
    )
}

/// `Hyperlink.TabIndex`.
pub(crate) fn tab_index(hyperlink: &DependencyObject) -> i32 {
    match hyperlink.get_value(PropertyIndex(PROP_HYPERLINK_TABINDEX)) {
        Value::I32(index) => index,
        _ => i32::MAX,
    }
}

/// `Hyperlink::OnClick` (HyperLink_Partial.cpp): raises `Click`, then launches `NavigateUri`.
pub(crate) fn on_click(hyperlink: &Strong<DependencyObject>) {
    let mut args = RoutedEventArgs::new();
    crate::event_manager::raise_direct_event(hyperlink, EventIndex(EVENT_HYPERLINK_CLICK), &mut args);
    if let Some(uri) = Hyperlink::navigate_uri(hyperlink) {
        // `TryInvokeLauncher` ignores a launch failure.
        let _ = uno_host::services::launch_uri(&uri.to_string());
    }
}

/// `CHyperlink::OnKeyUp`/`OnKeyDown`: Enter on the focused hyperlink clicks it.
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(key) = args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::key) else {
        return;
    };
    if key != VK_RETURN {
        return;
    }
    let Some(hyperlink) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    on_click(&hyperlink);
    args.set_handled(true);
}

fn push_children_reversed(span: &DependencyObject, stack: &mut Vec<Strong<DependencyObject>>) {
    let collection = Span::inlines(span);
    let count = crate::inline_collection::InlineCollection::size(&collection);
    for index in (0..count).rev() {
        if let Ok(Value::Object(inline)) = crate::inline_collection::InlineCollection::get_at(&collection, index) {
            stack.push(inline);
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Documents.Hyperlink`.
pub struct Hyperlink;

impl Hyperlink {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &HYPERLINK_VTABLE
    }

    /// Creates an empty Hyperlink (`new Hyperlink()`).
    pub fn create() -> Strong<DependencyObject> {
        create_hyperlink(TypeIndex(TYPE_HYPERLINK))
    }

    /// Whether `object` is a `Hyperlink`.
    pub fn is_hyperlink(object: &DependencyObject) -> bool {
        is_hyperlink(object)
    }

    /// The hyperlink's `InlineCollection`.
    pub fn inlines(hyperlink: &DependencyObject) -> Strong<DependencyObject> {
        Span::inlines(hyperlink)
    }

    /// `NavigateUri`.
    pub fn navigate_uri(hyperlink: &DependencyObject) -> Option<Uri> {
        hyperlink
            .class_data::<HyperlinkData, _>(|data| data.navigate_uri.clone())
            .flatten()
    }

    /// Sets `NavigateUri` (`None` clears it).
    pub fn set_navigate_uri(hyperlink: &DependencyObject, uri: Option<Uri>) {
        hyperlink.class_data_mut::<HyperlinkData, _>(|data| data.navigate_uri = uri);
    }

    /// `Hyperlink.Focus(FocusState)`: false when the hyperlink is detached, hidden or not a tab
    /// stop.
    pub fn focus(hyperlink: &Strong<DependencyObject>, state: FocusState) -> bool {
        crate::focus_manager::focus_element(hyperlink, state)
    }

    /// `Hyperlink.FocusState`.
    pub fn focus_state(hyperlink: &DependencyObject) -> FocusState {
        crate::focus_manager::focus_state_of(hyperlink)
    }

    /// `Hyperlink.IsTabStop`.
    pub fn is_tab_stop(hyperlink: &DependencyObject) -> bool {
        is_tab_stop(hyperlink)
    }

    /// Sets `Hyperlink.IsTabStop`.
    pub fn set_is_tab_stop(hyperlink: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        hyperlink.set_value(PropertyIndex(PROP_HYPERLINK_ISTABSTOP), Value::Bool(value))
    }

    /// `Hyperlink.TabIndex`.
    pub fn tab_index(hyperlink: &DependencyObject) -> i32 {
        tab_index(hyperlink)
    }

    /// Sets `Hyperlink.TabIndex`.
    pub fn set_tab_index(hyperlink: &DependencyObject, value: i32) -> Result<(), PropertyError> {
        hyperlink.set_value(PropertyIndex(PROP_HYPERLINK_TABINDEX), Value::I32(value))
    }

    /// Clicks the hyperlink as a pointer or Enter would (`OnClick`).
    pub fn click(hyperlink: &Strong<DependencyObject>) {
        on_click(hyperlink);
    }

    /// `CHyperlink::GetContentText`: the concatenated text of the hyperlink's runs.
    pub fn content_text(hyperlink: &DependencyObject) -> String {
        let mut text = String::new();
        let mut stack: Vec<Strong<DependencyObject>> = Vec::new();
        push_children_reversed(hyperlink, &mut stack);
        while let Some(inline) = stack.pop() {
            if Run::is_run(&inline) {
                text.push_str(&Run::text(&inline));
            } else if Span::is_span(&inline) {
                push_children_reversed(&inline, &mut stack);
            }
        }
        text
    }
}
