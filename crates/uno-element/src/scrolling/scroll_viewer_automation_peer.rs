//! `Microsoft.UI.Xaml.Automation.Peers.ScrollViewerAutomationPeer`: the peer `ScrollViewer.
//! OnCreateAutomationPeer` returns, with the Scroll pattern (A11Y-01, LAYT-05).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewerAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ScrollViewerAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ScrollViewerAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleScrollViewer.cs
//!
//! - `GetPatternCore` (:67-86): the peer itself for `PatternInterface.Scroll`, else the base.
//! - `GetClassNameCore` "ScrollViewer" (:88-96), `GetAutomationControlTypeCore` `Pane` (:98-103).
//! - `IScrollProvider` ([`ScrollProviderFns`], :109-417): `Scroll` maps the `ScrollAmount`
//!   values to WinUI's `Line*`/`Page*` (16 px / viewport, animated); `SetScrollPercent`
//!   validates `[0, 100]` or the `-1` NoScroll sentinel (T-07-24); the getters report
//!   scrollability, scroll percent and view size from the owner's extent, viewport and offset.
//!   A non-scrollable axis makes `Scroll`/`SetScrollPercent` fail with
//!   `AutomationError::InvalidOperation` (`UIA_E_INVALIDOPERATION`).
//! - `RaiseAutomationEvents` (:419-496): the owner calls it when its extent, viewport or offset
//!   changed, raising `PropertyChanged` for the Scroll properties that differ when a listener
//!   exists.
//!
//! `MinHorizontalOffset`/`MinVerticalOffset` are 0 (headers are not ported yet). The
//! `ChildIsAcceptable` override (:499-530) only rejects collapsed scroll bar parts, which the
//! element peer's own collapsed check already does.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_SCROLLVIEWER_EXTENTHEIGHT, PROP_SCROLLVIEWER_EXTENTWIDTH,
    PROP_SCROLLVIEWER_HORIZONTALOFFSET, PROP_SCROLLVIEWER_VERTICALOFFSET,
    PROP_SCROLLVIEWER_VIEWPORTHEIGHT, PROP_SCROLLVIEWER_VIEWPORTWIDTH,
    TYPE_SCROLLVIEWERAUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::automation_event_sink::{AutomationPropertyId, automation_property};
use crate::automation::uia_pattern_provider::{PATTERN_SCROLL, PatternProviders, ScrollProviderFns};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::scrolling::ScrollViewer;
use crate::ui_element::UIElement;

/// `AutomationControlType.Pane`.
const CONTROL_TYPE_PANE: i64 = 33;
/// `ScrollAmount` values (`Microsoft.UI.Xaml.Automation.ScrollAmount`).
const SCROLL_AMOUNT_LARGE_DECREMENT: i64 = 0;
const SCROLL_AMOUNT_SMALL_DECREMENT: i64 = 1;
const SCROLL_AMOUNT_NO_AMOUNT: i64 = 2;
const SCROLL_AMOUNT_LARGE_INCREMENT: i64 = 3;
const SCROLL_AMOUNT_SMALL_INCREMENT: i64 = 4;
/// `minimumPercent` / `maximumPercent` / `noScroll` (ScrollViewerAutomationPeer_Partial.cpp:14-16).
const MINIMUM_PERCENT: f64 = 0.0;
const MAXIMUM_PERCENT: f64 = 100.0;
const NO_SCROLL: f64 = -1.0;
/// `ScrollViewerLineDelta` (`ScrollViewer.focus.cs` / WinUI): one line is 16 px.
const LINE_DELTA: f64 = 16.0;

static SCROLL: ScrollProviderFns = ScrollProviderFns {
    horizontally_scrollable,
    horizontal_scroll_percent,
    horizontal_view_size,
    scroll,
    set_scroll_percent,
    vertically_scrollable,
    vertical_scroll_percent,
    vertical_view_size,
};

static PATTERNS: PatternProviders = PatternProviders {
    scroll: Some(&SCROLL),
    ..PatternProviders::NONE
};

