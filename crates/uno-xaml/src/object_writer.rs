//! The object writer (XAML-04): the parsed node stream to a live object graph.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/ObjectWriter.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlObjectBuilder.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionarySourceLocation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs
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

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_binding::default_value_converter;
use uno_imaging::BitmapImage;
use uno_element::items_panel_template::ItemsPanelTemplate;
use uno_element::{
    Border, ColumnDefinitionCollection, ControlTemplate, DataTemplate, DependencyObjectCollection,
    FontFamily, FrameworkTemplate, GeometryCollections, GradientStopCollection, InlineCollection, ItemCollection,
    RowDefinitionCollection, Run, TemplateContext, TemplateFactory,
    TransformCollection, UIElementCollection, VisualState, VisualStateGroup, VisualStateManager,
};
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex, TypeRef};
use uno_meta::tables::{
    PROP_BITMAPICON_URISOURCE, PROP_BITMAPICONSOURCE_URISOURCE, PROP_BITMAPIMAGE_URISOURCE, PROP_HYPERLINK_NAVIGATEURI, PROP_HYPERLINKBUTTON_NAVIGATEURI, PROP_RESOURCEDICTIONARY_MERGEDDICTIONARIES, PROP_RESOURCEDICTIONARY_SOURCE, PROP_RESOURCEDICTIONARY_THEMEDICTIONARIES, PROP_SETTER_PROPERTY, PROP_SETTER_TARGET, PROP_SETTER_VALUE, PROP_STORYBOARD_CHILDREN, PROP_STYLE_SETTERS, PROP_STYLE_TARGETTYPE, PROP_VISUALSTATE_SETTERS, PROP_VISUALSTATE_STATETRIGGERS, PROP_VISUALSTATEGROUP_STATES, PROP_VISUALSTATEGROUP_TRANSITIONS, PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS, TYPE_BINDING, TYPE_BITMAPICON, TYPE_BITMAPICONSOURCE, TYPE_COLUMNDEFINITIONCOLLECTION, TYPE_CONTROLTEMPLATE, TYPE_DATATEMPLATE, TYPE_DEPENDENCYOBJECTCOLLECTION, TYPE_FONTFAMILY, TYPE_FRAMEWORKELEMENT, TYPE_GRADIENTSTOPCOLLECTION, TYPE_IMAGESOURCE, TYPE_INLINECOLLECTION, TYPE_FLAG_ABSTRACT, TYPE_FLAG_STATIC, TYPE_ITEMCOLLECTION, TYPE_ITEMSPANELTEMPLATE, TYPE_RESOURCEDICTIONARY, TYPE_ROWDEFINITIONCOLLECTION, TYPE_STATICRESOURCE, TYPE_STORYBOARD, TYPE_THEMERESOURCE, TYPE_SETTERBASECOLLECTION, TYPE_STYLE, TYPE_TRANSFORMCOLLECTION, TYPE_UIELEMENTCOLLECTION, TypeKind, VALUE_KIND_ENUM, VALUE_KIND_STRUCT,
};
use uno_props::diagnostics::{self, XamlPosition};
use uno_props::namescope;
use uno_props::{BaseSource, DependencyObject, EventIndex, Value};
use uno_styling::{
    LazyContext, ResourceDictionary, ResourceKey, ResourceScope, Setter, SetterBaseCollection, Style,
};

use crate::loader::{EventConnector, XamlError};
use crate::markup_extensions::{MarkupContext, parse_markup_extension, resolve_markup_extension};
use crate::namespace::{self, XamlNamespace};
use crate::error::XamlParseError;
use crate::front_end::FoldedDocument;
use crate::node::{DirectiveKind, SourcePos, XamlDocument, XamlNode};
use crate::type_registry;

/// One element of the folded IR.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectNode {
    pub ty: Option<TypeIndex>,
    /// Qualified name as written (`Border`, `x:Double`).
    pub name: String,
    pub pos: SourcePos,
    pub directives: Vec<(DirectiveKind, String, SourcePos)>,
    pub members: Vec<MemberNode>,
}

/// One member assignment of an [`ObjectNode`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberNode {
    pub prop: Option<PropertyIndex>,
    pub name: String,
    pub pos: SourcePos,
    pub implicit: bool,
    pub collection: bool,
    pub values: Vec<ValueNode>,
}

/// A member value.
#[derive(Clone, Debug, PartialEq, Eq)]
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

    /// The text of an element that holds nothing else.
    pub fn only_text(&self) -> Option<&str> {
        match self.members.as_slice() {
            [member] if member.implicit => match member.values.as_slice() {
                [ValueNode::Text(text, _)] => Some(text),
                _ => None,
            },
            _ => None,
        }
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
    /// `ParseOptions::drop_unresolved_entries`.
    pub(crate) drop_unresolved_entries: bool,
    /// Connects event attributes of the component being loaded. Weak: templates and lazy
    /// entries keep the document alive after the component is gone (T-9-45).
    events: Option<(EventConnector, Weak<DependencyObject>)>,
}

impl DocumentInfo {
    pub(crate) fn new(doc: &XamlDocument, base_uri: Option<&str>, drop_unresolved_entries: bool) -> Rc<DocumentInfo> {
        Self::with_events(doc, base_uri, drop_unresolved_entries, None)
    }

    fn with_events(
        doc: &XamlDocument,
        base_uri: Option<&str>,
        drop_unresolved_entries: bool,
        events: Option<(EventConnector, Weak<DependencyObject>)>,
    ) -> Rc<DocumentInfo> {
        let namespaces: Vec<(String, String)> = doc
            .namespaces
            .iter()
            .map(|decl| (decl.prefix.clone().unwrap_or_default(), decl.uri.clone()))
            .collect();
        Rc::new(DocumentInfo {
            file: Rc::from(doc.file.as_str()),
            namespaces: namespaces.into(),
            base_uri: base_uri.map(Rc::from),
            drop_unresolved_entries,
            events,
        })
    }

    pub(crate) fn error(&self, pos: SourcePos, message: impl Into<String>) -> XamlError {
        XamlError::at(&self.file, pos, message)
    }

    pub(crate) fn namespace(&self, prefix: Option<&str>) -> XamlNamespace<'_> {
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
        type_registry::resolve_element(self.namespace(prefix), local)
            .or_else(|| type_registry::resolve_full_name(name))
    }
}

/// The ambient state of one walk.
pub(crate) struct Env<'a> {
    pub(crate) doc: Rc<DocumentInfo>,
    /// The namescope owner (the document root), set by the first object built.
    pub(crate) root: Option<Strong<DependencyObject>>,
    /// A Page constructed inside the document also owns a scope for its content.
    pub(crate) inline_page: Option<Strong<DependencyObject>>,
    /// Resource dictionaries of the objects being loaded around the current one, nearest last
    /// (WinUI's parser context).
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
            inline_page: None,
            scope: Vec::new(),
            target_type: None,
            template: None,
        }
    }

    fn resource_scope(&self) -> Option<ResourceScope> {
        (!self.scope.is_empty()).then(|| self.scope_nearest_first())
    }

    fn scope_nearest_first(&self) -> ResourceScope {
        ResourceScope::from_dictionaries(self.scope.iter().rev().cloned().collect())
    }

    fn template_mode(&self) -> bool {
        self.template.is_some()
    }
}

