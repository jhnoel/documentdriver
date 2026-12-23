use crate::*;
use ooxml_tree::Node;

impl Workspace {
    /// DeletePage deletes a page: its pages.xml entry, its part, the part's
    /// Override and relationships, the pages relationship that points at it,
    /// the parts only the page uses (its pictures and embedded documents) and
    /// what names the page by ID (dropIDRefs). It refuses a page another
    /// page names as BackPage or AssociatedPage, and the last foreground
    /// page.
    /// Chunk PGD.
    pub fn delete_page(&self, page: &str) -> std::result::Result<(), gostd::Error> {
        let a = want_page(page)?;
        if self.pages_part.is_empty() {
            return Err(not_found_at(page));
        }
        let root = self.pages_root_(page)?;
        let Some(target) = find_page_elem(root, a.container, a.page_dup) else {
            return Err(not_found_at(page));
        };
        let background = |p: Node| {
            p.attr("Background")
                .and_then(|v| vsdx_vsd::bool(&v))
                .unwrap_or(false)
        };
        let mut foreground_others = 0;
        let mut counts: std::collections::BTreeMap<u32, i64> = std::collections::BTreeMap::new();
        for p in root.elements_seq() {
            if !is_elem(p, vsdx_vsd::ELEM_PAGE) {
                continue;
            }
            let Some(pid) = shape_id(p) else { continue };
            let count = counts.entry(pid).or_insert(0);
            *count += 1;
            if p == target {
                continue;
            }
            let back = p
                .attr("BackPage")
                .and_then(|bp| gostd::strconv::parse_uint(&bp, 10, 32).ok());
            if back == Some(u64::from(a.container)) {
                let user = vsdx_vsd::page_id(pid, *count);
                return Err(gostd::errorf!(
                    "vsdx edit: {page} is the background of {user}; delete {user} first"
                ));
            }
            if connect_id(p, "AssociatedPage") == Some(a.container) {
                let user = vsdx_vsd::page_id(pid, *count);
                return Err(gostd::errorf!(
                    "vsdx edit: {page} is the associated page of {user}; delete {user} first"
                ));
            }
            if !background(p) {
                foreground_others += 1;
            }
        }
        if !background(target) && foreground_others == 0 {
            return Err(gostd::errorf!(
                "vsdx edit: {page} is the last foreground page"
            ));
        }
        let rel_id = child(target, vsdx_vsd::ELEM_REL)
            .and_then(|rel| rel.attr_ns(vsdx_vsd::NS_REL, "id"))
            .unwrap_or_default();
        let mut part_name = String::new();
        let mut rels = None;
        if !rel_id.is_empty() {
            let r = self
                .pkg
                .rels(&self.pages_part)
                .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: pages relationships: {e}"))?;
            if let Some(rel) = r.get(&rel_id) {
                part_name = r.target_part(&rel).unwrap_or_default();
            }
            rels = Some(r);
        }
        if !part_name.is_empty() && self.pkg.has(&part_name) {
            self.pkg.registers_types().map_err(wrap_edit)?; // before anything is deleted
        }
        self.core
            .delete(&self.pages_part, target)
            .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: delete {page}: {e}"))?;
        if let Some(rels) = rels {
            self.core.declare_part(&rels.name());
            rels.remove(&rel_id);
        }
        if !part_name.is_empty() && self.pkg.has(&part_name) {
            // The page's own relationships name what may go with it.
            let held: Vec<String> = match self.pkg.rels(&part_name) {
                Ok(own) => own
                    .all()
                    .iter()
                    .filter(|rel| !rel.external())
                    .filter_map(|rel| own.target_part(rel).ok())
                    .collect(),
                Err(_) => Vec::new(),
            };
            self.delete_part(&part_name)
                .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: delete part {part_name}: {e}"))?;
            self.release_parts(&held)?;
        }
        let mut pages = self.doc.pages.borrow_mut();
        if let Some(i) = page_entry_index(&pages, &a) {
            let p = pages.remove(i);
            self.note_gone_page(page, &p.name, &p.name_u);
        }
        if !part_name.is_empty() {
            self.drop_index(&part_name);
        }
        let same_id = pages.iter().any(|p| p.id == a.container);
        drop(pages);
        if same_id {
            return Ok(()); // another page has the ID: what names it names that one
        }
        self.drop_id_refs(a.container, None)
    }
}
