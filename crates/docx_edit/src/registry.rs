use crate::*;
use gostd::fmt::q;
use gostd::strings::{equal_fold, to_upper};
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::{Rc, Weak};

/// Registry is the workspace's map from a plan's addresses to nodes,
/// bound when the workspace opens so that an earlier operation never
/// shifts what a later one addresses (docxdriver's source-bound handles):
///
///   - tables, rows and cells by their positional address at open
///     ("table:2/row:1/cell:3"), and by alias once an operation binds one
///     ("$t", "$t/row:2/cell:1"); Refresh recomputes every node's current
///     positional address after a structural operation;
///   - paragraphs of the main document by w14:paraId (the id resolved at
///     open, see Workspace.ParaID, or one bound for a created paragraph),
///     and paragraph aliases and alias groups by name;
///   - sections by handle: "section:<paraId>" of the paragraph that ends
///     it, "section:final" for the body's own;
///   - the visible text every main-document paragraph had at open, for the
///     diagnostic that a selector matched the paragraph only before an
///     earlier operation changed it.
pub struct Registry {
    /// w is the workspace the registry belongs to. That holds the
    /// registry, so the registry must not hold it.
    pub(crate) w: Weak<Workspace>,
    pub(crate) tables: RefCell<HashMap<String, Node>>,
    pub(crate) pos: RefCell<HashMap<Node, String>>,
    pub(crate) paras: RefCell<HashMap<String, Node>>,
    pub(crate) aliases: RefCell<BTreeMap<String, String>>,
    pub(crate) groups: RefCell<BTreeMap<String, Vec<String>>>,
    pub(crate) base: HashMap<Node, String>,
    /// absorbed address -> surviving address
    pub(crate) joined: RefCell<HashMap<String, String>>,
    pub(crate) after: RefCell<HashMap<Node, Node>>,
}

gostd::sentinel! {
    /// Errors from the registry.
    pub fn err_unknown_handle = "unknown source-bound table handle"
}

gostd::sentinel! {
    pub fn err_deleted_handle = "handle targets a deleted object"
}

gostd::sentinel! {
    pub fn err_duplicate_name = "alias is already defined"
}

gostd::sentinel! {
    pub fn err_unknown_alias = "unresolved alias"
}

gostd::sentinel! {
    pub fn err_no_section = "section_handle no longer identifies a section boundary"
}

/// in_tree reports whether n is still in doc.
pub(crate) fn in_tree(doc: &ooxml_tree::Document, n: Node) -> bool {
    std::iter::successors(Some(n), |n| n.parent()).last() == Some(doc.node())
}

/// newRegistry binds the registry over the workspace as it opened.
pub(crate) fn new_registry(w: &Rc<Workspace>) -> gostd::Result<Rc<Registry>> {
    let mut r = Registry {
        w: Rc::downgrade(w),
        tables: Default::default(),
        pos: Default::default(),
        paras: Default::default(),
        aliases: Default::default(),
        groups: Default::default(),
        base: HashMap::new(),
        joined: Default::default(),
        after: Default::default(),
    };
    r.refresh()?;
    let tables = r
        .pos
        .borrow()
        .iter()
        .map(|(n, a)| (a.clone(), *n))
        .collect();
    r.tables.replace(tables);
    let x = docx_model::XML {
        doc: w.tree(&w.doc)?,
    };
    for p in x.all_paragraphs() {
        if let Some(id) = w.para_id(p) {
            r.paras.borrow_mut().insert(id.id, p);
        }
        r.base
            .insert(p, docx_model::paragraph_text(p, docx_model::View::Current));
    }
    Ok(Rc::new(r))
}

impl Workspace {
    /// Registry returns the workspace's address registry.
    pub fn registry(&self) -> &Rc<Registry> {
        self.reg.get().expect("new sets the registry")
    }
}

impl Registry {
    /// work returns the workspace, which the registry is reached through.
    fn work(&self) -> gostd::Result<Rc<Workspace>> {
        self.w
            .upgrade()
            .ok_or_else(|| gostd::errors::new("the workspace is closed"))
    }

    /// tree returns the main document part's tree.
    fn tree(&self) -> gostd::Result<ooxml_tree::Document> {
        let w = self.work()?;
        w.tree(&w.doc)
    }

    /// created reports whether the plan made p.
    fn created(&self, p: Node) -> bool {
        self.work().is_ok_and(|w| w.core.created(p))
    }

