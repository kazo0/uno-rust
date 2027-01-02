//! `ContentRoot`: owns a root visual and makes its tree live (TREE-01, LAYT-10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/ContentRoot.cpp
//!   winui@14364e6c src/dxaml/xcp/core/dll/VisualTree.cpp
//!   winui@14364e6c src/dxaml/xcp/components/scaling/RootScale.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/ContentRoot.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Window/Native/NativeWindowWrapperBase.cs
//!
//! Only the root-visual ownership slice of WinUI's `CContentRoot`/`VisualTree` is ported:
//! setting the root visual leaves the old tree, enters the new one and requests the Loaded
//! raise on the next tick (`VisualTree::SetPublicRootVisual` -> `RaisePendingLoadedRequests`,
//! VisualTree.cpp:499). The root's rasterization scale (`RootScale::GetRasterizationScaleForElement`)
//! and the window size feed layout rounding and `update_layout` (LAYT-10); Focus, input and
//! XamlRoot are later phases.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use uno_appmodel::DisplayInformation;
use uno_base::Strong;
use uno_composition::ContainerVisual;
use uno_props::DependencyObject;
use uno_types::SizeF;

use crate::composition_target::VisualSyncCounts;
use crate::event_manager::{has_dispatcher, request_raise_loaded_on_next_tick};
use crate::live_tree::{self, LiveTreeError};
use crate::ui_element::{UIElement, is_ui_element};
use crate::window::Window;
use crate::xaml_root::{XamlRoot, XamlRootChangedHandlerList};

/// `Window.SizeChanged`.
const UNTOLD_WINDOW: u8 = 1;
/// `XamlRoot.Changed`.
const UNTOLD_ROOT: u8 = 2;
/// What else a new size does: adaptive triggers and light-dismiss popups.
const UNTOLD_SIZE: u8 = 4;
/// `DisplayInformation.DpiChanged`.
const UNTOLD_DPI: u8 = 8;

pub(crate) struct ContentRootState {
    root_visual: RefCell<Option<Strong<DependencyObject>>>,
    rasterization_scale: Cell<f32>,
    size: Cell<SizeF>,
    /// The `UNTOLD_*` events of [`ContentRoot::set_metrics`] that the app has not heard yet.
    untold: Cell<u8>,
    /// The window size the last `update_layout` pass ran with (`m_previousPluginWidth`/
    /// `m_previousPluginHeight` in `CLayoutManager`); a change forces a measure pass
    /// (LayoutManager.cpp:254-262).
    previous_layout_size: Cell<Option<SizeF>>,
    /// The last layout did not come to rest, and the app has heard of it.
    layout_endless: Cell<bool>,
    pub(crate) viewport_changes: crate::layout_manager::ViewportChanges,
    /// The last layout left out elements that are nested too deep, and the app has heard of it.
    layout_too_deep: Cell<bool>,
    /// `XamlRoot.Changed` handlers (`XamlRootChangedHandlerList`).
    changed_handlers: RefCell<XamlRootChangedHandlerList>,
    /// The content root's root composition visual (plan 03-12): the root element's visual is its
    /// only child and `composition_target::frame` commits it.
    composition_root: RefCell<Option<ContainerVisual>>,
    /// Elements whose content was re-recorded by the last `composition_target::frame` pass.
    recorded_element_count: Cell<u64>,
    /// Visuals the compositor recorded by the last `composition_target::frame` pass.
    recorded_visual_count: Cell<u64>,
    /// What the sync and record walks of the last frame visited.
    visual_sync_counts: Cell<VisualSyncCounts>,
    /// The host window token this content root belongs to (the value the core passes back in
    /// `HostServices` calls, ABI-05).
    host_window: Cell<u64>,
    /// Per-root input state: pointer states, the nested-event queue and activation
    /// (`InputManager`, ABI-05/TREE-04).
    input_state: RefCell<crate::input_manager::RootInputState>,
    /// Per-root focus state: the focused element, real focus state and focus lock
    /// (`CFocusManager`, TREE-06).
    focus: RefCell<crate::focus_manager::FocusRootState>,
    /// The root-owned focus-visual overlay (plan 05-15): its composition container and the
    /// options last applied.
    focus_overlay: RefCell<crate::focus_rect::FocusOverlayState>,
    /// The root's internal popup layer (plan 05-19), created on the first popup open.
    popup_root: RefCell<Option<Strong<DependencyObject>>>,
    /// The root's access-key export (`CContentRoot::m_akExport`, ContentRoot.h:186; plan 05-22).
    ak_export: RefCell<crate::access_keys::AkExport>,
    /// The root's KeyTip manager (plan 05-23): per-root KeyTip entries and popups.
    key_tip_manager: RefCell<crate::key_tip_manager::KeyTipManager>,
}

