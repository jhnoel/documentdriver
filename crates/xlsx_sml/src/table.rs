use crate::*;
use gostd::bail;
use gostd::fmt::q;
use ooxml_tree::Node;

/// Table is a table part's facts (a ListObject).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Table {
    /// Name is table@displayName, the name formulas and table: addresses
    /// use; table@name when displayName is absent.
    pub name: String,
    /// Ref is table@ref, normalised: From top-left, To bottom-right, no
    /// "$" flags, Single for one cell (header and totals rows included).
    pub ref_: xlsx_formula::Range,
    /// HeaderRows is table@headerRowCount (default 1); TotalsRows
    /// table@totalsRowCount (default 0). A value that is not ParseIndex
    /// keeps the default. totalsRowShown does not count.
    pub header_rows: i64,
    pub totals_rows: i64,
    /// Columns are tableColumns/tableColumn@name in order (never nil).
    pub columns: Vec<String>,
    /// Style is tableStyleInfo@name ("" for none).
    pub style: String,
}

/// ParseTable reads the root of a parsed table part. It fails when root
/// is not <table> in a main namespace or its ref is not an A1 cell or
/// area.
pub fn parse_table(root: impl Into<Option<Node>>) -> std::result::Result<Table, gostd::Error> {
    let root = match root.into() {
        Some(root) if is_main(root.space()) && root.local() == "table" => root,
        _ => bail!("table: the part has no table root"),
    };
    let mut t = Table {
        header_rows: 1,
        ..Default::default()
    };
    if let Some(v) = root.attr("displayName").or_else(|| root.attr("name")) {
        t.name = v.into_owned();
    }
    let ref_ = root.attr("ref").unwrap_or_default();
    let Some(r) = xlsx_formula::parse_area(&ref_) else {
        bail!("table: ref {} does not parse", q(&ref_))
    };
    t.ref_ = r;
    if let Some(n) = root.attr("headerRowCount").and_then(|v| parse_index(&v)) {
        t.header_rows = n;
    }
    if let Some(n) = root.attr("totalsRowCount").and_then(|v| parse_index(&v)) {
        t.totals_rows = n;
    }
    let ns = root.space();
    if let Some(cols) = root.child(ns, "tableColumns") {
        for e in cols.elements_seq().filter(|e| e.is(ns, "tableColumn")) {
            if let Some(name) = e.attr("name") {
                t.columns.push(name.into_owned());
            }
        }
    }
    if let Some(name) = root
        .child(ns, "tableStyleInfo")
        .and_then(|si| si.attr("name"))
    {
        t.style = name.into_owned();
    }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_formula::{FormulaCell, Range, RangeKind};

    fn parse(s: &str) -> Node {
        ooxml_tree::parse(s.as_bytes()).unwrap().root().unwrap()
    }

    #[test]
    fn table_facts() {
        let tbl = parse_table(parse(&format!(
            r#"<table xmlns="{NS_MAIN}" name="T1" displayName="Sales" ref=" C5:A1 " headerRowCount="2" totalsRowCount="1"><tableColumns count="2"><tableColumn id="1" name="Q"/><tableColumn id="2"/><other name="x"/><tableColumn id="3" name="R"/></tableColumns><tableStyleInfo name="TableStyleLight1"/></table>"#
        )))
        .unwrap();
        let want = Table {
            name: "Sales".into(),
            ref_: Range {
                kind: RangeKind::Cells,
                from: FormulaCell {
                    row: 1,
                    col: 1,
                    ..Default::default()
                },
                to: FormulaCell {
                    row: 5,
                    col: 3,
                    ..Default::default()
                },
                ..Default::default()
            },
            header_rows: 2,
            totals_rows: 1,
            style: "TableStyleLight1".into(),
            columns: vec!["Q".into(), "R".into()],
        };
        assert_eq!(tbl, want);
        let tbl = parse_table(parse(&format!(
            r#"<table xmlns="{NS_STRICT}" name="T1" ref="$B$2" headerRowCount="-1"/>"#
        )))
        .unwrap();
        assert!(
            tbl.name == "T1" && tbl.ref_.single && tbl.header_rows == 1,
            "fallbacks: {tbl:?}"
        );
        for bad in [
            r#"<table ref="A1"/>"#.to_string(),
            format!(r#"<x xmlns="{NS_MAIN}" ref="A1"/>"#),
            format!(r#"<table xmlns="{NS_MAIN}" ref="A:A"/>"#),
            format!(r#"<table xmlns="{NS_MAIN}"/>"#),
        ] {
            assert!(parse_table(parse(&bad)).is_err(), "{bad}");
        }
        assert!(parse_table(None).is_err());
    }
}