static SCROLL_VIEWER_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static SCROLL_VIEWER_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SCROLLVIEWERAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&SCROLL_VIEWER_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// The owner's scroll geometry.
struct Geometry {
    extent_w: f64,
    extent_h: f64,
    viewport_w: f64,
    viewport_h: f64,
    offset_w: f64,
    offset_h: f64,
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn geometry(owner: &DependencyObject) -> Geometry {
    Geometry {
        extent_w: get_f64(owner, PROP_SCROLLVIEWER_EXTENTWIDTH),
        extent_h: get_f64(owner, PROP_SCROLLVIEWER_EXTENTHEIGHT),
        viewport_w: get_f64(owner, PROP_SCROLLVIEWER_VIEWPORTWIDTH),
        viewport_h: get_f64(owner, PROP_SCROLLVIEWER_VIEWPORTHEIGHT),
        offset_w: get_f64(owner, PROP_SCROLLVIEWER_HORIZONTALOFFSET),
        offset_h: get_f64(owner, PROP_SCROLLVIEWER_VERTICALOFFSET),
    }
}

/// `get_ScrollInfo`: the ScrollViewer has a template's ScrollContentPresenter.
fn has_scroll_info(owner: &DependencyObject) -> bool {
    ScrollViewer::presenter(owner).is_some()
}

/// `AutomationIsScrollable` (ScrollViewerAutomationPeer_Partial.cpp:498-502).
fn is_scrollable(extent: f64, viewport: f64, min_offset: f64) -> bool {
    extent > viewport + min_offset
}

/// `AutomationGetScrollPercent` (:504-523).
fn scroll_percent(extent: f64, viewport: f64, actual_offset: f64, min_offset: f64) -> f64 {
    if !is_scrollable(extent, viewport, min_offset) {
        return NO_SCROLL;
    }
    let actual_offset = (actual_offset - min_offset).max(0.0);
    actual_offset * 100.0 / (extent - viewport - min_offset)
}

/// `AutomationGetViewSize` (:525-534).
fn view_size(extent: f64, viewport: f64, min_offset: f64) -> f64 {
    let nett_extent = (extent - min_offset).max(0.0);
    if nett_extent == 0.0 {
        return 100.0;
    }
    (viewport * 100.0 / nett_extent).min(100.0)
}

fn owner(peer: &Strong<DependencyObject>) -> AutomationResult<Strong<DependencyObject>> {
    FrameworkElementAutomationPeer::owner(peer)
}

fn horizontally_scrollable_owner(owner: &DependencyObject) -> bool {
    let g = geometry(owner);
    has_scroll_info(owner) && is_scrollable(g.extent_w, g.viewport_w, 0.0)
}

fn vertically_scrollable_owner(owner: &DependencyObject) -> bool {
    let g = geometry(owner);
    has_scroll_info(owner) && is_scrollable(g.extent_h, g.viewport_h, 0.0)
}

/// `get_HorizontallyScrollableImpl` (:319-346).
fn horizontally_scrollable(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    let owner = owner(peer)?;
    Ok(horizontally_scrollable_owner(&owner))
}

/// `get_HorizontalScrollPercentImpl` (:348-382).
fn horizontal_scroll_percent(peer: &Strong<DependencyObject>) -> AutomationResult<f64> {
    let owner = owner(peer)?;
    if !has_scroll_info(&owner) {
        return Ok(NO_SCROLL);
    }
    let g = geometry(&owner);
    Ok(scroll_percent(g.extent_w, g.viewport_w, g.offset_w, 0.0))
}

/// `get_HorizontalViewSizeImpl` (:384-418).
fn horizontal_view_size(peer: &Strong<DependencyObject>) -> AutomationResult<f64> {
    let owner = owner(peer)?;
    if !has_scroll_info(&owner) {
        return Ok(100.0);
    }
    let g = geometry(&owner);
    Ok(view_size(g.extent_w, g.viewport_w, 0.0))
}

/// `get_VerticallyScrollableImpl` (:420-447).
fn vertically_scrollable(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    let owner = owner(peer)?;
    Ok(vertically_scrollable_owner(&owner))
}

/// `get_VerticalScrollPercentImpl` (:449-483).
fn vertical_scroll_percent(peer: &Strong<DependencyObject>) -> AutomationResult<f64> {
    let owner = owner(peer)?;
    if !has_scroll_info(&owner) {
        return Ok(NO_SCROLL);
    }
    let g = geometry(&owner);
    Ok(scroll_percent(g.extent_h, g.viewport_h, g.offset_h, 0.0))
}

/// `get_VerticalViewSizeImpl` (:485-519).
fn vertical_view_size(peer: &Strong<DependencyObject>) -> AutomationResult<f64> {
    let owner = owner(peer)?;
    if !has_scroll_info(&owner) {
        return Ok(100.0);
    }
    let g = geometry(&owner);
    Ok(view_size(g.extent_h, g.viewport_h, 0.0))
}

/// One page along `vertical` is the ScrollViewer's viewport size (`HandleVerticalScroll`/
/// `HandleHorizontalScroll`, Uno `ScrollViewer.cs:1148-1205`).
fn page_delta(owner: &DependencyObject, vertical: bool) -> f64 {
    let size = UIElement::render_size(owner);
    f64::from(if vertical { size.height } else { size.width })
}

/// Scrolls by `delta` along the axis, animated (`Line*`/`Page*`, Uno `ScrollViewer.cs:1397-1435`).
fn scroll_by(owner: &DependencyObject, vertical: bool, delta: f64) -> AutomationResult<()> {
    let current = if vertical {
        ScrollViewer::vertical_offset(owner)
    } else {
        ScrollViewer::horizontal_offset(owner)
    };
    let target = current + delta;
    if !target.is_finite() {
        return Ok(());
    }
    let result = if vertical {
        ScrollViewer::change_view(owner, None, Some(target), None)
    } else {
        ScrollViewer::change_view(owner, Some(target), None, None)
    };
    result.map(|_| ()).map_err(|_| AutomationError::InvalidArgument)
}

/// `ScrollImpl` (ScrollViewerAutomationPeer_Partial.cpp:109-190).
fn scroll(peer: &Strong<DependencyObject>, horizontal_amount: i64, vertical_amount: i64) -> AutomationResult<()> {
    let owner = owner(peer)?;
    let scroll_horizontally = horizontal_amount != SCROLL_AMOUNT_NO_AMOUNT;
    let scroll_vertically = vertical_amount != SCROLL_AMOUNT_NO_AMOUNT;
    if (scroll_horizontally && !horizontally_scrollable_owner(&owner))
        || (scroll_vertically && !vertically_scrollable_owner(&owner))
    {
        return Err(AutomationError::InvalidOperation);
    }
    match horizontal_amount {
        SCROLL_AMOUNT_LARGE_DECREMENT => scroll_by(&owner, false, -page_delta(&owner, false))?,
        SCROLL_AMOUNT_SMALL_DECREMENT => scroll_by(&owner, false, -LINE_DELTA)?,
        SCROLL_AMOUNT_SMALL_INCREMENT => scroll_by(&owner, false, LINE_DELTA)?,
        SCROLL_AMOUNT_LARGE_INCREMENT => scroll_by(&owner, false, page_delta(&owner, false))?,
        SCROLL_AMOUNT_NO_AMOUNT => {}
        _ => return Err(AutomationError::InvalidOperation),
    }
    match vertical_amount {
        SCROLL_AMOUNT_LARGE_DECREMENT => scroll_by(&owner, true, -page_delta(&owner, true))?,
        SCROLL_AMOUNT_SMALL_DECREMENT => scroll_by(&owner, true, -LINE_DELTA)?,
        SCROLL_AMOUNT_SMALL_INCREMENT => scroll_by(&owner, true, LINE_DELTA)?,
        SCROLL_AMOUNT_LARGE_INCREMENT => scroll_by(&owner, true, page_delta(&owner, true))?,
        SCROLL_AMOUNT_NO_AMOUNT => {}
        _ => return Err(AutomationError::InvalidOperation),
    }
    Ok(())
}

/// `SetScrollPercentImpl` (ScrollViewerAutomationPeer_Partial.cpp:192-288).
fn set_scroll_percent(
    peer: &Strong<DependencyObject>,
    horizontal_percent: f64,
    vertical_percent: f64,
) -> AutomationResult<()> {
    let owner = owner(peer)?;
    let scroll_horizontally = horizontal_percent != NO_SCROLL;
    let scroll_vertically = vertical_percent != NO_SCROLL;
    if (scroll_horizontally && !horizontally_scrollable_owner(&owner))
        || (scroll_vertically && !vertically_scrollable_owner(&owner))
    {
        return Err(AutomationError::InvalidOperation);
    }
    // T-07-24: only [0, 100] or the NoScroll sentinel; anything else is E_INVALIDARG.
    if (scroll_horizontally && !(MINIMUM_PERCENT..=MAXIMUM_PERCENT).contains(&horizontal_percent))
        || (scroll_vertically && !(MINIMUM_PERCENT..=MAXIMUM_PERCENT).contains(&vertical_percent))
    {
        return Err(AutomationError::InvalidArgument);
    }
    let g = geometry(&owner);
    if scroll_horizontally {
        let nett_available = (g.extent_w - g.viewport_w).max(0.0);
        let target = nett_available * (horizontal_percent * 0.01);
        ScrollViewer::scroll_to_horizontal_offset(&owner, target).map_err(|_| AutomationError::InvalidArgument)?;
    }
    if scroll_vertically {
        let nett_available = (g.extent_h - g.viewport_h).max(0.0);
        let target = nett_available * (vertical_percent * 0.01);
        ScrollViewer::scroll_to_vertical_offset(&owner, target).map_err(|_| AutomationError::InvalidArgument)?;
    }
    Ok(())
}

/// `GetPatternCore` (:67-86).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_SCROLL).then(|| peer.clone()))
}

