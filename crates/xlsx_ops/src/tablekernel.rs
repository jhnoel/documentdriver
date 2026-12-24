use crate::*;
use gostd::bail;
use gostd::fmt::q;
use ooxml_splice::Writer;
use ooxml_xmlscan::{self as xmlscan, Kind, Token};
use std::collections::{BTreeMap, HashMap};

// The table kernels (table.add and table.delete): strings and values
// in, strings out. The markup is the form Excel writes for a new table
// (corpus: apache-poi WithTable.xlsx and calamine temperature-table.xlsx
// for a table with a header row, apache-poi SingleCellTable.xlsx and
// 56170.xlsx for one without): no xr:uid, totalsRowShown="0", a
// table-wide autoFilter only when the table has a header row (the
// filter's buttons sit in it), and the table style with Excel's default
// stripes.

/// TableSpec is a new table as TableXML writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TableSpec {
    /// NS is the main namespace of the part (the sheet's).
    pub ns: String,
    /// ID is table@id, unique among the workbook's tables.
    pub id: i64,
    /// Name is both name and displayName.
    pub name: String,
    /// Box is the table's range, header row included.
    pub box_: xlsx_sheet::SheetBox,
    /// Header says the first row is the header row; without it the part
    /// says headerRowCount="0".
    pub header: bool,
    /// Columns are the tableColumn names as stored (ColumnName).
    pub columns: Vec<String>,
    /// Style is tableStyleInfo@name; "" writes no name (a table without
    /// a style).
    pub style: String,
}

/// tableXMLDecl is the declaration Excel writes on a table part.
pub(crate) const TABLE_XML_DECL: &str =
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// TableXML returns the text of a new table part for t. The error is a
/// name or column the writer cannot carry (not XML characters), or a
/// column count that is not the range's width.
pub fn table_xml(t: &TableSpec) -> gostd::Result<String> {
    let b = t.box_;
    let width = b.c2 - b.c1 + 1;
    if t.columns.len() as i64 != width {
        bail!(
            "table: {} column names for {width} columns",
            t.columns.len()
        );
    }
    let mut ref_ = xlsx_model::cell_key(b.r1, b.c1);
    if b.r1 != b.r2 || b.c1 != b.c2 {
        ref_.push(':');
        xlsx_model::append_cell_key(&mut ref_, b.r2, b.c2);
    }
    let mut w = Writer::default();
    w.start("table");
    w.attr("xmlns", &t.ns);
    w.attr("id", &t.id.to_string());
    w.attr("name", &t.name);
    w.attr("displayName", &t.name);
    w.attr("ref", &ref_);
    if !t.header {
        w.attr("headerRowCount", "0");
    }
    w.attr("totalsRowShown", "0");
    if t.header {
        w.start("autoFilter");
        w.attr("ref", &ref_);
        w.end();
    }
    w.start("tableColumns");
    w.attr("count", &t.columns.len().to_string());
    for (i, c) in t.columns.iter().enumerate() {
        w.start("tableColumn");
        w.attr("id", &(i + 1).to_string());
        w.attr("name", c);
        w.end();
    }
    w.end();
    w.start("tableStyleInfo");
    if !t.style.is_empty() {
        w.attr("name", &t.style);
    }
    w.attr("showFirstColumn", "0");
    w.attr("showLastColumn", "0");
    w.attr("showRowStripes", "1");
    w.attr("showColumnStripes", "0");
    w.end();
    w.end();
    Ok(TABLE_XML_DECL.to_string() + &w.string()?)
}

/// ColumnName returns the tableColumn@name Excel stores for a header
/// cell's text: the SpreadsheetML escape of the text (sml.EscapeX: a
/// control character other than tab and line feed as _xHHHH_, a literal
/// escape's "_" as _x005F_), with a line feed and a tab, which EscapeX
/// keeps, written as _x000a_ and _x0009_: the lower-case form Excel
/// writes for a header with a line break (corpus: "Handle_x000a_Bars"),
/// since an attribute value cannot carry them through XML's whitespace
/// normalisation.
pub fn column_name(text: &str) -> String {
    let s = xlsx_sml::escape_x(text);
    if !s.contains(['\n', '\t']) {
        return s;
    }
    s.replace('\n', "_x000a_").replace('\t', "_x0009_")
}

