use api_gen::{IdLock, Model, Paths, build, generate};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const ONE_TYPE: &str = r#"{ "types": [ { "name": "Microsoft.UI.Xaml.UIElement", "kind": "class",
  "properties": [ { "name": "Opacity", "value_type": "f64", "default": "1.0" } ] } ] }"#;

/// Fresh temp repo root with `api/sources/types.json`; never touches the checked-in api/.
fn temp_root(sources: &str) -> (PathBuf, Paths) {
    static N: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!(
        "api-gen-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("api/sources")).unwrap();
    fs::write(root.join("api/sources/types.json"), sources).unwrap();
    let paths = Paths::under(&root);
    (root, paths)
}

fn read_all(paths: &Paths) -> Vec<String> {
    [
        paths.out_model.join("ids.lock"),
        paths.out_model.join("uno-api.json"),
        paths.out_rust.clone(),
        paths.out_c.clone(),
    ]
    .iter()
    .map(|p| fs::read_to_string(p).unwrap())
    .collect()
}

fn lock(paths: &Paths) -> IdLock {
    serde_json::from_str(&fs::read_to_string(paths.out_model.join("ids.lock")).unwrap()).unwrap()
}

fn model(paths: &Paths) -> Model {
    serde_json::from_str(&fs::read_to_string(paths.out_model.join("uno-api.json")).unwrap()).unwrap()
}

#[test]
fn tracer_one_type() {
    let (_root, paths) = temp_root(ONE_TYPE);
    generate(&paths).unwrap();
    let l = lock(&paths);
    assert_eq!(l.types["Microsoft.UI.Xaml.UIElement"], 1);
    assert_eq!(l.members["Microsoft.UI.Xaml.UIElement.Opacity"], 1);
    let fp = model(&paths).fingerprint;
    assert_eq!(fp.len(), 16);
    assert!(fp.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    let first = read_all(&paths);
    generate(&paths).unwrap();
    assert_eq!(first, read_all(&paths));
    assert!(build(&paths).is_ok());
}
