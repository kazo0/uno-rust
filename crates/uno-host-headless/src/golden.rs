//! Golden-candidate rendering through the headless host (APP-04, D-14).
//!
//! `render_scene` builds a scene with the same element tree as the C# `uno-capture` scene,
//! renders it at the requested scale and writes
//! `target/golden-candidates/<name>-<round(scale * 100)>.png`, the candidate path named in the
//! Uno golden's provenance sidecar (`cargo xtask image-diff --all`).

use std::path::{Path, PathBuf};

use uno_base::Strong;
use uno_props::DependencyObject;

use crate::headless_host::{HeadlessHost, HostError};

/// Renders `build()` at `scale` on a `window` sized logical window and writes the PNG candidate
/// to `target/golden-candidates/<name>-<round(scale * 100)>.png`. Returns the candidate path.
pub fn render_scene(
    name: &str,
    scale: f32,
    build: fn() -> Strong<DependencyObject>,
    window: (f32, f32),
) -> Result<PathBuf, HostError> {
    render_scene_into(
        &repo_root().join("target/golden-candidates"),
        name,
        scale,
        build,
        window,
    )
}

/// Renders the same scene into a caller-selected candidate directory.
pub fn render_scene_into(
    dir: &Path,
    name: &str,
    scale: f32,
    build: fn() -> Strong<DependencyObject>,
    window: (f32, f32),
) -> Result<PathBuf, HostError> {
    let mut host = HeadlessHost::new(window.0, window.1, scale)?;
    let content = build();
    host.set_content(content)?;
    host.run_until_idle()?;
    let percent = (scale * 100.0).round() as u32;
    let path = dir.join(format!("{name}-{percent}.png"));
    host.write_png(&path)?;
    Ok(path)
}

/// The repository root (the workspace root, where `target/` and `tests/golden/` live).
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
