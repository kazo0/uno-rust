//! `Windows.Globalization.ApplicationLanguages`: the primary language override and the
//! language list resource lookups walk.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/Globalization/ApplicationLanguages.cs
//! Implements: Windows.Globalization.ApplicationLanguages
//!
//! Like Uno's static class the state is per UI thread. The core has no `CultureInfo`, so
//! `ManifestLanguages` defaults to Uno's invariant fallback (`en-US`) and the host sets the
//! real list with [`ApplicationLanguages::set_manifest_languages`]. Persisting the override in
//! `ApplicationData.LocalSettings` is 06-08's ApplicationData subset.

use std::cell::RefCell;

struct State {
    primary_language_override: String,
    manifest_languages: Vec<String>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        primary_language_override: String::new(),
        manifest_languages: vec!["en-US".to_owned()],
    });
}

/// `ApplicationLanguages` static entry points.
pub struct ApplicationLanguages;

impl ApplicationLanguages {
    /// `PrimaryLanguageOverride`; empty when unset.
    pub fn primary_language_override() -> String {
        STATE.with(|s| s.borrow().primary_language_override.clone())
    }

    /// Sets `PrimaryLanguageOverride` (`None` clears it, as Uno maps `null` to empty).
    pub fn set_primary_language_override(value: Option<&str>) {
        STATE.with(|s| s.borrow_mut().primary_language_override = value.unwrap_or("").to_owned());
    }

    /// `ManifestLanguages`.
    pub fn manifest_languages() -> Vec<String> {
        STATE.with(|s| s.borrow().manifest_languages.clone())
    }

    /// Host seam: the languages the platform reports (Uno reads `CultureInfo` for these).
    pub fn set_manifest_languages(languages: &[&str]) {
        STATE.with(|s| {
            s.borrow_mut().manifest_languages = languages
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| (*l).to_owned())
                .collect();
        });
    }

    /// `Languages`: the override (when set) followed by the manifest languages, distinct.
    pub fn languages() -> Vec<String> {
        STATE.with(|s| {
            let s = s.borrow();
            let mut languages = Vec::with_capacity(s.manifest_languages.len() + 1);
            if !s.primary_language_override.trim().is_empty() {
                languages.push(s.primary_language_override.clone());
            }
            for language in &s.manifest_languages {
                if !languages.contains(language) {
                    languages.push(language.clone());
                }
            }
            languages
        })
    }
}
