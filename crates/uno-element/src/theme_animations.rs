//! The `*ThemeAnimation` classes: storyboard-generator animations that target element
//! properties (ANIM-03, D-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeAnimations.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeAnimationBase_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DrillInThemeAnimation_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DrillOutThemeAnimation_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SplitOpenThemeAnimation_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SplitCloseThemeAnimation_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SwipeHintThemeAnimation_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/EntranceThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AddDeleteThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RepositionThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ReorderThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/LayoutTransition_partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/FadeInThemeAnimation.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/FadeOutThemeAnimation.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/RepositionThemeAnimation.cs
//! Implements: Microsoft.UI.Xaml.Media.Animation.EntranceThemeTransition
//! Implements: Microsoft.UI.Xaml.Media.Animation.AddDeleteThemeTransition
//! Implements: Microsoft.UI.Xaml.Media.Animation.RepositionThemeTransition
//! Implements: Microsoft.UI.Xaml.Media.Animation.ReorderThemeTransition
//! Implements: Microsoft.UI.Xaml.Media.Animation.FadeInThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.FadeOutThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.PopInThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.PopOutThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.PointerUpThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.PointerDownThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.RepositionThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.DragItemThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.DragOverThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.DrillInThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.DrillOutThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.DropTargetItemThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.SplitOpenThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.SplitCloseThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.SwipeBackThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.SwipeHintThemeAnimation
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeAnimation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratorHelper.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratedTimeline.cs
//!
//! Every type derives from `Timeline` in the API model and chains its vtable to the
//! `uno-anim` `Timeline` base (so `SpeedRatio` validation is shared). Its `create_timelines`
//! function reads the type's own DPs and builds a storyboard through
//! [`crate::theme_generator::ThemeGenerator`]; [`crate::theme_animation_base::ThemeAnimationBase`]
//! resolves the target, generates and begins it.
//!
//! Boundaries owned by later plans (D-07 split): `PointerDown`/`PointerUp` use a fixed
//! depression on the element's `CompositeTransform` instead of WinUI's `PlaneProjection` tilt
//! and pointer-scrubbed `PointerAnimationUsingKeyFrames` (neither type is in the API model);
//! `SplitOpen`/`SplitClose` compute their clip transforms and target the clip layer's
//! `CompositeTransform` (not yet attached to rendering until `TransitionTarget` lands in
//! plan 04-12).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_anim::{Storyboard, StoryboardError, register_completed_callback};
use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::{ClassVTable, DependencyObject, LocalValue, Value, namescope};

use crate::theme_generator::{
    TA_DRAGBETWEENENTER_AFFECTED, TA_DRAGSOURCESTART_AFFECTED, TA_DRAGSOURCESTART_DRAGSOURCE,
    TA_FADEIN_SHOWN, TA_FADEOUT_HIDDEN, TA_REPOSITION_TARGET, TA_SWIPEDESELECT_DESELECTED,
    TA_SHOWPOPUP_TARGET, TA_HIDEPOPUP_TARGET, TAS_DRAGBETWEENENTER, TAS_DRAGSOURCESTART,
    TAS_FADEIN, TAS_FADEOUT, TAS_HIDEPOPUP, TAS_REPOSITION, TAS_SHOWPOPUP, TAS_SWIPEDESELECT,
    ThemeGenerator, ThemeGeneratorHelper, TimingFunction,
};
use crate::ui_element::UIElement;

/// `AnimationDirection` values (`Left = 0`, `Top = 1`, `Right = 2`, `Bottom = 3`).
const DIRECTION_LEFT: i64 = 0;
const DIRECTION_TOP: i64 = 1;
const DIRECTION_RIGHT: i64 = 2;
const DIRECTION_BOTTOM: i64 = 3;

const EASING_DRILL_SCALE: TimingFunction = TimingFunction {
    cp2: (0.1, 0.9),
    cp3: (0.2, 1.0),
};
const EASING_DRILL_OPACITY: TimingFunction = TimingFunction {
    cp2: (0.17, 0.17),
    cp3: (0.0, 1.0),
};
const EASING_DRILL_OUT_ENTRANCE_SCALE: TimingFunction = TimingFunction {
    cp2: (0.12, 0.0),
    cp3: (0.0, 1.0),
};
const EASING_POINTER: TimingFunction = TimingFunction {
    cp2: (0.1, 0.25),
    cp3: (0.75, 0.9),
};
const EASING_SPLIT: TimingFunction = TimingFunction {
    cp2: (0.0, 0.0),
    cp3: (0.0, 1.0),
};
const EASING_SWIPE_HINT: TimingFunction = TimingFunction {
    cp2: (0.1, 0.9),
    cp3: (0.2, 1.0),
};

