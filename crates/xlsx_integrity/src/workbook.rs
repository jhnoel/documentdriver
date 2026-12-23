use crate::*;
use gostd::{strings, unicode};
use ooxml_tree::Node;
use std::collections::{BTreeMap, BTreeSet};

impl Checker {
    /// checkWorkbook checks workbook.xml and returns its sheets with the parts
    /// they name.
    pub(crate) fn check_workbook(&self, wb: &str, rels: Option<&opc::Rels>) -> Vec<SheetInfo> {
        let Some(doc) = self.tree(wb) else {
            return Vec::new();
        };
        let root = doc.root();
        if root.is_some_and(|r| r.is(xlsx_sml::NS_STRICT, "workbook")) {
            // Strict OOXML: another vocabulary, which nothing here reads.
            self.f.add(
                PACKAGE_STRICT,
                wb,
                "",
                "the workbook is Strict OOXML, which is not checked",
            );
            return Vec::new();
        }
        let Some(root) = root.filter(|r| r.is(xlsx_sml::NS_MAIN, "workbook")) else {
            self.f.add(WORKBOOK_ROOT, wb, "", "root is not workbook");
            return Vec::new();
        };
        let mut out = Vec::new();
        let (mut names, mut ids, mut rids) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut visible = false;
        let mut n = 0;
        let by_id = xlsx_sml::rels_by_id(rels); // one pass: Rels.Get walks every relationship
        if let Some(sheets) = root.child(xlsx_sml::NS_MAIN, "sheets") {
            for e in sheets.elements_seq() {
                if !e.is(xlsx_sml::NS_MAIN, "sheet") {
                    continue;
                }
                n += 1;
                let mut info = SheetInfo {
                    name: attr(e, "name").into_owned(),
                    ..SheetInfo::default()
                };
                self.check_sheet_name(wb, &info.name, &mut names);
                let id = attr(e, "sheetId");
                if !id.is_empty() && !ids.insert(id.clone()) {
                    self.f.add(
                        SHEET_ID_DUPLICATE,
                        wb,
                        &id,
                        &format!("sheetId {id} is used twice"),
                    );
                }
                if matches!(&*attr(e, "state"), "" | "visible") {
                    visible = true;
                }
                let rid = e.attr_ns(xlsx_sml::NS_REL, "id").unwrap_or_default();
                if !rid.is_empty() && !rids.insert(rid.clone()) {
                    self.f.add(
                        SHEET_RID_DUPLICATE,
                        wb,
                        &rid,
                        &format!("r:id {rid} is used twice"),
                    );
                }
                match (rel_of(&by_id, &rid), rels) {
                    (None, _) => {
                        let detail = format!(
                            "sheet {} has r:id {rid}, which names no relationship",
                            info.name
                        );
                        self.f.add(
                            SHEET_RID_UNRESOLVED,
                            wb,
                            &strings::to_lower(&info.name),
                            &detail,
                        );
                    }
                    (Some(r), Some(rels)) if !r.external() => {
                        if let Ok(p) = rels.target_part(r)
                            && self.present(&p, wb)
                        {
                            info.part = p;
                            info.is_cell = ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_WORKSHEET);
                        }
                    }
                    _ => {}
                }
                out.push(info);
            }
        }
        if n == 0 {
            self.f
                .add(WORKBOOK_NO_SHEETS, wb, "", "the workbook has no sheets");
        } else if !visible {
            self.f
                .add(WORKBOOK_NO_VISIBLE, wb, "", "every sheet is hidden");
        }
        self.check_defined_names(wb, root, n);
        out
    }
}

/// relOf returns the relationship named id and whether it exists.
pub(crate) fn rel_of<'a>(
    by_id: &'a BTreeMap<String, opc::Relationship>,
    id: &str,
) -> Option<&'a opc::Relationship> {
    by_id.get(id).filter(|_| !id.is_empty())
}

