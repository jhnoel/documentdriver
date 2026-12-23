use crate::*;
use gostd::bail;
use ooxml_ctypes as ctypes;
use ooxml_tree::Node;
use std::collections::{BTreeMap, VecDeque};
use xlsx_sml::main_child;

/// Visit is told of an internal relationship and the part it names.
type Visit<'v> = &'v mut dyn FnMut(&opc::Relationship, &str);

/// SheetDeletion is what DeleteSheet removed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetDeletion {
    /// Names are the sheet-scoped defined names (definedName@name as
    /// stored) removed with the sheet, in document order.
    pub names: Vec<String>,
    /// Parts are the deleted parts: the sheet's part and the parts only it
    /// reached (OwnedParts).
    pub parts: Vec<String>,
}

impl Workspace {
    /// OwnedParts returns the index-th sheet's part and every part reachable
    /// from it through internal relationships that no other part reaches
    /// from the package's relationships, sorted by part key: its drawings and
    /// their charts and images, comments, VML, tables, pivot tables, printer
    /// settings. A part the rest of the package also reaches (a pivot cache,
    /// an image shared with another sheet) is not owned. When the walk cannot
    /// read some relationships part, or another sheet entry shares the
    /// sheet's part, it returns only what it can prove: the sheet's part
    /// alone, or nothing. A sheet whose part is missing owns nothing.
    pub fn owned_parts(&self, index: i64) -> std::result::Result<Vec<String>, gostd::Error> {
        let sheets = self.sheets.borrow().clone();
        if index < 0 || index >= sheets.len() as i64 {
            bail!("edit: sheet {index} outside {} sheets", sheets.len());
        }
        let part = &sheets[index as usize].part;
        if part.is_empty() || !self.pkg.has(part) {
            return Ok(Vec::new());
        }
        let key = opc::part_key(part);
        if sheets
            .iter()
            .any(|o| o.index != index && !o.part.is_empty() && opc::part_key(&o.part) == key)
        {
            return Ok(Vec::new());
        }
        let (alive, ok) = self.reach("/", &key, None);
        if !ok {
            return Ok(vec![part.clone()]);
        }
        // The map is in part key order, which is the order wanted.
        let (mine, _) = self.reach(part, "", None);
        Ok(mine
            .into_iter()
            .filter(|(k, _)| !alive.contains_key(k))
            .map(|(_, name)| name)
            .collect())
    }

    /// RelTargets returns the parts the package reaches through a
    /// relationship of one of types (ctypes.Is, so Strict types match), by
    /// key, from one walk of every relationships part reachable from the
    /// package's: charts by RelChart, pivot caches by
    /// RelPivotCacheDefinition. It is linear in the relationships, where a
    /// content-type lookup per part is not. ok is false when some
    /// relationships part did not parse.
    pub fn rel_targets(&self, types: &[&str]) -> Option<BTreeMap<String, String>> {
        let mut out = BTreeMap::new();
        let mut visit = |r: &opc::Relationship, target: &str| {
            if types.iter().any(|t| ctypes::is(&r.type_, t)) {
                out.insert(opc::part_key(target), target.to_string());
            }
        };
        let (_, ok) = self.reach("/", "", Some(&mut visit));
        ok.then_some(out)
    }

    /// reach walks internal relationships from source (a part, or "/" for
    /// the package) and returns the parts it reaches, by key: source itself
    /// when it is a part, never the part keyed skip, and only parts the
    /// package has. visit, when set, sees every internal relationship to a
    /// part the package has, once per relationship. ok is false when some
    /// relationships part did not parse (what it names is unknown).
    pub(crate) fn reach(
        &self,
        source: &str,
        skip: &str,
        visit: Option<Visit>,
    ) -> (BTreeMap<String, String>, bool) {
        let mut visit = visit;
        let mut seen = BTreeMap::new();
        let mut queue = VecDeque::from([source.to_string()]);
        if source != "/" {
            seen.insert(opc::part_key(source), source.to_string());
        }
        let mut ok = true;
        while let Some(src) = queue.pop_front() {
            let Ok(rels) = self.pkg.rels(&src) else {
                ok = false;
                continue;
            };
            for r in rels.all() {
                if r.external() {
                    continue;
                }
                let Ok(target) = rels.target_part(&r) else {
                    continue;
                };
                if !self.pkg.has(&target) {
                    continue;
                }
                if let Some(visit) = &mut visit {
                    visit(&r, &target);
                }
                let k = opc::part_key(&target);
                if k == skip || seen.contains_key(&k) {
                    continue;
                }
                seen.insert(k, target.clone());
                queue.push_back(target);
            }
        }
        (seen, ok)
    }

