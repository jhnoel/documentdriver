use crate::*;

/// Equal under strings.EqualFold for one-rune folds, distinct for
/// multi-rune ones.
#[test]
fn simple_folding() {
    for (a, b) in [("Item", "iTEM"), ("ΣΑΣ", "σας"), ("Straße", "STRAßE"), ("KELVIN", "Kelvin"), ("ſ", "S"), ("Ǆ", "ǆ"), ("\u{212a}", "K")] {
        assert_eq!(simple(a), simple(b), "{a} {b}");
        assert!(gostd::strings::equal_fold(a, b), "{a} {b}: the test is wrong");
    }
    for (a, b) in [("ß", "ss"), ("ı", "i"), ("a", "b")] {
        assert_ne!(simple(a), simple(b), "simple folding only");
    }
    assert_eq!(simple("already folded é"), "already folded é");
    assert_eq!((simple("xÉy"), simple("ſ\u{212a}")), ("xÉy".to_string(), "sk".to_string()));
}
