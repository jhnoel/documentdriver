use crate::html5_test::parse_dump;
use crate::*;
use std::fmt::Write;

/// The pathological input shapes: long text split by comments, many
/// attributes, many paragraphs, deep-but-capped nesting over long text, many
/// table cells, and one long run of letters after an ampersand.
/// A quadratic path makes this test take minutes.
#[test]
fn large_inputs() {
    for input in [
        format!("<p>{}</p>", "a<!---->".repeat(200_000)),
        format!("<p{}>x</p>", attrs(48_000)),
        "<p>x".repeat(200_000),
        "<span>".repeat(MAX_DEPTH as usize - 1) + &"x".repeat(100_000),
        format!("<table>{}</table>", "<tr><td>x".repeat(48_000)),
        format!("<p>&{}", "a".repeat(200_000)),
    ] {
        if let Err(e) = parse_html(&input, &Options::default()) {
            panic!("{}…: {e}", &input[..20]);
        }
    }
}

/// Returns `n` attributes of varied names, each with a leading space.
fn attrs(n: usize) -> String {
    let mut b = String::new();
    for i in 0..n {
        write!(
            b,
            " x{}{}{i}",
            "y".repeat(i % 7),
            (b'a' + (i % 26) as u8) as char
        )
        .unwrap();
    }
    b
}

/// A repeated attribute is found among few attributes and among many.
#[test]
fn duplicate_among_many() {
    for n in [1, 15, 16, 17, 18, 40] {
        let input = format!("<p{} x{}>", attrs(n), "a0");
        let err = parse_html(&input, &Options::default()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "duplicate HTML attribute xa0; write it once",
            "{n} attributes"
        );
    }
}

/// Checks that the bounded scan of a character
/// reference still reads the longest name. (Longer runs of letters are
/// among the inputs of frozen_results.)
#[test]
fn longest_reference() {
    let input = "<p>&CounterClockwiseContourIntegral;x";
    assert_eq!(
        parse_dump(input, &Options::default()),
        "<p>\n  \"\u{2233}x\"\n"
    );
}
