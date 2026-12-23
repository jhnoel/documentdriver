use crate::*;
use ooxml_tree::Node;

/// PageEntry writes a page's entry in pages.xml, given its relationship id.
pub type PageEntry<'a> = &'a mut dyn FnMut(&str) -> gostd::Result<Vec<u8>>;

impl Workspace {
    /// AddPage adds a page: its entry (emit.PageXML) in pages.xml after the
    /// page after (appended when ""), its part (emit.PageContentsXML) at the
    /// next free visio/pages/page<n>.xml with one Override and one
    /// relationship. It returns the page's address. Chunk E2.
    pub fn add_page(
        &self,
        entry: Option<PageEntry>,
        after: &str,
    ) -> std::result::Result<String, gostd::Error> {
        let Some(entry) = entry else {
            return Err(gostd::errorf!(
                "vsdx edit: a page entry function is required"
            ));
        };
        if self.pages_part.is_empty() {
            return Err(not_found_at("pages"));
        }
        self.pkg.registers_types().map_err(wrap_edit)?;
        let after_addr = if after.is_empty() {
            None
        } else {
            Some(want_page(after)?)
        };
        let root = self.pages_root_("pages")?;
        let mut largest: Option<u32> = None;
        let mut after_node = None;
        let mut after_seen = 0;
        for p in root.elements_seq() {
            if !is_elem(p, vsdx_vsd::ELEM_PAGE) {
                continue;
            }
            let Some(pid) = shape_id(p) else { continue };
            largest = largest
                .max(Some(pid))
                .max(connect_id(p, "BackPage").filter(|&back| back != NO_ID))
                .max(connect_id(p, "AssociatedPage").filter(|&other| other != NO_ID));
            if let Some(a) = after_addr.as_ref().filter(|a| a.container == pid) {
                after_seen += 1;
                if after_seen == a.page_dup {
                    after_node = Some(p);
                }
            }
        }
        if after_addr.is_some() && after_node.is_none() {
            return Err(not_found_at(after));
        }
        let next_id = match largest {
            None => 0,
            Some(u32::MAX) => return Err(gostd::errorf!("vsdx edit: page ID space exhausted")),
            Some(n) => n + 1,
        };
        // Nor does a new page take an ID something still names: a comment
        // or a window left of a page that is gone.
        let next_id = match self.highest_page_named() {
            Some(named) if named >= next_id => named + 1,
            _ => next_id,
        };
        // The new page's relationship cannot be added to a
        // relationships part that cannot be read (§10).
        let rels = self
            .pkg
            .rels(&self.pages_part)
            .map_err(|e| unreadable("pages", &e.to_string()))?;
        let rel_id = rels.next_id();
        let part_name = next_page_part(&self.pkg, &gostd::path::dir(&self.pages_part));
        let frag =
            entry(&rel_id).map_err(|e| gostd::errorf!(wrap e; "vsdx edit: page entry: {e}"))?;
        let nodes = self
            .core
            .parse(root, &frag, &std::collections::BTreeMap::new())
            .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: page entry: {e}"))?;
        let page_node = match nodes[..] {
            [n] if is_elem(n, vsdx_vsd::ELEM_PAGE) => n,
            _ => {
                return Err(gostd::errorf!(
                    "vsdx edit: page entry is not a single Page element"
                ));
            }
        };
        let Some(rel_elem) = child(page_node, vsdx_vsd::ELEM_REL) else {
            return Err(gostd::errorf!("vsdx edit: page entry has no Rel"));
        };
        let got_rel = rel_elem.attr_ns(vsdx_vsd::NS_REL, "id");
        if got_rel.as_deref() != Some(rel_id.as_str()) {
            let got = got_rel.as_deref().unwrap_or_default();
            return Err(gostd::errorf!(
                "vsdx edit: page entry relates {}, want {}",
                gostd::fmt::Q(got),
                gostd::fmt::Q(rel_id.as_str())
            ));
        }
        let pos = match after_node {
            Some(n) => ooxml_edit::after(n, None),
            None => self.core.slot_end(
                root,
                "v:Pages",
                &vsdx_ns().name(vsdx_vsd::ELEM_PAGE),
                true,
                None,
                None,
            )?,
        };
        let name = page_node.attr("Name").unwrap_or_default().into_owned();
        let name_u = page_node.attr("NameU").unwrap_or_default().into_owned();
        self.add_part(
            &part_name,
            &vsdx_emit::page_contents_xml(),
            ooxml_ctypes::CTMS_VISIO_PAGE,
        )?;
        let got_id = self.add_rel(
            &self.pages_part,
            ooxml_ctypes::REL_PAGE,
            gostd::path::base(&part_name),
        )?;
        if got_id != rel_id {
            return Err(gostd::errorf!(
                "vsdx edit: relationship {}, want {}",
                gostd::fmt::Q(got_id.as_str()),
                gostd::fmt::Q(rel_id.as_str())
            ));
        }
        self.core.insert(
            &self.pages_part,
            pos,
            page_node,
            &[node_attr(page_node, "ID", next_id.to_string())],
        )?;
        self.doc.pages.borrow_mut().push(vsdx_doc::PageEntry {
            id: next_id,
            name,
            name_u,
            page_sheet: child(page_node, vsdx_vsd::ELEM_PAGE_SHEET),
            part: part_name,
            ..Default::default()
        });
        Ok(vsdx_vsd::page_id(next_id, 1))
    }

