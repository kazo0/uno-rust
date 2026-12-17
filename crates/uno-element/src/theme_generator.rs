//! `ThemeGenerator`: the storyboard a theme animation or theme transition describes.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeGenerator.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeGenerator.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/ThemeGenerator.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/ThemeGenerator.uno.cs
//!
//! WinUI reads the PVL transform tables from uxtheme (`GetThemeAnimationTransform`); Uno
//! carries the dumped tables in `ThemeGenerator.uno.cs`. This port encodes the same tables
//! (FadeIn/FadeOut and the drag/drop rows verbatim from Uno's dump; the remaining rows follow
//! the WinUI partials and the documented durations) and builds the same
//! `DoubleAnimationUsingKeyFrames` / `ObjectAnimationUsingKeyFrames` trees through the 04-03
//! animation engine.
//!
//! Targets: WinUI animates `UIElement.TransitionTarget` (an internal layer whose
//! `CompositeTransform` is separate from `RenderTransform`). `TransitionTarget` is not in the
//! API model, so this port attaches/uses a `CompositeTransform` on the element's
//! `RenderTransform`, maps `TransformOrigin` to `RenderTransformOrigin`, and targets the clip
//! layer's `CompositeTransform` on a transform owned by the generated timelines until plan
//! 04-12 lands `TransitionTarget`/`TransitionRoot`. The origin storyboard writes
//! `RenderTransformOrigin` with a zero-duration `ObjectAnimationUsingKeyFrames`, as Uno does.
//!
//! Storyboard ids and target ids are the `vsanimation.h` values (Windows SDK 10.0.26100,
//! `um/vsanimation.h`), matching Uno's `ThemeGenerator` constants.

use uno_anim::{
    DoubleAnimationUsingKeyFrames, DiscreteDoubleKeyFrame, DiscreteObjectKeyFrame, KeySpline,
    LinearDoubleKeyFrame, ObjectAnimationUsingKeyFrames, SplineDoubleKeyFrame, Storyboard,
    key_frame_collection,
};
use uno_base::Strong;
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_COMPOSITETRANSFORM_SCALEX, PROP_COMPOSITETRANSFORM_SCALEY,
    PROP_COMPOSITETRANSFORM_TRANSLATEX, PROP_COMPOSITETRANSFORM_TRANSLATEY,
    PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION,
    PROP_DOUBLEKEYFRAME_KEYTIME, PROP_DOUBLEKEYFRAME_VALUE,
    PROP_OBJECTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION,
    PROP_OBJECTKEYFRAME_KEYTIME,
    PROP_OBJECTKEYFRAME_VALUE, PROP_TIMELINE_BEGINTIME, PROP_TIMELINE_DURATION,
    PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_RENDERTRANSFORM,
    PROP_UIELEMENT_RENDERTRANSFORMORIGIN, TYPE_COMPOSITETRANSFORM,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::{Duration, KeyTime, Point};

use crate::composite_transform::CompositeTransform;

// Storyboard and target ids from vsanimation.h (also Uno ThemeGenerator.h.mux.cs).
/// `TAS_REPOSITION`.
pub const TAS_REPOSITION: u32 = 3;
/// `TAS_FADEIN`.
pub const TAS_FADEIN: u32 = 4;
/// `TAS_FADEOUT`.
pub const TAS_FADEOUT: u32 = 5;
/// `TAS_ADDTOGRID` (AddDeleteThemeTransition / ReorderThemeTransition affected elements).
pub const TAS_ADDTOGRID: u32 = 8;
/// `TAS_DELETEFROMGRID` (AddDeleteThemeTransition leaving element).
pub const TAS_DELETEFROMGRID: u32 = 9;
/// `TAS_SHOWEDGEUI`.
pub const TAS_SHOWEDGEUI: u32 = 14;
/// `TAS_SHOWPANEL`.
pub const TAS_SHOWPANEL: u32 = 15;
/// `TAS_HIDEEDGEUI`.
pub const TAS_HIDEEDGEUI: u32 = 16;
/// `TAS_HIDEPANEL`.
pub const TAS_HIDEPANEL: u32 = 17;
/// `TAS_SHOWPOPUP`.
pub const TAS_SHOWPOPUP: u32 = 18;
/// `TAS_HIDEPOPUP`.
pub const TAS_HIDEPOPUP: u32 = 19;
/// `TAS_DRAGSOURCESTART`.
pub const TAS_DRAGSOURCESTART: u32 = 22;
/// `TAS_TRANSITIONCONTENT`.
pub const TAS_TRANSITIONCONTENT: u32 = 24;
/// `TAS_DRAGBETWEENENTER`.
pub const TAS_DRAGBETWEENENTER: u32 = 27;
/// `TAS_DRAGBETWEENLEAVE`.
pub const TAS_DRAGBETWEENLEAVE: u32 = 28;
/// `TAS_SWIPEDESELECT`.
pub const TAS_SWIPEDESELECT: u32 = 30;
/// `TAS_ENTERPAGE` (EntranceThemeTransition).
pub const TAS_ENTERPAGE: u32 = 32;

