//! Deterministic single-threaded headless host: fake clock, raster replay and PNG output for
//! golden tests (APP-04, D-07).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Headless
//!
//! The host drives the core through the shared `HostDriver` (HOST-01): `drain(now_ns)` with a fake
//! clock in 16_666_667 ns steps, then `frame` and a replay of the frozen snapshot into a Skia
//! raster target on the pumping thread (D-07), then `finished`. It never reads a
//! clock, so rendering the same scene twice yields byte-identical pixels.

// A host crate may read core-passed buffers (PROJECT rule); only the APP-05 fake services in
// `headless_host` do, under a local `allow`. Everything else stays unsafe-free.
#![deny(unsafe_code)]

pub mod golden;
pub mod headless_host;
pub mod input;
pub mod stress_page;

pub use golden::render_scene;
pub use headless_host::{HeadlessHost, HostError};
pub use input::{Finger, InjectedPointer, Keyboard, Mouse, Pen, ServiceCall};
pub use uno_host_common::{
    apply_system_settings, default_package_root, install_committed_fonts, install_package_loader,
};