/// Reads an `f64` dependency property (0.0 when unset).
pub(crate) fn f64_property(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

/// Reads an enum dependency property (0 when unset).
pub(crate) fn enum_property(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

fn string_property(object: &DependencyObject, property: u32) -> Option<String> {
    match object.get_value(PropertyIndex(property)) {
        Value::Str(name) if !name.is_empty() => Some(name.to_string()),
        _ => None,
    }
}

fn object_property(object: &DependencyObject, property: u32) -> Option<Strong<DependencyObject>> {
    match object.get_value(PropertyIndex(property)) {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// Resolves an object DP first, then its paired name DP through the namescope (T-04-25).
fn resolve_target_property(
    animation: &Strong<DependencyObject>,
    target_property: u32,
    name_property: u32,
) -> Result<Option<Strong<DependencyObject>>, StoryboardError> {
    if let Some(target) = object_property(animation, target_property) {
        return Ok(Some(target));
    }
    let Some(name) = string_property(animation, name_property) else {
        return Ok(None);
    };
    if let Some(found) = namescope::find_name(animation, &name) {
        return Ok(Some(found));
    }
    diagnostics::record(
        DiagnosticKind::StoryboardTargetUnresolved,
        animation,
        None,
        &name,
        "ThemeAnimation target name did not resolve in the namescope",
    );
    Err(StoryboardError::InvalidTarget(name))
}

macro_rules! theme_animation_type {
    ($name:ident, $type_index:ident, $vtable:ident, $create:ident, $timelines:ident) => {
        pub(crate) static $vtable: ClassVTable = ClassVTable {
            type_index: TypeIndex($type_index),
            base: Some(uno_anim::timeline_vtable()),
            create: Some($create),
            validate_set: Some(uno_anim::timeline_validate_set),
            drain_class_data: Some(crate::theme_animation_base::drain_theme_animation),
            ..ClassVTable::EMPTY
        };

        fn $create(type_index: TypeIndex) -> Strong<DependencyObject> {
            crate::theme_animation_base::create_theme_animation(type_index, &$vtable, $timelines)
        }

        impl $name {
            /// The class vtable, for activation by name.
            pub const fn class_vtable() -> &'static ClassVTable {
                &$vtable
            }

            /// `new <Name>()`.
            pub fn create() -> Strong<DependencyObject> {
                $create(TypeIndex($type_index))
            }
        }
    };
}

/// One PVL-driven theme animation: build a storyboard with `ThemeGenerator` for the given
/// storyboard/target ids and offsets.
fn pvl_storyboard(
    target: &Strong<DependencyObject>,
    storyboard_id: u32,
    target_id: u32,
    start_offset: (f32, f32),
    destination_offset: (f32, f32),
) -> Strong<DependencyObject> {
    let storyboard = Storyboard::create();
    ThemeGenerator::add_timelines_for_theme_animation(
        storyboard_id,
        target_id,
        None,
        Some(target),
        false,
        start_offset,
        destination_offset,
        &storyboard,
    );
    storyboard
}

// ---- FadeInThemeAnimation ------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.FadeInThemeAnimation`.
pub struct FadeInThemeAnimation;
theme_animation_type!(
    FadeInThemeAnimation,
    TYPE_FADEINTHEMEANIMATION,
    FADE_IN_THEME_ANIMATION_VTABLE,
    create_fade_in_theme_animation,
    fade_in_timelines
);

fn fade_in_timelines(
    _animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    Ok(pvl_storyboard(
        target,
        TAS_FADEIN,
        TA_FADEIN_SHOWN,
        (0.0, 0.0),
        (0.0, 0.0),
    ))
}

// ---- FadeOutThemeAnimation -----------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.FadeOutThemeAnimation`.
pub struct FadeOutThemeAnimation;
theme_animation_type!(
    FadeOutThemeAnimation,
    TYPE_FADEOUTTHEMEANIMATION,
    FADE_OUT_THEME_ANIMATION_VTABLE,
    create_fade_out_theme_animation,
    fade_out_timelines
);

fn fade_out_timelines(
    _animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    Ok(pvl_storyboard(
        target,
        TAS_FADEOUT,
        TA_FADEOUT_HIDDEN,
        (0.0, 0.0),
        (0.0, 0.0),
    ))
}

// ---- PopInThemeAnimation -------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.PopInThemeAnimation`.
pub struct PopInThemeAnimation;
theme_animation_type!(
    PopInThemeAnimation,
    TYPE_POPINTHEMEANIMATION,
    POP_IN_THEME_ANIMATION_VTABLE,
    create_pop_in_theme_animation,
    pop_in_timelines
);

fn pop_in_timelines(
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let x = f64_property(animation, PROP_POPINTHEMEANIMATION_FROMHORIZONTALOFFSET);
    let y = f64_property(animation, PROP_POPINTHEMEANIMATION_FROMVERTICALOFFSET);
    Ok(pvl_storyboard(
        target,
        TAS_SHOWPOPUP,
        TA_SHOWPOPUP_TARGET,
        (x as f32, y as f32),
        (0.0, 0.0),
    ))
}

// ---- PopOutThemeAnimation ------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.PopOutThemeAnimation`.
pub struct PopOutThemeAnimation;
theme_animation_type!(
    PopOutThemeAnimation,
    TYPE_POPOUTTHEMEANIMATION,
    POP_OUT_THEME_ANIMATION_VTABLE,
    create_pop_out_theme_animation,
    pop_out_timelines
);

fn pop_out_timelines(
    _animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    Ok(pvl_storyboard(
        target,
        TAS_HIDEPOPUP,
        TA_HIDEPOPUP_TARGET,
        (0.0, 0.0),
        (0.0, 0.0),
    ))
}

// ---- PointerDownThemeAnimation -------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.PointerDownThemeAnimation`.
pub struct PointerDownThemeAnimation;
theme_animation_type!(
    PointerDownThemeAnimation,
    TYPE_POINTERDOWNTHEMEANIMATION,
    POINTER_DOWN_THEME_ANIMATION_VTABLE,
    create_pointer_down_theme_animation,
    pointer_down_timelines
);

/// WinUI's `maxScaleFactor` (0.97) and the 10 ms gesture-registration delay.
const POINTER_DOWN_MAX_SCALE: f64 = 0.97;
const POINTER_DOWN_BEGIN_TIME_MS: i64 = 10;
const POINTER_DOWN_DURATION_MS: i64 = 167;

fn pointer_down_timelines(
    _animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let storyboard = Storyboard::create();
    let mut helper = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (0.0, 0.0),
        None,
        Some(target),
        false,
        &storyboard,
    );
    helper.initialize();
    let sx = helper.scale_x_property_name();
    let sy = helper.scale_y_property_name();
    helper.register_key_frame(
        sx,
        1.0,
        POINTER_DOWN_BEGIN_TIME_MS,
        0,
        Some(EASING_POINTER),
    );
    helper.register_key_frame(
        sx,
        POINTER_DOWN_MAX_SCALE,
        POINTER_DOWN_BEGIN_TIME_MS,
        POINTER_DOWN_DURATION_MS,
        Some(EASING_POINTER),
    );
    helper.register_key_frame(
        sy,
        1.0,
        POINTER_DOWN_BEGIN_TIME_MS,
        0,
        Some(EASING_POINTER),
    );
    helper.register_key_frame(
        sy,
        POINTER_DOWN_MAX_SCALE,
        POINTER_DOWN_BEGIN_TIME_MS,
        POINTER_DOWN_DURATION_MS,
        Some(EASING_POINTER),
    );
    // Scale symmetrically about the element centre (WinUI sets the CompositeTransform's
    // CenterX/CenterY to half the actual size).
    if let Some(transform) = object_property(target, PROP_UIELEMENT_RENDERTRANSFORM) {
        let size = UIElement::render_size(target);
        let _ = transform.set_value(
            PropertyIndex(PROP_COMPOSITETRANSFORM_CENTERX),
            Value::F64(f64::from(size.width) / 2.0),
        );
        let _ = transform.set_value(
            PropertyIndex(PROP_COMPOSITETRANSFORM_CENTERY),
            Value::F64(f64::from(size.height) / 2.0),
        );
    }
    Ok(storyboard)
}

// ---- PointerUpThemeAnimation ---------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.PointerUpThemeAnimation`.
pub struct PointerUpThemeAnimation;
theme_animation_type!(
    PointerUpThemeAnimation,
    TYPE_POINTERUPTHEMEANIMATION,
    POINTER_UP_THEME_ANIMATION_VTABLE,
    create_pointer_up_theme_animation,
    pointer_up_timelines
);

impl PointerUpThemeAnimation {
    /// Test diagnostics: live PointerUp completion links.
    pub fn pending_link_count() -> usize {
        POINTER_UP_LINKS.with(|links| links.borrow().len())
    }
}

/// WinUI's PointerUp hold/duration: begin at 150 ms, run for 200 ms.
const POINTER_UP_BEGIN_TIME_MS: i64 = 150;
const POINTER_UP_DURATION_MS: i64 = 200;

thread_local! {
    /// Live PointerUp completion links: (token, target element, storyboard), both weak.
    #[allow(clippy::type_complexity)]
    static POINTER_UP_LINKS: RefCell<Vec<(u64, Weak<DependencyObject>, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_POINTER_UP_TOKEN: Cell<u64> = const { Cell::new(1) };
}

/// `PointerUpThemeAnimation::OnTimelineCompleted`: removes the RenderTransform the tilt
/// animation attached (WinUI clears Projection and RenderTransform).
extern "C" fn pointer_up_completed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut uno_props::RoutedEventArgs,
) {
    let id = ctx as usize as u64;
    let target = POINTER_UP_LINKS.with(|links| {
        let mut links = links.borrow_mut();
        let index = links.iter().position(|(key, _, _)| *key == id)?;
        Some(links.remove(index).1)
    });
    if let Some(target) = target.and_then(|weak| weak.upgrade()) {
        let _ = target.clear_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM));
    }
}

