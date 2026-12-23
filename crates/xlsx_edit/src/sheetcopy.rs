use crate::*;
use gostd::strings::index_any;
use gostd::{bail, errorf, path};
use ooxml_ctypes as ctypes;
use ooxml_splice::Writer;
use ooxml_xmlscan as xmlscan;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use xlsx_sml::main_child;

/// CopyableRel reports whether CopySheet copies relationship r of a
/// worksheet: an external hyperlink (kept as it is), an internal
/// printer settings part (the part is copied) or a table (the caller gives
/// the copy's text). Every other relationship (drawings, comments, VML, pivot tables, controls, anything
/// unknown) is not copied, and the caller refuses the copy.
pub fn copyable_rel(r: &opc::Relationship) -> bool {
    if ctypes::is(&r.type_, ctypes::REL_HYPERLINK) {
        r.external()
    } else if ctypes::is(&r.type_, ctypes::REL_PRINTER_SETTINGS)
        || ctypes::is(&r.type_, ctypes::REL_TABLE)
    {
        !r.external()
    } else {
        false
    }
}

/// PartCopy is the text of the copy of a part of a sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartCopy {
    pub part: String,
    pub text: String,
}

impl Workspace {
    /// sheet_rel_part is the part relationship r of the worksheet from
    /// targets, None when the package has none.
    pub fn sheet_rel_part(&self, from: &SheetRef, r: &opc::Relationship) -> Option<String> {
        let part = self.pkg.rels(&from.part).ok()?.target_part(r).ok()?;
        self.pkg.has(&part).then_some(part)
    }

    /// SheetRels returns the relationships of the worksheet from (its
    /// relationships part as the plan leaves it), nil for none; an error
    /// when the part does not parse.
    pub fn sheet_rels(
        &self,
        from: &SheetRef,
    ) -> std::result::Result<Vec<opc::Relationship>, gostd::Error> {
        Ok(self.pkg.rels(&from.part)?.all())
    }

    /// CopySheet adds a worksheet named name after the last sheet (as
    /// AddSheet does) holding text, the caller's copy of the worksheet
    /// from, and gives it a copy of from's relationships part with the same
    /// ids: an external hyperlink is kept as it is, and a printer settings
    /// part is copied to a new part beside it (printerSettingsN with the
    /// first free N and its extension) that the copied relationship targets,
    /// one copy however many relationships target the part;
    /// a printer settings relationship whose part is missing is kept as it
    /// is. A table is copied the same way, to tables/tableN.xml with the text
    /// tables gives for its part. A relationship CopyableRel refuses is an error, before anything
    /// is written. Then ReloadBook; it returns the new entry.
    pub fn copy_sheet(
        &self,
        from: &SheetRef,
        name: &str,
        text: &str,
        tables: &[PartCopy],
    ) -> std::result::Result<SheetRef, gostd::Error> {
        if from.part.is_empty() {
            let err = err_not_found();
            return Err(errorf!(wrap err; "{err}: sheet {} has no part", from.name));
        }
        let rels = self.pkg.rels(&from.part)?;
        let mut by_id: HashMap<String, opc::Relationship> = HashMap::new();
        for r in rels.all() {
            if !copyable_rel(&r) {
                bail!(
                    "edit: sheet {}: a relationship of type {} is not copied",
                    from.name,
                    r.type_
                );
            }
            by_id.entry(r.id.clone()).or_insert(r);
        }
        let ref_ = self.add_worksheet(name, text.as_bytes())?;
        if by_id.is_empty() {
            return Ok(ref_);
        }
        let rels_name = rels.name();
        let src = text_of(self.pkg.part(&rels_name)?.text()?);
        let mut edits = Vec::new();
        let tables: HashMap<String, &str> = tables
            .iter()
            .map(|t| (opc::part_key(&t.part), t.text.as_str()))
            .collect();
        // The target of each part's copy, by part key.
        let mut copied: HashMap<String, String> = HashMap::new();
        // The copies of the tables by number, the first free ones.
        let (dir, prefix) = parts_dir(&ref_.part);
        let mut added: Vec<(String, &[u8])> = Vec::new();
        let mut last = 0;
        let mut i = 0;
        while i < src.len() as i64 {
            let t = xmlscan::next(&src, i)
                .map_err(|err| errorf!(wrap err; "edit: {rels_name}: {err}"))?;
            i = t.end;
            if !t.is_element() || t.local(&src) != "Relationship" {
                continue;
            }
            let id = xmlscan::find_attr(&src, t, "Id")
                .map(|a| a.value(&src))
                .unwrap_or_default();
            let Some(r) = by_id.get(&*id).filter(|r| !r.external()) else {
                continue;
            };
            let Ok(part) = rels.target_part(r) else {
                continue; // kept as it is (the defect the input had)
            };
            let target = match copied.entry(opc::part_key(&part)) {
                Entry::Occupied(e) => e.get().clone(),
                Entry::Vacant(e) => {
                    let target = match tables.get(e.key()) {
                        Some(text) => {
                            let (n, part) = first_free_from(&self.pkg, last + 1, |n| {
                                path::join(&[&dir, "tables", &format!("table{n}.xml")])
                            });
                            last = n;
                            added.push((part, text.as_bytes()));
                            format!("{prefix}tables/table{n}.xml")
                        }
                        None => self.copy_printer_settings(&rels, r, &from.part, &ref_.part)?,
                    };
                    e.insert(target).clone()
                }
            };
            if target.is_empty() {
                continue;
            }
            let tag = xmlscan::edit_tag(
                &src,
                t,
                &[xmlscan::AttrEdit {
                    name: "Target".into(),
                    value: target,
                    remove: false,
                }],
            )?;
            edits.push(xmlscan::Edit {
                start: t.start,
                end: t.end,
                text: tag,
            });
        }
        self.add_parts(&added, ctypes::CT_SPREADSHEETML_TABLE)?;
        let out = xmlscan::apply(&src, &mut edits)?;
        self.add_part(
            &opc::rels_name(&ref_.part),
            out.as_bytes(),
            ctypes::CT_PACKAGE_RELATIONSHIPS,
        )?;
        Ok(ref_)
    }

