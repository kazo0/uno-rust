//! Role and property contracts at the peer / AccessKit boundary.
mod support;

use accesskit::{Action, Live, Orientation, Role, Toggled};
use support::*;
use uno_accessibility::AccessTree;
use uno_element::automation::{AutomationError, AutomationPeer, AutomationPeerOverrides,
    FrameworkElementAutomationPeer as Fe, automation_properties as ap};
use uno_element::buttons::{CheckBox, ToggleButton};
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::layout_controls::InfoBar;
use uno_element::range::ProgressRing;
use uno_element::selectors::{list_view::ListView, list_view_base::ListViewBase, selector::Selector};
use uno_element::text_editing::{Hyperlink, NumberBox, PasswordBox, TextBox};
use uno_element::{Button, Control, DependencyObjectCollection, EventIndex, Flyout, FocusState, InlineCollection,
    ItemCollection, ItemsControl, Panel, RoutedEventArgs, Run, TextBlock, UIElement, activate, raise_routed_event};
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::{metadata_api::{PropertyIndex, TypeIndex}, tables::*};
use uno_props::{ClassVTable, Value};

fn control(name: &str) -> Element {
    named(activate(&format!("Microsoft.UI.Xaml.Controls.{name}")).unwrap_or_else(|_| panic!("{name}")), name)
}

#[test]
fn control_types_and_live_patterns() {
    use Action::*;
    use Role as R;
    let cases: &[(&str, i64, Role, &[Action])] = &[
        ("Button", 0, R::Button, &[Click, Focus]),
        ("Primitives.RepeatButton", 0, R::Button, &[Click]),
        ("AppBarButton", 0, R::Button, &[Click]),
        ("Primitives.ToggleButton", 0, R::Button, &[Click]),
        ("AppBarToggleButton", 0, R::Button, &[Click]),
        ("ToggleSwitch", 0, R::Switch, &[Click]),
        ("CheckBox", 2, R::CheckBox, &[Click]),
        ("ComboBox", 3, R::ComboBox, &[Expand, Collapse]),
        ("TextBox", 4, R::TextInput, &[SetValue]),
        ("HyperlinkButton", 5, R::Link, &[Click]),
        ("Image", 6, R::Image, &[]),
        ("NavigationViewItem", 7, R::ListItem, &[Click]),
        ("ListView", 8, R::ListBox, &[]),
        ("GridView", 8, R::ListBox, &[]),
        ("ListBox", 8, R::ListBox, &[]),
        ("MenuFlyoutPresenter", 9, R::Menu, &[]),
        ("MenuFlyoutItem", 11, R::MenuItem, &[Click]),
        ("MenuFlyoutSubItem", 11, R::MenuItem, &[Expand, Collapse]),
        ("ToggleMenuFlyoutItem", 11, R::MenuItem, &[Click]),
        ("RadioMenuFlyoutItem", 11, R::MenuItem, &[Click]),
        ("ProgressBar", 12, R::ProgressIndicator, &[]),
        ("RadioButton", 13, R::RadioButton, &[Click]),
        ("Primitives.ScrollBar", 14, R::ScrollBar, &[SetValue]),
        ("Slider", 15, R::Slider, &[SetValue, Increment, Decrement]),
        ("NumberBox", 16, R::SpinButton, &[SetValue]),
        ("InfoBar", 17, R::Status, &[]),
        ("TabView", 18, R::TabList, &[]),
        ("TabViewItem", 19, R::Tab, &[Click]),
        ("TextBlock", 20, R::Label, &[]),
        ("NavigationView", 25, R::Navigation, &[]),
        ("AutoSuggestBox", 26, R::Group, &[Click, SetValue]),
        ("Expander", 26, R::Group, &[Expand, Collapse]),
        ("ListViewHeaderItem", 26, R::Group, &[]),
        ("GridViewHeaderItem", 26, R::Group, &[]),
        ("ItemsRepeater", 26, R::Group, &[]),
        ("Primitives.Thumb", 27, R::Unknown, &[]),
        ("ScrollViewer", 33, R::ScrollView, &[]),
        ("AppBar", 40, R::Toolbar, &[Expand, Collapse]),
        ("CommandBar", 40, R::Toolbar, &[Expand, Collapse]),
        ("FlipView", 41, R::ListBox, &[]),
    ];
    for &(name, kind, role, actions) in cases {
        let element = control(name);
        if name == "InfoBar" {
            InfoBar::set_is_open(&element, true).unwrap();
        }
        let host = show(&element);
        let peer = Fe::from_element(&element).unwrap_or_else(|| panic!("missing peer for {name}"));
        assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(kind), "{name}");
        let update = build(&mut AccessTree::new(), &host);
        let node = &update.nodes[1].1;
        assert_eq!(node.role(), role, "{name}");
        assert_eq!(node.label().or(node.value()), Some(name), "{name}");
        for &action in actions {
            assert!(node.supports_action(action), "{name} {action:?}");
        }
        match name {
            "ToggleSwitch" | "AppBarToggleButton" | "Primitives.ToggleButton" | "RadioButton"
            | "ToggleMenuFlyoutItem" | "RadioMenuFlyoutItem" => assert_eq!(node.toggled(), Some(Toggled::False)),
            "Expander" | "ComboBox" | "MenuFlyoutSubItem" => assert_eq!(node.is_expanded(), Some(false)),
            "Slider" => {
                assert_eq!(node.orientation(), Some(Orientation::Horizontal));
                assert_eq!(node.numeric_value(), Some(0.0));
                assert!(node.min_numeric_value().is_some() && node.max_numeric_value().is_some());
                assert!(node.numeric_value_step().is_some());
            }
            "ScrollViewer" => assert_eq!((node.scroll_x(), node.scroll_y()), (Some(0.0), Some(0.0))),
            "ProgressBar" => assert!(node.numeric_value().is_some()),
            "NumberBox" => assert_eq!(node.numeric_value(), None, "NaN is omitted"),
            _ => {}
        }
    }
}

