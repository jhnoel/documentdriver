use crate::*;
use ooxml_tree::{Document, Node};
use std::rc::Rc;

/// ErrBranch is returned when an edit cannot be applied to every
/// mc:AlternateContent branch of an object: the design requires the same
/// change in every branch, or none (core.ErrBranch).
pub fn err_branch() -> gostd::Error {
    ooxml_edit::err_branch()
}

/// Name is an element name: a namespace family (transitional and strict
/// URIs), the prefix to use if no prefix for it is in scope, and the local
/// name (core.Name).
pub type Name = ooxml_edit::Name;

/// Path is a sequence of child element names from an object's element
/// (core.Path).
pub type Path = ooxml_edit::Path;

/// AttrEdit is one attribute change (core.AttrEdit).
pub type AttrEdit = ooxml_edit::AttrEdit;

/// The namespace families the pptx edit layer writes, with the schema
/// tables that place their elements.
pub(crate) fn pml_ns() -> ooxml_edit::NS {
    ooxml_edit::NS {
        uris: pptx_derive::PML,
        prefix: "p",
        table: "p",
    }
}

pub(crate) fn dml_ns() -> ooxml_edit::NS {
    ooxml_edit::NS {
        uris: pptx_derive::DML,
        prefix: "a",
        table: "a",
    }
}

pub(crate) fn vocab() -> ooxml_edit::Vocab {
    let rel = ooxml_edit::NS {
        uris: pptx_derive::REL,
        prefix: "r",
        table: "",
    };
    ooxml_edit::Vocab(vec![pml_ns(), dml_ns(), rel])
}

/// P returns a PresentationML element name.
pub fn p(local: impl Into<std::borrow::Cow<'static, str>>) -> ooxml_edit::Name {
    pml_ns().name(local)
}

/// A returns a DrawingML element name.
pub fn a(local: impl Into<std::borrow::Cow<'static, str>>) -> ooxml_edit::Name {
    dml_ns().name(local)
}

/// Q returns an element name in a single namespace uri.
pub fn q(
    uri: &'static str,
    prefix: &'static str,
    local: impl Into<std::borrow::Cow<'static, str>>,
) -> ooxml_edit::Name {
    ooxml_edit::q(uri, prefix, local)
}

/// Handle is a write handle on one object: every mc:AlternateContent
/// branch element of one address. It is the core's Handle (whose methods
/// are the only mutators operation code uses; each applies to every branch
/// or fails) with the object's address and the slide-specific reads and
/// writes. A Handle is obtained only from Workspace.Target, which declares
/// the object in the write set, or Peek, which declares nothing.
#[derive(Clone)]
pub struct Handle {
    pub handle: Rc<ooxml_edit::Handle>,
    pub(crate) w: Rc<Workspace>,
    pub(crate) ref_: Ref,
    /// cell is set on a table cell's handle (Workspace.TableCell): its
    /// elements are the cell's a:txBody in every branch.
    pub(crate) cell: bool,
}

/// The core handle's methods are the handle's (Go's embedding).
impl std::ops::Deref for Handle {
    type Target = ooxml_edit::Handle;
    fn deref(&self) -> &ooxml_edit::Handle {
        &self.handle
    }
}

impl ooxml_edit::Branched for Handle {
    fn branches(&self) -> i64 {
        self.handle.branches()
    }
}

impl Handle {
    /// TextBody returns branch i's text body for reading: the object's
    /// p:txBody, or on a table cell's handle the cell's a:txBody; nil when
    /// there is none.
    pub fn text_body(&self, i: i64) -> Option<Node> {
        if self.cell {
            return Some(self.elem(i));
        }
        pptx_derive::child(self.elem(i), pptx_derive::PML, "txBody")
    }

    /// OriginalTextBody returns branch i's text body as the input held it
    /// (core Handle.OriginalBranch), detached, for reading; nil when the input had
    /// none: the object, or its text body, is the plan's.
    pub fn original_text_body(&self, i: i64) -> std::result::Result<Option<Node>, gostd::Error> {
        let Some(o) = self.original_branch(i)? else {
            return Ok(None);
        };
        if self.cell {
            return Ok(Some(o));
        }
        Ok(pptx_derive::child(o, pptx_derive::PML, "txBody"))
    }

