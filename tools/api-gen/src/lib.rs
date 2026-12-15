//! api-gen: one API model -> ids.lock, uno-api.json, Rust const tables, C header.
//!
//! IDs are permanent: `ids.lock` maps a qualified name to an ID, new names get
//! max + 1 in their namespace (types, members), removed names become tombstones and
//! keep their ID forever. The fingerprint is FNV-1a 64 over the canonical (compact,
//! fixed key order, sorted) serialisation of the whole model, IDs included.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "uno-api/1";
pub const ABI_VERSION: u32 = 1;
pub const SOURCE_FILE: &str = "types.json";
pub const MODEL_FILE: &str = "uno-api.json";
pub const LOCK_FILE: &str = "ids.lock";

/// Value kinds reported by the generic ABI (`uno_property_value_kind`).
/// Anything that is not a primitive is a named type (struct, enum or class).
pub const VALUE_KINDS: &[(&str, i32)] = &[
    ("f64", 1),
    ("f32", 2),
    ("i32", 3),
    ("i64", 4),
    ("bool", 5),
    ("string", 6),
    ("object", 7),
];
pub const VALUE_KIND_NAMED: i32 = 8;

pub fn value_kind(value_type: &str) -> i32 {
    VALUE_KINDS
        .iter()
        .find(|(n, _)| *n == value_type)
        .map_or(VALUE_KIND_NAMED, |(_, k)| *k)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sources {
    pub types: Vec<TypeDef>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub format: String,
    pub abi_version: u32,
    pub fingerprint: String,
    pub types: Vec<TypeDef>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Class,
    Struct,
    Enum,
    Interface,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Flag {
    Attached,
    ReadOnly,
    Inherits,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TypeDef {
    /// Assigned from ids.lock; must be absent (0) in sources.
    #[serde(default)]
    pub id: u32,
    /// Qualified name, e.g. `Microsoft.UI.Xaml.UIElement`.
    pub name: String,
    pub kind: Kind,
    #[serde(default)]
    pub base: Option<String>,
    #[serde(default)]
    pub properties: Vec<PropertyDef>,
    #[serde(default)]
    pub events: Vec<EventDef>,
    #[serde(default)]
    pub methods: Vec<MethodDef>,
    #[serde(default)]
    pub overridables: Vec<MethodDef>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PropertyDef {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub value_type: String,
    /// Default as written in WinUI (`1.0`, `NaN`, `Visible`, `null`).
    pub default: String,
    #[serde(default)]
    pub flags: Vec<Flag>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EventDef {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub handler: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MethodDef {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub params: Vec<ParamDef>,
    pub returns: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ParamDef {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct IdLock {
    pub types: BTreeMap<String, u32>,
    pub members: BTreeMap<String, u32>,
    /// Names no longer in the model. Their IDs stay in the maps and are never reused.
    pub tombstones: BTreeSet<String>,
}

pub struct Paths {
    pub sources: PathBuf,
    pub out_model: PathBuf,
    pub out_rust: PathBuf,
    pub out_c: PathBuf,
}

impl Paths {
    /// Checked-in locations, relative to a repo root.
    pub fn under(root: &Path) -> Self {
        Paths {
            sources: root.join("api/sources"),
            out_model: root.join("api/model"),
            out_rust: root.join("spikes/s08-api-model/src/api_tables.rs"),
            out_c: root.join("bindings/c/uno.h"),
        }
    }
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, String> {
    match fs::read_to_string(path) {
        Ok(s) => serde_json::from_str(&s)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn short(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn check_ident(what: &str, s: &str, allow_dot: bool) -> Result<(), String> {
    let ok = !s.is_empty()
        && !s.starts_with('.')
        && !s.ends_with('.')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || (allow_dot && c == '.'));
    if ok { Ok(()) } else { Err(format!("invalid {what} name: {s:?}")) }
}

/// Every member of a type as (kind prefix, qualified name, &mut id).
fn members_mut(t: &mut TypeDef) -> Vec<(&'static str, String, &mut u32)> {
    let tn = t.name.clone();
    let q = |n: &str| format!("{tn}.{n}");
    let mut v: Vec<(&'static str, String, &mut u32)> = Vec::new();
    for p in &mut t.properties {
        v.push(("PROP", q(&p.name), &mut p.id));
    }
    for e in &mut t.events {
        v.push(("EVENT", q(&e.name), &mut e.id));
    }
    for m in &mut t.methods {
        v.push(("METHOD", q(&m.name), &mut m.id));
    }
    for m in &mut t.overridables {
        v.push(("OVERRIDE", q(&m.name), &mut m.id));
    }
    v
}

fn validate(src: &mut Sources) -> Result<(), String> {
    let mut type_names = BTreeSet::new();
    let mut c_names = BTreeSet::new();
    let mut member_names = BTreeSet::new();
    for t in &mut src.types {
        check_ident("type", &t.name, true)?;
        if !type_names.insert(t.name.clone()) {
            return Err(format!("duplicate type: {}", t.name));
        }
        if !c_names.insert(short(&t.name).to_ascii_uppercase()) {
            return Err(format!("type short name collides in C/Rust constants: {}", t.name));
        }
        if t.id != 0 {
            return Err(format!("{}: id is assigned from ids.lock, remove it from sources", t.name));
        }
        for (_, q, id) in members_mut(t) {
            check_ident("member", short(&q), false)?;
            if *id != 0 {
                return Err(format!("{q}: id is assigned from ids.lock, remove it from sources"));
            }
            if !member_names.insert(q.clone()) {
                return Err(format!("duplicate member: {q}"));
            }
        }
    }
    for t in &src.types {
        if let Some(b) = &t.base {
            if !type_names.contains(b) {
                return Err(format!("{}: base {b} is not in the model", t.name));
            }
        }
    }
    Ok(())
}

/// Refuse any lock entry that differs from the previously generated model, and
/// any duplicate or zero ID in the lock.
fn check_lock(lock: &IdLock, prev: Option<&Model>) -> Result<(), String> {
    for (ns, map) in [("types", &lock.types), ("members", &lock.members)] {
        let mut seen: BTreeMap<u32, &str> = BTreeMap::new();
        for (name, id) in map {
            if *id == 0 {
                return Err(format!("ID CHANGE REFUSED: {name} (id 0 is reserved, {ns})"));
            }
            if let Some(other) = seen.insert(*id, name) {
                return Err(format!("ID CHANGE REFUSED: {name} (id {id} already used by {other})"));
            }
        }
    }
    if let Some(prev) = prev {
        let mut prev = prev.clone();
        for t in &mut prev.types {
            let mut entries = vec![("types", t.name.clone(), t.id)];
            entries.extend(members_mut(t).into_iter().map(|(_, q, id)| ("members", q, *id)));
            for (ns, name, old) in entries {
                let map = if ns == "types" { &lock.types } else { &lock.members };
                match map.get(&name) {
                    Some(new) if *new == old => {}
                    Some(new) => {
                        return Err(format!("ID CHANGE REFUSED: {name} (model has {old}, ids.lock has {new})"));
                    }
                    None => {
                        return Err(format!("ID CHANGE REFUSED: {name} (id {old} removed from ids.lock)"));
                    }
                }
            }
        }
    }
    Ok(())
}

fn assign(map: &mut BTreeMap<String, u32>, name: &str) -> u32 {
    if let Some(id) = map.get(name) {
        return *id;
    }
    let id = map.values().max().copied().unwrap_or(0) + 1;
    map.insert(name.to_string(), id);
    id
}

pub fn fingerprint(model: &Model) -> String {
    let mut m = model.clone();
    m.fingerprint = String::new();
    let canonical = serde_json::to_string(&m).expect("model serialises");
    format!("{:016x}", fnv1a64(canonical.as_bytes()))
}

/// Build every output in memory. Reads sources, ids.lock and the previous model.
pub fn build(paths: &Paths) -> Result<Vec<(PathBuf, String)>, String> {
    let src_path = paths.sources.join(SOURCE_FILE);
    let mut src: Sources =
        read_json(&src_path)?.ok_or_else(|| format!("{}: not found", src_path.display()))?;
    validate(&mut src)?;

    let lock_path = paths.out_model.join(LOCK_FILE);
    let model_path = paths.out_model.join(MODEL_FILE);
    let mut lock: IdLock = read_json(&lock_path)?.unwrap_or_default();
    let prev: Option<Model> = read_json(&model_path)?;
    check_lock(&lock, prev.as_ref())?;

    // Canonical order: types by name, members by name within each list.
    src.types.sort_by(|a, b| a.name.cmp(&b.name));
    let mut live = BTreeSet::new();
    for t in &mut src.types {
        t.properties.sort_by(|a, b| a.name.cmp(&b.name));
        t.events.sort_by(|a, b| a.name.cmp(&b.name));
        t.methods.sort_by(|a, b| a.name.cmp(&b.name));
        t.overridables.sort_by(|a, b| a.name.cmp(&b.name));
        for p in &mut t.properties {
            p.flags.sort();
            p.flags.dedup();
        }
        t.id = assign(&mut lock.types, &t.name);
        live.insert(t.name.clone());
        for (_, q, id) in members_mut(t) {
            *id = assign(&mut lock.members, &q);
            live.insert(q);
        }
    }
    let all: Vec<String> = lock.types.keys().chain(lock.members.keys()).cloned().collect();
    for name in all {
        if live.contains(&name) {
            lock.tombstones.remove(&name);
        } else {
            lock.tombstones.insert(name);
        }
    }

    let mut model = Model {
        format: FORMAT.to_string(),
        abi_version: ABI_VERSION,
        fingerprint: String::new(),
        types: src.types,
    };
    model.fingerprint = fingerprint(&model);

    Ok(vec![
        (lock_path, pretty(&lock)),
        (model_path, pretty(&model)),
        (paths.out_rust.clone(), emit_rust(&model)),
        (paths.out_c.clone(), emit_c(&model)),
    ])
}

fn pretty<T: Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).expect("serialises") + "\n"
}

fn by_id(model: &Model) -> Vec<&TypeDef> {
    let mut v: Vec<&TypeDef> = model.types.iter().collect();
    v.sort_by_key(|t| t.id);
    v
}

fn type_ids(model: &Model) -> BTreeMap<&str, u32> {
    model.types.iter().map(|t| (t.name.as_str(), t.id)).collect()
}

fn const_name(t: &TypeDef) -> String {
    short(&t.name).to_ascii_uppercase()
}

pub fn emit_rust(model: &Model) -> String {
    let mut s = String::new();
    let ids = type_ids(model);
    s.push_str("// @generated by tools/api-gen from api/model/uno-api.json. Do not edit.\n\n");
    s.push_str(
        "#[derive(Debug)]\npub struct MemberInfo {\n    pub id: u32,\n    pub name: &'static str,\n}\n\n\
         #[derive(Debug)]\npub struct PropInfo {\n    pub id: u32,\n    pub name: &'static str,\n    pub value_kind: i32,\n}\n\n\
         #[derive(Debug)]\npub struct TypeInfo {\n    pub id: u32,\n    pub name: &'static str,\n    /// 0 = no base.\n    pub base: u32,\n    \
         pub properties: &'static [PropInfo],\n    pub events: &'static [MemberInfo],\n    pub methods: &'static [MemberInfo],\n    \
         pub overridables: &'static [MemberInfo],\n}\n\n",
    );
    let _ = writeln!(s, "pub const API_FINGERPRINT: u64 = 0x{};", model.fingerprint);
    let _ = writeln!(s, "pub const ABI_VERSION: u32 = {};\n", model.abi_version);
    for (n, k) in VALUE_KINDS {
        let _ = writeln!(s, "pub const VALUE_KIND_{}: i32 = {k};", n.to_ascii_uppercase());
    }
    let _ = writeln!(s, "pub const VALUE_KIND_NAMED: i32 = {VALUE_KIND_NAMED};\n");
    for t in by_id(model) {
        let tn = const_name(t);
        let _ = writeln!(s, "pub const TYPE_{tn}: u32 = {};", t.id);
        let mut t = t.clone();
        for (prefix, q, id) in members_mut(&mut t) {
            let _ = writeln!(s, "pub const {prefix}_{tn}_{}: u32 = {id};", short(&q).to_ascii_uppercase());
        }
    }
    s.push_str("\npub static TYPES: &[TypeInfo] = &[\n");
    let list = |v: &mut String, field: &str, ms: &[(&str, u32)]| {
        let _ = write!(v, "        {field}: &[");
        for (n, id) in ms {
            let _ = write!(v, "MemberInfo {{ id: {id}, name: {n:?} }}, ");
        }
        v.push_str("],\n");
    };
    for t in by_id(model) {
        let base = t.base.as_deref().map_or(0, |b| ids[b]);
        let _ = writeln!(s, "    TypeInfo {{\n        id: {},\n        name: {:?},\n        base: {base},", t.id, t.name);
        s.push_str("        properties: &[");
        for p in &t.properties {
            let _ = write!(s, "PropInfo {{ id: {}, name: {:?}, value_kind: {} }}, ", p.id, p.name, value_kind(&p.value_type));
        }
        s.push_str("],\n");
        let ev: Vec<_> = t.events.iter().map(|e| (e.name.as_str(), e.id)).collect();
        let me: Vec<_> = t.methods.iter().map(|m| (m.name.as_str(), m.id)).collect();
        let ov: Vec<_> = t.overridables.iter().map(|m| (m.name.as_str(), m.id)).collect();
        list(&mut s, "events", &ev);
        list(&mut s, "methods", &me);
        list(&mut s, "overridables", &ov);
        s.push_str("    },\n");
    }
    s.push_str("];\n");
    s
}

pub fn emit_c(model: &Model) -> String {
    let mut s = String::new();
    s.push_str("/* @generated by tools/api-gen from api/model/uno-api.json. Do not edit. */\n");
    s.push_str("#ifndef UNO_H\n#define UNO_H\n\n");
    let _ = writeln!(s, "#define UNO_API_FINGERPRINT 0x{}ULL", model.fingerprint);
    let _ = writeln!(s, "#define UNO_ABI_VERSION {}u\n", model.abi_version);
    for (n, k) in VALUE_KINDS {
        let _ = writeln!(s, "#define UNO_VALUE_KIND_{} {k}", n.to_ascii_uppercase());
    }
    let _ = writeln!(s, "#define UNO_VALUE_KIND_NAMED {VALUE_KIND_NAMED}\n");
    for t in by_id(model) {
        let tn = const_name(t);
        let _ = writeln!(s, "/* {} */", t.name);
        let _ = writeln!(s, "#define UNO_TYPE_{tn} {}u", t.id);
        let mut t = t.clone();
        for (prefix, q, id) in members_mut(&mut t) {
            let _ = writeln!(s, "#define UNO_{prefix}_{tn}_{} {id}u", short(&q).to_ascii_uppercase());
        }
        s.push('\n');
    }
    s.push_str("#endif /* UNO_H */\n");
    s
}

/// Write `contents` to `path.tmp`, then rename over `path`. `fault` simulates a crash
/// between the two steps for the named path (tests only); the old file stays intact.
pub fn write_all(files: &[(PathBuf, String)], fault: Option<&Path>) -> Result<(), String> {
    for (path, contents) in files {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let mut tmp = path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, contents).map_err(|e| format!("{}: {e}", tmp.display()))?;
        let res = if fault == Some(path.as_path()) {
            Err("simulated failure before rename".to_string())
        } else {
            fs::rename(&tmp, path).map_err(|e| e.to_string())
        };
        if let Err(e) = res {
            let _ = fs::remove_file(&tmp);
            return Err(format!("{}: {e}", path.display()));
        }
    }
    Ok(())
}

pub fn generate(paths: &Paths) -> Result<(), String> {
    write_all(&build(paths)?, None)
}

/// Regenerate in memory; return one `DRIFT:` line per output that differs on disk.
pub fn check(paths: &Paths) -> Result<Vec<String>, String> {
    let mut drift = Vec::new();
    for (path, contents) in build(paths)? {
        if fs::read_to_string(&path).ok().as_deref() != Some(contents.as_str()) {
            drift.push(format!("DRIFT: {}", path.display()));
        }
    }
    Ok(drift)
}
