//! Port of:
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/XamlDomValidator.cs
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/CompileError.cs
//! Tests: uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators.Tests/XamlCodeGeneratorTests/Given_Parser.Errors.cs
//!
//! Class, Name, FieldModifier, Key, Uid, dictionary entry Shared, literal Load and
//! DeferLoadStrategy, and xamlc:Compile on a root or a dictionary with a Source are supported. Type and Null are markup
//! extensions. Bound Load uses the page binding pass. Phase is scoped to DataTemplate content.
//! See tracking/deviations/09-11-compiler-constructs.md for the construct matrix.
mod deferred;
mod events;
pub(crate) mod ident;
mod markup;
pub(crate) mod object;
mod page;
pub(crate) mod resources;
mod templates;
pub(crate) mod value;

use crate::{CompileError, Job, front_end, types};
use std::collections::{BTreeMap, BTreeSet};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::TypeIndex;
use uno_xaml::{
    DirectiveKind, SchemaContext,
    namespace::PlatformProfile,
    object_writer::{ObjectNode, ValueNode},
};

fn header(file: &str) -> String {
    format!("{} from {file}{}\n", crate::GENERATED, crate::REGENERATE)
}

fn dependencies(
    node: &ObjectNode,
    pages: &BTreeMap<TypeIndex, String>,
    deps: &mut BTreeSet<String>,
) {
    if let Some(module) = node.ty.and_then(|ty| pages.get(&ty)) {
        deps.insert(module.clone());
    }
    for member in &node.members {
        for value in &member.values {
            if let ValueNode::Object(child) = value {
                dependencies(child, pages, deps);
            }
        }
    }
}

