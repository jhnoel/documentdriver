use crate::*;
use docx_model::is_w;
use docx_view::Rendered;
use gostd::fmt::v_strs;
use ooxml_tree::{Document, Kind, Node};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

// The narrowed comparison (ruling C-batch3-10). changed stays judged by
// what read shows (paragraphsByID), but only paragraphs whose read can
// have changed are rendered, on each side, from a render of chosen
// blocks (view.RenderAgentBlocks). A paragraph's read is a function of
// its own bytes, the shared parts the renderer reads and its context in
// the body. The context the renderer takes from other paragraphs, found
// in internal/docx/view, and the rule that covers each:
//
//   - the blocks next to it (list grouping, the start tags of the list
//     item and list read shows with a paragraph): a block whose
//     neighbour changed counts as changed (blockFacts' keys are compared
//     with their neighbours');
//   - list membership and labels (model.Numbering ListInfo and
//     ListMarkers, counted forward through the body): when a changed
//     block holds a numbered paragraph on either side, every numbered
//     paragraph from the first changed block on is a candidate, and a
//     candidate in a run of numbered blocks brings the whole run, as the
//     render groups it into one list (widenToLists);
//   - repeated paragraph ids ("~n", counted in document order): a block's
//     key holds its addresses, so a block whose paragraph's number moved
//     counts as changed;
//   - revision numbers (view.RevisionNumbers: a revision whose w:id an
//     earlier one holds is numbered "id~k" across the body, headers,
//     footers and notes): a changed block that holds an insertion,
//     deletion or property change takes the full comparison when a
//     revision id repeats on either side (view.RevisionIDsRepeat); with
//     none repeating every revision shows its stored id;
//   - moves and custom XML revisions (range markers that span
//     paragraphs), cell revisions, note labels and note bodies (counted
//     across the body; a paragraph's read holds its notes' reads), and
//     section breaks (which headers and footers a section shows, and the
//     sections' own reads): a changed block that holds one of them, or a
//     render of candidates that shows a note reference, takes the full
//     comparison;
//   - text boxes (list labels counted across them): a changed block that
//     holds one takes the full comparison;
//   - table numbers (data-table, tablePositions): they are on table, row
//     and cell elements, never in a paragraph's read;
//   - complex fields (fieldInstructions) and comment ranges: read per
//     paragraph group, which in the markup view is the paragraph;
//   - the shared parts (styles, numbering, settings, theme, fonts,
//     relationships, media, headers, footers, notes, comments): any part
//     but the main document part in the write set takes the full
//     comparison, as does any change outside the body's blocks (the
//     document's root, the body's own markup, content control wrappers,
//     the body-level section), and a header, footer or note paragraph
//     address that is not on both sides.
//
// Anything else takes the full comparison. The tests run both on every
// plan (Options.crossCheck) and fail when they differ.

/// docFacts is what the narrowed comparison needs of one document, read
/// without rendering it and without keeping its tree: its addresses, its
/// body blocks and the hash of everything outside them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DocFacts {
    /// order are the addresses paragraphsByID compares, in its order; has
    /// holds them.
    pub(crate) order: Vec<String>,
    pub(crate) has: HashSet<String>,
    /// blocks are the body's top-level blocks (view.BodyBlocks), in order.
    pub(crate) blocks: Vec<BlockFact>,
    /// stories are the header, footer and note paragraph addresses.
    pub(crate) stories: HashSet<String>,
    /// skeleton is the hash of the main part outside its blocks.
    pub(crate) skeleton: Sum,
    /// namespaces are the root's namespace declarations (rootNamespaces).
    pub(crate) namespaces: BTreeMap<String, String>,
}

