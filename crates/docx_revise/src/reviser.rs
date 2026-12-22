use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Mode is a plan's change mode.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Mode {
    #[default]
    Track = 0,
    Direct = 1,
}

/// DateLayout is how a revision's w:date is written: UTC, whole seconds,
/// as Word writes it.
pub const DATE_LAYOUT: &str = "2006-01-02T15:04:05Z";

/// Reviser authors the revisions of one operation and keeps a ledger of
/// them: the revision elements it created, nothing else. Finish gives them
/// ids (Track) or accepts exactly them (Direct). Revisions already in the
/// document, of any author, are never in the ledger, so direct mode never
/// settles them (docxdriver's accept_new_revisions picked "new" revisions
/// by author and node age, and settled split copies of existing ones).
///
/// It authors three kinds of revision, the forms Word writes:
///
///   - content wrappers: Insert (w:ins around placed content) and Delete
///     (w:del, its text becoming deleted text);
///   - marks: MarkParagraph (a paragraph mark inserted or deleted, in
///     w:pPr/w:rPr) and MarkRow (a table row, in w:trPr);
///   - property records: Property (w:pPrChange, w:rPrChange, w:tblPrChange,
///     w:trPrChange, w:tcPrChange, w:sectPrChange, w:tblGridChange).
///
/// The author's own pending insertion is edited, not revised (Word's
/// rule): deleting content inside the author's own w:ins removes it, and
/// deleting a row the author inserted removes the row.
#[derive(Clone, Default)]
pub struct Reviser {
    pub(crate) author: String,
    pub(crate) date: String,
    pub(crate) mode: Mode,
    pub(crate) ledger: RefCell<Vec<Authored>>,
    /// join is called before a join the reviser makes moves content
    /// (SetJoin).
    pub(crate) join: RefCell<Option<Rc<dyn Fn(&ooxml_edit::Handle, Node, Node) -> std::result::Result<(), gostd::Error>>>>,
    /// shells are the property containers the reviser created to hold a
    /// mark (w:pPr, its w:rPr, w:trPr), innermost first: direct mode
    /// removes those the accepted mark leaves empty. Containers that were
    /// already there belong to the source and stay, empty or not.
    pub(crate) shells: RefCell<Vec<Shell>>,
    /// links are the hyperlinks that held content the reviser deleted
    /// or removed (noteLinks): Finish drops those it leaves empty.
    pub(crate) links: RefCell<Vec<Shell>>,
    /// visited counts the nodes Finish's numbering walks visited: one
    /// walk of each part per Finish, which the tests hold it to.
    pub(crate) visited: Cell<i64>,
    /// floor is the document-wide revision id counter (SetFloor), nil
    /// for per-part numbering.
    pub(crate) floor: RefCell<Option<Rc<dyn Floor>>>,
}

/// shell is a property container the reviser created, and its editor.
#[derive(Clone)]
pub(crate) struct Shell {
    pub(crate) h: Rc<ooxml_edit::Handle>,
    pub(crate) n: Node,
}

/// authored is one ledger entry: a revision element and the editor of its
/// part.
#[derive(Clone)]
pub(crate) struct Authored {
    pub(crate) h: Rc<ooxml_edit::Handle>,
    pub(crate) n: Node,
}

/// New returns a Reviser for author, stamping now, in mode.
pub fn new(author: &str, now: gostd::time::Time, mode: Mode) -> Rc<Reviser> {
    todo!()
}

/// Floor is the document-wide revision id counter Finish numbers from:
/// the docx edit workspace.
pub trait Floor {
    /// NextRevisionID returns the lowest revision id no story of the
    /// document holds and no earlier call or reservation gave.
    fn next_revision_id(&self) -> std::result::Result<u64, gostd::Error>;
    /// ReserveRevisionIDs marks every id up to last as given.
    fn reserve_revision_ids(&self, last: u64);
}

impl Floor for docx_edit::Workspace {
    fn next_revision_id(&self) -> std::result::Result<u64, gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn reserve_revision_ids(&self, last: u64) {
        todo!() // PORT: call the method of the same name
    }
}

