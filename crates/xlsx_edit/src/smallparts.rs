use crate::*;
use gostd::{bail, errorf};
use ooxml_ctypes as ctypes;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap};

impl Workspace {
    /// smallTree returns the tree of a small part of the working copy (the
    /// workbook, styles, a table). It refuses the parts the streaming rule
    /// keeps out of trees: worksheets and the shared strings.
    pub(crate) fn small_tree_(&self, part: &str) -> std::result::Result<Document, gostd::Error> {
        if self.is_big(part) {
            bail!("edit: {part} is never parsed into a tree");
        }
        self.core.tree(part)
    }
}

/// defaultStylesRoot returns the styleSheet root of DefaultStyles in
/// namespace ns, parsed on its own: the lists a workbook without a styles
/// part plans against before the part is added (Workspace.Styles).
pub(crate) fn default_styles_root(ns: &str) -> std::result::Result<Node, gostd::Error> {
    let doc = ooxml_tree::parse(default_styles(ns).as_bytes())
        .map_err(|err| errorf!(wrap err; "edit: the default styles part: {err}"))?;
    doc.root()
        .ok_or_else(|| errorf!("edit: the default styles part has no root"))
}

/// mainPartError is the error for the workbook part called name ("" when
/// no relationship names one) that cannot be found or read, because of
/// cause: opc's one wording (rule R7).
pub(crate) fn main_part_error(name: &str, cause: Option<gostd::Error>) -> gostd::Error {
    let kind = xlsx_sml::MAIN_KIND.to_string();
    if name.is_empty() {
        return gostd::Error::of(opc::MainPartError {
            kind,
            ..Default::default()
        });
    }
    gostd::Error::of(opc::MainPartError {
        kind,
        name: name.into(),
        err: cause,
        ..Default::default()
    })
}

impl Workspace {
    /// readBook reads the workbook tree: its sheets in tab order (with their
    /// relationship's part and kind), workbookPr@date1904 and
    /// calcPr@fullCalcOnLoad. A sheet whose relationship or part is missing
    /// is listed with Part "" (an op on it is unreadable_target).
    pub(crate) fn read_book(&self) -> std::result::Result<(), gostd::Error> {
        let doc = self
            .small_tree_(&self.wb)
            .map_err(|err| main_part_error(&self.wb, Some(err)))?;
        let root = doc
            .root()
            .filter(|r| xlsx_sml::is_main(r.space()) && r.local() == "workbook");
        let Some(root) = root else {
            return Err(gostd::Error::of(self.pkg.wrong_root(
                xlsx_sml::MAIN_KIND,
                &self.wb,
                "workbook",
            )));
        };
        let rels = self.pkg.rels(&self.wb)?;
        // One pass over the relationships: Rels::get walks them all, so a
        // get per sheet is quadratic in the sheets, hence rels_by_id, built once.
        let by_id = xlsx_sml::rels_by_id(Some(&rels));
        let mut sheets: Vec<SheetRef> = Vec::new();
        self.date1904.set(false);
        for e in root.elements_seq() {
            if !xlsx_sml::is_main(e.space()) {
                continue;
            }
            match e.local() {
                "workbookPr" => self
                    .date1904
                    .set(xlsx_sml::is_true(&e.attr("date1904").unwrap_or_default())),
                "calcPr" => self.full_calc.set(xlsx_sml::is_true(
                    &e.attr("fullCalcOnLoad").unwrap_or_default(),
                )),
                "sheets" => {
                    for ent in xlsx_sml::sheet_entries(e) {
                        let (part, kind, _) =
                            xlsx_sml::resolve_sheet(&ent, Some(&rels), &by_id, &self.pkg);
                        sheets.push(SheetRef {
                            index: sheets.len() as i64,
                            name: ent.name,
                            state: ent.state,
                            id: ent.sheet_id,
                            rid: ent.rid,
                            part,
                            kind: match kind {
                                xlsx_sml::SheetKind::KindWorksheet => SheetKind::KindWorksheet,
                                xlsx_sml::SheetKind::KindChartsheet => SheetKind::KindChartsheet,
                                xlsx_sml::SheetKind::KindMissing => SheetKind::KindMissing,
                                _ => SheetKind::KindOther,
                            },
                        });
                    }
                }
                _ => {}
            }
        }
        for s in &sheets {
            if !s.part.is_empty() && s.kind == SheetKind::KindWorksheet {
                let key = opc::part_key(&s.part);
                self.big.borrow_mut().insert(key, true);
            }
        }
        self.sheets.replace(sheets);
        for r in rels.all() {
            if ctypes::is(&r.type_, ctypes::REL_SHARED_STRINGS)
                && !r.external()
                && let Ok(p) = rels.target_part(&r)
            {
                let key = opc::part_key(&p);
                self.big.borrow_mut().insert(key, true);
                self.sst.replace(p);
            }
        }
        Ok(())
    }
}

/// TableRef is one table (a ListObject) as its part stores it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TableRef {
    /// Name is table@displayName (the name formulas and `table:` use);
    /// Part the table part; Sheet the name of the sheet it is on.
    pub name: String,
    pub part: String,
    pub sheet: String,
    /// Ref is table@ref, normalised (header and totals rows included).
    pub ref_: xlsx_formula::Range,
    /// HeaderRows is headerRowCount (default 1); TotalsRows totalsRowCount
    /// (default 0).
    pub header_rows: i64,
    pub totals_rows: i64,
    /// Columns are the tableColumn names, in order.
    pub columns: Vec<String>,
}

