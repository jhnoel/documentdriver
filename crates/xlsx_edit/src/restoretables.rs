use crate::*;
use gostd::strings::{cut, trim_space};
use ooxml_ctypes as ctypes;
use ooxml_tree::Kind;
use ooxml_tree::Node;
use ooxml_xmlscan as xmlscan;
use std::collections::{HashMap, HashSet};

/// tableKey is what read and table.add say about a table: read's name,
/// range, header and totals rows and column names, and the style
/// table.add sets (tableStyleInfo@name), plus table@id, which must stay
/// unique.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TableKey {
    pub(crate) t: xlsx_sml::Table,
    pub(crate) style: String,
    pub(crate) id: String,
}

impl TableKey {
    /// same reports whether a and b read the same and have the same style.
    pub(crate) fn same(&self, b: &TableKey) -> bool {
        self.t.name == b.t.name
            && self.t.ref_ == b.t.ref_
            && self.t.header_rows == b.t.header_rows
            && self.t.totals_rows == b.t.totals_rows
            && self.t.columns == b.t.columns
            && self.style == b.style
    }
}

/// tableDrop is a table part a plan removed (Sheet.DropRelPart): the
/// sheet's part, the relationship id and table part, the part's input
/// bytes and key, and the detached Relationship and Override elements
/// with the element neighbours each had when it went.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TableDrop {
    pub(crate) sheet: String,
    pub(crate) rid: String,
    pub(crate) part: String,
    pub(crate) text: Vec<u8>,
    pub(crate) key: TableKey,
    pub(crate) rel: Option<Node>,
    pub(crate) rel_prev: Option<Node>,
    pub(crate) rel_next: Option<Node>,
    pub(crate) ct: Option<Node>,
    pub(crate) ct_prev: Option<Node>,
    pub(crate) ct_next: Option<Node>,
    pub(crate) revived: bool,
}

/// tableMade is a table part a plan added (Sheet.AddTablePart).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TableMade {
    pub(crate) sheet: String,
    pub(crate) rid: String,
    pub(crate) part: String,
}

impl Workspace {
    /// tableKeyOf reads part's key from its tree. ok is false when the part
    /// does not parse or is not a table.
    pub(crate) fn table_key_of(&self, part: &str) -> Option<TableKey> {
        let root = self.small_tree_(part).ok()?.root()?;
        let t = xlsx_sml::parse_table(root).ok()?;
        Some(TableKey {
            t,
            id: root.attr("id").unwrap_or_default().into_owned(),
            style: root
                .child(root.space(), "tableStyleInfo")
                .and_then(|si| si.attr("name"))
                .unwrap_or_default()
                .into_owned(),
        })
    }
}

impl Sheet {
    /// noteTableDrop records relationship rid of the sheet and its part, when
    /// it is a table part the plan has not changed, before DropRelPart
    /// removes them. Anything it cannot read is not recorded: such a table
    /// is never put back.
    pub(crate) fn note_table_drop(&self, rid: &str, part: &str) {
        if let Some(d) = self.table_drop(rid, part) {
            self.w.dropped.borrow_mut().push(d);
        }
    }
}

impl Workspace {
    /// findChild returns the first child element of part's root named local
    /// whose attribute attr matches, with its previous and next element
    /// siblings; nil when there is none.
    pub(crate) fn find_child(
        &self,
        part: &str,
        local: &str,
        attr: &str,
        match_: &mut dyn FnMut(&str) -> bool,
    ) -> (Option<Node>, Option<Node>, Option<Node>) {
        let root = self.core.tree(part).ok().and_then(|doc| doc.root());
        let found = root.and_then(|root| {
            root.elements_seq()
                .find(|c| c.local() == local && c.attr(attr).is_some_and(|v| match_(&v)))
        });
        match found {
            Some(c) => (Some(c), elem_prev(c), elem_next(c)),
            None => (None, None, None),
        }
    }
}

/// elemNext returns the element after e among its parent's children.
pub(crate) fn elem_next(e: Node) -> Option<Node> {
    elem_sibling(e, Node::next_sibling)
}

