use crate::*;
use gostd::{errorf, fmt::q, path, strconv, strings};
use ooxml_tree::{Kind, Node};
use pptx_derive::{A16, P14, P15, PML, REL, is};
use pptx_ops_edit::slide_name;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// SlideDuplicate is slide.duplicate: copy the slide to a new slide part
/// (slideN, N one more than any slide part name in use or deleted by the
/// plan) placed right after it in the slide list and its section, or,
/// with To, immediately before or after To and in To's section. The copy
/// shares what other parts also use (the layout, the notes master, the
/// comment authors, other slides) and the media (pictures, audio, video),
/// as object.duplicate shares pictures; every other part only the slide
/// holds (its notes slide, comments, tags, charts with their workbooks,
/// embedded objects, diagrams, controls) is copied under a new name, so
/// that no two slides share it. Relationship ids and object ids are kept;
/// every a16:creationId and p14:creationId gets a new value from the
/// transaction's ids.Source. A relationship of the copied notes slide (or
/// any copied part but the slide) to the source slide that no attribute
/// uses (the notes slide's own back-reference) points at the copy; links
/// and actions that jump to a slide, the source included, keep their
/// target. Copied comments are renumbered after their author's lastIdx (or
/// the highest index the author uses in the deck, when that is larger),
/// which is raised. Custom shows do not list the copy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideDuplicate {
    pub slide: String,
    /// To is the slide to place the copy beside ("" for right after
    /// Slide); Position is "before" or "after" it.
    pub to: String,
    pub position: String,
    /// Alias is the slide alias the copy is bound to ("" for none).
    pub alias: String,
}

/// minSlideID and maxSlideID bound p:sldId@id: ST_SlideId.
const MIN_SLIDE_ID: i64 = 256;
pub(crate) const MAX_SLIDE_ID: i64 = 2147483647;

/// maxCommentIdx bounds p:cm@idx and p:cmAuthor@lastIdx: ST_Index is an
/// xsd:unsignedInt.
pub(crate) const MAX_COMMENT_IDX: i64 = 4294967295;

/// sharedRels are the relationship types whose targets a copy shares
/// even when only the slide holds them: media (as object.duplicate shares
/// pictures), slides a link jumps to, and custom XML data.
pub(crate) static SHARED_RELS: &[&str] = &[
    ooxml_ctypes::REL_IMAGE,
    ooxml_ctypes::REL_MEDIA,
    ooxml_ctypes::REL_AUDIO,
    ooxml_ctypes::REL_VIDEO,
    ooxml_ctypes::REL_HDPHOTO,
    ooxml_ctypes::REL_MODEL3D,
    ooxml_ctypes::REL_HYPERLINK,
    ooxml_ctypes::REL_SLIDE,
    ooxml_ctypes::REL_CUSTOM_XML,
];

impl Op for SlideDuplicate {
    /// Name implements Op.
    fn name(&self) -> String {
        "slide.duplicate".into()
    }

