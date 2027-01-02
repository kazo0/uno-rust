//! Per-element layout state: the f32 counterpart of WinUI's `CLayoutStorage` plus the layout
//! dirty flags it is paired with (LAYT-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/LayoutStorage.h
//!   winui@14364e6c src/dxaml/xcp/core/inc/uielement.h
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp

use uno_types::{PointF, RectF, SizeF};

use crate::routed_event_args::EffectiveViewportChangedEventArgs;

/// Layout state kept per element, stored in the object's type-erased layout slot so every
/// element carries it whatever its own class data is.
#[derive(Clone, Debug)]
pub struct LayoutStorage {
    /// `m_desiredSize`: the desired size returned to the parent (includes margin).
    pub desired_size: SizeF,
    /// `m_unclippedDesiredSize`: the desired size before the parent's available size clipped it.
    pub unclipped_desired_size: SizeF,
    /// `m_previousAvailableSize`: the constraint the last measure ran with.
    pub previous_available_size: Option<SizeF>,
    /// `m_finalRect`: the layout slot the parent gave the element (`LayoutInformation.GetLayoutSlot`).
    pub final_rect: Option<RectF>,
    /// `m_size`: the render size returned from ArrangeOverride.
    pub render_size: SizeF,
    /// `m_offset`: the visual offset (alignment/margin applied inside the slot).
    pub offset: PointF,
    /// `LF_MEASURE_DIRTY`: the element must run Measure.
    pub measure_dirty: bool,
    /// `LF_ARRANGE_DIRTY`: the element must run Arrange.
    pub arrange_dirty: bool,
    /// `LF_ON_MEASURE_DIRTY_PATH`: a descendant must run Measure.
    pub measure_dirty_path: bool,
    /// `LF_ON_ARRANGE_DIRTY_PATH`: a descendant must run Arrange.
    pub arrange_dirty_path: bool,
    /// `LF_ON_MEASURE_STACK`: Measure is running for this element.
    pub on_measure_stack: bool,
    /// `LF_ON_ARRANGE_STACK`: Arrange is running for this element.
    pub on_arrange_stack: bool,
    /// `CFrameworkElement::SetRequiresClip(needsClipBounds)`: the layout pass found the element
    /// larger than the space it was given.
    pub needs_clip: bool,
    /// `LF_SIZE_CHANGED`: the element's render size changed and it is queued for the
    /// `SizeChanged` event (`uielement.h:1353`).
    pub size_changed: bool,
    /// The last new constraint had a number that cannot be used, which is on record.
    pub measure_number_replaced: bool,
    /// The same for the last new slot.
    pub arrange_number_replaced: bool,
    /// The effective-viewport values last reported for the element (WinUI's internal
    /// `FrameworkElement_EffectiveViewport`/`MaxViewport`/`BringIntoViewDistanceX/Y`
    /// properties): the pass raises `EffectiveViewportChanged` only when they change.
    pub effective_viewport: EffectiveViewportChangedEventArgs,
}

impl Default for LayoutStorage {
    fn default() -> Self {
        LayoutStorage {
            desired_size: SizeF::default(),
            unclipped_desired_size: SizeF::default(),
            previous_available_size: None,
            final_rect: None,
            render_size: SizeF::default(),
            offset: PointF::default(),
            // A fresh element has never been measured or arranged (Uno's FirstMeasureDone /
            // FirstArrangeDone flags), so both passes must run on the first call.
            measure_dirty: true,
            arrange_dirty: true,
            measure_dirty_path: false,
            arrange_dirty_path: false,
            on_measure_stack: false,
            on_arrange_stack: false,
            needs_clip: false,
            size_changed: false,
            measure_number_replaced: false,
            arrange_number_replaced: false,
            effective_viewport: EffectiveViewportChangedEventArgs::default(),
        }
    }
}
