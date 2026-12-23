//! The tables of a copied sheet: each gets a part of its own with a new id
//! and name, and what the copy says of a table of its sheet is said of the
//! copied one.
use crate::*;
use casefold::simple;
use gostd::Result;
use ooxml_tree::{Kind, ScanNode, ScanVisitor};
use ooxml_xmlscan::{AttrEdit, Edit, escape_text};
use std::collections::{HashMap, HashSet};
use xlsx_model::MAX_FORMULA;

/// Renames are the tables of a sheet by name, in one case, with the name of
/// each one's copy.
pub(crate) type Renames = HashMap<String, String>;

/// The elements that hold a formula: a cell's, a rule's of a conditional
/// format (f in the extension's), a validation's, and a table column's.
const FORMULA_ELEMENTS: [&str; 6] = [
    "f",
    "formula",
    "formula1",
    "formula2",
    "calculatedColumnFormula",
    "totalsRowFormula",
];

/// Copied is a table of a copied sheet: the source's part, and the name and
/// the text of the copy's.
pub(crate) struct Copied {
    pub(crate) name: String,
    pub(crate) part: xlsx_edit::PartCopy,
}

/// copied_name is the name Excel gives the copy of the table name when id is
/// the copy's id: name and the number after id, as Table6 copied to id 8 is
/// Table69, and to id 9 Table610 (what the workbooks Excel wrote show, see
/// docs/design.md). Not confirmed with Excel: the next number when that name
/// is taken, a "_" before it when the two would read as a cell (Tax5), and a
/// longer name cut to the 255 characters one may have. None: name is not a
/// table name itself. taken are the names in use, in one case.
pub(crate) fn copied_name(name: &str, id: i64, taken: &HashSet<String>) -> Option<String> {
    if name.is_empty() || !valid_defined_name(&format!("{name}_")) && !valid_defined_name(name) {
        return None;
    }
    let mut n = id.checked_add(1)?;
    loop {
        for between in ["", "_"] {
            let end = format!("{between}{n}");
            let mut base = name;
            while base.encode_utf16().count() + end.len() > 255 {
                base = &base[..base.char_indices().next_back()?.0];
            }
            let copy = format!("{base}{end}");
            if valid_defined_name(&copy) {
                if !taken.contains(&simple(&copy)) {
                    return Some(copy);
                }
                break;
            }
        }
        n = n.checked_add(1)?;
    }
}

/// renamed_formula is the formula src with each reference to a table of
/// renames, by its columns (Sales[Qty]) or its name alone (Sales), made one
/// to the copy; None when it has none. A table of another workbook, and text
/// in quotes, stay. The error is the name of a table in a formula that does
/// not lex, or would not lex as the same formula after.
pub(crate) fn renamed_formula(src: &str, renames: &Renames) -> Result<Option<String>, String> {
    use xlsx_formula::Kind;
    let toks = xlsx_formula::lex(src);
    let mut out = String::new();
    let mut last = "";
    for t in &toks {
        let len = match t.kind {
            Kind::StructRef => t.text.find('[').unwrap_or(t.text.len()),
            Kind::Name => t.text.len(),
            _ => 0,
        };
        let (name, columns) = t.text.split_at(len);
        let to = xlsx_formula::split_qualified(name)
            .filter(|(pre, table)| !pre.has_book && !table.is_empty())
            .and_then(|(_, table)| Some((table, renames.get(&simple(table))?)));
        match to {
            None => out += t.text,
            Some((table, to)) => {
                out += &name[..name.len() - table.len()];
                out += to;
                out += columns;
                last = table;
            }
        }
    }
    if last.is_empty() {
        return Ok(None);
    }
    let same = xlsx_formula::validate(&out).is_ok()
        && xlsx_formula::lex(&out)
            .iter()
            .map(|t| t.kind)
            .eq(toks.iter().map(|t| t.kind));
    same.then_some(Some(out)).ok_or_else(|| last.to_string())
}

/// rename_copied is the XML src, a worksheet or a table, with every formula
/// as renamed_formula makes it. A formula that cannot be rewritten, or would
/// be longer than Excel takes, is refused at at.
pub(crate) fn rename_copied(src: &str, renames: &Renames) -> Result<String> {
    let mut v = FormulaVisitor {
        renames,
        formula: None,
        edits: Vec::new(),
    };
    ooxml_tree::scan_borrowed(src, &mut v)?;
    ooxml_xmlscan::apply(src, &mut v.edits)
}

/// FormulaVisitor is rename_copied's visitor: the formula it is in, as the
/// span of its content and its text so far, and the edits.
struct FormulaVisitor<'a> {
    renames: &'a Renames,
    formula: Option<(i64, i64, String)>,
    edits: Vec<Edit>,
}

