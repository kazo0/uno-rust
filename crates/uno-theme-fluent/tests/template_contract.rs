//! Template-contract suite (CTRL-04, ROADMAP SC1): data-driven over `tests/contract/*.json`.
//!
//! Each contract JSON describes one control's expectations of its real Fluent style from the
//! embedded corpus, with an upstream citation on every entry:
//!
//! ```json
//! {
//!   "type": "Microsoft.UI.Xaml.Controls.Button",
//!   "style_key": "DefaultButtonStyle",
//!   "framework_keys": ["ContentControlThemeFontFamily"],
//!   "parts": [{ "name": "ContentPresenter", "type": "Microsoft.UI.Xaml.Controls.ContentPresenter",
//!               "cite": "uno@2644c82a6f src/Uno.UI.FluentTheme/Resources/PriorityDefault/Button_themeresources.xaml:173" }],
//!   "states": [{ "group": "CommonStates", "name": "Normal",
//!                "cite": "winui@14364e6c src/dxaml/xcp/dxaml/lib/Button_Partial.cpp:43" }],
//!   "style_setters": [{ "property": "Microsoft.UI.Xaml.UIElement.UseSystemFocusVisuals", "value": true,
//!                      "cite": "uno@2644c82a6f ...:167" }],
//!   "notes": "..."
//! }
//! ```
//!
//! Adding a control's contract is adding one JSON file: the suite discovers every
//! `tests/contract/*.json`, activates the named type, applies its real Fluent style from the
//! registered dictionary, and asserts (collecting every failure, naming the file):
//! (a) the contract is not vacuous — parts or states non-empty, every entry cited with
//! `winui@14364e6c <path>:<line>` or `uno@2644c82a6f <path>:<line>`, no duplicate state in a
//! group; (b) each listed part exists in the template with its type; (c) each listed state
//! exists in its named `VisualStateGroup`; (d) going to each state changes at least one setter
//! or storyboard target value, or the opacity of the visual of a theme animation's target;
//! (e) the style targets the control type, the implicit style is `BasedOn` it, its setters
//! resolve, and only the listed framework theme keys stay unresolved;
//! (f) every `style_setters` property is set by the style and holds the expected value.
//! A part named `(template root)` is the template's root element, for templates whose root
//! carries no `x:Name` (the generic.xaml ContentControl template).
//!
//! Contracts are curated locally with `cargo xtask template-contract --extract <Control>` and
//! shape-checked in CI with `cargo xtask template-contract --check`.
//!
//! The Button and ToggleSwitch rows that need the real Fluent styles are ported here (08-02):
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Button_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToggleSwitch_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToggleSwitch.cs
//!
//! The CommandBar and keyboard-accelerator rows that need the real Fluent styles are ported here
//! too (08-13):
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/CommandBar_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CommandBar.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs

use std::collections::HashSet;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde_json::Value as Json;
use uno_anim::{DynamicTimeline, Storyboard};
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Button, ButtonBase, ContentRoot, Control, UIElement, VisualState, VisualStateGroup,
    VisualStateManager, activation, update_layout, window_input,
};
use uno_host::HostCallbacks;
use uno_host::input_event::{
    InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, property_by_name, type_by_name};
use uno_meta::tables::{
    PROP_CONTENTPRESENTER_BACKGROUND, PROP_CONTROL_ISENABLED, PROP_CONTROL_TEMPLATE,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_STORYBOARD_TARGETNAME, PROP_STORYBOARD_TARGETPROPERTY,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Theme, Value};
use uno_styling::{
    Application, ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style,
};
use uno_types::{SizeF, Thickness};

/// The `parts[].name` that stands for the template's unnamed root element.
const TEMPLATE_ROOT_PART: &str = "(template root)";

/// One template part a control's code looks up: `x:Name` and full type name.
struct Part {
    name: String,
    type_name: String,
    cite: String,
}

/// One visual state the control drives, in its named group.
struct State {
    group: String,
    name: String,
    cite: String,
}

/// One property the style must set (for example the focus-visual contract), with its value.
struct StyleSetter {
    property: String,
    value: Json,
    cite: String,
}

/// One `tests/contract/<Control>.json` file.
struct Contract {
    file: String,
    type_name: String,
    style_key: Option<String>,
    framework_keys: Vec<String>,
    parts: Vec<Part>,
    states: Vec<State>,
    style_setters: Vec<StyleSetter>,
}

/// A property a state's setter or storyboard writes, resolved to a template element. `None` is
/// the opacity of its visual: a theme animation changes that and no property of the element.
type Slot = (Strong<DependencyObject>, Option<PropertyIndex>);

fn contract_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/contract")
}

fn contract_files() -> Vec<PathBuf> {
    let dir = contract_dir();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    files
}

fn relative_name(file: &Path) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    file.strip_prefix(dir)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

/// A cite names a pinned upstream blob and line: `winui@14364e6c <path>:<line>` or
/// `uno@2644c82a6f <path>:<line>`.
fn valid_cite(cite: &str) -> bool {
    ["winui@14364e6c ", "uno@2644c82a6f "].iter().any(|prefix| {
        cite.strip_prefix(prefix)
            .is_some_and(|rest| !rest.trim().is_empty())
    })
}

fn json_string(object: &serde_json::Map<String, Json>, key: &str) -> Result<String, String> {
    match object.get(key) {
        Some(Json::String(text)) => Ok(text.clone()),
        Some(_) => Err(format!("\"{key}\" must be a string")),
        None => Ok(String::new()),
    }
}

fn json_array<'a>(
    object: &'a serde_json::Map<String, Json>,
    key: &str,
) -> Result<&'a [Json], String> {
    match object.get(key) {
        None => Ok(&[]),
        Some(Json::Array(items)) => Ok(items),
        Some(_) => Err(format!("\"{key}\" must be an array")),
    }
}

fn json_objects<'a>(
    object: &'a serde_json::Map<String, Json>,
    key: &str,
) -> Result<Vec<&'a serde_json::Map<String, Json>>, String> {
    json_array(object, key)?
        .iter()
        .enumerate()
        .map(|(index, item)| {
            item.as_object()
                .ok_or_else(|| format!("\"{key}[{index}]\" must be an object"))
        })
        .collect()
}