/// GeneratedColumns returns the column names Excel gives a table without
/// a header row: Column1 to Columnn (an English Excel; corpus
/// SingleCellTable.xlsx).
pub fn generated_columns(n: i64) -> Vec<String> {
    (1..=n).map(|i| format!("Column{i}")).collect()
}

/// given_columns are the names a plan gives the n columns of a table without
/// a header row, as Excel stores them; a name is taken as read shows it. The
/// error is a message and its detail: names that are not one a column, an
/// empty one, or one twice, ignoring case.
pub(crate) fn given_columns(names: &[String], n: i64) -> Result<Vec<String>, (String, String)> {
    if names.len() as i64 != n {
        let msg = format!(
            "the table has {n} columns, and columns names {}",
            names.len()
        );
        return Err((msg, format!("{n} columns")));
    }
    let mut seen = std::collections::HashSet::new();
    for name in names {
        if name.is_empty() || !seen.insert(casefold::simple(name)) {
            let msg = "column names are not empty and unique, ignoring case".to_string();
            return Err((msg, format!("columns {name}")));
        }
    }
    Ok((names.iter())
        .map(|name| column_name(&xlsx_sml::unescape_x(name)))
        .collect())
}

/// HeaderCell is one header cell as table.add reads it: its column, and
/// its text when it holds text (OK false for an empty cell, a number, a
/// boolean, an error or a formula, Kind saying which).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeaderCell {
    pub col: i64,
    pub text: String,
    pub ok: bool,
    pub kind: String,
}

/// CheckHeaders checks the header cells of a new table on sheetName, row
/// row, columns c1..c2 (cells by column; a missing column is an empty
/// cell): each must hold text that is not empty, and no two the same
/// ignoring case (Excel's rule for column names). It returns the column
/// names (ColumnName of each text), or a Rejection (operation_failed at
/// at, detail "header Budget!B1") naming the first cell at fault.
pub fn check_headers(
    sheet_name: &str,
    row: i64,
    c1: i64,
    c2: i64,
    cells: &BTreeMap<i64, HeaderCell>,
) -> gostd::Result<Vec<String>> {
    let mut names = Vec::with_capacity((c2 - c1 + 1).max(0) as usize);
    let mut seen: HashMap<String, i64> = HashMap::new();
    for c in c1..=c2 {
        let refused =
            |why: String| Err(header_refusal(&xlsx_model::cell(sheet_name, row, c), &why).into());
        let h = match cells.get(&c) {
            Some(h) if h.kind != "empty" => h,
            _ => return refused("is empty; a header cell holds the column's name".into()),
        };
        if !h.ok {
            return refused(format!(
                "holds {}, not text; a header cell holds the column's name as text",
                h.kind
            ));
        }
        if h.text.is_empty() {
            return refused("holds empty text; a header cell holds the column's name".into());
        }
        if let Some(prev) = seen.insert(casefold::simple(&h.text), c) {
            let prev = xlsx_model::cell(sheet_name, row, prev);
            return refused(format!(
                "repeats the column name of {prev} (column names are unique, ignoring case)"
            ));
        }
        names.push(column_name(&h.text));
    }
    Ok(names)
}

/// headerRefusal is the operation_failed at at for header cell at.
pub(crate) fn header_refusal(at: &str, why: &str) -> Rejection {
    Rejection {
        detail: format!("header {at}"),
        ..refuse(
            cli::CODE_OPERATION_FAILED,
            "at",
            format!("the header cell {at} {why}"),
        )
    }
}

