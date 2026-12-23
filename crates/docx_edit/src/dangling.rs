use crate::*;
use docx_model::{attr_or, is_local, is_w};
use gostd::strconv::parse_uint;
use ooxml_ctypes::{REL_COMMENTS, REL_ENDNOTES, REL_FOOTNOTES, REL_NUMBERING, REL_STYLES};
use ooxml_tree::{Kind, Node};
use std::collections::HashSet;
use std::rc::Rc;

// Ids the document uses and does not define.
//
// A paragraph can name a list, a note, a comment or a relationship the
// document has no definition of (contract section 10: a defect of the
// input that no edit elsewhere repairs). A new definition must not take
// such an id: the paragraph nobody targeted would then show the new
// list, note or link. The allocators pass over these ids; a document
// without them gets the ids it always got.

/// idKind names one kind of numbered definition.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum IdKind {
    Num,
    AbstractNum,
    Comment,
    Footnote,
    Endnote,
}

/// ID_KINDS is the number of kinds.
const ID_KINDS: usize = 5;

/// idSets are ids by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct IdSets([Rc<HashSet<u64>>; ID_KINDS]);

impl IdSets {
    /// add records decimal id v of kind k; any other text is no id a new
    /// definition could take.
    fn add(&mut self, k: IdKind, v: &str) {
        if let Ok(n) = parse_uint(v, 10, 64) {
            Rc::make_mut(&mut self.0[k as usize]).insert(n);
        }
    }

    /// addUse records the id element n uses, when it is one that names a
    /// numbered definition.
    fn add_use(&mut self, n: Node) {
        let local = n.local();
        let (k, attr) = match local {
            "numId" => (IdKind::Num, "val"),
            "abstractNumId" => (IdKind::AbstractNum, "val"),
            "commentRangeStart" | "commentRangeEnd" | "commentReference" => (IdKind::Comment, "id"),
            "footnoteReference" => (IdKind::Footnote, "id"),
            "endnoteReference" => (IdKind::Endnote, "id"),
            _ => return,
        };
        if is_w(n, local) {
            self.add(k, &attr_or(n, attr));
        }
    }
}

/// Definitions is where the definitions of one kind stand: the children
/// local of a part's root, by their attribute attr. The part itself holds
/// uses when uses is set.
struct Definitions {
    kind: IdKind,
    rel: &'static str,
    local: &'static str,
    attr: &'static str,
    uses: bool,
}

/// DEFINITIONS are the kinds' places.
static DEFINITIONS: [Definitions; ID_KINDS] = [
    Definitions {
        kind: IdKind::Num,
        rel: REL_NUMBERING,
        local: "num",
        attr: "numId",
        uses: true,
    },
    Definitions {
        kind: IdKind::AbstractNum,
        rel: REL_NUMBERING,
        local: "abstractNum",
        attr: "abstractNumId",
        uses: false,
    },
    Definitions {
        kind: IdKind::Comment,
        rel: REL_COMMENTS,
        local: "comment",
        attr: "id",
        uses: false,
    },
    Definitions {
        kind: IdKind::Footnote,
        rel: REL_FOOTNOTES,
        local: "footnote",
        attr: "id",
        uses: false,
    },
    Definitions {
        kind: IdKind::Endnote,
        rel: REL_ENDNOTES,
        local: "endnote",
        attr: "id",
        uses: false,
    },
];

/// MAX_ID is the largest id a new definition gets: Word reads these ids as
/// 32-bit signed numbers.
const MAX_ID: u64 = i32::MAX as u64;

/// IDs hands out fresh ids of one kind of numbered definition: one more
/// than the largest defined, then counting up, passing over the ids the
/// document uses without a definition (danglingIDs) and those handed out.
/// Defined ids above maxID do not count, and after maxID come the
/// smallest unused ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IDs {
    low: u64,
    floor: u64,
    next: u64,
    defined: HashSet<u64>,
    dangling: Rc<HashSet<u64>>,
    given: HashSet<u64>,
}

impl IDs {
    /// Next returns a fresh id.
    pub fn next_id(&mut self) -> u64 {
        loop {
            if self.next > MAX_ID {
                self.next = self.low;
            }
            let id = self.next;
            self.next += 1;
            if !self.defined.contains(&id) && !self.dangling.contains(&id) && self.given.insert(id)
            {
                return id;
            }
        }
    }

