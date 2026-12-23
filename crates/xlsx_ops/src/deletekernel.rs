use crate::*;
use gostd::fmt::q;
use gostd::strings::equal_fold;
use gostd::{Error, Result};
use ooxml_tree::{ScanNode, ScanStack};
use std::cell::RefCell;
use std::rc::Rc;

/// Dropped is what deleting a sheet does to the formulas of one other
/// worksheet, or of a worksheet element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Dropped {
    /// Rewrites are the cell formulas whose text changes (DropInSheet).
    pub rewrites: Vec<FormulaRename>,
    /// RefErrors are the cells (row, col) where a reference became #REF!.
    pub ref_errors: Vec<[i64; 2]>,
    /// Count is the number of texts rewritten (DropElement).
    pub count: i64,
    /// RefBlocks are the first areas (A1, no sheet) of the conditional
    /// formats and validations whose formula gained #REF! (DropElement).
    pub ref_blocks: Vec<String>,
    /// RefError says some reference became #REF!; Depends that some
    /// formula read the deleted sheet (formula.Drop).
    pub ref_error: bool,
    pub depends: bool,
}

/// DropInSheet returns the formula rewrites a worksheet (src its whole
/// text) needs when sheet name, with tables, is deleted from a workbook
/// whose tabs are tabs (formula.DropSheet on every <f> text). A
/// formula.Refusal becomes a Rejection (dropRefusal).
pub fn drop_in_sheet(
    src: &str,
    tabs: &xlsx_formula::Tabs,
    name: &str,
    tables: &[String],
) -> Result<Dropped> {
    if !src.contains('!') && !may_mention(src, &[tables, &["!".to_string()]].concat()) {
        return Ok(Dropped::default());
    }
    let out = RefCell::new(Dropped::default());
    let row = |row: &xlsx_sheet::Row| -> Result<()> {
        for cell in &row.cells {
            if !cell.f.present || cell.f.text.is_empty() {
                continue;
            }
            let d =
                xlsx_formula::drop_sheet(&cell.f.text, tabs, name, tables).map_err(drop_refusal)?;
            let mut found = out.borrow_mut();
            found.depends |= d.depends;
            if d.ref_error {
                found.ref_error = true;
                found.ref_errors.push([cell.row, cell.col]);
            }
            if d.text != cell.f.text {
                found.rewrites.push(FormulaRename {
                    row: cell.row,
                    col: cell.col,
                    text: d.text,
                });
            }
        }
        Ok(())
    };
    xlsx_sheet::scan(
        src,
        &xlsx_sheet::ScanOptions {
            from: 1,
            to: xlsx_formula::MAX_ROWS,
            row: Some(Rc::new(row)),
            ..Default::default()
        },
    )?;
    Ok(out.into_inner())
}

/// DropElement rewrites the formula texts of a worksheet's
/// conditionalFormatting or dataValidations elements (xml as
/// Sheet.Element returns it: one element or a run of siblings) for deleting sheet
/// name with tables (formula.DropSheet, through shift.RewriteFormulas);
/// any other element is returned as it is. Count is the number of texts
/// changed; RefBlocks the first area of each block (a conditional format,
/// a validation) whose formula gained #REF!.
pub fn drop_element(
    local: &str,
    xml: &str,
    tabs: &xlsx_formula::Tabs,
    name: &str,
    tables: &[String],
) -> Result<(String, Dropped)> {
    let mut out = Dropped::default();
    if local != "conditionalFormatting" && local != "dataValidations" {
        return Ok((xml.to_string(), out));
    }
    let (res, stats) = xlsx_shift::rewrite_formulas(local, xml, &mut |text| {
        let d = xlsx_formula::drop_sheet(text, tabs, name, tables).map_err(drop_refusal)?;
        out.depends |= d.depends;
        out.ref_error |= d.ref_error;
        Ok(d.text)
    })?;
    out.count = stats.adjusted.get();
    out.ref_blocks = stats.ref_errors.take();
    Ok((res, out))
}

/// dropRefusal maps formula.DropSheet's *formula.Refusal onto an
/// operation_failed Rejection naming the reference; any other error
/// passes.
pub(crate) fn drop_refusal(err: Error) -> Error {
    let refused = err
        .with_as(|r: &xlsx_formula::Refusal| delete_refused(format!("a reference ({})", r.reason)));
    refused.unwrap_or(err)
}

