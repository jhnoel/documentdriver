use crate::*;
use gostd::{Error, Result};
use ooxml_ctypes as ct;
use ooxml_tree::ScanNode;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use xlsx_edit::{NameText, SheetKind, SheetRef, Unreadable, Workspace};

/// SheetDelete is sheet.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SheetDelete {
    #[tag(json = "at", doc = "The sheet to delete: sheet:Budget, or $name.")]
    pub at: SheetAddress,
}

/// opSheetDelete is sheet.delete's entry in the operation table.
pub(crate) fn op_sheet_delete() -> OpDef {
    OpDef {
        rules: sheet_delete_rules(),
        adjusts: texts(DELETE_ADJUSTS),
        refuses: DELETE_REFUSES.to_vec(),
        ..new_op::<SheetDelete>(
            "sheet.delete",
            "Deletes a sheet with its drawings, charts, comments and tables; references to it on other sheets and in defined names become #REF!, and its own defined names go; hyperlinks, drawing text links and form control links to it are left and reported as dead_reference hazards. Sheet names inside text, as in INDIRECT(\"Gone!A1\"), are left, and so is a 3-D reference with the sheet inside its span (Jan:Mar!B2; its values go stale). deleted lists the sheet, which stands for its names and tables; a formula or name turned to #REF! is a ref_error hazard. What earlier operations of the plan did to the sheet leaves changed, hazards and aliases.",
        )
    }
}

/// ownedKinds are the content types of the parts a deleted sheet may take
/// with it. A part of any other type (a pivot table, a slicer, a
/// timeline, anything unknown) refuses the delete: what else reads it is
/// not modelled.
pub(crate) static OWNED_KINDS: &[&str] = &[
    ct::CT_SPREADSHEETML_WORKSHEET,
    ct::CT_SPREADSHEETML_CHARTSHEET,
    ct::CT_SPREADSHEETML_DIALOGSHEET,
    ct::CT_DRAWING,
    ct::CT_DRAWINGML_CHART,
    ct::CT_DRAWINGML_CHARTSHAPES,
    ct::CTMS_OFFICE_CHARTSTYLE,
    ct::CTMS_OFFICE_CHARTCOLORSTYLE,
    ct::CTMS_OFFICE_CHARTEX,
    ct::CT_DRAWINGML_DIAGRAM_COLORS,
    ct::CT_DRAWINGML_DIAGRAM_DATA,
    ct::CT_DRAWINGML_DIAGRAM_LAYOUT,
    ct::CT_DRAWINGML_DIAGRAM_STYLE,
    ct::CTMS_OFFICE_DRAWINGML_DIAGRAM_DRAWING,
    ct::CT_VML_DRAWING,
    ct::CT_SPREADSHEETML_COMMENTS,
    ct::CT_SPREADSHEETML_TABLE,
    ct::CT_SPREADSHEETML_QUERY_TABLE,
    ct::CT_SPREADSHEETML_TABLE_SINGLE_CELLS,
    ct::CT_SPREADSHEETML_PRINTER_SETTINGS,
    ct::CT_OLE_OBJECT,
    ct::CT_IMAGE_GIF,
    ct::CT_IMAGE_JPEG,
    ct::CT_IMAGE_JPG,
    ct::CT_IMAGE_PNG,
    ct::CT_IMAGE_SVG_XML,
    ct::CT_IMAGE_TIFF,
    ct::CT_IMAGE_VND_MS_PHOTO,
    ct::CT_IMAGE_X_EMF,
    ct::CT_IMAGE_X_WMF,
];