fn parse_contract(file: &Path) -> Result<Contract, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("cannot read: {e}"))?;
    let json: Json = serde_json::from_str(&text).map_err(|e| format!("invalid JSON: {e}"))?;
    let object = json
        .as_object()
        .ok_or_else(|| "the contract must be a JSON object".to_string())?;

    let style_key = match object.get("style_key") {
        None | Some(Json::Null) => None,
        Some(Json::String(key)) if !key.is_empty() => Some(key.clone()),
        Some(_) => return Err("\"style_key\" must be a non-empty string".into()),
    };
    let framework_keys = json_array(object, "framework_keys")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| "\"framework_keys\" entries must be strings".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let parts = json_objects(object, "parts")?
        .into_iter()
        .map(|entry| {
            Ok(Part {
                name: json_string(entry, "name")?,
                type_name: json_string(entry, "type")?,
                cite: json_string(entry, "cite")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let states = json_objects(object, "states")?
        .into_iter()
        .map(|entry| {
            Ok(State {
                group: json_string(entry, "group")?,
                name: json_string(entry, "name")?,
                cite: json_string(entry, "cite")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let style_setters = json_objects(object, "style_setters")?
        .into_iter()
        .map(|entry| {
            Ok(StyleSetter {
                property: json_string(entry, "property")?,
                value: entry
                    .get("value")
                    .cloned()
                    .ok_or_else(|| "a style_setters entry is missing \"value\"".to_string())?,
                cite: json_string(entry, "cite")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    Ok(Contract {
        file: relative_name(file),
        type_name: json_string(object, "type")?,
        style_key,
        framework_keys,
        parts,
        states,
        style_setters,
    })
}

/// Shape problems that make a contract vacuous or uncited (RESEARCH Pitfall 3).
fn shape_problems(contract: &Contract) -> Vec<String> {
    let mut problems = Vec::new();
    if contract.type_name.trim().is_empty() {
        problems.push("missing \"type\"".to_string());
    }
    if contract.parts.is_empty() && contract.states.is_empty() {
        problems.push("contract has no parts and no states (vacuous contract)".to_string());
    }
    for (index, part) in contract.parts.iter().enumerate() {
        if part.name.trim().is_empty() {
            problems.push(format!("parts[{index}] is missing \"name\""));
        }
        if part.type_name.trim().is_empty() {
            problems.push(format!("parts[{index}] is missing \"type\""));
        }
        if !valid_cite(&part.cite) {
            problems.push(format!(
                "parts[{index}] (\"{}\") has an invalid or missing cite",
                part.name
            ));
        }
    }
    let mut seen = HashSet::new();
    for (index, state) in contract.states.iter().enumerate() {
        if state.group.trim().is_empty() {
            problems.push(format!("states[{index}] is missing \"group\""));
        }
        if state.name.trim().is_empty() {
            problems.push(format!("states[{index}] is missing \"name\""));
        }
        if !valid_cite(&state.cite) {
            problems.push(format!(
                "states[{index}] (\"{}\" in \"{}\") has an invalid or missing cite",
                state.name, state.group
            ));
        }
        if !seen.insert((state.group.clone(), state.name.clone())) {
            problems.push(format!(
                "duplicate state \"{}\" in group \"{}\"",
                state.name, state.group
            ));
        }
    }
    for (index, setter) in contract.style_setters.iter().enumerate() {
        if setter.property.trim().is_empty() {
            problems.push(format!("style_setters[{index}] is missing \"property\""));
        }
        if !valid_cite(&setter.cite) {
            problems.push(format!(
                "style_setters[{index}] (\"{}\") has an invalid or missing cite",
                setter.property
            ));
        }
    }
    problems
}

extern "C" fn noop(_: *mut c_void) {}

/// A live headless tree holding `control` at 120x40 in the top-left corner.
struct Live {
    _queue: DispatcherQueue,
    root: Rc<ContentRoot>,
    control: Strong<DependencyObject>,
}

#[derive(Clone, Copy, Debug)]
enum Backend {
    Loader,
    #[cfg(feature = "compiled")]
    Compiled,
}

impl Backend {
    fn install(self) -> Result<Strong<DependencyObject>, String> {
        match self {
            Self::Loader => uno_theme_fluent::install().map_err(|e| format!("Fluent theme install: {e:?}")),
            #[cfg(feature = "compiled")]
            Self::Compiled => Ok(uno_theme_fluent::install_compiled(uno_theme_fluent::compiled::ALL)),
        }
    }
}

fn live(control: Strong<DependencyObject>) -> Result<Live, String> {
    live_with_backend(control, Backend::Loader)
}

fn live_with_backend(control: Strong<DependencyObject>, backend: Backend) -> Result<Live, String> {
    let dictionary = backend.install()?;
    // `<Application.Resources><XamlControlsResources/></Application.Resources>`, as in every
    // WinUI 3 app's App.xaml: theme resources in the styles resolve through the application.
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources)
        .iter()
        .any(|merged| merged.ptr_eq(&dictionary))
    {
        ResourceDictionary::merge(&resources, &dictionary).map_err(|e| format!("merge XamlControlsResources: {e:?}"))?;
    }
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width: 200.0, height: 200.0 });
    root.set_rasterization_scale(1.0);
    for (property, value) in [
        (PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(120.0)),
        (PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0)),
        (PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0)),
        (PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0)),
    ] {
        control
            .set_value(PropertyIndex(property), value)
            .map_err(|e| format!("layout property {property}: {e:?}"))?;
    }
    root.set_root_visual(Some(control.clone())).map_err(|e| format!("root visual: {e:?}"))?;
    update_layout(&root).map_err(|e| format!("layout: {e}"))?;
    if Control::template_root(&control).is_none() {
        // Force template application where layout did not apply it.
        let _ = Control::apply_template(&control);
        update_layout(&root).map_err(|e| format!("layout after ApplyTemplate: {e}"))?;
    }
    Ok(Live { _queue: queue, root, control })
}

fn lookup_style(style_key: &str, backend: Backend) -> Result<Strong<DependencyObject>, String> {
    let dictionary = backend.install()?;
    match ResourceDictionary::lookup(
        &dictionary,
        &ResourceKey::string(style_key),
        Theme::Light,
        false,
    ) {
        Some(Value::Object(style)) if Style::is_style(&style) => Ok(style),
        other => Err(format!("{style_key} is not a Style: {other:?}")),
    }
}

fn group_of(control: &DependencyObject, name: &str) -> Option<Strong<DependencyObject>> {
    let root = Control::template_root(control)?;
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(name))
}

fn state_names(group: &DependencyObject) -> Vec<String> {
    VisualStateGroup::states(group)
        .iter()
        .filter_map(|state| VisualState::name(state))
        .collect()
}

/// Resolves a setter/storyboard `TargetProperty` path (`Background`, `(UIElement.Opacity)`) on
/// `target`. An unresolvable path (an attached property not in the model) yields `None`.
fn resolve_property_path(target: &DependencyObject, path: &str) -> Option<PropertyIndex> {
    let path = path.trim();
    let path = path
        .strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(path);
    let name = path.rsplit('.').next()?.trim();
    property_by_name(target.type_index(), name)
}

fn string_attached(timeline: &DependencyObject, property: u32) -> Option<String> {
    match timeline.get_value(PropertyIndex(property)) {
        Value::Str(text) if !text.is_empty() => Some(text.to_string()),
        _ => None,
    }
}

fn push_slot(slots: &mut Vec<Slot>, target: Strong<DependencyObject>, property: Option<PropertyIndex>) {
    if !slots
        .iter()
        .any(|(existing, existing_property)| *existing_property == property && existing.ptr_eq(&target))
    {
        slots.push((target, property));
    }
}

/// Resolves every setter and storyboard timeline target of `state` to a template element and a
/// property. Unresolved targets are skipped, as the VSM itself skips them.
fn collect_slots(control: &DependencyObject, state: &DependencyObject, slots: &mut Vec<Slot>) {
    if let Some(setters) = VisualState::setters(state) {
        for setter in SetterBaseCollection::items(&setters) {
            if !Setter::is_setter(&setter) {
                continue;
            }
            let resolved = match Setter::target(&setter) {
                Some(Value::Str(path)) => path.split_once('.').and_then(|(name, property)| {
                    let target = Control::get_template_child(control, name)?;
                    let property = resolve_property_path(&target, property)?;
                    Some((target, property))
                }),
                Some(Value::Object(target)) => {
                    Setter::property(&setter).map(|property| (target, property))
                }
                _ => None,
            };
            if let Some((target, property)) = resolved {
                push_slot(slots, target, Some(property));
            }
        }
    }
    if let Some(storyboard) = VisualState::storyboard(state) {
        collect_storyboard_slots(control, &storyboard, None, None, slots);
    }
}

fn collect_storyboard_slots(
    control: &DependencyObject,
    timeline: &Strong<DependencyObject>,
    inherited_name: Option<&str>,
    inherited_path: Option<&str>,
    slots: &mut Vec<Slot>,
) {
    let name = string_attached(timeline, PROP_STORYBOARD_TARGETNAME)
        .or_else(|| inherited_name.map(str::to_owned));
    let path = string_attached(timeline, PROP_STORYBOARD_TARGETPROPERTY)
        .or_else(|| inherited_path.map(str::to_owned));
    if let (Some(name), Some(path)) = (name.as_deref(), path.as_deref())
        && let Some(target) = Control::get_template_child(control, name)
        && let Some(property) = resolve_property_path(&target, path)
    {
        push_slot(slots, target, Some(property));
    }
    if DynamicTimeline::is_dynamic_timeline(timeline) {
        for name in ["TargetName", "OpenedTargetName", "ClosedTargetName"] {
            if let Some(Value::Str(name)) =
                property_by_name(timeline.type_index(), name).map(|property| timeline.get_value(property))
                && let Some(target) = Control::get_template_child(control, &name)
            {
                push_slot(slots, target, None);
            }
        }
    }
    for child in Storyboard::children(timeline) {
        collect_storyboard_slots(
            control,
            &child,
            name.as_deref(),
            path.as_deref(),
            slots,
        );
    }
}

fn value_signature(value: &Value) -> String {
    match value {
        Value::Object(object) => match SolidColorBrush::color(object) {
            Some(color) => format!("brush:{color:?}"),
            None => format!("object:{}", object.type_index().0),
        },
        other => format!("{other:?}"),
    }
}

thread_local! {
    static NOW: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Runs the animations for at most 3 s, frame by frame, until one of `slots` is not as in `before`.
fn run_until_changed(root: &ContentRoot, slots: &[Slot], before: &[String]) -> Vec<String> {
    let mut after = snapshot(root, slots);
    for _ in 0..180 {
        if after != before {
            break;
        }
        uno_anim::time_manager::tick(NOW.get());
        NOW.set(NOW.get() + 16_666_667);
        after = snapshot(root, slots);
    }
    after
}

fn snapshot(root: &ContentRoot, slots: &[Slot]) -> Vec<String> {
    if slots.iter().any(|(_, property)| property.is_none()) {
        uno_element::composition_target::prepare_frame(root, NOW.get()).expect("frame");
    }
    slots
        .iter()
        .map(|(target, property)| match property {
            Some(property) => value_signature(&target.get_value(*property)),
            None => format!("visual:{}", UIElement::visual(target).opacity()),
        })
        .collect()
}

/// Parses a `style_setters` expected value into the `Value` the property must hold.
fn expected_value(property: PropertyIndex, json: &Json) -> Result<Value, String> {
    match json {
        Json::Bool(flag) => Ok(Value::Bool(*flag)),
        Json::String(text) => Ok(Value::Str(text.as_str().into())),
        Json::Number(number) => {
            let value = number
                .as_f64()
                .ok_or_else(|| format!("style setter value {number} is not a number"))?;
            let kind = uno_meta::metadata_api::property_info(property)
                .map(|info| info.value_kind())
                .unwrap_or(0);
            if kind == uno_meta::tables::VALUE_KIND_ENUM {
                // An enum setter is written as its numeric member value.
                Ok(Value::Enum(value as i64))
            } else if kind == uno_meta::tables::VALUE_KIND_STRUCT {
                Ok(Value::Struct(StructValue::Thickness(Thickness {
                    left: value,
                    top: value,
                    right: value,
                    bottom: value,
                })))
            } else {
                Ok(Value::F64(value))
            }
        }
        other => Err(format!("unsupported style setter value {other}")),
    }
}

fn check_contract(contract: &Contract, failures: &mut Vec<String>, backend: Backend) {
    let mut fail = |message: String| failures.push(format!("{}: {message}", contract.file));

    let Some(type_index) = type_by_name(&contract.type_name) else {
        fail(format!("unknown type \"{}\"", contract.type_name));
        return;
    };
    let control = match activation::activate(&contract.type_name) {
        Ok(control) => control,
        Err(error) => {
            fail(format!("cannot activate \"{}\": {error}", contract.type_name));
            return;
        }
    };
    let live = match live_with_backend(control, backend) {
        Ok(live) => live,
        Err(error) => {
            fail(error);
            return;
        }
    };
    if Control::template_root(&live.control).is_none() {
        fail("the Fluent template did not apply".to_string());
        return;
    }

    // The style: keyed style targets the type, the implicit style is BasedOn it, its setters
    // resolve and only the contract's framework keys stay unresolved.
    if let Some(style_key) = &contract.style_key {
        match lookup_style(style_key, backend) {
            Ok(style) => {
                if Style::target_type(&style) != Some(type_index) {
                    fail(format!(
                        "{style_key} targets {:?}, not {}",
                        Style::target_type(&style).map(|ty| ty.0),
                        contract.type_name
                    ));
                }
                match uno_styling::get_built_in_style_for_key(
                    &ResourceKey::type_key(type_index),
                    Theme::Light,
                    false,
                ) {
                    Some(Value::Object(implicit)) => {
                        if !Style::based_on(&implicit).is_some_and(|based_on| based_on.ptr_eq(&style)) {
                            fail(format!("the implicit style is not BasedOn {style_key}"));
                        }
                    }
                    _ => fail(format!("no implicit style for {}", contract.type_name)),
                }
                let mut unresolved = Vec::new();
                for setter in SetterBaseCollection::items(&Style::setters(&style)) {
                    let Some(property) = Setter::property(&setter) else {
                        fail(format!("{style_key} has a setter with no resolvable Property"));
                        continue;
                    };
                    if uno_meta::metadata_api::property_info(property).is_none() {
                        fail(format!(
                            "{style_key}: setter property {} is not registered",
                            property.0
                        ));
                        continue;
                    }
                    if live.control.get_value(property) == Value::Null {
                        let key = uno_styling::theme_resource_key(&Setter::value(&setter));
                        unresolved.push(match key {
                            Some(ResourceKey::String(name)) => name.to_string(),
                            Some(other) => format!("{other:?}"),
                            None => format!("property {}", property.0),
                        });
                    }
                }
                if unresolved != contract.framework_keys {
                    fail(format!(
                        "unresolved theme keys {unresolved:?}, expected {:?}",
                        contract.framework_keys
                    ));
                }
                if !matches!(live.control.get_value(PropertyIndex(PROP_CONTROL_TEMPLATE)), Value::Object(_)) {
                    fail("the style did not set Template".to_string());
                }
            }
            Err(error) => fail(error),
        }
    }

    // (a) Parts exist with their type.
    for part in &contract.parts {
        let Some(expected) = type_by_name(&part.type_name) else {
            fail(format!("part \"{}\": unknown type \"{}\"", part.name, part.type_name));
            continue;
        };
        // An unnamed template root (the generic.xaml ContentControl presenter) is written as
        // the part name `(template root)`.
        let found = if part.name == TEMPLATE_ROOT_PART {
            Control::template_root(&live.control)
        } else {
            Control::get_template_child(&live.control, &part.name)
        };
        match found {
            Some(found) if found.type_index() == expected => {}
            Some(found) => fail(format!(
                "part \"{}\" is type {} ({}), expected {} ({})",
                part.name,
                found.type_index().0,
                uno_meta::metadata_api::type_info(found.type_index())
                    .map(|info| info.name().to_string())
                    .unwrap_or_else(|| "?".into()),
                expected.0,
                part.type_name
            )),
            None => fail(format!("part \"{}\" is missing", part.name)),
        }
    }

    // (b) States exist in their group; (c) going to each state changes a target value.
    let mut groups: Vec<String> = Vec::new();
    for state in &contract.states {
        if !groups.contains(&state.group) {
            groups.push(state.group.clone());
        }
        let Some(group) = group_of(&live.control, &state.group) else {
            fail(format!("no \"{}\" VisualStateGroup", state.group));
            continue;
        };
        if !state_names(&group).iter().any(|name| name == &state.name) {
            fail(format!(
                "state \"{}\" is not in the \"{}\" group",
                state.name, state.group
            ));
        }
    }
    for group_name in &groups {
        let Some(group) = group_of(&live.control, group_name) else {
            continue;
        };
        let listed: Vec<String> = contract
            .states
            .iter()
            .filter(|state| &state.group == group_name)
            .map(|state| state.name.clone())
            .collect();
        let group_states = VisualStateGroup::states(&group);
        let mut slots = Vec::new();
        let mut resolved = Vec::new();
        for name in &listed {
            let Some(state) = group_states
                .iter()
                .find(|state| VisualState::name(state).as_deref() == Some(name.as_str()))
            else {
                continue;
            };
            collect_slots(&live.control, state, &mut slots);
            resolved.push(name.clone());
        }
        if resolved.is_empty() {
            continue;
        }
        if slots.is_empty() {
            fail(format!(
                "group \"{group_name}\": no state has a setter or storyboard target"
            ));
            continue;
        }
        // Cycle from the last listed state so the first (often the empty default state) is
        // compared against a state that set values.
        if resolved.len() > 1 {
            let last = resolved.last().expect("non-empty");
            VisualStateManager::go_to_state(&live.control, last, false);
        }
        for name in &resolved {
            let before = snapshot(&live.root, &slots);
            if !VisualStateManager::go_to_state(&live.control, name, false) {
                fail(format!("GoToState(\"{name}\") returned false"));
                continue;
            }
            // An animation with a BeginTime has not started at time zero (Timeline.cpp:922), also
            // with transitions off: the VSM only seeks to zero (VisualStateManagerActuator.cpp:596).
            let after = run_until_changed(&live.root, &slots, &before);
            if before == after {
                fail(format!(
                    "going to state \"{name}\" changed no setter or storyboard target value"
                ));
            }
        }
    }

    // (d) The style sets every style_setters property to its expected value.
    if !contract.style_setters.is_empty() {
        let setters = contract.style_key.as_deref().and_then(|key| lookup_style(key, backend).ok());
        let style_setters = setters
            .as_ref()
            .map(|style| SetterBaseCollection::items(&Style::setters(style)))
            .unwrap_or_default();
        for setter in &contract.style_setters {
            let Some((type_name, property_name)) = setter.property.rsplit_once('.') else {
                fail(format!(
                    "style_setters property \"{}\" is not <Type>.<Property>",
                    setter.property
                ));
                continue;
            };
            let Some(owner) = type_by_name(type_name) else {
                fail(format!("style_setters: unknown type \"{type_name}\""));
                continue;
            };
            let Some(property) = property_by_name(owner, property_name) else {
                fail(format!(
                    "style_setters: unknown property \"{}\"",
                    setter.property
                ));
                continue;
            };
            if !style_setters
                .iter()
                .any(|style_setter| Setter::property(style_setter) == Some(property))
            {
                fail(format!(
                    "the style has no setter for {}",
                    setter.property
                ));
            }
            match expected_value(property, &setter.value) {
                Ok(expected) => {
                    let actual = live.control.get_value(property);
                    if actual != expected {
                        fail(format!(
                            "{} is {actual:?}, expected {expected:?}",
                            setter.property
                        ));
                    }
                }
                Err(error) => fail(format!("{}: {error}", setter.property)),
            }
        }
    }
}

#[test]
fn contracts_are_well_formed() {
    let files = contract_files();
    assert!(!files.is_empty(), "no contract JSON files under tests/contract");
    let mut failures = Vec::new();
    for file in &files {
        let name = relative_name(file);
        match parse_contract(file) {
            Ok(contract) => failures.extend(
                shape_problems(&contract)
                    .into_iter()
                    .map(|problem| format!("{name}: {problem}")),
            ),
            Err(error) => failures.push(format!("{name}: {error}")),
        }
    }
    assert!(
        failures.is_empty(),
        "template contract problems:\n{}",
        failures.join("\n")
    );
}

#[test]
fn contracts_loader_backend() {
    contracts(Backend::Loader);
}

#[cfg(feature = "compiled")]
#[test]
fn contracts_compiled_backend() {
    contracts(Backend::Compiled);
}

fn contracts(backend: Backend) {
    let files = contract_files();
    assert!(!files.is_empty(), "no contract JSON files under tests/contract");
    let mut failures = Vec::new();
    for file in &files {
        let name = relative_name(file);
        match parse_contract(file) {
            Ok(contract) => {
                let shape = shape_problems(&contract);
                if !shape.is_empty() {
                    failures.extend(shape.into_iter().map(|problem| format!("{name}: {problem}")));
                    continue;
                }
                check_contract(&contract, &mut failures, backend);
            }
            Err(error) => failures.push(format!("{name}: {error}")),
        }
    }
    assert!(
        failures.is_empty(),
        "{backend:?} template contract failures:\n{}",
        failures.join("\n")
    );
}

fn send(live: &Live, kind: InputKind, x: f64, y: f64, pressed: bool) {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    let event = uno_host::input_event::InputEvent::new(kind, 1_000_000)
        .with_pointer(1, PointerDeviceKind::Mouse, x, y)
        .with_flags(flags);
    window_input(&live.root, &event).expect("valid input event");
}

fn brush_color(value: &Value) -> Option<uno_types::Color> {
    match value {
        Value::Object(brush) => SolidColorBrush::color(brush),
        _ => None,
    }
}

fn theme_brush_color(key: &str) -> Option<uno_types::Color> {
    let dictionary = uno_theme_fluent::install().expect("installs");
    brush_color(&ResourceDictionary::lookup(
        &dictionary,
        &ResourceKey::string(key),
        Theme::Light,
        false,
    )?)
}

fn current_state(control: &DependencyObject, group_name: &str) -> Option<String> {
    group_of(control, group_name)
        .and_then(|group| VisualStateGroup::current_state(&group))
        .and_then(|state| VisualState::name(&state))
}

#[test]
fn button_pointer_input_drives_the_fluent_visual_states() {
    let live = live(Button::create()).expect("live Button");
    let button = &live.control;
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Normal"));
    let presenter = Control::get_template_child(button, "ContentPresenter").expect("ContentPresenter");
    let background = || brush_color(&presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_BACKGROUND)));
    assert_eq!(background(), theme_brush_color("ButtonBackground"), "Normal: TemplateBinding Background");

    send(&live, InputKind::PointerMove, 60.0, 20.0, false);
    assert!(ButtonBase::is_pointer_over(button));
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("PointerOver"));
    assert_eq!(background(), theme_brush_color("ButtonBackgroundPointerOver"), "the PointerOver storyboard");

    send(&live, InputKind::PointerDown, 60.0, 20.0, true);
    assert!(ButtonBase::is_pressed(button));
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Pressed"));
    assert_eq!(background(), theme_brush_color("ButtonBackgroundPressed"));
    assert_eq!(UIElement::focus_state(button), uno_element::FocusState::Pointer);

    send(&live, InputKind::PointerUp, 60.0, 20.0, false);
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("PointerOver"));

    button
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Disabled"));
    assert_eq!(background(), theme_brush_color("ButtonBackgroundDisabled"));

    button
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true))
        .expect("IsEnabled");
    send(&live, InputKind::PointerMove, 190.0, 190.0, false);
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Normal"));
}

