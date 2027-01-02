//! Every listener says whether it is code of the app or belongs to the port (OBJM-10, plan 28-03).
//!
//! At a stop, `uno_props::handler_nesting` leaves out code of the app that is running already. A
//! listener that a control needs for itself, for example to reset its "is opening" flag, must not
//! be left out: the control would never open again. So the port registers its own listeners through
//! another door than the app:
//!
//! | For the app | For the port |
//! |---|---|
//! | `UIElement::add_handler` | `UIElement::add_framework_handler` or `event_manager::add_handler_record` |
//! | `events::add_handler_record` | `events::add_framework_handler_record` |
//! | `register_property_changed_callback` | `register_framework_callback` |
//! | `ItemCollection::add_vector_changed` | `ItemCollection::add_framework_vector_changed` |
//!
//! [`calls`] finds every use of a door of the app in the port, also through a public function such
//! as `add_current_state_changed`. [`KNOWN`] has each of them with a reason. It reads names, not
//! types: a listener that gets in through a function pointer or a macro is not seen.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const CRATES: [&str; 6] = ["uno-element", "uno-binding", "uno-styling", "uno-host-win32", "uno-host-winit", "uno-xamlc"];

/// Public functions that register code of the app and are not named `add_<name>_handler`.
const PUBLIC: [&str; 7] = [
    "add_current_state_changed",
    "add_current_state_changing",
    "add_transition_completed",
    "add_items_info_requested",
    "add_items_unlocked",
    "add_select_template_key",
    "register_completed_callback",
];

const PUBLIC_FUNCTION: &str = "a public function of the control, for the app";
const OWN_LIST: &str = "a list of its own, which the guard does not see";
const FROM_A_TICK: &str = "comes from a tick, never from inside itself";

/// What is called, the file below `crates`, how many times, and why it is right.
const KNOWN: &[(&str, &str, usize, &str)] = &[
    ("add_app_handler_record", "uno-element/src/ui_element.rs", 1, "`UIElement::add_handler` itself"),
    ("add_handler", "uno-element/src/sample_edit.rs", 2, "the sample control for the input method, which stands for an app"),
    ("add_handler", "uno-xamlc/src/emit/events.rs", 1, "generated code: a handler that the page names"),
    ("add_handler", "uno-xamlc/src/emit/page.rs", 1, "generated code: Loading of a page, which cannot run inside itself"),
    ("add_handler_record", "uno-element/src/event_manager.rs", 1, "the work of `UIElement::add_handler`"),
    ("add_handler_record", "uno-element/src/commands/command_bar.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/dialogs/content_dialog.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/flyout_base.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/keyboard_accelerator.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/layout_controls/expander.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/layout_controls/info_bar.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/layout_controls/split_view.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/menu_flyout_item.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/repeater/item_collection_transition_provider.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/repeater/lined_flow_layout.rs", 2, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/repeater/recycling_element_factory.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/tool_tip.rs", 1, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/visual_state_group.rs", 2, PUBLIC_FUNCTION),
    ("add_handler_record", "uno-element/src/window.rs", 1, PUBLIC_FUNCTION),
    ("add_opening_handler", "uno-element/src/flyout_base.rs", 1, PUBLIC_FUNCTION),
    ("add_opened_handler", "uno-element/src/flyout_base.rs", 1, PUBLIC_FUNCTION),
    ("add_closing_handler", "uno-element/src/flyout_base.rs", 1, PUBLIC_FUNCTION),
    ("add_closed_handler", "uno-element/src/flyout_base.rs", 1, PUBLIC_FUNCTION),
    ("add_closed_handler", "uno-host-win32/src/live_tests.rs", 1, "Windows tests count window closes"),
    ("add_handler", "uno-host-win32/src/live_tests.rs", 2, "Windows tests observe Loaded and Unloaded"),
    ("add_closed_handler", "uno-host-winit/src/host.rs", 1, "a unit test cancels a window close"),
    ("add_changed_handler", "uno-host-winit/src/host.rs", 1, "a unit test observes XamlRoot.Changed as the app"),
    ("add_size_changed_handler", "uno-host-winit/src/host.rs", 1, "a unit test observes Window.SizeChanged as the app"),
    ("add_handler", "uno-host-winit/src/host.rs", 2, "unit tests for Loaded and Unloaded during a run"),
    ("add_invalidated_handler", "uno-element/src/image_brush.rs", 1, OWN_LIST),
    ("add_measure_invalidated_handler", "uno-element/src/repeater/items_repeater.rs", 1, OWN_LIST),
    ("add_arrange_invalidated_handler", "uno-element/src/repeater/items_repeater.rs", 1, OWN_LIST),
    ("add_rendering_handler", "uno-element/src/repeater/item_collection_transition_provider.rs", 1, OWN_LIST),
    ("add_rendering_handler", "uno-element/src/repeater/viewport_manager_with_platform_features.rs", 1, OWN_LIST),
    ("add_rendering_handler", "uno-element/src/scrolling/scroll_content_presenter_managed.rs", 4, OWN_LIST),
    ("register_completed_callback", "uno-element/src/layout_transition.rs", 1, FROM_A_TICK),
    ("register_completed_callback", "uno-element/src/tool_tip.rs", 1, FROM_A_TICK),
    ("register_completed_callback", "uno-element/src/transition_target.rs", 1, FROM_A_TICK),
    ("register_completed_callback", "uno-element/src/visual_state_manager.rs", 1, FROM_A_TICK),
];

