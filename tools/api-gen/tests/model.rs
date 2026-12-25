use api_gen::{IdLock, Model, Paths, build, generate};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const ONE_TYPE: &str = r#"{ "types": [ { "name": "Microsoft.UI.Xaml.UIElement", "kind": "class",
  "properties": [ { "name": "Opacity", "value_type": "f64", "default": "1.0" } ] } ] }"#;

struct TempRoot(PathBuf);

impl std::ops::Deref for TempRoot {
    type Target = std::path::Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.0) {
            eprintln!("failed to remove {}: {err}", self.0.display());
        }
    }
}

/// Fresh temp repo root with `api/sources/types.json`; never touches the checked-in api/.
fn temp_root(sources: &str) -> (TempRoot, Paths) {
    static N: AtomicU32 = AtomicU32::new(0);
    let root = loop {
        let path = std::env::temp_dir().join(format!(
            "api-gen-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => break TempRoot(path),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => panic!("failed to create {}: {err}", path.display()),
        }
    };
    fs::create_dir_all(root.join("api/sources")).unwrap();
    fs::write(root.join("api/sources/types.json"), sources).unwrap();
    let paths = Paths::under(&root);
    (root, paths)
}

#[test]
fn temp_root_is_removed_on_drop() {
    let (root, _paths) = temp_root(ONE_TYPE);
    let path = root.to_path_buf();
    assert!(path.join("api/sources/types.json").is_file());
    drop(root);
    assert!(!path.try_exists().unwrap());
}

#[test]
fn temp_root_is_removed_on_unwind() {
    let mut path = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (root, _paths) = temp_root(ONE_TYPE);
        path = Some(root.to_path_buf());
        panic!("simulate a failing test");
    }));
    assert!(result.is_err());
    assert!(!path.unwrap().try_exists().unwrap());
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

const REAL: &str = include_str!("../../../api/sources/xamlom.json");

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
fn extracted_model_holds_the_xamlom_public_surface() {
    let src = serde_json::from_str::<api_gen::Sources>(REAL).unwrap();
    // The RESEARCH probe measured 843 public XamlOM class entries in Microsoft.UI.Xaml*
    // before the IDL check (reported in api/sources/idl-check.md). The checked-in model is
    // that surface after IDL filtering and generic-instantiation grouping: 634 classes,
    // 79 interfaces, 17 structs and 186 enums.
    let xaml = src.types.iter().filter(|t| t.name.starts_with("Microsoft.UI.Xaml"));
    let total = xaml.clone().count();
    let classes = xaml.filter(|t| matches!(t.kind, api_gen::Kind::Class)).count();
    assert!(total >= 838, "{total} Microsoft.UI.Xaml types");
    assert!(classes >= 630, "{classes} Microsoft.UI.Xaml classes");
    let ui = src.types.iter().find(|t| t.name == "Microsoft.UI.Xaml.UIElement").unwrap();
    assert!(ui.properties.iter().any(|p| p.name == "Opacity"));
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
    fs::write(root.join("api/sources/types.json"), with_extra_type(REAL, "Microsoft.UI.Xaml.Controls.Primitives.FakeRangeBase")).unwrap();
    generate(&p).unwrap();
    let (l1, m1) = (lock(&p), model(&p));
    assert_ids_kept(&l0, &l1);
    assert_eq!(l1.types.len(), l0.types.len() + 1);
    assert_eq!(l1.types["Microsoft.UI.Xaml.Controls.Primitives.FakeRangeBase"], l0.types.values().max().unwrap() + 1);
    assert_ne!(m0.fingerprint, m1.fingerprint);
}