/// Builds the single root object of a document from the front end's output
/// ([`crate::front_end::parse_and_fold`]): the roots are never folded a second time.
/// `connector` receives the event attributes when loading into a component.
pub(crate) fn write_document(
    folded: FoldedDocument,
    base_uri: Option<&str>,
    into: Option<&Strong<DependencyObject>>,
    drop_unresolved_entries: bool,
    connector: Option<EventConnector>,
) -> Result<Strong<DependencyObject>, XamlError> {
    let FoldedDocument { doc, mut roots } = folded;
    let doc = &doc;
    let root = match roots.len() {
        1 => roots.remove(0),
        0 => return Err(XamlError::at(&doc.file, SourcePos::default(), "the document has no root element")),
        _ => return Err(XamlError::at(&doc.file, roots[1].pos, "the document has more than one root element")),
    };
    let events = connector.zip(into.map(Strong::downgrade));
    let mut env = Env::new(DocumentInfo::with_events(doc, base_uri, drop_unresolved_entries, events));
    let object = if let Some(component) = into {
        let Some(ty) = root.ty else {
            return Err(env.doc.error(root.pos, format!("unknown type '{}'", root.name)));
        };
        if !metadata_api::is_assignable_from(ty, component.type_index()) {
            return Err(env.doc.error(root.pos, format!("the component is not a '{}'", root.name)));
        }
        populate(component, &root, &mut env)?;
        component.clone()
    } else {
        let Value::Object(object) = build_value(&root, &mut env)? else {
            return Err(env.doc.error(root.pos, format!("'{}' is not an object", root.name)));
        };
        object
    };
    // CParser (parser.cpp:288-293): the page may already be live when its
    // content, names and state groups finish loading.
    if metadata_api::is_assignable_from(TypeIndex(uno_meta::tables::TYPE_USERCONTROL), object.type_index()) {
        VisualStateManager::initialize_state_triggers_after_load(&object);
    }
    Ok(object)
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
    // `<ImageSource>/Assets/x.png</ImageSource>`: the abstract type's string converter.
    if ty.0 == TYPE_IMAGESOURCE
        && let Some(text) = node.text_content()
    {
        return type_registry::convert_image_source(text)
            .map_err(|m| env.doc.error(node.pos, m));
    }
    // `<PointCollection>0,0 10,10</PointCollection>`
    if type_registry::takes_collection_text(ty)
        && let Some(text) = node.only_text()
    {
        return type_registry::convert_string_to_object(text, ty.0)
            .ok_or_else(|| env.doc.error(node.pos, format!("'{text}' is not a valid {}", node.name)));
    }
    if matches!(ty.0, TYPE_CONTROLTEMPLATE | TYPE_DATATEMPLATE | TYPE_ITEMSPANELTEMPLATE) {
        return build_template(node, ty, env).map(Value::Object);
    }
    if let Some(stub) = crate::deferred::build_stub(node, ty, env)? {
        return Ok(Value::Object(stub));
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
    // `CTimeline::ResolveLocalTarget` (winui@14364e6c Timeline.cpp:417) looks a TargetName up from
    // the timeline, and `find_name` walks `parent()` to the namescope. A storyboard has no place
    // in the tree, so the root of its document is its parent, as on a compiled page.
    if ty.0 == TYPE_STORYBOARD
        && env.template.is_none()
        && let Some(root) = &env.root
    {
        object.set_parent(Some(root));
    }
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
    let inline_page = env.root.is_some() && env.template.is_none() && ty.0 == uno_meta::tables::TYPE_PAGE;
    let outer = inline_page.then(|| env.inline_page.replace(object.clone()));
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
    let depth = env.scope.len();
    let result = if ResourceDictionary::is_resource_dictionary(&object) {
        populate_dictionary(&object, node, env)
    } else {
        apply_members(&object, node, env)
    };
    // A `Name` attribute on a FrameworkElement is `x:Name` in WinUI XAML: register the
    // namescope entry (the InfoBar template's `CloseButton` is named this way).
    let result = result.and_then(|()| {
        if node.directive(DirectiveKind::Name).is_none()
            && metadata_api::is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), object.type_index())
            && let Some(name) = node.attribute("Name")
            && !name.is_empty()
        {
            register_name(&object, name, node, env)?;
        }
        Ok(())
    });
    // `x:Uid` applies after the element's own members, so the localized value wins.
    let result = result.and_then(|()| match node.directives.iter().find(|(k, ..)| *k == DirectiveKind::Uid) {
        Some((_, uid, pos)) => crate::xuid::apply_xuid(&object, uid, *pos, env),
        None => Ok(()),
    });
    if let Some(outer) = outer {
        env.inline_page = outer;
    }
    env.scope.truncate(depth);
    env.target_type = saved_target;
    result
}

/// `x:Name`: the runtime `Name` property (when the type has one) and the namescope entry.
pub(crate) fn register_name(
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
            namescope::register_name(&owner, name, object).and_then(|()| {
                match &env.inline_page {
                    Some(page) if !page.ptr_eq(object) => namescope::register_name(page, name, object),
                    _ => Ok(()),
                }
            })
        }
    };
    registered.map_err(|error| env.doc.error(node.pos, format!("x:Name '{name}': {error:?}")))
}

/// Members that must apply before the others: `Style.TargetType` and `Setter.Property` /
/// `Setter.Target` give later values their type. Events connect before properties, so a value
/// set in markup raises them: WinUI's scanner emits directives (`x:ConnectionId`) and events
/// ahead of properties (winui@14364e6c src/dxaml/xcp/core/Parser/XamlScanner.cpp:408-416, in the
/// order of core/inc/XamlSortedAttributes.h:19-39).
fn member_rank(node: &ObjectNode, member: &MemberNode) -> u8 {
    match member.prop {
        None if member_event(node, member).is_some() => 0,
        Some(p) if is_resources_property(p) => 0,
        Some(PropertyIndex(PROP_STYLE_TARGETTYPE | PROP_SETTER_PROPERTY | PROP_SETTER_TARGET)) => 0,
        _ => 1,
    }
}

/// `FrameworkElement.Resources` and any other property whose value is a `ResourceDictionary`.
fn is_resources_property(prop: PropertyIndex) -> bool {
    metadata_api::property_info(prop).is_some_and(|info| info.value_type() == TYPE_RESOURCEDICTIONARY)
}

