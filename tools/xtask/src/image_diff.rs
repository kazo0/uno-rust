//! `cargo xtask image-diff` (TOOL-06): compare a candidate render with a Uno-made reference.
//!
//! ```text
//! cargo xtask image-diff <candidate.png> <reference.png> [--out diff.png] [--policy file.toml] [--measure]
//! cargo xtask image-diff --all [--policy file.toml] [--measure]
//! cargo xtask image-diff --compare-dirs <candidates> <references> [--only=prefix] [--policy file.toml]
//! ```
//!
//! A pixel differs when any RGBA channel's absolute difference is strictly greater than
//! `channel_threshold` (T); the comparison fails when differing / compared pixels exceeds
//! `max_diff_fraction` (F). Both come from `image-diff-policy.toml` (D-12), or from `--policy file.toml`
//! in every mode; the result lines name the file. A GPU-backend capture is compared with `--policy image-diff-policy-gl.toml` (G-03-4).
//! A comparison whose exclusions leave no pixel to compare also fails.
//! The diff image is always
//! written: the reference in grey at half intensity, differing pixels pure red, excluded rects blue.
//! `--all` diffs every `tests/golden/*.png` against the `candidate` named in its provenance sidecar. A sidecar
//! without its picture fails.
//! A candidate that is missing, not a picture, or the reference itself fails, and the run goes on. So does
//! a candidate under `target/` that is older than `UNO_ORACLE_STARTED` (milliseconds since 1970); without
//! that variable one line says that the age was not checked. A candidate outside `target/` is a committed file:
//! its line says `not rendered in this run`, and the last line counts it apart.
//! In pair mode, a reference with a sibling sidecar (`<reference>.json`) keeps its exclusions.
//! Directory mode compares compiled renders with loader renders. It requires matching, nonempty
//! sets of PNG names and writes diffs separately from the Uno comparisons.
//!
//! Exit codes: 0 pass, 1 fail (differences, nothing compared, SIZE MISMATCH, missing provenance, and with
//! `--all` a missing reference, or a missing, old or identical candidate file), 3 usage or I/O error (with `--all` also a broken reference or sidecar).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const POLICY_FILE: &str = "image-diff-policy.toml";
const GOLDEN_DIR: &str = "tests/golden";
/// Start of the run in milliseconds since 1970; CI sets it before the first render.
const STARTED_VAR: &str = "UNO_ORACLE_STARTED";
/// Largest accepted side, checked before allocating (T-01-26).
const MAX_SIDE: u32 = 8192;
/// Every sidecar must carry these (D-11 provenance); `--all` exits 1 naming the first missing one.
pub const PROVENANCE_KEYS: [&str; 12] = [
    "scene",
    "candidate",
    "host",
    "backend",
    "scale",
    "dpi",
    "theme",
    "fonts",
    "uno_sha",
    "skiasharp",
    "os",
    "cpu",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Policy {
    pub channel_threshold: u8,
    pub max_diff_fraction: f64,
}

/// A policy and the name of its file, for the result lines.
struct PolicyFile {
    name: String,
    policy: Policy,
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Device-pixel rectangle `[left, top, right)` x `[top, bottom)` skipped by the comparison.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl Rect {
    fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[derive(Debug, PartialEq)]
pub struct Outcome {
    pub differing: u64,
    pub compared: u64,
    pub pass: bool,
}

impl Outcome {
    fn percent(&self) -> f64 {
        if self.compared == 0 {
            0.0
        } else {
            self.differing as f64 * 100.0 / self.compared as f64
        }
    }
}

/// Where the lines of a run go: stdout, or a list in the tests.
type Print<'a> = &'a mut dyn FnMut(String);

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    let started = std::env::var_os(STARTED_VAR).map(|v| v.to_string_lossy().into_owned());
    run_with(args, root, started.as_deref(), &mut |line| {
        println!("{line}")
    })
}

fn run_with(
    args: &[String],
    root: &Path,
    started: Option<&str>,
    print: Print,
) -> Result<ExitCode, String> {
    let (mut pos, mut out, mut measure_flag, mut policy_file) = (Vec::new(), None, false, None);
    let dirs = args.first().is_some_and(|a| a == "--compare-dirs");
    let every = args.first().is_some_and(|a| a == "--all");
    let mut prefix = "";
    let mut it = args[usize::from(dirs || every)..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" if !dirs && !every => {
                out = Some(PathBuf::from(it.next().ok_or("`--out` needs a value")?))
            }
            "--policy" => {
                policy_file = Some(PathBuf::from(it.next().ok_or("`--policy` needs a value")?))
            }
            "--measure" if !dirs => measure_flag = true,
            s if dirs && s.starts_with("--only=") => {
                prefix = &s["--only=".len()..];
                if prefix.is_empty() || prefix.contains(['/', '\\', ':']) {
                    return Err("`--only=` needs a file name prefix".into());
                }
            }
            s if every || s.starts_with("--") => return Err(format!("unknown argument `{s}`")),
            s => pos.push(PathBuf::from(s)),
        }
    }
    let policy =
        &load_policy_file(&root.join(policy_file.unwrap_or_else(|| PathBuf::from(POLICY_FILE))))?;
    if every {
        let started = started
            .map(|s| {
                s.parse::<u64>()
                    .map_err(|_| format!("{STARTED_VAR} `{s}` is not a number of milliseconds"))
            })
            .transpose()?;
        return all(root, policy, measure_flag, started, print);
    }
    let [cand, reference] = pos.as_slice() else {
        return Err("usage: cargo xtask image-diff <candidate.png> <reference.png> [--out diff.png] [--policy file.toml] [--measure] | --all [--policy file.toml] [--measure] | --compare-dirs <candidates> <references> [--only=prefix] [--policy file.toml]".into());
    };
    let (cand, reference) = (root.join(cand), root.join(reference));
    if dirs {
        return compare_dirs(root, &cand, &reference, prefix, policy, print);
    }
    let out = out
        .map(|o| root.join(o))
        .unwrap_or_else(|| default_diff_path(root, &reference));
    Ok(
        if compare_files(&cand, &reference, policy, &out, measure_flag, print)? {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        },
    )
}

