/// isHexDigit reports whether byte c is a hex digit.
pub(crate) fn is_hex_digit(c: u8) -> bool {
    c.is_ascii_hexdigit()
}
