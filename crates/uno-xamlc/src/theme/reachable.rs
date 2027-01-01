//! Seed from the same resolved nodes used by page emission. Only the
//! selected builder names appear in the default linkage path.
use super::{
    HEADER,
    created::{By, created, created_by_properties},
    graph::{Graph, visit_keys},
    unit_name,
};
use crate::{
    CompileError, Job,
    coverage::{is_computed, opted_out, package_path},
    emit::resources::{is_dictionary, is_resources},
};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use uno_meta::{
    metadata_api::{TypeIndex, is_assignable_from, type_info},
    tables::*,
};
use uno_styling::framework_theming::is_system_key;
use uno_xaml::{
    DirectiveKind, SchemaContext, SourcePos,
    namespace::{PlatformProfile, XamlNamespace},
    object_writer::{MemberNode, ObjectNode, ValueNode},
    type_registry,
};

pub(crate) struct Selection {
    graph: Graph,
    pending: Vec<usize>,
    app: Scope,
    app_file: String,
    dictionaries: BTreeMap<String, Scope>,
    references: Vec<Reference>,
    /// The `THEMES` in which the resources being visited can be read.
    read_in: [bool; 3],
}

/// The high contrast profile uses Dark as its base theme.
const THEMES: [&str; 3] = ["Light", "Dark", "HighContrast"];

/// The theme dictionary that a lookup reads under `theme`.
fn active<'a, T>(variants: &'a BTreeMap<String, T>, theme: &str) -> Option<(&'a String, &'a T)> {
    let base = if theme == "HighContrast" { "Dark" } else { theme };
    [theme, base, "Default"]
        .into_iter()
        .find_map(|name| variants.get_key_value(name))
}

impl Selection {
    pub fn new(job: &Job, profile: PlatformProfile) -> Result<Option<Self>, CompileError> {
        if job.theme.is_none() && job.rust_types_file.is_none() {
            return Ok(None);
        }
        let graph = uno_meta::dynamic_metadata::with_compiler_registry(|| Graph::load(profile))?;
        let mut selection = Self {
            pending: graph.base.clone(),
            graph,
            app: Scope::default(),
            app_file: String::new(),
            dictionaries: BTreeMap::new(),
            references: Vec::new(),
            read_in: [true; 3],
        };
        if let Some(path) = &job.rust_types_file {
            let bytes = std::fs::read(path).map_err(|e| crate::error(path, e))?;
            let types: Vec<String> =
                serde_json::from_slice(&bytes).map_err(|e| crate::error(path, e))?;
            for (index, name) in types.iter().enumerate() {
                let ty = type_registry::resolve_full_name(name)
                    .or_else(|| type_registry::resolve_element(XamlNamespace::Presentation, name))
                    .ok_or_else(|| {
                        crate::error(path, format!("entry [{index}]: unknown type '{name}'"))
                    })?;
                selection
                    .select_type(ty)
                    .map_err(|e| crate::error(path, format!("entry [{index}]: {e}")))?;
            }
        }
        Ok(Some(selection))
    }

    /// Selects the units of `ty` and of every control that uno-element creates for it.
    fn select_type(&mut self, ty: TypeIndex) -> Result<(), String> {
        let name = |ty| type_info(ty).map_or_else(String::new, |t| short_name(t.name()).into());
        if !self.select_one(ty) {
            return Err(format!("no Fluent style unit for {}", name(ty)));
        }
        for created in created(By::Type(ty.0)) {
            if !self.select_one(created) {
                return Err(format!(
                    "no Fluent style unit for {}, which uno-element creates for {}",
                    name(created),
                    name(ty)
                ));
            }
        }
        Ok(())
    }

    fn select_one(&mut self, ty: TypeIndex) -> bool {
        if let Some(styles) = self.graph.style(ty) {
            self.pending.extend(styles.values());
            return true;
        }
        // UserControl (including Page) skips built-in styles. These controls
        // register their own templates in uno_element's framework_generic.
        !is_assignable_from(TypeIndex(TYPE_CONTROL), ty)
            || is_assignable_from(TypeIndex(TYPE_USERCONTROL), ty)
            || matches!(
                ty.0,
                TYPE_ITEMSCONTROL
                    | TYPE_CONTENTCONTROL
                    | TYPE_FRAME
                    | TYPE_THUMB
                    | TYPE_LISTVIEW
                    | TYPE_GRIDVIEW
                    | TYPE_LISTVIEWHEADERITEM
                    | TYPE_GRIDVIEWHEADERITEM
            )
    }

    pub fn page(
        &mut self,
        file: &str,
        text: &str,
        root: &ObjectNode,
        schema: &SchemaContext,
    ) -> Result<(), CompileError> {
        let mut scope = Scope::default();
        scope.extend(file, root, None);
        match root.ty.map(|ty| ty.0) {
            Some(TYPE_APPLICATION) => {
                self.app = scope.clone();
                self.app_file = file.into();
            }
            Some(TYPE_RESOURCEDICTIONARY) => {
                self.dictionaries
                    .insert(file.to_ascii_lowercase(), scope.clone());
            }
            _ => {}
        }
        self.visit(file, text, root, schema, &Rc::new(scope), &Rc::default())
    }

