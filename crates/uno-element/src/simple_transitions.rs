//! The non-layout transition types: `ContentThemeTransition`, `EdgeUIThemeTransition`,
//! `PopupThemeTransition`, `PaneThemeTransition`, `BrushTransition`, `ScalarTransition`,
//! `Vector3Transition` and the `NavigationTransitionInfo` base (ANIM-03, D-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/LayoutTransition_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContentThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/EdgeUIThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PopupThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PaneThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BrushTransition_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScalarTransition_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Vector3Transition_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/NavigationTransitionInfo_Partial.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/ContentThemeTransition.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/BrushTransition.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/NavigationTransitionInfo.cs
//! Implements: Microsoft.UI.Xaml.Media.Animation.ContentThemeTransition
//! Implements: Microsoft.UI.Xaml.Media.Animation.EdgeUIThemeTransition
//! Implements: Microsoft.UI.Xaml.Media.Animation.PopupThemeTransition
//! Implements: Microsoft.UI.Xaml.Media.Animation.PaneThemeTransition
//! Implements: Microsoft.UI.Xaml.BrushTransition
//! Implements: Microsoft.UI.Xaml.ScalarTransition
//! Implements: Microsoft.UI.Xaml.Vector3Transition
//! Implements: Microsoft.UI.Xaml.Media.Animation.NavigationTransitionInfo
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_BackgroundTransition.cs
//!
//! Boundaries owned by later plans: popup triggering is Phase 5 (no popup exists yet), so
//! `PopupThemeTransition` stores its offsets and generates/plays its storyboard against a
//! directly-begun target; `Vector3Transition` samples its duration/components on the UI
//! thread (the composition offload is ANIM-05/v2), and `UIElement.Scale`/`Translation` have
//! no `Vector3` value in `uno-props` yet, so no property hook drives it.

use std::cell::{Cell, RefCell};

use uno_anim::{DoubleAnimation, Storyboard};
use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::*;
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, SolidColorBrush, StructValue,
    Value,
};
use uno_types::{Color, Duration};

use crate::theme_generator::{
    TA_HIDEEDGEUI_TARGET, TA_HIDEPANEL_TARGET, TA_HIDEPOPUP_TARGET, TA_SHOWEDGEUI_TARGET,
    TA_SHOWPANEL_TARGET, TA_SHOWPOPUP_TARGET, TA_TRANSITIONCONTENT_INCOMING,
    TA_TRANSITIONCONTENT_OUTGOING, TAS_HIDEPOPUP, TAS_HIDEEDGEUI, TAS_HIDEPANEL, TAS_SHOWEDGEUI,
    TAS_SHOWPANEL, TAS_SHOWPOPUP, TAS_TRANSITIONCONTENT, ThemeGenerator,
};
use crate::transition::TRANSITION_VTABLE;
use crate::ui_element::UIElement;

/// `TransitionTrigger` values (`Load = 0`, `Layout = 1`, `Unload = 2`, `Reparent = 3`).
pub const TRIGGER_LOAD: i64 = 0;
/// `TransitionTrigger.Layout`.
pub const TRIGGER_LAYOUT: i64 = 1;
/// `TransitionTrigger.Unload`.
pub const TRIGGER_UNLOAD: i64 = 2;

/// `EdgeTransitionLocation` values (`Left = 0`, `Top = 1`, `Right = 2`, `Bottom = 3`).
const EDGE_LEFT: i64 = 0;
const EDGE_TOP: i64 = 1;
const EDGE_RIGHT: i64 = 2;
const EDGE_BOTTOM: i64 = 3;

/// `Vector3TransitionComponents` values (`X = 1`, `Y = 2`, `Z = 4`).
pub const VECTOR3_COMPONENT_X: i64 = 1;
/// `Vector3TransitionComponents.Y`.
pub const VECTOR3_COMPONENT_Y: i64 = 2;
/// `Vector3TransitionComponents.Z`.
pub const VECTOR3_COMPONENT_Z: i64 = 4;