    /// apply copies the slide and places the copy.
    fn apply(&mut self, t: &Rc<Tx>) -> gostd::Result<()> {
        let part = t.slide_at("at", &self.slide)?;
        let (mut anchor, mut field, mut position) = (part.clone(), "at", "after");
        if !self.to.is_empty() {
            anchor = t.slide_at("to", &self.to)?;
            (field, position) = ("to", &self.position);
        }
        if let Err(err) = t.pkg.rels(&part) {
            let msg = "the slide's relationships cannot be read, so what it holds cannot be copied";
            return Err(slide_unreadable("at", msg, cli::explain(&err), err));
        }
        if let Err(err) = t.pkg.part(&part)?.tree() {
            return Err(slide_unreadable(
                "at",
                "the slide part is not well formed, so it cannot be copied",
                cli::explain(&err),
                err,
            ));
        }
        let pres = t.ws.presentation()?;
        let prels = t.pkg.rels(&pres)?;
        let h = t.ws.presentation_region()?;
        let root = h.elem(0);
        let entries = t.slide_entries(root, &prels);
        let src = entry_of(&entries, &part, "at")?;
        let at = entry_of(&entries, &anchor, field)?;
        let (secs, has_sections) = section_slides(root, &at.id);
        if has_sections && secs.len() != 1 {
            return Err(refuse(
                field,
                "",
                format!(
                    "the sections (p14:sectionLst) list {} {} times, not once; the tool does not choose the copy's section",
                    slide_name(&anchor),
                    secs.len()
                ),
            ));
        }
        let id = next_slide_id(root, "at")?;
        let Some(src_rel) = prels.get(&rel_attr(src.el)) else {
            return Err(errorf!(
                "the slide list entry of {} has no relationship",
                slide_name(&part)
            ));
        };
        let (owned, _) = t.held_by(&part, &pres)?;
        let copies = t.copy_set(&part, &owned)?;
        let names = t.new_names(&copies)?;
        let mut c = SlideCopyInner {
            t: t.clone(),
            slide: part.clone(),
            names,
            guids: BTreeMap::new(),
            creation: BTreeMap::new(),
            cm_authors: None,
            author_el: BTreeMap::new(),
            last_idx: BTreeMap::new(),
            raised: BTreeSet::new(),
        };
        c.authors(&copies, &prels)?;
        for p in &copies {
            c.copy_part(p)?;
        }
        c.raise_last_idx()?;
        let copied = c.names.remove(&opc::part_key(&part)).unwrap_or_default();
        t.ws.declare_part(&prels.name());
        let rid = prels.add(&src_rel.type_, &rel_target(&pres, &copied), false)?;
        let cw = h.workspace();
        let cp = cw.copy(src.el)?;
        let set = [
            node_attr(cp, "id", &id),
            node_attr(cp, &rel_attr_name(src.el), &rid),
        ];
        cw.insert(&pres, beside(at.el, position), cp, &set)?;
        if has_sections {
            let sc = cw.copy(secs[0])?;
            cw.insert(
                &pres,
                beside(secs[0], position),
                sc,
                &[node_attr(sc, "id", &id)],
            )?;
        }
        t.ws.slides_changed();
        t.slide_made(&copied)?;
        t.copy_stale_pictures(&[(slide_name(&part), slide_name(&copied))].into());
        t.bind_slide(&self.alias, &copied);
        Ok(())
    }
}

/// node_attr is an attribute to set on node when it is inserted.
fn node_attr(node: Node, name: &str, value: &str) -> ooxml_edit::NodeAttr {
    ooxml_edit::NodeAttr {
        node,
        name: name.into(),
        value: value.into(),
    }
}

/// beside is the position immediately before or after e.
pub(crate) fn beside(e: Node, position: &str) -> ooxml_edit::Position {
    if position == "before" {
        return ooxml_edit::before(e);
    }
    ooxml_edit::just_after(e)
}

/// relAttrName returns the qualified name of the r:id attribute of a
/// slide list entry, in the prefix the presentation part uses.
pub(crate) fn rel_attr_name(e: Node) -> String {
    e.attrs()
        .into_iter()
        .find(|a| {
            a.name
                .split_once(':')
                .is_some_and(|(_, local)| local == "id")
                && is_rel_attr(e, a)
        })
        .map_or_else(|| "r:id".into(), |a| a.name.into())
}

/// relAttr returns the relationship id a slide list entry names.
pub(crate) fn rel_attr(e: Node) -> String {
    pptx_derive::attr_ns(e, REL, "id").unwrap_or_default()
}

/// nextSlideID returns one more than the largest p:sldId@id of the slide
/// list and of the ids the sections list (256 for none). When only the
/// sections leave no id above theirs, it is the lowest one neither lists.
/// It refuses at field when the slide list holds the largest ST_SlideId.
pub(crate) fn next_slide_id(root: impl Into<Option<Node>>, field: &str) -> gostd::Result<String> {
    let root = root.into();
    let (mut highest, mut used) = (MIN_SLIDE_ID - 1, BTreeSet::new());
    if let Some(lst) = pptx_derive::child(root, PML, "sldIdLst") {
        for e in lst.elements_seq().filter(|e| is(*e, PML, "sldId")) {
            if let Ok(n) = slide_id_of(e) {
                highest = highest.max(n);
                used.insert(n);
            }
        }
    }
    if highest >= MAX_SLIDE_ID {
        return Err(refuse(
            field,
            "",
            format!(
                "the slide list uses id {highest}; no slide id above it is left (the largest is {MAX_SLIDE_ID})"
            ),
        ));
    }
    if let Some(root) = root {
        walk_section_ids(root, |id| {
            highest = highest.max(id);
            used.insert(id);
        });
    }
    let mut next = highest + 1;
    if next > MAX_SLIDE_ID {
        next = MIN_SLIDE_ID;
        while used.contains(&next) {
            next += 1;
        }
    }
    Ok(next.to_string())
}

