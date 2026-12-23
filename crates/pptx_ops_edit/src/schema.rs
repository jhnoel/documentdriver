use crate::*;
use ooxml_tree::{Kind, Node};
use std::collections::{BTreeMap, HashMap};

/// ErrUnknownParent: the parent's complex type is not tabulated, so
/// where a child goes is not known.
pub fn err_unknown_parent() -> gostd::Error {
    ooxml_edit::err_unknown_parent()
}

/// ErrNotAChild: the schema does not allow the child in the parent.
pub fn err_not_a_child() -> gostd::Error {
    ooxml_edit::err_not_a_child()
}

/// ErrRepeated: the child's position repeats, so Ensure cannot say
/// which occurrence is meant.
pub fn err_repeated() -> gostd::Error {
    ooxml_edit::err_repeated()
}

/// ErrAmbiguousPlace: the parent holds elements the table does not
/// know and none of its known children fixes the position.
pub fn err_ambiguous_place() -> gostd::Error {
    ooxml_edit::err_ambiguous_place()
}

/// presentationType is the complex type of the presentation part's root,
/// p:presentation, whose children (the slide list among them) EnsureIn
/// places.
pub(crate) const PRESENTATION_TYPE: &str = "p:CT_Presentation";

/// objectType returns the complex type of an object element (p:sp is
/// p:CT_Shape), of the presentation element (p:CT_Presentation), or of a
/// table cell's text body (a:CT_TextBody, the element a cell's Handle
/// starts at): the edit core's Format.Type for slides and the
/// presentation.
pub(crate) fn object_type(obj: impl Into<Option<Node>>) -> Option<String> {
    let obj = obj.into()?;
    if is_cell_body(obj) {
        return Some(CELL_BODY_TYPE.to_string());
    }
    if !pptx_derive::in_(obj, pptx_derive::PML) {
        return None;
    }
    match obj.local() {
        "presentation" => Some(PRESENTATION_TYPE.to_string()),
        // the object elements whose paths start a type walk; each one's
        // complex type is the type the schema gives it as a child of a group
        "sp" | "cxnSp" | "pic" | "grpSp" => child_type(GROUP_TYPE, &format!("p:{}", obj.local())),
        _ => None,
    }
}

/// groupType is the complex type of a shape tree or group, whose objects
/// fill one repeated slot.
pub(crate) const GROUP_TYPE: &str = "p:CT_GroupShape";

/// Anchor says where an object goes among the objects of a container: at
/// the back (first in paint order), at the front (last), or before or
/// after another object of the same container.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Anchor {
    pub(crate) kind: i64,
    pub(crate) ref_: Ref,
}

pub(crate) const ANCHOR_FRONT: i64 = 0;

pub(crate) const ANCHOR_BACK: i64 = 1;

pub(crate) const ANCHOR_BEFORE: i64 = 2;

pub(crate) const ANCHOR_AFTER: i64 = 3;

pub(crate) const ANCHOR_IN_FRONT: i64 = 4;

pub(crate) const ANCHOR_IN_BACK: i64 = 5;

/// InFront is the front of group g's children: painted last within the
/// group. It places a new object inside a group.
pub fn in_front(g: &Ref) -> Anchor {
    Anchor {
        kind: ANCHOR_IN_FRONT,
        ref_: g.clone(),
    }
}

/// InBack is the back of group g's children: painted first within the
/// group.
pub fn in_back(g: &Ref) -> Anchor {
    Anchor {
        kind: ANCHOR_IN_BACK,
        ref_: g.clone(),
    }
}

/// Front is the end of the container's objects: painted last, on top. For
/// a new object, the container is the slide's shape tree.
pub fn front() -> Anchor {
    Anchor {
        kind: ANCHOR_FRONT,
        ref_: Ref::default(),
    }
}

/// Back is the start of the container's objects: painted first.
pub fn back() -> Anchor {
    Anchor {
        kind: ANCHOR_BACK,
        ref_: Ref::default(),
    }
}

/// Before is immediately before (behind) the object r, in r's container.
pub fn before(r: &Ref) -> Anchor {
    Anchor {
        kind: ANCHOR_BEFORE,
        ref_: r.clone(),
    }
}

