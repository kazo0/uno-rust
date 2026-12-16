//! `Microsoft.UI.Xaml.Controls.WrapGrid` child alignment offsets, shared with
//! `VariableSizedWrapGrid` (LAYT-02, D-21).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/WrapGrid_Partial.cpp:1249-1305
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/WrapGrid/WrapGrid.partial.mux.cs
//!
//! This is a partial port of one upstream file: only `WrapGrid::ComputeAlignmentOffsets`, the
//! helper `VariableSizedWrapGrid` calls. The WinUI `WrapGrid` class itself is an
//! `OrientedVirtualizingPanel` items host and is deferred to Phase 7 (LAYT-03, D-21); no
//! `WrapGrid` object type or properties are defined here.
//!
//! `ComputeAlignmentOffsets` (`WrapGrid_Partial.cpp:1249`) turns a `HorizontalAlignment`/
//! `VerticalAlignment` value (the two enums share their integral values), the available size,
//! the required size and the line count into the initial starting offset and the per-line
//! justification offset.

/// `HorizontalAlignment`/`VerticalAlignment` values (`WrapGrid_Partial.cpp:1274-1277`).
pub const ALIGNMENT_LEFT_OR_TOP: i64 = 0;
pub const ALIGNMENT_CENTER: i64 = 1;
pub const ALIGNMENT_RIGHT_OR_BOTTOM: i64 = 2;
pub const ALIGNMENT_STRETCH: i64 = 3;

/// `WrapGrid::ComputeAlignmentOffsets` (`WrapGrid_Partial.cpp:1249-1305`, Uno
/// `WrapGrid.partial.mux.cs:8-57`): returns `(starting_offset, justification_offset)`.
///
/// Infinite available space (or an unspecified/Left/Top alignment) leaves both offsets at 0.
pub fn compute_alignment_offsets(
    alignment: i64,
    available_size: f64,
    required_size: f64,
    total_lines: u32,
) -> (f64, f64) {
    let mut starting_offset = 0.0_f64;
    let mut justification_offset = 0.0_f64;

    if available_size.is_infinite() {
        return (starting_offset, justification_offset);
    } else if alignment == ALIGNMENT_CENTER {
        starting_offset = ((available_size - required_size) / 2.0).max(0.0);
    } else if alignment == ALIGNMENT_RIGHT_OR_BOTTOM {
        starting_offset = (available_size - required_size).max(0.0);
    } else if alignment == ALIGNMENT_STRETCH {
        justification_offset =
            ((available_size - required_size) / f64::from(total_lines + 1)).max(0.0);
    }

    (starting_offset, justification_offset)
}
