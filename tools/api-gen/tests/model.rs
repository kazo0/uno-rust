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

const REAL: &str = include_str!("../../../api/sources/types.json");

fn with_extra_type(src: &str, name: &str) -> String {
    let mut v: serde_json::Value = serde_json::from_str(src).unwrap();
    v["types"].as_array_mut().unwrap().push(serde_json::json!({
        "name": name, "kind": "class", "base": "Microsoft.UI.Xaml.FrameworkElement",
        "properties": [ { "name": "Value", "value_type": "f64", "default": "0.0" } ]
    }));
    serde_json::to_string_pretty(&v).unwrap()
}

fn assert_ids_kept(before: &IdLock, after: &IdLock) {
    for (n, id) in &before.types {
        assert_eq!(after.types.get(n), Some(id), "type id changed: {n}");
    }
    for (n, id) in &before.members {
        assert_eq!(after.members.get(n), Some(id), "member id changed: {n}");
    }
}

#[test]
fn source_type_count_near_twenty() {
    let n = serde_json::from_str::<api_gen::Sources>(REAL).unwrap().types.len();
    assert!((18..=24).contains(&n), "{n} types");
}

#[test]
fn t1_determinism() {
    let (_r, a) = temp_root(REAL);
    let (_r2, b) = temp_root(REAL);
    generate(&a).unwrap();
    let first = read_all(&a);
    generate(&a).unwrap();
    assert_eq!(first, read_all(&a));
    generate(&b).unwrap();
    assert_eq!(first, read_all(&b));
}

#[test]
fn t2_add_type_keeps_ids_changes_fingerprint() {
    let (root, p) = temp_root(REAL);
    generate(&p).unwrap();
    let (l0, m0) = (lock(&p), model(&p));
    fs::write(root.join("api/sources/types.json"), with_extra_type(REAL, "Microsoft.UI.Xaml.Controls.Primitives.RangeBase")).unwrap();
    generate(&p).unwrap();
    let (l1, m1) = (lock(&p), model(&p));
    assert_ids_kept(&l0, &l1);
    assert_eq!(l1.types.len(), l0.types.len() + 1);
    assert_eq!(l1.types["Microsoft.UI.Xaml.Controls.Primitives.RangeBase"], l0.types.values().max().unwrap() + 1);
    assert_ne!(m0.fingerprint, m1.fingerprint);
}

