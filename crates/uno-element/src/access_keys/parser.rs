//! Access-key string validation and parsing (`AKParser`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/Parser/AccessKeysParser.cpp
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/AccessKeysParser.h
//!
//! An access-key string is valid when it is 1..=6 UTF-16 code units long (the `std::wstring`
//! length upstream checks) and contains none of the invalid characters or substrings: space,
//! tab, CR, LF, the zero-width space `U+200B`, and NUL. The parser runs when a scope is built
//! (`AKScopeBuilder::ConstructScope`, ScopeBuilder.h:46-57); an invalid key is skipped and the
//! element is not part of any scope, which is how WinUI "fails" a bad `AccessKey` value — the
//! property set itself accepts any string.

use super::access_key::{AccessKey, MAX_ACCESS_KEY_LENGTH};

/// Strings that make an access key invalid (`invalidStringList`, AccessKeysParser.cpp:11-19).
const INVALID_SUBSTRINGS: [&str; 5] = [" ", "\t", "\r", "\n", "\u{200b}"];

/// `AKParser::IsValidAccessKey`.
pub fn is_valid_access_key(access_string: &str) -> bool {
    let length = access_string.encode_utf16().count();
    if length == 0 || length > MAX_ACCESS_KEY_LENGTH {
        return false;
    }
    !contains_invalid_substring(access_string)
}

/// `AKParser::TryParseAccessKey`: on success stores the parsed (uppercased) key.
pub fn try_parse_access_key(access_string: &str, access_key: &mut AccessKey) -> bool {
    if !is_valid_access_key(access_string) {
        return false;
    }
    *access_key = AccessKey::from_string(access_string);
    true
}

/// `AKParser::ContainsInvalidSubstring`.
fn contains_invalid_substring(access_string: &str) -> bool {
    if INVALID_SUBSTRINGS
        .iter()
        .any(|invalid| access_string.contains(invalid))
    {
        return true;
    }
    // A NUL terminates the C++ wstring internally but is not counted by length(); upstream
    // checks for it explicitly.
    access_string.chars().any(|c| c == '\0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_one_to_six_characters() {
        assert!(is_valid_access_key("A"));
        assert!(is_valid_access_key("ABCDEF"));
        assert!(is_valid_access_key("ab12"));
        assert!(is_valid_access_key("\u{1F600}\u{1F600}\u{1F600}"), "three surrogate pairs");
    }

    #[test]
    fn rejects_empty_and_overlong_keys() {
        assert!(!is_valid_access_key(""));
        assert!(!is_valid_access_key("ABCDEFG"));
        assert!(!is_valid_access_key("\u{1F600}\u{1F600}\u{1F600}A"), "7 UTF-16 code units");
    }

    #[test]
    fn rejects_invalid_substrings_and_nul() {
        for invalid in [" ", "\t", "\r", "\n", "\u{200b}", "A B", "A\0B"] {
            assert!(!is_valid_access_key(invalid), "{invalid:?} is invalid");
        }
    }

    #[test]
    fn try_parse_uppercases_the_key_on_success_and_leaves_it_untouched_on_failure() {
        let mut key = AccessKey::default();
        assert!(try_parse_access_key("ab", &mut key));
        assert_eq!(key.as_string(), "AB");

        let mut untouched = AccessKey::from_string("X");
        assert!(!try_parse_access_key(" ", &mut untouched));
        assert_eq!(untouched.as_string(), "X");
    }
}
