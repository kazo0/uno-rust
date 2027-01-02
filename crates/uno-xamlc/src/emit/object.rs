//! Emit the folded member walk. A named child is activated into the component field
//! and then populated in document order, so field and namescope share one instance.
use super::{
    ident, markup, resources,
    value::{self, Literal},
};
use crate::CompileError;
use std::collections::BTreeSet;
use uno_base::Strong;
use uno_meta::{
    dynamic_metadata::DYNAMIC_BASE,
    metadata_api::{self, PropertyIndex, TypeIndex},
    tables::*,
};
use uno_props::{DependencyObject, Value};
use uno_xaml::{
    DirectiveKind, SchemaContext,
    markup_extensions::{MarkupArgument, MarkupExtensionValue, parse_markup_extension},
    SourcePos,
    object_writer::{ObjectNode, ValueNode},
    type_registry,
};

fn field_visibility(modifier: Option<&str>) -> Option<&'static str> {
    match modifier {
        None | Some("public" | "Public") => Some("pub "),
        Some("private" | "Private") => Some(""),
        _ => None,
    }
}

pub fn check_directives(
    node: &ObjectNode,
    schema: &SchemaContext,
    entry: bool,
) -> Result<(), CompileError> {
    check_scope(node, schema, entry, None)
}

fn check_scope(
    node: &ObjectNode,
    schema: &SchemaContext,
    entry: bool,
    template: Option<u32>,
) -> Result<(), CompileError> {
    use DirectiveKind::*;
    if entry {
        uno_xaml::front_end::check_not_root(node, schema)?;
    }
    // Distinct XML prefixes can resolve to one property after profile filtering.
    let mut assigned = BTreeSet::new();
    for member in &node.members {
        if template == Some(TYPE_CONTROLTEMPLATE)
            && member
                .values
                .iter()
                .any(|v| matches!(v, ValueNode::Attribute(text,_) if crate::bind::is_binding(text)))
        {
            return Err(schema.error(member.pos, "x:Bind is not supported in a ControlTemplate"));
        }
        if !member.implicit
            && let Some(prop) = member.prop
            && !assigned.insert(prop.0)
        {
            return Err(schema.error(
                member.pos,
                format!("'{}' is set more than once", member.name),
            ));
        }
    }
    for (kind, text, pos) in &node.directives {
        match kind {
            Class | Name | Uid | Key | Compile => {}
            Shared if entry => {}
            FieldModifier if field_visibility(Some(text)).is_some() => {}
            FieldModifier => {
                return Err(schema.error(*pos, "expected public or private x:FieldModifier"));
            }
            Load | DeferLoadStrategy => {}
            Phase => {
                if template != Some(TYPE_DATATEMPLATE) {
                    return Err(schema.error(
                        *pos,
                        "x:Phase outside a DataTemplate is not supported by the compiler yet",
                    ));
                }
                if !matches!(text.trim().parse::<i32>(), Ok(0..)) {
                    return Err(schema.error(*pos, "x:Phase requires a non-negative integer"));
                }
            }
            Shared | Type | Null => {
                return Err(schema.error(
                    *pos,
                    format!("x:{kind:?} is not supported by the compiler yet"),
                ));
            }
        }
    }
    for m in &node.members {
        for v in &m.values {
            if let ValueNode::Object(child) = v {
                if m.implicit
                    && matches!(
                        node.ty.map(|t| t.0),
                        Some(TYPE_CONTROLTEMPLATE | TYPE_DATATEMPLATE | TYPE_ITEMSPANELTEMPLATE)
                    )
                {
                    uno_xaml::front_end::check_not_root(child, schema)?;
                }
                let entry = (m.implicit && resources::is_dictionary(node))
                    || (resources::is_resources(m) && !resources::is_dictionary(child));
                let scope = match node.ty.map(|t| t.0) {
                    Some(
                        ty @ (TYPE_CONTROLTEMPLATE | TYPE_DATATEMPLATE | TYPE_ITEMSPANELTEMPLATE),
                    ) => Some(ty),
                    _ => template,
                };
                check_scope(child, schema, entry, scope)?;
            }
        }
    }
    Ok(())
}

#[derive(Default, PartialEq)]
pub(super) enum Context {
    #[default]
    Page,
    Template,
    Entry,
}

