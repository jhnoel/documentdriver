use crate::*;
use ooxml_schema::enum_;

/// range.format's rules (designer-owned).
pub(crate) fn range_format_rules() -> Vec<Rule> {
    vec![
        rule(
            "give at least one format field",
            "",
            |o: &RangeFormat| {
                let flags = [o.bold, o.italic, o.underline, o.wrap];
                let texts = [
                    &o.number_format,
                    &o.color,
                    &o.fill,
                    &o.align,
                    &o.valign,
                    &o.border,
                ];
                flags.iter().all(Option::is_none) && texts.iter().all(|t| t.is_none())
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
            "color must be six hex digits, RRGGBB",
            "color",
            |o: &RangeFormat| o.color.as_ref().is_some_and(|c| !is_rgb(c)),
            r#"{"op":"range.format","at":"Budget!A1","color":"red"}"#,
        ),
        rule(
            "fill must be six hex digits, RRGGBB",
            "fill",
            |o: &RangeFormat| o.fill.as_ref().is_some_and(|c| !is_rgb(c)),
            r##"{"op":"range.format","at":"Budget!A1","fill":"red"}"##,
        ),
        rule(
            "align must be general, left, center, right, fill, justify, centerContinuous or distributed",
            "align",
            |o: &RangeFormat| o.align.as_ref().is_some_and(|a| !one_of(a, ALIGN_VALUES)),
            r#"{"op":"range.format","at":"Budget!A1","align":"middle"}"#,
        ),
        rule(
            "valign must be top, center, bottom, justify or distributed",
            "valign",
            |o: &RangeFormat| o.valign.as_ref().is_some_and(|a| !one_of(a, VALIGN_VALUES)),
            r#"{"op":"range.format","at":"Budget!A1","valign":"middle"}"#,
        ),
        rule(
            &format!(
                "border must be an Excel line style: {}",
                enum_("x:ST_BorderStyle").join(", ")
            ),
            "border",
            |o: &RangeFormat| {
                o.border
                    .as_ref()
                    .is_some_and(|b| !one_of(b, enum_("x:ST_BorderStyle")))
            },
            r#"{"op":"range.format","at":"Budget!A1","border":"solid"}"#,
        ),
        rule(
            "border_color must be six hex digits, RRGGBB, and comes with a border other than none",
            "border_color",
            |o: &RangeFormat| {
                o.border_color
                    .as_ref()
                    .is_some_and(|c| !is_rgb(c) || o.border.as_deref().is_none_or(|b| b == "none"))
            },
            r#"{"op":"range.format","at":"Budget!A1","bold":true,"border_color":"FF0000"}"#,
        ),
    ]
}

/// The alignment values: ST_HorizontalAlignment and ST_VerticalAlignment.
pub(crate) static ALIGN_VALUES: &[&str] = &[
    "general",
    "left",
    "center",
    "right",
    "fill",
    "justify",
    "centerContinuous",
    "distributed",
];

pub(crate) static VALIGN_VALUES: &[&str] = &["top", "center", "bottom", "justify", "distributed"];

/// oneOf reports whether s equals any value in vs.
pub(crate) fn one_of(s: &str, vs: &[&str]) -> bool {
    vs.contains(&s)
}

/// rgb is the RRGGBB of a colour that may start with #.
pub(crate) fn rgb(color: &str) -> &str {
    color.strip_prefix('#').unwrap_or(color)
}

/// isRGB reports whether s is six hex digits, an RRGGBB color, or those
/// after a #, which rgb leaves out.
pub(crate) fn is_rgb(s: &str) -> bool {
    let s = rgb(s);
    s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_colours() {
        assert!(
            is_rgb("FF00aa")
                && !is_rgb("FF00a")
                && !is_rgb("FF00aG")
                && is_rgb("#FF00aa")
                && !is_rgb("#FF00a")
                && !is_rgb("ééé")
        );
    }

    #[test]
    fn align_values_are_the_schemas() {
        assert_eq!(enum_("x:ST_HorizontalAlignment"), ALIGN_VALUES);
        assert_eq!(enum_("x:ST_VerticalAlignment"), VALIGN_VALUES);
    }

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
