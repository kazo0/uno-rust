//! Roles are selected from AutomationControlType. Only the live GetPattern
//! result can tell whether a provider is currently available.

use accesskit::{Action, Live, Node, Orientation, Rect, Role, Toggled};
use uno_element::automation::{AutomationPeer as Peer, FrameworkElementAutomationPeer as Fe, uia_pattern_provider::*};
use uno_element::{Popup, scrolling::ScrollViewer, selectors::selector::Selector};
use uno_meta::{metadata_api::PropertyIndex, tables::*};
use uno_props::Value;
use crate::Element;

fn pattern(peer: &Element, kind: i64) -> Option<Element> {
    Peer::get_pattern(peer, kind).ok().flatten()
}

fn role(peer: &Element, owner: &Element, editable: bool, heading: Option<usize>) -> Role {
    let ty = owner.type_index().0;
    let kind = Peer::get_automation_control_type(peer).unwrap_or(-1);
    match kind {
        0 if ty == TYPE_TOGGLESWITCH => Role::Switch,
        0 => Role::Button, // Button
        2 => Role::CheckBox, // CheckBox
        3 if editable => Role::EditableComboBox,
        3 => Role::ComboBox, // ComboBox
        4 if Peer::is_password(peer) == Ok(true) => Role::PasswordInput,
        4 if matches!(owner.get_value(PropertyIndex(PROP_TEXTBOX_ACCEPTSRETURN)), Value::Bool(true)) => Role::MultilineTextInput,
        4 => Role::TextInput, // Edit
        5 => Role::Link, // Hyperlink
        6 => Role::Image, // Image
        7 if ty == TYPE_NAVIGATIONVIEWITEM => Role::ListItem,
        7 => Role::ListBoxOption, // ListItem
        8 | 41 => Role::ListBox, // List, FlipView
        9 => Role::Menu, // Menu
        10 => Role::MenuBar, // MenuBar
        11 => Role::MenuItem, // MenuItem, including toggle and radio items
        12 => Role::ProgressIndicator, // ProgressBar
        13 => Role::RadioButton, // RadioButton
        14 => Role::ScrollBar, // ScrollBar
        15 => Role::Slider, // Slider
        16 => Role::SpinButton, // Spinner
        17 => Role::Status, // StatusBar
        18 => Role::TabList, // Tab
        19 => Role::Tab, // TabItem
        20 if heading.is_some() => Role::Heading,
        20 => Role::Label, // Text
        21 | 40 => Role::Toolbar, // ToolBar, AppBar
        22 => Role::Tooltip, // ToolTip
        23 => Role::Tree, // Tree
        24 => Role::TreeItem, // TreeItem
        25 if ty == TYPE_NAVIGATIONVIEW => Role::Navigation,
        25 | 26 => match Peer::get_landmark_type(peer) { // Custom, Group
            Ok(1) => Role::Region,
            Ok(2) => Role::Form,
            Ok(3) => Role::Main,
            Ok(4) => Role::Navigation,
            Ok(5) => Role::Search,
            _ if kind == 26 => Role::Group,
            _ => Role::Unknown,
        },
        27 => Role::Unknown, // Thumb
        28 => Role::Grid, // DataGrid
        29 => Role::Row, // DataItem
        30 => Role::Document, // Document
        31 => Role::Button, // SplitButton
        32 if ty == TYPE_POPUP && Popup::is_open(owner) && !Popup::is_light_dismiss_enabled(owner)
            && pattern(peer, PATTERN_WINDOW).is_some() => Role::Dialog,
        32 => Role::Window, // Window
        33 if ty == TYPE_SCROLLVIEWER => Role::ScrollView,
        33 => Role::Pane, // Pane
        34 => Role::Header, // Header
        35 => Role::ColumnHeader, // HeaderItem
        36 => Role::Table, // Table
        37 => Role::TitleBar, // TitleBar
        _ => Role::Unknown,
    }
}

