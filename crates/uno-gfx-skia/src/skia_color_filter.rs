//! `SkiaColorFilter`: an `sk_colorfilter_t` handle behind `ColorFilter` (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaColorFilter.cs

use std::any::Any;
use std::sync::Arc;

use uno_gfx::ColorFilter;
use uno_skia_sys as sys;

use crate::skia_handles::SkiaLibrary;

pub(crate) struct SkiaColorFilter {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_colorfilter_t,
}

impl SkiaColorFilter {
    pub(crate) fn from_raw(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_colorfilter_t) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self {
                lib: Arc::clone(lib),
                raw,
            })
        }
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_colorfilter_t {
        self.raw
    }
}

impl ColorFilter for SkiaColorFilter {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Drop for SkiaColorFilter {
    fn drop(&mut self) {
        // SAFETY: raw is an owned color-filter reference; unref once on drop.
        unsafe { self.lib.sk.sk_colorfilter_unref(self.raw) };
    }
}
