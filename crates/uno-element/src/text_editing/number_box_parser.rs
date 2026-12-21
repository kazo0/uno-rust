//! `NumberBoxParser`: the arithmetic-expression evaluator behind `NumberBox.AcceptsExpression`,
//! and the plain decimal parse/format pair that stands in for the default `DecimalFormatter`.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NumberBox/NumberBoxParser.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NumberBox/NumberBoxParser.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NumberBox/MathToken.cs
//!
//! [`compute`] tokenizes (`GetTokens`: a number may carry one leading `-`, operators are
//! `+-*/^`, parentheses do not change the expected token), converts infix to postfix
//! (`ConvertInfixToPostfix`: `^` binds tighter than `*`/`/`, which bind tighter than `+`/`-`, all
//! left-associative) and evaluates the postfix stack (`ComputePostfixExpression`). Any malformed
//! input (unknown characters, mismatched parentheses, a missing or doubled operator) is
//! [`NumberParseError::Unparseable`].
//!
//! **Hostile input (T-08-08).** Nothing here panics or recurses on user text: tokenizing is a
//! single pass and evaluation uses explicit stacks. Where WinUI returns `NaN` for a division by
//! zero, and where a result overflows to infinity, this port reports
//! [`NumberParseError::NonFinite`] so `NumberBox` rejects the input with a typed validation state
//! instead of storing a non-finite `Value`.
//!
//! [`parse_decimal`]/[`format_decimal`] model the default formatter (`DecimalFormatter` with
//! `IntegerDigits = 1`, `FractionDigits = 0`, NumberBox.cpp `GetRegionalSettingsAwareDecimalFormatter`)
//! for the invariant culture: an optional `-`, digits, and an optional `.` fraction. Grouping,
//! exponents, `NaN` and `Infinity` spellings are rejected. Culture-aware formatting is not ported.

/// Why a NumberBox text did not produce a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberParseError {
    /// The text is not a number (or, with `AcceptsExpression`, not a well-formed expression).
    Unparseable,
    /// The text parses but its value is NaN or infinite (overflow, division by zero).
    NonFinite,
}

/// `MathToken` (MathToken.cs).
#[derive(Clone, Copy, Debug, PartialEq)]
enum MathToken {
    Numeric(f64),
    Operator(char),
    Parenthesis(char),
}

const OPERATORS: &str = "+-*/^";

/// A NumberBox formatter: the Rust form of `INumberFormatter2` + `INumberParser` (function
/// pointers, no stored closures).
#[derive(Clone, Copy, Debug)]
pub struct NumberBoxFormatter {
    /// `FormatDouble`.
    pub format_double: fn(f64) -> String,
    /// `ParseDouble`: `None` when the text is not a number.
    pub parse_double: fn(&str) -> Option<f64>,
}

/// The default formatter ([`format_decimal`] / [`parse_decimal`]).
pub static DECIMAL_FORMATTER: NumberBoxFormatter = NumberBoxFormatter {
    format_double: format_decimal,
    parse_double: parse_decimal,
};

