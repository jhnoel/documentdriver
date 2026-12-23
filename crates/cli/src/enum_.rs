use crate::*;
use gostd::fmt::q;

/// Sets *dst to v when v is a string equal to one of variants, reporting
/// true. Otherwise it records an invalid_plan fault at path ("expected a
/// string, found %s" for a non-string, or "%q is not one of %s" with the
/// variants joined by ", " for a string outside the set) and leaves *dst
/// unchanged, reporting false.
pub fn decode_enum<T: for<'a> From<&'a str>>(
    d: &mut Decoder,
    v: &Value,
    path: &str,
    variants: &[&str],
    dst: &mut T,
) -> bool {
    if v.kind != Kind::String {
        d.fail(
            CODE_INVALID_PLAN,
            path,
            v,
            format!("expected a string, found {}", v.kind),
        );
        return false;
    }
    if !variants.contains(&v.str.as_str()) {
        d.fail(
            CODE_INVALID_PLAN,
            path,
            v,
            format!("{} is not one of {}", q(&v.str), variants.join(", ")),
        );
        return false;
    }
    *dst = T::from(&v.str);
    true
}
