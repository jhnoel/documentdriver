use crate::*;
use docx_model::{
    MAX_REVISION_ID, ParaIDAllocator, XML, attr, attr_or, format_para_id, is_element, is_w,
    new_para_id_allocator, para_id_value, parse_revision_id,
};
use gostd::path;
use gostd::strconv::{parse_int, parse_uint};
use ooxml_ctypes::{
    REL_COMMENTS, REL_ENDNOTES, REL_FOOTER, REL_FOOTNOTES, REL_HEADER, REL_NUMBERING,
};
use ooxml_tree::{Document, Node};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

// The workspace is the one allocator of every id an operation writes:
// revision ids (one document-wide counter above every story part's
// highest id, ruling B39), paragraph
// ids (content-derived), comment ids and comment paragraph ids (unique
// across every part), durable ids, bookmark ids, numbering ids,
// relationship ids and part names. Each follows docxdriver 0.5.2's rule,
// named on the method, over the working trees as they stand, so ids
// allocated one after another within a plan never collide. Nothing here
// reads a clock or randomness: given the same input, options and
// operations, the ids are the same.

/// allocState is the allocator state that cannot be recomputed from the
/// trees: revision ids stay reserved after the revision they named is
/// settled away.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AllocState {
    /// part key -> its revision numbering, once read
    pub(crate) parts: HashMap<String, PartRevisions>,
    /// created revision elements already numbered
    pub(crate) rev_done: HashSet<Node>,
    /// revStories is one more than the highest revision id of every
    /// story part, read once (None until then) per workspace; revGiven is
    /// one more than the highest id RevisionID, NextRevisionID or a
    /// reservation gave. Together they are the document-wide floor.
    pub(crate) rev_stories: Option<u64>,
    pub(crate) rev_given: u64,
    /// revUsed are the revision ids in use, read once the ids above the
    /// highest one have run out (None until then), and revFree is the lowest
    /// id FreeRevisionID has not looked at.
    pub(crate) rev_used: Option<HashSet<u64>>,
    pub(crate) rev_free: u64,
}

/// PartRevisions is the revision numbering of one part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PartRevisions {
    /// next revision id
    pub(crate) next: u64,
    /// revision ids in use or used
    pub(crate) seen: HashSet<String>,
}

/// revisionTags are the WordprocessingML elements whose w:id is a revision
/// id; they share one sequence per part. The revision range markers
/// (revisionRangeMarkers) pair a start with its end by id, are never
/// renumbered, and count only for the ids new ones are given above.
pub(crate) static REVISION_TAGS: &[&str] = &[
    "ins",
    "del",
    "cellIns",
    "cellDel",
    "cellMerge",
    "moveFrom",
    "moveTo",
    "rPrChange",
    "pPrChange",
    "tblPrChange",
    "trPrChange",
    "tcPrChange",
    "sectPrChange",
    "tblGridChange",
    "numberingChange",
    "tblPrExChange",
];

/// isRevision reports whether n is a revision element, including the
/// revision range markers (isRevisionRangeMarker) when withMarkers.
pub(crate) fn is_revision(n: impl Into<Option<Node>>, with_markers: bool) -> bool {
    let Some(n) = n.into() else { return false };
    if with_markers && is_revision_range_marker(n) {
        return true;
    }
    is_element(n) && REVISION_TAGS.contains(&n.local()) && is_w(n, n.local())
}

/// idAttr returns the qualified name of n's id attribute (w:id), or "".
pub(crate) fn id_attr(n: Node) -> &'static str {
    n.attr_names_seq()
        .find(|a| *a == "id" || a.ends_with(":id") && !a.starts_with("xmlns:"))
        .unwrap_or("")
}

/// storyScope is the element revision ids are counted under: the body, or
/// the part root.
pub(crate) fn story_scope(doc: Document) -> Option<Node> {
    (XML { doc }).body().or_else(|| doc.root())
}