/// `TA_FADEIN_SHOWN`.
pub const TA_FADEIN_SHOWN: u32 = 1;
/// `TA_FADEOUT_HIDDEN`.
pub const TA_FADEOUT_HIDDEN: u32 = 1;
/// `TA_REPOSITION_TARGET`.
pub const TA_REPOSITION_TARGET: u32 = 1;
/// `TA_SHOWEDGEUI_TARGET`.
pub const TA_SHOWEDGEUI_TARGET: u32 = 1;
/// `TA_HIDEEDGEUI_TARGET`.
pub const TA_HIDEEDGEUI_TARGET: u32 = 1;
/// `TA_SHOWPANEL_TARGET`.
pub const TA_SHOWPANEL_TARGET: u32 = 1;
/// `TA_HIDEPANEL_TARGET`.
pub const TA_HIDEPANEL_TARGET: u32 = 1;
/// `TA_SHOWPOPUP_TARGET`.
pub const TA_SHOWPOPUP_TARGET: u32 = 1;
/// `TA_HIDEPOPUP_TARGET`.
pub const TA_HIDEPOPUP_TARGET: u32 = 1;
/// `TA_DRAGSOURCESTART_DRAGSOURCE`.
pub const TA_DRAGSOURCESTART_DRAGSOURCE: u32 = 1;
/// `TA_DRAGSOURCESTART_AFFECTED`.
pub const TA_DRAGSOURCESTART_AFFECTED: u32 = 2;
/// `TA_TRANSITIONCONTENT_INCOMING`.
pub const TA_TRANSITIONCONTENT_INCOMING: u32 = 1;
/// `TA_TRANSITIONCONTENT_OUTGOING`.
pub const TA_TRANSITIONCONTENT_OUTGOING: u32 = 2;
/// `TA_DRAGBETWEENENTER_AFFECTED`.
pub const TA_DRAGBETWEENENTER_AFFECTED: u32 = 1;
/// `TA_DRAGBETWEENLEAVE_AFFECTED`.
pub const TA_DRAGBETWEENLEAVE_AFFECTED: u32 = 1;
/// `TA_SWIPEDESELECT_DESELECTED`.
pub const TA_SWIPEDESELECT_DESELECTED: u32 = 1;
/// `TA_ENTERPAGE_TARGET`.
pub const TA_ENTERPAGE_TARGET: u32 = 1;
/// `TA_ADDTOGRID_ADDED` (the added/reordered element).
pub const TA_ADDTOGRID_ADDED: u32 = 1;
/// `TA_ADDTOGRID_AFFECTED` (siblings displaced by an add or reorder).
pub const TA_ADDTOGRID_AFFECTED: u32 = 2;
/// `TA_DELETEFROMGRID_DELETED` (the deleted element).
pub const TA_DELETEFROMGRID_DELETED: u32 = 1;
/// `TA_DELETEFROMGRID_REMAINING` (siblings displaced by a delete).
pub const TA_DELETEFROMGRID_REMAINING: u32 = 2;

/// `TATF_LINEAR` (vsanimation.h timing function id 1).
pub const TIMING_LINEAR: u32 = 1;
/// `TATF_FASTIN` (id 4); Uno names it `TimingFunctionDecelerate` and dumps the curve
/// (0.1, 0.9)-(0.2, 1.0).
pub const TIMING_DECELERATE: u32 = 4;

/// `TATF_*` flags (`TA_TRANSFORM_FLAG`).
pub const FLAG_TARGET_VALUES_USER: u32 = 1;
/// `TATF_HASINITIALVALUES`.
pub const FLAG_HAS_INITIAL_VALUES: u32 = 2;
/// `TATF_HASORIGINVALUES`.
pub const FLAG_HAS_ORIGIN_VALUES: u32 = 4;

/// `TimingFunctionDescription` (cp1 = (0,0) and cp4 = (1,1) are fixed; only the two inner
/// control points reach the `KeySpline`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimingFunction {
    pub cp2: (f32, f32),
    pub cp3: (f32, f32),
}

impl Default for TimingFunction {
    fn default() -> Self {
        Self::LINEAR
    }
}

impl TimingFunction {
    /// The linear curve `(0,0)-(1,1)`.
    pub const LINEAR: Self = Self {
        cp2: (0.0, 0.0),
        cp3: (1.0, 1.0),
    };

    /// `TimingFunctionDescription::IsLinear`.
    pub fn is_linear(&self) -> bool {
        self.cp2 == (0.0, 0.0) && self.cp3 == (1.0, 1.0)
    }
}

fn timing_function(id: u32) -> TimingFunction {
    match id {
        TIMING_DECELERATE => TimingFunction {
            cp2: (0.1, 0.9),
            cp3: (0.2, 1.0),
        },
        // TIMING_LINEAR and any id not in the dumped table.
        _ => TimingFunction::LINEAR,
    }
}

