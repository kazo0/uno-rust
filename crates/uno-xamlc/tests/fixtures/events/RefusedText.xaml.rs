use crate::generated::refused_text::RefusedText;
use uno_element::text_editing::text_box::TextBoxBeforeTextChangingEventArgs;
use uno_props::DependencyObject;

impl RefusedText {
    pub(crate) fn on_before_text_changing(
        &self,
        _: &DependencyObject,
        args: &mut TextBoxBeforeTextChangingEventArgs,
    ) {
        args.set_cancel(true);
    }
}