/// The files, and whether a platform prefix decided something.
pub fn modules(
    job: &Job,
    profile: PlatformProfile,
    sources: &BTreeMap<String, String>,
) -> Result<(BTreeMap<String, String>, bool), CompileError> {
    let options = front_end::compiler_options(profile);
    let mut files = BTreeMap::new();
    let mut pages = BTreeMap::new();
    let mut declarations = Vec::new();
    let mut setters = object::Setters::new();
    let mut coverage = crate::coverage::Coverage::default();
    // The shared parser retains unresolved children. Read only root declarations here,
    // then resolve members with the entire compile set in the schema.
    for (file, text) in sources {
        let folded = front_end::load_ir(text, file, &options)?;
        let schema = SchemaContext::new(&folded.doc, None, false);
        let [root] = folded.roots.as_slice() else {
            return Err(crate::error(file.as_ref(), "expected one root element"));
        };
        if resources::is_dictionary(root) {
            coverage.dictionaries.insert(file.to_ascii_lowercase());
        }
        let stem = file[..file.len() - 5].rsplit('/').next().expect("filename");
        let module = ident::snake(stem)
            .filter(|m| m != "helpers")
            .ok_or_else(|| schema.error(root.pos, "invalid module name"))?;
        let template = job.class_less_name.as_deref().unwrap_or("{Stem}Page");
        if !template.contains("{Stem}") {
            return Err(schema.error(root.pos, "--class-less-name requires {Stem}"));
        }
        let name = root
            .directive(DirectiveKind::Class)
            .map(str::to_owned)
            .unwrap_or_else(|| template.replace("{Stem}", stem));
        let class =
            ident::class(&name).ok_or_else(|| schema.error(root.pos, "invalid class name"))?;
        let base = root
            .ty
            .ok_or_else(|| schema.error(root.pos, format!("unknown type '{}'", root.name)))?;
        if !resources::is_dictionary(root) || root.directive(DirectiveKind::Class).is_some() {
            let ty = register_type(&name, base)
                .map_err(|e| schema.error(root.pos, format!("{name}: {e}")))?;
            pages.insert(ty, module.clone());
        }
        let mut code = crate::code_behind::CodeBehind::default();
        if matches!(
            base.0,
            uno_meta::tables::TYPE_PAGE | uno_meta::tables::TYPE_USERCONTROL
        ) && !crate::coverage::opted_out(root)
        {
            code = crate::code_behind::read(job.code_behind_dir.as_deref(), file, &class)?;
            if base.0 == uno_meta::tables::TYPE_USERCONTROL
                && root.directive(DirectiveKind::Class).is_some()
            {
                for (method, signature) in &code.methods {
                    if let Some(field) = method.strip_prefix("set_")
                        && signature.parameters == ["&self", "&str"]
                        && signature.result == "()"
                    {
                        setters.insert(
                            (name.clone(), field.to_owned()),
                            format!("super::{module}::{class}"),
                        );
                    }
                }
            }
        }
        declarations.push((file, text, module, name, class, code));
    }
    let app = types::register(job.types_file.as_deref())?;
    let input = sources.keys().cloned().collect::<Vec<_>>().join(", ");
    let mut index = header(&input) + "mod helpers;\n";
    let mut register = String::from(
        "\npub fn register_all() {\n    uno_styling::install_string_converter(uno_xaml::type_registry::convert_string);\n",
    );
    if !app.is_empty() {
        index.push_str(&app);
        register.push_str("    register_app_types();\n");
    }
    let mut pending = BTreeMap::new();
    let mut uris = String::new();
    let mut needs_uid = false;
    let mut theme = crate::theme::reachable::Selection::new(job, profile)?;
    for (file, text, module, name, class, code) in declarations {
        let folded = front_end::load_ir(text, file, &options)?;
        let schema = SchemaContext::new(&folded.doc, None, false);
        let [root] = folded.roots.as_slice() else {
            return Err(crate::error(file.as_ref(), "expected one root element"));
        };
        let opt_out = coverage.record(
            file,
            &name,
            profile,
            &folded.doc,
            root,
            &schema,
        )?;
        if !opt_out {
            uno_xaml::front_end::validate(root, &schema)?;
            if deferred::is_deferred(root, &schema)? {
                let (_, _, pos) = root
                    .directives
                    .iter()
                    .find(|(kind, ..)| *kind == DirectiveKind::DeferLoadStrategy)
                    .expect("validated root has no x:Load");
                return Err(schema.error(*pos, "x:DeferLoadStrategy cannot defer a component root"));
            }
            object::check_directives(root, &schema, false)?;
        }
        needs_uid |= folded.doc.nodes.iter().any(|node| {
            matches!(
                node,
                uno_xaml::XamlNode::Directive {
                    kind: DirectiveKind::Uid,
                    ..
                }
            )
        });
        let mut deps = BTreeSet::new();
        dependencies(root, &pages, &mut deps);
        let mut setup = String::new();
        if !app.is_empty() {
            setup.push_str("        super::register_app_types();\n");
        }
        for dep in &deps {
            setup.push_str(&format!("        super::{dep}::register();\n"));
        }
        let uri = format!("ms-appx:///{file}");
        let dictionary = resources::is_dictionary(root);
        if dictionary {
            uris.push_str(&format!("    uno_styling::resource_resolver::register_compiled_dictionary({uri:?}, {module}::populate);\n"));
        }
        let code = if dictionary && root.directive(DirectiveKind::Class).is_none() {
            uris.push_str(&format!("    uno_styling::resource_resolver::register_compiled_component({uri:?}, {module}::build);\n"));
            resources::emit(root, &schema, &setup, file)?
        } else {
            pending.insert(module.clone(), (deps, file, root.pos));
            uris.push_str(&format!("    uno_styling::resource_resolver::register_compiled_component({uri:?}, || uno_element::activate_type({module}::register()).expect(\"compiled component\"));\n"));
            if dictionary || root.ty == Some(TypeIndex(uno_meta::tables::TYPE_APPLICATION)) {
                page::non_visual(root, &schema, &name, &class, &setup, file)?
            } else {
                let body = if opt_out {
                    page::Body::Loader(crate::coverage::loader_body(job, file)?)
                } else {
                    page::Body::Compiled(text, code, &setters)
                };
                page::emit(root, &schema, &name, &class, &setup, file, body)?
            }
        };
        let mut source = header(file);
        if code.contains(", FILE, ") {
            source.push_str(&format!("const FILE: &str = {file:?};\n"));
        }
        if let Some(theme) = &mut theme {
            theme.page(file, text, root, &schema)?;
        }
        // Applications can use the XAML runtime alone. Component libraries
        // retain their existing direct imports (including code-behind).
        if theme.is_some() && code.contains("uno_binding::") {
            source.push_str("use uno_xaml::uno_binding;\n");
        }
        if code.contains("uno_anim::") {
            source.push_str("use uno_xaml::uno_anim;\n");
        }
        source.push_str(&code);
        if files
            .insert(format!("{module}.rs"), source)
            .is_some()
        {
            return Err(schema.error(root.pos, "duplicate module name"));
        }
        index.push_str(&format!("pub mod {module};\n"));
    }
    // Emit dependencies first and reject recursive activation before it can reach the app.
    while let Some((_, (_, file, pos))) = pending.first_key_value() {
        let Some(module) = pending
            .iter()
            .find(|(_, (deps, ..))| deps.iter().all(|d| !pending.contains_key(d)))
            .map(|(m, _)| m.clone())
        else {
            return Err(CompileError::at(file, *pos, "component dependency cycle"));
        };
        register.push_str(&format!("    {module}::register();\n"));
        pending.remove(&module);
    }
    let mut helpers = header(&input) + include_str!("helpers.rs.in");
    if files
        .values()
        .any(|code| code.contains("helpers::Deferred"))
    {
        helpers.push_str(deferred::HELPERS);
    }
    if files
        .values()
        .any(|code| code.contains("helpers::provide_value("))
    {
        helpers.push_str(markup::HELPERS);
    }
    if files
        .values()
        .any(|code| code.contains("helpers::resources::"))
    {
        helpers.push_str(resources::HELPERS);
    }
    let templates = files
        .values()
        .any(|code| code.contains("helpers::TemplateBindings"));
    let tracking = templates || files.values().any(|code| code.contains("helpers::Link"));
    if tracking
        || files
            .values()
            .any(|code| code.contains("helpers::events::"))
    {
        helpers.push_str(events::HELPERS);
        index = index.replacen("mod helpers;", "pub(crate) mod helpers;", 1);
    }
    if files
        .values()
        .any(|code| code.contains("helpers::Transfer"))
    {
        helpers.push_str(crate::bind::TRANSFER);
    }
    if files.values().any(|code| code.contains("helpers::Changes")) {
        helpers.push_str(crate::bind::bindable::HELPERS);
    }
    if templates {
        helpers.push_str(crate::bind::phase::HELPERS);
    }
    if tracking {
        helpers.push_str(crate::bind::bindable::TRACKING);
    }
    if needs_uid {
        helpers.push_str(include_str!("uid.rs.in"));
    }
    if let Some(theme) = theme {
        if files.contains_key("theme.rs") {
            return Err(crate::error(&job.xaml_dir, "duplicate theme module"));
        }
        files.insert("theme.rs".into(), theme.render()?);
        index.push_str("pub mod theme;\n");
    }
    files.insert("helpers.rs".into(), helpers.replace("\r\n", "\n"));
    files.insert("mod.rs".into(), index + &register + &uris + "}\n");
    let prefixes = coverage.platform_prefixes;
    files.insert(crate::COVERAGE.into(), coverage.finish());
    Ok((files, prefixes))
}