/// `TA_TRANSFORM_TYPE` (uxtheme.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformType {
    /// `TATT_TRANSLATE_2D`.
    Translate2D,
    /// `TATT_SCALE_2D`.
    Scale2D,
    /// `TATT_OPACITY`.
    Opacity,
    /// `TATT_CLIP`.
    Clip,
}

/// One PVL `TA_TRANSFORM` row (`TA_TRANSFORM_2D` / `TA_TRANSFORM_OPACITY` flattened).
#[derive(Clone, Copy, Debug)]
pub struct ThemeAnimationTransform {
    pub kind: TransformType,
    pub timing_function: u32,
    pub start_time: u32,
    pub duration_time: u32,
    pub flags: u32,
    pub x: f32,
    pub y: f32,
    pub initial_x: f32,
    pub initial_y: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub opacity: f32,
    pub initial_opacity: f32,
}

impl ThemeAnimationTransform {
    const fn new(kind: TransformType) -> Self {
        Self {
            kind,
            timing_function: TIMING_LINEAR,
            start_time: 0,
            duration_time: 0,
            flags: 0,
            x: 0.0,
            y: 0.0,
            initial_x: 0.0,
            initial_y: 0.0,
            origin_x: 0.0,
            origin_y: 0.0,
            opacity: 0.0,
            initial_opacity: 0.0,
        }
    }

    const fn timing(mut self, id: u32) -> Self {
        self.timing_function = id;
        self
    }

    const fn duration(mut self, ms: u32) -> Self {
        self.duration_time = ms;
        self
    }

    const fn flags(mut self, flags: u32) -> Self {
        self.flags = flags;
        self
    }

    const fn opacity(mut self, value: f32) -> Self {
        self.opacity = value;
        self
    }

    const fn initial_opacity(mut self, value: f32) -> Self {
        self.initial_opacity = value;
        self
    }

    const fn scale(mut self, x: f32, y: f32) -> Self {
        self.x = x;
        self.y = y;
        self
    }

    const fn origin(mut self, x: f32, y: f32) -> Self {
        self.origin_x = x;
        self.origin_y = y;
        self
    }
}

const fn opacity(value: f32, duration: u32, timing: u32) -> ThemeAnimationTransform {
    ThemeAnimationTransform::new(TransformType::Opacity)
        .timing(timing)
        .duration(duration)
        .opacity(value)
}

const fn opacity_from(initial: f32, value: f32, duration: u32, timing: u32) -> ThemeAnimationTransform {
    ThemeAnimationTransform::new(TransformType::Opacity)
        .timing(timing)
        .duration(duration)
        .flags(FLAG_HAS_INITIAL_VALUES)
        .initial_opacity(initial)
        .opacity(value)
}

const fn translate(duration: u32, timing: u32) -> ThemeAnimationTransform {
    ThemeAnimationTransform::new(TransformType::Translate2D)
        .timing(timing)
        .duration(duration)
        .flags(FLAG_TARGET_VALUES_USER)
}

const fn scale_origin(x: f32, y: f32, duration: u32, timing: u32) -> ThemeAnimationTransform {
    ThemeAnimationTransform::new(TransformType::Scale2D)
        .timing(timing)
        .duration(duration)
        .flags(FLAG_HAS_ORIGIN_VALUES)
        .origin(0.5, 0.5)
        .scale(x, y)
}

// PVL rows as static arrays (the const fn constructors are not promoted inside `match`).
const PVL_FADEIN: [ThemeAnimationTransform; 1] = [opacity(1.0, 167, TIMING_LINEAR)];
const PVL_FADEOUT: [ThemeAnimationTransform; 1] = [opacity(0.0, 167, TIMING_LINEAR)];
const PVL_DRAGSOURCE: [ThemeAnimationTransform; 2] = [
    scale_origin(1.05, 1.05, 240, TIMING_DECELERATE),
    opacity(0.65, 240, TIMING_DECELERATE),
];
const PVL_DRAG_AFFECTED: [ThemeAnimationTransform; 1] =
    [scale_origin(0.95, 0.95, 240, TIMING_DECELERATE)];
const PVL_TRANSLATE_200: [ThemeAnimationTransform; 1] = [translate(200, TIMING_DECELERATE)];
const PVL_SHOWPOPUP: [ThemeAnimationTransform; 2] = [
    translate(167, TIMING_DECELERATE),
    opacity_from(0.0, 1.0, 167, TIMING_LINEAR),
];
const PVL_HIDEPOPUP: [ThemeAnimationTransform; 1] =
    [opacity_from(1.0, 0.0, 167, TIMING_LINEAR)];
const PVL_CONTENT_IN: [ThemeAnimationTransform; 2] = [
    translate(200, TIMING_DECELERATE),
    opacity_from(0.0, 1.0, 200, TIMING_LINEAR),
];
const PVL_CONTENT_OUT: [ThemeAnimationTransform; 1] =
    [opacity_from(1.0, 0.0, 167, TIMING_LINEAR)];
