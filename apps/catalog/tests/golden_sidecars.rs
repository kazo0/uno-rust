//! Guards on the catalog reference sidecars (`tests/golden/catalog-*.json`, written by
//! `tools/oracles/uno-capture --scene catalog`), so a later re-capture cannot silently regress the
//! oracle (08-31, gap G3):
//!
//! - Exclusions: only the two ProgressRings on the RangeProgress page are excluded (orchestrator
//!   ruling, owner away: Uno draws both through AnimatedVisualPlayer + LottieGen code, REND-05 v2).
//!   Each RangeProgress sidecar carries exactly two exclude rects, equal to the ring bounds the
//!   oracle computed and recorded in the same sidecar's `diagnostics`; every other sidecar has no
//!   exclude rect (tracking/deviations/08-31-catalog-oracle.md).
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
    let bounds = &diagnostics[key];
    ["left", "top", "right", "bottom"].map(|side| {
        bounds[side].as_u64().unwrap_or_else(|| panic!("{name}: diagnostics.{key}.{side} is missing"))
    })
}

#[test]
fn catalog_sidecar_excludes_only_progress_rings() {
    for (name, sidecar) in catalog_sidecars() {
        let excludes = sidecar["exclude"].as_array().cloned().unwrap_or_default();
        if !name.starts_with("catalog-rangeprogress-") {
            assert!(excludes.is_empty(), "{name}: only RangeProgress sidecars may exclude regions");
            continue;
        }
        let diagnostics = &sidecar["diagnostics"];
        let mut expected = vec![
            bounds_rect(&name, diagnostics, "RingDeterminateBounds"),
            bounds_rect(&name, diagnostics, "RingIndeterminateBounds"),
        ];
        let mut actual: Vec<[u64; 4]> = excludes
            .iter()
            .map(|exclude| {
                let rect = exclude["rect"].as_array().unwrap_or_else(|| panic!("{name}: exclude without rect"));
                assert_eq!(rect.len(), 4, "{name}: exclude rect is [l, t, r, b]");
                [0, 1, 2, 3].map(|i| rect[i].as_u64().unwrap_or_else(|| panic!("{name}: rect value")))
            })
            .collect();
        expected.sort();
        actual.sort();
        assert_eq!(actual, expected, "{name}: the excludes are exactly the two ProgressRing bounds");
        for (ring, rect) in ["RingDeterminateBounds", "RingIndeterminateBounds"].iter().zip(&expected) {
            assert!(rect[2] > rect[0] && rect[3] > rect[1], "{name}: {ring} is not empty");
        }
    }
}

#[test]
fn lists_and_tabview_oracle_diagnostics_are_valid() {
    for (name, sidecar) in catalog_sidecars() {
        let diagnostics = &sidecar["diagnostics"];
        if name.starts_with("catalog-lists-") {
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
