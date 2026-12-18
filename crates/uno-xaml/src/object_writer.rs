//! The object writer (XAML-04): the parsed node stream to a live object graph.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/ObjectWriter.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlObjectBuilder.cs
//!
//! WinUI's `ObjectWriter` consumes StartObject / StartProperty / Value / EndProperty /
//! EndObject nodes and drives the object model: create the object, set each member, add
//! collection items, register `x:Name` in the namescope. This writer first folds the flat
//! [`XamlNode`] stream into an [`ObjectNode`] tree (so a template can keep its subtree as a
//! replayable recipe), then walks it:
//!
//! - elements activate through `uno_element::activate_type` (abstract, static and unknown types
//!   are positioned errors, T-06-07);
//! - attribute strings convert through the XAML string converters
//!   (`uno_binding::default_value_converter`), selected from the property's value kind/type;
//! - `{...}` values dispatch through [`crate::markup_extensions::resolve_markup_extension`];
//! - property elements, implicit content properties and implicit collection adds apply through
//!   the target's own collection API;
//! - `x:Name` registers in the surrounding namescope (the document root's).
//!
//! No `RefCell` borrow is held while a property is set, an object is activated or a markup
//! extension runs: the tree is plain owned data and every object call goes through the
//! object's own API (ADR 0003).

use std::rc::Rc;

use uno_base::Strong;
use uno_binding::default_value_converter;
use uno_element::{
    ColumnDefinitionCollection, TemplateContext, DependencyObjectCollection, FontFamily, GradientStopCollection,
    InlineCollection, ItemCollection, PathGeometry, RowDefinitionCollection, Run,
    TransformCollection, UIElementCollection, VisualState, VisualStateGroup, VisualStateManager,
};
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex, TypeRef};
use uno_meta::tables::{
    PROP_SETTER_PROPERTY, PROP_SETTER_TARGET, PROP_SETTER_VALUE, PROP_STORYBOARD_CHILDREN,
    PROP_STYLE_SETTERS, PROP_STYLE_TARGETTYPE, PROP_VISUALSTATE_SETTERS,
    PROP_VISUALSTATE_STATETRIGGERS, PROP_VISUALSTATEGROUP_STATES,
    PROP_VISUALSTATEGROUP_TRANSITIONS, PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS, TYPE_BRUSH,
    TYPE_COLUMNDEFINITIONCOLLECTION, TYPE_DEPENDENCYOBJECT, TYPE_DEPENDENCYOBJECTCOLLECTION,
    TYPE_FONTFAMILY, TYPE_GEOMETRY, TYPE_GRADIENTSTOPCOLLECTION, TYPE_INLINECOLLECTION,
    TYPE_ITEMCOLLECTION, TYPE_ROWDEFINITIONCOLLECTION, TYPE_SETTERBASECOLLECTION, TYPE_STYLE,
    TYPE_TRANSFORMCOLLECTION, TYPE_UIELEMENTCOLLECTION, TypeKind, VALUE_KIND_ENUM,
    VALUE_KIND_F32, VALUE_KIND_F64, VALUE_KIND_OBJECT, VALUE_KIND_STRING, VALUE_KIND_STRUCT,
};
use uno_props::namescope;
use uno_props::{BaseSource, DependencyObject, Value};
use uno_styling::{ResourceScope, Setter, SetterBaseCollection, Style};

use crate::loader::XamlError;
use crate::markup_extensions::{MarkupContext, parse_markup_extension, resolve_markup_extension};
use crate::namespace::{self, XamlNamespace};
use crate::error::XamlParseError;
use crate::node::{DirectiveKind, SourcePos, XamlDocument, XamlNode};
use crate::type_registry;

/// One element of the folded IR.
#[derive(Clone, Debug)]
pub struct ObjectNode {
    pub ty: Option<TypeIndex>,
    /// Qualified name as written (`Border`, `x:Double`).
    pub name: String,
    pub pos: SourcePos,
    pub directives: Vec<(DirectiveKind, String, SourcePos)>,
    pub members: Vec<MemberNode>,
}