/// slide_id_of reads the id of a slide list or section entry.
fn slide_id_of(e: Node) -> gostd::Result<i64> {
    strconv::parse_int(
        strings::trim_space(&e.attr("id").unwrap_or_default()),
        10,
        64,
    )
}

/// walkSectionIDs calls visit with each slide id the presentation's
/// sections list. An id a section lists for a slide that is
/// gone is not free: a new slide with it would be in that section too. A
/// value past ST_SlideId is no slide's id and does not count.
fn walk_section_ids(root: Node, mut visit: impl FnMut(i64)) {
    root.walk(&mut |n| {
        if is(n, P14, "sldId")
            && is(n.parent(), P14, "sldIdLst")
            && let Ok(id) = slide_id_of(n)
            && id <= MAX_SLIDE_ID
        {
            visit(id);
        }
        n.kind() == Kind::ElementNode
    });
}

impl Tx {
    /// copySet returns the parts the copy gets its own copy of, the slide
    /// first: the parts reached from the slide through internal
    /// relationships, among owned (the parts only the slide holds, heldBy),
    /// not through a relationship of a shared type (sharedRels), in the
    /// order first reached. A slide with modern comments is refused: their
    /// thread and slide markers are not renumbered.
    pub(crate) fn copy_set(&self, slide: &str, owned: &[String]) -> gostd::Result<Vec<String>> {
        let own: BTreeSet<String> = owned.iter().map(|p| opc::part_key(p)).collect();
        let mut out = vec![slide.to_string()];
        let mut seen = BTreeSet::from([opc::part_key(slide)]);
        let mut i = 0;
        while i < out.len() {
            let rels = self.pkg.rels(&out[i])?;
            i += 1;
            for r in rels.all() {
                if r.external() || SHARED_RELS.iter().any(|s| ooxml_ctypes::is(&r.type_, s)) {
                    continue;
                }
                let Ok(tp) = rels.target_part(&r) else {
                    continue;
                };
                if !self.pkg.has(&tp) {
                    continue;
                }
                let k = opc::part_key(&tp);
                if !own.contains(&k) || seen.contains(&k) {
                    continue;
                }
                if ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_COMMENTS)
                    && !self.legacy_comments(&tp)
                {
                    return Err(refuse(
                        "at",
                        "",
                        format!(
                            "{} has modern comments ({tp}); the tool does not copy them",
                            slide_name(slide)
                        ),
                    ));
                }
                seen.insert(k);
                out.push(tp);
            }
        }
        Ok(out)
    }

    /// legacyComments reports whether part is a PresentationML comments
    /// part (p:cmLst), by its content type.
    pub(crate) fn legacy_comments(&self, part: &str) -> bool {
        self.pkg
            .part(part)
            .and_then(|pt| pt.content_type())
            .is_ok_and(|ct| ct == ooxml_ctypes::CT_PRESENTATIONML_COMMENTS)
    }

    /// commentIndexes returns the highest index (p:cm@idx) each author uses
    /// in the legacy comments of the deck, by authorId, read once per plan: a
    /// copy raises its authors' lastIdx past the indexes it gives. A comments
    /// part that cannot be read and an index that is no ST_Index are passed
    /// over.
    pub(crate) fn comment_indexes(&self) -> BTreeMap<String, i64> {
        if let Some(known) = &*self.comment_idx.borrow() {
            return known.clone();
        }
        let mut out: BTreeMap<String, i64> = BTreeMap::new();
        for name in self.pkg.names() {
            if !self.legacy_comments(&name) {
                continue;
            }
            let Ok(data) = self.pkg.part(&name).and_then(|pt| pt.text()) else {
                continue;
            };
            let mut used = Vec::new();
            let read = rewrite_attrs(&data, None, &mut |space, n| {
                if n.local() == "cm" && PML.contains(&space) {
                    let idx = n.attr("idx").unwrap_or_default();
                    if let Ok(i) = strconv::atoi(strings::trim_space(&idx))
                        && i <= MAX_COMMENT_IDX
                    {
                        used.push((n.attr("authorId").unwrap_or_default().into_owned(), i));
                    }
                }
                None
            });
            if read.is_err() {
                continue;
            }
            for (author, i) in used {
                let top = out.entry(author).or_default();
                *top = i.max(*top);
            }
        }
        self.comment_idx.replace(Some(out.clone()));
        out
    }

    /// newNames returns a new part name for each part to copy, by PartKey:
    /// the same folder and stem with the next free number (slide3.xml
    /// becomes slideN.xml, Microsoft_Excel_Worksheet.xlsx
    /// Microsoft_Excel_Worksheet1.xlsx), N one more than the largest in use
    /// by a part, by a relationship target (a dangling one must not come to
    /// point at a new part) or by a part the plan deleted, and no slide's
    /// file name in any folder (slideFiles).
    pub(crate) fn new_names(&self, parts: &[String]) -> gostd::Result<BTreeMap<String, String>> {
        let mut index = self.names_in_use.borrow_mut();
        let gone = self.pkg.names_gone();
        // While no name went out of use, the index lacks only the parts
        // added since: every new relationship targets a part of the package.
        let used = match &mut *index {
            Some(used) if used.gone == gone => used,
            index => {
                let mut used = NamesInUse {
                    gone,
                    ..Default::default()
                };
                self.rel_targets()?.iter().for_each(|n| used.note(n));
                self.retired.borrow().values().for_each(|n| used.note(n));
                index.insert(used)
            }
        };
        let (added, members) = self.pkg.names_from(used.members);
        added.iter().for_each(|n| used.note(n));
        used.members = members;
        let slides = self.slide_files();
        let mut out = BTreeMap::new();
        for p in parts {
            out.insert(opc::part_key(p), used.next(p, &slides));
        }
        Ok(out)
    }

    /// slideFiles returns the file names, lower case, of the presentation's
    /// slides and of the parts the plan deleted, whatever their folder: a
    /// slide's address is its file name alone, so no new slide takes one.
    pub(crate) fn slide_files(&self) -> BTreeSet<String> {
        let slides = self.ws.slides().unwrap_or_default();
        let retired = self.retired.borrow();
        (slides.iter().chain(retired.values()))
            .map(|n| ascii::lower(path::base(n)))
            .collect()
    }
}

