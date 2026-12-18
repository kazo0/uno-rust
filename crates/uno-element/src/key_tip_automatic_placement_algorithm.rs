//! Pure automatic KeyTip placement (`KeytipAutomaticPlacementAlgorithm`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/KeyTips/KeytipAutomaticPlacementAlgorithm.cpp
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/KeytipAutomaticPlacementAlgorithm.h
//!
//! `PositionKeyTips` places the explicitly positioned KeyTips first, then iterates up to
//! `c_numIterations` times over the automatic ones, trying Bottom, Top, Left, Right and Center
//! (in `KeyTipPlacementMode` enum order) and choosing the candidate with the lowest occlusion
//! cost: 0 when nothing is occluded, 1 per focusable element, 3 for the KeyTip's own owner,
//! 10 per element with access keys, and 10000 for occluding another KeyTip. Ties are broken by
//! the placement modes of nearby KeyTips (`ChoosePlacement`). A KeyTip with no position that
//! fits the screen bounds is set to `Hidden`. The port is in-window (D-10), so there is no
//! monitor detection: `GetScreenBounds` returns the root's visible bounds.

/// `XRECTF_RB` (minxcptypes.h:242-250): a left/top/right/bottom rectangle in DIPs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectBounds {
    /// Left edge.
    pub left: f32,
    /// Top edge.
    pub top: f32,
    /// Right edge.
    pub right: f32,
    /// Bottom edge.
    pub bottom: f32,
}

impl RectBounds {
    /// The empty rectangle (`EmptyRectF`: all zero).
    pub const ZERO: RectBounds = RectBounds {
        left: 0.0,
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
    };

    /// `XRECTF_RB::IsUniform` (minxcptypes.h:249).
    pub fn is_uniform(&self) -> bool {
        self.left == self.top && self.left == self.right && self.left == self.bottom
    }

    /// `DoRectsIntersect(XRECTF_RB, XRECTF_RB)` (inlined.cpp:486-493).
    pub fn intersects(&self, other: &RectBounds) -> bool {
        self.left < other.right
            && self.top < other.bottom
            && self.right > other.left
            && self.bottom > other.top
    }
}

/// `KeyTipPlacementMode.Auto`.
pub const AUTO: i64 = 0;
/// `KeyTipPlacementMode.Bottom`.
pub const BOTTOM: i64 = 1;
/// `KeyTipPlacementMode.Top`.
pub const TOP: i64 = 2;
/// `KeyTipPlacementMode.Left`.
pub const LEFT: i64 = 3;
/// `KeyTipPlacementMode.Right`.
pub const RIGHT: i64 = 4;
/// `KeyTipPlacementMode.Center`.
pub const CENTER: i64 = 5;
/// `KeyTipPlacementMode.Hidden`.
pub const HIDDEN: i64 = 6;

/// `c_maxClosenessDistance` (KeytipAutomaticPlacementAlgorithm.cpp:69).
const MAX_CLOSENESS_DISTANCE: f32 = 50.0;
/// `c_activeElementCost` (:70).
const ACTIVE_ELEMENT_COST: i32 = 10;
/// `c_focusableElementCost` (:71).
const FOCUSABLE_ELEMENT_COST: i32 = 1;
/// `c_parentOcclusionCost` (:72).
const PARENT_OCCLUSION_COST: i32 = 3;
/// `c_keytipOcclusionCost` (:73).
const KEYTIP_OCCLUSION_COST: i32 = 10000;
/// `c_numIterations` (:74).
const NUM_ITERATIONS: usize = 15;
/// `c_manualAlignmentBonus` (:75).
const MANUAL_ALIGNMENT_BONUS: i32 = 2;

/// The `KeyTip` fields the placement algorithm reads and writes (KeyTip.h:80-99).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeyTipPlacement {
    /// `KeyTip::ObjectBounds`: the owner's bounds in root coordinates.
    pub object_bounds: RectBounds,
    /// `KeyTip::KeytipBounds`: in as the KeyTip's size (at the origin), out the placed bounds.
    pub keytip_bounds: RectBounds,
    /// `KeyTip::PlacementMode`: in the requested mode, out the chosen mode (or `HIDDEN`).
    pub placement_mode: i64,
    /// `KeyTip::HorizontalOffset` (`UIElement.KeyTipHorizontalOffset`).
    pub horizontal_offset: f32,
    /// `KeyTip::VerticalOffset` (`UIElement.KeyTipVerticalOffset`).
    pub vertical_offset: f32,
    /// `KeyTip::IsRightToLeft` (`UIElement.IsRightToLeft`).
    pub is_right_to_left: bool,
    /// `KeyTip::ManuallyPositioned`: an explicitly placed (non-Auto) KeyTip.
    pub manually_positioned: bool,
    /// `KeyTip::AlignedWithManuallyPositioned`.
    pub aligned_with_manually_positioned: bool,
}

