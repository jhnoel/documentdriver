use crate::*;
use gostd::Result;
use gostd::fmt::q;
use std::collections::HashSet;
use std::rc::Rc;
use xlsx_edit::SheetKind;

/// SheetDuplicate is sheet.duplicate.
#[derive(Clone, Default, godrive::Plan)]
pub struct SheetDuplicate {
    #[tag(json = "at", doc = "The worksheet to copy: sheet:Budget, or $name.")]
    pub at: SheetAddress,
    #[tag(
        json = "name",
        doc = "The copy's name: 1 to 31 characters, none of : \\ / ? * [ ], not starting or ending with an apostrophe, not History."
    )]
    pub name: String,
    #[tag(
        json = "as",
        doc = "A name for the copy; later operations write $name for it, and $name!B2 for its cells."
    )]
    pub as_: Option<String>,
    #[tag(
        json = "to",
        doc = "The sheet the copy goes next to, with position; left out, the copy goes right after at."
    )]
    pub to: Option<SheetAddress>,
    #[tag(
        json = "position",
        doc = "Before or after to; given with to only.",
        enum_ = "before,after"
    )]
    pub position: Option<Position>,
}

/// opSheetDuplicate is sheet.duplicate's entry in the operation table.
pub(crate) fn op_sheet_duplicate() -> OpDef {
    OpDef {
        rules: sheet_duplicate_rules(),
        refuses: DUPLICATE_REFUSES.to_vec(),
        ..new_op::<SheetDuplicate>(
            "sheet.duplicate",
            "Copies a worksheet: its cells, formats, merges, columns, rows, views, conditional formats, validations, filter, hyperlinks, print settings and tables, and its sheet-scoped names (scoped to the copy, pointing at it). Formulas are copied as they are: one that names the source sheet still reads it. Each table gets a new name, made as Excel makes one (Sales copied is Sales3), and the copy's formulas that name a table of the sheet name its copy. The copy goes right after the source, or before or after to; it is visible and not selected. A copy that lands inside a 3-D reference (Jan:Mar!B2) makes its values stale. changed lists the copy, each copied table and each copied name. A source sheet with a fault the integrity check finds is not copied: the plan is invalid_output, its detail the fault.",
        )
    }
}

/// A sheet-scoped name to copy: its index among the defined names, its
/// name and the copy's formula.
struct ScopedName {
    index: i64,
    name: String,
    text: String,
}