/// The dispatcher and the root registry can outlive the tables used to leave a tree.
/// A destroyed table means thread exit. A missing dispatcher alone does not.
fn leave_tables_available() -> bool {
    ROOT_REGISTRY.try_with(|_| ()).is_ok()
        && crate::focus_manager::can_leave_tree()
        && crate::flyout_base::can_leave_tree()
        && crate::context_menu_processor::can_leave_tree()
        && crate::gesture_input::can_leave_tree()
        && crate::brush_paint::can_leave_tree()
}

impl Drop for ContentRootState {
    fn drop(&mut self) {
        // A XamlRoot handle can outlive ContentRoot. At thread exit the handler contexts
        // may already be gone, so discard the records without calling their release functions.
        let tables_available = leave_tables_available();
        if !tables_available {
            self.changed_handlers.get_mut().records.clear();
        }
        // A content root going away closes its open popups (`CPopupRoot::
        // CloseAllPopupsForTreeReset`, Popup.cpp:3987-4024) without raising `Closed`. Closing sets
        // `IsOpen`, which observers and bindings of the app hear. So without a queue only the
        // children of the popups leave (see `ContentRoot::drop`).
        if let Some(popup_root) = self.popup_root.get_mut().take() {
            if !tables_available {
                // The popup's children can have release callbacks of their own (T-15-11).
                std::mem::forget(popup_root);
            } else if has_dispatcher() {
                crate::popup_root::close_all_silently(&popup_root);
            } else {
                live_tree::leave_silently(&popup_root);
            }
        }
    }
}

impl ContentRootState {
    pub(crate) fn root_visual(&self) -> Option<Strong<DependencyObject>> {
        self.root_visual.borrow().clone()
    }

    pub(crate) fn rasterization_scale(&self) -> f32 {
        self.rasterization_scale.get()
    }

    pub(crate) fn size(&self) -> SizeF {
        self.size.get()
    }

    /// The window size the last `update_layout` pass ran with, or `None` before the first pass.
    pub(crate) fn previous_layout_size(&self) -> Option<SizeF> {
        self.previous_layout_size.get()
    }

    /// Records the window size of the layout pass that just ran.
    pub(crate) fn set_previous_layout_size(&self, size: SizeF) {
        self.previous_layout_size.set(Some(size));
    }

    /// Whether the last layout of a frame did not come to rest. The app has heard of it then.
    pub(crate) fn is_layout_endless(&self) -> bool {
        self.layout_endless.get()
    }

    pub(crate) fn set_layout_endless(&self, endless: bool) {
        self.layout_endless.set(endless);
    }

    /// Whether the last layout left out elements that are nested too deep. The app has heard of it
    /// then.
    pub(crate) fn is_layout_too_deep(&self) -> bool {
        self.layout_too_deep.get()
    }

    pub(crate) fn set_layout_too_deep(&self, too_deep: bool) {
        self.layout_too_deep.set(too_deep);
    }

    pub(crate) fn changed_handlers(&self) -> &RefCell<XamlRootChangedHandlerList> {
        &self.changed_handlers
    }

    /// The host window token this content root belongs to (ABI-05).
    pub(crate) fn host_window(&self) -> u64 {
        self.host_window.get()
    }

    /// Per-root input state: pointer states, captures, cursor and the nested-event queue.
    pub(crate) fn input_state(&self) -> &RefCell<crate::input_manager::RootInputState> {
        &self.input_state
    }

    /// Per-root focus state (`CFocusManager`, TREE-06).
    pub(crate) fn focus_state(&self) -> &RefCell<crate::focus_manager::FocusRootState> {
        &self.focus
    }