/// NamesInUse indexes the part names a new part may not take, so that a plan
/// that adds many slides does not read every name again for each.
#[derive(Debug, Default)]
pub(crate) struct NamesInUse {
    /// gone is the package's names_gone the index was made at.
    gone: u64,
    /// members is how many of the package's members it has noted.
    members: usize,
    /// taken are the names, by PartKey.
    taken: BTreeSet<String>,
    /// highest is the largest number in use by folder, stem and extension
    /// (the key numbered gives).
    highest: BTreeMap<String, i64>,
}

impl NamesInUse {
    /// note takes name.
    fn note(&mut self, name: &str) {
        self.taken.insert(opc::part_key(name));
        let (k, n) = numbered(name);
        let top = self.highest.entry(k).or_default();
        *top = n.max(*top);
    }

    /// next takes and returns the name with the next free number for a part
    /// named like name. It is itself noted: its key is taken, and its number
    /// is the highest already. It is no file name of slides (slide_files).
    fn next(&mut self, name: &str, slides: &BTreeSet<String>) -> String {
        let (dir, stem, ext) = split_numbered(name);
        let n = self.highest.entry(numbered(name).0).or_default();
        loop {
            *n += 1;
            let name = format!("{dir}{stem}{n}{ext}");
            if !slides.contains(&ascii::lower(path::base(&name)))
                && self.taken.insert(opc::part_key(&name))
            {
                return name;
            }
        }
    }
}

/// splitNumbered splits a part name into its folder (with the slash),
/// the stem of its file name before any trailing digits, and its
/// extension (with the dot).
pub(crate) fn split_numbered(name: &str) -> (&str, &str, &str) {
    let (dir, file) = path::split(name);
    let ext = path::ext(file);
    let stem = file.strip_suffix(ext).unwrap_or(file);
    (dir, strings::trim_right(stem, "0123456789"), ext)
}

