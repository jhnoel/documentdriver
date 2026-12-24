use crate::*;
use gostd::strings::equal_fold;
use ooxml_ctypes as ctypes;
use ooxml_tree::ScanStack;
use ooxml_xmlscan::{self as xmlscan, Kind};
use std::cell::RefCell;
use std::rc::Rc;
use xlsx_edit::{SheetKind, TableRef};
use xlsx_sheet::SheetBox;

/// TableDelete is table.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TableDelete {
    #[tag(json = "at", doc = "The table, by the name read shows: table:Sales.")]
    pub at: TableAddress,
}

/// opTableDelete is table.delete's entry in the operation table.
pub(crate) fn op_table_delete() -> OpDef {
    OpDef {
        rules: table_delete_rules(),
        refuses: vec![
        no("a table a formula, a defined name, a conditional format, a data validation, another table's column formula or an extension list refers to (structured references such as Sales[Amount] are not rewritten; one inside the table, [@Qty], counts)").detail("the first one found, such as formula Budget!B2 or name Total"),
        no("a table a pivot cache reads, and any table of a workbook with slicer or timeline caches").detail("what was found"),
        no("a table whose filter has criteria (they hide rows)").detail("auto_filter table:Sales"),
        no("a table linked to a query (a table part with relationships of its own)").detail("query table"),
        no("a part that could refer to the table and cannot be read").unreadable(),
    ],
        ..new_op::<TableDelete>(
            "table.delete",
            "Turns a table back into a plain range, as Excel's Convert to Range does: the table and its filter go; the cells keep their values, formulas and formats. deleted lists the table.",
        )
    }
}

impl Spec for TableDelete {
    /// Run removes the table: not_found at at when no worksheet has a table
    /// of that name (ignoring case); operation_failed at at for the
    /// constructs tableReaders refuses (detail the first: "formula
    /// Budget!B2", "name Total", ...), a filter with criteria (detail
    /// "auto_filter table Sales"), and a table part with relationships of
    /// its own (detail "query table"); unreadable_target at at for a
    /// worksheet whose formulas cannot be scanned and may name the table
    /// (Workspace.LeavesAlone: one that never names it is left alone). Then the table part and
    /// the sheet's relationship to it go (Sheet.DropRelPart), and its
    /// tablePart (TablePartsRemove; the tableParts element goes with its
    /// last, unless the sheet held it empty before the plan: then it is put
    /// back as it was, so an add and a delete write nothing). Deleted: the
    /// table.
    fn run(&self, env: &Rc<Env>) -> gostd::Result<()> {
        let book = survey_tables(env)?;
        let Some(t) = book
            .tables
            .iter()
            .find(|t| equal_fold(&t.name, &self.at.name))
        else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "at",
                format!("the workbook has no table {}", self.at.name),
            )
            .into());
        };
        let refused = |msg: String, detail: String| {
            Err(Rejection {
                detail,
                ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
            }
            .into())
        };
        if env.ws.part_rels(&t.part).unwrap_or(true) {
            let msg = format!(
                "the table {} is linked to a query or another part; the tool does not delete it",
                t.name
            );
            return refused(msg, "query table".into());
        }
        let text = env.ws.part_text(&t.part)?;
        if let Some(xml) = table_auto_filter_xml(&text)
            && !xlsx_sheet::read_auto_filter(xml).is_ok_and(|f| !f.criteria())
        {
            let msg = format!(
                "the table {}'s filter has criteria, which hide rows; a filter with criteria is not removed (clear its criteria in Excel first)",
                t.name
            );
            return refused(
                msg,
                format!("auto_filter {}", xlsx_model::table_id(&t.name)),
            );
        }
        table_readers(env, t, &book)?;
        let at = |err| from_edit(err, "at");
        let s = env.sheet(&t.sheet, "at")?;
        for r in s.rel_parts(ctypes::REL_TABLE).map_err(at)? {
            if opc::part_key(&r.part) != opc::part_key(&t.part) {
                continue;
            }
            if let Some(cur) = s.element("tableParts").map_err(at)? {
                let out = table_parts_remove(&cur, &r.rid).map_err(|err| {
                    let msg = format!(
                        "{} cannot be edited safely",
                        xlsx_model::sheet_id(&s.name())
                    );
                    Rejection {
                        detail: format!("its tableParts cannot be read: {err}"),
                        ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
                    }
                })?;
                if let Some(mut out) = out {
                    if out.is_empty() {
                        out = empty_table_parts(s.base_element("tableParts"));
                    }
                    s.set_element("tableParts", &out)?;
                }
            }
            s.drop_rel_part(&r.rid, &r.part)?;
        }
        env.deleted.borrow_mut().push(xlsx_model::table_id(&t.name));
        Ok(())
    }
}

