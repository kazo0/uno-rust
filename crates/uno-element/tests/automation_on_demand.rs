//! Event-only peer creation (A11Y-04, D-02). Apply the no-client check from Uno
//! 2644c82a6f Given_AccessibilityOnDemand.skia.cs to WinUI 14364e6c TabViewItem.cpp
//! (OnIsSelectedPropertyChanged) and ComboBox_Partial.cpp (RaiseAutomationPeerExpandCollapse).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::FrameworkElementAutomationPeer as Peer;
use uno_element::automation::automation_event_sink::{
    AutomationEventSinkFns, EVENT_INVOKE_PATTERN_ON_INVOKED, EVENT_PROPERTY_CHANGED, SinkId,
    automation_property, register_automation_event_sink, unregister_automation_event_sink,
};
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::selectors::selector;
use uno_element::tabs::{TabView, TabViewItem, TabViewListView};
use uno_element::{
    Control, ControlTemplate, EventIndex, Grid, ItemCollection, ItemsControl, ItemsPresenter,
    Popup, RoutedEventArgs, TemplateFactory,
};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{EVENT_COMBOBOX_DROPDOWNOPENED, TYPE_COMBOBOX, TYPE_TABVIEW};
use uno_props::events::add_handler_record;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const ELEMENT_SELECTED: i64 = 8;

fn show(control: &Strong<DependencyObject>) -> TestRoot {
    let root = TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(control);
    root.layout().unwrap();
    root
}

fn tabs() -> (TestRoot, Strong<DependencyObject>) {
    let view = TabView::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_TABVIEW),
        TemplateFactory::new(|cx| {
            let list = TabViewListView::create();
            cx.register_name("TabListView", &list).unwrap();
            list
        }),
    );
    Control::set_template(&view, Some(&template)).unwrap();
    let items = TabView::tab_items(&view);
    for index in 0..3 {
        let item = TabViewItem::create();
        TabViewItem::set_header(&item, Value::I32(index)).unwrap();
        ItemCollection::append(&items, Value::Object(item));
    }
    (show(&view), view)
}

fn combo_box() -> (TestRoot, Strong<DependencyObject>) {
    let combo = ComboBox::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_COMBOBOX),
        TemplateFactory::new(|cx| {
            let grid = Grid::create();
            let popup = Popup::create();
            Popup::set_child(&popup, Some(&ItemsPresenter::create())).unwrap();
            cx.register_name("Popup", &popup).unwrap();
            support::append_child(&grid, &popup);
            grid
        }),
    );
    Control::set_template(&combo, Some(&template)).unwrap();
    let items = ItemsControl::items(&combo);
    for text in ["One", "Two", "Three"] {
        ItemCollection::append(&items, Value::Str(text.into()));
    }
    (show(&combo), combo)
}

fn select_tabs(view: &DependencyObject) {
    assert_eq!(TabView::selected_index(view), 0);
    for index in [1, 2] {
        TabView::set_selected_index(view, index).unwrap();
        assert_eq!(TabView::selected_index(view), index);
        let Value::Object(tab) = TabView::selected_item(view) else { panic!("no selected tab") };
        assert!(TabViewItem::is_selected(&tab));
        assert_eq!(TabViewItem::header(&tab), Value::I32(index));
    }
}

fn choose_item(root: &TestRoot, combo: &Strong<DependencyObject>) {
    let popup = Control::get_template_child(combo, "Popup").unwrap();
    ComboBox::set_is_drop_down_open(combo, true).unwrap();
    root.layout().unwrap();
    assert!(Popup::is_open(&popup));
    selector::set_selected_index(combo, 1).unwrap();
    ComboBox::set_is_drop_down_open(combo, false).unwrap();
    root.layout().unwrap();
    assert!(!Popup::is_open(&popup));
    assert_eq!(selector::selected_index(combo), 1);
}

#[test]
fn tab_selection_without_a_listener_creates_no_peers() {
    let before = Peer::peer_count();
    let (_root, view) = tabs();
    select_tabs(&view);
    assert_eq!(Peer::peer_count(), before);
}

