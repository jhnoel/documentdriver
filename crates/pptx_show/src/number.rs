/// isNumber reports whether s is a number as JSON writes one, so that the
/// stored text can stand in a view as it is: 075000, +3, .5, Inf and 0x10
/// are not.
pub(crate) fn is_number(s: &str) -> bool {
    s.starts_with(|c: char| c == '-' || c.is_ascii_digit()) && gostd::json::valid(s.as_bytes())
}
