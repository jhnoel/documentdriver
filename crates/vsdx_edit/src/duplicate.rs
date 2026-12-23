use crate::*;
use ooxml_tree::Node;

gostd::sentinel! {
    /// ErrSharedID reports a shape of a copy whose stored ID another shape
    /// of the page also has: Sheet.N! references and Connect rows naming
    /// that ID are ambiguous, so the copy's could not be renumbered
    /// faithfully.
    pub fn err_shared_id = "vsdx edit: another shape on the page has the same ID"
}

gostd::sentinel! {
    /// ErrForeignRef reports a formula in a copy that names another sheet
    /// in a form other than Sheet.N!, ThePage! or TheDoc! (a shape by its
    /// name): it cannot be followed to a shape ID.
    pub fn err_foreign_ref = "vsdx edit: a formula names another shape by its name"
}

gostd::sentinel! {
    /// ErrOutsideGlue reports glue from a copied shape to a shape outside
    /// the copy by a cell other than a connector's begin or end (a control
    /// handle glued to a shape): the copy could not drop it the way
    /// object.delete frees a connector end.
    pub fn err_outside_glue = "vsdx edit: glued to a shape outside the copy by a cell other than a connector end"
}

impl Workspace {
    /// DuplicateShape copies the shape at shape, with every shape nested in
    /// it, onto the same page, just after the original in its container (in
    /// front of it in paint order, as pptx's object.duplicate places the
    /// copy), and returns the copies' addresses in document order (the
    /// copy of shape first). Every copied shape gets a new ID, the next
    /// free IDs of the page in document order, and a copied UniqueID gets
    /// guid(); every other attribute, cell, section and text is copied
    /// byte for byte (Master and MasterShape, styles, shape data,
    /// geometry, a picture's relationship id, so pictures share their
    /// media). Inside the copy, the Sheet.N! references of every formula
    /// whose N is a copied shape name its copy (formula.RenumberSheets);
    /// references to shapes outside the copy are kept. Connect rows
    /// between two copied shapes are copied with both ends renumbered;
    /// glue from a copied connector end to a shape outside the copy (or to
    /// a missing shape) is not copied, and that end of the copy is freed as
    /// object.delete frees a survivor's end: its glue formulas go and its
    /// values stay. Rows glued to the original from outside are not
    /// copied. Refused, changing nothing: a copied ID another shape of the
    /// page shares (ErrSharedID), a formula naming a shape by name
    /// (ErrForeignRef), outside glue from a cell other than an end
    /// (ErrOutsideGlue). A missing shape is ErrNotFound.
    pub fn duplicate_shape(
        &self,
        shape: &str,
        guid: &mut dyn FnMut() -> String,
    ) -> std::result::Result<Vec<String>, gostd::Error> {
        let PageShape {
            a,
            part,
            root,
            idx,
            node,
        } = self.page_shape(shape)?;
        let Some(container) = node.parent() else {
            return Err(gostd::errorf!("vsdx edit: {shape} has no container"));
        };
        let page_addr = vsdx_vsd::page_id(a.container, a.page_dup);
        let orig = shapes_of(node);
        let next = self.next_ids(&idx, &a, orig.len() as i64)?;
        let mut ids = std::collections::BTreeMap::new();
        let mut old_ids = Vec::with_capacity(orig.len());
        for (k, &n) in orig.iter().enumerate() {
            let Some(id) = shape_id(n) else {
                return Err(gostd::errorf!(
                    "vsdx edit: a shape in {shape} has no readable ID"
                ));
            };
            if idx.by_id.borrow().get(&id).map_or(0, Vec::len) != 1 {
                let e = err_shared_id();
                return Err(
                    gostd::errorf!(wrap e; "{e}: {}", vsdx_vsd::shape_id(&page_addr, id, 1)),
                );
            }
            ids.insert(id, next.wrapping_add(k as u32));
            old_ids.push(id);
        }
        let cp = self.core.copy(node).map_err(wrap_edit)?;
        let copies = shapes_of(cp);
        if copies.len() != orig.len() {
            return Err(gostd::errorf!(
                "vsdx edit: the copy does not match the original"
            ));
        }
        let mut set = Vec::new();
        let mut addrs = Vec::new();
        let mut copy_of = std::collections::BTreeMap::new();
        for (&old, &c) in old_ids.iter().zip(&copies) {
            let nid = ids[&old];
            copy_of.insert(old, c);
            set.push(node_attr(c, "ID", nid.to_string()));
            if c.attr("UniqueID").is_some() {
                set.push(node_attr(c, "UniqueID", guid()));
            }
            addrs.push(vsdx_vsd::shape_id(&page_addr, nid, 1));
        }
        let mut walk_err = None;
        cp.walk(&mut |n| {
            if walk_err.is_some() {
                return false;
            }
            if !is_elem(n, vsdx_vsd::ELEM_CELL) {
                return true;
            }
            let Some(f) = n.attr("F") else { return false };
            let (out, changed, foreign) = vsdx_formula::renumber_sheets(&f, &ids);
            if !foreign.is_empty() {
                let e = err_foreign_ref();
                let cell_name = n.attr("N").unwrap_or_default();
                walk_err = Some(gostd::errorf!(wrap e; "{e}: {cell_name} F={f} ({foreign})"));
                return false;
            }
            if changed {
                set.push(node_attr(n, "F", out));
            }
            false
        });
        if let Some(e) = walk_err {
            return Err(e);
        }
        let (inner, frees, outside) = duplicate_connects(root, &ids, &copy_of)?;
        let prev_last = idx.lasts.borrow().get(&container).copied();
        self.core
            .insert(&part, ooxml_edit::just_after(node), cp, &set)?;
        idx.add_tree(cp);
        if prev_last != Some(node) {
            // The copy stands just after the original: it is the last
            // shape of the container only when the original was.
            let mut lasts = idx.lasts.borrow_mut();
            match prev_last {
                Some(n) => lasts.insert(container, n),
                None => lasts.remove(&container),
            };
        }
        if !inner.is_empty() {
            self.insert_connect_copies(&part, &inner, &ids)?;
        }
        self.free_ends(&part, &page_addr, &frees, &outside)?;
        Ok(addrs)
    }
}