    /// `outer` is `scope` without what `node` itself adds to it.
    fn visit(
        &mut self,
        file: &str,
        text: &str,
        node: &ObjectNode,
        schema: &SchemaContext,
        scope: &Rc<Scope>,
        outer: &Rc<Scope>,
    ) -> Result<(), CompileError> {
        for ty in node
            .ty
            .into_iter()
            .chain(created_by_properties(node, schema))
        {
            self.select_type(ty)
                .map_err(|e| schema.error(node.pos, e))?;
        }
        // An alias of its own name means the next definition out, as at run time.
        let own_name = is_own_name_alias(node);
        let scope_of_keys = if own_name { outer } else { scope };
        visit_keys(node, schema, text, &mut |key, pos| {
            if !scope_of_keys.keys.contains(&key) {
                self.references.push(Reference {
                    file: file.into(),
                    key,
                    pos,
                    scope: Rc::clone(scope_of_keys),
                    own_name,
                    read_in: self.read_in,
                });
            }
        })?;
        for member in &node.members {
            let mut variants = BTreeMap::new();
            if is_theme_dictionaries(node, member) {
                for value in &member.values {
                    if let ValueNode::Object(child) = value
                        && let Some(name) = child.directive(DirectiveKind::Key)
                    {
                        variants.insert(name.to_owned(), ());
                    }
                }
            }
            for value in &member.values {
                if let ValueNode::Object(child) = value {
                    let read_in = self.read_in;
                    if !variants.is_empty() {
                        let name = child.directive(DirectiveKind::Key);
                        for (theme, read) in THEMES.iter().zip(&mut self.read_in) {
                            *read &= active(&variants, theme).map(|(k, _)| k.as_str()) == name;
                        }
                    }
                    let mut local = Rc::clone(scope);
                    if is_dictionary(child) || child.members.iter().any(is_resources) {
                        Rc::make_mut(&mut local).extend(file, child, None);
                    }
                    let mut before = Rc::clone(scope);
                    if is_own_name_alias(child) || (is_resources(member) && is_dictionary(child)) {
                        before = Rc::clone(outer);
                    } else if is_dictionary(node) && !member.implicit && is_dictionary(child) {
                        // The parent of a merged or theme dictionary, without that dictionary.
                        before = Rc::clone(outer);
                        Rc::make_mut(&mut before).extend(file, node, Some(child));
                    }
                    self.visit(file, text, child, schema, &local, &before)?;
                    self.read_in = read_in;
                }
            }
        }
        Ok(())
    }

    /// Whether the reference finds its key under `theme`. `None` when only a dictionary that
    /// is chosen or read at run time can say.
    fn defines(&self, reference: &Reference, theme: &str) -> Option<bool> {
        let key = &reference.key;
        let mut pending = vec![&*reference.scope];
        let mut visited = BTreeSet::new();
        // An alias of its own name must not find itself through the app or its own file.
        let file = reference.file.to_ascii_lowercase();
        if reference.own_name {
            visited.insert(&file);
        }
        if !reference.own_name || reference.file != self.app_file {
            pending.push(&self.app);
        }
        let mut result = Some(false);
        while let Some(current) = pending.pop() {
            if current.keys.contains(key) {
                return Some(true);
            }
            if current.computed {
                result = None;
            }
            for source in &current.sources {
                if visited.insert(source) {
                    match self.dictionaries.get(source) {
                        Some(root) => pending.push(root),
                        // The build check lets only an opted-out Source name such a file.
                        None => result = None,
                    }
                }
            }
            for variants in &current.themes {
                pending.extend(active(variants, theme).map(|(_, scope)| scope));
            }
        }
        result
    }

