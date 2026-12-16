//! `Compositor`: creates composition objects and commits the visual tree into a `FrameSnapshot`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Compositor.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Compositor.skia.cs
//!   winui@14364e6c src/dxaml/xcp/core/compositor/

use std::cell::Cell;
use std::sync::Arc;

use uno_base::Strong;
use uno_gfx::{DrawingFactory, DrawingSession, RectF, RenderRecord};

use crate::composition_brush::{BrushData, CompositionBrush};
use crate::composition_color_brush::CompositionColorBrush;
use crate::composition_object::{CompositionKind, CompositionObject, KindData};
use crate::container_visual::ContainerVisual;
use crate::frame_snapshot::{FrameSnapshot, SnapshotItem};
use crate::sprite_visual::SpriteVisual;
use crate::visual::{local_matrix, Visual};

/// Creates composition objects and commits a visual tree.
///
/// Like Uno's `Compositor`, it holds no backend state; `commit` takes the `DrawingFactory` so
/// the core never owns a global renderer. The only state is the test-visible count of visuals
/// re-recorded by `commit`.
pub struct Compositor {
    recorded_visual_count: Cell<u64>,
}

impl Default for Compositor {
    fn default() -> Self {
        Self::new()
    }
}

impl Compositor {
    pub fn new() -> Self {
        Self {
            recorded_visual_count: Cell::new(0),
        }
    }

    pub fn create_container_visual(&self) -> ContainerVisual {
        ContainerVisual::new_visual(CompositionKind::ContainerVisual)
    }

    pub fn create_sprite_visual(&self) -> SpriteVisual {
        SpriteVisual::new()
    }

    pub fn create_color_brush(&self) -> CompositionColorBrush {
        CompositionColorBrush::new()
    }

    pub fn create_color_brush_with_color(&self, color: u32) -> CompositionColorBrush {
        let brush = CompositionColorBrush::new();
        brush.set_color(color);
        brush
    }

    /// How many visuals `commit` has recorded (created a recording for) so far.
    pub fn recorded_visual_count(&self) -> u64 {
        self.recorded_visual_count.get()
    }

    /// Resets the recorded-visual counter (tests measure re-records per commit).
    pub fn reset_recorded_visual_count(&self) {
        self.recorded_visual_count.set(0);
    }

    /// Records every visual that is dirty (or never recorded) and flattens the tree into a
    /// `Send` snapshot. Traversal is iterative so a 10,000-deep tree cannot overflow the stack
    /// (T-03-16).
    pub fn commit(
        &self,
        root: &Visual,
        factory: &dyn DrawingFactory,
        size_px: (u32, u32),
        scale: f32,
    ) -> FrameSnapshot {
        let mut items = Vec::new();
        let mut stack = vec![FrameAction::Enter(root.object.clone())];
        while let Some(action) = stack.pop() {
            match action {
                FrameAction::Pop => items.push(SnapshotItem::Pop),
                FrameAction::Enter(object) => {
                    if !object.kind.is_visual() {
                        continue;
                    }
                    let state = read_visual_state(&object);
                    if state.suppressed {
                        continue;
                    }
                    let record = if state.needs_record {
                        let own = self.record_own_content(&object, &state, factory);
                        let stored = own.clone();
                        let old = {
                            let mut data = object.data.borrow_mut();
                            match &mut *data {
                                KindData::Visual(visual) => {
                                    visual.recorded = true;
                                    visual.dirty_content = false;
                                    std::mem::replace(&mut visual.record, stored)
                                }
                                _ => None,
                            }
                        };
                        drop(old);
                        own
                    } else {
                        state.cached_record
                    };

                    items.push(SnapshotItem::Push {
                        matrix: state.local,
                        clip: None,
                        opacity: state.opacity,
                    });
                    if let Some(record) = record {
                        items.push(SnapshotItem::Record(record));
                    }
                    stack.push(FrameAction::Pop);
                    for child in state.children.iter().rev() {
                        stack.push(FrameAction::Enter(child.clone()));
                    }
                }
            }
        }
        FrameSnapshot {
            items,
            damage: Vec::new(),
            size_px,
            scale,
        }
    }

    fn record_own_content(
        &self,
        object: &Strong<CompositionObject>,
        state: &VisualState,
        factory: &dyn DrawingFactory,
    ) -> Option<Arc<dyn RenderRecord>> {
        if let Some(content) = &state.content {
            return Some(content.clone());
        }
        match object.kind {
            CompositionKind::SpriteVisual => {
                let brush = state.brush.as_ref()?;
                self.record_sprite(brush, state.size, factory)
            }
            _ => None,
        }
    }

    fn record_sprite(
        &self,
        brush_object: &Strong<CompositionObject>,
        size: [f32; 2],
        factory: &dyn DrawingFactory,
    ) -> Option<Arc<dyn RenderRecord>> {
        let bounds = RectF {
            x: 0.0,
            y: 0.0,
            width: size[0].max(0.0),
            height: size[1].max(0.0),
        };
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return None;
        }
        if brush_object.kind != CompositionKind::CompositionColorBrush {
            return None;
        }
        let color = {
            let data = brush_object.data.borrow();
            match &*data {
                KindData::Brush(BrushData::Color(color)) => color.color,
                _ => return None,
            }
        };
        // Uno's CompositionColorBrush.CanPaint is `Color != Colors.Transparent`.
        if (color >> 24) == 0 {
            return None;
        }
        let mut recorder = factory.create_recording(&bounds).ok()?;
        recorder.draw_rect_color(&bounds, color);
        self.recorded_visual_count
            .set(self.recorded_visual_count.get() + 1);
        Some(recorder.finish())
    }
}

enum FrameAction {
    Enter(Strong<CompositionObject>),
    Pop,
}

struct VisualState {
    suppressed: bool,
    local: uno_gfx::Matrix4x4,
    opacity: f32,
    size: [f32; 2],
    children: Vec<Strong<CompositionObject>>,
    needs_record: bool,
    content: Option<Arc<dyn RenderRecord>>,
    cached_record: Option<Arc<dyn RenderRecord>>,
    brush: Option<Strong<CompositionObject>>,
}

fn read_visual_state(object: &Strong<CompositionObject>) -> VisualState {
    let data = object.data.borrow();
    let KindData::Visual(visual) = &*data else {
        unreachable!("a visual object always carries visual data");
    };
    VisualState {
        suppressed: !visual.is_visible || visual.opacity <= 0.0,
        local: local_matrix(visual),
        opacity: visual.opacity,
        size: visual.size,
        children: visual.children.clone(),
        needs_record: !visual.recorded || visual.dirty_content,
        content: visual.content.clone(),
        cached_record: visual.record.clone(),
        brush: visual.brush.clone(),
    }
}

/// Public helper for plan 03-08/03-12 callers: an empty brush that paints nothing.
pub fn create_base_brush() -> CompositionBrush {
    CompositionBrush::from_object(CompositionObject::new(
        CompositionKind::CompositionBrush,
        KindData::Brush(BrushData::Base),
    ))
}
