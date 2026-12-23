use crate::*;
use gostd::errorf;
use ooxml_tree::Kind;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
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
    /// mine holds the ledger's elements (Authored).
    pub(crate) mine: RefCell<HashSet<Node>>,
    /// join is called before a join the reviser makes moves content
    /// (SetJoin).
    pub(crate) join: RefCell<Option<JoinFn>>,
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
    Rc::new(Reviser {
        author: author.to_string(),
        date: now.utc().format(DATE_LAYOUT),
        mode,
        ..Reviser::default()
    })
}

/// Floor is the document-wide revision id counter Finish numbers from:
/// the docx edit workspace.
pub trait Floor {
    /// NextRevisionID returns the lowest revision id no story of the
    /// document holds and no earlier call or reservation gave.
    fn next_revision_id(&self) -> std::result::Result<u64, gostd::Error>;
    /// FreeRevisionID returns the lowest revision id no story of the
    /// document holds and no earlier call gave.
    fn free_revision_id(&self) -> std::result::Result<u64, gostd::Error>;
    /// ReserveRevisionIDs marks every id up to last as given.
    fn reserve_revision_ids(&self, last: u64);
}

impl Floor for docx_edit::Workspace {
    fn next_revision_id(&self) -> std::result::Result<u64, gostd::Error> {
        docx_edit::Workspace::next_revision_id(self)
    }
    fn free_revision_id(&self) -> std::result::Result<u64, gostd::Error> {
        docx_edit::Workspace::free_revision_id(self)
    }
    fn reserve_revision_ids(&self, last: u64) {
        docx_edit::Workspace::reserve_revision_ids(self, last)
    }
}

impl Reviser {
    /// SetFloor makes Finish number authored revisions from f as well as from
    /// the part's own highest id (ruling B39: a new revision's number names it
    /// alone across every story). Without it Finish numbers per part.
    pub fn set_floor(&self, f: Rc<dyn Floor>) {
        *self.floor.borrow_mut() = Some(f);
    }

    /// Mode returns the reviser's change mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Ledger returns the revision elements authored so far, in order.
    pub fn ledger(&self) -> Vec<Node> {
        self.ledger.borrow().iter().map(|a| a.n).collect()
    }
}

gostd::sentinel! {
    /// ErrRevise wraps a failed authoring step.
    pub fn err_revise = "revise"
}

/// revise_failed wraps err as a failed authoring step.
pub(crate) fn revise_failed(err: gostd::Error) -> gostd::Error {
    let e = err_revise();
    errorf!(wrap e, err; "{e}: {err}")
}

/// push_attrs appends attributes to a start tag being written.
pub(crate) fn push_attrs(frag: &mut Vec<u8>, attrs: &[[String; 2]]) {
    for [name, value] in attrs {
        frag.extend_from_slice(format!(" {name}=\"").as_bytes());
        frag.extend_from_slice(ooxml_xmlscan::escape_attr(value, b'"').as_bytes());
        frag.push(b'"');
    }
}

/// parse_one parses frag, written to be placed at or under at, as one
/// element; failed says what does not parse.
pub(crate) fn parse_one(
    h: &ooxml_edit::Handle,
    at: Node,
    frag: &[u8],
    failed: &str,
) -> std::result::Result<Node, gostd::Error> {
    let e = err_revise();
    match h.workspace().parse(at, frag, &word_ns()) {
        Ok(nodes) if nodes.len() == 1 => Ok(nodes[0]),
        Ok(_) => Err(errorf!(wrap e; "{e}: {failed}: %!w(<nil>)")),
        Err(err) => Err(errorf!(wrap e, err; "{e}: {failed}: {err}")),
    }
}

/// by_handle groups nodes by the handle they come with, in the order the
/// handles are first used.
pub(crate) fn by_handle(
    entries: impl Iterator<Item = (Rc<ooxml_edit::Handle>, Node)>,
) -> Vec<(Rc<ooxml_edit::Handle>, Vec<Node>)> {
    let mut out: Vec<(Rc<ooxml_edit::Handle>, Vec<Node>)> = Vec::new();
    let mut index: HashMap<*const ooxml_edit::Handle, usize> = HashMap::new();
    for (h, n) in entries {
        let i = *index.entry(Rc::as_ptr(&h)).or_insert_with(|| {
            out.push((h, Vec::new()));
            out.len() - 1
        });
        out[i].1.push(n);
    }
    out
}

/// detachedName is the qualified name of WordprocessingML attribute local on
/// a new element that has no place yet: with the prefix w, which a new
/// element's name has until it is placed.
fn detached_name(local: &str) -> String {
    format!("w:{local}")
}

impl Reviser {
    /// attrs are the revision attributes of a new revision element (w:id
    /// first, as Word writes them; Finish gives the id), their names as q
    /// gives them for a local name.
    pub(crate) fn attrs(&self, q: impl Fn(&str) -> String) -> Vec<[String; 2]> {
        [("id", "0"), ("author", &self.author), ("date", &self.date)]
            .map(|(local, v)| [q(local), v.to_string()])
            .to_vec()
    }

    /// note records an authored revision element in the ledger.
    pub(crate) fn note(&self, h: &Rc<ooxml_edit::Handle>, n: Node) {
        self.ledger.borrow_mut().push(Authored { h: h.clone(), n });
        self.mine.borrow_mut().insert(n);
    }

    /// Authored reports whether n is a revision element the operation authored.
    pub fn authored(&self, n: Node) -> bool {
        self.mine.borrow().contains(&n)
    }

    /// mark places revision element w:kind under container c where the schema
    /// puts it, stamps it and records it. c must not have one already.
    pub(crate) fn mark(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        c: Node,
        kind: &str,
    ) -> std::result::Result<Node, gostd::Error> {
        if docx_model::child_w(c, kind).is_some() {
            let e = err_revise();
            return Err(errorf!(wrap e; "{e}: {} already has a w:{kind}", c.name()));
        }
        let m = h
            .ensure_in(c, &docx_edit::w(kind.to_string()))
            .map_err(revise_failed)?;
        for [name, value] in self.attrs(|local| w_name(c, local)) {
            h.set_node_attr(m, &name, &value).map_err(revise_failed)?;
        }
        self.note(h, m);
        Ok(m)
    }

    /// ownInsertion returns the nearest w:ins (or w:moveTo) at or above n,
    /// below stop, that the author wrote, or nil.
    pub(crate) fn own_insertion_(&self, n: Node, stop: impl Into<Option<Node>>) -> Option<Node> {
        let stop = stop.into();
        let mut at = Some(n);
        while let Some(a) = at {
            if Some(a) == stop {
                break;
            }
            if docx_model::is_rev_ins(a) && docx_model::attr_or(a, "author") == self.author {
                return Some(a);
            }
            if docx_model::is_rev_del(a) || docx_model::is_w(a, "p") {
                return None;
            }
            at = a.parent();
        }
        None
    }

    /// Insert wraps nodes, consecutive siblings already placed in a paragraph
    /// (runs, hyperlinks, fields), in one w:ins and returns it.
    pub fn insert(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        nodes: &[Node],
    ) -> std::result::Result<Node, gostd::Error> {
        contiguous(nodes)?;
        self.wrap(h, "ins", nodes)
    }

    /// wrap wraps nodes in a new revision element w:kind and records it.
    pub(crate) fn wrap(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        kind: &str,
        nodes: &[Node],
    ) -> std::result::Result<Node, gostd::Error> {
        let w = h
            .wrap(
                nodes[0],
                nodes[nodes.len() - 1],
                &docx_edit::w(kind.to_string()),
                &self.attrs(detached_name),
            )
            .map_err(revise_failed)?;
        self.note(h, w);
        Ok(w)
    }
}

