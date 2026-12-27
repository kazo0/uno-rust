//! `Control.IsEnabledChanged` and `FrameworkElement.DataContextChanged` (TREE-03, CTRL-01; plan
//! 11-07): how often, in which order and with which arguments they are raised, and what a handler
//! may do. All trees are built from code, without Fluent.
//!
//! Written from:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:1251-1300, 1625-1650, 1838, 6169-6279
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp:814-835
//!   winui@14364e6c src/dxaml/xcp/core/dll/eventmgr.cpp:836-1120, 1741-1760
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkElement_partial.cpp:434-568, 720-869

mod support;

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use support::TestRoot;
use uno_base::Strong;
use uno_element::{
    Border, Button, EventIndex, Panel, RoutedEventArgs, StackPanel, UIElement, UIElementCollection,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_BORDER_CHILD;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

type Element = Strong<DependencyObject>;
type Action = Rc<dyn Fn(&DependencyObject, &mut RoutedEventArgs)>;

thread_local! {
    static ACTIONS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn run_action(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let action = ACTIONS.with_borrow(|actions| actions[ctx as usize].clone());
    action(sender, args);
}

/// Runs `action` as a handler of `event` on `element`.
fn on(
    element: &Element,
    event: u32,
    action: impl Fn(&DependencyObject, &mut RoutedEventArgs) + 'static,
) {
    let index = ACTIONS.with_borrow_mut(|actions| {
        actions.push(Rc::new(action));
        actions.len() - 1
    });
    UIElement::add_handler(element, EventIndex(event), run_action, index as *mut c_void, None, false);
}

/// A window whose content is an empty `StackPanel`.
fn window() -> (TestRoot, Element) {
    let root = TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let page = StackPanel::create();
    root.set_content(&page);
    root.layout().expect("layout");
    (root, page)
}

fn append(parent: &Element, child: &Element) {
    support::append_child(parent, child);
}

fn remove(parent: &Element, child: &Element) {
    let children = Panel::children(parent).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(child.clone())));
}

fn border_with(child: &Element) -> Element {
    let border = Border::create();
    border
        .set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(child.clone()))
        .expect("Border.Child");
    border
}

mod is_enabled_changed {
    use super::*;
    use uno_element::control::DependencyPropertyChangedEventArgs;
    use uno_element::buttons::{ICommand, ICommandFns};
    use uno_element::{ButtonBase, ContentControl, UserControl};
    use uno_meta::metadata_api::TypeIndex;
    use uno_meta::tables::{
        EVENT_CONTROL_ISENABLEDCHANGED, EVENT_FRAMEWORKELEMENT_UNLOADED, PROP_BUTTONBASE_COMMAND,
        PROP_CONTROL_ISENABLED, PROP_USERCONTROL_CONTENT, TYPE_XAMLUICOMMAND,
    };
    use uno_props::ClassVTable;

    const IS_ENABLED: PropertyIndex = PropertyIndex(PROP_CONTROL_ISENABLED);