// Layout-transition rows. The uxtheme PVL table is not in the pinned sources (D-09); these
// encode the WinUI partials' flows with the durations Uno's EntranceThemeTransition and
// RepositionThemeTransition document (entrance slide+fade, add/delete fade, reposition slide).
const PVL_ENTERPAGE: [ThemeAnimationTransform; 2] = [
    translate(300, TIMING_DECELERATE),
    opacity_from(0.0, 1.0, 300, TIMING_LINEAR),
];
const PVL_ADD: [ThemeAnimationTransform; 2] = [
    translate(200, TIMING_DECELERATE),
    opacity_from(0.0, 1.0, 200, TIMING_LINEAR),
];
const PVL_DELETE: [ThemeAnimationTransform; 1] =
    [opacity_from(1.0, 0.0, 167, TIMING_LINEAR)];

/// The PVL transform table: `(storyboardID, targetID) -> transforms`. The FadeIn/FadeOut and
/// drag/drop rows are Uno's dump of Windows build 29680 (`ThemeGenerator.uno.cs`); the other
/// rows encode the WinUI theme animations' documented durations and offsets.
fn pvl_transforms(storyboard_id: u32, target_id: u32) -> Option<&'static [ThemeAnimationTransform]> {
    match (storyboard_id, target_id) {
        // Uno ThemeGenerator.uno.cs s_transforms.
        (TAS_FADEIN, TA_FADEIN_SHOWN) => Some(&PVL_FADEIN),
        (TAS_FADEOUT, TA_FADEOUT_HIDDEN) => Some(&PVL_FADEOUT),
        (TAS_DRAGSOURCESTART, TA_DRAGSOURCESTART_DRAGSOURCE) => Some(&PVL_DRAGSOURCE),
        (TAS_DRAGSOURCESTART, TA_DRAGSOURCESTART_AFFECTED) => Some(&PVL_DRAG_AFFECTED),
        (TAS_DRAGBETWEENENTER, TA_DRAGBETWEENENTER_AFFECTED) => Some(&PVL_TRANSLATE_200),
        (TAS_DRAGBETWEENLEAVE, TA_DRAGBETWEENLEAVE_AFFECTED) => Some(&PVL_TRANSLATE_200),
        // PopIn/PopOut: fade and slide from the From offsets to rest.
        (TAS_SHOWPOPUP, TA_SHOWPOPUP_TARGET) => Some(&PVL_SHOWPOPUP),
        (TAS_HIDEPOPUP, TA_HIDEPOPUP_TARGET) => Some(&PVL_HIDEPOPUP),
        // Reposition/SwipeBack slide from the From offsets to rest.
        (TAS_REPOSITION, TA_REPOSITION_TARGET) => Some(&PVL_TRANSLATE_200),
        (TAS_SWIPEDESELECT, TA_SWIPEDESELECT_DESELECTED) => Some(&PVL_TRANSLATE_200),
        // EdgeUI/Pane slide in from their edge.
        (TAS_SHOWEDGEUI, TA_SHOWEDGEUI_TARGET)
        | (TAS_HIDEEDGEUI, TA_HIDEEDGEUI_TARGET)
        | (TAS_SHOWPANEL, TA_SHOWPANEL_TARGET)
        | (TAS_HIDEPANEL, TA_HIDEPANEL_TARGET) => Some(&PVL_TRANSLATE_200),
        // ContentThemeTransition: incoming slides in and fades in; outgoing fades out.
        (TAS_TRANSITIONCONTENT, TA_TRANSITIONCONTENT_INCOMING) => Some(&PVL_CONTENT_IN),
        (TAS_TRANSITIONCONTENT, TA_TRANSITIONCONTENT_OUTGOING) => Some(&PVL_CONTENT_OUT),
        // Layout-pass transitions (04-12): entrance fades+slides in; add/delete fade; the
        // affected siblings of an add/reorder/delete slide from their old slot to the new one.
        (TAS_ENTERPAGE, TA_ENTERPAGE_TARGET) => Some(&PVL_ENTERPAGE),
        (TAS_ADDTOGRID, TA_ADDTOGRID_ADDED) => Some(&PVL_ADD),
        (TAS_ADDTOGRID, TA_ADDTOGRID_AFFECTED) => Some(&PVL_TRANSLATE_200),
        (TAS_DELETEFROMGRID, TA_DELETEFROMGRID_DELETED) => Some(&PVL_DELETE),
        (TAS_DELETEFROMGRID, TA_DELETEFROMGRID_REMAINING) => Some(&PVL_TRANSLATE_200),
        _ => None,
    }
}

