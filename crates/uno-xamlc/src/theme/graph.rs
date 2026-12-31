//! The ordered dictionary merge projected onto builder indices. Keep every
//! theme variant, since the active theme can change after installation.
use super::{
    Unit,
    created::{By, created, created_by_properties},
    walk,
};
use crate::{CompileError, Job, front_end};
use std::collections::{BTreeMap, BTreeSet};
use uno_meta::{
    metadata_api::{self, TypeIndex},
    tables::*,
};
use uno_xaml::{
    DirectiveKind, SchemaContext,
    markup_extensions::{
        Builtin, MarkupArgument, MarkupExtensionValue, builtin, parse_markup_extension,
        resource_key,
    },
    namespace::PlatformProfile,
    object_writer::{ObjectNode, ValueNode},
};

#[derive(Default)]
pub(super) struct Graph {
    pub paths: Vec<String>,
    pub keys: BTreeMap<String, BTreeMap<String, usize>>,
    styles: BTreeMap<TypeIndex, BTreeMap<String, usize>>,
    pub edges: Vec<BTreeSet<usize>>,
    // The permissive corpus may refer to system resources or unported keys.
    // Keep those distinct from page seeds, which must resolve.
    pub unresolved: BTreeMap<usize, BTreeSet<String>>,
    pub base: Vec<usize>,
}

fn define(variants: &mut BTreeMap<String, usize>, theme: Option<&str>, index: usize) {
    if theme.is_some() {
        variants.remove("");
    }
    variants.insert(theme.unwrap_or_default().into(), index);
}

#[test]
fn last_definition_wins_per_variant_and_hides_earlier_top_level() {
    let mut providers = BTreeMap::new();
    define(&mut providers, None, 0);
    define(&mut providers, Some("Default"), 1);
    define(&mut providers, Some("Light"), 2);
    define(&mut providers, Some("Default"), 3);
    assert_eq!(
        providers,
        BTreeMap::from([("Default".into(), 3), ("Light".into(), 2)])
    );
}

impl Graph {
    pub fn load(profile: PlatformProfile) -> Result<Self, CompileError> {
        // The installed builders are generated from this corpus, independently
        // of the app's dynamic type registrations.
        let job = Job {
            xaml_dir: std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../uno-theme-fluent/corpus/Resources"),
            out_dir: Default::default(),
            profile: Default::default(),
            code_behind_dir: None,
            types_file: None,
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        };
        let sources = crate::sources(&job)?;
        if sources.is_empty() {
            return Err(crate::error(&job.xaml_dir, "no theme files"));
        }
        let mut graph = Self::default();
        let options = front_end::theme_options(profile);
        let mut refs = Vec::new();
        for (i, (file, text)) in sources.into_iter().enumerate() {
            let folded = front_end::load_ir(&text, &file, &options)?;
            let schema = SchemaContext::new(&folded.doc, None, true);
            let [root] = folded.roots.as_slice() else {
                return Err(crate::error(
                    file.as_ref(),
                    "expected one ResourceDictionary",
                ));
            };
            if file.starts_with("Priority01/") || file.starts_with("PriorityOverlay/") {
                graph.base.push(i);
            }
            let mut outgoing = References::default();
            walk(root, None, &schema, &mut |node, theme| {
                // References belong to the entire source unit, even in
                // templates whose members are not yet activatable. Only
                // surviving entries can satisfy a reference, however.
                outgoing.collect(node, &schema)?;
                let Some(node) = Unit::prepared(node, &schema)? else {
                    return Ok(());
                };
                if let Some(key) = node
                    .directive(DirectiveKind::Key)
                    .or_else(|| node.directive(DirectiveKind::Name))
                {
                    define(graph.keys.entry(key.into()).or_default(), theme, i);
                } else if node.ty == Some(TypeIndex(TYPE_STYLE))
                    && let Some(ty) = node
                        .attribute("TargetType")
                        .and_then(|name| schema.resolve_type_name(name))
                {
                    define(graph.styles.entry(ty).or_default(), theme, i);
                    // HyperLinkButton_Partial.cpp:207 reads this directive in
                    // code, outside the control template. Keep its provider
                    // even when the app has no inline Hyperlink elements.
                    if ty.0 == TYPE_HYPERLINKBUTTON {
                        outgoing.keys.insert("HyperlinkUnderlineVisible".into());
                    }
                }
                Ok(())
            })?;
            graph.paths.push(file);
            refs.push(outgoing);
        }
        for (i, outgoing) in refs.into_iter().enumerate() {
            let mut edges = BTreeSet::new();
            for ty in outgoing.types {
                for ty in std::iter::once(ty).chain(created(By::Type(ty.0))) {
                    if let Some(styles) = graph.style(ty) {
                        edges.extend(styles.values());
                    }
                }
            }
            for key in outgoing.keys {
                if let Some(variants) = graph.keys.get(&key) {
                    edges.extend(variants.values());
                } else {
                    graph.unresolved.entry(i).or_default().insert(key);
                }
            }
            graph.edges.push(edges);
        }
        Ok(graph)
    }