impl Reviser {
    /// SetFloor makes Finish number authored revisions from f as well as from
    /// the part's own highest id (ruling B39: a new revision's number names it
    /// alone across every story). Without it Finish numbers per part.
    pub fn set_floor(&self, f: Rc<dyn Floor>) {
        todo!()
    }

    /// Mode returns the reviser's change mode.
    pub fn mode(&self) -> Mode {
        todo!()
    }

    /// Ledger returns the revision elements authored so far, in order.
    pub fn ledger(&self) -> Vec<Node> {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrRevise wraps a failed authoring step.
    pub fn err_revise = "revise"
}

impl Reviser {
    /// attrs are the revision attributes of a new revision element at n (w:id
    /// first, as Word writes them; Finish gives the id).
    pub(crate) fn attrs(&self, n: Node) -> Vec<[String; 2]> {
        todo!()
    }

    /// note records an authored revision element in the ledger.
    pub(crate) fn note(&self, h: &Rc<ooxml_edit::Handle>, n: Node) {
        todo!()
    }

    /// mark places revision element w:kind under container c where the schema
    /// puts it, stamps it and records it. c must not have one already.
    pub(crate) fn mark(&self, h: &Rc<ooxml_edit::Handle>, c: impl Into<Option<Node>>, kind: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// ownInsertion returns the nearest w:ins (or w:moveTo) at or above n,
    /// below stop, that the author wrote, or nil.
    pub(crate) fn own_insertion_(&self, n: Node, stop: impl Into<Option<Node>>) -> Option<Node> {
        todo!()
    }

    /// Insert wraps nodes, consecutive siblings already placed in a paragraph
    /// (runs, hyperlinks, fields), in one w:ins and returns it.
    pub fn insert(&self, h: &Rc<ooxml_edit::Handle>, nodes: &[Node]) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// wrap wraps nodes in a new revision element w:kind and records it.
    pub(crate) fn wrap(&self, h: &Rc<ooxml_edit::Handle>, kind: &str, nodes: &[Node]) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}

/// contiguous checks that nodes are consecutive siblings (whitespace text
/// between them allowed).
pub(crate) fn contiguous(nodes: &[Node]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Reviser {
    /// Delete records the deletion of nodes, consecutive siblings in a
    /// paragraph: they go into one w:del (several when the author's own
    /// insertions split them), and their text and field code become deleted
    /// text. Content inside the author's own pending insertion is removed
    /// instead, and an insertion it empties goes too. A hyperlink the deleted
    /// nodes lie in is noted: Finish removes it if the operation leaves it
    /// without content.
    pub fn delete(&self, h: &Rc<ooxml_edit::Handle>, nodes: &[Node]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// container returns e's property container w:local, creating it where
    /// the schema puts it when e has none and remembering that it did.
    pub(crate) fn container(&self, h: &Rc<ooxml_edit::Handle>, e: impl Into<Option<Node>>, local: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// dropEmptyShells removes the containers the reviser created that are
    /// still in the document with no attributes and nothing but whitespace
    /// in them.
    pub(crate) fn drop_empty_shells(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// MarkParagraph records that paragraph p's mark was inserted (kind "ins")
    /// or deleted ("del"), in p's w:pPr/w:rPr, creating them as needed. A
    /// deleted mark the author inserted is not recorded: the paragraphs join
    /// at once.
    pub fn mark_paragraph(&self, h: &Rc<ooxml_edit::Handle>, p: impl Into<Option<Node>>, kind: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// MarkRow records that table row tr was inserted ("ins") or deleted
    /// ("del"), in its w:trPr. Deleting a row the author inserted removes it
    /// (and its table with its last row).
    pub fn mark_row(&self, h: &Rc<ooxml_edit::Handle>, tr: impl Into<Option<Node>>, kind: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}

/// recordOf is the property-change record of each property container, and
/// the container's children a snapshot leaves out (they have their own
/// revisions or are not base properties).
pub(crate) static RECORD_OF: LazyLock<std::collections::BTreeMap<&'static str, (&'static str, &'static [&'static str],)>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("pPr", ("pPrChange", &["rPr", "sectPr", "pPrChange"][..],)),
    ("rPr", ("rPrChange", &["rPrChange", "ins", "del", "moveFrom", "moveTo"][..],)),
    ("sectPr", ("sectPrChange", &["headerReference", "footerReference", "sectPrChange"][..],)),
    ("tblGrid", ("tblGridChange", &["tblGridChange"][..],)),
    ("tblPr", ("tblPrChange", &["tblPrChange"][..],)),
    ("tcPr", ("tcPrChange", &["tcPrChange", "cellIns", "cellDel", "cellMerge"][..],)),
    ("trPr", ("trPrChange", &["trPrChange", "ins", "del"][..],)),
]));

/// base returns the children of property container bag that a snapshot
/// holds.
pub(crate) fn base(bag: Node, keep: &[String]) -> Vec<Node> {
    todo!()
}

/// baseBytes returns the base property nodes' bytes excluding keep.
pub(crate) fn base_bytes(bag: Node, keep: &[String]) -> Vec<u8> {
    todo!()
}

impl Reviser {
    /// Property runs mutate, which changes the properties in container bag (a
    /// w:pPr, w:rPr, w:tblPr, w:trPr, w:tcPr, w:sectPr or w:tblGrid), and
    /// records the change: a snapshot of the base properties before it, in the
    /// container's property-change record. Nothing is recorded when mutate
    /// leaves the base properties as they were, or when the container already
    /// has a record (its snapshot already holds the properties before any
    /// pending change). A record this plan made whose snapshot the change
    /// brings the properties back to goes: it would record nothing. It
    /// reports whether the properties changed.
    pub fn property(&self, h: &Rc<ooxml_edit::Handle>, bag: impl Into<Option<Node>>, mutate: &mut dyn FnMut() -> std::result::Result<(), gostd::Error>) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}

/// dropReverted removes property-change record rec of container bag when
/// this plan made it (it is not in the part's input bytes) and bag's base
/// properties are again those of its snapshot: accepting or rejecting it
/// would give the same properties. A record the input had stays.
pub(crate) fn drop_reverted(h: &ooxml_edit::Handle, bag: Node, rec: impl Into<Option<Node>>, keep: &[String]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Reviser {
    /// Finish ends the operation. In Track mode it gives the authored
    /// revisions still in the document their ids: each part's highest revision
    /// id plus one, and not below the floor's next id when SetFloor gave one,
    /// then upwards, in document order. In Direct mode it accepts
    /// exactly the authored revisions. In either mode it then removes the
    /// hyperlinks whose content the operation deleted and that it leaves
    /// without content (dropLinks: rulings B8, R9, as revision.accept does).
    /// It returns how many revisions it numbered or accepted.
    pub fn finish(&self) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}

/// rootOf returns the root element of the document n is attached to, or
/// nil when n is detached.
pub(crate) fn root_of(n: Node) -> Option<Node> {
    todo!()
}

/// revisionIDTags are the revision elements whose w:id the revision ids
/// share (revision range markers pair under their own ids and count only
/// through the floor, SetFloor; ruling B56), by local name.
pub(crate) static REVISION_ID_TAGS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("cellDel", true),
    ("cellIns", true),
    ("cellMerge", true),
    ("del", true),
    ("ins", true),
    ("moveFrom", true),
    ("moveTo", true),
    ("numberingChange", true),
    ("pPrChange", true),
    ("rPrChange", true),
    ("sectPrChange", true),
    ("tblGridChange", true),
    ("tblPrChange", true),
    ("tblPrExChange", true),
    ("tcPrChange", true),
    ("trPrChange", true),
]));

/// isRevisionIDTag reports whether n is one of the revisionIDTags (as
/// model.IsW: by local name, then in no namespace or WordprocessingML).
pub(crate) fn is_revision_id_tag(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// revisionIDs walks root once: it returns the highest decimal revision id
/// under root, leaving out the elements in mine (0 when there is none),
/// the elements in mine in document order, and the nodes it visited.
pub(crate) fn revision_ids(root: Node, mine: &std::collections::HashMap<Node, bool>) -> (u64, Vec<Node>, i64) {
    todo!()
}