/// elemPrev returns the element before e among its parent's children.
pub(crate) fn elem_prev(e: Node) -> Option<Node> {
    elem_sibling(e, Node::prev_sibling)
}

/// elemSibling returns the first element step reaches from e, or nil.
pub(crate) fn elem_sibling(e: Node, step: fn(Node) -> Option<Node>) -> Option<Node> {
    std::iter::successors(step(e), |s| step(*s)).find(|s| s.kind() == Kind::ElementNode)
}

/// tablePair is a made table and the dropped one it reads as.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TablePair {
    pub(crate) made: TableMade,
    /// index into Workspace.dropped
    pub(crate) drop: usize,
}

impl Workspace {
    /// reviveTables puts back each table the plan deleted and made again as
    /// read shows it, on the same sheet with the same style (Finish, before
    /// the sheets are flushed). A sheet whose tableParts would not then be
    /// the input's (another table added or deleted there) keeps the made
    /// tables, as does a table whose input id another table of the output
    /// now has.
    pub(crate) fn revive_tables(&self) -> std::result::Result<(), gostd::Error> {
        let made = self.made.borrow().clone();
        if self.dropped.borrow().is_empty() || made.is_empty() {
            return Ok(());
        }
        // Nothing below drops or adds a table through a Sheet, so the list is
        // out of the workspace while it is worked on.
        let mut dropped = self.dropped.take();
        let done = self.revive_dropped(&mut dropped, &made);
        self.dropped.replace(dropped);
        done
    }

    /// reviveOn puts back the dropped tables of pairs, all on the sheet whose
    /// part is sheetPart, when the sheet's tableParts then lists what the
    /// input's did and no other table of the output has a revived table's
    /// id.
    pub(crate) fn revive_on(
        &self,
        sheet_part: &str,
        dropped: &mut [TableDrop],
        pairs: &[TablePair],
    ) -> std::result::Result<(), gostd::Error> {
        let key = opc::part_key(sheet_part);
        let Some(s) = self.open.borrow().get(&key).cloned() else {
            return Ok(());
        };
        let cur = s.element("tableParts")?.unwrap_or_default();
        let Some(base) = s.base_element("tableParts") else {
            return Ok(());
        };
        let swap: HashMap<&str, &str> = pairs
            .iter()
            .map(|p| (p.made.rid.as_str(), dropped[p.drop].rid.as_str()))
            .collect();
        let (Some(mut now), Some(mut was)) = (table_part_ids(&cur), table_part_ids(&base)) else {
            return Ok(());
        };
        for id in &mut now {
            if let Some(to) = swap.get(id.as_str()) {
                *id = to.to_string();
            }
        }
        now.sort_unstable();
        was.sort_unstable();
        if now != was || self.table_id_clash(dropped, pairs)? {
            return Ok(());
        }
        for p in pairs {
            s.remove_rel(&p.made.rid)?;
            self.delete_part(&p.made.part)?;
        }
        // Each dropped table comes back in the reverse of the order it went,
        // so that every element's neighbours are as they were when it went.
        let mut drops: Vec<usize> = pairs.iter().map(|p| p.drop).collect();
        drops.sort_unstable();
        let rels_name = self.pkg.rels(sheet_part)?.name();
        for i in drops.into_iter().rev() {
            let d = &mut dropped[i];
            self.add_part(&d.part, &d.text, "")?;
            if let Some(rel) = d.rel {
                self.put_back(&rels_name, rel, d.rel_prev, d.rel_next)?;
            }
            if let Some(ct) = d.ct {
                self.put_back(opc::CONTENT_TYPES_NAME, ct, d.ct_prev, d.ct_next)?;
            }
            d.revived = true;
        }
        self.settle_space(&rels_name)?;
        self.settle_space(opc::CONTENT_TYPES_NAME)?;
        s.set_element("tableParts", &base)
    }