// Uno Given_AccessibleListView.cs T067, T068 and semantic ListBox mapping.
#[test]
fn list_positions_and_selection_follow_the_mode() {
    let list = named(ListView::create(), "Rows");
    let source = ItemCollection::create();
    for text in ["Alpha", "Beta", "Gamma"] {
        ItemCollection::append(&source, Value::Str(text.into()));
    }
    ItemsControl::set_items_source(&list, Value::Object(source)).unwrap();
    let mut host = show(&list);
    Selector::set_selected_index(&list, 1).unwrap();
    host.pump_frames(2).unwrap();
    let mut tree = AccessTree::new();
    let update = build(&mut tree, &host);
    let (_, rows) = find(&update, "Rows");
    assert_eq!(rows.role(), Role::ListBox);
    assert_eq!(rows.size_of_set(), Some(3));
    let (id, row) = find(&update, "Beta");
    assert_eq!(row.role(), Role::ListBoxOption);
    assert_eq!(row.is_selected(), Some(true));
    assert!(row.supports_action(Action::Click) && row.supports_action(Action::ScrollIntoView));
    assert_eq!(row.position_in_set(), Some(1));
    assert_eq!(row.level(), None);
    ap::set_level(&ItemsControl::container_from_index(&list, 1).unwrap(), 2).unwrap();
    assert_eq!(find(&build(&mut tree, &host), "Beta").1.level(), Some(1));
    ListViewBase::set_selection_mode(&list, 0).unwrap();
    let update = build(&mut tree, &host);
    let (again, row) = find(&update, "Beta");
    assert_eq!(again, id);
    assert_eq!(row.is_selected(), None);
    ListViewBase::set_selection_mode(&list, 2).unwrap();
    assert!(find(&build(&mut tree, &host), "Rows").1.is_multiselectable());
}

#[test]
fn dynamic_patterns_and_nonfinite_range() {
    let checkbox = named(CheckBox::create(), "Check");
    ToggleButton::set_is_checked(&checkbox, None).unwrap();
    let button = named(Button::create(), "Open");
    button.set_value(PropertyIndex(PROP_BUTTON_FLYOUT), Value::Object(Flyout::create())).unwrap();
    let text = named(TextBox::create(), "Editor");
    text.set_value(PropertyIndex(PROP_TEXTBOX_ISREADONLY), Value::Bool(true)).unwrap();
    text.set_value(PropertyIndex(PROP_TEXTBOX_ACCEPTSRETURN), Value::Bool(true)).unwrap();
    text.set_value(PropertyIndex(PROP_TEXTBOX_PLACEHOLDERTEXT), Value::Str("hint".into())).unwrap();
    TextBox::set_text(&text, "words").unwrap();
    let combo = named(ComboBox::create(), "Editable");
    ComboBox::set_is_editable(&combo, true).unwrap();
    let ring = named(ProgressRing::create(), "Busy");
    ProgressRing::set_is_active(&ring, false).unwrap();
    let slider = control("Slider");
    slider.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).unwrap();
    let number = named(NumberBox::create(), "Quantity");
    let host = show(&stack(&[&checkbox, &button, &text, &combo, &ring, &number, &slider]));
    let mut tree = AccessTree::new();
    let update = build(&mut tree, &host);
    assert_eq!(find(&update, "Check").1.toggled(), Some(Toggled::Mixed));
    let open = find(&update, "Open").1;
    assert!(open.supports_action(Action::Click) && open.has_popup().is_none());
    let editor = find(&update, "Editor").1;
    assert_eq!(editor.role(), Role::MultilineTextInput);
    assert_eq!(editor.value(), Some("words"));
    assert_eq!(editor.placeholder(), Some("hint"));
    assert!(editor.is_read_only() && !editor.supports_action(Action::SetValue));
    assert_eq!(find(&update, "Editable").1.role(), Role::EditableComboBox);
    assert_eq!(find(&update, "Busy").1.numeric_value(), None);
    let disabled = find(&update, "Slider").1;
    assert!(disabled.is_disabled() && disabled.supports_action(Action::SetValue));
    assert!(NumberBox::value(&number).is_nan());
    assert_eq!(find(&update, "Quantity").1.numeric_value(), None);
    NumberBox::set_value(&number, 3.5).unwrap();
    ProgressRing::set_is_indeterminate(&ring, false).unwrap();
    let next = build(&mut tree, &host);
    assert_eq!(find(&next, "Quantity").1.numeric_value(), Some(3.5));
    assert!(find(&next, "Busy").1.numeric_value().is_some());
}