/// The real Fluent ToggleButton (08-02 tracer): a click checks it and lands in the `Checked`
/// storyboard's brush, a second click unchecks it; with `IsThreeState` the cycle passes
/// through `Indeterminate`.
#[test]
fn toggle_button_click_drives_the_fluent_checked_states() {
    use uno_element::buttons::ToggleButton;
    let live = live(ToggleButton::create()).expect("live ToggleButton");
    let button = &live.control;
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Normal"));
    let presenter = Control::get_template_child(button, "ContentPresenter").expect("ContentPresenter");
    let background = || brush_color(&presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_BACKGROUND)));

    send(&live, InputKind::PointerMove, 60.0, 20.0, false);
    send(&live, InputKind::PointerDown, 60.0, 20.0, true);
    send(&live, InputKind::PointerUp, 60.0, 20.0, false);
    assert_eq!(ToggleButton::is_checked(button), Some(true));
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("CheckedPointerOver"));
    assert_eq!(background(), theme_brush_color("ToggleButtonBackgroundCheckedPointerOver"));

    send(&live, InputKind::PointerMove, 190.0, 190.0, false);
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Checked"));
    assert_eq!(background(), theme_brush_color("ToggleButtonBackgroundChecked"));

    ToggleButton::set_is_checked(button, None).expect("IsChecked = null");
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Indeterminate"));
    send(&live, InputKind::PointerMove, 60.0, 20.0, false);
    send(&live, InputKind::PointerDown, 60.0, 20.0, true);
    send(&live, InputKind::PointerUp, 60.0, 20.0, false);
    assert_eq!(ToggleButton::is_checked(button), Some(false), "indeterminate toggles to unchecked");
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("PointerOver"));
}