impl Workspace {
    /// RevisionID returns a fresh revision id for part (docxdriver's
    /// next_revision_id, from the document-wide floor, ruling B39): one more
    /// than the largest revision id (every revision element, revision range
    /// markers included) the part held when it was first asked, and not
    /// below NextRevisionID's floor, then counting up; every call returns a
    /// new id, never one the part held as stored. Past MaxRevisionID it
    /// returns the free ids below (FreeRevisionID).
    pub fn revision_id(&self, part: &str) -> gostd::Result<String> {
        self.init_revisions(part)?;
        let floor = self.revision_floor()?;
        let k = plan::part_key(part);
        let part_next = self.alloc.borrow().parts.get(&k).map_or(0, |p| p.next);
        let mut next = part_next.max(floor);
        loop {
            let mut id = next;
            if id > MAX_REVISION_ID {
                id = self.free_revision_id()?;
            } else {
                next += 1;
            }
            let s = id.to_string();
            let mut alloc = self.alloc.borrow_mut();
            let revs = alloc.parts.entry(k.clone()).or_default();
            if revs.seen.insert(s.clone()) {
                revs.next = next;
                drop(alloc);
                self.reserve_revision_ids(id);
                return Ok(s);
            }
        }
    }

    /// NextRevisionID implements revise.Floor: one more than the highest
    /// revision id and revision range marker id of every story part
    /// (StoryParts; ruling B56), read once per workspace from the
    /// working trees, and above every id RevisionID, an earlier call or a
    /// reservation gave; at least 1. The id it returns counts as given.
    pub fn next_revision_id(&self) -> gostd::Result<u64> {
        let id = self.revision_floor()?;
        self.reserve_revision_ids(id);
        Ok(id)
    }

    /// FreeRevisionID implements revise.Floor: the lowest revision id, at least
    /// 1, that no revision or revision range marker of a story part holds and
    /// that no RevisionID or earlier call gave. It is for a document whose
    /// highest revision id leaves none above it (MaxRevisionID).
    pub fn free_revision_id(&self) -> gostd::Result<u64> {
        if self.alloc.borrow().rev_used.is_none() {
            let mut used = HashSet::new();
            self.walk_revision_ids(&mut |id| {
                used.insert(id);
            })?;
            let mut alloc = self.alloc.borrow_mut();
            for revs in alloc.parts.values() {
                used.extend(revs.seen.iter().filter_map(|s| parse_revision_id(s)));
            }
            alloc.rev_used = Some(used);
        }
        let mut alloc = self.alloc.borrow_mut();
        loop {
            alloc.rev_free += 1;
            let id = alloc.rev_free;
            if !alloc.rev_used.as_ref().is_some_and(|u| u.contains(&id)) {
                return Ok(id);
            }
        }
    }

    /// ReserveRevisionIDs implements revise.Floor: every id up to last counts
    /// as given, so no later RevisionID or NextRevisionID returns it.
    pub fn reserve_revision_ids(&self, last: u64) {
        let mut alloc = self.alloc.borrow_mut();
        alloc.rev_given = alloc.rev_given.max(last.wrapping_add(1));
    }

    /// revisionFloor returns the lowest id the document-wide counter may give:
    /// above every story part's revision ids and revision range marker ids
    /// (ruling B56; an id that is not a decimal number up to MaxRevisionID is
    /// ignored), scanned
    /// once per workspace, one walk of each story part, and above every id
    /// given; at least 1.
    pub(crate) fn revision_floor(&self) -> gostd::Result<u64> {
        let read = self.alloc.borrow().rev_stories;
        let stories = match read {
            Some(next) => next,
            None => {
                let mut next = 0;
                self.walk_revision_ids(&mut |id| next = next.max(id + 1))?;
                self.alloc.borrow_mut().rev_stories = Some(next);
                next
            }
        };
        Ok(stories.max(self.alloc.borrow().rev_given).max(1))
    }