    /// Name, OldValue, NewValue and `IsEnabled` as the handler reads it.
    type Heard = (&'static str, bool, bool, bool);

    thread_local! {
        static HEARD: RefCell<Vec<Heard>> = const { RefCell::new(Vec::new()) };
        static CAN_EXECUTE: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    }

    fn flag(value: &Value) -> bool {
        match value {
            Value::Bool(value) => *value,
            other => panic!("a bool, not {other:?}"),
        }
    }

    fn is_enabled(control: &DependencyObject) -> bool {
        flag(&control.get_value(IS_ENABLED))
    }

    fn set_enabled(control: &DependencyObject, enabled: bool) {
        control.set_value(IS_ENABLED, Value::Bool(enabled)).expect("IsEnabled");
    }

    fn watch(control: &Element, name: &'static str) {
        on(control, EVENT_CONTROL_ISENABLEDCHANGED, move |sender, args| {
            let args = args.payload::<DependencyPropertyChangedEventArgs>().expect("the arguments");
            assert_eq!(args.property(), IS_ENABLED);
            let heard = (name, flag(args.old_value()), flag(args.new_value()), is_enabled(sender));
            HEARD.with_borrow_mut(|log| log.push(heard));
        });
    }

    /// What was heard, after the dispatcher ran its queue and what the handlers added to it.
    fn heard() -> Vec<Heard> {
        for _ in 0..3 {
            support::drain_posted_work();
        }
        HEARD.take()
    }

    fn disabled(name: &'static str) -> Heard {
        (name, true, false, false)
    }

    fn enabled(name: &'static str) -> Heard {
        (name, false, true, true)
    }

    fn button(parent: &Element, name: &'static str) -> Element {
        let button = Button::create();
        watch(&button, name);
        append(parent, &button);
        button
    }

    /// A UserControl on `page` around a panel, and the panel.
    fn user_control(page: &Element, name: &'static str) -> (Element, Element) {
        let control = UserControl::create();
        watch(&control, name);
        let panel = StackPanel::create();
        control
            .set_value(PropertyIndex(PROP_USERCONTROL_CONTENT), Value::Object(panel.clone()))
            .expect("Content");
        append(page, &control);
        (control, panel)
    }

    #[test]
    fn a_set_raises_once_for_each_change() {
        let (_root, page) = window();
        let button = button(&page, "button");
        set_enabled(&button, true);
        assert_eq!(heard(), [], "the value did not change");
        set_enabled(&button, false);
        set_enabled(&button, false);
        assert_eq!(heard(), [disabled("button")]);
        set_enabled(&button, true);
        assert_eq!(heard(), [enabled("button")]);
        button.clear_value(IS_ENABLED).expect("clear");
        assert_eq!(heard(), [], "the default is the same value");
    }

    /// `CEventManager::Raise` without `fRaiseSync` posts the event (Control.cpp:832,
    /// eventmgr.cpp:888-894), so the code after the set runs before the handler. Each raise keeps
    /// its own values.
    #[test]
    fn the_event_comes_from_the_queue_with_the_values_of_its_change() {
        let (_root, page) = window();
        let button = button(&page, "button");
        set_enabled(&button, false);
        set_enabled(&button, true);
        assert_eq!(HEARD.take(), [], "nothing is raised inside the set");
        assert_eq!(heard(), [("button", true, false, true), ("button", false, true, true)]);
    }

    /// `CoerceIsEnabled` raises for the control, then walks the children from the first to the
    /// last (uielement.cpp:6204-6227, 6258-6271).
    #[test]
    fn a_parent_raises_for_itself_and_then_for_each_enabled_control_below() {
        let (_root, page) = window();
        let (outer, panel) = user_control(&page, "outer");
        button(&panel, "first");
        let own = button(&panel, "own");
        set_enabled(&own, false);
        let (_, inner_panel) = user_control(&panel, "inner");
        button(&inner_panel, "deep");
        let in_border = Button::create();
        watch(&in_border, "in_border");
        append(&panel, &border_with(&in_border));
        button(&panel, "last");
        let _ = heard();

        set_enabled(&outer, false);
        let below = ["outer", "first", "inner", "deep", "in_border", "last"];
        assert_eq!(heard(), below.map(disabled));
        set_enabled(&outer, true);
        assert_eq!(heard(), below.map(enabled));
        set_enabled(&own, true);
        assert_eq!(heard(), [enabled("own")]);
    }

    fn can_execute(_: &Strong<DependencyObject>, _: &Value) -> bool {
        CAN_EXECUTE.get()
    }

    fn execute(_: &Strong<DependencyObject>, _: &Value) {}

    static COMMAND_FNS: ICommandFns = ICommandFns { can_execute, execute };
    static COMMAND_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_XAMLUICOMMAND),
        overrides: Some(&COMMAND_FNS),
        ..ClassVTable::EMPTY
    };

    #[test]
    fn a_command_that_cannot_execute_raises_once() {
        let (_root, page) = window();
        let button = button(&page, "button");
        let command = DependencyObject::new(&COMMAND_VTABLE);
        button
            .set_value(PropertyIndex(PROP_BUTTONBASE_COMMAND), Value::Object(command.clone()))
            .expect("Command");
        assert!(ButtonBase::command(&button).is_some());
        assert_eq!(heard(), []);
        CAN_EXECUTE.set(false);
        ICommand::raise_can_execute_changed(&command);
        ICommand::raise_can_execute_changed(&command);
        assert_eq!(heard(), [disabled("button")]);
        CAN_EXECUTE.set(true);
        ICommand::raise_can_execute_changed(&command);
        assert_eq!(heard(), [enabled("button")]);
    }

    /// Entering: `CUIElement::EnterImpl` coerces (uielement.cpp:1292-1300) before
    /// `AddRequestsInOrder` hands the handlers to the event manager (:1418), so nobody hears it.
    /// Leaving: `LeaveImpl` coerces (:1640-1650) before `RemoveAllEventListeners` (:1838), and the
    /// posted event holds its listener.
    #[test]
    fn entering_a_disabled_parent_is_silent_and_leaving_it_raises() {
        let (root, page) = window();
        let (outer, panel) = user_control(&page, "outer");
        set_enabled(&outer, false);
        let _ = heard();

        let (inner, inner_panel) = {
            let holder = StackPanel::create();
            let (inner, inner_panel) = user_control(&holder, "inner");
            button(&inner_panel, "deep");
            remove(&holder, &inner);
            (inner, inner_panel)
        };
        append(&panel, &inner);
        assert!(!is_enabled(&inner), "coerced by its new parent");
        assert!(!is_enabled(&inner_panel_button(&inner_panel)));
        assert_eq!(heard(), []);

        root.layout().expect("layout");
        root.pump();
        on(&inner, EVENT_FRAMEWORKELEMENT_UNLOADED, |_, _| {
            HEARD.with_borrow_mut(|log| log.push(("unloaded", false, false, false)));
        });
        remove(&panel, &inner);
        assert!(is_enabled(&inner));
        // framework.cpp:2433-2443 posts Unloaded before CUIElement::LeaveImpl coerces.
        assert_eq!(heard(), [("unloaded", false, false, false), enabled("inner"), enabled("deep")]);
    }

    /// The same order (uielement.cpp:1355-1418): values that arrive while a control enters are not
    /// heard, those that arrive later are.
    #[test]
    fn a_binding_that_starts_on_entry_is_silent() {
        use uno_binding::{Binding, set_binding};
        use uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT;
        let (_root, page) = window();
        let set_context = |enabled| {
            page.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), Value::Bool(enabled))
                .expect("DataContext");
        };
        set_context(false);
        let button = Button::create();
        watch(&button, "button");
        set_binding(&button, IS_ENABLED, &Binding::create());
        append(&page, &button);
        assert!(!is_enabled(&button));
        assert_eq!(heard(), []);
        set_context(true);
        assert_eq!(heard(), [enabled("button")]);
    }

    fn inner_panel_button(panel: &Element) -> Element {
        let children = Panel::children(panel).expect("children");
        match UIElementCollection::get_at(&children, 0).expect("a child") {
            Value::Object(child) => child,
            other => panic!("{other:?}"),
        }
    }

    /// The event manager knows only the handlers of elements in the live tree
    /// (eventmgr.cpp:1741-1760, `IsFiringEvents`).
    #[test]
    fn a_control_outside_the_live_tree_raises_nothing() {
        let (_root, page) = window();
        let button = Button::create();
        watch(&button, "button");
        set_enabled(&button, false);
        assert_eq!(heard(), []);
        append(&page, &button);
        assert_eq!(heard(), [], "the value did not change on the way in");
        remove(&page, &button);
        set_enabled(&button, true);
        assert_eq!(heard(), []);
    }

    #[test]
    fn a_handler_may_set_is_enabled_again() {
        let (_root, page) = window();
        let button = button(&page, "button");
        on(&button, EVENT_CONTROL_ISENABLEDCHANGED, |sender, _| {
            if !is_enabled(sender) {
                set_enabled(sender, true);
            }
        });
        set_enabled(&button, false);
        assert_eq!(heard(), [disabled("button"), enabled("button")]);
        assert!(is_enabled(&button));
    }

    /// A handler that always toggles must not hold the thread: each pass of the queue raises what
    /// was queued before it.
    #[test]
    fn a_handler_that_always_toggles_does_not_hang() {
        let (root, page) = window();
        let button = button(&page, "button");
        on(&button, EVENT_CONTROL_ISENABLEDCHANGED, |sender, _| {
            set_enabled(sender, !is_enabled(sender));
        });
        set_enabled(&button, false);
        root.pump();
        let first = HEARD.take().len();
        assert!((1..100).contains(&first), "{first} raises in one pass");
        assert!(root.has_posted_work(), "the next raise waits for the next pass");
    }

    #[test]
    fn a_handler_may_disable_the_parent_or_remove_the_control() {
        let (_root, page) = window();
        let (outer, panel) = user_control(&page, "outer");
        let first = button(&panel, "first");
        button(&panel, "second");
        let parent = outer.downgrade();
        on(&first, EVENT_CONTROL_ISENABLEDCHANGED, move |_, _| {
            set_enabled(&parent.upgrade().expect("alive"), false);
        });
        set_enabled(&first, false);
        assert_eq!(heard(), [disabled("first"), disabled("outer"), disabled("second")]);

        let (_, panel) = user_control(&page, "other");
        let removed = button(&panel, "removed");
        let parent = panel.downgrade();
        on(&removed, EVENT_CONTROL_ISENABLEDCHANGED, move |sender, _| {
            let parent = parent.upgrade().expect("alive");
            let sender = uno_base::Weak::from_ref(sender).upgrade().expect("alive");
            if sender.parent().is_some() {
                remove(&parent, &sender);
            }
        });
        set_enabled(&removed, false);
        assert_eq!(heard(), [disabled("removed")]);
        assert!(!uno_element::is_live(&removed));
    }

    #[test]
    fn a_template_child_hears_its_control() {
        use uno_element::{Control, ControlTemplate, TemplateFactory};
        let (root, page) = window();
        let control = ContentControl::create();
        watch(&control, "control");
        let template = ControlTemplate::create(TemplateFactory::new(|_| {
            let part = Button::create();
            watch(&part, "part");
            part
        }));
        Control::set_template(&control, Some(&template)).expect("Template");
        append(&page, &control);
        root.layout().expect("layout");
        set_enabled(&control, false);
        assert_eq!(heard(), [disabled("control"), disabled("part")]);
    }
}

