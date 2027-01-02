//! WinUI's default KeyTip visuals for access keys (TREE-06): the per-root KeyTip manager.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/input/KeyTipManager.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/KeyTipManager.h
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/KeyTips/KeyTip.cpp
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/KeyTip.h
//!
//! `KeyTipManager` keeps one entry per shown access-key owner on a content root, builds a small
//! internal `Popup` (not hit-testable, never taking focus) holding a `Border` with a `TextBlock`
//! for the access key (`KeyTipManager::CreatePopup`, KeyTipManager.cpp:785-842), and places it
//! after layout (`KeyTipManager::Execute`, :458-568;
//! `KeytipAutomaticPlacementAlgorithm::PositionKeyTips`).
//!
//! **Theme values (D-11).** WinUI resolves the seven `KeyTip*` values through the theme
//! dictionaries at show time (`VisualProperties::EnsureInitialized`, KeyTipManager.cpp:943-975),
//! so app overrides and HighContrast are honoured. Phase 5 code does not consult theme
//! dictionaries (D-11), so the values `generic.xaml` resolves to in the Light and Default
//! dictionaries are held here as constants chosen by the owner's `ActualTheme`; HighContrast
//! values and app overrides of the `KeyTip*` keys are not honoured. The difference is recorded
//! in `tracking/deviations/05-23-key-tip-theme-values.md`; Phase 6's resource lookup replaces
//! the constants.
//!
//! **Port simplifications (no animations, D-11).** WinUI defers `Execute` behind a 1 ms timer
//! and a finite-animation wait state (`GoToState`, KeyTipManager.cpp:708-783). Phase 5 has no
//! KeyTip transitions or finite animations, so show/hide requests are recorded synchronously
//! and [`update_key_tips`] creates and places the popups in `composition_target::prepare_frame`
//! after layout.
//!
//! **Lifetime.** An entry holds only a weak reference to its owner and is removed (its popup
//! closed) when the owner leaves the tree, dies, or display mode ends; the popup itself is owned
//! by the root's popup list while open and by this manager otherwise, so a dropped content root
//! frees every KeyTip.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS,
    PROP_BORDER_PADDING, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_TEXTBLOCK_FONTFAMILY,
    PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND, PROP_UIELEMENT_ACCESSKEY,
    PROP_UIELEMENT_ISHITTESTVISIBLE, PROP_UIELEMENT_ISTABSTOP,
    PROP_UIELEMENT_KEYTIPHORIZONTALOFFSET, PROP_UIELEMENT_KEYTIPPLACEMENTMODE,
    PROP_UIELEMENT_KEYTIPTARGET, PROP_UIELEMENT_KEYTIPVERTICALOFFSET,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{SizeF, Thickness};

use crate::border::Border;
use crate::content_root::{ContentRoot, ContentRootState, root_state_for_element};
use crate::focus_properties;
use crate::font_family::FontFamily;
use crate::framework_element::FrameworkElement;
use crate::key_tip_automatic_placement_algorithm::{
    self as algorithm, AUTO, HIDDEN, KeyTipPlacement, RectBounds,
};
use crate::live_tree::children_of;
use crate::popup::{self, Popup};
use crate::text_block::TextBlock;
use crate::ui_element::{UIElement, is_ui_element};

/// The seven `KeyTip*` theme values resolved for one theme dictionary (D-11).
#[derive(Clone, Copy, Debug, PartialEq)]
struct KeyTipVisualProperties {
    background: u32,
    border_brush: u32,
    border_thickness: Thickness,
    padding: Thickness,
    foreground: u32,
    font_family: &'static str,
    font_size: f64,
}