/// The real Fluent ToggleSwitch (08-02): a tap on the `SwitchThumb` toggles it into the `On` and
/// `OnContent` states (the `On` storyboard moves `KnobTranslateTransform.X` to 20), a drag of the
/// knob back past half its range toggles it off, and the knob range reaches the TemplateSettings.
#[test]
fn toggle_switch_tap_and_drag_drive_the_fluent_states() {
    use uno_element::buttons::{ToggleSwitch, ToggleSwitchTemplateSettings, toggle_switch_template_settings as settings};
    use uno_meta::tables::PROP_TRANSLATETRANSFORM_X;
    let live = live(ToggleSwitch::create()).expect("live ToggleSwitch");
    let switch = &live.control;
    assert_eq!(current_state(switch, "ToggleStates").as_deref(), Some("Off"));
    assert_eq!(current_state(switch, "ContentStates").as_deref(), Some("OffContent"));
    let template_settings = ToggleSwitch::template_settings(switch).expect("TemplateSettings");
    assert_eq!(ToggleSwitchTemplateSettings::offset(&template_settings, settings::KNOB_OFF_TO_ON_OFFSET), -20.0);

    // The transitions from `Dragging` have a RepositionThemeAnimation: 0.2 s until the state is reached.
    let now = std::cell::Cell::new(0);
    let wait = || {
        for _ in 0..20 {
            uno_anim::time_manager::tick(now.get());
            now.set(now.get() + 16_666_667);
        }
    };

    let thumb = Control::get_template_child(switch, "SwitchThumb").expect("SwitchThumb");
    let bounds = UIElement::render_size(&thumb);
    let (x, y) = (f64::from(bounds.width) / 4.0, f64::from(bounds.height) / 2.0);
    send(&live, InputKind::PointerMove, x, y, false);
    send(&live, InputKind::PointerDown, x, y, true);
    send(&live, InputKind::PointerUp, x, y, false);
    assert!(ToggleSwitch::is_on(switch), "a tap on the thumb toggles");
    wait();
    assert_eq!(current_state(switch, "ToggleStates").as_deref(), Some("On"));
    assert_eq!(current_state(switch, "ContentStates").as_deref(), Some("OnContent"));
    let knob = Control::get_template_child(switch, "KnobTranslateTransform").expect("KnobTranslateTransform");
    assert_eq!(knob.get_value(PropertyIndex(PROP_TRANSLATETRANSFORM_X)), Value::F64(20.0));

    // Drag the knob 20 px back: past half the range, so the switch turns off.
    send(&live, InputKind::PointerDown, x, y, true);
    send(&live, InputKind::PointerMove, x - 10.0, y, true);
    assert!(ToggleSwitch::is_dragging(switch));
    assert_eq!(current_state(switch, "ToggleStates").as_deref(), Some("Dragging"));
    send(&live, InputKind::PointerMove, x - 20.0, y, true);
    send(&live, InputKind::PointerUp, x - 20.0, y, false);
    assert!(!ToggleSwitch::is_on(switch), "the drag past half the range toggles off");
    wait();
    assert_eq!(current_state(switch, "ToggleStates").as_deref(), Some("Off"));
}

