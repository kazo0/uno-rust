//! Ported Uno converter tests and OBJM-06 behaviour tests.

use std::cmp::Ordering;

use uno_types::known_colors::KNOWN_COLORS;
use uno_types::{
    Color, CornerRadius, Duration, FontWeight, GridLength, GridUnitType, KeyTime, Matrix, Point,
    Rect, Size, Thickness, color_from_string, corner_radius_from_string, duration_from_string,
    font_weight_from_string, grid_length_from_string, key_time_from_string, matrix_from_string,
    point_from_string, rect_from_string, size_from_string, thickness_from_string,
};

// ---------------------------------------------------------------------------
// Thickness (tracer)
// ---------------------------------------------------------------------------

#[test]
fn thickness_one_two_maps_to_left_top_right_bottom() {
    assert_eq!(
        thickness_from_string("1,2"),
        Ok(Thickness {
            left: 1.0,
            top: 2.0,
            right: 1.0,
            bottom: 2.0,
        })
    );
}

#[test]
fn thickness_four_values_map_left_top_right_bottom() {
    assert_eq!(
        thickness_from_string("1 2 3 4"),
        Ok(Thickness {
            left: 1.0,
            top: 2.0,
            right: 3.0,
            bottom: 4.0,
        })
    );
}

#[test]
fn thickness_single_value_maps_all_sides() {
    assert_eq!(
        thickness_from_string("5"),
        Ok(Thickness {
            left: 5.0,
            top: 5.0,
            right: 5.0,
            bottom: 5.0,
        })
    );
}

#[test]
fn thickness_two_values_accept_comma_and_whitespace() {
    let expected = Thickness {
        left: 1.0,
        top: 2.0,
        right: 1.0,
        bottom: 2.0,
    };
    assert_eq!(thickness_from_string("1, 2"), Ok(expected));
    assert_eq!(thickness_from_string(" 1 , 2 "), Ok(expected));
    assert_eq!(thickness_from_string("1  2"), Ok(expected));
}

#[test]
fn thickness_four_values_accept_mixed_separators() {
    assert_eq!(
        thickness_from_string("1,2 3, 4"),
        Ok(Thickness {
            left: 1.0,
            top: 2.0,
            right: 3.0,
            bottom: 4.0,
        })
    );
}

#[test]
fn thickness_accepts_invariant_float_forms() {
    assert_eq!(
        thickness_from_string("1.5 -2.5e1 .5 +3"),
        Ok(Thickness {
            left: 1.5,
            top: -25.0,
            right: 0.5,
            bottom: 3.0,
        })
    );
}

#[test]
fn thickness_three_values_is_an_error() {
    assert!(thickness_from_string("1,2,3").is_err());
}

#[test]
fn thickness_empty_is_an_error() {
    assert!(thickness_from_string("").is_err());
    assert!(thickness_from_string("   ").is_err());
}

#[test]
fn thickness_adjacent_commas_is_an_error() {
    // WinUI ArrayFromString: a second comma leaves the next FloatFromString with
    // nothing to consume, so "1,,2" fails.
    assert!(thickness_from_string("1,,2").is_err());
}

#[test]
fn thickness_non_numeric_is_an_error() {
    assert!(thickness_from_string("abc").is_err());
    assert!(thickness_from_string("1,x").is_err());
}

#[test]
fn thickness_four_values_with_trailing_garbage_is_an_error() {
    assert!(thickness_from_string("1 2 3 4 5").is_err());
    assert!(thickness_from_string("1,2,3,4,").is_err());
}

// ---------------------------------------------------------------------------
// Given_GridLength (uno@2644c82a6f Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs)
// ---------------------------------------------------------------------------

#[test]
fn when_from_pixels_then_double_precision_is_kept() {
    const PIXELS: f64 = 0.1234567891234;
    let grid_length = GridLength::from_pixels(PIXELS).expect("valid pixel length");
    assert!(grid_length.is_absolute());
    assert_eq!(grid_length.value, PIXELS);
}

#[test]
fn when_from_value_and_type_then_double_precision_is_kept() {
    const VALUE: f64 = 0.1234567891234;
    for unit in [GridUnitType::Pixel, GridUnitType::Star] {
        let grid_length = GridLength::from_value_and_type(VALUE, unit).expect("valid grid length");
        assert_eq!(grid_length.unit, unit);
        assert_eq!(grid_length.value, VALUE);
    }
}