    /// RenamePage sets a page's Name and NameU, and rewrites what names the
    /// page by its name (renameRefs); a name another page has (ignoring case)
    /// is refused. It returns the addresses of the shapes and pages that were
    /// rewritten. Chunk E2.
    pub fn rename_page(&self, page: &str, name: &str) -> gostd::Result<Vec<String>> {
        if name.is_empty() {
            return Err(gostd::errorf!("vsdx edit: a page name cannot be empty"));
        }
        let a = want_page(page)?;
        if self.pages_part.is_empty() {
            return Err(not_found_at(page));
        }
        let root = self.pages_root_(page)?;
        let Some(target) = find_page_elem(root, a.container, a.page_dup) else {
            return Err(not_found_at(page));
        };
        for p in root.elements_seq() {
            if !is_elem(p, vsdx_vsd::ELEM_PAGE) || p == target {
                continue;
            }
            if ["Name", "NameU"]
                .iter()
                .any(|n| ascii::equal_fold(&p.attr(n).unwrap_or_default(), name))
            {
                return Err(gostd::errorf!(
                    "vsdx edit: page name {} is already used",
                    gostd::fmt::Q(name)
                ));
            }
        }
        let at = page_entry_index(&self.doc.pages.borrow(), &a);
        let changed = match at {
            Some(i) => self.rename_refs(i, name)?,
            None => Vec::new(),
        };
        let h = self.core.target(&self.pages_part, page, &[target]);
        h.set_attr(&ooxml_edit::Path::default(), "NameU", name)?;
        h.set_attr(&ooxml_edit::Path::default(), "Name", name)?;
        if let Some(i) = at {
            let mut pages = self.doc.pages.borrow_mut();
            pages[i].name = name.to_string();
            pages[i].name_u = name.to_string();
        }
        Ok(changed)
    }
}

/// findPageElem returns the dup-th Page with stored ID id in root (the
/// root's Page children, in stored order), or nil.
pub(crate) fn find_page_elem(root: Node, id: u32, dup: i64) -> Option<Node> {
    let mut seen = 0;
    root.elements_seq().find(|&p| {
        if !is_elem(p, vsdx_vsd::ELEM_PAGE) || shape_id(p) != Some(id) {
            return false;
        }
        seen += 1;
        seen == dup
    })
}

impl Workspace {
    /// pagesRoot returns the root of the pages.xml working tree, reporting
    /// target unreadable when the part is missing, malformed or not a Pages
    /// part.
    pub(crate) fn pages_root_(&self, target: &str) -> std::result::Result<Node, gostd::Error> {
        let d = self
            .core
            .tree(&self.pages_part)
            .map_err(|e| unreadable(target, &e.to_string()))?;
        match d.root() {
            Some(root) if is_elem(root, vsdx_vsd::ELEM_PAGES) => Ok(root),
            _ => Err(unreadable(
                target,
                &format!("it is not a {} part", vsdx_vsd::ELEM_PAGES),
            )),
        }
    }
}

/// nextPagePart returns the next free part name dir/page<n>.xml, n from 1:
/// one that the package does not hold and did not hold when it was opened.
/// A new page is a new part, never a replacement of a deleted page's part.
pub(crate) fn next_page_part(pkg: &opc::Package, dir: &str) -> String {
    let mut n = 1;
    loop {
        let cand = gostd::path::join(&[dir, &format!("page{n}.xml")]);
        if !pkg.has(&cand) && !pkg.in_input(&cand) {
            return cand;
        }
        n += 1;
    }
}

impl Workspace {
    /// SetPageBackground sets the Background and BackPage attributes of
    /// the Page element of page (docs/contract.md §3, Background pages):
    /// background, when not nil, writes Background='1' or removes it;
    /// clearBack removes BackPage; back, when not nil, writes BackPage as
    /// that page ID. The document's page entries follow.
    pub fn set_page_background(
        &self,
        page: &str,
        background: Option<&bool>,
        back: Option<&u32>,
        clear_back: bool,
    ) -> std::result::Result<(), gostd::Error> {
        let a = vsdx_vsd::parse(page).map_err(wrap_edit)?;
        if a.kind != vsdx_vsd::KIND_PAGE || a.in_master || self.pages_part.is_empty() {
            return Err(not_found_at(page));
        }
        let root = self.pages_root_(page)?;
        let Some(target) = find_page_elem(root, a.container, a.page_dup) else {
            return Err(not_found_at(page));
        };
        let h = self.core.target(&self.pages_part, page, &[target]);
        let at = ooxml_edit::Path::default();
        match background {
            Some(true) => h.set_attr(&at, "Background", "1")?,
            Some(false) => h.remove_attr(&at, "Background")?,
            None => {}
        }
        if clear_back {
            h.remove_attr(&at, "BackPage")?;
        }
        if let Some(back) = back {
            h.set_attr(&at, "BackPage", &back.to_string())?;
        }
        let mut pages = self.doc.pages.borrow_mut();
        if let Some(i) = page_entry_index(&pages, &a) {
            let e = &mut pages[i];
            if let Some(&b) = background {
                e.background = b;
            }
            if clear_back {
                e.back_page = 0;
                e.has_back = false;
            }
            if let Some(&b) = back {
                e.back_page = b;
                e.has_back = true;
            }
        }
        Ok(())
    }

    /// PagesRoot returns the Pages element of the working pages part, for
    /// callers that read page attributes without opening the document.
    pub fn pages_root(&self) -> std::result::Result<Option<Node>, gostd::Error> {
        if self.pages_part.is_empty() {
            return Err(err_not_found());
        }
        self.pages_root_("pages").map(Some)
    }
}
