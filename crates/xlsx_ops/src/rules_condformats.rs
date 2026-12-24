use crate::*;

// range.set_conditional_format's and range.delete_conditional_format's
// rules. The enumerations are the generated SpreadsheetML schema's
// (CondType, CondOperator, Border).

/// The messages of the rules checked in part without the document and
/// in part by Run (unkeptBounds, unkeptPriorities).
pub(crate) const MSG_COND_FORMULA_COUNT: &str = "a cell_is rule takes one formula (two for between and not_between), an expression rule one; other types take none";

pub(crate) const MSG_COND_FORMULA: &str = "each formula must be = and a valid formula";

pub(crate) const MSG_COND_PRIORITY: &str =
    "a priority must be 1 to 2147483647 and given to one rule only";

/// maxCondFormulas is the most formula children CT_CfRule holds, from
/// the generated schema's content model (3).
pub(crate) fn max_cond_formulas() -> i64 {
    let model = ooxml_schema::content_model("x:CT_CfRule");
    model
        .and_then(|m| m.children.iter().find(|c| c.local == "formula"))
        .map_or(0, |c| c.max)
}

/// textTypes are the rule types that take text.
pub(crate) static TEXT_TYPES: &[&str] = &[
    "contains_text",
    "not_contains_text",
    "begins_with",
    "ends_with",
];

/// anyRule reports whether bad holds for one of o's rules.
pub(crate) fn any_rule(o: &RangeSetConditionalFormat, bad: impl Fn(&CondRule) -> bool) -> bool {
    o.rules.iter().any(bad)
}

/// formulaCount is the number of formulas a rule of type typ with
/// operator op takes.
pub(crate) fn formula_count(typ: &str, op: Option<&str>) -> usize {
    match typ {
        "cell_is" if matches!(op, Some("between" | "not_between")) => 2,
        "cell_is" | "expression" => 1,
        _ => 0,
    }
}

/// setCondFormatRules are range.set_conditional_format's rules.
pub(crate) fn set_cond_format_rules() -> Vec<Rule> {
    let max_formulas = max_cond_formulas();
    vec![
        rule(
            "at's areas must not overlap",
            "at",
            |o: &RangeSetConditionalFormat| overlapping(&o.at.areas),
            r#"{"op":"range.set_conditional_format","at":"Budget!A1:A10 A5","rules":[{"type":"duplicate_values"}]}"#,
        ),
        rule(
            "give one rule or more (range.delete_conditional_format removes a conditional format)",
            "rules",
            |o: &RangeSetConditionalFormat| o.rules.is_empty(),
            r#"{"op":"range.set_conditional_format","at":"Budget!A1","rules":[]}"#,
        ),
        rule(
            "a cell_is rule takes operator; other types take none",
            "rules",
            move |o: &RangeSetConditionalFormat| {
                any_rule(o, |r| r.operator.is_some() != (&*r.type_ == "cell_is"))
            },
            r#"{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"cell_is","formulas":["=1"]}]}"#,
        ),
        // The formula count and each formula's validity are checked here as
        // far as read can show a stored rule (up to the schema's three
        // formulas, each = and its text); the rest when the rule is not kept
        // as stored (unkeptBounds), so a stored rule read shows with more
        // formulas, or an empty one, is taken back.
        rule(
            MSG_COND_FORMULA_COUNT,
            "rules",
            move |o: &RangeSetConditionalFormat| {
                any_rule(o, |r| {
                    let n = r.formulas.len();
                    n as i64 > max_formulas
                        || (n > 0 && formula_count(&r.type_, r.operator.as_deref()) == 0)
                })
            },
            r#"{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"duplicate_values","formulas":["=1"]}]}"#,
        ),
        rule(
            MSG_COND_FORMULA,
            "rules",
            |o: &RangeSetConditionalFormat| {
                any_rule(o, |r| r.formulas.iter().any(|f| !f.starts_with('=')))
            },
            r#"{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"expression","formulas":["A1>0"]}]}"#,
        ),
        rule(
            "contains_text, not_contains_text, begins_with and ends_with take text: 1 to 255 characters without control characters; other types take none",
            "rules",
            |o: &RangeSetConditionalFormat| {
                any_rule(o, |r| {
                    if !TEXT_TYPES.contains(&&*r.type_) {
                        return r.text.is_some();
                    }
                    let Some(text) = &r.text else {
                        return true;
                    };
                    !validation_text(text)
                        || text.chars().count() > 255
                        || text.contains(['\t', '\n', '\r'])
                })
            },
            r#"{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"contains_text"}]}"#,
        ),
        rule(
            "a top10 rule takes rank, 1 to 1000 (with percent, 1 to 100); rank, percent and bottom go with top10 only",
            "rules",
            |o: &RangeSetConditionalFormat| {
                any_rule(o, |r| {
                    if &*r.type_ != "top10" {
                        return r.rank.is_some() || r.percent.is_some() || r.bottom.is_some();
                    }
                    let limit = if deref_bool(r.percent) { 100 } else { 1000 };
                    !r.rank.is_some_and(|n| (1..=limit).contains(&n))
                })
            },
            r#"{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"top10","rank":0}]}"#,
        ),
        rule(
            "above_average, equal_average and std_dev (1 to 3) go with above_average only",
            "rules",
            |o: &RangeSetConditionalFormat| {
                any_rule(o, |r| {
                    if &*r.type_ != "above_average" {
                        return r.above_average.is_some()
                            || r.equal_average.is_some()
                            || r.std_dev.is_some();
                    }
                    r.std_dev.is_some_and(|n| !(1..=3).contains(&n))
                })
            },
            r#"{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"above_average","std_dev":4}]}"#,
        ),
        // A priority given twice is refused when the rules giving it do
        // not keep their replaced rules' (unkeptPriorities): a block read
        // shows with rules sharing a priority is taken back.
        rule(
            MSG_COND_PRIORITY,
            "rules",
            |o: &RangeSetConditionalFormat| {
                any_rule(o, |r| {
                    r.priority
                        .is_some_and(|p| !(1..=i64::from(i32::MAX)).contains(&p))
                })
            },
            r#"{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"unique_values","priority":0}]}"#,
        ),
        rule(
            "a dxf sets bold, italic, underline, color, fill or border; border is a line style other than none, and border_color comes with it",
            "rules",
            |o: &RangeSetConditionalFormat| {
                any_rule(o, |r| r.dxf.as_ref().is_some_and(|d| !d.valid()))
            },
            r#"{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"duplicate_values","dxf":{"border":"none"}}]}"#,
        ),
    ]
}