#[test]
fn when_string_matches_winui_grid_length_from_string() {
    // Uno's When_String DataRows, with WinUI's result where they disagree ("42,5").
    let ok = |s: &str| grid_length_from_string(s).expect(s);
    assert_eq!(
        ok("4"),
        GridLength {
            value: 4.0,
            unit: GridUnitType::Pixel
        }
    );
    assert_eq!(
        ok("42"),
        GridLength {
            value: 42.0,
            unit: GridUnitType::Pixel
        }
    );
    assert_eq!(
        ok("4*"),
        GridLength {
            value: 4.0,
            unit: GridUnitType::Star
        }
    );
    for s in ["*", " * "] {
        assert_eq!(
            ok(s),
            GridLength {
                value: 1.0,
                unit: GridUnitType::Star
            }
        );
    }
    for s in ["auto", " auto", " Auto", " Auto ", " auto "] {
        assert_eq!(
            ok(s),
            GridLength {
                value: 1.0,
                unit: GridUnitType::Auto
            }
        );
    }
    assert!(grid_length_from_string("*1").is_err());
    assert!(grid_length_from_string("Aauto").is_err());
    assert!(grid_length_from_string("abc").is_err());
    assert!(grid_length_from_string("").is_err());
    // WinUI: FloatFromString consumes "42" and GridLengthFromString ignores the suffix.
    assert_eq!(
        ok("42,5"),
        GridLength {
            value: 42.0,
            unit: GridUnitType::Pixel
        }
    );
    assert_eq!(
        ok("2.5*"),
        GridLength {
            value: 2.5,
            unit: GridUnitType::Star
        }
    );
    assert_eq!(
        ok("10"),
        GridLength {
            value: 10.0,
            unit: GridUnitType::Pixel
        }
    );
    // WinUI's GridLengthFromString accepts a negative; CGridLength::Validate rejects it.
    let negative = ok("-1");
    assert_eq_grid_length(negative, -1.0, GridUnitType::Pixel);
    assert!(!negative.is_valid());
}

fn assert_eq_grid_length(actual: GridLength, value: f64, unit: GridUnitType) {
    assert_eq!(actual.value, value);
    assert_eq!(actual.unit, unit);
}

// ---------------------------------------------------------------------------
// Given_Color (uno@2644c82a6f Windows_UI/Given_Color.cs)
// ---------------------------------------------------------------------------

#[test]
fn when_using_to_string() {
    let c = Color::from_argb(1, 2, 3, 4);
    assert_eq!(c.to_string(), "#01020304");
    let color = Color {
        a: 255,
        r: 0,
        g: 128,
        b: 255,
    };
    assert_eq!(color.to_string(), "#FF0080FF");
}

#[test]
fn when_parsing_well_known_colors() {
    for &(name, _) in KNOWN_COLORS {
        let color = color_from_string(name).expect(name);
        assert_eq!(
            color_from_string(&color.to_string()).expect(name),
            color,
            "{name}"
        );
        assert_eq!(
            color_from_string(&name.to_ascii_uppercase()).expect(name),
            color,
            "{name} is case-insensitive"
        );
    }
}

#[test]
fn when_using_to_string_on_well_known_colors() {
    for &(name, argb) in KNOWN_COLORS {
        let expected = format!("#{argb:08X}");
        assert_eq!(
            color_from_string(name).expect(name).to_string(),
            expected,
            "{name}"
        );
    }
    assert_eq!(
        color_from_string("Transparent").unwrap().to_string(),
        "#00FFFFFF"
    );
    assert_eq!(color_from_string("Red").unwrap().to_string(), "#FFFF0000");
}

#[test]
fn when_parsing_hex_colors() {
    let rows = [
        ("#F00", "#FFFF0000"),
        ("#FFF", "#FFFFFFFF"),
        ("#123", "#FF112233"),
        ("#ABC", "#FFAABBCC"),
        ("#8F00", "#88FF0000"),
        ("#0ABC", "#00AABBCC"),
        ("#1A69A6", "#FF1A69A6"),
        ("#801A69A6", "#801A69A6"),
    ];
    for (input, expected) in rows {
        assert_eq!(color_from_string(input).expect(input).to_string(), expected);
    }
    // WinUI's ColorFromString requires the '#'; Uno's Colors.FromARGB prepends it.
    assert!(color_from_string("ABC").is_err());
    assert!(color_from_string("#12").is_err());
    assert!(color_from_string("#12345").is_err());
    assert!(color_from_string("#GGGGGG").is_err());
    assert!(color_from_string("NotAColor").is_err());
    assert!(color_from_string("#FF0000xyz").is_err());
}

