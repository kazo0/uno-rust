//! A mutable accumulator for a per-frame damage (dirty) region.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/DamageRegion.skia.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_Visual_Damage.cs
//!
//! Damage is conservative, so contributions are tracked as bounding rects. Past
//! [`DamageRegion::MAX_RECTS`] distinct rects the region collapses to its bounds; `detach` snaps
//! outward to whole device pixels and merges overlapping rects.

use uno_gfx::RectF;

/// Port of Uno's `DamageRegion`.
#[derive(Clone, Debug, Default)]
pub struct DamageRegion {
    rects: Vec<RectF>,
    open: RectF,
    all_bounds: RectF,
    has_open: bool,
}

impl DamageRegion {
    /// Past this many distinct dirty rects the frame is effectively a full repaint; collapse to
    /// bounds (Uno `DamageRegion.MaxRects`).
    pub const MAX_RECTS: usize = 16;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        !self.has_open && self.rects.is_empty()
    }

    /// Unions `rect`'s bounds into the region (damage is conservative).
    pub fn union_rect(&mut self, rect: RectF) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        if !self.has_open {
            self.open = rect;
            self.all_bounds = rect;
            self.has_open = true;
            return;
        }
        self.all_bounds = union(self.all_bounds, rect);

        // Growing the open rect keeps the region closer to a single analytic rect, but also
        // damages everything between; only worth it while it costs no more than this contribution.
        let grown = union(self.open, rect);
        if area(grown) <= area(self.open) + area(rect) {
            self.open = grown;
            return;
        }
        if self.rects.len() >= Self::MAX_RECTS {
            self.rects.clear();
            self.open = self.all_bounds;
            return;
        }
        self.rects.push(self.open);
        self.open = rect;
    }

    /// Intersects the region with `frame_rect` (drops everything outside the frame).
    pub fn clamp_to(&mut self, frame_rect: RectF) {
        for i in (0..self.rects.len()).rev() {
            match intersect(self.rects[i], frame_rect) {
                Some(clamped) => self.rects[i] = clamped,
                None => {
                    self.rects.remove(i);
                }
            }
        }
        if self.has_open {
            match intersect(self.open, frame_rect) {
                Some(clamped) => self.open = clamped,
                None => {
                    self.has_open = false;
                    if let Some(last) = self.rects.pop() {
                        self.open = last;
                        self.has_open = true;
                    }
                }
            }
        }
    }

    /// Unions another accumulator's region into this one.
    pub fn union(&mut self, other: &DamageRegion) {
        for rect in &other.rects {
            self.union_rect(*rect);
        }
        if other.has_open {
            self.union_rect(other.open);
        }
    }

    /// Materializes and detaches the accumulated region, leaving this accumulator empty. When
    /// `rasterization_scale > 0`, every edge is snapped outward to a whole device pixel at that
    /// scale; overlapping rects are merged.
    pub fn detach(&mut self, rasterization_scale: f32) -> Option<Vec<RectF>> {
        if self.is_empty() {
            return None;
        }
        let mut all = self.rects.clone();
        if self.has_open {
            all.push(self.open);
        }
        if rasterization_scale > 0.0 && rasterization_scale.is_finite() {
            for rect in &mut all {
                *rect = snap_to_device_pixels(*rect, rasterization_scale);
            }
        }
        merge_overlapping(&mut all);
        self.reset();
        Some(all)
    }

    pub fn reset(&mut self) {
        self.rects.clear();
        self.open = RectF::default();
        self.all_bounds = RectF::default();
        self.has_open = false;
    }
}

fn area(rect: RectF) -> f32 {
    rect.width * rect.height
}

fn union(a: RectF, b: RectF) -> RectF {
    let left = a.x.min(b.x);
    let top = a.y.min(b.y);
    let right = (a.x + a.width).max(b.x + b.width);
    let bottom = (a.y + a.height).max(b.y + b.height);
    RectF {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

fn intersect(a: RectF, b: RectF) -> Option<RectF> {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    if right <= left || bottom <= top {
        None
    } else {
        Some(RectF {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        })
    }
}

fn merge_overlapping(rects: &mut Vec<RectF>) {
    let mut i = 0;
    while i < rects.len() {
        let mut merged_at = None;
        for j in (i + 1)..rects.len() {
            if intersect(rects[i], rects[j]).is_some() {
                rects[i] = union(rects[i], rects[j]);
                rects.remove(j);
                merged_at = Some(j);
                break;
            }
        }
        if merged_at.is_some() {
            // The union reaches further than either rect did; reconsider everything against it.
            i = 0;
        } else {
            i += 1;
        }
    }
}

fn snap_to_device_pixels(rect: RectF, scale: f32) -> RectF {
    let left = (rect.x * scale).floor() / scale;
    let top = (rect.y * scale).floor() / scale;
    let right = ((rect.x + rect.width) * scale).ceil() / scale;
    let bottom = ((rect.y + rect.height) * scale).ceil() / scale;
    RectF {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}
