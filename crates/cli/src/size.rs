use crate::*;

/// Returns the number of bytes marshal would produce for v, so that size(v)
/// equals the length of marshal(v) and fails exactly when marshal fails,
/// for a reader that sizes each listed entry against its output budget.
pub fn size<T: gostd::json::ToJson + ?Sized>(v: &T) -> gostd::Result<i64> {
    marshal(v).map(|b| b.len() as i64)
}