macro_rules! transition_type {
    ($name:ident, $type_index:ident, $vtable:ident, $create:ident) => {
        pub(crate) static $vtable: ClassVTable = ClassVTable {
            type_index: TypeIndex($type_index),
            base: Some(&TRANSITION_VTABLE),
            create: Some($create),
            ..ClassVTable::EMPTY
        };

        fn $create(type_index: TypeIndex) -> Strong<DependencyObject> {
            DependencyObject::with_type(type_index, &$vtable)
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

fn create_object_type(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, vtable)
}

fn f64_property(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn enum_property(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

/// Reads a `TimeSpan` dependency property in 100 ns ticks (0 when unset).
pub fn duration_ticks(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::TimeSpan(ticks)) => ticks,
        _ => 0,
    }
}

fn set_duration_ticks(
    object: &DependencyObject,
    property: u32,
    ticks: i64,
) -> Result<(), PropertyError> {
    object.set_value(PropertyIndex(property), Value::Struct(StructValue::TimeSpan(ticks)))
}

// ---- ContentThemeTransition ----------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.ContentThemeTransition`.
pub struct ContentThemeTransition;
transition_type!(
    ContentThemeTransition,
    TYPE_CONTENTTHEMETRANSITION,
    CONTENT_THEME_TRANSITION_VTABLE,
    create_content_theme_transition
);

impl ContentThemeTransition {
    /// `ContentThemeTransition.HorizontalOffset`.
    pub fn horizontal_offset(transition: &DependencyObject) -> f64 {
        f64_property(transition, PROP_CONTENTTHEMETRANSITION_HORIZONTALOFFSET)
    }

    /// `ContentThemeTransition.VerticalOffset` (default 28).
    pub fn vertical_offset(transition: &DependencyObject) -> f64 {
        f64_property(transition, PROP_CONTENTTHEMETRANSITION_VERTICALOFFSET)
    }

    /// `ContentThemeTransition::CreateStoryboardImpl`: the storyboard(s) for `trigger`.
    /// `Load` produces the incoming storyboard, `Unload` the outgoing one and `Layout` both
    /// (WinUI's primary/secondary pair).
    pub fn storyboards(
        transition: &DependencyObject,
        target: &Strong<DependencyObject>,
        trigger: i64,
    ) -> Vec<Strong<DependencyObject>> {
        let horizontal =
            f64_property(transition, PROP_CONTENTTHEMETRANSITION_HORIZONTALOFFSET) as f32;
        let vertical =
            f64_property(transition, PROP_CONTENTTHEMETRANSITION_VERTICALOFFSET) as f32;
        let incoming = |storyboard: &Strong<DependencyObject>| {
            ThemeGenerator::add_timelines_for_theme_animation(
                TAS_TRANSITIONCONTENT,
                TA_TRANSITIONCONTENT_INCOMING,
                None,
                Some(target),
                false,
                (horizontal, vertical),
                (0.0, 0.0),
                storyboard,
            );
        };
        let outgoing = |storyboard: &Strong<DependencyObject>| {
            ThemeGenerator::add_timelines_for_theme_animation(
                TAS_TRANSITIONCONTENT,
                TA_TRANSITIONCONTENT_OUTGOING,
                None,
                Some(target),
                false,
                (0.0, 0.0),
                (0.0, 0.0),
                storyboard,
            );
        };
        let mut storyboards = Vec::new();
        if trigger != TRIGGER_LOAD {
            let storyboard = Storyboard::create();
            outgoing(&storyboard);
            storyboards.push(storyboard);
        }
        if trigger != TRIGGER_UNLOAD {
            let storyboard = Storyboard::create();
            incoming(&storyboard);
            storyboards.push(storyboard);
        }
        storyboards
    }
}

// ---- EdgeUIThemeTransition -----------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.EdgeUIThemeTransition`.
pub struct EdgeUIThemeTransition;
transition_type!(
    EdgeUIThemeTransition,
    TYPE_EDGEUITHEMETRANSITION,
    EDGE_UI_THEME_TRANSITION_VTABLE,
    create_edge_ui_theme_transition
);

impl EdgeUIThemeTransition {
    /// `EdgeUIThemeTransition.Edge` (default Top).
    pub fn edge(transition: &DependencyObject) -> i64 {
        enum_property(transition, PROP_EDGEUITHEMETRANSITION_EDGE)
    }
}

fn edge_offset(edge: i64, width: f32, height: f32) -> (f32, f32) {
    match edge {
        EDGE_BOTTOM => (0.0, height),
        EDGE_LEFT => (-width, 0.0),
        EDGE_RIGHT => (width, 0.0),
        EDGE_TOP => (0.0, -height),
        _ => (0.0, 0.0),
    }
}

/// `EdgeUIThemeTransition::CreateStoryboardImpl`: a load slides in from `Edge`, an unload
/// slides back out to it. `Layout` has zero offsets here (the layout pass supplies the
/// start/destination rects in plan 04-12).
pub fn edge_ui_theme_transition_storyboard(
    transition: &DependencyObject,
    target: &Strong<DependencyObject>,
    trigger: i64,
) -> Strong<DependencyObject> {
    let storyboard = Storyboard::create();
    if trigger != TRIGGER_LOAD && trigger != TRIGGER_UNLOAD && trigger != TRIGGER_LAYOUT {
        return storyboard;
    }
    let edge = enum_property(transition, PROP_EDGEUITHEMETRANSITION_EDGE);
    let size = UIElement::render_size(target);
    let offset = edge_offset(edge, size.width, size.height);
    let (source, destination, storyboard_id, target_id) = if trigger == TRIGGER_UNLOAD {
        ((0.0, 0.0), offset, TAS_HIDEEDGEUI, TA_HIDEEDGEUI_TARGET)
    } else if trigger == TRIGGER_LAYOUT {
        ((0.0, 0.0), (0.0, 0.0), TAS_SHOWEDGEUI, TA_SHOWEDGEUI_TARGET)
    } else {
        (offset, (0.0, 0.0), TAS_SHOWEDGEUI, TA_SHOWEDGEUI_TARGET)
    };
    ThemeGenerator::add_timelines_for_theme_animation(
        storyboard_id,
        target_id,
        None,
        Some(target),
        false,
        source,
        destination,
        &storyboard,
    );
    storyboard
}

// ---- PopupThemeTransition ------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.PopupThemeTransition`.
pub struct PopupThemeTransition;
transition_type!(
    PopupThemeTransition,
    TYPE_POPUPTHEMETRANSITION,
    POPUP_THEME_TRANSITION_VTABLE,
    create_popup_theme_transition
);

impl PopupThemeTransition {
    /// `PopupThemeTransition.FromHorizontalOffset`.
    pub fn from_horizontal_offset(transition: &DependencyObject) -> f64 {
        f64_property(transition, PROP_POPUPTHEMETRANSITION_FROMHORIZONTALOFFSET)
    }

    /// `PopupThemeTransition.FromVerticalOffset` (default 40).
    pub fn from_vertical_offset(transition: &DependencyObject) -> f64 {
        f64_property(transition, PROP_POPUPTHEMETRANSITION_FROMVERTICALOFFSET)
    }

    /// `PopupThemeTransition::CreateStoryboardImpl`: `Load` plays `TAS_SHOWPOPUP` from the
    /// From offsets, `Unload` plays `TAS_HIDEPOPUP`. Triggering from a popup open is Phase 5;
    /// callers begin the returned storyboard on the target directly.
    pub fn create_storyboard(
        transition: &DependencyObject,
        target: &Strong<DependencyObject>,
        trigger: i64,
    ) -> Strong<DependencyObject> {
        let storyboard = Storyboard::create();
        let x = f64_property(transition, PROP_POPUPTHEMETRANSITION_FROMHORIZONTALOFFSET) as f32;
        let y = f64_property(transition, PROP_POPUPTHEMETRANSITION_FROMVERTICALOFFSET) as f32;
        if trigger == TRIGGER_LOAD {
            ThemeGenerator::add_timelines_for_theme_animation(
                TAS_SHOWPOPUP,
                TA_SHOWPOPUP_TARGET,
                None,
                Some(target),
                false,
                (x, y),
                (0.0, 0.0),
                &storyboard,
            );
        } else if trigger == TRIGGER_UNLOAD {
            ThemeGenerator::add_timelines_for_theme_animation(
                TAS_HIDEPOPUP,
                TA_HIDEPOPUP_TARGET,
                None,
                Some(target),
                false,
                (0.0, 0.0),
                (0.0, 0.0),
                &storyboard,
            );
        }
        storyboard
    }
}

// ---- PaneThemeTransition -------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.PaneThemeTransition`.
pub struct PaneThemeTransition;
transition_type!(
    PaneThemeTransition,
    TYPE_PANETHEMETRANSITION,
    PANE_THEME_TRANSITION_VTABLE,
    create_pane_theme_transition
);

impl PaneThemeTransition {
    /// `PaneThemeTransition.Edge` (default Right).
    pub fn edge(transition: &DependencyObject) -> i64 {
        enum_property(transition, PROP_PANETHEMETRANSITION_EDGE)
    }
}

/// `PaneThemeTransition::CreateStoryboardImpl`: `Load` slides in from `Edge`, `Unload`
/// slides out to it. The clip-layer counter-translate uses the clip transform generated by
/// `ThemeGenerator` (see its module note on `TransitionTarget`).
pub fn pane_theme_transition_storyboard(
    transition: &DependencyObject,
    target: &Strong<DependencyObject>,
    trigger: i64,
) -> Strong<DependencyObject> {
    let storyboard = Storyboard::create();
    if trigger != TRIGGER_LOAD && trigger != TRIGGER_UNLOAD && trigger != TRIGGER_LAYOUT {
        return storyboard;
    }
    let edge = enum_property(transition, PROP_PANETHEMETRANSITION_EDGE);
    let size = UIElement::render_size(target);
    let offset = edge_offset(edge, size.width, size.height);
    let (source, destination, storyboard_id, target_id) = if trigger == TRIGGER_UNLOAD {
        ((0.0, 0.0), offset, TAS_HIDEPANEL, TA_HIDEPANEL_TARGET)
    } else if trigger == TRIGGER_LAYOUT {
        ((0.0, 0.0), (0.0, 0.0), TAS_SHOWPANEL, TA_SHOWPANEL_TARGET)
    } else {
        (offset, (0.0, 0.0), TAS_SHOWPANEL, TA_SHOWPANEL_TARGET)
    };
    ThemeGenerator::add_timelines_for_theme_animation(
        storyboard_id,
        target_id,
        None,
        Some(target),
        false,
        source,
        destination,
        &storyboard,
    );
    storyboard
}

// ---- BrushTransition -----------------------------------------------------------------------

/// `Microsoft.UI.Xaml.BrushTransition`.
pub struct BrushTransition;

pub(crate) static BRUSH_TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BRUSHTRANSITION),
    create: Some(create_brush_transition),
    ..ClassVTable::EMPTY
};