/// Ported from uno@2644c82a6f Given_ToggleSwitch.cs `Knob_Translation`: a switch loaded on gets
/// the knob range 0..20 from the Fluent knob (20 px) in its bounds (40 px).
#[test]
fn knob_translation() {
    use uno_element::buttons::ToggleSwitch;
    use uno_meta::tables::PROP_TOGGLESWITCH_ISON;
    let switch = ToggleSwitch::create();
    switch.set_value(PropertyIndex(PROP_TOGGLESWITCH_ISON), Value::Bool(true)).expect("IsOn");
    let live = live(switch).expect("live ToggleSwitch");
    assert_eq!(ToggleSwitch::knob_translation_range(&live.control), (0.0, 20.0));
}

/// A live tree whose root is a StackPanel holding `children` at their natural sizes.
fn live_stack(children: &[Strong<DependencyObject>]) -> (DispatcherQueue, Rc<ContentRoot>) {
    let dictionary = uno_theme_fluent::install().expect("Fluent theme installs");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
    let queue =
        DispatcherQueue::create_on_current_thread(HostCallbacks { ctx: std::ptr::null_mut(), wake: noop, request_frame: noop });
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width: 400.0, height: 400.0 });
    root.set_rasterization_scale(1.0);
    let panel = uno_element::StackPanel::create();
    let items = uno_element::Panel::children(&panel).expect("children");
    for child in children {
        uno_element::UIElementCollection::append(&items, Value::Object(child.clone())).expect("append");
    }
    root.set_root_visual(Some(panel)).expect("root visual");
    update_layout(&root).expect("layout");
    (queue, root)
}