fn apply_members(
    object: &Strong<DependencyObject>,
    node: &ObjectNode,
    env: &mut Env<'_>,
) -> Result<(), XamlError> {
    let mut members: Vec<&MemberNode> = node.members.iter().collect();
    members.sort_by_key(|m| member_rank(node, m));
    for member in members {
        let doc = env.doc.clone();
        match at_position(&doc, member.pos, || apply_member(object, node, member, env)) {
            // A template instance is built from a validated recipe; a member that still fails
            // (an unresolved resource) is reported and the rest of the tree is built.
            Err(error) if env.template_mode() => record_deferred_error(error),
            // Embedded theme data (`drop_unresolved_entries`): an entry whose member names a
            // resource dropped with an unported type (NavigationView's PaneToggleButtonStyle
            // setter, whose style names the deferred AnimatedIcon) keeps its other members
            // instead of failing the whole entry.
            Err(error) if env.doc.drop_unresolved_entries => record_deferred_error(error),
            result => result?,
        }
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
        // Embedded theme data (`ParseOptions::drop_unresolved_entries`): a member of a type that
        // is not ported yet (`local:AnimatedIcon.State` on the Fluent Button's ContentPresenter)
        // is skipped. The parser reports every such name and `cargo xtask corpus-unknowns`
        // gates them against the checked-in baseline.
        if !member.implicit && env.doc.drop_unresolved_entries {
            return Ok(());
        }
        // An omitted content property (AnimatedIcon's `Source`, deferred-v2 REND-05) whose bare
        // child is an unknown type: record the child and skip it, like the unknown-type element
        // path above, instead of failing the template on the parent.
        if member.implicit && (env.template_mode() || env.doc.drop_unresolved_entries) {
            let mut skipped_unknown = false;
            for value in &member.values {
                if let ValueNode::Object(child) = value
                    && child.ty.is_none()
                    && env.doc.namespace(child.prefix()) != XamlNamespace::Xaml
                {
                    record_deferred_error(env.doc.error(child.pos, format!("unknown type '{}'", child.name)));
                    skipped_unknown = true;
                }
            }
            if skipped_unknown {
                return Ok(());
            }
        }
        if let Some(event) = member_event(node, member) {
            return connect_event(object, event, node, member, &env.doc);
        }
        return Err(if member.implicit {
            env.doc.error(member.pos, format!("'{}' does not take content", node.name))
        } else {
            env.doc.error(member.pos, format!("unknown member '{}' on '{}'", member.name, node.name))
        });
    };
    if is_resources_property(prop) {
        let dictionary = resources_dictionary(member, env)?;
        assign(object, prop, Value::Object(dictionary.clone()))
            .map_err(|m| env.doc.error(member.pos, format!("{}: {m}", member.name)))?;
        // Later members and children resolve `{StaticResource}` here first.
        env.scope.push(dictionary);
        return Ok(());
    }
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
        PROP_BITMAPIMAGE_URISOURCE if !member.values.iter().any(|v| matches!(v, ValueNode::Object(_))) => {
            // `UriSource` holds a `Windows.Foundation.Uri`; the string form goes through
            // `ImageSource.TryCreateUriFromString` (relative paths are `ms-appx:///`).
            let text = single_text(member, env)?;
            let text = attribute_text(object, &text).map_err(|m| env.doc.error(member.pos, m))?;
            BitmapImage::set_uri_source_from_string(object, Some(&text));
            return Ok(());
        }
        PROP_BITMAPICON_URISOURCE
            if metadata_api::is_assignable_from(
                TypeIndex(TYPE_BITMAPICON),
                object.type_index(),
            )
                && !member.values.iter().any(|v| matches!(v, ValueNode::Object(_))) =>
        {
            // `BitmapIcon.UriSource` holds a `Windows.Foundation.Uri`; the string form is an
            // image URI (`ImageSource.TryCreateUriFromString`, relative paths are `ms-appx:///`).
            let text = single_text(member, env)?;
            let text = attribute_text(object, &text).map_err(|m| env.doc.error(member.pos, m))?;
            uno_element::BitmapIcon::set_uri_source_from_string(object, Some(&text));
            return Ok(());
        }
        PROP_BITMAPICONSOURCE_URISOURCE
            if metadata_api::is_assignable_from(
                TypeIndex(TYPE_BITMAPICONSOURCE),
                object.type_index(),
            )
                && !member.values.iter().any(|v| matches!(v, ValueNode::Object(_))) =>
        {
            let text = single_text(member, env)?;
            let text = attribute_text(object, &text).map_err(|m| env.doc.error(member.pos, m))?;
            uno_element::BitmapIconSource::set_uri_source_from_string(object, Some(&text));
            return Ok(());
        }
        PROP_HYPERLINKBUTTON_NAVIGATEURI | PROP_HYPERLINK_NAVIGATEURI
            if matches!(member.values.as_slice(), [ValueNode::Attribute(t, _) | ValueNode::Text(t, _)] if !t.trim_start().starts_with('{')) =>
        {
            // `NavigateUri` holds a `Windows.Foundation.Uri`, kept in the class data (no `Value`
            // variant); the text is an absolute URI (`type_registry::convert_uri`).
            let text = single_text(member, env)?;
            let uri = type_registry::convert_uri(&text)
                .map_err(|m| env.doc.error(value_pos(&member.values[0]), format!("{}: {m}", member.name)))?;
            if prop.0 == PROP_HYPERLINK_NAVIGATEURI {
                uno_element::text_editing::Hyperlink::set_navigate_uri(object, Some(uri));
            } else {
                uno_element::buttons::HyperlinkButton::set_navigate_uri(object, Some(uri));
            }
            return Ok(());
        }
        // `<Grid ColumnDefinitions="*,Auto">` fills the collection of the Grid.
        uno_meta::tables::PROP_GRID_ROWDEFINITIONS | uno_meta::tables::PROP_GRID_COLUMNDEFINITIONS
            if metadata_api::is_assignable_from(TypeIndex(uno_meta::tables::TYPE_GRID), object.type_index())
                && matches!(member.values.as_slice(), [ValueNode::Attribute(t, _) | ValueNode::Text(t, _)] if !t.trim_start().starts_with('{')) =>
        {
            let text = single_text(member, env)?;
            return uno_element::Grid::append_definitions_from_string(object, prop, &text).map_err(|_| {
                let name = metadata_api::property_info(prop).map(|p| p.name().to_owned()).unwrap_or_default();
                env.doc.error(value_pos(&member.values[0]), format!("'{text}' is not a valid value for {name}"))
            });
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
            // Embedded theme data (`drop_unresolved_entries`): a setter whose Property names
            // an unported attached property (`primitives:ComboBoxHelper.
            // KeepInteriorCornersSquare`) is skipped instead of making the whole style
            // unapplicable.
            if env.doc.drop_unresolved_entries
                && let Value::Object(item_object) = &item
                && Setter::is_setter(item_object)
                && Setter::property(item_object).is_none()
                && Setter::target(item_object).is_none()
            {
                record_deferred_error(env.doc.error(
                    value_pos(value),
                    "setter has no resolvable Property",
                ));
                continue;
            }
            add_item(object, prop, item)
                .map_err(|m| env.doc.error(value_pos(value), format!("{}: {m}", member.name)))?;
        }
    }
    Ok(())
}

/// The event a member without a property names, on the element's type or one of its bases.
fn member_event(node: &ObjectNode, member: &MemberNode) -> Option<EventIndex> {
    if member.prop.is_some() || member.implicit {
        return None;
    }
    type_registry::resolve_event(node.ty?, &member.name).map(|event| EventIndex(event.id))
}

/// An event attribute's handler name and what connects it, or the positioned error.
type EventHandler<'a> = (&'a str, &'a (EventConnector, Weak<DependencyObject>));

