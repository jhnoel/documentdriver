use crate::*;

gostd::sentinel! {
    /// ErrDifferentParent is returned (wrapped, with both addresses) when
    /// a reorder names an anchor in a different Shapes parent than the
    /// shape being moved: reorder never moves a shape into another group.
    pub fn err_different_parent = "vsdx edit: different parent"
}

impl Workspace {
    /// ReorderShape moves the shape at at in paint order within its own
    /// Shapes parent: to "front" (last, painted on top), "back" (first),
    /// or immediately before or after the shape at to (position "before"
    /// or "after"). It returns whether the shape moved: a move to where
    /// the shape already stands changes and declares nothing. A shape or
    /// anchor the page does not have is an ErrNotFound error, an anchor in
    /// another parent (or on another page) is an ErrDifferentParent error,
    /// and a page part that cannot be read is an Unreadable error.
    pub fn reorder_shape(
        &self,
        at: &str,
        to: &str,
        position: &str,
    ) -> std::result::Result<bool, gostd::Error> {
        let PageShape {
            a,
            part,
            idx,
            node: moving,
            ..
        } = self.page_shape(at)?;
        let Some(container) = moving
            .parent()
            .filter(|&c| is_elem(c, vsdx_vsd::ELEM_SHAPES))
        else {
            return Err(gostd::errorf!("vsdx edit: {at} has no Shapes parent"));
        };
        let different = || {
            let e = err_different_parent();
            gostd::errorf!(wrap e; "{e}: {at} and {to} are in different parents")
        };
        let pos = if to == "front" || to == "back" {
            if !position.is_empty() {
                return Err(gostd::errorf!(
                    "vsdx edit: position goes with a shape in to, not front or back"
                ));
            }
            self.core
                .slot_end(
                    container,
                    "v:Shapes",
                    &vsdx_ns().name(vsdx_vsd::ELEM_SHAPE),
                    to == "front",
                    moving,
                    None,
                )
                .map_err(wrap_edit)?
        } else {
            let b = want_page_shape(to)?;
            if b.container != a.container || b.page_dup != a.page_dup {
                return Err(different());
            }
            let Some(anchor) = idx.find(b.shape, b.dup) else {
                return Err(not_found_at(to));
            };
            if anchor == moving {
                let e = err_different_parent();
                return Err(
                    gostd::errorf!(wrap e; "{e}: {to} cannot be placed relative to itself"),
                );
            }
            if anchor.parent() != Some(container) {
                return Err(different());
            }
            match position {
                "before" => ooxml_edit::before(anchor),
                "after" => ooxml_edit::after(anchor, moving),
                _ => {
                    return Err(gostd::errorf!(
                        "vsdx edit: position (before or after) is needed with a shape in to"
                    ));
                }
            }
        };
        if pos.container() != Some(container) {
            return Err(different());
        }
        if pos.holds(moving) {
            return Ok(false);
        }
        self.core.move_(&part, moving, pos)?;
        // The move changes the document order (and with it duplicate-ID
        // numbering and the cached last shape of the parent): drop the
        // cached index so the next lookup rebuilds it from the page in
        // one walk, instead of patching its order by hand.
        self.drop_index(&part);
        Ok(true)
    }
}