fn pointer_up_timelines(
    _animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let storyboard = Storyboard::create();
    // WinUI only generates PointerUp timelines when the element is tilted (it has a
    // projection and a render transform); the projection is not modelled, so require the
    // CompositeTransform the PointerDown generator installs.
    let has_transform = object_property(target, PROP_UIELEMENT_RENDERTRANSFORM).is_some();
    if !has_transform {
        return Ok(storyboard);
    }
    let mut helper = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (0.0, 0.0),
        None,
        Some(target),
        false,
        &storyboard,
    );
    helper.initialize();
    let sx = helper.scale_x_property_name();
    let sy = helper.scale_y_property_name();
    helper.register_key_frame(
        sx,
        1.0,
        POINTER_UP_BEGIN_TIME_MS,
        POINTER_UP_DURATION_MS,
        Some(EASING_POINTER),
    );
    helper.register_key_frame(
        sy,
        1.0,
        POINTER_UP_BEGIN_TIME_MS,
        POINTER_UP_DURATION_MS,
        Some(EASING_POINTER),
    );
    let token = NEXT_POINTER_UP_TOKEN.with(|next| {
        let token = next.get();
        next.set(token + 1);
        token
    });
    POINTER_UP_LINKS.with(|links| {
        let mut links = links.borrow_mut();
        // A stopped or handed-off run never fires Completed, but ThemeAnimationBase drops its
        // storyboard, so its link is dead once the storyboard is gone (WR-03).
        // ponytail: pruned lazily on push, so at most one stale entry per live storyboard
        // lingers; remove the link in ThemeAnimationBase::stop if that ever matters.
        links.retain(|(_, _, storyboard)| storyboard.upgrade().is_some());
        links.push((token, target.downgrade(), storyboard.downgrade()));
    });
    let ctx = std::ptr::without_provenance_mut::<c_void>(token as usize);
    let _ = register_completed_callback(&storyboard, pointer_up_completed, ctx, None);
    Ok(storyboard)
}

// ---- RepositionThemeAnimation --------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.RepositionThemeAnimation`.
pub struct RepositionThemeAnimation;
theme_animation_type!(
    RepositionThemeAnimation,
    TYPE_REPOSITIONTHEMEANIMATION,
    REPOSITION_THEME_ANIMATION_VTABLE,
    create_reposition_theme_animation,
    reposition_timelines
);

fn reposition_timelines(
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let x = f64_property(animation, PROP_REPOSITIONTHEMEANIMATION_FROMHORIZONTALOFFSET);
    let y = f64_property(animation, PROP_REPOSITIONTHEMEANIMATION_FROMVERTICALOFFSET);
    Ok(pvl_storyboard(
        target,
        TAS_REPOSITION,
        TA_REPOSITION_TARGET,
        (x as f32, y as f32),
        (0.0, 0.0),
    ))
}

// ---- DragItemThemeAnimation ----------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.DragItemThemeAnimation`.
pub struct DragItemThemeAnimation;
theme_animation_type!(
    DragItemThemeAnimation,
    TYPE_DRAGITEMTHEMEANIMATION,
    DRAG_ITEM_THEME_ANIMATION_VTABLE,
    create_drag_item_theme_animation,
    drag_item_timelines
);

fn drag_item_timelines(
    _animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    Ok(pvl_storyboard(
        target,
        TAS_DRAGSOURCESTART,
        TA_DRAGSOURCESTART_DRAGSOURCE,
        (0.0, 0.0),
        (0.0, 0.0),
    ))
}

// ---- DragOverThemeAnimation ----------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.DragOverThemeAnimation`.
pub struct DragOverThemeAnimation;
theme_animation_type!(
    DragOverThemeAnimation,
    TYPE_DRAGOVERTHEMEANIMATION,
    DRAG_OVER_THEME_ANIMATION_VTABLE,
    create_drag_over_theme_animation,
    drag_over_timelines
);

fn drag_over_timelines(
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let offset = f64_property(animation, PROP_DRAGOVERTHEMEANIMATION_TOOFFSET) as f32;
    let direction = enum_property(animation, PROP_DRAGOVERTHEMEANIMATION_DIRECTION);
    let destination = match direction {
        DIRECTION_TOP => (0.0, -offset),
        DIRECTION_BOTTOM => (0.0, offset),
        DIRECTION_RIGHT => (offset, 0.0),
        DIRECTION_LEFT => (-offset, 0.0),
        _ => (0.0, 0.0),
    };
    Ok(pvl_storyboard(
        target,
        TAS_DRAGBETWEENENTER,
        TA_DRAGBETWEENENTER_AFFECTED,
        (0.0, 0.0),
        destination,
    ))
}

// ---- DrillInThemeAnimation -----------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.DrillInThemeAnimation`.
pub struct DrillInThemeAnimation;
theme_animation_type!(
    DrillInThemeAnimation,
    TYPE_DRILLINTHEMEANIMATION,
    DRILL_IN_THEME_ANIMATION_VTABLE,
    create_drill_in_theme_animation,
    drill_in_timelines
);

/// `DrillInThemeAnimation` constants (`DrillInThemeAnimation_Partial.h`).
const DRILL_IN_AWAY_SCALE_DURATION: i64 = 100;
const DRILL_IN_AWAY_OPACITY_DURATION: i64 = 100;
const DRILL_IN_TO_BEGIN_TIME: i64 = 100;
const DRILL_IN_TO_SCALE_DURATION: i64 = 783 + DRILL_IN_TO_BEGIN_TIME;
const DRILL_IN_TO_OPACITY_DURATION: i64 = 333 + DRILL_IN_TO_BEGIN_TIME;

