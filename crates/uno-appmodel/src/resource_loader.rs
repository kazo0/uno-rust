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

use uno_imaging::ms_appx::{PackagePath, resolve};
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
        if let Some(rest) = key.strip_prefix('/') {
            // Uno: "/[file]/[name]".
            let Some((file, name)) = rest.split_once('/') else {
                return Ok(None);
            };
            return ResourceLoader::new(Some(file)).lookup(name);
        }
        let dotted = key.contains('/').then(|| key.replace('/', "."));
        for table in self.tables()? {
            if let Some(value) = table.get(key).or_else(|| dotted.as_deref().and_then(|k| table.get(k))) {
                return Ok(Some(value.to_owned()));
            }
        }
        Ok(None)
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

/// The cultures probed for a lookup, best first.
fn culture_chain() -> Vec<String> {
    language_preferences()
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