#[test]
fn t3_value_type_change_changes_fingerprint_only() {
    let needle = r#""name": "Opacity", "value_type": "f64""#;
    assert!(REAL.contains(needle));
    let (root, p) = temp_root(REAL);
    generate(&p).unwrap();
    let (l0, m0) = (lock(&p), model(&p));
    fs::write(root.join("api/sources/types.json"), REAL.replace(needle, r#""name": "Opacity", "value_type": "f32""#)).unwrap();
    generate(&p).unwrap();
    let (l1, m1) = (lock(&p), model(&p));
    assert_eq!(l0, l1);
    assert_ne!(m0.fingerprint, m1.fingerprint);
}

#[test]
fn t4_whitespace_does_not_change_anything() {
    let (_r, a) = temp_root(REAL);
    // JSON strings cannot hold raw newlines, so this only touches insignificant whitespace.
    let (_r2, b) = temp_root(&REAL.replace('\n', "\n\n\t   ").replace(": ", " :  "));
    generate(&a).unwrap();
    generate(&b).unwrap();
    assert_eq!(read_all(&a), read_all(&b));
}

#[test]
fn t5_edited_lock_entry_is_refused() {
    let (_r, p) = temp_root(REAL);
    generate(&p).unwrap();
    let lock_path = p.out_model.join("ids.lock");
    let original = fs::read_to_string(&lock_path).unwrap();
    let mut l = lock(&p);
    *l.types.get_mut("Microsoft.UI.Xaml.Controls.Grid").unwrap() = 999;
    fs::write(&lock_path, serde_json::to_string_pretty(&l).unwrap()).unwrap();
    let err = generate(&p).unwrap_err();
    assert!(err.contains("ID CHANGE REFUSED: Microsoft.UI.Xaml.Controls.Grid"), "{err}");
    // Duplicate IDs are refused too, even without a previous model.
    let mut l: IdLock = serde_json::from_str(&original).unwrap();
    *l.members.get_mut("Microsoft.UI.Xaml.UIElement.Opacity").unwrap() = 2;
    fs::write(&lock_path, serde_json::to_string_pretty(&l).unwrap()).unwrap();
    fs::remove_file(p.out_model.join("uno-api.json")).unwrap();
    assert!(generate(&p).unwrap_err().contains("ID CHANGE REFUSED"));
}

#[test]
fn t6_interrupted_write_leaves_previous_lock() {
    let (root, p) = temp_root(REAL);
    generate(&p).unwrap();
    let lock_path = p.out_model.join("ids.lock");
    let before = fs::read_to_string(&lock_path).unwrap();
    fs::write(root.join("api/sources/types.json"), with_extra_type(REAL, "Microsoft.UI.Xaml.Controls.Canvas")).unwrap();
    let files = build(&p).unwrap();
    assert!(api_gen::write_all(&files, Some(&lock_path)).is_err());
    assert_eq!(before, fs::read_to_string(&lock_path).unwrap());
    assert!(!p.out_model.join("ids.lock.tmp").exists());
    // The next clean run still succeeds and appends.
    generate(&p).unwrap();
    assert!(lock(&p).types.contains_key("Microsoft.UI.Xaml.Controls.Canvas"));
}

const TRACER: &str = r#"{
  "types": [
    { "name": "Microsoft.UI.Xaml.Visibility", "kind": "enum",
      "enum_values": [ { "name": "Visible", "value": 0 }, { "name": "Collapsed", "value": 1 } ] },
    { "name": "Windows.Foundation.Thickness", "kind": "struct",
      "fields": [ { "name": "Left", "type": "f64" }, { "name": "Top", "type": "f64" },
                  { "name": "Right", "type": "f64" }, { "name": "Bottom", "type": "f64" } ] },
    { "name": "Microsoft.UI.Xaml.UIElement", "kind": "class",
      "properties": [
        { "name": "Visibility", "value_type": "Microsoft.UI.Xaml.Visibility", "default": "Visible" },
        { "name": "Margin", "value_type": "Windows.Foundation.Thickness", "default": "0,0,0,0" }
      ],
      "events": [
        { "name": "Tapped", "handler": "Microsoft.UI.Xaml.Input.TappedEventHandler",
          "args_type": "Microsoft.UI.Xaml.Input.TappedRoutedEventArgs", "routed": true }
      ] }
  ]
}"#;

#[test]
fn tracer_enum_struct_and_routed_event_emit_with_ids() {
    let (_root, p) = temp_root(TRACER);
    generate(&p).unwrap();
    let rust = fs::read_to_string(&p.out_rust).unwrap();
    let h = fs::read_to_string(&p.out_c).unwrap();
    let l = lock(&p);
    let vis = l.types["Microsoft.UI.Xaml.Visibility"];
    let collapsed = l.members["Microsoft.UI.Xaml.Visibility.Collapsed"];
    assert!(rust.contains(&format!("pub const TYPE_VISIBILITY: u32 = {vis};")));
    assert!(rust.contains(&format!("pub const ENUM_VISIBILITY_COLLAPSED: u32 = {collapsed};")));
    assert!(h.contains(&format!("#define UNO_TYPE_VISIBILITY {vis}u")));
    assert!(h.contains(&format!("#define UNO_ENUM_VISIBILITY_COLLAPSED {collapsed}u")));
    assert!(rust.contains("pub const VALUE_KIND_STRUCT: i32 = 10;"));
    assert!(rust.contains("pub const VALUE_KIND_FOREIGN: i32 = 11;"));
    assert!(rust.contains("routed: true"));
    assert!(rust.contains("name: \"Visibility\", value_kind: 9"));
    assert!(rust.contains("name: \"Margin\", value_kind: 10"));
    assert!(rust.contains("default: DefaultValue::Enum(0)"));
    assert!(rust.contains("default: DefaultValue::Struct(&[0.0, 0.0, 0.0, 0.0])"));
    assert!(h.contains("#define UNO_VALUE_KIND_ENUM 9"));
    assert!(h.contains("#define UNO_VALUE_KIND_STRUCT 10"));
    assert!(h.contains("#define UNO_VALUE_KIND_FOREIGN 11"));
}

const COLLIDING: &str = r#"{
  "types": [
    { "name": "A.X", "kind": "class", "properties": [ { "name": "V", "value_type": "f64", "default": "0.0" } ] },
    { "name": "B.Primitives.X", "kind": "class", "properties": [ { "name": "V", "value_type": "f64", "default": "0.0" } ] }
  ]
}"#;