fn set_style(element: &DependencyObject, style_key: &str) {
    let style = lookup_style(style_key, Backend::Loader).expect("style");
    element
        .set_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
        .expect("Style");
}

/// Ported from uno@2644c82a6f Given_Button.cs `When_AccentButtonStyle_Has_Same_Height_As_Default`.
#[test]
fn when_accent_button_style_has_same_height_as_default() {
    use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_PADDING};
    let default_button = Button::create();
    default_button.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Str("Default".into())).expect("Content");
    let accent_button = Button::create();
    accent_button.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Str("Accent".into())).expect("Content");
    set_style(&accent_button, "AccentButtonStyle");
    let (_queue, _root) = live_stack(&[default_button.clone(), accent_button.clone()]);
    assert_eq!(
        default_button.get_value(PropertyIndex(PROP_CONTROL_PADDING)),
        accent_button.get_value(PropertyIndex(PROP_CONTROL_PADDING)),
        "Padding should match between default and AccentButtonStyle buttons"
    );
    let height = |button: &DependencyObject| UIElement::render_size(button).height;
    assert!(height(&default_button) > 0.0);
    assert_eq!(height(&default_button), height(&accent_button), "ActualHeight should match");
}

/// Ported from uno@2644c82a6f Given_Button.cs `When_NavigationViewButtonStyles`: both
/// NavigationView back-button styles share the 40x36 metrics; Small differs only by the right
/// margin.
#[test]
fn when_navigation_view_button_styles() {
    use uno_meta::tables::PROP_FRAMEWORKELEMENT_MARGIN;
    let normal = Button::create();
    set_style(&normal, "NavigationBackButtonNormalStyle");
    let small = Button::create();
    set_style(&small, "NavigationBackButtonSmallStyle");
    let (_queue, _root) = live_stack(&[normal.clone(), small.clone()]);
    for (button, margin) in [
        (&normal, Thickness { left: 4.0, top: 2.0, right: 4.0, bottom: 2.0 }),
        (&small, Thickness { left: 4.0, top: 2.0, right: 0.0, bottom: 2.0 }),
    ] {
        let size = UIElement::render_size(button);
        assert!((size.width - 40.0).abs() <= 0.5, "width should be 40, was {}", size.width);
        assert!((size.height - 36.0).abs() <= 0.5, "height should be 36, was {}", size.height);
        assert_eq!(
            button.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)),
            Value::Struct(StructValue::Thickness(margin)),
            "margin"
        );
    }
}