/// TablePartsAdd returns the sheet's tableParts element (xml as
/// Sheet.Element gives it, "" when there is none) with a tablePart for
/// relationship rid appended and its count set to the number of parts.
/// p is the worksheet's prefix for the main namespace ("" or "x:"); root
/// the worksheet's start tag, whose relationships prefix the new
/// tablePart uses (one is declared on it when neither root nor the
/// element binds one).
pub fn table_parts_add(xml: &str, p: &str, root: &str, rid: &str) -> gostd::Result<String> {
    let (rel_prefix, rel_ns) = rel_prefix(&[root, xml]);
    let child = |w: &mut Writer| {
        w.start(&format!("{p}tablePart"));
        if rel_prefix.is_empty() {
            w.attr("xmlns:r", &rel_ns);
            w.attr("r:id", rid);
        } else {
            w.attr(&format!("{rel_prefix}:id"), rid);
        }
        w.end();
    };
    let mut w = Writer::default();
    if xml.is_empty() {
        w.start(&format!("{p}tableParts"));
        w.attr("count", "1");
        child(&mut w);
        w.end();
        return w.string();
    }
    let l = read_table_parts(xml)?;
    if l.root.kind == Kind::EmptyTag {
        // <tableParts count="0"/> becomes a start and an end tag, its
        // other attributes kept.
        w.start(l.root.name(xml));
        for a in xmlscan::attrs(xml, l.root).filter(|a| a.name(xml) != "count") {
            w.attr(a.name(xml), &xmlscan::decode_attr(a.raw(xml)));
        }
        w.attr("count", "1");
        child(&mut w);
        w.end();
        return Ok(w.string()? + &xml[l.root.end as usize..]);
    }
    child(&mut w);
    let (before, after) = xml.split_at(l.content_end as usize);
    set_table_parts_count(
        &[before, &w.string()?, after].concat(),
        l.rids.len() as i64 + 1,
    )
}

/// TablePartsRemove returns the sheet's tableParts element xml without
/// the tablePart for relationship rid, its count set to what is left,
/// or "" when none is; None when no tablePart names rid.
pub fn table_parts_remove(xml: &str, rid: &str) -> gostd::Result<Option<String>> {
    let l = read_table_parts(xml)?;
    let Some(i) = l.rids.iter().position(|r| r == rid) else {
        return Ok(None);
    };
    if l.rids.len() == 1 {
        return Ok(Some(String::new()));
    }
    let [start, end] = l.spans[i];
    let left = [&xml[..start as usize], &xml[end as usize..]].concat();
    set_table_parts_count(&left, l.rids.len() as i64 - 1).map(Some)
}

/// tablePartsList is a tableParts element read: its start tag, where its
/// content ends, and each tablePart's relationship id and span.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TablePartsList {
    pub(crate) root: Token,
    pub(crate) content_end: i64,
    pub(crate) rids: Vec<String>,
    pub(crate) spans: Vec<[i64; 2]>,
}

/// readTableParts reads xml, one tableParts element (any prefix). A
/// child other than tablePart, a tablePart without a prefixed id
/// attribute, or bytes xmlscan cannot lex is an error.
pub(crate) fn read_table_parts(xml: &str) -> gostd::Result<TablePartsList> {
    let root = xmlscan::next(xml, 0)?;
    if !root.is_element() || root.local(xml) != "tableParts" {
        bail!("table: not a tableParts element");
    }
    let mut l = TablePartsList {
        root,
        content_end: root.end,
        ..Default::default()
    };
    if root.kind == Kind::EmptyTag {
        return Ok(l);
    }
    let mut i = root.end;
    while (i as usize) < xml.len() {
        let t = xmlscan::next(xml, i)?;
        match t.kind {
            Kind::EndTag => {
                l.content_end = t.start;
                return Ok(l);
            }
            Kind::StartTag | Kind::EmptyTag => {
                if t.local(xml) != "tablePart" {
                    bail!("table: unexpected tableParts child {}", q(t.name(xml)));
                }
                let end = if t.kind == Kind::StartTag {
                    xmlscan::element_end(xml, t)?.1
                } else {
                    t.end
                };
                let rid = xmlscan::attrs(xml, t)
                    .filter(|a| a.name(xml).ends_with(":id"))
                    .last();
                let rid = rid.map(|a| a.value(xml).into_owned()).unwrap_or_default();
                if rid.is_empty() {
                    bail!("table: a tablePart without a relationship id");
                }
                l.rids.push(rid);
                l.spans.push([t.start, end]);
                i = end;
            }
            _ => i = t.end,
        }
    }
    bail!("table: unclosed tableParts element")
}

/// setTablePartsCount sets tableParts@count of xml to n (adding it when
/// absent).
pub(crate) fn set_table_parts_count(xml: &str, n: i64) -> gostd::Result<String> {
    let root = xmlscan::next(xml, 0)?;
    let count = xmlscan::AttrEdit {
        name: "count".into(),
        value: n.to_string(),
        remove: false,
    };
    Ok(xmlscan::edit_tag(xml, root, &[count])? + &xml[root.end as usize..])
}