// (qualified x:Class, snake-case member) -> generated component type.
pub(super) type Setters = std::collections::BTreeMap<(String, String), String>;

#[derive(Default)]
pub struct Graph<'a> {
    pub(crate) file: &'a str,
    /// A Fluent theme unit. Its helpers know the file, and no position is passed.
    pub(super) unit: bool,
    /// Where the loader reports a failure of the member that is being emitted.
    pub(super) pos: SourcePos,
    /// Set when a statement can leave the closure of [`Graph::attempt`].
    pub(super) fallible: bool,
    pub(super) context: Context,
    pub(super) target: Option<TypeIndex>,
    /// Named resources that the page has not built yet. A lookup made now cannot find them.
    pub(super) unbuilt: BTreeSet<String>,
    pub(super) root: Option<String>,
    // The current generated ResourceScope, including any captured definition scope.
    pub(super) scope: Option<String>,
    pub(crate) component: Option<(&'a str, &'a crate::code_behind::CodeBehind, &'a str)>,
    pub(super) setters: Option<&'a Setters>,
    pub(crate) item_type: Option<TypeIndex>,
    pub(crate) bindings: Vec<crate::bind::Assignment>,
    pub(crate) elements: std::collections::BTreeMap<String, (TypeIndex, String, SourcePos)>,
    /// Connects the links of the bindings. Runs before the first element is built.
    pub(crate) connect: String,
    /// Runs after the content is built.
    pub(crate) finish: String,
    /// A `Loading="{x:Bind ...}"` handler of the root, which runs after the bindings.
    pub(super) bound_loading: String,
    pub(super) needs_handlers: bool,
    pub(super) replay: bool,
    // Only names registered against the outer page by a deferred builder.
    pub(super) replay_names: Vec<String>,
    // A Page has its own scope even when its content belongs to the outer component.
    inline_page: Option<String>,
    pub fields: String,
    pub init: String,
    pub body: String,
    pub(crate) names: BTreeSet<String>,
    next: usize,
}

pub(crate) fn property(prop: PropertyIndex) -> Option<String> {
    if prop.0 < DYNAMIC_BASE {
        return Some(format!("PropertyIndex({})", prop.0));
    }
    let owner = metadata_api::type_info(metadata_api::declaring_type(prop)?)?;
    let info = metadata_api::property_info(prop)?;
    Some(format!(
        "helpers::property({:?}, {:?})",
        owner.name(),
        info.name()
    ))
}

/// A new object of type `ty`, to ask the runtime about at build time. The nearest static base
/// stands for a type of the compile set. `None` when it cannot be created.
fn sample(ty: TypeIndex) -> Option<Strong<DependencyObject>> {
    let ty = std::iter::once(ty)
        .chain(metadata_api::bases(ty))
        .find(|ty| ty.0 < DYNAMIC_BASE)?;
    uno_element::activate_type(ty).ok()
}

/// What `value` gives the property `prop`, or a collection without one, for the same purpose.
fn sample_value(value: &ValueNode, prop: Option<PropertyIndex>) -> Option<Value> {
    match (value, prop) {
        (ValueNode::Object(child), _) => match value::element_value(child) {
            Ok(Some(value)) => Some(value),
            _ => sample(child.ty?).map(Value::Object),
        },
        (ValueNode::Attribute(text, _) | ValueNode::Text(text, _), None) => {
            Some(Value::Str(text.as_str().into()))
        }
        (ValueNode::Attribute(text, _), Some(prop)) if text.starts_with("{}") => {
            uno_xaml::front_end::convert_attribute(prop, &text[2..], None).ok()
        }
        (ValueNode::Attribute(text, _) | ValueNode::Text(text, _), Some(prop)) => {
            if metadata_api::property_info(prop)?.value_type() == TYPE_INLINECOLLECTION {
                return Some(Value::Object(uno_element::Run::create()));
            }
            uno_xaml::front_end::convert_attribute(prop, text, None).ok()
        }
    }
}

fn value_pos(value: &ValueNode) -> SourcePos {
    match value {
        ValueNode::Attribute(_, pos) | ValueNode::Text(_, pos) => *pos,
        ValueNode::Object(node) => node.pos,
    }
}