/// contiguous checks that nodes are consecutive siblings (whitespace text
/// between them allowed).
pub(crate) fn contiguous(nodes: &[Node]) -> std::result::Result<(), gostd::Error> {
    let fail = |what: &str| {
        let e = err_revise();
        Err(errorf!(wrap e; "{e}: {what}"))
    };
    let Some(head) = nodes.first() else {
        return fail("nothing to wrap");
    };
    if head.parent().is_none() {
        return fail("content is not placed");
    }
    if nodes
        .windows(2)
        .any(|w| docx_model::next_element(w[0]) != Some(w[1]))
    {
        return fail("content is not contiguous");
    }
    Ok(())
}

impl Reviser {
    /// Delete records the deletion of nodes, consecutive siblings in a
    /// paragraph: they go into one w:del (several when the author's own
    /// insertions split them), and their text and field code become deleted
    /// text. Content inside the author's own pending insertion is removed
    /// instead, and an insertion it empties goes too; a comment's reference in
    /// it stays. A hyperlink the deleted
    /// nodes lie in is noted: Finish removes it if the operation leaves it
    /// without content.
    pub fn delete(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        nodes: &[Node],
    ) -> std::result::Result<(), gostd::Error> {
        contiguous(nodes)?;
        let mut group: Vec<Node> = Vec::new();
        let flush = |group: &mut Vec<Node>| -> std::result::Result<(), gostd::Error> {
            if group.is_empty() {
                return Ok(());
            }
            let w = self.wrap(h, "del", group)?;
            group.clear();
            mark_leaves(h, w, true)
        };
        for &n in nodes {
            self.note_links(h, n);
            let Some(own) = self.own_insertion_(n, None) else {
                group.push(n);
                continue;
            };
            flush(&mut group)?;
            keep_references(h, n)?;
            h.remove_node(n).map_err(revise_failed)?;
            if own != n && own.parent().is_some() && !own.has_elements() {
                h.remove_node(own).map_err(revise_failed)?;
            }
        }
        flush(&mut group)
    }

    /// container returns e's property container w:local, creating it where
    /// the schema puts it when e has none and remembering that it did.
    pub(crate) fn container(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        e: Node,
        local: &str,
    ) -> std::result::Result<Node, gostd::Error> {
        if let Some(c) = docx_model::child_w(e, local) {
            return Ok(c);
        }
        let c = h
            .ensure_in(e, &docx_edit::w(local.to_string()))
            .map_err(revise_failed)?;
        self.shells.borrow_mut().push(Shell { h: h.clone(), n: c });
        Ok(c)
    }

    /// dropEmptyShells removes the containers the reviser created that are
    /// still in the document with no attributes and nothing but whitespace
    /// in them, innermost first: a w:rPr is created after its w:pPr.
    pub(crate) fn drop_empty_shells(&self) -> std::result::Result<(), gostd::Error> {
        let shells = self.shells.borrow().clone();
        for s in shells.into_iter().rev() {
            if root_of(s.n).is_none() || s.n.has_attrs() || s.n.has_elements() {
                continue;
            }
            s.h.remove_node(s.n).map_err(revise_failed)?;
        }
        Ok(())
    }

    /// MarkParagraph records that paragraph p's mark was inserted (kind "ins")
    /// or deleted ("del"), in p's w:pPr/w:rPr, creating them as needed. A
    /// deleted mark the author inserted is not recorded: the paragraphs join
    /// at once.
    pub fn mark_paragraph(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        p: Node,
        kind: &str,
    ) -> std::result::Result<Option<Node>, gostd::Error> {
        if kind != "ins" && kind != "del" {
            let e = err_revise();
            return Err(errorf!(wrap e; "{e}: paragraph mark kind {}", gostd::fmt::q(kind)));
        }
        if kind == "del"
            && let Some(own) = docx_model::paragraph_mark_ins(p)
            && docx_model::attr_or(own, "author") == self.author
        {
            let o = Options {
                select: Some(Rc::new(move |n| n == own)),
                join: self.join.borrow().clone(),
                ..Options::default()
            };
            if docx_model::is_local(own, "ins") {
                // The one mark alone: no walk over the story around it.
                Settler::new(h, p, &o).resolve_mark(p, own)?;
            } else {
                settle(h, p.parent(), &o)?;
            }
            return Ok(None);
        }
        let ppr = self.container(h, p, "pPr")?;
        let rpr = self.container(h, ppr, "rPr")?;
        self.mark(h, rpr, kind).map(Some)
    }

    /// MarkRow records that table row tr was inserted ("ins") or deleted
    /// ("del"), in its w:trPr. Deleting a row the author inserted removes it
    /// (and its table with its last row).
    pub fn mark_row(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        tr: Node,
        kind: &str,
    ) -> std::result::Result<Option<Node>, gostd::Error> {
        if kind != "ins" && kind != "del" {
            let e = err_revise();
            return Err(errorf!(wrap e; "{e}: row mark kind {}", gostd::fmt::q(kind)));
        }
        if kind == "del"
            && let Some(m) = docx_model::row_revision(tr)
            && docx_model::is_w(m, "ins")
            && docx_model::attr_or(m, "author") == self.author
        {
            Settler::new(h, tr, &Options::default()).resolve_row(tr, m)?;
            return Ok(None);
        }
        let trpr = self.container(h, tr, "trPr")?;
        self.mark(h, trpr, kind).map(Some)
    }
}

/// recordOf is the property-change record of each property container, and
/// the container's children a snapshot leaves out (they have their own
/// revisions or are not base properties).
pub(crate) static RECORD_OF: LazyLock<
    HashMap<&'static str, (&'static str, &'static [&'static str])>,
> = LazyLock::new(|| {
    HashMap::from([
        ("pPr", ("pPrChange", &["rPr", "sectPr", "pPrChange"][..])),
        (
            "rPr",
            (
                "rPrChange",
                &["rPrChange", "ins", "del", "moveFrom", "moveTo"][..],
            ),
        ),
        (
            "sectPr",
            (
                "sectPrChange",
                &["headerReference", "footerReference", "sectPrChange"][..],
            ),
        ),
        ("tblGrid", ("tblGridChange", &["tblGridChange"][..])),
        ("tblPr", ("tblPrChange", &["tblPrChange"][..])),
        (
            "tcPr",
            (
                "tcPrChange",
                &["tcPrChange", "cellIns", "cellDel", "cellMerge"][..],
            ),
        ),
        ("trPr", ("trPrChange", &["trPrChange", "ins", "del"][..])),
    ])
});

/// base returns the children of property container bag that a snapshot
/// holds.
pub(crate) fn base(bag: Node, keep: &[&str]) -> Vec<Node> {
    let mut out = bag.elements();
    out.retain(|&c| !keep.iter().any(|l| docx_model::is_w(c, l)));
    out
}

