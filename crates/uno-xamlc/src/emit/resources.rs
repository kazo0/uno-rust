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

impl crate::theme::Unit {
    pub(crate) fn helpers() -> String {
        [include_str!("helpers.rs.in"), HELPERS, super::deferred::HELPERS, r#"
// The bytes themselves, not a pointer to a separate anonymous string, must
// live under the unit's DATA symbol in the linker map.
macro_rules! unit_data {
    ($($text:literal,)+) => {
        const TEXT: &str = concat!($($text),+);
        const LENGTHS: &[usize] = &[$($text.len()),+];
        static DATA: ([u8; TEXT.len()], [usize; LENGTHS.len() + 1]) = {
            let mut offsets = [0; LENGTHS.len() + 1];
            let mut i = 0;
            while i < LENGTHS.len() {
                offsets[i+1] = offsets[i] + LENGTHS[i];
                i += 1;
            }
            (*TEXT.as_bytes().first_chunk().unwrap(), offsets)
        };
        fn data(i: usize) -> &'static str {
            std::str::from_utf8(&DATA.0[DATA.1[i]..DATA.1[i+1]]).expect("compiled UTF-8")
        }
    };
}
pub(super) use unit_data;

// The corpus is fixed and its keys are tested, so a report names the key and the file only.
macro_rules! unit_reports {
    ($path:literal) => {
        #[allow(dead_code)]
        fn assign(obj: &DependencyObject, prop: uno_meta::metadata_api::PropertyIndex, value: uno_props::Value) {
            helpers::resources::assign(obj, prop, value, $path, 0, 0);
        }
        #[allow(dead_code)]
        fn static_resource(obj: &DependencyObject, prop: uno_meta::metadata_api::PropertyIndex, key: &str, scope: &uno_styling::ResourceScope) {
            helpers::resources::static_resource(obj, prop, key, scope, $path, 0, 0);
        }
        #[allow(dead_code)]
        fn alias(ctx: &uno_styling::LazyContext, scope: &uno_styling::ResourceScope, key: &str) -> uno_props::Value {
            helpers::resources::alias(ctx, scope, key, $path, 0, 0)
        }
        #[allow(dead_code)]
        fn template_name(ctx: &mut uno_element::TemplateContext, name: &str, obj: &Strong<DependencyObject>) {
            helpers::resources::template_name(ctx, name, obj, $path, 0, 0);
        }
    };
}
pub(super) use unit_reports;

pub fn timeline(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    // Some projected theme animations have no timing state yet. The writer
    // cannot attach those objects to a storyboard either.
    if uno_anim::timeline::is_timeline(child) {
        report(uno_element::Storyboard::add_child(parent, child), parent, format_args!("add a timeline to"));
    }
}

// A system setting may be absent at installation time. As in the loader,
// the live expression must still be attached so a later setting can resolve it.
pub fn theme_resource(obj: &DependencyObject, prop: PropertyIndex, key: &str, base: uno_props::BaseSource, scope: Option<&uno_styling::ResourceScope>) {
    uno_styling::set_theme_resource_with_scope(obj, prop, key, base, scope);
    assert!(obj.expression(prop).is_some(), "theme expression");
}

pub fn binding(extension: uno_xaml::MarkupExtensionValue, scope: &uno_styling::ResourceScope, target: &Strong<DependencyObject>, property: Option<PropertyIndex>) -> Option<Value> {
    let mut context = uno_xaml::MarkupContext::new(target.clone(), property);
    context.resource_scope = Some(scope.clone());
    match uno_xaml::resolve_markup_extension(&extension, &mut context) {
        Ok(value) => value,
        Err(uno_props::MarkupExtensionError::UnresolvedResource(_)) => None,
        Err(error) => {
            report(Err(error), target, format_args!("resolve a Binding for"));
            None
        }
    }
}

fn theme(root: &Strong<DependencyObject>, key: &str) -> Strong<DependencyObject> {
    use uno_styling::ResourceDictionary;
    ResourceDictionary::theme_dictionary(root, key).unwrap_or_else(|| {
        let dict = ResourceDictionary::create();
        add_theme_dictionary(root, key, dict.clone());
        dict
    })
}

// MergedDictionary.RemoveAncestorNodesWithKey, followed by replacement
// in the dictionary's own map. Factories capture the generic root weakly.
pub fn insert(root: &Strong<DependencyObject>, variant: Option<&str>, key: uno_styling::ResourceKey,
    create: fn(&uno_styling::LazyContext, &uno_styling::ResourceScope) -> Value, shared: bool) {
    use uno_styling::{ResourceDictionary, ResourceScope};
    let mut outer = ResourceScope::empty();
    let nested;
    let dict = if let Some(name) = variant {
        ResourceDictionary::remove(root, &key);
        outer = resources::nested(root, &outer);
        nested = theme(root, name);
        &nested
    } else {
        root
    };
    let add = if shared { ResourceDictionary::insert_lazy_with_context } else { ResourceDictionary::insert_not_shared_with_context };
    add(dict, key, resources::build, resources::entry(&outer, create));
}
"#].concat()
    }