#[test]
fn description_and_relations_use_only_current_nodes() {
    let source = named(Button::create(), "Source");
    let other = named(Button::create(), "Other");
    let missing = named(Button::create(), "Absent");
    ap::set_help_text(&source, "Help").unwrap();
    ap::set_automation_id(&source, "source_id").unwrap();
    ap::set_live_setting(&source, 2).unwrap();
    ap::set_is_required_for_form(&source, true).unwrap();
    ap::set_localized_control_type(&source, "Launch").unwrap();
    let host = show(&stack(&[&source, &other]));
    let mut tree = AccessTree::new();
    let n = find(&build(&mut tree, &host), "Source").1;
    assert_eq!(n.description(), Some("Help"));
    assert_eq!(n.author_id(), Some("source_id"));
    assert_eq!(n.class_name(), Some("Button"));
    assert_eq!(n.live(), Some(Live::Assertive));
    assert_eq!(n.role_description(), Some("Launch"));
    assert!(n.is_required());
    ap::set_help_text(&source, "").unwrap();
    ap::set_full_description(&source, "Full").unwrap();
    assert_eq!(find(&build(&mut tree, &host), "Source").1.description(), Some("Full"));
    ap::set_help_text(&source, "Help").unwrap();
    assert_eq!(find(&build(&mut tree, &host), "Source").1.description(), Some("Full\nHelp"));
    for target in [&other, &missing] {
        DependencyObjectCollection::append(&ap::get_controlled_peers(&source), Value::Object(target.clone())).unwrap();
    }
    DependencyObjectCollection::append(&ap::get_described_by(&source), Value::Object(other.clone())).unwrap();
    let update = build(&mut tree, &host);
    let n = find(&update, "Source").1;
    assert_eq!(n.description(), Some("Full\nHelp\nOther"));
    assert_eq!(n.controls(), [find(&update, "Other").0]);
}

// Uno Given_AccessibleHeading.cs, all nine levels and runtime changes.
#[test]
fn text_value_headings_and_recreated_hyperlink_peers() {
    let text = TextBlock::create();
    let link = Hyperlink::create();
    let run = Run::create();
    Run::set_text(&run, "Read").unwrap();
    InlineCollection::append(&Hyperlink::inlines(&link), Value::Object(run)).unwrap();
    InlineCollection::append(&TextBlock::inlines(&text), Value::Object(link)).unwrap();
    let host = show(&text);
    let mut tree = AccessTree::new();
    let first = build(&mut tree, &host);
    assert_eq!(first.nodes[1].1.label(), None);
    assert_eq!(first.nodes[1].1.value(), Some("Read"));
    let (id, link) = &first.nodes[2];
    assert_eq!(link.role(), Role::Link);
    assert!(link.supports_action(Action::Click));
    for level in 1..=9 {
        ap::set_heading_level(&text, level).unwrap();
        let update = build(&mut tree, &host);
        assert_eq!(update.nodes[2].0, *id);
        let heading = &update.nodes[1].1;
        assert_eq!(heading.role(), Role::Heading);
        assert_eq!(heading.level(), Some(level as usize - 1));
        assert_eq!(heading.label(), Some("Read"));
    }
}

