//! Port of: winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/BoundLoadAssignment.cs
//! Literal deferral mirrors uno-xaml/src/deferred.rs. A local function builds
//! the subtree on demand, with weak ownership of the enclosing namescope.
use super::{
    object::{Context, Graph},
    value::Literal,
};
use crate::CompileError;
use uno_meta::{
    metadata_api::{self, TypeIndex},
    tables::TYPE_FRAMEWORKELEMENT,
};
use uno_xaml::{DirectiveKind, SchemaContext, object_writer::ObjectNode};

/// The bindings are evaluated when the page loads, before a deferred element exists.
pub(super) const NO_BIND: &str = "x:Bind is not supported inside a deferred subtree (x:Load or \
                                  x:DeferLoadStrategy)";

pub(super) fn is_deferred(node: &ObjectNode, schema: &SchemaContext) -> Result<bool, CompileError> {
    let mut lazy = false;
    for (kind, text, pos) in &node.directives {
        let value = text.trim();
        match kind {
            DirectiveKind::DeferLoadStrategy => {
                if value.eq_ignore_ascii_case("lazy") {
                    lazy = true;
                } else if !value.eq_ignore_ascii_case("none") {
                    return Err(schema.error(*pos, "expected Lazy or None for x:DeferLoadStrategy"));
                }
            }
            DirectiveKind::Load => {
                if node.directive(DirectiveKind::Name).is_none() {
                    return Err(schema.error(
                        *pos,
                        "Element must have x:Name attribute specified since it uses x:Load.",
                    ));
                }
                if crate::bind::is_binding(value)
                    && !node.ty.is_some_and(|ty| {
                        metadata_api::is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), ty)
                    })
                {
                    return Err(schema.error(*pos, "bound x:Load requires a FrameworkElement"));
                }
                if value.eq_ignore_ascii_case("false") || crate::bind::is_binding(value) {
                    lazy = true;
                } else if !value.eq_ignore_ascii_case("true") {
                    return Err(
                        schema.error(*pos, format!("'{value}' is not a valid x:Load value"))
                    );
                }
            }
            _ => {}
        }
    }
    Ok(lazy
        && node.ty.is_some_and(|ty| {
            metadata_api::is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), ty)
        }))
}

impl Graph<'_> {
    pub(super) fn stub(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
    ) -> Result<Literal, CompileError> {
        let var = self.variable();
        let function = format!("{var}_deferred");
        let mut recipe = self.nested();
        recipe.replay = true;
        recipe.component = self.component;
        recipe.setters = self.setters;
        recipe.target = self.target;
        recipe.context = if self.context == Context::Template {
            Context::Template
        } else {
            Context::Entry
        };
        recipe.scope = Some("&_recipe.scope".into());
        recipe.line("let _context = ctx.ctx().expect(\"deferred context\").clone()".into());
        recipe.line("let _recipe = _context.downcast_ref::<helpers::Deferred>().expect(\"deferred recipe\")".into());
        let name = node.directive(DirectiveKind::Name);
        if let Some(name) = name {
            recipe.line(format!("_recipe.unregister(ctx, {name:?})"));
        }
        // Skip only this node's deferral. Its descendants may carry their own.
        // Reserve their names at compile time even though registration happens later.
        recipe.names = std::mem::take(&mut self.names);
        let root = recipe
            .eager_child(node, schema)?
            .into_object()
            .ok_or_else(|| schema.error(node.pos, "expected a deferred object"))?;
        self.names = recipe.names;
        self.function(
            &function,
            "ctx: &mut uno_element::TemplateContext",
            "Strong<DependencyObject>",
            &recipe.body,
            &root,
        );
        let handlers = if recipe.needs_handlers {
            format!("Some({})", self.handlers())
        } else {
            "None".into()
        };
        let owner = if self.replay {
            "_recipe.owner.clone()".into()
        } else if self.context == Context::Template {
            "None".into()
        } else if let Some(root) = &self.root {
            format!("Some({root}.downgrade())")
        } else {
            "None".into()
        };
        let scope = self.scope_expr();
        self.line(format!("let {var} = uno_element::element_stub::ElementStub::create_with_builder(uno_element::TemplateFactory::with_context({function}, std::rc::Rc::new(helpers::Deferred {{ owner: {owner}, scope: uno_styling::ResourceScope::clone({scope}), handlers: {handlers} }})))"));
        if let Some(name) = name {
            if self.context == Context::Page {
                self.line(format!("helpers::register_name(&page, {name:?}, &{var})"));
            } else if self.context == Context::Entry && !self.replay {
                let root = self.root.as_ref().unwrap_or(&var);
                self.line(format!("helpers::register_name(&{root}, {name:?}, &{var})"));
            } else {
                self.recipe_name(name, node.pos, &var);
            }
        }
        if let Some((_, text, pos)) = node.directives.iter().find(|(kind, text, _)| {
            *kind == DirectiveKind::Load && crate::bind::is_binding(text.trim())
        }) {
            if self.replay {
                return Err(schema.error(*pos, NO_BIND));
            }
            if self.context != Context::Page || self.component.is_none() {
                return Err(schema.error(*pos, "x:Bind on x:Load requires a Page or UserControl"));
            }
            // Materialization removes the stub from the tree. Retain it so a
            // later false can put it back in exactly the same parent slot. The slot is empty
            // until the stub exists, because a handler can evaluate the bindings before that.
            let slot = format!("__load_{var}");
            if !self.names.insert(slot.clone()) {
                return Err(schema.error(*pos, "duplicate x:Load field"));
            }
            self.fields.push_str(&format!(
                "    {slot}: std::cell::OnceCell<Strong<DependencyObject>>,\n"
            ));
            self.init
                .push_str(&format!("        {slot}: Default::default(),\n"));
            self.line(format!("let _ = self.{slot}.set({var}.clone())"));
            self.bindings.push(crate::bind::Assignment {
                phase: 0,
                text: text.trim().into(),
                pos: *pos,
                prop: metadata_api::PropertyIndex(uno_meta::tables::PROP_ELEMENTSTUB_LOAD),
                target: format!("component.{slot}.get().cloned()"),
                weak: true,
                target_type: TypeIndex(uno_meta::tables::TYPE_ELEMENTSTUB),
                load_names: recipe.replay_names,
            });
        } else if self.replay {
            self.replay_names.extend(recipe.replay_names);
        }
        Ok(Literal::object(var))
    }
}

pub(super) const HELPERS: &str = r#"
pub struct Deferred {
    pub owner: Option<uno_base::Weak<DependencyObject>>,
    pub scope: uno_styling::ResourceScope,
    pub handlers: Option<std::rc::Rc<dyn std::any::Any>>,
}

impl Deferred {
    pub fn register(&self, name: &str, element: &Strong<DependencyObject>) {
        if let Some(root) = self.owner.as_ref().and_then(uno_base::Weak::upgrade) {
            register_name(&root, name, element);
        }
    }

    pub fn unregister(&self, ctx: &uno_element::TemplateContext, name: &str) {
        if let Some(parent) = ctx.templated_parent() {
            uno_props::namescope::TemplateNamescope::new(parent).unregister_name(name);
        } else if let Some(root) = self.owner.as_ref().and_then(uno_base::Weak::upgrade) {
            uno_props::namescope::unregister_name(&root, name);
        }
    }
}
"#;