/// A use of a door of the app.
struct Call {
    line: usize,
    name: String,
    /// The function that contains it, when that is public.
    public_function: Option<String>,
}

/// The identifiers of a line, each with the text before it.
fn words(line: &str) -> impl Iterator<Item = (&str, &str)> {
    line.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
        .map(|word| (&line[..word.as_ptr().addr() - line.as_ptr().addr()], word))
}

fn is_handler_adder(name: &str) -> bool {
    name.strip_prefix("add_").is_some_and(|rest| rest.ends_with("_handler"))
}

fn calls(source: &str) -> Vec<Call> {
    let mut imports = Vec::new();
    let mut code = Vec::new();
    let mut in_import = false;
    for line in source.lines() {
        let line = line.split("//").next().unwrap_or_default();
        if ["use ", "pub use ", "pub(crate) use "].iter().any(|start| line.trim_start().starts_with(start)) {
            imports.push(String::new());
            in_import = true;
        }
        code.push(if in_import { "" } else { line });
        if in_import {
            imports.last_mut().expect("an import").push_str(line);
            in_import = !line.contains(';');
        }
    }
    // A bare name is the door, or a private helper of the file with a similar name.
    let imported = |name: &str| {
        let mut others = imports.iter().filter(|import| !import.contains("event_manager"));
        others.any(|import| words(import).any(|(_, word)| word == name))
    };
    let mut found = Vec::new();
    let mut public_function = None;
    for (index, line) in code.into_iter().enumerate() {
        for (before, word) in words(line) {
            if before.ends_with("fn ") {
                public_function = before.contains("pub ").then(|| word.to_owned());
                continue;
            }
            let reached = || before.ends_with("::") || before.ends_with('.') || imported(word);
            let is_call = match word {
                "add_handler" => before.ends_with("UIElement::"),
                "add_vector_changed" => before.ends_with("ItemCollection::"),
                "add_framework_handler" => false,
                "add_app_handler_record" => true,
                "add_handler_record" => !before.ends_with("event_manager::") && reached(),
                "register_property_changed_callback" => reached(),
                _ => (is_handler_adder(word) || PUBLIC.contains(&word)) && reached(),
            };
            if is_call {
                let (name, public_function) = (word.to_owned(), public_function.clone());
                found.push(Call { line: index + 1, name, public_function });
            }
        }
    }
    found
}

