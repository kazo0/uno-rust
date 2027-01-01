//! Build mode is selected from the source directive, never from an emission error.
use crate::{CompileError, Job};
use crate::emit::resources::is_dictionary;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uno_meta::tables::{TYPE_PAGE, TYPE_USERCONTROL};
use uno_xaml::{
    DirectiveKind, SchemaContext, SourcePos, XamlDocument, XamlNode,
    markup_extensions::parse_markup_extension,
    namespace::PlatformProfile,
    object_writer::{ObjectNode, ValueNode},
};

/// `xamlc:Compile="False"` on this element. Its value is checked by [`Coverage::record`].
pub(crate) fn opted_out(node: &ObjectNode) -> bool {
    node.directive(DirectiveKind::Compile)
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"))
}

/// Whether a prefix of a platform kept something in `doc` or left it out.
pub(crate) fn platform_prefixes(doc: &XamlDocument, profile: PlatformProfile) -> bool {
    doc.conditional.iter().any(|(_, prefix, _)| profile.keeps(prefix).is_some())
}

/// A `Source` given by a markup extension, which is known only when the page runs.
pub(crate) fn is_computed(source: &str) -> bool {
    source.starts_with('{') && !source.starts_with("{}")
}

/// The lower-case package path that `source` in `file` names. This is the one rule for whether
/// a Source names a file of the compile set: the build check and theme reachability both use it.
/// It follows the generated `resources::source` and `Uri::combine`, which resolve a relative and
/// a rooted path below `ms-resource:///Files/`, drop a `..` above the root of the URI and keep
/// empty segments.
pub(crate) fn package_path(file: &str, source: &str) -> String {
    let source = source.to_ascii_lowercase();
    let folder = file.rfind('/').map_or("", |end| &file[..=end]);
    let path = if let Some(path) = source.strip_prefix("ms-appx:///") {
        format!("files/{}", without_dots(path))
    } else if let Some(path) = source.strip_prefix("ms-resource:///") {
        without_dots(path)
    } else if source.contains(':') {
        // No file: another scheme, or a URI with a host.
        return source;
    } else if source.starts_with('/') {
        without_dots(&format!("files/{}", source.trim_start_matches('/')))
    } else {
        without_dots(&format!("files/{folder}{source}").to_ascii_lowercase())
    };
    // A path that leaves the package keeps a "..", so it never matches a file.
    path.strip_prefix("files/")
        .map_or_else(|| format!("../{path}"), str::to_owned)
}

fn without_dots(path: &str) -> String {
    let mut parts = Vec::new();
    for segment in path.split('/') {
        match segment {
            "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(segment),
        }
    }
    if path.ends_with("/.") || path.ends_with("/..") {
        parts.push("");
    }
    parts.join("/")
}