/// The Light dictionary values (`ResourceDictionary x:Key="Light"`, generic.xaml:3932).
const LIGHT_VISUAL_PROPERTIES: KeyTipVisualProperties = KeyTipVisualProperties {
    // KeyTipBackground = SystemControlForegroundChromeGrayBrush (generic.xaml:4937) ->
    // SystemChromeGrayColor #FF767676 (generic.xaml:4200, :4149).
    background: 0xFF76_7676,
    // KeyTipBorderBrush = SystemControlForegroundTransparentBrush (generic.xaml:4938, :4203).
    border_brush: 0x0000_0000,
    // KeyTipBorderThemeThickness = 1 (generic.xaml:4107).
    border_thickness: Thickness {
        left: 1.0,
        top: 1.0,
        right: 1.0,
        bottom: 1.0,
    },
    // KeyTipThemePadding = 4 (generic.xaml:4108).
    padding: Thickness {
        left: 4.0,
        top: 4.0,
        right: 4.0,
        bottom: 4.0,
    },
    // KeyTipForeground = SystemControlBackgroundChromeWhiteBrush (generic.xaml:4936) ->
    // SystemChromeWhiteColor #FFFFFFFF (generic.xaml:4169, :4148).
    foreground: 0xFFFF_FFFF,
    // KeyTipFontFamily = XamlAutoFontFamily (generic.xaml:3946).
    font_family: "XamlAutoFontFamily",
    // KeyTipContentThemeFontSize = 12 (generic.xaml:4036).
    font_size: 12.0,
};

/// The Default (dark) dictionary values (`ResourceDictionary x:Key="Default"`,
/// generic.xaml:7).
const DEFAULT_VISUAL_PROPERTIES: KeyTipVisualProperties = KeyTipVisualProperties {
    // KeyTipBackground = SystemControlForegroundChromeGrayBrush (generic.xaml:1011) ->
    // SystemChromeGrayColor #FF767676 (generic.xaml:273, :224).
    background: 0xFF76_7676,
    // KeyTipBorderBrush = SystemControlForegroundTransparentBrush (generic.xaml:1012, :276).
    border_brush: 0x0000_0000,
    // KeyTipBorderThemeThickness = 1 (generic.xaml:182).
    border_thickness: Thickness {
        left: 1.0,
        top: 1.0,
        right: 1.0,
        bottom: 1.0,
    },
    // KeyTipThemePadding = 4 (generic.xaml:183).
    padding: Thickness {
        left: 4.0,
        top: 4.0,
        right: 4.0,
        bottom: 4.0,
    },
    // KeyTipForeground = SystemControlBackgroundChromeWhiteBrush (generic.xaml:1010) ->
    // SystemChromeWhiteColor #FFFFFFFF (generic.xaml:244, :223).
    foreground: 0xFFFF_FFFF,
    // KeyTipFontFamily = XamlAutoFontFamily (generic.xaml:21).
    font_family: "XamlAutoFontFamily",
    // KeyTipContentThemeFontSize = 12 (generic.xaml:111).
    font_size: 12.0,
};

/// Selects the constants for the owner's `ActualTheme` (`Light` = 1, else the Default
/// dictionary).
fn visual_properties_for(theme: i64) -> KeyTipVisualProperties {
    if theme == 1 {
        LIGHT_VISUAL_PROPERTIES
    } else {
        DEFAULT_VISUAL_PROPERTIES
    }
}

/// `KeyTip::State` (KeyTip.h:75-79).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum EntryState {
    #[default]
    Normal,
    NeedsPopup,
    NeedsHidePopup,
}

/// One shown KeyTip (`KeyTip`, KeyTip.h:22-99).
struct KeyTipEntry {
    /// `KeyTip::Object`, held weakly so the manager never keeps its owner alive.
    object: Option<Weak<DependencyObject>>,
    /// `KeyTip::Popup`: the internal popup showing the Border/TextBlock.
    popup: Option<Strong<DependencyObject>>,
    state: EntryState,
    object_bounds: RectBounds,
    keytip_bounds: RectBounds,
    placement_mode: i64,
    horizontal_offset: f32,
    vertical_offset: f32,
    is_right_to_left: bool,
    manually_positioned: bool,
    aligned_with_manually_positioned: bool,
    placement_mode_initialized: bool,
    /// Whether a popup was shown for this entry before it was hidden (the port's stand-in for
    /// upstream's `it.Popup != nullptr` when a filtering show inherits the placement mode).
    had_popup: bool,
}

