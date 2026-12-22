use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Lower returns s with A-Z mapped to a-z and every other byte
/// unchanged. It returns s itself, without allocating, when s has no
/// ASCII uppercase letter; otherwise it allocates once.
pub fn lower(s: &str) -> String {
    todo!()
}

/// LowerByte returns b mapped to lowercase when it is A-Z, else b.
pub fn lower_byte(b: u8) -> u8 {
    todo!()
}

/// LowerRune returns r mapped to lowercase when it is A-Z, else r.
pub fn lower_rune(r: char) -> char {
    todo!()
}

/// EqualFold reports whether a and b are equal when A-Z and a-z are
/// identified; every other byte must match exactly. It does not
/// allocate.
pub fn equal_fold(a: &str, b: &str) -> bool {
    todo!()
}

/// IsAlpha reports whether r is an ASCII letter (A-Z, a-z).
pub fn is_alpha(r: char) -> bool {
    todo!()
}

/// IsDigit reports whether r is an ASCII digit (0-9).
pub fn is_digit(r: char) -> bool {
    todo!()
}

/// IsAlnum reports whether r is an ASCII letter or digit.
pub fn is_alnum(r: char) -> bool {
    todo!()
}

/// IsHex reports whether r is an ASCII hexadecimal digit.
pub fn is_hex(r: char) -> bool {
    todo!()
}

/// Digits reports whether s is non-empty and every byte of it is an
/// ASCII digit.
pub fn digits(s: &str) -> bool {
    todo!()
}

/// Valid reports whether every byte of s is below 0x80 (true for "").
pub fn valid(s: &str) -> bool {
    todo!()
}
