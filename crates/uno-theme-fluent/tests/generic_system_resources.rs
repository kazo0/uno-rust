//! Exercise the generic.xaml fallback through the catalog's actual Fluent templates.

#[path = "../../../apps/catalog/src/settings.rs"]
#[allow(dead_code)]
mod settings;
mod support;

use std::collections::BTreeSet;
use std::fs;

use uno_host_headless::HeadlessHost;
use uno_props::diagnostics::{self, DiagnosticKind};

// Lists populates its groups in code after loading the XAML. Mount the header
// separately to exercise its built-in setters and the template's divider.
#[test]
fn list_view_header_uses_generic_theme_resources() {
    use uno_element::selectors::list_view_header_item::ListViewHeaderItem;
    use uno_element::{Control, VisualTreeHelper};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{
        PROP_CONTROL_BACKGROUND, PROP_CONTROL_FONTSIZE, PROP_FRAMEWORKELEMENT_MINHEIGHT,
        PROP_SHAPE_STROKE,
    };
    use uno_props::{SolidColorBrush, Value};

    let brush_argb = |value: Value| {
        let Value::Object(brush) = value else {
            panic!("expected brush, got {value:?}")
        };
        let color = SolidColorBrush::color(&brush).expect("solid color");
        u32::from_be_bytes([color.a, color.r, color.g, color.b])
    };
    for (theme, stroke) in [
        ("light", 0x3300_0000),
        ("dark", 0x33FF_FFFF),
        ("highcontrast", 0xFFFF_FFFF),
    ] {
        let mut host = HeadlessHost::new(300.0, 200.0, 1.0).expect("headless host");
        support::install_fluent();
        settings::apply(
            &settings::CatalogSettings::DEFAULT
                .with_theme(theme)
                .expect("theme"),
        );
        let header = ListViewHeaderItem::create();
        host.set_content(header.clone()).expect("content");
        host.run_until_idle().expect("settles");
        assert_eq!(
            header.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINHEIGHT)),
            Value::F64(44.0)
        );
        assert_eq!(
            header.get_value(PropertyIndex(PROP_CONTROL_FONTSIZE)),
            Value::F64(20.0)
        );
        assert_eq!(
            brush_argb(header.get_value(PropertyIndex(PROP_CONTROL_BACKGROUND))),
            0x00FF_FFFF
        );
        let root = Control::template_root(&header).expect("header StackPanel");
        let divider = VisualTreeHelper::get_child(&root, 1).expect("divider");
        assert_eq!(
            brush_argb(divider.get_value(PropertyIndex(PROP_SHAPE_STROKE))),
            stroke,
            "{theme}"
        );
    }
}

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
            let page = uno_element::Page::create();
            uno_xaml::XamlReader::load_into_with_events(
                &xaml,
                None,
                &uno_xaml::ParseOptions::untrusted(),
                &page,
                settings::connect_event,
            )
            .expect("load page");
            host.set_content(page).expect("content");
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
