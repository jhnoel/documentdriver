use crate::*;

/// range.format's rules (designer-owned).
pub(crate) fn range_format_rules() -> Vec<Rule> {
    vec![
        rule(
            "give at least one format field",
            "",
            |o: &RangeFormat| {
                let flags = [o.bold, o.italic, o.underline, o.wrap];
                flags.iter().all(Option::is_none)
                    && o.number_format.is_none()
                    && o.color.is_none()
                    && o.fill.is_none()
                    && o.align.is_none()
                    && o.valign.is_none()
                    && o.border.is_none()
            },
            r#"{"op":"range.format","at":"Budget!A1"}"#,
        ),
        rule(
            "number_format must be 1 to 255 characters",
            "number_format",
            |o: &RangeFormat| {
                o.number_format
                    .as_ref()
                    .is_some_and(|f| f.is_empty() || f.len() > 255)
            },
            r#"{"op":"range.format","at":"Budget!A1","number_format":""}"#,
        ),
        rule(
            r"number_format must be an Excel format code: quotes and [ ] groups closed, a character after each \, _ and *, at most four sections separated by ;",
            "number_format",
            |o: &RangeFormat| {
                o.number_format
                    .as_ref()
                    .is_some_and(|f| !f.is_empty() && xlsx_numfmt::check(f).is_err())
            },
            r#"{"op":"range.format","at":"Budget!A1","number_format":"[Red"}"#,
        ),
        rule(
            "border_color comes with a border other than none",
            "border_color",
            |o: &RangeFormat| {
                o.border_color.is_some() && o.border.as_deref().is_none_or(|b| b == "none")
            },
            r##"{"op":"range.format","at":"Budget!A1","bold":true,"border_color":"#FF0000"}"##,
        ),
    ]
}

/// oneOf reports whether s equals any value in vs.
pub(crate) fn one_of(s: &str, vs: &[&str]) -> bool {
    vs.contains(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A number_format the format-code grammar cannot lex is refused at
    /// the field, with the plan.
    #[test]
    fn number_formats_refused() {
        let plan = |code: &str| {
            format!(
                r#"{{"ops":[{{"op":"range.format","at":"Budget!A1","number_format":"{}"}}]}}"#,
                code.replace('\\', "\\\\").replace('"', "\\\"")
            )
        };
        for code in [
            "[Red",
            "[",
            "0\"",
            "\"",
            "0\\",
            "0_",
            "0*",
            "[$-409",
            "0;0;0;@;@",
        ] {
            let (_, errs) = parse_plan(plan(code).as_bytes());
            assert_eq!(errs.0.len(), 1, "{code}");
            assert_eq!(
                (errs.0[0].code.as_str(), errs.0[0].path.as_str()),
                ("invalid_operation", "ops[0].number_format"),
                "{code}"
            );
        }
        for code in [
            "0.00",
            "#,##0;[Red]-#,##0",
            "[$-409]mmmm d, yyyy",
            "0\" kg\"",
            "General",
        ] {
            let (_, errs) = parse_plan(plan(code).as_bytes());
            assert!(errs.0.is_empty(), "{code}");
        }
    }
}