/// After is immediately after (in front of) the object r, in r's
/// container.
pub fn after(r: &Ref) -> Anchor {
    Anchor {
        kind: ANCHOR_AFTER,
        ref_: r.clone(),
    }
}

/// unitOf returns the element that stands for an object in its container:
/// the object itself, or the object-level mc:AlternateContent around it
/// when that holds only this object in each branch. Other objects in
/// mc:AlternateContent have no unit of their own and cannot be placed,
/// removed or copied on their own.
pub(crate) fn unit_of(e: Node) -> std::result::Result<Node, gostd::Error> {
    let Some((branch, ac)) = enclosing_branch(e) else {
        return Ok(e);
    };
    if enclosing_branch(ac).is_some() {
        gostd::bail!(wrap err_branch(); "{}: nested mc:AlternateContent is not supported for writes", err_branch());
    }
    if e.parent() != Some(branch) {
        gostd::bail!(wrap err_branch(); "{}: the object is inside a group in mc:AlternateContent", err_branch());
    }
    for b in ac.elements_seq() {
        if !is_branch(b) {
            continue;
        }
        if b.elements_seq().filter(|&c| is_object(c)).count() != 1 {
            gostd::bail!(wrap err_branch(); "{}: the mc:AlternateContent around the object holds other objects", err_branch());
        }
    }
    Ok(ac)
}

impl Workspace {
    /// place returns where an anchor puts a unit. def is the container for
    /// Front and Back; except is a unit being moved, skipped as a neighbour.
    pub(crate) fn place(
        &self,
        part: &str,
        def: Node,
        at: &Anchor,
        except: Option<Node>,
    ) -> std::result::Result<ooxml_edit::Position, gostd::Error> {
        if at.kind == ANCHOR_FRONT || at.kind == ANCHOR_BACK {
            return self.container_end(def, at.kind == ANCHOR_FRONT, except);
        }
        if at.ref_.part != part {
            gostd::bail!("anchor {} is on another slide", at.ref_);
        }
        let e = self.find(&at.ref_.part, &at.ref_.id, at.ref_.ord)?;
        if at.kind == ANCHOR_IN_FRONT || at.kind == ANCHOR_IN_BACK {
            if !is_group(e) {
                gostd::bail!("{} is not a group", at.ref_);
            }
            return self.container_end(e, at.kind == ANCHOR_IN_FRONT, except);
        }
        let u = unit_of(e).map_err(|err| gostd::errorf!(wrap err; "anchor {}: {err}", at.ref_))?;
        if Some(u) == except {
            gostd::bail!("{} cannot be placed relative to itself", at.ref_);
        }
        if at.kind == ANCHOR_BEFORE {
            return Ok(ooxml_edit::before(u));
        }
        Ok(ooxml_edit::after(u, except))
    }

    /// containerEnd returns the insertion point at the front (after the last
    /// object, before p:extLst) or the back (after p:grpSpPr, before the first
    /// object) of a shape tree or group, by the schema table of
    /// CT_GroupShape. Object-level mc:AlternateContent counts as an object.
    pub(crate) fn container_end(
        &self,
        c: Node,
        front: bool,
        except: Option<Node>,
    ) -> std::result::Result<ooxml_edit::Position, gostd::Error> {
        self.core.slot_end(
            c,
            GROUP_TYPE,
            &p("sp"),
            front,
            except,
            Some(&mut |e| is_ac(e)),
        )
    }
}

/// checkContainer fails unless c is a shape tree or group outside
/// mc:AlternateContent: groups inside one are refused, since the same
/// change would be needed in every branch.
pub(crate) fn check_container(c: Node) -> std::result::Result<(), gostd::Error> {
    if !pptx_derive::is(c, pptx_derive::PML, "spTree") && !is_group(c) {
        gostd::bail!(
            "objects can be placed only in a shape tree or group, not in {}",
            c.name()
        );
    }
    if enclosing_branch(c).is_some() {
        gostd::bail!(wrap err_branch(); "{}: placing objects in a group inside mc:AlternateContent", err_branch());
    }
    Ok(())
}