/// What the delete does to one other worksheet: its cell formulas, its
/// rewritten elements by local name, and the number of texts changed.
struct SheetDrop {
    name: String,
    cells: Dropped,
    elems: Vec<(&'static str, String)>,
    changed: i64,
}

impl Spec for SheetDelete {
    /// Run applies sheet.delete. Refusals, all before anything is written:
    /// not_found for the sheet; operation_failed for the only sheet, the
    /// last visible one, a workbook with a VBA project (its document modules
    /// name sheets), a relationships part that cannot be read, a sheet that
    /// owns a part outside ownedKinds, a chart or chartEx elsewhere or a
    /// pivot cache that reads it, another table's column formula that reads
    /// it, a reference DropSheet refuses, and DeleteGuard's constructs;
    /// unreadable_target for a table of the sheet that cannot be read, and
    /// for another worksheet or table that cannot be scanned and may name the
    /// sheet (its references could not be adjusted; a worksheet whose text
    /// names nothing the delete reaches is left alone, Workspace.LeavesAlone). Then every other worksheet's cell formulas and
    /// conditionalFormatting and dataValidations formulas are rewritten
    /// (DropInSheet, DropElement), the sheet goes (Workspace.DeleteSheet),
    /// the remaining defined names are rewritten, and each workbook view's
    /// active tab moves to a visible sheet (selected). The save asks for
    /// recalculation only when a formula read the sheet, and drops the
    /// calculation chain when the sheet held formulas (DropCalcChain). Deleted: the sheet and
    /// its own defined names; changed: each sheet and name rewritten; the
    /// ref_error hazard names every cell and name that became #REF!. What it
    /// leaves naming the sheet (hyperlinks, drawing text links, form control
    /// links) apply reports as dead_reference hazards at the end of the plan
    /// (DanglingLinks), where a later op may have made the sheet again.
    fn run(&self, env: &Rc<Env>) -> Result<()> {
        let ws = &env.ws;
        let Some(ref_) = ws.sheet_ref(&self.at.name) else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "at",
                format!("sheet {} not found", self.at.name),
            )
            .into());
        };
        let sheets = ws.sheets();
        if sheets.len() == 1 {
            return Err(refuse(
                cli::CODE_OPERATION_FAILED,
                "at",
                format!("{} is the only sheet; a workbook keeps one", ref_.name),
            )
            .into());
        }
        if !sheets
            .iter()
            .any(|s| s.index != ref_.index && s.state == "visible")
        {
            let msg = format!(
                "{} is the last visible sheet; a workbook keeps one visible",
                ref_.name
            );
            return Err(refuse(cli::CODE_OPERATION_FAILED, "at", msg).into());
        }
        let content_types = ws.package().content_types()?;
        let mut owned = HashSet::new();
        let mut table_parts = 0;
        for part in ws.owned_parts(ref_.index)? {
            let typ = content_types.lookup(&part).unwrap_or_default();
            if typ == ct::CT_SPREADSHEETML_TABLE {
                table_parts += 1;
            }
            if !OWNED_KINDS.contains(&&typ[..]) {
                return Err(delete_refused(format!(
                    "the sheet holds a part of type {typ} ({part})"
                )));
            }
            owned.insert(opc::part_key(&part));
        }
        let mut guard = DeleteParts::default();
        // The parts are found by the relationships that use them, in one
        // walk (RelTargets), not by a content-type lookup per part.
        if !ws
            .rel_targets(&[ct::REL_VBA_PROJECT])
            .ok_or_else(unreadable_rels)?
            .is_empty()
        {
            return Err(delete_refused(
                "the workbook has a VBA project, whose document modules name its sheets",
            ));
        }
        for rel in [
            ct::REL_CHART,
            ct::REL_CHART_EX,
            ct::REL_PIVOT_CACHE_DEFINITION,
        ] {
            for (key, part) in ws.rel_targets(&[rel]).ok_or_else(unreadable_rels)? {
                if rel == ct::REL_PIVOT_CACHE_DEFINITION {
                    guard.pivot_caches.push(ws.part_text(&part)?);
                } else if !owned.contains(&key) {
                    guard.charts.push(ws.part_text(&part)?);
                }
            }
        }
        guard.workbook = ws.part_text(&ws.workbook_part())?;
        let mut tables = Vec::new();
        if ref_.kind == SheetKind::KindWorksheet {
            tables.extend(
                ws.tables(&ref_.name)
                    .map_err(|e| from_edit(e, "at"))?
                    .into_iter()
                    .map(|t| t.name),
            );
            if tables.len() < table_parts {
                // A table that cannot be read would go with the sheet while
                // references to its name stayed.
                return Err(refusal_at(
                    cli::CODE_UNREADABLE_TARGET,
                    "a table on the sheet cannot be read",
                    "the sheet has a table part whose name cannot be read, so references to it cannot be found",
                ));
            }
        }
        let tabs = xlsx_formula::Tabs {
            order: ws.order(),
            no_cells: sheets
                .iter()
                .map(|s| s.kind == xlsx_edit::SheetKind::KindChartsheet)
                .collect(),
        };

        // Rewrite every other worksheet; nothing is written before the
        // guards and every scan have passed (a later refusal rolls back the
        // plan's working copy anyway).
        let mut drops = Vec::new();
        let mut depends = false;
        for sr in &sheets {
            if sr.index == ref_.index || sr.kind != SheetKind::KindWorksheet {
                continue;
            }
            let s = match ws.sheet(&sr.name) {
                Ok(s) => s,
                Err(err) => {
                    // A sheet that cannot be edited but names nothing the
                    // delete reaches is left alone (§10); its tables are
                    // still checked.
                    let affects = |text: &str| {
                        xlsx_formula::drop_sheet(text, &tabs, &ref_.name, &tables)
                            .map_or(true, |d| d.text != text)
                    };
                    if !ws.leaves_alone(&sr.name, &err, &affects) {
                        return Err(from_edit(err, "at"));
                    }
                    table_formulas_guard(env, &sr.name, &tabs, &ref_.name, &tables)?;
                    continue;
                }
            };
            if let Some(ext) = s.element("extLst")? {
                guard.ext_lsts.push([sr.name.clone(), ext]);
            }
            table_formulas_guard(env, &sr.name, &tabs, &ref_.name, &tables)?;
            let cells = drop_in_sheet(&s.text()?, &tabs, &ref_.name, &tables)?;
            depends |= cells.depends;
            let mut sd = SheetDrop {
                name: sr.name.clone(),
                changed: cells.rewrites.len() as i64,
                cells,
                elems: Vec::new(),
            };
            for local in ["conditionalFormatting", "dataValidations"] {
                let Some(xml) = s.element(local)? else {
                    continue;
                };
                let (out, ed) = drop_element(local, &xml, &tabs, &ref_.name, &tables)?;
                depends |= ed.depends;
                for area in &ed.ref_blocks {
                    env.ref_errors
                        .borrow_mut()
                        .push(xlsx_formula::sheet_prefix(&sr.name, "") + area);
                }
                if ed.count > 0 {
                    sd.elems.push((local, out));
                    sd.changed += ed.count;
                }
            }
            drops.push(sd);
            ws.release(&sr.name);
        }
        delete_guard(&guard, &ref_.name, &tables)?;
        drop(guard);
        for n in ws.defined_names()? {
            xlsx_formula::drop_sheet(&n.text, &tabs, &ref_.name, &tables).map_err(drop_refusal)?;
        }
        let had_formulas = sheet_has_formulas(env, &ref_)?;
        for sd in drops.iter().filter(|sd| sd.changed != 0) {
            let s = env.sheet(&sd.name, "at")?;
            for f in &sd.cells.rewrites {
                s.set_formula_text(f.row, f.col, &f.text)?;
            }
            for [row, col] in &sd.cells.ref_errors {
                env.ref_errors
                    .borrow_mut()
                    .push(xlsx_model::cell(&sd.name, *row, *col));
            }
            for (local, out) in &sd.elems {
                s.set_element(local, out)?;
            }
            env.changed_sheet(&sd.name, sd.changed);
        }
        drop(drops);

        let before = ws.active_tabs()?;
        let del = ws
            .delete_sheet(ref_.index)
            .map_err(|e| from_edit(e, "at"))?;
        env.deleted
            .borrow_mut()
            .push(xlsx_model::sheet_id(&ref_.name));
        for n in &del.names {
            env.deleted
                .borrow_mut()
                .push(xlsx_model::name_id(&ref_.name, n));
        }
        let mut edits = Vec::new();
        for (i, n) in ws.defined_names()?.iter().enumerate() {
            let d = xlsx_formula::drop_sheet(&n.text, &tabs, &ref_.name, &tables)
                .map_err(drop_refusal)?;
            depends |= d.depends;
            if d.text == n.text {
                continue;
            }
            edits.push(NameText {
                index: i as i64,
                text: d.text,
            });
            let id = xlsx_model::name_id(&n.sheet, &n.name);
            env.changed_name(&id);
            if d.ref_error {
                env.ref_errors.borrow_mut().push(id);
            }
        }
        ws.set_defined_name_texts(&edits)?;
        activate_visible(env, &before, ref_.index)?;
        if depends {
            ws.mark_values();
        }
        if had_formulas {
            ws.drop_calc_chain();
        }
        env.removed.borrow_mut().push(ref_.name);
        Ok(())
    }
}