/// blockFact is one top-level body block: the hash of its addresses and
/// bytes (paraIds left out), the addresses of the paragraphs in it, which
/// of those are numbered (list members), whether it holds a revision
/// (kindRevision), and whether it is local: it holds no element of
/// kindShared.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BlockFact {
    pub(crate) key: Sum,
    pub(crate) addrs: Vec<String>,
    pub(crate) numbered: Vec<String>,
    /// a paragraph block whose paragraph is numbered: one the render groups into a list
    pub(crate) list: bool,
    pub(crate) local: bool,
    pub(crate) revision: bool,
}

/// readFacts reads d's docFacts.
pub(crate) fn read_facts(d: &Rc<docx_model::Document>) -> DocFacts {
    let index = d.para_ids();
    let paras = d.xml.shown_paragraphs();
    let mut f = DocFacts::default();
    for id in paras.iter().filter_map(|p| index.ids.get(p)) {
        if f.has.insert(id.id.clone()) {
            f.order.push(id.id.clone());
        }
    }
    for p in docx_view::story_paragraphs(d) {
        if p.comment {
            continue;
        }
        f.stories.insert(p.id.clone());
        if f.has.insert(p.id.clone()) {
            f.order.push(p.id);
        }
    }
    let lists = d.numbering().list_info(d.scope(), docx_model::View::All);
    let blocks = docx_view::body_blocks(d);
    let at: HashMap<Node, usize> = blocks.iter().enumerate().map(|(i, b)| (*b, i)).collect();
    f.blocks = blocks
        .iter()
        .map(|b| BlockFact {
            local: true,
            list: lists.contains_key(b) && is_w(*b, "p"),
            ..Default::default()
        })
        .collect();
    for p in &paras {
        let Some(id) = index.ids.get(p) else { continue };
        if let Some(i) = std::iter::successors(Some(*p), |a| a.parent()).find_map(|a| at.get(&a)) {
            f.blocks[*i].addrs.push(id.id.clone());
            if lists.contains_key(p) {
                f.blocks[*i].numbered.push(id.id.clone());
            }
        }
    }
    for (bf, b) in f.blocks.iter_mut().zip(&blocks) {
        let mut h = ReadHash::new();
        for a in &bf.addrs {
            h.write(a.as_bytes());
            h.write(&[0]);
        }
        write_xml_text(
            &mut h,
            &node_text(d.xml.doc, *b),
            &mut |local| match local_kind(local) {
                ElementKind::Revision => bf.revision = true,
                ElementKind::Shared => bf.local = false,
                ElementKind::Local => {}
            },
        );
        bf.key = h.sum();
    }
    f.skeleton = skeleton_hash(d, &at);
    f.namespaces = root_namespaces(d);
    f
}

/// nodeText is element n's text as d holds it: its span of the bytes d
/// was parsed from when n is unchanged since, else its serialisation.
pub(crate) fn node_text(d: Document, n: Node) -> Cow<'static, str> {
    if let Some((s, e)) = n.span_in(d).filter(|_| !n.modified())
        && let Some(text) = d.original_string().get(s as usize..e as usize)
    {
        return text.into();
    }
    String::from_utf8_lossy(&n.bytes()).into_owned().into()
}

/// elementKind is what an element of a body block, by its local name, is
/// to the reads of other paragraphs (localKind).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum ElementKind {
    /// Local elements leave other paragraphs' reads alone.
    Local,
    /// Revision elements (an insertion or deletion, a property
    /// change) show under their stored id unless a revision id repeats in
    /// the document, when they are numbered across it.
    Revision,
    /// Shared elements reach other paragraphs' reads: a move or a
    /// custom XML revision and its range markers, a cell revision, a note
    /// reference, a section break.
    Shared,
}

/// localKind classifies an element of a body block by its local name, in
/// any namespace, which errs on the side of the full comparison.
pub(crate) fn local_kind(local: &str) -> ElementKind {
    const SHARED: [&str; 7] = [
        "moveFrom",
        "moveTo",
        "cellIns",
        "cellDel",
        "customXmlIns",
        "customXmlDel",
        "customXmlMove",
    ];
    if matches!(local, "ins" | "del") || local.ends_with("Change") {
        return ElementKind::Revision;
    }
    if matches!(
        local,
        "cellMerge" | "footnoteReference" | "endnoteReference" | "sectPr" | "txbxContent"
    ) || SHARED.iter().any(|p| local.starts_with(p))
    {
        return ElementKind::Shared;
    }
    ElementKind::Local
}

