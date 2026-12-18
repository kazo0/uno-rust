//! The access-key value and its comparison (`AKAccessKey`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/AccessKey/AccessKey.cpp
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/AccessKey.h
//!
//! Six UTF-16 code units at most (`maxAccessKeyLength`, raised from 3 so three surrogate pairs
//! fit). Every assignment uppercases the buffer (`MakeAccessKeyUppercase`, AccessKey.cpp:90-117)
//! so matching is case-insensitive; this port uses Rust's Unicode uppercase mapping in place of
//! `LCMapStringEx` with the thread UI language. `IsPartialMatch` treats a NUL in `self` as a
//! wildcard, so `"A"` partially matches `"AB"` while `"AB"` does not partially match `"A"`.

/// `AccessKeys::maxAccessKeyLength` (AccessKey.h:9): six UTF-16 code units, NUL-padded.
pub const MAX_ACCESS_KEY_LENGTH: usize = 6;

/// `AccessKeys::AKAccessKey`: a NUL-padded, uppercased sequence of at most six UTF-16 code
/// units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AccessKey {
    units: [u16; MAX_ACCESS_KEY_LENGTH],
}

impl Default for AccessKey {
    fn default() -> Self {
        AccessKey {
            units: [0; MAX_ACCESS_KEY_LENGTH],
        }
    }
}

impl AccessKey {
    /// `AKAccessKey(wchar_t)` / `AKAccessKey(std::wstring)`: copies the first
    /// [`MAX_ACCESS_KEY_LENGTH`] units and uppercases them.
    pub fn from_units(units: &[u16]) -> Self {
        let mut key = AccessKey::default();
        let text = String::from_utf16_lossy(&units[..units.len().min(MAX_ACCESS_KEY_LENGTH)]);
        let upper: String = text
            .chars()
            .flat_map(|c| c.to_uppercase())
            .collect();
        for (slot, unit) in key.units.iter_mut().zip(upper.encode_utf16()) {
            *slot = unit;
        }
        key
    }

    /// `AKAccessKey(const std::wstring&)` from a UTF-8 string (the property value).
    pub fn from_string(access_string: &str) -> Self {
        let units: Vec<u16> = access_string.encode_utf16().collect();
        AccessKey::from_units(&units)
    }

    /// `AKAccessKey(wchar_t)`: a single character code unit.
    pub fn from_char(character: u16) -> Self {
        AccessKey::from_units(&[character])
    }

    /// `GetAccessKeyString`: the uppercased text without the NUL padding.
    pub fn as_string(&self) -> String {
        let len = self
            .units
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(MAX_ACCESS_KEY_LENGTH);
        String::from_utf16_lossy(&self.units[..len])
    }

    /// `AKAccessKey::operator==`: all six units compare equal (NUL-padded).
    pub fn equals(&self, other: &AccessKey) -> bool {
        self.units == other.units
    }

    /// `AKAccessKey::IsPartialMatch` (AccessKey.cpp:105-117): true when the first non-NUL
    /// characters of `self` match the first characters of `other`. Two equal keys are partial
    /// matches of each other.
    pub fn is_partial_match(&self, other: &AccessKey) -> bool {
        for (mine, theirs) in self.units.iter().zip(other.units.iter()) {
            if *mine == 0 || mine == theirs {
                continue;
            }
            return false;
        }
        true
    }

    /// Whether the key is empty (all NULs).
    pub fn is_empty(&self) -> bool {
        self.units.iter().all(|&unit| unit == 0)
    }
}

/// `IS_HIGH_SURROGATE` for a UTF-16 code unit.
pub(crate) fn is_high_surrogate(unit: u16) -> bool {
    (0xD800..=0xDBFF).contains(&unit)
}

/// `IS_LOW_SURROGATE` for a UTF-16 code unit.
pub(crate) fn is_low_surrogate(unit: u16) -> bool {
    (0xDC00..=0xDFFF).contains(&unit)
}

/// `IS_SURROGATE_PAIR(first, second)`: a high surrogate followed by a low surrogate.
pub(crate) fn is_surrogate_pair(first: u16, second: u16) -> bool {
    is_high_surrogate(first) && is_low_surrogate(second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assignment_uppercases_and_truncates_to_six_units() {
        assert_eq!(AccessKey::from_string("ab").as_string(), "AB");
        assert_eq!(AccessKey::from_string("abcdefg").as_string(), "ABCDEF");
        assert!(AccessKey::from_string("").is_empty());
    }

    #[test]
    fn equality_is_nul_padded() {
        assert!(AccessKey::from_string("a").equals(&AccessKey::from_char(b'A' as u16)));
        assert!(!AccessKey::from_string("ab").equals(&AccessKey::from_string("a")));
    }

    #[test]
    fn partial_match_treats_nul_as_wildcard_only_on_the_left() {
        let a = AccessKey::from_string("a");
        let ab = AccessKey::from_string("ab");
        let ac = AccessKey::from_string("ac");
        assert!(a.is_partial_match(&ab), "A is a prefix of AB");
        assert!(a.is_partial_match(&ac));
        assert!(!ab.is_partial_match(&a), "AB is not a prefix of A");
        assert!(ab.is_partial_match(&ab), "equal keys partially match");
        assert!(ab.is_partial_match(&AccessKey::from_string("abx")));
    }

    #[test]
    fn surrogate_pair_is_two_units() {
        let key = AccessKey::from_string("\u{1F600}");
        assert_eq!(key.as_string(), "\u{1F600}");
        assert!(is_high_surrogate(0xD83D));
        assert!(is_low_surrogate(0xDE00));
        assert!(is_surrogate_pair(0xD83D, 0xDE00));
    }
}
