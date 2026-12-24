use crate::*;
use gostd::strings::equal_fold;
use gostd::{bail, errorf, path};
use ooxml_ctypes as ctypes;
use ooxml_splice::Writer;
use ooxml_tree::Node;
use std::rc::Rc;
use xlsx_sml::main_child;

/// DefinedName is one <definedName> as stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefinedName {
    /// Name is @name; Sheet the scope sheet's name ("" for workbook scope,
    /// and for a localSheetId that names no sheet: LocalID then says
    /// which); Text the stored formula; Hidden @hidden.
    pub name: String,
    pub sheet: String,
    pub text: String,
    /// -1 when absent
    pub local_id: i64,
    pub hidden: bool,
}

impl Workspace {
    /// namesRoot returns the workbook tree's root, or its load error.
    pub(crate) fn names_root(&self) -> std::result::Result<Node, gostd::Error> {
        self.workbook_tree()?
            .root()
            .ok_or_else(|| errorf!("edit: the workbook has no root element"))
    }

    /// DefinedNames returns the workbook's defined names in document order.
    pub fn defined_names(&self) -> std::result::Result<Vec<DefinedName>, gostd::Error> {
        let root = self.names_root()?;
        let Some(c) = main_child(root, "definedNames") else {
            return Ok(Vec::new());
        };
        let nsheets = self.sheets.borrow().len() as i64;
        let entries = xlsx_sml::defined_names(c, nsheets);
        let sheets = self.sheets.borrow();
        Ok(entries
            .into_iter()
            .map(|n| DefinedName {
                sheet: if n.local >= 0 {
                    sheets[n.local as usize].name.clone()
                } else {
                    String::new()
                },
                name: n.name,
                text: n.text,
                local_id: n.local,
                hidden: n.hidden,
            })
            .collect())
    }

    /// findName returns the definedName element named name in scope sheet
    /// ("" for workbook scope), ignoring case. A name whose localSheetId is
    /// invalid (LocalID -2) is in no scope: it matches neither a sheet nor
    /// the workbook.
    pub(crate) fn find_name(
        &self,
        name: &str,
        sheet: &str,
    ) -> std::result::Result<Option<Node>, gostd::Error> {
        let root = self.names_root()?;
        let Some(c) = main_child(root, "definedNames") else {
            return Ok(None);
        };
        let nsheets = self.sheets.borrow().len() as i64;
        let entries = xlsx_sml::defined_names(c, nsheets);
        let k = entries.iter().position(|n| {
            if !equal_fold(&n.name, name) {
                return false;
            }
            let scope = if n.local >= 0 {
                self.sheets.borrow()[n.local as usize].name.clone()
            } else {
                String::new()
            };
            equal_fold(&scope, sheet) && (!sheet.is_empty() || n.local == -1)
        });
        let Some(k) = k else {
            return Ok(None);
        };
        // The k-th entry is the k-th definedName child in the namespace
        // xlsx_sml::defined_names counts, so the same count finds its element.
        Ok(c.elements_seq()
            .filter(|e| e.is(c.space(), "definedName"))
            .nth(k))
    }

    /// AddDefinedName appends <definedName name localSheetId?>text</definedName>
    /// to definedNames (made in x:CT_Workbook order when missing). A name
    /// already in that scope (ignoring case) is an error (the op refuses
    /// first); a scope sheet the workbook does not have is ErrNotFound.
    pub fn add_defined_name(
        &self,
        name: &str,
        sheet: &str,
        text: &str,
    ) -> std::result::Result<(), gostd::Error> {
        self.add_defined_name_(name, sheet, text, false)
    }

    /// addDefinedName is AddDefinedName, with hidden="1" written after the
    /// scope when hidden is set (the attribute order Excel writes).
    pub(crate) fn add_defined_name_(
        &self,
        name: &str,
        sheet: &str,
        text: &str,
        hidden: bool,
    ) -> std::result::Result<(), gostd::Error> {
        if self.find_name(name, sheet)?.is_some() {
            bail!("edit: the name {name} exists");
        }
        let mut wr = Writer::default();
        wr.start("definedName");
        wr.attr("name", name);
        if !sheet.is_empty() {
            let r = self
                .sheet_ref(sheet)
                .ok_or_else(|| not_in_book("sheet", sheet))?;
            wr.attr("localSheetId", &r.index.to_string());
        }
        if hidden {
            wr.attr("hidden", "1");
        }
        wr.text(text);
        wr.end();
        let frag = wr.string()?;
        self.workbook_handle()?;
        let root = self.names_root()?;
        match main_child(root, "definedNames") {
            None => {
                let frag = format!("<definedNames>{frag}</definedNames>");
                self.insert_small(&self.wb, root, "x:CT_Workbook", "definedNames", &frag)
            }
            Some(c) => self.insert_small(&self.wb, c, "x:CT_DefinedNames", "definedName", &frag),
        }
    }