// ---------------------------------------------------------------------------
// Given_Duration (uno@2644c82a6f Animations/Given_Duration.cs)
// ---------------------------------------------------------------------------

const SECONDS: i64 = 10_000_000;

#[test]
fn when_duration_is_automatic() {
    let duration = Duration::Automatic;
    assert!(!duration.has_time_span());
    assert_eq!(duration, Duration::Automatic);
    assert_ne!(duration, Duration::Forever);
    assert_ne!(duration, Duration::TimeSpan(30 * SECONDS));
    assert_eq!(duration.to_string(), "Automatic");
    assert_eq!(duration.compare_to(&Duration::Automatic), Ordering::Equal);
    assert_eq!(duration.compare_to(&Duration::Forever), Ordering::Less);
    assert_eq!(
        duration.compare_to(&Duration::TimeSpan(24 * SECONDS)),
        Ordering::Less
    );
    assert_eq!(
        duration.add(&Duration::TimeSpan(24 * SECONDS)),
        Duration::Automatic
    );
    assert_eq!(
        duration.subtract(&Duration::TimeSpan(24 * SECONDS)),
        Duration::Automatic
    );
}

#[test]
fn when_duration_is_forever() {
    let duration = Duration::Forever;
    assert!(!duration.has_time_span());
    assert_eq!(duration, Duration::Forever);
    assert_ne!(duration, Duration::Automatic);
    assert_eq!(duration.to_string(), "Forever");
    assert_eq!(duration.compare_to(&Duration::Automatic), Ordering::Greater);
    assert_eq!(duration.compare_to(&Duration::Forever), Ordering::Equal);
    assert_eq!(
        duration.compare_to(&Duration::TimeSpan(24 * SECONDS)),
        Ordering::Greater
    );
    assert_eq!(
        duration.add(&Duration::TimeSpan(24 * SECONDS)),
        Duration::Forever
    );
    assert_eq!(
        duration.subtract(&Duration::TimeSpan(24 * SECONDS)),
        Duration::Forever
    );
}

#[test]
fn when_duration_is_time_span_matches_winui() {
    let duration = Duration::TimeSpan(24 * SECONDS);
    assert!(duration.has_time_span());
    assert_eq!(duration.compare_to(&Duration::Automatic), Ordering::Greater);
    assert_eq!(duration.compare_to(&Duration::Forever), Ordering::Less);
    assert_eq!(
        duration.add(&Duration::TimeSpan(24 * SECONDS)),
        Duration::TimeSpan(48 * SECONDS)
    );
    assert_eq!(
        duration.subtract(&Duration::TimeSpan(23 * SECONDS)),
        Duration::TimeSpan(SECONDS)
    );
    // WinUI DurationToString/TimeSpanToString; Uno's ToString is "00:00:24".
    assert_eq!(duration.to_string(), "0.00:00:24.0000000");
}

#[test]
fn when_adding_durations() {
    let duration = |s: &str| match s {
        "Automatic" => Duration::Automatic,
        "Forever" => Duration::Forever,
        other => duration_from_string(other).expect(other),
    };
    let rows = [
        ("00:00:05", "00:00:03", "00:00:08"),
        ("00:00:05", "Automatic", "Automatic"),
        ("00:00:05", "Forever", "Forever"),
        ("Automatic", "00:00:03", "Automatic"),
        ("Automatic", "Automatic", "Automatic"),
        ("Automatic", "Forever", "Automatic"),
        ("Forever", "00:00:03", "Forever"),
        ("Forever", "Automatic", "Automatic"),
        ("Forever", "Forever", "Forever"),
    ];
    for (d1, d2, expected) in rows {
        let a = duration(d1);
        let b = duration(d2);
        let expected = duration(expected);
        assert_eq!(a.add(&b), expected, "{d1} + {d2}");
        assert_eq!(b.add(&a), expected, "{d2} + {d1}");
    }
}