/// unreadableRels is the refusal when a relationships part cannot be
/// read: a part that reads the sheet (a chart, a pivot cache, a VBA
/// project) could go unseen.
pub(crate) fn unreadable_rels() -> Error {
    delete_unreadable(
        "a relationships part cannot be read, so what reads the sheet cannot all be found",
    )
}

/// tableFormulasGuard refuses the delete when a table on sheet other has
/// a calculated-column or totals-row formula that names the deleted sheet
/// or one of its tables: table formulas are not rewritten.
pub(crate) fn table_formulas_guard(
    env: &Env,
    other: &str,
    tabs: &xlsx_formula::Tabs,
    name: &str,
    tables: &[String],
) -> Result<()> {
    for t in env.ws.tables(other).map_err(|e| from_edit(e, "at"))? {
        let text = env.ws.part_text(&t.part)?;
        let read = xlsx_sheet::formula_texts("table", &text, &mut |_, _, _, f| {
            match xlsx_formula::drop_sheet(f, tabs, name, tables) {
                Ok(d) if d.text == f && !d.depends => Ok(()),
                _ => Err(delete_refused(format!(
                    "a column formula of table {} reads the sheet",
                    t.name
                ))),
            }
        });
        if let Err(err) = read {
            return Err(err.find::<Rejection>().unwrap_or_else(|| {
                let detail = format!("table {}'s column formulas cannot be read", t.name);
                refusal_at(
                    cli::CODE_UNREADABLE_TARGET,
                    "a table cannot be read",
                    detail,
                )
            }));
        }
    }
    Ok(())
}