    /// DeleteSheet deletes the index-th sheet (tab order): its <sheet> entry,
    /// its workbook relationship, its part and the parts it owns
    /// (OwnedParts, each with its relationships part), then ReloadBook. What
    /// names a sheet by tab index follows: the sheet's own defined names
    /// (definedName@localSheetId equal to index) go, with definedNames when
    /// none is left, and a higher localSheetId drops by one; each
    /// workbookView's activeTab after the sheet drops by one, and one on the
    /// sheet moves to the sheet that takes its place (the one before when it
    /// was last), and firstSheet stays on a sheet. 0 is written by removing
    /// the attribute, as Excel writes it. The caller keeps a sheet visible,
    /// fixes the active tab's visibility and rewrites the references.
    pub fn delete_sheet(&self, index: i64) -> std::result::Result<SheetDeletion, gostd::Error> {
        let n = self.sheets.borrow().len() as i64;
        if n < 2 {
            bail!("edit: a workbook keeps one sheet");
        }
        let owned = self.owned_parts(index)?;
        self.part_refs.take();
        let ref_ = self.sheets.borrow()[index as usize].clone();
        let entry = self.sheet_entry(index)?;
        let h = self.workbook_handle()?;
        for r in self.refs_in.borrow_mut().iter_mut() {
            if r.id == ref_.id {
                r.id = -1;
            }
        }
        let root = h.elem(0);
        let mut del = SheetDeletion::default();
        if let Some(names) = main_child(root, "definedNames") {
            let mut gone = Vec::new();
            for e in names.elements_seq() {
                if !e.is(names.space(), "definedName") {
                    continue;
                }
                let Some(i) = e
                    .attr("localSheetId")
                    .and_then(|v| xlsx_sml::parse_index(&v))
                else {
                    continue;
                };
                if i == index {
                    gone.push(e);
                    del.names
                        .push(e.attr("name").unwrap_or_default().into_owned());
                } else if i > index {
                    h.set_node_attr(e, "localSheetId", &(i - 1).to_string())?;
                }
            }
            for e in &gone {
                h.remove_node(*e)?;
            }
            if !gone.is_empty() && !names.has_elements() {
                h.remove_node(names)?;
            }
        }
        if let Some(views) = main_child(root, "bookViews") {
            for e in views.elements_seq() {
                if !e.is(views.space(), "workbookView") {
                    continue;
                }
                for attr in ["activeTab", "firstSheet"] {
                    shift_tab(&h, e, attr, index, n)?;
                }
            }
        }
        h.remove_node(entry)?;
        if !ref_.rid.is_empty() {
            let rels = self.pkg.rels(&self.wb)?;
            self.core.declare_part(&rels.name());
            rels.remove(&ref_.rid);
        }
        if !ref_.part.is_empty() {
            let key = opc::part_key(&ref_.part);
            self.open.borrow_mut().remove(&key);
        }
        for part in owned {
            let rp = opc::rels_name(&part);
            if self.pkg.has(&rp) {
                self.delete_part(&rp)?;
            }
            self.delete_part(&part)?;
            del.parts.push(part);
        }
        self.reload_book()?;
        Ok(del)
    }
}

/// shiftTab moves a workbookView tab index attribute (activeTab,
/// firstSheet; absent is 0) for deleting sheet index of n: an index after
/// it drops by one, and any index stays below n-1. 0 removes the
/// attribute. A value that is not an index is left as it is.
pub(crate) fn shift_tab(
    h: &ooxml_edit::Handle,
    e: Node,
    attr: &str,
    index: i64,
    n: i64,
) -> std::result::Result<(), gostd::Error> {
    let v = e.attr(attr);
    let has = v.is_some();
    let cur = match v {
        Some(v) => match xlsx_sml::parse_index(&v) {
            Some(i) => i,
            None => return Ok(()),
        },
        None => 0,
    };
    let next = if cur > index { cur - 1 } else { cur }.min(n - 2);
    if next == cur && (has || next != 0) {
        return Ok(());
    }
    if next == 0 {
        if !has {
            return Ok(());
        }
        return h.remove_node_attr(e, attr);
    }
    h.set_node_attr(e, attr, &next.to_string())
}
