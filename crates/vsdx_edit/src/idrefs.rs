use crate::*;
use ooxml_tree::{Kind, Node, ScanNode, ScanStack, ScanVisitor};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use vsdx_vsd as vsd;

// The elements outside the page parts that name a page, or a shape of a
// page, by ID.
const ELEM_COMMENT_ENTRY: &str = "CommentEntry";
const ELEM_ROW_MAP: &str = "RowMap";
const ELEM_REFRESH_CONFLICT: &str = "RefreshConflict";
const ELEM_ISSUE: &str = "Issue";
const ELEM_ISSUE_TARGET: &str = "IssueTarget";
const ELEM_WINDOW: &str = "Window";
const ELEM_PUBLISHED_PAGE: &str = "PublishedPage";

/// idRefRoots are the root elements of the parts that hold them: the
/// document part, pages.xml, and the comments, windows, validation and
/// data recordsets parts the document part relates.
const ID_REF_ROOTS: [&str; 6] = [
    vsd::ELEM_VISIO_DOCUMENT,
    vsd::ELEM_PAGES,
    vsd::ELEM_COMMENTS,
    "Windows",
    "Validation",
    "DataRecordSets",
];

/// noID is the ID that stands for no page or no shape (the target of a
/// validation issue about the whole page or drawing).
pub(crate) const NO_ID: u32 = u32::MAX;

/// idRef is what an element names by ID: a page, and a shape of it
/// unless shape is noID.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct IdRef {
    pub(crate) page: u32,
    pub(crate) shape: u32,
}

/// idRefOf returns the page and shape a Visio element of this local name
/// and attributes names by ID. on is the ID of the Page element it is in,
/// noID outside one: the page of the shapes a page sheet's RefBy elements
/// name.
fn id_ref_of<'a>(
    local: &str,
    attr: &dyn Fn(&str) -> Option<Cow<'a, str>>,
    on: u32,
) -> Option<IdRef> {
    let id = |name: &str| {
        attr(name)
            .and_then(|v| gostd::strconv::parse_uint(&v, 10, 32).ok())
            .map_or(NO_ID, |u| u as u32)
    };
    let (page, shape) = match local {
        ELEM_COMMENT_ENTRY | ELEM_ROW_MAP | ELEM_REFRESH_CONFLICT | ELEM_ISSUE_TARGET => {
            (id("PageID"), id("ShapeID"))
        }
        ELEM_WINDOW if attr("ContainerType").is_none_or(|t| t == vsd::ELEM_PAGE) => {
            (id("Page"), id("Sheet"))
        }
        ELEM_PUBLISHED_PAGE => (id("ID"), NO_ID),
        ELEM_REF_BY => match attr("T").as_deref() {
            Some(vsd::ELEM_PAGE) => (id("ID"), NO_ID),
            Some(vsd::ELEM_SHAPE) => (on, id("ID")),
            _ => return None,
        },
        _ => return None,
    };
    (page != NO_ID).then_some(IdRef { page, shape })
}

/// The ID reference element n of a tree makes (id_ref_of).
fn node_id_ref(n: Node, on: u32) -> Option<IdRef> {
    id_ref_of(n.local(), &|name| n.attr(name), on)
}

/// The element removed with what element n names by ID: the issue of an
/// issue's target, else n. A window stays, and is None.
fn id_ref_owner(n: Node) -> Option<Node> {
    match n.local() {
        ELEM_WINDOW => None,
        ELEM_ISSUE_TARGET if is_elem(n.parent(), ELEM_ISSUE) => n.parent(),
        _ => Some(n),
    }
}

/// idRefScan is a visitor that reports the ID references of a part with a
/// root of idRefRoots, and stops at another root.
struct IdRefScan<'t, 's> {
    visit: &'s mut dyn FnMut(&str, IdRef),
    ns: ScanStack<'t>,
    depth: usize,
    on: u32,
}

impl<'t> ScanVisitor<'t> for IdRefScan<'t, '_> {
    /// Start reports element n when it names a page.
    fn start(&mut self, n: ScanNode<'t>) -> gostd::Result<()> {
        self.ns.push(n);
        self.depth += 1;
        let main = vsd::is_main(self.ns.space(n));
        if self.depth == 1 && (!main || !ID_REF_ROOTS.contains(&n.local())) {
            gostd::bail!("vsdx edit: no ID references");
        }
        if !main {
            return Ok(());
        }
        if n.local() == vsd::ELEM_PAGE
            && let Some(id) = scan_id(n, "ID")
        {
            self.on = id;
        }
        if let Some(r) = id_ref_of(n.local(), &|name| n.attr(name), self.on) {
            (self.visit)(n.local(), r);
        }
        Ok(())
    }