    // Resolve after all pages have been emitted. App.xaml and dictionaries
    // referenced by Source can follow their consumers in the compile set.
    pub fn render(mut self) -> Result<String, CompileError> {
        for reference in &self.references {
            let key = &reference.key;
            // A Light-only override must not trim the Dark fallback. Track
            // the effective theme dictionary separately for each lookup.
            let local: Vec<_> = THEMES
                .into_iter()
                .zip(reference.read_in)
                .filter(|(_, read)| *read)
                .map(|(theme, _)| (theme, self.defines(reference, theme)))
                .collect();
            if !local.is_empty() && local.iter().all(|(_, v)| *v == Some(true)) {
                continue;
            }
            let missing: Vec<_> = local
                .iter()
                .filter(|(_, v)| *v == Some(false))
                .map(|(theme, _)| *theme)
                .collect();
            if let Some(variants) = self.graph.keys.get(key) {
                self.pending.extend(variants.values());
            } else if !missing.is_empty()
                && !is_system_key(key)
                && !matches!(
                    key.as_str(),
                    "SymbolThemeFontFamily" | "ContentControlThemeFontFamily"
                )
            {
                // install_compiled adds these font families to every theme dictionary.
                return Err(CompileError::at(
                    &reference.file,
                    reference.pos,
                    format!(
                        "no local resource or Fluent unit defines '{key}' for {}",
                        missing.join(", ")
                    ),
                ));
            }
        }
        let mut reached = BTreeSet::new();
        while let Some(i) = self.pending.pop() {
            if reached.insert(i) {
                self.pending.extend(&self.graph.edges[i]);
            }
        }
        let mut paths = String::new();
        let mut builders = String::new();
        for i in reached {
            let file = &self.graph.paths[i];
            paths.push_str(&format!("    {file:?},\n"));
            builders.push_str(&format!(
                "        uno_theme_fluent::compiled::{}::build,\n",
                unit_name(file)
            ));
        }
        Ok(format!(
            r#"{HEADER}use uno_base::Strong;
use uno_props::DependencyObject;

pub const BY_USE_UNITS: &[&str] = &[
{paths}];

#[cfg(not(feature = "whole-theme"))]
pub fn install() -> Strong<DependencyObject> {{
    uno_theme_fluent::install_compiled(&[
{builders}    ])
}}

#[cfg(feature = "whole-theme")]
pub fn install() -> Strong<DependencyObject> {{
    uno_theme_fluent::install_compiled(uno_theme_fluent::compiled::ALL)
}}
"#
        ))
    }
}

fn short_name(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

struct Reference {
    file: String,
    pos: SourcePos,
    key: String,
    scope: Rc<Scope>,
    own_name: bool,
    read_in: [bool; 3],
}

fn is_own_name_alias(node: &ObjectNode) -> bool {
    matches!(
        node.ty.map(|t| t.0),
        Some(TYPE_STATICRESOURCE | TYPE_THEMERESOURCE)
    ) && node
        .directive(DirectiveKind::Key)
        .is_some_and(|key| Some(key) == node.attribute("ResourceKey"))
}

fn is_theme_dictionaries(node: &ObjectNode, member: &MemberNode) -> bool {
    is_dictionary(node)
        && member
            .prop
            .is_some_and(|p| p.0 == PROP_RESOURCEDICTIONARY_THEMEDICTIONARIES)
}

// Only dictionary entries contribute names. A sibling element's resources,
// x:Name fields and the keys naming theme dictionaries are not visible here.
#[derive(Clone, Default)]
struct Scope {
    keys: BTreeSet<String>,
    sources: Vec<String>,
    /// A Source that only the run knows can name any dictionary of the job.
    computed: bool,
    themes: Vec<BTreeMap<String, Scope>>,
}

impl Scope {
    /// Adds the entries of `node`, except those of the nested dictionary `skip`.
    fn extend(&mut self, file: &str, node: &ObjectNode, skip: Option<&ObjectNode>) {
        let dictionary = is_dictionary(node);
        if dictionary
            && let Some(source) = node.attribute("Source")
        {
            if is_computed(source) && !opted_out(node) {
                self.computed = true;
            } else {
                self.sources.push(package_path(file, source));
            }
        }
        for member in &node.members {
            let resources = is_resources(member);
            if is_theme_dictionaries(node, member) {
                let mut variants = BTreeMap::new();
                for value in &member.values {
                    if let ValueNode::Object(child) = value
                        && !skip.is_some_and(|skip| std::ptr::eq(skip, child))
                        && let Some(name) = child.directive(DirectiveKind::Key)
                    {
                        let mut scope = Scope::default();
                        scope.extend(file, child, None);
                        variants.insert(name.into(), scope);
                    }
                }
                self.themes.push(variants);
                continue;
            }
            let nested = dictionary
                && member
                    .prop
                    .is_some_and(|p| p.0 == PROP_RESOURCEDICTIONARY_MERGEDDICTIONARIES);
            if !resources && !nested && !(dictionary && member.implicit) {
                continue;
            }
            for value in &member.values {
                let ValueNode::Object(child) = value else {
                    continue;
                };
                if skip.is_some_and(|skip| std::ptr::eq(skip, child)) {
                    continue;
                }
                if nested || (resources && is_dictionary(child) && member.values.len() == 1) {
                    self.extend(file, child, None);
                } else if let Some(key) = child
                    .directive(DirectiveKind::Key)
                    .or_else(|| child.directive(DirectiveKind::Name))
                {
                    self.keys.insert(key.into());
                }
            }
        }
    }
}

// Theme graph edges leave out a type without a unit, so check the whole table here.
#[test]
fn every_created_control_has_a_unit_or_needs_none() {
    let mut selection = Selection {
        graph: Graph::load(PlatformProfile::SkiaDesktop).unwrap(),
        pending: Vec::new(),
        app: Scope::default(),
        app_file: String::new(),
        dictionaries: BTreeMap::new(),
        references: Vec::new(),
        read_in: [true; 3],
    };
    for (file, ty, _) in super::created::ROWS.iter().flat_map(|row| row.sites) {
        assert_eq!(selection.select_type(TypeIndex(*ty)), Ok(()), "{file}");
    }
}
