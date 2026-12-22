use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrOutside is returned when a structural verb is given an element that
    /// is not inside the handle's own content.
    pub fn err_outside = "edit: element is outside the handle's own content"
}

impl Handle {
    /// owns checks that e lies strictly inside one of the handle's branch
    /// elements and inside no element the format bounds below it.
    pub(crate) fn owns(&self, e: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Workspace {
    /// shell returns a detached element with e's name, prefix and attributes
    /// (namespace declarations included) and no children.
    pub(crate) fn shell(&self, e: impl Into<Option<Node>>) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}

impl Handle {
    /// SplitAt splits element e before its child at (an index into all its
    /// children, text included): a new element with e's name and attributes
    /// is placed immediately after e and takes e's children from at on. Each
    /// child before at for which keep reports true (the property element, such
    /// as w:rPr of a run) is copied to the front of the new element, so both
    /// halves keep their properties. It returns the new element. at may be 0
    /// or the number of children, leaving one half without content.
    pub fn split_at(&self, e: impl Into<Option<Node>>, at: i64, keep: Option<&mut dyn FnMut(Node) -> bool>) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// SplitText splits a text element (w:t, w:delText, a:t: an element whose
    /// children are character data only) at byte offset off of its decoded
    /// text: e keeps the text before off, and a new element with e's name and
    /// attributes, placed immediately after e, holds the rest. off must fall
    /// strictly inside the text, on a character boundary. The caller sets
    /// what each half needs (xml:space) afterwards.
    pub fn split_text(&self, e: impl Into<Option<Node>>, off: i64) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// Wrap wraps the siblings from first to last inclusive (and whatever lies
    /// between them) in a new element named name with the given attributes in
    /// order, placed where first was, and returns it. first and last must
    /// share a parent, with first not after last.
    pub fn wrap(&self, first: impl Into<Option<Node>>, last: impl Into<Option<Node>>, name: &Name, attrs: &[[String; 2]]) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// Unwrap replaces element e by its children (a revision wrapper whose
    /// content stays). It fails, changing nothing, when e declares namespaces
    /// its children might use.
    pub fn unwrap(&self, e: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Rename changes element e's local name within its namespace (w:t to
    /// w:delText, w:instrText to w:delInstrText), keeping its attributes and
    /// children.
    pub fn rename(&self, e: impl Into<Option<Node>>, local: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// SetText replaces the character data of text element e with s. It fails
    /// when e holds elements.
    pub fn set_text(&self, e: impl Into<Option<Node>>, s: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// SetNodeAttr sets attribute qname to value on element e, which must lie
    /// inside the handle's own content (an attribute of an element the caller
    /// found or created, such as xml:space on a split w:t).
    pub fn set_node_attr(&self, e: impl Into<Option<Node>>, qname: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// RemoveNode removes element e from the handle's own content.
    pub fn remove_node(&self, e: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// holds checks that c may take children through the handle: an element
    /// of the handle's content, a branch element, or a region's root.
    pub(crate) fn holds(&self, c: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// moveTo checks that n is an attached element of the handle's content,
    /// detaches it, and puts it where put says.
    pub(crate) fn move_to(&self, n: impl Into<Option<Node>>, put: &mut dyn FnMut() -> std::result::Result<(), gostd::Error>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// PutBefore moves element n, already in the handle's content, to
    /// immediately before ref. New elements are not placed this way: they go
    /// through Ensure, EnsureIn, PlaceNew or ReplaceWith.
    pub fn put_before(&self, n: impl Into<Option<Node>>, ref_: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// PutAfter moves element n, already in the handle's content, to
    /// immediately after ref.
    pub fn put_after(&self, n: impl Into<Option<Node>>, ref_: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Append moves element n, already in the handle's content, to the end
    /// of c's content (content joined onto the end of a paragraph).
    pub fn append(&self, c: impl Into<Option<Node>>, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Prepend moves element n, already in the handle's content, to the
    /// start of c's content.
    pub fn prepend(&self, c: impl Into<Option<Node>>, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// EnsureIn is Ensure on element e of the handle's content (rather than a
    /// path from the branch element): e gets a child named c where the schema
    /// places it, or keeps the one it has. It returns that child.
    pub fn ensure_in(&self, e: impl Into<Option<Node>>, c: &Name) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// PlaceNew places the detached element n (from Workspace.Parse or Copy:
    /// a property snapshot being restored) under element e of the handle's
    /// content, where the schema puts its name; an existing child of the same
    /// name, or of the same choice, is replaced. It fails when the schema does
    /// not allow n under e.
    pub fn place_new(&self, e: impl Into<Option<Node>>, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// slotIn returns the complex type of element e (through the format) and
    /// the slot index of an element named like n (or n itself) in it.
    pub(crate) fn slot_in(&self, e: Node, n: impl Into<Option<Node>>) -> std::result::Result<(String, Vec<ooxml_schema::Slot>, i64), gostd::Error> {
        todo!()
    }

    /// fits checks that a child of slot k may stand between the known
    /// elements nearest before and after a position under parent (prev is the
    /// element before the position, or nil; next the element after it):
    /// placing it there introduces no order violation, and a slot that takes
    /// one element is not taken already. Elements the table does
    /// not know are skipped; disorder elsewhere among existing children is not
    /// looked at.
    pub(crate) fn fits(&self, name: &str, slots: &[ooxml_schema::Slot], k: i64, prev: impl Into<Option<Node>>, next: impl Into<Option<Node>>, skip: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// PlaceAt places the detached element n (from Workspace.Parse or Copy)
    /// under element e of the handle's content, immediately before before (a
    /// child of e), or at the end when before is nil: a positional insert into
    /// a repeated slot whose order the caller chooses (a run among a
    /// paragraph's runs, revision wrappers, hyperlinks and fields). It fails
    /// unless the schema allows n under e and the position keeps n after the
    /// known children the schema orders before it (a paragraph's properties)
    /// and before those it orders after it.
    pub fn place_at(&self, e: impl Into<Option<Node>>, n: impl Into<Option<Node>>, before: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// ReplaceWith puts the detached element n where element old of the
    /// handle's content is, and removes old: a property element replaced by
    /// its recorded snapshot, or a unit replaced by another the schema allows
    /// in the same place (an emptied table becoming a paragraph). n must be an
    /// element the schema allows under old's parent at old's position (same
    /// name, another alternative of old's choice, or a slot that fits between
    /// old's known neighbours); under a parent whose type is not tabulated,
    /// only an element of old's name. A replaced unit inside a region is a
    /// declared change; outside one the handle must own old. n's original is
    /// old's (Handle.Original).
    pub fn replace_with(&self, old: impl Into<Option<Node>>, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// ReplaceWithNew replaces element old of the handle's content with a new,
    /// empty element named name, under the same rules as ReplaceWith, and
    /// returns it.
    pub fn replace_with_new(&self, old: impl Into<Option<Node>>, name: &Name) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// RemoveNodeAttr removes attribute qname, where present, from element e
    /// of the handle's content.
    pub fn remove_node_attr(&self, e: impl Into<Option<Node>>, qname: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// prevElement returns the element child of e just before before (a child
/// of e), or e's last element child when before is nil; nil when there is
/// none. It scans back from the end without building a list of the
/// children, so placing near the end of a large body costs nothing per
/// sibling.
pub(crate) fn prev_element(e: Node, before: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}