    /// SetDefinedName replaces the stored formula of the name (keeping its
    /// attributes); ErrNotFound when there is none.
    pub fn set_defined_name(
        &self,
        name: &str,
        sheet: &str,
        text: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let e = self
            .find_name(name, sheet)?
            .ok_or_else(|| not_in_book("name", name))?;
        self.workbook_handle()?.set_text(e, text)
    }

    /// DeleteDefinedName removes the name, and definedNames when it empties
    /// (survey R7); ErrNotFound when there is none.
    pub fn delete_defined_name(
        &self,
        name: &str,
        sheet: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let e = self
            .find_name(name, sheet)?
            .ok_or_else(|| not_in_book("name", name))?;
        let h = self.workbook_handle()?;
        let parent = e.parent();
        h.remove_node(e)?;
        match parent {
            Some(parent) if !parent.has_elements() => h.remove_node(parent),
            _ => Ok(()),
        }
    }
}

/// NameText is a new stored formula for the Index-th definedName in
/// document order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NameText {
    pub index: i64,
    pub text: String,
}

impl Workspace {
    /// SetDefinedNameTexts rewrites the stored formula of each named
    /// definedName (the structural shift's write-back of shift.DefinedName,
    /// and sheet.rename's and sheet.delete's), in one walk of the names and with one workbook handle,
    /// so its cost is linear in the names, not in the names times the
    /// edits; edits are in ascending Index order. An edit whose text the
    /// name already has changes nothing; an index that is not ascending or
    /// past the last definedName is an error.
    pub fn set_defined_name_texts(
        &self,
        edits: &[NameText],
    ) -> std::result::Result<(), gostd::Error> {
        if edits.is_empty() {
            return Ok(());
        }
        let root = self.names_root()?;
        let mut left = edits.iter().peekable();
        let mut k = 0;
        let mut h: Option<Rc<ooxml_edit::Handle>> = None;
        if let Some(c) = main_child(root, "definedNames") {
            for e in c.elements_seq() {
                let Some(edit) = left.peek() else {
                    break;
                };
                if !e.is(c.space(), "definedName") {
                    continue;
                }
                if edit.index < k {
                    bail!("edit: definedName {} out of order", edit.index);
                }
                if k == edit.index {
                    if e.text() != edit.text {
                        let h = match &h {
                            Some(h) => h,
                            None => h.insert(self.workbook_handle()?),
                        };
                        h.set_text(e, &edit.text)?;
                    }
                    left.next();
                }
                k += 1;
            }
        }
        match left.peek() {
            Some(edit) => Err(errorf!("edit: no definedName {}", edit.index)),
            None => Ok(()),
        }
    }

    /// AddSheet adds an empty worksheet named name after the last sheet: the
    /// part worksheets/sheetN.xml beside the workbook part
    /// (/xl/worksheets/sheetN.xml for /xl/workbook.xml; the first free N) holding
    /// BlankWorksheet in the workbook's namespace, its content-type override,
    /// a workbook relationship and a <sheet> entry (sheetId the largest plus
    /// one), then ReloadBook. The caller checks the name.
    pub fn add_sheet(&self, name: &str) -> std::result::Result<SheetRef, gostd::Error> {
        let root = self.names_root()?;
        self.add_worksheet(name, blank_worksheet(root.space()).as_bytes())
    }

    /// addWorksheet adds the worksheet part /xl/worksheets/sheetN.xml (the
    /// first free N) holding data, its content-type override, a workbook
    /// relationship and a <sheet> entry named name after the last one
    /// (sheetId the largest plus one), then ReloadBook. It returns the new
    /// entry.
    pub(crate) fn add_worksheet(
        &self,
        name: &str,
        data: &[u8],
    ) -> std::result::Result<SheetRef, gostd::Error> {
        // Beside the workbook part, wherever the package keeps it, so that
        // the relationship's relative target names the part added.
        let dir = path::dir(&self.wb);
        let part = first_free(&self.pkg, |n| {
            path::join(&[&dir, "worksheets", &format!("sheet{n}.xml")])
        })
        .1;
        self.add_part(&part, data, ctypes::CT_SPREADSHEETML_WORKSHEET)?;
        self.add_sheet_entry(name, &part)
    }