// Uno When_PasswordBox_TextRevealed, with a headless input event.
#[test]
fn reveal_does_not_disclose_the_password_anywhere_in_the_update() {
    let secret = "PrivateMark🔒";
    let password = named(PasswordBox::create(), "Code");
    let mut host = show(&password);
    assert!(UIElement::focus(&password, FocusState::Keyboard));
    host.input(&InputEvent::new(InputKind::Character, 1_000_000).with_text(secret)).unwrap();
    let reveal = Control::get_template_child(&password, "RevealButton").unwrap();
    raise_routed_event(&reveal, EventIndex(EVENT_UIELEMENT_POINTERPRESSED), &mut RoutedEventArgs::new());
    assert!(PasswordBox::display_text(&password).as_deref() == Some(secret));
    let update = build(&mut AccessTree::new(), &host);
    assert!(!format!("{update:?}").contains("PrivateMark"));
    let node = find(&update, "Code").1;
    assert_eq!(node.role(), Role::PasswordInput);
    assert!(node.value() == Some("•".repeat(secret.encode_utf16().count()).as_str()));
    assert!(node.children().is_empty());
}

#[test]
fn broken_peer_and_large_or_empty_names_are_local() {
    static ERRORS: AutomationPeerOverrides = AutomationPeerOverrides {
        get_class_name_core: Some(|_| Err(AutomationError::Failed)),
        get_automation_id_core: Some(|_| Err(AutomationError::Failed)),
        get_localized_control_type_core: Some(|_| Err(AutomationError::Failed)),
        get_help_text_core: Some(|_| Err(AutomationError::Failed)),
        get_full_description_core: Some(|_| Err(AutomationError::Failed)),
        get_heading_level_core: Some(|_| Err(AutomationError::Failed)),
        get_orientation_core: Some(|_| Err(AutomationError::Failed)),
        get_level_core: Some(|_| Err(AutomationError::Failed)),
        get_landmark_type_core: Some(|_| Err(AutomationError::Failed)),
        get_live_setting_core: Some(|_| Err(AutomationError::Failed)),
        get_controlled_peers_core: Some(|_| Err(AutomationError::Failed)),
        get_described_by_core: Some(|_| Err(AutomationError::Failed)),
        get_position_in_set_core: Some(|_| Err(AutomationError::Failed)),
        get_size_of_set_core: Some(|_| Err(AutomationError::Failed)),
        get_culture_core: Some(|_| Err(AutomationError::Failed)),
        is_keyboard_focusable_core: Some(|_| Err(AutomationError::Failed)),
        is_required_for_form_core: Some(|_| Err(AutomationError::Failed)),
        get_name_core: Some(|_| Err(AutomationError::Failed)),
        get_children_core: Some(|_| Err(AutomationError::Failed)),
        get_automation_control_type_core: Some(|_| Err(AutomationError::Failed)),
        get_pattern_core: Some(|_, _| Err(AutomationError::Failed)),
        get_bounding_rectangle_core: Some(|_| Err(AutomationError::Failed)),
        is_enabled_core: Some(|_| Err(AutomationError::Failed)),
        ..AutomationPeerOverrides::NONE
    };
    static PEER: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
        base: Some(Fe::class_vtable()),
        overrides: Some(&ERRORS),
        ..ClassVTable::EMPTY
    };
    static PANEL: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        for_each_child: Panel::class_vtable().for_each_child,
        on_create_automation_peer: Some(|owner| Some(Fe::create_with_vtable(owner, &PEER))),
        ..ClassVTable::EMPTY
    };
    let broken = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PANEL);
    let long = "x".repeat(100_000);
    let host = show(&stack(&[&named(Button::create(), &long), &broken, &Button::create()]));
    let update = build(&mut AccessTree::new(), &host);
    assert_eq!(update.nodes.len(), 4);
    assert!(update.nodes[1].1.label() == Some(long.as_str()));
    assert_eq!(update.nodes[2].1.role(), Role::Unknown);
    assert_eq!(update.nodes[2].1.label(), None);
    assert_eq!(update.nodes[2].1.bounds(), None);
    assert!(update.nodes[3].1.label().unwrap_or_default().is_empty());
    assert!(update.nodes[3].1.supports_action(Action::Click));
}

#[test]
fn selector_items_get_their_patterns_from_the_parent() {
    for name in ["GridView", "ListBox", "FlipView"] {
        let list = control(name);
        ItemCollection::append(&ItemsControl::items(&list), Value::Str("One".into()));
        let host = show(&list);
        let update = build(&mut AccessTree::new(), &host);
        let (_, node) = update.nodes.iter().find(|(_, n)| n.role() == Role::ListBoxOption)
            .unwrap_or_else(|| panic!("missing option for {name}"));
        assert_eq!(node.position_in_set(), Some(0), "{name}");
        assert!(node.is_selected().is_some(), "{name}");
        assert!(node.supports_action(Action::Click) && node.supports_action(Action::ScrollIntoView));
    }
}