/// skeletonHash is the hash of d's main part outside the blocks in
/// inBlock: every start and end tag, and every other node but white
/// space, of what a render reads around its blocks (the body, content
/// control and alternate content wrappers, the body's section). Where the
/// blocks stand among them is left out: an inserted or deleted block
/// changes the blocks, not the skeleton. White space between blocks never
/// renders. Of the root, its name and attributes count but not its
/// namespace declarations or mc:Ignorable, which no render reads; they
/// are rootNamespaces. It walks only the tree the tokenizer built, so its
/// depth is bounded (tree.MaxDepth).
pub(crate) fn skeleton_hash(d: &docx_model::Document, in_block: &HashMap<Node, usize>) -> Sum {
    fn walk(h: &mut ReadHash, n: Node, in_block: &HashMap<Node, usize>) {
        if in_block.contains_key(&n) {
            return;
        }
        match n.kind() {
            Kind::ElementNode => {
                h.write(&n.start_tag());
                for c in n.children_seq() {
                    walk(h, c, in_block);
                }
                h.write(&n.end_tag());
            }
            Kind::TextNode if gostd::strings::trim_space(n.raw_string()).is_empty() => {}
            _ => h.write(n.raw_string().as_bytes()),
        }
    }
    let mut h = ReadHash::new();
    if let Some(r) = d.xml.root() {
        h.write(r.name().as_bytes());
        for (name, v) in r.attrs_seq() {
            if name == "xmlns" || name.starts_with("xmlns:") || name.ends_with(":Ignorable") {
                continue;
            }
            h.write(format!("\0{name}={v}").as_bytes());
        }
        for c in r.children_seq() {
            walk(&mut h, c, in_block);
        }
    }
    h.sum()
}

/// rootNamespaces returns the namespace declarations of d's root, by
/// prefix ("" for the default namespace).
pub(crate) fn root_namespaces(d: &docx_model::Document) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(r) = d.xml.root() {
        r.declarations(&mut |prefix, uri| {
            out.insert(prefix.to_string(), uri.to_string());
        });
    }
    out
}

/// narrowOK reports whether the narrowed comparison may judge the plan
/// whose write set is changed: only out's main document part changed, and
/// nothing of it outside its blocks.
pub(crate) fn narrow_ok(
    changed: &[String],
    out: &docx_model::Document,
    before: &DocFacts,
    after: &DocFacts,
) -> bool {
    let main = plan::part_key(&out.pkg.document_part_name());
    if changed.iter().any(|name| plan::part_key(name) != main) || before.skeleton != after.skeleton
    {
        return false;
    }
    // A declaration may be added (a paragraph id adds w14), never taken
    // away or bound to another namespace: the parts parse namespace well
    // formed, so no element of the input changes its namespace.
    if before
        .namespaces
        .iter()
        .any(|(prefix, uri)| after.namespaces.get(prefix) != Some(uri))
    {
        return false;
    }
    before.stories == after.stories
}

