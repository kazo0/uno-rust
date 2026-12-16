//! Ported Uno converter tests and OBJM-06 behaviour tests.

use uno_types::thickness_from_string;
use uno_types::Thickness;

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