impl CondDxf {
    /// valid reports whether d is a differential format the tool writes:
    /// one field set or more, border a line style other than
    /// none, border_color only with border.
    pub(crate) fn valid(&self) -> bool {
        let flags = [self.bold, self.italic, self.underline];
        if flags.iter().all(Option::is_none)
            && self.color.is_none()
            && self.fill.is_none()
            && self.border.is_none()
        {
            return false;
        }
        if self.border.as_deref() == Some("none") {
            return false;
        }
        self.border_color.is_none() || self.border.is_some()
    }
}

/// deleteCondFormatRules are range.delete_conditional_format's rules.
pub(crate) fn delete_cond_format_rules() -> Vec<Rule> {
    vec![rule(
        "at's areas must not overlap",
        "at",
        |o: &RangeDeleteConditionalFormat| overlapping(&o.at.areas),
        r#"{"op":"range.delete_conditional_format","at":"Budget!A1:B2 B2"}"#,
    )]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What read shows of a stored rule passes the rules checked without
    /// the document (more formulas than the operator takes, up to the
    /// schema's three; an empty formula; two rules sharing a priority), so
    /// a send-back reaches Run, which refuses it only when the rule is not
    /// kept; more than three formulas, a formula without =, formulas on a
    /// type that takes none, and priority 0 are refused at parse time.
    #[test]
    fn rules_without_document() {
        for (rules, bad) in [
            (
                r#"[{"type":"cell_is","operator":"between","formulas":["=$D$2","=$E$2","=$F$2"]}]"#,
                false,
            ),
            (
                r#"[{"type":"cell_is","operator":"less_than","formulas":["=$D$5","=","="]}]"#,
                false,
            ),
            (
                r#"[{"type":"expression","priority":6,"formulas":["=1"]},{"type":"expression","priority":6,"formulas":["=2"]}]"#,
                false,
            ),
            (
                r#"[{"type":"cell_is","operator":"between","formulas":["=1"]}]"#,
                false,
            ),
            (
                r#"[{"type":"cell_is","operator":"between","formulas":["=1","=2","=3","=4"]}]"#,
                true,
            ),
            (r#"[{"type":"expression","formulas":["A1>0"]}]"#, true),
            (r#"[{"type":"duplicate_values","formulas":["=1"]}]"#, true),
            (r#"[{"type":"unique_values","priority":0}]"#, true),
        ] {
            let plan = format!(
                r#"{{"ops":[{{"op":"range.set_conditional_format","at":"Budget!A1","rules":{rules}}}]}}"#
            );
            let (_, errs) = parse_plan(plan.as_bytes());
            assert_eq!(!errs.0.is_empty(), bad, "{rules}");
        }
    }

    #[test]
    fn differential_formats() {
        let s = |s: &str| Some(cli::Rgb(s.into()));
        assert!(!CondDxf::default().valid());
        assert!(
            !CondDxf {
                border_color: s("#FF0000"),
                ..Default::default()
            }
            .valid()
        );
        assert!(
            !CondDxf {
                border: Some("none".into()),
                ..Default::default()
            }
            .valid()
        );
        assert!(
            !CondDxf {
                bold: Some(true),
                border_color: s("#FF0000"),
                ..Default::default()
            }
            .valid()
        );
        assert!(
            CondDxf {
                bold: Some(false),
                color: s("#FF00AA"),
                ..Default::default()
            }
            .valid()
        );
    }
}
