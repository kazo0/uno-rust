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

pub const FORMAT: &str = "uno-api/2";
/// Model and lock formats this generator can read. Old locks stay readable (Pitfall 9).
pub const ACCEPTED_FORMATS: &[&str] = &["uno-api/1", "uno-api/2"];
pub const ABI_VERSION: u32 = 1;
pub const XAMLOM_SOURCE_FILE: &str = "xamlom.json";
pub const LEGACY_SOURCE_FILE: &str = "types.json";
pub const OVERRIDES_FILE: &str = "overrides.json";
pub const DEFAULTS_FILE: &str = "defaults.json";
pub const MODEL_FILE: &str = "uno-api.json";
pub const LOCK_FILE: &str = "ids.lock";

/// Value kinds reported by the generic ABI (`uno_property_value_kind`).
/// Anything that is not a primitive is a named type (struct, enum or class).
/// Append-only: never renumber an existing kind.
pub const VALUE_KINDS: &[(&str, i32)] = &[
    ("f64", 1),
    ("f32", 2),
    ("i32", 3),
    ("i64", 4),
    ("bool", 5),
    ("string", 6),
    ("object", 7),
    ("enum", 9),
    ("struct", 10),
    ("foreign", 11),
];
pub const VALUE_KIND_NAMED: i32 = 8;
pub const VALUE_KIND_ENUM: i32 = 9;
pub const VALUE_KIND_STRUCT: i32 = 10;
pub const VALUE_KIND_FOREIGN: i32 = 11;

pub const PROP_FLAG_BITS: &[(&str, u32)] = &[
    ("ATTACHED", 1),
    ("READ_ONLY", 2),
    ("INHERITS", 4),
    ("DP_HANDLE_PUBLIC", 8),
    ("AFFECTS_MEASURE", 16),
    ("AFFECTS_ARRANGE", 32),
    ("COLLECTION", PROP_FLAG_COLLECTION),
    ("UNSUPPORTED", 128),
];
/// Computed at emit time, not read from sources: the value type is a XAML collection
/// (`*Collection`, `ResourceDictionary`, `IVector` or `IObservableVector`), so objects inside it
/// are implicit adds.
/// Taken from the value type's name because many collection types sit outside the model.
pub const PROP_FLAG_COLLECTION: u32 = 64;

fn collection_flag(value_type: &str) -> u32 {
    let short = value_type.rsplit('.').next().unwrap_or(value_type);
    if short.ends_with("Collection")
        || short == "ResourceDictionary"
        || value_type == "Windows.Foundation.Collections.IVector"
        || value_type == "Windows.Foundation.Collections.IObservableVector"
    {
        PROP_FLAG_COLLECTION
    } else {
        0
    }
}
pub const TYPE_FLAG_BITS: &[(&str, u32)] = &[
    ("ABSTRACT", 1),
    ("SEALED", 2),
    ("STATIC", 4),
    ("ACTIVATABLE", 8),
];