/// `<StaticResource/>` and `<ThemeResource/>` as the markup extension they stand for.
fn resource_element(
    node: &ObjectNode,
    schema: &SchemaContext,
) -> Result<MarkupExtensionValue, CompileError> {
    let key = node.attribute("ResourceKey").ok_or_else(|| {
        schema.error(node.pos, format!("{} needs a ResourceKey", node.name))
    })?;
    Ok(MarkupExtensionValue {
        name: node.name.clone(),
        pos: node.pos,
        positional: vec![MarkupArgument::Text(key.into())],
        named: Vec::new(),
    })
}

impl<'a> Graph<'a> {
    pub fn new(file: &'a str) -> Self {
        Self {
            file,
            ..Self::default()
        }
    }

    /// A graph for a function nested in this one.
    pub(super) fn nested(&self) -> Self {
        Self {
            unit: self.unit,
            ..Self::new(self.file)
        }
    }

    /// A call of a helper that reports a failure at the current position.
    pub(super) fn call(&self, name: &str, args: &str) -> String {
        if self.unit {
            return format!("{name}({args})");
        }
        let SourcePos { line, column, .. } = self.pos;
        format!("helpers::resources::{name}({args}, FILE, {line}, {column})")
    }

    /// Puts the statements of `emit` in a closure when one of them can stop half-way, so that a
    /// failure skips the member as a whole and is reported once, as in the loader.
    pub(super) fn attempt<E>(
        &mut self,
        emit: impl FnOnce(&mut Self) -> Result<(), E>,
    ) -> Result<(), E> {
        let start = self.body.len();
        let outer = std::mem::replace(&mut self.fallible, false);
        emit(self)?;
        if std::mem::replace(&mut self.fallible, outer) {
            let inner = self.body.split_off(start);
            self.body.push_str("        helpers::resources::attempt(|| {\n");
            for line in inner.lines() {
                self.body.push_str(&format!("    {line}\n"));
            }
            self.body.push_str("            Some(())\n        });\n");
        }
        Ok(())
    }

    pub(super) fn line(&mut self, code: String) {
        self.body.push_str(&format!("        {code};\n"));
    }

    pub(super) fn variable(&mut self) -> String {
        self.next += 1;
        format!("obj{}", self.next)
    }

    pub(super) fn child(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
    ) -> Result<Literal, CompileError> {
        if super::deferred::is_deferred(node, schema)? {
            return self.stub(node, schema);
        }
        self.eager_child(node, schema)
    }

    pub(super) fn eager_child(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
    ) -> Result<Literal, CompileError> {
        if let Some(lit) = value::element(node).map_err(|m| schema.error(node.pos, m))? {
            return Ok(lit);
        }
        let ty = node
            .ty
            .ok_or_else(|| schema.error(node.pos, "unknown type"))?;
        let var = self.variable();
        if matches!(
            ty.0,
            TYPE_CONTROLTEMPLATE | TYPE_DATATEMPLATE | TYPE_ITEMSPANELTEMPLATE
        ) {
            self.template(node, schema, &var)?;
            return Ok(Literal::object(var));
        }
        if resources::is_dictionary(node) {
            self.dictionary(node, schema, &var)?;
            return Ok(Literal::object(var));
        }
        let activation = if ty.0 < DYNAMIC_BASE {
            if uno_element::find_vtable(ty).is_none() {
                return Err(schema.error(
                    node.pos,
                    format!("cannot create '{}': type is not activatable", node.name),
                ));
            }
            format!("helpers::activate(TypeIndex({}))", ty.0)
        } else {
            let info = metadata_api::type_info(ty)
                .ok_or_else(|| schema.error(node.pos, "unknown component"))?;
            format!("helpers::activate(helpers::type_named({:?}))", info.name())
        };
        // A bare recipe root can return the activation directly.
        if (self.replay || self.context == Context::Template)
            && self.root.is_none()
            && node.members.is_empty()
            && node.directive(DirectiveKind::Name).is_none()
            && node.directive(DirectiveKind::Uid).is_none()
        {
            return Ok(Literal::object(activation));
        }
        let expr = if self.context == Context::Page
            && let Some(name) = node.directive(DirectiveKind::Name)
        {
            let field = ident::snake(name)
                .filter(|s| s != "page")
                .ok_or_else(|| schema.error(node.pos, format!("invalid field name '{name}'")))?;
            let visibility = field_visibility(node.directive(DirectiveKind::FieldModifier))
                .expect("validated x:FieldModifier");
            self.fields.push_str(&format!(
                "    {visibility}{field}: Strong<DependencyObject>,\n"
            ));
            self.init
                .push_str(&format!("        {field}: {activation},\n"));
            format!("self.{field}.clone()")
        } else {
            activation
        };
        self.line(format!("let {var} = {expr}"));
        // Nonvisual storyboards resolve TargetName by walking the timing tree
        // back to the component that declared them.
        if self.context == Context::Page && ty.0 == TYPE_STORYBOARD {
            self.line(format!("{var}.set_parent(Some(&page))"));
        }
        if self.context == Context::Page && ty.0 == TYPE_PAGE {
            let outer = self.inline_page.replace(var.clone());
            self.populate(node, schema, &var)?;
            self.inline_page = outer;
        } else {
            self.populate(node, schema, &var)?;
        }
        Ok(Literal::object(var))
    }