/// numbered returns the case-blind key of a part name's folder, stem and
/// extension, and the number its file name carries before the extension
/// (0 for none, or one too large to read).
pub(crate) fn numbered(name: &str) -> (String, i64) {
    let (dir, stem, ext) = split_numbered(name);
    let file = path::split(name).1;
    let digits = file.strip_prefix(stem).unwrap_or(file);
    let digits = digits.strip_suffix(ext).unwrap_or(digits);
    let n = strconv::atoi(digits)
        .ok()
        .filter(|n| (0..=1 << 30).contains(n))
        .unwrap_or(0);
    (
        format!(
            "{}|{}",
            ascii::lower(&format!("{dir}{stem}")),
            ascii::lower(ext)
        ),
        n,
    )
}

/// slideCopy is one slide.duplicate's copying state: the new names, the
/// new creation ids by original value, and the comment renumbering.
///
/// (Go: `slideCopy`)
#[derive(Clone)]
pub(crate) struct SlideCopyInner {
    pub(crate) t: Rc<Tx>,
    pub(crate) slide: String,
    /// new part name by PartKey of the original
    pub(crate) names: BTreeMap<String, String>,
    /// guids and creation are the new a16:creationId and p14:creationId
    /// values by original value, one per distinct original.
    pub(crate) guids: BTreeMap<String, String>,
    pub(crate) creation: BTreeMap<String, String>,
    /// cmAuthors is the comment authors region, its p:cmAuthor elements
    /// by id and the last index each uses, when comments are copied.
    pub(crate) cm_authors: Option<Rc<ooxml_edit::Handle>>,
    pub(crate) author_el: BTreeMap<String, Node>,
    pub(crate) last_idx: BTreeMap<String, i64>,
    pub(crate) raised: BTreeSet<String>,
}

