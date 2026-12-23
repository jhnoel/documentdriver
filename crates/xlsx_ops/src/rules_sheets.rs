use crate::*;
use gostd::strings::equal_fold;

const NAME_RULE: &str = "a sheet name is 1 to 31 characters, none of : \\ / ? * [ ], does not start or end with an apostrophe, and is not History";

const ALIAS_RULE: &str = "as must match [A-Za-z_][A-Za-z0-9_]*";

const PLACE_RULE: &str = "to and position go together";

/// bad_alias reports whether an `as` is given and not a valid alias.
fn bad_alias(as_: &Option<String>) -> bool {
    as_.as_ref().is_some_and(|a| !cli::valid_alias(a))
}

/// sheet.add's rules.
pub(crate) fn sheet_add_rules() -> Vec<Rule> {
    vec![
        rule(
            NAME_RULE,
            "name",
            |o: &SheetAdd| !sheet_name_problem(&o.name).is_empty(),
            r#"{"op":"sheet.add","name":"Q1/Q2"}"#,
        ),
        rule(
            ALIAS_RULE,
            "as",
            |o: &SheetAdd| bad_alias(&o.as_),
            r#"{"op":"sheet.add","name":"New","as":"1x"}"#,
        ),
        rule(
            PLACE_RULE,
            "position",
            |o: &SheetAdd| o.to.is_none() != o.position.is_none(),
            r#"{"op":"sheet.add","name":"New","position":"after"}"#,
        ),
    ]
}

/// sheet.rename's rules.
pub(crate) fn sheet_rename_rules() -> Vec<Rule> {
    vec![rule(
        NAME_RULE,
        "name",
        |o: &SheetRename| !sheet_name_problem(&o.name).is_empty(),
        r#"{"op":"sheet.rename","at":"sheet:Budget","name":""}"#,
    )]
}

/// renameAdjusts is what sheet.rename rewrites; renameRefuses what it
/// refuses (operation_failed, detail the construct).
pub(crate) static RENAME_ADJUSTS: &[&str] = &[
    "cell formulas on every sheet",
    "defined names",
    "conditional formatting and data validation formulas",
    "hyperlink locations, a drawing hyperlink's included",
    "table calculated-column and totals-row formulas",
    "extension-list formulas (x14 conditional formatting, data validation, sparklines)",
];

pub(crate) static RENAME_REFUSES: &[Refusal] = &[
    no("a name another sheet has, ignoring case").at("name"),
    no("a chart or chartEx whose series reference the sheet (c:f, cx:f)").detail("the part"),
    no("a pivot cache whose worksheet source names the sheet").detail("the part"),
    no("a reference to the sheet from another workbook (external link)").detail("the part"),
    no("a drawing shape whose text link names the sheet").detail("the part"),
    no("a form control (ctrlProp or legacy VML) whose formulas name the sheet").detail("the part"),
    no("a formula or drawing hyperlink naming the sheet that does not lex cleanly").unreadable().detail("where it is"),
    no("a table, a relationships part or another part that cannot be read (what names the sheet could go unseen)").unreadable().detail("what cannot be read"),
];

/// sheet.duplicate's rules.
pub(crate) fn sheet_duplicate_rules() -> Vec<Rule> {
    vec![
        rule(
            NAME_RULE,
            "name",
            |o: &SheetDuplicate| !sheet_name_problem(&o.name).is_empty(),
            r#"{"op":"sheet.duplicate","at":"sheet:Budget","name":"Q1/Q2"}"#,
        ),
        rule(
            ALIAS_RULE,
            "as",
            |o: &SheetDuplicate| bad_alias(&o.as_),
            r#"{"op":"sheet.duplicate","at":"sheet:Budget","name":"Copy","as":"1x"}"#,
        ),
        rule(
            PLACE_RULE,
            "position",
            |o: &SheetDuplicate| o.to.is_none() != o.position.is_none(),
            r#"{"op":"sheet.duplicate","at":"sheet:Budget","name":"Copy","position":"after"}"#,
        ),
    ]
}

/// duplicateRefuses is what sheet.duplicate refuses (operation_failed
/// at at, detail the construct, unless said).
pub(crate) static DUPLICATE_REFUSES: &[Refusal] = &[
    no("a name another sheet has, ignoring case").at("name"),
    no("a to naming no sheet").code(cli::CODE_NOT_FOUND).at("to"),
    no("a sheet that is not a worksheet (chartsheet, dialog or macro sheet)").detail("what it is"),
    no("a workbook with a VBA project").detail("what was found"),
    no("a sheet holding any part but printer settings and tables (a drawing or chart, a background picture, an OLE object, comments or VML drawing, pivot table or control)").detail("the part's kind"),
    no("a table linked to a query or an XML map").detail("the table"),
    no("a formula that would be longer than 8192 characters with the copied table's name").detail("the formula"),
    no("a formula that names a table of the sheet but does not lex cleanly").unreadable().detail("the formula"),
    no("a hyperlink stored as a relationship to a part of the package").detail("what was found"),
    no("a sheet-scoped name whose formula names the sheet but does not lex cleanly").unreadable().detail("the name"),
    no("markup or a relationships part that cannot be read").unreadable().detail("what cannot be read"),
    CONTENT_TYPES,
];

