//! The storyboard a non-zero `VisualTransition` generates for the properties its own storyboard
//! does not animate (TMPL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/vsm/DynamicTransitionStoryboardGenerator.cpp
//!   winui@14364e6c src/dxaml/xcp/components/vsm/TimelineLookupList.h
//!
//! `GenerateDynamicTransitionAnimations`: every property is a `(target, property)` node. Nodes
//! the transition storyboard animates are removed from every other list; the new state's
//! animations and setters remove matching nodes from the current ones. Then:
//! - each new-state animation becomes a "to" animation towards its first value (`From`, else
//!   `To`, else the first key frame's value);
//! - each new-state setter with a double, colour or point value becomes a "to" animation towards
//!   the setter value;
//! - each current animation the new state drops becomes a "from" animation back to the base
//!   value (no `To`);
//! - each current setter the new state drops becomes an animation to the property's animation
//!   base value.
//!
//! A generated animation runs for the transition's `GeneratedDuration` with its
//! `GeneratedEasingFunction` only when it would run independently; a dependent one gets a zero
//! duration (it snaps). The storyboard itself lasts `GeneratedDuration`.
//!
//! Theme animations (dynamic timelines) of the new state come first
//! (`GenerateThemeAnimationTransitions`): each plays in the generated storyboard, unless the
//! transition storyboard has one of the same type on the same property. Their timelines take part
//! in the lists but get no "to" or "from" animation, so the ones of the current state are at rest
//! as soon as that state is left. `ApplyTransformOrginWorkaround` is left out: it is for the
//! origin of a `TransitionTarget`, which only theme animations animate, and those never get there.

use uno_anim::{ColorAnimation, DoubleAnimation, DynamicTimeline, PointAnimation, Storyboard};
use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_COLORANIMATION_EASINGFUNCTION, PROP_COLORANIMATION_FROM, PROP_COLORANIMATION_TO,
    PROP_COLORKEYFRAME_VALUE, PROP_DOUBLEANIMATION_EASINGFUNCTION, PROP_DOUBLEANIMATION_FROM,
    PROP_DOUBLEANIMATION_TO, PROP_DOUBLEKEYFRAME_VALUE, PROP_POINTANIMATION_EASINGFUNCTION,
    PROP_POINTANIMATION_FROM, PROP_POINTANIMATION_TO, PROP_POINTKEYFRAME_VALUE,
    PROP_TIMELINE_DURATION, TYPE_COLORANIMATION, TYPE_COLORANIMATIONUSINGKEYFRAMES, TYPE_STORYBOARD,
    TYPE_DOUBLEANIMATION, TYPE_DOUBLEANIMATIONUSINGKEYFRAMES, TYPE_POINTANIMATION,
    TYPE_POINTANIMATIONUSINGKEYFRAMES,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::Duration;

use crate::visual_state_group::ResolvedSetter;
use crate::visual_transition::VisualTransition;

/// The three animation families the generator handles.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Double,
    Color,
    Point,
}

impl Family {
    fn create(self) -> Strong<DependencyObject> {
        match self {
            Family::Double => DoubleAnimation::create(),
            Family::Color => ColorAnimation::create(),
            Family::Point => PointAnimation::create(),
        }
    }

    fn to(self) -> PropertyIndex {
        PropertyIndex(match self {
            Family::Double => PROP_DOUBLEANIMATION_TO,
            Family::Color => PROP_COLORANIMATION_TO,
            Family::Point => PROP_POINTANIMATION_TO,
        })
    }

    fn easing(self) -> PropertyIndex {
        PropertyIndex(match self {
            Family::Double => PROP_DOUBLEANIMATION_EASINGFUNCTION,
            Family::Color => PROP_COLORANIMATION_EASINGFUNCTION,
            Family::Point => PROP_POINTANIMATION_EASINGFUNCTION,
        })
    }

    /// The family of a timeline and whether it uses key frames.
    fn of_timeline(timeline: &DependencyObject) -> Option<(Family, bool)> {
        let ty = timeline.type_index();
        let is = |t: u32| is_assignable_from(TypeIndex(t), ty);
        if is(TYPE_DOUBLEANIMATION) {
            Some((Family::Double, false))
        } else if is(TYPE_DOUBLEANIMATIONUSINGKEYFRAMES) {
            Some((Family::Double, true))
        } else if is(TYPE_COLORANIMATION) {
            Some((Family::Color, false))
        } else if is(TYPE_COLORANIMATIONUSINGKEYFRAMES) {
            Some((Family::Color, true))
        } else if is(TYPE_POINTANIMATION) {
            Some((Family::Point, false))
        } else if is(TYPE_POINTANIMATIONUSINGKEYFRAMES) {
            Some((Family::Point, true))
        } else {
            None
        }
    }