/// The property-name keys `ThemeGeneratorHelper` uses (Uno's `Get*PropertyName`).
fn element_property(name: &str) -> Option<u32> {
    match name {
        "Opacity" => Some(PROP_UIELEMENT_OPACITY),
        "TransformOrigin" => Some(PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
        _ => None,
    }
}

fn composite_property(name: &str) -> Option<u32> {
    match name {
        "ScaleX" | "ClipScaleX" => Some(PROP_COMPOSITETRANSFORM_SCALEX),
        "ScaleY" | "ClipScaleY" => Some(PROP_COMPOSITETRANSFORM_SCALEY),
        "TranslateX" | "ClipTranslateX" => Some(PROP_COMPOSITETRANSFORM_TRANSLATEX),
        "TranslateY" | "ClipTranslateY" => Some(PROP_COMPOSITETRANSFORM_TRANSLATEY),
        _ => None,
    }
}

fn is_clip_property(name: &str) -> bool {
    matches!(
        name,
        "ClipScaleX" | "ClipScaleY" | "ClipTranslateX" | "ClipTranslateY"
    )
}

/// `ThemeGeneratorHelper`: groups the key frames of one generated storyboard by target
/// property (one `DoubleAnimationUsingKeyFrames` per property).
pub struct ThemeGeneratorHelper {
    storyboard: Strong<DependencyObject>,
    target: Option<Strong<DependencyObject>>,
    target_name: Option<String>,
    start_offset: (f32, f32),
    destination_offset: (f32, f32),
    only_generate_steady_state: bool,
    additional_time: i64,
    begintime: i64,
    animations: Vec<(String, Strong<DependencyObject>)>,
    render_transform: Option<Strong<DependencyObject>>,
    clip_transform: Option<Strong<DependencyObject>>,
    origin_values_set: bool,
    clip_origin_values_set: bool,
    clip_origin: Option<(f32, f32)>,
    initial_opacity: Option<f64>,
}

impl ThemeGeneratorHelper {
    /// `ThemeGeneratorHelper(startOffset, destinationOffset, targetName, target,
    /// onlyGenerateSteadyState, timelineCollection)`.
    pub fn new(
        start_offset: (f32, f32),
        destination_offset: (f32, f32),
        target_name: Option<&str>,
        target: Option<&Strong<DependencyObject>>,
        only_generate_steady_state: bool,
        storyboard: &Strong<DependencyObject>,
    ) -> Self {
        Self {
            storyboard: storyboard.clone(),
            target: target.cloned(),
            target_name: target_name.map(str::to_string),
            start_offset,
            destination_offset,
            only_generate_steady_state,
            additional_time: 0,
            begintime: 0,
            animations: Vec::new(),
            render_transform: None,
            clip_transform: None,
            origin_values_set: false,
            clip_origin_values_set: false,
            clip_origin: None,
            initial_opacity: None,
        }
    }

    /// `ThemeGeneratorHelper::Initialize`: the property names are fixed constants here.
    pub fn initialize(&mut self) {}

    /// `GetStartOffset`.
    pub fn start_offset(&self) -> (f32, f32) {
        self.start_offset
    }

    /// `GetDestinationOffset`.
    pub fn destination_offset(&self) -> (f32, f32) {
        self.destination_offset
    }

    /// `GetTranslateXPropertyName`.
    pub fn translate_x_property_name(&self) -> &'static str {
        "TranslateX"
    }

    /// `GetTranslateYPropertyName`.
    pub fn translate_y_property_name(&self) -> &'static str {
        "TranslateY"
    }

    /// `GetOpacityPropertyName`.
    pub fn opacity_property_name(&self) -> &'static str {
        "Opacity"
    }

    /// `GetScaleXPropertyName`.
    pub fn scale_x_property_name(&self) -> &'static str {
        "ScaleX"
    }

    /// `GetScaleYPropertyName`.
    pub fn scale_y_property_name(&self) -> &'static str {
        "ScaleY"
    }

    /// `GetClipScaleXPropertyName`.
    pub fn clip_scale_x_property_name(&self) -> &'static str {
        "ClipScaleX"
    }

    /// `GetClipScaleYPropertyName`.
    pub fn clip_scale_y_property_name(&self) -> &'static str {
        "ClipScaleY"
    }

    /// `GetClipTranslateXPropertyName`.
    pub fn clip_translate_x_property_name(&self) -> &'static str {
        "ClipTranslateX"
    }

    /// `GetClipTranslateYPropertyName`.
    pub fn clip_translate_y_property_name(&self) -> &'static str {
        "ClipTranslateY"
    }

    /// `SetAdditionalTime` (milliseconds).
    pub fn set_additional_time(&mut self, time: i64) {
        self.additional_time = time;
    }

    /// `GetAdditionalTime` (milliseconds).
    pub fn get_additional_time(&self) -> i64 {
        self.additional_time
    }

    /// `SetOverrideInitialOpacity`.
    pub fn set_override_initial_opacity(&mut self, initial_opacity: f64) {
        self.initial_opacity = Some(initial_opacity);
    }

    /// The clip-layer origin recorded by `SetClipOriginValues` (no target property exists in
    /// the API model until `TransitionTarget` lands in plan 04-12).
    pub fn clip_origin(&self) -> Option<(f32, f32)> {
        self.clip_origin
    }

    /// Points `timeline` at the object and property named by `property_name`.
    fn assign_target(
        &mut self,
        timeline: &Strong<DependencyObject>,
        property_name: &str,
    ) -> bool {
        if let Some(property) = element_property(property_name) {
            if let Some(target) = &self.target {
                let _ = Storyboard::set_target(timeline, target);
            } else if let Some(name) = &self.target_name {
                let _ = Storyboard::set_target_name(timeline, name);
            } else {
                return false;
            }
            Storyboard::set_target_property_index(timeline, PropertyIndex(property));
            return true;
        }
        let Some(property) = composite_property(property_name) else {
            return false;
        };
        let transform = if is_clip_property(property_name) {
            self.ensure_clip_transform()
        } else {
            match self.ensure_render_transform() {
                Some(transform) => transform,
                None => return false,
            }
        };
        let _ = Storyboard::set_target(timeline, &transform);
        Storyboard::set_target_property_index(timeline, PropertyIndex(property));
        true
    }

    /// The element's `CompositeTransform` (reused when `RenderTransform` already is one, else
    /// created and installed on `RenderTransform`).
    fn ensure_render_transform(&mut self) -> Option<Strong<DependencyObject>> {
        if let Some(transform) = &self.render_transform {
            return Some(transform.clone());
        }
        let target = self.target.clone()?;
        if let Value::Object(existing) =
            target.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM))
            && metadata_api::is_assignable_from(
                TypeIndex(TYPE_COMPOSITETRANSFORM),
                existing.type_index(),
            )
        {
            self.render_transform = Some(existing.clone());
            return Some(existing);
        }
        let transform = CompositeTransform::create();
        let _ = target.set_value(
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
            Value::Object(transform.clone()),
        );
        self.render_transform = Some(transform.clone());
        Some(transform)
    }

    /// The clip-layer `CompositeTransform` (owned by the generated timelines; see the module
    /// note on `TransitionTarget`).
    fn ensure_clip_transform(&mut self) -> Strong<DependencyObject> {
        self.clip_transform
            .get_or_insert_with(CompositeTransform::create)
            .clone()
    }

    /// The clip-layer `CompositeTransform`, when this helper created one. The caller keeps it
    /// alive for the lifetime of the generated storyboard (the timelines hold it weakly).
    pub fn clip_transform(&self) -> Option<Strong<DependencyObject>> {
        self.clip_transform.clone()
    }

    /// `ThemeGeneratorHelper::RegisterKeyFrame`: one key frame on the property's timeline.
    pub fn register_key_frame(
        &mut self,
        target_property_name: &str,
        value: f64,
        begintime: i64,
        duration: i64,
        easing: Option<TimingFunction>,
    ) {
        let key_frame = match easing {
            None => DiscreteDoubleKeyFrame::create(),
            Some(easing) if easing.is_linear() || self.only_generate_steady_state => {
                LinearDoubleKeyFrame::create()
            }
            Some(easing) => {
                let frame = SplineDoubleKeyFrame::create();
                if let Some(spline) = SplineDoubleKeyFrame::key_spline(&frame) {
                    let _ = KeySpline::set_control_point1(
                        &spline,
                        Point {
                            x: f64::from(easing.cp2.0),
                            y: f64::from(easing.cp2.1),
                        },
                    );
                    let _ = KeySpline::set_control_point2(
                        &spline,
                        Point {
                            x: f64::from(easing.cp3.0),
                            y: f64::from(easing.cp3.1),
                        },
                    );
                }
                frame
            }
        };

        let index = self
            .animations
            .iter()
            .position(|(name, _)| name == target_property_name);
        let animation = match index {
            Some(index) => self.animations[index].1.clone(),
            None => {
                let animation = DoubleAnimationUsingKeyFrames::create();
                // Theme-generated timelines tick on the UI thread even when the target is a
                // transform with no parent element (WinUI's IsThemeGenerated timelines; the
                // 04-03 engine has no such flag, so the dependent opt-in is set).
                let _ = animation.set_value(
                    PropertyIndex(PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION),
                    Value::Bool(true),
                );
                let _ = self.assign_target(&animation, target_property_name);
                if begintime > 0 && !self.only_generate_steady_state {
                    self.begintime = begintime;
                    let _ = animation.set_value(
                        PropertyIndex(PROP_TIMELINE_BEGINTIME),
                        Value::Struct(StructValue::TimeSpan(self.begintime * 10_000)),
                    );
                }
                let _ = Storyboard::add_child(&self.storyboard, &animation);
                self.animations
                    .push((target_property_name.to_string(), animation.clone()));
                animation
            }
        };

        let Some(collection) = DoubleAnimationUsingKeyFrames::key_frames(&animation) else {
            return;
        };
        if self.only_generate_steady_state {
            key_frame_collection::clear(&collection);
        }
        let _ = key_frame_collection::add(&collection, &key_frame);

        // Correct for the begin time set on the timeline.
        let time = if self.only_generate_steady_state {
            0
        } else {
            begintime + duration - self.begintime
        };
        let _ = key_frame.set_value(
            PropertyIndex(PROP_DOUBLEKEYFRAME_KEYTIME),
            Value::Struct(StructValue::KeyTime(KeyTime {
                time_span_ticks: 10_000 * time,
            })),
        );
        let _ = key_frame.set_value(PropertyIndex(PROP_DOUBLEKEYFRAME_VALUE), Value::F64(value));
    }

    /// `Set2DTransformOriginValues`: writes `TransformOrigin` once per helper as a
    /// zero-duration object key frame on `RenderTransformOrigin`.
    pub fn set_2d_transform_origin_values(&mut self, origin: (f32, f32)) {
        if self.origin_values_set {
            return;
        }
        self.origin_values_set = true;
        let animation = ObjectAnimationUsingKeyFrames::create();
        let _ = animation.set_value(
            PropertyIndex(PROP_OBJECTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION),
            Value::Bool(true),
        );
        let _ = animation.set_value(
            PropertyIndex(PROP_TIMELINE_DURATION),
            Value::Struct(StructValue::Duration(Duration::TimeSpan(0))),
        );
        if let Some(collection) = ObjectAnimationUsingKeyFrames::key_frames(&animation) {
            let frame = DiscreteObjectKeyFrame::create();
            let _ = frame.set_value(
                PropertyIndex(PROP_OBJECTKEYFRAME_KEYTIME),
                Value::Struct(StructValue::KeyTime(KeyTime {
                    time_span_ticks: 0,
                })),
            );
            let _ = frame.set_value(
                PropertyIndex(PROP_OBJECTKEYFRAME_VALUE),
                Value::Struct(StructValue::Point(Point {
                    x: f64::from(origin.0),
                    y: f64::from(origin.1),
                })),
            );
            let _ = key_frame_collection::add(&collection, &frame);
        }
        if self.assign_target(&animation, "TransformOrigin") {
            let _ = Storyboard::add_child(&self.storyboard, &animation);
        }
    }

    /// `SetClipOriginValues`: only the first origin is kept. The clip-layer origin has no
    /// target property in the API model yet (see the module note); it is recorded on the
    /// helper for plan 04-12.
    pub fn set_clip_origin_values(&mut self, origin: (f32, f32)) {
        if self.clip_origin_values_set {
            return;
        }
        self.clip_origin_values_set = true;
        self.clip_origin = Some(origin);
    }
}