fn create_brush_transition(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_object_type(type_index, &BRUSH_TRANSITION_VTABLE)
}

impl BrushTransition {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BRUSH_TRANSITION_VTABLE
    }

    /// `new BrushTransition()`.
    pub fn create() -> Strong<DependencyObject> {
        create_brush_transition(TypeIndex(TYPE_BRUSHTRANSITION))
    }

    /// `BrushTransition.Duration` in 100 ns ticks.
    pub fn duration_ticks(transition: &DependencyObject) -> i64 {
        duration_ticks(transition, PROP_BRUSHTRANSITION_DURATION)
    }

    /// Sets `BrushTransition.Duration`.
    pub fn set_duration_ticks(
        transition: &DependencyObject,
        ticks: i64,
    ) -> Result<(), PropertyError> {
        set_duration_ticks(transition, PROP_BRUSHTRANSITION_DURATION, ticks)
    }
}

/// One running background transition (Uno `ColorBrushTransitionState`, WinUI
/// `SolidColorBrushTransitionState`): keyed by the element, never by the brush, so a theme
/// brush shared by many elements is not touched.
struct BackgroundTransitionState {
    element: Weak<DependencyObject>,
    from: Color,
    to: Color,
    duration_ns: u64,
    /// Set by the first frame after registration (WinUI starts the WUC animation when the
    /// element is next rendered).
    start_ns: Option<u64>,
    /// `false` while an animation owns `Background` (Uno `DeactivateBackgroundTransition`).
    active: bool,
}