    /// End closes the innermost element.
    fn end(&mut self, _: ScanNode<'t>) -> gostd::Result<()> {
        self.ns.pop();
        self.depth -= 1;
        Ok(())
    }

    /// Leaf ignores text and markup outside elements.
    fn leaf(&mut self, _: ScanNode<'t>) -> gostd::Result<()> {
        Ok(())
    }
}

/// idRefs is what the drawing names by ID outside its page parts, read
/// once in a transaction: no operation adds such a reference, and
/// dropIDRefs takes out what it removes.
#[derive(Clone, Default)]
pub(crate) struct IdRefs {
    /// pages and shapes are the pages named and the shapes named on them,
    /// comments the shapes a comment is on.
    pub(crate) pages: BTreeSet<u32>,
    pub(crate) shapes: BTreeSet<IdRef>,
    pub(crate) comments: BTreeSet<IdRef>,
    /// parts are the parts that name any.
    parts: Vec<String>,
}

impl Workspace {
    /// idRefParts returns the parts that may hold ID references: the
    /// document part and the XML parts it relates, masters.xml excepted by
    /// its root.
    fn id_ref_parts(&self) -> Vec<String> {
        let doc = self.doc.part.borrow().clone();
        let rels = self.pkg.rels(&doc);
        let mut parts = vec![doc];
        let Ok(rels) = rels else { return parts };
        let mut seen: BTreeSet<String> = parts.iter().cloned().collect();
        for rel in rels.all().iter().filter(|rel| !rel.external()) {
            if let Ok(part) = rels.target_part(rel)
                && !seen.contains(&part)
                && self.pkg.has(&part)
                && self.pkg.is_xml(&part)
            {
                seen.insert(part.clone());
                parts.push(part);
            }
        }
        parts
    }