    /// putBack inserts the detached input element e into the root of part
    /// between the neighbours it had (prev, next), when they are still
    /// neighbours; otherwise after the root's last element. e's bytes are
    /// the input's, so a part whose other children are as they were is
    /// written as it was.
    pub(crate) fn put_back(
        &self,
        part: &str,
        e: Node,
        prev: Option<Node>,
        next: Option<Node>,
    ) -> std::result::Result<(), gostd::Error> {
        let Some(root) = self.core.tree(part)?.root() else {
            gostd::bail!("edit: {part} has no root element");
        };
        self.core.declare_part(part);
        let at = match (prev, next) {
            (Some(p), _) if p.parent() == Some(root) && elem_next(p) == next => {
                ooxml_edit::just_after(p)
            }
            (_, Some(n)) if n.parent() == Some(root) && elem_prev(n) == prev => {
                ooxml_edit::before(n)
            }
            _ => ooxml_edit::into(root),
        };
        self.core.insert(part, at, e, &[])
    }

    /// tableIDClash reports whether a table part of the output other than the
    /// made tables of pairs has the id of one of the dropped tables.
    pub(crate) fn table_id_clash(
        &self,
        dropped: &[TableDrop],
        pairs: &[TablePair],
    ) -> std::result::Result<bool, gostd::Error> {
        let ids: HashSet<&str> = pairs
            .iter()
            .map(|p| dropped[p.drop].key.id.as_str())
            .collect();
        let skip: HashSet<String> = pairs.iter().map(|p| opc::part_key(&p.made.part)).collect();
        let parts = self.parts_of_type(ctypes::CT_SPREADSHEETML_TABLE)?;
        Ok(parts
            .iter()
            .filter(|p| !skip.contains(&opc::part_key(p)))
            .any(|p| {
                self.table_key_of(p)
                    .is_some_and(|k| ids.contains(k.id.as_str()))
            }))
    }
}

/// tablePartIDs returns the relationship ids of the tablePart elements of
/// a tableParts element's text, in order; ok is false when the text does
/// not lex or a tablePart has no prefixed id.
pub(crate) fn table_part_ids(text: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() as i64 {
        let tok = xmlscan::next(text, i).ok()?;
        i = tok.end;
        if !tok.is_element() || tok.local(text) != "tablePart" {
            continue;
        }
        let id = xmlscan::attrs(text, tok).find(|a| {
            let (_, local, prefixed) = cut(a.name(text), ":");
            prefixed && local == "id"
        })?;
        out.push(id.value(text).into_owned());
    }
    Some(out)
}

impl Workspace {
    /// settleSpace gives part its input bytes back when what the plan left
    /// differs from them only in the whitespace between elements: a revived
    /// element is placed beside an element neighbour, and the whitespace an
    /// indented part keeps around it cannot follow. A part the plan did not
    /// change, or changed otherwise, is left as it is.
    pub(crate) fn settle_space(&self, part: &str) -> std::result::Result<(), gostd::Error> {
        let pt = self.pkg.part(part)?;
        let orig = pt.original_rc()?.unwrap_or_default().as_bytes().to_vec();
        let cur = pt.text()?;
        if orig == cur {
            return Ok(());
        }
        let same = match (std::str::from_utf8(&orig), std::str::from_utf8(&cur)) {
            (Ok(orig), Ok(cur)) => same_but_space(orig, cur),
            _ => false,
        };
        if same {
            self.core.declare_part(part);
            pt.set_bytes(&orig);
        }
        Ok(())
    }
}

/// sameButSpace reports whether a and b are the same tokens once the
/// text tokens that are only whitespace are left out.
pub(crate) fn same_but_space(a: &str, b: &str) -> bool {
    let (mut i, mut j) = (0, 0);
    loop {
        match (next_solid(a, &mut i), next_solid(b, &mut j)) {
            (Some(ta), Some(tb)) if ta == tb => {}
            (None, None) => return i >= a.len() as i64 && j >= b.len() as i64,
            _ => return false,
        }
    }
}