    fn reserve_name(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
        name: &str,
    ) -> Result<String, CompileError> {
        let field = ident::snake(name)
            .ok_or_else(|| schema.error(node.pos, format!("invalid name '{name}'")))?;
        if !self.names.insert(field.clone()) {
            return Err(schema.error(node.pos, format!("duplicate name '{name}'")));
        }
        Ok(field)
    }

    /// Asks a new object of type `ty` whether it takes the item `value` for its property `member`,
    /// or as a collection. A refusal is a build error where the loader reports it. Returns
    /// whether the object could be asked. Theme units leave out what the loader leaves out of
    /// the embedded theme, so they are not asked.
    fn check_item(
        &self,
        ty: TypeIndex,
        member: Option<(PropertyIndex, &str)>,
        value: &ValueNode,
        schema: &SchemaContext,
    ) -> Result<bool, CompileError> {
        if self.unit {
            return Ok(true);
        }
        // Only the class itself knows what a property of a type in the compile set starts with.
        if member.is_some_and(|(prop, _)| prop.0 >= DYNAMIC_BASE) {
            return Ok(false);
        }
        let prop = member.map(|(prop, _)| prop);
        let (Some(object), Some(item)) = (sample(ty), sample_value(value, prop)) else {
            return Ok(false);
        };
        let result = match member {
            Some((prop, name)) => uno_xaml::front_end::add_item(&object, prop, item)
                .map_err(|error| format!("{name}: {error}")),
            None => uno_xaml::front_end::append(&object, &item),
        };
        result
            .map(|()| true)
            .map_err(|error| schema.error(value_pos(value), error))
    }

    /// The error of a new object of type `ty` that refuses `value` for `prop`. `None` when it
    /// takes the value, or when it cannot be asked, as in [`Graph::check_item`].
    fn refusal(
        &self,
        ty: TypeIndex,
        prop: PropertyIndex,
        value: &ValueNode,
        schema: &SchemaContext,
    ) -> Option<String> {
        if self.unit || prop.0 >= DYNAMIC_BASE {
            return None;
        }
        let sample_value = sample_value(value, Some(prop))?;
        // An element compares the target of a Style with its own type, which `sample` can replace.
        if let (ValueNode::Object(node), Value::Object(style)) = (value, &sample_value)
            && node.ty == Some(TypeIndex(TYPE_STYLE))
            && let Some(target) = node.attribute("TargetType")
            && let Ok(target) = resources::type_name(target, schema, node.pos)
            && !metadata_api::is_assignable_from(target, ty)
        {
            uno_styling::Style::set_target_type(style, Some(target)).ok()?;
        }
        let error = sample(ty)?.check_writable(prop, sample_value).err()?;
        Some(format!("{error:?}"))
    }

    /// Adds an item that [`Graph::check_item`] could not ask about.
    fn unchecked_item(&mut self, var: &str, member: Option<(&str, &str)>, item: &str, pos: SourcePos) {
        self.pos = pos;
        let args = format!("&{var}, {}, {item}", markup::item_member(member));
        let call = self.call("add", &args);
        self.line(call);
    }