fn drill_in_timelines(
    animation: &Strong<DependencyObject>,
    _target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let storyboard = Storyboard::create();
    let entrance = resolve_target_property(
        animation,
        PROP_DRILLINTHEMEANIMATION_ENTRANCETARGET,
        PROP_DRILLINTHEMEANIMATION_ENTRANCETARGETNAME,
    )?;
    let exit = resolve_target_property(
        animation,
        PROP_DRILLINTHEMEANIMATION_EXITTARGET,
        PROP_DRILLINTHEMEANIMATION_EXITTARGETNAME,
    )?;
    let (Some(entrance), Some(exit)) = (entrance, exit) else {
        return Ok(storyboard);
    };

    // Exit.
    let mut exit_helper = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (0.0, 0.0),
        None,
        Some(&exit),
        false,
        &storyboard,
    );
    exit_helper.initialize();
    exit_helper.set_2d_transform_origin_values((0.5, 0.5));
    let sx = exit_helper.scale_x_property_name();
    let sy = exit_helper.scale_y_property_name();
    let opacity = exit_helper.opacity_property_name();
    exit_helper.register_key_frame(sx, 1.0, 0, 0, Some(EASING_DRILL_SCALE));
    exit_helper.register_key_frame(
        sx,
        1.04,
        0,
        DRILL_IN_AWAY_SCALE_DURATION,
        Some(EASING_DRILL_SCALE),
    );
    exit_helper.register_key_frame(sy, 1.0, 0, 0, Some(EASING_DRILL_SCALE));
    exit_helper.register_key_frame(
        sy,
        1.04,
        0,
        DRILL_IN_AWAY_SCALE_DURATION,
        Some(EASING_DRILL_SCALE),
    );
    exit_helper.register_key_frame(opacity, 1.0, 0, 0, Some(EASING_DRILL_OPACITY));
    exit_helper.register_key_frame(
        opacity,
        0.0,
        0,
        DRILL_IN_AWAY_OPACITY_DURATION,
        Some(EASING_DRILL_OPACITY),
    );

    // Entrance.
    let mut entrance_helper = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (0.0, 0.0),
        None,
        Some(&entrance),
        false,
        &storyboard,
    );
    entrance_helper.initialize();
    entrance_helper.set_2d_transform_origin_values((0.5, 0.5));
    let sx = entrance_helper.scale_x_property_name();
    let sy = entrance_helper.scale_y_property_name();
    let opacity = entrance_helper.opacity_property_name();
    entrance_helper.register_key_frame(sx, 0.94, 0, 0, Some(EASING_DRILL_SCALE));
    entrance_helper.register_key_frame(
        sx,
        0.94,
        0,
        DRILL_IN_TO_BEGIN_TIME,
        Some(EASING_DRILL_SCALE),
    );
    entrance_helper.register_key_frame(
        sx,
        1.0,
        DRILL_IN_TO_BEGIN_TIME,
        DRILL_IN_TO_SCALE_DURATION,
        Some(EASING_DRILL_SCALE),
    );
    entrance_helper.register_key_frame(sy, 0.94, 0, 0, Some(EASING_DRILL_SCALE));
    entrance_helper.register_key_frame(
        sy,
        0.94,
        0,
        DRILL_IN_TO_BEGIN_TIME,
        Some(EASING_DRILL_SCALE),
    );
    entrance_helper.register_key_frame(
        sy,
        1.0,
        DRILL_IN_TO_BEGIN_TIME,
        DRILL_IN_TO_SCALE_DURATION,
        Some(EASING_DRILL_SCALE),
    );
    entrance_helper.register_key_frame(opacity, 0.0, 0, 0, Some(EASING_DRILL_OPACITY));
    entrance_helper.register_key_frame(
        opacity,
        0.0,
        0,
        DRILL_IN_TO_BEGIN_TIME,
        Some(EASING_DRILL_OPACITY),
    );
    entrance_helper.register_key_frame(
        opacity,
        1.0,
        DRILL_IN_TO_BEGIN_TIME,
        DRILL_IN_TO_OPACITY_DURATION,
        Some(EASING_DRILL_OPACITY),
    );

    Ok(storyboard)
}

// ---- DrillOutThemeAnimation ----------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.DrillOutThemeAnimation`.
pub struct DrillOutThemeAnimation;
theme_animation_type!(
    DrillOutThemeAnimation,
    TYPE_DRILLOUTTHEMEANIMATION,
    DRILL_OUT_THEME_ANIMATION_VTABLE,
    create_drill_out_theme_animation,
    drill_out_timelines
);

/// `DrillOutThemeAnimation` constants (`DrillOutThemeAnimation_Partial.h`).
const DRILL_OUT_AWAY_SCALE_DURATION: i64 = 100;
const DRILL_OUT_AWAY_OPACITY_DURATION: i64 = 100;
const DRILL_OUT_TO_BEGIN_TIME: i64 = 100;
const DRILL_OUT_TO_SCALE_DURATION: i64 = 333 + DRILL_OUT_TO_BEGIN_TIME;
const DRILL_OUT_TO_OPACITY_DURATION: i64 = 333 + DRILL_OUT_TO_BEGIN_TIME;

fn drill_out_timelines(
    animation: &Strong<DependencyObject>,
    _target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let storyboard = Storyboard::create();
    let entrance = resolve_target_property(
        animation,
        PROP_DRILLOUTTHEMEANIMATION_ENTRANCETARGET,
        PROP_DRILLOUTTHEMEANIMATION_ENTRANCETARGETNAME,
    )?;
    let exit = resolve_target_property(
        animation,
        PROP_DRILLOUTTHEMEANIMATION_EXITTARGET,
        PROP_DRILLOUTTHEMEANIMATION_EXITTARGETNAME,
    )?;
    let (Some(entrance), Some(exit)) = (entrance, exit) else {
        return Ok(storyboard);
    };

    // Exit.
    let mut exit_helper = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (0.0, 0.0),
        None,
        Some(&exit),
        false,
        &storyboard,
    );
    exit_helper.initialize();
    exit_helper.set_2d_transform_origin_values((0.5, 0.5));
    let sx = exit_helper.scale_x_property_name();
    let sy = exit_helper.scale_y_property_name();
    let opacity = exit_helper.opacity_property_name();
    exit_helper.register_key_frame(sx, 1.0, 0, 0, Some(EASING_DRILL_SCALE));
    exit_helper.register_key_frame(
        sx,
        0.96,
        0,
        DRILL_OUT_AWAY_SCALE_DURATION,
        Some(EASING_DRILL_SCALE),
    );
    exit_helper.register_key_frame(sy, 1.0, 0, 0, Some(EASING_DRILL_SCALE));
    exit_helper.register_key_frame(
        sy,
        0.96,
        0,
        DRILL_OUT_AWAY_SCALE_DURATION,
        Some(EASING_DRILL_SCALE),
    );
    exit_helper.register_key_frame(opacity, 1.0, 0, 0, Some(EASING_DRILL_OPACITY));
    exit_helper.register_key_frame(
        opacity,
        0.0,
        0,
        DRILL_OUT_AWAY_OPACITY_DURATION,
        Some(EASING_DRILL_OPACITY),
    );

    // Entrance.
    let mut entrance_helper = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (0.0, 0.0),
        None,
        Some(&entrance),
        false,
        &storyboard,
    );
    entrance_helper.initialize();
    entrance_helper.set_2d_transform_origin_values((0.5, 0.5));
    let sx = entrance_helper.scale_x_property_name();
    let sy = entrance_helper.scale_y_property_name();
    let opacity = entrance_helper.opacity_property_name();
    entrance_helper.register_key_frame(sx, 1.06, 0, 0, Some(EASING_DRILL_OUT_ENTRANCE_SCALE));
    entrance_helper.register_key_frame(
        sx,
        1.06,
        0,
        DRILL_OUT_TO_BEGIN_TIME,
        Some(EASING_DRILL_OUT_ENTRANCE_SCALE),
    );
    entrance_helper.register_key_frame(
        sx,
        1.0,
        DRILL_OUT_TO_BEGIN_TIME,
        DRILL_OUT_TO_SCALE_DURATION,
        Some(EASING_DRILL_OUT_ENTRANCE_SCALE),
    );
    entrance_helper.register_key_frame(sy, 1.06, 0, 0, Some(EASING_DRILL_OUT_ENTRANCE_SCALE));
    entrance_helper.register_key_frame(
        sy,
        1.06,
        0,
        DRILL_OUT_TO_BEGIN_TIME,
        Some(EASING_DRILL_OUT_ENTRANCE_SCALE),
    );
    entrance_helper.register_key_frame(
        sy,
        1.0,
        DRILL_OUT_TO_BEGIN_TIME,
        DRILL_OUT_TO_SCALE_DURATION,
        Some(EASING_DRILL_OUT_ENTRANCE_SCALE),
    );
    entrance_helper.register_key_frame(opacity, 0.0, 0, 0, Some(EASING_DRILL_OPACITY));
    entrance_helper.register_key_frame(
        opacity,
        0.0,
        0,
        DRILL_OUT_TO_BEGIN_TIME,
        Some(EASING_DRILL_OPACITY),
    );
    entrance_helper.register_key_frame(
        opacity,
        1.0,
        DRILL_OUT_TO_BEGIN_TIME,
        DRILL_OUT_TO_OPACITY_DURATION,
        Some(EASING_DRILL_OPACITY),
    );

    Ok(storyboard)
}

