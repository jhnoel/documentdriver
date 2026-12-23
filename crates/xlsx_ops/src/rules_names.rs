use crate::*;
use gostd::unicode;

/// name.add's and name.set's rules (designer-owned).
pub(crate) fn name_add_rules() -> Vec<Rule> {
    vec![
        rule(
            "a name starts with a letter, _ or \\, has letters, digits, _, . and \\ after, is not a cell reference (A1, R1C1) and is at most 255 characters",
            "name",
            |o: &NameAdd| !valid_defined_name(&o.name),
            r#"{"op":"name.add","name":"A1","refers_to":"=1"}"#,
        ),
        rule(
            "refers_to must be a formula: = and a valid formula",
            "refers_to",
            |o: &NameAdd| !valid_refers_to(&o.refers_to),
            r#"{"op":"name.add","name":"Tax","refers_to":"=(1"}"#,
        ),
    ]
}

pub(crate) fn name_set_rules() -> Vec<Rule> {
    vec![rule(
        "refers_to must be a formula: = and a valid formula",
        "refers_to",
        |o: &NameSet| !valid_refers_to(&o.refers_to),
        r#"{"op":"name.set","at":"name:Tax","refers_to":"=(1"}"#,
    )]
}

/// validDefinedName reports whether s is a name Excel accepts for a new
/// defined name. Built-in names (_xlnm.) are not written by plans.
pub(crate) fn valid_defined_name(s: &str) -> bool {
    if s.is_empty() || s.chars().count() > 255 || gostd::strings::to_lower(s).starts_with("_xlnm.")
    {
        return false;
    }
    let first = |r: char| unicode::is_letter(r) || r == '_' || r == '\\';
    let named = s
        .char_indices()
        .all(|(i, r)| first(r) || (i > 0 && (unicode::is_digit(r) || r == '.')));
    named
        && !xlsx_formula::looks_like_cell_ref(s)
        && !matches!(
            gostd::strings::to_upper(s).as_str(),
            "R" | "C" | "TRUE" | "FALSE"
        )
}

/// respell_formula gives what a name refers to the = a formula starts with.
pub(crate) fn respell_formula(refers_to: &mut String) {
    if !refers_to.is_empty() && !refers_to.starts_with('=') {
        refers_to.insert(0, '=');
    }
}

/// validRefersTo reports whether s is "=" and a formula whose stored form
/// validates (formula.Store, formula.Validate).
pub(crate) fn valid_refers_to(s: &str) -> bool {
    let body = s.strip_prefix('=').unwrap_or("");
    !body.is_empty()
        && xlsx_formula::store(body)
            .and_then(|stored| xlsx_formula::validate(&stored))
            .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defined_names() {
        for ok in ["Tax", "_x", "\\a", "Tax.Rate_1", "Été", "RC_1"] {
            assert!(valid_defined_name(ok), "{ok}");
        }
        for bad in [
            "",
            "1a",
            ".a",
            "A1",
            "R1C1",
            "r",
            "C",
            "_XLNM.Print_Area",
            "a b",
            "a-b",
            &"a".repeat(256),
        ] {
            assert!(!valid_defined_name(bad), "{bad}");
        }
    }
}
