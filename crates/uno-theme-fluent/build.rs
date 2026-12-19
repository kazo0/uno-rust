//! Generates the embedded Fluent corpus (RES-06, D-01..D-03).
//!
//! Port of:
//!   winui@14364e6c src/controls/tools/CustomTasks/MergedDictionary.cs (the merge rules)
//!   uno@2644c82a6f src/Uno.UI.FluentTheme/FluentMerge.targets (the merge inputs)
//!
//! Two outputs in `OUT_DIR`:
//! - `themeresources.xaml`: every `corpus/Resources/**/*.xaml` folded into one
//!   `ResourceDictionary`, as `Uno.XamlMerge.Task` (WinUI's `BatchMergeXaml`) does at Uno's build.
//!   Uno does not commit that file (#23399), so it is regenerated here rather than vendored.
//!   `DensityStyles/` stays out of the merge, as in `FluentMerge.targets`.
//! - `corpus_table.rs`: `CORPUS`, a sorted `ms-appx:///`-relative path -> `include_str!` table
//!   holding every vendored file plus the merged dictionary. The XAML is never inlined as Rust
//!   literals (Pitfall 10) and never compiled to Rust (XAML-05 is Phase 9).
//!
//! The merge follows `MergedDictionary.cs`: an entry's key is `x:Key`, else `x:Name`, else a
//! `Style`'s `TargetType`, prefixed by the `IsApiContract...` condition of a conditional element;
//! a later entry with a key already seen replaces the earlier one in place; a key defined in a
//! theme dictionary drops the top-level entry with the same key seen so far; `Dark` folds into
//! `Default`; comments are dropped. Elements are copied as source text, so the namespace
//! prefixes in scope of every copied element are declared on the merged root (a prefix bound to
//! two different URIs fails the build). Where WinUI renames prefixes to standard names, this
//! keeps each file's own prefix and compares `TargetType` keys by resolved namespace URI.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const XAML_NS: &str = "http://schemas.microsoft.com/winfx/2006/xaml";
const PRESENTATION_NS: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";

/// The package path of the generated merged dictionary (`XamlFilePathHelper.WinUIThemeResourceURL`).
const MERGED_PATH: &str = "Microsoft.UI.Xaml/Themes/themeresources.xaml";

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let corpus = manifest.join("corpus");
    println!("cargo:rerun-if-changed=corpus");

    let mut files = Vec::new();
    collect_xaml(&corpus, &corpus, &mut files);
    files.sort();

    // The merge: Resources/** only, in sorted path order (Priority01 -> PriorityOverlay).
    let mut merged = Merged::default();
    for rel in files.iter().filter(|rel| rel.starts_with("Resources/")) {
        let text = read(&corpus.join(rel));
        merged.merge_content(rel, &text);
    }
    let merged_file = out.join("themeresources.xaml");
    std::fs::write(&merged_file, merged.finish()).expect("write themeresources.xaml");

    let mut table: Vec<(String, PathBuf)> = files
        .iter()
        .map(|rel| (package_path(rel), corpus.join(rel)))
        .collect();
    table.push((MERGED_PATH.to_owned(), merged_file));
    table.sort();

    let mut source = String::from("pub static CORPUS: &[(&str, &str)] = &[\n");
    for (path, file) in &table {
        let file = file.to_str().expect("corpus paths are UTF-8");
        writeln!(source, "    ({path:?}, include_str!({file:?})),").expect("write to String");
    }
    source.push_str("];\n");
    std::fs::write(out.join("corpus_table.rs"), source).expect("write corpus_table.rs");
}

/// `corpus/material/<rest>` is Material's (`Uno.Material/<rest>`); everything else is Uno's
/// `src/Uno.UI.FluentTheme/<rel>`.
fn package_path(rel: &str) -> String {
    match rel.strip_prefix("material/") {
        Some(rest) => format!("Uno.Material/{rest}"),
        None => format!("Uno.UI.FluentTheme/{rel}"),
    }
}

/// Sorted walk confined to the corpus root; symlinks and anything that is not a plain file or
/// directory fail the build (T-06-15).
fn collect_xaml(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap_or_else(|e| panic!("{}: {e}", dir.display())).path())
        .collect();
    entries.sort();
    for path in entries {
        let meta = std::fs::symlink_metadata(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if meta.file_type().is_symlink() {
            panic!("{}: symlinks are not allowed in the corpus", path.display());
        }
        if meta.is_dir() {
            collect_xaml(&path, root, out);
        } else if meta.is_file() {
            if path.extension().is_some_and(|ext| ext == "xaml") {
                let rel = path.strip_prefix(root).expect("inside the corpus root");
                out.push(rel.to_str().expect("corpus paths are UTF-8").replace('\\', "/"));
            }
        } else {
            panic!("{}: not a regular file", path.display());
        }
    }
}

fn read(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text)
}

/// One merged dictionary: entries in first-seen order, replaced in place by later duplicates.
#[derive(Default)]
struct Entries {
    nodes: Vec<String>,
    ignored: Vec<bool>,
    index_by_key: HashMap<String, usize>,
}

impl Entries {
    fn add(&mut self, key: Option<String>, text: String) {
        match key.as_ref().and_then(|key| self.index_by_key.get(key)) {
            Some(&index) => self.nodes[index] = text,
            None => {
                if let Some(key) = key {
                    self.index_by_key.insert(key, self.nodes.len());
                }
                self.nodes.push(text);
                self.ignored.push(false);
            }
        }
    }