/// Value kind of `value_type`: primitive kinds come from `VALUE_KINDS`, a named
/// type resolves through the model (enum = 9, struct = 10, class/interface = 7),
/// and a name the model cannot resolve keeps `VALUE_KIND_NAMED` (8).
pub fn value_kind(value_type: &str, types: &BTreeMap<&str, &TypeDef>) -> i32 {
    if let Some((_, k)) = VALUE_KINDS.iter().find(|(n, _)| *n == value_type) {
        return *k;
    }
    match types.get(value_type).map(|t| t.kind) {
        Some(Kind::Enum) => VALUE_KIND_ENUM,
        Some(Kind::Struct) => VALUE_KIND_STRUCT,
        Some(Kind::Class) | Some(Kind::Interface) => 7,
        None => VALUE_KIND_NAMED,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sources {
    pub types: Vec<TypeDef>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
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
    DpHandlePublic,
    AffectsMeasure,
    AffectsArrange,
    /// The member is in the D-08 unsupported list: the ABI returns `UNO_ERR_NOT_SUPPORTED`.
    Unsupported,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum TypeFlag {
    Abstract,
    Sealed,
    Static,
    Activatable,
}

fn prop_flag_bit(f: Flag) -> u32 {
    match f {
        Flag::Attached => 1,
        Flag::ReadOnly => 2,
        Flag::Inherits => 4,
        Flag::DpHandlePublic => 8,
        Flag::AffectsMeasure => 16,
        Flag::AffectsArrange => 32,
        Flag::Unsupported => 128,
    }
}

fn type_flag_bit(f: TypeFlag) -> u32 {
    match f {
        TypeFlag::Abstract => 1,
        TypeFlag::Sealed => 2,
        TypeFlag::Static => 4,
        TypeFlag::Activatable => 8,
    }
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
    pub flags: Vec<TypeFlag>,
    #[serde(default)]
    pub properties: Vec<PropertyDef>,
    #[serde(default)]
    pub events: Vec<EventDef>,
    #[serde(default)]
    pub methods: Vec<MethodDef>,
    #[serde(default)]
    pub overridables: Vec<MethodDef>,
    #[serde(default)]
    pub enum_values: Vec<EnumValueDef>,
    #[serde(default)]
    pub fields: Vec<FieldDef>,
    #[serde(default)]
    pub template_parts: Vec<TemplatePartDef>,
    /// XAML content property (`[ContentProperty]`), declared on this type or a base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_property: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PropertyDef {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub value_type: String,
    /// Default as written in WinUI (`1.0`, `NaN`, `Visible`, `null`). Legacy inline
    /// form; only `types.json` uses it, defaults.json is the Phase 2 source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default)]
    pub flags: Vec<Flag>,
    /// Attached properties only: the type the property attaches to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_type: Option<String>,
    /// True when defaults.json lists this property under `computed`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub default_computed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EventDef {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub handler: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args_type: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub routed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MethodDef {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overload_name: Option<String>,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub default_overload: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_static: bool,
    #[serde(default)]
    pub params: Vec<ParamDef>,
    pub returns: String,
    /// Member flags; only `unsupported` (D-08) applies to methods.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<Flag>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ParamDef {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EnumValueDef {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub value: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FieldDef {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TemplatePartDef {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
}

fn default_true() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn default_lock_format() -> String {
    "uno-api/1".to_string()
}

/// Hand-written patches applied on top of the extractor output (D-02).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Overrides {
    pub patches: Vec<Patch>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    #[serde(rename = "type")]
    pub type_name: String,
    pub op: PatchOp,
    #[serde(default)]
    pub member: Option<String>,
    #[serde(default)]
    pub value: Option<serde_json::Value>,
    pub reason: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PatchOp {
    AddType,
    RemoveType,
    SetMember,
    RemoveMember,
    /// Sets `TypeDef::content_property` to `member`.
    SetContentProperty,
}

/// Property defaults extracted from WinUI's `GetDefaultValue` switch (D-04).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Defaults {
    #[serde(default)]
    pub defaults: BTreeMap<String, DefaultEntry>,
    #[serde(default)]
    pub computed: Vec<ComputedEntry>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DefaultEntry {
    pub value: String,
    pub source: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ComputedEntry {
    pub property: String,
    pub source: String,
    pub owner: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct IdLock {
    #[serde(default = "default_lock_format")]
    pub format: String,
    pub types: BTreeMap<String, u32>,
    pub members: BTreeMap<String, u32>,
    /// Names no longer in the model. Their IDs stay in the maps and are never reused.
    pub tombstones: BTreeSet<String>,
}

impl Default for IdLock {
    fn default() -> Self {
        IdLock {
            format: default_lock_format(),
            types: BTreeMap::new(),
            members: BTreeMap::new(),
            tombstones: BTreeSet::new(),
        }
    }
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
            out_rust: root.join("crates/uno-meta/src/generated.rs"),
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

/// The member key of a method: overloads with `default_overload: false` are keyed
/// by `overload_name`; the default overload keeps the plain method name.
fn method_key(m: &MethodDef) -> &str {
    if !m.default_overload {
        m.overload_name.as_deref().unwrap_or(&m.name)
    } else {
        &m.name
    }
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
        let key = method_key(m).to_string();
        v.push(("METHOD", q(&key), &mut m.id));
    }
    for m in &mut t.overridables {
        let key = method_key(m).to_string();
        v.push(("OVERRIDE", q(&key), &mut m.id));
    }
    for ev in &mut t.enum_values {
        v.push(("ENUM", q(&ev.name), &mut ev.id));
    }
    v
}

/// A same-named instance DP and attached property on one type are one DP in WinUI
/// (Pitfall 5): merge them into one member flagged `attached`, keeping the target
/// type and the union of the flags. Any other duplicate name still fails.
fn merge_attached_properties(t: &mut TypeDef) -> Result<(), String> {
    let mut out: Vec<PropertyDef> = Vec::with_capacity(t.properties.len());
    let mut index: BTreeMap<String, usize> = BTreeMap::new();
    for p in t.properties.drain(..) {
        if let Some(&i) = index.get(&p.name) {
            let existing = &mut out[i];
            let existing_attached = existing.flags.contains(&Flag::Attached);
            let new_attached = p.flags.contains(&Flag::Attached);
            if existing_attached == new_attached {
                return Err(format!("duplicate member: {}.{}", t.name, p.name));
            }
            let (attached, instance) = if existing_attached {
                (existing.clone(), p)
            } else {
                (p, existing.clone())
            };
            if attached.value_type != instance.value_type {
                return Err(format!(
                    "duplicate member: {}.{} (instance and attached value types differ)",
                    t.name, attached.name
                ));
            }
            let mut merged = instance;
            for f in attached.flags {
                if !merged.flags.contains(&f) {
                    merged.flags.push(f);
                }
            }
            if !merged.flags.contains(&Flag::Attached) {
                merged.flags.push(Flag::Attached);
            }
            if merged.target_type.is_none() {
                merged.target_type = attached.target_type;
            }
            if merged.default.is_none() {
                merged.default = attached.default;
            }
            if attached.default_computed {
                merged.default_computed = true;
            }
            merged.id = 0;
            *existing = merged;
        } else {
            index.insert(p.name.clone(), out.len());
            out.push(p);
        }
    }
    t.properties = out;
    Ok(())
}

fn validate(src: &mut Sources) -> Result<(), String> {
    for t in &mut src.types {
        merge_attached_properties(t)?;
    }
    let mut type_names = BTreeSet::new();
    let mut member_names = BTreeSet::new();
    for t in &mut src.types {
        check_ident("type", &t.name, true)?;
        if !type_names.insert(t.name.clone()) {
            return Err(format!("duplicate type: {}", t.name));
        }
        if t.id != 0 {
            return Err(format!("{}: id is assigned from ids.lock, remove it from sources", t.name));
        }
        for f in &t.fields {
            check_ident("field", &f.name, false)?;
            check_ident("field type", &f.ty, true)?;
        }
        for f in &t.template_parts {
            check_ident("template part", &f.name, false)?;
        }
        for m in t.methods.iter().chain(t.overridables.iter()) {
            if let Some(ov) = &m.overload_name {
                check_ident("overload", ov, false)?;
            }
            if !m.default_overload && m.overload_name.is_none() {
                return Err(format!(
                    "{}.{}: default_overload is false but overload_name is missing",
                    t.name, m.name
                ));
            }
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
        if let Some(b) = &t.base
            && !type_names.contains(b)
        {
            return Err(format!("{}: base {b} is not in the model", t.name));
        }
    }
    let by_name: BTreeMap<&str, &TypeDef> = src.types.iter().map(|t| (t.name.as_str(), t)).collect();
    for t in &src.types {
        let Some(cp) = &t.content_property else { continue };
        let mut cur = Some(t);
        let mut found = false;
        while let Some(c) = cur {
            if c.properties.iter().any(|p| &p.name == cp) {
                found = true;
                break;
            }
            cur = c.base.as_deref().and_then(|b| by_name.get(b).copied());
        }
        if !found {
            return Err(format!("{}: content property {cp} is not declared on it or a base", t.name));
        }
    }
    Ok(())
}

/// Load the one source file in `dir` (`xamlom.json` or the legacy `types.json`,
/// never both), then overlay `overrides.json` and `defaults.json` when present.
pub fn load_sources(dir: &Path) -> Result<Sources, String> {
    let xamlom = dir.join(XAMLOM_SOURCE_FILE);
    let legacy = dir.join(LEGACY_SOURCE_FILE);
    let mut src: Sources = match (xamlom.exists(), legacy.exists()) {
        (true, true) => {
            return Err(format!(
                "{} and {} are both present; keep one source file",
                xamlom.display(),
                legacy.display()
            ));
        }
        (true, false) => read_json(&xamlom)?.ok_or_else(|| format!("{}: not found", xamlom.display()))?,
        (false, true) => read_json(&legacy)?.ok_or_else(|| format!("{}: not found", legacy.display()))?,
        (false, false) => {
            return Err(format!(
                "{}: not found (expected {} or {})",
                dir.display(),
                XAMLOM_SOURCE_FILE,
                LEGACY_SOURCE_FILE
            ));
        }
    };
    if let Some(ov) = read_json::<Overrides>(&dir.join(OVERRIDES_FILE))? {
        apply_overrides(&mut src, ov)?;
    }
    if let Some(defs) = read_json::<Defaults>(&dir.join(DEFAULTS_FILE))? {
        apply_defaults(&mut src, defs)?;
    }
    Ok(src)
}

fn apply_overrides(src: &mut Sources, ov: Overrides) -> Result<(), String> {
    for (i, p) in ov.patches.iter().enumerate() {
        if p.reason.trim().is_empty() {
            return Err(format!(
                "overrides.json: patch {i} on {} has an empty reason",
                p.type_name
            ));
        }
        match p.op {
            PatchOp::AddType => {
                let v = p
                    .value
                    .as_ref()
                    .ok_or_else(|| format!("overrides.json: add_type {} needs a value", p.type_name))?;
                let t: TypeDef = serde_json::from_value(v.clone())
                    .map_err(|e| format!("overrides.json: add_type {}: {e}", p.type_name))?;
                if t.name != p.type_name {
                    return Err(format!(
                        "overrides.json: add_type {}: value name {:?} differs",
                        p.type_name, t.name
                    ));
                }
                src.types.push(t);
            }
            PatchOp::RemoveType => {
                let pos = src
                    .types
                    .iter()
                    .position(|t| t.name == p.type_name)
                    .ok_or_else(|| format!("overrides.json: remove_type: unknown type {}", p.type_name))?;
                src.types.remove(pos);
            }
            PatchOp::SetMember => {
                let member = p
                    .member
                    .as_deref()
                    .ok_or_else(|| format!("overrides.json: set_member on {} needs a member", p.type_name))?;
                let v = p.value.as_ref().ok_or_else(|| {
                    format!("overrides.json: set_member {}.{member} needs a value", p.type_name)
                })?;
                let t = src
                    .types
                    .iter_mut()
                    .find(|t| t.name == p.type_name)
                    .ok_or_else(|| format!("overrides.json: set_member: unknown type {}", p.type_name))?;
                if let Some(idx) = t.properties.iter().position(|m| m.name == member) {
                    t.properties[idx] = serde_json::from_value(v.clone()).map_err(|e| {
                        format!("overrides.json: set_member {}.{member}: {e}", p.type_name)
                    })?;
                } else if let Some(idx) = t.events.iter().position(|m| m.name == member) {
                    t.events[idx] = serde_json::from_value(v.clone()).map_err(|e| {
                        format!("overrides.json: set_member {}.{member}: {e}", p.type_name)
                    })?;
                } else if let Some(idx) = t
                    .methods
                    .iter()
                    .position(|m| method_key(m) == member || m.name == member)
                {
                    t.methods[idx] = serde_json::from_value(v.clone()).map_err(|e| {
                        format!("overrides.json: set_member {}.{member}: {e}", p.type_name)
                    })?;
                } else if let Some(idx) = t
                    .overridables
                    .iter()
                    .position(|m| method_key(m) == member || m.name == member)
                {
                    t.overridables[idx] = serde_json::from_value(v.clone()).map_err(|e| {
                        format!("overrides.json: set_member {}.{member}: {e}", p.type_name)
                    })?;
                } else if let Some(idx) = t.enum_values.iter().position(|m| m.name == member) {
                    t.enum_values[idx] = serde_json::from_value(v.clone()).map_err(|e| {
                        format!("overrides.json: set_member {}.{member}: {e}", p.type_name)
                    })?;
                } else {
                    // A member the extractor omitted (e.g. a protected property): append it when
                    // the value is a full PropertyDef named `member`.
                    let prop: PropertyDef = serde_json::from_value(v.clone()).map_err(|_| {
                        format!(
                            "overrides.json: set_member: unknown member {}.{member}",
                            p.type_name
                        )
                    })?;
                    if prop.name != member {
                        return Err(format!(
                            "overrides.json: set_member {}.{member}: value name {:?} differs",
                            p.type_name, prop.name
                        ));
                    }
                    t.properties.push(prop);
                }
            }
            PatchOp::SetContentProperty => {
                let member = p.member.as_deref().ok_or_else(|| {
                    format!("overrides.json: set_content_property on {} needs a member", p.type_name)
                })?;
                let t = src
                    .types
                    .iter_mut()
                    .find(|t| t.name == p.type_name)
                    .ok_or_else(|| format!("overrides.json: set_content_property: unknown type {}", p.type_name))?;
                t.content_property = Some(member.to_string());
            }
            PatchOp::RemoveMember => {
                let member = p
                    .member
                    .as_deref()
                    .ok_or_else(|| format!("overrides.json: remove_member on {} needs a member", p.type_name))?;
                let t = src
                    .types
                    .iter_mut()
                    .find(|t| t.name == p.type_name)
                    .ok_or_else(|| format!("overrides.json: remove_member: unknown type {}", p.type_name))?;
                if let Some(idx) = t.properties.iter().position(|m| m.name == member) {
                    t.properties.remove(idx);
                } else if let Some(idx) = t.events.iter().position(|m| m.name == member) {
                    t.events.remove(idx);
                } else if let Some(idx) = t
                    .methods
                    .iter()
                    .position(|m| method_key(m) == member || m.name == member)
                {
                    t.methods.remove(idx);
                } else if let Some(idx) = t
                    .overridables
                    .iter()
                    .position(|m| method_key(m) == member || m.name == member)
                {
                    t.overridables.remove(idx);
                } else if let Some(idx) = t.enum_values.iter().position(|m| m.name == member) {
                    t.enum_values.remove(idx);
                } else {
                    return Err(format!(
                        "overrides.json: remove_member: unknown member {}.{member}",
                        p.type_name
                    ));
                }
            }
        }
    }
    Ok(())
}

fn find_property<'a>(src: &'a mut Sources, key: &str) -> Result<&'a mut PropertyDef, String> {
    let (tname, pname) = key
        .rsplit_once('.')
        .ok_or_else(|| format!("defaults.json: {key:?} is not Type.Property"))?;
    let t = src
        .types
        .iter_mut()
        .find(|t| t.name == tname)
        .ok_or_else(|| format!("defaults.json: unknown type in {key}"))?;
    t.properties
        .iter_mut()
        .find(|p| p.name == pname)
        .ok_or_else(|| format!("defaults.json: unknown property {key}"))
}

fn apply_defaults(src: &mut Sources, defs: Defaults) -> Result<(), String> {
    for (key, entry) in &defs.defaults {
        let p = find_property(src, key)?;
        p.default = Some(entry.value.clone());
        p.default_computed = false;
    }
    for entry in &defs.computed {
        let p = find_property(src, &entry.property)?;
        p.default = None;
        p.default_computed = true;
    }
    Ok(())
}

/// Refuse any lock entry that differs from the previously generated model, and
/// any duplicate or zero ID in the lock.
fn check_lock(lock: &IdLock, prev: Option<&Model>) -> Result<(), String> {
    if !ACCEPTED_FORMATS.contains(&lock.format.as_str()) {
        return Err(format!("unsupported ids.lock format: {:?}", lock.format));
    }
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
    let mut src = load_sources(&paths.sources)?;
    validate(&mut src)?;

    let lock_path = paths.out_model.join(LOCK_FILE);
    let model_path = paths.out_model.join(MODEL_FILE);
    let mut lock: IdLock = read_json(&lock_path)?.unwrap_or_default();
    let prev: Option<Model> = read_json(&model_path)?;
    if let Some(p) = &prev
        && !ACCEPTED_FORMATS.contains(&p.format.as_str())
    {
        return Err(format!("{}: unsupported model format {:?}", model_path.display(), p.format));
    }
    check_lock(&lock, prev.as_ref())?;

    // Canonical order: types by name, members by name within each list.
    src.types.sort_by(|a, b| a.name.cmp(&b.name));
    let mut live = BTreeSet::new();
    for t in &mut src.types {
        t.properties.sort_by(|a, b| a.name.cmp(&b.name));
        t.events.sort_by(|a, b| a.name.cmp(&b.name));
        t.methods.sort_by(|a, b| method_key(a).cmp(method_key(b)));
        t.overridables.sort_by(|a, b| method_key(a).cmp(method_key(b)));
        t.enum_values.sort_by(|a, b| a.name.cmp(&b.name));
        t.flags.sort();
        t.flags.dedup();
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
    lock.format = FORMAT.to_string();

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
        (paths.out_rust.clone(), emit_rust(&model)?),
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

/// Short const-name for each type, unique across the model. Two types whose short
/// names collide get the later one (by ID) qualified with namespace segments,
/// walking backwards from the innermost namespace (`TYPE_PRIMITIVES_X`).
fn const_names(model: &Model) -> BTreeMap<String, String> {
    let mut used = BTreeSet::new();
    let mut out = BTreeMap::new();
    for t in by_id(model) {
        let mut candidate = short(&t.name).to_ascii_uppercase();
        if used.contains(&candidate) {
            let segs: Vec<&str> = t.name.split('.').collect();
            let mut ns: Vec<&str> = segs[..segs.len().saturating_sub(1)].to_vec();
            loop {
                match ns.pop() {
                    Some(seg) => {
                        candidate = format!("{}_{}", seg.to_ascii_uppercase(), candidate);
                        if !used.contains(&candidate) {
                            break;
                        }
                    }
                    None => {
                        candidate = format!("{candidate}_{}", t.id);
                        break;
                    }
                }
            }
        }
        used.insert(candidate.clone());
        out.insert(t.name.clone(), candidate);
    }
    out
}

fn fmt_f64(v: f64) -> String {
    if v.is_nan() {
        return "f64::NAN".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "f64::INFINITY".to_string() } else { "f64::NEG_INFINITY".to_string() };
    }
    let s = format!("{v:?}");
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{s}.0")
    }
}

fn parse_f64(raw: &str) -> Result<f64, String> {
    match raw.trim() {
        "NaN" => Ok(f64::NAN),
        "Infinity" => Ok(f64::INFINITY),
        "-Infinity" => Ok(f64::NEG_INFINITY),
        s => s.parse::<f64>().map_err(|_| format!("{raw:?} is not an f64")),
    }
}

enum ResolvedDefault {
    Zero,
    Null,
    Bool(bool),
    I32(i32),
    I64(i64),
    F64(f64),
    Str(String),
    Enum(i64),
    Struct(Vec<f64>),
    Computed,
}

fn parse_default(
    prop: &PropertyDef,
    types: &BTreeMap<&str, &TypeDef>,
    owner: &str,
) -> Result<ResolvedDefault, String> {
    if prop.default_computed {
        return Ok(ResolvedDefault::Computed);
    }
    let Some(raw) = prop.default.as_deref() else {
        return Ok(ResolvedDefault::Zero);
    };
    if raw == "null" {
        return Ok(ResolvedDefault::Null);
    }
    let full = format!("{owner}.{}", prop.name);
    match types.get(prop.value_type.as_str()) {
        Some(t) => match t.kind {
            Kind::Enum => {
                if let Some(v) = t.enum_values.iter().find(|e| e.name == raw) {
                    Ok(ResolvedDefault::Enum(v.value))
                } else if let Ok(n) = raw.parse::<i64>() {
                    // A WinUI sentinel outside the public enum's named values (e.g.
                    // KeyboardNavigationMode 3, TAB_NAVIGATION_NOTSET).
                    Ok(ResolvedDefault::Enum(n))
                } else {
                    Err(format!("{full}: {raw:?} is not a value of enum {}", t.name))
                }
            }
            Kind::Struct => {
                let nums: Vec<f64> = raw
                    .split(',')
                    .map(|p| parse_f64(p.trim()).map_err(|e| format!("{full}: {e}")))
                    .collect::<Result<_, _>>()?;
                if nums.len() != t.fields.len() {
                    return Err(format!(
                        "{full}: struct {} has {} fields, default {raw:?} has {} values",
                        t.name,
                        t.fields.len(),
                        nums.len()
                    ));
                }
                Ok(ResolvedDefault::Struct(nums))
            }
            // Class/interface defaults are not literals; keep the raw text for a
            // later phase (e.g. FontFamily "XamlAutoFontFamily").
            Kind::Class | Kind::Interface => Ok(ResolvedDefault::Str(raw.to_string())),
        },
        None => match prop.value_type.as_str() {
            "f64" | "f32" => parse_f64(raw).map(ResolvedDefault::F64).map_err(|e| format!("{full}: {e}")),
            "i32" => raw.parse::<i32>().map(ResolvedDefault::I32).map_err(|_| format!("{full}: {raw:?} is not an i32")),
            "i64" => raw.parse::<i64>().map(ResolvedDefault::I64).map_err(|_| format!("{full}: {raw:?} is not an i64")),
            "bool" => match raw {
                "true" => Ok(ResolvedDefault::Bool(true)),
                "false" => Ok(ResolvedDefault::Bool(false)),
                _ => Err(format!("{full}: {raw:?} is not a bool")),
            },
            "string" => Ok(ResolvedDefault::Str(raw.to_string())),
            "object" => Err(format!("{full}: default {raw:?} is not valid for object")),
            // A named type the model does not know yet (legacy types.json enum and
            // struct names): keep the raw text instead of guessing.
            _ => Ok(ResolvedDefault::Str(raw.to_string())),
        },
    }
}

fn default_expr(d: &ResolvedDefault) -> String {
    match d {
        ResolvedDefault::Zero => "DefaultValue::Zero".to_string(),
        ResolvedDefault::Null => "DefaultValue::Null".to_string(),
        ResolvedDefault::Bool(b) => format!("DefaultValue::Bool({b})"),
        ResolvedDefault::I32(v) => format!("DefaultValue::I32({v})"),
        ResolvedDefault::I64(v) => format!("DefaultValue::I64({v})"),
        ResolvedDefault::F64(v) => format!("DefaultValue::F64({})", fmt_f64(*v)),
        ResolvedDefault::Str(s) => format!("DefaultValue::Str({s:?})"),
        ResolvedDefault::Enum(v) => format!("DefaultValue::Enum({v})"),
        ResolvedDefault::Struct(vs) => format!(
            "DefaultValue::Struct(&[{}])",
            vs.iter().map(|v| fmt_f64(*v)).collect::<Vec<_>>().join(", ")
        ),
        ResolvedDefault::Computed => "DefaultValue::Computed".to_string(),
    }
}

pub fn emit_rust(model: &Model) -> Result<String, String> {
    let mut s = String::new();
    let ids = type_ids(model);
    let names = const_names(model);
    let types_by_name: BTreeMap<&str, &TypeDef> = model.types.iter().map(|t| (t.name.as_str(), t)).collect();
    s.push_str("// @generated by tools/api-gen from api/model/uno-api.json. Do not edit.\n\n");
    s.push_str(
        "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum TypeKind {\n    Class,\n    Struct,\n    Enum,\n    Interface,\n}\n\n\
         #[derive(Debug, Clone, Copy, PartialEq)]\npub enum DefaultValue {\n    Zero,\n    Null,\n    Bool(bool),\n    I32(i32),\n    I64(i64),\n    F64(f64),\n    Str(&'static str),\n    Enum(i64),\n    Struct(&'static [f64]),\n    Computed,\n}\n\n\
         #[derive(Debug)]\npub struct MemberInfo {\n    pub id: u32,\n    pub name: &'static str,\n}\n\n\
         #[derive(Debug)]\npub struct PropInfo {\n    pub id: u32,\n    pub name: &'static str,\n    pub value_kind: i32,\n    pub value_type: u32,\n    pub flags: u32,\n    pub target_type: u32,\n    pub default: DefaultValue,\n}\n\n\
         #[derive(Debug)]\npub struct EventInfo {\n    pub id: u32,\n    pub name: &'static str,\n    pub handler: &'static str,\n    pub args_type: u32,\n    pub routed: bool,\n}\n\n\
         #[derive(Debug)]\npub struct EnumValueInfo {\n    pub id: u32,\n    pub name: &'static str,\n    pub value: i64,\n}\n\n\
         #[derive(Debug)]\npub struct FieldInfo {\n    pub name: &'static str,\n    pub ty: &'static str,\n}\n\n\
         #[derive(Debug)]\npub struct TypeInfo {\n    pub id: u32,\n    pub name: &'static str,\n    /// 0 = no base.\n    pub base: u32,\n    \
         pub kind: TypeKind,\n    pub flags: u32,\n    pub properties: &'static [PropInfo],\n    pub events: &'static [EventInfo],\n    \
         pub methods: &'static [MemberInfo],\n    pub overridables: &'static [MemberInfo],\n    \
         pub enum_values: &'static [EnumValueInfo],\n    pub fields: &'static [FieldInfo],\n}\n\n",
    );
    let _ = writeln!(s, "pub const API_FINGERPRINT: u64 = 0x{};", model.fingerprint);
    let _ = writeln!(s, "pub const ABI_VERSION: u32 = {};\n", model.abi_version);
    for (n, k) in VALUE_KINDS {
        let _ = writeln!(s, "pub const VALUE_KIND_{}: i32 = {k};", n.to_ascii_uppercase());
    }
    let _ = writeln!(s, "pub const VALUE_KIND_NAMED: i32 = {VALUE_KIND_NAMED};\n");
    for (n, bit) in PROP_FLAG_BITS {
        let _ = writeln!(s, "pub const PROP_FLAG_{n}: u32 = {bit};");
    }
    s.push('\n');
    for (n, bit) in TYPE_FLAG_BITS {
        let _ = writeln!(s, "pub const TYPE_FLAG_{n}: u32 = {bit};");
    }
    s.push('\n');
    for t in by_id(model) {
        let tn = &names[&t.name];
        let _ = writeln!(s, "pub const TYPE_{tn}: u32 = {};", t.id);
        let mut tc = t.clone();
        for (prefix, q, id) in members_mut(&mut tc) {
            let _ = writeln!(s, "pub const {prefix}_{tn}_{}: u32 = {id};", short(&q).to_ascii_uppercase());
        }
    }
    s.push_str("\npub static TYPES: &[TypeInfo] = &[\n");
    for t in by_id(model) {
        let base = t.base.as_deref().map_or(0, |b| ids[b]);
        let kind = match t.kind {
            Kind::Class => "TypeKind::Class",
            Kind::Struct => "TypeKind::Struct",
            Kind::Enum => "TypeKind::Enum",
            Kind::Interface => "TypeKind::Interface",
        };
        let tflags = t.flags.iter().fold(0u32, |a, f| a | type_flag_bit(*f));
        let _ = writeln!(
            s,
            "    TypeInfo {{\n        id: {},\n        name: {:?},\n        base: {base},\n        kind: {kind},\n        flags: {tflags},",
            t.id, t.name
        );
        s.push_str("        properties: &[\n");
        for p in &t.properties {
            let vk = value_kind(&p.value_type, &types_by_name);
            let vt = ids.get(p.value_type.as_str()).copied().unwrap_or(0);
            let pf = p.flags.iter().fold(collection_flag(&p.value_type), |a, f| a | prop_flag_bit(*f));
            let tt = p.target_type.as_deref().and_then(|n| ids.get(n).copied()).unwrap_or(0);
            let d = default_expr(&parse_default(p, &types_by_name, &t.name)?);
            let _ = writeln!(
                s,
                "            PropInfo {{ id: {}, name: {:?}, value_kind: {vk}, value_type: {vt}, flags: {pf}, target_type: {tt}, default: {d} }},",
                p.id, p.name
            );
        }
        s.push_str("        ],\n        events: &[\n");
        for e in &t.events {
            let at = e.args_type.as_deref().and_then(|n| ids.get(n).copied()).unwrap_or(0);
            let _ = writeln!(
                s,
                "            EventInfo {{ id: {}, name: {:?}, handler: {:?}, args_type: {at}, routed: {} }},",
                e.id, e.name, e.handler, e.routed
            );
        }
        s.push_str("        ],\n");
        let list = |v: &mut String, field: &str, ms: &[MethodDef]| {
            let _ = write!(v, "        {field}: &[");
            for m in ms {
                let _ = write!(v, "MemberInfo {{ id: {}, name: {:?} }}, ", m.id, method_key(m));
            }
            v.push_str("],\n");
        };
        list(&mut s, "methods", &t.methods);
        list(&mut s, "overridables", &t.overridables);
        s.push_str("        enum_values: &[\n");
        for ev in &t.enum_values {
            let _ = writeln!(
                s,
                "            EnumValueInfo {{ id: {}, name: {:?}, value: {} }},",
                ev.id, ev.name, ev.value
            );
        }
        s.push_str("        ],\n        fields: &[\n");
        for f in &t.fields {
            let _ = writeln!(s, "            FieldInfo {{ name: {:?}, ty: {:?} }},", f.name, f.ty);
        }
        s.push_str("        ],\n    },\n");
    }
    s.push_str("];\n");
    let mut by_name: Vec<(&str, u32)> = model.types.iter().map(|t| (t.name.as_str(), t.id)).collect();
    by_name.sort();
    s.push_str("\npub static TYPES_BY_NAME: &[(&str, u32)] = &[\n");
    for (n, id) in by_name {
        let _ = writeln!(s, "    ({n:?}, {id}),");
    }
    s.push_str("];\n");
    let mut props: Vec<(u32, u32)> = model
        .types
        .iter()
        .flat_map(|t| t.properties.iter().map(move |p| (p.id, t.id)))
        .collect();
    props.sort();
    s.push_str("\npub static PROPS_BY_ID: &[(u32, u32)] = &[\n");
    for (pid, tid) in props {
        let _ = writeln!(s, "    ({pid}, {tid}),");
    }
    s.push_str("];\n");
    let mut unsupported: Vec<(u32, String)> = model
        .types
        .iter()
        .flat_map(|t| {
            let owner = short(&t.name).to_string();
            let props = t
                .properties
                .iter()
                .filter(|p| p.flags.contains(&Flag::Unsupported))
                .map(|p| (p.id, p.name.clone()));
            let methods = t
                .methods
                .iter()
                .filter(|m| m.flags.contains(&Flag::Unsupported))
                .map(|m| (m.id, method_key(m).to_string()));
            props.chain(methods).map(move |(id, name)| (id, format!("{owner}.{name}"))).collect::<Vec<_>>()
        })
        .collect();
    unsupported.sort();
    s.push_str(
        "\n/// Members flagged `unsupported` (D-08), by member ID: the ABI returns\n\
         /// `UNO_ERR_NOT_SUPPORTED` with `uno_last_error` naming `Type.Member`.\n\
         pub static UNSUPPORTED_MEMBERS: &[(u32, &str)] = &[\n",
    );
    for (id, name) in unsupported {
        let _ = writeln!(s, "    ({id}, {name:?}),");
    }
    s.push_str("];\n");
    s.push_str("\n/// XAML content property name per type ID (declared on the type itself, not inherited).\npub static CONTENT_PROPERTIES: &[(u32, &str)] = &[\n");
    for t in by_id(model) {
        if let Some(cp) = &t.content_property {
            let _ = writeln!(s, "    ({}, {cp:?}),", t.id);
        }
    }
    s.push_str(
        "];\n\n/// The content property a type declares itself (`[ContentProperty]`); callers walk the\n\
         /// base chain for inherited ones.\n\
         pub fn content_property(ty: crate::metadata_api::TypeIndex) -> Option<&'static str> {\n    \
         CONTENT_PROPERTIES\n        .binary_search_by(|&(id, _)| id.cmp(&ty.0))\n        .ok()\n        .map(|i| CONTENT_PROPERTIES[i].1)\n}\n",
    );
    Ok(s)
}

pub fn emit_c(model: &Model) -> String {
    let mut s = String::new();
    let names = const_names(model);
    s.push_str("/* @generated by tools/api-gen from api/model/uno-api.json. Do not edit. */\n");
    s.push_str("#ifndef UNO_H\n#define UNO_H\n\n");
    let _ = writeln!(s, "#define UNO_API_FINGERPRINT 0x{}ULL", model.fingerprint);
    let _ = writeln!(s, "#define UNO_ABI_VERSION {}u\n", model.abi_version);
    for (n, k) in VALUE_KINDS {
        let _ = writeln!(s, "#define UNO_VALUE_KIND_{} {k}", n.to_ascii_uppercase());
    }
    let _ = writeln!(s, "#define UNO_VALUE_KIND_NAMED {VALUE_KIND_NAMED}\n");
    for t in by_id(model) {
        let tn = &names[&t.name];
        let _ = writeln!(s, "/* {} */", t.name);
        let _ = writeln!(s, "#define UNO_TYPE_{tn} {}u", t.id);
        let mut tc = t.clone();
        for (prefix, q, id) in members_mut(&mut tc) {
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