/// Every ResourceDictionary with a Source in `node`, and the position of that Source.
fn sourced<'a>(node: &'a ObjectNode, found: &mut Vec<(&'a ObjectNode, &'a str, SourcePos)>) {
    for member in &node.members {
        if !member.implicit
            && member.name == "Source"
            && is_dictionary(node)
            && let [ValueNode::Attribute(source, _)] = member.values.as_slice()
        {
            found.push((node, source, member.pos));
        }
        for value in &member.values {
            if let ValueNode::Object(child) = value {
                sourced(child, found);
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Coverage {
    /// The package path of every dictionary in the compile set, in lower case.
    pub dictionaries: BTreeSet<String>,
    /// Whether a prefix of a platform kept something or left it out.
    pub platform_prefixes: bool,
    pages: Vec<Value>,
}

impl Coverage {
    /// Validates the opt-outs of one file and records them. Returns whether the loader reads the
    /// whole file.
    // Sources are visited in package-path order. Validate even on the opt-out path.
    pub fn record(
        &mut self,
        file: &str,
        class: &str,
        profile: PlatformProfile,
        doc: &XamlDocument,
        root: &ObjectNode,
        schema: &SchemaContext,
    ) -> Result<bool, CompileError> {
        let mut dictionaries = Vec::new();
        sourced(root, &mut dictionaries);
        let marked = |node: &ObjectNode, pos: &SourcePos| {
            node.directives
                .iter()
                .any(|(kind, _, at)| *kind == DirectiveKind::Compile && at == pos)
        };
        for node in &doc.nodes {
            if let XamlNode::Directive {
                kind: DirectiveKind::Compile,
                value,
                pos,
            } = node
            {
                let page = marked(root, pos)
                    && matches!(root.ty.map(|t| t.0), Some(TYPE_PAGE | TYPE_USERCONTROL));
                if !page && !dictionaries.iter().any(|(node, ..)| marked(node, pos)) {
                    return Err(schema.error(
                        *pos,
                        "xamlc:Compile requires a Page or UserControl root, or a ResourceDictionary with a Source",
                    ));
                }
                if !["true", "false"].contains(&value.trim().to_ascii_lowercase().as_str()) {
                    return Err(schema.error(*pos, "expected True or False for xamlc:Compile"));
                }
            }
        }
        // The loader reads an opted-out page as a whole, with every dictionary it names.
        let opt_out = opted_out(root) && !is_dictionary(root);
        let mut recorded = Vec::new();
        for (node, source, pos) in dictionaries {
            if opted_out(node) {
                recorded.push(json!({"line": pos.line, "column": pos.column, "source": source}));
                continue;
            }
            let path = package_path(file, source);
            let computed = parse_markup_extension(source, pos)
                .map_err(|e| schema.error(pos, e.message))?
                .is_some();
            // The emitter rejects a Source beside inline entries with an error of its own.
            let alone = node.members.len() == 1;
            if !opt_out && alone && !computed && !self.dictionaries.contains(&path) {
                return Err(schema.error(
                    pos,
                    format!(
                        "Source '{source}' names '{path}', which is not a ResourceDictionary in the compile set. Add the file, or set xamlc:Compile=\"False\" on this ResourceDictionary to load it at run time"
                    ),
                ));
            }
        }
        self.platform_prefixes |= platform_prefixes(doc, profile);
        let mut row = json!({
            "file": file, "class": class,
            "mode": if opt_out { "loader-opt-out" } else { "compiled" },
            "profile": match profile {
                PlatformProfile::SkiaDesktop => "skia-desktop",
                PlatformProfile::UnitTests => "unit-tests",
                other => other.prefix(),
            },
            "conditional": doc.conditional.iter().map(|(pos, prefix, taken)| json!({
                "line": pos.line, "column": pos.column, "prefix": prefix, "taken": taken,
            })).collect::<Vec<_>>(),
        });
        if !recorded.is_empty() {
            row["dictionaries"] = recorded.into();
        }
        self.pages.push(row);
        Ok(opt_out)
    }

    pub fn finish(self) -> String {
        serde_json::to_string_pretty(&self.pages).expect("JSON values") + "\n"
    }
}

/// Keep generated includes independent of the checkout location.
pub(crate) fn loader_body(job: &Job, file: &str) -> Result<String, CompileError> {
    let source =
        std::path::absolute(job.xaml_dir.join(file)).map_err(|e| crate::error(file.as_ref(), e))?;
    let output = std::path::absolute(&job.out_dir).map_err(|e| crate::error(&job.out_dir, e))?;
    let mut relative = std::path::PathBuf::new();
    for ancestor in output.ancestors() {
        if let Ok(suffix) = source.strip_prefix(ancestor) {
            relative.push(suffix);
            let path = relative
                .to_str()
                .ok_or_else(|| crate::error(&source, "non-UTF-8 include path"))?
                .replace('\\', "/");
            let profile = match job.profile {
                Some(profile) => format!("PlatformProfile::{profile:?}"),
                None => "PlatformProfile::current()".to_owned(),
            };
            let uri = format!("ms-appx:///{file}");
            return Ok(format!(
                r#"        let options = uno_xaml::ParseOptions {{
            profile: uno_xaml::namespace::{profile},
            drop_unresolved_entries: false,
            ..uno_xaml::ParseOptions::trusted_embedded()
        }};
        // The activation of a page cannot return an error, so the page stays empty.
        if let Err(error) = uno_xaml::XamlReader::load_into_with_options(include_str!({path:?}), Some({uri:?}), &options, Some(&page)) {{
            let at = error.position();
            uno_xaml::report_deferred_error(&at.file, at.line, at.column, error.message());
        }}
"#
            ));
        }
        relative.push("..");
    }
    Err(crate::error(
        &source,
        "XAML and generated module must share a filesystem root",
    ))
}