/// `GetClassNameCore` (:88-96).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ScrollViewer".to_owned())
}

/// `GetAutomationControlTypeCore` (:98-103).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_PANE)
}

fn raise_f64(peer: &Strong<DependencyObject>, property: AutomationPropertyId, old: f64, new: f64) {
    if old != new {
        AutomationPeer::raise_property_changed_event(
            peer,
            property,
            &Value::F64(old),
            &Value::F64(new),
        );
    }
}

fn raise_bool(peer: &Strong<DependencyObject>, property: AutomationPropertyId, old: bool, new: bool) {
    if old != new {
        AutomationPeer::raise_property_changed_event(
            peer,
            property,
            &Value::Bool(old),
            &Value::Bool(new),
        );
    }
}

/// Entry points for `ScrollViewerAutomationPeer`.
pub struct ScrollViewerAutomationPeer;

impl ScrollViewerAutomationPeer {
    /// The class vtable, for `is_assignable_from` checks.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SCROLL_VIEWER_AUTOMATION_PEER_VTABLE
    }

    /// `RaiseAutomationEvents` (ScrollViewerAutomationPeer_Partial.cpp:419-496): compares the
    /// Scroll properties computed from the previous geometry with the owner's current values and
    /// raises `PropertyChanged` for each one that differs.
    #[allow(clippy::too_many_arguments)]
    pub fn raise_automation_events(
        peer: &Strong<DependencyObject>,
        extent_x: f64,
        extent_y: f64,
        viewport_x: f64,
        viewport_y: f64,
        min_offset_x: f64,
        min_offset_y: f64,
        offset_x: f64,
        offset_y: f64,
    ) {
        let Ok(owner) = owner(peer) else {
            return;
        };
        let g = geometry(&owner);
        let old_h_scrollable = is_scrollable(extent_x, viewport_x, min_offset_x);
        let new_h_scrollable = horizontally_scrollable_owner(&owner);
        raise_bool(peer, automation_property::HORIZONTALLY_SCROLLABLE, old_h_scrollable, new_h_scrollable);
        let old_v_scrollable = is_scrollable(extent_y, viewport_y, min_offset_y);
        let new_v_scrollable = vertically_scrollable_owner(&owner);
        raise_bool(peer, automation_property::VERTICALLY_SCROLLABLE, old_v_scrollable, new_v_scrollable);

        let old_h_view = view_size(extent_x, viewport_x, min_offset_x);
        let new_h_view = if has_scroll_info(&owner) { view_size(g.extent_w, g.viewport_w, 0.0) } else { 100.0 };
        raise_f64(peer, automation_property::HORIZONTAL_VIEW_SIZE, old_h_view, new_h_view);
        let old_v_view = view_size(extent_y, viewport_y, min_offset_y);
        let new_v_view = if has_scroll_info(&owner) { view_size(g.extent_h, g.viewport_h, 0.0) } else { 100.0 };
        raise_f64(peer, automation_property::VERTICAL_VIEW_SIZE, old_v_view, new_v_view);

        let old_h_percent = scroll_percent(extent_x, viewport_x, offset_x, min_offset_x);
        let new_h_percent = if has_scroll_info(&owner) {
            scroll_percent(g.extent_w, g.viewport_w, g.offset_w, 0.0)
        } else {
            NO_SCROLL
        };
        raise_f64(peer, automation_property::HORIZONTAL_SCROLL_PERCENT, old_h_percent, new_h_percent);
        let old_v_percent = scroll_percent(extent_y, viewport_y, offset_y, min_offset_y);
        let new_v_percent = if has_scroll_info(&owner) {
            scroll_percent(g.extent_h, g.viewport_h, g.offset_h, 0.0)
        } else {
            NO_SCROLL
        };
        raise_f64(peer, automation_property::VERTICAL_SCROLL_PERCENT, old_v_percent, new_v_percent);
    }
}

/// `ScrollViewer::OnCreateAutomationPeer` (ScrollViewer_Partial.cpp:1633-1700).
pub(super) fn on_create_automation_peer(
    scroll_viewer: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        scroll_viewer,
        &SCROLL_VIEWER_AUTOMATION_PEER_VTABLE,
    ))
}
