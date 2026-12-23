use crate::*;
use gostd::fmt::q;
use gostd::strings::equal_fold;
use gostd::{Error, Result};
use ooxml_ctypes as ct;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use xlsx_edit::{NameText, SheetKind, Unreadable};

/// SheetRename is sheet.rename.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SheetRename {
    #[tag(json = "at", doc = "The sheet: sheet:Budget, or $name.")]
    pub at: SheetAddress,
    #[tag(json = "name", doc = "The new name (rules as for sheet.add).")]
    pub name: String,
}

/// opSheetRename is sheet.rename's entry in the operation table.
pub(crate) fn op_sheet_rename() -> OpDef {
    OpDef {
        rules: sheet_rename_rules(),
        adjusts: texts(RENAME_ADJUSTS),
        refuses: RENAME_REFUSES.to_vec(),
        ..new_op::<SheetRename>(
            "sheet.rename",
            "Renames a sheet and every reference to it: formulas on every sheet, defined names, and the other references help lists. changed has the sheet with formulas_adjusted.",
        )
    }
}

impl Spec for SheetRename {
    /// Run (chunk G12): not_found for the sheet; a name taken by another
    /// sheet (ignoring case) is operation_failed (path name); the same name
    /// is a no-op. First RenameGuard (renameguard.go, K15) over the chart,
    /// chartEx, pivot-cache, external-link, drawing, form control and VML
    /// parts (renameGuardParts), refusing with operation_failed and the
    /// construct as detail; the drawings' internal hyperlinks are renamed in
    /// memory (RenameDrawingLinks, ruling C8), one that names the sheet and
    /// does not lex refusing, and written after the rename (setDrawingLinks:
    /// opc.Rels.SetTarget, the relationships part declared); and every
    /// table part's column formulas are rewritten in memory (RenameTable),
    /// a table that cannot be read refusing with unreadable_target. Then it
    /// renames (WS.RenameSheet), rewrites every cell formula that names the
    /// sheet (RenameInSheet per worksheet, written with Sheet.SetFormulaText,
    /// Released when unchanged), defined names (RenameText,
    /// SetDefinedNameTexts), each sheet's conditionalFormatting,
    /// dataValidations and hyperlinks (RenameElement, renameelement.go, K16)
    /// and extLst (RenameExtLst: x14 formats, validations, sparklines;
    /// Element/SetElement), and the changed table parts (SetPartText). It
    /// records env.Renamed = [old, new] so apply rebases earlier units and
    /// aliases. When an earlier operation of the plan renamed the sheet, a
    /// rewritten text that differs from the input's only in how sheet
    /// prefixes are spelt is written as the input held it
    /// (renamerestore.go: rulings R2, R4). Changed: every sheet whose
    /// formulas or tables' formulas changed and the renamed sheet, each
    /// followed by the ranges of its hyperlinks whose location the rename
    /// rewrote (Env.ChangedLink; the sheet, for such a link whose ref does
    /// not parse), then its tables (read shows them under its new name), then
    /// the names scoped to it (their addresses carry its name) and the names
    /// whose text names it, in read's order. Another worksheet that cannot
    /// be edited is left alone when its text names nothing the rename changes
    /// (Workspace.LeavesAlone); otherwise it is unreadable_target at at,
    /// naming the renamed sheet by its old name.
    fn run(&self, env: &Rc<Env>) -> Result<()> {
        let ws = &env.ws;
        let name = self.name.as_str();
        let Some(ref_) = ws.sheet_ref(&self.at.name) else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "at",
                format!("sheet {} not found", self.at.name),
            )
            .into());
        };
        let old = ref_.name.as_str();
        if old == name {
            return Ok(());
        }
        if ws
            .sheet_ref(name)
            .is_some_and(|other| other.index != ref_.index)
        {
            return Err(refuse(
                cli::CODE_OPERATION_FAILED,
                "name",
                format!("sheet {name} already exists"),
            )
            .into());
        }

        let (parts, links) = rename_guard_parts(env)?;
        rename_guard(&parts, old)?;
        drop(parts);
        let links = rename_drawing_links(&links, old, name)?;
        let keep = new_rename_restore(env, &ref_, name)?;
        let (mut tables, own) = rename_tables(env, old, name, &keep)?;
        ws.rename_sheet(old, name).map_err(|e| from_edit(e, "at"))?;
        set_drawing_links(env, &links)?;
        for sr in ws.sheets() {
            if sr.kind != SheetKind::KindWorksheet {
                continue;
            }
            let s = match ws.sheet(&sr.name) {
                Ok(s) => s,
                Err(err) => {
                    // Another sheet that cannot be edited but names nothing
                    // the rename reaches is left alone (§10).
                    let affects = |text: &str| xlsx_formula::rename(text, old, name) != text;
                    if sr.index != ref_.index && ws.leaves_alone(&sr.name, &err, &affects) {
                        continue;
                    }
                    // The renamed sheet is opened by its new name; the
                    // refusal names it as the plan did.
                    let renamed = err
                        .with_as(|u: &Unreadable| {
                            Error::of(Unreadable {
                                target: xlsx_model::sheet_id(old),
                                detail: u.detail.clone(),
                            })
                        })
                        .filter(|_| sr.index == ref_.index);
                    return Err(from_edit(renamed.unwrap_or(err), "at"));
                }
            };
            // the sheet's name in the input
            let shown = if sr.index == ref_.index {
                old
            } else {
                sr.name.as_str()
            };
            let rewrites = rename_in_sheet(&s.text()?, old, name)
                .map_err(|e| invalid_formula(e, old, "the cell formula at ", shown))?;
            let mut adjusted = rewrites.len() as i64;
            keep.cells(&s, rewrites)?;
            if let Some(ext) = s.element("extLst")? {
                let (out, count) = rename_ext_lst(&ext, old, name).map_err(|e| {
                    invalid_formula(e, old, "a formula in the extension list of sheet ", shown)
                })?;
                if count > 0 {
                    s.set_element(
                        "extLst",
                        &keep.element(&s, "extLst", out.into_owned(), "", ""),
                    )?;
                    adjusted += count;
                }
            }
            for t in tables.remove(&sr.index).unwrap_or_default() {
                ws.set_part_text(&t.part, &t.text)?;
                adjusted += t.count;
            }
            let mut links = LinkRenames::default();
            for (local, what) in [
                (
                    "conditionalFormatting",
                    "a conditional formatting formula on sheet ",
                ),
                ("dataValidations", "a data validation formula on sheet "),
                ("hyperlinks", "a hyperlink formula on sheet "),
            ] {
                let Some(xml) = s.element(local)? else {
                    continue;
                };
                // Element can return several sibling elements; the kernel scans
                // one XML document, so supply a temporary enclosing root
                // with the worksheet's namespace declarations (an element
                // uses the root's prefixes: x:, r:id, xr:uid).
                let decls = s.root_declarations();
                let open = format!("<renameRoot{decls}>");
                let close = "</renameRoot>";
                let wrapped = [open.as_str(), &xml, close].concat();
                let (out, count) = rename_element(local, &wrapped, old, name)
                    .map_err(|e| invalid_formula(e, old, what, shown))?;
                if count > 0 {
                    if local == "hyperlinks" {
                        links = renamed_links(&xml, &decls, old, name);
                    } else {
                        adjusted += count;
                    }
                    let out = out[open.len()..out.len() - close.len()].to_string();
                    s.set_element(local, &keep.element(&s, local, out, &open, close))?;
                }
            }
            if adjusted > 0 || equal_fold(&sr.name, name) || links.unparsed {
                env.changed_sheet(&sr.name, adjusted);
            }
            // A link whose location now names the new name reads
            // differently at its range (R1), listed as range.set_hyperlink
            // lists it.
            for a in &links.areas {
                let (r1, c1, r2, c2) = a.bounds();
                env.changed_link(&sr.name, r1, c1, r2, c2);
            }
            ws.release(&sr.name);
        }
        // The renamed sheet's tables read under its new name (R1), after
        // the sheets and before the names, as read lists them.
        for t in &own {
            env.changed_table(name, t);
        }
        let mut edits = Vec::new();
        for (i, n) in ws.defined_names()?.iter().enumerate() {
            let Some(text) = rename_checked(&n.text, old, name) else {
                return Err(invalid_formula(
                    Error::of(InvalidFormula::default()),
                    old,
                    "the defined name ",
                    &n.name,
                ));
            };
            // A name scoped to the sheet has a new address (ruling C14); a
            // name whose text names the sheet reads differently (R1). Each is
            // listed once, in the workbook's order (read's).
            let scoped = !n.sheet.is_empty() && equal_fold(&n.sheet, name);
            let renamed = text != n.text;
            if renamed {
                edits.push(NameText {
                    index: i as i64,
                    text,
                });
            }
            if scoped || (renamed && n.local_id >= -1) {
                env.changed_name(&xlsx_model::name_id(&n.sheet, &n.name));
            }
        }
        keep.names(&mut edits)?;
        ws.set_defined_name_texts(&edits)?;
        if !edits.is_empty() {
            ws.mark_values();
        }
        // A non-worksheet sheet can still be renamed.
        if ref_.kind != SheetKind::KindWorksheet {
            env.changed_sheet(name, 0);
        }
        env.renamed
            .borrow_mut()
            .push([old.to_string(), name.to_string()]);
        Ok(())
    }
}