impl SlideCopyInner {
    /// authors opens the comment authors part when the copy includes
    /// comments, reading each author's lastIdx, raised in memory to the highest
    /// index the author's comments use (commentIndexes). It refuses when the
    /// presentation has none, or an author has no readable lastIdx.
    pub(crate) fn authors(&mut self, copies: &[String], prels: &opc::Rels) -> gostd::Result<()> {
        if !copies.iter().any(|p| self.t.legacy_comments(p)) {
            return Ok(());
        }
        let name = prels
            .all()
            .iter()
            .filter(|r| {
                !r.external() && ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_COMMENT_AUTHORS)
            })
            .find_map(|r| prels.target_part(r).ok().filter(|tp| self.t.pkg.has(tp)));
        let Some(name) = name else {
            return Err(refuse(
                "at",
                "",
                format!(
                    "{} has comments, but the presentation has no comment authors part to number their copies by",
                    slide_name(&self.slide)
                ),
            ));
        };
        let h = (self.t.ws.part_region(&name)).map_err(|err| {
            refuse(
                "at",
                "",
                format!("the comment authors part {name} cannot be read: {err}"),
            )
        })?;
        let used = self.t.comment_indexes();
        for e in h.elem(0).elements_seq().filter(|e| is(*e, PML, "cmAuthor")) {
            let id = e.attr("id").unwrap_or_default();
            let last = e.attr("lastIdx").unwrap_or_default();
            let Some(n) = strconv::atoi(&last).ok().filter(|n| *n >= 0) else {
                return Err(refuse(
                    "at",
                    "",
                    format!(
                        "comment author {id} has no readable lastIdx ({}) to number copied comments after",
                        q(&last)
                    ),
                ));
            };
            self.author_el.insert(id.to_string(), e);
            let n = n.max(used.get(&*id).copied().unwrap_or(0));
            self.last_idx
                .insert(id.into_owned(), n.min(MAX_COMMENT_IDX));
        }
        self.cm_authors = Some(h);
        Ok(())
    }

    /// raiseLastIdx writes the lastIdx of every author whose comments were
    /// copied, refusing one past ST_Index.
    pub(crate) fn raise_last_idx(&self) -> gostd::Result<()> {
        let Some(authors) = &self.cm_authors else {
            return Ok(());
        };
        for id in &self.raised {
            if self.last_idx[id] > MAX_COMMENT_IDX {
                return Err(refuse(
                    "at",
                    "",
                    format!(
                        "comment author {id} has no index left for the copied comments (the largest is {MAX_COMMENT_IDX})"
                    ),
                ));
            }
            authors.set_node_attr(
                self.author_el.get(id).copied(),
                "lastIdx",
                &self.last_idx[id].to_string(),
            )?;
        }
        Ok(())
    }

    /// copyPart adds the copy of part src under its new name, its XML with
    /// new creation ids (and, for comments, new indexes), and the copy of
    /// its relationships with targets moved to the copies.
    pub(crate) fn copy_part(&mut self, src: &str) -> gostd::Result<()> {
        let t = self.t.clone();
        let pt = t.pkg.part(src)?;
        let xml = t.pkg.is_xml(src);
        let mut data = if xml { pt.text()? } else { pt.bytes()? };
        let ct = pt.content_type()?;
        let mut used = BTreeSet::new();
        if xml {
            match self.rewrite(src, &data, &mut used) {
                Ok(out) => data = out.into_bytes(),
                Err(err)
                    if t.legacy_comments(src)
                        || opc::part_key(src) == opc::part_key(&self.slide) =>
                {
                    return Err(refuse(
                        "at",
                        "",
                        format!("{src} cannot be read to copy it: {err}"),
                    ));
                }
                Err(err) => {
                    // A part the slide holds that is not well formed cannot be
                    // copied: a second copy of the defect would be the tool's
                    // (contract section 10), so the operation refuses.
                    let err = pt.tree().err().unwrap_or(err);
                    let msg = "the slide holds a part that cannot be read, so it cannot be copied";
                    return Err(slide_unreadable("at", msg, cli::explain(&err), err));
                }
            }
        }
        let name = self
            .names
            .get(&opc::part_key(src))
            .cloned()
            .unwrap_or_default();
        t.ws.declare_part(opc::CONTENT_TYPES_NAME);
        t.pkg.add_part(&name, &data, &ct)?;
        t.ws.declare_part(&name);
        if !t.pkg.has(&opc::rels_name(src)) {
            return Ok(());
        }
        self.copy_rels(src, &name, &used)
    }

    /// copyRels adds the relationships part of the copy name of src: src's
    /// relationships with their ids, each internal one to a copied part
    /// retargeted to the copy, and one to the source slide from a part other
    /// than the slide that no attribute uses (used) to the copied slide.
    pub(crate) fn copy_rels(
        &self,
        src: &str,
        name: &str,
        used: &BTreeSet<String>,
    ) -> gostd::Result<()> {
        let t = &self.t;
        let rels = t.pkg.rels(src)?;
        let slide_key = opc::part_key(&self.slide);
        let mut retarget = BTreeMap::new();
        for r in rels.all() {
            if r.external() {
                continue;
            }
            let Ok(tp) = rels.target_part(&r) else {
                continue;
            };
            let k = opc::part_key(&tp);
            if k == slide_key && (opc::part_key(src) == slide_key || used.contains(&r.id)) {
                continue; // a link to the source slide keeps jumping there
            }
            let Some(to) = self.names.get(&k).filter(|to| !to.is_empty()) else {
                continue;
            };
            let mut v = if r.target.starts_with('/') {
                to.clone()
            } else {
                rel_target(name, to)
            };
            if let Some(i) = r.target.find(['#', '?']) {
                v += &r.target[i..];
            }
            retarget.insert(r.id, v);
        }
        let rpt = t.pkg.part(&rels.name())?;
        let data = rpt.text()?;
        let ct = rpt.content_type()?;
        let out = rewrite_attrs(&data, None, &mut |_, n| {
            if n.local() != "Relationship" {
                return None;
            }
            let v = retarget.get(&*n.attr("Id").unwrap_or_default())?;
            Some(AttrValue {
                name: "Target",
                value: v.clone(),
            })
        })?;
        let rn = opc::rels_name(name);
        t.pkg.add_part(&rn, out.as_bytes(), &ct)?;
        t.ws.declare_part(&rn);
        Ok(())
    }

    /// rewrite returns the XML of a copied part with every a16:creationId
    /// and p14:creationId given a new value and, in a comments part, every
    /// comment renumbered after its author's lastIdx (replies' p15:parentCm
    /// following), recording in used every attribute value the part holds.
    pub(crate) fn rewrite(
        &mut self,
        src: &str,
        data: &[u8],
        used: &mut BTreeSet<String>,
    ) -> gostd::Result<String> {
        let renum = match self.cm_authors {
            Some(_) if self.t.legacy_comments(src) => Some(self.renumber(src, data)?),
            _ => None,
        };
        let mut next: BTreeMap<String, usize> = BTreeMap::new();
        // The k-th comment of an author with index idx is renumbered in
        // document order; a reply names its parent by author and old index.
        let mut parent: BTreeMap<(String, String), i64> = BTreeMap::new();
        let ids = self.t.ids();
        let (guids, creation) = (&mut self.guids, &mut self.creation);
        rewrite_attrs(data, Some(used), &mut |space, n| {
            let attr = |name| n.attr(name).unwrap_or_default().into_owned();
            let value = |name, value| Some(AttrValue { name, value });
            if n.local() == "creationId" && A16.contains(&space) {
                return value(
                    "id",
                    guids
                        .entry(attr("id"))
                        .or_insert_with(|| ids.guid())
                        .clone(),
                );
            }
            if n.local() == "creationId" && P14.contains(&space) {
                return value(
                    "val",
                    creation
                        .entry(attr("val"))
                        .or_insert_with(|| creation_value(&ids.guid()))
                        .clone(),
                );
            }
            let renum = renum.as_ref()?;
            if n.local() == "cm" && PML.contains(&space) {
                let a = attr("authorId");
                let k = next.entry(a.clone()).or_default();
                let idx = *renum.get(&a)?.get(*k)?;
                *k += 1;
                parent.entry((a, attr("idx"))).or_insert(idx);
                return value("idx", idx.to_string());
            }
            if n.local() == "parentCm" && P15.contains(&space) {
                return value(
                    "idx",
                    parent.get(&(attr("authorId"), attr("idx")))?.to_string(),
                );
            }
            None
        })
    }

    /// renumber assigns each comment of a comments part, by author in
    /// document order, the next index after its author's last (lastIdx),
    /// raising it. It refuses a comment whose author the comment authors do not
    /// list.
    pub(crate) fn renumber(
        &mut self,
        src: &str,
        data: &[u8],
    ) -> gostd::Result<BTreeMap<String, Vec<i64>>> {
        let mut out: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut missing = String::new();
        rewrite_attrs(data, None, &mut |space, n| {
            if n.local() != "cm" || !PML.contains(&space) {
                return None;
            }
            let a = n.attr("authorId").unwrap_or_default().into_owned();
            let Some(last) = self.last_idx.get_mut(&a) else {
                missing = a;
                return None;
            };
            *last = last.wrapping_add(1);
            out.entry(a.clone()).or_default().push(*last);
            self.raised.insert(a);
            None
        })?;
        if !missing.is_empty() {
            return Err(refuse(
                "at",
                "",
                format!(
                    "a comment of {src} names author {}, which the comment authors do not list",
                    q(&missing)
                ),
            ));
        }
        Ok(out)
    }
}