impl Workspace {
    /// InsertObject parses frag, a single p:sp, p:cxnSp, p:pic or p:grpSp
    /// element whose prefixes ns resolves (as in tree.ParseFragment), gives it
    /// a new id from NextID and inserts it at the anchor (Front and Back are
    /// the slide's shape tree). Namespace URIs in ns from a transitional or
    /// strict family take the family member in scope. It declares the
    /// container and returns the new object's address.
    pub fn insert_object(
        &self,
        part: &str,
        frag: &[u8],
        ns: &BTreeMap<String, String>,
        at: &Anchor,
    ) -> std::result::Result<Ref, gostd::Error> {
        let (_, st) = self.sp_tree(part)?;
        let pos = self.place(part, st, at, None)?;
        let container = container_of(pos)?;
        let nodes = self.core.parse(container, frag, ns)?;
        // A detached fragment resolves its prefixes only once inserted; check
        // the name through the namespace map it was parsed with.
        let u = match nodes[..] {
            [u] if u.kind() == Kind::ElementNode
                && is_object_kind(u.local())
                && u.local() != "contentPart"
                && in_pml(u, ns) =>
            {
                u
            }
            _ => gostd::bail!("fragment is not a single p:sp, p:cxnSp, p:pic or p:grpSp element"),
        };
        let Some(cnv) = c_nv_pr(u) else {
            gostd::bail!("fragment has no cNvPr");
        };
        let id = self.next_id(part)?;
        check_container(container)?;
        self.core.insert(part, pos, u, &[id_attr(cnv, &id)])?;
        if !is_object(u) {
            gostd::bail!("inserted fragment is not a PresentationML object");
        }
        Ok(Ref {
            part: part.to_string(),
            id,
            ord: 1,
        })
    }
}

/// parent_of returns the element u is in: an object resolved on a slide
/// has one.
fn parent_of(u: Node) -> std::result::Result<Node, gostd::Error> {
    u.parent()
        .ok_or_else(|| gostd::errors::new("the object is in no container"))
}

/// container_of returns the element pos is in, which every position made
/// from a container has.
fn container_of(pos: ooxml_edit::Position) -> std::result::Result<Node, gostd::Error> {
    pos.container()
        .ok_or_else(|| gostd::errors::new("the position is in no container"))
}

/// in_pml reports whether ns binds the prefix of the detached element n to
/// a PresentationML namespace.
fn in_pml(n: Node, ns: &BTreeMap<String, String>) -> bool {
    ns.get(n.prefix())
        .is_some_and(|uri| pptx_derive::PML.contains(&uri.as_str()))
}

/// id_attr is the id attribute value for element n of a detached unit.
fn id_attr(n: Node, value: &str) -> ooxml_edit::NodeAttr {
    ooxml_edit::NodeAttr {
        node: n,
        name: "id".into(),
        value: value.into(),
    }
}

/// cNvPr returns an object element's cNvPr.
pub(crate) fn c_nv_pr(e: Node) -> Option<Node> {
    for c in e.elements_seq() {
        if c.local().starts_with("nv")
            && let Some(cc) = c.elements_seq().find(|cc| cc.local() == "cNvPr")
        {
            return Some(cc);
        }
    }
    None
}

impl Workspace {
    /// MoveObject moves the object at ref (with its own mc:AlternateContent,
    /// if any) to the anchor within its own container: paint order only,
    /// never into another group (Front and Back are the ends of its own
    /// container). The object's bytes do not change; the container is
    /// declared. Moving an object to where it is changes nothing.
    pub fn move_object(&self, ref_: &Ref, at: &Anchor) -> std::result::Result<(), gostd::Error> {
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        let u = unit_of(e).map_err(|err| gostd::errorf!(wrap err; "{ref_}: {err}"))?;
        let cur = parent_of(u)?;
        let pos = self.place(&ref_.part, cur, at, Some(u))?;
        if pos.container() != Some(cur) {
            gostd::bail!(
                "{ref_} and its anchor {} are in different containers; reorder moves only within one (the slide or one group)",
                at.ref_
            );
        }
        if pos.holds(u) {
            return Ok(());
        }
        check_container(cur)?;
        self.core.move_(&ref_.part, u, pos)
    }

