//! `Windows.ApplicationModel.Resources.ResourceLoader`: string resources from `.resw` files,
//! per culture with default-language and neutral fallback.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/ApplicationModel/Resources/ResourceLoader.cs
//!   uno@2644c82a6f src/Uno.WinRT/ApplicationModel/Resources/ResourceLoader.instanced.cs
//!   uno@2644c82a6f src/Uno.WinRT/ApplicationModel/Resources/ResourceLoader.static.cs
//! Implements: Windows.ApplicationModel.Resources.ResourceLoader
//!
//! A loader named `N` reads `Strings/<culture>/N.resw`, then the neutral `Strings/N.resw`, from
//! the package provider. Uno loads every culture's table up front from build-time `.upri`
//! blobs and orders the loaded cultures; the package provider has no directory listing, so the
//! cultures probed here are the language preferences (Uno `GetLanguagePreferences`), each
//! followed by its parent tags.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use uno_imaging::ms_appx::{PackagePath, ResolveError, resolve};
use uno_imaging::package_provider;

use crate::application_languages::ApplicationLanguages;
use crate::resw::{ReswError, ReswTable};

/// Uno `DefaultResourceLoaderName`.
pub const DEFAULT_RESOURCE_LOADER_NAME: &str = "Resources";

thread_local! {
    static DEFAULT_LANGUAGE: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Parsed tables by package path. Package content never changes, so a table is cached once
    /// it has been found; a missing or malformed file is asked again next time.
    static TABLES: RefCell<HashMap<PackagePath, Rc<ReswTable>>> = RefCell::new(HashMap::new());
}

/// A named string-resource loader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceLoader {
    name: String,
}

impl ResourceLoader {
    /// `new ResourceLoader()` / `new ResourceLoader(name)`.
    pub fn new(name: Option<&str>) -> ResourceLoader {
        ResourceLoader {
            name: name.unwrap_or(DEFAULT_RESOURCE_LOADER_NAME).to_owned(),
        }
    }

    /// `GetForCurrentView()` / `GetForCurrentView(name)`.
    pub fn get_for_current_view(name: Option<&str>) -> ResourceLoader {
        ResourceLoader::new(name)
    }

    /// `GetForViewIndependentUse()` / `GetForViewIndependentUse(name)`.
    pub fn get_for_view_independent_use(name: Option<&str>) -> ResourceLoader {
        ResourceLoader::new(name)
    }

    /// The loader (resource file) name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Uno `ResourceLoader.DefaultLanguage`: the culture tried after the language list.
    pub fn default_language() -> Option<String> {
        DEFAULT_LANGUAGE.with(|d| d.borrow().clone())
    }

    /// Sets [`ResourceLoader::default_language`].
    pub fn set_default_language(language: Option<&str>) {
        DEFAULT_LANGUAGE.with(|d| *d.borrow_mut() = language.map(str::to_owned));
    }

    /// `GetString`: the value for the best culture, or the empty string when no table has the
    /// key (or a table is malformed: use [`ResourceLoader::lookup`] to see the error).
    ///
    /// `/File/Key` reads `Key` from the loader named `File`. `Uid/Property` finds the
    /// `Uid.Property` entry an `x:Uid` writes, as WinUI's resource map does.
    pub fn get_string(&self, key: &str) -> String {
        self.lookup(key).ok().flatten().unwrap_or_default()
    }

    /// [`ResourceLoader::get_string`] that tells a missing key (`Ok(None)`) and a malformed
    /// table (`Err`) apart.
    pub fn lookup(&self, key: &str) -> Result<Option<String>, ReswError> {
        // Uno: "/[file]/[name]", which Uno resolves by recursing on `name`. A loop keeps the
        // same result without one stack frame per `/` (a hostile `ms-resource:` key of
        // thousands of slashes would otherwise overflow the stack, 06-REVIEW CR-01).
        let mut loader = self.name.as_str();
        let mut key = key;
        while let Some(rest) = key.strip_prefix('/') {
            let Some((file, name)) = rest.split_once('/') else {
                return Ok(None);
            };
            loader = file;
            key = name;
        }
        if loader != self.name {
            return ResourceLoader::new(Some(loader)).lookup_in_tables(key);
        }
        self.lookup_in_tables(key)
    }

