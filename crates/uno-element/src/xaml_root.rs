//! `Microsoft.UI.Xaml.XamlRoot`: the context a live element tree is hosted in (LAYT-10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/XamlRoot_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/components/scaling/RootScale.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/XamlRoot.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/XamlRoot.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/XamlRootChangedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.XamlRoot
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_XamlRoot.cs
//!
//! `XamlRoot` is a non-`DependencyObject` view over the owning `ContentRoot`'s state (Uno's
//! `XamlRoot` is a public wrapper around `VisualTree`; WinUI's `XamlRoot` lives in the core).
//! It exposes `RasterizationScale` (drives `LayoutRound`), `Size` (the window size), `Content`
//! (the root visual), `IsHostVisible` and the `Changed` event. A scale or window-size change
//! through the content root raises `Changed` once after invalidating the root's measure pass
//! (`RootScale::ApplyScale`, RootScale.mux.cs:127-152).

use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::tables::EVENT_XAMLROOT_CHANGED;
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::DependencyObject;
use uno_types::Size;

use crate::content_root::ContentRootState;
use crate::routed_event::{EventIndex, HandlerToken, ReleaseFn};

/// Handler for `XamlRoot.Changed`: `sender` is the root that changed; the args carry no
/// payload (WinUI and Uno's `XamlRootChangedEventArgs` are empty).
pub type XamlRootChangedHandlerFn =
    extern "C" fn(ctx: *mut c_void, sender: &XamlRoot, args: &XamlRootChangedEventArgs);

/// `Microsoft.UI.Xaml.XamlRootChangedEventArgs`: no members in WinUI or Uno.
#[derive(Clone, Copy, Debug, Default)]
pub struct XamlRootChangedEventArgs;

pub(crate) struct XamlRootChangedHandlerRecord {
    pub(crate) token: HandlerToken,
    pub(crate) handler: XamlRootChangedHandlerFn,
    pub(crate) ctx: *mut c_void,
    pub(crate) release: Option<ReleaseFn>,
}

impl XamlRootChangedHandlerRecord {
    fn release(self) {
        if let Some(release) = self.release {
            release(self.ctx);
        }
    }
}

/// The changed-handler list kept in `ContentRootState`; `release` runs once per handler when
/// the handler is removed or the content root is freed.
#[derive(Default)]
pub(crate) struct XamlRootChangedHandlerList {
    pub(crate) records: Vec<XamlRootChangedHandlerRecord>,
}

impl Drop for XamlRootChangedHandlerList {
    fn drop(&mut self) {
        for record in std::mem::take(&mut self.records) {
            record.release();
        }
    }
}

thread_local! {
    static NEXT_TOKEN: Cell<u64> = const { Cell::new(1) };
}

/// `Microsoft.UI.Xaml.XamlRoot`: a handle to the owning content root's state.
#[derive(Clone)]
pub struct XamlRoot {
    state: Rc<ContentRootState>,
}

impl PartialEq for XamlRoot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.state, &other.state)
    }
}

impl Eq for XamlRoot {}

impl XamlRoot {
    /// `XamlRoot.Changed`, identified by its API-model event ID (the event is not routed).
    pub const CHANGED: EventIndex = EventIndex(EVENT_XAMLROOT_CHANGED);

    pub(crate) fn from_state(state: Rc<ContentRootState>) -> XamlRoot {
        XamlRoot { state }
    }

    /// The content root's shared state (`FocusManager::GetFocusedElement(XamlRoot)` reads the
    /// root's focus manager through it).
    pub(crate) fn state(&self) -> &Rc<ContentRootState> {
        &self.state
    }

    /// `XamlRoot.RasterizationScale`: the number of physical pixels per view pixel, as `f64`
    /// (the `f32` layout scale converts at the public boundary, D-01).
    pub fn rasterization_scale(&self) -> f64 {
        f64::from(self.state.rasterization_scale())
    }

    /// `XamlRoot.Size`: the window size the tree is laid out against, as `f64` (D-01).
    pub fn size(&self) -> Size {
        let size = self.state.size();
        Size {
            width: f64::from(size.width),
            height: f64::from(size.height),
        }
    }

    /// `XamlRoot.Content`: the root visual, or `None` when the content root is empty.
    pub fn content(&self) -> Option<Strong<DependencyObject>> {
        self.state.root_visual()
    }

    /// `XamlRoot.IsHostVisible`: always true in this phase (no window hide/show yet).
    pub fn is_host_visible(&self) -> bool {
        true
    }

    /// Registers a `Changed` handler. Handlers run in registration order. `release`, when
    /// given, is called once with `ctx` when the handler is removed or the content root is
    /// freed; `ctx` must not hold a strong reference to the content root.
    pub fn add_changed_handler(
        &self,
        handler: XamlRootChangedHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        let token = HandlerToken(NEXT_TOKEN.with(|cell| {
            let token = cell.get();
            cell.set(token.wrapping_add(1));
            token
        }));
        self.state
            .changed_handlers()
            .borrow_mut()
            .records
            .push(XamlRootChangedHandlerRecord {
                token,
                handler,
                ctx,
                release,
            });
        token
    }

    /// Removes the `Changed` handler registered under `token`, running its `release` once
    /// after the list borrow ends. Returns whether a handler was removed.
    pub fn remove_changed_handler(&self, token: HandlerToken) -> bool {
        let removed = {
            let mut list = self.state.changed_handlers().borrow_mut();
            let index = list.records.iter().position(|record| record.token == token);
            index.map(|index| list.records.remove(index))
        };
        match removed {
            Some(record) => {
                record.release();
                true
            }
            None => false,
        }
    }

    /// Raises `Changed` on every handler (`XamlRoot.RaiseChangedEvent`, XamlRoot.mux.cs:59).
    /// The handler list is copied out first so no borrow is held while handlers run (ADR 0003).
    pub(crate) fn raise_changed(&self) {
        let snapshot: Vec<(XamlRootChangedHandlerFn, *mut c_void)> = self
            .state
            .changed_handlers()
            .borrow()
            .records
            .iter()
            .map(|record| (record.handler, record.ctx))
            .collect();
        let args = XamlRootChangedEventArgs;
        for (handler, ctx) in snapshot {
            if let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of XamlRoot.Changed keep calling each other."),
                handler as usize,
                ctx.addr(),
                None,
                Listener::App,
            ) {
                handler(ctx, self, &args);
            }
        }
    }
}