#[test]
fn combo_box_without_a_listener_creates_no_peers() {
    let before = Peer::peer_count();
    let (root, combo) = combo_box();
    choose_item(&root, &combo);
    assert_eq!(Peer::peer_count(), before);
}

thread_local! {
    static SELECTION: RefCell<Vec<(Value, bool)>> = const { RefCell::new(Vec::new()) };
    static CHANGES: RefCell<Vec<(Value, Value, Value)>> = const { RefCell::new(Vec::new()) };
    static OPENED_SINK: Cell<Option<SinkId>> = const { Cell::new(None) };
}

static SINK: AutomationEventSinkFns = AutomationEventSinkFns {
    listener_exists: |wanted, event| event == wanted as i64,
    on_event: |_, peer, event| {
        assert_eq!(event, ELEMENT_SELECTED);
        let tab = Peer::owner(peer).unwrap();
        SELECTION.with_borrow_mut(|log| log.push((TabViewItem::header(&tab), TabViewItem::is_selected(&tab))));
    },
    on_property_changed: |_, peer, property, old, new| {
        assert_eq!(property, automation_property::EXPAND_COLLAPSE_STATE);
        let owner = Value::Object(Peer::owner(peer).unwrap());
        CHANGES.with_borrow_mut(|log| log.push((owner, old.clone(), new.clone())));
    },
    on_structure_changed: |_, _, _, _| {},
    on_invalidate_peer: |_, _| {},
};

#[test]
fn unrelated_listener_creates_neither_peer() {
    let id = register_automation_event_sink(&SINK, EVENT_INVOKE_PATTERN_ON_INVOKED as usize);
    tab_selection_without_a_listener_creates_no_peers();
    combo_box_without_a_listener_creates_no_peers();
    unregister_automation_event_sink(id);
}

#[test]
fn selection_listener_hears_each_changed_tab_once_in_order() {
    let (_root, view) = tabs();
    let id = register_automation_event_sink(&SINK, ELEMENT_SELECTED as usize);
    select_tabs(&view);
    unregister_automation_event_sink(id);
    assert_eq!(SELECTION.take(), [
        (Value::I32(0), false), (Value::I32(1), true),
        (Value::I32(1), false), (Value::I32(2), true),
    ]);
}

#[test]
fn property_listener_added_during_drop_down_opened_hears_open_then_close() {
    extern "C" fn listen(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        OPENED_SINK.set(Some(register_automation_event_sink(&SINK, EVENT_PROPERTY_CHANGED as usize)));
    }
    let (root, combo) = combo_box();
    add_handler_record(
        &combo, EventIndex(EVENT_COMBOBOX_DROPDOWNOPENED), listen, std::ptr::null_mut(), None, false,
    );
    choose_item(&root, &combo);
    unregister_automation_event_sink(OPENED_SINK.take().unwrap());
    let owner = Value::Object(combo);
    assert_eq!(CHANGES.take(), [
        (owner.clone(), Value::Enum(0), Value::Enum(1)),
        (owner, Value::Enum(1), Value::Enum(0)),
    ]);
}

// Raise functions in *_automation_peer.rs also create peers. Those paths currently check for
// listeners first. A missed check there needs the runtime test of 19-12. This inventory checks
// direct calls by name and lexical order, without expanding macros or proving control flow.
mod inventory {
    use std::fs;
    use std::path::Path;

    #[derive(Clone, Copy, PartialEq)]
    enum Reason {
        AsksFirst,
        NeedsThePeer,
        CalledByAPeer,
    }
    use Reason::*;