/// baseBytes returns the base property nodes' bytes excluding keep.
pub(crate) fn base_bytes(bag: Node, keep: &[&str]) -> Vec<u8> {
    concat(&base(bag, keep))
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
    pub fn property(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        bag: Node,
        mutate: &mut dyn FnMut() -> std::result::Result<(), gostd::Error>,
    ) -> std::result::Result<bool, gostd::Error> {
        let local = bag.local();
        let Some(&(record, keep)) = RECORD_OF
            .get(local)
            .filter(|_| docx_model::is_w(bag, local))
        else {
            let e = err_revise();
            return Err(errorf!(wrap e; "{e}: {} is not a property container", bag.name()));
        };
        // The base elements as they stand: the snapshot is their copy (a
        // fault they already had is the source's, never one this change adds).
        let originals = base(bag, keep);
        let before = concat(&originals);
        mutate()?;
        if before == base_bytes(bag, keep) {
            return Ok(false);
        }
        if let Some(rec) = docx_model::child_w(bag, record) {
            drop_reverted(h, bag, rec, keep)?;
            return Ok(true);
        }
        // A paragraph or table among them, which no container of properties
        // has, would be there twice.
        let block = |&n: &Node| std::iter::once(n).chain(docx_model::descendants(n, &mut |_| true));
        if let Some(n) = originals
            .iter()
            .flat_map(block)
            .find(|&n| docx_edit::is_unit(n))
        {
            let why = format!(
                "has {} in {}, where the format has none",
                n.name(),
                bag.name()
            );
            let part = h.part().to_string();
            return Err(gostd::Error::of(docx_edit::UnreadablePartError {
                part,
                why,
            }));
        }
        // The record is parsed whole, its snapshot the base properties'
        // bytes before the change, and placed last: every container's record
        // ends it, after the extensions the schema does not name too.
        let mut frag = format!("<w:{record}").into_bytes();
        push_attrs(
            &mut frag,
            &record_attrs(bag, record, &self.author, &self.date),
        );
        frag.extend_from_slice(format!("><w:{local}>").as_bytes());
        frag.extend_from_slice(&before);
        frag.extend_from_slice(format!("</w:{local}></w:{record}>").as_bytes());
        let made = parse_one(h, bag, &frag, "the property snapshot does not parse")?;
        // The snapshot's container is a copy of bag, so a fault bag already
        // had in its own content (a child repeated or out of order) is
        // bag's; its children are copies of the originals.
        if let Some(snap) = docx_model::child_w(made, local) {
            h.workspace().record_copy(snap, bag);
            h.workspace().record_copies(snap, &originals);
        }
        // Right after the last element: a text or comment that ends the
        // container stays behind the record.
        let end = bag.elements_seq().last().and_then(|e| e.next_sibling());
        h.place_at(bag, made, end).map_err(revise_failed)?;
        self.note(h, made);
        // The snapshot keeps the marks of a pending numbering, whose ids the
        // properties still have.
        if let Some(snap) = docx_model::child_w(made, local) {
            self.note_copies(h, snap);
        }
        Ok(true)
    }
}

/// numberingMarks returns the revision marks (w:ins, w:numberingChange) in
/// property c when it is a w:numPr: they record that the paragraph around it
/// was numbered, and are no property.
pub(crate) fn numbering_marks(c: Node) -> Vec<Node> {
    if !docx_model::is_w(c, "numPr") {
        return Vec::new();
    }
    let mut marks = c.elements();
    marks.retain(|&m| is_revision_id_tag(m));
    marks
}

impl Reviser {
    /// noteCopies records the numberingMarks of the properties in bag, copies
    /// of pending ones, in track mode: Finish gives them ids of their own.
    pub(crate) fn note_copies(&self, h: &Rc<ooxml_edit::Handle>, bag: Node) {
        if self.mode != Mode::Track {
            return;
        }
        for m in bag.elements().into_iter().flat_map(numbering_marks) {
            self.note(h, m);
        }
    }
}

/// CopyBytes returns the bytes of a copy of property c for a new
/// paragraph: c's without its numberingMarks.
pub fn copy_bytes(c: Node) -> Vec<u8> {
    let mut b = c.bytes().to_vec();
    for m in numbering_marks(c) {
        let mark = m.bytes().to_vec();
        if let Some(at) = b.windows(mark.len()).position(|w| w == mark) {
            b.drain(at..at + mark.len());
        }
    }
    b
}

/// unmarked returns the concatenated CopyBytes of nodes.
pub(crate) fn unmarked(nodes: &[Node]) -> Vec<u8> {
    nodes.iter().flat_map(|&n| copy_bytes(n)).collect()
}

/// dropReverted removes property-change record rec of container bag when
/// this plan made it (edit.Workspace.Made) and bag's base
/// properties are again those of its snapshot: accepting or rejecting it
/// would give the same properties. A record the input had stays.
pub(crate) fn drop_reverted(
    h: &ooxml_edit::Handle,
    bag: Node,
    rec: Node,
    keep: &[&str],
) -> std::result::Result<(), gostd::Error> {
    let Some(snap) = docx_model::child_w(rec, bag.local()) else {
        return Ok(());
    };
    if unmarked(&snap.elements()) != unmarked(&base(bag, keep)) {
        return Ok(());
    }
    // Asked of the workspace, not of the part's tree: a private copy has no
    // part (paragraph.replace's unchanged).
    if !h.workspace().made(rec) {
        return Ok(());
    }
    h.remove_node(rec)
}

impl Reviser {
    /// Finish ends the operation. In Track mode it gives the authored
    /// revisions still in the document their ids: each part's highest revision
    /// id plus one, and not below the floor's next id when SetFloor gave one,
    /// then upwards, in document order, and past MaxRevisionID the lowest
    /// free ids. In Direct mode it accepts
    /// exactly the authored revisions. In either mode it then removes the
    /// hyperlinks whose content the operation deleted and that it leaves
    /// without content (dropLinks: rulings B8, R9, as revision.accept does).
    /// It returns how many revisions it numbered or accepted.
    pub fn finish(&self) -> std::result::Result<i64, gostd::Error> {
        let mut parts: Vec<(Node, Vec<Authored>)> = Vec::new();
        let mut by_part: HashMap<Node, usize> = HashMap::new();
        let ledger = self.ledger.borrow().clone();
        for a in ledger {
            let Some(root) = root_of(a.n) else {
                continue; // removed since
            };
            let i = *by_part.entry(root).or_insert_with(|| {
                parts.push((root, Vec::new()));
                parts.len() - 1
            });
            parts[i].1.push(a);
        }
        let mut total = 0;
        for (root, entries) in parts {
            if self.mode == Mode::Direct {
                // Each revision is accepted through the handle it was
                // authored with: an operation may author through several
                // regions, and one region's handle refuses another's
                // content. One handle's revisions settle together, in the
                // order the handles were first used.
                let scope = docx_model::child_w(root, "body").unwrap_or(root);
                for (h, nodes) in by_handle(entries.into_iter().map(|a| (a.h, a.n))) {
                    let among: Rc<[Node]> = nodes.into();
                    let sel: HashSet<Node> = among.iter().copied().collect();
                    let o = Options {
                        among: Some(among),
                        accept: true,
                        select: Some(Rc::new(move |n| sel.contains(&n))),
                        join: self.join.borrow().clone(),
                        drop_emptied_record_props: true,
                        ..Options::default()
                    };
                    total += settle(&h, scope, &o)?;
                }
                continue;
            }
            // Each revision is numbered through the handle it was authored
            // with, for the same reason.
            let handle: HashMap<Node, Rc<ooxml_edit::Handle>> =
                entries.into_iter().map(|a| (a.n, a.h)).collect();
            let (top, ordered, seen) = revision_ids(root, &|n| handle.contains_key(&n));
            self.visited.set(self.visited.get() + seen);
            let floor = self.floor.borrow().clone().filter(|_| !ordered.is_empty());
            let mut next = top + 1;
            if let Some(floor) = &floor {
                next = next.max(floor.next_revision_id().map_err(revise_failed)?);
            }
            let mut used = None; // the part's ids, read once next has run out
            let mut free = 0;
            for n in ordered {
                let mut id = next;
                if id <= docx_model::MAX_REVISION_ID {
                    next += 1;
                } else {
                    let used = used.get_or_insert_with(|| {
                        self.visited.set(self.visited.get() + seen);
                        used_revision_ids(root)
                    });
                    loop {
                        free += 1;
                        id = match &floor {
                            Some(floor) => floor.free_revision_id().map_err(revise_failed)?,
                            None => free,
                        };
                        if !used.contains(&id) {
                            break;
                        }
                    }
                }
                handle[&n]
                    .set_node_attr(n, &id_name(n), &id.to_string())
                    .map_err(revise_failed)?;
                total += 1;
            }
            if let Some(floor) = &floor {
                floor.reserve_revision_ids(next - 1);
            }
        }
        self.drop_links()?;
        if self.mode == Mode::Direct {
            self.drop_empty_shells()?;
        }
        self.ledger.borrow_mut().clear();
        self.shells.borrow_mut().clear();
        self.links.borrow_mut().clear();
        Ok(total)
    }
}