/// sheetHasFormulas reports whether ref, a worksheet, holds a formula
/// cell (its calculation chain entries go with it). Another kind of sheet
/// holds none.
pub(crate) fn sheet_has_formulas(env: &Env, ref_: &SheetRef) -> Result<bool> {
    if ref_.kind != SheetKind::KindWorksheet {
        return Ok(false);
    }
    let text = env.sheet(&ref_.name, "at")?.text()?;
    env.ws.release(&ref_.name);
    if !text.contains("<f") && !text.contains(":f") {
        return Ok(false);
    }
    let found = Cell::new(false);
    let row = |row: &xlsx_sheet::Row| {
        if row.cells.iter().any(|c| c.f.present) {
            found.set(true);
            return Err(xlsx_sheet::err_stop_rows());
        }
        Ok(())
    };
    let opt = xlsx_sheet::ScanOptions {
        from: 1,
        to: xlsx_formula::MAX_ROWS,
        row: Some(Rc::new(row)),
        ..Default::default()
    };
    xlsx_sheet::scan(&text, &opt)?;
    Ok(found.get())
}

/// activateVisible fixes the workbook views after deleting sheet
/// deleted, before being each view's active tab before the delete: a
/// view that was on the deleted sheet, or is now on a sheet that is not
/// visible, moves to the nearest visible sheet and selects its tab (a
/// sheet that cannot be edited is made active without selecting it).
pub(crate) fn activate_visible(env: &Env, before: &[i64], deleted: i64) -> Result<()> {
    let ws = &env.ws;
    let tabs = ws.active_tabs()?;
    let sheets = ws.sheets();
    for (view, tab) in tabs.into_iter().enumerate() {
        let Some(on) = usize::try_from(tab).ok().and_then(|i| sheets.get(i)) else {
            continue;
        };
        if before.get(view) != Some(&deleted) && on.state == "visible" {
            continue;
        }
        let next = if on.state == "visible" {
            tab
        } else {
            nearest_visible(&sheets, tab)
        };
        ws.set_active_tab(view as i64, next)?;
        let sheet = &sheets[next as usize];
        // A sheet that cannot be edited becomes the active tab
        // without tabSelected: its defect does not block (§10).
        if sheet.kind == SheetKind::KindWorksheet
            && ws
                .sheet(&sheet.name)
                .is_err_and(|e| e.find::<Unreadable>().is_some())
        {
            continue;
        }
        select_tab(env, sheet, true)?;
    }
    Ok(())
}