impl Default for KeyTipEntry {
    fn default() -> Self {
        KeyTipEntry {
            object: None,
            popup: None,
            state: EntryState::Normal,
            object_bounds: RectBounds::ZERO,
            keytip_bounds: RectBounds::ZERO,
            placement_mode: AUTO,
            horizontal_offset: 0.0,
            vertical_offset: 0.0,
            is_right_to_left: false,
            manually_positioned: false,
            aligned_with_manually_positioned: false,
            placement_mode_initialized: false,
            had_popup: false,
        }
    }
}

impl KeyTipEntry {
    /// A fresh entry for `owner` (`KeyTip(obj, placementMode, placementModeInitialized)`).
    fn new(owner: &Strong<DependencyObject>, placement_mode: i64, initialized: bool) -> Self {
        KeyTipEntry {
            object: Some(owner.downgrade()),
            state: EntryState::NeedsPopup,
            placement_mode,
            placement_mode_initialized: initialized,
            ..KeyTipEntry::default()
        }
    }

    /// Whether this entry belongs to `element`.
    fn is_object(&self, element: &DependencyObject) -> bool {
        self.object
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|owner| std::ptr::eq(&*owner, element))
    }

    fn owner_alive(&self) -> bool {
        self.object.as_ref().and_then(Weak::upgrade).is_some()
    }
}

/// `KeyTipManager` (KeyTipManager.h:7-74), owned per content root.
#[derive(Default)]
pub(crate) struct KeyTipManager {
    key_tips: Vec<KeyTipEntry>,
    keys_pressed: u16,
}

impl KeyTipManager {
    /// Whether any entry is pending creation or placement.
    fn is_empty(&self) -> bool {
        self.key_tips.is_empty()
    }
}

/// `KeyTipManager::ShowAutoKeyTipForElement` (KeyTipManager.cpp:396-433): records a show for
/// `element`; any existing entry for the same owner is hidden first (multi-character access-key
/// narrowing) and its placement mode is inherited for consistent placement.
pub(crate) fn show_auto_key_tip_for_element(
    element: &Strong<DependencyObject>,
    pressed_keys: &str,
) {
    if !crate::access_key_manager::are_key_tips_enabled() {
        return;
    }
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    let mut old_placement_mode = AUTO;
    let mut placement_mode_from_filtering = false;
    let mut manager = root_state.key_tip_manager().borrow_mut();
    for entry in manager.key_tips.iter_mut() {
        if entry.is_object(element) {
            entry.state = EntryState::NeedsHidePopup;
            if entry.had_popup && !placement_mode_from_filtering {
                old_placement_mode = entry.placement_mode;
                placement_mode_from_filtering = true;
            }
        }
    }
    manager.key_tips.push(KeyTipEntry::new(
        element,
        old_placement_mode,
        placement_mode_from_filtering,
    ));
    manager.keys_pressed = pressed_keys.encode_utf16().count() as u16;
    drop(manager);
    // The popup is made in a frame ([`update_key_tips`]). After a key the host draws one anyway,
    // after a timer or posted work it does not.
    uno_props::visual_sync::request_frame();
}

/// `KeyTipManager::HideAutoKeyTipForElement` (KeyTipManager.cpp:615-651): hides `element`'s
/// KeyTip even when `AreKeyTipsEnabled` is false. A popup that is already open is closed at
/// once (no animations, D-11) while the entry is kept until the next update so a following show
/// for the same owner inherits its placement mode.
pub(crate) fn hide_auto_key_tip_for_element(element: &DependencyObject) {
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    let mut to_close = Vec::new();
    {
        let mut manager = root_state.key_tip_manager().borrow_mut();
        for entry in manager.key_tips.iter_mut() {
            if !entry.is_object(element) {
                continue;
            }
            if let Some(popup) = entry.popup.take() {
                entry.had_popup = true;
                entry.state = EntryState::NeedsHidePopup;
                to_close.push(popup);
            } else {
                // No popup yet: upstream resets the entry (`it.Reset()`).
                entry.state = EntryState::NeedsHidePopup;
                entry.object = None;
            }
        }
        manager.key_tips.retain(|entry| entry.object.is_some());
    }
    for popup in to_close {
        close_key_tip_popup(&popup);
    }
}

