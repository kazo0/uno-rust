//! `IRenderRecord`: opaque, backend-defined retained state produced by a recording and replayed
//! into a drawing session.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IRenderRecord.cs

use uno_types::RectF;

use crate::drawing_session::DrawingSession;

/// Immutable after the recorder finishes and safe to replay from any thread (the frame snapshot
/// handed to the render thread holds these; D-06/D-18).
pub trait RenderRecord: Send + Sync {
    /// Replays this recorded content into `into`.
    fn replay(&self, into: &mut dyn DrawingSession);
    /// The bounds the record was recorded for.
    fn bounds(&self) -> RectF;
}