#[test]
fn t3_value_type_change_changes_fingerprint_only() {
    let needle = "\"name\": \"Opacity\",\n          \"value_type\": \"f64\"";
    assert!(REAL.contains(needle));
    let (root, p) = temp_root(REAL);
    generate(&p).unwrap();
    let (l0, m0) = (lock(&p), model(&p));
    fs::write(
        root.join("api/sources/types.json"),
        REAL.replacen(needle, "\"name\": \"Opacity\",\n          \"value_type\": \"f32\"", 1),
    )
    .unwrap();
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
    fs::write(root.join("api/sources/types.json"), with_extra_type(REAL, "Microsoft.UI.Xaml.Controls.FakeCanvas")).unwrap();
    let files = build(&p).unwrap();
    assert!(api_gen::write_all(&files, Some(&lock_path)).is_err());
    assert_eq!(before, fs::read_to_string(&lock_path).unwrap());
    assert!(!p.out_model.join("ids.lock.tmp").exists());
    // The next clean run still succeeds and appends.
    generate(&p).unwrap();
    assert!(lock(&p).types.contains_key("Microsoft.UI.Xaml.Controls.FakeCanvas"));
}

fn write_source(root: &std::path::Path, name: &str, content: &str) {
    fs::write(root.join("api/sources").join(name), content).unwrap();
}

fn prop_line<'a>(rust: &'a str, name: &str) -> &'a str {
    let needle = format!("name: \"{name}\",");
    rust.lines()
        .find(|l| l.contains("PropInfo") && l.contains(&needle))
        .unwrap_or_else(|| panic!("no PropInfo line for {name}"))
}

#[test]
fn multi_source_both_present_is_error_and_neither_is_error() {
    let (root, p) = temp_root(ONE_TYPE);
    write_source(&root, "xamlom.json", ONE_TYPE);
    let err = generate(&p).unwrap_err();
    assert!(err.contains("xamlom.json") && err.contains("types.json"), "{err}");
    fs::remove_file(root.join("api/sources/types.json")).unwrap();
    generate(&p).unwrap();
    fs::remove_file(root.join("api/sources/xamlom.json")).unwrap();
    let err = generate(&p).unwrap_err();
    assert!(err.contains("not found"), "{err}");
}

#[test]
fn overrides_apply_add_set_remove_and_require_reason() {
    let base = r#"{ "types": [ { "name": "A.C", "kind": "class", "properties": [
      { "name": "Keep", "value_type": "f64", "default": "1.0" },
      { "name": "Change", "value_type": "f64", "default": "2.0" },
      { "name": "Drop", "value_type": "f64", "default": "3.0" }
    ] } ] }"#;
    let (root, p) = temp_root(base);
    generate(&p).unwrap();
    let drop_id = lock(&p).members["A.C.Drop"];
    write_source(
        &root,
        "overrides.json",
        r#"{ "patches": [
          { "type": "A.C", "op": "set_member", "member": "Change",
            "value": { "name": "Change", "value_type": "i32", "default": "7" }, "reason": "test override" },
          { "type": "A.C", "op": "remove_member", "member": "Drop", "reason": "removed upstream" },
          { "type": "A.Added", "op": "add_type",
            "value": { "name": "A.Added", "kind": "class",
                       "properties": [ { "name": "V", "value_type": "bool", "default": "true" } ] },
            "reason": "missing from extractor" }
        ] }"#,
    );
    generate(&p).unwrap();
    let l = lock(&p);
    let m = model(&p);
    assert!(l.types.contains_key("A.Added"));
    assert!(l.tombstones.contains("A.C.Drop"));
    assert_eq!(l.members["A.C.Drop"], drop_id);
    let c = m.types.iter().find(|t| t.name == "A.C").unwrap();
    assert_eq!(c.properties.len(), 2);
    let change = c.properties.iter().find(|p| p.name == "Change").unwrap();
    assert_eq!(change.value_type, "i32");
    let rust = fs::read_to_string(&p.out_rust).unwrap();
    assert!(prop_line(&rust, "Change").contains("value_kind: 3"));
    assert!(rust.contains("pub const TYPE_ADDED:"));
    assert!(!rust.contains("name: \"Drop\""));
}