/// `KeyTipManager::AccessKeyModeChanged` (KeyTipManager.cpp:673-677): clear every KeyTip when a
/// root enters or leaves access-key display mode.
pub(crate) fn on_access_key_mode_changed(root_state: &Rc<ContentRootState>) {
    reset(root_state);
}

/// `KeyTipManager::SetAreKeyTipsEnabled(false)` (KeyTipManager.cpp:659-671): clear the KeyTips
/// on every live content root.
pub(crate) fn reset_all_live_roots() {
    for root_state in crate::content_root::live_root_states() {
        reset(&root_state);
    }
}

/// `KeyTipManager::Reset` (KeyTipManager.cpp:680-697): close every popup and forget the entries.
fn reset(root_state: &Rc<ContentRootState>) {
    let entries = {
        let mut manager = root_state.key_tip_manager().borrow_mut();
        manager.keys_pressed = 0;
        std::mem::take(&mut manager.key_tips)
    };
    for entry in entries {
        if let Some(popup) = entry.popup {
            close_key_tip_popup(&popup);
        }
    }
}

fn close_key_tip_popup(popup: &Strong<DependencyObject>) {
    if popup::is_open(popup) {
        let _ = Popup::set_is_open(popup, false);
    }
}

/// The result of trying to build a KeyTip popup for one owner (`CreatePopup`,
/// KeyTipManager.cpp:785-862).
enum CreatedKeyTip {
    /// `KeyTipPlacementMode.Hidden`: no popup is made.
    Hidden { placement_mode: i64 },
    /// The owner has empty bounds (clipped out): no popup is made this pass.
    NotShown { placement_mode: i64 },
    /// The popup is open with its Border/TextBlock and measured size.
    Shown {
        popup: Strong<DependencyObject>,
        placement_mode: i64,
        object_bounds: RectBounds,
        keytip_bounds: RectBounds,
        horizontal_offset: f32,
        vertical_offset: f32,
        is_right_to_left: bool,
    },
}

/// `KeyTipManager::CreatePopup` (KeyTipManager.cpp:785-862) with `SetupPopup`, `SetupBorder`,
/// `SetupTextBlock`, `SetText` and `SetPosition`.
fn create_key_tip(
    owner: &Strong<DependencyObject>,
    keys_pressed: u16,
    inherited_mode: i64,
    placement_mode_initialized: bool,
) -> CreatedKeyTip {
    let placement_mode = if placement_mode_initialized {
        inherited_mode
    } else {
        placement_mode_of(owner)
    };
    if placement_mode == HIDDEN {
        // Don't show a KeyTip, no need to make the popup.
        return CreatedKeyTip::Hidden { placement_mode };
    }

    let target = key_tip_target(owner);
    let object_bounds = element_root_bounds(&target);
    if object_bounds.right <= object_bounds.left || object_bounds.bottom <= object_bounds.top {
        // The element is clipped out, don't show a KeyTip.
        return CreatedKeyTip::NotShown { placement_mode };
    }

    let properties = visual_properties_for(FrameworkElement::actual_theme(owner));

    // SetupBorder (KeyTipManager.cpp:70-79).
    let border = Border::create();
    let _ = border.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid_color_brush(properties.background)),
    );
    let _ = border.set_value(
        PropertyIndex(PROP_BORDER_BORDERBRUSH),
        Value::Object(solid_color_brush(properties.border_brush)),
    );
    let _ = border.set_value(
        PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
        Value::Struct(StructValue::Thickness(properties.border_thickness)),
    );
    let _ = border.set_value(
        PropertyIndex(PROP_BORDER_PADDING),
        Value::Struct(StructValue::Thickness(properties.padding)),
    );

    // SetupTextBlock (KeyTipManager.cpp:81-89) and SetText (:91-138).
    let text_block = TextBlock::create();
    let _ = text_block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
        Value::Object(solid_color_brush(properties.foreground)),
    );
    let _ = text_block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY),
        Value::Object(FontFamily::create(properties.font_family)),
    );
    let _ = text_block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_FONTSIZE),
        Value::F64(properties.font_size),
    );
    let _ = TextBlock::set_text(
        &text_block,
        Value::Str(Rc::from(key_tip_text(owner, keys_pressed))),
    );

    let _ = Border::set_child(&border, Some(&text_block));

    // SetupPopup (KeyTipManager.cpp:41-54): an internal popup that is not hit-testable and
    // never takes focus. The child is set before opening so the popup registers its child on
    // open (`CPopup::Open`).
    let popup = Popup::create();
    let _ = popup.set_value(
        PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE),
        Value::Bool(false),
    );
    let _ = popup.set_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP), Value::Bool(false));
    let _ = Popup::set_child(&popup, Some(&border));
    let _ = Popup::set_is_open(&popup, true);

    // SetPosition (KeyTipManager.cpp:140-171): measure the border and take its size as the
    // initial KeyTip rectangle (positioned by the placement pass).
    UIElement::measure(
        &border,
        SizeF {
            width: f32::INFINITY,
            height: f32::INFINITY,
        },
    );
    let size = UIElement::desired_size(&border);
    let keytip_bounds = RectBounds {
        left: 0.0,
        top: 0.0,
        right: size.width,
        bottom: size.height,
    };

    CreatedKeyTip::Shown {
        popup,
        placement_mode,
        object_bounds,
        keytip_bounds,
        horizontal_offset: f64_property(owner, PROP_UIELEMENT_KEYTIPHORIZONTALOFFSET) as f32,
        vertical_offset: f64_property(owner, PROP_UIELEMENT_KEYTIPVERTICALOFFSET) as f32,
        is_right_to_left: is_right_to_left(owner),
    }
}

