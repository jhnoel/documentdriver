use crate::*;
use gostd::Result;
use gostd::errorf;
use gostd::fmt::q;
use ooxml_xmlscan as xmlscan;
use xlsx_formula::{EditKind, RangeKind};

/// Table rewrites a table part (xml its whole text) on the edited sheet
/// for e: a row edit moves or grows table@ref, autoFilter@ref and
/// sortState@ref (and sortCondition@ref) (R9); a column edit that
/// crosses the table, a delete of its header row or of its last data
/// row, and a row delete that removes it whole are *Refused. A column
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
        EditKind::InsertCols => e.at > lo_col && e.at <= hi_col,
        EditKind::DeleteCols => e.at <= hi_col && end >= lo_col,
        EditKind::DeleteRows => {
            e.at <= lo_row && end >= lo_row
                || e.at <= hi_row && end > lo_row && e.at <= lo_row + 1 && end >= hi_row
        }
        EditKind::InsertRows => false,
    };
    let refused = || {
        Refused {
            construct: format!("a table on {}", e.sheet),
        }
        .into()
    };
    if cut {
        return Err(refused());
    }
    let mut edits = Vec::new();
    for a in &refs {
        if !matches!(xlsx_formula::parse_ref_body(a.value), Some((_, false))) {
            return Err(errorf!("table: invalid {} ref {}", a.element, q(a.value)));
        }
        let shifted = xlsx_formula::shift(a.value, &own, e)?;
        if shifted.contains("#REF!") {
            return Err(refused());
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
}