    /// namedByID returns the drawing's ID references.
    pub(crate) fn named_by_id(&self) -> std::cell::RefMut<'_, IdRefs> {
        let mut by_id = self.by_id.borrow_mut();
        if by_id.is_none() {
            let mut x = IdRefs::default();
            for part in self.id_ref_parts() {
                let Some(text) = self.part_text(&part) else {
                    continue;
                };
                let mut any = false;
                let mut visit = |local: &str, r: IdRef| {
                    any = true;
                    x.pages.insert(r.page);
                    if r.shape == NO_ID {
                        return;
                    }
                    x.shapes.insert(r);
                    if local == ELEM_COMMENT_ENTRY {
                        x.comments.insert(r);
                    }
                };
                let mut v = IdRefScan {
                    visit: &mut visit,
                    ns: ScanStack::default(),
                    depth: 0,
                    on: NO_ID,
                };
                // It ends early at another root, or at a fault the drawing
                // already has.
                ooxml_tree::scan_borrowed(&text, &mut v).ok();
                if any {
                    x.parts.push(part);
                }
            }
            *by_id = Some(x);
        }
        std::cell::RefMut::map(by_id, |x| x.get_or_insert_default())
    }

    /// highestPageNamed returns the highest page ID something names by ID.
    pub(crate) fn highest_page_named(&self) -> Option<u32> {
        self.named_by_id().pages.last().copied()
    }

    /// namedOutside returns the highest shape ID of page id that something
    /// outside its page part names: a comment, a data link, a validation
    /// issue, a window, the page's own sheet, or a formula or hyperlink
    /// that names the page. The drawing is read for it once.
    pub(crate) fn named_outside(&self, id: u32) -> Option<u32> {
        if self.outside.borrow().is_none() {
            let mut tops: HashMap<u32, u32> = HashMap::new();
            let mut note = |page: u32, shape: u32| {
                let top = tops.entry(page).or_insert(shape);
                *top = shape.max(*top);
            };
            for r in &self.named_by_id().shapes {
                note(r.page, r.shape);
            }
            let names = self.page_names_now();
            let ids: Vec<u32> = self.doc.pages.borrow().iter().map(|p| p.id).collect();
            self.scan_cells(&mut |c| {
                for r in c.named() {
                    let (page, sheet) = if !r.page.is_empty() {
                        match names.find(&r) {
                            Some((i, sheet)) => (ids[i], sheet),
                            None => continue,
                        }
                    } else if c.page.is_empty() || c.page == c.part {
                        continue; // a master's, or one scan_names reads
                    } else {
                        (c.page_id, r.sheet)
                    };
                    if let Some(shape) = vsdx_formula::sheet_id(&sheet) {
                        note(page, shape);
                    }
                }
            });
            *self.outside.borrow_mut() = Some(tops);
        }
        self.outside.borrow().as_ref()?.get(&id).copied()
    }

    /// dropIDRefs removes what names a deleted shape of page (one shapes
    /// holds), or the deleted page when shapes is None, by ID: its
    /// comments, its data links, the validation issues about it, a page
    /// sheet's note of what refers to it (RefBy) and its place among the
    /// published pages. A window that shows it shows the page itself, or
    /// the first page left.
    pub(crate) fn drop_id_refs(
        &self,
        page: u32,
        shapes: Option<&BTreeMap<u32, bool>>,
    ) -> gostd::Result<()> {
        let parts = {
            let mut x = self.named_by_id();
            let mut hit = shapes.is_none() && x.pages.contains(&page);
            for &shape in shapes.into_iter().flat_map(|s| s.keys()) {
                let r = IdRef { page, shape };
                hit |= x.shapes.remove(&r);
                x.comments.remove(&r);
            }
            if !hit {
                return Ok(());
            }
            if shapes.is_none() {
                x.pages.remove(&page);
                x.shapes.retain(|r| r.page != page);
                x.comments.retain(|r| r.page != page);
            }
            x.parts.clone()
        };
        for part in parts {
            let Ok(d) = self.core.tree(&part) else {
                continue; // it broke after a reference: left as it is
            };
            let mut found = Vec::new();
            let mut gone = HashSet::new();
            let mut on = NO_ID;
            if let Some(root) = d.root() {
                root.walk(&mut |n| {
                    // What an element to be removed holds goes with it: an
                    // issue may have several targets, or nested elements in
                    // any namespace.
                    if n.parent().is_some_and(|p| gone.contains(&p)) {
                        return false;
                    }
                    if n.kind() != Kind::ElementNode || !vsd::is_main(n.space()) {
                        return true;
                    }
                    if n.local() == vsd::ELEM_PAGE
                        && let Some(id) = shape_id(n)
                    {
                        on = id;
                    }
                    if let Some(r) = node_id_ref(n, on)
                        && r.page == page
                        && shapes.is_none_or(|s| r.shape != NO_ID && s.contains_key(&r.shape))
                    {
                        found.push(n);
                        if let Some(owner) = id_ref_owner(n) {
                            gone.insert(owner);
                            return false;
                        }
                    }
                    true
                });
            }
            if found.is_empty() {
                continue;
            }
            let h = self.core.part(&part).map_err(wrap_edit)?;
            for n in found {
                self.drop_id_ref(&h, n, shapes.is_none())
                    .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: {part}: {e}"))?;
            }
        }
        Ok(())
    }

    /// dropIDRef removes element n, which names a deleted shape or (page) a
    /// deleted page: an issue's target with its issue, and of a window only
    /// the attribute.
    fn drop_id_ref(&self, h: &Rc<ooxml_edit::Handle>, n: Node, page: bool) -> gostd::Result<()> {
        match id_ref_owner(n) {
            Some(owner) => h.remove_node(owner),
            None => {
                if n.attr("Sheet").is_some() {
                    h.remove_node_attr(n, "Sheet")?;
                }
                if !page {
                    return Ok(());
                }
                h.set_node_attr(n, "Page", &self.first_page().to_string())
            }
        }
    }

    /// firstPage returns the ID of the drawing's first foreground page.
    fn first_page(&self) -> u32 {
        let pages = self.doc.pages.borrow();
        let first = pages.iter().find(|p| !p.background).or(pages.first());
        first.map_or(0, |p| p.id)
    }

    /// dropRefBys removes the RefBy elements of the page tree root that name
    /// a deleted shape: they record which shapes' formulas use a cell.
    pub(crate) fn drop_ref_bys(
        &self,
        part: &str,
        root: Node,
        shapes: &BTreeMap<u32, bool>,
    ) -> gostd::Result<()> {
        let mut found = Vec::new();
        root.walk(&mut |n| {
            if is_elem(n, ELEM_REF_BY)
                && node_id_ref(n, 0).is_some_and(|r| {
                    n.attr("T").as_deref() == Some(vsd::ELEM_SHAPE)
                        && r.shape != NO_ID
                        && shapes.contains_key(&r.shape)
                })
            {
                found.push(n);
                return false;
            }
            !is_elem(n, vsd::ELEM_TEXT)
        });
        for n in found {
            let mut owner = n.parent();
            while let Some(p) = owner.filter(|&p| !is_elem(p, vsd::ELEM_SHAPE)) {
                owner = p.parent();
            }
            let Some(owner) = owner else { continue };
            self.core
                .target(part, part, &[owner])
                .remove_node(n)
                .map_err(wrap_edit)?;
        }
        Ok(())
    }
}
