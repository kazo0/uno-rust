//! Resource frames mirror the loader's member order. Dictionary entries capture
//! only weak outer frames and recover their owner from LazyContext at lookup time.
use super::object::{Context, Graph, property};
use crate::CompileError;
use std::collections::BTreeSet;
use uno_meta::{
    dynamic_metadata::DYNAMIC_BASE,
    metadata_api::{self, PropertyIndex, TypeIndex},
    tables::*,
};
use uno_xaml::{
    DirectiveKind, SchemaContext, SourcePos,
    markup_extensions::{MarkupArgument, MarkupExtensionValue, parse_markup_extension},
    object_writer::{MemberNode, ObjectNode, ValueNode},
    type_registry,
};

pub(super) fn is_dictionary(node: &ObjectNode) -> bool {
    node.ty
        .is_some_and(|ty| metadata_api::is_assignable_from(TypeIndex(TYPE_RESOURCEDICTIONARY), ty))
}

pub(super) fn is_resources(member: &MemberNode) -> bool {
    member
        .prop
        .and_then(metadata_api::property_info)
        .is_some_and(|i| i.value_type() == TYPE_RESOURCEDICTIONARY)
}

pub(super) fn first(member: &MemberNode) -> bool {
    is_resources(member)
        || matches!(
            member.prop,
            Some(PropertyIndex(
                PROP_STYLE_TARGETTYPE | PROP_SETTER_PROPERTY | PROP_SETTER_TARGET
            ))
        )
}

/// Populate both new standalone dictionaries and existing Source targets.
pub(super) fn emit(
    root: &ObjectNode,
    schema: &SchemaContext,
    setup: &str,
    file: &str,
) -> Result<String, CompileError> {
    let mut graph = Graph::new(file);
    graph.dictionary_body(root, schema, "dictionary")?;
    let mut code = String::from("use uno_base::Strong;\nuse uno_props::DependencyObject;\n");
    for (token, import) in [
        ("helpers::", "super::helpers"),
        ("PropertyIndex(", "uno_meta::metadata_api::PropertyIndex"),
        ("TypeIndex(", "uno_meta::metadata_api::TypeIndex"),
    ] {
        if graph.body.contains(token) {
            code.push_str(&format!("use {import};\n"));
        }
    }
    code.push_str(
        r#"
pub fn build() -> Strong<DependencyObject> {
    let obj = uno_styling::ResourceDictionary::create();
    populate(&obj);
    obj
}

pub(super) fn populate(target: &Strong<DependencyObject>) {
    let dictionary = target.clone();
"#,
    );
    for line in setup.lines().chain(graph.body.lines()) {
        code.push_str(line.strip_prefix("    ").unwrap_or(line));
        code.push('\n');
    }
    code.push_str("}\n");
    Ok(code)
}

fn entry_key(node: &ObjectNode, schema: &SchemaContext) -> Result<String, CompileError> {
    if let Some(key) = node
        .directive(DirectiveKind::Key)
        .or_else(|| node.directive(DirectiveKind::Name))
    {
        return Ok(format!("uno_styling::ResourceKey::string({key:?})"));
    }
    let implicit = match node.ty.map(|ty| ty.0) {
        Some(TYPE_STYLE) => node.attribute("TargetType"),
        Some(TYPE_DATATEMPLATE) => node
            .attribute("DataType")
            .or_else(|| node.attribute("x:DataType")),
        Some(TYPE_STATICRESOURCE | TYPE_THEMERESOURCE) | None => {
            return Err(schema.error(
                node.pos,
                format!("'{}' in a resource dictionary needs an x:Key", node.name),
            ));
        }
        _ => None,
    };
    let ty = if let Some(name) = implicit {
        type_name(name, schema, node.pos)?
    } else {
        node.ty.expect("resolved resource")
    };
    Ok(format!(
        "uno_styling::ResourceKey::type_key({})",
        type_expr(ty)
    ))
}

pub(super) fn type_name(
    text: &str,
    schema: &SchemaContext,
    pos: SourcePos,
) -> Result<TypeIndex, CompileError> {
    let ext = parse_markup_extension(text, pos).map_err(|e| schema.error(pos, e.to_string()))?;
    let name = match &ext {
        Some(e) if e.local_name() == "Type" => argument(e, "TypeName", schema)?,
        _ => text,
    };
    schema
        .resolve_type_name(name)
        .ok_or_else(|| schema.error(pos, format!("unknown type '{name}'")))
}

pub(super) fn type_expr(ty: TypeIndex) -> String {
    if ty.0 < DYNAMIC_BASE {
        format!("TypeIndex({})", ty.0)
    } else {
        format!(
            "helpers::type_named({:?})",
            metadata_api::type_info(ty).expect("resolved type").name()
        )
    }
}

fn argument<'a>(
    e: &'a MarkupExtensionValue,
    key: &str,
    schema: &SchemaContext,
) -> Result<&'a str, CompileError> {
    match e.argument(key, 0) {
        Some(MarkupArgument::Text(s)) if !s.is_empty() => Ok(s),
        _ => Err(schema.error(e.pos, format!("{} needs a {key}", e.name))),
    }
}

