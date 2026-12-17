//! Ported Uno RepeatBehavior tests (ANIM-02 / F-5).
//!
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Animations/Given_RepeatBehavior.cs
//!
//! .NET's `IFormattable` / `CultureInfo` have no direct Rust equivalent; the ported tests call
//! `RepeatBehavior::format_with(format, decimal_separator)` where `decimal_separator` stands in
//! for the culture's number decimal separator.

use uno_types::{RepeatBehavior, repeat_behavior_from_string};

const SECOND: i64 = 10_000_000;

fn seconds(n: i64) -> i64 {
    n * SECOND
}

#[test]
fn when_repeat_behavior_is_forever() {
    let behavior = RepeatBehavior::Forever;

    assert!(!behavior.has_count());
    assert!(!behavior.has_duration());

    assert_eq!(behavior, RepeatBehavior::Forever);
    assert_ne!(behavior, RepeatBehavior::count(3.0).unwrap());
    assert_ne!(behavior, RepeatBehavior::duration(seconds(30)).unwrap());

    assert_eq!(behavior.to_string(), "Forever");
}

#[test]
fn when_repeat_behavior_is_count() {
    let behavior = RepeatBehavior::count(4.0).unwrap();

    assert!(behavior.has_count());
    assert!(!behavior.has_duration());

    assert_eq!(behavior, RepeatBehavior::count(4.0).unwrap());
    assert_ne!(behavior, RepeatBehavior::Forever);
    assert_ne!(behavior, RepeatBehavior::duration(seconds(30)).unwrap());
    assert_ne!(behavior, RepeatBehavior::count(8.0).unwrap());

    assert_eq!(behavior.to_string(), "4x");
}

#[test]
fn when_repeat_behavior_is_time_span() {
    let behavior = RepeatBehavior::duration(seconds(24)).unwrap();

    assert!(!behavior.has_count());
    assert!(behavior.has_duration());

    assert_eq!(behavior, RepeatBehavior::duration(seconds(24)).unwrap());
    assert_ne!(behavior, RepeatBehavior::Forever);
    assert_ne!(behavior, RepeatBehavior::duration(seconds(30)).unwrap());
    assert_ne!(behavior, RepeatBehavior::count(8.0).unwrap());

    assert_eq!(behavior.to_string(), "00:00:24");
}

#[test]
fn when_formatted_through_iformattable() {
    assert_eq!(
        RepeatBehavior::count(2.5).unwrap().format_with(Some("F2"), '.'),
        "2.50x"
    );
    // de-DE: number decimal separator is ','
    assert_eq!(
        RepeatBehavior::count(2.5).unwrap().format_with(None, ','),
        "2,5x"
    );
    assert_eq!(
        RepeatBehavior::duration(seconds(24))
            .unwrap()
            .format_with(Some("F2"), '.'),
        "00:00:24"
    );
    assert_eq!(
        RepeatBehavior::Forever.format_with(Some("F2"), '.'),
        "Forever"
    );
}

#[test]
fn when_to_string_matches_win_ui() {
    // Uno issue 25248: under de-DE the default ToString uses ',' and the duration keeps 7
    // fractional digits without a day part.
    assert_eq!(
        RepeatBehavior::count(2.5).unwrap().format_with(None, ','),
        "2,5x"
    );
    let one_and_a_half = RepeatBehavior::duration(seconds(1) + SECOND / 2).unwrap();
    assert_eq!(one_and_a_half.to_string(), "00:00:01.5000000");
    assert_eq!(one_and_a_half.format_with(None, '.'), "00:00:01.5000000");
}

#[test]
fn when_repeat_behavior_from_string() {
    let cases: &[(&str, RepeatBehavior)] = &[
        ("0x", RepeatBehavior::count(0.0).unwrap()),
        ("0.5x", RepeatBehavior::count(0.5).unwrap()),
        ("0:0:0.5", RepeatBehavior::duration(SECOND / 2).unwrap()),
        (
            "1:2:3",
            RepeatBehavior::duration(seconds(3600 + 2 * 60 + 3)).unwrap(),
        ),
        (
            "12:23:34",
            RepeatBehavior::duration(seconds(12 * 3600 + 23 * 60 + 34)).unwrap(),
        ),
        ("1", RepeatBehavior::duration(seconds(86_400)).unwrap()),
        (
            "1.23:32:1",
            RepeatBehavior::duration(seconds(86_400 + 23 * 3600 + 32 * 60 + 1)).unwrap(),
        ),
        (
            "1.2:3:4.5",
            RepeatBehavior::duration(seconds(86_400 + 2 * 3600 + 3 * 60 + 4) + SECOND / 2)
                .unwrap(),
        ),
        ("Forever", RepeatBehavior::Forever),
    ];
    for (raw, expected) in cases {
        assert_eq!(
            repeat_behavior_from_string(raw),
            Ok(*expected),
            "parsing {raw:?}"
        );
    }
}