/// creationValue turns a GUID into a p14:creationId value: an unsigned
/// 32-bit number from its first eight hex digits, never 0.
pub(crate) fn creation_value(guid: &str) -> String {
    let digits = guid.strip_prefix('{').unwrap_or(guid);
    let n = strconv::parse_uint(digits.get(..8).unwrap_or_default(), 16, 32).unwrap_or(0);
    n.max(1).to_string()
}

/// attrValue is an attribute value to write on an element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AttrValue {
    pub(crate) name: &'static str,
    pub(crate) value: String,
}

/// AttrPick picks the attribute to rewrite on an element, given its
/// namespace.
pub(crate) type AttrPick<'a> = &'a mut dyn FnMut(&str, Node) -> Option<AttrValue>;

/// attrRewriter is the tree.Visitor of rewriteAttrs.
pub(crate) struct AttrRewriter<'a> {
    pub(crate) src: &'a [u8],
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) used: Option<&'a mut BTreeSet<String>>,
    pub(crate) pick: AttrPick<'a>,
    pub(crate) edits: Vec<ooxml_xmlscan::Edit>,
}

impl ooxml_tree::Visitor for AttrRewriter<'_> {
    /// Start records the element's namespaces and attribute values, and the
    /// edits pick asks for on its existing attributes.
    fn start(&mut self, n: Node) -> gostd::Result<()> {
        self.ns.push(n);
        if let Some(used) = &mut self.used {
            used.extend(n.attrs_seq().map(|(_, v)| v.into_owned()));
        }
        if let Some(a) = (self.pick)(self.ns.space(n), n)
            && let Some((start, end)) = n.attr_span(a.name)
        {
            let text =
                ooxml_xmlscan::escape_attr(&a.value, self.src[start as usize - 1]).into_owned();
            self.edits.push(ooxml_xmlscan::Edit { start, end, text });
        }
        Ok(())
    }

    /// End drops the element's namespaces.
    fn end(&mut self, _n: Node) -> gostd::Result<()> {
        self.ns.pop();
        Ok(())
    }

    /// Leaf ignores text and other leaves.
    fn leaf(&mut self, _n: Node) -> gostd::Result<()> {
        Ok(())
    }
}

