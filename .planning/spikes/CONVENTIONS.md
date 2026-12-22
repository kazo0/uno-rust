# Spike Conventions

## Structure
- Spike code is a standalone crate (`[workspace]` in its own `Cargo.toml`) with path dependencies on `crates/`.
- Build output goes in `target/` and `out/` (ignored); commit only source, logs and screenshots.

## Patterns
- Reuse the catalog shell and pages through `#[path]`, so a spike shows real controls.
- Render the same page on Windows and on the target, then compare pixels, before calling a difference platform-specific.
- A needed change to `crates/` is recorded as a patch file, not applied.