/// candidates returns the addresses whose read can differ between before
/// and after (the rules at the top of this file), and false when the
/// change is not provably local. An address not in it is unchanged.
/// revisions is set when a changed block holds a revision: the change is
/// local only when no revision id repeats on either side
/// (view.RevisionIDsRepeat).
pub(crate) fn candidates(before: &DocFacts, after: &DocFacts) -> Option<(HashSet<String>, bool)> {
    let sides = [
        (before, changed_blocks(before, after)),
        (after, changed_blocks(after, before)),
    ];
    let mut cand = HashSet::new();
    let (mut revisions, mut numbered) = (false, false);
    for (f, changed) in &sides {
        for (b, _) in f.blocks.iter().zip(changed).filter(|(_, c)| **c) {
            if !b.local {
                return None;
            }
            revisions |= b.revision;
            cand.extend(b.addrs.iter().cloned());
            numbered |= !b.numbered.is_empty();
        }
    }
    for (f, changed) in &sides {
        // An address outside every block (a paragraph of an alternate
        // content branch the render does not show) that is not on both
        // sides cannot be judged here.
        let in_blocks: usize = f.blocks.iter().map(|b| b.addrs.len()).sum();
        if f.order.len() as i64 - f.stories.len() as i64 != in_blocks as i64 {
            return None;
        }
        if !numbered {
            continue;
        }
        let first = changed.iter().position(|c| *c).unwrap_or(changed.len());
        for b in &f.blocks[first..] {
            cand.extend(b.numbered.iter().cloned());
        }
    }
    while widen_runs(before, &mut cand) || widen_runs(after, &mut cand) {}
    Some((cand, revisions))
}

/// changedBlocks marks the blocks of x that are not in y with the same
/// key and the same neighbours' keys.
pub(crate) fn changed_blocks(x: &DocFacts, y: &DocFacts) -> Vec<bool> {
    let at: HashMap<Sum, usize> = y
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.key, i))
        .collect();
    let prev = |f: &DocFacts, i: usize| i.checked_sub(1).map(|i| f.blocks[i].key);
    let next = |f: &DocFacts, i: usize| f.blocks.get(i + 1).map(|b| b.key);
    let blocks = x.blocks.iter().enumerate();
    blocks
        .map(|(i, b)| {
            at.get(&b.key)
                .is_none_or(|&j| prev(x, i) != prev(y, j) || next(x, i) != next(y, j))
        })
        .collect()
}

/// widenRuns adds to cand every address of each run of list blocks of f
/// (consecutive paragraph blocks whose paragraph is numbered, which the
/// render groups into one list) that holds a candidate, and reports
/// whether it added any.
pub(crate) fn widen_runs(f: &DocFacts, cand: &mut HashSet<String>) -> bool {
    let mut grew = false;
    for run in f
        .blocks
        .chunk_by(|a, b| a.list && b.list)
        .filter(|run| run[0].list)
    {
        let addrs = || run.iter().flat_map(|b| &b.addrs);
        if !addrs().any(|a| cand.contains(a)) {
            continue;
        }
        for a in addrs() {
            if !cand.contains(a) {
                cand.insert(a.clone());
                grew = true;
            }
        }
    }
    grew
}

/// CandidateReads are the candidates of one document as a render of the
/// blocks that hold them shows them (render_candidates).
pub(crate) struct CandidateReads {
    /// shown is what read shows of each paragraph (shownElements).
    pub(crate) shown: HashMap<String, Sum>,
    /// nodes are the paragraphs by address.
    pub(crate) nodes: HashMap<String, Node>,
    pub(crate) rendered: Rc<Rendered>,
}

/// renderCandidates renders the blocks of d that hold a candidate
/// (view.RenderAgentBlocks, with read's options as paragraphsByID sets
/// them) and returns what read shows of each paragraph in them
/// (shownElements) with the paragraphs by address, and the render. It
/// returns None when the render shows a note reference (a paragraph's
/// read holds its notes', which a render of chosen blocks leaves out) or
/// a paragraph outside the candidates that d holds (the render grouped
/// more into a list than widenRuns did).
pub(crate) fn render_candidates(
    d: &Rc<docx_model::Document>,
    f: &DocFacts,
    cand: &HashSet<String>,
    opt: &docx_view::Options,
) -> gostd::Result<Option<CandidateReads>> {
    let index = d.para_ids();
    let mut keep = HashMap::new();
    let mut nodes = HashMap::new();
    for (b, fact) in docx_view::body_blocks(d).into_iter().zip(&f.blocks) {
        if !fact.addrs.iter().any(|a| cand.contains(a)) {
            continue;
        }
        keep.insert(b, true);
        b.walk(&mut |n| {
            if is_w(n, "p")
                && let Some(id) = index.ids.get(&n)
                && cand.contains(&id.id)
            {
                nodes.entry(id.id.clone()).or_insert(n);
            }
            true
        });
    }
    let rendered = docx_view::render_agent_blocks(d, &agent_options(opt), &keep)?;
    if rendered.html.contains("data-note=\"") {
        return Ok(None);
    }
    let (shown, _) = shown_elements(&rendered.html);
    if shown.keys().any(|id| !cand.contains(id)) {
        return Ok(None);
    }
    Ok(Some(CandidateReads {
        shown,
        nodes,
        rendered,
    }))
}