// ---- DropTargetItemThemeAnimation ----------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.DropTargetItemThemeAnimation`.
pub struct DropTargetItemThemeAnimation;
theme_animation_type!(
    DropTargetItemThemeAnimation,
    TYPE_DROPTARGETITEMTHEMEANIMATION,
    DROP_TARGET_ITEM_THEME_ANIMATION_VTABLE,
    create_drop_target_item_theme_animation,
    drop_target_item_timelines
);

fn drop_target_item_timelines(
    _animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    Ok(pvl_storyboard(
        target,
        TAS_DRAGSOURCESTART,
        TA_DRAGSOURCESTART_AFFECTED,
        (0.0, 0.0),
        (0.0, 0.0),
    ))
}

// ---- SplitOpenThemeAnimation ---------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.SplitOpenThemeAnimation`.
pub struct SplitOpenThemeAnimation;
theme_animation_type!(
    SplitOpenThemeAnimation,
    TYPE_SPLITOPENTHEMEANIMATION,
    SPLIT_OPEN_THEME_ANIMATION_VTABLE,
    create_split_open_theme_animation,
    split_open_timelines
);

/// `SplitOpenThemeAnimation` constants (`SplitOpenThemeAnimation_Partial.h`).
const SPLIT_OPEN_OPACITY_CHANGE_DURATION: i64 = 83;
const SPLIT_OPEN_DURATION: i64 = 250;
const SPLIT_OPEN_CLOSED_RATIO: f64 = 0.50;

fn is_closed_length_unset(animation: &DependencyObject, property: u32) -> bool {
    matches!(
        animation.read_local_value(PropertyIndex(property)),
        LocalValue::Unset
    )
}

/// The clip scale a split animation starts (open) or ends (close) at, with `closed_ratio`
/// used when `ClosedLength` is unset (`SplitOpenThemeAnimation::CreateTimelines`).
fn split_closed_clip_scale(
    closed_ratio: f64,
    opened_length: f64,
    offset_from_center: f64,
    closed_length: Option<f64>,
) -> f64 {
    match closed_length {
        Some(closed_length) => closed_length / opened_length,
        None => {
            let clip_length = opened_length * closed_ratio;
            let max_offset = opened_length * (1.0 - closed_ratio) / 2.0;
            if offset_from_center.abs() > max_offset {
                let pixels_off = (clip_length / 2.0)
                    - (opened_length / 2.0 - offset_from_center.abs());
                pixels_off / opened_length * 2.0 + closed_ratio
            } else {
                closed_ratio
            }
        }
    }
}