/// `ThemeGenerator`: builds the storyboards theme animations and transitions describe.
pub struct ThemeGenerator;

impl ThemeGenerator {
    /// `ThemeGenerator::AddTimelinesForThemeAnimation` (the `timelineCollection` overload):
    /// appends the generated timelines to `storyboard`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_timelines_for_theme_animation(
        storyboard_id: u32,
        target_id: u32,
        target_name: Option<&str>,
        target: Option<&Strong<DependencyObject>>,
        only_generate_steady_state: bool,
        start_offset: (f32, f32),
        destination_offset: (f32, f32),
        storyboard: &Strong<DependencyObject>,
    ) {
        let mut helper = ThemeGeneratorHelper::new(
            start_offset,
            destination_offset,
            target_name,
            target,
            only_generate_steady_state,
            storyboard,
        );
        helper.initialize();
        Self::add_timelines(storyboard_id, target_id, &mut helper);
    }

    /// `ThemeGenerator::AddTimelinesForThemeAnimation(storyboardID, targetID, pHelper)`.
    pub fn add_timelines(
        storyboard_id: u32,
        target_id: u32,
        helper: &mut ThemeGeneratorHelper,
    ) {
        let Some(transforms) = pvl_transforms(storyboard_id, target_id) else {
            return;
        };
        for transform in transforms {
            let easing = timing_function(transform.timing_function);
            match transform.kind {
                TransformType::Translate2D => create_translate_2d_timelines(transform, easing, helper),
                TransformType::Scale2D => create_scale_2d_timelines(transform, easing, helper),
                TransformType::Opacity => create_opacity_timelines(transform, easing, helper),
                TransformType::Clip => create_clip_timelines(transform, easing, helper),
            }
        }
    }
}

