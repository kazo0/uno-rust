//! Ported Uno converter tests and OBJM-06 behaviour tests.

use std::cmp::Ordering;

use uno_types::known_colors::KNOWN_COLORS;
use uno_types::{
    Color, CornerRadius, Duration, FillRule, FontWeight, GridLength, GridUnitType, KeyTime, Matrix,
    PathSegment, Point, Rect, Size, Thickness, Uri, color_from_string, corner_radius_from_string,
    doubles_from_string, duration_from_string, font_weight_from_string, grid_length_from_string, grid_lengths_from_string, key_time_from_string,
    matrix_from_string, parse_geometry, point_from_string, points_from_string, rect_from_string, size_from_string,
    thickness_from_string,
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

/// A length is a float in WinUI, so a number that is too large for one is infinity (D-03).
#[test]
fn grid_length_is_valid_as_a_float() {
    for (value, is_valid) in [
        (f64::NAN, false),
        (f64::INFINITY, false),
        (1e300, false),
        (-1.0, false),
        (-0.0, true),
        (f64::from(f32::MAX), true),
    ] {
        assert_eq!(GridLength { value, unit: GridUnitType::Star }.is_valid(), is_valid, "{value}");
    }
}

fn assert_eq_grid_length(actual: GridLength, value: f64, unit: GridUnitType) {
    assert_eq!(actual.value, value);
    assert_eq!(actual.unit, unit);
}

// ---------------------------------------------------------------------------
// Lists (winui@14364e6c src/dxaml/xcp/components/Collection/PointCollection.cpp:36,
// DoubleCollection.cpp:237)
// ---------------------------------------------------------------------------

#[test]
fn points_from_string_takes_pairs() {
    for (text, expected) in [
        ("0,0 10,10", &[(0.0, 0.0), (10.0, 10.0)][..]),
        ("0 0 10 10", &[(0.0, 0.0), (10.0, 10.0)]),
        (" 0 , 0\t10\n,10 ", &[(0.0, 0.0), (10.0, 10.0)]),
        ("1e1,-2.5,3,4,", &[(10.0, -2.5), (3.0, 4.0)]),
        ("", &[]),
    ] {
        let expected: Vec<Point> = expected.iter().map(|&(x, y)| Point { x, y }).collect();
        assert_eq!(points_from_string(text), Ok(expected), "{text:?}");
    }
    for text in ["1", "0,0 1", "1,2,3", "0,,0", "0,0,,1,1", "0,0 1,1,,", ",0,0", "0,0;1,1", "NaN,0", "Infinity,0", "1e999,0", " "] {
        assert!(points_from_string(text).is_err(), "{text:?}");
    }
    assert_eq!(points_from_string("0,0 1,x").unwrap_err().offset, 6);
}

#[test]
fn doubles_from_string_takes_a_list() {
    for (text, expected) in [
        ("2,1", &[2.0, 1.0][..]),
        ("2 1", &[2.0, 1.0]),
        (" 2 , 1e1 ,", &[2.0, 10.0]),
        ("5", &[5.0]),
        ("", &[]),
        ("  ", &[]),
    ] {
        assert_eq!(doubles_from_string(text), Ok(expected.to_vec()), "{text:?}");
    }
    for text in ["2;1", "2,,1", ",2", "2,1,,", "NaN", "Infinity", "1e999", "x"] {
        assert!(doubles_from_string(text).is_err(), "{text:?}");
    }
    assert_eq!(doubles_from_string("2, 1;3").unwrap_err().offset, 4);
}

/// StringConversions.cpp:1757 (`ParseGridDefinitionCollectionInitializationString`).
#[test]
fn grid_lengths_from_string_takes_a_list() {
    let star = |value| GridLength { value, unit: GridUnitType::Star };
    let pixel = |value| GridLength { value, unit: GridUnitType::Pixel };
    for (text, expected) in [
        ("*, 500px,Auto", vec![star(1.0), pixel(500.0), GridLength::AUTO]),
        (" 2 * , 1e2", vec![star(2.0), pixel(100.0)]),
        ("auto", vec![GridLength::AUTO]),
    ] {
        assert_eq!(grid_lengths_from_string(text), Ok(expected), "{text:?}");
    }
    for text in ["", " ", "*,", ",*", "*,,*", "Auto, ", "-1", "*,-2*", "NaN", "*,x", "*;*2"] {
        assert!(grid_lengths_from_string(text).is_err(), "{text:?}");
    }
    assert_eq!(grid_lengths_from_string("*, Auto, x").unwrap_err().offset, 9);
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

// ---------------------------------------------------------------------------
// Geometry path mini-language (WinUI CPathGeometry::ParseGeometry)
// ---------------------------------------------------------------------------

fn line(x: f64, y: f64) -> PathSegment {
    PathSegment::Line { to: Point { x, y } }
}

#[test]
fn geometry_move_line_close() {
    let path = parse_geometry("M 0,0 L 10,10 Z").expect("valid path");
    assert_eq!(path.fill_rule, FillRule::EvenOdd);
    assert_eq!(path.figures.len(), 1);
    let figure = &path.figures[0];
    assert_eq!(figure.start, Point { x: 0.0, y: 0.0 });
    assert_eq!(figure.segments, vec![line(10.0, 10.0)]);
    assert!(figure.is_closed);
    assert!(figure.is_filled);
}

#[test]
fn geometry_fill_rule_nonzero() {
    let path = parse_geometry("F1 M0 0 H10 V10 Z").expect("valid path");
    assert_eq!(path.fill_rule, FillRule::Nonzero);
    assert_eq!(path.figures.len(), 1);
    let figure = &path.figures[0];
    assert_eq!(figure.start, Point { x: 0.0, y: 0.0 });
    assert_eq!(figure.segments, vec![line(10.0, 0.0), line(10.0, 10.0)]);
    assert!(figure.is_closed);
}

#[test]
fn geometry_fill_rule_zero_is_even_odd() {
    let path = parse_geometry("F0 M0 0 L1 1").expect("valid path");
    assert_eq!(path.fill_rule, FillRule::EvenOdd);
    assert_eq!(path.figures[0].segments, vec![line(1.0, 1.0)]);
    assert!(!path.figures[0].is_closed);
}

#[test]
fn geometry_implicit_lineto_after_move() {
    let path = parse_geometry("M0 0 10 10").expect("valid path");
    assert_eq!(path.figures[0].start, Point { x: 0.0, y: 0.0 });
    assert_eq!(path.figures[0].segments, vec![line(10.0, 10.0)]);
}

#[test]
fn geometry_adjacent_commands_without_whitespace() {
    let spaced = parse_geometry("M 0,0 L 10,10 Z").expect("valid path");
    let compact = parse_geometry("M0 0L10 10Z").expect("valid path");
    assert_eq!(compact, spaced);
}

#[test]
fn geometry_relative_commands() {
    let path = parse_geometry("m10 10 l5 5 h5 v5 z").expect("valid path");
    let figure = &path.figures[0];
    assert_eq!(figure.start, Point { x: 10.0, y: 10.0 });
    assert_eq!(
        figure.segments,
        vec![line(15.0, 15.0), line(20.0, 15.0), line(20.0, 20.0)]
    );
    assert!(figure.is_closed);
}

#[test]
fn geometry_smooth_cubic_reflection() {
    let absolute = parse_geometry("M0 0 C1 2 3 4 5 6 S7 8 9 10").expect("valid path");
    let expected = PathSegment::Bezier {
        control1: Point { x: 7.0, y: 8.0 },
        control2: Point { x: 7.0, y: 8.0 },
        to: Point { x: 9.0, y: 10.0 },
    };
    assert_eq!(absolute.figures[0].segments[1], expected);

    let relative = parse_geometry("M0 0 C1 2 3 4 5 6 s2 2 4 4").expect("valid path");
    assert_eq!(relative.figures[0].segments[1], expected);

    // Mismatched previous segment: reflection falls back to the current point.
    let mismatched = parse_geometry("M0 0 S1 2 3 4").expect("valid path");
    assert_eq!(
        mismatched.figures[0].segments[0],
        PathSegment::Bezier {
            control1: Point { x: 0.0, y: 0.0 },
            control2: Point { x: 1.0, y: 2.0 },
            to: Point { x: 3.0, y: 4.0 },
        }
    );
}

#[test]
fn geometry_quadratic_and_smooth_quadratic() {
    let path = parse_geometry("M0 0 Q5 5 10 0 T20 0").expect("valid path");
    let segments = &path.figures[0].segments;
    assert_eq!(
        segments[0],
        PathSegment::QuadraticBezier {
            control1: Point { x: 5.0, y: 5.0 },
            to: Point { x: 10.0, y: 0.0 },
        }
    );
    assert_eq!(
        segments[1],
        PathSegment::QuadraticBezier {
            control1: Point { x: 15.0, y: -5.0 },
            to: Point { x: 20.0, y: 0.0 },
        }
    );
}

#[test]
fn geometry_arc_absolute_and_relative() {
    let path = parse_geometry("M0 0 A 5 5 0 0 1 10 10").expect("valid path");
    assert_eq!(
        path.figures[0].segments[0],
        PathSegment::Arc {
            to: Point { x: 10.0, y: 10.0 },
            size: Size {
                width: 5.0,
                height: 5.0
            },
            rotation_angle: 0.0,
            is_large_arc: false,
            sweep_clockwise: true,
        }
    );
    let relative = parse_geometry("m0 0 a 5 5 0 1 0 10 10").expect("valid path");
    assert_eq!(
        relative.figures[0].segments[0],
        PathSegment::Arc {
            to: Point { x: 10.0, y: 10.0 },
            size: Size {
                width: 5.0,
                height: 5.0
            },
            rotation_angle: 0.0,
            is_large_arc: true,
            sweep_clockwise: false,
        }
    );
    // Arc radii use NonSignedFromString: a sign is rejected.
    assert!(parse_geometry("M0 0 A -5 5 0 0 1 10 10").is_err());
    // Arc flags are booleans: only 0 or 1.
    assert!(parse_geometry("M0 0 A 5 5 0 2 1 10 10").is_err());
}

#[test]
fn geometry_malformed_missing_numbers() {
    let error = parse_geometry("M 0,0 L").unwrap_err();
    assert_eq!(error.offset, 7);
    let error = parse_geometry("M0 0 L 10").unwrap_err();
    assert_eq!(error.offset, 9);
}

#[test]
fn geometry_malformed_unknown_command() {
    let error = parse_geometry("X").unwrap_err();
    assert_eq!(error.offset, 0);
    let error = parse_geometry("M0 0 X").unwrap_err();
    assert_eq!(error.offset, 5);
}

#[test]
fn geometry_fill_command_only_first() {
    let error = parse_geometry("M0 0 L1 1 F1").unwrap_err();
    assert_eq!(error.offset, 10);
    assert!(parse_geometry("F").is_err());
    assert!(parse_geometry("F2 M0 0").is_err());
}

#[test]
fn geometry_empty_is_empty_path() {
    let path = parse_geometry("").expect("WinUI accepts an empty path");
    assert_eq!(path.fill_rule, FillRule::EvenOdd);
    assert!(path.figures.is_empty());
    assert_eq!(parse_geometry("   ").unwrap(), path);
}

#[test]
fn geometry_numeric_without_command_is_an_error() {
    let error = parse_geometry("1 2").unwrap_err();
    assert_eq!(error.offset, 0);
    assert!(parse_geometry("M0 0 Z 5 5").is_err());
}

// ---------------------------------------------------------------------------
// Uri (WinURI parse/combine)
// ---------------------------------------------------------------------------

#[test]
fn uri_parse_ms_appx_absolute() {
    let uri = Uri::parse("ms-appx:///Assets/a.png").expect("valid uri");
    assert_eq!(uri.scheme(), "ms-appx");
    assert_eq!(uri.host(), "");
    assert_eq!(uri.path(), "/Assets/a.png");
    assert_eq!(uri.query(), None);
    assert_eq!(uri.fragment(), None);
    assert_eq!(uri.to_string(), "ms-appx:///Assets/a.png");
}

#[test]
fn uri_parse_http_with_query_and_fragment() {
    let uri = Uri::parse("HTTPS://Example.COM/a/./b/../c?x=1&y=2#frag").expect("valid uri");
    assert_eq!(uri.scheme(), "https");
    assert_eq!(uri.host(), "example.com");
    assert_eq!(uri.path(), "/a/c");
    assert_eq!(uri.query(), Some("x=1&y=2"));
    assert_eq!(uri.fragment(), Some("frag"));
    assert_eq!(uri.to_string(), "https://example.com/a/c?x=1&y=2#frag");
}

#[test]
fn uri_parse_rejects_invalid_input() {
    assert!(Uri::parse("").is_err());
    assert!(Uri::parse("http://exa mple.com").is_err());
    assert!(Uri::parse("bad\u{0}uri").is_err());
}

#[test]
fn uri_combine_follows_rfc3986_resolution() {
    let base = Uri::parse("ms-appx:///Assets/").expect("valid base");
    assert_eq!(
        base.combine("a.png").unwrap().to_string(),
        "ms-appx:///Assets/a.png"
    );

    let base = Uri::parse("https://example.com/a/b/c?q=1").expect("valid base");
    assert_eq!(
        base.combine("../d?x=2#y").unwrap().to_string(),
        "https://example.com/a/d?x=2#y"
    );
    assert_eq!(
        base.combine("/root").unwrap().to_string(),
        "https://example.com/root"
    );
    assert_eq!(
        base.combine("?q2").unwrap().to_string(),
        "https://example.com/a/b/c?q2"
    );
    assert_eq!(
        base.combine("#f").unwrap().to_string(),
        "https://example.com/a/b/c?q=1#f"
    );
    assert_eq!(
        base.combine("").unwrap().to_string(),
        "https://example.com/a/b/c?q=1"
    );
    assert_eq!(
        base.combine("https://other.test/z").unwrap().to_string(),
        "https://other.test/z"
    );
    assert_eq!(
        base.combine("//cdn.test/lib.js").unwrap().to_string(),
        "https://cdn.test/lib.js"
    );

    let base = Uri::parse("ms-appx:///Assets/a.png").expect("valid base");
    assert_eq!(
        base.combine("b.png").unwrap().to_string(),
        "ms-appx:///Assets/b.png"
    );
}

// ---------------------------------------------------------------------------
// No-panic corpus (T-02-10)
// ---------------------------------------------------------------------------

#[test]
fn no_panic_corpus_over_all_converters() {
    let mut corpus: Vec<String> = [
        "",
        " ",
        "\t\n",
        ",",
        ",,",
        ", ,",
        "-",
        "+",
        ".",
        "..",
        "--",
        "+-",
        "e",
        "e5",
        "d5",
        "0x10",
        "NaN",
        "Infinity",
        "-Infinity",
        "nan",
        "inf",
        "1e",
        "1e+",
        "1e-",
        "1e999999",
        "1e-999999",
        "999999999999999999999999999999",
        "1,,2",
        "1 2 3",
        "1,2,3",
        "1,2,3,4,5",
        "#",
        "#1",
        "#12",
        "#1234",
        "#12345",
        "#1234567",
        "#123456789",
        "#GGG",
        "#-12",
        "Red ",
        "NotAColor",
        "sc#1,2,3",
        "ContextColor x",
        "Identity",
        "Identity ",
        "1,2,3,4,5,6,7",
        "M",
        "M 0",
        "M 0,0 L",
        "M 0,0 L 1",
        "X",
        "Z",
        "F",
        "F2",
        "F1 M",
        "M0 0 A",
        "M0 0 A 1 2 3 4 5 6",
        "M0 0 A 1 2 3 2 1 5 5",
        "M0 0 S 1 2 3",
        "M0 0 T 1",
        "M0 0 C 1 2 3 4",
        "M0 0 Q 1 2 3",
        "M0 0 Z 5 5",
        "M0 0 L 1 1 F1",
        "1 2",
        ":",
        "::",
        "-:",
        "00:00:60",
        "24:00:00",
        "0:0:0.123456789012345",
        "ms-appx:///a b",
        "http://[::1]:80/x",
        "://",
        "%zz",
        "😀",
        "bad\u{0}uri",
        "M0 0 L 1e999999 2",
        "M0 0 L 999999999999999999999 1",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    corpus.push("1".repeat(10_000));
    corpus.push("9".repeat(10_000));
    corpus.push(format!("M0 0 L {} 1", "1".repeat(10_000)));
    corpus.push(format!("0:0:{}", "9".repeat(10_000)));
    corpus.push(format!("#{}", "F".repeat(10_000)));
    corpus.push("M0 0 L ".to_string() + &"1,".repeat(5_000));
    assert!(corpus.len() >= 50);

    let base = Uri::parse("ms-appx:///Assets/").expect("valid base");
    for s in &corpus {
        let outcomes = [
            thickness_from_string(s).is_ok(),
            point_from_string(s).is_ok(),
            size_from_string(s).is_ok(),
            rect_from_string(s).is_ok(),
            grid_length_from_string(s).is_ok(),
            corner_radius_from_string(s).is_ok(),
            duration_from_string(s).is_ok(),
            key_time_from_string(s).is_ok(),
            color_from_string(s).is_ok(),
            matrix_from_string(s).is_ok(),
            font_weight_from_string(s).is_ok(),
            parse_geometry(s).is_ok(),
            Uri::parse(s).is_ok(),
            base.combine(s).is_ok(),
            points_from_string(s).is_ok(),
            doubles_from_string(s).is_ok(),
            grid_lengths_from_string(s).is_ok(),
        ];
        assert_eq!(outcomes.len(), 17);
    }
}