/// rootOf returns the root element of the document n is attached to, or
/// nil when n is detached.
pub(crate) fn root_of(n: Node) -> Option<Node> {
    let mut p = n;
    loop {
        let up = p.parent()?;
        if up.kind() == Kind::DocumentNode {
            return Some(p);
        }
        p = up;
    }
}

/// revisionIDTags are the revision elements whose w:id the revision ids
/// share (revision range markers pair under their own ids and count only
/// through the floor, SetFloor; ruling B56), by local name.
pub(crate) static REVISION_ID_TAGS: &[&str] = &[
    "cellDel",
    "cellIns",
    "cellMerge",
    "del",
    "ins",
    "moveFrom",
    "moveTo",
    "numberingChange",
    "pPrChange",
    "rPrChange",
    "sectPrChange",
    "tblGridChange",
    "tblPrChange",
    "tblPrExChange",
    "tcPrChange",
    "trPrChange",
];

/// isRevisionIDTag reports whether n is one of the revisionIDTags (as
/// model.IsW: by local name, then in no namespace or WordprocessingML).
pub(crate) fn is_revision_id_tag(n: Node) -> bool {
    docx_model::is_element(n)
        && REVISION_ID_TAGS.contains(&n.local())
        && docx_model::is_w(n, n.local())
}

/// revisionIDs walks root once: it returns the highest decimal revision id
/// up to MaxRevisionID under root, leaving out the elements in mine (0 when
/// there is none),
/// the elements in mine in document order, and the nodes it visited.
pub(crate) fn revision_ids(root: Node, mine: &dyn Fn(Node) -> bool) -> (u64, Vec<Node>, i64) {
    let mut top = 0;
    let mut ordered = Vec::new();
    let mut seen = 0;
    root.walk(&mut |n| {
        seen += 1;
        if !n.has_attrs() {
            // Every revision counted or numbered has attributes: an
            // authored one its placeholder id at least.
        } else if mine(n) {
            ordered.push(n);
        } else if is_revision_id_tag(n)
            && let Some(v) = docx_model::parse_revision_id(&docx_model::attr_or(n, "id"))
        {
            top = top.max(v);
        }
        true
    });
    (top, ordered, seen)
}

/// idName is the qualified name of the w:id attribute of revision element
/// n: the one it has, or else the name for a new one.
fn id_name(n: Node) -> String {
    n.attr_names_seq()
        .find(|name| name.ends_with(":id") && !name.starts_with("xmlns:"))
        .map_or_else(|| w_name(n, "id"), |name| name.to_string())
}

