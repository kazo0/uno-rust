//! The managed-scrolling half of `ScrollViewer`: `ChangeViewNative` into the managed presenter
//! and overscroll trimming (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.Managed.cs
//!
//! Uno-only (deviation `tracking/deviations/07-06-no-scroll-presenter.md`). The attached
//! properties `IsScrollInertiaEnabled`, `Is{Horizontal,Vertical}ScrollChainingEnabled` and
//! `Is{Horizontal,Vertical}RailEnabled` (`Managed.cs:22-142`, all defaulting to true) come from
//! the API model; the managed presenter reads them in its direct-manipulation handler.
//! `ScrollBarSize` (always empty for the managed presenter) is not ported.

use uno_props::DependencyObject;

use crate::scrolling::scroll_content_presenter_managed::{self, ScrollOptions};

/// `ChangeViewNative` (`Managed.cs:146-147`): the presenter's `Set`. The zoom factor is
/// stored by the ScrollViewer and applied by 07-19. True without a presenter.
pub(crate) fn change_view_native(
    presenter: Option<&DependencyObject>,
    horizontal: Option<f64>,
    vertical: Option<f64>,
    disable_animation: bool,
) -> bool {
    presenter.is_none_or(|presenter| {
        scroll_content_presenter_managed::set(
            presenter,
            horizontal,
            vertical,
            ScrollOptions { disable_animation, ..ScrollOptions::default() },
        )
    })
}

/// `TrimOverscroll` (`Managed.cs:156-175`): trims the excess scroll left when the extent or
/// the viewport shrank. Returns the offset to scroll to, if any (`ChangeViewForOrientation`
/// then applies it without animation). `offset` is `CurrentPresenter{Vertical,Horizontal}Offset`.
pub(crate) fn trim_overscroll(extent: f64, viewport: f64, offset: f64) -> Option<f64> {
    let viewport_end = offset + viewport;
    let overscroll = extent - viewport_end;
    (offset > 0.0 && overscroll < -0.5).then_some(offset + overscroll)
}

#[cfg(test)]
mod tests {
    use super::trim_overscroll;

    #[test]
    fn trims_only_past_half_a_pixel() {
        assert_eq!(trim_overscroll(1000.0, 300.0, 800.0), Some(700.0));
        assert_eq!(trim_overscroll(1000.0, 300.0, 700.4), None);
        assert_eq!(trim_overscroll(100.0, 300.0, 0.0), None);
    }
}