/// What can be checked about an event attribute before its element exists.
fn event_handler<'a>(
    node: &ObjectNode,
    member: &'a MemberNode,
    doc: &'a DocumentInfo,
) -> Result<EventHandler<'a>, XamlError> {
    let error = |message: &str| doc.error(member.pos, format!("event '{}' on '{}' {message}", member.name, node.name));
    let [ValueNode::Attribute(handler, _)] = member.values.as_slice() else {
        return Err(error("takes a handler name"));
    };
    if handler.trim_start().starts_with('{') {
        return Err(error(&format!("takes a handler name, not '{handler}': x:Bind needs the XAML compiler")));
    }
    // AG_E_PARSER2_NO_EVENT_ROOT (winui@14364e6c src/dxaml/xcp/win/agcore.debug/CommonErrors.rc:52):
    // "XamlReader.Load() does not accept event handlers."
    let events = doc.events.as_ref().ok_or_else(|| {
        error(&format!("needs code-behind: this load does not accept event handlers ('{handler}')"))
    })?;
    Ok((handler, events))
}

/// Hands an event attribute to the app's connector (WinUI `IComponentConnector.Connect`,
/// winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/CodeGenerators/CSharpPagePass2.tt:98-145).
/// Uno looks the method up on the root and ignores a missing one (uno@2644c82a6f
/// XamlObjectBuilder.cs:623-645); here it is an error.
fn connect_event(
    target: &Strong<DependencyObject>,
    event: EventIndex,
    node: &ObjectNode,
    member: &MemberNode,
    doc: &DocumentInfo,
) -> Result<(), XamlError> {
    let (handler, (connector, component)) = event_handler(node, member, doc)?;
    // A template or resource that outlived its page has nothing to run the handler (T-9-45).
    let Some(component) = component.upgrade() else {
        return Ok(());
    };
    if connector(&component, target, event, handler) {
        Ok(())
    } else {
        Err(doc.error(
            member.pos,
            format!("event '{}' on '{}': the component has no handler '{handler}'", member.name, node.name),
        ))
    }
}

/// The load-time check of the event attributes in a deferred subtree, whose members apply only
/// after the load. Separate from [`validate`], which the compiler shares: it connects events
/// itself.
pub(crate) fn validate_events(root: &ObjectNode, doc: &DocumentInfo) -> Result<(), XamlError> {
    if doc.drop_unresolved_entries {
        return Ok(());
    }
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        for member in &node.members {
            if member_event(node, member).is_some() {
                event_handler(node, member, doc)?;
            }
            stack.extend(member.values.iter().filter_map(|value| match value {
                ValueNode::Object(child) => Some(child),
                _ => None,
            }));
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
/// (`<Border.Resources><ResourceDictionary/></Border.Resources>`), or the text of the whole
/// collection (`<Polygon.Points>0,0 10,10</Polygon.Points>`).
fn single_value_assignable(prop: PropertyIndex, member: &MemberNode, env: &Env<'_>) -> bool {
    let Some(info) = metadata_api::property_info(prop) else {
        return false;
    };
    let child = match member.values.as_slice() {
        [ValueNode::Object(child)] => child,
        [ValueNode::Attribute(..) | ValueNode::Text(..)] => {
            return type_registry::takes_collection_text(TypeIndex(info.value_type()));
        }
        _ => return false,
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
    type_registry::resolve_member(env.doc.namespace(None), env.target_type, text).or_else(|| {
        // `local:Owner.Property`: the owner carries a prefix.
        let (owner, member) = text.trim_start_matches('(').trim_end_matches(')').rsplit_once('.')?;
        env.doc.resolve_type_name(owner).and_then(|ty| type_registry::resolve_property(ty, member))
    })
}

/// Runs `f` with `pos` as the diagnostics position (XAML-07), so a strict-mode record made while
/// a node applies (an unresolved `ThemeResource`, a `TemplateBinding` recorded during template
/// replay) carries the node's `file:line:column`. Permissive mode records nothing positioned,
/// so it skips building the position.
fn at_position<R>(doc: &DocumentInfo, pos: SourcePos, f: impl FnOnce() -> R) -> R {
    if !diagnostics::strict() {
        return f();
    }
    diagnostics::with_position(Some(xaml_position(doc, pos)), f)
}

fn xaml_position(doc: &DocumentInfo, pos: SourcePos) -> XamlPosition {
    XamlPosition {
        file: doc.file.to_string(),
        line: pos.line,
        column: pos.column,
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
    let doc = env.doc.clone();
    at_position(&doc, value_pos(value), || member_value_at(object, prop, value, env))
}

fn member_value_at(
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
                            convert_text(object, prop, &text).map(Some).map_err(|m| env.doc.error(*pos, m))
                        }
                        (provided, _) => Ok(provided),
                    }
                }
                Ok(None) => {
                    // `{}{0}` is the literal `{0}`.
                    let literal = text.strip_prefix("{}").unwrap_or(text);
                    let text = attribute_text(object, literal).map_err(|m| env.doc.error(*pos, m))?;
                    text_value(object, prop, &text, *pos, env).map(Some)
                }
                Err(error) => Err(XamlError::Parse(with_file(error, &env.doc.file))),
            }
        }
        ValueNode::Text(text, pos) => text_value(object, prop, text, *pos, env).map(Some),
        // `<Setter.Value><StaticResource ResourceKey="K"/></Setter.Value>`: the element form of
        // the markup extension, dispatched the same way.
        ValueNode::Object(node)
            if is_alias_element(node, TYPE_STATICRESOURCE, "StaticResource")
                || is_alias_element(node, TYPE_THEMERESOURCE, "ThemeResource") =>
        {
            let key = node
                .attribute("ResourceKey")
                .ok_or_else(|| env.doc.error(node.pos, format!("{} needs a ResourceKey", node.name)))?;
            let markup = format!("{{{} ResourceKey='{}'}}", node.local_name(), key.replace('\\', "\\\\").replace('\'', "\\'"));
            member_value(object, prop, &ValueNode::Attribute(markup, node.pos), env)
        }
        // `<Image.Source><Binding .../></Image.Source>`: the element form of `{Binding}`
        // attaches like the attribute form instead of assigning the Binding object.
        ValueNode::Object(node) if node.ty == Some(TypeIndex(TYPE_BINDING)) && prop.is_some_and(|p| !is_setter_value(p)) => {
            let Value::Object(binding) = build_value(node, env)? else {
                return Err(env.doc.error(node.pos, "Binding is not an object"));
            };
            uno_binding::BindingOperations::set_binding(object, prop.expect("checked"), &binding);
            Ok(None)
        }
        // Embedded theme data (`drop_unresolved_entries`): an element of an unported type
        // (`controls:AnimatedIcon`) becomes a placeholder `ContentControl` that keeps its
        // `x:Name`, so the rest of the template and its visual-state targets still resolve.
        ValueNode::Object(node)
            if env.template_mode()
                && env.doc.drop_unresolved_entries
                && node.ty.is_none()
                && env.doc.namespace(node.prefix()) != XamlNamespace::Xaml =>
        {
            record_deferred_error(env.doc.error(node.pos, format!("unknown type '{}'", node.name)));
            let placeholder = uno_element::ContentControl::create();
            if let Some(name) = node.directive(DirectiveKind::Name) {
                register_name(&placeholder, name, node, env)?;
            }
            Ok(Some(Value::Object(placeholder)))
        }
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
        Some(p) => literal_value(object, p, text).map_err(|m| env.doc.error(pos, m)),
        None => Ok(Value::Str(text.into())),
    }
}

/// Attribute text with an `ms-resource:` URI replaced by what it names.
pub(crate) fn attribute_text<'a>(object: &DependencyObject, text: &'a str) -> Result<Cow<'a, str>, String> {
    Ok(crate::xuid::resolve_ms_resource(object, text)?.map_or(Cow::Borrowed(text), Cow::Owned))
}