impl Graph<'_> {
    pub(super) fn function(
        &mut self,
        name: &str,
        parameter: &str,
        result: &str,
        body: &str,
        value: &str,
    ) {
        self.body
            .push_str(&format!("        fn {name}({parameter}) -> {result} {{\n"));
        for line in body.lines() {
            self.body.push_str(&format!("    {line}\n"));
        }
        self.body
            .push_str(&format!("            {value}\n        }}\n"));
    }

    pub(super) fn resolve(&self, schema: &SchemaContext, name: &str) -> Option<PropertyIndex> {
        let name = name.trim().trim_start_matches('(').trim_end_matches(')');
        match name.rsplit_once('.') {
            Some((owner, prop)) => {
                type_registry::resolve_property(schema.resolve_type_name(owner)?, prop)
            }
            None => type_registry::resolve_property(self.target?, name),
        }
    }

    pub(super) fn style_member(
        &mut self,
        member: &MemberNode,
        schema: &SchemaContext,
        var: &str,
    ) -> Result<Option<PropertyIndex>, CompileError> {
        let [ValueNode::Text(text, _) | ValueNode::Attribute(text, _)] = member.values.as_slice()
        else {
            return Err(schema.error(member.pos, "expected a single text value"));
        };
        match member.prop.map(|p| p.0) {
            Some(PROP_STYLE_TARGETTYPE) => {
                let ty = type_name(text, schema, member.pos)?;
                self.target = Some(ty);
                self.line(format!("uno_styling::Style::set_target_type(&{var}, Some({})).expect(\"style target\")",type_expr(ty)));
            }
            Some(PROP_SETTER_PROPERTY) => {
                let prop = self.resolve(schema, text).ok_or_else(|| {
                    schema.error(member.pos, format!("Setter.Property: unknown property '{text}'"))
                })?;
                self.line(format!("uno_styling::Setter::set_property(&{var}, Some({})).expect(\"setter property\")",property(prop).expect("resolved property")));
                return Ok(Some(prop));
            }
            _ => self.line(format!("uno_styling::Setter::set_target(&{var}, Some(uno_props::Value::Str({text:?}.into()))).expect(\"setter target\")")),
        }
        Ok(None)
    }

    pub(super) fn assign(&mut self, var: &str, prop: PropertyIndex, args: &str, value: &str) {
        if prop.0 == PROP_SETTER_VALUE {
            self.line(format!(
                "uno_styling::Setter::set_value(&{var}, {value}).expect(\"setter value\")"
            ));
        } else {
            self.line(format!("helpers::resources::assign({args}, {value})"));
        }
    }

    pub(super) fn scope_expr(&self) -> String {
        self.scope.clone().unwrap_or_else(|| match self.context {
            Context::Template => "ctx.resource_scope()".into(),
            Context::Entry => "_scope".into(),
            Context::Page => "&uno_styling::ResourceScope::empty()".into(),
        })
    }

    pub(super) fn resources(
        &mut self,
        member: &MemberNode,
        schema: &SchemaContext,
        args: &str,
    ) -> Result<(), CompileError> {
        let dict = self.variable();
        if let [ValueNode::Object(child)] = member.values.as_slice()
            && is_dictionary(child)
        {
            self.dictionary(child, schema, &dict)?;
        } else {
            self.line(format!(
                "let {dict} = uno_styling::ResourceDictionary::create()"
            ));
            self.entries(&dict, member, schema, &mut BTreeSet::new())?;
        }
        self.line(format!("helpers::set_object({args}, {dict}.clone())"));
        self.push_scope(&dict);
        Ok(())
    }

    fn push_scope(&mut self, dict: &str) {
        self.line(format!(
            "let _{dict}_scope = helpers::resources::nested(&{dict}, {})",
            self.scope_expr()
        ));
        self.scope = Some(format!("&_{dict}_scope"));
    }

    pub(super) fn dictionary(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
        dict: &str,
    ) -> Result<(), CompileError> {
        let ty = node.ty.expect("dictionary type");
        if ty.0 != TYPE_RESOURCEDICTIONARY {
            self.line(format!("let {dict} = helpers::activate({})", type_expr(ty)));
        } else {
            self.line(format!(
                "let {dict} = uno_styling::ResourceDictionary::create()"
            ));
        }
        self.dictionary_body(node, schema, dict)
    }

    pub(super) fn stamp(&mut self, node: &ObjectNode, var: &str) {
        // The scanner points to '<'. Uno stamps the first character of the name.
        let location = format!("{}#L{}:{}", self.file, node.pos.line, node.pos.column + 1);
        self.line(format!(
            "uno_styling::resource_resolver::stamp_source(&{var}, {location:?})"
        ));
    }

    pub(super) fn dictionary_body(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
        dict: &str,
    ) -> Result<(), CompileError> {
        if node.attribute("Source").is_none() {
            self.stamp(node, dict);
        }
        let mut keys = BTreeSet::new();
        for member in &node.members {
            match member.prop.map(|p| p.0) {
                Some(PROP_RESOURCEDICTIONARY_SOURCE) => {
                    if node.members.len() != 1 {
                        return Err(schema.error(
                            member.pos,
                            "dictionary URIs cannot be combined with inline entries",
                        ));
                    }
                    let source = node
                        .attribute("Source")
                        .ok_or_else(|| schema.error(member.pos, "expected Source URI"))?;
                    let source = if let Some(ext) = parse_markup_extension(source, member.pos)
                        .map_err(|e| schema.error(member.pos, e.message))?
                    {
                        let call = self
                            .provide_value(&ext, schema, dict, member.prop)
                            .map_err(|e| schema.error(member.pos, e.to_string()))?;
                        format!(
                            "if let Some(uno_props::Value::Str(uri)) = {call} {{ helpers::resources::source(&{dict}, {:?}, &uri); }}",
                            self.file
                        )
                    } else {
                        format!(
                            "helpers::resources::source(&{dict}, {:?}, {source:?})",
                            self.file
                        )
                    };
                    self.line(source);
                }
                Some(
                    kind @ (PROP_RESOURCEDICTIONARY_MERGEDDICTIONARIES
                    | PROP_RESOURCEDICTIONARY_THEMEDICTIONARIES),
                ) => {
                    let old = self.scope.clone();
                    self.push_scope(dict);
                    for value in &member.values {
                        let ValueNode::Object(child) = value else {
                            return Err(schema.error(member.pos, "expected a ResourceDictionary"));
                        };
                        if !is_dictionary(child) {
                            return Err(schema.error(child.pos, "expected a ResourceDictionary"));
                        }
                        let nested = self.variable();
                        if kind == PROP_RESOURCEDICTIONARY_THEMEDICTIONARIES
                            && child.ty != Some(TypeIndex(TYPE_RESOURCEDICTIONARY))
                            && child.members.is_empty()
                        {
                            let key = child.directive(DirectiveKind::Key).ok_or_else(|| {
                                schema.error(child.pos, "a theme dictionary needs an x:Key")
                            })?;
                            let mut lazy = Graph::new(self.file);
                            lazy.dictionary(child, schema, &nested)?;
                            self.function(
                                &format!("{nested}_theme"),
                                "_: &uno_styling::LazyContext",
                                "uno_props::Value",
                                &lazy.body,
                                &format!("uno_props::Value::Object({nested})"),
                            );
                            self.line(format!("assert!(uno_styling::ResourceDictionary::add_theme_dictionary_lazy(&{dict}, {key:?}, {nested}_theme))"));
                            continue;
                        }
                        self.dictionary(child, schema, &nested)?;
                        if kind == PROP_RESOURCEDICTIONARY_THEMEDICTIONARIES {
                            let key = child.directive(DirectiveKind::Key).ok_or_else(|| {
                                schema.error(child.pos, "a theme dictionary needs an x:Key")
                            })?;
                            self.line(format!("uno_styling::ResourceDictionary::add_theme_dictionary(&{dict}, {key:?}, {nested}).expect(\"theme dictionary\")"));
                        } else {
                            self.line(format!("uno_styling::ResourceDictionary::merge(&{dict}, &{nested}).expect(\"merged dictionary\")"));
                        }
                    }
                    self.scope = old;
                }
                _ if member.implicit => self.entries(dict, member, schema, &mut keys)?,
                Some(id) if id >= DYNAMIC_BASE => {
                    // A code-defined dictionary can also declare ordinary properties.
                    let single = ObjectNode {
                        ty: node.ty,
                        name: node.name.clone(),
                        pos: node.pos,
                        directives: Vec::new(),
                        members: vec![member.clone()],
                    };
                    self.populate(&single, schema, dict)?;
                }
                _ => {
                    return Err(schema.error(
                        member.pos,
                        format!("unknown dictionary member '{}'", member.name),
                    ));
                }
            }
        }
        Ok(())
    }

    fn entries(
        &mut self,
        dict: &str,
        member: &MemberNode,
        schema: &SchemaContext,
        keys: &mut BTreeSet<String>,
    ) -> Result<(), CompileError> {
        for value in &member.values {
            let ValueNode::Object(entry) = value else {
                return Err(
                    schema.error(member.pos, "a resource dictionary takes elements, not text")
                );
            };
            self.entry(dict, entry, schema, keys)?;
        }
        Ok(())
    }

    fn entry(
        &mut self,
        dict: &str,
        node: &ObjectNode,
        schema: &SchemaContext,
        keys: &mut BTreeSet<String>,
    ) -> Result<(), CompileError> {
        let key = entry_key(node, schema)?;
        if !keys.insert(key.clone()) {
            return Err(schema.error(node.pos, format!("duplicate resource key '{key}'")));
        }
        let mut entry = Graph::new(self.file);
        entry.component = self.component;
        entry.context = Context::Entry;
        let theme_alias = node.ty == Some(TypeIndex(TYPE_THEMERESOURCE));
        let value = if theme_alias || node.ty == Some(TypeIndex(TYPE_STATICRESOURCE)) {
            let name = node
                .attribute("ResourceKey")
                .filter(|k| !k.is_empty())
                .ok_or_else(|| {
                    schema.error(node.pos, format!("{} needs a ResourceKey", node.name))
                })?;
            format!("helpers::resources::alias(_ctx, _scope, {name:?})")
        } else {
            entry.child(node, schema)?.expression()
        };
        let name = format!("{}_entry", self.variable());
        self.function(
            &name,
            "_ctx: &uno_styling::LazyContext, _scope: &uno_styling::ResourceScope",
            "uno_props::Value",
            &entry.body,
            &value,
        );
        let insert = if theme_alias
            || node
                .directive(DirectiveKind::Shared)
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"))
        {
            "insert_not_shared_with_context"
        } else {
            "insert_lazy_with_context"
        };
        let context = if entry.needs_handlers {
            let handlers = self.handlers();
            format!(
                "helpers::resources::entry_with_owner({}, {name}, Some({handlers}))",
                self.scope_expr()
            )
        } else {
            format!("helpers::resources::entry({}, {name})", self.scope_expr())
        };
        self.line(format!("uno_styling::ResourceDictionary::{insert}(&{dict}, {key}, helpers::resources::build, {context})"));
        Ok(())
    }
}

