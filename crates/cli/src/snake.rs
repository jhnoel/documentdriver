/// Converts an OOXML name to the contract's key spelling, mechanically: an
/// underscore goes before each upper-case letter that follows a lower-case
/// letter or a digit, and before the last letter of an upper-case run that a
/// lower-case letter follows; then everything is lower-cased. flipH is
/// flip_h, txBox tx_box, lnSpcReduction ln_spc_reduction, forceAA force_aa,
/// noChangeAspect no_change_aspect. Characters other than ASCII letters and
/// digits are kept.
pub fn snake(name: &str) -> String {
    let b = name.as_bytes();
    let mut out = String::with_capacity(b.len() + 4);
    for (i, c) in name.char_indices() {
        if c.is_ascii_uppercase() && i > 0 {
            let prev = b[i - 1];
            if prev.is_ascii_lowercase()
                || prev.is_ascii_digit()
                || prev.is_ascii_uppercase() && b.get(i + 1).is_some_and(u8::is_ascii_lowercase)
            {
                out.push('_');
            }
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// Finds the name in names whose snake form is key; None when none or the
/// key is not in snake form of any.
pub fn unsnake<S: AsRef<str>>(key: &str, names: &[S]) -> Option<String> {
    names
        .iter()
        .map(S::as_ref)
        .find(|n| snake(n) == key)
        .map(str::to_string)
}

/// The simple inverse of snake: each underscore is dropped and the letter
/// after it upper-cased (no_change_aspect is noChangeAspect). It cannot
/// restore an upper-case run (force_aa gives forceAa): check the result
/// against the names the schema knows, or use unsnake.
pub fn camel(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    let mut up = false;
    for c in key.chars() {
        if c == '_' {
            up = true;
            continue;
        }
        out.push(if up { c.to_ascii_uppercase() } else { c });
        up = false;
    }
    out
}
