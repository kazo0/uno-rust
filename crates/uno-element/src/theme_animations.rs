//! The `*ThemeAnimation` classes: storyboard-generator animations that target element
//! properties (ANIM-03, D-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeAnimations.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeAnimationBase_Partial.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/FadeInThemeAnimation.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/FadeOutThemeAnimation.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/RepositionThemeAnimation.cs
//! Implements: Microsoft.UI.Xaml.Media.Animation.FadeInThemeAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.FadeOutThemeAnimation
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeAnimation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratorHelper.cs
//!
//! Every type derives from `Timeline` in the API model and chains its vtable to the
//! `uno-anim` `Timeline` base (so `SpeedRatio` validation is shared). Its `create_timelines`
//! function reads the type's own DPs and builds a storyboard through
//! [`crate::theme_generator::ThemeGenerator`]; [`crate::theme_animation_base::ThemeAnimationBase`]
//! resolves the target, generates and begins it.

use uno_anim::{Storyboard, StoryboardError};
use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_FADEINTHEMEANIMATION, TYPE_FADEOUTTHEMEANIMATION};
use uno_props::{ClassVTable, DependencyObject};

use crate::theme_generator::{
    TA_FADEIN_SHOWN, TA_FADEOUT_HIDDEN, TAS_FADEIN, TAS_FADEOUT, ThemeGenerator,
};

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
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let _ = animation;
    let storyboard = Storyboard::create();
    ThemeGenerator::add_timelines_for_theme_animation(
        TAS_FADEIN,
        TA_FADEIN_SHOWN,
        None,
        Some(target),
        false,
        (0.0, 0.0),
        (0.0, 0.0),
        &storyboard,
    );
    Ok(storyboard)
}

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
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let _ = animation;
    let storyboard = Storyboard::create();
    ThemeGenerator::add_timelines_for_theme_animation(
        TAS_FADEOUT,
        TA_FADEOUT_HIDDEN,
        None,
        Some(target),
        false,
        (0.0, 0.0),
        (0.0, 0.0),
        &storyboard,
    );
    Ok(storyboard)
}