/// usedRevisionIDs returns the decimal revision ids under root.
fn used_revision_ids(root: Node) -> HashSet<u64> {
    let mut used = HashSet::new();
    root.walk(&mut |n| {
        if is_revision_id_tag(n) {
            used.extend(docx_model::parse_revision_id(&docx_model::attr_or(n, "id")));
        }
        true
    });
    used
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{Options, err_structured_tag, scope, settle};
    use docx_model::XML;

    const TAIL: &str = "</w:body></w:document>";

    fn head() -> String {
        format!(r#"<w:document xmlns:w="{}"><w:body>"#, docx_model::NSW)
    }

    /// parse is a document part with the given body.
    pub(crate) fn parse(body: &str) -> Rc<XML> {
        docx_model::parse_xml((head() + body + TAIL).as_bytes()).unwrap()
    }

    /// body_of is the body x now has.
    pub(crate) fn body_of(x: &XML) -> String {
        let out = String::from_utf8(x.doc.bytes()).unwrap();
        out.trim_start_matches(&head())
            .trim_end_matches(TAIL)
            .to_string()
    }

    /// private is a region over a private copy of the parsed part x.
    pub(crate) fn private(x: &XML) -> Rc<ooxml_edit::Handle> {
        ooxml_edit::private(&docx_edit::format(), x.root().unwrap())
    }

    /// ann is Ann's Reviser at a fixed clock.
    pub(crate) fn ann(mode: Mode) -> Rc<Reviser> {
        new("Ann", gostd::time::date(2026, 1, 2, 3, 4, 5, 0), mode)
    }

    type Outcome = std::result::Result<(), gostd::Error>;

    /// Authoring is one use of the Reviser on a body.
    struct Authoring {
        name: &'static str,
        body: &'static str,
        /// rejected is the input of the rejection law: body without what
        /// the operation placed before authoring.
        rejected: &'static str,
        /// track is the body after the tracked authoring.
        track: &'static str,
        run: fn(&Reviser, &Rc<ooxml_edit::Handle>, &XML) -> Outcome,
    }

    fn paras(x: &XML) -> Vec<Node> {
        docx_model::paragraphs_in(x.body().unwrap())
            .iter()
            .map(|p| p.node)
            .collect()
    }

    fn runs(p: Node) -> Vec<Node> {
        docx_model::descendants(p, &mut |n| {
            docx_model::is_w(n, "r") && n.parent() == Some(p)
        })
    }

    /// justify records a change of the first paragraph's w:jc to val.
    fn justify(
        r: &Reviser,
        h: &Rc<ooxml_edit::Handle>,
        x: &XML,
        val: &str,
    ) -> std::result::Result<bool, gostd::Error> {
        let ppr = docx_model::child_w(paras(x)[0], "pPr").unwrap();
        let jc = docx_model::child_w(ppr, "jc").unwrap();
        r.property(h, ppr, &mut || h.set_node_attr(jc, "w:val", val))
    }

    /// author returns body after a's authoring in mode.
    fn author(a: &Authoring, mode: Mode) -> String {
        let x = parse(a.body);
        let r = ann(mode);
        (a.run)(&r, &private(&x), &x).unwrap();
        r.finish().unwrap();
        body_of(&x)
    }

    /// bare drops the empty property containers settling a mark leaves,
    /// which say nothing.
    fn bare(body: &str) -> String {
        let mut body = body.to_string();
        loop {
            let mut next = body.clone();
            for empty in [
                "<w:rPr></w:rPr>",
                "<w:pPr></w:pPr>",
                "<w:rPr/>",
                "<w:pPr/>",
                "<w:trPr></w:trPr>",
            ] {
                next = next.replace(empty, "");
            }
            if next == body {
                return body;
            }
            body = next;
        }
    }

    fn rejected(body: &str) -> String {
        let x = parse(body);
        settle(&private(&x), scope(&x), &Options::default()).unwrap();
        bare(&body_of(&x))
    }

    /// check checks an authoring's tracked form and the change-mode law on
    /// it: direct equals the tracked output with the authored revisions
    /// accepted, and rejecting everything in the tracked output equals
    /// rejecting everything in the input.
    fn check(a: &Authoring) {
        // Ann's revisions dated by the clock are the authored ones.
        check_accepting(a, |n| {
            docx_model::attr_or(n, "date") == "2026-01-02T03:04:05Z"
        });
    }

    /// check_accepting is check with direct mode equal to the tracked output
    /// with the revisions select picks accepted.
    fn check_accepting(a: &Authoring, select: fn(Node) -> bool) {
        let track = author(a, Mode::Track);
        assert_eq!(track, a.track, "{}", a.name);
        let direct = author(a, Mode::Direct);
        let x = parse(&track);
        let accept = Options {
            accept: true,
            drop_emptied_links: true,
            select: Some(Rc::new(select)),
            ..Options::default()
        };
        settle(&private(&x), scope(&x), &accept).unwrap();
        // Direct drops the empty containers it created for a mark; settling
        // the tracked output may leave them.
        assert_eq!(
            bare(&body_of(&x)),
            bare(&direct),
            "{}: accept(track) != direct",
            a.name
        );
        assert_eq!(
            rejected(&track),
            rejected(a.rejected),
            "{}: reject(track) != reject(input)",
            a.name
        );
    }

    fn authorings() -> Vec<Authoring> {
        vec![
            Authoring {
                name: "insert placed runs",
                body: "<w:p><w:r><w:t>a</w:t></w:r><w:r><w:t>b</w:t></w:r></w:p>",
                rejected: "<w:p><w:r><w:t>a</w:t></w:r></w:p>",
                track: r#"<w:p><w:r><w:t>a</w:t></w:r><w:ins w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:t>b</w:t></w:r></w:ins></w:p>"#,
                run: |r, h, x| r.insert(h, &runs(paras(x)[0])[1..]).map(drop),
            },
            Authoring {
                name: "delete beside a foreign revision keeps its id space",
                body: r#"<w:p><w:ins w:id="7" w:author="Bob"><w:r><w:t>x</w:t></w:r></w:ins><w:r><w:t>a</w:t><w:instrText>REF</w:instrText></w:r></w:p>"#,
                rejected: r#"<w:p><w:ins w:id="7" w:author="Bob"><w:r><w:t>x</w:t></w:r></w:ins><w:r><w:t>a</w:t><w:instrText>REF</w:instrText></w:r></w:p>"#,
                track: r#"<w:p><w:ins w:id="7" w:author="Bob"><w:r><w:t>x</w:t></w:r></w:ins><w:del w:id="8" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>a</w:delText><w:delInstrText>REF</w:delInstrText></w:r></w:del></w:p>"#,
                run: |r, h, x| r.delete(h, &runs(paras(x)[0])),
            },
            Authoring {
                name: "deleting the author's own insertion removes it",
                body: r#"<w:p><w:r><w:t>a</w:t></w:r><w:ins w:id="3" w:author="Ann"><w:r><w:t>b</w:t></w:r></w:ins></w:p>"#,
                rejected: r#"<w:p><w:r><w:t>a</w:t></w:r><w:ins w:id="3" w:author="Ann"><w:r><w:t>b</w:t></w:r></w:ins></w:p>"#,
                track: "<w:p><w:r><w:t>a</w:t></w:r></w:p>",
                run: |r, h, x| {
                    let ins = docx_model::child_w(paras(x)[0], "ins").unwrap();
                    r.delete(h, &[docx_model::child_w(ins, "r").unwrap()])
                },
            },
            Authoring {
                name: "deleted paragraph mark",
                body: r#"<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#,
                rejected: r#"<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#,
                track: r#"<w:p><w:pPr><w:rPr><w:del w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#,
                run: |r, h, x| r.mark_paragraph(h, paras(x)[0], "del").map(drop),
            },
            Authoring {
                name: "deleting the author's own inserted mark joins at once",
                body: r#"<w:p><w:pPr><w:rPr><w:ins w:id="2" w:author="Ann"/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p>"#,
                rejected: r#"<w:p><w:pPr><w:rPr><w:ins w:id="2" w:author="Ann"/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p>"#,
                track: "<w:p><w:r><w:t>a</w:t></w:r><w:r><w:t>b</w:t></w:r></w:p>",
                run: |r, h, x| r.mark_paragraph(h, paras(x)[0], "del").map(drop),
            },
            Authoring {
                name: "paragraph property record",
                body: r#"<w:p><w:pPr><w:jc w:val="left"/><w:rPr><w:b/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#,
                rejected: r#"<w:p><w:pPr><w:jc w:val="left"/><w:rPr><w:b/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#,
                track: r#"<w:p><w:pPr><w:jc w:val="right"/><w:rPr><w:b/></w:rPr><w:pPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:pPr><w:jc w:val="left"/></w:pPr></w:pPrChange></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#,
                run: |r, h, x| {
                    justify(r, h, x, "right")
                        .map(|changed| assert!(changed, "property reported no change"))
                },
            },
            Authoring {
                name: "unchanged properties record nothing",
                body: r#"<w:p><w:pPr><w:jc w:val="left"/></w:pPr></w:p>"#,
                rejected: r#"<w:p><w:pPr><w:jc w:val="left"/></w:pPr></w:p>"#,
                track: r#"<w:p><w:pPr><w:jc w:val="left"/></w:pPr></w:p>"#,
                run: |r, h, x| justify(r, h, x, "left").map(drop),
            },
            Authoring {
                name: "deleted row and the author's own inserted row",
                body: r#"<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr><w:tr><w:trPr><w:ins w:id="4" w:author="Ann"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                rejected: r#"<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr><w:tr><w:trPr><w:ins w:id="4" w:author="Ann"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                track: r#"<w:tbl><w:tr><w:trPr><w:del w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                run: |r, h, x| {
                    let rows = docx_model::descendants(x.body().unwrap(), &mut |n| {
                        docx_model::is_w(n, "tr")
                    });
                    r.mark_row(h, rows[0], "del")?;
                    r.mark_row(h, rows[1], "del").map(drop)
                },
            },
        ]
    }

    #[test]
    fn authorings_keep_the_change_mode_laws() {
        authorings().iter().for_each(check);
    }

    /// add_to adds the children, each in a change of its own, to the first
    /// property container bag of the body.
    fn add_to(
        r: &Reviser,
        h: &Rc<ooxml_edit::Handle>,
        x: &XML,
        bag: &str,
        children: &[&'static str],
    ) -> std::result::Result<(), gostd::Error> {
        let e = docx_model::descendants(x.body().unwrap(), &mut |n| docx_model::is_w(n, bag))[0];
        for c in children {
            r.property(h, e, &mut || h.ensure_in(e, &docx_edit::w(*c)).map(drop))?;
        }
        Ok(())
    }

    /// drop_from removes child from the first property container bag of the
    /// body, as one change.
    fn drop_from(
        r: &Reviser,
        h: &Rc<ooxml_edit::Handle>,
        x: &XML,
        bag: &str,
        child: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let e = docx_model::descendants(x.body().unwrap(), &mut |n| docx_model::is_w(n, bag))[0];
        let old = docx_model::child_w(e, child).unwrap();
        r.property(h, e, &mut || h.remove_node(old)).map(drop)
    }

    /// extended are changes of properties beside an extension the schema
    /// does not name (w14:ligatures in run properties): the new properties go
    /// ahead of it, the change record ends the container.
    fn extended() -> Vec<Authoring> {
        vec![
            Authoring {
                name: "the record of run properties ends them, after an extension",
                body: r#"<w:p><w:r><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                rejected: r#"<w:p><w:r><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                track: r#"<w:p><w:r><w:rPr><w:b/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                run: |r, h, x| add_to(r, h, x, "rPr", &["b"]),
            },
            Authoring {
                name: "a second change of run properties goes ahead of the extension",
                body: r#"<w:p><w:r><w:rPr><w:i/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                rejected: r#"<w:p><w:r><w:rPr><w:i/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                track: r#"<w:p><w:r><w:rPr><w:b/><w:i/><w:strike/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:rPr><w:i/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                run: |r, h, x| add_to(r, h, x, "rPr", &["b", "strike"]),
            },
            Authoring {
                name: "a change of run properties with an extension and a foreign record",
                body: r#"<w:p><w:r><w:rPr><w:i/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                rejected: r#"<w:p><w:r><w:rPr><w:i/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                track: r#"<w:p><w:r><w:rPr><w:i/><w:strike/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                run: |r, h, x| add_to(r, h, x, "rPr", &["strike"]),
            },
            Authoring {
                name: "a change of run properties with only an extension and a foreign record",
                body: r#"<w:p><w:r><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                rejected: r#"<w:p><w:r><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                track: r#"<w:p><w:r><w:rPr><w:b/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                run: |r, h, x| add_to(r, h, x, "rPr", &["b"]),
            },
            Authoring {
                name: "the record of paragraph properties ends them",
                body: r#"<w:p><w:pPr><w:keepNext/><x:e xmlns:x="urn:x"/></w:pPr></w:p>"#,
                rejected: r#"<w:p><w:pPr><w:keepNext/><x:e xmlns:x="urn:x"/></w:pPr></w:p>"#,
                track: r#"<w:p><w:pPr><w:keepNext/><w:keepLines/><x:e xmlns:x="urn:x"/><w:pPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:pPr><w:keepNext/><x:e xmlns:x="urn:x"/></w:pPr></w:pPrChange></w:pPr></w:p>"#,
                run: |r, h, x| add_to(r, h, x, "pPr", &["keepLines"]),
            },
            Authoring {
                name: "the record of table properties ends them",
                body: r#"<w:tbl><w:tblPr><w:tblStyle w:val="T"/><x:e xmlns:x="urn:x"/></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                rejected: r#"<w:tbl><w:tblPr><w:tblStyle w:val="T"/><x:e xmlns:x="urn:x"/></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                track: r#"<w:tbl><w:tblPr><w:tblStyle w:val="T"/><w:bidiVisual/><x:e xmlns:x="urn:x"/><w:tblPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:tblPr><w:tblStyle w:val="T"/><x:e xmlns:x="urn:x"/></w:tblPr></w:tblPrChange></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                run: |r, h, x| add_to(r, h, x, "tblPr", &["bidiVisual"]),
            },
            Authoring {
                name: "the record of row properties ends them",
                body: r#"<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr><w:hidden/><x:e xmlns:x="urn:x"/></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                rejected: r#"<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr><w:hidden/><x:e xmlns:x="urn:x"/></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                track: r#"<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr><x:e xmlns:x="urn:x"/><w:trPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:trPr><w:hidden/><x:e xmlns:x="urn:x"/></w:trPr></w:trPrChange></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                run: |r, h, x| drop_from(r, h, x, "trPr", "hidden"),
            },
            Authoring {
                name: "the record of cell properties ends them",
                body: r#"<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr><w:hMerge/><x:e xmlns:x="urn:x"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                rejected: r#"<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr><w:hMerge/><x:e xmlns:x="urn:x"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                track: r#"<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr><w:hMerge/><w:noWrap/><x:e xmlns:x="urn:x"/><w:tcPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:tcPr><w:hMerge/><x:e xmlns:x="urn:x"/></w:tcPr></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                run: |r, h, x| add_to(r, h, x, "tcPr", &["noWrap"]),
            },
            Authoring {
                name: "the record of section properties ends them",
                body: r#"<w:p/><w:sectPr><w:titlePg/><x:e xmlns:x="urn:x"/></w:sectPr>"#,
                rejected: r#"<w:p/><w:sectPr><w:titlePg/><x:e xmlns:x="urn:x"/></w:sectPr>"#,
                track: r#"<w:p/><w:sectPr><w:titlePg/><w:bidi/><x:e xmlns:x="urn:x"/><w:sectPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:sectPr><w:titlePg/><x:e xmlns:x="urn:x"/></w:sectPr></w:sectPrChange></w:sectPr>"#,
                run: |r, h, x| add_to(r, h, x, "sectPr", &["bidi"]),
            },
            Authoring {
                name: "a deleted paragraph mark with an extension and a foreign record",
                body: r#"<w:p><w:pPr><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p><w:p/>"#,
                rejected: r#"<w:p><w:pPr><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p><w:p/>"#,
                track: r#"<w:p><w:pPr><w:rPr><w:del w:id="8" w:author="Ann" w:date="2026-01-02T03:04:05Z"/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p><w:p/>"#,
                run: |r, h, x| r.mark_paragraph(h, paras(x)[0], "del").map(drop),
            },
        ]
    }

    #[test]
    fn changes_beside_an_extension_keep_the_change_mode_laws() {
        extended().iter().for_each(check);
    }

    #[test]
    fn inserted_marks_keep_the_change_mode_laws() {
        check(&Authoring {
            name: "inserted mark on a paragraph without properties",
            body: "<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p/>",
            rejected: "<w:p><w:r><w:t>a</w:t></w:r></w:p>",
            track: r#"<w:p><w:pPr><w:rPr><w:ins w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p/>"#,
            run: |r, h, x| r.mark_paragraph(h, paras(x)[0], "ins").map(drop),
        });
    }

    /// In direct mode a deleted paragraph takes the revisions others made in
    /// it along.
    #[test]
    fn deleted_paragraphs_take_their_revisions() {
        check_accepting(
            &Authoring {
                name: "hyperlink, foreign insertion, own insertion, markers and an existing deletion",
                body: r#"<w:p><w:hyperlink><w:r><w:t>h</w:t></w:r></w:hyperlink><w:bookmarkStart w:id="0" w:name="b"/><w:ins w:id="5" w:author="Bob"><w:r><w:t>x</w:t></w:r></w:ins><w:ins w:id="6" w:author="Ann"><w:r><w:t>y</w:t></w:r></w:ins><w:del w:id="7" w:author="Bob"><w:r><w:delText>z</w:delText></w:r></w:del><w:bookmarkEnd w:id="0"/></w:p><w:p/>"#,
                rejected: r#"<w:p><w:hyperlink><w:r><w:t>h</w:t></w:r></w:hyperlink><w:bookmarkStart w:id="0" w:name="b"/><w:ins w:id="5" w:author="Bob"><w:r><w:t>x</w:t></w:r></w:ins><w:ins w:id="6" w:author="Ann"><w:r><w:t>y</w:t></w:r></w:ins><w:del w:id="7" w:author="Bob"><w:r><w:delText>z</w:delText></w:r></w:del><w:bookmarkEnd w:id="0"/></w:p><w:p/>"#,
                track: r#"<w:p><w:pPr><w:rPr><w:del w:id="8" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:hyperlink><w:del w:id="9" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>h</w:delText></w:r></w:del></w:hyperlink><w:bookmarkStart w:id="0" w:name="b"/><w:ins w:id="5" w:author="Bob"><w:del w:id="10" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>x</w:delText></w:r></w:del></w:ins><w:del w:id="7" w:author="Bob"><w:r><w:delText>z</w:delText></w:r></w:del><w:bookmarkEnd w:id="0"/></w:p><w:p/>"#,
                run: |r, h, x| r.delete_paragraphs(h, &[paras(x)[0]]).map(drop),
            },
            |_| true,
        );
        check_accepting(
            &Authoring {
                name: "a comment on the author's own insertion stays",
                body: r#"<w:p><w:r><w:t>a</w:t></w:r><w:ins w:id="6" w:author="Ann"><w:commentRangeStart w:id="0"/><w:r><w:t>b</w:t></w:r><w:commentRangeEnd w:id="0"/><w:r><w:rPr><w:b/></w:rPr><w:commentReference w:id="0"/></w:r></w:ins></w:p><w:p/>"#,
                rejected: r#"<w:p><w:r><w:t>a</w:t></w:r><w:ins w:id="6" w:author="Ann"><w:commentRangeStart w:id="0"/><w:r><w:t>b</w:t></w:r><w:commentRangeEnd w:id="0"/><w:r><w:rPr><w:b/></w:rPr><w:commentReference w:id="0"/></w:r></w:ins></w:p><w:p/>"#,
                track: r#"<w:p><w:pPr><w:rPr><w:del w:id="7" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:del w:id="8" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>a</w:delText></w:r></w:del><w:ins w:id="6" w:author="Ann"><w:commentRangeStart w:id="0"/><w:commentRangeEnd w:id="0"/><w:r><w:commentReference w:id="0"/></w:r></w:ins></w:p><w:p/>"#,
                run: |r, h, x| r.delete_paragraphs(h, &paras(x)[..1]).map(|_| ()),
            },
            |_| true,
        );
    }

    #[test]
    fn deleted_paragraphs_keep_the_change_mode_laws() {
        [
            Authoring {
                name: "paragraph joins the next",
                body: "<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p>",
                rejected: "<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p>",
                track: r#"<w:p><w:pPr><w:rPr><w:del w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:del w:id="2" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>a</w:delText></w:r></w:del></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p>"#,
                run: |r, h, x| r.delete_paragraphs(h, &[paras(x)[0]]).map(drop),
            },
            Authoring {
                name: "the last paragraph takes the previous mark and adopts its properties",
                body: r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#,
                rejected: r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#,
                track: r#"<w:p><w:pPr><w:jc w:val="center"/><w:rPr><w:del w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val="center"/><w:pPrChange w:id="2" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:pPr><w:jc w:val="right"/></w:pPr></w:pPrChange></w:pPr><w:del w:id="3" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>b</w:delText></w:r></w:del></w:p>"#,
                run: |r, h, x| r.delete_paragraphs(h, &[paras(x)[1]]).map(drop),
            },
            Authoring {
                name: "a paragraph before a table with nothing before it stays empty",
                body: "<w:p><w:r><w:t>a</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>",
                rejected: "<w:p><w:r><w:t>a</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>",
                track: r#"<w:p><w:del w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>a</w:delText></w:r></w:del></w:p><w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                run: |r, h, x| r.delete_paragraphs(h, &[paras(x)[0]]).map(drop),
            },
            Authoring {
                name: "the author's own pending paragraph goes outright",
                body: r#"<w:p><w:pPr><w:rPr><w:ins w:id="3" w:author="Ann"/></w:rPr></w:pPr><w:ins w:id="4" w:author="Ann"><w:r><w:t>a</w:t></w:r></w:ins></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p>"#,
                rejected: r#"<w:p><w:pPr><w:rPr><w:ins w:id="3" w:author="Ann"/></w:rPr></w:pPr><w:ins w:id="4" w:author="Ann"><w:r><w:t>a</w:t></w:r></w:ins></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p>"#,
                track: "<w:p><w:r><w:t>b</w:t></w:r></w:p>",
                run: |r, h, x| r.delete_paragraphs(h, &[paras(x)[0]]).map(drop),
            },
            Authoring {
                name: "the author's own last paragraph after a table stays, emptied",
                body: r#"<w:p/><w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p><w:pPr><w:rPr><w:ins w:id="3" w:author="Ann"/></w:rPr></w:pPr><w:ins w:id="4" w:author="Ann"><w:r><w:t>a</w:t></w:r></w:ins></w:p>"#,
                rejected: r#"<w:p/><w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p><w:pPr><w:rPr><w:ins w:id="3" w:author="Ann"/></w:rPr></w:pPr><w:ins w:id="4" w:author="Ann"><w:r><w:t>a</w:t></w:r></w:ins></w:p>"#,
                track: r#"<w:p/><w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p><w:pPr><w:rPr><w:ins w:id="3" w:author="Ann"/></w:rPr></w:pPr></w:p>"#,
                run: |r, h, x| r.delete_paragraphs(h, &paras(x)[2..]).map(drop),
            },
            Authoring {
                name: "two consecutive paragraphs",
                body: "<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p><w:p><w:r><w:t>c</w:t></w:r></w:p>",
                rejected: "<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p><w:p><w:r><w:t>c</w:t></w:r></w:p>",
                track: r#"<w:p><w:pPr><w:rPr><w:del w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:del w:id="2" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>a</w:delText></w:r></w:del></w:p><w:p><w:pPr><w:rPr><w:del w:id="3" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:del w:id="4" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>b</w:delText></w:r></w:del></w:p><w:p><w:r><w:t>c</w:t></w:r></w:p>"#,
                run: |r, h, x| r.delete_paragraphs(h, &paras(x)[..2]).map(drop),
            },
        ]
        .iter()
        .for_each(check);
    }

    // Direct mode accepts the ledger only, not other revisions in the part.
    #[test]
    fn direct_leaves_foreign_revisions() {
        assert_eq!(
            author(&authorings()[1], Mode::Direct),
            r#"<w:p><w:ins w:id="7" w:author="Bob"><w:r><w:t>x</w:t></w:r></w:ins></w:p>"#
        );
    }

    // Revisions are numbered up to 2147483647, then with the part's lowest
    // free ids, and an id above the limit is not counted.
    #[test]
    fn finish_past_the_limit() {
        for (id, want) in [
            ("2147483646", ["2147483647", "2"]),
            ("2147483647", ["2", "4"]),
            ("2147483648", ["4", "5"]),
            ("18446744073709551614", ["4", "5"]),
        ] {
            let x = parse(&format!(
                r#"<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p><w:p><w:ins w:id="1" w:author="Bob"/><w:ins w:id="3" w:author="Bob"/><w:ins w:id="{id}" w:author="Bob"/></w:p>"#
            ));
            let (h, r) = (private(&x), ann(Mode::Track));
            let ps = &paras(&x)[..2];
            for p in ps {
                r.delete(&h, &p.elements()).unwrap();
            }
            r.finish().unwrap();
            let got: Vec<_> = ps
                .iter()
                .map(|p| docx_model::attr_or(p.elements()[0], "id").into_owned())
                .collect();
            assert_eq!(got, want, "above {id}");
        }
    }

    // New revisions and property records are well-formed revisions
    // whatever prefixes the document binds to the main namespace.
    #[test]
    fn revisions_under_any_prefix() {
        let w = docx_model::NSW;
        let strict = docx_model::NS_STRICT_W;
        for (p, decls) in [
            ("w:", format!(r#"xmlns:w="{w}""#)),
            ("x:", format!(r#"xmlns:x="{w}""#)),
            ("x:", format!(r#"xmlns:x="{strict}""#)),
            ("x:", format!(r#"xmlns:x="{w}" xmlns:w="{w}""#)),
            ("w:", format!(r#"xmlns:x="{w}" xmlns:w="{w}""#)),
            ("x:", format!(r#"xmlns:x="{w}" xmlns:w="urn:o""#)),
            ("", format!(r#"xmlns="{w}""#)),
            ("", format!(r#"xmlns="{w}" xmlns:q="{w}""#)),
            ("", format!(r#"xmlns="{w}" xmlns:w="urn:o""#)),
        ] {
            let doc = r#"<w:document DECLS><w:body><w:p><w:pPr><w:keepNext/></w:pPr><w:r><w:t>a</w:t></w:r></w:p></w:body></w:document>"#
                .replace("w:", p)
                .replace("DECLS", &decls);
            let x = docx_model::parse_xml(doc.as_bytes()).unwrap();
            let (h, r) = (private(&x), ann(Mode::Track));
            let [ppr, run] = paras(&x)[0].elements()[..] else {
                panic!("{decls}: not two children");
            };
            r.delete(&h, &[run]).unwrap();
            r.property(&h, ppr, &mut || h.remove_node(ppr.elements()[0]))
                .unwrap();
            r.mark_paragraph(&h, paras(&x)[0], "ins").unwrap();
            r.finish().unwrap();
            let x = docx_model::parse_xml(&x.doc.bytes()).unwrap();
            let mut got = Vec::new();
            x.root().unwrap().walk(&mut |n| {
                if is_revision_id_tag(n) {
                    assert_eq!(docx_model::attr_or(n, "author"), "Ann", "{decls}");
                    got.push(format!("{} {}", n.local(), docx_model::attr_or(n, "id")));
                }
                true
            });
            assert_eq!(got, ["ins 1", "pPrChange 2", "del 3"], "{decls}");
        }
    }

    // A copy of paragraph properties that hold the mark of a pending
    // numbering gives the mark an id of its own, in a property record's
    // snapshot and in adopted properties; for a new paragraph it goes.
    #[test]
    fn copies_of_pending_numbering() {
        let x = parse(
            r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="5" w:author="Bob"/></w:numPr><w:jc w:val="left"/></w:pPr></w:p>"#,
        );
        let (h, r) = (private(&x), ann(Mode::Track));
        let num_pr = docx_model::child_w(paras(&x)[0], "pPr").unwrap().elements()[0];
        assert_eq!(
            copy_bytes(num_pr),
            br#"<w:numPr><w:numId w:val="1"/></w:numPr>"#
        );
        justify(&r, &h, &x, "right").unwrap();
        r.finish().unwrap();
        assert_eq!(
            body_of(&x),
            r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="5" w:author="Bob"/></w:numPr><w:jc w:val="right"/><w:pPrChange w:id="6" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="7" w:author="Bob"/></w:numPr><w:jc w:val="left"/></w:pPr></w:pPrChange></w:pPr></w:p>"#
        );
        let x = parse(
            r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="5" w:author="Bob"/></w:numPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p/>"#,
        );
        let (h, r) = (private(&x), ann(Mode::Track));
        r.adopt_properties(&h, paras(&x)[1], paras(&x)[0]).unwrap();
        r.finish().unwrap();
        assert_eq!(
            body_of(&x),
            r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="5" w:author="Bob"/></w:numPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="6" w:author="Bob"/></w:numPr><w:pPrChange w:id="7" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:pPr></w:pPr></w:pPrChange></w:pPr></w:p>"#
        );
    }

    #[test]
    fn deletion_refuses_content_controls() {
        let x = parse(
            "<w:p><w:sdt><w:sdtContent><w:r><w:t>a</w:t></w:r></w:sdtContent></w:sdt></w:p><w:p/>",
        );
        let before = body_of(&x);
        let err = ann(Mode::Track)
            .delete_paragraphs(&private(&x), &paras(&x)[..1])
            .unwrap_err();
        assert!(err.is(&err_structured_tag()));
        assert_eq!(body_of(&x), before);
    }

    // Direct mode, accepting a mark it authored, removes the w:rPr and
    // w:pPr it created for the mark when they end up empty, and keeps
    // containers the source already had, empty or not.
    #[test]
    fn direct_drops_created_shells() {
        for (name, body, want) in [
            (
                "no properties",
                "<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p/>",
                "<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p/>",
            ),
            (
                "empty pPr of the source",
                "<w:p><w:pPr/><w:r><w:t>a</w:t></w:r></w:p><w:p/>",
                "<w:p><w:pPr/><w:r><w:t>a</w:t></w:r></w:p><w:p/>",
            ),
            (
                "empty rPr of the source",
                "<w:p><w:pPr><w:rPr></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p/>",
                "<w:p><w:pPr><w:rPr></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p/>",
            ),
            (
                "pPr with properties",
                r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p/>"#,
                r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p/>"#,
            ),
        ] {
            let x = parse(body);
            let r = ann(Mode::Direct);
            r.mark_paragraph(&private(&x), paras(&x)[0], "ins").unwrap();
            r.finish().unwrap();
            assert_eq!(body_of(&x), want, "{name}");
        }
    }

    // A record carries only the attributes its schema type has: a
    // w:tblGridChange (CT_Markup) an id alone, a w:sectPrChange the id,
    // author and date.
    #[test]
    fn record_attributes() {
        for (body, path, local, want) in [
            (
                r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                &["tbl", "tblGrid"][..],
                "gridCol",
                r#"<w:tblGrid><w:gridCol w:w="200"/><w:tblGridChange w:id="1"><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid></w:tblGridChange></w:tblGrid>"#,
            ),
            (
                r#"<w:p/><w:sectPr><w:pgMar w:w="100"/></w:sectPr>"#,
                &["sectPr"][..],
                "pgMar",
                r#"<w:sectPr><w:pgMar w:w="200"/><w:sectPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:sectPr><w:pgMar w:w="100"/></w:sectPr></w:sectPrChange></w:sectPr>"#,
            ),
        ] {
            let x = parse(body);
            let r = ann(Mode::Track);
            let h = private(&x);
            let bag = path.iter().fold(x.body().unwrap(), |n, step| {
                docx_model::child_w(n, step).unwrap()
            });
            let child = docx_model::child_w(bag, local).unwrap();
            r.property(&h, bag, &mut || h.set_node_attr(child, "w:w", "200"))
                .unwrap();
            r.finish().unwrap();
            let got = body_of(&x);
            assert!(got.contains(want), "want {want} in {got}");
        }
    }

    // Numbering an operation's revisions walks the part at most once.
    #[test]
    fn finish_walks_once() {
        let filler = "<w:p><w:r><w:t>text</w:t></w:r></w:p>".repeat(200);
        let mut walked = 0;
        for a in authorings() {
            let x = parse(&(a.body.to_string() + &filler));
            let r = ann(Mode::Track);
            (a.run)(&r, &private(&x), &x).unwrap();
            r.finish().unwrap();
            let mut nodes = 0;
            x.root().unwrap().walk(&mut |_| {
                nodes += 1;
                true
            });
            assert!(
                r.visited.get() <= nodes,
                "{}: visited {} nodes of a part of {nodes}",
                a.name,
                r.visited.get()
            );
            walked += i32::from(r.visited.get() > 0);
        }
        assert!(walked >= 4, "only {walked} authorings numbered revisions");
    }
}
