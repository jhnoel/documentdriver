use crate::*;

const TEXTS: [&str; 11] = [
    "",
    "abc xyz 09",
    "ABC XYZ 09",
    "AbC",
    "aBc",
    "ab",
    "AéB",
    "İΣΑΣ",
    "\u{212a}",
    "k",
    "KELVIN",
];

#[test]
fn lower_maps_ascii_only() {
    for (s, want) in [
        ("", ""),
        ("abc xyz 09", "abc xyz 09"),
        ("ABC XYZ 09", "abc xyz 09"),
        ("AbC", "abc"),
        ("AéB", "aéb"),
        ("İΣΑΣ", "İΣΑΣ"),
        ("\u{212a}", "\u{212a}"),
        ("KELVIN", "kelvin"),
    ] {
        assert_eq!(lower(s), want);
    }
    for b in 0..=255 {
        assert_eq!(
            lower_byte(b),
            if b.is_ascii_uppercase() { b + 32 } else { b }
        );
        assert_eq!(
            lower_rune(b as char),
            if b.is_ascii_uppercase() {
                (b + 32) as char
            } else {
                b as char
            }
        );
    }
}

#[test]
fn equal_fold_is_equality_of_lower() {
    for (a, b, want) in [
        ("", "", true),
        ("abc", "ABC", true),
        ("AbC", "aBc", true),
        ("aéb", "Aéb", true),
        ("é", "É", false),
        ("abc", "abd", false),
        ("abc", "ab", false),
        ("\u{212a}", "k", false),
        ("İ", "i", false),
    ] {
        assert_eq!(equal_fold(a, b), want, "{a:?} {b:?}");
    }
    for a in TEXTS {
        for b in TEXTS {
            assert_eq!(equal_fold(a, b), lower(a) == lower(b), "{a:?} {b:?}");
        }
    }
}

#[test]
fn classes() {
    for (r, alpha, digit, alnum, hex) in [
        ('a', true, false, true, true),
        ('F', true, false, true, true),
        ('G', true, false, true, false),
        ('5', false, true, true, true),
        ('/', false, false, false, false),
        (':', false, false, false, false),
        ('İ', false, false, false, false),
        ('\u{212a}', false, false, false, false),
        ('\x7f', false, false, false, false),
        ('\u{80}', false, false, false, false),
    ] {
        assert_eq!(
            (is_alpha(r), is_digit(r), is_alnum(r), is_hex(r)),
            (alpha, digit, alnum, hex),
            "{r:?}"
        );
    }
}

#[test]
fn digits_and_valid() {
    for (s, dig, val) in [
        ("", false, true),
        ("0", true, true),
        ("12345", true, true),
        ("12a", false, true),
        (" 12", false, true),
        ("²", false, false),
        ("\x7f", false, true),
        ("\u{80}", false, false),
    ] {
        assert_eq!((digits(s), valid(s)), (dig, val), "{s:?}");
    }
}