    /// The family a setter value animates with (`valueDouble`/`valueColor`/`valuePoint`).
    fn of_value(value: &Value) -> Option<Family> {
        match value {
            Value::F64(_) => Some(Family::Double),
            Value::Struct(StructValue::Color(_)) => Some(Family::Color),
            Value::Struct(StructValue::Point(_)) => Some(Family::Point),
            _ => None,
        }
    }
}

enum Source {
    Timeline(Strong<DependencyObject>),
    Setter(Value),
}

/// `TimelineLookupList::Node`.
struct Node {
    target: Strong<DependencyObject>,
    property: PropertyIndex,
    source: Source,
    /// The dynamic timeline that made the timeline.
    dynamic: Option<Strong<DependencyObject>>,
}

impl Node {
    fn matches(&self, other: &Node) -> bool {
        self.property == other.property && self.target.ptr_eq(&other.target)
    }
}

fn remove_matching(list: &mut Vec<Node>, node: &Node) {
    list.retain(|candidate| !candidate.matches(node));
}

/// `TimelineLookupList::Initialize(storyboard)`: every animation under the storyboards.
fn timeline_nodes<'a>(storyboards: impl IntoIterator<Item = &'a Strong<DependencyObject>>) -> Vec<Node> {
    let mut nodes = Vec::new();
    let mut stack: Vec<(Strong<DependencyObject>, Option<Strong<DependencyObject>>)> =
        storyboards.into_iter().map(|storyboard| (storyboard.clone(), None)).collect();
    stack.reverse();
    while let Some((timeline, dynamic)) = stack.pop() {
        let is_dynamic = DynamicTimeline::is_dynamic_timeline(&timeline);
        if is_dynamic || is_assignable_from(TypeIndex(TYPE_STORYBOARD), timeline.type_index()) {
            let dynamic = if is_dynamic { Some(timeline.clone()) } else { dynamic };
            let children = Storyboard::children(&timeline).into_iter().rev();
            stack.extend(children.map(|child| (child, dynamic.clone())));
            continue;
        }
        if let Some((target, property)) = uno_anim::lookup_target(&timeline) {
            nodes.push(Node {
                target,
                property,
                source: Source::Timeline(timeline),
                dynamic,
            });
        }
    }
    nodes
}

fn setter_nodes(setters: &[ResolvedSetter]) -> Vec<Node> {
    setters
        .iter()
        .filter_map(|setter| {
            Some(Node {
                target: setter.target.upgrade()?,
                property: setter.property,
                source: Source::Setter(setter.value.clone()),
                dynamic: None,
            })
        })
        .collect()
}

fn first_value(timeline: &DependencyObject, family: Family, key_frames: bool) -> Option<Value> {
    let value = if key_frames {
        let collection = match family {
            Family::Double => uno_anim::DoubleAnimationUsingKeyFrames::key_frames(timeline),
            Family::Color => uno_anim::ColorAnimationUsingKeyFrames::key_frames(timeline),
            Family::Point => uno_anim::PointAnimationUsingKeyFrames::key_frames(timeline),
        }?;
        let first = uno_anim::key_frame_collection::frames(&collection).into_iter().next()?;
        first.get_value(PropertyIndex(match family {
            Family::Double => PROP_DOUBLEKEYFRAME_VALUE,
            Family::Color => PROP_COLORKEYFRAME_VALUE,
            Family::Point => PROP_POINTKEYFRAME_VALUE,
        }))
    } else {
        let (from, to) = match family {
            Family::Double => (PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO),
            Family::Color => (PROP_COLORANIMATION_FROM, PROP_COLORANIMATION_TO),
            Family::Point => (PROP_POINTANIMATION_FROM, PROP_POINTANIMATION_TO),
        };
        match timeline.get_value(PropertyIndex(from)) {
            Value::Null => timeline.get_value(PropertyIndex(to)),
            value => value,
        }
    };
    (!matches!(value, Value::Null)).then_some(value)
}