impl<'a> ScanVisitor<'a> for FormulaVisitor<'a> {
    fn start(&mut self, n: ScanNode<'a>) -> Result<()> {
        self.formula = FORMULA_ELEMENTS
            .contains(&n.local())
            .then(|| (0, 0, String::new()));
        Ok(())
    }

    fn end(&mut self, _: ScanNode<'a>) -> Result<()> {
        let Some((start, end, formula)) = self.formula.take() else {
            return Ok(());
        };
        let refused = |msg: String| Rejection {
            detail: format!("the formula {}", gostd::fmt::q(&formula)),
            ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
        };
        let to = renamed_formula(&formula, self.renames).map_err(|table| Rejection {
            code: cli::CODE_UNREADABLE_TARGET.into(),
            ..refused(format!(
                "a formula names the table {table} and cannot be rewritten for the copy"
            ))
        })?;
        let Some(to) = to else { return Ok(()) };
        let len = |s: &str| xlsx_model::text_len(s, i64::MAX - 1);
        if len(&to) > MAX_FORMULA && len(&formula) <= MAX_FORMULA {
            let msg = format!(
                "with the copied table's name a formula would be longer than {MAX_FORMULA} characters"
            );
            return Err(refused(msg).into());
        }
        self.edits.push(Edit {
            start,
            end,
            text: escape_text(&to).into_owned(),
        });
        Ok(())
    }

    fn leaf(&mut self, n: ScanNode<'a>) -> Result<()> {
        if let Some((start, end, text)) = &mut self.formula
            && matches!(n.kind(), Kind::TextNode | Kind::CDataNode)
        {
            let span = n.span();
            if text.is_empty() {
                *start = span.0;
            }
            *end = span.1;
            text.push_str(&n.data());
        }
        Ok(())
    }
}

/// copy_table is the table part src as its copy stores it: id and name in
/// place of its own, fresh object GUIDs from guid, and its columns' formulas
/// as rename_copied makes them.
fn copy_table(
    src: &str,
    id: i64,
    name: &str,
    renames: &Renames,
    guid: &mut dyn FnMut() -> String,
) -> Result<String> {
    let text = duplicate_sheet_xml(src, guid)?;
    let mut at = 0;
    let root = loop {
        let t = ooxml_xmlscan::next(&text, at)?;
        if t.is_element() {
            break t;
        }
        at = t.end;
    };
    let set = |attr: &str, value: String| AttrEdit {
        name: attr.into(),
        value,
        remove: false,
    };
    let edits = [
        set("id", id.to_string()),
        set("name", name.into()),
        set("displayName", name.into()),
    ];
    let tag = ooxml_xmlscan::edit_tag(&text, root, &edits)?;
    let text = [
        &text[..root.start as usize],
        &tag,
        &text[root.end as usize..],
    ]
    .concat();
    rename_copied(&text, renames)
}

/// copy_tables makes the copies of the tables that rels, the relationships of
/// the sheet from, target, and returns them with the names they go by. Before
/// anything is written it refuses at at: a table part that cannot be read
/// (unreadable_target), and one linked to a query or an XML map, whose link
/// belongs to one table (operation_failed).
pub(crate) fn copy_tables(
    env: &Env,
    from: &xlsx_edit::SheetRef,
    rels: &[opc::Relationship],
) -> Result<(Vec<Copied>, Renames)> {
    let mut renames = Renames::new();
    let is_table = |r: &&opc::Relationship| ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_TABLE);
    if !rels.iter().any(|r| is_table(&r)) {
        return Ok((Vec::new(), renames));
    }
    let unreadable = |detail: String| {
        let msg = format!(
            "{} cannot be edited safely",
            xlsx_model::sheet_id(&from.name)
        );
        refusal_at(cli::CODE_UNREADABLE_TARGET, msg, detail)
    };
    let book = survey_tables(env)?;
    let mut taken: HashSet<String> = book.tables.iter().map(|t| simple(&t.name)).collect();
    taken.extend(env.ws.defined_names()?.iter().map(|n| simple(&n.name)));
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut id = book.max_id;
    for r in rels.iter().filter(is_table) {
        let part = (env.ws.sheet_rel_part(from, r))
            .ok_or_else(|| unreadable(format!("the table part {} is missing", r.target)))?;
        if !seen.insert(opc::part_key(&part)) {
            continue;
        }
        let root = env.ws.small_tree(&part).ok().and_then(|doc| doc.root());
        let table = xlsx_sml::parse_table(root)
            .map_err(|e| unreadable(format!("the table part {part} cannot be read: {e}")))?;
        let kind = root.and_then(|r| r.attr("tableType")).unwrap_or_default();
        let linked = !matches!(&*kind, "" | "worksheet")
            || (env.ws.part_rels(&part)).map_err(|e| {
                unreadable(format!("the relationships of {part} cannot be read: {e}"))
            })?;
        if linked {
            return Err(refusal_at(
                cli::CODE_OPERATION_FAILED,
                "sheet duplicate refused",
                format!(
                    "the table {} is linked to a query or an XML map, which sheet.duplicate does not copy",
                    table.name
                ),
            ));
        }
        id = id.wrapping_add(1);
        let name = copied_name(&table.name, id, &taken).ok_or_else(|| {
            unreadable(format!(
                "the table part {part} names its table {}, which is no table name",
                gostd::fmt::q(&table.name)
            ))
        })?;
        taken.insert(simple(&name));
        renames.insert(simple(&table.name), name.clone());
        found.push((part, id, name));
    }
    let mut copies = Vec::with_capacity(found.len());
    for (part, id, name) in found {
        let text = env.ws.part_text(&part)?;
        let text = copy_table(&text, id, &name, &renames, &mut || env.ids.guid()).map_err(|e| {
            as_refusal(e, |e| {
                unreadable(format!("the table part {part} cannot be read: {e}"))
            })
        })?;
        copies.push(Copied {
            name,
            part: xlsx_edit::PartCopy { part, text },
        });
    }
    Ok((copies, renames))
}