    /// bodyPath is the path from the handle's element to its text body.
    pub(crate) fn body_path(&self) -> ooxml_edit::Path {
        if self.cell {
            return ooxml_edit::Path(Vec::new());
        }
        ooxml_edit::Path(vec![p("txBody")])
    }

    /// Ref returns the handle's address.
    pub fn ref_(&self) -> Ref {
        self.ref_.clone()
    }

    /// Kind returns the local name of the projected element (sp, cxnSp, grpSp,
    /// pic, graphicFrame, contentPart).
    pub fn kind(&self) -> String {
        self.elem(0).local().to_string()
    }
}

impl Workspace {
    /// Target resolves ref to a Handle and declares the object, in every
    /// branch, as a target of the plan: its own content may change.
    pub fn target(self: &Rc<Self>, ref_: &Ref) -> std::result::Result<Rc<Handle>, gostd::Error> {
        if ref_.is_zero() {
            gostd::bail!(wrap err_no_object(); "{}: zero address", err_no_object());
        }
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        let br = counterparts(e).map_err(|err| gostd::errorf!(wrap err; "{ref_}: {err}"))?;
        let handle = self.core.target(&ref_.part, &ref_.string(), &br);
        Ok(Rc::new(Handle {
            handle,
            w: self.clone(),
            ref_: ref_.clone(),
            cell: false,
        }))
    }

    /// SlideContainer declares a slide's shape tree as a container of the
    /// plan: objects may be added to it, removed from it or reordered in it.
    pub fn slide_container(&self, part: &str) -> std::result::Result<(), gostd::Error> {
        let (_, st) = self.sp_tree(part)?;
        self.core.declare_container(part, st);
        Ok(())
    }

    /// Container declares the group at ref (every branch) as a container of
    /// the plan: its child objects may be added, removed or reordered.
    pub fn container(&self, ref_: &Ref) -> std::result::Result<(), gostd::Error> {
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        if !is_group(e) {
            gostd::bail!("{ref_} is not a group");
        }
        for b in counterparts(e)? {
            self.core.declare_container(&ref_.part, b);
        }
        Ok(())
    }
}

/// enclosingBranch returns the nearest mc:Choice or mc:Fallback around e
/// that belongs to an object-level mc:AlternateContent, and that element.
pub(crate) fn enclosing_branch(e: Node) -> Option<(Node, Node)> {
    let mut next = e.parent();
    while let Some(p) = next {
        if is_branch(p)
            && let Some(ac) = p.parent().filter(|&ac| is_ac(ac))
        {
            return Some((p, ac));
        }
        if pptx_derive::is(p, pptx_derive::PML, "spTree") {
            return None;
        }
        next = p.parent();
    }
    None
}

/// isBranch reports whether e is an mc:Choice or mc:Fallback element.
pub(crate) fn is_branch(e: impl Into<Option<Node>>) -> bool {
    let e = e.into();
    pptx_derive::is(e, pptx_derive::MC, "Choice") || pptx_derive::is(e, pptx_derive::MC, "Fallback")
}

