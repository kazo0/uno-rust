//! `ICommandRecorder`: a drawing session that captures draw calls into a replayable record.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ICommandRecorder.cs

use std::sync::Arc;

use crate::drawing_session::DrawingSession;
use crate::render_record::RenderRecord;

pub trait CommandRecorder: DrawingSession {
    /// Finishes recording and returns the backend's retained representation of what was drawn.
    fn finish(self: Box<Self>) -> Arc<dyn RenderRecord>;
}