    /// copyPrinterSettings copies the printer settings part relationship r
    /// of the sheet part from targets to a new part beside it, and returns
    /// the target the copy's relationship takes from sheet part to: relative
    /// as r's when both sheets share a folder, else absolute. It returns ""
    /// when r's part is missing (the relationship is kept as it is).
    pub(crate) fn copy_printer_settings(
        &self,
        rels: &opc::Rels,
        r: &opc::Relationship,
        from: &str,
        to: &str,
    ) -> std::result::Result<String, gostd::Error> {
        // A target that does not resolve to a part is kept as it is (the
        // defect the input had).
        let part = match rels.target_part(r) {
            Ok(part) if self.pkg.has(&part) => part,
            _ => return Ok(String::new()),
        };
        let data = self.pkg.part(&part)?.bytes()?;
        let (dir, ext) = (path::dir(&part), path::ext(&part));
        let (_, name) = first_free(&self.pkg, |n| format!("{dir}/printerSettings{n}{ext}"));
        self.add_part(&name, &data, ctypes::CT_SPREADSHEETML_PRINTER_SETTINGS)?;
        let target = match index_any(&r.target, "#?") {
            Some(i) => &r.target[..i],
            None => &r.target,
        };
        if target.starts_with('/') || path::dir(from) != path::dir(to) {
            return Ok(name);
        }
        Ok(path::join(&[&path::dir(target), path::base(&name)]))
    }
}

/// NameCopy is one definedName CopyDefinedNames copies: the Index-th
/// definedName in document order (DefinedNames' order), given Text as
/// its formula.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NameCopy {
    pub index: i64,
    pub text: String,
}

impl Workspace {
    /// CopyDefinedNames appends, in the order of copies, a copy of each
    /// named definedName scoped to sheet, with its Text as the formula:
    /// every attribute but localSheetId is kept as stored, in its order. A
    /// name already in that scope (ignoring case, as strings.EqualFold, so
    /// one copied earlier counts) is an error; so is an index past the last
    /// definedName; a scope sheet the workbook does not have is
    /// ErrNotFound. It reads the names once, so its cost is linear in the
    /// names, not in the names times the copies.
    pub fn copy_defined_names(
        &self,
        sheet: &str,
        copies: &[NameCopy],
    ) -> std::result::Result<(), gostd::Error> {
        if copies.is_empty() {
            return Ok(());
        }
        let ref_ = self
            .sheet_ref(sheet)
            .ok_or_else(|| not_in_book("sheet", sheet))?;
        let root = self.names_root()?;
        let Some(c) = main_child(root, "definedNames") else {
            bail!("edit: no definedName {}", copies[0].index);
        };
        // One pass: the elements by index, and the names already in the
        // scope, keyed by their simple case fold (equal exactly when
        // strings::equal_fold is, as find_name compares). The scope of an
        // entry is the sheet at its localSheetId; sheet names are unique
        // ignoring case, so that is ref_.index.
        let nsheets = self.sheets.borrow().len() as i64;
        let els = defined_name_els(c);
        let mut taken: HashSet<String> = xlsx_sml::defined_names(c, nsheets)
            .iter()
            .filter(|n| n.local == ref_.index)
            .map(|n| casefold::simple(&n.name))
            .collect();
        let mut frags = Vec::with_capacity(copies.len());
        for cp in copies {
            let Some(e) = usize::try_from(cp.index).ok().and_then(|i| els.get(i)) else {
                bail!("edit: no definedName {}", cp.index);
            };
            let name = e.attr("name").unwrap_or_default();
            if !taken.insert(casefold::simple(&name)) {
                bail!("edit: the name {name} exists in sheet {}", ref_.name);
            }
            let mut wr = Writer::default();
            wr.start("definedName");
            for (q, v) in e.attrs_seq() {
                if q == "xmlns" || q.starts_with("xmlns:") {
                    continue;
                }
                if q == "localSheetId" {
                    wr.attr(q, &ref_.index.to_string());
                } else {
                    wr.attr(q, &v);
                }
            }
            wr.text(&cp.text);
            wr.end();
            frags.push(wr.string()?);
        }
        self.workbook_handle()?;
        self.insert_small_each(&self.wb, c, "x:CT_DefinedNames", "definedName", &frags)
    }
}