    /// walkRevisionIDs calls f with the id of every revision and revision range
    /// marker of every story part, in one walk of each; an id that is not a
    /// decimal number up to MaxRevisionID is left out.
    fn walk_revision_ids(&self, f: &mut dyn FnMut(u64)) -> gostd::Result<()> {
        for part in self.story_parts()? {
            let Some(s) = story_scope(self.tree(&part)?) else {
                continue;
            };
            s.walk(&mut |n| {
                if is_revision(n, true)
                    && let Some(id) = parse_revision_id(&attr_or(n, "id"))
                {
                    f(id);
                }
                true
            });
        }
        Ok(())
    }

    /// initRevisions reads part's revision ids once: the next id from the
    /// working tree, the ids in use from the part as it was stored (so ids of
    /// revisions settled away stay reserved).
    pub(crate) fn init_revisions(&self, part: &str) -> gostd::Result<()> {
        let k = plan::part_key(part);
        if self.alloc.borrow().parts.contains_key(&k) {
            return Ok(());
        }
        let mut seen = HashSet::new();
        if let Some(orig) = self.pkg.part(part)?.original_string()? {
            let od = ooxml_tree::parse_string(orig)
                .map_err(|err| gostd::errorf!(wrap err; "edit: {part}: {err}"))?;
            od.node().walk(&mut |n| {
                if is_revision(n, false) {
                    seen.extend(attr(n, "id").map(Cow::into_owned));
                }
                true
            });
        }
        let doc = self.tree(part)?;
        let mut last: Option<u64> = None;
        if let Some(s) = story_scope(doc) {
            s.walk(&mut |n| {
                if is_revision(n, true)
                    && let Some(id) = attr(n, "id")
                        .and_then(|v| parse_uint(&v, 10, 64).ok())
                        .filter(|&id| id <= MAX_REVISION_ID)
                {
                    last = last.max(Some(id));
                }
                true
            });
        }
        let next = last.map_or(1, |id| id.wrapping_add(1));
        self.alloc
            .borrow_mut()
            .parts
            .insert(k, PartRevisions { next, seen });
        Ok(())
    }

    /// RenumberRevisions gives each revision element the plan created in part
    /// (revision range markers excepted) whose id another revision already holds
    /// a fresh one (docxdriver's renumber_allocated_revision_ids): a split
    /// clones a revision wrapper with its id, and only the first holder keeps
    /// it. Elements are taken in creation order, each once over the life of
    /// the workspace; call it after every operation. Revision ids are told
    /// apart by value, not by the created-node record, so it never decides
    /// which revisions belong to the plan.
    pub fn renumber_revisions(&self, part: &str) -> gostd::Result<()> {
        self.init_revisions(part)?;
        let k = plan::part_key(part);
        for r in self.core.created_in(part)? {
            let mut els = Vec::new();
            r.walk(&mut |n| {
                if is_revision(n, false) && !self.alloc.borrow().rev_done.contains(&n) {
                    els.push(n);
                }
                true
            });
            for n in els {
                self.alloc.borrow_mut().rev_done.insert(n);
                let q = id_attr(n);
                if q.is_empty() {
                    continue;
                }
                let v = n.attr(q).unwrap_or_default().into_owned();
                if self
                    .alloc
                    .borrow_mut()
                    .parts
                    .entry(k.clone())
                    .or_default()
                    .seen
                    .insert(v)
                {
                    continue;
                }
                let fresh = self.revision_id(part)?;
                self.core.set_created_attr(n, q, &fresh)?;
            }
        }
        Ok(())
    }

    /// paraIDSeed is the seed of an inserted paragraph's id: source | op
    /// index | slot, the integers little-endian. The plan's bytes are not part of
    /// it.
    pub(crate) fn para_id_seed(&self, op: i64, slot: u64) -> Vec<u8> {
        let mut b = Vec::with_capacity(50);
        b.extend_from_slice(&self.opt.source);
        b.push(b'|');
        b.extend_from_slice(&op.max(0).to_le_bytes()); // op indices are never negative
        b.push(b'|');
        b.extend_from_slice(&slot.to_le_bytes());
        b
    }