#[test]
fn overrides_reject_bad_patch() {
    let cases = [
        (
            r#"{ "patches": [ { "type": "Microsoft.UI.Xaml.UIElement", "op": "remove_member", "member": "Opacity", "reason": "  " } ] }"#,
            "reason",
        ),
        (
            r#"{ "patches": [ { "type": "A.Nope", "op": "remove_member", "member": "Keep", "reason": "x" } ] }"#,
            "unknown type",
        ),
        (
            r#"{ "patches": [ { "type": "Microsoft.UI.Xaml.UIElement", "op": "remove_member", "member": "Nope", "reason": "x" } ] }"#,
            "unknown member",
        ),
    ];
    for (ov, needle) in cases {
        let (root, p) = temp_root(ONE_TYPE);
        write_source(&root, "overrides.json", ov);
        let err = generate(&p).unwrap_err();
        assert!(err.contains(needle), "expected {needle:?} in {err}");
    }
}

#[test]
fn defaults_overlay_order_and_computed() {
    let base = r#"{ "types": [ { "name": "A.C", "kind": "class", "properties": [
      { "name": "Inline", "value_type": "f64", "default": "1.0" },
      { "name": "Overridden", "value_type": "f64", "default": "2.0" },
      { "name": "Computed", "value_type": "f64", "default": "3.0" },
      { "name": "Bare", "value_type": "f64" }
    ] } ] }"#;
    let (root, p) = temp_root(base);
    write_source(
        &root,
        "defaults.json",
        r#"{ "defaults": {
            "A.C.Overridden": { "value": "4.5", "source": "winui@14364e6c path:1" },
            "A.C.Bare": { "value": "5.0", "source": "winui@14364e6c path:2" }
          },
          "computed": [ { "property": "A.C.Computed", "source": "winui@14364e6c path:3", "owner": "Phase 7" } ] }"#,
    );
    generate(&p).unwrap();
    let rust = fs::read_to_string(&p.out_rust).unwrap();
    assert!(prop_line(&rust, "Inline").contains("DefaultValue::F64(1.0)"));
    assert!(prop_line(&rust, "Overridden").contains("DefaultValue::F64(4.5)"));
    assert!(prop_line(&rust, "Computed").contains("DefaultValue::Computed"));
    assert!(prop_line(&rust, "Bare").contains("DefaultValue::F64(5.0)"));

    let (root, p) = temp_root(base);
    write_source(
        &root,
        "defaults.json",
        r#"{ "defaults": { "A.C.Nope": { "value": "1.0", "source": "x" } }, "computed": [] }"#,
    );
    let err = generate(&p).unwrap_err();
    assert!(err.contains("A.C.Nope"), "{err}");
}

const PARSING: &str = r#"{ "types": [
  { "name": "Microsoft.UI.Xaml.Visibility", "kind": "enum",
    "enum_values": [ { "name": "Visible", "value": 0 }, { "name": "Collapsed", "value": 1 } ] },
  { "name": "Windows.Foundation.Thickness", "kind": "struct",
    "fields": [ { "name": "Left", "type": "f64" }, { "name": "Top", "type": "f64" },
                { "name": "Right", "type": "f64" }, { "name": "Bottom", "type": "f64" } ] },
  { "name": "A.C", "kind": "class", "properties": [
    { "name": "Nan", "value_type": "f64", "default": "NaN" },
    { "name": "Inf", "value_type": "f64", "default": "Infinity" },
    { "name": "NegInf", "value_type": "f64", "default": "-Infinity" },
    { "name": "Flag", "value_type": "bool", "default": "true" },
    { "name": "Count", "value_type": "i32", "default": "42" },
    { "name": "Big", "value_type": "i64", "default": "9000000000" },
    { "name": "Text", "value_type": "string", "default": "hi" },
    { "name": "Vis", "value_type": "Microsoft.UI.Xaml.Visibility", "default": "Collapsed" },
    { "name": "Sentinel", "value_type": "Microsoft.UI.Xaml.Visibility", "default": "3" },
    { "name": "Box", "value_type": "Windows.Foundation.Thickness", "default": "1,2,3,4" },
    { "name": "Obj", "value_type": "object", "default": "null" },
    { "name": "Legacy", "value_type": "B.UnknownEnum", "default": "Visible" }
  ] }
] }"#;