fn patterns(node: &mut Node, peer: &Element, owner: &Element, value_provider: Option<Element>) {
    let role = node.role();
    if pattern(peer, PATTERN_INVOKE).is_some() {
        node.add_action(Action::Click);
    }
    // AppBar exposes the same open state through Toggle and ExpandCollapse.
    if role != Role::Toolbar && let Some(p) = pattern(peer, PATTERN_TOGGLE) {
        match toggle::toggle_state(&p) {
            Ok(0) => node.set_toggled(Toggled::False),
            Ok(1) => node.set_toggled(Toggled::True),
            Ok(2) => node.set_toggled(Toggled::Mixed),
            _ => {}
        }
        node.add_action(Action::Click);
    }
    if let Some(p) = pattern(peer, PATTERN_SELECTION_ITEM) {
        if let Ok(selected) = selection_item::is_selected(&p) {
            if role == Role::RadioButton {
                node.set_toggled(selected.into());
            } else {
                node.set_selected(selected);
            }
        }
        node.add_action(Action::Click);
    }
    if role == Role::ListBoxOption || pattern(peer, PATTERN_SCROLL_ITEM).is_some() {
        node.add_action(Action::ScrollIntoView);
    }
    if let Some(p) = pattern(peer, PATTERN_SELECTION)
        && selection::can_select_multiple(&p) == Ok(true)
    {
        node.set_multiselectable();
    }
    if let Some(p) = pattern(peer, PATTERN_EXPAND_COLLAPSE)
        && let Ok(state @ 0..=2) = expand_collapse::expand_collapse_state(&p)
    {
        node.set_expanded(state != 0);
        node.add_action(Action::Expand);
        node.add_action(Action::Collapse);
    }
    if let Some(p) = pattern(peer, PATTERN_RANGE_VALUE) {
        for (value, set) in [
            (range_value::value(&p), Node::set_numeric_value as fn(&mut Node, f64)),
            (range_value::minimum(&p), Node::set_min_numeric_value),
            (range_value::maximum(&p), Node::set_max_numeric_value),
            (range_value::small_change(&p), Node::set_numeric_value_step),
            (range_value::large_change(&p), Node::set_numeric_value_jump),
        ] {
            if let Ok(v) = value && v.is_finite() {
                set(node, v);
            }
        }
        // RangeBase reports a disabled slider as read-only. Keep the actions
        // so the adapter can answer with UIA_E_ELEMENTNOTENABLED.
        if range_value::is_read_only(&p) == Ok(false)
            || (node.is_disabled() && matches!(role, Role::Slider | Role::SpinButton | Role::ScrollBar))
        {
            node.add_action(Action::SetValue);
            node.add_action(Action::Increment);
            node.add_action(Action::Decrement);
        } else {
            node.set_read_only();
        }
    }
    if let Some(p) = value_provider {
        // For PasswordBox this is the peer's mask. Never inspect the editor.
        if let Ok(text) = value::value(&p) {
            node.set_value(text);
        }
        if value::is_read_only(&p) == Ok(false)
            || (node.is_disabled() && owner.type_index().0 == TYPE_AUTOSUGGESTBOX)
        {
            node.add_action(Action::SetValue);
        } else {
            node.set_read_only();
        }
    } else if role == Role::ComboBox && owner.type_index().0 == TYPE_COMBOBOX
        && let Value::Str(text) = Selector::selected_item(owner)
    {
        node.set_value(text.to_string());
        node.set_read_only();
    }
    // The selector's Scroll provider may be its inner ScrollViewer.
    if let Some(p) = pattern(peer, PATTERN_SCROLL)
        && let Ok(view) = Fe::owner(&p) && view.type_index().0 == TYPE_SCROLLVIEWER
    {
        let x = ScrollViewer::horizontal_offset(&view);
        let y = ScrollViewer::vertical_offset(&view);
        if x.is_finite() { node.set_scroll_x(x); }
        if y.is_finite() { node.set_scroll_y(y); }
    }
}

