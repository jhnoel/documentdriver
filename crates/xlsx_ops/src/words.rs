use ooxml_schema::enum_;

/// Makes the type of a plan field that holds one of an enumeration's
/// values. The plan may write a value as OOXML spells it or as results
/// show it (cli.Token); the field holds the shown form, snake_case.
macro_rules! words {
    ($($(#[$doc:meta])* $name:ident = $names:expr;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
        pub struct $name(pub String);

        impl $name {
            /// The values, as OOXML spells them.
            pub fn names() -> Vec<&'static str> {
                $names
            }

            /// The value as OOXML spells it; "" for none.
            pub fn stored(&self) -> &'static str {
                cli::token(&self.0, &Self::names()).unwrap_or_default()
            }

            /// Its plan type in help, where no list of values is given.
            pub fn help_type(&self) -> String {
                "string".into()
            }

            /// Decodes either spelling.
            pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
                if let Some(t) = d.token(v, path, &Self::names()) {
                    self.0 = cli::snake(t);
                }
            }

            /// Its wire form: the shown value.
            pub fn encode_plan(&self) -> Option<cli::Encoded> {
                Some(cli::Encoded::String(self.0.clone()))
            }
        }

        impl std::ops::Deref for $name {
            type Target = str;
            fn deref(&self) -> &str {
                &self.0
            }
        }

        impl From<String> for $name {
            fn from(s: String) -> Self {
                $name(s)
            }
        }
    )*};
}

words! {
    /// Align is range.format's align.
    Align = enum_("x:ST_HorizontalAlignment").to_vec();
    /// Valign is range.format's valign.
    Valign = enum_("x:ST_VerticalAlignment").to_vec();
    /// Border is a line style of range.format's and a dxf's border.
    Border = enum_("x:ST_BorderStyle").to_vec();
    /// SheetState is sheet.set's state.
    SheetState = enum_("x:ST_SheetState").to_vec();
    /// ValidationType is a data validation's type.
    ValidationType = enum_(xlsx_sheet::TYPE_ENUM).to_vec();
    /// ValidationOperator is a data validation's operator.
    ValidationOperator = enum_(xlsx_sheet::OPERATOR_ENUM).to_vec();
    /// AlertStyle is the style of a data validation's error alert.
    AlertStyle = enum_(xlsx_sheet::ERROR_STYLE_ENUM).to_vec();
    /// FilterOperator is the operator of a filter's custom condition.
    FilterOperator = enum_(xlsx_sheet::FILTER_OPERATOR_ENUM).to_vec();
    /// CondType is the type of a conditional format's rule the tool writes.
    CondType = xlsx_sheet::WRITABLE_RULE_TYPES.to_vec();
    /// CondOperator is the operator of a cell_is rule: every operator but
    /// those the text rules store.
    CondOperator = enum_(xlsx_sheet::CF_OPERATOR_ENUM)
        .iter()
        .filter(|op| !xlsx_sheet::TEXT_RULE_OPERATOR.values().any(|t| t == *op))
        .copied()
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    /// The faults of a plan of one operation, as "code@path: message".
    fn faults(op: &str) -> Vec<String> {
        let (_, errs) = parse_plan(format!(r#"{{"ops":[{op}]}}"#).as_bytes());
        let line = |e: &cli::Error| format!("{}@{}: {}", e.code, e.path, e.message);
        errs.iter().map(line).collect()
    }

    /// Every value is taken as OOXML spells it and as results show it, and
    /// both mean the same.
    #[test]
    fn either_spelling() {
        let field = |op: &str| {
            let (p, errs) = parse_plan(format!(r#"{{"ops":[{op}]}}"#).as_bytes());
            assert!(errs.is_empty(), "{op}: {errs}");
            p.unwrap().ops.remove(0).spec
        };
        for (names, before, after) in [
            (
                Align::names(),
                r#"{"op":"range.format","at":"A!A1","align":""#,
                r#""}"#,
            ),
            (
                Valign::names(),
                r#"{"op":"range.format","at":"A!A1","valign":""#,
                r#""}"#,
            ),
            (
                Border::names(),
                r#"{"op":"range.format","at":"A!A1","border":""#,
                r#""}"#,
            ),
            (
                SheetState::names(),
                r#"{"op":"sheet.set","at":"sheet:A","state":""#,
                r#""}"#,
            ),
            (
                ValidationOperator::names(),
                r#"{"op":"range.set_validation","at":"A!A1","type":"textLength","formula1":"=1","formula2":"=2","operator":""#,
                r#""}"#,
            ),
            (
                CondOperator::names(),
                r#"{"op":"range.set_conditional_format","at":"A!A1","rules":[{"type":"cellIs","formulas":["=1","=2"],"operator":""#,
                r#""}]}"#,
            ),
            (
                FilterOperator::names(),
                r#"{"op":"range.set_auto_filter","at":"A!A1:B9","columns":[{"column":"B","custom":[{"value":"1","operator":""#,
                r#""}]}]}"#,
            ),
        ] {
            assert!(names.len() > 2);
            for n in names {
                let stored = field(&format!("{before}{n}{after}"));
                let shown = field(&format!("{before}{}{after}", cli::snake(n)));
                let text = |s: &dyn Spec| format!("{:?}", s.encode_struct());
                assert_eq!(text(&*stored), text(&*shown), "{n}");
            }
        }
    }

    /// A value of no enumeration is refused at the field that holds it,
    /// however deep it is; one in another case is the value (cli's aliases
    /// of spelling).
    #[test]
    fn refused_at_the_field() {
        for (op, want) in [
            (
                r#"{"op":"range.format","at":"A!A1","align":"middle"}"#,
                "invalid_operation@ops[0].align: \"middle\" is not one of general, left, center, right, fill, justify, center_continuous, distributed",
            ),
            (
                r#"{"op":"range.format","at":"A!A1","border":"thinner"}"#,
                "invalid_operation@ops[0].border: \"thinner\" is not one of none, thin,",
            ),
            (
                r#"{"op":"range.format","at":"A!A1","fill":"red"}"#,
                "invalid_operation@ops[0].fill: \"red\" is not a colour",
            ),
            (
                r#"{"op":"range.set_validation","at":"A!A1","type":"list","items":["a"],"error":{"style":"fatal"}}"#,
                "invalid_operation@ops[0].error.style: \"fatal\" is not one of stop, warning, information",
            ),
            (
                r#"{"op":"range.set_conditional_format","at":"A!A1","rules":[{"type":"dataBar"}]}"#,
                "invalid_operation@ops[0].rules[0].type: \"dataBar\" is not one of ",
            ),
            (
                r#"{"op":"range.set_conditional_format","at":"A!A1","rules":[{"type":"uniqueValues","dxf":{"color":"red"}}]}"#,
                "invalid_operation@ops[0].rules[0].dxf.color: \"red\" is not a colour",
            ),
        ] {
            let got = faults(op);
            assert!(got.len() == 1 && got[0].starts_with(want), "{op}: {got:?}");
        }
        let other_case = r#"{"op":"range.format","at":"A!A1","border":"Thin"}"#;
        assert_eq!(faults(other_case), Vec::<String>::new());
    }
}