/// `ElementWithCost` (KeytipAutomaticPlacementAlgorithm.cpp:63-66).
#[derive(Clone, Copy, Debug, Default)]
struct ElementWithCost {
    element: RectBounds,
    cost: i32,
}

/// `GetKeyTipPosition` (KeytipAutomaticPlacementAlgorithm.cpp:176-249): the KeyTip rectangle for
/// one placement mode relative to `ak_enabled_element`, with offsets, right-to-left mirroring
/// and clamping to `screen_bounds`. Returns the empty rectangle when it does not fit.
pub fn get_key_tip_position(
    ak_enabled_element: RectBounds,
    key_tip: RectBounds,
    position: i64,
    horiz_offset: f32,
    vert_offset: f32,
    is_right_to_left: bool,
    screen_bounds: RectBounds,
) -> RectBounds {
    let keytip_width = key_tip.right - key_tip.left;
    let keytip_height = key_tip.bottom - key_tip.top;

    // Do not try and place a keytip with height or width 0.
    if keytip_width == 0.0 || keytip_height == 0.0 {
        return RectBounds::ZERO;
    }

    let mut final_position = RectBounds::ZERO;
    match position {
        LEFT => {
            final_position.left = if is_right_to_left {
                ak_enabled_element.right
            } else {
                ak_enabled_element.left - keytip_width
            };
            final_position.top =
                (ak_enabled_element.top + ak_enabled_element.bottom) / 2.0 - keytip_height / 2.0;
        }
        RIGHT => {
            final_position.left = if is_right_to_left {
                ak_enabled_element.left - keytip_width
            } else {
                ak_enabled_element.right
            };
            final_position.top =
                (ak_enabled_element.top + ak_enabled_element.bottom) / 2.0 - keytip_height / 2.0;
        }
        TOP => {
            final_position.left =
                (ak_enabled_element.left + ak_enabled_element.right) / 2.0 - keytip_width / 2.0;
            final_position.top = ak_enabled_element.top - keytip_height;
        }
        BOTTOM => {
            final_position.left =
                (ak_enabled_element.left + ak_enabled_element.right) / 2.0 - keytip_width / 2.0;
            final_position.top = ak_enabled_element.bottom;
        }
        CENTER => {
            final_position.left =
                (ak_enabled_element.left + ak_enabled_element.right) / 2.0 - keytip_width / 2.0;
            final_position.top =
                (ak_enabled_element.top + ak_enabled_element.bottom) / 2.0 - keytip_height / 2.0;
        }
        _ => return RectBounds::ZERO,
    }

    final_position.right = final_position.left + keytip_width;
    final_position.bottom = final_position.top + keytip_height;

    let horiz_offset = if is_right_to_left {
        -horiz_offset
    } else {
        horiz_offset
    };
    final_position.left += horiz_offset;
    final_position.right += horiz_offset;
    final_position.top += vert_offset;
    final_position.bottom += vert_offset;

    // If the keytip is off-screen to the left, adjust its position.
    if screen_bounds.left > final_position.left {
        final_position.left = screen_bounds.left;
        final_position.right = final_position.left + keytip_width;
    }
    // If the keytip is off-screen to the right, adjust its position.
    if screen_bounds.right < final_position.right {
        final_position.right = screen_bounds.right;
        final_position.left = final_position.right - keytip_width;
    }
    // If the keytip is off-screen to the top, adjust its position.
    if screen_bounds.top > final_position.top {
        final_position.top = screen_bounds.top;
        final_position.bottom = final_position.top + keytip_height;
    }
    // If the keytip is off-screen to the bottom, adjust its position.
    if screen_bounds.bottom < final_position.bottom {
        final_position.bottom = screen_bounds.bottom;
        final_position.top = final_position.bottom - keytip_height;
    }

    // If the keytip is still off-screen, set its width and height to 0 (do not display).
    if screen_bounds.left > final_position.left
        || screen_bounds.right < final_position.right
        || screen_bounds.top > final_position.top
        || screen_bounds.bottom < final_position.bottom
    {
        return RectBounds::ZERO;
    }

    final_position
}

