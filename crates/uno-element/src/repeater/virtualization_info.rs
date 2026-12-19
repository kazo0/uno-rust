//! `VirtualizationInfo`: the per-element bookkeeping an `ItemsRepeater` keeps for every element
//! it realises: owner, data index, pin count, unique id and last arrange bounds (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/VirtualizationInfo.cpp
//!   winui@14364e6c src/controls/dev/Repeater/VirtualizationInfo.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/VirtualizationInfo.cs
//!
//! WinUI attaches the info to the element through a private attached property
//! (`ItemsRepeater::GetVirtualizationInfoProperty`); the port keeps it beside the element in the
//! repeater's `ViewManager` state (`view_manager.rs`), which is the only reader. The ownership
//! state machine (`MoveOwnershipTo*`) and the pin counter follow `VirtualizationInfo.cpp`
//! exactly; its `MUX_ASSERT`s become `debug_assert!`s.
//!
//! Deviations: `AddPin`/`RemovePin` on an unrealised element and an unbalanced `RemovePin`
//! throw `E_FAIL` in WinUI; the port has no exception channel, so they leave the counter
//! unchanged and return it. The `x:Phase` fields (`Data`, `DataTemplateComponent`) live in
//! the `Phaser`'s side tables (07-30); this struct carries the phase number.

use uno_types::RectF;

/// `VirtualizationInfo::PhaseNotSpecified` (VirtualizationInfo.h:55).
pub const PHASE_NOT_SPECIFIED: i32 = i32::MIN;
/// `VirtualizationInfo::PhaseReachedEnd` (VirtualizationInfo.h:56).
pub const PHASE_REACHED_END: i32 = -1;

/// `ItemsRepeater::InvalidRect` (ItemsRepeater.cpp:25): the arrange bounds of an element that
/// has not been arranged since it was realised.
pub const INVALID_RECT: RectF = RectF {
    x: -1.0,
    y: -1.0,
    width: -1.0,
    height: -1.0,
};

/// `ElementOwner` (VirtualizationInfo.h:7-22): who currently holds an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementOwner {
    /// All elements are originally owned by the view generator.
    ElementFactory,
    /// Ownership is transferred to the layout when it calls `GetElement`.
    Layout,
    /// The element was cleared while pinned (outside of a 'remove' collection change).
    PinnedPool,
    /// The element was cleared by a reset and the data source supports unique ids.
    UniqueIdResetPool,
    /// The element was cleared due to a 'remove'-like collection change and is animating out.
    Animator,
}

/// The bookkeeping of one realised element (`VirtualizationInfo.h:26-115`).
#[derive(Clone, Debug, PartialEq)]
pub struct VirtualizationInfo {
    pin_counter: u32,
    index: i32,
    unique_id: String,
    owner: ElementOwner,
    arrange_bounds: RectF,
    keep_alive: bool,
    auto_recycle_candidate: bool,
    must_clear_data_context: bool,
    /// `m_phase` (`VirtualizationInfo.h:106`): the next x:Phase to run, `PHASE_NOT_SPECIFIED`
    /// before phasing starts.
    phase: i32,
}

impl Default for VirtualizationInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualizationInfo {
    /// `VirtualizationInfo()` (VirtualizationInfo.cpp:14-16): owned by the element factory,
    /// index -1, invalid arrange bounds.
    pub fn new() -> Self {
        VirtualizationInfo {
            pin_counter: 0,
            index: -1,
            unique_id: String::new(),
            owner: ElementOwner::ElementFactory,
            arrange_bounds: INVALID_RECT,
            keep_alive: false,
            auto_recycle_candidate: false,
            must_clear_data_context: false,
            phase: PHASE_NOT_SPECIFIED,
        }
    }

    /// `MustClearDataContext`: the view manager set the element's `DataContext` when it was
    /// realised and clears it when the element goes back to the element factory.
    /// `Phase` (`VirtualizationInfo.h:47-48`).
    pub fn phase(&self) -> i32 {
        self.phase
    }

    /// Sets `Phase`.
    pub fn set_phase(&mut self, phase: i32) {
        self.phase = phase;
    }

    pub fn must_clear_data_context(&self) -> bool {
        self.must_clear_data_context
    }

    pub fn set_must_clear_data_context(&mut self, value: bool) {
        self.must_clear_data_context = value;
    }

    pub fn owner(&self) -> ElementOwner {
        self.owner
    }

    pub fn index(&self) -> i32 {
        self.index
    }

    /// Pinned means the element is protected from getting cleared by layout; it may still be
    /// cleared by a collection change.
    pub fn is_pinned(&self) -> bool {
        self.pin_counter > 0
    }

    pub fn pin_count(&self) -> u32 {
        self.pin_counter
    }

    pub fn is_held_by_layout(&self) -> bool {
        self.owner == ElementOwner::Layout
    }

    pub fn is_in_pinned_pool(&self) -> bool {
        self.owner == ElementOwner::PinnedPool
    }

    pub fn is_in_unique_id_reset_pool(&self) -> bool {
        self.owner == ElementOwner::UniqueIdResetPool
    }

    pub fn is_realized(&self) -> bool {
        self.is_held_by_layout() || self.is_in_pinned_pool()
    }

    pub fn unique_id(&self) -> &str {
        &self.unique_id
    }

    pub fn arrange_bounds(&self) -> RectF {
        self.arrange_bounds
    }

    pub fn set_arrange_bounds(&mut self, value: RectF) {
        self.arrange_bounds = value;
    }

