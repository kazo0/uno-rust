//! Port of:
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/EventAssignment.cs
//!   uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/XamlFileGenerator.cs
//! Resolve the event on the declaring type, then validate the method at the assignment.
use super::{ident, object::Graph};
use crate::CompileError;
use uno_meta::{
    metadata_api::{TypeIndex, TypeRef, type_info},
    tables::EventInfo,
};
use uno_xaml::{
    SchemaContext,
    object_writer::{MemberNode, ValueNode},
};

fn resolve(mut ty: TypeIndex, name: &str) -> Option<&'static EventInfo> {
    loop {
        let info = type_info(ty)?;
        if let TypeRef::Static(t) = info
            && let Some(event) = t.events.iter().find(|e| e.name == name)
        {
            return Some(event);
        }
        ty = info.base()?;
    }
}

impl Graph<'_> {
    pub(super) fn event(
        &mut self,
        ty: TypeIndex,
        member: &MemberNode,
        schema: &SchemaContext,
        var: &str,
    ) -> Result<bool, CompileError> {
        let Some(event) = resolve(ty, &member.name) else {
            return Ok(false);
        };
        let error = |message: String| schema.error(member.pos, message);
        let [ValueNode::Attribute(handler, _)] = member.values.as_slice() else {
            return Err(error("expected event handler name".into()));
        };
        let (class, methods) = self
            .component
            .ok_or_else(|| error("event requires a component".into()))?;
        let method =
            ident::snake(handler).ok_or_else(|| error(format!("invalid handler '{handler}'")))?;
        let signature = methods.get(&method).ok_or_else(|| {
            error(format!(
                "missing handler '{handler}' ({method}) in {}.rs",
                self.file
            ))
        })?;
        let args = type_info(TypeIndex(event.args_type));
        let args = args
            .as_ref()
            .and_then(|t| t.name().rsplit('.').next())
            .unwrap_or("RoutedEventArgs");
        let call = match signature.parameters.as_slice() {
            [receiver] if receiver == "&self" && signature.result == "()" => {
                format!("owner.{method}();")
            }
            [receiver, sender, payload]
                if receiver == "&self"
                    && signature.result == "()"
                    && matches!(
                        sender.as_str(),
                        "&DependencyObject" | "&uno_props::DependencyObject"
                    )
                    && ["", "uno_element::", "uno_props::"]
                        .iter()
                        .any(|path| *payload == format!("&mut{path}{args}")) =>
            {
                match args {
                    "RoutedEventArgs" => format!("owner.{method}(_sender, _args);"),
                    "SizeChangedEventArgs" => format!(
                        "if let Some(mut size) = _args.size_changed().copied() {{ owner.{method}(_sender, &mut size); _args.set_size_changed(Some(size)); }}"
                    ),
                    _ => format!(
                        "if let Some(payload) = _args.payload_mut() {{ owner.{method}(_sender, payload); }}"
                    ),
                }
            }
            _ => {
                return Err(error(format!(
                    "wrong signature for '{handler}' at {}.rs:{}:{}: expected (&self) or (&self, sender: &DependencyObject, args: &mut {args})",
                    self.file, signature.pos.line, signature.pos.column
                )));
            }
        };
        let id = event.id;
        let hook = format!("hook_{var}_{id}");
        self.fields
            .push_str(&format!("    {hook}: Option<Weak<DependencyObject>>,\n"));
        self.init
            .push_str(&format!("        {hook}: None,\n"));
        self.line(format!("self.{hook} = Some({var}.downgrade())"));
        self.connect.push_str(&format!(r#"
        extern "C" fn {hook}(ctx: *mut std::ffi::c_void, _sender: &DependencyObject, _args: &mut uno_props::RoutedEventArgs) {{
            if let Some(owner) = helpers::events::owner::<{class}>(ctx as usize) {{
                {call}
            }}
        }}
        if let Some(element) = this.{hook}.as_ref().and_then(Weak::upgrade) {{
            let ctx = helpers::events::insert(std::rc::Rc::downgrade(this) as std::rc::Weak<dyn std::any::Any>);
            uno_element::UIElement::add_handler(&element, uno_props::EventIndex({id}), {hook}, ctx, Some(helpers::events::release), false);
        }}
"#));
        Ok(true)
    }
}

pub(super) fn connection(graph: &Graph<'_>) -> (String, String) {
    if graph.connect.is_empty() {
        (
            String::new(),
            "    uno_element::Page::set_component(page, std::rc::Rc::new(component));".into(),
        )
    } else {
        (
            format!(
                "\n    fn connect(this: &std::rc::Rc<Self>) {{{}    }}\n",
                graph.connect
            ),
            format!(
                "    let component = std::rc::Rc::new(component);\n    uno_element::Page::set_component(page, component.clone());\n    {class}::connect(&component);",
                class = graph.component.expect("event component").0
            ),
        )
    }
}

pub(super) const HELPERS: &str = r#"
pub mod events {
    use std::{any::Any, cell::RefCell, ffi::c_void, rc::{Rc, Weak}};

    thread_local! {
        static SLOTS: RefCell<Vec<Option<Weak<dyn Any>>>> = const { RefCell::new(Vec::new()) };
    }

    pub fn insert(owner: Weak<dyn Any>) -> *mut c_void {
        SLOTS.with_borrow_mut(|slots| {
            let index = slots.iter().position(Option::is_none).unwrap_or(slots.len());
            if index == slots.len() { slots.push(None); }
            slots[index] = Some(owner);
            (index + 1) as *mut c_void
        })
    }

    pub fn owner<T: Any>(id: usize) -> Option<Rc<T>> {
        let owner = SLOTS.with_borrow(|slots| slots.get(id.checked_sub(1)?)?.as_ref()?.upgrade())?;
        owner.downcast().ok()
    }

    pub extern "C" fn release(ctx: *mut c_void) {
        // Thread destruction can drop an element after the table itself.
        let _ = SLOTS.try_with(|slots| {
            slots.borrow_mut()[ctx as usize - 1] = None;
        });
    }

    #[cfg(test)]
    pub fn live_slots() -> usize {
        SLOTS.with_borrow(|slots| slots.iter().flatten().count())
    }
}
"#;
