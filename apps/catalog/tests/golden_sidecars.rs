//! Guards on the catalog reference sidecars (`tests/golden/catalog-*.json`, written by
//! `tools/oracles/uno-capture --scene catalog`), so a later re-capture cannot silently regress the
//! oracle (08-31, gap G3):
//!
//! - Every capture must record the pinned accent palette and the two animation counts.
//! - Each exclusion must be documented, allow-listed and equal to an oracle-measured element.
//!   See tracking/deviations/08-57-catalog-oracle-alignment.md.
//! - Validity: the Lists references realized every list's containers and the TabView references
//!   show the selected tab's content.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Every catalog reference sidecar, as `(file name, parsed JSON)`.
fn catalog_sidecars() -> Vec<(String, Value)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("tests/golden")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            name.starts_with("catalog-") && name.ends_with(".json")
        })
        .collect();
    paths.sort();
    assert!(paths.len() >= 65, "expected the 65 catalog sidecars, found {}", paths.len());
    paths
        .into_iter()
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
            let json = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, json)
        })
        .collect()
}

/// `{left, top, right, bottom}` as the image-diff `rect` order.
fn bounds_rect(name: &str, diagnostics: &Value, key: &str) -> [u64; 4] {
    let bounds = diagnostics
        .get(key)
        .unwrap_or_else(|| panic!("{name}: missing diagnostics.{key}"));
    ["left", "top", "right", "bottom"].map(|side| {
        bounds[side].as_u64().unwrap_or_else(|| panic!("{name}: diagnostics.{key}.{side} is missing"))
    })
}

// Sidecar name prefix, oracle diagnostics key, deviation cited in the exclusion reason.
const ALLOWED_EXCLUDES: &[(&str, &str, &str)] = &[
    (
        "catalog-rangeprogress-",
        "RingDeterminateBounds",
        "08-31-catalog-oracle.md",
    ),
    (
        "catalog-rangeprogress-",
        "RingIndeterminateBounds",
        "08-31-catalog-oracle.md",
    ),
];

#[test]
fn exclusions_have_matching_deviation_sections() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tracking/deviations");
    let doc = std::fs::read_to_string(dir.join("08-57-catalog-oracle-alignment.md"))
        .expect("oracle deviations");
    let counts: Vec<_> = doc
        .lines()
        .filter(|line| line.starts_with("allowed-excludes:"))
        .collect();
    assert_eq!(
        counts,
        [format!("allowed-excludes: {}", ALLOWED_EXCLUDES.len())]
    );
    let mut sections: Vec<_> = doc
        .lines()
        .filter(|line| line.starts_with("## Exclusion:"))
        .collect();
    let mut expected = Vec::new();
    for &(prefix, key, file) in ALLOWED_EXCLUDES {
        assert!(dir.join(file).is_file(), "missing deviation {file}");
        expected.push(format!("## Exclusion: {prefix} {key}"));
    }
    sections.sort();
    expected.sort();
    assert_eq!(sections, expected);
}

#[test]
fn catalog_exclusions_match_measured_bounds() {
    for (name, sidecar) in catalog_sidecars() {
        let excludes = sidecar["exclude"]
            .as_array()
            .unwrap_or_else(|| panic!("{name}: missing exclude array"));
        let mut expected = Vec::new();
        for &(prefix, key, file) in ALLOWED_EXCLUDES {
            if name.starts_with(prefix) {
                let rect = bounds_rect(&name, &sidecar["diagnostics"], key);
                assert!(
                    rect[2] > rect[0] && rect[3] > rect[1],
                    "{name}: empty {key}"
                );
                expected.push((rect, file));
            }
        }
        for exclude in excludes {
            let rect: [u64; 4] = serde_json::from_value(exclude["rect"].clone())
                .unwrap_or_else(|e| panic!("{name}: invalid exclude rect: {e}"));
            let reason = exclude["reason"].as_str().expect("exclude reason");
            let index = expected
                .iter()
                .position(|(bounds, file)| {
                    *bounds == rect && reason.ends_with(&format!("tracking/deviations/{file}"))
                })
                .unwrap_or_else(|| panic!("{name}: unlisted or duplicate exclusion {exclude}"));
            expected.swap_remove(index);
        }
        assert!(
            expected.is_empty(),
            "{name}: missing exclusions {expected:?}"
        );
    }
}

#[test]
fn catalog_sidecars_record_capture_conditions() {
    // uno@2644c82a6f src/Uno.UI/UI/Xaml/Style/Generic/SystemResources.xaml:9-15
    let palette = serde_json::json!([
        "#FF0078D7",
        "#FF005A9E",
        "#FF004275",
        "#FF002642",
        "#FF429CE3",
        "#FF76B9ED",
        "#FFA6D8FF"
    ]);
    for (name, sidecar) in catalog_sidecars() {
        let diagnostics = &sidecar["diagnostics"];
        assert_eq!(
            diagnostics["AccentPalette"], palette,
            "{name}: accent palette"
        );
        for key in ["SettledStoryboards", "AnimatedIconFallbacks"] {
            assert!(
                diagnostics[key].is_u64(),
                "{name}: invalid or missing {key}"
            );
        }
    }
}

#[test]
fn toggles_tracer_settles_storyboards_and_uses_fallbacks() {
    let name = "catalog-toggles-light-ts100-100.json";
    let (_, sidecar) = catalog_sidecars()
        .into_iter()
        .find(|(file, _)| file == name)
        .expect("Toggles tracer");
    let diagnostics = &sidecar["diagnostics"];
    for key in ["SettledStoryboards", "AnimatedIconFallbacks"] {
        assert!(
            diagnostics[key].as_u64().unwrap_or_default() > 0,
            "{name}: missing or zero {key}"
        );
    }
}

#[test]
fn lists_and_tabview_oracle_diagnostics_are_valid() {
    for (name, sidecar) in catalog_sidecars() {
        let diagnostics = &sidecar["diagnostics"];
        if name.starts_with("catalog-lists-") {
            assert_eq!(
                diagnostics["GroupedListViewGroups"], 3,
                "{name}: collection groups"
            );
            assert_eq!(
                diagnostics["GroupedListViewContainers"], 6,
                "{name}: grouped items"
            );
            // Keep the upstream header gap observable without requiring Uno to stay broken.
            assert!(
                diagnostics["GroupedListViewHeaders"].is_u64(),
                "{name}: missing header count"
            );
            for key in ["ListBoxContainers", "ListViewContainers", "GridViewContainers", "FlipViewContainers"] {
                let count = diagnostics[key].as_u64().unwrap_or(0);
                assert!(count > 0, "{name}: {key} is {count}; the oracle did not realize the list's containers");
            }
        } else if name.starts_with("catalog-tabview-") {
            assert_eq!(
                diagnostics["TabViewSelectedContentLoaded"].as_bool(),
                Some(true),
                "{name}: the selected tab's content is not in the oracle's visual tree"
            );
        }
    }
}
