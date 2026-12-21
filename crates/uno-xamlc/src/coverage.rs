//! Build mode is selected from the source directive, never from an emission error.
use crate::{CompileError, Job};
use serde_json::{Value, json};
use uno_meta::tables::{TYPE_PAGE, TYPE_USERCONTROL};
use uno_xaml::{
    DirectiveKind, SchemaContext, XamlDocument, XamlNode, namespace::PlatformProfile,
    object_writer::ObjectNode,
};

#[derive(Default)]
pub(crate) struct Coverage(Vec<Value>);

impl Coverage {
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
        let mut opt_out = false;
        for node in &doc.nodes {
            if let XamlNode::Directive {
                kind: DirectiveKind::Compile,
                value,
                pos,
            } = node
            {
                if !root
                    .directives
                    .iter()
                    .any(|(kind, _, at)| *kind == DirectiveKind::Compile && at == pos)
                    || !matches!(root.ty.map(|t| t.0), Some(TYPE_PAGE | TYPE_USERCONTROL))
                {
                    return Err(
                        schema.error(*pos, "xamlc:Compile requires a Page or UserControl root")
                    );
                }
                opt_out = value.trim().eq_ignore_ascii_case("false");
                if !opt_out && !value.trim().eq_ignore_ascii_case("true") {
                    return Err(schema.error(*pos, "expected True or False for xamlc:Compile"));
                }
            }
        }
        self.0.push(json!({
            "file": file, "class": class,
            "mode": if opt_out { "loader-opt-out" } else { "compiled" },
            "profile": match profile {
                PlatformProfile::SkiaDesktop => "skia-desktop",
                PlatformProfile::WebAssembly => "wasm",
                PlatformProfile::UnitTests => "unit-tests",
            },
            "conditional": doc.conditional.iter().map(|(pos, prefix, taken)| json!({
                "line": pos.line, "column": pos.column, "prefix": prefix, "taken": taken,
            })).collect::<Vec<_>>(),
        }));
        Ok(opt_out)
    }

    pub fn finish(self) -> String {
        serde_json::to_string_pretty(&self.0).expect("JSON values") + "\n"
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
            let profile = job.profile;
            let uri = format!("ms-appx:///{file}");
            return Ok(format!(
                r#"        let options = uno_xaml::ParseOptions {{
            profile: uno_xaml::namespace::PlatformProfile::{profile:?},
            drop_unresolved_entries: false,
            ..uno_xaml::ParseOptions::trusted_embedded()
        }};
        uno_xaml::XamlReader::load_into_with_options(include_str!({path:?}), Some({uri:?}), &options, Some(&page)).expect("opted-out XAML");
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
