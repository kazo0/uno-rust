//! The frozen frame snapshot handed from the UI thread to a render thread (D-06) and replayed
//! into a drawing session (D-07).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Visual.skia.cs (render walk)
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IRenderRecord.cs
//!
//! Plain data only: matrices, clips, opacities, damage rects and immutable render records. No
//! visual, element or single-threaded reference ever appears here, so the snapshot is `Send` by
//! construction rather than by an unsafe implementation (PITFALLS 11, D-06).

use std::sync::Arc;

use uno_gfx::{
    ClipOp, DrawingSession, Matrix4x4, PathData, RectF, RenderRecord, RoundRect, IDENTITY_4X4,
};

/// A frozen frame: the flattened draw list, the damage rects (device pixels), the target size in
/// pixels and the DPI scale applied at replay.
#[derive(Clone)]
pub struct FrameSnapshot {
    pub items: Vec<SnapshotItem>,
    /// Damage rects in device pixels, clamped to `size_px`.
    pub damage: Vec<RectF>,
    pub size_px: (u32, u32),
    pub scale: f32,
}

/// One flattened step of the visual walk.
#[derive(Clone)]
pub enum SnapshotItem {
    /// Saves the session state, concatenates `matrix`, applies `clip` in the visual's local
    /// coordinates, and opens a layer when `opacity < 1`.
    Push {
        matrix: Matrix4x4,
        clip: Option<SnapshotClip>,
        opacity: f32,
    },
    /// Replays one visual's recorded content.
    Record(Arc<dyn RenderRecord>),
    /// Closes the layer (when one was opened) and restores the session state.
    Pop,
}

/// A clip as plain data, so it can cross threads inside the snapshot.
#[derive(Clone, Debug, PartialEq)]
pub enum SnapshotClip {
    Rect(RectF),
    RoundRect(RoundRect),
    Path(PathData),
}

/// Replays `snapshot` into `into`, applying the snapshot's DPI scale first so the recorded
/// matrices stay in device-independent units.
pub fn replay(snapshot: &FrameSnapshot, into: &mut dyn DrawingSession) {
    let mut layers: Vec<bool> = Vec::new();
    into.save();
    if snapshot.scale > 0.0 && snapshot.scale != 1.0 {
        into.scale(snapshot.scale, snapshot.scale);
    }
    for item in &snapshot.items {
        match item {
            SnapshotItem::Push {
                matrix,
                clip,
                opacity,
            } => {
                into.save();
                if *matrix != IDENTITY_4X4 {
                    into.concat(matrix);
                }
                if let Some(clip) = clip {
                    match clip {
                        SnapshotClip::Rect(rect) => into.clip_rect(rect, ClipOp::Intersect),
                        SnapshotClip::RoundRect(round_rect) => {
                            into.clip_round_rect(round_rect, ClipOp::Intersect)
                        }
                        SnapshotClip::Path(path) => {
                            into.clip_path_data(path, ClipOp::Intersect);
                        }
                    }
                }
                let layered = *opacity < 1.0;
                if layered {
                    into.save_layer_alpha(opacity.clamp(0.0, 1.0));
                }
                layers.push(layered);
            }
            SnapshotItem::Record(record) => record.replay(into),
            SnapshotItem::Pop => {
                if layers.pop().unwrap_or(false) {
                    into.restore();
                }
                into.restore();
            }
        }
    }
    into.restore();
}
