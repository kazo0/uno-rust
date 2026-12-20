#![cfg(feature = "compiled")]

use std::collections::{BTreeMap, BTreeSet};
use uno_meta::tables::PROP_RESOURCEDICTIONARY_THEMEDICTIONARIES;
use uno_props::Value;
use uno_styling::{
    Application, ResourceDictionary as Dict, ResourceKey, SetterBaseCollection, Style,
};
use uno_theme_fluent::{compiled, install_compiled};
use uno_xaml::{
    DirectiveKind, SchemaContext,
    object_writer::{ObjectNode, ValueNode},
};

fn entries(dict: &ObjectNode, theme: &str, visit: &mut impl FnMut(&str, &ObjectNode)) {
    for m in &dict.members {
        for value in &m.values {
            let ValueNode::Object(child) = value else {
                panic!("unexpected dictionary text")
            };
            if m.prop
                .is_some_and(|p| p.0 == PROP_RESOURCEDICTIONARY_THEMEDICTIONARIES)
            {
                let key = child.directive(DirectiveKind::Key).unwrap();
                entries(child, if key == "Dark" { "Default" } else { key }, visit);
            } else {
                visit(theme, child);
            }
        }
    }
}

fn label(node: &ObjectNode) -> &str {
    node.directive(DirectiveKind::Key)
        .or_else(|| node.directive(DirectiveKind::Name))
        .or_else(|| node.attribute("TargetType"))
        .unwrap_or(&node.name)
}

// ResourceDictionary deliberately exposes local lookup, not iteration. Probe the
// union of the original inputs (including shadowed keys) against each backend.
fn keys() -> BTreeSet<ResourceKey> {
    let mut keys = BTreeSet::new();
    let mut paths = Vec::new();
    for &(path, text) in uno_theme_fluent::corpus_table() {
        let Some(file) = path.strip_prefix("Uno.UI.FluentTheme/Resources/") else {
            continue;
        };
        paths.push(file);
        let folded = uno_xaml::parse_and_fold(
            text.trim_start_matches('\u{feff}'),
            file,
            &uno_theme_fluent::parse_options(),
        )
        .unwrap();
        let schema = SchemaContext::new(&folded.doc, None, true);
        entries(&folded.roots[0], "", &mut |_, node| {
            if let Some(key) = node
                .directive(DirectiveKind::Key)
                .or_else(|| node.directive(DirectiveKind::Name))
            {
                keys.insert(ResourceKey::string(key));
            } else if let Some(ty) = schema.resolve_type_name(label(node)) {
                keys.insert(ResourceKey::type_key(ty));
            }
        });
    }
    assert_eq!(paths, compiled::UNIT_PATHS);
    assert_eq!(paths.len(), compiled::ALL.len());
    keys.insert(ResourceKey::string("SymbolThemeFontFamily"));
    keys.insert(ResourceKey::string("ContentControlThemeFontFamily"));
    keys
}

fn loader_drops() -> Vec<String> {
    let uri = uno_theme_fluent::THEME_RESOURCES_URI;
    let text = uno_theme_fluent::lookup(uri.strip_prefix("ms-appx:///").unwrap()).unwrap();
    let folded = uno_xaml::parse_and_fold(text, uri, &uno_theme_fluent::parse_options()).unwrap();
    let mut positions = BTreeMap::new();
    entries(&folded.roots[0], "", &mut |_, node| {
        positions.insert((node.pos.line, node.pos.column), label(node).to_owned());
    });
    let mut drops: Vec<_> = uno_theme_fluent::dropped_entries()
        .iter()
        .map(|error| {
            let at = error.position();
            positions
                .get(&(at.line, at.column))
                .unwrap_or_else(|| panic!("{error}"))
                .clone()
        })
        .collect();
    drops.sort();
    drops
}

#[derive(Debug, PartialEq)]
struct StyleInfo {
    target: Option<u32>,
    based_on: Option<String>,
    setters: usize,
}

