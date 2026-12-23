use crate::*;
use gostd::Result;
use gostd::errorf;
use gostd::fmt::q;
use ooxml_xmlscan as xmlscan;
use xlsx_formula::{EditKind, RangeKind};

/// Table rewrites a table part (xml its whole text) on the edited sheet
/// for e: a row edit moves or grows table@ref, autoFilter@ref and
/// sortState@ref (and sortCondition@ref) (R9); a column edit that
/// crosses the table, a delete of its header row, of its totals row or
/// of its last data row (cutTableRows), and a row delete that removes it whole are *Refused. A column
/// edit wholly left of the table moves it; wholly right leaves it. The
/// output is xml itself when nothing changes. It reads the part with the
/// lexer conventions of the sheet code (no tree: the function is pure
/// over bytes) and copies every byte it does not rewrite.
pub fn table(xml: &str, e: &xlsx_formula::Edit) -> Result<String> {
    let own = xlsx_formula::Sheets {
        own: e.sheet.clone(),
        ..Default::default()
    };
    // Validate the edit even when no reference needs moving.
    xlsx_formula::shift("", &own, e)?;
    struct Ref<'a> {
        start: i64,
        end: i64,
        value: &'a str,
        element: &'a str,
    }
    let mut refs: Vec<Ref> = Vec::new();
    let mut stack: Vec<&str> = Vec::new();
    let (mut header, mut totals) = (1, 0);
    let mut i = 0;
    while i < xml.len() as i64 {
        let t = xmlscan::next(xml, i)?;
        i = t.end;
        if t.kind == xmlscan::Kind::EndTag {
            if stack.pop().is_none() {
                return Err(errorf!("table: unexpected end tag"));
            }
            continue;
        }
        if !t.is_element() {
            continue;
        }
        let name = t.local(xml);
        let wanted = match stack[..] {
            [] => name == "table",
            ["table"] => matches!(name, "autoFilter" | "sortState"),
            ["table", "autoFilter"] => name == "sortState",
            ["table", "sortState"] => matches!(name, "sortState" | "sortCondition"),
            ["table", .., "sortState"] => name == "sortCondition",
            _ => false,
        };
        if wanted && name == "table" {
            header = table_count(xml, t, "headerRowCount", 1);
            totals = table_count(xml, t, "totalsRowCount", 0);
        }
        if wanted && let Some(a) = xmlscan::find_attr(xml, t, "ref") {
            refs.push(Ref {
                start: a.value_start,
                end: a.value_end,
                value: a.raw(xml),
                element: name,
            });
        }
        if t.kind == xmlscan::Kind::StartTag {
            stack.push(name);
        }
    }
    if !stack.is_empty() {
        return Err(errorf!("table: unclosed tag"));
    }
    let first = match refs.first() {
        Some(first) if first.element == "table" => first,
        _ => return Err(errorf!("table: missing table ref")),
    };
    let r = match xlsx_formula::parse_ref_body(first.value) {
        Some((r, false)) if r.kind == RangeKind::Cells => r,
        _ => return Err(errorf!("table: invalid ref {}", q(first.value))),
    };
    let (lo_row, hi_row) = (r.from.row.min(r.to.row), r.from.row.max(r.to.row));
    let (lo_col, hi_col) = (r.from.col.min(r.to.col), r.from.col.max(r.to.col));
    let end = e.at + e.count - 1;
    let cut = match e.kind {
        EditKind::InsertCols => (e.at > lo_col && e.at <= hi_col).then_some(""),
        EditKind::DeleteCols => (e.at <= hi_col && end >= lo_col).then_some(""),
        EditKind::DeleteRows => cut_table_rows([lo_row, hi_row], [header, totals], [e.at, end]),
        EditKind::InsertRows => None,
    };
    let refused = |rows: &str| {
        Refused {
            construct: format!("{rows}a table on {}", e.sheet),
            ..Refused::default()
        }
        .into()
    };
    if let Some(rows) = cut {
        return Err(refused(rows));
    }
    let mut edits = Vec::new();
    for a in &refs {
        if !matches!(xlsx_formula::parse_ref_body(a.value), Some((_, false))) {
            return Err(errorf!("table: invalid {} ref {}", a.element, q(a.value)));
        }
        let shifted = xlsx_formula::shift(a.value, &own, e)?;
        if shifted.contains("#REF!") {
            return Err(refused(""));
        }
        if shifted != a.value {
            edits.push(xmlscan::Edit {
                start: a.start,
                end: a.end,
                text: shifted,
            });
        }
    }
    xmlscan::apply(xml, &mut edits)
}