/// ReadsTable reports whether formula src (as stored, no "=") refers to
/// table name (ignoring case): a structured reference to it (T[Qty],
/// T[#All], T[[#This Row],[Qty]]) or the name alone (T, a whole-table
/// reference). A reference into another workbook ("[1]!T[Qty]") is not
/// to it. inside says the formula is in the table itself, where a
/// structured reference without a table name ([@Qty]) is to it too.
pub fn reads_table(src: &str, name: &str, inside: bool) -> bool {
    if !inside && !casefold::simple(src).contains(&casefold::simple(name)) {
        return false;
    }
    xlsx_formula::lex(src).iter().any(|t| {
        let text = match t.kind {
            xlsx_formula::Kind::StructRef => match t.text.split('[').next() {
                None | Some("") => return inside,
                Some(table) => table,
            },
            xlsx_formula::Kind::Name => t.text,
            _ => return false,
        };
        xlsx_formula::split_qualified(text)
            .is_some_and(|(pre, rest)| !pre.has_book && gostd::strings::equal_fold(rest, name))
    })
}

/// emptyTableParts returns base, a sheet's tableParts element as it was
/// before the plan (None when there was none), when it holds no tablePart
/// (closedxml writes <x:tableParts count="0" />), else "": what is left
/// when the last table of the sheet is deleted.
pub(crate) fn empty_table_parts(base: Option<String>) -> String {
    base.filter(|b| read_table_parts(b).is_ok_and(|l| l.rids.is_empty()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = r#"<worksheet xmlns="m" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#;

    /// Header text becomes the name Excel stores: a line break as _x000a_
    /// (corpus "Handle_x000a_Bars"), a literal escape's "_" as _x005F_,
    /// other text as it is.
    #[test]
    fn column_names() {
        for (text, want) in [
            ("Region", "Region"),
            ("Handle\nBars", "Handle_x000a_Bars"),
            ("a\tb\r\nc", "a_x0009_b_x000D__x000a_c"),
            ("_x0041_", "_x005F_x0041_"),
            ("Price [$]", "Price [$]"),
            ("Q1 & \"Q2\" <", "Q1 & \"Q2\" <"),
        ] {
            assert_eq!(column_name(text), want);
        }
    }

    #[test]
    fn headers_checked() {
        let text = |col, s: &str| {
            (
                col,
                HeaderCell {
                    col,
                    text: s.into(),
                    ok: true,
                    kind: String::new(),
                },
            )
        };
        let kind = |col, s: &str| {
            (
                col,
                HeaderCell {
                    col,
                    kind: s.into(),
                    ..Default::default()
                },
            )
        };
        let check = |cells: Vec<(i64, HeaderCell)>| {
            check_headers("Budget", 1, 1, 2, &cells.into_iter().collect()).map_err(|e| {
                e.with_as(|r: &Rejection| (r.msg.clone(), r.detail.clone()))
                    .unwrap()
            })
        };
        assert_eq!(
            check(vec![text(1, "A"), text(2, "b\nc")]),
            Ok(vec!["A".into(), "b_x000a_c".into()])
        );
        for (cells, why) in [
            (
                vec![text(1, "A")],
                "is empty; a header cell holds the column's name",
            ),
            (
                vec![text(1, "A"), kind(2, "empty")],
                "is empty; a header cell holds the column's name",
            ),
            (
                vec![text(1, "A"), kind(2, "a number")],
                "holds a number, not text; a header cell holds the column's name as text",
            ),
            (
                vec![text(1, "A"), text(2, "")],
                "holds empty text; a header cell holds the column's name",
            ),
            (
                vec![text(1, "A"), text(2, "a")],
                "repeats the column name of Budget!A1 (column names are unique, ignoring case)",
            ),
        ] {
            assert_eq!(
                check(cells),
                Err((
                    format!("the header cell Budget!B1 {why}"),
                    "header Budget!B1".into()
                ))
            );
        }
    }

    #[test]
    fn table_part_text() {
        let box_ = xlsx_sheet::SheetBox {
            r1: 1,
            c1: 1,
            r2: 3,
            c2: 2,
        };
        let t = TableSpec {
            ns: "m".into(),
            id: 4,
            name: "T".into(),
            box_,
            header: true,
            columns: vec!["a".into(), "b".into()],
            style: "S".into(),
        };
        assert_eq!(
            table_xml(&t).unwrap(),
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<table xmlns=\"m\" id=\"4\" name=\"T\" displayName=\"T\" ref=\"A1:B3\" totalsRowShown=\"0\"><autoFilter ref=\"A1:B3\"/><tableColumns count=\"2\"><tableColumn id=\"1\" name=\"a\"/><tableColumn id=\"2\" name=\"b\"/></tableColumns><tableStyleInfo name=\"S\" showFirstColumn=\"0\" showLastColumn=\"0\" showRowStripes=\"1\" showColumnStripes=\"0\"/></table>"
        );
        let err = table_xml(&TableSpec {
            columns: generated_columns(3),
            ..t
        })
        .unwrap_err();
        assert_eq!(err.to_string(), "table: 3 column names for 2 columns");
    }

    /// A new element, one appended to (prefixed sheet, count updated), an
    /// empty element opened, and a root without a relationships prefix (one
    /// declared on the tablePart).
    #[test]
    fn parts_added() {
        for (xml, p, root, want) in [
            (
                "",
                "",
                ROOT,
                r#"<tableParts count="1"><tablePart r:id="rId3"/></tableParts>"#,
            ),
            (
                r#"<x:tableParts count="1"><x:tablePart r:id="rId1"/></x:tableParts>"#,
                "x:",
                ROOT,
                r#"<x:tableParts count="2"><x:tablePart r:id="rId1"/><x:tablePart r:id="rId3"/></x:tableParts>"#,
            ),
            (
                r#"<tableParts count="0"/>"#,
                "",
                ROOT,
                r#"<tableParts count="1"><tablePart r:id="rId3"/></tableParts>"#,
            ),
            (
                r#"<tableParts><tablePart r:id="rId1"/></tableParts>"#,
                "",
                r#"<worksheet xmlns="m">"#,
                r#"<tableParts count="2"><tablePart r:id="rId1"/><tablePart xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId3"/></tableParts>"#,
            ),
        ] {
            assert_eq!(table_parts_add(xml, p, root, "rId3").unwrap(), want);
        }
        let err =
            table_parts_add("<tableParts><other/></tableParts>", "", ROOT, "rId3").unwrap_err();
        assert_eq!(
            err.to_string(),
            r#"table: unexpected tableParts child "other""#
        );
    }

    /// The tablePart goes with its count updated; the last one takes the
    /// element; an id not there changes nothing.
    #[test]
    fn parts_removed() {
        let two = r#"<tableParts count="2"><tablePart r:id="rId1"/> <tablePart r:id="rId2"/></tableParts>"#;
        let want = r#"<tableParts count="1"> <tablePart r:id="rId2"/></tableParts>"#;
        assert_eq!(
            table_parts_remove(two, "rId1").unwrap().as_deref(),
            Some(want)
        );
        assert_eq!(
            table_parts_remove(want, "rId2").unwrap().as_deref(),
            Some("")
        );
        assert_eq!(table_parts_remove(two, "rId9").unwrap(), None);
    }

    /// Structured references and the bare name read the table, ignoring
    /// case; another workbook's, a longer name, a string and a nameless
    /// reference outside the table do not.
    #[test]
    fn formulas_reading_a_table() {
        for (f, inside, want) in [
            ("SUM(Sales[Amount])", false, true),
            ("SUM(sales[#All])", false, true),
            ("Sales[[#This Row],[Qty]]*2", false, true),
            ("ROWS(Sales)", false, true),
            ("SUM(Sales2[Amount])", false, false),
            ("SUM([1]!Sales[Amount])", false, false),
            (r#""Sales[Amount]""#, false, false),
            ("[@Qty]*2", false, false),
            ("[@Qty]*2", true, true),
            ("A1+Sales_Tax", false, false),
        ] {
            assert_eq!(reads_table(f, "Sales", inside), want, "{f} inside {inside}");
        }
    }
}