/// renameGuardParts reads the parts RenameGuard checks: by content type
/// the charts, chartExs, pivot caches, external links, drawings and VML
/// parts, and by relationship the form controls (ctrlProp parts, which
/// have no content type of their own in ctypes). It also returns the
/// drawings' internal hyperlinks (hyperlink relationships, not
/// external, whose target starts with "#") for RenameDrawingLinks, each
/// marked Shadowed when an earlier relationship of its part has its id.
/// A relationships part that cannot be read refuses: a form control or
/// a drawing hyperlink that names the sheet could go unseen; so does a
/// part whose bytes cannot be read (guardText).
pub(crate) fn rename_guard_parts(env: &Env) -> Result<(RenameParts, Vec<DrawingLink>)> {
    let mut parts = RenameParts::default();
    let mut links = Vec::new();
    let pkg = env.ws.package();
    let content_types = pkg.content_types()?;
    let unreadable = || {
        rename_unreadable(
            "a relationships part cannot be read, so what names the sheet cannot all be found",
        )
    };
    for part in pkg.names() {
        let typ = content_types.lookup(&part).unwrap_or_default();
        let target = match &typ[..] {
            ct::CT_DRAWINGML_CHART => &mut parts.charts,
            ct::CTMS_OFFICE_CHARTEX => &mut parts.chart_exs,
            ct::CT_SPREADSHEETML_PIVOT_CACHE_DEFINITION => &mut parts.pivot_caches,
            ct::CT_SPREADSHEETML_EXTERNAL_LINK => &mut parts.external_links,
            ct::CT_DRAWING => {
                let rels = pkg.rels(&part).map_err(|_| unreadable())?;
                let mut seen = HashSet::new();
                for r in rels.all() {
                    let shadowed = !seen.insert(r.id.clone());
                    if !ct::is(&r.type_, ct::REL_HYPERLINK) || r.external() {
                        continue;
                    }
                    if let Some(location) = r.target.strip_prefix('#') {
                        links.push(DrawingLink {
                            drawing: part.clone(),
                            location: location.into(),
                            id: r.id,
                            shadowed,
                        });
                    }
                }
                &mut parts.drawings
            }
            ct::CT_VML_DRAWING => &mut parts.vmls,
            _ => continue,
        };
        target.push(guard_text(env, &part)?);
    }
    for part in env
        .ws
        .rel_targets(&[ct::REL_CTRL_PROP])
        .ok_or_else(unreadable)?
        .values()
    {
        parts.ctrl_props.push(guard_text(env, part)?);
    }
    Ok((parts, links))
}