fn split_open_timelines(
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let storyboard = Storyboard::create();
    let opened = resolve_target_property(
        animation,
        PROP_SPLITOPENTHEMEANIMATION_OPENEDTARGET,
        PROP_SPLITOPENTHEMEANIMATION_OPENEDTARGETNAME,
    )?
    .or_else(|| Some(target.clone()));
    let content = resolve_target_property(
        animation,
        PROP_SPLITOPENTHEMEANIMATION_CONTENTTARGET,
        PROP_SPLITOPENTHEMEANIMATION_CONTENTTARGETNAME,
    )?;
    let closed = resolve_target_property(
        animation,
        PROP_SPLITOPENTHEMEANIMATION_CLOSEDTARGET,
        PROP_SPLITOPENTHEMEANIMATION_CLOSEDTARGETNAME,
    )?;
    let opened_length = f64_property(animation, PROP_SPLITOPENTHEMEANIMATION_OPENEDLENGTH);
    let Some(opened) = opened else {
        return Ok(storyboard);
    };
    if opened_length == 0.0 {
        return Ok(storyboard);
    }
    let offset_from_center = f64_property(animation, PROP_SPLITOPENTHEMEANIMATION_OFFSETFROMCENTER);
    let content_translate_offset =
        f64_property(animation, PROP_SPLITOPENTHEMEANIMATION_CONTENTTRANSLATIONOFFSET);
    let direction = enum_property(
        animation,
        PROP_SPLITOPENTHEMEANIMATION_CONTENTTRANSLATIONDIRECTION,
    );
    let closed_length = if is_closed_length_unset(
        animation,
        PROP_SPLITOPENTHEMEANIMATION_CLOSEDLENGTH,
    ) {
        None
    } else {
        Some(f64_property(
            animation,
            PROP_SPLITOPENTHEMEANIMATION_CLOSEDLENGTH,
        ))
    };
    let initial_clip_scale_y = split_closed_clip_scale(
        SPLIT_OPEN_CLOSED_RATIO,
        opened_length,
        offset_from_center,
        closed_length,
    );
    let final_clip_scale_y = (0.5 + (offset_from_center / opened_length).abs()) * 2.0;

    // Background: clip and opacity.
    let mut background = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (0.0, 0.0),
        None,
        Some(&opened),
        false,
        &storyboard,
    );
    background.initialize();
    background.set_clip_origin_values((0.0, 0.5));
    let clip_scale_y = background.clip_scale_y_property_name();
    let clip_translate_y = background.clip_translate_y_property_name();
    let opacity = background.opacity_property_name();
    background.register_key_frame(
        clip_scale_y,
        initial_clip_scale_y,
        0,
        0,
        Some(EASING_SPLIT),
    );
    background.register_key_frame(
        clip_scale_y,
        final_clip_scale_y,
        0,
        SPLIT_OPEN_DURATION,
        Some(EASING_SPLIT),
    );
    background.register_key_frame(
        clip_translate_y,
        offset_from_center,
        0,
        0,
        Some(EASING_SPLIT),
    );
    background.register_key_frame(opacity, 1.0, 0, 0, Some(EASING_SPLIT));
    if let Some(transform) = background.clip_transform() {
        owned.push(transform);
    }

    // Content: translation.
    if let Some(content) = content {
        let mut panel = ThemeGeneratorHelper::new(
            (0.0, 0.0),
            (0.0, 0.0),
            None,
            Some(&content),
            false,
            &storyboard,
        );
        panel.initialize();
        if direction == DIRECTION_TOP || direction == DIRECTION_BOTTOM {
            let name = panel.translate_y_property_name();
            let start = if direction == DIRECTION_BOTTOM {
                content_translate_offset
            } else {
                -content_translate_offset
            };
            panel.register_key_frame(name, start, 0, 0, Some(EASING_SPLIT));
            panel.register_key_frame(name, 0.0, 0, SPLIT_OPEN_DURATION, Some(EASING_SPLIT));
        } else {
            let name = panel.translate_x_property_name();
            let start = if direction == DIRECTION_RIGHT {
                content_translate_offset
            } else {
                -content_translate_offset
            };
            panel.register_key_frame(name, start, 0, 0, Some(EASING_SPLIT));
            panel.register_key_frame(name, 0.0, 0, SPLIT_OPEN_DURATION, Some(EASING_SPLIT));
        }
    }

    // Faceplate: opacity 1 -> 0.5.
    if let Some(closed) = closed {
        let mut faceplate = ThemeGeneratorHelper::new(
            (0.0, 0.0),
            (0.0, 0.0),
            None,
            Some(&closed),
            false,
            &storyboard,
        );
        faceplate.initialize();
        let opacity = faceplate.opacity_property_name();
        let linear = TimingFunction::default();
        faceplate.register_key_frame(opacity, 1.0, 0, 0, Some(linear));
        faceplate.register_key_frame(
            opacity,
            0.5,
            0,
            SPLIT_OPEN_OPACITY_CHANGE_DURATION,
            Some(linear),
        );
    }

    Ok(storyboard)
}

// ---- SplitCloseThemeAnimation --------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.SplitCloseThemeAnimation`.
pub struct SplitCloseThemeAnimation;
theme_animation_type!(
    SplitCloseThemeAnimation,
    TYPE_SPLITCLOSETHEMEANIMATION,
    SPLIT_CLOSE_THEME_ANIMATION_VTABLE,
    create_split_close_theme_animation,
    split_close_timelines
);

/// `SplitCloseThemeAnimation` constants (`SplitCloseThemeAnimation_Partial.h`).
const SPLIT_CLOSE_DURATION: i64 = 167;
const SPLIT_CLOSE_OPACITY_CHANGE_DURATION: i64 = 83;
const SPLIT_CLOSE_OPACITY_CHANGE_BEGIN_TIME: i64 =
    SPLIT_CLOSE_DURATION - SPLIT_CLOSE_OPACITY_CHANGE_DURATION;
const SPLIT_CLOSE_CLOSED_RATIO: f64 = 0.15;

fn split_close_timelines(
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let storyboard = Storyboard::create();
    let opened = resolve_target_property(
        animation,
        PROP_SPLITCLOSETHEMEANIMATION_OPENEDTARGET,
        PROP_SPLITCLOSETHEMEANIMATION_OPENEDTARGETNAME,
    )?
    .or_else(|| Some(target.clone()));
    let content = resolve_target_property(
        animation,
        PROP_SPLITCLOSETHEMEANIMATION_CONTENTTARGET,
        PROP_SPLITCLOSETHEMEANIMATION_CONTENTTARGETNAME,
    )?;
    let closed = resolve_target_property(
        animation,
        PROP_SPLITCLOSETHEMEANIMATION_CLOSEDTARGET,
        PROP_SPLITCLOSETHEMEANIMATION_CLOSEDTARGETNAME,
    )?;
    let opened_length = f64_property(animation, PROP_SPLITCLOSETHEMEANIMATION_OPENEDLENGTH);
    let Some(opened) = opened else {
        return Ok(storyboard);
    };
    if opened_length == 0.0 {
        return Ok(storyboard);
    }
    let offset_from_center = f64_property(animation, PROP_SPLITCLOSETHEMEANIMATION_OFFSETFROMCENTER);
    let content_translate_offset =
        f64_property(animation, PROP_SPLITCLOSETHEMEANIMATION_CONTENTTRANSLATIONOFFSET);
    let direction = enum_property(
        animation,
        PROP_SPLITCLOSETHEMEANIMATION_CONTENTTRANSLATIONDIRECTION,
    );
    let closed_length = if is_closed_length_unset(
        animation,
        PROP_SPLITCLOSETHEMEANIMATION_CLOSEDLENGTH,
    ) {
        None
    } else {
        Some(f64_property(
            animation,
            PROP_SPLITCLOSETHEMEANIMATION_CLOSEDLENGTH,
        ))
    };
    let initial_clip_scale_y = (0.5 + (offset_from_center / opened_length).abs()) * 2.0;
    let final_clip_scale_y = split_closed_clip_scale(
        SPLIT_CLOSE_CLOSED_RATIO,
        opened_length,
        offset_from_center,
        closed_length,
    );
    let linear = TimingFunction::default();

    // Background: clip, opacity.
    let mut background = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (0.0, 0.0),
        None,
        Some(&opened),
        false,
        &storyboard,
    );
    background.initialize();
    background.set_clip_origin_values((0.0, 0.5));
    let clip_scale_y = background.clip_scale_y_property_name();
    let clip_translate_y = background.clip_translate_y_property_name();
    let opacity = background.opacity_property_name();
    background.register_key_frame(
        clip_scale_y,
        initial_clip_scale_y,
        0,
        0,
        Some(EASING_SPLIT),
    );
    background.register_key_frame(
        clip_scale_y,
        final_clip_scale_y,
        0,
        SPLIT_CLOSE_DURATION,
        Some(EASING_SPLIT),
    );
    background.register_key_frame(
        clip_translate_y,
        offset_from_center,
        0,
        0,
        Some(EASING_SPLIT),
    );
    background.register_key_frame(opacity, 1.0, 0, 0, Some(linear));
    background.register_key_frame(
        opacity,
        1.0,
        0,
        SPLIT_CLOSE_OPACITY_CHANGE_BEGIN_TIME,
        Some(linear),
    );
    background.register_key_frame(
        opacity,
        0.0,
        SPLIT_CLOSE_OPACITY_CHANGE_BEGIN_TIME,
        SPLIT_CLOSE_OPACITY_CHANGE_DURATION,
        Some(linear),
    );
    if let Some(transform) = background.clip_transform() {
        owned.push(transform);
    }

    // Content: opacity and translation.
    if let Some(content) = content {
        let mut panel = ThemeGeneratorHelper::new(
            (0.0, 0.0),
            (0.0, 0.0),
            None,
            Some(&content),
            false,
            &storyboard,
        );
        panel.initialize();
        let opacity = panel.opacity_property_name();
        panel.register_key_frame(opacity, 1.0, 0, 0, Some(linear));
        panel.register_key_frame(
            opacity,
            1.0,
            0,
            SPLIT_CLOSE_OPACITY_CHANGE_BEGIN_TIME,
            Some(linear),
        );
        panel.register_key_frame(
            opacity,
            0.0,
            SPLIT_CLOSE_OPACITY_CHANGE_BEGIN_TIME,
            SPLIT_CLOSE_OPACITY_CHANGE_DURATION,
            Some(linear),
        );
        if direction == DIRECTION_TOP || direction == DIRECTION_BOTTOM {
            let name = panel.translate_y_property_name();
            let end = if direction == DIRECTION_BOTTOM {
                content_translate_offset
            } else {
                -content_translate_offset
            };
            panel.register_key_frame(name, 0.0, 0, 0, Some(EASING_SPLIT));
            panel.register_key_frame(name, end, 0, SPLIT_CLOSE_DURATION, Some(EASING_SPLIT));
        } else {
            let name = panel.translate_x_property_name();
            let end = if direction == DIRECTION_RIGHT {
                content_translate_offset
            } else {
                -content_translate_offset
            };
            panel.register_key_frame(name, 0.0, 0, 0, Some(EASING_SPLIT));
            panel.register_key_frame(name, end, 0, SPLIT_CLOSE_DURATION, Some(EASING_SPLIT));
        }
    }

    // Faceplate: opacity 0 -> 1.
    if let Some(closed) = closed {
        let mut faceplate = ThemeGeneratorHelper::new(
            (0.0, 0.0),
            (0.0, 0.0),
            None,
            Some(&closed),
            false,
            &storyboard,
        );
        faceplate.initialize();
        let opacity = faceplate.opacity_property_name();
        faceplate.register_key_frame(opacity, 0.0, 0, 0, Some(linear));
        faceplate.register_key_frame(
            opacity,
            0.0,
            0,
            SPLIT_CLOSE_OPACITY_CHANGE_BEGIN_TIME,
            Some(linear),
        );
        faceplate.register_key_frame(
            opacity,
            1.0,
            SPLIT_CLOSE_OPACITY_CHANGE_BEGIN_TIME,
            SPLIT_CLOSE_OPACITY_CHANGE_DURATION,
            Some(linear),
        );
    }

    Ok(storyboard)
}