/// One member assignment of an [`ObjectNode`].
#[derive(Clone, Debug)]
pub struct MemberNode {
    pub prop: Option<PropertyIndex>,
    pub name: String,
    pub pos: SourcePos,
    pub implicit: bool,
    pub collection: bool,
    pub values: Vec<ValueNode>,
}

/// A member value.
#[derive(Clone, Debug)]
pub enum ValueNode {
    /// An attribute value: plain text or a `{...}` markup extension.
    Attribute(String, SourcePos),
    /// Element text content (never a markup extension).
    Text(String, SourcePos),
    Object(ObjectNode),
}

impl ObjectNode {
    /// The value of directive `kind`, if present.
    pub fn directive(&self, kind: DirectiveKind) -> Option<&str> {
        self.directives
            .iter()
            .find_map(|(k, value, _)| (*k == kind).then_some(value.as_str()))
    }

    /// The text of an attribute named `name` (as written), if present.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.members.iter().find(|m| !m.implicit && m.name == name).and_then(|m| {
            m.values.iter().find_map(|v| match v {
                ValueNode::Attribute(text, _) => Some(text.as_str()),
                _ => None,
            })
        })
    }

    /// The element's text content (`<x:Double>4</x:Double>`, `<Thickness>8,5</Thickness>`).
    pub fn text_content(&self) -> Option<&str> {
        self.members.iter().filter(|m| m.implicit).find_map(|m| {
            m.values.iter().find_map(|v| match v {
                ValueNode::Text(text, _) => Some(text.as_str()),
                _ => None,
            })
        })
    }

    /// The local part of the element name (`Double` in `x:Double`).
    pub fn local_name(&self) -> &str {
        self.name.split_once(':').map_or(&self.name, |(_, local)| local)
    }

    /// The prefix of the element name (`x` in `x:Double`).
    pub fn prefix(&self) -> Option<&str> {
        self.name.split_once(':').map(|(prefix, _)| prefix)
    }
}

/// Folds the balanced node stream into its root elements.
pub fn fold(nodes: &[XamlNode], file: &str) -> Result<Vec<ObjectNode>, XamlError> {
    enum Open {
        Object(ObjectNode),
        Member(MemberNode),
    }
    let mut roots = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    let malformed = |pos: SourcePos| XamlError::at(file, pos, "malformed XAML node stream");
    for node in nodes {
        match node {
            XamlNode::StartObject { ty, name, pos } => stack.push(Open::Object(ObjectNode {
                ty: *ty,
                name: name.clone(),
                pos: *pos,
                directives: Vec::new(),
                members: Vec::new(),
            })),
            XamlNode::EndObject => {
                let Some(Open::Object(object)) = stack.pop() else {
                    return Err(malformed(SourcePos::default()));
                };
                match stack.last_mut() {
                    Some(Open::Member(member)) => member.values.push(ValueNode::Object(object)),
                    Some(Open::Object(_)) => return Err(malformed(object.pos)),
                    None => roots.push(object),
                }
            }
            XamlNode::StartProperty {
                prop,
                name,
                pos,
                implicit,
                collection,
            } => stack.push(Open::Member(MemberNode {
                prop: *prop,
                name: name.clone(),
                pos: *pos,
                implicit: *implicit,
                collection: *collection,
                values: Vec::new(),
            })),
            XamlNode::EndProperty => {
                let Some(Open::Member(member)) = stack.pop() else {
                    return Err(malformed(SourcePos::default()));
                };
                match stack.last_mut() {
                    Some(Open::Object(object)) => object.members.push(member),
                    _ => return Err(malformed(member.pos)),
                }
            }
            XamlNode::Value { text, pos } => match stack.last_mut() {
                Some(Open::Member(member)) => {
                    member.values.push(ValueNode::Attribute(text.clone(), *pos));
                }
                _ => return Err(malformed(*pos)),
            },
            XamlNode::Text { text, pos } => match stack.last_mut() {
                Some(Open::Member(member)) => member.values.push(ValueNode::Text(text.clone(), *pos)),
                _ => return Err(malformed(*pos)),
            },
            XamlNode::Directive { kind, value, pos } => match stack.last_mut() {
                Some(Open::Object(object)) => object.directives.push((*kind, value.clone(), *pos)),
                _ => return Err(malformed(*pos)),
            },
        }
    }
    if !stack.is_empty() {
        return Err(malformed(SourcePos::default()));
    }
    Ok(roots)
}

