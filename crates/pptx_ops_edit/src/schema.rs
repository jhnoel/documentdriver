use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ErrUnknownParent: the parent's complex type is not tabulated, so
/// where a child goes is not known.
// PORT: the Go variable ErrUnknownParent (schema.go:19); use a LazyLock or thread_local if building it per call costs.
pub fn err_unknown_parent() -> gostd::Error {
    todo!()
}

/// ErrNotAChild: the schema does not allow the child in the parent.
// PORT: the Go variable ErrNotAChild (schema.go:21); use a LazyLock or thread_local if building it per call costs.
pub fn err_not_a_child() -> gostd::Error {
    todo!()
}

/// ErrRepeated: the child's position repeats, so Ensure cannot say
/// which occurrence is meant.
// PORT: the Go variable ErrRepeated (schema.go:24); use a LazyLock or thread_local if building it per call costs.
pub fn err_repeated() -> gostd::Error {
    todo!()
}

/// ErrAmbiguousPlace: the parent holds elements the table does not
/// know and none of its known children fixes the position.
// PORT: the Go variable ErrAmbiguousPlace (schema.go:27); use a LazyLock or thread_local if building it per call costs.
pub fn err_ambiguous_place() -> gostd::Error {
    todo!()
}

/// objectElems are the object elements whose paths start a type walk;
/// each one's complex type is the type the schema gives it as a child of
/// a group (p:CT_GroupShape).
pub(crate) static OBJECT_ELEMS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([("cxnSp", true), ("grpSp", true), ("pic", true), ("sp", true)]));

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
    todo!()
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
    todo!()
}

/// InBack is the back of group g's children: painted first within the
/// group.
pub fn in_back(g: &Ref) -> Anchor {
    todo!()
}

/// Front is the end of the container's objects: painted last, on top. For
/// a new object, the container is the slide's shape tree.
pub fn front() -> Anchor {
    todo!()
}

/// Back is the start of the container's objects: painted first.
pub fn back() -> Anchor {
    todo!()
}

/// Before is immediately before (behind) the object r, in r's container.
pub fn before(r: &Ref) -> Anchor {
    todo!()
}

/// After is immediately after (in front of) the object r, in r's
/// container.
pub fn after(r: &Ref) -> Anchor {
    todo!()
}

/// unitOf returns the element that stands for an object in its container:
/// the object itself, or the object-level mc:AlternateContent around it
/// when that holds only this object in each branch. Other objects in
/// mc:AlternateContent have no unit of their own and cannot be placed,
/// removed or copied on their own.
pub(crate) fn unit_of(e: Node) -> std::result::Result<Option<Node>, gostd::Error> {
    todo!()
}

impl Workspace {
    /// place returns where an anchor puts a unit. def is the container for
    /// Front and Back; except is a unit being moved, skipped as a neighbour.
    pub(crate) fn place(&self, part: &str, def: Node, at: &Anchor, except: impl Into<Option<Node>>) -> std::result::Result<ooxml_edit::Position, gostd::Error> {
        todo!()
    }

    /// containerEnd returns the insertion point at the front (after the last
    /// object, before p:extLst) or the back (after p:grpSpPr, before the first
    /// object) of a shape tree or group, by the schema table of
    /// CT_GroupShape. Object-level mc:AlternateContent counts as an object.
    pub(crate) fn container_end(&self, c: Node, front: bool, except: impl Into<Option<Node>>) -> std::result::Result<ooxml_edit::Position, gostd::Error> {
        todo!()
    }
}

/// checkContainer fails unless c is a shape tree or group outside
/// mc:AlternateContent: groups inside one are refused, since the same
/// change would be needed in every branch.
pub(crate) fn check_container(c: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Workspace {
    /// InsertObject parses frag, a single p:sp, p:cxnSp, p:pic or p:grpSp
    /// element whose prefixes ns resolves (as in tree.ParseFragment), gives it
    /// a new id from NextID and inserts it at the anchor (Front and Back are
    /// the slide's shape tree). Namespace URIs in ns from a transitional or
    /// strict family take the family member in scope. It declares the
    /// container and returns the new object's address.
    pub fn insert_object(&self, part: &str, frag: &[u8], ns: &std::collections::BTreeMap<String, String>, at: &Anchor) -> std::result::Result<Ref, gostd::Error> {
        todo!()
    }
}

/// cNvPr returns an object element's cNvPr.
pub(crate) fn c_nv_pr(e: Node) -> Option<Node> {
    todo!()
}

impl Workspace {
    /// MoveObject moves the object at ref (with its own mc:AlternateContent,
    /// if any) to the anchor within its own container: paint order only,
    /// never into another group (Front and Back are the ends of its own
    /// container). The object's bytes do not change; the container is
    /// declared. Moving an object to where it is changes nothing.
    pub fn move_object(&self, ref_: &Ref, at: &Anchor) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// RemoveObject removes the object at ref (with its own
    /// mc:AlternateContent, if any), declaring it as a target and its
    /// container. Objects elsewhere that refer to it (glue) are not changed.
    pub fn remove_object(&self, ref_: &Ref) -> std::result::Result<(), gostd::Error> {
        todo!()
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
    pub fn duplicate_object(&self, ref_: &Ref, new_guid: &mut dyn FnMut() -> String) -> std::result::Result<Ref, gostd::Error> {
        todo!()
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
    todo!()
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
    pub fn replace_paragraphs(&self, frags: &[Option<Vec<u8>>]) -> std::result::Result<(), gostd::Error> {
        todo!()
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
    pub fn group_objects(&self, part: &str, refs: &[Ref], frag: &[u8], ns: &std::collections::BTreeMap<String, String>) -> std::result::Result<Ref, gostd::Error> {
        todo!()
    }

    /// Ungroup moves the children of the group at ref (each object with its
    /// own mc:AlternateContent, if any, in paint order, bytes unchanged) into
    /// the group's container where the group was, and removes the group. The
    /// group is declared as a target (it is removed) and its container as a
    /// container. Children whose transforms change must be targeted by the
    /// caller, before or after. A group inside mc:AlternateContent is refused
    /// (ErrBranch).
    pub fn ungroup(&self, ref_: &Ref) -> std::result::Result<(), gostd::Error> {
        todo!()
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
        todo!()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        todo!()
    }
}