    /// `RemoveAncestorNodesWithKey`: a theme-dictionary key hides the top-level entry.
    fn ignore(&mut self, key: &str) {
        if let Some(&index) = self.index_by_key.get(key) {
            self.ignored[index] = true;
        }
    }

    fn write(&self, out: &mut String, indent: &str) {
        for (node, ignored) in self.nodes.iter().zip(&self.ignored) {
            if !ignored {
                out.push_str(indent);
                out.push_str(node);
                out.push('\n');
            }
        }
    }
}

#[derive(Default)]
struct Merged {
    /// Root declarations in first-seen order: `(prefix, uri)`, `""` for the default namespace.
    namespaces: Vec<(String, String)>,
    top: Entries,
    /// Theme dictionaries in first-seen key order.
    themes: Vec<(String, Entries)>,
}

impl Merged {
    fn merge_content(&mut self, file: &str, text: &str) {
        let doc = roxmltree::Document::parse(text).unwrap_or_else(|e| panic!("{file}: {e}"));
        let root = doc.root_element();
        if root.tag_name().name() != "ResourceDictionary" {
            panic!("{file}: the root is not a ResourceDictionary");
        }
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.tag_name().name() == "ResourceDictionary.ThemeDictionaries" {
                for theme in child.children().filter(roxmltree::Node::is_element) {
                    let Some(theme_key) = theme.attribute((XAML_NS, "Key")) else {
                        continue;
                    };
                    let theme_key = if theme_key == "Dark" { "Default" } else { theme_key };
                    for entry in theme.children().filter(roxmltree::Node::is_element) {
                        let key = entry_key(&entry);
                        if let Some(key) = &key {
                            self.top.ignore(key);
                        }
                        let copied = self.copy(file, text, &entry);
                        self.theme(theme_key).add(key, copied);
                    }
                }
            } else {
                let key = entry_key(&child);
                let copied = self.copy(file, text, &child);
                self.top.add(key, copied);
            }
        }
    }

    fn theme(&mut self, key: &str) -> &mut Entries {
        let index = match self.themes.iter().position(|(k, _)| k == key) {
            Some(index) => index,
            None => {
                self.themes.push((key.to_owned(), Entries::default()));
                self.themes.len() - 1
            }
        };
        &mut self.themes[index].1
    }

    /// The element's source text; its in-scope prefixes join the merged root's declarations.
    fn copy(&mut self, file: &str, text: &str, node: &roxmltree::Node) -> String {
        for ns in node.namespaces() {
            let prefix = ns.name().unwrap_or("");
            if prefix == "xml" {
                continue;
            }
            match self.namespaces.iter().find(|(p, _)| p == prefix) {
                Some((_, uri)) if uri != ns.uri() => panic!(
                    "{file}: prefix '{prefix}' is bound to '{}' here and to '{uri}' in an earlier file",
                    ns.uri()
                ),
                Some(_) => {}
                None => self.namespaces.push((prefix.to_owned(), ns.uri().to_owned())),
            }
        }
        text[node.range()].to_owned()
    }

    fn finish(mut self) -> String {
        if !self.namespaces.iter().any(|(p, _)| p.is_empty()) {
            self.namespaces.push((String::new(), PRESENTATION_NS.to_owned()));
        }
        let mut out = String::from("<ResourceDictionary");
        for (prefix, uri) in &self.namespaces {
            let attr = if prefix.is_empty() { "xmlns".to_owned() } else { format!("xmlns:{prefix}") };
            write!(out, " {attr}=\"{}\"", uri.replace('&', "&amp;").replace('"', "&quot;")).expect("write to String");
        }
        out.push_str(">\n");
        if !self.themes.is_empty() {
            out.push_str("  <ResourceDictionary.ThemeDictionaries>\n");
            for (key, entries) in &self.themes {
                writeln!(out, "    <ResourceDictionary x:Key=\"{key}\">").expect("write to String");
                entries.write(&mut out, "      ");
                out.push_str("    </ResourceDictionary>\n");
            }
            out.push_str("  </ResourceDictionary.ThemeDictionaries>\n");
        }
        self.top.write(&mut out, "  ");
        out.push_str("</ResourceDictionary>\n");
        out
    }
}

/// `MergedDictionary.GetKey`.
fn entry_key(node: &roxmltree::Node) -> Option<String> {
    let mut key = node
        .attribute((XAML_NS, "Key"))
        .or_else(|| node.attribute((XAML_NS, "Name")))
        .map(str::to_owned);
    if key.is_none() && node.tag_name().name() == "Style" {
        key = node.attribute("TargetType").map(|target| {
            // Compare by namespace URI, not by the prefix the file happened to use.
            let (prefix, local) = target.split_once(':').map_or((None, target), |(p, l)| (Some(p), l));
            let uri = node.lookup_namespace_uri(prefix).unwrap_or("");
            format!("{{{uri}}}{local}")
        });
    }
    let key = key.filter(|key| !key.is_empty())?;
    let ns = node.tag_name().namespace().unwrap_or("");
    Some(match ns.find("IsApiContract") {
        Some(index) => format!("{}:{key}", &ns[index..]),
        None => key,
    })
}