/// `CreateTranslate2DTimelines`.
fn create_translate_2d_timelines(
    transform: &ThemeAnimationTransform,
    easing: TimingFunction,
    helper: &mut ThemeGeneratorHelper,
) {
    let start_time = i64::from(transform.start_time) + helper.get_additional_time();
    let duration = i64::from(transform.duration_time);
    if transform.flags & FLAG_HAS_ORIGIN_VALUES != 0
        || transform.flags & FLAG_HAS_INITIAL_VALUES != 0
        || transform.flags ^ FLAG_TARGET_VALUES_USER != 0
    {
        return;
    }
    let (start_x, start_y) = helper.start_offset();
    let (dest_x, dest_y) = helper.destination_offset();
    let tx = helper.translate_x_property_name();
    let ty = helper.translate_y_property_name();
    if start_time > 0 {
        helper.register_key_frame(tx, f64::from(start_x), 0, 0, Some(easing));
        helper.register_key_frame(ty, f64::from(start_y), 0, 0, Some(easing));
    }
    helper.register_key_frame(tx, f64::from(start_x), start_time, 0, Some(easing));
    helper.register_key_frame(tx, f64::from(dest_x), start_time, duration, Some(easing));
    helper.register_key_frame(ty, f64::from(start_y), start_time, 0, Some(easing));
    helper.register_key_frame(ty, f64::from(dest_y), start_time, duration, Some(easing));
}