/// The value `prop` of `object` takes from literal text.
pub(crate) fn literal_value(object: &DependencyObject, prop: PropertyIndex, text: &str) -> Result<Value, String> {
    crate::xuid::check_font_uri(Some(object), prop, text)?;
    convert_text(object, prop, text)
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
) -> Result<Value, String> {
    let setter_target = if is_setter_value(prop) { Setter::property(object) } else { None };
    convert_attribute(prop, text, setter_target)
}

/// The conversion behind [`convert_text`], with the setter's target property supplied by the
/// caller instead of read from a live `Setter`: the loader and the compiler
/// ([`crate::front_end::convert_attribute`]) run this one body.
pub(crate) fn convert_attribute(
    prop: PropertyIndex,
    text: &str,
    setter_target: Option<PropertyIndex>,
) -> Result<Value, String> {
    let prop = if is_setter_value(prop) {
        match setter_target {
            Some(target) => target,
            // A `Setter.Target` setter keeps its text until the target resolves.
            None => return Ok(Value::Str(text.into())),
        }
    } else {
        prop
    };
    type_registry::convert_string(prop, text)
}

/// Assigns a value to a single-valued property.
fn assign(object: &DependencyObject, prop: PropertyIndex, value: Value) -> Result<(), String> {
    if is_setter_value(prop) && Setter::is_setter(object) {
        return Setter::set_value(object, value).map_err(|e| format!("{e:?}"));
    }
    object.set_value(prop, value).map_err(|e| format!("{e:?}"))
}

/// Adds one item to a collection-valued property.
pub(crate) fn add_item(object: &Strong<DependencyObject>, prop: PropertyIndex, item: Value) -> Result<(), String> {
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
        // `UIElement.KeyboardAccelerators` is created on first read (`GetDefaultValue2`).
        uno_meta::tables::PROP_UIELEMENT_KEYBOARDACCELERATORS => uno_element::KeyboardAcceleratorCollection::add(
            &uno_element::UIElement::keyboard_accelerators(object),
            &as_object(&item)?,
        )
        .map_err(|e| format!("{e:?}")),
        _ => {
            let present = object.get_value(prop);
            // `<Polygon.Points><StaticResource .../></Polygon.Points>` names the whole collection.
            if let Value::Object(whole) = &item
                && is_geometry_collection(whole.type_index())
                && metadata_api::property_info(prop).is_some_and(|info| info.value_type() == whole.type_index().0)
                && !matches!(&present, Value::Object(collection) if GeometryCollections::size(collection) > 0)
            {
                return object.set_value(prop, item).map_err(|e| format!("{e:?}"));
            }
            match present {
                Value::Object(collection) => add_to_collection(&collection, &item),
                // WinUI makes this collection on demand (`IsValueCreatedOnDemand`).
                _ if prop.0 == uno_meta::tables::PROP_SHAPE_STROKEDASHARRAY => {
                    let dashes = uno_element::DoubleCollection::create();
                    add_to_collection(&dashes, &item)?;
                    object.set_value(prop, Value::Object(dashes)).map_err(|e| format!("{e:?}"))
                }
                _ => Err("the property has no collection to add to".to_owned()),
            }
        }
    }
}

/// The collections whose items [`GeometryCollections`] holds.
fn is_geometry_collection(ty: TypeIndex) -> bool {
    [
        uno_meta::tables::TYPE_PATHFIGURECOLLECTION,
        uno_meta::tables::TYPE_PATHSEGMENTCOLLECTION,
        uno_meta::tables::TYPE_GEOMETRYCOLLECTION,
        uno_meta::tables::TYPE_POINTCOLLECTION,
        uno_meta::tables::TYPE_DOUBLECOLLECTION,
    ]
    .into_iter()
    .any(|base| metadata_api::is_assignable_from(TypeIndex(base), ty))
}