    /// `key` (or its `Uid/Property` dotted form) in this loader's tables.
    fn lookup_in_tables(&self, key: &str) -> Result<Option<String>, ReswError> {
        let dotted = key.contains('/').then(|| key.replace('/', "."));
        for table in self.tables()? {
            if let Some(value) = table.get(key).or_else(|| dotted.as_deref().and_then(|k| table.get(k))) {
                return Ok(Some(value.to_owned()));
            }
        }
        Ok(None)
    }

    /// `GetStringForUri`: the string an `ms-resource:` URI names (empty when the key is
    /// missing, as `GetString`).
    pub fn get_string_for_uri(uri: &str) -> Result<String, ResourceUriError> {
        match resolve_resource_uri(uri)? {
            ResourceUri::String { loader, key } => Ok(loader.get_string(&key)),
            ResourceUri::File(_) => Err(ResourceUriError::NotAString),
        }
    }

    /// The names after `prefix.` across every table the current cultures reach, each once
    /// (`Title.Text`, `Title.AutomationProperties.Name` for prefix `Title`). `x:Uid` expands
    /// through this.
    pub fn suffixes_for(&self, prefix: &str) -> Result<Vec<String>, ReswError> {
        let lead = format!("{prefix}.");
        let mut suffixes: Vec<String> = Vec::new();
        for table in self.tables()? {
            for key in table.keys() {
                if let Some(suffix) = key.strip_prefix(&lead)
                    && !suffix.is_empty()
                    && !suffixes.iter().any(|s| s == suffix)
                {
                    suffixes.push(suffix.to_owned());
                }
            }
        }
        Ok(suffixes)
    }

    /// The tables to search, best culture first, ending with the neutral table.
    fn tables(&self) -> Result<Vec<Rc<ReswTable>>, ReswError> {
        let mut tables = Vec::new();
        for culture in culture_chain() {
            if let Some(table) = table_at(&format!("Strings/{culture}/{}.resw", self.name))? {
                tables.push(table);
            }
        }
        if let Some(table) = table_at(&format!("Strings/{}.resw", self.name))? {
            tables.push(table);
        }
        Ok(tables)
    }
}

/// What an `ms-resource:` URI names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceUri {
    /// A string `key` of `loader` (`ms-resource:Key`, `ms-resource:///Map/Key`).
    String { loader: ResourceLoader, key: String },
    /// A package file (`ms-resource:///Files/Assets/logo.png`).
    File(PackagePath),
}

/// Why an `ms-resource:` URI was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceUriError {
    /// The URI does not use the `ms-resource` scheme.
    NotMsResource,
    /// The URI names no resource.
    Empty,
    /// A `/Files/` path the shared `ms-appx` resolver refused.
    File(ResolveError),
    /// [`ResourceLoader::get_string_for_uri`] was given a file URI.
    NotAString,
}

impl std::fmt::Display for ResourceUriError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResourceUriError::NotMsResource => f.write_str("the URI scheme is not ms-resource"),
            ResourceUriError::Empty => f.write_str("the ms-resource URI names no resource"),
            ResourceUriError::File(error) => write!(f, "ms-resource file path: {error}"),
            ResourceUriError::NotAString => f.write_str("the ms-resource URI names a file, not a string"),
        }
    }
}

impl std::error::Error for ResourceUriError {}