/// branchObjects lists the objects in a branch subtree in document order,
/// groups included.
pub(crate) fn branch_objects(branch: Node) -> Vec<Node> {
    fn walk(c: Node, out: &mut Vec<Node>) {
        for e in c.elements_seq() {
            if is_object(e) {
                out.push(e);
                if is_group(e) {
                    walk(e, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(branch, &mut out);
    out
}

/// counterparts returns e followed by the matching object in every other
/// branch of the mc:AlternateContent around it: the object with the same
/// cNvPr id and the same ordinal among that id within its branch. An
/// object outside mc:AlternateContent is its own only branch.
pub(crate) fn counterparts(e: Node) -> std::result::Result<Vec<Node>, gostd::Error> {
    let Some((branch, ac)) = enclosing_branch(e) else {
        return Ok(vec![e]);
    };
    if enclosing_branch(ac).is_some() {
        gostd::bail!(wrap err_branch(); "{}: nested mc:AlternateContent is not supported for writes", err_branch());
    }
    let id = object_id(e);
    let mut ord = 0;
    for o in branch_objects(branch) {
        if object_id(o) == id {
            ord += 1;
        }
        if o == e {
            break;
        }
    }
    let mut out = vec![e];
    for b in ac.elements_seq() {
        if b == branch || !is_branch(b) {
            continue;
        }
        let mut n = 0;
        let mut found = None;
        for o in branch_objects(b) {
            if object_id(o) == id {
                n += 1;
                if n == ord {
                    found = Some(o);
                    break;
                }
            }
        }
        let Some(found) = found else {
            gostd::bail!(wrap err_branch(); "{}: {} has no object with id {id}", err_branch(), b.name());
        };
        out.push(found);
    }
    Ok(out)
}

impl Handle {
    /// ParentMap returns the map from branch i's parent coordinate space (its
    /// enclosing group's child space, or the slide) to slide space.
    pub fn parent_map(&self, i: i64) -> std::result::Result<pptx_derive::Parent, gostd::Error> {
        let mut pm = pptx_derive::root();
        for group in self.groups(i).into_iter().rev() {
            let g = pptx_derive::read_group_xfrm(pptx_derive::xfrm_elem(group));
            pm = g
                .and_then(|g| pm.child(g.float()))
                .map_err(|err| gostd::errorf!(wrap err; "enclosing group: {err}"))?;
        }
        Ok(pm)
    }

    /// Chain returns branch i's inheritance chain: the object itself, then its
    /// matching layout and master placeholders, as the read model builds it.
    pub fn chain(&self, i: i64) -> std::result::Result<Vec<pptx_derive::Link>, gostd::Error> {
        let (lay, mst) = self.w.layout_trees(&self.ref_.part)?;
        let of = pptx_derive::Placeholders::of;
        let (chain, _, _) = pptx_derive::placeholder_chain(self.elem(i), &of(lay), &of(mst));
        Ok(chain)
    }
}

impl Workspace {
    /// layoutTrees returns the shape trees of a slide's layout and master, nil
    /// where there is none.
    pub(crate) fn layout_trees(
        &self,
        part: &str,
    ) -> std::result::Result<(Option<Node>, Option<Node>), gostd::Error> {
        let (lay_name, lay_doc) = self.related(part, ooxml_ctypes::REL_SLIDE_LAYOUT)?;
        let Some(lay_doc) = lay_doc else {
            return Ok((None, None));
        };
        let sp_tree =
            |doc: Document| pptx_derive::path(doc.root(), pptx_derive::PML, &["cSld", "spTree"]);
        let (_, mst_doc) = self.related(&lay_name, ooxml_ctypes::REL_SLIDE_MASTER)?;
        Ok((sp_tree(lay_doc), mst_doc.and_then(sp_tree)))
    }

    /// related loads the part related to src by the first relationship of type
    /// want (a ctypes.Rel constant, either vocabulary).
    pub(crate) fn related(
        &self,
        src: &str,
        want: &str,
    ) -> std::result::Result<(String, Option<Document>), gostd::Error> {
        let rels = self.pkg.rels(src)?;
        for r in rels.all() {
            if ooxml_ctypes::is(&r.type_, want) && !r.external() {
                let name = rels.target_part(&r)?;
                // A layout, master or theme that cannot be parsed is a
                // defect the slide did not make: it supplies nothing, as if
                // absent, and an operation that needs what it would supply
                // then finds the value not derived (docs/contract.md,
                // section 10). It never blocks an edit that does not.
                let doc = self.tree(&name).ok();
                return Ok((name, doc));
            }
        }
        Ok((String::new(), None))
    }
}

/// KindName returns the kind of an object element (local name sp,
/// cxnSp, ...) in a message's plan terms: shape, connector, group,
/// picture, graphic frame or content part (a graphic frame and a content
/// part read as other); another name as it is.
pub fn kind_name(local: &str) -> String {
    match local {
        "sp" => "shape",
        "cxnSp" => "connector",
        "grpSp" => "group",
        "pic" => "picture",
        "graphicFrame" => "graphic frame",
        "contentPart" => "content part",
        _ => local,
    }
    .to_string()
}