#[test]
fn colliding_short_type_names_are_qualified_deterministically() {
    let (_r, p) = temp_root(COLLIDING);
    generate(&p).unwrap();
    let l = lock(&p);
    let ax = l.types["A.X"];
    let bx = l.types["B.Primitives.X"];
    assert!(ax < bx, "types are numbered in name order");
    let rust = fs::read_to_string(&p.out_rust).unwrap();
    assert!(rust.contains(&format!("pub const TYPE_X: u32 = {ax};")));
    assert!(rust.contains(&format!("pub const TYPE_PRIMITIVES_X: u32 = {bx};")));
    assert!(rust.contains(&format!("pub const PROP_X_V: u32 = {};", l.members["A.X.V"])));
    assert!(rust.contains(&format!("pub const PROP_PRIMITIVES_X_V: u32 = {};", l.members["B.Primitives.X.V"])));
    let h = fs::read_to_string(&p.out_c).unwrap();
    assert!(h.contains(&format!("#define UNO_TYPE_PRIMITIVES_X {bx}u")));
    assert!(h.contains(&format!("#define UNO_PROP_PRIMITIVES_X_V {}u", l.members["B.Primitives.X.V"])));
}

#[test]
fn v1_lock_and_model_are_read_and_written_as_v2() {
    let (_root, p) = temp_root(ONE_TYPE);
    generate(&p).unwrap();
    let lock_path = p.out_model.join("ids.lock");
    let model_path = p.out_model.join("uno-api.json");
    let mut l = lock(&p);
    l.format = "uno-api/1".to_string();
    fs::write(&lock_path, serde_json::to_string_pretty(&l).unwrap()).unwrap();
    let mut m = model(&p);
    m.format = "uno-api/1".to_string();
    fs::write(&model_path, serde_json::to_string_pretty(&m).unwrap()).unwrap();
    generate(&p).unwrap();
    assert!(fs::read_to_string(&lock_path).unwrap().contains("\"format\": \"uno-api/2\""));
    assert!(fs::read_to_string(&model_path).unwrap().contains("\"format\": \"uno-api/2\""));
    l.format = "uno-api/99".to_string();
    fs::write(&lock_path, serde_json::to_string_pretty(&l).unwrap()).unwrap();
    let err = generate(&p).unwrap_err();
    assert!(err.contains("unsupported ids.lock format"), "{err}");
}

#[test]
fn unresolved_named_value_types_keep_named_kind_and_class_is_object() {
    let src = r#"{ "types": [
      { "name": "A.Base", "kind": "class" },
      { "name": "A.Derived", "kind": "class", "base": "A.Base",
        "properties": [
          { "name": "Self", "value_type": "A.Base", "default": "null" },
          { "name": "Unknown", "value_type": "B.SomeEnum", "default": "Some" }
        ] }
    ] }"#;
    let (_r, p) = temp_root(src);
    generate(&p).unwrap();
    let rust = fs::read_to_string(&p.out_rust).unwrap();
    assert!(rust.contains("name: \"Self\", value_kind: 7"));
    assert!(rust.contains("name: \"Unknown\", value_kind: 8"));
    assert!(rust.contains("default: DefaultValue::Null"));
    assert!(rust.contains("default: DefaultValue::Str(\"Some\")"));
}

#[test]
fn removal_leaves_tombstone_and_id_is_not_reused() {
    let (root, p) = temp_root(REAL);
    let extra = with_extra_type(REAL, "Microsoft.UI.Xaml.Controls.Canvas");
    fs::write(root.join("api/sources/types.json"), &extra).unwrap();
    generate(&p).unwrap();
    let canvas = lock(&p).types["Microsoft.UI.Xaml.Controls.Canvas"];
    fs::write(root.join("api/sources/types.json"), REAL).unwrap();
    generate(&p).unwrap();
    let l = lock(&p);
    assert_eq!(l.types["Microsoft.UI.Xaml.Controls.Canvas"], canvas);
    assert!(l.tombstones.contains("Microsoft.UI.Xaml.Controls.Canvas"));
    fs::write(root.join("api/sources/types.json"), with_extra_type(REAL, "Microsoft.UI.Xaml.Controls.RelativePanel")).unwrap();
    generate(&p).unwrap();
    // The tombstoned ID still counts toward max, so it is never handed out again.
    let l2 = lock(&p);
    assert_eq!(l2.types["Microsoft.UI.Xaml.Controls.RelativePanel"], l.types.values().max().unwrap() + 1);
    assert_eq!(l2.types["Microsoft.UI.Xaml.Controls.Canvas"], canvas);
}
