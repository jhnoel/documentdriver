use crate::*;
use ooxml_tree::Node;

gostd::sentinel! {
    /// ErrGlued reports a group that a Connect row names: ungrouping it
    /// would leave that glue pointing at a removed shape.
    pub fn err_glued = "vsdx edit: the group is glued to or glued from"
}

gostd::sentinel! {
    /// ErrCommented reports a group that has a comment, which removing the
    /// group would delete.
    pub fn err_commented = "vsdx edit: the group has a comment"
}

impl Workspace {
    /// GroupShapes wraps the shapes at addrs, all children of one Shapes
    /// element (the page's or one group's), in a new group: frag is the
    /// group's Shape element (its cells, no ID and an empty Shapes child),
    /// inserted just after the frontmost of the shapes, with the next free
    /// ID; the shapes then move into its Shapes in their paint order,
    /// bytes unchanged. The shapes keep their IDs, so their addresses and
    /// any Connect rows stay valid; their cells are the caller's to rewrite
    /// into the group's space. It returns the group's address. A shape
    /// named twice, shapes of different containers or pages, and a missing
    /// shape are errors.
    pub fn group_shapes(
        &self,
        addrs: &[String],
        frag: &[u8],
    ) -> std::result::Result<String, gostd::Error> {
        if addrs.is_empty() {
            return Err(gostd::errorf!("vsdx edit: no shapes to group"));
        }
        let mut page = vsdx_vsd::Address::default();
        let mut nodes: Vec<Node> = Vec::new();
        for (i, at) in addrs.iter().enumerate() {
            let a = want_page_shape(at)?;
            let pa = page_of(&a);
            if i == 0 {
                page = pa;
            } else if pa != page {
                return Err(gostd::errorf!(
                    "vsdx edit: {at} is on another page than {}",
                    addrs[0]
                ));
            }
            let (part, root) = self.page_root(&page)?;
            let Some(n) = self.shape_in(&part, root, a.shape, a.dup) else {
                return Err(not_found_at(at));
            };
            if nodes.contains(&n) {
                return Err(gostd::errorf!("vsdx edit: {at} is named twice"));
            }
            if nodes
                .first()
                .is_some_and(|first| n.parent() != first.parent())
            {
                return Err(gostd::errorf!(
                    "vsdx edit: {at} is not in the same container as {}; group shapes of one container (the page or one group)",
                    addrs[0]
                ));
            }
            nodes.push(n);
        }
        let (part, root) = self.page_root(&page)?;
        let idx = self.shape_index_for(&part, root);
        let page_addr = vsdx_vsd::page_id(page.container, page.page_dup);
        let Some(container) = nodes[0].parent() else {
            return Err(gostd::errorf!("vsdx edit: {} has no container", addrs[0]));
        };
        // Paint order: document order within the container.
        let pos: std::collections::HashMap<Node, usize> = container
            .elements_seq()
            .enumerate()
            .map(|(k, c)| (c, k))
            .collect();
        nodes.sort_by_key(|n| pos.get(n).copied());
        let id = self.next_ids(&idx, &page, 1)?;
        let parsed = self
            .core
            .parse(container, frag, &std::collections::BTreeMap::new())
            .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: group fragment: {e}"))?;
        let g = match parsed[..] {
            [g] if is_elem(g, vsdx_vsd::ELEM_SHAPE) => g,
            _ => {
                return Err(gostd::errorf!(
                    "vsdx edit: group fragment is not a single Shape element"
                ));
            }
        };
        let Some(shapes) = child(g, vsdx_vsd::ELEM_SHAPES) else {
            return Err(gostd::errorf!(
                "vsdx edit: group fragment has no Shapes element"
            ));
        };
        self.note_grouped(g, &nodes);
        let front = nodes[nodes.len() - 1];
        self.core.insert(
            &part,
            ooxml_edit::just_after(front),
            g,
            &[node_attr(g, "ID", id.to_string())],
        )?;
        for &n in &nodes {
            let at = self
                .core
                .slot_end(
                    shapes,
                    "v:Shapes",
                    &vsdx_ns().name(vsdx_vsd::ELEM_SHAPE),
                    true,
                    None,
                    None,
                )
                .map_err(wrap_edit)?;
            self.core.move_(&part, n, at)?;
        }
        // Shapes moved: the index's order of duplicates and last children
        // are rebuilt on the next lookup.
        self.drop_index(&part);
        Ok(vsdx_vsd::shape_id(&page_addr, id, 1))
    }

    /// Ungroup moves the children of the group at shape, bytes unchanged
    /// and in paint order, into the group's container where the group was
    /// (where each stood before, whitespace around it included, when this
    /// plan made the group from exactly these shapes), and removes the
    /// group and what names it by ID (dropIDRefs). Their cells are the caller's to rewrite into
    /// the container's space. It returns the children's addresses in paint
    /// order. A group that a Connect row names (ErrGlued) or that has a
    /// comment (ErrCommented), a shape that is
    /// not a group and a missing shape are errors.
    pub fn ungroup(&self, shape: &str) -> std::result::Result<Vec<String>, gostd::Error> {
        let PageShape {
            a,
            part,
            root,
            idx,
            node: g,
        } = self.page_shape(shape)?;
        if g.attr("Type").as_deref() != Some(vsdx_vsd::SHAPE_TYPE_GROUP) {
            return Err(gostd::errorf!("vsdx edit: {shape} is not a group"));
        }
        for cs in root
            .elements_seq()
            .filter(|&cs| is_elem(cs, vsdx_vsd::ELEM_CONNECTS))
        {
            for c in cs.elements_seq() {
                if connect_id(c, "FromSheet") == Some(a.shape)
                    || connect_id(c, "ToSheet") == Some(a.shape)
                {
                    let e = err_glued();
                    return Err(gostd::errorf!(wrap e; "{e}: {shape}"));
                }
            }
        }
        let first = a.page_dup == 1 && a.dup == 1;
        let id = IdRef {
            page: a.container,
            shape: a.shape,
        };
        if first && self.named_by_id().comments.contains(&id) {
            let e = err_commented();
            return Err(gostd::errorf!(wrap e; "{e}: {shape}"));
        }
        let page_addr = vsdx_vsd::page_id(a.container, a.page_dup);
        let mut kids: Vec<Node> = Vec::new();
        let mut addrs = Vec::new();
        if let Some(shapes) = child(g, vsdx_vsd::ELEM_SHAPES) {
            for c in shapes.elements_seq() {
                if !is_elem(c, vsdx_vsd::ELEM_SHAPE) || vsdx_vsd::deleted(c) {
                    // A deletion marker is not a child shape: it goes
                    // with the group.
                    continue;
                }
                kids.push(c);
                let cid = shape_id(c).unwrap_or(0);
                addrs.push(vsdx_vsd::shape_id(&page_addr, cid, idx.dup_of(cid, c)));
            }
        }
        // Last child first, each where it stood before a group this plan
        // made took it in, else before the one after it (groupanchor.rs).
        let same = self.same_grouped(g, &kids);
        for i in (0..kids.len()).rev() {
            self.core
                .move_(&part, kids[i], self.ungroup_pos(g, &kids, i as i64, same))?;
        }
        self.note_gone(a.container, g, shape);
        self.core.delete(&part, g)?;
        self.drop_index(&part);
        if a.dup == 1 {
            let gone = std::collections::BTreeMap::from([(a.shape, true)]);
            if first {
                self.drop_id_refs(a.container, Some(&gone))?;
            }
            self.drop_ref_bys(&part, root, &gone)?;
        }
        Ok(addrs)
    }
}