#[test]
fn default_strings_parse_by_value_type() {
    let (_r, p) = temp_root(PARSING);
    generate(&p).unwrap();
    let rust = fs::read_to_string(&p.out_rust).unwrap();
    assert!(prop_line(&rust, "Nan").contains("DefaultValue::F64(f64::NAN)"));
    assert!(prop_line(&rust, "Inf").contains("DefaultValue::F64(f64::INFINITY)"));
    assert!(prop_line(&rust, "NegInf").contains("DefaultValue::F64(f64::NEG_INFINITY)"));
    assert!(prop_line(&rust, "Flag").contains("DefaultValue::Bool(true)"));
    assert!(prop_line(&rust, "Count").contains("DefaultValue::I32(42)"));
    assert!(prop_line(&rust, "Big").contains("DefaultValue::I64(9000000000)"));
    assert!(prop_line(&rust, "Text").contains("DefaultValue::Str(\"hi\")"));
    assert!(prop_line(&rust, "Vis").contains("DefaultValue::Enum(1)"));
    assert!(prop_line(&rust, "Sentinel").contains("DefaultValue::Enum(3)"));
    assert!(prop_line(&rust, "Box").contains("DefaultValue::Struct(&[1.0, 2.0, 3.0, 4.0])"));
    assert!(prop_line(&rust, "Obj").contains("DefaultValue::Null"));
    assert!(prop_line(&rust, "Legacy").contains("DefaultValue::Str(\"Visible\")"));
}

#[test]
fn bad_default_is_an_error_naming_the_property() {
    let cases = [
        (r#"{ "name": "Bad", "value_type": "f64", "default": "abc" }"#, "A.C.Bad"),
        (r#"{ "name": "Bad", "value_type": "bool", "default": "yes" }"#, "A.C.Bad"),
        (
            r#"{ "name": "Bad", "value_type": "Microsoft.UI.Xaml.Visibility", "default": "Nope" }"#,
            "A.C.Bad",
        ),
        (
            r#"{ "name": "Bad", "value_type": "Windows.Foundation.Thickness", "default": "1,2" }"#,
            "A.C.Bad",
        ),
    ];
    for (prop, needle) in cases {
        let src = format!(
            r#"{{ "types": [
              {{ "name": "Microsoft.UI.Xaml.Visibility", "kind": "enum",
                 "enum_values": [ {{ "name": "Visible", "value": 0 }} ] }},
              {{ "name": "Windows.Foundation.Thickness", "kind": "struct",
                 "fields": [ {{ "name": "L", "type": "f64" }}, {{ "name": "T", "type": "f64" }},
                             {{ "name": "R", "type": "f64" }}, {{ "name": "B", "type": "f64" }} ] }},
              {{ "name": "A.C", "kind": "class", "properties": [ {prop} ] }}
            ] }}"#
        );
        let (_r, p) = temp_root(&src);
        let err = generate(&p).unwrap_err();
        assert!(err.contains(needle), "expected {needle:?} in {err}");
    }
}