// Shared generated code keeps the lazy-entry context and lookup policy out of each recipe.
pub(super) const HELPERS: &str = r#"
pub mod resources {
    use super::*;
    use uno_base::Weak;
    use uno_styling::{LazyContext, ResourceKey, ResourceScope, framework_theming};

    pub fn source(dict: &Strong<DependencyObject>, file: &str, source: &str) {
        use uno_styling::ResourceDictionary;
        let base = uno_types::Uri::parse(&format!("ms-resource:///Files/{file}")).expect("compiled path");
        let uri = if source.starts_with('/') {
            format!("ms-resource:///Files/{}", source.trim_start_matches('/'))
        } else {
            base.combine(source).expect("dictionary URI").to_string()
        };
        ResourceDictionary::set_source(dict, &uri).expect("package URI");
        ResourceDictionary::load_source(dict).expect("compiled dictionary");
    }

    pub fn assign(obj: &DependencyObject, prop: PropertyIndex, value: Value) {
        super::set(obj, prop, value);
    }

    pub fn lookup(obj: &DependencyObject, key: &str, scope: &ResourceScope) -> Option<Value> {
        let theme = match uno_props::effective_theme(obj) {
            uno_props::Theme::None => framework_theming::effective_base_theme(),
            theme => theme,
        };
        uno_styling::lookup_with_scope(obj, Some(scope), &ResourceKey::string(key), theme, framework_theming::high_contrast())
    }