/// sheetNameProblem says what is wrong with a sheet name, "" when nothing
/// (Excel's rules; the integrity check's sheet.name-* kinds).
pub(crate) fn sheet_name_problem(name: &str) -> &'static str {
    match name.encode_utf16().count() {
        0 => return "empty",
        1..=31 => {}
        _ => return "longer than 31 characters",
    }
    if name.contains([':', '\\', '/', '?', '*', '[', ']']) {
        return "holds one of : \\ / ? * [ ]";
    }
    if name.starts_with('\'') || name.ends_with('\'') {
        return "starts or ends with an apostrophe";
    }
    if equal_fold(name, "History") {
        return "History is reserved";
    }
    if name.chars().any(|r| r < ' ') {
        return "holds a control character";
    }
    if name.contains(['\u{FFFE}', '\u{FFFF}']) {
        return "holds a character XML does not allow";
    }
    ""
}

/// sheet.set's rules (designer-owned).
pub(crate) fn sheet_set_rules() -> Vec<Rule> {
    vec![
        rule(
            "give state or freeze",
            "",
            |o: &SheetSet| o.state.is_none() && o.freeze.is_none(),
            r#"{"op":"sheet.set","at":"sheet:Budget"}"#,
        ),
        rule(
            "freeze must be a cell such as B2, without a sheet or $",
            "freeze",
            |o: &SheetSet| {
                o.freeze.as_ref().is_some_and(|f| {
                    xlsx_formula::parse_cell(f).is_none_or(|c| c.row_abs || c.col_abs)
                })
            },
            r#"{"op":"sheet.set","at":"sheet:Budget","freeze":"Budget!B2"}"#,
        ),
    ]
}

/// refusal_at is the Rejection of a sheet operation's at: code, message
/// and detail.
pub(crate) fn refusal_at(
    code: &str,
    msg: impl Into<String>,
    detail: impl Into<String>,
) -> gostd::Error {
    Rejection {
        code: code.into(),
        field: "at".into(),
        msg: msg.into(),
        detail: detail.into(),
        ..Rejection::default()
    }
    .into()
}

/// sheet.reorder's rules (designer-owned): the decoder checks the
/// addresses and position; the rest needs the workbook.
pub(crate) fn sheet_reorder_rules() -> Vec<Rule> {
    Vec::new()
}

/// sheet.delete's rules: at is the only field, so there are no
/// document-independent ones.
pub(crate) fn sheet_delete_rules() -> Vec<Rule> {
    Vec::new()
}

/// deleteAdjusts is what sheet.delete rewrites or removes;
/// deleteRefuses what it refuses (operation_failed, detail the
/// construct).
pub(crate) static DELETE_ADJUSTS: &[&str] = &[
    "references to the sheet in cell formulas on other sheets (#REF!)",
    "references to its tables (#REF!)",
    "3-D spans with the sheet at an end (narrowed)",
    "defined names (#REF!; the sheet's own names are deleted)",
    "conditional formatting and data validation formulas",
    "the active tab",
    "the sheet's drawings, charts, images, comments and tables",
];

pub(crate) static DELETE_REFUSES: &[Refusal] = &[
    no("the only sheet, or the last visible sheet"),
    no("a workbook with a VBA project").detail("what was found"),
    no("a sheet holding a pivot table, slicer, timeline or other unmodelled part").detail("the part"),
    no("a chart or chartEx on another sheet whose series reference the sheet (c:f, cx:f)").detail("the part"),
    no("another table's calculated-column or totals-row formula that reads the sheet or its tables").detail("the table"),
    no("a pivot cache whose source is the sheet or one of its tables").detail("the part"),
    no("slicer or timeline caches, when the sheet has tables").detail("what was found"),
    no("an extension list on another sheet that names the sheet (x14 formats, sparklines)").detail("that sheet"),
    no("a function qualified by the sheet's name, or a reference whose rewrite would not be a valid formula (an intersection with the sheet's range)").detail("such as a reference (why)"),
    no("a table, a relationships part or another part that cannot be read (what reads the sheet could go unseen)").unreadable().detail("what cannot be read"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_names() {
        let (long, wide) = ("a".repeat(32), "😀".repeat(16));
        for (name, want) in [
            ("Budget", ""),
            ("O'Neil", ""),
            (&long[1..], ""),
            ("", "empty"),
            (&long, "longer than 31 characters"),
            (&wide, "longer than 31 characters"),
            ("a/b", "holds one of : \\ / ? * [ ]"),
            ("'a", "starts or ends with an apostrophe"),
            ("a'", "starts or ends with an apostrophe"),
            ("hiSTory", "History is reserved"),
            ("a\tb", "holds a control character"),
        ] {
            assert_eq!(sheet_name_problem(name), want, "{name:?}");
        }
    }
}