#[test]
fn attached_and_instance_dp_merge_into_one_member() {
    let src = r#"{ "types": [
      { "name": "A.Target", "kind": "class" },
      { "name": "A.C", "kind": "class", "properties": [
        { "name": "Row", "value_type": "i32", "default": "0", "flags": ["inherits"] },
        { "name": "Row", "value_type": "i32", "default": "0", "flags": ["attached"], "target_type": "A.Target" }
      ] }
    ] }"#;
    let (_r, p) = temp_root(src);
    generate(&p).unwrap();
    let l = lock(&p);
    let row_keys: Vec<&String> = l.members.keys().filter(|k| k.starts_with("A.C.Row")).collect();
    assert_eq!(row_keys.len(), 1, "{row_keys:?}");
    let m = model(&p);
    let c = m.types.iter().find(|t| t.name == "A.C").unwrap();
    assert_eq!(c.properties.len(), 1);
    let row = &c.properties[0];
    assert!(row.flags.contains(&api_gen::Flag::Attached));
    assert!(row.flags.contains(&api_gen::Flag::Inherits));
    assert_eq!(row.target_type.as_deref(), Some("A.Target"));
    let rust = fs::read_to_string(&p.out_rust).unwrap();
    let line = prop_line(&rust, "Row");
    assert!(line.contains("flags: 5"), "{line}");
    assert!(line.contains(&format!("target_type: {}", l.types["A.Target"])), "{line}");
}

#[test]
fn duplicate_property_without_attached_merge_still_errors() {
    let src = r#"{ "types": [ { "name": "A.C", "kind": "class", "properties": [
      { "name": "Row", "value_type": "i32", "default": "0" },
      { "name": "Row", "value_type": "i32", "default": "0" }
    ] } ] }"#;
    let (_r, p) = temp_root(src);
    let err = generate(&p).unwrap_err();
    assert!(err.contains("duplicate member: A.C.Row"), "{err}");
}

#[test]
fn overload_keys_use_overload_name_for_non_default() {
    let src = r#"{ "types": [ { "name": "A.Frame", "kind": "class", "methods": [
      { "name": "Navigate", "returns": "void" },
      { "name": "Navigate", "overload_name": "NavigateWithContext", "default_overload": false, "returns": "void" },
      { "name": "GoBack", "returns": "void", "is_static": true }
    ] } ] }"#;
    let (_r, p) = temp_root(src);
    generate(&p).unwrap();
    let l = lock(&p);
    assert!(l.members.contains_key("A.Frame.Navigate"));
    assert!(l.members.contains_key("A.Frame.NavigateWithContext"));
    assert!(l.members.contains_key("A.Frame.GoBack"));
    let rust = fs::read_to_string(&p.out_rust).unwrap();
    assert!(rust.contains("pub const METHOD_FRAME_NAVIGATE:"));
    assert!(rust.contains("pub const METHOD_FRAME_NAVIGATEWITHCONTEXT:"));
    assert!(rust.contains("pub const METHOD_FRAME_GOBACK:"));
    // Existing method keys from types.json are unchanged.
    let (_r2, p2) = temp_root(REAL);
    generate(&p2).unwrap();
    let l2 = lock(&p2);
    assert!(l2.members.contains_key("Microsoft.UI.Xaml.UIElement.Measure"));
    assert!(l2.members.contains_key("Microsoft.UI.Xaml.DependencyObject.GetValue"));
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
    let extra = with_extra_type(REAL, "Microsoft.UI.Xaml.Controls.FakeCanvas");
    fs::write(root.join("api/sources/types.json"), &extra).unwrap();
    generate(&p).unwrap();
    let canvas = lock(&p).types["Microsoft.UI.Xaml.Controls.FakeCanvas"];
    fs::write(root.join("api/sources/types.json"), REAL).unwrap();
    generate(&p).unwrap();
    let l = lock(&p);
    assert_eq!(l.types["Microsoft.UI.Xaml.Controls.FakeCanvas"], canvas);
    assert!(l.tombstones.contains("Microsoft.UI.Xaml.Controls.FakeCanvas"));
    fs::write(root.join("api/sources/types.json"), with_extra_type(REAL, "Microsoft.UI.Xaml.Controls.FakeRelativePanel")).unwrap();
    generate(&p).unwrap();
    // The tombstoned ID still counts toward max, so it is never handed out again.
    let l2 = lock(&p);
    assert_eq!(l2.types["Microsoft.UI.Xaml.Controls.FakeRelativePanel"], l.types.values().max().unwrap() + 1);
    assert_eq!(l2.types["Microsoft.UI.Xaml.Controls.FakeCanvas"], canvas);
}