    /// paraIDAllocator returns an allocator over part with every valid
    /// paragraph id in it reserved, and, for the main document part, every id
    /// resolved at open (repairs not yet written included). For another story
    /// (a header or footer) the ids of the main document and of every other
    /// story are reserved too: read addresses those paragraphs by stored id
    /// across the stories, a body paragraph winning, so a new one there must
    /// share its id with none.
    pub(crate) fn para_id_allocator(&self, part: &str) -> gostd::Result<ParaIDAllocator> {
        let mut a = new_para_id_allocator();
        let parts = if plan::part_key(part) == plan::part_key(&self.doc) {
            vec![part.to_string()]
        } else {
            self.story_parts()?
        };
        for name in parts {
            let x = XML {
                doc: self.tree(&name)?,
            };
            for p in x.all_paragraphs() {
                if let Some(n) = attr(p, "paraId").and_then(|v| para_id_value(&v)) {
                    a.reserve(n);
                }
            }
        }
        let ids: Vec<String> = self.ids.borrow().values().map(|id| id.id.clone()).collect();
        for n in ids.iter().filter_map(|id| para_id_value(id)) {
            a.reserve(n);
        }
        Ok(a)
    }

    /// ParaIDs returns n fresh paragraph ids for paragraphs operation op
    /// inserts into part, content-derived as docxdriver's are: slot s is
    /// seeded by source | op | s (see paraIDSeed) and probes
    /// forward past every id in use. insert_paragraph takes slot 0 (first 0,
    /// n 1); a new table's cell paragraphs take slots 1..n in row-major order
    /// (first 1).
    pub fn para_ids(&self, part: &str, op: i64, first: u64, n: i64) -> gostd::Result<Vec<String>> {
        let mut a = self.para_id_allocator(part)?;
        (0..n.max(0) as u64)
            .map(|i| {
                Ok(format_para_id(
                    a.allocate(&self.para_id_seed(op, first.wrapping_add(i)))?,
                ))
            })
            .collect()
    }

    /// fixCreatedParaIDs gives every paragraph the plan created in the main
    /// document part (all, in document order) a fresh id when it has no valid
    /// id of its own or one an earlier paragraph holds: a copied paragraph
    /// keeps no duplicate of its original's identity. Pre-existing paragraphs
    /// are reserved first, so the original keeps its id wherever the copy
    /// lands. The seed is source | "created" | k for the k-th such
    /// paragraph.
    pub(crate) fn fix_created_para_ids(&self, all: &[Node]) -> gostd::Result<()> {
        let mut a = new_para_id_allocator();
        let reserve = |a: &mut ParaIDAllocator, p: Node| {
            attr(p, "paraId")
                .and_then(|v| para_id_value(&v))
                .is_some_and(|n| a.reserve(n))
        };
        let mut created = Vec::new();
        for &p in all {
            if self.core.created(p) {
                created.push(p);
                continue;
            }
            reserve(&mut a, p);
        }
        let mut k = 0u64;
        for p in created {
            if reserve(&mut a, p) {
                continue;
            }
            let seed = [&self.opt.source[..], b"|created|", &k.to_le_bytes()].concat();
            k += 1;
            let v = a.allocate(&seed)?;
            self.store_created_para_id(p, &format_para_id(v))?;
        }
        Ok(())
    }

    /// paragraph_id returns the id a plan addresses paragraph p of the main
    /// document part by. A paragraph the plan made that has none of its own
    /// (a cell a split left, a copy) gets a fresh one here.
    pub fn paragraph_id(&self, p: Node) -> gostd::Result<String> {
        if let Some(id) = self.para_id(p) {
            return Ok(id.id);
        }
        let reg = self.registry();
        if let Some(id) = attr(p, "paraId").map(|v| gostd::strings::to_upper(&v))
            && reg.paragraph(&id) == Some(p)
        {
            return Ok(id);
        }
        let seed = [&self.opt.source[..], b"|addressed|"].concat();
        let id = format_para_id(self.para_id_allocator(&self.doc)?.allocate(&seed)?);
        self.store_created_para_id(p, &id)?;
        reg.bind_paragraph(&id, p);
        Ok(id)
    }

