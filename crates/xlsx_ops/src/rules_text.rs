use crate::*;

/// text.replace's rules (designer-owned).
pub(crate) fn text_replace_rules() -> Vec<Rule> {
    vec![
        rule(
            "select must not be empty",
            "select",
            |o: &TextReplace| o.select.is_empty(),
            r#"{"op":"text.replace","at":"sheet:Budget","select":"","with":"x"}"#,
        ),
        rule(
            "occurrence and all cannot both be given",
            "occurrence",
            |o: &TextReplace| o.occurrence.is_some() && o.all,
            r#"{"op":"text.replace","at":"sheet:Budget","select":"a","with":"b","occurrence":1,"all":true}"#,
        ),
        rule(
            "occurrence counts from 1",
            "occurrence",
            |o: &TextReplace| o.occurrence == Some(0),
            r#"{"op":"text.replace","at":"sheet:Budget","select":"a","with":"b","occurrence":0}"#,
        ),
    ]
}
