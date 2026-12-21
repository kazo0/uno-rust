//! The ordered dictionary merge projected onto builder indices. Keep every
//! theme variant, since the active theme can change after installation.
use super::{Unit, walk};
use crate::{CompileError, Job, front_end};
use std::collections::{BTreeMap, BTreeSet};
use uno_meta::{
    metadata_api::{self, TypeIndex},
    tables::*,
};
use uno_xaml::{
    DirectiveKind, SchemaContext,
    markup_extensions::{MarkupArgument, MarkupExtensionValue, parse_markup_extension},
    object_writer::{ObjectNode, ValueNode},
};

#[derive(Default)]
pub(super) struct Graph {
    pub paths: Vec<String>,
    pub keys: BTreeMap<String, BTreeMap<String, usize>>,
    styles: BTreeMap<TypeIndex, BTreeMap<String, usize>>,
    pub edges: Vec<BTreeSet<usize>>,
    pub base: Vec<usize>,
}

fn define(variants: &mut BTreeMap<String, usize>, theme: Option<&str>, index: usize) {
    if theme.is_some() {
        variants.remove("");
    }
    variants.insert(theme.unwrap_or_default().into(), index);
}

impl Graph {
    pub fn load() -> Result<Self, CompileError> {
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
        };
        let sources = crate::sources(&job)?;
        if sources.is_empty() {
            return Err(crate::error(&job.xaml_dir, "no theme files"));
        }
        let mut graph = Self::default();
        let options = front_end::theme_options(job.profile);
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
                }
                outgoing.collect(&node);
                Ok(())
            })?;
            graph.paths.push(file);
            refs.push(outgoing);
        }
        for outgoing in refs {
            let mut edges = BTreeSet::new();
            for ty in outgoing.types {
                if let Some(styles) = graph.style(ty) {
                    edges.extend(styles.values());
                }
            }
            for key in outgoing.keys {
                if let Some(variants) = graph.keys.get(&key) {
                    edges.extend(variants.values());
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
    fn collect(&mut self, node: &ObjectNode) {
        if let Some(ty) = node.ty {
            self.types.insert(ty);
        }
        if matches!(
            node.ty.map(|t| t.0),
            Some(TYPE_STATICRESOURCE | TYPE_THEMERESOURCE)
        ) && let Some(key) = node.attribute("ResourceKey")
        {
            self.keys.insert(key.into());
        }
        for member in &node.members {
            for value in &member.values {
                match value {
                    ValueNode::Object(child) => self.collect(child),
                    ValueNode::Attribute(text, pos) => {
                        if let Ok(Some(ext)) = parse_markup_extension(text, *pos) {
                            extension_keys(&ext, &mut |key, _| {
                                self.keys.insert(key.into());
                            });
                        }
                    }
                    ValueNode::Text(..) => {}
                }
            }
        }
    }
}

pub(super) fn extension_keys(
    ext: &MarkupExtensionValue,
    visit: &mut impl FnMut(&str, uno_xaml::SourcePos),
) {
    if matches!(ext.local_name(), "StaticResource" | "ThemeResource")
        && let Some(MarkupArgument::Text(key)) = ext.argument("ResourceKey", 0)
    {
        visit(key, ext.pos);
    }
    for arg in ext
        .positional
        .iter()
        .chain(ext.named.iter().map(|(_, arg)| arg))
    {
        if let MarkupArgument::Extension(inner) = arg {
            extension_keys(inner, visit);
        }
    }
}