impl BackgroundTransitionState {
    /// `ColorBrushTransitionState.CurrentColor`: a per-channel byte lerp, truncated.
    fn current_color(&self, now_ns: u64) -> Color {
        let Some(start) = self.start_ns else {
            return self.from;
        };
        let progress = if self.duration_ns == 0 {
            1.0
        } else {
            (now_ns.saturating_sub(start) as f64 / self.duration_ns as f64).min(1.0)
        };
        let lerp = |from: u8, to: u8| {
            ((f64::from(to) - f64::from(from)) * progress + f64::from(from)) as u8
        };
        Color {
            a: lerp(self.from.a, self.to.a),
            r: lerp(self.from.r, self.to.r),
            g: lerp(self.from.g, self.to.g),
            b: lerp(self.from.b, self.to.b),
        }
    }

    fn is_for(&self, element: &DependencyObject) -> bool {
        self.element
            .upgrade()
            .is_some_and(|e| std::ptr::eq(&*e, element))
    }
}

thread_local! {
    /// The compositor's background transitions (Uno `Compositor._backgroundTransitions`,
    /// WinUI `WUCBrushManager::m_wucColorBrushTransitions`).
    static BACKGROUND_TRANSITIONS: RefCell<Vec<BackgroundTransitionState>> =
        const { RefCell::new(Vec::new()) };
    /// The last frame time the transitions were ticked at.
    static TRANSITION_NOW_NS: Cell<u64> = const { Cell::new(0) };
}

