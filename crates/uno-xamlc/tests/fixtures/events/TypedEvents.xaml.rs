use crate::generated::typed_events::TypedEvents;
use std::cell::RefCell;
use uno_base::Weak;
use uno_element::ContextRequestedEventArgs;
use uno_element::control::DependencyPropertyChangedEventArgs;
use uno_element::dropdowns::combo_box_event_args::ComboBoxTextSubmittedEventArgs;
use uno_element::framework_element::DataContextChangedEventArgs;
use uno_element::text_editing::text_event_args::{
    PasswordBoxPasswordChangingEventArgs, TextCompositionChangedEventArgs,
    TextCompositionEndedEventArgs, TextCompositionStartedEventArgs,
};
use uno_props::DependencyObject;

thread_local! {
    /// What each handler read from its arguments.
    pub static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn hear(entry: String) {
    HEARD.with_borrow_mut(|heard| heard.push(entry));
}

impl TypedEvents {
    pub(crate) fn on_is_enabled_changed(
        &self,
        _: &DependencyObject,
        args: &mut DependencyPropertyChangedEventArgs,
    ) {
        hear(format!(
            "enabled {:?} to {:?}",
            args.old_value(),
            args.new_value()
        ));
    }

    pub(crate) fn on_data_context_changed(
        &self,
        _: &DependencyObject,
        args: &mut DataContextChangedEventArgs,
    ) {
        hear(format!("context {:?}", args.new_value()));
    }

    pub(crate) fn on_text_submitted(
        &self,
        _: &DependencyObject,
        args: &mut ComboBoxTextSubmittedEventArgs,
    ) {
        args.set_handled(args.text() == "No");
        hear(format!("submitted {}", args.text()));
    }

    pub(crate) fn on_password_changing(
        &self,
        _: &DependencyObject,
        args: &mut PasswordBoxPasswordChangingEventArgs,
    ) {
        hear(format!("password {}", args.is_content_changing()));
    }

    pub(crate) fn on_composition_started(
        &self,
        _: &DependencyObject,
        args: &mut TextCompositionStartedEventArgs,
    ) {
        hear(format!("started {} {}", args.start_index(), args.length()));
    }

    pub(crate) fn on_composition_changed(
        &self,
        _: &DependencyObject,
        args: &mut TextCompositionChangedEventArgs,
    ) {
        hear(format!("composed {} {}", args.start_index(), args.length()));
    }

    pub(crate) fn on_composition_ended(
        &self,
        _: &DependencyObject,
        args: &mut TextCompositionEndedEventArgs,
    ) {
        hear(format!("ended {} {}", args.start_index(), args.length()));
    }

    pub(crate) fn on_context_requested(
        &self,
        sender: &DependencyObject,
        args: &mut ContextRequestedEventArgs,
    ) {
        let point = args
            .try_get_position(Weak::from_ref(sender).upgrade().as_ref())
            .expect("a pointer request has a point");
        hear(format!("requested {} {}", point.x, point.y));
    }
}
