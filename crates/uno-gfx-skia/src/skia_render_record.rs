//! `SkiaRenderRecord`: an `sk_picture_t`-backed `RenderRecord`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaRenderRecord.cs

use uno_gfx::{DrawingSession, RectF, RenderRecord};

use crate::skia_command_recorder::SkiaCommandRecorder;
use crate::skia_drawing_session::SkiaDrawingSession;
use crate::skia_handles::SkPicture;

pub(crate) struct SkiaRenderRecord {
    picture: Option<SkPicture>,
    bounds: RectF,
}

impl SkiaRenderRecord {
    pub(crate) fn new(picture: Option<SkPicture>, bounds: RectF) -> Self {
        Self { picture, bounds }
    }
}

// SAFETY: `sk_picture_t` is immutable after `sk_picture_recorder_end_recording` and is atomically
// refcounted (RESEARCH assumption A1). Replay only reads the picture (`sk_canvas_draw_picture`
// takes a const pointer), so sharing the record across threads is sound. The cross-thread replay
// test itself lives in plan 03-11 (D-06).
unsafe impl Send for SkiaRenderRecord {}
unsafe impl Sync for SkiaRenderRecord {}

impl RenderRecord for SkiaRenderRecord {
    fn replay(&self, into: &mut dyn DrawingSession) {
        let Some(picture) = &self.picture else {
            return;
        };
        let raw = picture.raw();
        if let Some(session) = into.as_any().downcast_ref::<SkiaDrawingSession>() {
            session.replay_picture(raw);
        } else if let Some(recorder) = into.as_any().downcast_ref::<SkiaCommandRecorder>() {
            recorder.session().replay_picture(raw);
        }
    }

    fn bounds(&self) -> RectF {
        self.bounds
    }
}