    // Only entries surviving the embedded loader's permissive schema
    // can provide a key to the reachability graph.
    pub(crate) fn prepared(
        node: &ObjectNode,
        schema: &SchemaContext,
    ) -> Result<Option<ObjectNode>, CompileError> {
        if missing(node, schema) {
            return Ok(None);
        }
        let mut node = node.clone();
        normalize_targets(&mut node, schema)?;
        if node.ty == Some(TypeIndex(TYPE_STYLE))
            && node
                .directive(DirectiveKind::Key)
                .or_else(|| node.directive(DirectiveKind::Name))
                .is_none()
            && node
                .attribute("TargetType")
                .is_some_and(|name| schema.resolve_type_name(name).is_none())
        {
            return Ok(None);
        }
        uno_xaml::front_end::validate(&node, schema)?;
        prepare(&mut node, schema, None, false);
        super::object::check_directives(&node, schema, true)?;
        Ok(Some(node))
    }

    pub(crate) fn emit(
        &mut self,
        file: &str,
        node: &ObjectNode,
        theme: Option<&str>,
        schema: &SchemaContext,
    ) -> Result<bool, CompileError> {
        let Some(mut node) = Self::prepared(node, schema)? else {
            return Ok(false);
        };
        let mut graph = Graph::new(file);
        graph.unit = true;
        let mut bindings = Vec::new();
        lower_bindings(&mut node, file, schema, false, &mut bindings)?;
        graph.entry(
            Destination::Fluent(theme),
            &node,
            schema,
            &mut BTreeSet::new(),
        )?;
        for (slot, expression) in bindings {
            let call = format!("uno_styling::resource_resolver::custom_resource({slot:?}, ");
            if graph.body.matches(&call).count() != 1 {
                return Err(schema.error(node.pos, "expected one compiled binding target"));
            }
            graph.body = graph.body.replacen(&call, &expression, 1);
        }
        self.body.push_str("    {\n");
        let mut lines = graph.body.lines().peekable();
        while let Some(line) = lines.next() {
            let code = line.trim_start();
            let indent = &line[..line.len() - code.len()];
            if let Some((name, expr)) = code.strip_prefix("let ").and_then(|s| s.split_once(" = "))
                && expr.starts_with("helpers::activate(")
                && lines.next_if(|s| s.trim() == name).is_some()
            {
                self.body.push_str(indent);
                self.body.push_str(expr.trim_end_matches(';'));
            } else {
                self.body.push_str(line);
            }
            self.body.push('\n');
        }
        self.body.push_str("    }\n");
        Ok(true)
    }
}