    /// RemoveObject removes the object at ref (with its own
    /// mc:AlternateContent, if any), declaring it as a target and its
    /// container. Objects elsewhere that refer to it (glue) are not changed.
    pub fn remove_object(&self, ref_: &Ref) -> std::result::Result<(), gostd::Error> {
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        let u = unit_of(e).map_err(|err| gostd::errorf!(wrap err; "{ref_}: {err}"))?;
        check_container(parent_of(u)?)?;
        self.core.delete(&ref_.part, u)
    }

    /// DuplicateObject copies the object at ref (with its own
    /// mc:AlternateContent, if any) and inserts the copy immediately after
    /// it, in the same container. Every object id in the copy gets a new id
    /// from NextID, one per distinct original id (so mc branches stay
    /// paired); glue between objects inside the copy follows the new ids and
    /// glue to objects outside it is kept; each a16:creationId gets a new GUID
    /// from newGUID (one per distinct original); every other extension and
    /// relationship id is copied as it is, so pictures share their media. It
    /// returns the copy's address.
    pub fn duplicate_object(
        &self,
        ref_: &Ref,
        new_guid: &mut dyn FnMut() -> String,
    ) -> std::result::Result<Ref, gostd::Error> {
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        let u = unit_of(e).map_err(|err| gostd::errorf!(wrap err; "{ref_}: {err}"))?;
        let cp = self.core.copy(u)?;
        // The copy has the original's structure; namespaces are classified on
        // the original, where they resolve (the detached copy resolves its
        // prefixes only once inserted).
        let elems = |r: Node| {
            let mut out = Vec::new();
            r.walk(&mut |n| {
                if n.kind() == Kind::ElementNode {
                    out.push(n);
                }
                true
            });
            out
        };
        let (orig, copies) = (elems(u), elems(cp));
        if orig.len() != copies.len() {
            gostd::bail!("copy does not match the original");
        }
        let (mut cnvs, mut glue, mut cids) = (Vec::new(), Vec::new(), Vec::new());
        for (&n, &c) in orig.iter().zip(&copies) {
            match n.local() {
                "cNvPr" if n.parent().is_some_and(|p| p.local().starts_with("nv")) => cnvs.push(c),
                "stCxn" | "endCxn" if pptx_derive::in_(n, pptx_derive::DML) => glue.push(c),
                "creationId" if n.space() == NS_A16 => cids.push(c),
                _ => {}
            }
        }
        let old_id = |n: Node| n.attr("id").unwrap_or_default().into_owned();
        let mut set = Vec::new();
        let mut ids: HashMap<String, String> = HashMap::new();
        let mut new_id = String::new();
        for n in cnvs {
            let old = old_id(n);
            let nid = match ids.get(&old) {
                Some(nid) => nid.clone(),
                None => {
                    let nid = self.next_id(&ref_.part)?;
                    ids.insert(old, nid.clone());
                    nid
                }
            };
            set.push(id_attr(n, &nid));
            if new_id.is_empty() {
                new_id = nid;
            }
        }
        for n in glue {
            if let Some(nid) = ids.get(&old_id(n)) {
                set.push(id_attr(n, nid));
            }
        }
        let mut guids: HashMap<String, String> = HashMap::new();
        for n in cids {
            let g = guids.entry(old_id(n)).or_insert_with(&mut *new_guid);
            set.push(id_attr(n, g));
        }
        if new_id.is_empty() {
            gostd::bail!("object has no cNvPr");
        }
        // Immediately after the original, before any whitespace that follows
        // it, so that deleting the original leaves the copy exactly where the
        // original was.
        check_container(parent_of(u)?)?;
        self.core
            .insert(&ref_.part, ooxml_edit::just_after(u), cp, &set)?;
        Ok(Ref {
            part: ref_.part.clone(),
            id: new_id,
            ord: 1,
        })
    }
}