/// `BorderHelper.SetUpBrushTransitionIfAllowed` (Uno): a `Background` change with a
/// `BrushTransition` fades the element's rendered background from the old colour to the new
/// `SolidColorBrush` colour over the transition's `Duration`. The brush itself is never
/// animated: the transition belongs to the element's visual, as Uno's
/// `Compositor.RegisterBackgroundTransition` and WinUI's `WUCBrushManager` keep it. A change at
/// animation precedence (VSM / storyboard writes `Background`) skips the transition and
/// deactivates a running one.
pub(crate) fn on_background_changed(
    object: &DependencyObject,
    change: &PropertyChange,
    background_property: u32,
    transition_property: u32,
) {
    if change.property.0 != background_property {
        return;
    }
    let Value::Object(transition) = object.get_value(PropertyIndex(transition_property)) else {
        return;
    };
    if !is_assignable_from(TypeIndex(TYPE_BRUSHTRANSITION), transition.type_index()) {
        return;
    }
    // A change at animation precedence skips the transition (Uno's `isAnimation` check) and
    // deactivates the running one (`Compositor.DeactivateBackgroundTransition`).
    if object.is_animated(PropertyIndex(background_property)) {
        BACKGROUND_TRANSITIONS.with(|t| {
            if let Some(state) = t.borrow_mut().iter_mut().find(|s| s.is_for(object)) {
                state.active = false;
            }
        });
        return;
    }
    let ticks = BrushTransition::duration_ticks(&transition).max(0);
    let old_color = match &change.old_value {
        // A null old brush fades in from transparent.
        Value::Null => None,
        Value::Object(old)
            if is_assignable_from(TypeIndex(TYPE_SOLIDCOLORBRUSH), old.type_index()) =>
        {
            Some(SolidColorBrush::color(old).unwrap_or_default())
        }
        _ => return,
    };
    let Value::Object(new_brush) = &change.new_value else {
        return;
    };
    if !is_assignable_from(TypeIndex(TYPE_SOLIDCOLORBRUSH), new_brush.type_index()) {
        return;
    }
    if let Value::Object(old_brush) = &change.old_value
        && old_brush.ptr_eq(new_brush)
    {
        return;
    }
    let new_color = SolidColorBrush::color(new_brush).unwrap_or_default();
    // WinUI fades a null old brush in from the new colour with zero alpha.
    let mut from = old_color.unwrap_or(Color { a: 0, ..new_color });
    let now_ns = TRANSITION_NOW_NS.with(Cell::get);
    let reactivated = BACKGROUND_TRANSITIONS.with(|t| {
        let mut transitions = t.borrow_mut();
        if let Some(index) = transitions.iter().position(|s| s.is_for(object)) {
            // An inactive transition (an animation ran during it) is just reactivated;
            // an active one hands off from its current colour.
            if !transitions[index].active {
                transitions[index].active = true;
                return true;
            }
            from = transitions[index].current_color(now_ns);
            transitions.remove(index);
        }
        false
    });
    if reactivated {
        UIElement::invalidate_render(object);
        return;
    }
    if from == new_color {
        return;
    }
    BACKGROUND_TRANSITIONS.with(|t| {
        t.borrow_mut().push(BackgroundTransitionState {
            element: Weak::from_ref(object),
            from,
            to: new_color,
            duration_ns: ticks as u64 * 100,
            start_ns: None,
            active: true,
        });
    });
    UIElement::invalidate_render(object);
}

