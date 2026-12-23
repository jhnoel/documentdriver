use crate::*;
use ooxml_tree::Node;

impl Workspace {
    /// ReorderPage moves the page at before or after the page at to in
    /// pages.xml order (position "before" or "after"): the Page element
    /// moves, its ID, part, relationship and bytes do not. It returns
    /// whether the page moved: a move to where the page already stands
    /// (including to itself) changes and declares nothing. A page the
    /// drawing does not have is an ErrNotFound error, and a pages part
    /// that cannot be read is an Unreadable error. Chunk PGR.
    pub fn reorder_page(
        &self,
        at: &str,
        to: &str,
        position: &str,
    ) -> std::result::Result<bool, gostd::Error> {
        let a = want_page(at)?;
        let b = want_page(to)?;
        if position != "before" && position != "after" {
            return Err(gostd::errorf!(
                "vsdx edit: position must be before or after, not {}",
                gostd::fmt::Q(position)
            ));
        }
        if self.pages_part.is_empty() {
            return Err(not_found_at(at));
        }
        let root = self.pages_root_(at)?;
        let (moving, anchor) = page_elems(root, &a, &b);
        let Some(moving) = moving else {
            return Err(not_found_at(at));
        };
        let Some(anchor) = anchor else {
            return Err(not_found_at(to));
        };
        if moving == anchor {
            return Ok(false);
        }
        let pos = if position == "before" {
            ooxml_edit::before(anchor)
        } else {
            ooxml_edit::after(anchor, moving)
        };
        if pos.holds(moving) {
            return Ok(false);
        }
        self.core
            .move_(&self.pages_part, moving, pos)
            .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: move {at}: {e}"))?;
        move_page_entry(&mut self.doc.pages.borrow_mut(), &a, &b, position);
        Ok(true)
    }
}

/// pageElems returns the dup-th Page elements named by a and b in
/// root (the root's Page children, in stored order), either of which
/// may be nil. It walks the children once and stops at the second
/// match, so it holds no list of the pages.
pub(crate) fn page_elems(
    root: Node,
    a: &vsdx_vsd::Address,
    b: &vsdx_vsd::Address,
) -> (Option<Node>, Option<Node>) {
    let (mut moving, mut anchor) = (None, None);
    let (mut seen_a, mut seen_b) = (0, 0);
    for p in root.elements_seq() {
        if !is_elem(p, vsdx_vsd::ELEM_PAGE) {
            continue;
        }
        let Some(id) = shape_id(p) else { continue };
        if id == a.container {
            seen_a += 1;
            if seen_a == a.page_dup {
                moving = Some(p);
            }
        }
        if id == b.container {
            seen_b += 1;
            if seen_b == b.page_dup {
                anchor = Some(p);
            }
        }
        if moving.is_some() && anchor.is_some() {
            break;
        }
    }
    (moving, anchor)
}

/// movePageEntry moves the entry of a in pages to its new place
/// relative to the entry of b (before or after, as position says),
/// in the slice the workspace keeps in pages.xml order. It shifts
/// entries in place, allocating nothing.
pub(crate) fn move_page_entry(
    pages: &mut [vsdx_doc::PageEntry],
    a: &vsdx_vsd::Address,
    b: &vsdx_vsd::Address,
    position: &str,
) {
    let (Some(at), Some(to)) = (page_entry_index(pages, a), page_entry_index(pages, b)) else {
        return;
    };
    if at == to {
        return;
    }
    let place = match (position == "before", at < to) {
        (true, true) => to - 1,
        (true, false) | (false, true) => to,
        (false, false) => to + 1,
    };
    if at < place {
        pages[at..=place].rotate_left(1);
    } else {
        pages[place..=at].rotate_right(1);
    }
}

/// The index in pages of the dup-th entry named by a (Go's
/// pageEntryIndexes, one address at a time).
pub(crate) fn page_entry_index(
    pages: &[vsdx_doc::PageEntry],
    a: &vsdx_vsd::Address,
) -> Option<usize> {
    let mut seen = 0;
    pages.iter().position(|p| {
        if p.id == a.container {
            seen += 1;
            return seen == a.page_dup;
        }
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_entries() {
        let at = |id, dup| vsdx_vsd::Address {
            container: id,
            page_dup: dup,
            ..Default::default()
        };
        // Page 1 is there twice; names tell the entries apart.
        let run = |a: &vsdx_vsd::Address, b: &vsdx_vsd::Address, position: &str| {
            let mut pages: Vec<vsdx_doc::PageEntry> = [(0, "a"), (1, "b"), (1, "c"), (2, "d")]
                .iter()
                .map(|&(id, n)| vsdx_doc::PageEntry {
                    id,
                    name: n.to_string(),
                    ..Default::default()
                })
                .collect();
            move_page_entry(&mut pages, a, b, position);
            pages.iter().map(|p| p.name.as_str()).collect::<String>()
        };
        assert_eq!(run(&at(0, 1), &at(2, 1), "before"), "bcad");
        assert_eq!(run(&at(0, 1), &at(2, 1), "after"), "bcda");
        assert_eq!(run(&at(2, 1), &at(1, 2), "before"), "abdc");
        assert_eq!(run(&at(2, 1), &at(1, 1), "after"), "abdc");
        assert_eq!(run(&at(1, 2), &at(0, 1), "before"), "cabd");
        assert_eq!(run(&at(0, 1), &at(1, 1), "before"), "abcd");
        assert_eq!(run(&at(0, 1), &at(1, 3), "after"), "abcd");
    }
}