/// setDrawingLinks writes the drawing hyperlinks RenameDrawingLinks
/// rewrote: each one's target becomes "#" and its new location
/// (opc.Rels.SetTarget, which changes only that attribute), its
/// drawing's relationships part declared in the write set.
pub(crate) fn set_drawing_links(env: &Env, links: &[DrawingLink]) -> Result<()> {
    let pkg = env.ws.package();
    for l in links {
        let rels = pkg.rels(&l.drawing)?;
        env.ws.core().declare_part(&rels.name());
        rels.set_target(&l.id, &format!("#{}", l.location))?;
    }
    Ok(())
}

/// guardText is part's text for RenameGuard. A part whose bytes cannot be
/// read (a corrupt zip member) refuses with unreadable_target: whether it
/// names the sheet is unknown.
pub(crate) fn guard_text(env: &Env, part: &str) -> Result<String> {
    env.ws.part_text(part).map_err(|_| {
        rename_unreadable(format!(
            "{part} cannot be read, so whether it names the sheet is unknown"
        ))
    })
}

/// tableRename is one table part's new text for a sheet rename and the
/// number of its formulas that changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TableRename {
    pub(crate) part: String,
    pub(crate) text: String,
    pub(crate) count: i64,
}

/// TableRenames are the table parts a rename rewrites, by worksheet index.
type TableRenames = BTreeMap<i64, Vec<TableRename>>;