/// nsA16 is the Office 2014 drawing namespace of a16:creationId.
pub(crate) const NS_A16: &str = "http://schemas.microsoft.com/office/drawing/2014/main";

/// ChildOrder returns the children the schema allows in complex type typ
/// (such as "a:CT_TextParagraphProperties"), slot by slot in schema order,
/// each slot the names of a choice as prefix:local ("a:buChar"), and
/// whether typ is tabulated. It is schema.ChildOrder, a fresh copy of the
/// generated table, so that code outside the edit layer that orders
/// children (the text builder) reads the one table Ensure uses instead of
/// keeping its own.
pub fn child_order(typ: &str) -> Option<Vec<Vec<String>>> {
    let order = ooxml_schema::child_order(typ)?;
    Some(
        order
            .iter()
            .map(|slot| slot.iter().map(|n| n.to_string()).collect())
            .collect(),
    )
}

impl Handle {
    /// ReplaceParagraphs replaces the paragraphs of the object's text body:
    /// in each branch i with frags[i] not nil, the children of p:txBody from
    /// its first a:p to its last inclusive (whatever lies between them
    /// included) become the nodes parsed from frags[i]. A fragment is a
    /// sequence of a:p elements, with only whitespace, comments or processing
    /// instructions between them; its prefixes are those in scope at the
    /// p:txBody or declared on the elements themselves. When the p:txBody has
    /// no a:p, the nodes go after a:lstStyle, else after a:bodyPr. a:bodyPr,
    /// a:lstStyle and anything after the last a:p are never touched; a nil
    /// frags[i] leaves branch i as it is.
    ///
    /// On a table cell's Handle (Workspace.TableCell) the text body is the
    /// cell's a:txBody, the handle's own element.
    ///
    /// It is the edit core's ReplaceRun of a:p under p:txBody (whose schema
    /// order puts the paragraphs after a:bodyPr and a:lstStyle), after
    /// checking that every listed branch has a p:txBody holding an a:bodyPr.
    /// Like the other Handle mutators it changes only the object Target
    /// declared, and nothing unless every listed branch can change; each
    /// fragment must parse, with the prefixes in scope there, as one or more
    /// a:p elements (the schema requires at least one).
    pub fn replace_paragraphs(
        &self,
        frags: &[Option<Vec<u8>>],
    ) -> std::result::Result<(), gostd::Error> {
        if frags.len() as i64 != self.branches() {
            gostd::bail!(wrap err_branch(); "{}: {} fragments for {} mc:AlternateContent versions", err_branch(), frags.len(), self.branches());
        }
        let body = self.body_path();
        let mut body_pr = body.clone();
        body_pr.0.push(a("bodyPr"));
        for (i, frag) in frags.iter().enumerate() {
            if frag.is_none() {
                continue;
            }
            if self.find_in(i as i64, &body).is_none() {
                gostd::bail!(wrap err_branch(); "{}: {} has no text body (p:txBody) in one of its mc:AlternateContent versions", err_branch(), self.ref_);
            }
            if self.find_in(i as i64, &body_pr).is_none() {
                gostd::bail!(wrap err_branch(); "{}: {} has no a:bodyPr in its text body in one of its mc:AlternateContent versions", err_branch(), self.ref_);
            }
        }
        self.replace_run(&body, &a("p"), frags)
    }
}