/// The sources of the crates with listeners of the port: the path below `crates`, and the text.
fn sources() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut pending: Vec<PathBuf> = CRATES.iter().map(|name| crates.join(name).join("src")).collect();
    let mut files = Vec::new();
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            pending.extend(std::fs::read_dir(path).unwrap().map(|entry| entry.unwrap().path()));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let file = path.strip_prefix(&crates).unwrap().to_str().unwrap().replace('\\', "/");
            files.push((file, std::fs::read_to_string(&path).unwrap()));
        }
    }
    files
}

#[test]
fn calls_through_the_door_of_the_app_are_known() {
    let mut found: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (file, text) in sources() {
        for call in calls(&text) {
            found.entry((call.name, file.clone())).or_default().push(call.line);
        }
    }
    let mut wrong = Vec::new();
    for (name, file, count, reason) in KNOWN {
        let lines = found.remove(&((*name).to_owned(), (*file).to_owned())).unwrap_or_default();
        if lines.len() != *count {
            wrong.push(format!("{file}: {name} in lines {lines:?}, the list has {count} ({reason})"));
        }
    }
    wrong.extend(found.iter().map(|((name, file), lines)| {
        format!("{file}: {name} in lines {lines:?}, not in the list")
    }));
    assert!(
        wrong.is_empty(),
        "{}\nA listener of the port uses `UIElement::add_framework_handler`, \
         `event_manager::add_handler_record`, `events::add_framework_handler_record` or \
         `register_framework_callback`. Anything else needs a row with a reason in KNOWN.",
        wrong.join("\n"),
    );
}

#[test]
fn the_list_of_public_functions_is_complete() {
    let mut missing = Vec::new();
    for (file, text) in sources() {
        for call in calls(&text) {
            // The other names are public functions themselves.
            let is_door = ["add_handler_record", "add_app_handler_record", "register_property_changed_callback"]
                .contains(&call.name.as_str());
            if let Some(function) = call.public_function.filter(|_| is_door)
                && function != "add_handler"
                && !is_handler_adder(&function)
                && !PUBLIC.contains(&function.as_str())
            {
                missing.push(format!("{file}:{}: {function}", call.line));
            }
        }
    }
    assert!(missing.is_empty(), "public functions that are not in PUBLIC: {missing:?}");
}

#[test]
fn the_search_finds_each_way() {
    let source = "\
use uno_props::events::{self, EventIndex,
    add_handler_record};
use crate::tool_tip::add_opened_handler;
/// See `UIElement::add_handler(`.
pub fn add_thing(element: &Strong<DependencyObject>) -> HandlerToken {
    // events::add_handler_record(element)
    events::add_handler_record(element, event); // UIElement::add_handler(
    let token = add_handler_record(
        element);
    uno_element::UIElement::add_handler(element, event);
    element.register_property_changed_callback(property, changed);
    add_opened_handler(element);
}
fn add_event_handler(group: &DependencyObject) {
    MenuFlyoutItem::add_click_handler(group);
    VisualStateGroup::add_current_state_changed(&group, changed);
    add_event_handler(group);
    crate::event_manager::add_handler_record(group);
    UIElement::add_framework_handler(group);
    events::add_framework_handler_record(group);
    group.register_framework_callback(property);
    Window::add_handler(group);
    unregister_completed_callback(group);
    ItemCollection::add_vector_changed(group);
    ItemCollection::add_framework_vector_changed(group);
}
";
    let found: Vec<_> = calls(source)
        .into_iter()
        .map(|call| (call.line, call.name, call.public_function.is_some()))
        .collect();
    let expected = [
        (7, "add_handler_record", true),
        (8, "add_handler_record", true),
        (10, "add_handler", true),
        (11, "register_property_changed_callback", true),
        (12, "add_opened_handler", true),
        (15, "add_click_handler", false),
        (16, "add_current_state_changed", false),
        (24, "add_vector_changed", false),
    ];
    assert_eq!(found, expected.map(|(line, name, public)| (line, name.to_owned(), public)));

    let of_the_port = "use crate::event_manager::{add_handler_record, remove_handler_record};\n\
                       fn create() { add_handler_record(element); }";
    assert!(calls(of_the_port).is_empty());
}