/// Narrowed is what the narrowed comparison found: the changed and the
/// deleted addresses, and the render of the output's candidates.
pub(crate) struct Narrowed {
    pub(crate) changed: Vec<String>,
    pub(crate) deleted: Vec<String>,
    pub(crate) rendered: Rc<Rendered>,
}

/// narrowChanges is paragraphChanges for a plan whose candidates are cand
/// (candidates): new and deleted addresses by the facts, and each
/// candidate on both sides by its read in the renders of in and out
/// (renderCandidates). It returns None when a render cannot judge them.
pub(crate) fn narrow_changes(
    in_: &Rc<docx_model::Document>,
    out: &Rc<docx_model::Document>,
    before: &DocFacts,
    after: &DocFacts,
    cand: &HashSet<String>,
    opt: &docx_view::Options,
) -> gostd::Result<Option<Narrowed>> {
    // Of the input's side the render itself is not needed.
    let Some(CandidateReads {
        shown: b_shown,
        nodes: b_nodes,
        ..
    }) = render_candidates(in_, before, cand, opt)?
    else {
        return Ok(None);
    };
    let Some(a) = render_candidates(out, after, cand, opt)? else {
        return Ok(None);
    };
    let mut changed = Vec::new();
    for id in &after.order {
        if !before.has.contains(id) {
            changed.push(id.clone());
        } else if cand.contains(id) {
            let (Some(pb), Some(pa)) = (b_nodes.get(id), a.nodes.get(id)) else {
                return Ok(None); // not in a block: not judged here
            };
            if paragraph_read(&b_shown, id, *pb) != paragraph_read(&a.shown, id, *pa) {
                changed.push(id.clone());
            }
        }
    }
    Ok(Some(Narrowed {
        changed,
        deleted: gone_from(before, after),
        rendered: a.rendered,
    }))
}

/// Input is the input package and its read model, opened when it
/// is first needed.
pub(crate) struct Input<'a> {
    known: &'a Known,
    model: Option<Rc<docx_model::Document>>,
}

impl Input<'_> {
    /// open returns the input's read model.
    fn open(&mut self) -> gostd::Result<Rc<docx_model::Document>> {
        if let Some(d) = &self.model {
            return Ok(d.clone());
        }
        let d = docx_model::open_hashed(&self.known.bytes, self.known.sum)?;
        self.model = Some(d.clone());
        Ok(d)
    }
}

impl Folded {
    /// judge sets f's changed and deleted paragraphs, the headers' and
    /// footers' reads by section and the changed paragraphs' markup, from the
    /// input bytes and the output's read model, whose facts are
    /// before and after. The narrowed comparison judges the plan when the
    /// change is provably local (judgeNarrow); any other plan, and every plan
    /// under Options.crossCheck, takes the full one: both documents rendered
    /// whole (paragraphsByID). The input's read model is opened again only
    /// here, after the working copy is gone, so the run never holds two of
    /// them while the operations run.
    pub(crate) fn judge(
        &mut self,
        input: &Known,
        output: &Rc<docx_model::Document>,
        before: &DocFacts,
        after: &DocFacts,
        opt: &Options,
    ) -> gostd::Result<()> {
        let mut input = Input {
            known: input,
            model: None,
        };
        let judged = self.judge_with(&mut input, output, before, after, opt);
        if let Some(d) = input.model {
            // Nodes of the input were in the renders and in the reads by
            // address of the comparison, locals of judge_with and what it
            // calls. It leaves in self addresses, hashes and markup only.
            docx_model::recycle_document(d);
        }
        judged
    }