/// tableCount returns a row count of a table's start tag t
/// (headerRowCount, totalsRowCount), def when it is absent or no count.
fn table_count(xml: &str, t: xmlscan::Token, name: &str, def: i64) -> i64 {
    xmlscan::find_attr(xml, t, name)
        .and_then(|a| xlsx_sml::parse_index(&xmlscan::decode_attr(a.raw(xml))))
        .unwrap_or(def)
}

/// cutTableRows names what deleting rows at to end takes that a table on
/// rows lo to hi cannot lose: a row of its header, a row of its totals, or
/// every data row between them (header and totals are its row counts); None
/// for nothing.
fn cut_table_rows(
    [lo, hi]: [i64; 2],
    [header, totals]: [i64; 2],
    [at, end]: [i64; 2],
) -> Option<&'static str> {
    let hits = |first: i64, last: i64| first <= last && at <= last && end >= first;
    let (first, last) = ((lo + header).min(hi + 1), (hi - totals).max(lo - 1));
    if hits(lo, first - 1) {
        return Some("the header row of ");
    }
    if hits(last + 1, hi) {
        return Some("the totals row of ");
    }
    (first <= last && at <= first && end >= last).then_some("the last data row of ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::tests::{edit, is_refused};
    use EditKind::*;

    #[test]
    fn tables() {
        let table_xml = |refs: [&str; 4]| {
            format!(
                r#"<x:table ref='{}'><x:autoFilter ref="{}"><x:sortState ref="{}"><x:sortCondition ref="{}"/></x:sortState></x:autoFilter><!-- <table ref="A1"/> --><ext><sortState ref="A1"/></ext></x:table>"#,
                refs[0], refs[1], refs[2], refs[3]
            )
        };
        let src = table_xml(["C3:E8", "C3:E8", "C4:E8", "D4:D8"]);
        for (name, e, want) in [
            (
                "grow",
                edit(InsertRows, 5, 2),
                table_xml(["C3:E10", "C3:E10", "C4:E10", "D4:D10"]),
            ),
            (
                "left",
                edit(InsertCols, 3, 1),
                table_xml(["D3:F8", "D3:F8", "D4:F8", "E4:E8"]),
            ),
            ("right", edit(DeleteCols, 6, 1), src.clone()),
        ] {
            assert_eq!(table(&src, &e).unwrap(), want, "{name}");
        }
        for e in [
            edit(DeleteCols, 2, 2),
            edit(DeleteRows, 3, 1),
            edit(DeleteRows, 4, 5),
            edit(InsertCols, 4, 1),
        ] {
            assert!(is_refused(table(&src, &e)), "{e:?}");
        }
    }

    // What a row delete may take from a table on A20:B24 depends on its
    // header and totals row counts.
    #[test]
    fn row_counts() {
        for (counts, at, count, want) in [
            (r#" totalsRowCount="1""#, 24, 1, "totals"),
            (r#" totalsRowCount="1""#, 21, 3, "last data"),
            (r#" totalsRowCount="1""#, 23, 1, "A20:B23"),
            (r#" totalsRowCount="0""#, 24, 1, "A20:B23"),
            (r#" headerRowCount="0""#, 20, 1, "A20:B23"),
            (r#" headerRowCount="0""#, 20, 5, "last data"),
            (
                r#" headerRowCount="0" totalsRowCount="1""#,
                20,
                4,
                "last data",
            ),
            ("", 20, 1, "header"),
            ("", 21, 4, "last data"),
            ("", 21, 3, "A20:B21"),
            ("", 10, 2, "A18:B22"),
            (
                r#" headerRowCount="999999999" totalsRowCount="999999999""#,
                10,
                2,
                "A18:B22",
            ),
        ] {
            let xml = |ref_: &str| format!(r#"<table ref="{ref_}"{counts}/>"#);
            let got = table(&xml("A20:B24"), &edit(DeleteRows, at, count));
            if !want.contains(':') {
                let err = got.unwrap_err().to_string();
                let rows = format!("the {want} row of a table on Budget");
                assert!(err.contains(&rows), "{counts} delete {at}+{count}: {err}");
            } else {
                assert_eq!(got.unwrap(), xml(want), "{counts} delete {at}+{count}");
            }
        }
    }
}