    const SITES: &[(&str, &str, Reason)] = &[
        ("button.rs", "raise_invoke_pattern_on_invoked", AsksFirst),
        ("scrolling/repeat_button.rs", "repeat_button_on_click", AsksFirst),
        ("scrolling/range_base.rs", "range_base_property_changed", AsksFirst),
        ("dropdowns/auto_suggest_box.rs", "raise_suggestions_layout_invalidated", AsksFirst),
        ("dropdowns/combo_box.rs", "on_drop_down_open_changed", AsksFirst),
        ("tabs/tab_view_item.rs", "on_is_selected_changed", AsksFirst),
        ("layout_controls/expander.rs", "update_expand_state", AsksFirst),
        ("layout_controls/info_bar.rs", "update_visibility", AsksFirst),
        ("scrolling/scroll_viewer.rs", "update_dimension_properties", AsksFirst),
        ("scrolling/scroll_viewer.rs", "apply_offsets", AsksFirst),
        // The helper returns the peer to the two guarded callers above.
        ("scrolling/scroll_viewer.rs", "automation_peer_for", NeedsThePeer),
        // Header name and keyboard actions work even without a reader.
        ("layout_controls/expander.rs", "expander_on_apply_template", NeedsThePeer),
        ("keyboard_automation_invoker.rs", "invoke_automation_action", NeedsThePeer),
        ("automation/access_key_string_builder.rs", "access_key_message", CalledByAPeer),
        ("text_block/text_adapter.rs", "range_from_child", CalledByAPeer),
        ("text_block/text_range_adapter.rs", "get_enclosing_element", CalledByAPeer),
    ];

    // Like event_inventory.rs, retain names and punctuation, skipping comments and literals.
    fn tokens(mut text: &str) -> Vec<&str> {
        let mut result = Vec::new();
        let mut comment_depth = 0;
        while !text.is_empty() {
            let bytes = text.as_bytes();
            let ident = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_' || *b >= 0x80;
            if text.starts_with("/*") {
                comment_depth += 1;
                text = &text[2..];
            } else if comment_depth > 0 {
                if text.starts_with("*/") {
                    comment_depth -= 1;
                    text = &text[2..];
                } else {
                    text = &text[text.chars().next().unwrap().len_utf8()..];
                }
            } else if text.starts_with("//") {
                text = text.split_once('\n').map_or("", |(_, tail)| tail);
            } else if let Some(raw) = text.strip_prefix('r').or_else(|| text.strip_prefix("br"))
                && let Some(body) = raw.trim_start_matches('#').strip_prefix('"')
            {
                let end = format!("\"{}", &raw[..raw.len() - body.len() - 1]);
                text = body.split_once(&end).unwrap().1;
            } else if bytes[0] == b'"' {
                let mut i = 1;
                while bytes[i] != b'"' {
                    i += 1 + usize::from(bytes[i] == b'\\');
                }
                text = &text[i + 1..];
            } else if text.starts_with("'\\") {
                text = text[3..].split_once('\'').unwrap().1;
            } else if let Some(rest) = text.strip_prefix('\'')
                && let Some(tail) = rest[rest.chars().next().unwrap().len_utf8()..].strip_prefix('\'')
            {
                text = tail;
            } else {
                let len = if ident(&bytes[0]) {
                    bytes.iter().take_while(|b| ident(b)).count()
                } else {
                    1 + usize::from(text.starts_with("::"))
                };
                if !bytes[0].is_ascii_whitespace() {
                    result.push(&text[..len]);
                }
                text = &text[len..];
            }
        }
        result
    }

    // Skip exactly the attributed item. Test-only helpers can precede production functions.
    fn after_item(tokens: &[&str]) -> usize {
        let mut depth = 0;
        for (i, token) in tokens.iter().enumerate() {
            match *token {
                ";" if depth == 0 => return i + 1,
                "{" => depth += 1,
                "}" if depth == 1 => return i + 1,
                "}" => depth -= 1,
                _ => {}
            }
        }
        tokens.len()
    }

