//! Composition visual tree, brushes, damage tracking and the frozen frame snapshot (REND-01).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition
//!   winui@14364e6c src/dxaml/xcp/core/compositor
//!
//! Composition objects are lean refcounted objects (D-22): they share `uno-base`'s object header
//! and `Strong`/`Weak` with the object model but carry no property store, observers, theme, event
//! list or `DependencyObject` parent. A commit flattens the visual tree into a `Send`
//! `FrameSnapshot` of plain data plus immutable render records (D-06).

#![forbid(unsafe_code)]

pub mod acrylic_material_brush;
pub mod composition_brush;
pub mod composition_clip;
pub mod composition_color_brush;
pub mod composition_gradient_brush;
pub mod composition_object;
pub mod composition_shape;
pub mod compositor;
pub mod container_visual;
pub mod damage_region;
pub mod frame_snapshot;
pub mod shape_visual;
pub mod sprite_visual;
pub mod visual;
pub mod visual_collection;

pub use acrylic_material_brush::{AcrylicMaterial, AcrylicMaterialBrush};
pub use composition_brush::{CompositionBrush, CompositionNineGridBrush};
pub use composition_clip::{
    CompositionClip, CompositionGeometricClip, InsetClip, RectangleClip,
};
pub use composition_color_brush::CompositionColorBrush;
pub use composition_gradient_brush::{
    CompositionGradientBrush, CompositionGradientExtendMode, CompositionLinearGradientBrush,
    CompositionMappingMode, CompositionRadialGradientBrush, GradientStop,
};
pub use composition_object::{CompositionError, CompositionKind, CompositionObject};
pub use composition_shape::{
    CompositionEllipseGeometry, CompositionGeometry, CompositionPathGeometry,
    CompositionRectangleGeometry, CompositionRoundedRectangleGeometry, CompositionShape,
    CompositionSpriteShape, CompositionStrokeCap, CompositionStrokeLineJoin,
};
pub use compositor::Compositor;
pub use container_visual::ContainerVisual;
pub use damage_region::DamageRegion;
pub use frame_snapshot::{FrameSnapshot, SnapshotClip, SnapshotItem};
pub use shape_visual::{CompositionViewBox, ShapeCollection, ShapeVisual};
pub use sprite_visual::SpriteVisual;
pub use visual::{LayoutClip, Visual};
pub use visual_collection::{VisualCollection, VisualCollectionError};