// The theme crate has no direct dependency on uno-binding. Validate with the
// page emitter, then use the value-provider slot to apply the already-parsed
// arguments through the shared extension API. No runtime parser or object writer.
fn lower_bindings(
    node: &mut ObjectNode,
    file: &str,
    schema: &SchemaContext,
    template: bool,
    bindings: &mut Vec<(String, String)>,
) -> Result<(), CompileError> {
    let template = template
        || matches!(
            node.ty.map(|t| t.0),
            Some(TYPE_CONTROLTEMPLATE | TYPE_DATATEMPLATE | TYPE_ITEMSPANELTEMPLATE)
        );
    for member in &mut node.members {
        let nested_template = template && !is_resources(member);
        for value in &mut member.values {
            if let ValueNode::Object(child) = value {
                lower_bindings(child, file, schema, nested_template, bindings)?;
            } else if let ValueNode::Attribute(text, pos) = value
                && let Some(prop) = member.prop
                && let Ok(Some(ext)) = parse_markup_extension(text, *pos)
                && ext.name == "Binding"
            {
                Graph::new(file).extension(&ext, schema, "target", prop, "target")?;
                let slot = format!("\u{1}binding{}", bindings.len());
                let scope = if template {
                    "ctx.resource_scope()"
                } else {
                    "_scope"
                };
                bindings.push((
                    slot.clone(),
                    format!("helpers::binding({}, {scope}, ", extension_expr(&ext)),
                ));
                *text = format!("{{CustomResource {slot}}}");
            }
        }
    }
    Ok(())
}