#[test]
fn when_subtracting_durations() {
    let duration = |s: &str| match s {
        "Automatic" => Duration::Automatic,
        "Forever" => Duration::Forever,
        other => duration_from_string(other).expect(other),
    };
    let rows = [
        ("00:00:05", "00:00:03", "00:00:02"),
        ("00:00:05", "Automatic", "Automatic"),
        ("00:00:05", "Forever", "Automatic"),
        ("Automatic", "00:00:03", "Automatic"),
        ("Automatic", "Automatic", "Automatic"),
        ("Automatic", "Forever", "Automatic"),
        ("Forever", "00:00:03", "Forever"),
        ("Forever", "Automatic", "Automatic"),
        ("Forever", "Forever", "Automatic"),
    ];
    for (d1, d2, expected) in rows {
        let expected = duration(expected);
        assert_eq!(
            duration(d1).subtract(&duration(d2)),
            expected,
            "{d1} - {d2}"
        );
    }
}

#[test]
fn when_comparing_durations() {
    let duration = |s: &str| match s {
        "Automatic" => Duration::Automatic,
        "Forever" => Duration::Forever,
        other => duration_from_string(other).expect(other),
    };
    let rows = [
        (
            "00:00:05",
            "00:00:03",
            Ordering::Greater,
            true,
            true,
            false,
            false,
        ),
        (
            "00:00:03",
            "00:00:05",
            Ordering::Less,
            false,
            false,
            true,
            true,
        ),
        (
            "00:00:03",
            "00:00:03",
            Ordering::Equal,
            false,
            true,
            false,
            true,
        ),
        (
            "00:00:05",
            "Automatic",
            Ordering::Greater,
            false,
            false,
            false,
            false,
        ),
        (
            "00:00:05",
            "Forever",
            Ordering::Less,
            false,
            false,
            true,
            true,
        ),
        (
            "Automatic",
            "00:00:03",
            Ordering::Less,
            false,
            false,
            false,
            false,
        ),
        (
            "Automatic",
            "Automatic",
            Ordering::Equal,
            false,
            true,
            false,
            true,
        ),
        (
            "Automatic",
            "Forever",
            Ordering::Less,
            false,
            false,
            false,
            false,
        ),
        (
            "Forever",
            "00:00:03",
            Ordering::Greater,
            true,
            true,
            false,
            false,
        ),
        (
            "Forever",
            "Automatic",
            Ordering::Greater,
            false,
            false,
            false,
            false,
        ),
        (
            "Forever",
            "Forever",
            Ordering::Equal,
            false,
            true,
            false,
            true,
        ),
    ];
    for (d1, d2, cmp, gt, ge, lt, le) in rows {
        let a = duration(d1);
        let b = duration(d2);
        assert_eq!(a.compare_to(&b), cmp, "{d1} vs {d2}");
        assert_eq!(a > b, gt, "{d1} > {d2}");
        assert_eq!(a >= b, ge, "{d1} >= {d2}");
        assert_eq!(a < b, lt, "{d1} < {d2}");
        assert_eq!(a <= b, le, "{d1} <= {d2}");
    }
}

#[test]
fn duration_from_string_maps_variants() {
    assert_eq!(duration_from_string("Automatic"), Ok(Duration::Automatic));
    assert_eq!(duration_from_string(" automatic "), Ok(Duration::Automatic));
    assert_eq!(duration_from_string("Forever"), Ok(Duration::Forever));
    assert_eq!(duration_from_string("FOREVER"), Ok(Duration::Forever));
    assert_eq!(
        duration_from_string("0:0:1.5"),
        Ok(Duration::TimeSpan(15_000_000))
    );
    assert_eq!(
        duration_from_string("00:00:24"),
        Ok(Duration::TimeSpan(240_000_000))
    );
    assert_eq!(
        duration_from_string("1.02:03:04"),
        Ok(Duration::TimeSpan(
            (86400 + 2 * 3600 + 3 * 60 + 4) * SECONDS
        ))
    );
    assert_eq!(
        duration_from_string("-00:00:01.5"),
        Ok(Duration::TimeSpan(-15_000_000))
    );
    assert!(duration_from_string("").is_err());
    assert!(duration_from_string("24:00:00").is_err());
    assert!(duration_from_string("00:60:00").is_err());
    assert!(duration_from_string("00:00:60").is_err());
    // Invariant decimal point only: a comma decimal separator is rejected.
    assert!(duration_from_string("0:0:1,5").is_err());
}