/// renameTables returns, by worksheet index (stable across the rename,
/// which changes the sheet's name), the table parts whose
/// calculated-column or totals-row formulas name sheet old (RenameTable
/// with name), nothing written yet, and the names of the tables on sheet
/// old itself, in its order (read's): each is shown under the new name.
/// A worksheet whose tables cannot be listed, or a table part that cannot
/// be scanned, refuses with unreadable_target: its formulas could keep the
/// old name. A part keep finds differs from its input only in spelling
/// gets its input text.
pub(crate) fn rename_tables(
    env: &Env,
    old: &str,
    name: &str,
    keep: &RenameRestore,
) -> Result<(TableRenames, Vec<String>)> {
    let mut out = TableRenames::new();
    let mut own = Vec::new();
    let unreadable = |detail: String| {
        refusal_at(
            cli::CODE_UNREADABLE_TARGET,
            "a table cannot be read",
            detail,
        )
    };
    for sr in env.ws.sheets() {
        if sr.kind != SheetKind::KindWorksheet {
            continue;
        }
        let refs = env.ws.tables(&sr.name).map_err(|_| {
            unreadable(format!(
                "the tables of sheet {} cannot be read, so their formulas cannot be renamed",
                sr.name
            ))
        })?;
        for t in refs {
            if sr.name == old {
                own.push(t.name.clone());
            }
            let text = env.ws.part_text(&t.part)?;
            let (changed, count) = rename_table(&text, old, name).map_err(|err| {
                if err.find::<InvalidFormula>().is_some() {
                    return invalid_formula(err, old, "a column formula of table ", &t.name);
                }
                unreadable(format!("table {}'s column formulas cannot be read", t.name))
            })?;
            if count > 0 {
                let text = keep.table(&t.part, changed.into_owned())?;
                out.entry(sr.index).or_default().push(TableRename {
                    part: t.part,
                    text,
                    count,
                });
            }
        }
    }
    Ok((out, own))
}

/// invalidFormula turns a kernel's *InvalidFormula into the refusal help
/// lists ("a formula naming the sheet that does not lex cleanly"):
/// unreadable_target at at, the detail naming where (what the formula is,
/// then place, or the cell the kernel knows, qualified by the sheet
/// place). Any other error is returned as it is.
pub(crate) fn invalid_formula(err: Error, old: &str, what: &str, place: &str) -> Error {
    let refused = err.with_as(|bad: &InvalidFormula| {
        let place = if bad.at.is_empty() {
            place.to_string()
        } else {
            xlsx_formula::sheet_prefix(place, "") + &bad.at
        };
        rename_unreadable(format!(
            "{what}{place} does not lex cleanly and names sheet {}, so it cannot be renamed",
            q(old)
        ))
    });
    refused.unwrap_or(err)
}