/// Reads an `f64` dependency property, defaulting to `0.0`.
fn f64_property(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

/// `CUIElement::IsRightToLeft`: the element's effective `FlowDirection` is RightToLeft.
fn is_right_to_left(element: &DependencyObject) -> bool {
    matches!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
        Value::Enum(1)
    )
}

/// `BoundsHelper::GetKeyTipTargetNoRef` (KeyTipManager.cpp:303-335): `KeyTipTarget` when set,
/// else the owner itself. (WinUI also checks `Control.TemplateKeyTipTarget`; Phase 5 has no
/// templates, D-11.)
fn key_tip_target(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    if let Value::Object(target) = owner.get_value(PropertyIndex(PROP_UIELEMENT_KEYTIPTARGET))
        && is_ui_element(&target)
    {
        return target;
    }
    owner.clone()
}

/// `UIElement.KeyTipPlacementMode` (default `Auto`).
fn placement_mode_of(owner: &DependencyObject) -> i64 {
    match owner.get_value(PropertyIndex(PROP_UIELEMENT_KEYTIPPLACEMENTMODE)) {
        Value::Enum(mode) => mode,
        _ => AUTO,
    }
}

/// `KeyTipHelper::SetText` (KeyTipManager.cpp:91-138): the access key with the already-pressed
/// prefix trimmed off (UTF-16 code units, as `wcslen` counts them).
fn key_tip_text(owner: &DependencyObject, keys_pressed: u16) -> String {
    let access_key = match owner.get_value(PropertyIndex(PROP_UIELEMENT_ACCESSKEY)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    };
    let skip = keys_pressed as usize;
    if skip == 0 {
        return access_key;
    }
    let units: Vec<u16> = access_key.encode_utf16().collect();
    if skip >= units.len() {
        return String::new();
    }
    String::from_utf16_lossy(&units[skip..])
}

fn solid_color_brush(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    let color = uno_types::Color {
        a: (argb >> 24) as u8,
        r: (argb >> 16) as u8,
        g: (argb >> 8) as u8,
        b: argb as u8,
    };
    let _ = brush.set_value(
        PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR),
        Value::Struct(StructValue::Color(color)),
    );
    brush
}

