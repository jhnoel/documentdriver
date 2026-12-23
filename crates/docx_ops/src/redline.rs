use crate::*;
use docx_model::{
    LeafKind, child_w, classify, is_element, is_rev_del, is_rev_ins, is_w, next_element,
};
use gostd::errorf;
use ooxml_edit::Handle;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

// The exact redline (docs/contract.md, section 3, redline): a tracked
// replacement strikes the whole old text and inserts the whole new text.
// It is made from the auto redline: the operation first marks what
// differs, then exact_redline strikes the text it left unmarked and
// inserts a copy of it, and brings the deletions and the insertions
// together. So accepting gives what accepting the auto redline gives,
// and both refuse the same.

type Result<T> = std::result::Result<T, gostd::Error>;

impl Env {
    /// useRedline sets how the operation marks its replacements: as its own
    /// redline field says, or as the plan's when it has none.
    pub(crate) fn use_redline(&self, own: Option<&Redline>) {
        if let Some(own) = own {
            self.redline.replace(own.clone());
        }
    }

    /// exact reports whether the operation marks its replacements whole:
    /// direct mode marks none.
    pub(crate) fn exact(&self) -> bool {
        self.mode.0 == MODE_TRACK && self.redline.borrow().0 == REDLINE_EXACT
    }

    /// exactRedline turns the operation's tracked change of the
    /// all-view characters in ranges, first to last, of paragraph p (of part,
    /// through h) into an exact redline. Each stretch of the characters' text, between two
    /// things a deletion and an insertion would lose (an object, a range
    /// marker, the edge of a wrapper, the author's own pending insertion),
    /// becomes one deletion of its old text and one insertion of its new
    /// text after it. skip holds nodes whose text is not the operation's
    /// (the runs of a complex field sent back).
    pub(crate) fn exact_redline(
        &self,
        h: &Rc<Handle>,
        part: &str,
        p: Node,
        ranges: &[[i64; 2]],
        skip: &HashSet<Node>,
    ) -> Result<()> {
        let mut live = HashSet::new();
        let mut seen = HashSet::new();
        let mut holders = Vec::new();
        let segs = docx_span::read(p).segs;
        // A run that reaches out of a range is not all the operation's: the
        // ranges were cut where their text begins and ends, so there is none
        // but one that could not be cut.
        let mut left = ranges;
        for s in &segs {
            while let [r, rest @ ..] = left
                && r[1] <= s.start
            {
                left = rest;
            }
            let inside = left
                .first()
                .is_some_and(|r| r[0] <= s.start && s.end <= r[1]);
            if s.start < s.end && !inside {
                seen.extend(s.run);
            }
        }
        for s in &segs {
            let Some(run) = s.run else { continue };
            if seen.contains(&run) || !self.unmarked(p, s, skip) {
                continue;
            }
            seen.insert(run);
            let runs = self.text_runs(h, part, run)?;
            if let Some(c) = run.parent()
                && !runs.is_empty()
                && seen.insert(c)
            {
                holders.push(c);
            }
            live.extend(runs);
        }
        // Text in another author's insertion is struck inside it, and its copy
        // goes beside it, in the content that holds the insertion. All are
        // split before any content is walked: one may follow text of it.
        let mut contents = Vec::new();
        for c in holders {
            if !is_rev_ins(c) {
                contents.push(c);
                continue;
            }
            self.split_insertion(h, part, c, &live)?;
            contents.extend(c.parent().filter(|&c| seen.insert(c)));
        }
        for c in contents {
            self.exact_in(h, part, c, &live)?;
        }
        Ok(())
    }

    /// unmarked reports whether segment s of paragraph p, in the
    /// operation's ranges, is text the auto redline left as it was and a
    /// tracked change can go into: live, outside the author's own insertions
    /// and outside skip.
    fn unmarked(&self, p: Node, s: &docx_model::Segment, skip: &HashSet<Node>) -> bool {
        if s.start == s.end || s.wrap == docx_model::RevWrap::WrapDel {
            return false;
        }
        std::iter::successors(s.run, |n| n.parent())
            .take_while(|&n| n != p)
            .all(|n| {
                if skip.contains(&n)
                    || is_rev_ins(n) && docx_model::attr_or(n, "author") == self.author
                {
                    return false;
                }
                is_w(n, "r")
                    || is_rev_ins(n)
                    || keeps_identity(n)
                    || is_w(n, "fldSimple")
                    || is_w(n, "sdt")
                    || is_w(n, "sdtContent")
            })
    }
}