/// rewriteAttrs scans the XML src and returns it with the values of the
/// attributes pick names, per element (given the element's namespace),
/// replaced; bytes outside them are copied. When used is not nil it
/// receives every attribute value of the document.
pub(crate) fn rewrite_attrs(
    src: &[u8],
    used: Option<&mut BTreeSet<String>>,
    pick: AttrPick<'_>,
) -> gostd::Result<String> {
    let mut r = AttrRewriter {
        src,
        ns: Default::default(),
        used,
        pick,
        edits: Vec::new(),
    };
    ooxml_tree::scan(src, &mut r)?;
    let mut edits = r.edits;
    // What Scan accepts is UTF-8.
    let src = std::str::from_utf8(src).map_err(|e| errorf!("{e}"))?;
    ooxml_xmlscan::apply(src, &mut edits)
}

impl Tx {
    /// slide_made records the slide part the plan made, as it is now.
    pub(crate) fn slide_made(&self, part: &str) -> gostd::Result<()> {
        let bytes = self.pkg.part(part)?.bytes()?;
        self.created_bytes.borrow_mut().insert(part.into(), bytes);
        self.created_slides.borrow_mut().push(slide_name(part));
        Ok(())
    }

    /// created_bytes returns the parts of the slides the plan made, by name,
    /// as each was when it was made.
    pub fn created_bytes(&self) -> BTreeMap<String, Vec<u8>> {
        self.created_bytes.take()
    }

    /// CreatedSlides returns the addresses of the slides slide.duplicate made
    /// so far, in the order made.
    pub fn created_slides(&self) -> Vec<String> {
        self.created_slides.borrow().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_split_off_part_names() {
        for (name, key, n) in [
            ("/ppt/slides/slide12.xml", "/ppt/slides/slide|.xml", 12),
            (
                "/ppt/embeddings/Microsoft_Excel_Worksheet.xlsx",
                "/ppt/embeddings/microsoft_excel_worksheet|.xlsx",
                0,
            ),
            ("/a/x99999999999.bin", "/a/x|.bin", 0),
            ("/a/x1073741825.bin", "/a/x|.bin", 0),
            ("/a/7", "/a/|", 7),
        ] {
            assert_eq!(numbered(name), (key.into(), n), "{name}");
        }
    }

    #[test]
    fn creation_values_are_never_zero() {
        assert_eq!(
            creation_value("{0000000A-2FA1-4D3B-A3A4-6A1F4E0C9A11}"),
            "10"
        );
        assert_eq!(
            creation_value("{00000000-2FA1-4D3B-A3A4-6A1F4E0C9A11}"),
            "1"
        );
        assert_eq!(
            creation_value("{FFFFFFFF-2FA1-4D3B-A3A4-6A1F4E0C9A11}"),
            "4294967295"
        );
    }

    #[test]
    fn rewriting_keeps_the_quote_and_every_other_byte() {
        let src = "<a xmlns='u' x = 'old'><b x=\"é\"/>\n</a>";
        let mut used = BTreeSet::new();
        let out = rewrite_attrs(src.as_bytes(), Some(&mut used), &mut |space, n| {
            assert_eq!(space, "u");
            (n.local() == "a").then(|| AttrValue {
                name: "x",
                value: "it's \"new\"".into(),
            })
        });
        let out = out.unwrap();
        assert!(
            out.starts_with("<a xmlns='u' x = 'it&")
                && out.ends_with("\"new\"'><b x=\"é\"/>\n</a>"),
            "{out}"
        );
        assert!(used.contains("old") && used.contains("é"));
    }
}