    /// Refresh recomputes the current positional address of every table, row
    /// and cell of the main document body (docxdriver's table_positions):
    /// tables in document order, nested ones included, rows and cells as
    /// children. Call it after an operation that inserts, deletes or moves
    /// tables, rows, cells or paragraphs.
    pub fn refresh(&self) -> gostd::Result<()> {
        let doc = self.tree()?;
        let mut pos = HashMap::new();
        if let Some(body) = (docx_model::XML { doc }).body() {
            let mut ti = 0;
            body.walk(&mut |t| {
                if t == body || !docx_model::is_w(t, "tbl") {
                    return true;
                }
                ti += 1;
                let at = format!("table:{ti}");
                let rows = t.elements_seq().filter(|&e| docx_model::is_w(e, "tr"));
                for (ri, row) in rows.enumerate() {
                    let ra = format!("{at}/row:{}", ri + 1);
                    let cells = row.elements_seq().filter(|&e| docx_model::is_w(e, "tc"));
                    for (ci, c) in cells.enumerate() {
                        pos.insert(c, format!("{ra}/cell:{}", ci + 1));
                    }
                    pos.insert(row, ra);
                }
                pos.insert(t, at);
                true
            });
        }
        self.pos.replace(pos);
        Ok(())
    }

    /// attached reports whether n is still in the main document's tree.
    pub(crate) fn attached(&self, n: Node) -> bool {
        let Ok(doc) = self.tree() else { return false };
        in_tree(&doc, n)
    }

    /// Table resolves a table, row or cell handle (a positional address as
    /// the document was opened, or an alias bound since) to its node and its
    /// current positional address.
    pub fn table(&self, handle: &str) -> gostd::Result<(Node, String)> {
        let n = self.tables.borrow().get(handle).copied();
        let Some(n) = n else {
            let e = err_unknown_handle();
            return Err(gostd::errorf!(wrap e; "{e} {}", q(handle)));
        };
        let at = self.pos.borrow().get(&n).cloned();
        match at {
            Some(at) if self.attached(n) => Ok((n, at)),
            _ => {
                let e = err_deleted_handle();
                Err(gostd::errorf!(wrap e; "table handle {}: {e}", q(handle)))
            }
        }
    }

    /// BindTable binds alias ("$name" in plans) to table t and every row and
    /// cell under it by its suffix ("$name/row:1/cell:2"), as they stand now
    /// (call Refresh first). It fails when the name is taken.
    pub fn bind_table(&self, alias: &str, t: Node) -> gostd::Result<()> {
        let at = self.pos.borrow().get(&t).cloned();
        let Some(at) = at else {
            gostd::bail!("edit: table for alias {} is not in the body", q(alias));
        };
        self.claim(alias)?;
        let name = format!("${alias}");
        self.aliases.borrow_mut().insert(alias.into(), name.clone());
        let prefix = format!("{at}/");
        let mut tables = self.tables.borrow_mut();
        for (n, a) in self.pos.borrow().iter() {
            if *a == at {
                tables.insert(name.clone(), *n);
            } else if let Some(suffix) = a.strip_prefix(&prefix) {
                tables.insert(format!("{name}/{suffix}"), *n);
            }
        }
        Ok(())
    }

    /// BindTableSuffixes binds "$alias/<suffix>" to each node (the rows or
    /// columns' cells an edit_table insertion made), without claiming alias
    /// itself.
    pub fn bind_table_suffixes(&self, alias: &str, nodes: &BTreeMap<String, Node>) {
        self.tables
            .borrow_mut()
            .extend(nodes.iter().map(|(s, n)| (format!("${alias}/{s}"), *n)));
    }

    /// Handles returns, sorted, every table, row and cell handle bound under
    /// prefix ("$r/" gives "$r/row:1", "$r/row:1/cell:1", ...), deleted
    /// ones included.
    pub fn handles(&self, prefix: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .tables
            .borrow()
            .keys()
            .filter(|h| h.starts_with(prefix))
            .cloned()
            .collect();
        out.sort_unstable();
        out
    }

    /// claim reserves name for an alias or group.
    pub(crate) fn claim(&self, name: &str) -> gostd::Result<()> {
        if self.taken(name) {
            let e = err_duplicate_name();
            return Err(gostd::errorf!(wrap e; "{e}: {}", q(name)));
        }
        Ok(())
    }

    /// BindParagraph records created paragraph p under id (its new
    /// w14:paraId), so later operations address it.
    pub fn bind_paragraph(&self, id: &str, p: Node) {
        self.paras.borrow_mut().insert(to_upper(id), p);
    }

