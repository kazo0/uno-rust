//! Lean composition objects (D-22): refcounted with `uno-base`'s object header, no property store,
//! observers, theme, event list or `DependencyObject` parent.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionObject.cs
//!   winui@14364e6c src/dxaml/xcp/core/compositor/
//! Implements: Microsoft.UI.Composition.CompositionObject

use std::cell::RefCell;
use std::fmt;

use uno_base::{Owner, Strong, Weak};

/// Errors raised by composition property validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompositionError {
    /// `CompositionGeometry.TrimStart`/`TrimEnd` outside `0.0..=1.0` (Uno throws
    /// `ArgumentException`).
    InvalidTrimValue(&'static str),
}

impl fmt::Display for CompositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompositionError::InvalidTrimValue(name) => {
                write!(
                    f,
                    "Invalid argument to parameter {name}. Value must be in the range of 0.0f to 1.0f."
                )
            }
        }
    }
}

impl std::error::Error for CompositionError {}

/// Which WinUI composition type an object is. The Rust wrappers (`Visual`, `CompositionBrush`,
/// ...) hold a `Strong<CompositionObject>`; this tag is what tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositionKind {
    Compositor,
    Visual,
    ContainerVisual,
    SpriteVisual,
    ShapeVisual,
    CompositionBrush,
    CompositionColorBrush,
    CompositionLinearGradientBrush,
    CompositionRadialGradientBrush,
    CompositionViewBox,
    CompositionNineGridBrush,
    /// Uno-internal `AcrylicMaterialBrush` (not public API).
    AcrylicMaterialBrush,
    CompositionSpriteShape,
    CompositionPathGeometry,
    CompositionRectangleGeometry,
    CompositionEllipseGeometry,
    CompositionRoundedRectangleGeometry,
    InsetClip,
    RectangleClip,
    CompositionGeometricClip,
}

impl CompositionKind {
    /// True for `Visual` and every type derived from it.
    pub fn is_visual(self) -> bool {
        matches!(
            self,
            CompositionKind::Visual
                | CompositionKind::ContainerVisual
                | CompositionKind::SpriteVisual
                | CompositionKind::ShapeVisual
        )
    }

    /// True for `ContainerVisual` and its subclasses (`SpriteVisual`, `ShapeVisual`).
    pub fn is_container(self) -> bool {
        matches!(
            self,
            CompositionKind::ContainerVisual
                | CompositionKind::SpriteVisual
                | CompositionKind::ShapeVisual
        )
    }
}

/// The per-kind state of one composition object. Kept in a single enum so no downcasting or
/// property store is needed (D-22).
#[allow(clippy::large_enum_variant)] // One lean allocation per composition object (D-22).
pub(crate) enum KindData {
    Compositor(crate::compositor::CompositorData),
    Visual(crate::visual::VisualData),
    Brush(crate::composition_brush::BrushData),
    SpriteShape(crate::composition_shape::SpriteShapeData),
    Geometry(crate::composition_shape::GeometryData),
    Clip(crate::composition_clip::ClipData),
    ViewBox(crate::shape_visual::ViewBoxData),
}

/// The one lean composition object allocation shared by every composition type (D-22).
///
/// Like `DependencyObject`, interior mutability is a `RefCell` per concern; unlike it there is no
/// sparse property store, no observer list, no theme and no parent slot.
pub struct CompositionObject {
    pub(crate) kind: CompositionKind,
    pub(crate) data: RefCell<KindData>,
    /// Objects that must be marked dirty when this object's properties change (a brush's visual,
    /// a shape's visual, a geometry's shape). Weak so sharing a brush never keeps a visual alive.
    dependents: RefCell<Vec<Weak<CompositionObject>>>,
}

impl CompositionObject {
    pub(crate) fn new(kind: CompositionKind, data: KindData) -> Strong<CompositionObject> {
        Strong::new(Self {
            kind,
            data: RefCell::new(data),
            dependents: RefCell::new(Vec::new()),
        })
    }

    pub fn kind(&self) -> CompositionKind {
        self.kind
    }