/// tableAutoFilterXML returns the autoFilter child of the table part
/// text (its bytes), when it has one.
pub(crate) fn table_auto_filter_xml(text: &str) -> Option<&str> {
    let (mut i, mut depth) = (0, 0);
    while (i as usize) < text.len() {
        let tok = xmlscan::next(text, i).ok()?;
        match tok.kind {
            Kind::StartTag | Kind::EmptyTag => {
                if depth == 1 && tok.local(text) == "autoFilter" {
                    let end = if tok.kind == Kind::StartTag {
                        xmlscan::element_end(text, tok).ok()?.1
                    } else {
                        tok.end
                    };
                    return Some(span(text, tok.start, end));
                }
                if tok.kind == Kind::StartTag {
                    depth += 1;
                }
            }
            Kind::EndTag => depth -= 1,
            _ => {}
        }
        i = tok.end;
    }
    None
}

/// tableReaders refuses deleting table t when anything refers to it
/// (ReadsTable), checked in this order, the first found named in the
/// detail: a defined name ("name Total"); on each worksheet in tab
/// order, a cell formula in row-major order ("formula Budget!B2"; a
/// structured reference without a table name counts inside the table),
/// a conditional format or data validation formula ("conditional
/// format on Budget", "data validation on Budget"), and an extension
/// list formula ("extension list of Budget"); another table's column
/// formula ("table Other"); a pivot cache whose source is the table; a
/// workbook with slicer or timeline caches. A worksheet or table that
/// cannot be scanned is unreadable_target at at, unless the worksheet's
/// text never names the table (Workspace.LeavesAlone).
pub(crate) fn table_readers(env: &Env, t: &TableRef, book: &BookTables) -> gostd::Result<()> {
    let name = &t.name;
    let refusal = |what: &str, detail: String| -> gostd::Error {
        let msg = format!(
            "{what} refers to the table {name}; structured references are not rewritten, so the table is not deleted (change or remove the reference first)"
        );
        Rejection {
            detail,
            ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
        }
        .into()
    };
    let unreadable = |what: &str, err: gostd::Error| -> gostd::Error {
        let msg =
            format!("{what} cannot be read, so references to the table {name} cannot all be found");
        Rejection {
            detail: err.to_string(),
            ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
        }
        .into()
    };
    let at = |err| from_edit(err, "at");
    if let Some(n) = env
        .ws
        .defined_names()
        .map_err(at)?
        .iter()
        .find(|n| reads_table(&n.text, name, false))
    {
        return Err(refusal(
            &format!(
                "the defined name {}",
                xlsx_model::name_id(&n.sheet, &n.name)
            ),
            format!("name {}", n.name),
        ));
    }
    let own = box_of(t.ref_);
    for sr in env.ws.sheets() {
        if sr.kind != SheetKind::KindWorksheet || sr.part.is_empty() {
            continue;
        }
        let home = equal_fold(&sr.name, &t.sheet);
        let id = xlsx_model::sheet_id(&sr.name);
        let s = match env.ws.sheet(&sr.name) {
            Ok(s) => s,
            // A sheet that cannot be edited and never names the table
            // is left alone (section 10); the table's own sheet is the
            // target.
            Err(err)
                if home
                    || !env
                        .ws
                        .leaves_alone(&sr.name, &err, &|text| may_mention(text, &[name])) =>
            {
                return Err(at(err));
            }
            Err(_) => continue,
        };
        let text = s.text()?;
        if (home || may_mention(&text, &[name]))
            && let Some(hit) = formula_reading(&text, &sr.name, name, home.then_some(own))
                .map_err(|err| unreadable(&id, err))?
        {
            return Err(refusal(
                &format!("the formula at {hit}"),
                format!("formula {hit}"),
            ));
        }
        for (local, what) in [
            ("conditionalFormatting", "conditional format"),
            ("dataValidations", "data validation"),
        ] {
            let Some(xml) = s.element(local).map_err(at)? else {
                continue;
            };
            let mut found = false;
            element_formula_edits(local, &xml, &mut |f| {
                found = found || reads_table(f, name, false);
                Ok(f.to_string())
            })
            .map_err(|err| unreadable(&format!("a {what} on {id}"), err))?;
            if found {
                return Err(refusal(
                    &format!("a {what} on {id}"),
                    format!("{what} {id}"),
                ));
            }
        }
        if s.element("extLst")
            .map_err(at)?
            .is_some_and(|ext| ext_formulas_read(&ext, name))
        {
            return Err(refusal(
                &format!("the extension list of {id}"),
                format!("extension list of {id}"),
            ));
        }
        env.ws.release(&sr.name);
    }
    for other in book.tables.iter().filter(|other| other.part != t.part) {
        let text = env.ws.part_text(&other.part)?;
        let mut check = |_, _, _, f: &str| match reads_table(f, name, false) {
            true => Err(refusal(
                &format!("a column formula of the table {}", other.name),
                format!("table {}", other.name),
            )),
            false => Ok(()),
        };
        xlsx_sheet::formula_texts("table", &text, &mut check).map_err(|err| {
            match err.find::<Rejection>() {
                Some(r) => r,
                None => unreadable(&format!("the table {}", other.name), err),
            }
        })?;
    }
    let Some(caches) = env.ws.rel_targets(&[ctypes::REL_PIVOT_CACHE_DEFINITION]) else {
        return Err(unreadable(
            "a relationships part",
            gostd::errors::new("unreadable relationships"),
        ));
    };
    for part in caches.values() {
        let src = env.ws.part_text(part)?;
        let mut v = PivotTableSource {
            ns: ScanStack::default(),
            tables: std::slice::from_ref(name),
            found: "",
        };
        let cache = format!("pivot cache {part}");
        ooxml_tree::scan_borrowed(&src, &mut v)
            .map_err(|err| unreadable(&format!("the {cache}"), err))?;
        if !v.found.is_empty() {
            return Err(refusal(&format!("the {cache}"), cache));
        }
    }
    let wb = env.ws.part_text(&env.ws.workbook_part())?;
    if wb.contains("slicerCache") || wb.contains("timelineCache") {
        return Err(refusal(
            "the workbook's slicer or timeline caches, which can read tables,",
            "slicer or timeline caches".into(),
        ));
    }
    Ok(())
}