// ---- SwipeBackThemeAnimation ---------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.SwipeBackThemeAnimation`.
pub struct SwipeBackThemeAnimation;
theme_animation_type!(
    SwipeBackThemeAnimation,
    TYPE_SWIPEBACKTHEMEANIMATION,
    SWIPE_BACK_THEME_ANIMATION_VTABLE,
    create_swipe_back_theme_animation,
    swipe_back_timelines
);

fn swipe_back_timelines(
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let x = f64_property(animation, PROP_SWIPEBACKTHEMEANIMATION_FROMHORIZONTALOFFSET);
    let y = f64_property(animation, PROP_SWIPEBACKTHEMEANIMATION_FROMVERTICALOFFSET);
    Ok(pvl_storyboard(
        target,
        TAS_SWIPEDESELECT,
        TA_SWIPEDESELECT_DESELECTED,
        (x as f32, y as f32),
        (0.0, 0.0),
    ))
}

// ---- SwipeHintThemeAnimation ---------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.SwipeHintThemeAnimation`.
pub struct SwipeHintThemeAnimation;
theme_animation_type!(
    SwipeHintThemeAnimation,
    TYPE_SWIPEHINTTHEMEANIMATION,
    SWIPE_HINT_THEME_ANIMATION_VTABLE,
    create_swipe_hint_theme_animation,
    swipe_hint_timelines
);

fn swipe_hint_timelines(
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    _owned: &mut Vec<Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let x = f64_property(animation, PROP_SWIPEHINTTHEMEANIMATION_TOHORIZONTALOFFSET) as f32;
    let y = f64_property(animation, PROP_SWIPEHINTTHEMEANIMATION_TOVERTICALOFFSET) as f32;
    let storyboard = Storyboard::create();
    let mut helper = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (x, y),
        None,
        Some(target),
        false,
        &storyboard,
    );
    helper.initialize();
    let tx = helper.translate_x_property_name();
    let ty = helper.translate_y_property_name();
    // 1. Animate down: 0..300 ms.
    helper.register_key_frame(tx, f64::from(x), 0, 300, Some(EASING_SWIPE_HINT));
    helper.register_key_frame(ty, f64::from(y), 0, 300, Some(EASING_SWIPE_HINT));
    // 2. Animate back up: 300..600 ms.
    helper.register_key_frame(tx, 0.0, 300, 300, Some(EASING_SWIPE_HINT));
    helper.register_key_frame(ty, 0.0, 300, 300, Some(EASING_SWIPE_HINT));
    Ok(storyboard)
}

// ---- Layout-pass theme transitions (plan 04-12, ANIM-03 part 2) -----------------------------

/// `Microsoft.UI.Xaml.Media.Animation.EntranceThemeTransition`: a transition on an entering
/// element (or its container's `ChildrenTransitions`/`ContentTransitions`) that fades and
/// slides it in from `FromHorizontalOffset`/`FromVerticalOffset` when it enters the live tree.
///
/// Port of `winui@14364e6c src/dxaml/xcp/dxaml/lib/EntranceThemeTransition_Partial.h` and the
/// `EntranceThemeTransition::CreateStoryboardImpl` flow in `LayoutTransition_partial.cpp`. The
/// layout pass drives it (`layout_transition.rs`, Pitfall 7). Defaults are WinUI's
/// (`DependencyProperty.cpp:685-705`): FromHorizontalOffset 0, FromVerticalOffset 28,
/// IsStaggeringEnabled false.
pub struct EntranceThemeTransition;

pub(crate) static ENTRANCE_THEME_TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ENTRANCETHEMETRANSITION),
    base: Some(&crate::transition::TRANSITION_VTABLE),
    create: Some(create_entrance_theme_transition),
    default_value: Some(entrance_theme_transition_default),
    ..ClassVTable::EMPTY
};