    /// The root-owned focus-visual overlay state (plan 05-15).
    pub(crate) fn focus_overlay_state(&self) -> &RefCell<crate::focus_rect::FocusOverlayState> {
        &self.focus_overlay
    }

    /// The root's internal popup layer (plan 05-19), if a popup has opened on this root.
    pub(crate) fn popup_root(&self) -> Option<Strong<DependencyObject>> {
        self.popup_root.borrow().clone()
    }

    /// The root's access-key export (`CContentRoot::GetAKExport()`, plan 05-22).
    pub(crate) fn ak_export(&self) -> &RefCell<crate::access_keys::AkExport> {
        &self.ak_export
    }

    /// The root's KeyTip manager (plan 05-23).
    pub(crate) fn key_tip_manager(&self) -> &RefCell<crate::key_tip_manager::KeyTipManager> {
        &self.key_tip_manager
    }

    /// Stores the root's popup layer element.
    pub(crate) fn set_popup_root(&self, popup_root: Strong<DependencyObject>) {
        *self.popup_root.borrow_mut() = Some(popup_root);
    }
}

thread_local! {
    /// Root element address -> the content root that owns it, so an element can find its
    /// rasterization scale by walking parents to the root (`RootScale::GetRasterizationScaleForElement`).
    static ROOT_REGISTRY: RefCell<Vec<(usize, Weak<ContentRootState>)>> = const { RefCell::new(Vec::new()) };
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn unregister_root(root: &DependencyObject) {
    let ptr = address(root);
    // At thread exit the registry may already be destroyed: nothing is left to remove then.
    let _ = ROOT_REGISTRY.try_with(|roots| {
        let mut roots = roots.borrow_mut();
        roots.retain(|(p, _)| *p != ptr);
    });
}

fn register_root(root: &Strong<DependencyObject>, state: &Rc<ContentRootState>) {
    let ptr = address(root);
    ROOT_REGISTRY.with(|roots| {
        let mut roots = roots.borrow_mut();
        roots.retain(|(_, weak)| weak.strong_count() > 0);
        roots.retain(|(p, _)| *p != ptr);
        roots.push((ptr, Rc::downgrade(state)));
    });
}

/// A content root: the owner of one live element tree.
pub struct ContentRoot {
    state: Rc<ContentRootState>,
}

impl Default for ContentRoot {
    fn default() -> Self {
        ContentRoot::new()
    }
}

impl ContentRoot {
    /// An empty content root with rasterization scale 1.0 and a zero window size.
    pub fn new() -> ContentRoot {
        ContentRoot {
            state: Rc::new(ContentRootState {
                root_visual: RefCell::new(None),
                rasterization_scale: Cell::new(1.0),
                size: Cell::new(SizeF::default()),
                untold: Cell::new(0),
                previous_layout_size: Cell::new(None),
                layout_endless: Cell::new(false),
                viewport_changes: Default::default(),
                layout_too_deep: Cell::new(false),
                changed_handlers: RefCell::new(XamlRootChangedHandlerList::default()),
                composition_root: RefCell::new(None),
                recorded_element_count: Cell::new(0),
                recorded_visual_count: Cell::new(0),
                visual_sync_counts: Cell::new(VisualSyncCounts::default()),
                host_window: Cell::new(0),
                input_state: RefCell::new(crate::input_manager::RootInputState::default()),
                focus: RefCell::new(crate::focus_manager::FocusRootState::default()),
                focus_overlay: RefCell::new(crate::focus_rect::FocusOverlayState::default()),
                popup_root: RefCell::new(None),
                ak_export: RefCell::new(crate::access_keys::AkExport::default()),
                key_tip_manager: RefCell::new(crate::key_tip_manager::KeyTipManager::default()),
            }),
        }
    }

    /// The host window token this content root belongs to (`0` until a host sets one).
    pub fn host_window(&self) -> u64 {
        self.state.host_window.get()
    }

    /// Sets the host window token the core passes back in `HostServices` calls (ABI-05).
    pub fn set_host_window(&self, window: u64) {
        self.state.host_window.set(window);
    }

    /// Whether the host last reported this window as activated (`InputEvent::Activated` /
    /// `Deactivated`).
    pub fn is_activated(&self) -> bool {
        self.state.input_state.borrow().activated
    }

    /// `CoreWindow.GetKeyState(key)` for this root: the tracked down/locked state of one
    /// `Windows.System.VirtualKey` value (plan 05-13).
    pub fn get_key_state(&self, virtual_key: u32) -> crate::key_state::KeyState {
        self.state.input_state.borrow().key_state.get_key_state(virtual_key)
    }

    /// The root's currently held modifier keys as `Windows.System.VirtualKeyModifiers` bits
    /// (`InputManager.Keyboard.cs` `SyncModifierStates` counterpart).
    pub fn keyboard_modifiers(&self) -> u32 {
        self.state.input_state.borrow().key_state.modifiers()
    }

    /// The per-root input state cell (pointer states, nested-event queue, activation).
    pub(crate) fn input_state(&self) -> &RefCell<crate::input_manager::RootInputState> {
        &self.state.input_state
    }

    /// The content root's focus-visual overlay container (plan 05-15): its children are the
    /// outer and inner focus rectangles while a keyboard-focused element shows system focus
    /// visuals, and empty otherwise.
    pub fn focus_overlay(&self) -> ContainerVisual {
        let mut overlay = self.state.focus_overlay.borrow_mut();
        overlay
            .container_mut()
            .get_or_insert_with(|| crate::composition_target::shared_compositor().create_container_visual())
            .clone()
    }

    /// The content root's shared state, for the gesture wiring (recogniser registry lookup).
    pub(crate) fn state(&self) -> &Rc<ContentRootState> {
        &self.state
    }

    /// The current root visual.
    pub fn root_visual(&self) -> Option<Strong<DependencyObject>> {
        self.state.root_visual.borrow().clone()
    }

    /// The root's rasterization scale (`XamlRoot.RasterizationScale`), default 1.0.
    pub fn rasterization_scale(&self) -> f32 {
        self.state.rasterization_scale.get()
    }

    /// Sets the rasterization scale alone; see [`ContentRoot::set_metrics`].
    pub fn set_rasterization_scale(&self, scale: f32) {
        self.set_metrics(self.size(), scale);
    }

    /// The window has this size in DIPs and this scale now: the one entry for both, so that the app
    /// hears of a change once and every handler reads both new values and the new `Window.Bounds`.
    ///
    /// A size that is negative or not finite and a scale that is not finite and positive are
    /// dropped (WR-03, T-03-14: they would corrupt the layout); the other value still counts. A
    /// value of before does nothing. A new scale dirties every element, because layout rounding
    /// depends on it (xcpcore.cpp:6070-6113), a new size only the root.
    ///
    /// The order is the one of Uno (`NativeWindowWrapperBase.PublishChanges`, then
    /// `NotifyDpiChanged` in `Win32WindowWrapper.OnWmDpiChanged`): `Window.SizeChanged`,
    /// `XamlRoot.Changed`, the adaptive triggers and the light-dismiss popups, `DpiChanged`. The
    /// host updates what its display service answers before. A handler can change the values again:
    /// that inner call tells what is still untold, with the last values, and nothing is left here.
    pub fn set_metrics(&self, size: SizeF, scale: f32) {
        let state = &self.state;
        let sized = size.width.is_finite()
            && size.height.is_finite()
            && size.width >= 0.0
            && size.height >= 0.0
            && state.size.get() != size;
        let scaled = scale.is_finite() && scale > 0.0 && state.rasterization_scale.get() != scale;
        if !sized && !scaled {
            return;
        }
        let mut untold = state.untold.get() | UNTOLD_ROOT;
        if sized {
            state.size.set(size);
            untold |= UNTOLD_WINDOW | UNTOLD_SIZE;
        }
        if scaled {
            state.rasterization_scale.set(scale);
            untold |= UNTOLD_DPI;
            // Layout clips and rounded border widths depend on the scale without a layout change.
            if let Some(popup_root) = state.popup_root() {
                uno_props::visual_sync::mark_force(&popup_root);
            }
            for root in self.root_visual().into_iter().chain(crate::popup_root::open_popup_children(self)) {
                uno_props::visual_sync::mark_force(&root);
                UIElement::recursive_invalidate_measure(&root);
            }
        } else if let Some(root) = self.root_visual() {
            UIElement::invalidate_measure(&root);
        }
        state.untold.set(untold);
        if sized {
            Window::store_bounds_of(self);
        }

        let take = |event: u8| {
            let untold = state.untold.get();
            state.untold.set(untold & !event);
            untold & event != 0
        };
        if take(UNTOLD_WINDOW) {
            Window::on_root_size_changed(self);
        }
        if take(UNTOLD_ROOT) {
            self.xaml_root().raise_changed();
        }
        if take(UNTOLD_SIZE) {
            // The qualifier context's window size changed: adaptive triggers re-evaluate.
            crate::visual_state_manager::on_window_size_changed();
            // `Popup::OnXamlRootChanged` (Popup_Partial.cpp:622-655): a size change closes open
            // light-dismiss-enabled popups.
            crate::popup_root::on_window_size_changed(state);
        }
        if take(UNTOLD_DPI) && self.root_visual().is_some() {
            DisplayInformation::notify_dpi_changed();
        }
    }

    /// The logical window size the content is laid out against.
    pub fn size(&self) -> SizeF {
        self.state.size.get()
    }

    /// Sets the logical window size alone; see [`ContentRoot::set_metrics`].
    pub fn set_size(&self, size: SizeF) {
        self.set_metrics(size, self.rasterization_scale());
    }

    /// The `XamlRoot` for this content root (`XamlRoot.GetForElement`, XamlRoot.mux.cs:64).
    pub fn xaml_root(&self) -> XamlRoot {
        XamlRoot::from_state(Rc::clone(&self.state))
    }

    /// The content root's root composition visual, created lazily (plan 03-12).
    pub(crate) fn composition_root(&self) -> ContainerVisual {
        let mut slot = self.state.composition_root.borrow_mut();
        slot.get_or_insert_with(|| {
            crate::composition_target::shared_compositor().create_container_visual()
        })
        .clone()
    }

    /// How many elements had their content re-recorded by the last `composition_target::frame`
    /// pass (tests measure selective re-record).
    pub fn recorded_element_count(&self) -> u64 {
        self.state.recorded_element_count.get()
    }

    /// Resets the recorded-element counter (the frame pass starts at zero).
    pub(crate) fn reset_recorded_element_count(&self) {
        self.state.recorded_element_count.set(0);
    }

    /// Records the number of elements the frame pass re-recorded.
    pub(crate) fn set_recorded_element_count(&self, count: u64) {
        self.state.recorded_element_count.set(count);
    }

    /// How many visuals the `Compositor` recorded in the last `composition_target::frame` pass
    /// (sprite and shape visuals; element visuals are counted by [`Self::recorded_element_count`]).
    pub fn recorded_visual_count(&self) -> u64 {
        self.state.recorded_visual_count.get()
    }

    /// Records the number of visuals the compositor recorded.
    pub(crate) fn set_recorded_visual_count(&self, count: u64) {
        self.state.recorded_visual_count.set(count);
    }

    /// How many elements the sync and record walks of the last frame visited (diagnostics: an
    /// unchanged frame visits none).
    #[doc(hidden)]
    pub fn visual_sync_counts(&self) -> VisualSyncCounts {
        self.state.visual_sync_counts.get()
    }

    pub(crate) fn set_visual_sync_counts(&self, counts: VisualSyncCounts) {
        self.state.visual_sync_counts.set(counts);
    }

    /// Replaces the root visual. The old tree leaves (Unloaded queued parent first), the new
    /// tree enters synchronously, and Loaded is raised by the frame that first lays it out.
    ///
    /// Fails without changing anything when there is `root` and no dispatcher queue on this
    /// thread, when `root` is not a `UIElement`, when it already has a parent, or when it is
    /// already in a live tree (for example another content root's root visual). Setting the
    /// current root again is a no-op.
    ///
    /// `None` needs no queue. Without one the Unloaded events wait until the next queue of the
    /// thread raises events.
    pub fn set_root_visual(&self, root: Option<Strong<DependencyObject>>) -> Result<(), LiveTreeError> {
        if let Some(root) = &root {
            if !has_dispatcher() {
                return Err(LiveTreeError::NoDispatcherQueue);
            }
            if !is_ui_element(root) {
                return Err(LiveTreeError::NotUIElement);
            }
            // Re-setting the current root changes nothing (WR-04): no capture/focus release,
            // no leave/enter and no Loaded request.
            if self
                .state
                .root_visual
                .borrow()
                .as_ref()
                .is_some_and(|current| current.ptr_eq(root))
            {
                return Ok(());
            }
            if root.parent().is_some() {
                return Err(LiveTreeError::AlreadyParented);
            }
            // A root visual belongs to one live tree at a time (CR-02): reject an element that
            // is already live (another window's root) before any state changes.
            if live_tree::is_live(root) {
                return Err(LiveTreeError::AlreadyLive);
            }
        }
        let old = self.state.root_visual.replace(root.clone());
        if let Some(old) = &old {
            // Release pointer captures before the root is unregistered, so the leaving subtree
            // still resolves its owning root (T-05-13).
            crate::pointer_capture::release_all_in_subtree(old);
            // Release focus while the old tree is still registered (TREE-06).
            crate::focus_manager::on_root_visual_leaving(&self.state);
            unregister_root(old);
            uno_styling::framework_theming::unregister_theme_root(old);
            live_tree::leave(old);
            // App code that ran there set another root visual, which stays.
            let current = self.state.root_visual();
            if current.as_ref().map(|current| std::ptr::from_ref(&**current))
                != root.as_ref().map(|root| std::ptr::from_ref(&**root))
            {
                return Ok(());
            }
        }
        if let Some(root) = &root {
            register_root(root, &self.state);
            // A content root is a theme root: a provider/app theme flip walks it (D-02).
            uno_styling::framework_theming::register_theme_root(root);
            uno_styling::framework_theming::install_theme_popups(crate::popup_root::theme_popups);
            // ... and a text-scale change re-measures its text (A11Y-02).
            uno_text::install_text_scale_changed_handler(crate::text_block::on_text_scale_changed);
            live_tree::enter(root);
        }
        let requested = request_raise_loaded_on_next_tick();
        if root.is_some() { requested } else { Ok(()) }
    }
}

impl Drop for ContentRoot {
    /// Leaves the root visual's live tree (`CContentRoot::Close` -> `VisualTree::ResetRoots` ->
    /// `RemoveRoot` -> `Leave`, ContentRoot.cpp:241-257, VisualTree.cpp:1050-1071), so a dropped
    /// content root never strands its element live; the popups close afterwards in
    /// `ContentRootState::drop`.
    ///
    /// This is the safety net: a clean end sets the root visual to `None` before, in a normal call.
    /// With a dispatcher queue the tree leaves as in that call, which can run code of the app here.
    /// Without one, the elements only stop being live ([`live_tree::leave_silently`]).
    fn drop(&mut self) {
        if !leave_tables_available() {
            // The thread is ending. Even dropping the last reference after a silent walk
            // would run release callbacks of the page, its children and any open popups.
            // Retain the tree as for pending events (T-15-11). A normal close never does this.
            std::mem::forget(Rc::clone(&self.state));
            return;
        }
        if has_dispatcher() {
            if self.state.root_visual().is_some() {
                let _ = self.set_root_visual(None);
            }
        } else if let Some(root) = self.state.root_visual.take() {
            unregister_root(&root);
            uno_styling::framework_theming::unregister_theme_root(&root);
            live_tree::leave_silently(&root);
        }
    }
}

/// Every live content root on this thread (WinUI's `CContentRootCoordinator::GetContentRoots`,
/// used by `AccessKeyManager`'s thread-wide display-mode and exit queries).
pub(crate) fn live_root_states() -> Vec<Rc<ContentRootState>> {
    ROOT_REGISTRY.with(|roots| {
        roots
            .borrow()
            .iter()
            .filter_map(|(_, weak)| weak.upgrade())
            .collect()
    })
}

/// The most recently registered live content root (WinUI's CoreWindow content-root fallback,
/// used by the `FocusManager` static APIs when no search root or focused element names one).
pub(crate) fn most_recent_root_state() -> Option<Rc<ContentRootState>> {
    ROOT_REGISTRY.with(|roots| {
        roots
            .borrow()
            .iter()
            .rev()
            .find_map(|(_, weak)| weak.upgrade())
    })
}

/// The content root state that owns the tree containing `element`, found by walking parents to
/// the root element and matching it against the registered roots
/// (`VisualTree::GetContentRootForElement`). An open popup (or a child whose parent chain passes
/// through one) resolves through the content root the popup opened on, so a parentless popup's
/// child still has a `XamlRoot` (`XamlRoot.GetForElement` walks the visual parent chain, whose
/// popup child's parent is the popup root).
fn root_state_for(element: &DependencyObject) -> Option<Rc<ContentRootState>> {
    let mut current = uno_base::Weak::from_ref(element).upgrade();
    while let Some(node) = current {
        if crate::popup::is_popup(&node)
            && let Some(state) = crate::popup::registered_root_state(&node)
        {
            return Some(state);
        }
        current = node.parent();
    }
    let mut root_ptr = address(element);
    let mut parent = element.parent();
    while let Some(current) = parent {
        root_ptr = address(&current);
        parent = current.parent();
    }
    // A freed text control asks for its root. At thread exit the registry may already be
    // destroyed: there is no root then.
    ROOT_REGISTRY
        .try_with(|roots| {
            let mut roots = roots.borrow_mut();
            roots.retain(|(_, weak)| weak.strong_count() > 0);
            roots
                .iter()
                .find(|(ptr, _)| *ptr == root_ptr)
                .and_then(|(_, weak)| weak.upgrade())
        })
        .ok()
        .flatten()
}

/// The content root state that owns the tree containing `element`, for crate-internal input
/// bookkeeping (pointer capture and cursor resolution).
pub(crate) fn root_state_for_element(element: &DependencyObject) -> Option<Rc<ContentRootState>> {
    root_state_for(element)
}

/// The rasterization scale layout rounding uses for `element`
/// (`RootScale::GetRasterizationScaleForElement`): the owning content root's scale, or 1.0 when
/// the element is not in a live tree. A non-positive or non-finite scale is treated as 1.0
/// (edge-probe assumption recorded in the plan SUMMARY).
pub(crate) fn rasterization_scale_for(element: &DependencyObject) -> f32 {
    let scale = root_state_for(element).map_or(1.0, |state| state.rasterization_scale());
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// The window size the state triggers of `element` evaluate against (the visual tree's
/// qualifier context). An element outside every live tree uses the most recently registered
/// content root, like WinUI's CoreWindow content-root fallback
/// (`VisualStateManagerActuator::InitializeStateTriggers`).
pub(crate) fn window_size_for(element: &DependencyObject) -> SizeF {
    if let Some(state) = root_state_for(element) {
        return state.size();
    }
    ROOT_REGISTRY.with(|roots| {
        roots
            .borrow()
            .iter()
            .rev()
            .find_map(|(_, weak)| weak.upgrade())
            .map_or(SizeF::default(), |state| state.size())
    })
}

/// The `XamlRoot` of the content root whose live tree contains `element`
/// (`XamlRoot.GetForElement`, XamlRoot.mux.cs:64).
pub(crate) fn xaml_root_for(element: &DependencyObject) -> Option<XamlRoot> {
    root_state_for(element).map(XamlRoot::from_state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_size_ignores_negative_and_non_finite_sizes() {
        let root = ContentRoot::new();
        root.set_size(SizeF {
            width: 400.0,
            height: 300.0,
        });
        for size in [
            SizeF { width: -10.0, height: 300.0 },
            SizeF { width: 400.0, height: -1.0 },
            SizeF { width: f32::NAN, height: 300.0 },
            SizeF { width: 400.0, height: f32::INFINITY },
            SizeF { width: f32::NEG_INFINITY, height: f32::NEG_INFINITY },
        ] {
            root.set_size(size);
            assert_eq!(
                root.size(),
                SizeF { width: 400.0, height: 300.0 },
                "set_size({size:?}) is ignored"
            );
        }
    }
}