/// DanglingLink is a reference to a deleted sheet that sheet.delete
/// leaves as it was (contract §3), as the dead_reference hazard reports
/// it (ruling C10): ID the hyperlink's cell or area, or the sheet
/// holding the drawing or form control; Detail the location or formula.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DanglingLink {
    pub id: String,
    pub detail: String,
}

/// DanglingLinks returns the references of ws, as the plan leaves it,
/// that name a sheet in gone (sheets the plan deleted that no sheet of
/// ws is called), in tab order: on each worksheet, its cell hyperlinks
/// whose location (an internal link: no relationship) names one, id the
/// hyperlink's ref on that sheet; on every sheet, its drawings' internal
/// hyperlink locations and shape text links (sp@textlink) and its form
/// controls' formulas (ctrlProp formControlPr's fmlaLink, fmlaRange,
/// fmlaGroup and fmlaTxbx; a legacy VML control's x:Fmla* elements), id
/// the sheet. Text inside strings (INDIRECT("Gone!A1")) is not parsed.
/// A sheet or part that cannot be read is passed over: a defect of the
/// input never blocks (contract §10), and what it names is unknown.
pub fn dangling_links(ws: &Rc<Workspace>, gone: &[String]) -> Vec<DanglingLink> {
    let names = |f: &str| gone.iter().any(|g| names_sheet(f, g));
    let touched = ws.touched();
    let mut out = Vec::new();
    for sr in ws.sheets() {
        if sr.part.is_empty() {
            continue;
        }
        if sr.kind == SheetKind::KindWorksheet && may_hold_links(ws, &sr, &touched) {
            out.extend(cell_links(ws, &sr, &names));
        }
        out.extend(part_links(ws, &sr, &names));
    }
    out
}

/// mayHoldLinks reports whether worksheet sr may hold cell hyperlinks,
/// so that cellLinks opens it: true when the plan touched its part
/// (touched is ws.Touched) or its part cannot be read here, and
/// otherwise when its text has "hyperlink" in it or is UTF-16. The test is a
/// prefilter on the text, not a parse: it spares a full scan of every
/// large untouched sheet with no hyperlinks (a sheet.delete of a small
/// sheet beside a 200,000-row one took twice the time and 30 MB more
/// without it). The part is streamed (opc.Part.WriteTo), never held
/// whole, and the stream stops at the first match.
pub(crate) fn may_hold_links(ws: &Workspace, sr: &SheetRef, touched: &[String]) -> bool {
    if touched.contains(&opc::part_key(&sr.part)) {
        return true;
    }
    // A failed write is a match, or a part that cannot be read: cellLinks
    // decides.
    let mut w = ContainsWriter {
        needle: b"hyperlink",
        tail: Vec::new(),
        begun: false,
    };
    ws.package()
        .part(&sr.part)
        .and_then(|pt| pt.write_to(&mut w))
        .is_err()
}

/// cellLinks returns the internal cell hyperlinks of worksheet sr (as
/// the overlay leaves them) whose location names reports true for; none
/// when the sheet or its hyperlinks cannot be read.
pub(crate) fn cell_links(
    ws: &Rc<Workspace>,
    sr: &SheetRef,
    names: &dyn Fn(&str) -> bool,
) -> Vec<DanglingLink> {
    let Ok(s) = ws.sheet(&sr.name) else {
        return Vec::new();
    };
    let xml = s.element("hyperlinks");
    let decls = s.root_declarations();
    ws.release(&sr.name);
    let Ok(Some(xml)) = xml else {
        return Vec::new();
    };
    let Ok(list) = xlsx_sheet::read_hyperlinks(&xml, &decls) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for h in list.links {
        if !h.rid.is_empty() || h.location.is_empty() || !names(&h.location) {
            continue; // an external link's location is a place in its target
        }
        let id = if h.area_ok {
            xlsx_model::qualified(&sr.name, h.area)
        } else {
            xlsx_model::sheet_id(&sr.name)
        };
        out.push(DanglingLink {
            id,
            detail: h.location,
        });
    }
    out
}