    pub fn keep_alive(&self) -> bool {
        self.keep_alive
    }

    pub fn set_keep_alive(&mut self, value: bool) {
        self.keep_alive = value;
    }

    pub fn auto_recycle_candidate(&self) -> bool {
        self.auto_recycle_candidate
    }

    pub fn set_auto_recycle_candidate(&mut self, value: bool) {
        self.auto_recycle_candidate = value;
    }

    /// `MoveOwnershipToLayoutFromElementFactory` (VirtualizationInfo.cpp:52-73).
    pub fn move_ownership_to_layout_from_element_factory(&mut self, index: i32, unique_id: &str) {
        debug_assert_eq!(self.owner, ElementOwner::ElementFactory);
        self.owner = ElementOwner::Layout;
        self.index = index;
        self.unique_id = unique_id.to_owned();
    }

    /// `MoveOwnershipToLayoutFromUniqueIdResetPool` (VirtualizationInfo.cpp:75-86).
    pub fn move_ownership_to_layout_from_unique_id_reset_pool(&mut self) {
        debug_assert_eq!(self.owner, ElementOwner::UniqueIdResetPool);
        self.owner = ElementOwner::Layout;
    }

    /// `MoveOwnershipToLayoutFromPinnedPool` (VirtualizationInfo.cpp:88-100).
    pub fn move_ownership_to_layout_from_pinned_pool(&mut self) {
        debug_assert_eq!(self.owner, ElementOwner::PinnedPool);
        debug_assert!(self.is_pinned());
        self.owner = ElementOwner::Layout;
    }

    /// `MoveOwnershipToElementFactory` (VirtualizationInfo.cpp:102-118): forgets the index,
    /// pins, unique id and arrange bounds.
    pub fn move_ownership_to_element_factory(&mut self) {
        debug_assert_ne!(self.owner, ElementOwner::ElementFactory);
        self.owner = ElementOwner::ElementFactory;
        self.pin_counter = 0;
        self.index = -1;
        self.unique_id.clear();
        self.arrange_bounds = INVALID_RECT;
    }

    /// `MoveOwnershipToUniqueIdResetPoolFromLayout` (VirtualizationInfo.cpp:120-133): the pin
    /// count survives, so a container that survives the reset stays pinned.
    pub fn move_ownership_to_unique_id_reset_pool_from_layout(&mut self) {
        debug_assert_eq!(self.owner, ElementOwner::Layout);
        self.owner = ElementOwner::UniqueIdResetPool;
    }

    /// `MoveOwnershipToAnimator` (VirtualizationInfo.cpp:135-151).
    pub fn move_ownership_to_animator(&mut self) {
        debug_assert!(
            self.owner == ElementOwner::Layout || self.owner == ElementOwner::UniqueIdResetPool
        );
        self.owner = ElementOwner::Animator;
        self.index = -1;
        self.pin_counter = 0;
    }

    /// `MoveOwnershipToPinnedPool` (VirtualizationInfo.cpp:153-164).
    pub fn move_ownership_to_pinned_pool(&mut self) {
        debug_assert_eq!(self.owner, ElementOwner::Layout);
        self.owner = ElementOwner::PinnedPool;
    }

    /// `AddPin` (VirtualizationInfo.cpp:168-182). An unrealised element is not pinned (WinUI
    /// throws "You can't pin an unrealized element.").
    pub fn add_pin(&mut self) -> u32 {
        if self.is_realized() {
            self.pin_counter += 1;
        }
        self.pin_counter
    }

    /// `RemovePin` (VirtualizationInfo.cpp:184-204). Unpinning an unrealised or unpinned
    /// element leaves the counter unchanged (WinUI throws `E_FAIL`).
    pub fn remove_pin(&mut self) -> u32 {
        if self.is_realized() && self.is_pinned() {
            self.pin_counter -= 1;
        }
        self.pin_counter
    }

    /// `UpdateIndex` (VirtualizationInfo.cpp:206-222).
    pub fn update_index(&mut self, new_index: i32) {
        debug_assert!(self.is_realized());
        self.index = new_index;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ownership_state_machine_tracks_index_pins_and_bounds() {
        let mut info = VirtualizationInfo::new();
        assert_eq!(info.owner(), ElementOwner::ElementFactory);
        assert_eq!(info.add_pin(), 0, "an unrealised element cannot be pinned");

        info.move_ownership_to_layout_from_element_factory(3, "k3");
        assert!(info.is_held_by_layout() && info.is_realized());
        assert_eq!((info.index(), info.unique_id()), (3, "k3"));
        assert_eq!(info.add_pin(), 1);
        info.set_arrange_bounds(RectF {
            x: 0.0,
            y: 10.0,
            width: 5.0,
            height: 5.0,
        });

        info.move_ownership_to_pinned_pool();
        assert!(info.is_in_pinned_pool() && info.is_realized());
        info.move_ownership_to_layout_from_pinned_pool();
        info.move_ownership_to_unique_id_reset_pool_from_layout();
        assert_eq!(info.pin_count(), 1, "reset pool keeps the pin count");
        info.move_ownership_to_layout_from_unique_id_reset_pool();
        assert_eq!(info.remove_pin(), 0);
        assert_eq!(info.remove_pin(), 0, "unbalanced unpin is ignored");

        info.move_ownership_to_element_factory();
        assert_eq!(info.index(), -1);
        assert_eq!(info.unique_id(), "");
        assert_eq!(info.arrange_bounds(), INVALID_RECT);
    }
}