#[derive(Debug, PartialEq)]
struct Signature {
    kind: i32,
    ty: Option<u32>,
    style: Option<StyleInfo>,
}

fn snapshot(compiled_backend: bool) -> BTreeMap<String, Signature> {
    let root = if compiled_backend {
        install_compiled(compiled::ALL)
    } else {
        uno_theme_fluent::install().unwrap()
    };
    Dict::merge(&Application::resources(), &root).unwrap();
    if !compiled_backend {
        let mut actual: Vec<_> = compiled::DROPPED
            .iter()
            .map(|(_, key)| key.to_string())
            .collect();
        actual.sort();
        assert_eq!(actual, loader_drops());
    }
    assert!(!Dict::contains_theme_dictionary(&root, "Dark"));
    let keys = keys();
    let mut values = BTreeMap::new();
    for theme in ["", "Default", "Light", "HighContrast"] {
        let dict = if theme.is_empty() {
            root.clone()
        } else {
            Dict::theme_dictionary(&root, theme).unwrap()
        };
        for key in &keys {
            if let Some(value) = Dict::lookup_own(&dict, key) {
                values.insert((theme.to_owned(), key.clone()), value);
            }
        }
    }
    values
        .iter()
        .map(|(id, value)| {
            let ty = match value {
                Value::Object(obj) => Some(obj.type_index().0),
                Value::Struct(s) => Some(s.type_id()),
                _ => None,
            };
            let style = match value {
                Value::Object(obj) if Style::is_style(obj) => Some(StyleInfo {
                    target: Style::target_type(obj).map(|ty| ty.0),
                    based_on: Style::based_on(obj).map(|base| {
                        values
                            .iter()
                            .find_map(|((_, key), candidate)| {
                                matches!(candidate,Value::Object(other) if base.ptr_eq(other))
                                    .then(|| format!("{key:?}"))
                            })
                            .unwrap_or_else(|| panic!("no key for BasedOn of {id:?}"))
                    }),
                    setters: SetterBaseCollection::len(&Style::setters(obj)),
                }),
                _ => None,
            };
            (
                format!("{id:?}"),
                Signature {
                    kind: value.kind(),
                    ty,
                    style,
                },
            )
        })
        .collect()
}

#[test]
fn tracer_compiled_theme_equals_loader() {
    let compiled = std::thread::spawn(|| snapshot(true)).join().unwrap();
    let loader = std::thread::spawn(|| snapshot(false)).join().unwrap();
    assert!(!loader.is_empty());
    let differences: Vec<_> = loader
        .keys()
        .chain(compiled.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|key| loader.get(*key) != compiled.get(*key))
        .map(|key| {
            format!(
                "{key:?} loader {:?}, compiled {:?}",
                loader.get(key),
                compiled.get(key)
            )
        })
        .collect();
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn unit_order_replaces_duplicates_and_theme_keys_hide_top_level_entries() {
    use compiled::{p02_revealbrush_themeresources, pdefault_commandbar_themeresources};
    let root = Dict::create();
    let key = ResourceKey::string("AppBarThemeMinHeight");
    Dict::insert(&root, key.clone(), Value::F64(-1.0));
    p02_revealbrush_themeresources::build(&root);
    assert_eq!(Dict::lookup_own(&root, &key), Some(Value::F64(56.0)));
    pdefault_commandbar_themeresources::build(&root);
    assert!(Dict::lookup_own(&root, &key).is_none());
    let default = Dict::theme_dictionary(&root, "Default").unwrap();
    assert_eq!(Dict::lookup_own(&default, &key), Some(Value::F64(64.0)));
}

#[test]
fn compiled_cache_tracks_unit_selection() {
    let empty = install_compiled(&[]);
    let full = install_compiled(compiled::ALL);
    assert!(!empty.ptr_eq(&full));
    assert!(full.ptr_eq(&install_compiled(compiled::ALL)));
    let key = ResourceKey::string("DefaultButtonStyle");
    assert!(Dict::lookup_own(&empty, &key).is_none());
    assert!(Dict::lookup_own(&full, &key).is_some());
}
