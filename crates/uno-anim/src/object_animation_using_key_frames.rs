//! `Microsoft.UI.Xaml.Media.Animation.ObjectAnimationUsingKeyFrames`: discrete `object`
//! values written at key times, with no interpolation (ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/ObjectAnimationUsingKeyFrames.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/ObjectAnimationUsingKeyFrames.h
//! Implements: Microsoft.UI.Xaml.Media.Animation.ObjectAnimationUsingKeyFrames
//!
//! The operands are `Value`s (`CObjectAnimationUsingKeyFrames::m_v*`). `InterpolateCurrentValue`
//! only accepts the discrete key frames' effective progress of 0 (clone From) or 1 (clone To).
//! `CAnimation::IsAllowedDependentAnimation` makes this animation always allowed to tick
//! (it never interpolates smoothly and is used for UI-logic changes), so it runs without
//! `EnableDependentAnimation`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::TIMELINE_VTABLE;
use crate::key_frame_collection::ObjectKeyFrameCollection;
use crate::timeline::{self, TimelineKind, TimelineState};

pub(crate) static OBJECT_ANIMATION_USING_KEY_FRAMES_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_OBJECTANIMATIONUSINGKEYFRAMES),
    base: Some(&TIMELINE_VTABLE),
    create: Some(create_object_animation_using_key_frames),
    validate_set: Some(timeline::validate_set),
    drain_class_data: Some(crate::drain_timeline),
    ..ClassVTable::EMPTY
};

fn create_object_animation_using_key_frames(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object =
        DependencyObject::with_type(type_index, &OBJECT_ANIMATION_USING_KEY_FRAMES_VTABLE);
    object.set_class_data(TimelineState::new(TimelineKind::ObjectAnimationUsingKeyFrames));
    let collection = ObjectKeyFrameCollection::create();
    let _ = object.set_value_internal(
        PropertyIndex(PROP_OBJECTANIMATIONUSINGKEYFRAMES_KEYFRAMES),
        Value::Object(collection),
    );
    object
}

/// Entry points for `ObjectAnimationUsingKeyFrames`.
pub struct ObjectAnimationUsingKeyFrames;

impl ObjectAnimationUsingKeyFrames {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &OBJECT_ANIMATION_USING_KEY_FRAMES_VTABLE
    }

    /// `new ObjectAnimationUsingKeyFrames()`.
    pub fn create() -> Strong<DependencyObject> {
        create_object_animation_using_key_frames(TypeIndex(TYPE_OBJECTANIMATIONUSINGKEYFRAMES))
    }

    /// `ObjectAnimationUsingKeyFrames.KeyFrames` (the read-only collection).
    pub fn key_frames(animation: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match animation.get_value(PropertyIndex(PROP_OBJECTANIMATIONUSINGKEYFRAMES_KEYFRAMES)) {
            Value::Object(collection) => Some(collection),
            _ => None,
        }
    }

    /// `ObjectAnimationUsingKeyFrames.EnableDependentAnimation`.
    pub fn enable_dependent_animation(animation: &DependencyObject) -> bool {
        matches!(
            animation.get_value(PropertyIndex(
                PROP_OBJECTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
            )),
            Value::Bool(true)
        )
    }
}
