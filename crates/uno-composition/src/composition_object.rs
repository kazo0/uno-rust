//! Lean composition objects (D-22): refcounted with `uno-base`'s object header, no property store,
//! observers, theme, event list or `DependencyObject` parent.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionObject.cs
//!   winui@14364e6c src/dxaml/xcp/core/compositor/

use std::cell::RefCell;

use uno_base::{Owner, Strong, Weak};

/// Which WinUI composition type an object is. The Rust wrappers (`Visual`, `CompositionBrush`,
/// ...) hold a `Strong<CompositionObject>`; this tag is what tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositionKind {
    Visual,
    ContainerVisual,
    SpriteVisual,
    ShapeVisual,
    CompositionBrush,
    CompositionColorBrush,
    CompositionLinearGradientBrush,
    CompositionRadialGradientBrush,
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
pub(crate) enum KindData {
    Visual(crate::visual::VisualData),
    Brush(crate::composition_brush::BrushData),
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
    pub(crate) fn add_dependent(&self, dependent: &Strong<CompositionObject>) {
        let mut list = self.dependents.borrow_mut();
        if list
            .iter()
            .any(|weak| weak.upgrade().is_some_and(|strong| strong.ptr_eq(dependent)))
        {
            return;
        }
        list.push(dependent.downgrade());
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
        }
    }
}

impl Owner for CompositionObject {
    fn drain_owned(&self, out: &mut Vec<Strong<CompositionObject>>) {
        let mut data = self.data.borrow_mut();
        match &mut *data {
            KindData::Visual(visual) => visual.drain_owned(out),
            KindData::Brush(brush) => brush.drain_owned(out),
        }
        drop(data);
        // Weak drops cannot free a value whose strong count is already zero (the value was dropped
        // in place before release), so clearing outside the data borrow is safe.
        self.dependents.borrow_mut().clear();
    }
}