    /// worksheetRelType returns the type of a new worksheet's relationship in
    /// rels, the workbook's: ctypes.RelWorksheet, and in a Strict workbook
    /// that type in the vocabulary of the first sheet's relationship
    /// (ctypes.Rebase).
    fn worksheet_rel_type(&self, rels: &opc::Rels) -> gostd::Result<String> {
        let root = self.workbook_tree()?.root();
        let strict = root.is_some_and(|r| r.space() == xlsx_sml::NS_STRICT);
        let rebased = |s: &SheetRef| {
            let r = rels
                .get(&s.rid)
                .filter(|_| s.kind != SheetKind::KindMissing)?;
            ctypes::rebase(&r.type_, ctypes::REL_WORKSHEET)
        };
        let of_sheet = if strict {
            self.sheets.borrow().iter().find_map(rebased)
        } else {
            None
        };
        Ok(of_sheet.unwrap_or_else(|| ctypes::REL_WORKSHEET.into()))
    }

    /// addSheetEntry adds a workbook relationship (worksheetRelType) to the
    /// worksheet part
    /// and a <sheet> entry named name for it after the last one (sheetId the
    /// largest plus one), then ReloadBook. The relationship's target is
    /// relative to the workbook's folder when the part is under it (as
    /// Excel writes worksheets/sheetN.xml), else absolute.
    pub(crate) fn add_sheet_entry(
        &self,
        name: &str,
        part: &str,
    ) -> std::result::Result<SheetRef, gostd::Error> {
        let dir = path::dir(&self.wb) + "/";
        let target = part.strip_prefix(dir.as_str()).unwrap_or(part);
        let rels = self.pkg.rels(&self.wb)?;
        self.core.declare_part(&rels.name());
        let rid = rels.add(&self.worksheet_rel_type(&rels)?, target, false)?;
        let id = self.sheets.borrow().iter().map(|s| s.id).fold(0, i64::max);
        let h = self.workbook_handle()?;
        let Some(sheets) = main_child(h.elem(0), "sheets") else {
            bail!("edit: the workbook has no sheets element");
        };
        let mut wr = Writer::default();
        wr.start("sheet");
        wr.attr("name", name);
        wr.attr("sheetId", &id.wrapping_add(1).to_string());
        let (rp, rel_ns) = rel_prefix(sheets);
        if !rp.is_empty() {
            wr.attr(&format!("{rp}:id"), &rid);
        } else {
            // The workbook declares the namespace only on each entry, as
            // some writers do: the new entry declares it the same way.
            wr.attr("r:id", &rid);
            wr.attr("xmlns:r", rel_ns);
        }
        wr.end();
        let frag = wr.string()?;
        self.insert_small(&self.wb, sheets, "x:CT_Sheets", "sheet", &frag)?;
        self.reload_book()?;
        Ok(self.sheet_ref(name).unwrap_or_default())
    }
}

/// relPrefix returns the prefix bound at n to a relationships namespace
/// (Transitional, then Strict) and that namespace; "" and the namespace
/// matching n's own (Strict's for a Strict workbook) when none is bound.
pub(crate) fn rel_prefix(n: Node) -> (&'static str, &'static str) {
    for u in [xlsx_sml::NS_REL, xlsx_sml::NS_REL_STRICT] {
        if let Some(p) = n.lookup_namespace(u).filter(|p| !p.is_empty()) {
            return (p, u);
        }
    }
    if n.space() == xlsx_sml::NS_STRICT {
        return ("", xlsx_sml::NS_REL_STRICT);
    }
    ("", xlsx_sml::NS_REL)
}

/// BlankWorksheet is the worksheet sheet.add writes, in namespace ns.
pub fn blank_worksheet(ns: &str) -> String {
    [
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        "\n",
        r#"<worksheet xmlns=""#,
        ns,
        r#""><dimension ref="A1"/><sheetViews><sheetView workbookViewId="0"/></sheetViews>"#,
        r#"<sheetFormatPr defaultRowHeight="15"/><sheetData/>"#,
        r#"<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/></worksheet>"#,
    ]
    .concat()
}

impl Workspace {
    /// RenameSheet sets the sheet entry's name (the caller checks it and
    /// rewrites the references), then ReloadBook.
    pub fn rename_sheet(&self, old: &str, name: &str) -> std::result::Result<(), gostd::Error> {
        let r = self
            .sheet_ref(old)
            .ok_or_else(|| not_in_book("sheet", old))?;
        let h = self.workbook_handle()?;
        let entry = main_child(h.elem(0), "sheets").and_then(|sheets| {
            sheets
                .elements_seq()
                .filter(|e| e.is(sheets.space(), "sheet"))
                .nth(r.index as usize)
        });
        let Some(e) = entry else {
            bail!("edit: sheet entry {} is gone", r.index);
        };
        // The input's name back is the input's bytes (R2(b)).
        if h.original_attr(e, "name").is_some_and(|was| was == name) {
            h.restore_attr(e, "name")?;
        } else {
            h.set_node_attr(e, "name", name)?;
        }
        self.reload_book()
    }