/// inText reports whether c, a child of a run, is text, a character, the
/// run's properties or the rendered page break Word caches: what the
/// exact redline strikes and inserts again without losing anything.
fn in_text(c: Node) -> bool {
    matches!(
        classify(c),
        LeafKind::KindText | LeafKind::KindChar | LeafKind::KindProps
    ) || is_w(c, "lastRenderedPageBreak")
}

impl Env {
    /// textRuns gives the text of run r runs without anything else in them
    /// (an object, a field character), splitting r where the one ends and the
    /// other begins, and returns them; just r when it holds text alone.
    fn text_runs(&self, h: &Rc<Handle>, part: &str, r: Node) -> Result<Vec<Node>> {
        struct Piece {
            at: i64,
            text: bool,
            /// full: the piece holds more than a rendered page break.
            full: bool,
        }
        let mut pieces: Vec<Piece> = Vec::new();
        for (i, c) in r.children_seq().enumerate() {
            if !is_element(c) || is_w(c, "rPr") {
                continue;
            }
            let text = in_text(c);
            let full = !is_w(c, "lastRenderedPageBreak");
            match pieces.last_mut() {
                Some(last) if last.text == text => last.full |= full,
                _ => pieces.push(Piece {
                    at: i as i64,
                    text,
                    full,
                }),
            }
        }
        let mut out = Vec::new();
        for (i, pc) in pieces.iter().enumerate().rev() {
            let mut run = r;
            if i > 0 {
                run = h.split_at(r, pc.at, Some(&mut |n: Node| is_w(n, "rPr")))?;
                docx_span::renumber_copy(h, Some(&|| self.work().revision_id(part)), run)?;
            }
            if pc.text && pc.full {
                out.push(run);
            }
        }
        Ok(out)
    }

    /// splitInsertion splits another author's insertion w where the text the
    /// exact redline marks (live) meets other content of it, so that each
    /// part is struck whole or left whole.
    fn split_insertion(
        &self,
        h: &Rc<Handle>,
        part: &str,
        w: Node,
        live: &HashSet<Node>,
    ) -> Result<()> {
        // last: whether the content before is marked, None for no content.
        let mut last = None;
        let mut at = w.first_element();
        while let Some(n) = at {
            if !transparent_to_redline(n) {
                let marked = live.contains(&n) || is_rev_del(n);
                if last.is_some_and(|last| last != marked)
                    && let Some(w) = n.parent()
                {
                    self.split_revision_in(h, part, w, n, false)?;
                }
                last = Some(marked);
            }
            at = next_element(n);
        }
        Ok(())
    }
}

/// transparentToRedline reports whether n, live inline content, breaks no
/// stretch of text: a proofing mark, or a run that holds no content.
fn transparent_to_redline(n: Node) -> bool {
    if is_w(n, "r") {
        return n
            .elements_seq()
            .all(|c| is_w(c, "rPr") || is_w(c, "lastRenderedPageBreak"));
    }
    is_w(n, "proofErr")
}

impl Env {
    /// exactIn makes the exact redline of the live runs that are children of
    /// c, or of another author's insertion in it, stretch by stretch: a
    /// stretch is a run of siblings with nothing between them the exact
    /// redline keeps in place.
    fn exact_in(&self, h: &Rc<Handle>, part: &str, c: Node, live: &HashSet<Node>) -> Result<()> {
        let mut all = Vec::new();
        let mut items = Vec::new();
        // text: one of items is, or holds, text to strike.
        let mut text = false;
        for n in c.elements_seq() {
            if live.contains(&n) {
                text = true;
            } else if is_rev_ins(n) && !self.reviser().authored(n) && struck_whole(n, live) {
                text = text || n.elements_seq().any(|r| live.contains(&r));
            } else if !is_rev_del(n) && !self.reviser().authored(n) && !transparent_to_redline(n) {
                let ended = std::mem::take(&mut items);
                if std::mem::take(&mut text) {
                    all.push(ended);
                }
                continue;
            }
            items.push(n);
        }
        if text {
            all.push(items);
        }
        for items in all {
            self.exact_stretch(h, part, c, &items, live)?;
        }
        Ok(())
    }
}

