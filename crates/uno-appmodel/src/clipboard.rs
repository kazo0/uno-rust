//! `Windows.ApplicationModel.DataTransfer.Clipboard` (APP-05, D-07): the buffer lives in the
//! core; the OS clipboard's text goes through the `clipboard_get`/`clipboard_set` host slots.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/ApplicationModel/DataTransfer/Clipboard.cs
//!   uno@2644c82a6f src/Uno.WinRT/ApplicationModel/DataTransfer/Clipboard.skia.cs
//! Implements: Windows.ApplicationModel.DataTransfer.Clipboard
//!
//! `SetContent` keeps a copy of the package and hands its text to the host; `GetContent`
//! returns that package with the OS clipboard's text when the host reports one (another app may
//! have changed it); `Clear` empties both. `ContentChanged` fires after `SetContent` and
//! `Clear`. `Flush` is unsupported (D-08): it keeps data alive after the app exits, which needs
//! OS delayed rendering this port does not have.

use std::cell::RefCell;
use std::ffi::c_void;

use crate::data_package::{DataPackage, DataPackageView};
use crate::{ApiError, ChangedFn, ChangedHandlers, EventToken};

thread_local! {
    static BUFFER: RefCell<Option<DataPackage>> = const { RefCell::new(None) };
    static CONTENT_CHANGED: RefCell<ChangedHandlers> =
        const { RefCell::new(ChangedHandlers { next: 0, handlers: Vec::new() }) };
}

/// `Windows.ApplicationModel.DataTransfer.Clipboard` (a static class).
pub struct Clipboard;

impl Clipboard {
    /// `Clipboard.SetContent(content)`.
    pub fn set_content(content: &DataPackage) {
        BUFFER.with(|buffer| *buffer.borrow_mut() = Some(content.clone()));
        // A package without text clears the OS text, so an older copy is not reported as this
        // package's `Text` (06-REVIEW WR-04).
        let text = content.get_view().get_text().unwrap_or_default();
        uno_host::services::clipboard_set(&text);
        ChangedHandlers::raise(&CONTENT_CHANGED, "The handlers of Clipboard.ContentChanged keep calling each other.");
    }

    /// `Clipboard.GetContent()`.
    pub fn get_content() -> DataPackageView {
        let view = BUFFER.with(|buffer| buffer.borrow().as_ref().map(DataPackage::get_view));
        let view = view.unwrap_or_default();
        let Some(text) = uno_host::services::clipboard_get() else {
            return view;
        };
        let ours = view.get_text().unwrap_or_default();
        if text != ours {
            // Another writer owns the OS clipboard now: this app's other formats are stale.
            BUFFER.with(|buffer| *buffer.borrow_mut() = None);
            return DataPackageView::default().with_text(text);
        }
        view.with_text(text)
    }

    /// `Clipboard.Clear()`.
    pub fn clear() {
        BUFFER.with(|buffer| *buffer.borrow_mut() = None);
        uno_host::services::clipboard_set("");
        ChangedHandlers::raise(&CONTENT_CHANGED, "The handlers of Clipboard.ContentChanged keep calling each other.");
    }

    /// `Clipboard.Flush()`: unsupported (D-08).
    pub fn flush() -> Result<(), ApiError> {
        Err(ApiError::NotSupported("Clipboard.Flush"))
    }

    /// `Clipboard.ContentChanged += handler`.
    pub fn add_content_changed(handler: ChangedFn, ctx: *mut c_void) -> EventToken {
        ChangedHandlers::add(&CONTENT_CHANGED, handler, ctx)
    }

    /// `Clipboard.ContentChanged -= token`; returns whether a handler was removed.
    pub fn remove_content_changed(token: EventToken) -> bool {
        ChangedHandlers::remove(&CONTENT_CHANGED, token)
    }

    /// Removes every handler, for an app that ends. What was copied stays.
    pub fn clear_handlers() {
        CONTENT_CHANGED.with_borrow_mut(|list| list.handlers.clear());
    }
}