#[test]
fn custom_peer_landmarks_and_culture() {
    static PANEL: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        for_each_child: Panel::class_vtable().for_each_child,
        on_create_automation_peer: Some(|owner| Some(Fe::create(owner))),
        ..ClassVTable::EMPTY
    };
    let panel = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PANEL);
    panel.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_LANGUAGE), Value::Str("fr-CA".into())).unwrap();
    let host = show(&panel);
    let mut tree = AccessTree::new();
    let roles = [Role::Unknown, Role::Region, Role::Form, Role::Main, Role::Navigation, Role::Search];
    for (kind, expected) in roles.iter().enumerate() {
        ap::set_landmark_type(&panel, kind as i64).unwrap();
        let update = build(&mut tree, &host);
        assert_eq!(update.nodes[1].1.role(), *expected);
        assert_eq!(update.nodes[1].1.language(), Some("fr-CA"));
    }
    ap::set_automation_control_type(&panel, 0).unwrap();
    ap::set_culture(&panel, 1033).unwrap();
    let update = build(&mut tree, &host);
    assert_eq!(update.nodes[1].1.role(), Role::Button);
    #[cfg(windows)]
    assert_eq!(update.nodes[1].1.language(), Some("en-US"));
}

// The port exposes this internal peer through its constructor. Present it
// through a panel peer, as a custom control can do in GetChildrenCore.
#[test]
fn split_view_light_dismiss_and_duplicate_custom_children() {
    use uno_element::layout_controls::{SplitView, SplitViewDisplayMode, SplitViewLightDismissAutomationPeer};
    static CHILDREN: AutomationPeerOverrides = AutomationPeerOverrides {
        get_children_core: Some(|peer| {
            let panel = Fe::owner(peer)?;
            let split = uno_element::VisualTreeHelper::get_child(&panel, 0).unwrap();
            let layer = Control::get_template_child(&split, "LightDismissLayer").unwrap();
            Ok(vec![peer.clone(), SplitViewLightDismissAutomationPeer::create(&layer),
                SplitViewLightDismissAutomationPeer::create(&layer)])
        }),
        ..AutomationPeerOverrides::NONE
    };
    static PEER: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
        base: Some(Fe::class_vtable()),
        overrides: Some(&CHILDREN),
        ..ClassVTable::EMPTY
    };
    static PANEL: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        for_each_child: Panel::class_vtable().for_each_child,
        on_create_automation_peer: Some(|owner| Some(Fe::create_with_vtable(owner, &PEER))),
        ..ClassVTable::EMPTY
    };
    let panel = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PANEL);
    let split = SplitView::create();
    SplitView::set_display_mode(&split, SplitViewDisplayMode::Overlay).unwrap();
    SplitView::set_pane(&split, Some(&Button::create())).unwrap();
    SplitView::set_is_pane_open(&split, true).unwrap();
    uno_element::UIElementCollection::append(&Panel::children(&panel).unwrap(), Value::Object(split.clone())).unwrap();
    let host = show(&panel);
    Control::apply_template(&split).unwrap();
    let update = build(&mut AccessTree::new(), &host);
    assert_eq!(update.nodes.len(), 3);
    let (_, node) = find(&update, "Light dismiss");
    assert_eq!(node.role(), Role::Button);
    assert!(node.supports_action(Action::Click));
}

#[test]
fn popup_and_tooltip_control_types() {
    use uno_element::{Popup, ToolTip};
    let target = Button::create();
    let host = show(&target);
    let popup = named(Popup::create(), "Layer");
    Popup::set_child(&popup, Some(&Button::create())).unwrap();
    Popup::set_is_open(&popup, true).unwrap();
    let tip = named(ToolTip::create(), "Hint");
    ToolTip::set_placement_target(&tip, Some(&target)).unwrap();
    ToolTip::set_is_open(&tip, true).unwrap();
    let update = build(&mut AccessTree::new(), &host);
    for (element, kind, name, role) in [(&popup, 32, "Layer", Role::Window), (&tip, 22, "Hint", Role::Tooltip)] {
        assert_eq!(AutomationPeer::get_automation_control_type(&Fe::from_element(element).unwrap()), Ok(kind));
        assert_eq!(find(&update, name).1.role(), role);
    }
    ToolTip::set_is_open(&tip, false).unwrap();
    Popup::set_is_open(&popup, false).unwrap();
}
