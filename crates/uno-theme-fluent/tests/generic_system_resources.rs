//! Exercise the generic.xaml fallback through the catalog's actual Fluent templates.

#[path = "../../../apps/catalog/src/settings.rs"]
#[allow(dead_code)]
mod settings;
mod support;

use std::collections::BTreeSet;
use std::fs;

use uno_host_headless::HeadlessHost;
use uno_props::diagnostics::{self, DiagnosticKind};

#[test]
fn catalog_pages_have_no_unresolved_generic_resources() {
    let mut unresolved = BTreeSet::new();
    let pages = fs::read_dir("../../apps/catalog/pages").expect("catalog pages");
    let mut count = 0;
    for entry in pages {
        let path = entry.expect("page").path();
        if path.extension().is_none_or(|ext| ext != "xaml") {
            continue;
        }
        count += 1;
        let xaml = fs::read_to_string(&path).expect("page XAML");
        for theme in ["light", "dark", "highcontrast"] {
            let mut host = HeadlessHost::new(1024.0, 720.0, 1.0).expect("headless host");
            support::install_fluent();
            settings::apply(
                &settings::CatalogSettings::DEFAULT
                    .with_theme(theme)
                    .expect("theme"),
            );
            diagnostics::set_strict(true);
            let root = support::load(&xaml);
            host.set_content(root).expect("content");
            host.run_until_idle().expect("settles");
            diagnostics::set_strict(false);
            for record in diagnostics::take_records() {
                if record.kind == DiagnosticKind::ThemeResourceUnresolved {
                    unresolved.insert(format!("{} {theme} {}", path.display(), record.key_or_path));
                }
            }
        }
    }
    assert!(count > 0);
    assert!(unresolved.is_empty(), "{unresolved:#?}");
}