/// Advances the background transitions to frame time `now_ns` (called once per frame before
/// layout): starts the newly registered ones, drops the completed ones and the ones whose
/// element is gone (WinUI `OnBrushTransitionCompleted`), and invalidates the render of every
/// element still transitioning. Returns whether any transition still runs (another frame is
/// needed).
pub(crate) fn tick_background_transitions(now_ns: u64) -> bool {
    TRANSITION_NOW_NS.with(|n| n.set(now_ns));
    let mut running = Vec::new();
    let mut finished = Vec::new();
    BACKGROUND_TRANSITIONS.with(|t| {
        t.borrow_mut().retain_mut(|state| {
            let Some(element) = state.element.upgrade() else {
                return false;
            };
            let start = *state.start_ns.get_or_insert(now_ns);
            if now_ns.saturating_sub(start) >= state.duration_ns {
                finished.push(element);
                return false;
            }
            if state.active {
                running.push(element);
            }
            true
        });
    });
    // The completed transition's last frame showed an interpolated colour: redraw it with the
    // brush (WinUI reverts the WUC brush to the static colour).
    for element in finished.iter().chain(&running) {
        UIElement::invalidate_render(element);
    }
    !running.is_empty()
}

/// Whether any background transition is in flight (WinUI
/// `CCoreServices::m_brushTransitionCount`, which a test's wait-for-idle waits on).
pub fn has_active_brush_transitions() -> bool {
    BACKGROUND_TRANSITIONS.with(|t| !t.borrow().is_empty())
}

/// `Compositor.TryGetEffectiveBackgroundColor`: the colour an active transition renders for
/// `element`'s background in place of its brush, or `None` when no transition applies.
pub fn effective_background_color(element: &DependencyObject) -> Option<Color> {
    let now_ns = TRANSITION_NOW_NS.with(Cell::get);
    BACKGROUND_TRANSITIONS.with(|t| {
        t.borrow()
            .iter()
            .find(|s| s.is_for(element))
            .and_then(|s| s.active.then(|| s.current_color(now_ns)))
    })
}