/// `IList.Add` on a collection object, through the collection's own API.
pub(crate) fn add_to_collection(collection: &Strong<DependencyObject>, item: &Value) -> Result<(), String> {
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
    } else if is_geometry_collection(ty) {
        GeometryCollections::append(collection, item).map(drop)
    } else if is(TYPE_DEPENDENCYOBJECTCOLLECTION) {
        DependencyObjectCollection::append(collection, item).map(drop)
    } else if is(TYPE_ITEMCOLLECTION) {
        ItemCollection::append(collection, item);
        Ok(())
    } else if [
        uno_meta::tables::TYPE_OBJECTKEYFRAMECOLLECTION,
        uno_meta::tables::TYPE_DOUBLEKEYFRAMECOLLECTION,
        uno_meta::tables::TYPE_COLORKEYFRAMECOLLECTION,
        uno_meta::tables::TYPE_POINTKEYFRAMECOLLECTION,
    ]
    .into_iter()
    .any(is)
    {
        // `<ObjectAnimationUsingKeyFrames>` content: each key frame is a `KeyFrames` add.
        return match item {
            Value::Object(frame) => {
                uno_anim::key_frame_collection::add(collection, &frame).map_err(|e| format!("{e:?}"))
            }
            _ => Err("expected a key frame".to_owned()),
        };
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

// --- Resource dictionaries ---------------------------------------------------------------

/// `<Border.Resources>`: one explicit `ResourceDictionary` element, or bare entries that make
/// an implicit dictionary.
fn resources_dictionary(
    member: &MemberNode,
    env: &mut Env<'_>,
) -> Result<Strong<DependencyObject>, XamlError> {
    if let [ValueNode::Object(child)] = member.values.as_slice()
        && child.ty.is_some_and(is_dictionary_type)
    {
        return match build_value(child, env)? {
            Value::Object(dictionary) => Ok(dictionary),
            _ => Err(env.doc.error(child.pos, "expected a ResourceDictionary")),
        };
    }
    let dictionary = ResourceDictionary::create();
    let depth = env.scope.len();
    env.scope.push(dictionary.clone());
    let mut keys = HashSet::new();
    let result = member.values.iter().try_for_each(|value| match value {
        ValueNode::Object(entry) => add_entry(&dictionary, entry, &mut keys, env),
        other => Err(env.doc.error(value_pos(other), "a resource dictionary takes elements, not text")),
    });
    env.scope.truncate(depth);
    result.map(|()| dictionary)
}

/// A `ResourceDictionary` element: `Source`, `ThemeDictionaries`, `MergedDictionaries` and the
/// keyed entries (`CResourceDictionary` population in WinUI's ObjectWriter).
fn populate_dictionary(
    dictionary: &Strong<DependencyObject>,
    node: &ObjectNode,
    env: &mut Env<'_>,
) -> Result<(), XamlError> {
    env.scope.push(dictionary.clone());
    // `Source` loads first: inline entries then add to (or replace) what it brought.
    let mut members: Vec<&MemberNode> = node.members.iter().collect();
    members.sort_by_key(|m| u8::from(m.prop.map(|p| p.0) != Some(PROP_RESOURCEDICTIONARY_SOURCE)));
    let mut keys = HashSet::new();
    for member in members {
        match member.prop.map(|p| p.0) {
            Some(PROP_RESOURCEDICTIONARY_SOURCE) => {
                let text = single_text(member, env)?;
                let uri = crate::loader::resolve_uri(env.doc.base_uri.as_deref(), &text);
                // Validate before `Uri::parse` can normalise a `..` away (T-06-06).
                uno_imaging::ms_appx::resolve(&uri).map_err(|e| {
                    env.doc.error(member.pos, format!("ResourceDictionary.Source '{text}': {e}"))
                })?;
                ResourceDictionary::set_source(dictionary, &uri)
                    .and_then(|_| ResourceDictionary::load_source(dictionary))
                    .map_err(|e| env.doc.error(member.pos, format!("ResourceDictionary.Source: {e}")))?;
            }
            Some(PROP_RESOURCEDICTIONARY_THEMEDICTIONARIES) => {
                for value in &member.values {
                    let ValueNode::Object(child) = value else {
                        return Err(env.doc.error(value_pos(value), "ThemeDictionaries takes dictionaries"));
                    };
                    let key = child
                        .directive(DirectiveKind::Key)
                        .ok_or_else(|| env.doc.error(child.pos, "a theme dictionary needs an x:Key"))?;
                    let theme_dictionary = dictionary_value(child, env)?;
                    ResourceDictionary::add_theme_dictionary(dictionary, key, theme_dictionary)
                        .map_err(|e| env.doc.error(child.pos, format!("ThemeDictionaries: {e}")))?;
                }
            }
            Some(PROP_RESOURCEDICTIONARY_MERGEDDICTIONARIES) => {
                for value in &member.values {
                    let ValueNode::Object(child) = value else {
                        return Err(env.doc.error(value_pos(value), "MergedDictionaries takes dictionaries"));
                    };
                    let merged = dictionary_value(child, env)?;
                    ResourceDictionary::merge(dictionary, &merged)
                        .map_err(|e| env.doc.error(child.pos, format!("MergedDictionaries: {e}")))?;
                }
            }
            _ if member.implicit => {
                for value in &member.values {
                    match value {
                        ValueNode::Object(entry) => add_entry(dictionary, entry, &mut keys, env)?,
                        other => {
                            return Err(env.doc.error(value_pos(other), "a resource dictionary takes elements, not text"));
                        }
                    }
                }
            }
            // A property of a `ResourceDictionary` subclass (a host type's own dependency
            // property, `Subclassed_Dictionary_With_Property.Test`): an ordinary member.
            Some(_) if dictionary.type_index().0 != TYPE_RESOURCEDICTIONARY => {
                apply_member(dictionary, node, member, env)?;
            }
            _ => {
                return Err(env.doc.error(member.pos, format!("unknown member '{}' on '{}'", member.name, node.name)));
            }
        }
    }
    Ok(())
}

/// `ResourceDictionary` or a subclass of it (a host `ResourceDictionary` subclass, ABI-02).
fn is_dictionary_type(ty: TypeIndex) -> bool {
    metadata_api::is_assignable_from(TypeIndex(TYPE_RESOURCEDICTIONARY), ty)
}

/// A nested `<ResourceDictionary>` (theme or merged dictionary).
fn dictionary_value(node: &ObjectNode, env: &mut Env<'_>) -> Result<Strong<DependencyObject>, XamlError> {
    if !node.ty.is_some_and(is_dictionary_type) {
        return Err(env.doc.error(node.pos, format!("'{}' is not a ResourceDictionary", node.name)));
    }
    match build_value(node, env)? {
        Value::Object(dictionary) => Ok(dictionary),
        _ => Err(env.doc.error(node.pos, "expected a ResourceDictionary")),
    }
}

/// What a lazy dictionary entry builds when it is first looked up.
enum EntryKind {
    /// `<StaticResource x:Key="A" ResourceKey="B"/>`: B in the enclosing dictionaries.
    StaticAlias(ResourceKey),
    /// `<ThemeResource x:Key="A" ResourceKey="B"/>`: B under the lookup's theme, every lookup.
    ThemeAlias(ResourceKey),
    /// Any other element.
    Element(ObjectNode),
}

/// The context object of a XAML-built lazy entry.
struct EntryRecipe {
    doc: Rc<DocumentInfo>,
    /// The entry's element, where a failure of an alias is reported.
    pos: SourcePos,
    kind: EntryKind,
    /// The dictionaries around the owning dictionary at load time, nearest last. Weak: an entry
    /// must not keep its own enclosing dictionaries alive (they own the entry).
    outer: Vec<Weak<DependencyObject>>,
    /// For a storyboard outside a template: the root of its document, where its target names are.
    root: Option<Weak<DependencyObject>>,
}

fn is_alias_element(node: &ObjectNode, ty: u32, local: &str) -> bool {
    node.ty.is_some_and(|t| t.0 == ty) || (node.ty.is_none() && node.local_name() == local && node.prefix().is_none())
}

/// The key an entry is stored under: `x:Key`, else `x:Name`, else the implicit key
/// (`Style.TargetType`, `DataTemplate.DataType`, or the element's own type).
fn entry_key(node: &ObjectNode, env: &Env<'_>) -> Result<ResourceKey, XamlError> {
    // An entry with no `x:Key` but an `x:Name` is keyed by its name (WinUI/Uno dictionaries).
    if let Some(key) = node.directive(DirectiveKind::Key).or_else(|| node.directive(DirectiveKind::Name)) {
        return Ok(ResourceKey::string(key));
    }
    if node.ty.is_some_and(|ty| ty.0 == TYPE_STYLE)
        && let Some(target) = node.attribute("TargetType")
    {
        return type_name_text(target, node.pos, env).map(ResourceKey::type_key);
    }
    if node.ty.is_some_and(|ty| ty.0 == TYPE_DATATEMPLATE)
        && let Some(data_type) = node.attribute("DataType").or_else(|| node.attribute("x:DataType"))
    {
        return type_name_text(data_type, node.pos, env).map(ResourceKey::type_key);
    }
    match node.ty {
        Some(ty) if !is_alias_element(node, TYPE_STATICRESOURCE, "StaticResource")
            && !is_alias_element(node, TYPE_THEMERESOURCE, "ThemeResource") =>
        {
            Ok(ResourceKey::type_key(ty))
        }
        _ => Err(env.doc.error(node.pos, format!("'{}' in a resource dictionary needs an x:Key", node.name))),
    }
}

/// Adds one entry as a lazy factory (`insert_lazy`): the element is built on first lookup,
/// once the whole dictionary exists, so forward `{StaticResource}` references resolve.
fn add_entry(
    dictionary: &Strong<DependencyObject>,
    node: &ObjectNode,
    keys: &mut HashSet<ResourceKey>,
    env: &mut Env<'_>,
) -> Result<(), XamlError> {
    let key = match entry_key(node, env) {
        Err(error) if env.doc.drop_unresolved_entries => {
            DROPPED_ENTRIES.with(|dropped| dropped.borrow_mut().push(error));
            return Ok(());
        }
        key => key?,
    };
    if !is_alias_element(node, TYPE_STATICRESOURCE, "StaticResource")
        && !is_alias_element(node, TYPE_THEMERESOURCE, "ThemeResource")
        && env.doc.drop_unresolved_entries
    {
        // The entry's own type must resolve; unknown elements inside a template member are
        // skipped by `validate(.., true)` instead.
        if node.ty.is_none() && env.doc.namespace(node.prefix()) != XamlNamespace::Xaml {
            let error = env.doc.error(node.pos, format!("unknown type '{}'", node.name));
            DROPPED_ENTRIES.with(|dropped| dropped.borrow_mut().push(error));
            return Ok(());
        }
        if let Err(error) = validate(node, &env.doc, true) {
            DROPPED_ENTRIES.with(|dropped| dropped.borrow_mut().push(error));
            return Ok(());
        }
    }
    if !keys.insert(key.clone()) {
        return Err(env.doc.error(node.pos, format!("the dictionary already has an entry with key {key:?}")));
    }
    let alias = |env: &Env<'_>| {
        node.attribute("ResourceKey")
            .filter(|k| !k.is_empty())
            .map(ResourceKey::string)
            .ok_or_else(|| env.doc.error(node.pos, format!("{} needs a ResourceKey", node.name)))
    };
    let kind = if is_alias_element(node, TYPE_STATICRESOURCE, "StaticResource") {
        EntryKind::StaticAlias(alias(env)?)
    } else if is_alias_element(node, TYPE_THEMERESOURCE, "ThemeResource") {
        EntryKind::ThemeAlias(alias(env)?)
    } else {
        validate(node, &env.doc, env.doc.drop_unresolved_entries)?;
        validate_events(node, &env.doc)?;
        EntryKind::Element(node.clone())
    };
    // The owning dictionary is the last scope entry; the factory reaches it through
    // `LazyContext::dictionary`, so only the dictionaries around it are captured.
    let outer = env.scope[..env.scope.len().saturating_sub(1)].iter().map(Strong::downgrade).collect();
    let not_shared = matches!(kind, EntryKind::ThemeAlias(_))
        || node.directive(DirectiveKind::Shared).is_some_and(|v| v.trim().eq_ignore_ascii_case("false"));
    let root = (node.ty.is_some_and(|ty| ty.0 == TYPE_STORYBOARD) && !env.template_mode())
        .then(|| env.root.as_ref().map(Strong::downgrade))
        .flatten();
    let recipe: Rc<dyn std::any::Any> = Rc::new(EntryRecipe {
        doc: env.doc.clone(),
        pos: node.pos,
        kind,
        outer,
        root,
    });
    if not_shared {
        ResourceDictionary::insert_not_shared_with_context(dictionary, key, materialize_entry, recipe);
    } else {
        ResourceDictionary::insert_lazy_with_context(dictionary, key, materialize_entry, recipe);
    }
    Ok(())
}