    pub fn populate(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
        var: &str,
    ) -> Result<(), CompileError> {
        let ty = node
            .ty
            .ok_or_else(|| schema.error(node.pos, "unknown type"))?;
        let inherited_scope = self.scope.clone();
        // Even a component with no names must hide names from the containing page.
        if self.context == Context::Page && self.root.is_none() && ty.0 == TYPE_USERCONTROL {
            self.line(format!("uno_element::ensure_name_scope(&{var})"));
        }
        self.root.get_or_insert_with(|| var.to_owned());
        let inherited_target = self.target;
        let unbuilt = self.unbuilt.clone();
        if ty.0 == TYPE_STYLE {
            self.target = None;
        }
        let explicit = node.directive(DirectiveKind::Name);
        let plain = node.attribute("Name").filter(|s| {
            !s.is_empty() && metadata_api::is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), ty)
        });
        if self.replay
            && self.context == Context::Entry
            && let Some(name) = explicit.or(plain)
        {
            self.reserve_name(node, schema, name)?;
            self.replay_names.push(name.into());
        }
        if self.context != Context::Page {
            if let Some(name) = explicit {
                self.recipe_name(name, node.pos, var);
            }
        } else if let Some(name) = explicit.or(plain) {
            let field = self.reserve_name(node, schema, name)?;
            if let Some(scope) = &self.inline_page
                && scope != var
            {
                self.line(format!("helpers::register_name(&{scope}, {name:?}, &{var})"));
            }
            if explicit.is_some() {
                let source = if var == "page" {
                    "page.clone()".to_owned()
                } else {
                    format!("component.{field}.clone()")
                };
                self.elements.insert(name.into(), (ty, source, node.pos));
                // A root named by the document must not create a strong self-cycle.
                if var == "page" {
                    if field == "page" {
                        return Err(schema.error(node.pos, "reserved field name 'page'"));
                    }
                    let vis = field_visibility(node.directive(DirectiveKind::FieldModifier))
                        .expect("validated x:FieldModifier");
                    self.fields
                        .push_str(&format!("    {vis}{field}: Weak<DependencyObject>,\n"));
                    self.init
                        .push_str(&format!("        {field}: page.downgrade(),\n"));
                }
                self.line(format!("helpers::register_name(&page, {name:?}, &{var})"));
            }
        }
        let mut setter_property = None;
        let mut members: Vec<_> = node.members.iter().collect();
        // The order of `member_rank` in the loader's object_writer.rs.
        members.sort_by_key(|member| {
            !(resources::first(member) || super::events::is_event(ty, member))
        });
        for member in members {
            let Some(prop) = member.prop else {
                if !member.implicit && self.event(ty, member, schema, var)? {
                    continue;
                }
                // Only a scanned string setter on a compiled UserControl may
                // receive an otherwise unresolved literal. DP and event lookup win.
                if ty.0 >= DYNAMIC_BASE
                    && !member.implicit
                    && let [ValueNode::Attribute(value, _)] = member.values.as_slice()
                    && !value.starts_with('{')
                    && let Some(field) = ident::snake(&member.name)
                    && let Some(owner) = metadata_api::type_info(ty)
                    && let Some(class) = self
                        .setters
                        .and_then(|map| map.get(&(owner.name().to_owned(), field.clone())))
                {
                    // The app can put another component on the control.
                    self.line(format!("helpers::report(uno_element::Page::component(&{var}).and_then(|c| c.downcast::<{class}>().ok()).map(|c| c.set_{field}({value:?})).ok_or(\"the control has another component\"), &{var}, format_args!(\"set '{field}' on\"))"));
                    continue;
                }
                if member.implicit && type_registry::is_collection_type(ty) {
                    for v in &member.values {
                        if let ValueNode::Object(child) = v
                            && let Some(TypeIndex(TYPE_STATICRESOURCE | TYPE_THEMERESOURCE)) =
                                child.ty
                        {
                            self.resource_item(&resource_element(child, schema)?, var, None)?;
                            continue;
                        }
                        let item = match v {
                            ValueNode::Object(child) => self.child(child, schema)?.expression(),
                            ValueNode::Text(t, _) | ValueNode::Attribute(t, _) => {
                                format!("uno_props::Value::Str({t:?}.into())")
                            }
                        };
                        if self.check_item(ty, None, v, schema)? {
                            self.line(format!("helpers::append(&{var}, {item})"));
                        } else {
                            self.unchecked_item(var, None, &item, value_pos(v));
                        }
                    }
                    continue;
                }
                let message = if member.implicit {
                    format!("'{}' does not take content", node.name)
                } else {
                    format!("unknown member '{}' on '{}'", member.name, node.name)
                };
                return Err(schema.error(member.pos, message));
            };
            let p = property(prop).ok_or_else(|| schema.error(member.pos, "unknown property"))?;
            let args = format!("&{var}, {p}");
            let target = metadata_api::property_info(prop).map_or(0, |info| info.value_type());
            if target == TYPE_RESOURCEDICTIONARY {
                self.resources(member, schema, &args)?;
                continue;
            }
            if matches!(
                prop.0,
                PROP_STYLE_TARGETTYPE | PROP_SETTER_PROPERTY | PROP_SETTER_TARGET
            ) {
                setter_property = self.style_member(member, schema, var)?;
                continue;
            }
            // `<Grid ColumnDefinitions="*,Auto">` fills the collection of the Grid.
            if matches!(prop.0, PROP_GRID_ROWDEFINITIONS | PROP_GRID_COLUMNDEFINITIONS)
                && metadata_api::is_assignable_from(TypeIndex(TYPE_GRID), ty)
                && let [ValueNode::Attribute(text, pos) | ValueNode::Text(text, pos)] =
                    member.values.as_slice()
                && !text.trim_start().starts_with('{')
            {
                let append = uno_element::Grid::append_definitions_from_string;
                append(&uno_element::Grid::create(), prop, text).map_err(|_| {
                    let name = metadata_api::property_info(prop)
                        .map(|info| info.name().to_owned())
                        .unwrap_or_default();
                    schema.error(*pos, format!("'{text}' is not a valid value for {name}"))
                })?;
                self.line(format!("uno_element::Grid::append_definitions_from_string({args}, {text:?}).expect(\"compiled definitions\")"));
                continue;
            }
            // The collection itself can be supplied as a single property element.
            let whole = match member.values.as_slice() {
                [ValueNode::Object(child)] if target != 0 => child
                    .ty
                    .is_some_and(|ty| metadata_api::is_assignable_from(TypeIndex(target), ty)),
                [ValueNode::Attribute(..) | ValueNode::Text(..)] => {
                    type_registry::takes_collection_text(TypeIndex(target))
                }
                _ => false,
            };
            let collection = member.collection && !whole;
            if prop.0 == PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS {
                let mut groups = Vec::new();
                for v in &member.values {
                    let ValueNode::Object(group) = v else {
                        return Err(schema.error(member.pos, "expected a visual state group"));
                    };
                    let object = self.child(group, schema)?.into_object();
                    if !group.ty.is_some_and(|ty| {
                        metadata_api::is_assignable_from(TypeIndex(TYPE_VISUALSTATEGROUP), ty)
                    }) {
                        let error = uno_props::PropertyError::TypeMismatch;
                        let message = format!("{}: {error:?}", member.name);
                        return Err(schema.error(member.pos, message));
                    }
                    groups.extend(object);
                }
                self.line(format!(
                    "helpers::set_visual_state_groups(&{var}, &[{}])",
                    groups.join(", ")
                ));
                continue;
            }
            if !collection && member.values.len() > 1 {
                return Err(schema.error(
                    member.pos,
                    format!("'{}' is set more than once", member.name),
                ));
            }
            for v in &member.values {
                let lit = match v {
                    ValueNode::Object(child)
                        if matches!(
                            child.ty,
                            Some(TypeIndex(TYPE_STATICRESOURCE | TYPE_THEMERESOURCE))
                        ) =>
                    {
                        let ext = resource_element(child, schema)?;
                        // As in the loader, a ThemeResource applies itself to the property.
                        if collection && child.ty == Some(TypeIndex(TYPE_STATICRESOURCE)) {
                            self.resource_item(&ext, var, Some((&p, &member.name)))?;
                            continue;
                        }
                        self.extension(&ext, schema, var, prop, &args)?;
                        continue;
                    }
                    // The element form of `{Binding}` attaches like the attribute form.
                    // Only Setter.Value holds the Binding object itself.
                    ValueNode::Object(child)
                        if child.ty == Some(TypeIndex(TYPE_BINDING))
                            && prop.0 != PROP_SETTER_VALUE =>
                    {
                        let binding = self
                            .child(child, schema)?
                            .into_object()
                            .ok_or_else(|| schema.error(child.pos, "expected a Binding"))?;
                        self.line(format!(
                            "uno_binding::BindingOperations::set_binding({args}, &{binding})"
                        ));
                        continue;
                    }
                    ValueNode::Object(child) => self.child(child, schema)?,
                    ValueNode::Attribute(text, pos) | ValueNode::Text(text, pos) => {
                        let text = if matches!(v, ValueNode::Attribute(..)) {
                            if crate::bind::is_binding(text) {
                                if self.replay {
                                    return Err(schema.error(*pos, super::deferred::NO_BIND));
                                }
                                if self.item_type.is_some() {
                                    // Capture before the parent consumes the child's strong handle.
                                    let target = format!("target_{}", self.bindings.len());
                                    self.line(format!("let {target} = {var}.downgrade()"));
                                    self.bindings.push(crate::bind::Assignment {
                                        phase: node
                                            .directive(DirectiveKind::Phase)
                                            .map_or(0, |p| {
                                                p.trim().parse().expect("checked phase")
                                            }),
                                        text: text.clone(),
                                        pos: *pos,
                                        target_type: ty,
                                        load_names: Vec::new(),
                                        weak: true,
                                        target,
                                        prop,
                                    });
                                    continue;
                                }
                                if self.context == Context::Template {
                                    return Err(schema.error(
                                        *pos,
                                        "template x:Bind requires a DataTemplate with x:DataType",
                                    ));
                                }
                                if self.component.is_none() || self.context != Context::Page {
                                    return Err(
                                        schema.error(*pos, "x:Bind requires a Page or UserControl")
                                    );
                                }
                                let target = if var == "page" {
                                    "page".to_string()
                                } else if let Some(name) = explicit {
                                    format!(
                                        "component.{}",
                                        ident::snake(name).expect("validated name")
                                    )
                                } else {
                                    // Reacquire unnamed targets on each update without retaining removed children.
                                    let slot = format!("__target_{}", self.bindings.len());
                                    if !self.names.insert(slot.clone()) {
                                        return Err(schema.error(
                                            *pos,
                                            format!("duplicate binding field '{slot}'"),
                                        ));
                                    }
                                    self.fields.push_str(&format!(
                                        "    {slot}: std::cell::OnceCell<Weak<DependencyObject>>,\n"
                                    ));
                                    self.init
                                        .push_str(&format!("        {slot}: Default::default(),\n"));
                                    self.line(format!("let _ = self.{slot}.set({var}.downgrade())"));
                                    format!("component.{slot}.get().and_then(Weak::upgrade)")
                                };
                                self.bindings.push(crate::bind::Assignment {
                                    phase: 0,
                                    text: text.clone(),
                                    pos: *pos,
                                    target_type: ty,
                                    load_names: Vec::new(),
                                    weak: var != "page" && explicit.is_none(),
                                    target,
                                    prop,
                                });
                                continue;
                            }
                            if let Some(extension) =
                                parse_markup_extension(text, *pos).map_err(|mut e| {
                                    e.file = self.file.to_owned();
                                    CompileError::Parse(e)
                                })?
                            {
                                self.extension(&extension, schema, var, prop, &args)?;
                                continue;
                            }
                            text.strip_prefix("{}").unwrap_or(text)
                        } else {
                            text
                        };
                        let navigate_uri = matches!(
                            prop.0,
                            PROP_HYPERLINK_NAVIGATEURI | PROP_HYPERLINKBUTTON_NAVIGATEURI
                        );
                        let bitmap_uri = matches!(
                            prop.0,
                            PROP_BITMAPIMAGE_URISOURCE
                                | PROP_BITMAPICON_URISOURCE
                                | PROP_BITMAPICONSOURCE_URISOURCE
                        );
                        // As in the loader, only attributes and the bitmap URIs can name a string.
                        let ms_resource = !navigate_uri
                            && (bitmap_uri || matches!(v, ValueNode::Attribute(..)))
                            && uno_xaml::front_end::is_ms_resource(text)
                                .map_err(|m| schema.error(*pos, m))?;
                        self.pos = *pos;
                        if target == TYPE_INLINECOLLECTION {
                            Literal::object(format!("helpers::run({text:?})"))
                        } else if navigate_uri {
                            let uri = type_registry::convert_uri(text)
                                .map_err(|m| schema.error(*pos, format!("{}: {m}", member.name)))?
                                .to_string();
                            let owner = if prop.0 == PROP_HYPERLINK_NAVIGATEURI {
                                "text_editing::Hyperlink"
                            } else {
                                "buttons::HyperlinkButton"
                            };
                            self.line(format!("uno_element::{owner}::set_navigate_uri(&{var}, Some(uno_types::Uri::parse({uri:?}).expect(\"compiled URI\")))"));
                            continue;
                        } else if bitmap_uri {
                            let owner = match prop.0 {
                                PROP_BITMAPIMAGE_URISOURCE => "uno_imaging::BitmapImage",
                                PROP_BITMAPICON_URISOURCE => "uno_element::BitmapIcon",
                                _ => "uno_element::BitmapIconSource",
                            };
                            if ms_resource {
                                let uri = self.call(
                                    "checked",
                                    &format!("uno_xaml::front_end::ms_resource_text(&{var}, {text:?})"),
                                );
                                self.line(format!(
                                    "if let Some(uri) = {uri} {{ {owner}::set_uri_source_from_string(&{var}, Some(&uri)); }}"
                                ));
                            } else {
                                self.line(format!(
                                    "{owner}::set_uri_source_from_string(&{var}, Some({text:?}))"
                                ));
                            }
                            continue;
                        } else if ms_resource {
                            let value = self.call(
                                "checked",
                                &format!("uno_xaml::front_end::ms_resource_value({args}, {text:?})"),
                            );
                            let store = self.call("store", &format!("{args}, value"));
                            self.line(format!("if let Some(value) = {value} {{ {store}; }}"));
                            continue;
                        } else {
                            uno_xaml::front_end::check_font_uri(prop, text)
                                .map_err(|m| schema.error(*pos, m))?;
                            let conversion = if prop.0 == PROP_SETTER_VALUE {
                                setter_property.unwrap_or(prop)
                            } else {
                                prop
                            };
                            value::attribute(conversion, text).map_err(|m| schema.error(*pos, m))?
                        }
                    }
                };
                if prop.0 == PROP_SETTER_VALUE {
                    self.setter_value(var, &lit.expression());
                } else if collection
                    && !self.check_item(ty, Some((prop, &member.name)), v, schema)?
                {
                    let member = Some((p.as_str(), member.name.as_str()));
                    self.unchecked_item(var, member, &lit.expression(), value_pos(v));
                } else if self.unit && collection && prop.0 == PROP_STORYBOARD_CHILDREN {
                    let child = lit
                        .into_object()
                        .ok_or_else(|| schema.error(member.pos, "expected a timeline"))?;
                    self.line(format!("helpers::timeline(&{var}, &{child})"));
                } else if collection {
                    self.line(format!("helpers::add_item({args}, {})", lit.expression()));
                } else if let Some(error) = self.refusal(ty, prop, v, schema) {
                    if let ValueNode::Object(child) = v
                        && !matches!(value::element_value(child), Ok(Some(_)))
                    {
                        let message = format!("{}: {error}", member.name);
                        return Err(schema.error(child.pos, message));
                    }
                    // The answer for a literal can differ at run time: a Popup opens when the
                    // app has a root by then.
                    self.pos = value_pos(v);
                    let call = self.call("store", &format!("{args}, {}", lit.expression()));
                    self.line(call);
                } else {
                    self.line(format!("helpers::{}", lit.set(&args)));
                }
            }
        }
        if explicit.is_none()
            && let Some(name) = plain
        {
            if self.context == Context::Page {
                self.line(format!("helpers::register_name(&page, {name:?}, &{var})"));
            } else {
                self.recipe_name(name, node.pos, var);
            }
        }
        if let Some(uid) = node.directive(DirectiveKind::Uid) {
            self.line(format!("helpers::apply_uid(&{var}, {uid:?})"));
        }
        self.scope = inherited_scope;
        self.target = inherited_target;
        self.unbuilt = unbuilt;
        Ok(())
    }
}
