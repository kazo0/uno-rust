//! `Windows.Graphics.Display.DisplayInformation` (APP-05, D-07): display metrics from the
//! host's `display_information` slot, with the headless default of 1920x1080 at 96 dpi.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/Graphics/Display/DisplayInformation.cs
//!   uno@2644c82a6f src/Uno.WinRT/Graphics/Display/DisplayInformation.skia.cs
//! Implements: Windows.Graphics.Display.DisplayInformation
//!
//! `GetForCurrentView` reads the host once and returns a snapshot. `ResolutionScale` is the
//! scale in percent (`RawPixelsPerViewPixel * 100`). `DpiChanged`/`OrientationChanged` keep
//! their subscribers in the core; a host raises them with `notify_*` when its display changes.
//! The headless host never changes display, so its events never fire (a no-op, not
//! unsupported).

use std::cell::RefCell;
use std::ffi::c_void;

use uno_host::services::DisplayInfo;

use crate::{ChangedFn, ChangedHandlers, EventToken};

/// The headless default: 1920x1080 at 96 dpi, landscape.
const DEFAULT_DISPLAY: DisplayInfo = DisplayInfo {
    screen_width_raw_pixels: 1920,
    screen_height_raw_pixels: 1080,
    raw_pixels_per_view_pixel: 1.0,
    logical_dpi: 96.0,
    current_orientation: DisplayInformation::ORIENTATION_LANDSCAPE,
};

thread_local! {
    static DPI_CHANGED: RefCell<ChangedHandlers> =
        const { RefCell::new(ChangedHandlers { next: 0, handlers: Vec::new() }) };
    static ORIENTATION_CHANGED: RefCell<ChangedHandlers> =
        const { RefCell::new(ChangedHandlers { next: 0, handlers: Vec::new() }) };
}

/// `Windows.Graphics.Display.DisplayInformation`: a snapshot of the current view's display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayInformation {
    info: DisplayInfo,
}

impl DisplayInformation {
    /// `DisplayOrientations.Landscape`.
    pub const ORIENTATION_LANDSCAPE: u32 = 1;
    /// `DisplayOrientations.Portrait`.
    pub const ORIENTATION_PORTRAIT: u32 = 2;

    /// `DisplayInformation.GetForCurrentView()`.
    pub fn get_for_current_view() -> DisplayInformation {
        DisplayInformation {
            info: uno_host::services::display_information(0).unwrap_or(DEFAULT_DISPLAY),
        }
    }

    /// `DisplayInformation.LogicalDpi`.
    pub fn logical_dpi(&self) -> f64 {
        self.info.logical_dpi
    }

    /// `DisplayInformation.RawPixelsPerViewPixel`.
    pub fn raw_pixels_per_view_pixel(&self) -> f64 {
        self.info.raw_pixels_per_view_pixel
    }

    /// `DisplayInformation.ResolutionScale` (`ResolutionScale` enum value, percent).
    pub fn resolution_scale(&self) -> u32 {
        (self.info.raw_pixels_per_view_pixel * 100.0).round() as u32
    }

    /// `DisplayInformation.ScreenWidthInRawPixels`.
    pub fn screen_width_in_raw_pixels(&self) -> u32 {
        self.info.screen_width_raw_pixels
    }

    /// `DisplayInformation.ScreenHeightInRawPixels`.
    pub fn screen_height_in_raw_pixels(&self) -> u32 {
        self.info.screen_height_raw_pixels
    }

    /// `DisplayInformation.CurrentOrientation` (`DisplayOrientations`).
    pub fn current_orientation(&self) -> u32 {
        self.info.current_orientation
    }

    /// `DisplayInformation.DpiChanged += handler`.
    pub fn add_dpi_changed(handler: ChangedFn, ctx: *mut c_void) -> EventToken {
        ChangedHandlers::add(&DPI_CHANGED, handler, ctx)
    }

    /// `DisplayInformation.DpiChanged -= token`.
    pub fn remove_dpi_changed(token: EventToken) -> bool {
        ChangedHandlers::remove(&DPI_CHANGED, token)
    }

    /// `DisplayInformation.OrientationChanged += handler`.
    pub fn add_orientation_changed(handler: ChangedFn, ctx: *mut c_void) -> EventToken {
        ChangedHandlers::add(&ORIENTATION_CHANGED, handler, ctx)
    }

    /// `DisplayInformation.OrientationChanged -= token`.
    pub fn remove_orientation_changed(token: EventToken) -> bool {
        ChangedHandlers::remove(&ORIENTATION_CHANGED, token)
    }

    /// Removes every handler, for an app that ends.
    pub fn clear_handlers() {
        for list in [&DPI_CHANGED, &ORIENTATION_CHANGED] {
            list.with_borrow_mut(|list| list.handlers.clear());
        }
    }

    /// Host entry: the display's DPI changed; raises `DpiChanged`.
    pub fn notify_dpi_changed() {
        ChangedHandlers::raise(&DPI_CHANGED, "The handlers of DisplayInformation.DpiChanged keep calling each other.");
    }

    /// Host entry: the display's orientation changed; raises `OrientationChanged`.
    pub fn notify_orientation_changed() {
        ChangedHandlers::raise(&ORIENTATION_CHANGED, "The handlers of DisplayInformation.OrientationChanged keep calling each other.");
    }
}