    /// Claim takes id, one the plan names, and reports whether it was free:
    /// no lower than the first fresh id, not used without a definition and not
    /// handed out before.
    pub fn claim(&mut self, id: u64) -> bool {
        id >= self.floor && !self.dangling.contains(&id) && self.given.insert(id)
    }
}

impl Workspace {
    /// danglingIDs returns the ids of kind k that the stories, the styles or
    /// the numbering part use and no definition has. They are read once per
    /// workspace, when an id is first asked for: later uses are the plan's,
    /// of definitions it wrote. A part that cannot be read is passed over.
    pub(crate) fn dangling_ids(&self, k: IdKind) -> gostd::Result<Rc<HashSet<u64>>> {
        if let Some(sets) = self.dangling.get() {
            return Ok(sets.0[k as usize].clone());
        }
        let mut parts = self.story_parts()?;
        let (mut defined, mut used) = (IdSets::default(), IdSets::default());
        for d in &DEFINITIONS {
            let Some(part) = self.related_parts(d.rel)?.into_iter().next() else {
                continue;
            };
            let Ok(recs) = self.comment_records(&part, d.local) else {
                continue;
            };
            for e in recs {
                defined.add(d.kind, &attr_or(e, d.attr));
            }
            if d.uses {
                parts.push(part);
            }
        }
        parts.extend(self.related_parts(REL_STYLES)?);
        for part in parts {
            let Ok(doc) = self.tree(&part) else { continue };
            doc.node().walk(&mut |n| {
                if n.kind() == Kind::ElementNode {
                    used.add_use(n);
                }
                true
            });
        }
        for (used, defined) in used.0.iter_mut().zip(&defined.0) {
            if used.iter().any(|id| defined.contains(id)) {
                Rc::make_mut(used).retain(|id| !defined.contains(id));
            }
        }
        Ok(self.dangling.get_or_init(|| used).0[k as usize].clone())
    }

    /// newIDs returns the ids of kind k above those attribute local has on
    /// the children of part's root that keep reports true, and at least low.
    pub(crate) fn new_ids(
        &self,
        k: IdKind,
        part: &str,
        keep: &dyn Fn(Node) -> bool,
        local: &str,
        low: u64,
    ) -> gostd::Result<IDs> {
        let (mut next, mut defined) = (low, HashSet::new());
        if let Some(r) = self.tree(part)?.root() {
            for c in r.elements_seq().filter(|&c| keep(c)) {
                if let Some(v) = parse_uint(&attr_or(c, local), 10, 64)
                    .ok()
                    .filter(|&v| v <= MAX_ID)
                {
                    defined.insert(v);
                    next = next.max(v + 1);
                }
            }
        }
        Ok(IDs {
            low,
            floor: next,
            next,
            defined,
            dangling: self.dangling_ids(k)?,
            given: HashSet::new(),
        })
    }

    /// NumIDs returns the fresh w:numIds of the numbering part, from 1.
    pub fn num_ids(&self, numbering: &str) -> gostd::Result<IDs> {
        self.new_ids(IdKind::Num, numbering, &|e| is_w(e, "num"), "numId", 1)
    }

    /// AbstractNumIDs returns the fresh w:abstractNumIds of the numbering
    /// part, from 1.
    pub fn abstract_num_ids(&self, numbering: &str) -> gostd::Result<IDs> {
        self.new_ids(
            IdKind::AbstractNum,
            numbering,
            &|e| is_w(e, "abstractNum"),
            "abstractNumId",
            1,
        )
    }

    /// NoteIDs returns the fresh ids of the notes part of relationship type
    /// rel (ctypes.RelFootnotes or ctypes.RelEndnotes), from 1.
    pub fn note_ids(&self, rel: &str, part: &str) -> gostd::Result<IDs> {
        let (k, local) = if ooxml_ctypes::is(rel, REL_ENDNOTES) {
            (IdKind::Endnote, "endnote")
        } else {
            (IdKind::Footnote, "footnote")
        };
        self.new_ids(k, part, &|e| is_w(e, local), "id", 1)
    }

    /// comment_ids returns the fresh comment ids, from 0; part is the
    /// comments part, "" for a document without one.
    pub(crate) fn comment_ids(&self, part: &str) -> gostd::Result<IDs> {
        if part.is_empty() {
            return Ok(IDs {
                dangling: self.dangling_ids(IdKind::Comment)?,
                ..IDs::default()
            });
        }
        self.new_ids(IdKind::Comment, part, &|e| is_local(e, "comment"), "id", 0)
    }
}