/// The real Fluent ScrollBar (07-17 tracer): a vertical 24x200 bar, 0..100 with ViewportSize 10,
/// `IndicatorMode=MouseIndicator` (the state whose setters make `VerticalRoot` hit-testable).
/// Dragging its thumb 50 px down changes `Value` and raises `Scroll(ThumbTrack)` then
/// `Scroll(EndScroll)`.
#[test]
fn scroll_bar_thumb_drag_with_the_fluent_template_raises_thumb_track() {
    use std::cell::RefCell;
    use uno_element::scrolling::{RangeBase, ScrollBar, ScrollEventArgs, ScrollEventType};
    use uno_meta::tables::{
        EVENT_SCROLLBAR_SCROLL, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT, PROP_RANGEBASE_MAXIMUM,
        PROP_SCROLLBAR_INDICATORMODE, PROP_SCROLLBAR_VIEWPORTSIZE, PROP_UIELEMENT_ISHITTESTVISIBLE,
    };

    thread_local! {
        static SCROLLS: RefCell<Vec<ScrollEventType>> = const { RefCell::new(Vec::new()) };
    }
    extern "C" fn record(_: *mut c_void, _: &DependencyObject, args: &mut uno_element::RoutedEventArgs) {
        if let Some(scroll) = args.payload::<ScrollEventArgs>() {
            SCROLLS.with(|scrolls| scrolls.borrow_mut().push(scroll.scroll_event_type));
        }
    }

    let scroll_bar = ScrollBar::create();
    for (property, value) in [
        (PROP_SCROLLBAR_INDICATORMODE, Value::Enum(2)),
        (PROP_RANGEBASE_MAXIMUM, Value::F64(100.0)),
        (PROP_SCROLLBAR_VIEWPORTSIZE, Value::F64(10.0)),
    ] {
        scroll_bar.set_value(PropertyIndex(property), value).expect("ScrollBar property");
    }
    let live = live(scroll_bar).expect("live ScrollBar");
    let scroll_bar = &live.control;
    scroll_bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(24.0)).expect("Width");
    scroll_bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(200.0)).expect("Height");
    update_layout(&live.root).expect("layout");
    UIElement::add_handler(scroll_bar, uno_element::EventIndex(EVENT_SCROLLBAR_SCROLL), record, std::ptr::null_mut(), None, false);

    assert_eq!(current_state(scroll_bar, "ScrollingIndicatorStates").as_deref(), Some("MouseIndicator"));
    let root = Control::get_template_child(scroll_bar, "VerticalRoot").expect("VerticalRoot");
    assert_eq!(
        root.get_value(PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE)),
        Value::Bool(true),
        "the MouseIndicator setter's \"True\" converts to the bool target"
    );
    let thumb = Control::get_template_child(scroll_bar, "VerticalThumb").expect("VerticalThumb");
    let actual = |element: &DependencyObject| match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALHEIGHT)) {
        Value::F64(value) => value,
        _ => f64::NAN,
    };
    // 176 * 10 / 110 = 16 px, raised to ScrollBarVerticalThumbMinHeight (30).
    assert_eq!(actual(&thumb), 30.0);

    // The thumb is 8 px wide, centred and shifted 2 px right (ScrollBarThumbOffset): x 10..18,
    // below the 12 px small-decrease button: y 12..42.
    send(&live, InputKind::PointerMove, 14.0, 27.0, false);
    send(&live, InputKind::PointerDown, 14.0, 27.0, true);
    assert!(ScrollBar::is_dragging(scroll_bar), "the press on the Fluent thumb starts a drag");
    send(&live, InputKind::PointerMove, 14.0, 77.0, true);
    send(&live, InputKind::PointerUp, 14.0, 77.0, false);
    let expected = 50.0 / (176.0 - 30.0) * 100.0;
    assert!((RangeBase::value(scroll_bar) - expected).abs() < 1e-9, "Value {}", RangeBase::value(scroll_bar));
    assert_eq!(
        SCROLLS.with(|scrolls| scrolls.take()),
        [ScrollEventType::ThumbTrack, ScrollEventType::EndScroll]
    );
}