    /// judge_with is judge with the input's read model, which it opens when
    /// it needs it.
    fn judge_with(
        &mut self,
        input: &mut Input,
        output: &Rc<docx_model::Document>,
        before: &DocFacts,
        after: &DocFacts,
        opt: &Options,
    ) -> gostd::Result<()> {
        self.judge_narrow(input, output, before, after, &opt.view)?;
        if self.narrowed && !opt.cross_check {
            return Ok(());
        }
        let (b, _) = paragraphs_by_id(&input.open()?, &opt.view)?;
        let (a, rendered) = paragraphs_by_id(output, &opt.view)?;
        let (paras, deleted) = paragraph_changes(&b, &a);
        let markup = docx_view::affected_markup_of(&rendered, output, &paras);
        if !self.narrowed {
            (self.paras, self.deleted, self.markup) = (paras, deleted, markup);
            (self.stories_before, self.stories_after) = (b.stories, a.stories);
            return Ok(());
        }
        if self.paras != paras {
            gostd::bail!(
                "narrowed changed {}, full {}",
                v_strs(&self.paras),
                v_strs(&paras)
            );
        }
        if self.deleted != deleted {
            gostd::bail!(
                "narrowed deleted {}, full {}",
                v_strs(&self.deleted),
                v_strs(&deleted)
            );
        }
        if self.markup != markup {
            gostd::bail!(
                "narrowed markup differs from the full one for changed {}",
                v_strs(&paras)
            );
        }
        if b.stories != a.stories {
            gostd::bail!("narrowed comparison kept the headers and footers, the full one did not");
        }
        Ok(())
    }

    /// judgeNarrow sets f's changed and deleted paragraphs and their markup
    /// by the narrowed comparison, and f.narrowed, when the change is
    /// provably local (narrowOK, candidates, narrowChanges); otherwise it
    /// leaves f as it is. It opens the input's read model when it
    /// is needed (a candidate on both sides).
    pub(crate) fn judge_narrow(
        &mut self,
        input: &mut Input,
        output: &Rc<docx_model::Document>,
        before: &DocFacts,
        after: &DocFacts,
        opt: &docx_view::Options,
    ) -> gostd::Result<()> {
        if !narrow_ok(&self.changed, output, before, after) {
            return Ok(());
        }
        let Some((cand, revisions)) = candidates(before, after) else {
            return Ok(());
        };
        if cand.is_empty() {
            (self.paras, self.deleted, self.narrowed) =
                (new_in(before, after), gone_from(before, after), true);
            return Ok(());
        }
        let in_ = input.open()?;
        if revisions
            && (docx_view::revision_ids_repeat(&in_) || docx_view::revision_ids_repeat(output))
        {
            return Ok(());
        }
        let Some(n) = narrow_changes(&in_, output, before, after, &cand, opt)? else {
            return Ok(());
        };
        self.markup = docx_view::affected_markup_of(&n.rendered, output, &n.changed);
        (self.paras, self.deleted, self.narrowed) = (n.changed, n.deleted, true);
        Ok(())
    }
}

/// newIn returns, in after's order, the addresses after has that
/// before lacks.
pub(crate) fn new_in(before: &DocFacts, after: &DocFacts) -> Vec<String> {
    after
        .order
        .iter()
        .filter(|id| !before.has.contains(*id))
        .cloned()
        .collect()
}

