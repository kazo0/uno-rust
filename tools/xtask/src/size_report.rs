//! Internal dist comparison. Pass the map option to the final link only.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};
use uno_xamlc::theme::unit_name;

const RECORD: &str = "baseline/theme-size-09.json";

#[derive(Default)]
struct Bytes {
    data: u64,
    text: u64,
}

#[derive(Default)]
struct Map {
    rodata: u64,
    units: BTreeMap<String, Bytes>,
}

// Both Rust v0 and legacy mangling length-prefix the module. LLVM lld may
// instead print demangled symbols, including a crate disambiguator.
fn module(symbol: &str) -> Option<&str> {
    let (_, path) = symbol.split_once("uno_theme_fluent")?;
    if let Some((_, path)) = path.split_once("::compiled::") {
        return path.split_once("::").map(|(name, _)| name);
    }
    let path = path.strip_prefix("8compiled")?;
    let digits = path.find(|c: char| !c.is_ascii_digit())?;
    let len = path[..digits].parse::<usize>().ok()?;
    path[digits..].get(..len)
}

impl Map {
    fn add(&mut self, symbol: &str, size: u64, data: bool) {
        if let Some(name) = module(symbol) {
            let unit = self.units.entry(name.to_owned()).or_default();
            if data {
                unit.data += size;
            } else {
                unit.text += size;
            }
        }
    }
}

fn hex(s: &str) -> Option<u64> {
    u64::from_str_radix(s.trim_start_matches("0x").trim_end_matches('H'), 16).ok()
}

// LINK lists public and static symbols separately, without sizes. Merge both
// address tables, bound each span by its subsection and count aliases once.
fn msvc(map: &str) -> Map {
    let mut sections = Vec::new();
    let mut symbols = BTreeMap::new();
    for line in map.lines() {
        let mut fields = line.split_whitespace();
        let Some((segment, offset)) = fields.next().and_then(|s| s.split_once(':')) else {
            continue;
        };
        let (Some(offset), Some(name), Some(next)) = (hex(offset), fields.next(), fields.next())
        else {
            continue;
        };
        if name.ends_with('H') && next.starts_with('.') {
            if (next.starts_with(".rdata") || next.starts_with(".text"))
                && let Some(size) = hex(name)
            {
                sections.push((segment, offset, offset + size, next.starts_with(".rdata")));
            }
        } else if hex(next).is_some() {
            symbols.entry((segment, offset)).or_insert(name);
        }
    }
    let mut result = Map::default();
    for (segment, start, end, data) in sections {
        if data {
            result.rodata += end - start;
        }
        let mut next = end;
        for (&(_, offset), symbol) in symbols.range((segment, start)..(segment, end)).rev() {
            result.add(symbol, next - offset, data);
            next = offset;
        }
    }
    result
}

// GNU ld and lld both show the actual size for each input section. Use
// section rows rather than also counting the nested symbols a second time.
fn gnu(map: &str) -> Map {
    let map = map
        .split_once("Linker script and memory map")
        .map_or(map, |(_, body)| body);
    let mut result = Map::default();
    let mut wrapped = None;
    for line in map.lines() {
        let mut fields = line.split_whitespace();
        let Some(first) = fields.next() else { continue };
        let (name, size, output) = if first.starts_with("0x") {
            let Some(name) = wrapped.take() else { continue };
            (name, fields.next().and_then(hex), false)
        } else if first.starts_with('.') {
            let output = line.starts_with('.');
            if fields.next().is_none() {
                wrapped = Some(first);
                continue;
            }
            (first, fields.next().and_then(hex), output)
        } else {
            // lld: VMA LMA Size Align Out In Symbol
            if hex(first).is_none() {
                continue;
            }
            let size = fields.nth(1).and_then(hex);
            let Some(section) = fields.nth(1) else {
                continue;
            };
            match section.split_once(":(") {
                Some((_, input)) => (input.trim_end_matches(')'), size, false),
                None => (section, size, true),
            }
        };
        let Some(size) = size else { continue };
        let data = name == ".rodata" || name.starts_with(".rodata.");
        if output {
            if data {
                result.rodata += size;
            }
        } else if data || name.starts_with(".text.") {
            result.add(name, size, data);
        }
    }
    result
}