/// `AreClose` (KeytipAutomaticPlacementAlgorithm.cpp:80-120): whether `r1` is within
/// `c_maxClosenessDistance` of `r2` along the horizontal (or, when not horizontal, vertical)
/// axis.
fn are_close(r1: &RectBounds, r2: &RectBounds, horizontal: bool) -> bool {
    if r1.intersects(r2) {
        return true;
    }
    if horizontal {
        let close_in_x = (0.0 <= (r2.left - r1.right)
            && (r2.left - r1.right) < MAX_CLOSENESS_DISTANCE)
            || (0.0 <= (r1.left - r2.right) && (r1.left - r2.right) < MAX_CLOSENESS_DISTANCE);
        let shifted = RectBounds {
            left: r2.left,
            right: r2.right,
            top: r1.top,
            bottom: r1.bottom,
        };
        close_in_x && shifted.intersects(r2)
    } else {
        let close_in_y = (0.0 <= (r2.top - r1.bottom)
            && (r2.top - r1.bottom) < MAX_CLOSENESS_DISTANCE)
            || (0.0 <= (r1.top - r2.bottom) && (r1.top - r2.bottom) < MAX_CLOSENESS_DISTANCE);
        let shifted = RectBounds {
            left: r1.left,
            right: r1.right,
            top: r2.top,
            bottom: r2.bottom,
        };
        close_in_y && shifted.intersects(r2)
    }
}

/// `ChoosePlacement` (KeytipAutomaticPlacementAlgorithm.cpp:251-322): breaks a tie between two
/// equally cheap placements by counting the modes of nearby placed KeyTips, with a bonus for
/// aligning with a manually positioned one.
fn choose_placement(
    current_index: usize,
    position_a: i64,
    position_b: i64,
    object_bounds: &mut [KeyTipPlacement],
    try_horizontal_and_vertical: bool,
) -> i64 {
    let mut position_a_freq = 0;
    let mut position_b_freq = 0;
    let mut num_nearby_elements = 0;
    let mut position_a_aligned_to_manual = false;
    let mut position_b_aligned_to_manual = false;

    let current_obj = object_bounds[current_index].object_bounds;
    for element in object_bounds.iter() {
        if element.placement_mode != AUTO
            && are_close(&current_obj, &element.object_bounds, try_horizontal_and_vertical)
        {
            num_nearby_elements += 1;
            if element.placement_mode == position_a {
                position_a_freq += 1;
                if element.aligned_with_manually_positioned {
                    position_a_freq += MANUAL_ALIGNMENT_BONUS;
                    position_a_aligned_to_manual = true;
                }
            } else if element.placement_mode == position_b {
                position_b_freq += 1;
                if element.aligned_with_manually_positioned {
                    position_b_freq += MANUAL_ALIGNMENT_BONUS;
                    position_b_aligned_to_manual = true;
                }
            }
        }
    }

    if position_b_freq == 0 && position_a_freq == 0 {
        if try_horizontal_and_vertical {
            return choose_placement(
                current_index,
                position_a,
                position_b,
                object_bounds,
                false,
            );
        }
        // If tryHorizontalAndVertical is false, we know we are looking at columns.
        // In this case, try and favor left and right over up and down.
        if num_nearby_elements > 0 {
            if position_a == LEFT || position_a == RIGHT {
                return position_a;
            } else if position_b == LEFT || position_b == RIGHT {
                return position_b;
            }
        }
        return AUTO;
    } else if position_b_freq > position_a_freq {
        if position_b_aligned_to_manual {
            object_bounds[current_index].aligned_with_manually_positioned = true;
        }
        return position_b;
    }

    if position_a_aligned_to_manual {
        object_bounds[current_index].aligned_with_manually_positioned = true;
    }
    position_a
}

/// `Cost` (KeytipAutomaticPlacementAlgorithm.cpp:347-389): the occlusion score of `position`.
fn cost(
    position: &RectBounds,
    elements_on_screen: &[ElementWithCost],
    key_tips_on_screen: &[ElementWithCost],
    autopositioned_keytip_number: usize,
) -> i32 {
    let mut score = 0;

    for (i, element) in elements_on_screen.iter().enumerate() {
        if position.intersects(&element.element) {
            // This comparison is dependent on elementsOnScreen corresponding with objectBounds.
            if i == autopositioned_keytip_number {
                score += PARENT_OCCLUSION_COST;
            } else {
                score += element.cost;
            }
        }
    }

    for (i, key_tip) in key_tips_on_screen.iter().enumerate() {
        if position.intersects(&key_tip.element) {
            // If this keytip overlaps with its previous placement, do not penalize it.
            if i != autopositioned_keytip_number {
                // Upstream scores a KeyTip overlap with `elementsOnScreen[i].cost`
                // (KeytipAutomaticPlacementAlgorithm.cpp:383) — the score of active/focusable
                // entry i, not the KeyTip's own 10000 cost. Ported as written.
                score += elements_on_screen
                    .get(i)
                    .map_or(key_tip.cost, |element| element.cost);
            }
        }
    }

    score
}

