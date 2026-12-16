//! Shared test support for the layout tests: the committed Uno oracle JSON reader (D-02, D-03)
//! and a headless `ContentRoot` helper (the Rust counterpart of Uno's `UITestHelper.Load`).

// Each integration test binary includes this module but uses only the helpers it needs.
#![allow(dead_code)]

use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;

use serde::Deserialize;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::ContentRoot;
use uno_host::HostCallbacks;
use uno_props::DependencyObject;
use uno_types::SizeF;

/// One named element's expected layout numbers from the oracle JSON.
#[derive(Debug, Deserialize)]
pub struct OracleNode {
    pub name: String,
    /// `DesiredSize` `[w, h]`.
    pub desired: [f64; 2],
    /// `LayoutInformation.GetLayoutSlot` `[x, y, w, h]`.
    pub layout_slot: [f64; 4],
    /// `RenderSize` `[w, h]`.
    pub render_size: [f64; 2],
    /// `ActualOffset` `[x, y]`.
    pub actual_offset: [f64; 2],
}

/// One committed expected-layout file (`tests/oracle/layout/<scene>@<scale>.json`).
#[derive(Debug, Deserialize)]
pub struct OracleScene {
    pub scene: String,
    pub scale: f64,
    pub window: [f64; 2],
    pub nodes: Vec<OracleNode>,
}

impl OracleScene {
    /// The named element's expected numbers; panics when the scene does not record it.
    pub fn node(&self, name: &str) -> &OracleNode {
        self.nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("oracle scene `{}` has no node `{name}`", self.scene))
    }
}

/// Reads `tests/oracle/layout/<scene>@<scale formatted 0.00>.json` from the repository root.
pub fn oracle(scene: &str, scale: f32) -> OracleScene {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = repo_root.join(format!("tests/oracle/layout/{scene}@{scale:.2}.json"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let parsed: OracleScene = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("parse {}: {error}", path.display()));
    assert_eq!(parsed.scene, scene, "{} names scene `{scene}`", path.display());
    assert_eq!(
        parsed.scale as f32,
        scale,
        "{} records scale {scale}",
        path.display()
    );
    parsed
}

extern "C" fn noop(_: *mut c_void) {}

/// A headless content root on a test `DispatcherQueue`, mirroring the live tree setup in
/// `loaded_order.rs`.
pub struct TestRoot {
    _queue: DispatcherQueue,
    root: Rc<ContentRoot>,
}

impl TestRoot {
    /// Builds a content root with the given logical window size and rasterization scale.
    pub fn new(window: SizeF, scale: f32) -> TestRoot {
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let root = Rc::new(ContentRoot::new());
        root.set_size(window);
        root.set_rasterization_scale(scale);
        TestRoot {
            _queue: queue,
            root,
        }
    }

    /// A handle to the content root (for tests that mutate it or call `update_layout` from an
    /// override).
    pub fn content_root(&self) -> Rc<ContentRoot> {
        Rc::clone(&self.root)
    }

    /// Attaches `content` as the root visual.
    pub fn set_content(&self, content: &Strong<DependencyObject>) {
        self.root
            .set_root_visual(Some(content.clone()))
            .expect("set root visual");
    }

    /// Runs one layout pass (`update_layout`).
    pub fn layout(&self) -> Result<(), uno_element::LayoutError> {
        uno_element::update_layout(&self.root)
    }

    /// Pumps the test `DispatcherQueue` once (`now_ns = 0`), raising deferred Loaded/Unloaded.
    pub fn pump(&self) {
        self._queue.pump(0).expect("pump on the UI thread");
    }
}