/// formula_reading is the address of the first cell of worksheet text
/// (the sheet named sheet) whose formula refers to table name; own is the
/// table's range when the table is on this sheet.
fn formula_reading(
    text: &str,
    sheet: &str,
    name: &str,
    own: Option<SheetBox>,
) -> gostd::Result<Option<String>> {
    let hit = Rc::new(RefCell::new(None));
    let (found, sheet, name) = (hit.clone(), sheet.to_string(), name.to_string());
    let row = move |row: &xlsx_sheet::Row| {
        for c in &row.cells {
            let cell = SheetBox {
                r1: c.row,
                c1: c.col,
                r2: c.row,
                c2: c.col,
            };
            if c.f.present
                && !c.f.text.is_empty()
                && reads_table(&c.f.text, &name, own.is_some_and(|own| own.meets(cell)))
            {
                *found.borrow_mut() = Some(xlsx_model::cell(&sheet, c.row, c.col));
                return Err(xlsx_sheet::err_stop_rows());
            }
        }
        Ok(())
    };
    let opt = xlsx_sheet::ScanOptions {
        from: 1,
        to: xlsx_formula::MAX_ROWS,
        row: Some(Rc::new(row)),
        ..Default::default()
    };
    xlsx_sheet::scan(text, &opt)?;
    Ok(hit.take())
}

/// extFormulasRead reports whether a formula (an f element's text, such
/// as an x14 conditional format's xm:f) in the extension list ext refers
/// to table name.
pub(crate) fn ext_formulas_read(ext: &str, name: &str) -> bool {
    if !may_mention(ext, &[name]) {
        return false;
    }
    let mut i = 0;
    while (i as usize) < ext.len() {
        let Ok(tok) = xmlscan::next(ext, i) else {
            return true; // cannot tell: refuse
        };
        i = tok.end;
        if tok.kind == Kind::StartTag && tok.local(ext) == "f" {
            let Ok((content_end, end)) = xmlscan::element_end(ext, tok) else {
                return true;
            };
            if reads_table(
                &xmlscan::decode_text(span(ext, tok.end, content_end)),
                name,
                false,
            ) {
                return true;
            }
            i = end;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_filter_of_a_table_part() {
        let text = |inner: &str| {
            format!("<?xml version=\"1.0\"?>\n<table id=\"1\">{inner}<tableColumns/></table>")
        };
        assert_eq!(
            table_auto_filter_xml(&text(r#"<autoFilter ref="A1:B2"/>"#)),
            Some(r#"<autoFilter ref="A1:B2"/>"#)
        );
        let open = r#"<x:autoFilter ref="A1:B2"><x:filterColumn colId="0"/></x:autoFilter>"#;
        assert_eq!(table_auto_filter_xml(&text(open)), Some(open));
        assert_eq!(
            table_auto_filter_xml(&text("<extLst><autoFilter/></extLst>")),
            None
        );
        assert_eq!(table_auto_filter_xml(""), None);
    }

    #[test]
    fn extension_list_formulas() {
        let ext = |f: &str| {
            format!("<extLst><ext><x14:cfRule><xm:f>{f}</xm:f></x14:cfRule></ext></extLst>")
        };
        assert!(ext_formulas_read(&ext("SUM(sales[Qty])&gt;1"), "Sales"));
        assert!(!ext_formulas_read(&ext("SUM(Sales2[Qty])"), "Sales"));
        assert!(!ext_formulas_read(&ext("A1"), "Sales"));
    }
}