fn description(peer: &Element) -> String {
    let related = Peer::get_described_by_core(peer).unwrap_or_default();
    [Peer::get_full_description(peer), Peer::get_help_text(peer)]
        .into_iter().chain(related.iter().map(Peer::get_name))
        .flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

fn string(owner: &Element, property: u32) -> Option<String> {
    match owner.get_value(PropertyIndex(property)) {
        Value::Str(s) if !s.is_empty() => Some(s.to_string()),
        _ => None,
    }
}

fn language(peer: &Element, owner: &Element) -> Option<String> {
    // AutomationProperties.Culture is a Windows LCID. AccessKit expects
    // a language tag. On other systems use the framework language directly.
    #[cfg(windows)]
    if let Ok(locale @ 1..) = Peer::get_culture(peer) {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn LCIDToLocaleName(locale: u32, name: *mut u16, length: i32, flags: u32) -> i32;
        }
        let mut name = [0; 85]; // LOCALE_NAME_MAX_LENGTH
        // SAFETY: name is writable for the supplied number of UTF-16 units.
        // The returned length includes the terminating NUL.
        let len = unsafe { LCIDToLocaleName(locale as u32, name.as_mut_ptr(), name.len() as i32, 0) };
        if len > 1 {
            return String::from_utf16(&name[..len as usize - 1]).ok();
        }
    }
    #[cfg(not(windows))]
    let _ = peer;
    string(owner, PROP_FRAMEWORKELEMENT_LANGUAGE)
}

pub(crate) fn node(peer: &Element, owner: &Element, scale: f64) -> Node {
    let heading = Peer::get_heading_level(peer).ok().filter(|v| *v > 0).map(|v| v as usize - 1);
    let value = pattern(peer, PATTERN_VALUE);
    let role = role(peer, owner, value.is_some(), heading);
    let mut node = Node::new(role);
    if let Ok(name) = Peer::get_name(peer) {
        if role == Role::Label {
            node.set_value(name);
        } else if !name.is_empty() {
            node.set_label(name);
        }
    }
    if role == Role::Dialog {
        node.set_modal();
    }
    if Peer::is_enabled(peer) == Ok(false) {
        node.set_disabled();
    }
    if Peer::is_keyboard_focusable(peer) == Ok(true) {
        node.add_action(Action::Focus);
    }
    if Peer::is_required_for_form(peer) == Ok(true) {
        node.set_required();
    }
    if let Ok(id) = Peer::get_automation_id(peer) && !id.is_empty() {
        node.set_author_id(id);
    }
    if let Ok(name) = Peer::get_class_name(peer) && !name.is_empty() {
        node.set_class_name(name);
    }
    if let Ok(name) = Peer::get_localized_control_type(peer) && !name.is_empty() {
        node.set_role_description(name);
    }
    let description = description(peer);
    if !description.is_empty() {
        node.set_description(description);
    }
    if let Some(language) = language(peer, owner) {
        node.set_language(language);
    }
    let placeholder = match owner.type_index().0 {
        TYPE_TEXTBOX => string(owner, PROP_TEXTBOX_PLACEHOLDERTEXT),
        TYPE_PASSWORDBOX => string(owner, PROP_PASSWORDBOX_PLACEHOLDERTEXT),
        TYPE_COMBOBOX => string(owner, PROP_COMBOBOX_PLACEHOLDERTEXT),
        _ => None,
    };
    if let Some(text) = placeholder {
        node.set_placeholder(text);
    }
    match Peer::get_live_setting(peer) {
        Ok(1) => node.set_live(Live::Polite),
        Ok(2) => node.set_live(Live::Assertive),
        _ => {}
    }
    match Peer::get_orientation(peer) {
        Ok(1) => node.set_orientation(Orientation::Horizontal),
        Ok(2) => node.set_orientation(Orientation::Vertical),
        _ => {}
    }
    if let (Role::Heading, Some(level)) = (role, heading) {
        node.set_level(level);
    } else if let Ok(level @ 1..) = Peer::get_level(peer) {
        node.set_level(level as usize - 1);
    }
    if let Ok(position @ 1..) = Peer::get_position_in_set(peer) {
        node.set_position_in_set(position as usize - 1);
    }
    // Omit invalid peer data. A bad conversion to client pixels must
    // instead fail validation of the whole update.
    if let Ok(r) = Peer::get_bounding_rectangle(peer)
        && [r.x, r.y, r.width, r.height].into_iter().all(f64::is_finite)
    {
        node.set_bounds(Rect::new(r.x * scale, r.y * scale, (r.x + r.width) * scale, (r.y + r.height) * scale));
    }
    patterns(&mut node, peer, owner, value);
    node
}