    fn calls(text: &str) -> Vec<(&str, bool)> {
        let words = tokens(text);
        let mut types = vec!["FrameworkElementAutomationPeer", "AutomationPeer"];
        let mut calls = Vec::new();
        let mut functions = vec![(0, "<outside function>", false)];
        let mut depth = 0;
        let mut i = 0;
        while i < words.len() {
            let rest = &words[i..];
            if rest.starts_with(&["#", "[", "cfg", "(", "test", ")", "]"])
                || rest.starts_with(&["#", "[", "test", "]"])
            {
                i += after_item(rest);
                continue;
            }
            match rest {
                [ty, "as", alias, ..] if types.contains(ty) => types.push(alias),
                ["fn", name, ..] if *name != "(" => functions.push((depth + 1, name, false)),
                ["{", ..] => depth += 1,
                ["}", ..] => {
                    if functions.last().unwrap().0 == depth {
                        functions.pop();
                    }
                    depth -= 1;
                }
                [";", ..] if functions.last().unwrap().0 > depth => {
                    functions.pop(); // trait declaration
                }
                ["listener_exists", "(", ..] => functions.last_mut().unwrap().2 = true,
                [name, "(", ..] if i == 0 || words[i - 1] != "fn" => {
                    let qualified = i >= 2 && words[i - 1] == "::";
                    let peer_type = qualified && types.contains(&words[i - 2]);
                    let creates_peer = match *name {
                        "create_peer_for_element" | "from_element" => peer_type,
                        "get_or_create_peer" => !qualified || peer_type,
                        "automation_peer_for" => true,
                        _ => false,
                    };
                    if creates_peer {
                        let (_, function, checked) = *functions.last().unwrap();
                        calls.push((function, checked));
                    }
                }
                _ => {}
            }
            i += 1;
        }
        calls
    }

    #[test]
    fn scan_distinguishes_production_calls_and_preceding_checks() {
        let text = r##"
            use crate::FrameworkElementAutomationPeer as Fe;
            #[cfg(test)] mod tests { fn skip() { automation_peer_for(x); } }
            #[test] fn skip_too() { get_or_create_peer(x); }
            fn checked() {
                AutomationPeer::listener_exists(EVENT);
                Fe::from_element(x);
            }
            fn late() {
                // listener_exists(EVENT);
                /* nested /* comment */ listener_exists(EVENT); */
                let _ = "listener_exists(EVENT)";
                get_bounds_from_element(x);
                Other::from_element(x);
                Other::get_or_create_peer(x);
                FrameworkElementAutomationPeer ::
                    create_peer_for_element(x);
                AutomationPeer::listener_exists(EVENT);
                automation_peer_for(x);
            }
            fn next() {
                AutomationPeer::get_or_create_peer(x);
                get_or_create_peer(x);
            }
        "##;
        assert_eq!(
            calls(text),
            [("checked", true), ("late", false), ("late", true), ("next", false), ("next", false)],
        );
    }

    #[test]
    fn every_peer_creation_has_a_reason() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut pending = vec![src.clone()];
        let mut missing = SITES.to_vec();
        let mut errors = Vec::new();
        while let Some(path) = pending.pop() {
            if path.is_dir() {
                pending.extend(fs::read_dir(path).unwrap().map(|entry| entry.unwrap().path()));
                continue;
            }
            let file = path.strip_prefix(&src).unwrap().to_str().unwrap().replace('\\', "/");
            if !file.ends_with(".rs") || file.ends_with("_automation_peer.rs") {
                continue;
            }
            let text = fs::read_to_string(path).unwrap();
            for (function, checked) in calls(&text) {
                let Some(index) = missing.iter().position(|&(f, name, _)| f == file && name == function) else {
                    errors.push(format!("{file}::{function} has an unlisted peer call"));
                    continue;
                };
                if missing.swap_remove(index).2 == AsksFirst && !checked {
                    errors.push(format!("{file}::{function} creates a peer before checking listener_exists"));
                }
            }
        }
        for (file, function, _) in missing {
            errors.push(format!("{file}::{function} no longer has its listed peer call"));
        }
        assert!(
            errors.is_empty(),
            "{}\nAsk for a listener first or add the call to SITES with its reason. Remove stale entries.",
            errors.join("\n"),
        );
    }
}