/// `CreateScale2DTimelines`.
fn create_scale_2d_timelines(
    transform: &ThemeAnimationTransform,
    easing: TimingFunction,
    helper: &mut ThemeGeneratorHelper,
) {
    let start_time = i64::from(transform.start_time) + helper.get_additional_time();
    let sx = helper.scale_x_property_name();
    let sy = helper.scale_y_property_name();
    if transform.flags & FLAG_HAS_ORIGIN_VALUES != 0 {
        helper.set_2d_transform_origin_values((transform.origin_x, transform.origin_y));
    }
    if transform.flags & FLAG_HAS_INITIAL_VALUES != 0 {
        if start_time > 0 {
            helper.register_key_frame(sx, f64::from(transform.initial_x), 0, 0, Some(easing));
            helper.register_key_frame(sy, f64::from(transform.initial_y), 0, 0, Some(easing));
        }
        helper.register_key_frame(sx, f64::from(transform.initial_x), start_time, 0, Some(easing));
        helper.register_key_frame(sy, f64::from(transform.initial_y), start_time, 0, Some(easing));
    }
    let duration = i64::from(transform.duration_time);
    helper.register_key_frame(sx, f64::from(transform.x), start_time, duration, Some(easing));
    helper.register_key_frame(sy, f64::from(transform.y), start_time, duration, Some(easing));
}

/// `CreateOpacityTimelines`.
fn create_opacity_timelines(
    transform: &ThemeAnimationTransform,
    easing: TimingFunction,
    helper: &mut ThemeGeneratorHelper,
) {
    let start_time = i64::from(transform.start_time) + helper.get_additional_time();
    let duration = i64::from(transform.duration_time);
    let name = helper.opacity_property_name();
    if helper.initial_opacity.is_some() || transform.flags & FLAG_HAS_INITIAL_VALUES != 0 {
        if start_time > 0 {
            helper.register_key_frame(
                name,
                f64::from(transform.initial_opacity),
                0,
                0,
                Some(easing),
            );
        }
        helper.register_key_frame(
            name,
            f64::from(transform.initial_opacity),
            start_time,
            0,
            Some(easing),
        );
    }
    helper.register_key_frame(
        name,
        f64::from(transform.opacity),
        start_time,
        duration,
        Some(easing),
    );
}

/// `CreateClipTimelines`.
fn create_clip_timelines(
    transform: &ThemeAnimationTransform,
    easing: TimingFunction,
    helper: &mut ThemeGeneratorHelper,
) {
    let start_time = i64::from(transform.start_time) + helper.get_additional_time();
    if transform.flags & FLAG_HAS_ORIGIN_VALUES != 0 {
        helper.set_clip_origin_values((transform.origin_x, transform.origin_y));
    } else {
        return;
    }
    if transform.flags & FLAG_HAS_INITIAL_VALUES == 0 {
        return;
    }
    let duration = i64::from(transform.duration_time);
    let x_name = helper.clip_scale_x_property_name();
    let y_name = helper.clip_scale_y_property_name();
    if transform.initial_x != transform.x {
        if start_time > 0 {
            helper.register_key_frame(
                x_name,
                f64::from(transform.initial_x),
                0,
                0,
                Some(easing),
            );
        }
        helper.register_key_frame(
            x_name,
            f64::from(transform.initial_x),
            start_time,
            0,
            Some(easing),
        );
        helper.register_key_frame(x_name, f64::from(transform.x), start_time, duration, Some(easing));
    }
    if transform.initial_y != transform.y {
        // WinUI quirk (kept): the Y lock key frame goes to the ClipScaleX timeline.
        if start_time > 0 {
            helper.register_key_frame(
                x_name,
                f64::from(transform.initial_y),
                0,
                0,
                Some(easing),
            );
        }
        helper.register_key_frame(
            y_name,
            f64::from(transform.initial_y),
            start_time,
            0,
            Some(easing),
        );
        helper.register_key_frame(y_name, f64::from(transform.y), start_time, duration, Some(easing));
    }
}