thread_local! {
    /// Entry recipes being materialized on this thread (a self-referencing entry would recurse).
    static MATERIALIZING: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// Errors from work the loader defers past `load` (lazy entries, template instances).
    static DEFERRED_ERRORS: RefCell<Vec<XamlError>> = const { RefCell::new(Vec::new()) };
    /// Entries left out under `ParseOptions::drop_unresolved_entries`.
    static DROPPED_ENTRIES: RefCell<Vec<XamlError>> = const { RefCell::new(Vec::new()) };
}

/// Takes the dictionary entries this thread's loads left out under
/// `ParseOptions::drop_unresolved_entries`: each is the load error the entry would have raised.
pub fn take_dropped_entries() -> Vec<XamlError> {
    DROPPED_ENTRIES.with(|dropped| std::mem::take(&mut *dropped.borrow_mut()))
}

/// Bounded like the diagnostic records (T-06-08): further errors are dropped until the next
/// [`take_deferred_errors`], so an app that never drains them does not grow without limit
/// (06-REVIEW WR-07).
pub(crate) fn record_deferred_error(error: XamlError) {
    DEFERRED_ERRORS.with(|errors| {
        let mut errors = errors.borrow_mut();
        if errors.len() < uno_props::diagnostics::MAX_DIAGNOSTIC_RECORDS {
            errors.push(error);
        }
    });
}

/// Records a failure found while a compiled page runs, at its position in the XAML source. The
/// code that `uno-xamlc` generates calls this and leaves the property unset, because the
/// activation of a compiled page cannot return an error. [`take_deferred_errors`] reads it.
pub fn report_deferred_error(file: &str, line: u32, column: u32, message: impl Into<String>) {
    record_deferred_error(XamlError::at(file, SourcePos { file: 0, line, column }, message));
}

/// Takes the errors raised by deferred work on this thread: a lazy dictionary entry that
/// failed to build on first lookup (it materializes as `Null`), a template member that
/// failed while an instance was replayed, or a failure in a compiled page. At most
/// [`uno_props::diagnostics::MAX_DIAGNOSTIC_RECORDS`] are kept between takes.
pub fn take_deferred_errors() -> Vec<XamlError> {
    DEFERRED_ERRORS.with(|errors| std::mem::take(&mut *errors.borrow_mut()))
}

/// Resolves an alias key through the entry's dictionary (skipped when the alias names its own
/// key: `<StaticResource x:Key="A" ResourceKey="A"/>` reaches an outer `A`), the captured outer
/// dictionaries, then the application.
fn resolve_alias(key: &ResourceKey, ctx: &LazyContext, outer: &[Strong<DependencyObject>]) -> Option<Value> {
    if let ResourceKey::String(name) = key
        && let Some(value) = uno_styling::framework_theming::system_resource(name)
    {
        return Some(value);
    }
    let (theme, high_contrast) = (ctx.theme(), ctx.high_contrast());
    let own = (key != ctx.key()).then(|| ctx.dictionary().clone());
    own.into_iter()
        .chain(outer.iter().rev().cloned())
        .find_map(|dictionary| ResourceDictionary::lookup(&dictionary, key, theme, high_contrast))
        .or_else(|| {
            let application = uno_styling::application_resources()?;
            ResourceDictionary::lookup(&application, key, theme, high_contrast)
        })
        // Uno's system-dictionary fallback (the framework's generic.xaml system colors and
        // `SystemControl*Brush`es), as the element lookup ends (`resource_resolver::lookup`).
        .or_else(|| match key {
            ResourceKey::String(name) => {
                uno_styling::framework_theming::built_in_system_resource(name, theme, high_contrast)
            }
            ResourceKey::Type(_) => None,
        })
}

/// The lazy factory of every XAML-built entry.
fn materialize_entry(ctx: &LazyContext) -> Value {
    let Some(recipe) = ctx.ctx().and_then(|c| c.clone().downcast::<EntryRecipe>().ok()) else {
        return Value::Null;
    };
    let id = Rc::as_ptr(&recipe) as usize;
    let reentered = MATERIALIZING.with(|stack| {
        let mut stack = stack.borrow_mut();
        let reentered = stack.contains(&id);
        if !reentered {
            stack.push(id);
        }
        reentered
    });
    let failure = |message: String| XamlError::at(&recipe.doc.file, recipe.pos, message);
    if reentered {
        record_deferred_error(failure(format!("resource {:?} refers to itself", ctx.key())));
        return Value::Null;
    }
    let outer: Vec<Strong<DependencyObject>> = recipe.outer.iter().filter_map(Weak::upgrade).collect();
    let result = match &recipe.kind {
        EntryKind::StaticAlias(key) | EntryKind::ThemeAlias(key) => resolve_alias(key, ctx, &outer)
            .ok_or_else(|| failure(format!("cannot find a resource with key {key:?}"))),
        EntryKind::Element(node) => {
            let mut scope = outer;
            scope.push(ctx.dictionary().clone());
            let mut env = Env {
                doc: recipe.doc.clone(),
                root: None,
                inline_page: None,
                scope,
                target_type: None,
                template: None,
            };
            let built = build_value(node, &mut env);
            // The storyboard was built as the root of its own namescope, so that the names in it
            // stay out of the page's: an unshared entry would register them twice.
            if let Ok(Value::Object(storyboard)) = &built
                && let Some(root) = recipe.root.as_ref().and_then(Weak::upgrade)
            {
                namescope::remove_name_scope(storyboard);
                storyboard.set_parent(Some(&root));
            }
            built
        }
    };
    MATERIALIZING.with(|stack| stack.borrow_mut().retain(|entry| *entry != id));
    result.unwrap_or_else(|error| {
        record_deferred_error(error);
        Value::Null
    })
}