    pub fn nested(dict: &Strong<DependencyObject>, outer: &ResourceScope) -> ResourceScope {
        ResourceScope::from_dictionaries(std::iter::once(dict.clone()).chain(outer.dictionaries().iter().cloned()).collect())
    }

    pub fn alias(ctx: &LazyContext, scope: &ResourceScope, name: &str) -> Value {
        use uno_styling::ResourceDictionary;
        let key = ResourceKey::string(name);
        let lookup = |dict: &Strong<DependencyObject>| ResourceDictionary::lookup(dict, &key, ctx.theme(), ctx.high_contrast());
        framework_theming::system_resource(name)
            .or_else(|| scope.dictionaries().iter().skip(usize::from(&key == ctx.key())).find_map(lookup))
            .or_else(|| uno_styling::application_resources().as_ref().and_then(lookup))
            .or_else(|| framework_theming::built_in_system_resource(name, ctx.theme(), ctx.high_contrast()))
            .unwrap_or(Value::Null)
    }

    type Create = fn(&LazyContext, &ResourceScope) -> Value;

    struct Entry {
        outer: Vec<Weak<DependencyObject>>,
        create: Create,
        owner: Option<std::rc::Rc<dyn std::any::Any>>,
        active: std::cell::Cell<bool>,
    }

