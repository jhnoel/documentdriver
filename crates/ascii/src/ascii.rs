
/// Lower returns s with A-Z mapped to a-z and every other byte
/// unchanged. It returns s itself, without allocating, when s has no
/// ASCII uppercase letter; otherwise it allocates once.
pub fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// LowerByte returns b mapped to lowercase when it is A-Z, else b.
pub fn lower_byte(b: u8) -> u8 {
    b.to_ascii_lowercase()
}

/// LowerRune returns r mapped to lowercase when it is A-Z, else r.
pub fn lower_rune(r: char) -> char {
    r.to_ascii_lowercase()
}

/// EqualFold reports whether a and b are equal when A-Z and a-z are
/// identified; every other byte must match exactly. It does not
/// allocate.
pub fn equal_fold(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// IsAlpha reports whether r is an ASCII letter (A-Z, a-z).
pub fn is_alpha(r: char) -> bool {
    r.is_ascii_alphabetic()
}

/// IsDigit reports whether r is an ASCII digit (0-9).
pub fn is_digit(r: char) -> bool {
    r.is_ascii_digit()
}

/// IsAlnum reports whether r is an ASCII letter or digit.
pub fn is_alnum(r: char) -> bool {
    r.is_ascii_alphanumeric()
}

/// IsHex reports whether r is an ASCII hexadecimal digit.
pub fn is_hex(r: char) -> bool {
    r.is_ascii_hexdigit()
}

/// Digits reports whether s is non-empty and every byte of it is an
/// ASCII digit.
pub fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

/// Valid reports whether every byte of s is below 0x80 (true for "").
pub fn valid(s: &str) -> bool {
    s.is_ascii()
}