/// nextSolid returns the next token of src from *at that is not
/// whitespace-only text, and advances *at past it; false at the end or
/// when src does not lex.
pub(crate) fn next_solid<'a>(src: &'a str, at: &mut i64) -> Option<&'a str> {
    while *at < src.len() as i64 {
        let tok = xmlscan::next(src, *at).ok()?;
        *at = tok.end;
        let s = &src[tok.start as usize..tok.end as usize];
        if tok.kind == xmlscan::Kind::Text && trim_space(s).is_empty() {
            continue;
        }
        return Some(s);
    }
    None
}

impl Sheet {
    /// table_drop is what note_table_drop records of relationship rid and
    /// its part; None when it is not an unchanged table part it can read.
    fn table_drop(&self, rid: &str, part: &str) -> Option<TableDrop> {
        let w = &self.w;
        let sheet = self.part_name();
        let rels = w.pkg.rels(&sheet).ok()?;
        let r = rels.get(rid)?;
        if !ctypes::is(&r.type_, ctypes::REL_TABLE) || !w.pkg.has(part) {
            return None;
        }
        let pt = w.pkg.part(part).ok()?;
        let text = pt.original().ok()?;
        if text != pt.bytes().ok()? {
            return None;
        }
        let key = w.table_key_of(part)?;
        let (rel, rel_prev, rel_next) =
            w.find_child(&rels.name(), "Relationship", "Id", &mut |v| v == rid);
        let part_key = opc::part_key(part);
        let (ct, ct_prev, ct_next) =
            w.find_child(opc::CONTENT_TYPES_NAME, "Override", "PartName", &mut |v| {
                opc::part_key(v) == part_key
            });
        rel?;
        Some(TableDrop {
            sheet,
            rid: rid.into(),
            part: part.into(),
            text,
            key,
            rel,
            rel_prev,
            rel_next,
            ct,
            ct_prev,
            ct_next,
            revived: false,
        })
    }
}

impl Workspace {
    /// revive_dropped is revive_tables over the lists taken from the
    /// workspace: it pairs each made table with the first dropped one of
    /// its sheet it reads as, and puts those back sheet by sheet.
    fn revive_dropped(&self, dropped: &mut [TableDrop], made: &[TableMade]) -> gostd::Result<()> {
        let mut by_sheet: Vec<(&str, Vec<TablePair>)> = Vec::new();
        let mut sheet_at: HashMap<&str, usize> = HashMap::new();
        let mut paired = vec![false; dropped.len()];
        for m in made {
            if !self.pkg.has(&m.part) {
                continue;
            }
            let Some(mk) = self.table_key_of(&m.part) else {
                continue;
            };
            let drop = (0..dropped.len()).find(|&i| {
                let d = &dropped[i];
                !d.revived && !paired[i] && d.sheet == m.sheet && d.key.same(&mk)
            });
            let Some(drop) = drop else {
                continue;
            };
            paired[drop] = true;
            let at = *sheet_at.entry(&m.sheet).or_insert_with(|| {
                by_sheet.push((&m.sheet, Vec::new()));
                by_sheet.len() - 1
            });
            by_sheet[at].1.push(TablePair {
                made: m.clone(),
                drop,
            });
        }
        for (sheet, pairs) in &by_sheet {
            self.revive_on(sheet, dropped, pairs)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_space_between_tags_is_left_out() {
        assert!(same_but_space("<a>\n  <b/>\n</a>", "<a><b/></a>\n"));
        assert!(!same_but_space("<a> <b/></a>", "<a><c/></a>"));
        assert!(!same_but_space("<a>x </a>", "<a>x</a>"));
        assert!(!same_but_space("<a/><b/>", "<a/>"));
        // What does not lex is the same as nothing.
        assert!(!same_but_space("<a/><", "<a/><"));
    }

    #[test]
    fn table_part_ids_need_a_prefix() {
        let ids = |s| table_part_ids(s);
        assert_eq!(
            ids(
                r#"<tableParts count="2"><tablePart r:id="rId2"/><x:tablePart q:id="a&amp;b"/></tableParts>"#
            ),
            Some(vec!["rId2".into(), "a&b".into()])
        );
        assert_eq!(
            ids(r#"<tableParts><tablePart id="rId2"/></tableParts>"#),
            None
        );
        assert_eq!(ids(""), Some(vec![]));
    }
}