mod data_context_changed {
    use super::*;
    use std::collections::BTreeMap;

    use uno_binding::{
        BindableObject, Binding, ExternalObjectReference, PropertyChangeFn, SourceError, set_binding,
    };
    use uno_element::framework_element::DataContextChangedEventArgs;
    use uno_element::{
        Canvas, ContentControl, Control, ControlTemplate, ItemCollection, ItemsControl, Popup,
        TemplateFactory, TextBlock, ToolTip, is_live, set_tool_tip,
    };
    use uno_meta::tables::{
        EVENT_FRAMEWORKELEMENT_DATACONTEXTCHANGED, PROP_FRAMEWORKELEMENT_DATACONTEXT,
        PROP_FRAMEWORKELEMENT_TAG,
    };

    const DATA_CONTEXT: PropertyIndex = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    const TAG: PropertyIndex = PropertyIndex(PROP_FRAMEWORKELEMENT_TAG);

    thread_local! {
        /// The name of the element and `NewValue`.
        static HEARD: RefCell<Vec<(&'static str, Value)>> = const { RefCell::new(Vec::new()) };
    }

    fn text(value: &str) -> Value {
        Value::Str(value.into())
    }

    fn set(element: &DependencyObject, value: &str) {
        element.set_value(DATA_CONTEXT, text(value)).expect("DataContext");
    }

    fn data_context(element: &DependencyObject) -> Value {
        element.get_value(DATA_CONTEXT)
    }

    /// Runs `action` as a DataContextChanged handler.
    fn on_changed(
        element: &Element,
        action: impl Fn(&DependencyObject, &mut DataContextChangedEventArgs) + 'static,
    ) {
        on(element, EVENT_FRAMEWORKELEMENT_DATACONTEXTCHANGED, move |sender, args| {
            action(sender, args.payload_mut().expect("the arguments"));
        });
    }

    fn watch(element: &Element, name: &'static str) {
        on_changed(element, move |_, args| {
            HEARD.with_borrow_mut(|log| log.push((name, args.new_value().clone())));
        });
    }

    fn heard() -> Vec<(&'static str, Value)> {
        HEARD.take()
    }

    fn all<const N: usize>(names: [&'static str; N], value: &str) -> Vec<(&'static str, Value)> {
        names.map(|name| (name, text(value))).to_vec()
    }

    fn panel(parent: Option<&Element>, name: &'static str) -> Element {
        let panel = StackPanel::create();
        watch(&panel, name);
        if let Some(parent) = parent {
            append(parent, &panel);
        }
        panel
    }

    /// `top` > (`first` > `first_leaf`, `own` with "own" > `own_leaf`, `last`).
    struct Tree {
        top: Element,
        first: Element,
        first_leaf: Element,
        own: Element,
        last: Element,
    }

    fn tree() -> Tree {
        let top = panel(None, "top");
        let first = panel(Some(&top), "first");
        let first_leaf = panel(Some(&first), "first_leaf");
        let own = panel(Some(&top), "own");
        panel(Some(&own), "own_leaf");
        set(&own, "own");
        let last = panel(Some(&top), "last");
        let _ = heard();
        Tree { top, first, first_leaf, own, last }
    }

    /// An object with one property, as in `new { Name = value }`.
    struct Model(BTreeMap<&'static str, Value>);

    impl BindableObject for Model {
        fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
            Ok(self.0.get(name).cloned())
        }

        fn set(&self, _: &str, _: Value) -> Result<(), SourceError> {
            Err(SourceError::Unsupported)
        }

        fn subscribe(&self, _: &str, _: PropertyChangeFn, _: *mut c_void) -> u64 {
            0
        }

        fn unsubscribe(&self, _: &str, _: u64) {}
    }

    fn model(name: &str) -> Value {
        Value::Object(ExternalObjectReference::wrap(Rc::new(Model(BTreeMap::from([("Name", text(name))])))))
    }

    // ---- a set and its propagation (FrameworkElement_partial.cpp:434-515, 560-568, 783-815) ----

    #[test]
    fn a_set_reaches_the_descendants_without_a_data_context_of_their_own() {
        for live in [false, true] {
            let (_root, page) = window();
            let tree = tree();
            if live {
                append(&page, &tree.top);
                let _ = heard();
            }
            set(&tree.top, "a");
            assert_eq!(heard(), all(["top", "first", "first_leaf", "last"], "a"), "live: {live}");
            set(&tree.top, "a");
            assert_eq!(heard(), [], "the same value, live: {live}");
            set(&tree.own, "b");
            assert_eq!(heard(), all(["own", "own_leaf"], "b"), "live: {live}");
            tree.own.clear_value(DATA_CONTEXT).expect("clear");
            assert_eq!(heard(), all(["own", "own_leaf"], "a"), "live: {live}");
            tree.top.clear_value(DATA_CONTEXT).expect("clear");
            assert_eq!(
                heard(),
                ["top", "first", "first_leaf", "own", "own_leaf", "last"].map(|name| (name, Value::Null)),
                "live: {live}"
            );
        }
    }

    /// `NotifyBindingExpressions` comes before the event (:445-448).
    #[test]
    fn the_bindings_of_the_element_are_evaluated_before_its_event() {
        let (_root, page) = window();
        let leaf = StackPanel::create();
        append(&page, &leaf);
        for element in [&page, &leaf] {
            set_binding(element, TAG, &Binding::create());
            on_changed(element, |sender, args| {
                assert_eq!(&sender.get_value(TAG), args.new_value());
                HEARD.with_borrow_mut(|log| log.push(("read", sender.get_value(TAG))));
            });
        }
        set(&page, "a");
        assert_eq!(heard(), all(["read", "read"], "a"));
    }

    #[test]
    fn a_bound_data_context_is_evaluated_before_its_event() {
        let (_root, page) = window();
        let top = panel(None, "top");
        let bound = panel(Some(&top), "bound");
        panel(Some(&bound), "leaf");
        set_binding(&bound, DATA_CONTEXT, &Binding::with_path("Name"));
        let (first, second) = (model("a"), model("b"));
        top.set_value(DATA_CONTEXT, first.clone()).expect("DataContext");
        let _ = heard();

        append(&page, &top);
        assert_eq!(heard(), [("top", first), ("bound", text("a")), ("leaf", text("a"))], "entry");
        top.set_value(DATA_CONTEXT, second.clone()).expect("DataContext");
        assert_eq!(heard(), [("top", second), ("bound", text("b")), ("leaf", text("b"))], "set");
    }

    // ---- a new parent (FrameworkElement_partial.cpp:797-802, 836-857) ----

    #[test]
    fn only_a_live_parent_raises_whatever_the_value() {
        let (_root, page) = window();
        let holder = StackPanel::create();
        set(&holder, "a");
        let tree = tree();
        append(&holder, &tree.top);
        assert_eq!(data_context(&tree.first_leaf), text("a"));
        assert_eq!(heard(), [], "a parent outside the live tree");
        remove(&holder, &tree.top);
        assert_eq!(heard(), [], "taken away");

        append(&page, &tree.top);
        let null = |name| (name, Value::Null);
        let own = |name| (name, text("own"));
        let expected = [null("top"), null("first"), null("first_leaf"), own("own"), own("own_leaf"), null("last")];
        assert_eq!(heard(), expected, "a live parent, with null and unchanged values");
        remove(&page, &tree.top);
        assert_eq!(heard(), [], "leaving");

        set(&page, "b");
        append(&page, &tree.top);
        let b = |name| (name, text("b"));
        let expected = [b("top"), b("first"), b("first_leaf"), own("own"), own("own_leaf"), b("last")];
        assert_eq!(heard(), expected, "the value and the live tree arrive in one step");
    }

    #[test]
    fn the_content_of_a_window_raises() {
        let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
        let tree = tree();
        set(&tree.top, "a");
        let _ = heard();
        root.set_content(&tree.top);
        let own = |name| (name, text("own"));
        let a = |name| (name, text("a"));
        assert_eq!(heard(), [a("top"), a("first"), a("first_leaf"), own("own"), own("own_leaf"), a("last")]);
    }

    // ---- Handled (FrameworkElement_partial.cpp:493-512) ----

    fn handle(element: &Element) -> Rc<std::cell::Cell<bool>> {
        let handled = Rc::new(std::cell::Cell::new(true));
        let current = Rc::clone(&handled);
        on_changed(element, move |_, args| args.set_handled(current.get()));
        handled
    }

    #[test]
    fn handled_keeps_a_set_from_the_descendants_and_the_tool_tip() {
        let (_root, page) = window();
        let tree = tree();
        append(&page, &tree.top);
        set(&tree.top, "a");
        set_binding(&tree.first, TAG, &Binding::create());
        set_binding(&tree.first_leaf, TAG, &Binding::create());
        let bound = panel(Some(&tree.first), "bound");
        set_binding(&bound, DATA_CONTEXT, &Binding::create());
        let tool_tip = ToolTip::create();
        set_tool_tip(&tree.first, Value::Object(tool_tip.clone())).expect("ToolTip");
        assert_eq!(data_context(&bound), text("a"));
        assert_eq!(data_context(&tool_tip), text("a"));
        let handled = handle(&tree.first);
        let _ = heard();

        set(&tree.top, "b");
        assert_eq!(heard(), all(["top", "first", "last"], "b"));
        assert_eq!(tree.first.get_value(TAG), text("b"), "its own binding");
        assert_eq!(tree.first_leaf.get_value(TAG), text("a"));
        assert_eq!(data_context(&bound), text("a"), "a bound DataContext");
        assert_eq!(data_context(&tool_tip), text("a"));
        assert_eq!(data_context(&tree.first_leaf), text("b"), "the value itself is inherited");

        handled.set(false);
        set(&tree.top, "c");
        // A bound DataContext is evaluated right after its parent's event, before the siblings.
        assert_eq!(heard(), all(["top", "first", "bound", "first_leaf", "last"], "c"));
        assert_eq!(tree.first_leaf.get_value(TAG), text("c"));
        assert_eq!(data_context(&bound), text("c"));
        assert_eq!(data_context(&tool_tip), text("c"));
    }

    #[test]
    fn handled_by_the_element_that_was_set() {
        let (_root, page) = window();
        let tree = tree();
        append(&page, &tree.top);
        let handled = handle(&tree.top);
        let _ = heard();
        set(&tree.top, "a");
        assert_eq!(heard(), all(["top"], "a"));
        handled.set(false);
        set(&tree.top, "b");
        assert_eq!(heard(), all(["top", "first", "first_leaf", "last"], "b"));
    }

    #[test]
    fn handled_on_entry_stops_the_event_and_the_tool_tip() {
        let (_root, page) = window();
        set(&page, "a");
        let tree = tree();
        let tips = [&tree.first, &tree.first_leaf, &tree.last].map(|owner| {
            let tip = ToolTip::create();
            set_tool_tip(owner, Value::Object(tip.clone())).expect("ToolTip");
            tip
        });
        let handled = handle(&tree.first);
        append(&page, &tree.top);
        let own = |name| (name, text("own"));
        let a = |name| (name, text("a"));
        assert_eq!(heard(), [a("top"), a("first"), own("own"), own("own_leaf"), a("last")]);
        assert_eq!(tips.each_ref().map(|tip| data_context(tip)), [Value::Null, Value::Null, text("a")]);

        remove(&page, &tree.top);
        handled.set(false);
        append(&page, &tree.top);
        assert_eq!(heard(), [a("top"), a("first"), a("first_leaf"), own("own"), own("own_leaf"), a("last")]);
        assert_eq!(tips.each_ref().map(|tip| data_context(tip)), [text("a"), text("a"), text("a")]);
    }

    // ---- other kinds of children ----

    #[test]
    fn template_children_and_items_hear_each_change_once() {
        let (root, page) = window();
        let control = ContentControl::create();
        watch(&control, "control");
        let template = ControlTemplate::create(TemplateFactory::new(|_| {
            let part = panel(None, "part");
            panel(Some(&part), "inner");
            part
        }));
        Control::set_template(&control, Some(&template)).expect("Template");
        let items = ItemsControl::create();
        watch(&items, "items");
        for name in ["one", "two"] {
            let item = Button::create();
            watch(&item, name);
            ItemCollection::append(&ItemsControl::items(&items), Value::Object(item));
        }
        append(&page, &control);
        append(&page, &items);
        let _ = heard();
        root.layout().expect("layout");
        let null = |name| (name, Value::Null);
        assert_eq!(heard(), [null("part"), null("inner"), null("one"), null("two")], "realized");
        set(&page, "a");
        assert_eq!(heard(), all(["control", "part", "inner", "items", "one", "two"], "a"));
    }

    #[test]
    fn popup_content_hears_each_open_and_each_change_once() {
        let (_root, page) = window();
        let popup = Popup::create();
        watch(&popup, "popup");
        let content = panel(None, "content");
        panel(Some(&content), "leaf");
        Popup::set_child(&popup, Some(&content)).expect("Child");
        append(&page, &popup);
        set(&page, "a");
        let _ = heard();
        for _ in 0..2 {
            Popup::set_is_open(&popup, true).expect("open");
            assert_eq!(heard(), all(["content", "leaf"], "a"), "opening");
            set(&page, "b");
            assert_eq!(heard(), all(["popup", "content", "leaf"], "b"));
            Popup::set_is_open(&popup, false).expect("close");
            assert_eq!(heard(), []);
            set(&page, "a");
            assert_eq!(heard(), all(["popup"], "a"), "closed content hears the value when it opens");
        }

        let to_close = popup.downgrade();
        on_changed(&content, move |_, _| {
            Popup::set_is_open(&to_close.upgrade().expect("alive"), false).expect("close");
        });
        Popup::set_is_open(&popup, true).expect("open");
        assert!(!Popup::is_open(&popup) && !is_live(&content));
        assert_eq!(heard(), all(["content"], "a"));
    }

    // ---- handlers that change things ----

    /// Runs `action` the first time that `element` hears `value`.
    fn once_on(element: &Element, value: &str, action: impl Fn(&Element) + 'static) {
        let value = text(value);
        let done = std::cell::Cell::new(false);
        on_changed(element, move |sender, args| {
            if args.new_value() == &value && !done.replace(true) {
                action(&uno_base::Weak::from_ref(sender).upgrade().expect("alive"));
            }
        });
    }

    #[test]
    fn a_handler_may_set_the_data_context_again() {
        for live in [false, true] {
            let (_root, page) = window();
            let tree = tree();
            if live {
                append(&page, &tree.top);
            }
            once_on(&tree.top, "a", |top| set(top, "b"));
            once_on(&tree.first, "c", |first| set(first, "d"));
            let own = tree.own.downgrade();
            once_on(&tree.first, "e", move |_| {
                set(&own.upgrade().expect("alive").parent().expect("top"), "f");
            });
            let _ = heard();

            set(&tree.top, "a");
            let mut expected = all(["top"], "a");
            expected.extend(all(["top", "first", "first_leaf", "last"], "b"));
            assert_eq!(heard(), expected, "the element that was set, live: {live}");

            set(&tree.top, "c");
            let mut expected = all(["top", "first"], "c");
            expected.extend(all(["first", "first_leaf"], "d"));
            expected.extend(all(["last"], "c"));
            assert_eq!(heard(), expected, "a descendant, live: {live}");

            tree.first.clear_value(DATA_CONTEXT).expect("clear");
            let _ = heard();
            set(&tree.top, "e");
            let mut expected = all(["top", "first"], "e");
            expected.extend(all(["top", "first", "first_leaf", "last"], "f"));
            assert_eq!(heard(), expected, "an ancestor, live: {live}");
        }
    }

    #[test]
    fn a_handler_may_set_the_data_context_during_the_entry() {
        let (_root, page) = window();
        set(&page, "a");
        let tree = tree();
        once_on(&tree.top, "a", |top| set(top, "b"));
        append(&page, &tree.top);
        let own = |name| (name, text("own"));
        let b = |name| (name, text("b"));
        assert_eq!(
            heard(),
            [("top", text("a")), b("top"), b("first"), b("first_leaf"), b("last"), own("own"), own("own_leaf")],
            "the set has told the others already"
        );
    }

    #[test]
    fn a_handler_may_remove_elements_and_add_children() {
        for entry in [false, true] {
            let (_root, page) = window();
            let tree = tree();
            if !entry {
                append(&page, &tree.top);
            }
            let _ = heard();
            let last = tree.last.downgrade();
            once_on(&tree.first, "a", move |first| {
                let top = first.parent().expect("top");
                remove(&top, &last.upgrade().expect("alive"));
                panel(Some(first), "added");
                remove(&top, first);
            });
            set(&page, "a");
            if entry {
                append(&page, &tree.top);
            }
            let a = |name| (name, text("a"));
            let own = |name| (name, text("own"));
            // `added` entered a live tree, and left it with `first`.
            let expected = match entry {
                false => vec![a("top"), a("first"), a("added")],
                true => vec![a("top"), a("first"), a("added"), own("own"), own("own_leaf")],
            };
            assert_eq!(heard(), expected, "entry: {entry}");
            assert!(is_live(&tree.own) && !is_live(&tree.first) && !is_live(&tree.first_leaf));
            assert!(!is_live(&tree.last));
        }
    }

    #[test]
    fn a_handler_may_remove_the_page_that_enters() {
        let (_root, page) = window();
        set(&page, "a");
        let tree = tree();
        once_on(&tree.top, "a", |top| remove(&top.parent().expect("page"), top));
        append(&page, &tree.top);
        assert_eq!(heard(), all(["top"], "a"));
        assert!([&tree.top, &tree.first, &tree.own, &tree.last].iter().all(|element| !is_live(element)));
    }

    /// An element that a handler moves inside the live tree enters again, and hears it once.
    #[test]
    fn a_handler_may_move_an_element_that_waits_for_its_turn() {
        let (_root, page) = window();
        let target = Canvas::create();
        append(&page, &target);
        set(&page, "a");
        let tree = tree();
        let last = tree.last.clone();
        once_on(&tree.top, "a", move |top| {
            remove(top, &last);
            append(&target, &last);
        });
        append(&page, &tree.top);
        let a = |name| (name, text("a"));
        let own = |name| (name, text("own"));
        assert_eq!(heard(), [a("top"), a("last"), a("first"), a("first_leaf"), own("own"), own("own_leaf")]);
    }

    /// A tooltip follows its owner where the owner hears the change (:497-512), and not when the
    /// owner gets a parent outside the live tree.
    #[test]
    fn a_tool_tip_gets_the_data_context_with_the_event() {
        let (_root, page) = window();
        let holder = StackPanel::create();
        set(&holder, "a");
        let owner = TextBlock::create();
        let tip = ToolTip::create();
        set_tool_tip(&owner, Value::Object(tip.clone())).expect("ToolTip");
        append(&holder, &owner);
        assert_eq!(data_context(&tip), Value::Null);
        append(&page, &holder);
        assert_eq!(data_context(&tip), text("a"), "no handler is needed");
        remove(&holder, &owner);
        assert_eq!(data_context(&tip), text("a"), "leaving does not tell the tooltip");
    }
}