// Read only the generated string arrays. xtask must remain buildable before
// generation, and should not itself link all compiled theme builders.
fn paths(file: &Path, table: &str) -> Result<Vec<String>, String> {
    let source = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let entries = source
        .split_once(&format!("{table}: &[&str] = &["))
        .and_then(|(_, tail)| tail.split_once("];"))
        .ok_or_else(|| format!("missing generated {table}"))?
        .0;
    let paths = entries
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|line| {
            serde_json::from_str::<String>(line.trim_end_matches(',')).map_err(|e| e.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    if paths.is_empty() {
        return Err(format!("empty {table}"));
    }
    Ok(paths)
}

const MARKERS: [&str; 2] = [
    r#"<StaticResource x:Key="AccentButtonBackground" ResourceKey="AccentFillColorDefaultBrush""#,
    r#"<Style TargetType="Slider" BasedOn="{StaticResource DefaultSliderStyle}""#,
];

fn contains_corpus(bytes: &[u8]) -> bool {
    MARKERS
        .iter()
        .any(|s| bytes.windows(s.len()).any(|window| window == s.as_bytes()))
}

fn verify_markers(root: &Path) -> Result<(), String> {
    let corpus = uno_theme_fluent::corpus_table();
    let merged = uno_theme_fluent::lookup("Microsoft.UI.Xaml/Themes/themeresources.xaml")
        .ok_or("merged theme missing")?;
    for marker in MARKERS {
        if !merged.contains(marker)
            || !corpus.iter().any(|(path, file)| {
                path.starts_with("Uno.UI.FluentTheme/") && file.contains(marker)
            })
        {
            return Err(format!("stale theme marker {marker}"));
        }
    }
    for entry in fs::read_dir(root.join("apps/catalog/pages")).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|x| x == "xaml")
            && contains_corpus(&fs::read(&path).map_err(|e| e.to_string())?)
        {
            return Err(format!("theme marker also in {}", path.display()));
        }
    }
    Ok(())
}

fn measure(
    root: &Path,
    target: &str,
    feature: &str,
    paths: &[String],
    selected: &[String],
    check: bool,
) -> Result<Value, String> {
    let base = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |path| root.join(path));
    let dir = base.join("size-report").join(feature);
    let path = dir.join(if check {
        "catalog-check.map"
    } else {
        "catalog.map"
    });
    let windows = target.ends_with("-msvc");
    let flag = if windows { "/MAP:" } else { "-Wl,-Map=" };
    let status = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .args([
            "rustc",
            "--locked",
            "-p",
            "catalog",
            "--profile",
            "dist",
            "--features",
            feature,
            "--target-dir",
        ])
        .arg(&dir)
        .args(["--bin", "catalog", "--", "-C"])
        .arg(format!("link-arg={flag}{}", path.display()))
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("{feature} dist link failed: {status}"));
    }
    let raw = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&raw);
    let mut map = if windows { msvc(&text) } else { gnu(&text) };
    let binary = fs::read(
        dir.join("dist")
            .join(format!("catalog{}", std::env::consts::EXE_SUFFIX)),
    )
    .map_err(|e| e.to_string())?;
    if contains_corpus(&binary) {
        return Err(format!("{feature}: embedded Fluent corpus detected"));
    }
    let mut remaining = map.rodata;
    let mut units = Vec::new();
    for path in paths {
        let name = unit_name(path);
        let bytes = map.units.remove(&name).unwrap_or_default();
        let by_use = selected.contains(path);
        if by_use && bytes.data == 0 {
            return Err(format!("{feature}: no read-only data measured for {name}"));
        }
        remaining = remaining
            .checked_sub(bytes.data)
            .ok_or("overlapping map contributions")?;
        units.push(json!({"name":name, "path":path, "by_use":by_use, "rodata_bytes":bytes.data, "text_bytes":bytes.text}));
    }
    for (name, bytes) in map.units {
        if name.starts_with('p') && bytes.data > 0 {
            return Err(format!("{feature}: unexpected theme unit {name}"));
        }
    }
    println!(
        "size-report: {feature} {} bytes, {} units, {remaining} unattributed read-only bytes",
        binary.len(),
        units.len()
    );
    Ok(
        json!({"binary_bytes":binary.len(),"units":units,"unattributed_rodata_bytes":remaining,"corpus_xaml_present":false}),
    )
}