/// struckWhole reports whether another author's insertion w holds only
/// text the exact redline strikes (live) and content already deleted.
fn struck_whole(w: Node, live: &HashSet<Node>) -> bool {
    w.first_element().is_some()
        && w.elements_seq()
            .all(|n| live.contains(&n) || is_rev_del(n) || transparent_to_redline(n))
}

/// Striking is what exactStretch has done of its stretch.
#[derive(Default)]
struct Striking {
    /// The new content in order: an insertion of the operation's, or a copy
    /// of a struck run, not placed yet.
    news: Vec<Node>,
    /// The operation's deletions, in order.
    struck: Vec<Node>,
    /// The live runs side by side not struck yet.
    group: Vec<Node>,
    /// The last deletion, or another author's insertion that holds one,
    /// among the children of the stretch's container.
    last: Option<Node>,
}

impl Striking {
    /// strike strikes the group. c is the container of the stretch.
    fn strike(&mut self, env: &Env, h: &Rc<Handle>, c: Node) -> Result<()> {
        let runs = std::mem::take(&mut self.group);
        let Some(&first) = runs.first() else {
            return Ok(());
        };
        env.reviser().delete(h, &runs)?;
        if let Some(w) = first.parent() {
            self.struck.push(w);
            if w.parent() == Some(c) {
                self.last = Some(w);
            }
        }
        Ok(())
    }

    /// mark copies live run r and adds it to the group, striking the group
    /// first when r is not beside it.
    fn mark(&mut self, env: &Env, h: &Rc<Handle>, c: Node, r: Node) -> Result<()> {
        self.news.push(copy_run(h, r)?);
        if self
            .group
            .last()
            .is_some_and(|&g| next_element(g) != Some(r))
        {
            self.strike(env, h, c)?;
        }
        self.group.push(r);
        Ok(())
    }
}

impl Env {
    /// exactStretch strikes the live runs among items, consecutive children
    /// of c, and brings their copies and the insertions among items together,
    /// in order, in one insertion after the last deletion. Deletions of the
    /// operation's that then stand side by side become one.
    fn exact_stretch(
        &self,
        h: &Rc<Handle>,
        part: &str,
        c: Node,
        items: &[Node],
        live: &HashSet<Node>,
    ) -> Result<()> {
        let mut st = Striking::default();
        for &n in items {
            if live.contains(&n) {
                st.mark(self, h, c, n)?;
                continue;
            }
            st.strike(self, h, c)?;
            if self.reviser().authored(n) {
                if is_rev_ins(n) {
                    st.news.push(n);
                } else {
                    st.struck.push(n);
                    st.last = Some(n);
                }
            } else if is_rev_ins(n) {
                for r in n.elements() {
                    if live.contains(&r) {
                        st.mark(self, h, c, r)?;
                    }
                }
                st.strike(self, h, c)?;
                st.last = Some(n);
            }
        }
        st.strike(self, h, c)?;
        if let Some(last) = st.last {
            let ins = self.gather_insertions(h, part, c, last, &st.news)?;
            join_runs(h, ins)?;
        }
        let mut into: Option<Node> = None;
        for d in st.struck {
            match into {
                Some(into) if next_element(into) == Some(d) => move_into(h, into, d)?,
                before => {
                    if let Some(before) = before {
                        join_runs(h, before)?;
                    }
                    into = Some(d);
                }
            }
        }
        into.map_or(Ok(()), |into| join_runs(h, into))
    }

    /// gatherInsertions puts news (exactStretch) in one insertion right after
    /// last, a child of c, and returns it. A copy's pending format change gets
    /// a revision id of its own once the copy is in part.
    fn gather_insertions(
        &self,
        h: &Rc<Handle>,
        part: &str,
        c: Node,
        last: Node,
        news: &[Node],
    ) -> Result<Node> {
        let ids = || self.work().revision_id(part);
        let k = news
            .iter()
            .position(|n| n.parent().is_some())
            .unwrap_or(news.len());
        let (copies, mut rest) = news.split_at(k);
        let ins;
        if let [first, others @ ..] = rest
            && copies.is_empty()
        {
            (ins, rest) = (*first, others);
            if next_element(last) != Some(ins) {
                h.put_after(ins, last)?;
            }
        } else {
            let before = next_element(last);
            for &cp in copies {
                h.place_at(c, cp, before)?;
                docx_span::renumber_copy(h, Some(&ids), cp)?;
            }
            ins = self.reviser().insert(h, copies)?;
        }
        for &n in rest {
            if n.parent().is_some() {
                move_into(h, ins, n)?;
                continue;
            }
            h.place_at(ins, n, None)?;
            docx_span::renumber_copy(h, Some(&ids), n)?;
        }
        Ok(ins)
    }
}

