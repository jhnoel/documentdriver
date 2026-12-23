use crate::*;
use gostd::fmt::q;

/// The most values a message lists; of a longer enumeration it names the
/// near ones.
const TOKENS_LISTED: usize = 24;

/// Finds the stored name that s means among names, the values of an
/// enumeration as OOXML spells them: s is the name itself or the form
/// results show, [`snake`] of it.
pub fn token<'a>(s: &str, names: &[&'a str]) -> Option<&'a str> {
    let as_stored = names.iter().find(|n| **n == s);
    as_stored
        .or_else(|| names.iter().find(|n| snake(n) == s))
        .copied()
}

/// Says that s is none of names: which values there are, as results show
/// them.
pub fn not_a_token(s: &str, names: &[&str]) -> String {
    let shown: Vec<String> = names.iter().map(|n| snake(n)).collect();
    if shown.len() <= TOKENS_LISTED {
        return format!("{} is not one of {}", q(s), shown.join(", "));
    }
    let shown: Vec<&str> = shown.iter().map(String::as_str).collect();
    match near(&snake(s), &shown).as_slice() {
        [] => format!("{} is not one of the {} values", q(s), shown.len()),
        some => format!(
            "{} is not one of the {} values; near it are {}",
            q(s),
            shown.len(),
            some.join(", ")
        ),
    }
}

impl Decoder {
    /// Decodes an enumerated value to its stored name, as [`token`] reads
    /// it. Text that is no value is an invalid_operation fault, and
    /// another kind of value an invalid_plan one.
    pub fn token<'a>(&mut self, v: &Value, path: &str, names: &[&'a str]) -> Option<&'a str> {
        if !self.want(v, path, Kind::String) {
            return None;
        }
        let t = token(&v.str, names);
        if t.is_none() {
            // Past the first faults the near names are not worth their cost.
            let msg = if self.errs().len() < 100 {
                not_a_token(&v.str, names)
            } else {
                format!("{} is not one of its values", q(&v.str))
            };
            self.fail(CODE_INVALID_OPERATION, path, v, msg);
        }
        t
    }
}