/// The operation_failed Rejection at at of a sheet delete, detail the
/// construct that refuses it.
pub(crate) fn delete_refused(detail: impl Into<String>) -> Error {
    refusal_at(cli::CODE_OPERATION_FAILED, "sheet delete refused", detail)
}

/// The unreadable_target Rejection of a sheet delete, detail what cannot
/// be read.
pub(crate) fn delete_unreadable(detail: impl Into<String>) -> Error {
    refusal_at(cli::CODE_UNREADABLE_TARGET, "sheet delete refused", detail)
}

/// DeleteParts are the texts DeleteGuard reads (the glue fills them with
/// Workspace.PartText): the chart parts the deleted sheet does not own,
/// every pivot cache definition, the workbook part, and each other
/// worksheet's extLst element (with the worksheet's name).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeleteParts {
    pub charts: Vec<String>,
    pub pivot_caches: Vec<String>,
    pub workbook: String,
    pub ext_lsts: Vec<[String; 2]>,
}

/// DeleteGuard refuses deleting sheet name, with tables, when a
/// construct on deleteRefuses reads it and the delete cannot adjust it:
/// a chart elsewhere or a pivot cache that names the sheet (RenameGuard's
/// test); a pivot cache whose worksheetSource@name is one of the tables;
/// slicer or timeline caches in a workbook whose deleted sheet has
/// tables; and another worksheet's extLst (x14 conditional formats, data
/// validations, sparklines) with a formula that may reference the sheet
/// (ExtLstNamesSheet). Each is a Rejection,
/// operation_failed, the construct in the detail, or unreadable_target
/// for a part that cannot be scanned.
pub fn delete_guard(p: &DeleteParts, name: &str, tables: &[String]) -> Result<()> {
    guard_group(&p.charts, "chart", "chart", name)
        .and_then(|()| guard_group(&p.pivot_caches, "pivot cache", "pivot cache", name))
        .map_err(|err| {
            err.with_as(|r: &Rejection| match &r.code[..] {
                cli::CODE_UNREADABLE_TARGET => delete_unreadable(&r.detail),
                _ => delete_refused(&r.detail),
            })
            .unwrap_or(err)
        })?;
    if !tables.is_empty() {
        for (i, src) in p.pivot_caches.iter().enumerate() {
            let mut v = PivotTableSource {
                ns: ScanStack::default(),
                tables,
                found: "",
            };
            ooxml_tree::scan_borrowed(src, &mut v).map_err(
                |err| gostd::errorf!(wrap err; "scan pivot cache part {}: {err}", i + 1),
            )?;
            if !v.found.is_empty() {
                return Err(delete_refused(format!(
                    "pivot cache part {} reads table {} on the sheet",
                    i + 1,
                    q(v.found)
                )));
            }
        }
        if p.workbook.contains("slicerCache") || p.workbook.contains("timelineCache") {
            return Err(delete_refused(
                "the workbook has slicer or timeline caches, which can read the sheet's tables",
            ));
        }
    }
    for [sheet, ext] in &p.ext_lsts {
        if ext_lst_names_sheet(ext, name) {
            let (sheet, name) = (q(sheet), q(name));
            return Err(delete_refused(format!(
                "the extension list of sheet {sheet} can name sheet {name} (x14 formats, validations or sparklines)"
            )));
        }
    }
    Ok(())
}

/// pivotTableSource finds an xlsx_sml::pivot_source whose name is one of tables.
pub(crate) struct PivotTableSource<'a> {
    pub(crate) ns: ScanStack<'a>,
    pub(crate) tables: &'a [String],
    pub(crate) found: &'a str,
}

impl<'n> ooxml_tree::ScanVisitor<'n> for PivotTableSource<'n> {
    /// Start checks an xlsx_sml::pivot_source's name against the tables.
    fn start(&mut self, n: ScanNode<'n>) -> Result<()> {
        self.ns.push(n);
        if !xlsx_sml::pivot_source(&self.ns, n) || !self.found.is_empty() {
            return Ok(());
        }
        if let Some(s) = n.attr("name")
            && let Some(t) = self.tables.iter().rfind(|t| equal_fold(&s, t))
        {
            self.found = t;
        }
        Ok(())
    }

    /// End drops the element's namespace scope.
    fn end(&mut self, _: ScanNode<'n>) -> Result<()> {
        self.ns.pop();
        Ok(())
    }

    /// Leaf does nothing.
    fn leaf(&mut self, _: ScanNode<'n>) -> Result<()> {
        Ok(())
    }
}