/// `BoundsHelper::GetGlobalBoundsForKeyTips` (KeyTipManager.cpp:340-388) for a UIElement:
/// the element's bounds in root coordinates (`GetGlobalBoundsLogical`).
fn element_root_bounds(element: &Strong<DependencyObject>) -> RectBounds {
    let size = UIElement::render_size(element);
    let matrix = UIElement::transform_to_visual(element, None);
    let mut bounds = RectBounds {
        left: f32::INFINITY,
        top: f32::INFINITY,
        right: f32::NEG_INFINITY,
        bottom: f32::NEG_INFINITY,
    };
    for (px, py) in [
        (0.0_f64, 0.0_f64),
        (f64::from(size.width), 0.0),
        (0.0, f64::from(size.height)),
        (f64::from(size.width), f64::from(size.height)),
    ] {
        let x = (matrix.m11 * px + matrix.m21 * py + matrix.offset_x) as f32;
        let y = (matrix.m12 * px + matrix.m22 * py + matrix.offset_y) as f32;
        bounds.left = bounds.left.min(x);
        bounds.right = bounds.right.max(x);
        bounds.top = bounds.top.min(y);
        bounds.bottom = bounds.bottom.max(y);
    }
    bounds
}

/// `BoundsHelper::GetFocusableElementBounds` (KeyTipManager.cpp:213-301): the root-space
/// bounds of every focusable element in the tree (the automatic placement algorithm avoids
/// occluding them). TextElement bounds are not collected: Phase 5 has no text-element owners.
fn focusable_element_bounds(root_visual: &Strong<DependencyObject>) -> Vec<RectBounds> {
    let mut bounds = Vec::new();
    let mut stack: Vec<Strong<DependencyObject>> = vec![root_visual.clone()];
    while let Some(element) = stack.pop() {
        let children = children_of(&element);
        for child in children.into_iter().rev() {
            let child_is_ui_element = is_ui_element(&child);
            if child_is_ui_element && focus_properties::is_focusable(&child) {
                bounds.push(element_root_bounds(&child));
            }
            if !child_is_ui_element || focus_properties::is_visible(&child) {
                stack.push(child);
            }
        }
    }
    bounds
}