/// goneFrom returns, in before's order, the addresses before has that
/// after lacks.
pub(crate) fn gone_from(before: &DocFacts, after: &DocFacts) -> Vec<String> {
    new_in(after, before)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// facts are the facts of a body of paragraph blocks, each given as its
    /// address, its text and whether it is numbered.
    fn facts(blocks: &[(&str, &str, bool)]) -> DocFacts {
        let mut f = DocFacts::default();
        for (id, text, list) in blocks {
            f.order.push(id.to_string());
            f.has.insert(id.to_string());
            f.blocks.push(BlockFact {
                key: read_sum(format!("{id} {text}").as_bytes()),
                addrs: vec![id.to_string()],
                numbered: if *list {
                    vec![id.to_string()]
                } else {
                    Vec::new()
                },
                list: *list,
                local: true,
                revision: false,
            });
        }
        f
    }

    /// cand are the candidates between two bodies, sorted.
    fn cand(before: &DocFacts, after: &DocFacts) -> Option<Vec<String>> {
        let mut out: Vec<String> = candidates(before, after)?.0.into_iter().collect();
        out.sort();
        Some(out)
    }

    #[test]
    fn kinds_of_elements() {
        for (local, want) in [
            ("ins", ElementKind::Revision),
            ("rPrChange", ElementKind::Revision),
            ("moveFromRangeStart", ElementKind::Shared),
            ("cellMerge", ElementKind::Shared),
            ("customXmlInsRangeEnd", ElementKind::Shared),
            ("sectPr", ElementKind::Shared),
            ("sectPrChange", ElementKind::Revision),
            ("instrText", ElementKind::Local),
            ("delText", ElementKind::Local),
        ] {
            assert_eq!(local_kind(local), want, "{local}");
        }
    }

    #[test]
    fn a_changed_block_and_its_neighbours_are_candidates() {
        let before = facts(&[
            ("A", "a", false),
            ("B", "b", false),
            ("C", "c", false),
            ("D", "d", false),
            ("E", "e", false),
        ]);
        let after = facts(&[
            ("A", "a", false),
            ("B", "b", false),
            ("C", "x", false),
            ("D", "d", false),
            ("E", "e", false),
        ]);
        assert_eq!(
            changed_blocks(&before, &after),
            [false, true, true, true, false]
        );
        assert_eq!(cand(&before, &after).unwrap(), ["B", "C", "D"]);
        assert_eq!(cand(&before, &before).unwrap(), [""; 0]);
    }

    #[test]
    fn a_change_in_a_list_reaches_the_numbered_blocks_after_it() {
        let blocks = |text| {
            facts(&[
                ("A", "a", true),
                ("B", "b", false),
                ("C", text, true),
                ("D", "d", false),
                ("E", "e", false),
                ("F", "f", true),
                ("G", "g", true),
            ])
        };
        assert_eq!(
            cand(&blocks("c"), &blocks("x")).unwrap(),
            ["B", "C", "D", "F", "G"]
        );
    }

    #[test]
    fn a_candidate_brings_its_whole_list() {
        let f = facts(&[
            ("A", "a", true),
            ("B", "b", true),
            ("C", "c", false),
            ("D", "d", true),
        ]);
        let mut cand: HashSet<String> = ["B".to_string()].into();
        assert!(widen_runs(&f, &mut cand));
        assert_eq!(cand, ["A", "B"].map(String::from).into());
        assert!(!widen_runs(&f, &mut cand));
    }

    #[test]
    fn a_shared_element_takes_the_full_comparison() {
        let before = facts(&[("A", "a", false)]);
        let mut after = facts(&[("A", "x", false)]);
        after.blocks[0].revision = true;
        assert!(candidates(&before, &after).unwrap().1);
        after.blocks[0].local = false;
        assert!(candidates(&before, &after).is_none());
        // An address outside every block cannot be judged.
        let mut outside = facts(&[("A", "x", false)]);
        outside.order.push("Z".into());
        assert!(candidates(&before, &outside).is_none());
    }
}