/// as_refusal is e when it is a refusal already, else what other makes of it.
pub(crate) fn as_refusal(
    e: gostd::Error,
    other: impl FnOnce(gostd::Error) -> gostd::Error,
) -> gostd::Error {
    if e.find::<Rejection>().is_some() {
        return e;
    }
    other(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of copies in workbooks Excel 16 wrote: closedxml's
    /// TableStyle-input.xlsx, apache-poi's ConditionalFormattingSamples.xlsx
    /// and dataValidationTableRange.xlsx; then what is not confirmed.
    #[test]
    fn copies_are_named_as_excel_names_them() {
        let none = HashSet::new();
        for (name, id, want) in [
            ("Table2", 3, "Table24"),
            ("Table2", 4, "Table25"),
            ("Table6", 8, "Table69"),
            ("Table6", 9, "Table610"),
            ("Sales", 2, "Sales3"),
            ("Tax", 4, "Tax_5"),
        ] {
            assert_eq!(copied_name(name, id, &none).as_deref(), Some(want));
        }
        let taken = HashSet::from(["sales3".to_string(), "sales4".to_string()]);
        assert_eq!(copied_name("SALES", 2, &taken).as_deref(), Some("SALES5"));
        let long = "\u{e9}".repeat(255);
        let copy = copied_name(&long, 9, &none).unwrap();
        assert_eq!(copy, "\u{e9}".repeat(253) + "10");
        for bad in ["", "My Table", "1st"] {
            assert_eq!(copied_name(bad, 1, &none), None, "{bad}");
        }
    }

    #[test]
    fn references_follow_the_copy() {
        let renames = Renames::from([
            ("sales".to_string(), "Sales3".to_string()),
            ("tax".to_string(), "Tax_5".to_string()),
        ]);
        for (src, want) in [
            ("SUM(Sales[Qty])", Ok(Some("SUM(Sales3[Qty])"))),
            (
                "sales[[#This Row],[Qty]]*ROWS(Tax)",
                Ok(Some("Sales3[[#This Row],[Qty]]*ROWS(Tax_5)")),
            ),
            ("SUM(Sales2[Qty],Other[Qty])+A1", Ok(None)),
            (r#"INDIRECT("Sales[Qty]")"#, Ok(None)),
            ("SUM([1]!Sales[Qty])", Ok(None)),
            ("[@Qty]*2", Ok(None)),
            ("A1+(", Ok(None)),
            ("Sales[Qty]+(", Err("Sales".to_string())),
        ] {
            let want = want.map(|o| o.map(str::to_string));
            assert_eq!(renamed_formula(src, &renames), want, "{src}");
        }
    }

    /// Every element with a formula is rewritten, its text in pieces too, and
    /// nothing else; one that would grow too long is refused.
    #[test]
    fn formulas_of_a_part() {
        let renames = Renames::from([("t".to_string(), "T_2".to_string())]);
        let src = r#"<w xmlns:x="x"><c><f t="shared" si="0"/><v>T[a]</v></c><c><f>T[a]&amp;<![CDATA["<"]]></f></c><x:f>T[b]</x:f><formula1>1</formula1><is><t>T[a]</t></is></w>"#;
        let want = r#"<w xmlns:x="x"><c><f t="shared" si="0"/><v>T[a]</v></c><c><f>T_2[a]&amp;"&lt;"</f></c><x:f>T_2[b]</x:f><formula1>1</formula1><is><t>T[a]</t></is></w>"#;
        assert_eq!(rename_copied(src, &renames).unwrap(), want);
        let long = format!("<f>T[a]&amp;\"{}\"</f>", "x".repeat(8185));
        let err = rename_copied(&long, &renames).unwrap_err();
        assert_eq!(
            err.with_as(|r: &Rejection| r.code.clone()).unwrap(),
            cli::CODE_OPERATION_FAILED
        );
    }
}