/// Creates and places this root's KeyTips (`KeyTipManager::Execute`, KeyTipManager.cpp:458-568):
/// called from `composition_target::prepare_frame` after layout. Returns whether any popup was
/// opened, closed or moved so the frame pipeline can request another pass.
pub(crate) fn update_key_tips(root: &ContentRoot) -> bool {
    let root_state = root.state();
    let mut changed = false;

    // Hide/remove entries marked NeedsHidePopup and entries whose owner is gone
    // (`Execute` :458-487 + `RemoveNullKeyTips` :435-455).
    let to_close = {
        let mut manager = root_state.key_tip_manager().borrow_mut();
        let mut close = Vec::new();
        manager.key_tips.retain_mut(|entry| {
            let alive = entry.owner_alive();
            if !alive || entry.state == EntryState::NeedsHidePopup {
                if let Some(popup) = entry.popup.take() {
                    close.push(popup);
                }
                return false;
            }
            true
        });
        close
    };
    if !to_close.is_empty() {
        changed = true;
    }
    for popup in to_close {
        close_key_tip_popup(&popup);
    }

    if root_state.key_tip_manager().borrow().is_empty() {
        return changed;
    }

    // Create popups for entries that need one (KeyTipManager.cpp:498-506).
    let pending: Vec<(usize, Strong<DependencyObject>, i64, bool)> = {
        let manager = root_state.key_tip_manager().borrow();
        manager
            .key_tips
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.state == EntryState::NeedsPopup)
            .filter_map(|(index, entry)| {
                entry.object.as_ref().and_then(Weak::upgrade).map(|owner| {
                    (
                        index,
                        owner,
                        entry.placement_mode,
                        entry.placement_mode_initialized,
                    )
                })
            })
            .collect()
    };
    let keys_pressed = root_state.key_tip_manager().borrow().keys_pressed;
    for (index, owner, inherited_mode, initialized) in pending {
        let created = create_key_tip(&owner, keys_pressed, inherited_mode, initialized);
        let mut manager = root_state.key_tip_manager().borrow_mut();
        let matches_index = manager
            .key_tips
            .get(index)
            .is_some_and(|entry| entry.is_object(&owner));
        let position = if matches_index {
            Some(index)
        } else {
            manager
                .key_tips
                .iter()
                .position(|entry| entry.is_object(&owner))
        };
        let Some(position) = position else {
            if let CreatedKeyTip::Shown { popup, .. } = created {
                close_key_tip_popup(&popup);
            }
            continue;
        };
        let entry = &mut manager.key_tips[position];
        match created {
            CreatedKeyTip::Hidden { placement_mode }
            | CreatedKeyTip::NotShown { placement_mode } => {
                entry.placement_mode = placement_mode;
            }
            CreatedKeyTip::Shown {
                popup,
                placement_mode,
                object_bounds,
                keytip_bounds,
                horizontal_offset,
                vertical_offset,
                is_right_to_left,
            } => {
                entry.popup = Some(popup);
                entry.state = EntryState::Normal;
                entry.had_popup = true;
                entry.placement_mode = placement_mode;
                entry.object_bounds = object_bounds;
                entry.keytip_bounds = keytip_bounds;
                entry.horizontal_offset = horizontal_offset;
                entry.vertical_offset = vertical_offset;
                entry.is_right_to_left = is_right_to_left;
                changed = true;
            }
        }
    }

    // Refresh each shown KeyTip's owner bounds from the current layout (the KeyTip follows its
    // owner when layout moves it) and snapshot the placement inputs.
    let mut placements: Vec<KeyTipPlacement> = {
        let mut manager = root_state.key_tip_manager().borrow_mut();
        let mut placements = Vec::with_capacity(manager.key_tips.len());
        for entry in manager.key_tips.iter_mut() {
            if entry.popup.is_some()
                && let Some(owner) = entry.object.as_ref().and_then(Weak::upgrade)
            {
                let target = key_tip_target(&owner);
                let bounds = element_root_bounds(&target);
                if bounds.right > bounds.left && bounds.bottom > bounds.top {
                    entry.object_bounds = bounds;
                }
            }
            placements.push(KeyTipPlacement {
                object_bounds: entry.object_bounds,
                keytip_bounds: entry.keytip_bounds,
                placement_mode: entry.placement_mode,
                horizontal_offset: entry.horizontal_offset,
                vertical_offset: entry.vertical_offset,
                is_right_to_left: entry.is_right_to_left,
                manually_positioned: entry.manually_positioned,
                aligned_with_manually_positioned: entry.aligned_with_manually_positioned,
            });
        }
        placements
    };

    // Place each KeyTip (`KeytipAutomaticPlacementAlgorithm::PositionKeyTips`): the root's
    // visible bounds are the screen bounds (in-window popups, D-10) and the focusable elements
    // are avoided.
    let root_size = root_state.size();
    let screen_bounds = RectBounds {
        left: 0.0,
        top: 0.0,
        right: root_size.width,
        bottom: root_size.height,
    };
    let focusable_bounds = root_state
        .root_visual()
        .map(|root_visual| focusable_element_bounds(&root_visual))
        .unwrap_or_default();
    algorithm::position_key_tips(&mut placements, screen_bounds, &focusable_bounds);

    // Apply the resulting popup offsets (KeyTipManager.cpp:508-566).
    let mut closes = Vec::new();
    let mut offset_updates = Vec::new();
    {
        let mut manager = root_state.key_tip_manager().borrow_mut();
        for (entry, placement) in manager.key_tips.iter_mut().zip(placements.iter()) {
            if placement.placement_mode == HIDDEN {
                if let Some(popup) = entry.popup.take() {
                    closes.push(popup);
                }
                entry.object = None;
                changed = true;
                continue;
            }
            entry.keytip_bounds = placement.keytip_bounds;
            entry.placement_mode = placement.placement_mode;
            entry.manually_positioned = placement.manually_positioned;
            entry.aligned_with_manually_positioned = placement.aligned_with_manually_positioned;
            let Some(popup) = &entry.popup else {
                continue;
            };
            let x = f64::from(placement.keytip_bounds.left);
            let y = f64::from(placement.keytip_bounds.top);
            if Popup::horizontal_offset(popup) != x || Popup::vertical_offset(popup) != y {
                offset_updates.push((popup.clone(), x, y));
                changed = true;
            }
        }
        manager.key_tips.retain(|entry| entry.object.is_some());
    }
    for popup in closes {
        close_key_tip_popup(&popup);
    }
    for (popup, x, y) in offset_updates {
        let _ = Popup::set_horizontal_offset(&popup, x);
        let _ = Popup::set_vertical_offset(&popup, y);
    }

    changed
}