fn validate(record: &Value) -> Result<(), String> {
    if record["schema"] != 1
        || record["app"] != "catalog"
        || record["profile"] != "dist"
        || record["published_claim"] != false
        || record["phase1_baseline"] != "baseline/results.json"
    {
        return Err("invalid internal baseline provenance".into());
    }
    for key in ["by_use", "whole_theme"] {
        let units = record[key]["units"]
            .as_array()
            .ok_or("missing unit measurements")?;
        if units.is_empty()
            || units.iter().any(|unit| {
                unit["by_use"] == true && unit["rodata_bytes"].as_u64().unwrap_or_default() == 0
            })
        {
            return Err(format!("{key}: missing by-use data"));
        }
        if record[key]["corpus_xaml_present"] != false {
            return Err(format!("{key}: corpus XAML present or unverified"));
        }
    }
    let size = |key: &str| record[key]["binary_bytes"].as_u64().ok_or("invalid size");
    if size("by_use")? >= size("whole_theme")? {
        return Err("by-use catalog must be smaller than whole-theme".into());
    }
    Ok(())
}

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    let check = match args {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => return Err("usage: cargo xtask size-report [--check]".into()),
    };
    let target = super::host_triple()?;
    let rustc = Command::new("rustc")
        .arg("-V")
        .output()
        .map_err(|e| e.to_string())?;
    verify_markers(root)?;
    let selected = paths(
        &root.join("apps/catalog/src/generated/theme.rs"),
        "BY_USE_UNITS",
    )?;
    let all = paths(
        &root.join("crates/uno-theme-fluent/src/compiled/mod.rs"),
        "UNIT_PATHS",
    )?;
    let by_use = measure(root, &target, "compiled", &selected, &selected, check)?;
    let whole = measure(root, &target, "whole-theme", &all, &selected, check)?;
    let report = json!({
        "schema":1,"app":"catalog","profile":"dist","target":target,
        "rustc":String::from_utf8_lossy(&rustc.stdout).trim(),
        "by_use":by_use,"whole_theme":whole,"published_claim":false,
        "phase1_baseline":"baseline/results.json",
        "method":"Internal only. Dist executable file lengths. Attribute uno_theme_fluent::compiled::<unit> symbols in .text and .rdata/.rodata by LINK address spans to the next symbol or subsection end (includes padding), or GNU/lld input section sizes. Remaining read-only bytes include anonymous and non-theme data. Scan both images for two corpus-only XAML fragments."
    });
    validate(&report)?;
    let path = root.join(RECORD);
    if check {
        let saved: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        validate(&saved)?;
        for build in ["by_use", "whole_theme"] {
            let list = |r: &Value| {
                r[build]["units"].as_array().map(|rows| {
                    rows.iter()
                        .map(|u| json!([u["path"], u["name"], u["by_use"]]))
                        .collect::<Vec<_>>()
                })
            };
            if list(&saved) != list(&report) {
                return Err(format!("{build} units differ from {RECORD}"));
            }
        }
    } else {
        fs::write(path, format!("{report:#}\n")).map_err(|e| e.to_string())?;
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_marker_detects_a_leaked_corpus() {
        verify_markers(&super::super::workspace_root()).unwrap();
        assert!(!contains_corpus(b"AccentButtonBackground"));
        for marker in MARKERS {
            assert!(contains_corpus(format!("prefix{marker}suffix").as_bytes()));
        }
    }

    #[test]
    fn gate_rejects_ties_leaks_and_missing_data() {
        let build = json!({"units":[{"by_use":true,"rodata_bytes":1}],
            "binary_bytes":100, "corpus_xaml_present":false});
        let mut report = json!({"schema":1, "app":"catalog", "profile":"dist",
            "published_claim":false, "phase1_baseline":"baseline/results.json",
            "by_use":build, "whole_theme":build});
        assert!(validate(&report).is_err());
        report["whole_theme"]["binary_bytes"] = json!(101);
        validate(&report).unwrap();
        for key in ["by_use", "whole_theme"] {
            let mut bad = report.clone();
            bad[key]["corpus_xaml_present"] = json!(true);
            assert!(validate(&bad).is_err());
            let mut bad = report.clone();
            bad[key]["units"][0]["rodata_bytes"] = json!(0);
            assert!(validate(&bad).is_err());
        }
    }

    #[test]
    fn msvc_merges_static_and_public_addresses_and_bounds_sections() {
        let map = msvc(
            "
 0001:00000000 00000028H .text CODE
 0002:00000010 00000050H .rdata DATA
 0001:00000008 _RNvNtNtCs_16uno_theme_fluent8compiled7p01_foo5build 0000000140001008 f catalog.obj
 0002:00000040 anon.1 0000000140002040 catalog.obj
 Static symbols
 0002:00000018 _ZN16uno_theme_fluent8compiled7p01_foo4DATAE 0000000140002018 catalog.obj
 0002:00000018 alias 0000000140002018 catalog.obj",
        );
        assert_eq!(map.rodata, 80);
        assert_eq!(map.units["p01_foo"].data, 40);
        assert_eq!(map.units["p01_foo"].text, 32);
    }

    #[test]
    fn gnu_reads_wrapped_input_sections_and_ignores_discarded_data() {
        let map = gnu("
 .rodata._ZN16uno_theme_fluent8compiled7p01_foo4DATAE 0x0 0xff x.o
Linker script and memory map
.rodata 0x800 0x100
 .rodata._ZN16uno_theme_fluent8compiled7p01_foo4DATAE
           0x810 0x80 catalog.o
 .text._ZN16uno_theme_fluent8compiled7p01_foo5buildE 0x900 0x34 catalog.o");
        assert_eq!(map.rodata, 256);
        assert_eq!(map.units["p01_foo"].data, 128);
        assert_eq!(map.units["p01_foo"].text, 52);
    }

    #[test]
    fn lld_counts_input_once() {
        let map = gnu("
 100 100 200 8 .rodata
 110 110 40 8 catalog.o:(.rodata._RNvNtNtCs_16uno_theme_fluent8compiled7p01_foo4DATA)
 110 110 40 1 uno_theme_fluent::compiled::p01_foo::DATA
 600 600 25 8 catalog.o:(.text._RNvNtNtCs_16uno_theme_fluent8compiled7p01_foo5build)");
        assert_eq!(map.rodata, 512);
        assert_eq!(map.units["p01_foo"].data, 64);
        assert_eq!(map.units["p01_foo"].text, 37);
    }
}