/// shapesOf returns the Shape elements of the subtree at n (n first),
/// in document order, leaving out deleted shapes (vsd.Deleted) and
/// their subtrees: a copy keeps those as they are.
pub(crate) fn shapes_of(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    n.walk(&mut |e| {
        if is_elem(e, vsdx_vsd::ELEM_SHAPE) {
            if vsdx_vsd::deleted(e) {
                return false;
            }
            out.push(e);
        }
        true
    });
    out
}

/// CopiedConnects is what duplicate_connects finds: the rows inside the
/// copy, the ends to free, and the shape ids those were glued to.
pub(crate) type CopiedConnects = (
    Vec<Node>,
    Vec<FreeEnd>,
    std::collections::BTreeMap<u32, bool>,
);

/// duplicateConnects sorts the page's Connect rows for a copy whose
/// shapes' old IDs map to new ones by ids (copyOf the copied Shape of
/// each old ID): inner are the rows whose FromSheet and ToSheet are
/// both copied, to be copied renumbered; frees the copied connector
/// ends glued outside the copy (or to a missing shape), to be freed,
/// and outside the IDs those ends were glued to. A row from a copied
/// shape to outside the copy by a cell other than BeginX or EndX is
/// ErrOutsideGlue. Rows from outside the copy are not the copy's.
pub(crate) fn duplicate_connects(
    root: Node,
    ids: &std::collections::BTreeMap<u32, u32>,
    copy_of: &std::collections::BTreeMap<u32, Node>,
) -> gostd::Result<CopiedConnects> {
    let mut inner = Vec::new();
    let mut frees = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut outside = std::collections::BTreeMap::new();
    for c in connect_rows(root) {
        let Some(from) = connect_id(c, "FromSheet") else {
            continue;
        };
        if !ids.contains_key(&from) {
            continue;
        }
        let (to, to_ok) = connect_id_value(c, "ToSheet");
        if to_ok && ids.contains_key(&to) {
            inner.push(c);
            continue;
        }
        let from_cell = c.attr("FromCell").unwrap_or_default();
        if from_cell != vsdx_vsd::FROM_CELL_BEGIN && from_cell != vsdx_vsd::FROM_CELL_END {
            let e = err_outside_glue();
            return Err(
                gostd::errorf!(wrap e; "{e}: Connect FromSheet {from} FromCell {from_cell} ToSheet {to}"),
            );
        }
        if to_ok {
            outside.insert(to, true);
        }
        let fe = FreeEnd {
            shape: copy_of.get(&from).copied(),
            begin: from_cell == vsdx_vsd::FROM_CELL_BEGIN,
        };
        if fe.shape.is_some() && seen.insert(fe) {
            frees.push(fe);
        }
    }
    Ok((inner, frees, outside))
}

impl Workspace {
    /// insertConnectCopies appends a copy of each Connect row of rows to
    /// its own Connects element (the end of its Connect slot, each after
    /// the previous copy), with FromSheet and ToSheet renumbered by ids.
    pub(crate) fn insert_connect_copies(
        &self,
        part: &str,
        rows: &[Node],
        ids: &std::collections::BTreeMap<u32, u32>,
    ) -> std::result::Result<(), gostd::Error> {
        let mut prev: Option<Node> = None;
        let new_id = |r: Node, name: &str| {
            let (old, _) = connect_id_value(r, name);
            ids.get(&old).copied().unwrap_or(0).to_string()
        };
        for &r in rows {
            let Some(connects) = r.parent() else { continue };
            let cp = self.core.copy(r).map_err(wrap_edit)?;
            let set = [
                node_attr(cp, "FromSheet", new_id(r, "FromSheet")),
                node_attr(cp, "ToSheet", new_id(r, "ToSheet")),
            ];
            let pos = match prev {
                Some(p) if p.parent() == Some(connects) => ooxml_edit::after(p, None),
                _ => self
                    .core
                    .slot_end(
                        connects,
                        "v:Connects",
                        &vsdx_ns().name(vsdx_vsd::ELEM_CONNECT),
                        true,
                        None,
                        None,
                    )
                    .map_err(wrap_edit)?,
            };
            self.core.insert(part, pos, cp, &set)?;
            prev = Some(cp);
        }
        Ok(())
    }
}