/// Parses an invariant decimal number: optional `-`, ASCII digits, optional `.` and digits.
/// Overflow is returned as an infinity for the caller's finite check.
pub fn parse_decimal(text: &str) -> Option<f64> {
    let body = text.strip_prefix('-').unwrap_or(text);
    let (int, frac) = match body.split_once('.') {
        Some((int, frac)) => (int, Some(frac)),
        None => (body, None),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(int) || !frac.is_none_or(digits) || (int.is_empty() && frac.is_none_or(str::is_empty)) {
        return None;
    }
    text.parse::<f64>().ok()
}

/// `SignificantDigitsNumberRounder.RoundDouble` with 10 significant digits (NumberBox.cpp
/// `m_displayRounder`), applied before formatting to hide floating-point noise.
pub fn round_for_display(value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    format!("{value:.9e}").parse().unwrap_or(value)
}

/// The shortest invariant decimal text (`FractionDigits = 0`, no grouping); empty for a
/// non-finite value.
pub fn format_decimal(value: f64) -> String {
    if !value.is_finite() {
        return String::new();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    format!("{value}")
}

/// `GetNextNumber`: the longest `-?[^-+/*()^\s]+` prefix, parsed with `parser`; returns the
/// value and the number of bytes consumed.
fn next_number(input: &str, parser: fn(&str) -> Option<f64>) -> Option<(f64, usize)> {
    let sign = usize::from(input.starts_with('-'));
    let body = input[sign..]
        .find(|c: char| OPERATORS.contains(c) || c == '(' || c == ')' || c.is_whitespace())
        .unwrap_or(input.len() - sign);
    if body == 0 {
        return None;
    }
    let len = sign + body;
    parser(&input[..len]).map(|value| (value, len))
}

/// `GetTokens`: `None` on any tokenizing error.
fn tokens(mut input: &str, parser: fn(&str) -> Option<f64>) -> Option<Vec<MathToken>> {
    let mut out = Vec::new();
    let mut expect_number = true;
    while let Some(next) = input.chars().next() {
        let mut advance = next.len_utf8();
        if next != ' ' {
            if expect_number {
                if next == '(' {
                    out.push(MathToken::Parenthesis(next));
                } else {
                    let (value, len) = next_number(input, parser)?;
                    out.push(MathToken::Numeric(value));
                    advance = len;
                    expect_number = false;
                }
            } else if OPERATORS.contains(next) {
                out.push(MathToken::Operator(next));
                expect_number = true;
            } else if next == ')' {
                out.push(MathToken::Parenthesis(next));
            } else {
                return None;
            }
        }
        input = &input[advance..];
    }
    // Reject a missing operand before evaluating any arithmetic.
    (!expect_number).then_some(out)
}

fn precedence(op: char) -> u8 {
    match op {
        '*' | '/' => 1,
        '^' => 2,
        _ => 0,
    }
}

/// `ConvertInfixToPostfix`: `None` on broken parentheses.
fn to_postfix(infix: &[MathToken]) -> Option<Vec<MathToken>> {
    let mut out = Vec::new();
    let mut stack: Vec<MathToken> = Vec::new();
    for &token in infix {
        match token {
            MathToken::Numeric(_) => out.push(token),
            MathToken::Operator(op) => {
                while let Some(&MathToken::Operator(top)) = stack.last() {
                    if precedence(top) < precedence(op) {
                        break;
                    }
                    out.push(MathToken::Operator(top));
                    stack.pop();
                }
                stack.push(token);
            }
            MathToken::Parenthesis('(') => stack.push(token),
            MathToken::Parenthesis(_) => loop {
                match stack.pop()? {
                    MathToken::Parenthesis(_) => break,
                    other => out.push(other),
                }
            },
        }
    }
    while let Some(token) = stack.pop() {
        if matches!(token, MathToken::Parenthesis(_)) {
            return None;
        }
        out.push(token);
    }
    Some(out)
}

fn finite(value: f64) -> Result<f64, NumberParseError> {
    if value.is_finite() { Ok(value) } else { Err(NumberParseError::NonFinite) }
}

/// `ComputePostfixExpression`: keep only finite operands on the stack. A later operation
/// could otherwise hide overflow, e.g. by dividing a finite number by infinity.
fn evaluate(postfix: &[MathToken]) -> Result<f64, NumberParseError> {
    let mut stack: Vec<f64> = Vec::new();
    for &token in postfix {
        let value = match token {
            MathToken::Numeric(value) => value,
            MathToken::Operator(op) => {
                let op1 = stack.pop().ok_or(NumberParseError::Unparseable)?;
                let op2 = stack.pop().ok_or(NumberParseError::Unparseable)?;
                match op {
                    '-' => op2 - op1,
                    '+' => op1 + op2,
                    '*' => op1 * op2,
                    '/' if op1 == 0.0 => return Err(NumberParseError::NonFinite),
                    '/' => op2 / op1,
                    '^' => op2.powf(op1),
                    _ => return Err(NumberParseError::Unparseable),
                }
            }
            MathToken::Parenthesis(_) => return Err(NumberParseError::Unparseable),
        };
        stack.push(finite(value)?);
    }
    match stack.as_slice() {
        [value] => Ok(*value),
        _ => Err(NumberParseError::Unparseable),
    }
}

/// `NumberBoxParser::Compute`, rejecting non-finite operands and intermediate results.
pub fn compute(expression: &str, parser: fn(&str) -> Option<f64>) -> Result<f64, NumberParseError> {
    let tokens = tokens(expression, parser).ok_or(NumberParseError::Unparseable)?;
    let postfix = to_postfix(&tokens).ok_or(NumberParseError::Unparseable)?;
    evaluate(&postfix)
}

/// A plain (non-expression) parse through `parser`, with a non-finite result reported as an error.
pub fn parse(text: &str, parser: fn(&str) -> Option<f64>) -> Result<f64, NumberParseError> {
    finite(parser(text).ok_or(NumberParseError::Unparseable)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_parse_rejects_non_numbers_and_overflows_to_infinity() {
        assert_eq!(parse_decimal("12.34"), Some(12.34));
        assert_eq!(parse_decimal("-358"), Some(-358.0));
        assert_eq!(parse_decimal(".5"), Some(0.5));
        for bad in ["", "-", ".", "+9", "1e5", "NaN", "inf", "Infinity", "1,000", "5x", "1.2.3"] {
            assert_eq!(parse_decimal(bad), None, "{bad}");
        }
        let huge = format!("1{}", "0".repeat(400));
        assert_eq!(parse(&huge, parse_decimal), Err(NumberParseError::NonFinite));
    }

    #[test]
    fn format_rounds_to_ten_significant_digits() {
        assert_eq!(format_decimal(round_for_display(0.1 + 0.2)), "0.3");
        assert_eq!(format_decimal(5.0), "5");
        assert_eq!(format_decimal(-0.0), "0");
        assert_eq!(format_decimal(12.34), "12.34");
        assert_eq!(format_decimal(f64::NAN), "");
    }

    #[test]
    fn division_by_zero_and_overflow_are_non_finite() {
        assert_eq!(compute("1 / 0", parse_decimal), Err(NumberParseError::NonFinite));
        assert_eq!(compute("10 ^ 400", parse_decimal), Err(NumberParseError::NonFinite));
        assert_eq!(compute("", parse_decimal), Err(NumberParseError::Unparseable));
        assert_eq!(compute("((((", parse_decimal), Err(NumberParseError::Unparseable));
    }

    #[test]
    fn non_finite_operands_cannot_be_hidden_by_later_operations() {
        let denominator = format!("1 / 1{}", "0".repeat(400));
        assert_eq!(compute(&denominator, parse_decimal), Err(NumberParseError::NonFinite));
        let parser = |text: &str| if text == "x" { Some(f64::NAN) } else { parse_decimal(text) };
        assert_eq!(compute("x ^ 0", parser), Err(NumberParseError::NonFinite));
    }

    #[test]
    fn non_finite_intermediates_cannot_be_hidden_by_later_operations() {
        for expression in ["1 / (10 ^ 400)", "(-1 ^ 0.5) ^ 0"] {
            assert_eq!(compute(expression, parse_decimal), Err(NumberParseError::NonFinite));
        }
        assert_eq!(compute("1 / (10 ^ 2)", parse_decimal), Ok(0.01));
        assert_eq!(compute("1 / (10 ^ 400) +", parse_decimal), Err(NumberParseError::Unparseable));
    }
}
