//! The fast evidence check. xtask size-report --check repeats both dist links.
#[path = "../../../apps/catalog/src/generated/theme.rs"]
#[allow(dead_code)]
mod theme;

use serde_json::Value;
use std::collections::BTreeSet;

#[test]
fn compiled_catalog_size_record_matches_reachability() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../baseline/theme-size-09.json"
    );
    let record: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(record["published_claim"], false);
    assert_eq!(record["phase1_baseline"], "baseline/results.json");
    assert_eq!(record["profile"], "dist");
    assert_eq!(record["app"], "catalog");
    let small = &record["by_use"];
    let whole = &record["whole_theme"];
    assert!(small["binary_bytes"].as_u64().unwrap() < whole["binary_bytes"].as_u64().unwrap());
    for (build, paths) in [
        (small, theme::BY_USE_UNITS),
        (whole, uno_theme_fluent::compiled::UNIT_PATHS),
    ] {
        assert_eq!(build["corpus_xaml_present"], false);
        let units = build["units"].as_array().unwrap();
        assert_eq!(units.len(), paths.len());
        let mut names = BTreeSet::new();
        let mut bytes = build["unattributed_rodata_bytes"].as_u64().unwrap();
        for (unit, path) in units.iter().zip(paths) {
            assert_eq!(unit["path"], *path);
            assert_eq!(unit["name"], uno_xamlc::theme::unit_name(path));
            assert!(names.insert(path));
            let selected = theme::BY_USE_UNITS.contains(path);
            assert_eq!(unit["by_use"], selected);
            let data = unit["rodata_bytes"].as_u64().unwrap();
            if selected {
                assert!(data > 0, "missing data for {path}");
            }
            bytes += data + unit["text_bytes"].as_u64().unwrap();
        }
        assert!(bytes <= build["binary_bytes"].as_u64().unwrap());
    }
}
