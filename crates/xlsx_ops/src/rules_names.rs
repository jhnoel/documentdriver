use crate::*;
use gostd::unicode;

/// NAME_RULE is what a new defined name or table name must be.
pub(crate) const NAME_RULE: &str = r"a name starts with a letter, _ or \, has letters, digits, _, . and \ after, is not a cell reference (A1, R1C1), TRUE or FALSE, and is at most 255 characters";

/// name.add's and name.set's rules (designer-owned).
pub(crate) fn name_add_rules() -> Vec<Rule> {
    vec![
        rule(
            NAME_RULE,
            "name",
            |o: &NameAdd| !valid_defined_name(&o.name),
            r#"{"op":"name.add","name":"A1","refers_to":"=1"}"#,
        )
        .because(|o: &NameAdd| name_fault(&o.name)),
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

/// MAX_NAME is how many characters a name has at most.
const MAX_NAME: usize = 255;

/// validDefinedName reports whether s is a name Excel accepts for a new
/// defined name. Built-in names (_xlnm.) are not written by plans.
pub(crate) fn valid_defined_name(s: &str) -> bool {
    name_wrong(s).is_none()
}

/// starts_name reports whether a name can start with r.
fn starts_name(r: char) -> bool {
    unicode::is_letter(r) || r == '_' || r == '\\'
}

/// in_name reports whether r can stand in a name after its first character.
fn in_name(r: char) -> bool {
    starts_name(r) || unicode::is_digit(r) || r == '.'
}

/// name_wrong is the first thing that keeps s from being a name, None when
/// it is one.
fn name_wrong(s: &str) -> Option<String> {
    let q = gostd::fmt::q;
    let Some(first) = s.chars().next() else {
        return Some("the name is empty".into());
    };
    let n = s.chars().count();
    if n > MAX_NAME {
        return Some(format!(
            "the name has {n} characters; a name has at most {MAX_NAME}"
        ));
    }
    if gostd::strings::to_lower(s).starts_with("_xlnm.") {
        return Some(format!(
            "{} is one of Excel's own names, which start with _xlnm.",
            q(s)
        ));
    }
    if !starts_name(first) {
        let first = q(&first.to_string());
        return Some(format!(
            "{} starts with {first}; a name starts with a letter, _ or \\",
            q(s)
        ));
    }
    if let Some((i, r)) = s.chars().enumerate().find(|(_, r)| !in_name(*r)) {
        return Some(format!(
            "{} has {} as character {}; a name has letters, digits, _, . and \\ only",
            q(s),
            q(&r.to_string()),
            i + 1
        ));
    }
    if xlsx_formula::looks_like_cell_ref(s) {
        return Some(format!("{} is a cell reference", q(s)));
    }
    let value = ["TRUE", "FALSE"].contains(&gostd::strings::to_upper(s).as_str());
    value.then(|| format!("{} is a value in a formula", q(s)))
}

/// name_fault is why s is not a name, with a name like it to write; None
/// when it is one.
pub(crate) fn name_fault(s: &str) -> Option<(String, String)> {
    let wrong = name_wrong(s)?;
    let mut like: String = (s.chars())
        .map(|r| if in_name(r) { r } else { '_' })
        .take(MAX_NAME)
        .collect();
    if !like.starts_with(starts_name) {
        like.insert(0, '_');
    }
    let near = [like.clone(), like + "_"];
    let hint = match near.iter().find(|n| !s.is_empty() && valid_defined_name(n)) {
        Some(name) => format!("write {name}, or another name"),
        None => "write a name such as Tax_Rate".into(),
    };
    Some((wrong, hint))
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

    /// A refused name says the one thing wrong with it, and the hint a name
    /// that is taken.
    #[test]
    fn why_not_a_name() {
        let long = "a".repeat(256);
        for (name, wrong, like) in [
            ("Q1", r#""Q1" is a cell reference"#, "Q1_"),
            ("r1c1", r#""r1c1" is a cell reference"#, "r1c1_"),
            ("C", r#""C" is a cell reference"#, "C_"),
            ("True", r#""True" is a value in a formula"#, "True_"),
            ("1a", r#""1a" starts with "1"; a name starts with"#, "_1a"),
            (".a", r#"".a" starts with "."; a name starts with"#, "_.a"),
            (
                "Tax rate",
                r#""Tax rate" has " " as character 4;"#,
                "Tax_rate",
            ),
            (
                "\u{c9}t-\u{e9}",
                "\"\u{c9}t-\u{e9}\" has \"-\" as character 3;",
                "\u{c9}t_\u{e9}",
            ),
            ("", "the name is empty", "a name such as Tax_Rate"),
            (
                &long,
                "the name has 256 characters; a name has at most 255",
                &long[1..],
            ),
            (
                "_xlnm.Print_Area",
                r#""_xlnm.Print_Area" is one of Excel's own"#,
                "a name such as Tax_Rate",
            ),
        ] {
            let (msg, hint) = name_fault(name).unwrap();
            assert!(msg.starts_with(wrong), "{name}: {msg}");
            assert!(hint.starts_with(&format!("write {like}")), "{name}: {hint}");
        }
        assert_eq!(name_fault("Tax_Rate"), None);
    }
}