/// Document-wide data every write of one document shares.
pub(crate) struct DocumentInfo {
    pub(crate) file: Rc<str>,
    /// `(prefix, uri)` in document order; an empty prefix is the default namespace.
    pub(crate) namespaces: Rc<[(String, String)]>,
    /// The URI relative `Source` values resolve against.
    pub(crate) base_uri: Option<Rc<str>>,
}

impl DocumentInfo {
    pub(crate) fn new(doc: &XamlDocument, base_uri: Option<&str>) -> Rc<DocumentInfo> {
        let namespaces: Vec<(String, String)> = doc
            .namespaces
            .iter()
            .map(|decl| (decl.prefix.clone().unwrap_or_default(), decl.uri.clone()))
            .collect();
        Rc::new(DocumentInfo {
            file: Rc::from(doc.file.as_str()),
            namespaces: namespaces.into(),
            base_uri: base_uri.map(Rc::from),
        })
    }

    fn error(&self, pos: SourcePos, message: impl Into<String>) -> XamlError {
        XamlError::at(&self.file, pos, message)
    }

    fn namespace(&self, prefix: Option<&str>) -> XamlNamespace<'_> {
        let wanted = prefix.unwrap_or("");
        match self.namespaces.iter().find(|(p, _)| p == wanted) {
            Some((_, uri)) => namespace::classify(Some(uri)),
            None => match prefix {
                None => XamlNamespace::Presentation,
                Some("x") => XamlNamespace::Xaml,
                Some(_) => XamlNamespace::Unresolved,
            },
        }
    }

    /// A `prefix:Name` or bare type name resolved in the document's namespaces.
    pub(crate) fn resolve_type_name(&self, name: &str) -> Option<TypeIndex> {
        let name = name.trim();
        let (prefix, local) = match name.split_once(':') {
            Some((prefix, local)) => (Some(prefix), local),
            None => (None, name),
        };
        type_registry::resolve_type(self.namespace(prefix), local)
            .or_else(|| metadata_api::type_by_name(name))
    }
}

/// The ambient state of one walk.
pub(crate) struct Env<'a> {
    pub(crate) doc: Rc<DocumentInfo>,
    /// The namescope owner (the document root), set by the first object built.
    pub(crate) root: Option<Strong<DependencyObject>>,
    /// Resource dictionaries of the objects being loaded around the current one, nearest first.
    pub(crate) scope: Vec<Strong<DependencyObject>>,
    /// `Style.TargetType` / `ControlTemplate.TargetType` in effect.
    pub(crate) target_type: Option<TypeIndex>,
    /// The template instance being replayed: names register in its template namescope and
    /// `{TemplateBinding}` records on it.
    pub(crate) template: Option<&'a mut TemplateContext>,
}

impl Env<'_> {
    pub(crate) fn new(doc: Rc<DocumentInfo>) -> Env<'static> {
        Env {
            doc,
            root: None,
            scope: Vec::new(),
            target_type: None,
            template: None,
        }
    }

    fn resource_scope(&self) -> Option<ResourceScope> {
        (!self.scope.is_empty()).then(|| ResourceScope::from_dictionaries(self.scope.clone()))
    }
}