// ---- ScalarTransition ----------------------------------------------------------------------

/// `Microsoft.UI.Xaml.ScalarTransition`.
pub struct ScalarTransition;

pub(crate) static SCALAR_TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SCALARTRANSITION),
    create: Some(create_scalar_transition),
    ..ClassVTable::EMPTY
};

fn create_scalar_transition(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_object_type(type_index, &SCALAR_TRANSITION_VTABLE)
}

impl ScalarTransition {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SCALAR_TRANSITION_VTABLE
    }

    /// `new ScalarTransition()`.
    pub fn create() -> Strong<DependencyObject> {
        create_scalar_transition(TypeIndex(TYPE_SCALARTRANSITION))
    }

    /// `ScalarTransition.Duration` in 100 ns ticks.
    pub fn duration_ticks(transition: &DependencyObject) -> i64 {
        duration_ticks(transition, PROP_SCALARTRANSITION_DURATION)
    }

    /// Sets `ScalarTransition.Duration`.
    pub fn set_duration_ticks(
        transition: &DependencyObject,
        ticks: i64,
    ) -> Result<(), PropertyError> {
        set_duration_ticks(transition, PROP_SCALARTRANSITION_DURATION, ticks)
    }
}

/// A `UIElement.Opacity`/`Rotation` change with a `ScalarTransition` animates the scalar
/// over the transition's `Duration` on the UI-thread tick instead of snapping (ANIM-05
/// compositor offload is v2).
pub(crate) fn on_scalar_property_changed(object: &DependencyObject, change: &PropertyChange) {
    let (transition_property, property) = match change.property.0 {
        PROP_UIELEMENT_OPACITY => (PROP_UIELEMENT_OPACITYTRANSITION, PROP_UIELEMENT_OPACITY),
        PROP_UIELEMENT_ROTATION => (PROP_UIELEMENT_ROTATIONTRANSITION, PROP_UIELEMENT_ROTATION),
        _ => return,
    };
    if object.is_animated(PropertyIndex(property)) {
        return;
    }
    let Value::Object(transition) = object.get_value(PropertyIndex(transition_property)) else {
        return;
    };
    if !is_assignable_from(TypeIndex(TYPE_SCALARTRANSITION), transition.type_index()) {
        return;
    }
    let ticks = ScalarTransition::duration_ticks(&transition);
    if ticks <= 0 {
        return;
    }
    let (Value::F64(from), Value::F64(to)) = (&change.old_value, &change.new_value) else {
        return;
    };
    if (from - to).abs() < f64::EPSILON {
        return;
    }
    let animation = DoubleAnimation::create();
    let _ = animation.set_value(PropertyIndex(PROP_DOUBLEANIMATION_FROM), Value::F64(*from));
    let _ = animation.set_value(PropertyIndex(PROP_DOUBLEANIMATION_TO), Value::F64(*to));
    let _ = animation.set_value(
        PropertyIndex(PROP_TIMELINE_DURATION),
        Value::Struct(StructValue::Duration(Duration::TimeSpan(ticks))),
    );
    let _ = animation.set_value(
        PropertyIndex(PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION),
        Value::Bool(true),
    );
    let _ = Storyboard::set_target(&animation, object);
    Storyboard::set_target_property_index(&animation, PropertyIndex(property));
    let storyboard = Storyboard::create();
    let _ = Storyboard::add_child(&storyboard, &animation);
    let _ = Storyboard::begin(&storyboard);
}

// ---- Vector3Transition ---------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Vector3Transition`.
pub struct Vector3Transition;

pub(crate) static VECTOR3_TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VECTOR3TRANSITION),
    create: Some(create_vector3_transition),
    ..ClassVTable::EMPTY
};

fn create_vector3_transition(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_object_type(type_index, &VECTOR3_TRANSITION_VTABLE)
}

