# Spike Conventions

## Structure
- A spike app is its own Cargo workspace under `.planning/spikes/NNN-name/app`, uses the core by path and copies the root `Cargo.lock` at build time.
- Core changes are a `.patch` next to the spike, applied to a scratch copy. Build output stays outside the repo.

## Patterns
- Run the catalog's own shell and pages through `#[path]`, never a copy.
- The app logs its own evidence and takes launch arguments for tours and benchmarks.
- Benchmarks must show that the page really scrolled (`scrolled=a..b`), and frame rate comes from presentation times.