    /// PartText returns a small part's current bytes as text, for kernels
    /// that read it (drawings, comments, pivot caches, tables); "" and no
    /// error for a part the package does not have.
    pub fn part_text(&self, part: &str) -> std::result::Result<String, gostd::Error> {
        if !self.pkg.has(part) {
            return Ok(String::new());
        }
        if self.is_big(part) {
            bail!("edit: {part} is read through Sheet");
        }
        Ok(text_of(self.pkg.part(part)?.text()?))
    }

    /// SetPartText replaces a small part that no tree edit of this plan has
    /// touched (a table part, rewritten by shift.Table) with text, declared
    /// as a whole. Text equal to the current bytes changes nothing.
    pub fn set_part_text(&self, part: &str, text: &str) -> std::result::Result<(), gostd::Error> {
        if self.is_big(part) || opc::part_key(part) == opc::part_key(&self.wb) {
            bail!("edit: {part} is not replaced whole");
        }
        if self.part_text(part)? == text {
            return Ok(());
        }
        if let Err(err) = ooxml_tree::check(text.as_bytes()) {
            return Err(errorf!(wrap err; "edit: {part}: {err}"));
        }
        let pt = self.pkg.part(part)?;
        self.core.declare_part(part);
        pt.set_bytes(text.as_bytes());
        Ok(())
    }
}

/// not_in_book is ErrNotFound naming the kind ("sheet", "name") and the
/// name that is missing.
pub(crate) fn not_in_book(kind: &str, name: &str) -> gostd::Error {
    let err = err_not_found();
    errorf!(wrap err; "{err}: {kind} {name}")
}

/// first_free returns the first n from 1 for which the package has no
/// part called name(n) and none that holds its relationships (one left behind
/// by a part that is gone would become the new part's), and that name.
pub(crate) fn first_free(pkg: &opc::Package, name: impl Fn(i64) -> String) -> (i64, String) {
    first_free_from(pkg, 1, name)
}

/// first_free_from is first_free from the number from on: who adds many
/// parts goes on after the last one.
pub(crate) fn first_free_from(
    pkg: &opc::Package,
    from: i64,
    name: impl Fn(i64) -> String,
) -> (i64, String) {
    let mut n = from;
    loop {
        let part = name(n);
        if !pkg.has(&part) && !pkg.has(&opc::rels_name(&part)) {
            return (n, part);
        }
        n += 1;
    }
}

/// text_of returns a part's bytes as text. The first byte that is not
/// UTF-8 becomes U+0001, which XML refuses: whatever parses the text refuses
/// it where it would refuse the bytes, and it is never written back.
pub(crate) fn text_of(b: Vec<u8>) -> String {
    String::from_utf8(b).unwrap_or_else(|e| {
        let (good, bad) = e.as_bytes().split_at(e.utf8_error().valid_up_to());
        let mut text = String::from_utf8_lossy(good).into_owned();
        text.push('\u{1}');
        text.push_str(&String::from_utf8_lossy(&bad[1..]));
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_worksheet_is_in_the_namespace() {
        let x = blank_worksheet(xlsx_sml::NS_STRICT);
        assert!(x.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://purl.oclc.org/ooxml/spreadsheetml/main\"><dimension ref=\"A1\"/>"));
        assert!(x.ends_with("header=\"0.3\" footer=\"0.3\"/></worksheet>"));
    }

    /// A byte that is not UTF-8 is refused where the bytes would be.
    #[test]
    fn bytes_that_are_not_text_do_not_parse() {
        for bad in [
            &b"<x>\xc4\xb0\n<y a=\"\xed\xa0\x80\"/></x>"[..],
            b"<x>\n\xff</x>",
            b"<x/>\xc3",
        ] {
            let raw = ooxml_tree::check(bad).unwrap_err().to_string();
            assert_eq!(
                ooxml_tree::check(text_of(bad.to_vec()).as_bytes())
                    .unwrap_err()
                    .to_string(),
                raw
            );
        }
        assert_eq!(text_of("<x>\u{130}</x>".into()), "<x>\u{130}</x>");
    }

    #[test]
    fn a_missing_sheet_is_not_found() {
        let err = not_in_book("sheet", "Budget");
        assert!(err.is(&err_not_found()));
        assert_eq!(err.to_string(), "edit: not in the workbook: sheet Budget");
    }
}
