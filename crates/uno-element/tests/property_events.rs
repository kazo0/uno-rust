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

    /// What was heard, after the dispatcher ran its queue.
    fn heard() -> Vec<Heard> {
        support::drain_posted_work();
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
        set_enabled(&button, true);
        remove(&page, &button);
        set_enabled(&button, false);
        assert_eq!(heard(), [enabled("button")], "raised before it left");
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