// --- Templates ---------------------------------------------------------------------------

/// What a template instance replays: the content element and the document it came from.
struct TemplateRecipe {
    doc: Rc<DocumentInfo>,
    content: ObjectNode,
    target_type: Option<TypeIndex>,
}

/// The template's content element: the one object of its implicit content.
fn template_content<'n>(node: &'n ObjectNode, env: &Env<'_>) -> Result<Option<&'n ObjectNode>, XamlError> {
    let mut content = None;
    for member in &node.members {
        if !member.implicit {
            match member.name.as_str() {
                "TargetType" | "DataType" | "x:DataType" => continue,
                _ => {
                    return Err(env.doc.error(member.pos, format!("unknown member '{}' on '{}'", member.name, node.name)));
                }
            }
        }
        for value in &member.values {
            match value {
                ValueNode::Object(child) if content.is_none() => content = Some(child),
                other => return Err(env.doc.error(value_pos(other), format!("'{}' takes a single root element", node.name))),
            }
        }
    }
    Ok(content)
}

/// `<ControlTemplate>`, `<DataTemplate>`, `<ItemsPanelTemplate>`: the content is validated and
/// kept as a recipe; nothing is instantiated at load time (D-10). The dictionaries around the
/// template are captured as its definition `ResourceScope`.
fn build_template(node: &ObjectNode, ty: TypeIndex, env: &mut Env<'_>) -> Result<Strong<DependencyObject>, XamlError> {
    let target_type = match node.attribute("TargetType") {
        Some(text) => Some(type_name_text(text, node.pos, env)?),
        None => None,
    };
    let content = template_content(node, env)?;
    if let Some(content) = content {
        validate(content, &env.doc, env.doc.drop_unresolved_entries)?;
        validate_events(content, &env.doc)?;
    }
    let factory = content.map(|content| {
        let recipe: Rc<dyn std::any::Any> = Rc::new(TemplateRecipe {
            doc: env.doc.clone(),
            content: content.clone(),
            target_type,
        });
        TemplateFactory::with_context(replay_template_ir, recipe)
    });
    let scope = env.scope_nearest_first();
    let template = match (ty.0, factory) {
        (TYPE_CONTROLTEMPLATE, Some(factory)) => ControlTemplate::create_with_scope(target_type, factory, scope),
        (TYPE_DATATEMPLATE, Some(factory)) => DataTemplate::create_with_scope(factory, scope),
        (_, Some(factory)) => {
            let template = ItemsPanelTemplate::create(factory);
            FrameworkTemplate::set_resource_scope(&template, scope);
            template
        }
        (_, None) => {
            // An empty template: no recipe (`HasContent` is false).
            let template = uno_element::activate_type(ty)
                .map_err(|e| env.doc.error(node.pos, format!("cannot create '{}': {e}", node.name)))?;
            if ty.0 == TYPE_CONTROLTEMPLATE {
                ControlTemplate::set_target_type(&template, target_type);
            }
            FrameworkTemplate::set_resource_scope(&template, scope);
            template
        }
    };
    FrameworkTemplate::set_origin(&template, Some(xaml_position(&env.doc, node.pos)));
    if let Some(name) = node.directive(DirectiveKind::Name) {
        register_name(&template, name, node, env)?;
    }
    Ok(template)
}

/// The recipe every XAML template runs (`TemplateFactory::instantiate`): replays the stored
/// content against the instance's `TemplateContext` (template namescope, `TemplateBinding`s,
/// definition resource scope). The recipe was validated at load; a member that still fails
/// is reported through [`take_deferred_errors`].
fn replay_template_ir(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let Some(recipe) = cx.ctx().cloned().and_then(|c| c.downcast::<TemplateRecipe>().ok()) else {
        // Only `build_template` creates this factory, always with a `TemplateRecipe`.
        return Border::create();
    };
    let scope = cx.resource_scope().dictionaries().iter().rev().cloned().collect();
    let mut env = Env {
        doc: recipe.doc.clone(),
        root: None,
        inline_page: None,
        scope,
        target_type: recipe.target_type,
        template: Some(cx),
    };
    match build_value(&recipe.content, &mut env) {
        Ok(Value::Object(root)) => root,
        Ok(_) => {
            record_deferred_error(env.doc.error(recipe.content.pos, "a template root must be an object"));
            Border::create()
        }
        Err(error) => {
            record_deferred_error(error);
            Border::create()
        }
    }
}

/// Load-time check of a deferred subtree (template content, dictionary entry): every element
/// names a known type that can be created, so a recipe never half-builds later (T-06-07).
pub(crate) fn validate(
    root: &ObjectNode,
    doc: &DocumentInfo,
    drop_unknown: bool,
) -> Result<(), XamlError> {
    crate::deferred::check_not_root(root, doc)?;
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let intrinsic = doc.namespace(node.prefix()) == XamlNamespace::Xaml;
        if !intrinsic {
            let Some(ty) = node.ty else {
                // Embedded theme data (`drop_unresolved_entries`): an element of an unported
                // type inside a template (`controls:AnimatedIcon`, deferred-v2 REND-05) is
                // skipped with its subtree so the rest of the template still loads; its name
                // is recorded for `cargo xtask corpus-unknowns`.
                if drop_unknown {
                    record_deferred_error(doc.error(node.pos, format!("unknown type '{}'", node.name)));
                    continue;
                }
                return Err(doc.error(node.pos, format!("unknown type '{}'", node.name)));
            };
            let flags = metadata_api::type_info(ty).map_or(0, |info| info.flags());
            if type_kind(ty) == Some(TypeKind::Class) && flags & (TYPE_FLAG_ABSTRACT | TYPE_FLAG_STATIC) != 0 {
                return Err(doc.error(node.pos, format!("cannot create '{}': type is not activatable", node.name)));
            }
        }
        for member in &node.members {
            for value in &member.values {
                if let ValueNode::Object(child) = value {
                    stack.push(child);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_errors_are_bounded_between_takes() {
        // 06-REVIEW WR-07: a template that keeps failing must not grow the list forever.
        let _ = take_deferred_errors();
        let max = uno_props::diagnostics::MAX_DIAGNOSTIC_RECORDS;
        for _ in 0..max + 10 {
            record_deferred_error(XamlError::at("a.xaml", SourcePos::default(), "unresolved"));
        }
        assert_eq!(take_deferred_errors().len(), max);
        record_deferred_error(XamlError::at("a.xaml", SourcePos::default(), "again"));
        assert_eq!(take_deferred_errors().len(), 1, "a take makes room again");
    }
}