/// `PositionKeytipIteration` (KeytipAutomaticPlacementAlgorithm.cpp:391-471): one pass over
/// every automatic KeyTip trying Bottom, Top, Left, Right and Center in enum order.
fn position_keytip_iteration(
    object_bounds: &mut [KeyTipPlacement],
    elements_on_screen: &[ElementWithCost],
    key_tips_on_screen: &mut [ElementWithCost],
    screen_bounds: RectBounds,
) {
    for i in 0..object_bounds.len() {
        if !object_bounds[i].manually_positioned {
            let mut placement_cost = KEYTIP_OCCLUSION_COST;
            let mut final_pos = AUTO;
            let mut final_keytip_position = RectBounds::ZERO;
            object_bounds[i].placement_mode = AUTO;

            for position_to_try in BOTTOM..=CENTER {
                let keytip_position = get_key_tip_position(
                    object_bounds[i].object_bounds,
                    object_bounds[i].keytip_bounds,
                    position_to_try,
                    0.0,
                    0.0,
                    object_bounds[i].is_right_to_left,
                    screen_bounds,
                );

                let old_cost = placement_cost;
                placement_cost = cost(
                    &keytip_position,
                    elements_on_screen,
                    key_tips_on_screen,
                    i,
                );
                if placement_cost < old_cost {
                    final_keytip_position = keytip_position;
                    final_pos = position_to_try;
                }
                // If there are multiple equally expensive options, choose one to best align
                // with nearby placed keytips.
                else if placement_cost == old_cost && placement_cost < KEYTIP_OCCLUSION_COST {
                    let chosen_placement = choose_placement(
                        i,
                        final_pos,
                        position_to_try,
                        object_bounds,
                        true,
                    );
                    if chosen_placement == position_to_try {
                        final_keytip_position = keytip_position;
                        final_pos = position_to_try;
                    }
                } else {
                    placement_cost = old_cost;
                }
            }

            if final_keytip_position.is_uniform() || KEYTIP_OCCLUSION_COST <= placement_cost {
                final_pos = HIDDEN;
            }

            object_bounds[i].keytip_bounds = final_keytip_position;
            object_bounds[i].placement_mode = final_pos;
            key_tips_on_screen[i] = ElementWithCost {
                element: final_keytip_position,
                cost: KEYTIP_OCCLUSION_COST,
            };
        } else {
            key_tips_on_screen[i] = ElementWithCost {
                element: object_bounds[i].keytip_bounds,
                cost: 0,
            };
        }
    }
}