impl Workspace {
    /// GroupObjects makes the objects at refs, all children of one container
    /// (the slide's shape tree or a group), the children of a new group: frag,
    /// a single p:grpSp whose prefixes ns resolves (as for InsertObject), gets
    /// a new id from NextID and goes where the frontmost of the objects was,
    /// in the same container; the objects move into it in their paint order,
    /// each with its own mc:AlternateContent if any, their bytes unchanged.
    /// The container is declared; the new group is new, so its content is the
    /// plan's. It returns the group's address. Objects inside
    /// mc:AlternateContent with other objects, and containers inside
    /// mc:AlternateContent, are refused (ErrBranch).
    pub fn group_objects(
        &self,
        part: &str,
        refs: &[Ref],
        frag: &[u8],
        ns: &BTreeMap<String, String>,
    ) -> std::result::Result<Ref, gostd::Error> {
        let member = |index: usize, err: gostd::Error| {
            Err(gostd::Error::of(MemberError {
                index: index as i64,
                err,
            }))
        };
        let mut units: Vec<Node> = Vec::new();
        let mut container = None;
        let mut seen: HashMap<Node, usize> = HashMap::new();
        for (k, r) in refs.iter().enumerate() {
            if r.part != part {
                return member(k, gostd::errorf!("{r} is on another slide"));
            }
            let e = match self.find(&r.part, &r.id, r.ord) {
                Ok(e) => e,
                Err(err) => return member(k, err),
            };
            let u = match unit_of(e) {
                Ok(u) => u,
                Err(err) => return member(k, gostd::errorf!(wrap err; "{r}: {err}")),
            };
            if let Some(j) = seen.get(&u) {
                return member(
                    k,
                    gostd::errorf!(
                        "{r} is named twice (also as object {} of the list); name each object once",
                        j + 1
                    ),
                );
            }
            seen.insert(u, k);
            if container.is_none() {
                container = u.parent();
            } else if u.parent() != container {
                return member(
                    k,
                    gostd::errorf!(
                        "{r} is not in the same container as {}; group objects of one container (the slide or one group)",
                        refs[0]
                    ),
                );
            }
            units.push(u);
        }
        let (Some(container), Some(_)) = (container, units.last()) else {
            gostd::bail!("no objects to group");
        };
        // Paint order: document order within the container.
        let units: Vec<Node> = container
            .elements_seq()
            .filter(|c| seen.contains_key(c))
            .collect();
        let nodes = self.core.parse(container, frag, ns)?;
        let g = match nodes[..] {
            [g] if g.kind() == Kind::ElementNode && g.local() == "grpSp" && in_pml(g, ns) => g,
            _ => gostd::bail!("fragment is not a single p:grpSp element"),
        };
        let Some(cnv) = c_nv_pr(g) else {
            gostd::bail!("fragment has no cNvPr");
        };
        check_container(container)?;
        let id = self.next_id(part)?;
        self.core.insert(
            part,
            ooxml_edit::just_after(units[units.len() - 1]),
            g,
            &[id_attr(cnv, &id)],
        )?;
        // The end of the group stays its end as the objects move in: it is
        // before what follows the objects, or the end of the element.
        let at = self.container_end(g, true, None)?;
        for u in units {
            self.core.move_(part, u, at)?;
        }
        Ok(Ref {
            part: part.to_string(),
            id,
            ord: 1,
        })
    }

    /// Ungroup moves the children of the group at ref (each object with its
    /// own mc:AlternateContent, if any, in paint order, bytes unchanged) into
    /// the group's container where the group was, and removes the group. The
    /// group is declared as a target (it is removed) and its container as a
    /// container. Children whose transforms change must be targeted by the
    /// caller, before or after. A group inside mc:AlternateContent is refused
    /// (ErrBranch).
    pub fn ungroup(&self, ref_: &Ref) -> std::result::Result<(), gostd::Error> {
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        if !is_group(e) {
            gostd::bail!("{ref_} is not a group");
        }
        if enclosing_branch(e).is_some() {
            gostd::bail!(wrap err_branch(); "{}: ungrouping a group inside mc:AlternateContent", err_branch());
        }
        check_container(parent_of(e)?)?;
        let kids: Vec<Node> = e
            .elements_seq()
            .filter(|&c| is_object(c) || is_ac(c))
            .collect();
        for c in kids {
            self.core.move_(&ref_.part, c, ooxml_edit::before(e))?;
        }
        self.core.delete(&ref_.part, e)
    }
}

/// MemberError is a fault of one object of a list an operation takes
/// (GroupObjects' refs): Index is its 0-based position in the list.
#[derive(Clone, Debug)]
pub struct MemberError {
    pub index: i64,
    pub err: gostd::Error,
}

impl gostd::ErrorValue for MemberError {
    fn message(&self) -> String {
        self.err.to_string()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        vec![self.err.clone()]
    }
}