fn create_entrance_theme_transition(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &ENTRANCE_THEME_TRANSITION_VTABLE)
}

fn entrance_theme_transition_default(
    _transition: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    match property.0 {
        PROP_ENTRANCETHEMETRANSITION_FROMHORIZONTALOFFSET => Some(Value::F64(0.0)),
        PROP_ENTRANCETHEMETRANSITION_FROMVERTICALOFFSET => Some(Value::F64(28.0)),
        PROP_ENTRANCETHEMETRANSITION_ISSTAGGERINGENABLED => Some(Value::Bool(false)),
        _ => None,
    }
}

impl EntranceThemeTransition {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ENTRANCE_THEME_TRANSITION_VTABLE
    }

    /// `new EntranceThemeTransition()`.
    pub fn create() -> Strong<DependencyObject> {
        create_entrance_theme_transition(TypeIndex(TYPE_ENTRANCETHEMETRANSITION))
    }

    /// `EntranceThemeTransition.FromHorizontalOffset`.
    pub fn from_horizontal_offset(transition: &DependencyObject) -> f64 {
        f64_property(transition, PROP_ENTRANCETHEMETRANSITION_FROMHORIZONTALOFFSET)
    }

    /// `EntranceThemeTransition.FromVerticalOffset`.
    pub fn from_vertical_offset(transition: &DependencyObject) -> f64 {
        f64_property(transition, PROP_ENTRANCETHEMETRANSITION_FROMVERTICALOFFSET)
    }

    /// `EntranceThemeTransition.IsStaggeringEnabled`.
    pub fn is_staggering_enabled(transition: &DependencyObject) -> bool {
        matches!(
            transition.get_value(PropertyIndex(PROP_ENTRANCETHEMETRANSITION_ISSTAGGERINGENABLED)),
            Value::Bool(true)
        )
    }

    /// Sets `EntranceThemeTransition.FromHorizontalOffset`.
    pub fn set_from_horizontal_offset(
        transition: &DependencyObject,
        value: f64,
    ) -> Result<(), uno_props::PropertyError> {
        transition.set_value(
            PropertyIndex(PROP_ENTRANCETHEMETRANSITION_FROMHORIZONTALOFFSET),
            Value::F64(value),
        )
    }

    /// Sets `EntranceThemeTransition.FromVerticalOffset`.
    pub fn set_from_vertical_offset(
        transition: &DependencyObject,
        value: f64,
    ) -> Result<(), uno_props::PropertyError> {
        transition.set_value(
            PropertyIndex(PROP_ENTRANCETHEMETRANSITION_FROMVERTICALOFFSET),
            Value::F64(value),
        )
    }

    /// Sets `EntranceThemeTransition.IsStaggeringEnabled`.
    pub fn set_is_staggering_enabled(
        transition: &DependencyObject,
        value: bool,
    ) -> Result<(), uno_props::PropertyError> {
        transition.set_value(
            PropertyIndex(PROP_ENTRANCETHEMETRANSITION_ISSTAGGERINGENABLED),
            Value::Bool(value),
        )
    }
}

/// `Microsoft.UI.Xaml.Media.Animation.AddDeleteThemeTransition`: animates children added to or
/// deleted from a panel (the layout pass routes adds and deletes through it; a leaving child
/// animates out through a `TransitionTarget`).
pub struct AddDeleteThemeTransition;

pub(crate) static ADD_DELETE_THEME_TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ADDDELETETHEMETRANSITION),
    base: Some(&crate::transition::TRANSITION_VTABLE),
    create: Some(create_add_delete_theme_transition),
    ..ClassVTable::EMPTY
};

fn create_add_delete_theme_transition(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &ADD_DELETE_THEME_TRANSITION_VTABLE)
}

impl AddDeleteThemeTransition {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ADD_DELETE_THEME_TRANSITION_VTABLE
    }

    /// `new AddDeleteThemeTransition()`.
    pub fn create() -> Strong<DependencyObject> {
        create_add_delete_theme_transition(TypeIndex(TYPE_ADDDELETETHEMETRANSITION))
    }
}

/// `Microsoft.UI.Xaml.Media.Animation.RepositionThemeTransition`: animates an element whose
/// layout slot moved between passes from its old slot to its new one.
///
/// Default `IsStaggeringEnabled` is true (WinUI `DependencyProperty.cpp:331-334`).
pub struct RepositionThemeTransition;

pub(crate) static REPOSITION_THEME_TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_REPOSITIONTHEMETRANSITION),
    base: Some(&crate::transition::TRANSITION_VTABLE),
    create: Some(create_reposition_theme_transition),
    default_value: Some(reposition_theme_transition_default),
    ..ClassVTable::EMPTY
};

fn create_reposition_theme_transition(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &REPOSITION_THEME_TRANSITION_VTABLE)
}

fn reposition_theme_transition_default(
    _transition: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    (property.0 == PROP_REPOSITIONTHEMETRANSITION_ISSTAGGERINGENABLED)
        .then_some(Value::Bool(true))
}

impl RepositionThemeTransition {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &REPOSITION_THEME_TRANSITION_VTABLE
    }

    /// `new RepositionThemeTransition()`.
    pub fn create() -> Strong<DependencyObject> {
        create_reposition_theme_transition(TypeIndex(TYPE_REPOSITIONTHEMETRANSITION))
    }

    /// `RepositionThemeTransition.IsStaggeringEnabled` (default true).
    pub fn is_staggering_enabled(transition: &DependencyObject) -> bool {
        matches!(
            transition.get_value(PropertyIndex(PROP_REPOSITIONTHEMETRANSITION_ISSTAGGERINGENABLED)),
            Value::Bool(true)
        )
    }

    /// Sets `RepositionThemeTransition.IsStaggeringEnabled`.
    pub fn set_is_staggering_enabled(
        transition: &DependencyObject,
        value: bool,
    ) -> Result<(), uno_props::PropertyError> {
        transition.set_value(
            PropertyIndex(PROP_REPOSITIONTHEMETRANSITION_ISSTAGGERINGENABLED),
            Value::Bool(value),
        )
    }
}

/// `Microsoft.UI.Xaml.Media.Animation.ReorderThemeTransition`: animates the siblings displaced
/// around a reordered item from their old slots to their new ones, staggered.
pub struct ReorderThemeTransition;

pub(crate) static REORDER_THEME_TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_REORDERTHEMETRANSITION),
    base: Some(&crate::transition::TRANSITION_VTABLE),
    create: Some(create_reorder_theme_transition),
    ..ClassVTable::EMPTY
};

fn create_reorder_theme_transition(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &REORDER_THEME_TRANSITION_VTABLE)
}

impl ReorderThemeTransition {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &REORDER_THEME_TRANSITION_VTABLE
    }

    /// `new ReorderThemeTransition()`.
    pub fn create() -> Strong<DependencyObject> {
        create_reorder_theme_transition(TypeIndex(TYPE_REORDERTHEMETRANSITION))
    }
}