fn extension_expr(ext: &MarkupExtensionValue) -> String {
    let arg = |a: &MarkupArgument| match a {
        MarkupArgument::Text(s) => format!("uno_xaml::MarkupArgument::Text({s:?}.into())"),
        MarkupArgument::Extension(e) => {
            format!("uno_xaml::MarkupArgument::Extension({})", extension_expr(e))
        }
    };
    let positional = ext
        .positional
        .iter()
        .map(arg)
        .collect::<Vec<_>>()
        .join(", ");
    let named = ext
        .named
        .iter()
        .map(|(k, v)| format!("({k:?}.into(), {})", arg(v)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "uno_xaml::MarkupExtensionValue {{ name: {:?}.into(), positional: vec![{positional}], named: vec![{named}], pos: uno_xaml::{:?} }}",
        ext.name, ext.pos
    )
}

fn missing(node: &ObjectNode, schema: &SchemaContext) -> bool {
    node.ty.is_none() && schema.namespace(node.prefix()) != uno_xaml::namespace::XamlNamespace::Xaml
}

// Resolve the spelling before deciding whether a style's implicit key
// names an unported type. A malformed extension is never a missing type.
fn normalize_targets(node: &mut ObjectNode, schema: &SchemaContext) -> Result<(), CompileError> {
    for member in &mut node.members {
        for value in &mut member.values {
            match value {
                ValueNode::Object(child) if !missing(child, schema) => {
                    normalize_targets(child, schema)?
                }
                ValueNode::Attribute(text, pos) if member.name == "TargetType" => {
                    if let Some(ext) = parse_markup_extension(text, *pos)
                        .map_err(|e| schema.error(*pos, e.message))?
                    {
                        if ext.local_name() != "Type" {
                            return Err(schema.error(*pos, "expected a type name or x:Type"));
                        }
                        *text = argument(&ext, "TypeName", schema)?.to_owned();
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn unported_class(node: &ObjectNode) -> bool {
    node.ty.is_some_and(|ty| {
        metadata_api::type_info(ty).is_some_and(|info| info.kind() == TypeKind::Class)
            && uno_element::find_vtable(ty).is_none()
            && !matches!(
                ty.0,
                TYPE_STATICRESOURCE | TYPE_THEMERESOURCE | TYPE_IMAGESOURCE
            )
    })
}

// Match the embedded loader's member-level treatment of missing API surface
// (object_writer::{apply_member, member_value, replay_template_ir}). A keyed
// style remains present even if its TargetType isn't ported.
fn prepare(
    node: &mut ObjectNode,
    schema: &SchemaContext,
    inherited: Option<TypeIndex>,
    in_template: bool,
) {
    let template = matches!(
        node.ty.map(|t| t.0),
        Some(TYPE_CONTROLTEMPLATE | TYPE_DATATEMPLATE | TYPE_ITEMSPANELTEMPLATE)
    );
    let target = node
        .attribute("TargetType")
        .map(|s| schema.resolve_type_name(s))
        .unwrap_or(inherited);
    let mut graph = Graph::new("");
    graph.target = target;
    node.members.retain_mut(|member| {
        // The loader has no IList adapter for TransitionCollection. Retain
        // the activated collection and setter, just as its member walk does.
        if node.ty == Some(TypeIndex(TYPE_TRANSITIONCOLLECTION)) && member.implicit {
            return false;
        }
        if member.name == "TargetType" && target.is_none() {
            return false;
        }
        // Vector3 has metadata but no StructValue representation. The writer
        // leaves this property unset. Only accept syntactically valid vectors.
        if member.prop == Some(PropertyIndex(PROP_UIELEMENT_TRANSLATION))
            && let [ValueNode::Attribute(text, _)] = member.values.as_slice()
            && text.split(',').count() == 3
            && text.split(',').all(|v| v.trim().parse::<f32>().is_ok())
        {
            return false;
        }
        if !template && !member.implicit && member.prop.is_none() {
            return false;
        }
        member.values.retain_mut(|value| {
            if let ValueNode::Attribute(text, pos) = value
                && let Ok(Some(ext)) = parse_markup_extension(text, *pos)
                && ext.name == "TemplateBinding"
                && let Some(MarkupArgument::Text(name)) = ext.argument("Property", 0)
                && graph.resolve(schema, name).is_none()
            {
                return false;
            }
            let ValueNode::Object(child) = value else {
                return true;
            };
            if missing(child, schema) || unported_class(child) {
                if template || (in_template && missing(child, schema) && member.prop.is_some()) {
                    child.ty = Some(TypeIndex(if template {
                        TYPE_BORDER
                    } else {
                        TYPE_CONTENTCONTROL
                    }));
                    child.members.clear();
                    child
                        .directives
                        .retain(|(kind, ..)| !template && *kind == DirectiveKind::Name);
                    return true;
                }
                return false;
            }
            if child.ty == Some(TypeIndex(TYPE_CONTROLTEMPLATE))
                && child
                    .attribute("TargetType")
                    .is_some_and(|s| schema.resolve_type_name(s).is_none())
            {
                return false;
            }
            if child.ty == Some(TypeIndex(TYPE_STYLE))
                && child.directive(DirectiveKind::Key).is_none()
                && child
                    .attribute("TargetType")
                    .is_some_and(|s| schema.resolve_type_name(s).is_none())
            {
                return false;
            }
            if child.ty == Some(TypeIndex(TYPE_SETTER))
                && let Some(name) = child.attribute("Property")
                && graph.resolve(schema, name).is_none()
            {
                return false;
            }
            prepare(child, schema, target, in_template || template);
            true
        });
        !member.values.is_empty()
    });
}

enum Destination<'a> {
    Dictionary(&'a str),
    Fluent(Option<&'a str>),
}

pub(crate) fn is_dictionary(node: &ObjectNode) -> bool {
    node.ty
        .is_some_and(|ty| metadata_api::is_assignable_from(TypeIndex(TYPE_RESOURCEDICTIONARY), ty))
}

pub(crate) fn is_resources(member: &MemberNode) -> bool {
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

fn key_text(entry: &ObjectNode) -> Option<&str> {
    entry
        .directive(DirectiveKind::Key)
        .or_else(|| entry.directive(DirectiveKind::Name))
}

/// Whether the dictionary content in `member` can have an entry `key`. A Source can hold any.
fn may_define(member: &MemberNode, key: &str) -> bool {
    member.values.iter().any(|value| match value {
        ValueNode::Object(child) if is_dictionary(child) => {
            child.attribute("Source").is_some()
                || child.members.iter().any(|member| may_define(member, key))
        }
        ValueNode::Object(child) => key_text(child) == Some(key),
        _ => false,
    })
}

fn entry_key(node: &ObjectNode, schema: &SchemaContext) -> Result<String, CompileError> {
    if let Some(key) = key_text(node) {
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
                self.line(format!("helpers::set_target_type(&{var}, {})", type_expr(ty)));
            }
            Some(PROP_SETTER_PROPERTY) => {
                let prop = self.resolve(schema, text).ok_or_else(|| {
                    schema.error(member.pos, format!("Setter.Property: unknown property '{text}'"))
                })?;
                self.line(format!(
                    "helpers::set_setter_property(&{var}, {})",
                    property(prop).expect("resolved property")
                ));
                return Ok(Some(prop));
            }
            _ => self.line(format!("helpers::set_setter_target(&{var}, {text:?})")),
        }
        Ok(None)
    }

    pub(super) fn setter_value(&mut self, var: &str, value: &str) {
        self.line(format!("helpers::set_setter_value(&{var}, {value})"));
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
        // A lookup from here on finds the nearer key.
        self.unbuilt.retain(|key| !may_define(member, key));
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
                    // D-20: only an opted-out dictionary can reach the runtime loader.
                    let load = if crate::coverage::opted_out(node) {
                        "load_source"
                    } else {
                        "source"
                    };
                    self.pos = member.pos;
                    if let Some(ext) = parse_markup_extension(source, member.pos)
                        .map_err(|e| schema.error(member.pos, e.message))?
                    {
                        self.attempt(|graph| {
                            let value = graph.provide_value(&ext, schema, dict, member.prop)?;
                            let load = graph.call(load, &format!("&{dict}, &uri"));
                            graph.line(format!(
                                "if let Some(uno_props::Value::Str(uri)) = {value} {{ {load}; }}"
                            ));
                            Ok::<_, uno_props::MarkupExtensionError>(())
                        })
                        .map_err(|e| schema.error(member.pos, e.to_string()))?;
                    } else {
                        let load = self.call(load, &format!("&{dict}, {source:?}"));
                        self.line(load);
                    }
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
                            let mut lazy = self.nested();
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
                            self.line(format!("helpers::add_theme_dictionary(&{dict}, {key:?}, {nested})"));
                        } else {
                            self.line(format!("helpers::merge(&{dict}, &{nested})"));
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
        // Register lazy entries first so a field initializer can reference a
        // lexically later key. Shared named objects on a visual component are
        // constructed once, in the same field as an ordinary named child.
        let mut named = Vec::new();
        for value in &member.values {
            let ValueNode::Object(entry) = value else {
                return Err(
                    schema.error(member.pos, "a resource dictionary takes elements, not text")
                );
            };
            if self.context == Context::Page
                && self.component.is_some()
                && entry.directive(DirectiveKind::Name).is_some()
                && !entry.directive(DirectiveKind::Shared).is_some_and(|v| v.trim().eq_ignore_ascii_case("false"))
            {
                named.push(entry);
            } else {
                self.entry(Destination::Dictionary(dict), entry, schema, keys)?;
            }
        }
        if !named.is_empty() {
            let scope = format!("&helpers::resources::nested(&{dict}, {})", self.scope_expr());
            let outer = self.scope.replace(scope);
            let unbuilt = self.unbuilt.clone();
            self.unbuilt.extend(named.iter().filter_map(|entry| key_text(entry)).map(str::to_owned));
            for entry in named {
                let key = entry_key(entry, schema)?;
                if !keys.insert(key.clone()) {
                    return Err(schema.error(entry.pos, format!("duplicate resource key '{key}'")));
                }
                let value = self.child(entry, schema)?.expression();
                self.line(format!("uno_styling::ResourceDictionary::insert(&{dict}, {key}, {value})"));
                if let Some(key) = key_text(entry) {
                    self.unbuilt.remove(key);
                }
            }
            self.scope = outer;
            self.unbuilt = unbuilt;
        }
        Ok(())
    }

    fn entry(
        &mut self,
        destination: Destination<'_>,
        node: &ObjectNode,
        schema: &SchemaContext,
        keys: &mut BTreeSet<String>,
    ) -> Result<(), CompileError> {
        let key = entry_key(node, schema)?;
        if !keys.insert(key.clone()) {
            return Err(schema.error(node.pos, format!("duplicate resource key '{key}'")));
        }
        let mut entry = self.nested();
        entry.component = self.component;
        entry.setters = self.setters;
        entry.context = Context::Entry;
        let theme_alias = node.ty == Some(TypeIndex(TYPE_THEMERESOURCE));
        let value = if matches!(destination, Destination::Fluent(_))
            && unported_class(node)
            && node.members.is_empty()
        {
            // Metadata-only classes (ThemeShadow) are kept as lazy entries.
            // Like materialize_entry, failed activation yields a null value.
            format!(
                "uno_element::activate_type({}).map(uno_props::Value::Object).unwrap_or(uno_props::Value::Null)",
                type_expr(node.ty.unwrap())
            )
        } else if theme_alias || node.ty == Some(TypeIndex(TYPE_STATICRESOURCE)) {
            let name = node
                .attribute("ResourceKey")
                .filter(|k| !k.is_empty())
                .ok_or_else(|| {
                    schema.error(node.pos, format!("{} needs a ResourceKey", node.name))
                })?;
            entry.pos = node.pos;
            entry.call("alias", &format!("_ctx, _scope, {name:?}"))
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
        let not_shared = theme_alias
            || node
                .directive(DirectiveKind::Shared)
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"));
        let dict = match destination {
            Destination::Dictionary(dict) => dict,
            Destination::Fluent(theme) => {
                self.line(format!(
                    "helpers::insert(root, {theme:?}, {key}, {name}, {})",
                    !not_shared
                ));
                return Ok(());
            }
        };
        let insert = if not_shared {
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
    use uno_props::MarkupExtensionError;
    use uno_props::diagnostics::{self, DiagnosticKind, XamlPosition};
    use uno_styling::{LazyContext, ResourceDictionary, ResourceKey, ResourceScope, framework_theming};

    type Loaded = Result<Value, uno_styling::ResourceDictionaryError>;

    /// Loads a dictionary of the compile set. A Source from a markup extension is not checked at
    /// build time, so a file that was not compiled is reported here and never parsed.
    pub fn source(dict: &Strong<DependencyObject>, source: &str, file: &str, line: u32, column: u32) {
        load(dict, "ms-resource:///Files/", source, ResourceDictionary::load_compiled_source, file, line, column);
    }

    /// Loads a dictionary marked xamlc:Compile="False", through the runtime loader if need be.
    pub fn load_source(dict: &Strong<DependencyObject>, source: &str, file: &str, line: u32, column: u32) {
        uno_xaml::install_styling_loader();
        load(dict, "ms-appx:///", source, ResourceDictionary::load_source, file, line, column);
    }

    fn load(dict: &Strong<DependencyObject>, package: &str, source: &str, read: fn(&DependencyObject) -> Loaded,
        file: &str, line: u32, column: u32) {
        let base = uno_types::Uri::parse(&format!("{package}{file}")).expect("compiled path");
        let uri = match source.strip_prefix('/') {
            Some(path) => Ok(format!("{package}{}", path.trim_start_matches('/'))),
            None => base.combine(source).map(|uri| uri.to_string()).map_err(|e| e.to_string()),
        };
        let loaded = uri.and_then(|uri| ResourceDictionary::set_source(dict, &uri)
            .and_then(|_| read(dict)).map_err(|e| e.to_string()));
        if let Err(error) = loaded {
            uno_xaml::report_deferred_error(file, line, column, format!("Source '{source}': {error}"));
        }
    }

    // The activation of a compiled page cannot return an error. The functions below record a
    // failure at its place in the XAML and leave the property as it was.

    /// Runs the statements of a member that a failure must skip as a whole.
    pub fn attempt(member: impl FnOnce() -> Option<()>) {
        let _ = member();
    }

    pub fn checked<T>(result: Result<T, String>, file: &str, line: u32, column: u32) -> Option<T> {
        result.map_err(|error| uno_xaml::report_deferred_error(file, line, column, error)).ok()
    }

    fn invalid(message: String) -> String {
        MarkupExtensionError::InvalidArgument(message).to_string()
    }

    fn missing(obj: &DependencyObject, prop: Option<PropertyIndex>, key: &str, file: &str, line: u32, column: u32) {
        let error = MarkupExtensionError::UnresolvedResource(key.into()).to_string();
        diagnostics::record_positioned(DiagnosticKind::ResourceUnresolved, obj, prop, key, &error, position(file, line, column));
        uno_xaml::report_deferred_error(file, line, column, error);
    }

    // Only strict mode reads the position.
    fn position(file: &str, line: u32, column: u32) -> Option<XamlPosition> {
        diagnostics::strict().then(|| XamlPosition { file: file.into(), line, column })
    }

    // Resources and extensions can supply strings to typed properties (for example
    // KeySpline and KeyTime). Apply the same conversion as member_value_at.
    fn convert(prop: PropertyIndex, value: Value) -> Result<Value, String> {
        match value {
            Value::Str(text) => uno_xaml::front_end::convert_attribute(prop, &text, None),
            value => Ok(value),
        }
    }

    pub fn assign(obj: &DependencyObject, prop: PropertyIndex, value: Value, file: &str, line: u32, column: u32) {
        if let Some(value) = checked(convert(prop, value), file, line, column) {
            store(obj, prop, value, file, line, column);
        }
    }

    pub fn store(obj: &DependencyObject, prop: PropertyIndex, value: Value, file: &str, line: u32, column: u32) {
        let result = if prop.0 == uno_meta::tables::PROP_SETTER_VALUE {
            uno_styling::Setter::set_value(obj, value).map_err(|e| format!("{e:?}"))
        } else {
            obj.set_value(prop, value).map_err(|e| format!("{e:?}"))
        };
        checked(result.map_err(|error| {
            let name = uno_meta::metadata_api::property_info(prop).map(|p| p.name().to_owned()).unwrap_or_default();
            format!("{name}: {error}")
        }), file, line, column);
    }

    pub fn static_resource(obj: &DependencyObject, prop: PropertyIndex, key: &str, scope: &ResourceScope,
        file: &str, line: u32, column: u32) {
        match lookup(obj, key, scope) {
            Some(value) => assign(obj, prop, value, file, line, column),
            None => missing(obj, Some(prop), key, file, line, column),
        }
    }

    /// The property that an item is for, and its name in the XAML. `None`: the object is the
    /// collection itself.
    type Member<'a> = Option<(PropertyIndex, &'a str)>;

    /// Adds an item that the build could not check.
    pub fn add(obj: &Strong<DependencyObject>, member: Member, item: Value, file: &str, line: u32, column: u32) {
        let result = match member {
            Some((prop, name)) => uno_xaml::front_end::add_item(obj, prop, item).map_err(|e| format!("{name}: {e}")),
            None => uno_xaml::front_end::append(obj, &item),
        };
        checked(result, file, line, column);
    }

    /// A `<StaticResource/>` element among the items of a collection.
    pub fn static_item(obj: &Strong<DependencyObject>, member: Member, key: &str, scope: &ResourceScope,
        file: &str, line: u32, column: u32) {
        let prop = member.map(|(prop, _)| prop);
        let Some(value) = lookup(obj, key, scope) else {
            return missing(obj, prop, key, file, line, column);
        };
        let value = prop.map_or(Ok(value.clone()), |prop| convert(prop, value));
        if let Some(value) = checked(value, file, line, column) {
            add(obj, member, value, file, line, column);
        }
    }

    pub fn resolve(obj: &DependencyObject, key: &str, scope: &ResourceScope, file: &str, line: u32, column: u32) -> Option<Value> {
        let value = lookup(obj, key, scope);
        if value.is_none() {
            missing(obj, None, key, file, line, column);
        }
        value
    }

    pub fn theme_resource(obj: &DependencyObject, prop: PropertyIndex, key: &str, scope: &ResourceScope,
        file: &str, line: u32, column: u32) -> Option<()> {
        // The strict record comes from the lookup itself.
        let found = diagnostics::with_position(position(file, line, column), || {
            uno_styling::set_theme_resource_with_scope(obj, prop, key, uno_props::BaseSource::Local, Some(scope))
        });
        if !found {
            uno_styling::clear_theme_resource(obj, prop);
            let error = MarkupExtensionError::UnresolvedResource(key.into());
            uno_xaml::report_deferred_error(file, line, column, error.to_string());
        }
        found.then_some(())
    }

    /// Sets a property of a Binding or a markup extension.
    pub fn argument(obj: &DependencyObject, prop: PropertyIndex, value: Value, name: &str,
        file: &str, line: u32, column: u32) -> Option<()> {
        let result = convert(prop, value)
            .and_then(|value| obj.set_value(prop, value).map_err(|e| format!("{e:?}")))
            .map_err(|error| invalid(format!("{name}: {error}")));
        checked(result, file, line, column)
    }

    type Provided = Result<Option<Value>, MarkupExtensionError>;

    pub fn provided(value: Provided, file: &str, line: u32, column: u32) -> Option<Value> {
        checked(value.map_err(|error| error.to_string()), file, line, column)?
    }

    /// The value of a nested extension. An argument cannot do without one.
    pub fn required(value: Provided, name: &str, file: &str, line: u32, column: u32) -> Option<Value> {
        let value = value.map_err(|error| error.to_string())
            .and_then(|value| value.ok_or_else(|| invalid(format!("{name} provides no value"))));
        checked(value, file, line, column)
    }

    /// `x:Name` in a template. Its scope refuses a name that the markup repeats, or that a handler
    /// has taken by building the same template again.
    pub fn template_name(ctx: &mut uno_element::TemplateContext, name: &str, obj: &Strong<DependencyObject>,
        file: &str, line: u32, column: u32) {
        set_name(obj, name);
        checked(ctx.register_name(name, obj).map_err(|error| format!("x:Name '{name}': {error:?}")), file, line, column);
    }

    /// The source of a TemplateBinding in a template without a TargetType.
    pub fn template_source(ctx: &uno_element::TemplateContext, name: &str, file: &str, line: u32, column: u32) -> Option<PropertyIndex> {
        let source = match ctx.templated_parent() {
            Some(parent) => uno_xaml::type_registry::resolve_property(parent.type_index(), name)
                .ok_or_else(|| invalid(format!("TemplateBinding: unknown property '{name}'"))),
            None => Err(MarkupExtensionError::NotInTemplate.to_string()),
        };
        checked(source, file, line, column)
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

    pub fn alias(ctx: &LazyContext, scope: &ResourceScope, name: &str, file: &str, line: u32, column: u32) -> Value {
        let key = ResourceKey::string(name);
        let lookup = |dict: &Strong<DependencyObject>| ResourceDictionary::lookup(dict, &key, ctx.theme(), ctx.high_contrast());
        framework_theming::system_resource(name)
            .or_else(|| scope.dictionaries().iter().skip(usize::from(&key == ctx.key())).find_map(lookup))
            .or_else(|| uno_styling::application_resources().as_ref().and_then(lookup))
            .or_else(|| framework_theming::built_in_system_resource(name, ctx.theme(), ctx.high_contrast()))
            .unwrap_or_else(|| {
                missing(ctx.dictionary(), None, name, file, line, column);
                Value::Null
            })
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