/// Builds the single root object of a parsed document.
pub(crate) fn write_document(
    doc: &XamlDocument,
    base_uri: Option<&str>,
    into: Option<&Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, XamlError> {
    let mut roots = fold(&doc.nodes, &doc.file)?;
    let root = match roots.len() {
        1 => roots.remove(0),
        0 => return Err(XamlError::at(&doc.file, SourcePos::default(), "the document has no root element")),
        _ => return Err(XamlError::at(&doc.file, roots[1].pos, "the document has more than one root element")),
    };
    let mut env = Env::new(DocumentInfo::new(doc, base_uri));
    if let Some(component) = into {
        let Some(ty) = root.ty else {
            return Err(env.doc.error(root.pos, format!("unknown type '{}'", root.name)));
        };
        if !metadata_api::is_assignable_from(ty, component.type_index()) {
            return Err(env.doc.error(root.pos, format!("the component is not a '{}'", root.name)));
        }
        populate(component, &root, &mut env)?;
        return Ok(component.clone());
    }
    match build_value(&root, &mut env)? {
        Value::Object(object) => Ok(object),
        _ => Err(env.doc.error(root.pos, format!("'{}' is not an object", root.name))),
    }
}

/// `x:String`, `x:Double` and the other XAML intrinsic types written as elements.
fn intrinsic_value(node: &ObjectNode, doc: &DocumentInfo) -> Option<Result<Value, XamlError>> {
    if doc.namespace(node.prefix()) != XamlNamespace::Xaml {
        return None;
    }
    let text = node.text_content().unwrap_or("");
    let bad = || doc.error(node.pos, format!("'{text}' is not a valid {}", node.name));
    let value = match node.local_name() {
        "String" => Ok(Value::Str(text.into())),
        "Double" | "Single" => text.trim().parse().map(Value::F64).map_err(|_| bad()),
        "Int32" => text.trim().parse().map(Value::I32).map_err(|_| bad()),
        "Int64" => text.trim().parse().map(Value::I64).map_err(|_| bad()),
        "Boolean" => match text.trim() {
            t if t.eq_ignore_ascii_case("true") => Ok(Value::Bool(true)),
            t if t.eq_ignore_ascii_case("false") => Ok(Value::Bool(false)),
            _ => Err(bad()),
        },
        _ => return None,
    };
    Some(value)
}

fn type_kind(ty: TypeIndex) -> Option<TypeKind> {
    match metadata_api::type_info(ty)? {
        TypeRef::Static(info) => Some(info.kind),
        _ => Some(TypeKind::Class),
    }
}

/// Builds the value an element denotes: an object, or a struct/enum/intrinsic written as an
/// element with text content.
pub(crate) fn build_value(node: &ObjectNode, env: &mut Env<'_>) -> Result<Value, XamlError> {
    if let Some(value) = intrinsic_value(node, &env.doc) {
        return value;
    }
    let Some(ty) = node.ty else {
        return Err(env.doc.error(node.pos, format!("unknown type '{}'", node.name)));
    };
    let kind = match type_kind(ty) {
        Some(TypeKind::Struct) => Some(VALUE_KIND_STRUCT),
        Some(TypeKind::Enum) => Some(VALUE_KIND_ENUM),
        _ => None,
    };
    if let Some(kind) = kind {
        let text = node.text_content().unwrap_or("");
        return default_value_converter::convert(&Value::Str(text.into()), kind, ty.0)
            .map_err(|_| env.doc.error(node.pos, format!("'{text}' is not a valid {}", node.name)));
    }
    if ty.0 == TYPE_FONTFAMILY
        && let Some(text) = node.text_content()
    {
        return Ok(Value::Object(FontFamily::create(text)));
    }
    build_object(node, ty, env).map(Value::Object)
}

/// Activates `ty` and applies the element's directives and members.
fn build_object(
    node: &ObjectNode,
    ty: TypeIndex,
    env: &mut Env<'_>,
) -> Result<Strong<DependencyObject>, XamlError> {
    let object = uno_element::activate_type(ty).map_err(|error| {
        env.doc.error(node.pos, format!("cannot create '{}': {error}", node.name))
    })?;
    populate(&object, node, env)?;
    Ok(object)
}

/// Applies an element's directives and members to `object` (a fresh activation, or the
/// existing component of `LoadComponent(component, uri)`).
fn populate(
    object: &Strong<DependencyObject>,
    node: &ObjectNode,
    env: &mut Env<'_>,
) -> Result<(), XamlError> {
    let object = object.clone();
    let ty = node.ty.unwrap_or(object.type_index());
    if env.root.is_none() {
        if env.template.is_none() {
            namescope::ensure_name_scope(&object);
        }
        env.root = Some(object.clone());
    }
    if let Some(name) = node.directive(DirectiveKind::Name) {
        register_name(&object, name, node, env)?;
    }
    let saved_target = env.target_type;
    if ty.0 == TYPE_STYLE {
        // Setters resolve their `Property` against the style's `TargetType`.
        env.target_type = None;
    }
    let result = apply_members(&object, node, env);
    env.target_type = saved_target;
    result
}

/// `x:Name`: the runtime `Name` property (when the type has one) and the namescope entry.
fn register_name(
    object: &Strong<DependencyObject>,
    name: &str,
    node: &ObjectNode,
    env: &mut Env<'_>,
) -> Result<(), XamlError> {
    if let Some(prop) = type_registry::resolve_property(object.type_index(), "Name") {
        let _ = object.set_value_internal(prop, Value::Str(name.into()));
    }
    let registered = match env.template.as_deref_mut() {
        Some(template) => template.register_name(name, object),
        None => {
            let owner = env.root.clone().unwrap_or_else(|| object.clone());
            namescope::register_name(&owner, name, object)
        }
    };
    registered.map_err(|error| env.doc.error(node.pos, format!("x:Name '{name}': {error:?}")))
}

/// Members that must apply before the others: `Style.TargetType` and `Setter.Property` /
/// `Setter.Target` give later values their type.
fn member_rank(member: &MemberNode) -> u8 {
    match member.prop.map(|p| p.0) {
        Some(PROP_STYLE_TARGETTYPE | PROP_SETTER_PROPERTY | PROP_SETTER_TARGET) => 0,
        _ => 1,
    }
}

fn apply_members(
    object: &Strong<DependencyObject>,
    node: &ObjectNode,
    env: &mut Env<'_>,
) -> Result<(), XamlError> {
    let mut members: Vec<&MemberNode> = node.members.iter().collect();
    members.sort_by_key(|m| member_rank(m));
    for member in members {
        apply_member(object, node, member, env)?;
    }
    Ok(())
}

fn apply_member(
    object: &Strong<DependencyObject>,
    node: &ObjectNode,
    member: &MemberNode,
    env: &mut Env<'_>,
) -> Result<(), XamlError> {
    let Some(prop) = member.prop else {
        if member.implicit && type_registry::is_collection_type(object.type_index()) {
            // `<SomeCollection>` with bare children: each child is an item of the object itself.
            for value in &member.values {
                let item = member_value(object, None, value, env)?;
                if let Some(item) = item {
                    add_to_collection(object, &item)
                        .map_err(|m| env.doc.error(value_pos(value), m))?;
                }
            }
            return Ok(());
        }
        return Err(if member.implicit {
            env.doc.error(member.pos, format!("'{}' does not take content", node.name))
        } else {
            env.doc.error(member.pos, format!("unknown member '{}' on '{}'", member.name, node.name))
        });
    };
    match prop.0 {
        PROP_STYLE_TARGETTYPE => {
            let ty = type_name_value(member, env)?;
            env.target_type = Some(ty);
            return Style::set_target_type(object, Some(ty))
                .map_err(|e| env.doc.error(member.pos, format!("Style.TargetType: {e:?}")));
        }
        PROP_SETTER_PROPERTY => {
            let text = single_text(member, env)?;
            let target = setter_property(&text, env)
                .ok_or_else(|| env.doc.error(member.pos, format!("Setter.Property: unknown property '{text}'")))?;
            return Setter::set_property(object, Some(target))
                .map_err(|e| env.doc.error(member.pos, format!("Setter.Property: {e:?}")));
        }
        PROP_SETTER_TARGET => {
            let text = single_text(member, env)?;
            return Setter::set_target(object, Some(Value::Str(text.as_str().into())))
                .map_err(|e| env.doc.error(member.pos, format!("Setter.Target: {e:?}")));
        }
        PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS => {
            let mut groups = Vec::new();
            for value in &member.values {
                if let Some(Value::Object(group)) = member_value(object, Some(prop), value, env)? {
                    groups.push(group);
                }
            }
            return VisualStateManager::set_visual_state_groups(object, &groups)
                .map_err(|e| env.doc.error(member.pos, format!("VisualStateManager.VisualStateGroups: {e:?}")));
        }
        _ => {}
    }
    let assigns_whole_collection = member.collection && single_value_assignable(prop, member, env);
    if !member.collection || assigns_whole_collection {
        if member.values.len() > 1 {
            return Err(env.doc.error(member.pos, format!("'{}' is set more than once", member.name)));
        }
        for value in &member.values {
            if let Some(provided) = member_value(object, Some(prop), value, env)? {
                assign(object, prop, provided)
                    .map_err(|m| env.doc.error(value_pos(value), format!("{}: {m}", member.name)))?;
            }
        }
        return Ok(());
    }
    for value in &member.values {
        if let Some(item) = member_value(object, Some(prop), value, env)? {
            add_item(object, prop, item)
                .map_err(|m| env.doc.error(value_pos(value), format!("{}: {m}", member.name)))?;
        }
    }
    Ok(())
}

fn value_pos(value: &ValueNode) -> SourcePos {
    match value {
        ValueNode::Attribute(_, pos) | ValueNode::Text(_, pos) => *pos,
        ValueNode::Object(node) => node.pos,
    }
}

fn with_file(mut error: XamlParseError, file: &str) -> XamlParseError {
    error.file = file.to_owned();
    error
}

/// Whether a collection member holds exactly one object that is itself the collection value
/// (`<Border.Resources><ResourceDictionary/></Border.Resources>`).
fn single_value_assignable(prop: PropertyIndex, member: &MemberNode, env: &Env<'_>) -> bool {
    let [ValueNode::Object(child)] = member.values.as_slice() else {
        return false;
    };
    let Some(info) = metadata_api::property_info(prop) else {
        return false;
    };
    let child_ty = child.ty.or_else(|| env.doc.resolve_type_name(&child.name));
    info.value_type() != 0
        && child_ty.is_some_and(|ty| metadata_api::is_assignable_from(TypeIndex(info.value_type()), ty))
}

/// The one attribute or text value of a member, as text.
fn single_text(member: &MemberNode, env: &Env<'_>) -> Result<String, XamlError> {
    match member.values.as_slice() {
        [ValueNode::Attribute(text, _) | ValueNode::Text(text, _)] => Ok(text.clone()),
        _ => Err(env.doc.error(member.pos, format!("'{}' needs a text value", member.name))),
    }
}

/// A `TypeName` member (`TargetType="Button"`, `TargetType="{x:Type local:My}"`).
pub(crate) fn type_name_value(member: &MemberNode, env: &Env<'_>) -> Result<TypeIndex, XamlError> {
    let text = single_text(member, env)?;
    type_name_text(&text, member.pos, env)
}

pub(crate) fn type_name_text(text: &str, pos: SourcePos, env: &Env<'_>) -> Result<TypeIndex, XamlError> {
    let name = match parse_markup_extension(text, pos) {
        Ok(Some(ext)) if ext.local_name() == "Type" => match ext.argument("TypeName", 0) {
            Some(crate::markup_extensions::MarkupArgument::Text(name)) => name.clone(),
            _ => return Err(env.doc.error(pos, "x:Type needs a type name")),
        },
        Ok(_) => text.to_owned(),
        Err(error) => return Err(XamlError::Parse(with_file(error, &env.doc.file))),
    };
    env.doc
        .resolve_type_name(&name)
        .ok_or_else(|| env.doc.error(pos, format!("unknown type '{name}'")))
}

/// `Setter.Property="Background"` against the style's `TargetType`, or `Owner.Property`.
fn setter_property(text: &str, env: &Env<'_>) -> Option<PropertyIndex> {
    let text = text.trim();
    match text.trim_start_matches('(').trim_end_matches(')').rsplit_once('.') {
        Some((owner, name)) => env
            .doc
            .resolve_type_name(owner)
            .and_then(|ty| type_registry::resolve_property(ty, name)),
        None => env
            .target_type
            .and_then(|ty| type_registry::resolve_property(ty, text)),
    }
}

/// The value one member value provides: a converted string, a markup extension's value (or
/// `None` when it applied itself), or a built element.
fn member_value(
    object: &Strong<DependencyObject>,
    prop: Option<PropertyIndex>,
    value: &ValueNode,
    env: &mut Env<'_>,
) -> Result<Option<Value>, XamlError> {
    match value {
        ValueNode::Attribute(text, pos) => {
            match parse_markup_extension(text, *pos) {
                Ok(Some(ext)) => {
                    let resource_scope = env.resource_scope();
                    let namespaces = env.doc.namespaces.clone();
                    let mut ctx = MarkupContext::new(object.clone(), prop);
                    ctx.base_source = BaseSource::Local;
                    ctx.resource_scope = resource_scope;
                    ctx.root = env.root.clone();
                    ctx.target_type = env.target_type;
                    ctx.namespaces = &namespaces;
                    ctx.template = env.template.as_deref_mut();
                    let provided = resolve_markup_extension(&ext, &mut ctx).map_err(|error| {
                        XamlError::MarkupExtension {
                            at: ext.error(&env.doc.file, &error),
                            error,
                        }
                    })?;
                    match (provided, prop) {
                        // A string from a resource or `{x:Type}` still converts to the property.
                        (Some(Value::Str(text)), Some(prop)) if !is_setter_value(prop) => {
                            convert_text(object, prop, &text, env).map(Some).map_err(|m| env.doc.error(*pos, m))
                        }
                        (provided, _) => Ok(provided),
                    }
                }
                Ok(None) => {
                    // `{}{0}` is the literal `{0}`.
                    let literal = text.strip_prefix("{}").unwrap_or(text);
                    text_value(object, prop, literal, *pos, env).map(Some)
                }
                Err(error) => Err(XamlError::Parse(with_file(error, &env.doc.file))),
            }
        }
        ValueNode::Text(text, pos) => text_value(object, prop, text, *pos, env).map(Some),
        ValueNode::Object(node) => build_value(node, env).map(Some),
    }
}

fn is_setter_value(prop: PropertyIndex) -> bool {
    prop.0 == PROP_SETTER_VALUE
}

fn text_value(
    object: &Strong<DependencyObject>,
    prop: Option<PropertyIndex>,
    text: &str,
    pos: SourcePos,
    env: &Env<'_>,
) -> Result<Value, XamlError> {
    match prop {
        // An inline collection takes text as a `Run`.
        Some(p) if is_inline_collection_property(p) => {
            let run = Run::create();
            Run::set_text(&run, text)
                .map_err(|e| env.doc.error(pos, format!("Run.Text: {e:?}")))?;
            Ok(Value::Object(run))
        }
        Some(p) => convert_text(object, p, text, env).map_err(|m| env.doc.error(pos, m)),
        None => Ok(Value::Str(text.into())),
    }
}

fn is_inline_collection_property(prop: PropertyIndex) -> bool {
    metadata_api::property_info(prop)
        .is_some_and(|info| info.value_type() == TYPE_INLINECOLLECTION)
}

/// Converts attribute text to the value `prop` takes (WinUI `ConvertStringToTypedCValue`).
/// `Setter.Value` converts against the setter's own `Property`.
pub(crate) fn convert_text(
    object: &DependencyObject,
    prop: PropertyIndex,
    text: &str,
    env: &Env<'_>,
) -> Result<Value, String> {
    let _ = env;
    let prop = if is_setter_value(prop) {
        match Setter::property(object) {
            Some(target) => target,
            // A `Setter.Target` setter keeps its text until the target resolves.
            None => return Ok(Value::Str(text.into())),
        }
    } else {
        prop
    };
    let info = metadata_api::property_info(prop).ok_or("unknown property")?;
    let (kind, value_type) = (info.value_kind(), info.value_type());
    let bad = || format!("'{text}' is not a valid value for {}", info.name());
    match kind {
        VALUE_KIND_STRING => Ok(Value::Str(text.into())),
        VALUE_KIND_F64 | VALUE_KIND_F32 if text.trim().eq_ignore_ascii_case("auto") => {
            Ok(Value::F64(f64::NAN))
        }
        VALUE_KIND_OBJECT => object_from_text(value_type, text).ok_or_else(bad),
        _ => default_value_converter::convert(&Value::Str(text.into()), kind, value_type)
            .map_err(|_| bad()),
    }
}

/// The object a string denotes for an object-typed property.
fn object_from_text(value_type: u32, text: &str) -> Option<Value> {
    let is = |base: u32| metadata_api::is_assignable_from(TypeIndex(base), TypeIndex(value_type));
    if value_type == 0 || !is(TYPE_DEPENDENCYOBJECT) {
        // `System.Object` (`Content`, `Tag`) and non-DependencyObject types: the string itself.
        Some(Value::Str(text.into()))
    } else if is(TYPE_BRUSH) {
        uno_props::SolidColorBrush::from_string(text).ok().map(Value::Object)
    } else if is(TYPE_FONTFAMILY) {
        Some(Value::Object(FontFamily::create(text)))
    } else if is(TYPE_GEOMETRY) {
        PathGeometry::parse(text).ok().map(Value::Object)
    } else {
        None
    }
}

/// Assigns a value to a single-valued property.
fn assign(object: &DependencyObject, prop: PropertyIndex, value: Value) -> Result<(), String> {
    if is_setter_value(prop) && Setter::is_setter(object) {
        return Setter::set_value(object, value).map_err(|e| format!("{e:?}"));
    }
    object.set_value(prop, value).map_err(|e| format!("{e:?}"))
}

/// Adds one item to a collection-valued property.
fn add_item(object: &Strong<DependencyObject>, prop: PropertyIndex, item: Value) -> Result<(), String> {
    let as_object = |item: &Value| match item {
        Value::Object(object) => Ok(object.clone()),
        _ => Err("expected an object".to_owned()),
    };
    match prop.0 {
        PROP_VISUALSTATEGROUP_STATES => {
            VisualStateGroup::add_state(object, &as_object(&item)?).map_err(|e| format!("{e:?}"))
        }
        PROP_VISUALSTATEGROUP_TRANSITIONS => {
            VisualStateGroup::add_transition(object, &as_object(&item)?).map_err(|e| format!("{e:?}"))
        }
        PROP_VISUALSTATE_SETTERS => {
            VisualState::add_setter(object, &as_object(&item)?).map_err(|e| format!("{e:?}"))
        }
        PROP_VISUALSTATE_STATETRIGGERS => {
            VisualState::add_state_trigger(object, &as_object(&item)?);
            Ok(())
        }
        PROP_STORYBOARD_CHILDREN => uno_anim::storyboard::Storyboard::add_child(object, &as_object(&item)?)
            .map_err(|e| format!("{e:?}")),
        PROP_STYLE_SETTERS => SetterBaseCollection::add(&Style::setters(object), &as_object(&item)?)
            .map_err(|e| format!("{e:?}")),
        _ => match object.get_value(prop) {
            Value::Object(collection) => add_to_collection(&collection, &item),
            _ => Err("the property has no collection to add to".to_owned()),
        },
    }
}

/// `IList.Add` on a collection object, through the collection's own API.
fn add_to_collection(collection: &Strong<DependencyObject>, item: &Value) -> Result<(), String> {
    let ty = collection.type_index();
    let is = |base: u32| metadata_api::is_assignable_from(TypeIndex(base), ty);
    let item = item.clone();
    let result = if is(TYPE_UIELEMENTCOLLECTION) {
        UIElementCollection::append(collection, item).map(drop)
    } else if is(TYPE_ROWDEFINITIONCOLLECTION) {
        RowDefinitionCollection::append(collection, item).map(drop)
    } else if is(TYPE_COLUMNDEFINITIONCOLLECTION) {
        ColumnDefinitionCollection::append(collection, item).map(drop)
    } else if is(TYPE_INLINECOLLECTION) {
        InlineCollection::append(collection, item).map(drop)
    } else if is(TYPE_GRADIENTSTOPCOLLECTION) {
        GradientStopCollection::append(collection, item).map(drop)
    } else if is(TYPE_TRANSFORMCOLLECTION) {
        TransformCollection::append(collection, item).map(drop)
    } else if is(TYPE_DEPENDENCYOBJECTCOLLECTION) {
        DependencyObjectCollection::append(collection, item).map(drop)
    } else if is(TYPE_ITEMCOLLECTION) {
        ItemCollection::append(collection, item);
        Ok(())
    } else if is(TYPE_SETTERBASECOLLECTION) {
        return match item {
            Value::Object(setter) => {
                SetterBaseCollection::add(collection, &setter).map_err(|e| format!("{e:?}"))
            }
            _ => Err("expected a setter".to_owned()),
        };
    } else {
        return Err(format!(
            "'{}' is not a collection",
            metadata_api::type_info(ty).map(|t| t.name().to_owned()).unwrap_or_default()
        ));
    };
    result.map_err(|e| format!("{e:?}"))
}