/// moveInto moves the content of revision wrapper from to the end of
/// into and removes from.
fn move_into(h: &Rc<Handle>, into: Node, from: Node) -> Result<()> {
    for n in from.elements() {
        h.append(into, n)?;
    }
    h.remove_node(from)
}

/// copyRun returns a detached copy of run r, whose content is text: its
/// properties and its text. A pending format change comes along, so that
/// it is still its author's to settle where the copy stays.
fn copy_run(h: &Rc<Handle>, r: Node) -> Result<Node> {
    let mut frag = b"<w:r>".to_vec();
    let rpr = child_w(r, "rPr");
    if let Some(rpr) = rpr {
        frag.extend(rpr.bytes());
    }
    for c in r.elements_seq() {
        if !is_w(c, "rPr") && !is_w(c, "lastRenderedPageBreak") {
            frag.extend(c.bytes());
        }
    }
    frag.extend(b"</w:r>");
    let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
    let failed = "redline: the copy of a run does not parse";
    let nodes = match r.parent() {
        Some(at) => h.workspace().parse(at, &frag, &ns),
        None => return Err(errorf!("{failed}")),
    };
    let copy = match nodes {
        Ok(nodes) if nodes.len() == 1 => nodes[0],
        Ok(_) => return Err(errorf!("{failed}")),
        Err(err) => return Err(errorf!(wrap err; "{failed}\n{err}")),
    };
    if let (Some(to), Some(rpr)) = (child_w(copy, "rPr"), rpr) {
        h.workspace().record_copies(to, &rpr.elements());
    }
    Ok(copy)
}

/// joinRuns joins the neighbouring runs of revision wrapper w that differ
/// in nothing but their text, where the plan made the second: the halves
/// the auto redline cut a run into, and the copies and new runs beside
/// one another.
fn join_runs(h: &Rc<Handle>, w: Node) -> Result<()> {
    let mut at = w.first_element();
    while let Some(a) = at {
        // leaf is a's last text element, and texts what it is to hold after
        // its own.
        let mut leaf = last_text(a);
        let mut texts = String::new();
        while let Some(b) = next_element(a).filter(|&b| joinable(h, a, b)) {
            for n in b.elements() {
                if is_w(n, "rPr") {
                    continue;
                }
                if leaf.is_some_and(|leaf| n.name() == leaf.name())
                    && classify(n) == LeafKind::KindText
                    && h.workspace().made(n)
                {
                    texts.push_str(&n.text());
                    continue;
                }
                add_text(h, leaf, &mut texts)?;
                h.append(a, n)?;
                leaf = last_text(a);
            }
            h.remove_node(b)?;
        }
        add_text(h, leaf, &mut texts)?;
        at = next_element(a);
    }
    Ok(())
}

/// add_text puts texts, when there is any, after the text of leaf, and
/// empties it (Go: joinRuns' set).
fn add_text(h: &Rc<Handle>, leaf: Option<Node>, texts: &mut String) -> Result<()> {
    let texts = std::mem::take(texts);
    match leaf {
        Some(leaf) if !texts.is_empty() => {
            h.set_text(leaf, &(leaf.text().to_string() + &texts))?;
            docx_span::preserve_space(h, leaf)
        }
        _ => Ok(()),
    }
}

/// lastText is the last element of run r when it is text, else nil.
fn last_text(r: Node) -> Option<Node> {
    std::iter::successors(r.last_child(), |c| c.prev_sibling())
        .find(|&c| is_element(c))
        .filter(|&c| classify(c) == LeafKind::KindText)
}

/// joinable reports whether run b, which the plan made, is run a's
/// neighbour of the same attributes and properties, both holding text.
fn joinable(h: &Rc<Handle>, a: Node, b: Node) -> bool {
    is_w(a, "r")
        && is_w(b, "r")
        && h.workspace().made(b)
        && a.start_tag() == b.start_tag()
        && [a, b].iter().all(|r| r.elements_seq().all(in_text))
        && child_w(a, "rPr").map(|p| p.bytes()) == child_w(b, "rPr").map(|p| p.bytes())
}