#[test]
fn key_time_from_string_parses_time_spans() {
    assert_eq!(
        key_time_from_string("0:0:2"),
        Ok(KeyTime {
            time_span_ticks: 20_000_000
        })
    );
    assert_eq!(
        key_time_from_string(" 00:00:01.5 "),
        Ok(KeyTime {
            time_span_ticks: 15_000_000
        })
    );
    assert_eq!(
        key_time_from_string("0:0:2").unwrap().to_string(),
        "0.00:00:02.0000000"
    );
    assert!(key_time_from_string("").is_err());
    assert!(key_time_from_string("Automatic").is_err());
    assert!(key_time_from_string("not a time").is_err());
}

// ---------------------------------------------------------------------------
// Given_Matrix (uno@2644c82a6f Windows_UI_Xaml_Media/Given_Matrix.cs)
// ---------------------------------------------------------------------------

#[test]
fn when_identity_to_string() {
    assert_eq!(Matrix::IDENTITY.to_string(), "Identity");
}

#[test]
fn when_to_string_invariant_culture() {
    let matrix = Matrix {
        m11: 1.5,
        m12: 0.0,
        m21: 0.0,
        m22: 2.0,
        offset_x: 3.0,
        offset_y: 4.0,
    };
    assert_eq!(matrix.to_string(), "1.5,0,0,2,3,4");
}

#[test]
fn matrix_from_string_parses_identity_and_six_numbers() {
    assert_eq!(matrix_from_string("Identity"), Ok(Matrix::IDENTITY));
    assert_eq!(matrix_from_string("  Identity"), Ok(Matrix::IDENTITY));
    let expected = Matrix {
        m11: 1.5,
        m12: 0.0,
        m21: 0.0,
        m22: 2.0,
        offset_x: 3.0,
        offset_y: 4.0,
    };
    assert_eq!(matrix_from_string("1.5,0,0,2,3,4"), Ok(expected));
    assert_eq!(matrix_from_string("1.5 0 0 2 3 4"), Ok(expected));
    assert_eq!(matrix_from_string(" 1.5 , 0, 0, 2, 3, 4 "), Ok(expected));
    assert!(matrix_from_string("1,2,3").is_err());
    assert!(matrix_from_string("abc").is_err());
    // WinUI requires the exact `Identity` token (no trailing whitespace).
    assert!(matrix_from_string("Identity ").is_err());
}

// ---------------------------------------------------------------------------
// CornerRadius, Point, Size, Rect, FontWeight
// ---------------------------------------------------------------------------

#[test]
fn corner_radius_from_string_parses_one_and_four_values() {
    assert_eq!(
        corner_radius_from_string("5"),
        Ok(CornerRadius {
            top_left: 5.0,
            top_right: 5.0,
            bottom_right: 5.0,
            bottom_left: 5.0,
        })
    );
    assert_eq!(
        corner_radius_from_string("1,2,3,4"),
        Ok(CornerRadius {
            top_left: 1.0,
            top_right: 2.0,
            bottom_right: 3.0,
            bottom_left: 4.0,
        })
    );
    assert!(corner_radius_from_string("1,2").is_err());
    assert!(corner_radius_from_string("").is_err());
    let negative = corner_radius_from_string("-1").unwrap();
    assert!(!negative.is_valid());
}

#[test]
fn point_size_and_rect_from_string() {
    assert_eq!(point_from_string("1,2"), Ok(Point { x: 1.0, y: 2.0 }));
    assert_eq!(
        size_from_string("10 20"),
        Ok(Size {
            width: 10.0,
            height: 20.0
        })
    );
    assert_eq!(
        rect_from_string("1,2,3,4"),
        Ok(Rect {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0
        })
    );
    assert!(point_from_string("1").is_err());
    assert!(rect_from_string("1,2,3").is_err());
}

#[test]
fn font_weight_from_string_named_and_numeric() {
    assert_eq!(
        font_weight_from_string("Bold"),
        Ok(FontWeight { weight: 700 })
    );
    assert_eq!(
        font_weight_from_string(" thin "),
        Ok(FontWeight { weight: 100 })
    );
    assert_eq!(
        font_weight_from_string("ExtraBlack"),
        Ok(FontWeight { weight: 950 })
    );
    assert_eq!(
        font_weight_from_string("800"),
        Ok(FontWeight { weight: 800 })
    );
    assert!(font_weight_from_string("Heavy").is_err());
    assert!(font_weight_from_string("70000").is_err());
    assert!(font_weight_from_string("").is_err());
}