fn png_names(dir: &Path, prefix: &str) -> Result<BTreeSet<String>, String> {
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|e| format!("invalid file name {e:?}"))?;
        if name.starts_with(prefix) && name.ends_with(".png") && entry.path().is_file() {
            names.insert(name);
        }
    }
    Ok(names)
}

fn compare_dirs(
    root: &Path,
    cand: &Path,
    refs: &Path,
    prefix: &str,
    policy: &PolicyFile,
    print: Print,
) -> Result<ExitCode, String> {
    if !cand.is_dir() || !refs.is_dir() || cand.canonicalize().ok() == refs.canonicalize().ok() {
        print(format!(
            "IMAGE-DIFF need two distinct directories: {} {} RESULT=FAIL",
            cand.display(),
            refs.display()
        ));
        return Ok(ExitCode::FAILURE);
    }
    let candidates = png_names(cand, prefix)?;
    let references = png_names(refs, prefix)?;
    if candidates.is_empty() && references.is_empty() {
        print(format!(
            "IMAGE-DIFF no matches for {prefix}*.png RESULT=FAIL"
        ));
        return Ok(ExitCode::FAILURE);
    }
    let output = root.join("target/image-diff-compiled");
    let mut pass = true;
    for name in candidates.union(&references) {
        if !candidates.contains(name) || !references.contains(name) {
            let missing = if candidates.contains(name) {
                "reference"
            } else {
                "candidate"
            };
            print(format!("IMAGE-DIFF {name} missing {missing} RESULT=FAIL"));
            pass = false;
            continue;
        }
        let out = output.join(name).with_extension("diff.png");
        pass &= compare_files(
            &cand.join(name),
            &refs.join(name),
            policy,
            &out,
            false,
            print,
        )?;
    }
    Ok(if pass {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn compare_files(
    cand: &Path,
    reference: &Path,
    policy: &PolicyFile,
    out: &Path,
    measure_flag: bool,
    print: Print,
) -> Result<bool, String> {
    let c = decode(cand)?;
    let r = decode(reference)?;
    // A golden's documented exclusions apply whichever candidate it is compared with (a live-host
    // capture as well as the headless one); a reference without a sidecar has none.
    let exclude = std::fs::read_to_string(reference.with_extension("json"))
        .ok()
        .map(|text| check_sidecar(&text).map(|side| side.exclude))
        .transpose()
        .map_err(|e| format!("{}: {e}", reference.with_extension("json").display()))?
        .unwrap_or_default();
    if measure_flag && let Some(text) = measure(&c, &r, &exclude) {
        print(text.trim_end().into());
    }
    let (pass, line) = diff_pair(cand, &c, reference, &r, &exclude, policy, out)?;
    print(line);
    Ok(pass)
}

fn default_diff_path(root: &Path, reference: &Path) -> PathBuf {
    let stem = reference
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".into());
    root.join("target/image-diff")
        .join(format!("{stem}.diff.png"))
}

/// Diffs one pair, writes the diff image and returns the summary line. `false` on FAIL or SIZE MISMATCH.
fn diff_pair(
    cand_path: &Path,
    c: &Image,
    ref_path: &Path,
    r: &Image,
    exclude: &[Rect],
    policy: &PolicyFile,
    out: &Path,
) -> Result<(bool, String), String> {
    let names = format!("cand={} ref={}", cand_path.display(), ref_path.display());
    let PolicyFile { name, policy } = policy;
    let Some((outcome, diff)) = compare(c, r, exclude, *policy) else {
        let line = format!(
            "IMAGE-DIFF {names} SIZE MISMATCH candidate {}x{} reference {}x{} policy={name} RESULT=FAIL",
            c.width, c.height, r.width, r.height
        );
        return Ok((false, line));
    };
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    encode(out, r.width, r.height, &diff)?;
    if outcome.compared == 0 {
        let line = format!(
            "IMAGE-DIFF {names} every pixel is excluded, nothing was compared policy={name} RESULT=FAIL diff={}",
            out.display()
        );
        return Ok((false, line));
    }
    let line = format!(
        "IMAGE-DIFF {names} differing={}/{} ({:.4}%) T={} F={} policy={name} RESULT={} diff={}",
        outcome.differing,
        outcome.compared,
        outcome.percent(),
        policy.channel_threshold,
        policy.max_diff_fraction,
        if outcome.pass { "PASS" } else { "FAIL" },
        out.display()
    );
    Ok((outcome.pass, line))
}

/// Compares two RGBA8 images. `None` when the dimensions differ. Returns the outcome and the diff image.
pub fn compare(
    c: &Image,
    r: &Image,
    exclude: &[Rect],
    policy: Policy,
) -> Option<(Outcome, Vec<u8>)> {
    if c.width != r.width || c.height != r.height {
        return None;
    }
    let (mut differing, mut compared) = (0u64, 0u64);
    let mut diff = Vec::with_capacity(r.rgba.len());
    for (i, (pc, pr)) in c
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(r.rgba.as_chunks::<4>().0)
        .enumerate()
    {
        let (x, y) = (i as u32 % r.width, i as u32 / r.width);
        let grey =
            ((pr[0] as u32 * 54 + pr[1] as u32 * 183 + pr[2] as u32 * 19) >> 8) as u8 / 2 + 64;
        if exclude.iter().any(|e| e.contains(x, y)) {
            diff.extend_from_slice(&[0, 0, grey, 255]);
            continue;
        }
        compared += 1;
        if max_channel_delta(pc, pr) > policy.channel_threshold {
            differing += 1;
            diff.extend_from_slice(&[255, 0, 0, 255]);
        } else {
            diff.extend_from_slice(&[grey, grey, grey, 255]);
        }
    }
    let pass = compared > 0 && (differing as f64 / compared as f64) <= policy.max_diff_fraction;
    Some((
        Outcome {
            differing,
            compared,
            pass,
        },
        diff,
    ))
}

fn max_channel_delta(a: &[u8], b: &[u8]) -> u8 {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

/// Noise measurement for freezing the policy: histogram of the per-pixel max channel delta and the
/// differing fraction at T = 0..=16. `None` on a size mismatch.
pub fn measure(c: &Image, r: &Image, exclude: &[Rect]) -> Option<String> {
    if c.width != r.width || c.height != r.height {
        return None;
    }
    let mut hist = [0u64; 256];
    let mut compared = 0u64;
    for (i, (pc, pr)) in c
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(r.rgba.as_chunks::<4>().0)
        .enumerate()
    {
        let (x, y) = (i as u32 % r.width, i as u32 / r.width);
        if exclude.iter().any(|e| e.contains(x, y)) {
            continue;
        }
        compared += 1;
        hist[max_channel_delta(pc, pr) as usize] += 1;
    }
    let mut s =
        format!("MEASURE compared={compared}\nMEASURE histogram (max channel delta: pixels):");
    for (d, n) in hist.iter().enumerate().filter(|(_, n)| **n > 0) {
        s += &format!(" {d}:{n}");
    }
    s += "\n";
    for t in 0..=16usize {
        let over: u64 = hist[t + 1..].iter().sum();
        s += &format!(
            "MEASURE T={t} differing={over} fraction={:.6}\n",
            over as f64 / compared.max(1) as f64
        );
    }
    Some(s)
}

fn all(
    root: &Path,
    policy: &PolicyFile,
    measure_flag: bool,
    started: Option<u64>,
    print: Print,
) -> Result<ExitCode, String> {
    let dir = root.join(GOLDEN_DIR);
    // A picture or its sidecar is enough to name a reference, so one that is lost is not left out.
    let goldens: BTreeSet<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "png" || x == "json"))
        .map(|p| p.with_extension("png"))
        .collect();
    if goldens.is_empty() {
        print(format!(
            "image-diff --all: no goldens in {GOLDEN_DIR}; refusing to pass"
        ));
        return Ok(ExitCode::from(1));
    }
    if started.is_none() {
        print(format!(
            "image-diff --all: {STARTED_VAR} is not set, the age of the candidates was not checked"
        ));
    }
    let mut failed = 0;
    // Compared with a committed file, which says nothing about the current code: all, and those that failed.
    let (mut stored, mut stored_failed) = (0, 0);
    for reference in &goldens {
        if !reference.is_file() {
            print(format!(
                "IMAGE-DIFF ref={} REFERENCE missing policy={} RESULT=FAIL",
                reference.display(),
                policy.name
            ));
            failed += 1;
            continue;
        }
        let r = decode(reference)?;
        let sidecar = reference.with_extension("json");
        let text = std::fs::read_to_string(&sidecar);
        if let Ok(text) = &text {
            Json::parse(text).map_err(|e| format!("{}: {e}", sidecar.display()))?;
        }
        let checked = text
            .map_err(|e| format!("missing sidecar {}: {e}", sidecar.display()))
            .and_then(|text| {
                check_sidecar(&text).map_err(|e| format!("{}: {e}", sidecar.display()))
            });
        let side = match checked {
            Ok(s) => s,
            Err(e) => {
                print(format!(
                    "IMAGE-DIFF ref={} PROVENANCE {e} policy={} RESULT=FAIL",
                    reference.display(),
                    policy.name
                ));
                failed += 1;
                continue;
            }
        };
        let cand = root.join(&side.candidate);
        let c = match decode_candidate(root, &cand, reference, started) {
            Ok(c) => c,
            Err(e) => {
                print(format!(
                    "IMAGE-DIFF ref={} CANDIDATE {e} policy={} RESULT=FAIL",
                    reference.display(),
                    policy.name
                ));
                failed += 1;
                continue;
            }
        };
        if measure_flag && let Some(text) = measure(&c, &r, &side.exclude) {
            print(text.trim_end().into());
        }
        let (pass, line) = diff_pair(
            &cand,
            &c,
            reference,
            &r,
            &side.exclude,
            policy,
            &default_diff_path(root, reference),
        )?;
        if cand.canonicalize().is_ok_and(|path| in_target(root, &path)) {
            print(line);
            failed += usize::from(!pass);
        } else {
            print(format!("{line} (not rendered in this run)"));
            stored += 1;
            stored_failed += usize::from(!pass);
        }
    }
    let mut last = format!(
        "image-diff --all: {} golden(s), {failed} failed",
        goldens.len() - stored
    );
    if stored > 0 {
        last += &format!("; {stored} more not rendered in this run, {stored_failed} failed");
    }
    print(last);
    Ok(if failed + stored_failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// Whether the canonical `path` is under `target/`, where a run renders its candidates.
fn in_target(root: &Path, path: &Path) -> bool {
    root.join("target")
        .canonicalize()
        .is_ok_and(|target| path.starts_with(target))
}

/// Reads a candidate of `--all`. An error is a FAIL of this candidate: it is missing, not a picture, the
/// reference itself, or a file under `target/` from before the start of the run. The time of a file outside
/// `target/` is not checked, because a checkout sets it.
fn decode_candidate(
    root: &Path,
    cand: &Path,
    reference: &Path,
    started: Option<u64>,
) -> Result<Image, String> {
    let io = |e: std::io::Error| format!("{}: {e}", cand.display());
    let path = cand.canonicalize().map_err(io)?;
    if reference.canonicalize().is_ok_and(|r| r == path) {
        return Err(format!("{} is the reference itself", cand.display()));
    }
    if let Some(started) = started.filter(|_| in_target(root, &path)) {
        let time = path.metadata().and_then(|m| m.modified()).map_err(io)?;
        let time = time
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        if time < u128::from(started) {
            return Err(format!(
                "{} is an old picture: written at {time}, the run started at {started}",
                cand.display()
            ));
        }
    }
    decode(cand)
}

#[derive(Debug)]
pub struct Sidecar {
    pub candidate: String,
    pub exclude: Vec<Rect>,
}

/// Validates provenance and extracts what the diff needs. Errors name the missing or malformed key.
pub fn check_sidecar(text: &str) -> Result<Sidecar, String> {
    let json = Json::parse(text)?;
    let Json::Object(map) = &json else {
        return Err("sidecar is not a JSON object".into());
    };
    let get = |k: &str| map.iter().find(|(key, _)| key == k).map(|(_, v)| v);
    for key in PROVENANCE_KEYS {
        match get(key) {
            None | Some(Json::Null) => return Err(format!("missing provenance key `{key}`")),
            Some(Json::Str(s)) if s.is_empty() => {
                return Err(format!("empty provenance key `{key}`"));
            }
            _ => {}
        }
    }
    let Some(Json::Arr(fonts)) = get("fonts") else {
        return Err("`fonts` must be an array".into());
    };
    for f in fonts {
        let Json::Object(f) = f else {
            return Err("`fonts` entries must be objects".into());
        };
        for k in ["file", "sha256"] {
            if !f
                .iter()
                .any(|(key, v)| key == k && matches!(v, Json::Str(s) if !s.is_empty()))
            {
                return Err(format!("missing provenance key `fonts[].{k}`"));
            }
        }
    }
    let Some(Json::Str(candidate)) = get("candidate") else {
        return Err("`candidate` must be a string".into());
    };
    let mut exclude = Vec::new();
    if let Some(Json::Arr(items)) = get("exclude") {
        for item in items {
            let Json::Object(e) = item else {
                return Err("`exclude` entries must be objects".into());
            };
            let field = |k: &str| e.iter().find(|(key, _)| key == k).map(|(_, v)| v);
            if !matches!(field("reason"), Some(Json::Str(s)) if !s.is_empty()) {
                return Err("`exclude` entry needs a `reason`".into());
            }
            let Some(Json::Arr(r)) = field("rect") else {
                return Err("`exclude` entry needs `rect: [l, t, r, b]`".into());
            };
            let n: Vec<u32> = r
                .iter()
                .filter_map(|v| {
                    if let Json::Num(n) = v {
                        Some(*n as u32)
                    } else {
                        None
                    }
                })
                .collect();
            let [left, top, right, bottom] = n[..] else {
                return Err("`exclude.rect` must be four numbers".into());
            };
            exclude.push(Rect {
                left,
                top,
                right,
                bottom,
            });
        }
    }
    Ok(Sidecar {
        candidate: candidate.clone(),
        exclude,
    })
}

/// Reads and parses one policy file; errors name the file actually read.
fn load_policy_file(path: &Path) -> Result<PolicyFile, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let policy = load_policy(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.file_name().unwrap_or(path.as_os_str());
    Ok(PolicyFile {
        name: name.to_string_lossy().into_owned(),
        policy,
    })
}

/// Reads `channel_threshold` and `max_diff_fraction` (flat `key = value` lines, `#` comments).
pub fn load_policy(text: &str) -> Result<Policy, String> {
    let (mut t, mut f) = (None, None);
    for line in text.lines() {
        let line = line.split('#').next().unwrap().trim();
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "channel_threshold" => {
                    t =
                        Some(v.trim().parse::<u8>().map_err(|_| {
                            format!("channel_threshold `{}` is not 0..255", v.trim())
                        })?)
                }
                "max_diff_fraction" => {
                    f =
                        Some(v.trim().parse::<f64>().map_err(|_| {
                            format!("max_diff_fraction `{}` is not a number", v.trim())
                        })?)
                }
                _ => {}
            }
        }
    }
    match (t, f) {
        (Some(channel_threshold), Some(max_diff_fraction))
            if (0.0..=1.0).contains(&max_diff_fraction) =>
        {
            Ok(Policy {
                channel_threshold,
                max_diff_fraction,
            })
        }
        _ => Err(
            "policy file needs channel_threshold (0..255) and max_diff_fraction (0..1)".into(),
        ),
    }
}

pub fn decode(path: &Path) -> Result<Image, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode_bytes(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn decode_bytes(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!("{width}x{height} exceeds {MAX_SIDE}x{MAX_SIDE}"));
    }
    let mut buf = vec![0; reader.output_buffer_size().ok_or("PNG too large")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let px = (width * height) as usize;
    let rgba = match frame.color_type {
        png::ColorType::Rgba => buf[..px * 4].to_vec(),
        png::ColorType::Rgb => buf[..px * 3]
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf[..px * 2]
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => buf[..px].iter().flat_map(|&g| [g, g, g, 255]).collect(),
        other => return Err(format!("unsupported PNG colour type {other:?}")),
    };
    Ok(Image {
        width,
        height,
        rgba,
    })
}

fn encode(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc
        .write_header()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    w.write_image_data(rgba)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Just enough JSON for the sidecar: objects keep key order, numbers are f64, no escapes beyond `\"`, `\\`, `\/`, `\n`.
#[derive(Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn parse(text: &str) -> Result<Json, String> {
        let mut p = Parser {
            s: text.as_bytes(),
            i: 0,
        };
        let v = p.value()?;
        p.ws();
        if p.i != p.s.len() {
            return Err(format!("sidecar: trailing data at byte {}", p.i));
        }
        Ok(v)
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }
    fn err<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("sidecar: {what} at byte {}", self.i))
    }
    fn eat(&mut self, c: u8) -> Result<(), String> {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            Ok(())
        } else {
            self.err(&format!("expected `{}`", c as char))
        }
    }
    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.s.get(self.i) {
            Some(b'{') => {
                self.i += 1;
                let mut items = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Json::Object(items));
                }
                loop {
                    self.ws();
                    let Json::Str(k) = self.value()? else {
                        return self.err("expected key");
                    };
                    self.eat(b':')?;
                    items.push((k, self.value()?));
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Json::Object(items));
                        }
                        _ => return self.err("expected `,` or `}`"),
                    }
                }
            }
            Some(b'[') => {
                self.i += 1;
                let mut items = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Json::Arr(items));
                }
                loop {
                    items.push(self.value()?);
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Json::Arr(items));
                        }
                        _ => return self.err("expected `,` or `]`"),
                    }
                }
            }
            Some(b'"') => {
                self.i += 1;
                let mut out = Vec::new();
                loop {
                    match self.s.get(self.i) {
                        None => return self.err("unterminated string"),
                        Some(b'"') => break,
                        Some(b'\\') => {
                            self.i += 1;
                            out.push(match self.s.get(self.i) {
                                Some(b'n') => b'\n',
                                Some(b't') => b'\t',
                                Some(b'r') => b'\r',
                                Some(&c @ (b'"' | b'\\' | b'/')) => c,
                                Some(b'u') => {
                                    // \uXXXX (BMP only; the sidecar writer escapes e.g. `'` as \u0027).
                                    let ch = self
                                        .s
                                        .get(self.i + 1..self.i + 5)
                                        .and_then(|h| {
                                            u32::from_str_radix(std::str::from_utf8(h).ok()?, 16)
                                                .ok()
                                        })
                                        .and_then(char::from_u32);
                                    let Some(ch) = ch else {
                                        return self.err("bad \\u escape");
                                    };
                                    self.i += 4;
                                    out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                                    self.i += 1;
                                    continue;
                                }
                                _ => return self.err("unsupported escape"),
                            });
                        }
                        Some(&c) => out.push(c),
                    }
                    self.i += 1;
                }
                self.i += 1;
                String::from_utf8(out)
                    .map(Json::Str)
                    .map_err(|_| "sidecar: invalid UTF-8".into())
            }
            Some(b't') if self.s[self.i..].starts_with(b"true") => {
                self.i += 4;
                Ok(Json::Bool(true))
            }
            Some(b'f') if self.s[self.i..].starts_with(b"false") => {
                self.i += 5;
                Ok(Json::Bool(false))
            }
            Some(b'n') if self.s[self.i..].starts_with(b"null") => {
                self.i += 4;
                Ok(Json::Null)
            }
            Some(_) => {
                let start = self.i;
                while self
                    .s
                    .get(self.i)
                    .is_some_and(|c| matches!(c, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'))
                {
                    self.i += 1;
                }
                std::str::from_utf8(&self.s[start..self.i])
                    .ok()
                    .and_then(|n| n.parse().ok())
                    .map(Json::Num)
                    .map_or_else(|| self.err("expected a value"), Ok)
            }
            None => self.err("unexpected end"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `all` and `diff_pair` in the form that the older tests call.
    fn all(root: &Path, policy: Policy, measure: bool) -> Result<ExitCode, String> {
        super::all(root, &named(policy), measure, None, &mut |_| {})
    }

    fn named(policy: Policy) -> PolicyFile {
        PolicyFile {
            name: "test.toml".into(),
            policy,
        }
    }

    fn diff_pair(
        cand_path: &Path,
        c: &Image,
        ref_path: &Path,
        r: &Image,
        exclude: &[Rect],
        policy: Policy,
        out: &Path,
    ) -> Result<bool, String> {
        super::diff_pair(cand_path, c, ref_path, r, exclude, &named(policy), out)
            .map(|(pass, _)| pass)
    }

    const P: Policy = Policy {
        channel_threshold: 8,
        max_diff_fraction: 0.001,
    };

    fn img(w: u32, h: u32) -> Image {
        Image {
            width: w,
            height: h,
            rgba: vec![200; (w * h * 4) as usize],
        }
    }

    #[test]
    fn image_diff_identical_passes_with_zero_differing() {
        let (a, b) = (img(100, 100), img(100, 100));
        let (o, diff) = compare(&a, &b, &[], P).unwrap();
        assert_eq!(
            o,
            Outcome {
                differing: 0,
                compared: 10_000,
                pass: true
            }
        );
        assert_eq!(diff.len(), 100 * 100 * 4);
        assert!(
            diff.as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] == p[1] && p[1] == p[2]),
            "no red pixels"
        );
    }

    #[test]
    fn image_diff_one_pixel_by_255_is_under_the_cap() {
        let (mut c, mut r) = (img(100, 100), img(100, 100));
        c.rgba[4 * 50 + 1] = 0;
        r.rgba[4 * 50 + 1] = 255;
        let (o, diff) = compare(&c, &r, &[], P).unwrap();
        assert_eq!(o.differing, 1);
        assert!((o.percent() - 0.01).abs() < 1e-9);
        assert!(o.pass);
        assert_eq!(&diff[4 * 50..4 * 50 + 4], &[255, 0, 0, 255]);
    }

    #[test]
    fn image_diff_one_percent_over_threshold_fails() {
        let (mut a, b) = (img(100, 100), img(100, 100));
        for i in 0..100 {
            a.rgba[i * 4] = 0;
        }
        let (o, _) = compare(&a, &b, &[], P).unwrap();
        assert_eq!(o.differing, 100);
        assert!(!o.pass);
    }

    #[test]
    fn image_diff_delta_of_exactly_t_is_not_counted() {
        let (mut a, b) = (img(10, 10), img(10, 10));
        a.rgba.fill(200 + P.channel_threshold);
        let (o, _) = compare(&a, &b, &[], P).unwrap();
        assert_eq!(o.differing, 0);
        a.rgba[0] += 1;
        assert_eq!(compare(&a, &b, &[], P).unwrap().0.differing, 1);
    }

    #[test]
    fn image_diff_size_mismatch_is_reported() {
        assert!(compare(&img(10, 10), &img(10, 11), &[], P).is_none());
        let dir = std::env::temp_dir().join(format!("xtask-size-mismatch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ok = diff_pair(
            &dir.join("c.png"),
            &img(10, 10),
            &dir.join("r.png"),
            &img(10, 11),
            &[],
            P,
            &dir.join("d.png"),
        )
        .unwrap();
        assert!(!ok, "SIZE MISMATCH must fail");
    }

    #[test]
    fn image_diff_excluded_rects_are_skipped() {
        let (mut a, b) = (img(10, 10), img(10, 10));
        a.rgba[(4 * (2 * 10 + 3)) as usize] = 0; // (3, 2)
        let ex = [Rect {
            left: 3,
            top: 2,
            right: 4,
            bottom: 3,
        }];
        let (o, diff) = compare(
            &a,
            &b,
            &ex,
            Policy {
                channel_threshold: 8,
                max_diff_fraction: 0.0,
            },
        )
        .unwrap();
        assert_eq!(
            o,
            Outcome {
                differing: 0,
                compared: 99,
                pass: true
            }
        );
        assert_eq!(diff[4 * 23], 0, "excluded pixel is drawn blue");
    }

    #[test]
    fn image_diff_fails_when_every_pixel_is_excluded() {
        let image = img(10, 10);
        let whole = |bottom| {
            [Rect {
                left: 0,
                top: 0,
                right: 10,
                bottom,
            }]
        };
        let outcome = |bottom| compare(&image, &image, &whole(bottom), P).unwrap().0;
        assert_eq!(
            outcome(10),
            Outcome {
                differing: 0,
                compared: 0,
                pass: false
            }
        );
        assert!(outcome(9).pass, "one compared row is a comparison");
    }

    #[test]
    fn image_diff_png_round_trip_and_measure() {
        let dir = std::env::temp_dir().join(format!("xtask-png-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = img(4, 3);
        a.rgba[5] = 205; // delta 5
        let p = dir.join("a.png");
        encode(&p, 4, 3, &a.rgba).unwrap();
        let back = decode(&p).unwrap();
        assert_eq!((back.width, back.height), (4, 3));
        assert_eq!(back.rgba, a.rgba);
        let m = measure(&back, &img(4, 3), &[]).unwrap();
        assert!(m.contains("MEASURE T=0 differing=1"), "{m}");
        assert!(m.contains("MEASURE T=5 differing=0"), "{m}");
    }

    #[test]
    fn image_diff_policy_parses_and_rejects() {
        assert_eq!(
            load_policy("# c\nchannel_threshold = 8 # x\nmax_diff_fraction = 0.001\n"),
            Ok(P)
        );
        assert!(load_policy("channel_threshold = 300\nmax_diff_fraction = 0.1\n").is_err());
        assert!(load_policy("channel_threshold = 8\n").is_err());
    }

    #[test]
    fn image_diff_dirs_require_nonempty_matching_sets_and_passing_pairs() {
        let root = std::env::temp_dir().join(format!("xtask-dirs-{}", std::process::id()));
        let (cand, refs) = (root.join("cand"), root.join("refs"));
        std::fs::create_dir_all(&cand).unwrap();
        std::fs::create_dir_all(&refs).unwrap();
        std::fs::write(
            root.join(POLICY_FILE),
            include_str!("../../../image-diff-policy.toml"),
        )
        .unwrap();
        std::fs::write(
            root.join("gl.toml"),
            include_str!("../../../image-diff-policy-gl.toml"),
        )
        .unwrap();
        let check = |extra: &[&str]| {
            let args: Vec<_> = ["--compare-dirs", "cand", "refs"]
                .iter()
                .chain(extra)
                .map(|s| s.to_string())
                .collect();
            run(&args, &root)
        };
        let mut pixel = img(1, 1);
        let write = |dir: &Path, name: &str, image: &Image| {
            encode(&dir.join(name), 1, 1, &image.rgba).unwrap();
        };
        write(&cand, "a.png", &pixel);
        write(&refs, "a.png", &pixel);
        assert_eq!(check(&[]).unwrap(), ExitCode::SUCCESS);
        assert!(root.join("target/image-diff-compiled/a.diff.png").is_file());
        let fail = ExitCode::from(1);
        assert_eq!(check(&["--only=absent"]).unwrap(), fail);
        assert!(check(&["--only=dir/a"]).is_err());
        assert!(check(&["--only=dir\\a"]).is_err());
        assert!(check(&["--only", "a"]).is_err());
        write(&cand, "b.png", &pixel);
        assert_eq!(check(&[]).unwrap(), fail, "missing reference");
        assert_eq!(check(&["--only=a"]).unwrap(), ExitCode::SUCCESS);
        pixel.rgba[0] += 5;
        write(&refs, "b.png", &pixel);
        assert_eq!(check(&[]).unwrap(), fail, "one pixel above CPU tolerance");
        assert_eq!(
            check(&["--only=b", "--policy", "gl.toml"]).unwrap(),
            ExitCode::SUCCESS
        );
        write(&cand, "b.png", &pixel);
        write(&refs, "c.png", &pixel);
        assert_eq!(check(&[]).unwrap(), fail, "missing candidate");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_policy_flag_selects_the_file() {
        let root = std::env::temp_dir().join(format!("xtask-policy-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join(POLICY_FILE),
            "channel_threshold = 0\nmax_diff_fraction = 0\n",
        )
        .unwrap();
        std::fs::write(
            root.join("loose.toml"),
            "channel_threshold = 255\nmax_diff_fraction = 1.0\n",
        )
        .unwrap();
        let (mut c, r) = (img(4, 4), img(4, 4));
        c.rgba.fill(0);
        encode(&root.join("c.png"), 4, 4, &c.rgba).unwrap();
        encode(&root.join("r.png"), 4, 4, &r.rgba).unwrap();
        let args = |extra: &[&str]| -> Vec<String> {
            ["c.png", "r.png"]
                .iter()
                .chain(extra)
                .map(|s| s.to_string())
                .collect()
        };
        assert_eq!(
            run(&args(&["--policy", "loose.toml"]), &root).unwrap(),
            ExitCode::SUCCESS
        );
        assert_eq!(run(&args(&[]), &root).unwrap(), ExitCode::from(1));
    }

    const SIDECAR: &str = r#"{
  "scene": "spikes/s01-skia-capi/SCENE.md",
  "candidate": "spikes/s01-skia-capi/evidence/scene.png",
  "host": "uno-headless", "backend": "skia-software", "scale": 1, "dpi": 96, "theme": "Light",
  "fonts": [{ "file": "spikes/s01-skia-capi/assets/OpenSans-Regular.ttf", "sha256": "6530" }],
  "uno_sha": "2644c82a6f", "skiasharp": "4.158.1", "os": "Windows", "cpu": "x64",
  "exclude": [{ "cell": 46, "rect": [648, 648, 776, 776], "reason": "C-API-only probe, Uno\u0027s session" }]
}"#;

    #[test]
    fn image_diff_sidecar_with_full_provenance_is_accepted() {
        let s = check_sidecar(SIDECAR).unwrap();
        assert_eq!(s.candidate, "spikes/s01-skia-capi/evidence/scene.png");
        assert_eq!(
            s.exclude,
            vec![Rect {
                left: 648,
                top: 648,
                right: 776,
                bottom: 776
            }]
        );
    }

    #[test]
    fn image_diff_sidecar_missing_fonts_fails() {
        let without = SIDECAR.replace(r#""fonts": [{ "file": "spikes/s01-skia-capi/assets/OpenSans-Regular.ttf", "sha256": "6530" }],"#, "");
        assert_ne!(without, SIDECAR);
        let e = check_sidecar(&without).unwrap_err();
        assert!(e.contains("`fonts`"), "{e}");
        for key in PROVENANCE_KEYS {
            let stripped = SIDECAR.replace(&format!("\"{key}\""), "\"_removed\"");
            assert!(check_sidecar(&stripped).unwrap_err().contains(key), "{key}");
        }
        assert!(
            check_sidecar(&SIDECAR.replace(r#""sha256": "6530""#, r#""sha": "6530""#))
                .unwrap_err()
                .contains("sha256")
        );
    }

    #[test]
    fn image_diff_all_fails_on_missing_provenance() {
        let root = std::env::temp_dir().join(format!("xtask-all-{}", std::process::id()));
        let golden = root.join(GOLDEN_DIR);
        std::fs::create_dir_all(&golden).unwrap();
        encode(&golden.join("g.png"), 2, 2, &[0; 16]).unwrap();
        encode(&root.join("c.png"), 2, 2, &[0; 16]).unwrap();
        let ok = SIDECAR
            .replace("spikes/s01-skia-capi/evidence/scene.png", "c.png")
            .replace(r#""exclude""#, r#""_x""#);
        std::fs::write(golden.join("g.json"), &ok).unwrap();
        assert_eq!(all(&root, P, false).unwrap(), ExitCode::SUCCESS);
        std::fs::write(
            golden.join("g.json"),
            ok.replace(r#""fonts""#, r#""_fonts""#),
        )
        .unwrap();
        assert_eq!(all(&root, P, false).unwrap(), ExitCode::from(1));
        std::fs::remove_file(golden.join("g.json")).unwrap();
        assert_eq!(all(&root, P, false).unwrap(), ExitCode::from(1));
    }

    /// A root with the default policy (nothing may differ), `loose.toml` (everything may), and one
    /// reference per name. Each sidecar names `target/<name>.png`, which does not exist yet.
    fn all_root(tag: &str, names: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-all-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(root.join(GOLDEN_DIR)).unwrap();
        std::fs::create_dir_all(root.join("target")).unwrap();
        for (file, t, f) in [(POLICY_FILE, 0, 0), ("loose.toml", 255, 1)] {
            let text = format!("channel_threshold = {t}\nmax_diff_fraction = {f}\n");
            std::fs::write(root.join(file), text).unwrap();
        }
        for name in names {
            write_png(&root, &format!("{GOLDEN_DIR}/{name}.png"), 200);
            write_sidecar(&root, name, &format!("target/{name}.png"));
        }
        root
    }

    fn write_png(root: &Path, file: &str, value: u8) {
        encode(&root.join(file), 2, 2, &[value; 16]).unwrap();
    }

    fn write_sidecar(root: &Path, name: &str, candidate: &str) {
        let text = SIDECAR
            .replace("spikes/s01-skia-capi/evidence/scene.png", candidate)
            .replace(r#""exclude""#, r#""_x""#);
        std::fs::write(root.join(GOLDEN_DIR).join(format!("{name}.json")), text).unwrap();
    }

    /// Runs `image-diff` and returns its result and its lines.
    fn lines(root: &Path, args: &[&str]) -> (Result<ExitCode, String>, Vec<String>) {
        lines_since(root, args, None)
    }

    fn lines_since(
        root: &Path,
        args: &[&str],
        started: Option<&str>,
    ) -> (Result<ExitCode, String>, Vec<String>) {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let mut lines = Vec::new();
        let result = run_with(&args, root, started, &mut |line| lines.push(line));
        (result, lines)
    }

    fn line_of<'a>(lines: &'a [String], name: &str) -> &'a str {
        let file = format!("{name}.png");
        let mut found = lines
            .iter()
            .filter(|l| l.starts_with("IMAGE-DIFF ") && l.contains(&file));
        let line = found.next().unwrap_or_else(|| panic!("{name}: {lines:?}"));
        assert!(found.next().is_none(), "one line for {name}: {lines:?}");
        line
    }

    #[test]
    fn image_diff_all_uses_and_names_the_policy() {
        let root = all_root("policy", &["a"]);
        write_png(&root, "target/a.png", 0);
        let (result, out) = lines(&root, &["--all"]);
        assert_eq!(result, Ok(ExitCode::from(1)), "{out:?}");
        assert!(line_of(&out, "a").contains(&format!(" policy={POLICY_FILE} RESULT=FAIL")));
        let (result, out) = lines(&root, &["--all", "--measure", "--policy", "loose.toml"]);
        assert_eq!(result, Ok(ExitCode::SUCCESS), "{out:?}");
        assert!(line_of(&out, "a").contains(" policy=loose.toml RESULT=PASS"));
        assert!(out.iter().any(|l| l.starts_with("MEASURE ")), "{out:?}");
        // Pair mode prints the same part, and `differing=` stays before it (catalog.mjs).
        let reference = format!("{GOLDEN_DIR}/a.png");
        let (_, out) = lines(
            &root,
            &["target/a.png", &reference, "--policy", "loose.toml"],
        );
        let (_, rest) = out[0].split_once(" differing=0/4 ").expect(&out[0]);
        assert!(rest.contains(" policy=loose.toml RESULT=PASS"), "{rest}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_all_refuses_unknown_arguments() {
        let root = all_root("args", &["a"]);
        write_png(&root, "target/a.png", 200);
        for wrong in ["--unknown", "--out", "--only=a", "extra.png"] {
            let error = lines(&root, &["--all", wrong]).0.unwrap_err();
            assert!(error.contains(wrong), "{error}");
        }
        assert!(lines(&root, &["--all", "--policy"]).0.is_err());
        assert!(lines(&root, &["--all", "--policy", "no.toml"]).0.is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_all_goes_on_after_a_missing_picture() {
        let root = all_root("missing", &["a", "b", "c"]);
        std::fs::write(root.join("target/b.png"), "not a picture").unwrap();
        write_png(&root, "target/c.png", 200);
        let (result, out) = lines(&root, &["--all"]);
        assert_eq!(result, Ok(ExitCode::from(1)), "{out:?}");
        assert!(line_of(&out, "a").ends_with("RESULT=FAIL"), "{out:?}");
        assert!(line_of(&out, "b").ends_with("RESULT=FAIL"), "{out:?}");
        assert!(line_of(&out, "c").contains("RESULT=PASS"), "{out:?}");
        assert_eq!(
            out.last().unwrap(),
            "image-diff --all: 3 golden(s), 2 failed"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_all_fails_for_a_sidecar_without_its_picture() {
        let root = all_root("lost", &["a", "b"]);
        for name in ["a", "b"] {
            write_png(&root, &format!("target/{name}.png"), 200);
        }
        std::fs::remove_file(root.join(GOLDEN_DIR).join("a.png")).unwrap();
        let (result, out) = lines(&root, &["--all"]);
        assert_eq!(result, Ok(ExitCode::from(1)), "{out:?}");
        let line = line_of(&out, "a");
        assert!(line.contains("REFERENCE missing"), "{line}");
        assert!(line.ends_with("RESULT=FAIL"), "{line}");
        assert!(line_of(&out, "b").contains("RESULT=PASS"), "{out:?}");
        assert_eq!(
            out.last().unwrap(),
            "image-diff --all: 2 golden(s), 1 failed"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_all_stops_at_a_broken_reference_or_sidecar() {
        let root = all_root("broken", &["a"]);
        // The candidate is missing too: the broken reference decides.
        std::fs::write(root.join(GOLDEN_DIR).join("a.png"), "not a picture").unwrap();
        let error = lines(&root, &["--all"]).0.unwrap_err();
        assert!(error.contains(GOLDEN_DIR), "{error}");
        write_png(&root, &format!("{GOLDEN_DIR}/a.png"), 200);
        std::fs::write(root.join(GOLDEN_DIR).join("a.json"), "{ \"scene\": ").unwrap();
        let error = lines(&root, &["--all"]).0.unwrap_err();
        assert!(error.contains("a.json"), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Sets the time of a file to `ms` milliseconds since 1970.
    fn set_time(file: &Path, ms: u64) {
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms);
        let file = std::fs::File::options().write(true).open(file).unwrap();
        file.set_modified(time).unwrap();
    }

    #[test]
    fn image_diff_all_fails_on_a_picture_from_before_the_start() {
        let root = all_root("old", &["a", "b"]);
        for name in ["a", "b"] {
            write_png(&root, &format!("target/{name}.png"), 200);
        }
        set_time(&root.join("target/a.png"), 1_700_000_000_000);
        let (result, out) = lines_since(&root, &["--all"], Some("1700000000001"));
        assert_eq!(result, Ok(ExitCode::from(1)), "{out:?}");
        let line = line_of(&out, "a");
        assert!(line.contains(" old ") && line.ends_with("RESULT=FAIL"));
        assert!(line_of(&out, "b").contains("RESULT=PASS"), "{out:?}");
        let (result, out) = lines_since(&root, &["--all"], Some("1700000000000"));
        assert_eq!(result, Ok(ExitCode::SUCCESS), "{out:?}");
        assert!(!out.iter().any(|l| l.contains(STARTED_VAR)), "{out:?}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_all_checks_the_age_only_under_target() {
        let root = all_root("checkout", &["a"]);
        write_png(&root, "committed.png", 200);
        set_time(&root.join("committed.png"), 1_700_000_000_000);
        write_sidecar(&root, "a", "committed.png");
        let (result, out) = lines_since(&root, &["--all"], Some("1800000000000"));
        assert_eq!(result, Ok(ExitCode::SUCCESS), "{out:?}");
        assert!(line_of(&out, "a").contains("RESULT=PASS"), "{out:?}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_all_counts_a_picture_that_the_run_did_not_render_apart() {
        let root = all_root("stored", &["a", "b"]);
        write_png(&root, "target/a.png", 200);
        write_png(&root, "committed.png", 200);
        write_sidecar(&root, "b", "committed.png");
        let last = |out: &[String]| out.last().unwrap().clone();
        let (result, out) = lines(&root, &["--all"]);
        assert_eq!(result, Ok(ExitCode::SUCCESS), "{out:?}");
        assert!(!line_of(&out, "a").contains("not rendered"), "{out:?}");
        assert!(line_of(&out, "b").ends_with(" (not rendered in this run)"), "{out:?}");
        assert_eq!(
            last(&out),
            "image-diff --all: 1 golden(s), 0 failed; 1 more not rendered in this run, 0 failed"
        );
        write_png(&root, "committed.png", 0);
        let (result, out) = lines(&root, &["--all"]);
        assert_eq!(result, Ok(ExitCode::from(1)), "{out:?}");
        assert!(line_of(&out, "b").contains("RESULT=FAIL"), "{out:?}");
        assert!(last(&out).ends_with("1 more not rendered in this run, 1 failed"), "{out:?}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_all_says_once_that_the_age_was_not_checked() {
        let root = all_root("nostart", &["a", "b"]);
        for name in ["a", "b"] {
            write_png(&root, &format!("target/{name}.png"), 200);
            set_time(&root.join(format!("target/{name}.png")), 1);
        }
        let (result, out) = lines(&root, &["--all"]);
        assert_eq!(result, Ok(ExitCode::SUCCESS), "{out:?}");
        let said = out.iter().filter(|l| l.contains(STARTED_VAR)).count();
        assert_eq!(said, 1, "{out:?}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_all_refuses_a_start_time_that_is_not_a_number() {
        let root = all_root("badstart", &["a"]);
        write_png(&root, "target/a.png", 200);
        for wrong in ["", "today", "-1", "1.5"] {
            let error = lines_since(&root, &["--all"], Some(wrong)).0.unwrap_err();
            assert!(error.contains(STARTED_VAR), "{error}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_diff_all_fails_when_the_candidate_is_the_reference() {
        let root = all_root("same", &["a"]);
        write_sidecar(&root, "a", "target/../tests/golden/a.png");
        for started in [None, Some("0")] {
            let (result, out) = lines_since(&root, &["--all"], started);
            assert_eq!(result, Ok(ExitCode::from(1)), "{out:?}");
            let line = line_of(&out, "a");
            assert!(line.contains("is the reference itself"), "{line}");
            assert!(line.ends_with("RESULT=FAIL"), "{line}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