/// partLinks returns the references sr's drawings and form controls
/// hold (DanglingLinks) that names reports true for, id the sheet, in
/// the order of sr's relationships; a part or relationships part that
/// cannot be read gives none.
pub(crate) fn part_links(
    ws: &Workspace,
    sr: &SheetRef,
    names: &dyn Fn(&str) -> bool,
) -> Vec<DanglingLink> {
    let Ok(rels) = ws.package().rels(&sr.part) else {
        return Vec::new();
    };
    let id = xlsx_model::sheet_id(&sr.name);
    let mut out = Vec::new();
    for r in rels.all() {
        if r.external() {
            continue;
        }
        let Ok(target) = rels.target_part(&r) else {
            continue;
        };
        let text = |read: &dyn Fn(&str) -> Vec<String>| {
            ws.part_text(&target)
                .map_or_else(|_| Vec::new(), |t| read(&t))
        };
        let mut found = Vec::new();
        if ct::is(&r.type_, ct::REL_DRAWING) {
            found = drawing_links(ws, &target);
            found.extend(text(&|t| link_formulas(t, false)));
        } else if ct::is(&r.type_, ct::REL_CTRL_PROP) {
            found = text(&|t| link_formulas(t, true));
        } else if ct::is(&r.type_, ct::REL_VML_DRAWING) {
            found = text(&vml_formulas);
        }
        out.extend(
            found
                .into_iter()
                .filter(|f| names(f))
                .map(|detail| DanglingLink {
                    id: id.clone(),
                    detail,
                }),
        );
    }
    out
}

/// drawingLinks returns the locations of drawing part's internal
/// hyperlinks (relationship targets "#Sheet!A1"); none when its
/// relationships cannot be read.
pub(crate) fn drawing_links(ws: &Workspace, part: &str) -> Vec<String> {
    let Ok(rels) = ws.package().rels(part) else {
        return Vec::new();
    };
    let internal = |r: &opc::Relationship| !r.external() && ct::is(&r.type_, ct::REL_HYPERLINK);
    rels.all()
        .iter()
        .filter(|r| internal(r))
        .filter_map(|r| r.target.strip_prefix('#').map(str::to_string))
        .collect()
}

/// linkFormulas returns the formulas a drawing part's shapes link their
/// text to (sp@textlink; control false) or a form control part's
/// formControlPr formula attributes (formControlAttrs; control true), in
/// document order; none when src does not scan.
pub(crate) fn link_formulas(src: &str, control: bool) -> Vec<String> {
    let mut v = LinkFormulaVisitor {
        control,
        found: Vec::new(),
    };
    match ooxml_tree::scan_borrowed(src, &mut v) {
        Ok(()) => v.found,
        Err(_) => Vec::new(),
    }
}

/// linkFormulaVisitor collects linkFormulas' attribute values.
pub(crate) struct LinkFormulaVisitor {
    pub(crate) control: bool,
    pub(crate) found: Vec<String>,
}

impl<'n> ooxml_tree::ScanVisitor<'n> for LinkFormulaVisitor {
    /// Start collects the formula attributes of an sp (a drawing) or a
    /// formControlPr (a form control).
    fn start(&mut self, n: ScanNode<'n>) -> Result<()> {
        let attrs = match (self.control, n.local()) {
            (false, "sp") => &["textlink"],
            (true, "formControlPr") => FORM_CONTROL_ATTRS,
            _ => return Ok(()),
        };
        self.found.extend(
            attrs
                .iter()
                .filter_map(|a| n.attr(a))
                .filter(|f| !f.is_empty())
                .map(|f| f.into_owned()),
        );
        Ok(())
    }

    /// End does nothing: the formulas are attributes.
    fn end(&mut self, _: ScanNode<'n>) -> Result<()> {
        Ok(())
    }

    /// Leaf does nothing: the formulas are attributes.
    fn leaf(&mut self, _: ScanNode<'n>) -> Result<()> {
        Ok(())
    }
}