impl Vector3Transition {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VECTOR3_TRANSITION_VTABLE
    }

    /// `new Vector3Transition()`.
    pub fn create() -> Strong<DependencyObject> {
        create_vector3_transition(TypeIndex(TYPE_VECTOR3TRANSITION))
    }

    /// `Vector3Transition.Duration` in 100 ns ticks.
    pub fn duration_ticks(transition: &DependencyObject) -> i64 {
        duration_ticks(transition, PROP_VECTOR3TRANSITION_DURATION)
    }

    /// Sets `Vector3Transition.Duration`.
    pub fn set_duration_ticks(
        transition: &DependencyObject,
        ticks: i64,
    ) -> Result<(), PropertyError> {
        set_duration_ticks(transition, PROP_VECTOR3TRANSITION_DURATION, ticks)
    }

    /// `Vector3Transition.Components` (a `Vector3TransitionComponents` mask).
    pub fn components(transition: &DependencyObject) -> i64 {
        enum_property(transition, PROP_VECTOR3TRANSITION_COMPONENTS)
    }

    /// Sets `Vector3Transition.Components`.
    pub fn set_components(
        transition: &DependencyObject,
        components: i64,
    ) -> Result<(), PropertyError> {
        transition.set_value(
            PropertyIndex(PROP_VECTOR3TRANSITION_COMPONENTS),
            Value::Enum(components),
        )
    }

    /// One UI-thread tick: the interpolated vector at `elapsed_ns` for the components the
    /// transition selects; an unselected component snaps to its target value.
    pub fn sample(
        transition: &DependencyObject,
        elapsed_ns: u64,
        from: [f32; 3],
        to: [f32; 3],
    ) -> [f32; 3] {
        let ticks = Self::duration_ticks(transition);
        if ticks <= 0 {
            return to;
        }
        let duration_ns = (ticks as u64).saturating_mul(100);
        let progress = if duration_ns == 0 {
            1.0
        } else {
            (elapsed_ns as f64 / duration_ns as f64).clamp(0.0, 1.0) as f32
        };
        let components = Self::components(transition);
        let pick = |bit: i64, from: f32, to: f32| {
            if components & bit != 0 {
                from + (to - from) * progress
            } else {
                to
            }
        };
        [
            pick(VECTOR3_COMPONENT_X, from[0], to[0]),
            pick(VECTOR3_COMPONENT_Y, from[1], to[1]),
            pick(VECTOR3_COMPONENT_Z, from[2], to[2]),
        ]
    }
}

// ---- NavigationTransitionInfo --------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.NavigationTransitionInfo`.
pub struct NavigationTransitionInfo;

pub(crate) static NAVIGATION_TRANSITION_INFO_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONTRANSITIONINFO),
    create: Some(create_navigation_transition_info),
    ..ClassVTable::EMPTY
};

fn create_navigation_transition_info(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_object_type(type_index, &NAVIGATION_TRANSITION_INFO_VTABLE);
    object.set_class_data(String::new());
    object
}

impl NavigationTransitionInfo {
    /// The class vtable, for base chaining and activation (the type is abstract, so
    /// `activate` refuses it).
    pub const fn class_vtable() -> &'static ClassVTable {
        &NAVIGATION_TRANSITION_INFO_VTABLE
    }

    /// Creates a `NavigationTransitionInfo` (Uno's protected constructor; used by tests and
    /// subclasses).
    pub fn create() -> Strong<DependencyObject> {
        create_navigation_transition_info(TypeIndex(TYPE_NAVIGATIONTRANSITIONINFO))
    }

    /// `GetNavigationStateCore` (Uno's `_navigationState` backing field).
    pub fn navigation_state(info: &DependencyObject) -> String {
        info.class_data::<String, String>(Clone::clone)
            .unwrap_or_default()
    }

    /// `SetNavigationStateCore`.
    pub fn set_navigation_state(info: &DependencyObject, state: &str) {
        info.class_data_mut::<String, _>(|slot| *slot = state.to_string());
    }
}