impl Spec for SheetDuplicate {
    /// Run applies sheet.duplicate. Refusals, all before anything is
    /// written: not_found for at or to; operation_failed at at for a sheet
    /// that is not a worksheet, a workbook with a VBA project (its document
    /// modules are bound to sheets by code name), a relationship the copy
    /// cannot keep (edit.CopyableRel: drawings and charts, comments
    /// and VML, pivot tables, controls, anything else; detail names it),
    /// and a sheet-scoped name whose formula DuplicateNameText cannot
    /// rewrite, and what copy_tables refuses; operation_failed at name for a name in use (ignoring case);
    /// unreadable_target at at for a sheet or relationships part that cannot
    /// be read. Then the sheet's text as the plan leaves it is copied
    /// (DuplicateSheetXML) into a new part with its relationships
    /// (Workspace.CopySheet) and its tables (copy_tables), its sheet-scoped names are copied scoped to the
    /// copy (CopyDefinedNames, DuplicateNameText), and the copy moves next to
    /// to, or right after at (MoveSheet; names by tab index follow). The save
    /// asks for recalculation when the copy lands inside a 3-D span, and
    /// drops the calculation chain when the copy holds formulas (their cells
    /// are not in it). Created: "sheet:Name". Changed: the copy and each
    /// copied name. Copied: the copy's part and the source's, so that the
    /// gate lets the copy hold the defects its source had in the input
    /// (an empty mergeCells; a reference naming no entry: a style index past
    /// cellXfs, a shared-string index past the strings, a dxfId of a
    /// conditional format, filter or sort that names no dxfs entry: contract
    /// §10, rulings C17 and C18), reported as hazards on the copy naming the
    /// source, and refuses anything more.
    fn run(&self, env: &Rc<Env>) -> Result<()> {
        let ws = &env.ws;
        let refused = |detail: String| {
            refusal_at(
                cli::CODE_OPERATION_FAILED,
                "sheet duplicate refused",
                detail,
            )
        };
        let Some(ref_) = ws.sheet_ref(&self.at.name) else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "at",
                format!("sheet {} not found", self.at.name),
            )
            .into());
        };
        if !matches!(ref_.kind, SheetKind::KindWorksheet | SheetKind::KindMissing) {
            return Err(refused(format!(
                "only a worksheet is copied; {} is a chartsheet, dialog sheet or macro sheet",
                ref_.name
            )));
        }
        if ws.sheet_ref(&self.name).is_some() {
            return Err(refuse(
                cli::CODE_OPERATION_FAILED,
                "name",
                format!("sheet {} already exists", q(&self.name)),
            )
            .into());
        }
        let place =
            place_of(env, &self.to, &self.position)?.unwrap_or_else(|| Place::after(ref_.index));
        let Some(vba) = ws.rel_targets(&[ooxml_ctypes::REL_VBA_PROJECT]) else {
            return Err(refusal_at(
                cli::CODE_UNREADABLE_TARGET,
                "a relationships part cannot be read",
                "a relationships part cannot be read, so a VBA project could go unseen",
            ));
        };
        if !vba.is_empty() {
            return Err(refused("the workbook has a VBA project, whose document modules are bound to sheets by code name".into()));
        }
        let s = env.sheet(&ref_.name, "at")?;
        let unreadable = |detail: String| {
            refusal_at(
                cli::CODE_UNREADABLE_TARGET,
                format!(
                    "{} cannot be edited safely",
                    xlsx_model::sheet_id(&ref_.name)
                ),
                detail,
            )
        };
        let rels = ws
            .sheet_rels(&ref_)
            .map_err(|e| unreadable(format!("its relationships part cannot be read: {e}")))?;
        if let Some(r) = rels.iter().find(|r| !xlsx_edit::copyable_rel(r)) {
            return Err(refused(format!(
                "the sheet holds {}, which sheet.duplicate does not copy",
                rel_construct(&r.type_)
            )));
        }
        let (tables, renames) = copy_tables(env, &ref_, &rels)?;
        let mut copies = Vec::new();
        let mut scoped = HashSet::new();
        for (i, n) in ws.defined_names()?.into_iter().enumerate() {
            if n.local_id != ref_.index {
                continue;
            }
            let Some(text) = duplicate_name_text(&n.text, &ref_.name, &self.name) else {
                return Err(unreadable(format!(
                    "the formula of the sheet's name {} names the sheet and cannot be rewritten for the copy",
                    n.name
                )));
            };
            let text = match renamed_formula(&text, &renames) {
                Ok(renamed) => renamed.unwrap_or(text),
                Err(table) => {
                    return Err(unreadable(format!(
                        "the formula of the sheet's name {} names the table {table} and cannot be rewritten for the copy",
                        n.name
                    )));
                }
            };
            if !scoped.insert(casefold::simple(&n.name)) {
                return Err(unreadable(format!(
                    "the sheet has two names {}, ignoring case",
                    n.name
                )));
            }
            copies.push(ScopedName {
                index: i as i64,
                name: n.name,
                text,
            });
        }
        let markup = |e| as_refusal(e, |e| unreadable(format!("its markup cannot be read: {e}")));
        let mut copied = duplicate_sheet_xml(&s.text()?, &mut || env.ids.guid()).map_err(markup)?;
        if !tables.is_empty() {
            copied = rename_copied(&copied, &renames).map_err(markup)?;
        }
        let had_formulas = sheet_has_formulas(env, &ref_)?;

        let before = ws.order();
        let (names, parts): (Vec<_>, Vec<_>) = tables.into_iter().map(|t| (t.name, t.part)).unzip();
        let nref = ws
            .copy_sheet(&ref_, &self.name, &copied, &parts)
            .map_err(|e| from_edit(e, "at"))?;
        drop(copied);
        let nc: Vec<_> = copies
            .iter()
            .map(|c| xlsx_edit::NameCopy {
                index: c.index,
                text: c.text.clone(),
            })
            .collect();
        ws.copy_defined_names(&nref.name, &nc)
            .map_err(|e| from_edit(e, "at"))?;
        place.put(env, nref.index, &before, "at")?;
        if had_formulas {
            ws.drop_calc_chain();
        }
        env.created.replace(xlsx_model::sheet_id(&nref.name));
        env.changed_sheet(&nref.name, 0);
        for name in &names {
            env.changed_table(&nref.name, name);
        }
        for c in &copies {
            env.changed_name(&xlsx_model::name_id(&nref.name, &c.name));
        }
        env.copied.replace([nref.part, ref_.part]);
        Ok(())
    }
}

/// relConstruct names what a worksheet relationship of type typ holds,
/// for a refusal's detail: the construct for the types the corpus
/// sheets hold, else the type itself.
pub(crate) fn rel_construct(typ: &str) -> String {
    use ooxml_ctypes as ct;
    const CONSTRUCTS: &[(&str, &str)] = &[
        (ct::REL_TABLE, "a table"),
        (ct::REL_DRAWING, "a drawing (shapes, pictures or charts)"),
        (ct::REL_COMMENTS, "comments"),
        (
            ct::REL_VML_DRAWING,
            "a legacy VML drawing (notes, form controls or header pictures)",
        ),
        (ct::REL_PIVOT_TABLE, "a pivot table"),
        (ct::REL_CTRL_PROP, "a form control"),
        (ct::REL_CONTROL, "an ActiveX control"),
        (ct::REL_IMAGE, "a background picture"),
        (ct::REL_OLE_OBJECT, "an OLE object"),
        (ct::REL_PACKAGE, "an embedded package"),
        (ct::REL_CUSTOM_PROPERTY, "a custom property"),
        (ct::REL_HYPERLINK, "a hyperlink to a part of the package"),
        (
            ct::REL_PRINTER_SETTINGS,
            "an external printer settings link",
        ),
    ];
    match CONSTRUCTS.iter().find(|(rel, _)| ct::is(typ, rel)) {
        Some((_, what)) => what.to_string(),
        None => format!("a part of relationship type {typ}"),
    }
}
