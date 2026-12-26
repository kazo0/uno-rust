use crate::{HandlerPage, LOG};
use uno_element::{Page, text_editing::TextBox};
use uno_props::DependencyObject;

#[derive(Default)]
pub struct HandlerPageCode {
    pub title: String,
    pub show_extra: bool,
}

impl HandlerPage {
    pub fn on_bound(&self) {
        LOG.with_borrow_mut(|log| log.push("x:Bind handler"));
    }

    /// Uses everything that a handler can reach while its page is being built.
    pub fn on_checked(&self) {
        LOG.with_borrow_mut(|log| log.push("handler"));
        let page = self.root.upgrade().unwrap();
        self.with_component(&page);
    }

    fn with_component(&self, page: &DependencyObject) {
        let component = Page::component(page)
            .unwrap()
            .downcast::<HandlerPage>()
            .unwrap();
        assert!(std::ptr::eq(&*component, self));
        component.initialize_component();
        component.set_show_extra(true);
        component.set_title("from the handler".into());
        component.update_bindings();
        assert_eq!(TextBox::text(&component.later), "from the handler");
        component.set_show_extra(false);
    }
}