impl Workspace {
    /// TableNamed returns the stored name of the workbook's table named name
    /// (ignoring case), and None when no worksheet has one. A worksheet
    /// whose tables cannot be read is passed over. The names are read once
    /// and again after a part is added or deleted.
    pub fn table_named(&self, name: &str) -> Option<String> {
        let mut names = self.table_names.borrow_mut();
        let names = names.get_or_insert_with(|| {
            let mut names = HashMap::new();
            for s in self.sheets() {
                if s.kind != SheetKind::KindWorksheet {
                    continue;
                }
                for t in self.tables(&s.name).unwrap_or_default() {
                    names.entry(casefold::simple(&t.name)).or_insert(t.name);
                }
            }
            names
        });
        names.get(&casefold::simple(name)).cloned()
    }

    /// Tables returns the tables of sheet (by name, ignoring case), in the
    /// order of the sheet's relationships. A table part that cannot be read
    /// is left out: an op that needs it refuses on its own target.
    pub fn tables(&self, sheet_name: &str) -> std::result::Result<Vec<TableRef>, gostd::Error> {
        let r = self
            .sheet_ref(sheet_name)
            .ok_or_else(|| not_in_book("sheet", sheet_name))?;
        if r.part.is_empty() {
            return Ok(Vec::new());
        }
        let rels = self.pkg.rels(&r.part).map_err(|err| {
            gostd::Error::of(Unreadable {
                target: xlsx_model::sheet_id(&r.name),
                detail: format!("its relationships cannot be read: {err}"),
            })
        })?;
        let mut out = Vec::new();
        for rel in rels.all() {
            // ctypes::is, as read finds tables: Strict files use the
            // purl.oclc.org relationship type.
            if !ctypes::is(&rel.type_, ctypes::REL_TABLE) || rel.external() {
                continue;
            }
            let Ok(p) = rels.target_part(&rel) else {
                continue;
            };
            if !self.pkg.has(&p) {
                continue;
            }
            let Ok(doc) = self.small_tree_(&p) else {
                continue;
            };
            let Ok(tbl) = xlsx_sml::parse_table(doc.root()) else {
                continue;
            };
            out.push(TableRef {
                name: tbl.name,
                part: p,
                sheet: r.name.clone(),
                ref_: tbl.ref_,
                header_rows: tbl.header_rows,
                totals_rows: tbl.totals_rows,
                columns: tbl.columns,
            });
        }
        Ok(out)
    }

    /// WorkbookTree returns the workbook part's tree for reading. Changes go
    /// through WorkbookHandle, which declares them.
    pub fn workbook_tree(&self) -> std::result::Result<Document, gostd::Error> {
        self.small_tree_(&self.wb)
    }

    /// SmallTree returns the tree of a small part (styles, a table, a
    /// drawing) for reading; a worksheet or the shared strings is refused.
    /// Changes go through the edit core (Core().Part), which declares them.
    pub fn small_tree(&self, part: &str) -> std::result::Result<Document, gostd::Error> {
        self.small_tree_(part)
    }

    /// insertSmall inserts frag, one element named local and its content,
    /// all written unprefixed (the main namespace is bound as the default
    /// while it parses), as the last member of its slot in container c
    /// (complex type typ) of small part part: the edit core's Parse, SlotEnd
    /// and Insert, so the element lands where the schema orders it, in the
    /// part's own main namespace (Transitional or Strict).
    pub(crate) fn insert_small(
        &self,
        part: &str,
        c: Node,
        typ: &str,
        local: &str,
        frag: &str,
    ) -> std::result::Result<(), gostd::Error> {
        self.insert_small_each(part, c, typ, local, &[frag])
    }

    /// insertSmallEach is insertSmall for several fragments, inserted in
    /// order as the last members of their slot: the slot's end is found
    /// once, so the cost is linear in the container and the fragments.
    pub(crate) fn insert_small_each(
        &self,
        part: &str,
        c: Node,
        typ: &str,
        local: &str,
        frags: &[impl AsRef<str>],
    ) -> std::result::Result<(), gostd::Error> {
        let ns = if c.space() == xlsx_sml::NS_STRICT {
            xlsx_sml::NS_STRICT
        } else {
            xlsx_sml::NS_MAIN
        };
        let scope = BTreeMap::from([(String::new(), ns.to_string())]);
        let mut nodes = Vec::with_capacity(frags.len());
        for frag in frags {
            let parsed = self.core.parse(c, frag.as_ref().as_bytes(), &scope)?;
            let [n] = parsed[..] else {
                bail!("edit: {local}: the fragment is not one element");
            };
            nodes.push(n);
        }
        let pos = self
            .core
            .slot_end(c, typ, &sml().name(local.to_string()), true, None, None)?;
        // slot_end's front is before the first later element, or the end:
        // inserting each node there keeps their order.
        for n in nodes {
            self.core.insert(part, pos, n, &[])?;
        }
        Ok(())
    }
}

impl Workspace {
    /// is_big reports whether part is one the streaming rule keeps out of
    /// trees: a worksheet or the shared strings.
    pub(crate) fn is_big(&self, part: &str) -> bool {
        let key = opc::part_key(part);
        self.big.borrow().contains_key(&key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_part_error_keeps_its_cause() {
        let cause = gostd::errors::new("broken");
        let err = main_part_error("/xl/workbook.xml", Some(cause.clone()));
        let e = err.downcast_ref::<opc::MainPartError>().unwrap();
        assert_eq!(
            (e.kind.as_str(), e.name.as_str()),
            ("workbook", "/xl/workbook.xml")
        );
        assert!(e.err.as_ref().unwrap().same(&cause));
        // With no part named, the cause is not told.
        let err = main_part_error("", Some(cause));
        let e = err.downcast_ref::<opc::MainPartError>().unwrap();
        assert!(e.name.is_empty() && e.err.is_none());
    }
}
