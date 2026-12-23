use crate::*;

/// Sets *dst to the variant v names, as [`Decoder::token`] reads it, and
/// reports true. Otherwise it records the fault at path, leaves *dst
/// unchanged and reports false.
pub fn decode_enum<T: for<'a> From<&'a str>>(
    d: &mut Decoder,
    v: &Value,
    path: &str,
    variants: &[&str],
    dst: &mut T,
) -> bool {
    let named = d.token(v, path, variants);
    if let Some(name) = named {
        *dst = T::from(name);
    }
    named.is_some()
}