    /// Paragraph returns the main-document paragraph with paraId id (any
    /// case): the one bound at open or by BindParagraph, else a created
    /// paragraph that carries the id. It reports false when there is none or
    /// it was deleted.
    pub fn paragraph(&self, id: &str) -> Option<Node> {
        let id = to_upper(id);
        if self.joined.borrow().contains_key(&id) {
            return None;
        }
        let bound = self.paras.borrow().get(&id).copied();
        if let Some(p) = bound {
            return self.attached(p).then_some(p);
        }
        let doc = self.tree().ok()?;
        let p = (docx_model::XML { doc })
            .all_paragraphs()
            .into_iter()
            .find(|&p| {
                docx_model::attr(p, "paraId").is_some_and(|v| equal_fold(&v, &id))
                    && self.created(p)
            })?;
        self.paras.borrow_mut().insert(id, p);
        Some(p)
    }

    /// DefineAlias binds a paragraph alias to paraId id. It fails when the
    /// name is taken by an alias or a group.
    pub fn define_alias(&self, name: &str, id: &str) -> gostd::Result<()> {
        self.claim(name)?;
        self.aliases.borrow_mut().insert(name.into(), id.into());
        Ok(())
    }

    /// DefineGroup binds a group alias (a list insert_paragraph's as) to its
    /// paragraphs' ids, in order.
    pub fn define_group(&self, name: &str, ids: &[String]) -> gostd::Result<()> {
        self.claim(name)?;
        self.groups.borrow_mut().insert(name.into(), ids.to_vec());
        Ok(())
    }

    /// Makes every alias and group member that names the paragraph from name
    /// the paragraph to: its text is there now.
    pub fn rename_paragraph(&self, from: &str, to: &str) {
        let mut aliases = self.aliases.borrow_mut();
        let mut groups = self.groups.borrow_mut();
        for id in aliases.values_mut().chain(groups.values_mut().flatten()) {
            if id == from {
                *id = to.into();
            }
        }
    }

    /// Alias returns the paraId (or, for a table alias, "$name") an alias
    /// names.
    pub fn alias(&self, name: &str) -> gostd::Result<String> {
        let v = self.aliases.borrow().get(name).cloned();
        v.ok_or_else(|| {
            let e = err_unknown_alias();
            gostd::errorf!(wrap e; "{e} ${name}")
        })
    }

    /// Group returns the paraIds of a group alias.
    pub fn group(&self, name: &str) -> Option<Vec<String>> {
        self.groups.borrow().get(name).cloned()
    }

    /// Taken reports whether name is already taken: an alias or a group.
    pub fn taken(&self, name: &str) -> bool {
        self.aliases.borrow().contains_key(name) || self.groups.borrow().contains_key(name)
    }

    /// Aliases returns every alias and its value, and every group, for a plan
    /// report.
    pub fn aliases(&self) -> (BTreeMap<String, String>, BTreeMap<String, Vec<String>>) {
        (self.aliases.borrow().clone(), self.groups.borrow().clone())
    }

    /// BaseText returns the visible text (insertions shown, deletions hidden)
    /// paragraph p had when the workspace opened, and false for a paragraph
    /// created since.
    pub fn base_text(&self, p: Node) -> Option<String> {
        self.base.get(&p).cloned()
    }

    /// Section resolves a section handle to its w:sectPr: "section:final" is
    /// the body's own, "section:<paraId>" the one in the properties of the
    /// paragraph that ends the section.
    pub fn section(&self, handle: &str) -> gostd::Result<Node> {
        let Some(id) = handle.strip_prefix("section:") else {
            gostd::bail!("invalid section_handle");
        };
        let holder = if id == "final" {
            let doc = self.tree()?;
            (docx_model::XML { doc }).body()
        } else {
            self.paragraph(id)
                .and_then(|p| docx_model::child_w(p, "pPr"))
        };
        holder
            .and_then(|n| docx_model::child_w(n, "sectPr"))
            .ok_or_else(err_no_section)
    }

    /// join records that paragraph id gone was joined into the paragraph now
    /// identified as keep (node survivor).
    pub(crate) fn join(&self, gone: &str, keep: &str, survivor: Node) {
        let (gone, keep) = (to_upper(gone), to_upper(keep));
        self.joined.borrow_mut().insert(gone.clone(), keep.clone());
        let mut paras = self.paras.borrow_mut();
        paras.insert(keep, survivor);
        paras.remove(&gone);
    }

    /// Joined reports the id a paragraph joined away by an earlier operation
    /// of the plan now lives on: an address naming id is refused, and the
    /// refusal can name the survivor.
    pub fn joined(&self, id: &str) -> Option<String> {
        self.joined.borrow().get(&to_upper(id)).cloned()
    }
}