    /// Registers `dependent` to be notified when this object changes. Deduplicated by identity.
    /// The same pass drops the entries whose object is gone, so the list stays as long as the
    /// number of living users.
    pub(crate) fn add_dependent(&self, dependent: &Strong<CompositionObject>) {
        let mut list = self.dependents.borrow_mut();
        let mut known = false;
        list.retain(|weak| {
            let Some(strong) = weak.upgrade() else {
                return false;
            };
            known |= strong.ptr_eq(dependent);
            true
        });
        if !known {
            list.push(dependent.downgrade());
        }
    }

    /// Unregisters `dependent` (uno `RemoveContext`); also sweeps entries whose target is gone.
    pub(crate) fn remove_dependent(&self, dependent: &Strong<CompositionObject>) {
        self.dependents
            .borrow_mut()
            .retain(|weak| weak.upgrade().is_some_and(|strong| !strong.ptr_eq(dependent)));
    }

    /// Unregisters `dependent` from `old`, the object that one of its slots held until now. `kept`
    /// is what its other slot of the same kind holds: an object that is still there stays
    /// registered. Call it without a borrow of `dependent`, because `old` may be dropped here.
    pub(crate) fn release_dependent(
        old: Option<Strong<CompositionObject>>,
        kept: Option<Strong<CompositionObject>>,
        dependent: &Strong<CompositionObject>,
    ) {
        if let Some(old) = old
            && !kept.is_some_and(|kept| kept.ptr_eq(&old))
        {
            old.remove_dependent(dependent);
        }
    }

    /// The registered objects in the order in which they are notified, with those that are gone.
    #[doc(hidden)]
    pub fn dependents(&self) -> Vec<Weak<CompositionObject>> {
        self.dependents.borrow().clone()
    }

    /// Marks every live dependent dirty (transitively: geometry -> shape -> visual).
    pub(crate) fn notify_dependents(&self) {
        let deps: Vec<Strong<CompositionObject>> = {
            let list = self.dependents.borrow();
            list.iter().filter_map(Weak::upgrade).collect()
        };
        for dep in deps {
            dep.mark_dirty_from_dependency();
        }
    }

    fn mark_dirty_from_dependency(&self) {
        if self.kind.is_visual() {
            let mut data = self.data.borrow_mut();
            if let KindData::Visual(visual) = &mut *data {
                visual.dirty_content = true;
            }
            return;
        }
        if self.kind == CompositionKind::CompositionSpriteShape {
            self.notify_dependents();
            return;
        }
        if matches!(
            self.kind,
            CompositionKind::InsetClip
                | CompositionKind::RectangleClip
                | CompositionKind::CompositionGeometricClip
        ) {
            self.notify_transform_dependents();
        }
    }

    /// Marks visual dependents transform-dirty only (no content re-record): used when a clip
    /// changes, which alters what is visible without changing any recorded content.
    pub(crate) fn notify_transform_dependents(&self) {
        let deps: Vec<Strong<CompositionObject>> = {
            let list = self.dependents.borrow();
            list.iter().filter_map(|weak| weak.upgrade()).collect()
        };
        for dep in deps {
            if dep.kind.is_visual() {
                let mut data = dep.data.borrow_mut();
                if let KindData::Visual(visual) = &mut *data {
                    visual.dirty_transform = true;
                }
            }
        }
    }
}

impl Owner for CompositionObject {
    fn drain_owned(&self, out: &mut Vec<Strong<CompositionObject>>) {
        let mut data = self.data.borrow_mut();
        match &mut *data {
            KindData::Compositor(_) => {}
            KindData::Visual(visual) => visual.drain_owned(out),
            KindData::Brush(brush) => brush.drain_owned(out),
            KindData::SpriteShape(shape) => shape.drain_owned(out),
            KindData::Geometry(_) => {}
            KindData::Clip(clip) => clip.drain_owned(out),
            KindData::ViewBox(_) => {}
        }
        drop(data);
        // Weak drops cannot free a value whose strong count is already zero (the value was dropped
        // in place before release), so clearing outside the data borrow is safe.
        self.dependents.borrow_mut().clear();
    }
}