    /// store_created_para_id writes id on p, a paragraph the plan made in the
    /// main document part, under the name its attribute has or w14:paraId.
    fn store_created_para_id(&self, p: Node, id: &str) -> gostd::Result<()> {
        let mut q = para_id_attr(p).to_string();
        if q.is_empty() {
            let w14 = w14();
            self.core
                .ensure_root_namespace(&self.doc, w14.prefix, w14.uris[0], true)?;
            q = format!("{}:paraId", w14.prefix);
        }
        self.core.set_created_attr(p, &q, id)
    }

    /// relatedParts returns the parts the main document part relates to by
    /// relationship type rel (internal targets that exist), in relationship
    /// order.
    pub(crate) fn related_parts(&self, rel: &str) -> gostd::Result<Vec<String>> {
        let rels = self.pkg.rels(&self.doc)?;
        let mut out = Vec::new();
        for r in rels.all() {
            if r.external() || !ooxml_ctypes::is(&r.type_, rel) {
                continue;
            }
            let Ok(name) = rels.target_part(&r) else {
                continue;
            };
            if self.pkg.has(&name) && !out.contains(&name) {
                out.push(name);
            }
        }
        Ok(out)
    }

    /// StoryParts returns the main document part followed by its headers,
    /// footers, footnotes, endnotes and comments parts, in that order of kind
    /// and relationship order within each (docxdriver's story_parts).
    pub fn story_parts(&self) -> gostd::Result<Vec<String>> {
        let mut out = vec![self.doc.clone()];
        for rel in [
            REL_HEADER,
            REL_FOOTER,
            REL_FOOTNOTES,
            REL_ENDNOTES,
            REL_COMMENTS,
        ] {
            for p in self.related_parts(rel)? {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }

    /// BookmarkID returns a fresh bookmark id, unique among the w:bookmarkStart
    /// ids of every story (docxdriver's next_bookmark_id): one more than the
    /// largest, or the smallest unused from 0 when that would pass the 32-bit
    /// signed range.
    pub fn bookmark_id(&self) -> gostd::Result<String> {
        let mut used = HashSet::new();
        let mut top: i64 = -1;
        for part in self.story_parts()? {
            self.tree(&part)?.node().walk(&mut |n| {
                if is_w(n, "bookmarkStart")
                    && let Ok(v) = parse_int(&attr_or(n, "id"), 10, 64)
                {
                    used.insert(v);
                    top = top.max(v);
                }
                true
            });
        }
        if top < i64::from(i32::MAX) {
            return Ok((top + 1).to_string());
        }
        let mut id = 0;
        while used.contains(&id) {
            id += 1;
        }
        Ok(id.to_string())
    }

    /// NumberingPart returns the main document's numbering part, and false
    /// when it has none.
    pub fn numbering_part(&self) -> gostd::Result<Option<String>> {
        Ok(self.related_parts(REL_NUMBERING)?.into_iter().next())
    }

    /// NumID returns a fresh w:numId for the numbering part: one more than the
    /// largest numId of its w:num definitions as the working tree stands
    /// (docxdriver's max_num + 1), 1 for a part with none, passing over the
    /// ids paragraphs and styles use without a definition (danglingIDs). The
    /// numbering part is an ordinary working tree; its ids are not cached
    /// across operations.
    pub fn num_id(&self, numbering: &str) -> gostd::Result<String> {
        Ok(self.num_ids(numbering)?.next_id().to_string())
    }

    /// AbstractNumID returns a fresh w:abstractNumId for the numbering part:
    /// one more than the largest of its w:abstractNum definitions, 1 for none
    /// (docxdriver's max_abstract + 1), passing over those a w:num names
    /// without a definition.
    pub fn abstract_num_id(&self, numbering: &str) -> gostd::Result<String> {
        Ok(self.abstract_num_ids(numbering)?.next_id().to_string())
    }

    /// RelID returns the id the next relationship from source will get:
    /// rId and one more than the largest rIdN in use (docxdriver's max_rid + 1,
    /// opc.Rels.NextID).
    pub fn rel_id(&self, source: &str) -> gostd::Result<String> {
        Ok(self.pkg.rels(source)?.next_id())
    }

    /// PartName returns the first part name dir/<stem><n><ext>, n from 1, that
    /// the package does not hold (docxdriver's chrome part naming:
    /// word/header3.xml after header1 and header2).
    pub fn part_name(&self, dir: &str, stem: &str, ext: &str) -> String {
        let dir = dir.strip_prefix('/').unwrap_or(dir);
        let mut n = 1;
        loop {
            let name = format!("/{}", path::join(&[dir, &format!("{stem}{n}{ext}")]));
            if !self.pkg.has(&name) {
                return name;
            }
            n += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    const DOC: &str = "/word/document.xml";
    const HDR: &str = "/word/header1.xml";

    /// open is the workspace of a document with a deletion 2 in its body and
    /// an insertion with the given id and a move range 9 in its header.
    fn open(id: &str) -> Rc<Workspace> {
        let ns = docx_model::NSW;
        let rels = "http://schemas.openxmlformats.org/package/2006/relationships";
        let members = [
            (
                "[Content_Types].xml",
                format!(
                    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{}"/><Override PartName="{DOC}" ContentType="{}"/><Override PartName="{HDR}" ContentType="{}"/></Types>"#,
                    ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS,
                    ooxml_ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN,
                    ooxml_ctypes::CT_WORDPROCESSINGML_HEADER
                ),
            ),
            (
                "_rels/.rels",
                format!(
                    r#"<Relationships xmlns="{rels}"><Relationship Id="rId1" Type="{}" Target="word/document.xml"/></Relationships>"#,
                    ooxml_ctypes::REL_OFFICE_DOCUMENT
                ),
            ),
            (
                "word/document.xml",
                format!(
                    r#"<w:document xmlns:w="{ns}"><w:body><w:p><w:del w:id="2" w:author="a"/></w:p></w:body></w:document>"#
                ),
            ),
            (
                "word/_rels/document.xml.rels",
                format!(
                    r#"<Relationships xmlns="{rels}"><Relationship Id="rId1" Type="{REL_HEADER}" Target="header1.xml"/></Relationships>"#
                ),
            ),
            (
                "word/header1.xml",
                format!(
                    r#"<w:hdr xmlns:w="{ns}"><w:p><w:ins w:id="{id}" w:author="a"/><w:moveFromRangeStart w:id="9" w:name="m"/></w:p></w:hdr>"#
                ),
            ),
        ]
        .map(|(name, body)| opc::ZipMember {
            name: name.to_string(),
            body,
        });
        let zip = opc::build_zip(&members).unwrap();
        let pkg = opc::open_bytes(&zip, opc::Limits::default()).unwrap();
        new(&pkg, Options::default()).unwrap()
    }

    // A document whose highest revision id leaves too few above it gets the
    // ids up to 2147483647, then the lowest ids no story holds. An id above
    // the limit is not counted.
    #[test]
    fn revision_ids_past_the_limit() {
        for (id, want) in [
            ("5", "10 11 12 13 14 15"),
            ("2147483645", "2147483646 2147483647 1 3 4 5"),
            ("2147483647", "1 3 4 5 6 7"),
            ("2147483648", "10 11 12 13 14 15"),
            ("18446744073709551614", "10 11 12 13 14 15"),
        ] {
            let w = open(id);
            let got: Vec<_> = [HDR, DOC, HDR, DOC, HDR, DOC]
                .iter()
                .map(|part| w.revision_id(part).unwrap())
                .collect();
            assert_eq!(got.join(" "), want, "above {id}");
        }
    }
}