/// `GenerateToAnimation` / `GenerateFromAnimation` for one node.
fn generate_animation(node: &Node, to_new_state: bool) -> Option<Strong<DependencyObject>> {
    let (family, to_value) = match &node.source {
        Source::Timeline(timeline) => {
            let (family, key_frames) = Family::of_timeline(timeline)?;
            let to = if to_new_state {
                Some(first_value(timeline, family, key_frames)?)
            } else {
                None
            };
            (family, to)
        }
        Source::Setter(value) => {
            let family = Family::of_value(value)?;
            let to = if to_new_state {
                value.clone()
            } else {
                node.target.get_animation_base_value(node.property)
            };
            (family, Some(to))
        }
    };
    let animation = family.create();
    if let Some(to) = to_value {
        animation.set_value(family.to(), to).ok()?;
    }
    Storyboard::set_target(&animation, &node.target).ok()?;
    Storyboard::set_target_property_index(&animation, node.property);
    Some(animation)
}

/// `GenerateThemeAnimationTransitions`, with `HasMatchingDynamicTimeline`: plays every theme
/// animation of the new state in `storyboard`, each once although it has several nodes.
fn add_theme_animations(new_state: &[Node], transition: &[Node], storyboard: &Strong<DependencyObject>) {
    let mut last_seen: Option<&Strong<DependencyObject>> = None;
    for node in new_state {
        let Some(dynamic) = &node.dynamic else {
            continue;
        };
        let in_transition = |other: &Node| {
            node.matches(other)
                && other.dynamic.as_ref().is_some_and(|d| d.type_index() == dynamic.type_index())
        };
        if last_seen.is_some_and(|seen| seen.ptr_eq(dynamic)) || transition.iter().any(in_transition) {
            continue;
        }
        last_seen = Some(dynamic);
        if let Ok(played) = DynamicTimeline::generate(dynamic, false) {
            let _ = Storyboard::add_child(storyboard, &played);
        }
    }
}

/// `DynamicTransitionStoryboardGenerator::GenerateDynamicTransitionAnimations`.
pub(crate) fn generate(
    transition: &DependencyObject,
    active_storyboards: &[Strong<DependencyObject>],
    destination_storyboard: Option<&Strong<DependencyObject>>,
    active_setters: &[ResolvedSetter],
    destination_setters: &[ResolvedSetter],
) -> Strong<DependencyObject> {
    let mut current_animations = timeline_nodes(active_storyboards);
    let mut current_setters = setter_nodes(active_setters);
    let transition_animations = timeline_nodes(VisualTransition::storyboard(transition).as_ref());
    let mut new_state_animations = timeline_nodes(destination_storyboard);
    let mut new_state_setters = setter_nodes(destination_setters);

    // `GetDurationFromTransition`: the transition's duration, else a default (Automatic) one.
    let duration = VisualTransition::generated_duration(transition);
    let storyboard = Storyboard::create();
    let _ = storyboard.set_value(
        PropertyIndex(PROP_TIMELINE_DURATION),
        Value::Struct(StructValue::Duration(duration)),
    );
    add_theme_animations(&new_state_animations, &transition_animations, &storyboard);

    for node in &current_setters {
        remove_matching(&mut current_animations, node);
    }
    for node in &transition_animations {
        remove_matching(&mut current_animations, node);
        remove_matching(&mut current_setters, node);
        remove_matching(&mut new_state_animations, node);
        remove_matching(&mut new_state_setters, node);
    }
    for node in new_state_animations.iter().chain(&new_state_setters) {
        remove_matching(&mut current_animations, node);
        remove_matching(&mut current_setters, node);
    }

    let easing = VisualTransition::generated_easing_function(transition);
    let add = |node: &Node, to_new_state: bool| {
        if node.dynamic.is_some() {
            return;
        }
        let Some(animation) = generate_animation(node, to_new_state) else {
            return;
        };
        // Only an animation that can run independently gets the full duration; a dependent
        // one would never tick, so it snaps with a zero duration.
        let full = uno_anim::animation::find_independent_animation_targets(
            &animation,
            &node.target,
            node.property,
        );
        let own = if full { duration } else { Duration::TimeSpan(0) };
        let _ = animation.set_value(
            PropertyIndex(PROP_TIMELINE_DURATION),
            Value::Struct(StructValue::Duration(own)),
        );
        if full && let Some(easing) = &easing {
            let family = match &node.source {
                Source::Timeline(timeline) => Family::of_timeline(timeline).map(|(f, _)| f),
                Source::Setter(value) => Family::of_value(value),
            };
            if let Some(family) = family {
                let _ = animation.set_value(family.easing(), Value::Object(easing.clone()));
            }
        }
        let _ = Storyboard::add_child(&storyboard, &animation);
    };
    for node in &new_state_animations {
        add(node, true);
    }
    for node in &new_state_setters {
        add(node, true);
    }
    for node in &current_animations {
        add(node, false);
    }
    for node in &current_setters {
        add(node, false);
    }
    storyboard
}