    pub fn style(&self, ty: TypeIndex) -> Option<&BTreeMap<String, usize>> {
        std::iter::once(ty)
            .chain(metadata_api::bases(ty))
            .find_map(|t| self.styles.get(&t))
    }
}

#[derive(Default)]
struct References {
    keys: BTreeSet<String>,
    types: BTreeSet<TypeIndex>,
}

impl References {
    fn collect(&mut self, node: &ObjectNode, schema: &SchemaContext) -> Result<(), CompileError> {
        if let Some(ty) = node.ty {
            self.types.insert(ty);
        }
        self.types.extend(created_by_properties(node, schema));
        visit_keys(node, schema, "", &mut |key, _| {
            self.keys.insert(key);
        })?;
        for member in &node.members {
            for value in &member.values {
                if let ValueNode::Object(child) = value {
                    self.collect(child, schema)?;
                }
            }
        }
        Ok(())
    }
}

// Use the same namespace and argument rules as emit::markup, including
// nested extension arguments and dictionary aliases in object form.
pub(super) fn visit_keys(
    node: &ObjectNode,
    schema: &SchemaContext,
    source: &str,
    visit: &mut impl FnMut(String, uno_xaml::SourcePos),
) -> Result<(), CompileError> {
    for member in &node.members {
        for value in &member.values {
            if let ValueNode::Attribute(text, pos) = value {
                if member.name == "ResourceKey"
                    && matches!(
                        node.ty.map(|t| t.0),
                        Some(TYPE_STATICRESOURCE | TYPE_THEMERESOURCE)
                    )
                {
                    visit(text.clone(), crate::bind::position(source, *pos, text, 0));
                    continue;
                }
                // x:Bind has its own grammar. Only its Converter names a resource.
                let binding = if crate::bind::is_binding(text) {
                    crate::bind::parse_binding(text)
                        .map_err(|e| crate::bind::syntax_error(source, schema, *pos, text, e))?
                        .options
                        .remove("Converter")
                } else {
                    Some(text.clone())
                };
                if let Some(extension) = binding.filter(|text| text.starts_with('{'))
                    && let Some(ext) = parse_markup_extension(
                        &extension,
                        crate::bind::position(source, *pos, text, 0),
                    )
                    .map_err(|e| schema.error(*pos, e.message))?
                {
                    extension_keys(&ext, schema, visit)?;
                }
            }
        }
    }
    Ok(())
}

fn extension_keys(
    ext: &MarkupExtensionValue,
    schema: &SchemaContext,
    visit: &mut impl FnMut(String, uno_xaml::SourcePos),
) -> Result<(), CompileError> {
    if matches!(
        builtin(ext, schema.namespace(ext.prefix())),
        Some(Builtin::StaticResource | Builtin::ThemeResource)
    ) {
        visit(
            resource_key(ext).map_err(|e| schema.error(ext.pos, e.to_string()))?,
            ext.pos,
        );
    }
    for arg in ext
        .positional
        .iter()
        .chain(ext.named.iter().map(|(_, arg)| arg))
    {
        if let MarkupArgument::Extension(inner) = arg {
            extension_keys(inner, schema, visit)?;
        }
    }
    Ok(())
}