/// Parses an `ms-resource:` URI (WinUI MRT forms):
///
/// - `ms-resource:Key` and `ms-resource:///Key`: `Key` of the default loader;
/// - `ms-resource:///Map/Key` (and `ms-resource://package/Map/Key`): `Key` of the loader `Map`;
/// - `ms-resource:///Files/Path`: the package file `Path`, validated by the shared
///   `ms-appx` resolver (no second resolver, T-06-10).
pub fn resolve_resource_uri(uri: &str) -> Result<ResourceUri, ResourceUriError> {
    let (scheme, rest) = uri.trim().split_once(':').ok_or(ResourceUriError::NotMsResource)?;
    if !scheme.eq_ignore_ascii_case("ms-resource") {
        return Err(ResourceUriError::NotMsResource);
    }
    // `//authority` names the package; only one package exists here, so it is skipped.
    let (rooted, path) = match rest.strip_prefix("//") {
        Some(after) => (true, after.find('/').map_or("", |slash| &after[slash..])),
        None => (rest.starts_with('/'), rest),
    };
    let path = path.trim_start_matches('/');
    if path.is_empty() {
        return Err(ResourceUriError::Empty);
    }
    if rooted && let Some((map, key)) = path.split_once('/') {
        if map.eq_ignore_ascii_case("Files") {
            return resolve(&format!("ms-appx:///{key}"))
                .map(ResourceUri::File)
                .map_err(ResourceUriError::File);
        }
        if key.is_empty() {
            return Err(ResourceUriError::Empty);
        }
        return Ok(ResourceUri::String {
            loader: ResourceLoader::new(Some(map)),
            key: key.to_owned(),
        });
    }
    Ok(ResourceUri::String {
        loader: ResourceLoader::new(None),
        key: path.to_owned(),
    })
}

/// Uno `GetLanguagePreferences`: the override, then `ApplicationLanguages.Languages`, then
/// `DefaultLanguage`; distinct, with the cultures sharing the override's base language first.
pub fn language_preferences() -> Vec<String> {
    let plo = ApplicationLanguages::primary_language_override();
    let mut preferences: Vec<String> = Vec::new();
    let candidates = std::iter::once(plo.clone())
        .chain(ApplicationLanguages::languages())
        .chain(ResourceLoader::default_language());
    for candidate in candidates {
        if !candidate.trim().is_empty() && !preferences.iter().any(|p| p.eq_ignore_ascii_case(&candidate)) {
            preferences.push(candidate);
        }
    }
    if !plo.is_empty() {
        // Stable: same-base cultures keep their order ahead of the rest.
        preferences.sort_by_key(|p| !base_culture(p).eq_ignore_ascii_case(base_culture(&plo)));
    }
    preferences
}

fn base_culture(culture: &str) -> &str {
    culture.split('-').next().unwrap_or(culture)
}

/// Bounds the probed cultures (Uno `MaxRequestedSubtags`): the preferences are
/// caller-controlled through `PrimaryLanguageOverride`.
const MAX_CULTURES: usize = 32;

/// The cultures probed for a lookup, best first: each preference followed by its parent tags
/// (`zh-Hant-TW`, `zh-Hant`, `zh`), as Uno's `FindForCulture` tries a culture's ancestors before
/// the next preference.
// ponytail: parents by subtag truncation only; Uno also orders same-script/same-region
// siblings it finds among loaded cultures, which needs a package listing the provider lacks.
fn culture_chain() -> Vec<String> {
    let mut chain: Vec<String> = Vec::new();
    for preference in language_preferences() {
        let mut culture = preference.as_str();
        loop {
            if !chain.iter().any(|c| c.eq_ignore_ascii_case(culture)) {
                chain.push(culture.to_owned());
            }
            match culture.rsplit_once('-') {
                Some((parent, _)) if !parent.is_empty() => culture = parent,
                _ => break,
            }
        }
    }
    chain.truncate(MAX_CULTURES);
    chain
}

/// The parsed table at `path` (a package-relative path), `Ok(None)` when no provider has it.
fn table_at(path: &str) -> Result<Option<Rc<ReswTable>>, ReswError> {
    // Route the name through the shared resolver: a culture or loader name carrying `..`, a
    // backslash or a drive letter never reaches a provider (T-06-10).
    let Ok(path) = resolve(&format!("ms-appx:///{path}")) else {
        return Ok(None);
    };
    if let Some(table) = TABLES.with(|t| t.borrow().get(&path).cloned()) {
        return Ok(Some(table));
    }
    let Some(text) = package_provider::lookup(&path) else {
        return Ok(None);
    };
    let table = Rc::new(ReswTable::parse(text)?);
    TABLES.with(|t| t.borrow_mut().insert(path, Rc::clone(&table)));
    Ok(Some(table))
}