/// vmlFormulas returns the texts of a VML part's x:Fmla* elements (a
/// legacy form control's formulas), decoded, in document order; none
/// when src does not lex. VML as Excel writes it is not well-formed XML,
/// so it is walked as xmlscan tokens (as vmlNamesSheet does).
pub(crate) fn vml_formulas(src: &str) -> Vec<String> {
    use ooxml_xmlscan::Kind;
    let mut out = Vec::new();
    let mut in_fmla = false;
    let mut pos = 0;
    while pos < src.len() as i64 {
        let Ok(t) = ooxml_xmlscan::next(src, pos) else {
            return Vec::new();
        };
        pos = t.end;
        if t.kind == Kind::Text && in_fmla {
            out.push(
                ooxml_xmlscan::decode_text(&src[t.start as usize..t.end as usize]).into_owned(),
            );
        }
        in_fmla = t.kind == Kind::StartTag && t.local(src).starts_with("Fmla");
    }
    out
}

/// containsWriter is an io::Write that looks for needle in the bytes
/// streamed through it, across write boundaries, and fails with
/// "found" once it has seen it, or at once when the stream starts as
/// UTF-16, in which it cannot see it.
pub(crate) struct ContainsWriter {
    pub(crate) needle: &'static [u8],
    /// the last needle.len()-1 bytes written
    pub(crate) tail: Vec<u8>,
    /// something was written
    pub(crate) begun: bool,
}

/// contains_bytes reports whether needle, not empty, is in b.
fn contains_bytes(mut b: &[u8], needle: &[u8]) -> bool {
    while let Some(i) = b.iter().position(|c| *c == needle[0]) {
        if b[i..].starts_with(needle) {
            return true;
        }
        b = &b[i + 1..];
    }
    false
}

impl std::io::Write for ContainsWriter {
    /// Write looks for the needle in p and where it straddles the previous
    /// write; it fails on a match.
    fn write(&mut self, p: &[u8]) -> std::io::Result<usize> {
        let utf16 = !self.begun && matches!(p, [0xFF | 0xFE, ..]);
        self.begun = true;
        if utf16 {
            return Err(std::io::Error::other("found"));
        }
        let k = self.needle.len() - 1;
        self.tail.extend_from_slice(&p[..k.min(p.len())]);
        if contains_bytes(&self.tail, self.needle) || contains_bytes(p, self.needle) {
            return Err(std::io::Error::other("found"));
        }
        if p.len() >= k {
            self.tail.clear();
            self.tail.extend_from_slice(&p[p.len() - k..]);
        } else if self.tail.len() > k {
            self.tail.drain(..self.tail.len() - k);
        }
        Ok(p.len())
    }

    /// Flush does nothing: nothing is held back.
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_in(c: &mut ContainsWriter, s: &str, step: usize) -> std::io::Result<()> {
        s.as_bytes()
            .chunks(step)
            .try_for_each(|p| c.write(p).map(|_| ()))
    }

    /// The needle is found at every split of the stream into writes, and
    /// never when it is absent.
    #[test]
    fn contains_writer() {
        let new = || ContainsWriter {
            needle: b"hyperlink",
            tail: Vec::new(),
            begun: false,
        };
        for text in ["<hyperlinks>", "xx<x:hyperlink ref=\"A1\"/>", "hyperlink"] {
            for split in 0..=text.len() {
                for step in [1, 2, 3, text.len()] {
                    let mut c = new();
                    let res = write_in(&mut c, &text[..split], step)
                        .and_then(|()| write_in(&mut c, &text[split..], step));
                    assert!(res.is_err(), "{text:?} split at {split}, step {step}");
                }
            }
        }
        for text in ["", "<sheetData/>", "hyperlin", "yperlink", "hyper link"] {
            assert!(write_in(&mut new(), text, 1).is_ok(), "{text:?}");
        }
    }

    #[test]
    fn control_formulas() {
        let vml = r#"<xml><x:ClientData><x:FmlaLink>A&amp;B!$A$1</x:FmlaLink><br><x:Row>1</x:Row></x:ClientData></xml>"#;
        assert_eq!(vml_formulas(vml), ["A&B!$A$1"]);
        assert_eq!(
            link_formulas(
                r#"<d><sp textlink="Gone!A1"/><sp textlink=""/><pic textlink="No!A1"/></d>"#,
                false
            ),
            ["Gone!A1"]
        );
        assert_eq!(
            link_formulas(r#"<formControlPr fmlaRange="B!A1" fmlaLink="A!A1"/>"#, true),
            ["A!A1", "B!A1"]
        );
        assert!(link_formulas("<d><sp textlink='A!A1'/>", false).is_empty());
    }
}