/// The real Fluent ScrollViewer (07-06 tracer): 200 px tall over a 1,000 px Border. One wheel
/// notch scrolls 15% of the viewport (30 px) on `CompositionTarget.Rendering` pump time, ends
/// with a final `ViewChanged`, and the template-bound vertical ScrollBar follows the offset.
#[test]
fn scroll_viewer_wheel_with_the_fluent_template_scrolls_by_a_share_of_the_viewport() {
    use std::cell::RefCell;
    use uno_element::scrolling::{RangeBase, ScrollViewer, ScrollViewerViewChangedEventArgs};
    use uno_element::{Border, ContentControl, prepare_frame};
    use uno_meta::tables::{PROP_BORDER_BACKGROUND, PROP_SCROLLVIEWER_COMPUTEDVERTICALSCROLLBARVISIBILITY};

    thread_local! {
        static CHANGES: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }
    extern "C" fn record(_: *mut c_void, _: &DependencyObject, args: &mut uno_element::RoutedEventArgs) {
        if let Some(change) = args.payload::<ScrollViewerViewChangedEventArgs>() {
            CHANGES.with(|changes| changes.borrow_mut().push(change.is_intermediate));
        }
    }

    let content = Border::create();
    for (property, value) in [
        (PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(180.0)),
        (PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(1000.0)),
        (PROP_BORDER_BACKGROUND, Value::Object(SolidColorBrush::from_string("#FFFF1493").expect("brush"))),
    ] {
        content.set_value(PropertyIndex(property), value).expect("Border property");
    }
    let scroll_viewer = ScrollViewer::create();
    ContentControl::set_content(&scroll_viewer, Value::Object(content)).expect("Content");
    let live = live(scroll_viewer).expect("live ScrollViewer");
    let scroll_viewer = &live.control;
    scroll_viewer.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(200.0)).expect("Width");
    scroll_viewer.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(200.0)).expect("Height");
    update_layout(&live.root).expect("layout");
    UIElement::add_handler(scroll_viewer, ScrollViewer::VIEW_CHANGED, record, std::ptr::null_mut(), None, false);

    assert_eq!(ScrollViewer::scrollable_height(scroll_viewer), 800.0);
    assert_eq!(
        scroll_viewer.get_value(PropertyIndex(PROP_SCROLLVIEWER_COMPUTEDVERTICALSCROLLBARVISIBILITY)),
        Value::Enum(0),
        "VerticalScrollBarVisibility=Visible shows the bar"
    );

    let event = uno_host::input_event::InputEvent::new(InputKind::PointerWheel, 1_000_000)
        .with_pointer(1, PointerDeviceKind::Mouse, 100.0, 100.0)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE)
        .with_wheel_delta(-120);
    window_input(&live.root, &event).expect("valid input event");

    let mut now = 0;
    for _ in 0..60 {
        now += 16_666_667;
        prepare_frame(&live.root, now).expect("frame");
        live._queue.pump(now).expect("pump");
        if !ScrollViewer::is_wheel_motion_running(scroll_viewer) && live._queue.next_wake() != Some(0) {
            break;
        }
    }
    assert!(!ScrollViewer::is_wheel_motion_running(scroll_viewer), "the wheel motion settles");
    assert_eq!(ScrollViewer::vertical_offset(scroll_viewer), 30.0);
    assert_eq!(CHANGES.with(|changes| changes.borrow().last().copied()), Some(false));
    let bar = Control::get_template_child(scroll_viewer, "VerticalScrollBar").expect("VerticalScrollBar");
    assert_eq!(RangeBase::value(&bar), 30.0, "Value is template-bound to VerticalOffset");
}


/// Ported from uno@2644c82a6f KeyboardAcceleratorTests.cs `ValidateKeyboardAcceleratorPlacementMode`:
/// AppBarButton, AppBarToggleButton and MenuFlyoutItem default to
/// `KeyboardAcceleratorPlacementMode.Hidden` (WinUI sets it in their default styles,
/// generic.xaml; the pinned Fluent styles carry the same setter).
#[test]
fn validate_keyboard_accelerator_placement_mode() {
    use uno_element::commands::{AppBarButton, AppBarToggleButton};
    use uno_meta::tables::PROP_UIELEMENT_KEYBOARDACCELERATORPLACEMENTMODE;
    let app_bar_button = AppBarButton::create();
    let app_bar_toggle_button = AppBarToggleButton::create();
    let menu_flyout_item = uno_element::MenuFlyoutItem::create();
    let (_queue, _root) =
        live_stack(&[app_bar_button.clone(), app_bar_toggle_button.clone(), menu_flyout_item.clone()]);
    for (name, element) in [
        ("AppBarButton", &app_bar_button),
        ("AppBarToggleButton", &app_bar_toggle_button),
        ("MenuFlyoutItem", &menu_flyout_item),
    ] {
        assert_eq!(
            element.get_value(PropertyIndex(PROP_UIELEMENT_KEYBOARDACCELERATORPLACEMENTMODE)),
            Value::Enum(1),
            "{name}: KeyboardAcceleratorPlacementMode.Hidden"
        );
    }
}

/// Ported from uno@2644c82a6f Given_CommandBar.cs `When_Expanded_Then_Collapsed_MoreButton_VerticalAlignment`:
/// with the real Fluent template, the More button is 48 tall and top-aligned while the bar is
/// closed, stretches to the 64px open bar while open, and returns when it closes.
#[test]
fn when_expanded_then_collapsed_more_button_vertical_alignment() {
    use uno_element::commands::{AppBarButton, CommandBar};
    use uno_element::DependencyObjectCollection;
    let bar = CommandBar::create();
    let primary = AppBarButton::create();
    primary.set_value(PropertyIndex(uno_meta::tables::PROP_CONTENTCONTROL_CONTENT), Value::Str("PrimaryCommand".into())).expect("Content");
    let secondary = AppBarButton::create();
    secondary.set_value(PropertyIndex(uno_meta::tables::PROP_CONTENTCONTROL_CONTENT), Value::Str("SecondaryCommand".into())).expect("Content");
    DependencyObjectCollection::append(&CommandBar::primary_commands(&bar), Value::Object(primary)).expect("primary");
    DependencyObjectCollection::append(&CommandBar::secondary_commands(&bar), Value::Object(secondary)).expect("secondary");
    let (queue, root) = live_stack(std::slice::from_ref(&bar));
    let more = Control::get_template_child(&bar, "MoreButton").expect("MoreButton");
    let alignment = || more.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT));
    assert_eq!(UIElement::render_size(&more).height, 48.0);
    assert_eq!(alignment(), Value::Enum(0), "Top");

    CommandBar::set_is_open(&bar, true).expect("IsOpen");
    update_layout(&root).expect("layout");
    assert_eq!(UIElement::render_size(&more).height, 64.0);
    assert_eq!(alignment(), Value::Enum(3), "Stretch");

    CommandBar::set_is_open(&bar, false).expect("IsOpen");
    // Upstream waits 1s for the closing transition; storyboard time comes from the time manager.
    for frame in 1..=10u64 {
        uno_anim::time_manager::tick(frame * 100_000_000);
        queue.pump(frame * 100_000_000).expect("pump");
        update_layout(&root).expect("layout");
    }
    assert_eq!(UIElement::render_size(&more).height, 48.0);
    assert_eq!(alignment(), Value::Enum(0), "Top");
}