    pub fn entry(scope: &ResourceScope, create: Create) -> std::rc::Rc<dyn std::any::Any> {
        entry_with_owner(scope, create, None)
    }

    pub fn owner(ctx: &LazyContext) -> std::rc::Rc<dyn std::any::Any> {
        ctx.ctx().and_then(|c| c.downcast_ref::<Entry>()).and_then(|e| e.owner.clone()).expect("entry owner")
    }

    pub fn entry_with_owner(scope: &ResourceScope, create: Create, owner: Option<std::rc::Rc<dyn std::any::Any>>) -> std::rc::Rc<dyn std::any::Any> {
        std::rc::Rc::new(Entry {
            owner,
            outer: scope.dictionaries().iter().map(Strong::downgrade).collect(),
            create,
            active: std::cell::Cell::new(false),
        })
    }

    pub fn build(ctx: &LazyContext) -> Value {
        let entry = ctx.ctx().and_then(|c| c.downcast_ref::<Entry>()).expect("compiled entry");
        if entry.active.replace(true) {
            return Value::Null;
        }
        let scope = ResourceScope::from_dictionaries(std::iter::once(ctx.dictionary().clone())
            .chain(entry.outer.iter().filter_map(Weak::upgrade)).collect());
        let value = (entry.create)(ctx, &scope);
        entry.active.set(false);
        value
    }
}
"#;