/// `KeytipAutomaticPlacementAlgorithm::PositionKeyTips` (:478-543): places every KeyTip in
/// `key_tips` inside `screen_bounds`, avoiding the focusable element bounds.
pub fn position_key_tips(
    key_tips: &mut [KeyTipPlacement],
    screen_bounds: RectBounds,
    focusable_element_bounds: &[RectBounds],
) {
    let mut fixed_elements_on_screen_with_scores: Vec<ElementWithCost> =
        Vec::with_capacity(key_tips.len() + focusable_element_bounds.len());
    for key_tip in key_tips.iter() {
        fixed_elements_on_screen_with_scores.push(ElementWithCost {
            element: key_tip.object_bounds,
            cost: ACTIVE_ELEMENT_COST,
        });
    }
    for focusable in focusable_element_bounds {
        fixed_elements_on_screen_with_scores.push(ElementWithCost {
            element: *focusable,
            cost: FOCUSABLE_ELEMENT_COST,
        });
    }
    let mut movable_key_tips_on_screen_with_scores: Vec<ElementWithCost> =
        vec![ElementWithCost::default(); key_tips.len()];

    // Place all explicitly positioned keytips.
    for object in key_tips.iter_mut() {
        if object.placement_mode != AUTO {
            let keytip_position = get_key_tip_position(
                object.object_bounds,
                object.keytip_bounds,
                object.placement_mode,
                object.horizontal_offset,
                object.vertical_offset,
                object.is_right_to_left,
                screen_bounds,
            );
            object.keytip_bounds = keytip_position;
            fixed_elements_on_screen_with_scores.push(ElementWithCost {
                element: keytip_position,
                cost: KEYTIP_OCCLUSION_COST,
            });
            object.manually_positioned = true;
            // Any keytip that is manually positioned is trivially aligned with a manually
            // positioned keytip.
            object.aligned_with_manually_positioned = true;
        } else {
            object.manually_positioned = false;
            object.aligned_with_manually_positioned = false;
        }
    }

    // For elements to be autoplaced, iteratively look for 'good' positions.
    for _ in 0..NUM_ITERATIONS {
        position_keytip_iteration(
            key_tips,
            &fixed_elements_on_screen_with_scores,
            &mut movable_key_tips_on_screen_with_scores,
            screen_bounds,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> RectBounds {
        RectBounds {
            left,
            top,
            right,
            bottom,
        }
    }

    fn key_tip(size_width: f32, size_height: f32, mode: i64) -> KeyTipPlacement {
        KeyTipPlacement {
            keytip_bounds: rect(0.0, 0.0, size_width, size_height),
            placement_mode: mode,
            ..KeyTipPlacement::default()
        }
    }

    const SCREEN: RectBounds = RectBounds {
        left: 0.0,
        top: 0.0,
        right: 400.0,
        bottom: 300.0,
    };

    #[test]
    fn explicit_modes_place_keytip_around_owner() {
        let owner = rect(100.0, 100.0, 180.0, 140.0);
        let keytip = rect(0.0, 0.0, 20.0, 10.0);
        let place = |mode| get_key_tip_position(owner, keytip, mode, 0.0, 0.0, false, SCREEN);
        assert_eq!(place(BOTTOM), rect(130.0, 140.0, 150.0, 150.0));
        assert_eq!(place(TOP), rect(130.0, 90.0, 150.0, 100.0));
        assert_eq!(place(LEFT), rect(80.0, 115.0, 100.0, 125.0));
        assert_eq!(place(RIGHT), rect(180.0, 115.0, 200.0, 125.0));
        assert_eq!(place(CENTER), rect(130.0, 115.0, 150.0, 125.0));
    }

    #[test]
    fn offsets_shift_each_mode_and_right_to_left_mirrors_horizontal_offset() {
        let owner = rect(100.0, 100.0, 180.0, 140.0);
        let keytip = rect(0.0, 0.0, 20.0, 10.0);
        // Bottom with horizontal +5 and vertical -2.
        assert_eq!(
            get_key_tip_position(owner, keytip, BOTTOM, 5.0, -2.0, false, SCREEN),
            rect(135.0, 138.0, 155.0, 148.0)
        );
        // Left in right-to-left mirrors the horizontal offset (and the side swap).
        assert_eq!(
            get_key_tip_position(owner, keytip, LEFT, 5.0, 0.0, true, SCREEN),
            rect(175.0, 115.0, 195.0, 125.0)
        );
        // Right in right-to-left places the KeyTip on the logical right (visual left) and
        // negates the horizontal offset.
        assert_eq!(
            get_key_tip_position(owner, keytip, RIGHT, 5.0, 0.0, true, SCREEN),
            rect(75.0, 115.0, 95.0, 125.0)
        );
    }

    #[test]
    fn clamping_keeps_keytip_inside_screen_bounds() {
        let keytip = rect(0.0, 0.0, 20.0, 10.0);
        // Right edge.
        let right = get_key_tip_position(rect(390.0, 100.0, 400.0, 140.0), keytip, BOTTOM, 0.0, 0.0, false, SCREEN);
        assert_eq!(right, rect(380.0, 140.0, 400.0, 150.0));
        // Left edge.
        let left = get_key_tip_position(rect(5.0, 100.0, 85.0, 140.0), keytip, LEFT, 0.0, 0.0, false, SCREEN);
        assert_eq!(left, rect(0.0, 115.0, 20.0, 125.0));
        // Top edge.
        let top = get_key_tip_position(rect(100.0, 0.0, 180.0, 10.0), keytip, TOP, 0.0, 0.0, false, SCREEN);
        assert_eq!(top, rect(130.0, 0.0, 150.0, 10.0));
        // Bottom edge.
        let bottom = get_key_tip_position(rect(100.0, 290.0, 180.0, 300.0), keytip, BOTTOM, 0.0, 0.0, false, SCREEN);
        assert_eq!(bottom, rect(130.0, 290.0, 150.0, 300.0));
    }

    #[test]
    fn zero_size_or_oversized_keytip_is_empty() {
        let owner = rect(100.0, 100.0, 180.0, 140.0);
        assert_eq!(
            get_key_tip_position(owner, rect(0.0, 0.0, 0.0, 10.0), BOTTOM, 0.0, 0.0, false, SCREEN),
            RectBounds::ZERO
        );
        // A KeyTip larger than the screen cannot fit in any clamped position.
        let tiny = rect(0.0, 0.0, 20.0, 10.0);
        assert_eq!(
            get_key_tip_position(rect(0.0, 0.0, 10.0, 10.0), rect(0.0, 0.0, 30.0, 20.0), BOTTOM, 0.0, 0.0, false, tiny),
            RectBounds::ZERO
        );
    }

    #[test]
    fn automatic_placement_chooses_a_non_occluding_side() {
        let owner = rect(100.0, 100.0, 180.0, 140.0);
        let focusable_below = rect(100.0, 140.0, 180.0, 180.0);
        let mut key_tips = [KeyTipPlacement {
            object_bounds: owner,
            ..key_tip(20.0, 10.0, AUTO)
        }];
        position_key_tips(&mut key_tips, SCREEN, &[focusable_below]);
        let placed = key_tips[0];
        assert_eq!(placed.placement_mode, TOP, "Bottom is occupied by the focusable element");
        assert!(!placed.keytip_bounds.intersects(&focusable_below));
        assert!(!placed.keytip_bounds.intersects(&owner));
        assert!(placed.keytip_bounds.left >= 0.0 && placed.keytip_bounds.right <= 400.0);
        assert!(placed.keytip_bounds.top >= 0.0 && placed.keytip_bounds.bottom <= 300.0);
    }

    #[test]
    fn automatic_placement_keeps_keytips_from_overlapping() {
        let owner_a = rect(100.0, 100.0, 180.0, 140.0);
        let owner_b = rect(100.0, 140.0, 180.0, 180.0);
        let mut key_tips = [
            KeyTipPlacement {
                object_bounds: owner_a,
                ..key_tip(20.0, 10.0, AUTO)
            },
            KeyTipPlacement {
                object_bounds: owner_b,
                ..key_tip(20.0, 10.0, AUTO)
            },
        ];
        position_key_tips(&mut key_tips, SCREEN, &[]);
        for placed in &key_tips {
            assert_ne!(placed.placement_mode, HIDDEN);
            assert_ne!(placed.placement_mode, AUTO);
            assert!(!placed.keytip_bounds.intersects(&owner_a));
            assert!(!placed.keytip_bounds.intersects(&owner_b));
        }
        assert!(
            !key_tips[0].keytip_bounds.intersects(&key_tips[1].keytip_bounds),
            "the two KeyTips do not overlap"
        );
    }

    #[test]
    fn automatic_placement_hides_when_no_position_fits() {
        let owner = rect(10.0, 10.0, 50.0, 50.0);
        let mut key_tips = [KeyTipPlacement {
            object_bounds: owner,
            ..key_tip(100.0, 100.0, AUTO)
        }];
        let screen = rect(0.0, 0.0, 80.0, 80.0);
        position_key_tips(&mut key_tips, screen, &[]);
        assert_eq!(key_tips[0].placement_mode, HIDDEN);
    }

    #[test]
    fn manual_placement_breaks_ties_for_nearby_auto_keytips() {
        // A is explicitly placed Top; B is Auto and has both Top and Bottom free. The tie is
        // broken toward the nearby manually positioned KeyTip's mode (Top).
        let owner_a = rect(100.0, 100.0, 140.0, 140.0);
        let owner_b = rect(160.0, 100.0, 200.0, 140.0);
        let mut key_tips = [
            KeyTipPlacement {
                object_bounds: owner_a,
                ..key_tip(20.0, 10.0, TOP)
            },
            KeyTipPlacement {
                object_bounds: owner_b,
                ..key_tip(20.0, 10.0, AUTO)
            },
        ];
        position_key_tips(&mut key_tips, SCREEN, &[]);
        assert_eq!(key_tips[0].placement_mode, TOP);
        assert_eq!(key_tips[0].keytip_bounds, rect(110.0, 90.0, 130.0, 100.0));
        assert_eq!(
            key_tips[1].placement_mode, TOP,
            "B aligns with the nearby Top placement instead of its first-tried Bottom"
        );
        assert_eq!(key_tips[1].keytip_bounds, rect(170.0, 90.0, 190.0, 100.0));
    }
}