impl Checker {
    /// checkSheetName applies Excel's rules to a sheet name: not empty, at
    /// most 31 characters, none of : \ / ? * [ ], no apostrophe at either end
    /// and not "History" (reserved), unique ignoring case.
    pub(crate) fn check_sheet_name(&self, wb: &str, name: &str, seen: &mut BTreeSet<String>) {
        let key = strings::to_lower(name);
        if seen.contains(&key) {
            self.f.add(
                SHEET_NAME_DUPLICATE,
                wb,
                &key,
                &format!("sheet name {name} is used twice (case ignored)"),
            );
        }
        if name.is_empty() {
            self.f
                .add(SHEET_NAME_INVALID, wb, "", "a sheet has no name");
        } else if strings::contains_any(name, ":\\/?*[]") {
            self.f.add(
                SHEET_NAME_INVALID,
                wb,
                &key,
                &format!("sheet name {name} has a character Excel refuses"),
            );
        }
        if utf16_len(name) > MAX_SHEET_NAME {
            self.f.add(
                LIMIT_SHEET_NAME,
                wb,
                &key,
                &format!("sheet name {name} is longer than 31 characters"),
            );
        }
        if name.starts_with('\'') || name.ends_with('\'') {
            self.f.add(
                SHEET_NAME_APOSTROPHE,
                wb,
                &key,
                &format!("sheet name {name} starts or ends with an apostrophe"),
            );
        }
        if key == "history" {
            self.f
                .add(SHEET_NAME_HISTORY, wb, "", "sheet name History is reserved");
        }
        seen.insert(key);
    }

    /// checkDefinedNames checks the names of the workbook: unique per scope
    /// ignoring case, valid, not shaped like a cell reference, with a sheet
    /// scope that exists. What a name refers to is not lexed (pending).
    pub(crate) fn check_defined_names(&self, wb: &str, root: Node, nsheets: i64) {
        let Some(el) = root.child(xlsx_sml::NS_MAIN, "definedNames") else {
            return;
        };
        // A sheet scope is keyed by the sheet's sheetId, not its tab index:
        // a duplicate the input has keeps its key when sheet.reorder moves
        // the sheet and renumbers localSheetId.
        let ids: Vec<i64> = xlsx_sml::sheet_entries(root.child(xlsx_sml::NS_MAIN, "sheets"))
            .into_iter()
            .map(|s| s.sheet_id)
            .collect();
        let mut seen = BTreeSet::new();
        let mut n = 0;
        for e in el.elements_seq() {
            if !e.is(xlsx_sml::NS_MAIN, "definedName") {
                continue;
            }
            n += 1;
            let name = attr(e, "name");
            let lower = strings::to_lower(&name);
            let (mut scope, mut scope_key) = ("wb".to_string(), "wb".to_string());
            if let Some(v) = e.attr("localSheetId") {
                let id = xlsx_sml::parse_index(&v);
                if id.is_none_or(|id| id >= nsheets) {
                    self.f.add(
                        NAME_LOCAL_SHEET,
                        wb,
                        "",
                        &format!("name {name} has localSheetId {v} with {nsheets} sheets"),
                    );
                }
                scope_key = match id.and_then(|id| ids.get(id as usize)) {
                    Some(sheet_id) => format!("sheetId {sheet_id}"),
                    None => v.to_string(),
                };
                scope = v.into_owned();
            }
            let key = format!("{scope_key}|{lower}");
            if seen.contains(&key) {
                self.f.add(
                    NAME_DUPLICATE,
                    wb,
                    &key,
                    &format!("defined name {name} is used twice in scope {scope} (case ignored)"),
                );
            }
            seen.insert(key);
            if !valid_name(&name) {
                self.f.add(
                    NAME_INVALID,
                    wb,
                    &lower,
                    &format!("defined name {name} is not a valid name"),
                );
            } else if xlsx_formula::looks_like_cell_ref(&name) {
                self.f.add(
                    NAME_REF_SHAPED,
                    wb,
                    &lower,
                    &format!("defined name {name} looks like a cell reference"),
                );
            }
            if utf16_len(&name) > MAX_DEFINED_NAME {
                self.f.add(
                    LIMIT_DEFINED_NAME_SIZE,
                    wb,
                    "",
                    "defined name of more than 255 characters",
                );
            }
        }
        if n == 0 {
            self.f.add(
                NAME_EMPTY_CONTAINER,
                wb,
                "",
                "definedNames has no definedName",
            );
        }
    }
}

/// validName reports whether s can be a defined name: a letter, _ or \
/// first, then letters, digits, _ . \ and ?, no spaces.
pub(crate) fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.char_indices().all(|(i, r)| {
            unicode::is_letter(r)
                || r == '_'
                || r == '\\'
                || i > 0 && (unicode::is_digit(r) || r == '.' || r == '?')
        })
}
