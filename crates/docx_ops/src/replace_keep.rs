use crate::*;
use docx_html::{AtomKind, BrKind, Fmt, Opt, RunSeed};
use docx_model::LeafKind;
use gostd::{strings, unicode};
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// unit is one piece of a paragraph's content as its HTML gives it: a
/// character, a tab, a break, or a placeholder or equation by address.
/// What the pieces of one run or one atom share is in their context.
#[derive(Clone)]
pub(crate) struct Unit {
    /// kind is None for a unit only new content has (a new equation, an
    /// image, a note): it never matches existing content.
    pub(crate) kind: Option<AtomKind>,
    pub(crate) br: docx_html::BrKind,
    pub(crate) r: char,
    /// off is a new character's byte offset in its atom's text; for
    /// existing content, the character's index among those of leaf.
    pub(crate) off: i32,
    /// leaf is the run child that holds existing content (nil for a
    /// placeholder, an equation and new content).
    pub(crate) leaf: Option<Node>,
    pub(crate) ctx: Rc<UnitCtx>,
}

/// unitCtx is what the units of one existing run (or one placeholder or
/// equation), or of one new atom, share: the address of a placeholder or
/// equation, the link and field, and for existing content its run (none
/// for a placeholder) and the paragraph child that holds it, for new
/// content the atom.
#[derive(Clone, Default)]
pub(crate) struct UnitCtx {
    pub(crate) ref_: String,
    pub(crate) link: docx_html::Opt<String>,
    pub(crate) field: docx_html::Opt<String>,
    pub(crate) run: Option<Node>,
    pub(crate) top: Option<Node>,
    /// at is a placeholder's or equation's own element (its first node).
    pub(crate) at: Option<Node>,
    pub(crate) atom: Option<Rc<docx_html::Atom>>,
}

/// reuse is what paragraph.replace keeps of a paragraph's content and
/// what it still writes (reuseContent).
#[derive(Clone, Default)]
pub(crate) struct Reuse {
    /// keep are the paragraph's children that stay as they are.
    pub(crate) keep: std::collections::HashMap<Node, bool>,
    /// atoms is the content still to write, seeded from the runs it
    /// replaces.
    pub(crate) atoms: Vec<docx_html::Atom>,
    /// before is the first kept child after the content to write (where
    /// it goes), nil when none is kept there.
    pub(crate) before: Option<Node>,
    /// same: nothing of the content changes (in either mode).
    pub(crate) same: bool,
    /// cuts are the all-view offsets (model.BuildSegments) inside runs
    /// where the kept ends meet the content to write: splitting the runs
    /// there (span.Isolate) lets the next comparison keep the ends whole.
    pub(crate) cuts: Vec<i64>,
    /// in, when in.c is set, is the wrapper that holds the content to
    /// write (a change inside a link, smart tag, custom XML or direction
    /// wrapper, in either mode): it goes into in.c before before, or at its end.
    pub(crate) in_: Inner,
    /// no_direction: the content to write would lose the direction
    /// (w:bdo, w:dir) of text it replaces; the replacement is refused.
    pub(crate) no_direction: bool,
}

/// Seeds are the seeds reuse_content gives new content.
struct Seeds<'a> {
    rd: &'a PartReads,
    seeds: HashMap<Node, Rc<RunSeed>>,
    /// changed are the seeds of changed content (RunSeed.changed), one per
    /// kind of run they make (the kept properties, the direct, the
    /// resolved and the shown formatting), so new text over several old runs that seed
    /// it alike stays one run.
    changed: HashMap<(Vec<u8>, [Fmt; 3]), Rc<RunSeed>>,
}

impl Seeds<'_> {
    /// of is the seed of run, None for none.
    fn of(&mut self, run: Option<Node>) -> Option<Rc<RunSeed>> {
        let run = run?;
        if let Some(s) = self.seeds.get(&run) {
            return Some(s.clone());
        }
        let r_pr = docx_model::child_w(run, "rPr");
        let styles = self.rd.styles();
        let resolved = resolved_fmt(&styles.resolved_run(run));
        let shown = resolved_fmt(&styles.shown_run(run));
        let s = Rc::new(RunSeed {
            r_pr,
            direct: docx_build::direct_format(r_pr),
            resolved,
            shown,
            changed: false,
        });
        self.seeds.insert(run, s.clone());
        Some(s)
    }

    /// changed_of is the seed of changed content at the place of run.
    fn changed_of(&mut self, run: Option<Node>) -> Option<Rc<RunSeed>> {
        let s = self.of(run)?;
        let key = (
            docx_build::kept_for_new_text(s.r_pr),
            [s.direct.clone(), s.resolved.clone(), s.shown.clone()],
        );
        Some(
            self.changed
                .entry(key)
                .or_insert_with(|| {
                    Rc::new(RunSeed {
                        changed: true,
                        ..(*s).clone()
                    })
                })
                .clone(),
        )
    }

    /// same reports whether new unit n is what existing unit o shows.
    fn same(&mut self, n: &Unit, o: &Unit, breaks_shown: bool) -> bool {
        let (nc, oc) = (&n.ctx, &o.ctx);
        let Some(atom) = nc.atom.as_deref() else {
            return false;
        };
        if n.kind != o.kind
            || n.r != o.r
            || n.br != o.br
            || nc.ref_ != oc.ref_
            || nc.link != oc.link
            || atom.ins.ok
            || atom.del.ok
            || atom.fmt_pending.ok
        {
            return false;
        }
        if !matches!(
            n.kind,
            Some(AtomKind::AtomChar | AtomKind::AtomTab | AtomKind::AtomBr)
        ) {
            // A placeholder is its address (a field placeholder shows its
            // own instruction).
            return true;
        }
        if nc.field.ok != oc.field.ok
            || strings::trim_space(&nc.field.v) != strings::trim_space(&oc.field.v)
        {
            return false;
        }
        if n.kind != Some(AtomKind::AtomBr) {
            return self
                .of(oc.run)
                .is_some_and(|seed| docx_build::same_as_shown(&atom.fmt, &seed));
        }
        !breaks_shown
            || self
                .of(oc.run)
                .is_some_and(|seed| docx_build::same_on_paragraph(&atom.fmt, &seed))
    }
}

/// same_seed reports whether a and b are one seed.
pub(crate) fn same_seed(a: &Option<Rc<RunSeed>>, b: &Option<Rc<RunSeed>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// reuseContent compares the new content atoms of paragraph p with what
/// the paragraph holds, as its HTML shows it, unit by unit: a character,
/// a tab or a break is the same when its text, link and field are, and
/// each property of its formatting is the run's direct value or the
/// value it resolves to (a break's formatting counts only in a
/// paragraph of breaks alone, the one place read shows it); a placeholder or an equation when its address
/// is. When nothing differs the content stays as it is, in either mode.
/// Otherwise, when trim is set (kept pieces in order), the paragraph's children
/// whose content lies wholly in the common start or end stay as they
/// are, and only the content between is written. Every new
/// character, tab or break is seeded with the run at its place (by the
/// same alignment), so the run properties the HTML does not show
/// (complex-script fonts and sizes, language, proofing) and inherited
/// ones stay as they were. Content the comparison cannot follow (a
/// revision, an element read does not show as one of these) keeps none
/// and seeds none but where the run at its place sets a direction
/// (seedDirection): the paragraph is rewritten from the HTML alone. rd
/// holds the reads of p's part (styles, link targets) the operation
/// shares across its paragraphs.
pub(crate) fn reuse_content(
    rd: &PartReads,
    p: Node,
    atoms: &[docx_html::Atom],
    pieces: &std::collections::BTreeMap<String, Kept>,
    trim: bool,
    words: bool,
) -> Reuse {
    let mut seeds = Seeds {
        rd,
        seeds: HashMap::new(),
        changed: HashMap::new(),
    };
    let Some(old) = old_units(rd, p, pieces) else {
        let old = current_units(p);
        let c = shared_direction(p, &old, atoms);
        return Reuse {
            atoms: seed_direction(&old, atoms, |run| seeds.changed_of(run)),
            in_: Inner {
                c,
                ..Default::default()
            },
            no_direction: !atoms.is_empty() && loses_direction(&old, c),
            ..Default::default()
        };
    };
    let news = new_units(atoms);
    // read shows a break inside the formatting of the content around
    // it, never its own run's: only a paragraph of breaks alone shows
    // their formatting, the part read puts on the paragraph
    // (build.SameOnParagraph), so only there, and only that part, takes
    // part in the comparison.
    let breaks_shown = old.iter().all(|u| u.kind == Some(AtomKind::AtomBr));
    let (n_o, n_n) = (old.len(), news.len());

    let mut pre = 0;
    while pre < n_o && pre < n_n && seeds.same(&news[pre], &old[pre], breaks_shown) {
        pre += 1;
    }
    let mut suf = 0;
    while suf < n_o - pre
        && suf < n_n - pre
        && seeds.same(&news[n_n - 1 - suf], &old[n_o - 1 - suf], breaks_shown)
    {
        suf += 1;
    }
    if pre == n_o && n_o == n_n {
        // Nothing changes, in either mode.
        return Reuse {
            same: true,
            ..Default::default()
        };
    }
    let mut out = Reuse::default();
    let (mut keep_pre, mut keep_suf) = (0, 0);
    if trim {
        let (mut kpre, mut ksuf) = (pre as i64, suf as i64);
        let (wpre, wsuf) = word_ends(&old, &news, kpre, ksuf);
        if words {
            (kpre, ksuf) = (wpre, wsuf);
            out.cuts = cuts_at(p, &old, &[kpre, n_o as i64 - ksuf]);
        }
        // Whether the change goes inside a wrapper is decided on the
        // tracked (whole-word) change in both modes, so a direct plan
        // leaves what track then accept leaves (rulings R9); a direct
        // one then keeps every unchanged character beside it.
        if let Some((inner, c)) = inner_container(p, &old, &news, wpre, wsuf)
            .and_then(|inner| inner.c.map(|c| (inner, c)))
        {
            out.in_ = inner;
            (keep_pre, keep_suf, out.before) =
                kept_ends_inner(p, c, &old, kpre, ksuf, &mut out.keep);
        } else {
            (keep_pre, keep_suf) =
                kept_ends_deep(p, &old, 0, n_o as i64, kpre, ksuf, &mut out.keep);
            if keep_suf > 0 {
                out.before = old[n_o - keep_suf as usize].ctx.top;
            }
        }
        let (from, to) = (wpre as usize, wsuf as usize);
        out.no_direction = from < n_n - to && loses_direction(&old[from..n_o - to], out.in_.c);
    } else {
        out.no_direction = n_n > 0 && loses_direction(&old, None);
    }
    // seed_at is the seed of new unit j: the run at its place, the same
    // unit's in the common start and end, else (changed content, seeded
    // as changed) the old content between at the same offset (the last
    // of it beyond), else the run before or after; None for none. Beside
    // a run that sets a direction, text the same but for its formatting
    // keeps its place too, so the direction stays with its text.
    let (seed_pre, seed_suf) = if any_directed(&old) {
        text_ends(&old, &news, pre, suf)
    } else {
        (pre, suf)
    };
    let seed_at = |j: usize| {
        let i = aligned_unit(
            j as i64,
            seed_pre as i64,
            seed_suf as i64,
            n_o as i64,
            n_n as i64,
        );
        let run = old.get(usize::try_from(i).ok()?)?.ctx.run;
        if (j < pre || j >= n_n - suf)
            && let Some(seed) = seeds.of(run)
            && docx_build::changed_differs(&seed)
        {
            return Some(seed);
        }
        // A changed seed of a run that has nothing it drops seeds as the
        // run does: unchanged and changed text beside it stay one run.
        seeds.changed_of(run)
    };
    out.atoms = seeded_atoms(&news, keep_pre as usize, n_n - keep_suf as usize, seed_at);
    out
}

/// wordEnds shrinks the common start pre and end suf of the existing
/// units old and the new units news to word boundaries: an end that
/// falls between two letters or digits (of either side) moves back to
/// the start (or forward to the end) of that word.
pub(crate) fn word_ends(old: &[Unit], news: &[Unit], pre: i64, suf: i64) -> (i64, i64) {
    let (n_o, n_n) = (old.len() as i64, news.len() as i64);
    let word = |us: &[Unit], i: i64| {
        usize::try_from(i)
            .ok()
            .and_then(|i| us.get(i))
            .is_some_and(|u| u.kind == Some(AtomKind::AtomChar) && word_rune(u.r))
    };
    let (mut kpre, mut ksuf) = (pre, suf);
    while kpre > 0 && word(old, kpre - 1) && (word(old, kpre) || word(news, kpre)) {
        kpre -= 1;
    }
    while ksuf > 0
        && word(old, n_o - ksuf)
        && (word(old, n_o - ksuf - 1) || word(news, n_n - ksuf - 1))
    {
        ksuf -= 1;
    }
    (kpre, ksuf)
}

/// wordRune reports whether r is part of a word: a letter, a digit or a
/// combining mark.
pub(crate) fn word_rune(r: char) -> bool {
    unicode::is_letter(r) || unicode::is_digit(r) || unicode::is_mark(r)
}

/// cutsAt returns the all-view offsets (model.BuildSegments) of paragraph
/// p at the unit boundaries ends of its units old, for those inside the
/// content (neither 0 nor len(old)) whose units stand in a text or
/// character leaf the segments list; a boundary that cannot be placed is
/// left out (its run is then rewritten whole).
pub(crate) fn cuts_at(p: Node, old: &[Unit], ends: &[i64]) -> Vec<i64> {
    let mut start: Option<HashMap<Node, docx_model::Segment>> = None;
    let mut out = Vec::new();
    for &b in ends {
        if b <= 0 || b >= old.len() as i64 {
            continue;
        }
        let start = start.get_or_insert_with(|| {
            docx_model::build_segments(p)
                .into_iter()
                .map(|s| (s.leaf, s))
                .collect()
        });
        for (i, add) in [(b, 0), (b - 1, 1)] {
            let u = &old[i as usize];
            let Some(s) = u.leaf.and_then(|leaf| start.get(&leaf)) else {
                continue;
            };
            if u.off as usize >= s.text.chars().count() {
                continue;
            }
            out.push(s.start + i64::from(u.off) + add);
            break;
        }
    }
    out
}

/// alignedUnit is the existing unit at the place of new unit j, given the
/// common start pre and end suf of nO existing and nN new units: -1 when
/// the paragraph had none.
pub(crate) fn aligned_unit(j: i64, pre: i64, suf: i64, n_o: i64, n_n: i64) -> i64 {
    if j < pre {
        j
    } else if j >= n_n - suf {
        j - n_n + n_o
    } else if n_o - suf > pre {
        j.min(n_o - suf - 1)
    } else if pre > 0 {
        pre - 1
    } else if n_o > 0 {
        0
    } else {
        -1
    }
}

/// keptEnds adds to keep the children of p (the paragraph, or a wrapper
/// in it) whose units lie wholly in the common start (the first pre
/// units) or end (the last suf) and returns how many units each kept end
/// covers; tops are the children of p that hold the units, one per unit
/// in order. A child holding no unit (a marker, an empty run) is kept
/// only when every unit is the same; otherwise it is the rewrite's,
/// which keeps markers.
pub(crate) fn kept_ends(
    p: Node,
    tops: &[Option<Node>],
    pre: i64,
    suf: i64,
    keep: &mut std::collections::HashMap<Node, bool>,
) -> (i64, i64) {
    let n_o = tops.len() as i64;
    let mut span: HashMap<Node, (i64, i64)> = HashMap::new();
    for (i, top) in tops.iter().enumerate() {
        if let Some(top) = top {
            span.entry(*top).or_insert((i as i64, 0)).1 = i as i64 + 1;
        }
    }
    let kids = p.elements();
    let all = pre == n_o && suf == 0;
    let mut keep_pre = 0;
    for ch in &kids {
        match span.get(ch) {
            None if all => {
                keep.insert(*ch, true);
            }
            None => {}
            Some(&(first, end)) if first == keep_pre && end <= pre => {
                keep.insert(*ch, true);
                keep_pre = end;
            }
            Some(_) => break,
        }
    }
    if all {
        return (keep_pre, 0);
    }
    let mut at = n_o;
    for kid in kids.iter().rev() {
        let Some(&(first, end)) = span.get(kid) else {
            continue;
        };
        if end != at || first < n_o - suf || first < keep_pre {
            break;
        }
        keep.insert(*kid, true);
        at = first;
    }
    (keep_pre, n_o - at)
}

/// newUnits flattens new content into units: one per character, tab,
/// break, placeholder and equation sent back; anything else new is a
/// unit of its own kind that matches nothing.
pub(crate) fn new_units(atoms: &[docx_html::Atom]) -> Vec<Unit> {
    let mut out = Vec::new();
    for a in atoms {
        let ref_ = || {
            a.atom_object
                .as_ref()
                .map(|o| o.ref_.clone())
                .unwrap_or_default()
        };
        let mut ctx = UnitCtx {
            link: a.link.clone(),
            field: a.field.clone(),
            atom: Some(Rc::new(a.clone())),
            ..Default::default()
        };
        let mut kind = Some(a.kind);
        let mut br = BrKind::default();
        match a.kind {
            AtomKind::AtomChar => {
                let ctx = Rc::new(ctx);
                out.extend(a.text.char_indices().map(|(off, r)| Unit {
                    kind,
                    br,
                    r,
                    off: off as i32,
                    leaf: None,
                    ctx: ctx.clone(),
                }));
                continue;
            }
            AtomKind::AtomBr => br = a.br,
            AtomKind::AtomTab => {}
            AtomKind::AtomOpaque => ctx.ref_ = ref_(),
            AtomKind::AtomEquation => {
                if !is_kept(a) {
                    kind = None;
                }
                ctx.ref_ = ref_();
            }
            _ => kind = None,
        }
        out.push(Unit {
            kind,
            br,
            r: '\0',
            off: 0,
            leaf: None,
            ctx: Rc::new(ctx),
        });
    }
    out
}

/// UnitWalk is old_units' walk of a paragraph's content.
struct UnitWalk {
    p: Node,
    /// first maps the first node of each piece that is not inside a run to
    /// its address, inner holds its other nodes, and in_run maps the
    /// pieces inside runs.
    first: HashMap<Node, String>,
    inner: HashSet<Node>,
    in_run: HashMap<Node, String>,
    hrefs: Rc<BTreeMap<String, String>>,
    out: Vec<Unit>,
}

impl UnitWalk {
    /// walk adds the units of the children of c, in the link and field and
    /// under the paragraph child base gives; false when one is content the
    /// comparison does not follow.
    fn walk(&mut self, c: Node, base: &UnitCtx, depth: i64) -> bool {
        if depth > ooxml_tree::MAX_DEPTH {
            return false;
        }
        for n in c.elements_seq() {
            let mut ctx = base.clone();
            if c == self.p {
                ctx.top = Some(n);
            }
            if let Some(ref_) = self.first.get(&n) {
                let equation =
                    docx_model::is_local(n, "oMath") || docx_model::is_local(n, "oMathPara");
                let kind = Some(if equation {
                    AtomKind::AtomEquation
                } else {
                    AtomKind::AtomOpaque
                });
                (ctx.ref_, ctx.at) = (ref_.clone(), Some(n));
                self.out.push(Unit {
                    kind,
                    br: BrKind::default(),
                    r: '\0',
                    off: 0,
                    leaf: None,
                    ctx: Rc::new(ctx),
                });
                continue;
            }
            if self.inner.contains(&n)
                || matches!(
                    docx_model::classify(n),
                    LeafKind::KindProps | LeafKind::KindMarker
                )
                || docx_model::shown_as(n, false) == docx_model::Shown::ShownStray
            {
                // Content outside a run is no part of the text read shows
                // (B89): no unit, and it stays where it stands.
                continue;
            }
            if docx_model::is_w(n, "r") {
                if !run_units(n, &ctx, &self.in_run, &mut self.out) {
                    return false;
                }
                continue;
            }
            if docx_model::is_w(n, "hyperlink") {
                ctx.link = Opt {
                    v: docx_view::hyperlink_href(n, &self.hrefs),
                    ok: true,
                };
            } else if docx_model::is_w(n, "fldSimple") {
                ctx.field = Opt {
                    v: docx_model::attr_or(n, "instr").into_owned(),
                    ok: true,
                };
            } else if !docx_model::is_w(n, "smartTag")
                && !docx_model::is_w(n, "customXml")
                && !sets_direction(n)
            {
                return false;
            }
            if !self.walk(n, &ctx, depth + 1) {
                return false;
            }
        }
        true
    }
}

/// oldUnits lists the content of paragraph p as units, each with the
/// child of p that holds it: text, tabs (w:ptab and a tab character in
/// w:t too), line breaks and
/// non-breaking hyphens of runs, its placeholders and equations by
/// address (pieces), inside hyperlinks (with their href as read shows
/// it), simple fields (with their instruction), smart tags, custom
/// XML and direction wrappers. Run content read does not show (a last rendered page break) is
/// no unit; a soft hyphen is the character U+00AD. False when p holds
/// content the comparison does not follow: a revision, deleted text, or
/// an element read shows some other way. rd gives the hyperlink
/// targets of p's part.
pub(crate) fn old_units(
    rd: &PartReads,
    p: Node,
    pieces: &std::collections::BTreeMap<String, Kept>,
) -> Option<Vec<Unit>> {
    let mut walk = UnitWalk {
        p,
        first: HashMap::new(),
        inner: HashSet::new(),
        in_run: HashMap::new(),
        hrefs: rd.hrefs().ok()?,
        out: Vec::new(),
    };
    for (ref_, k) in pieces {
        let Some((first, rest)) = k.nodes.split_first() else {
            continue;
        };
        if k.in_run {
            walk.in_run.insert(*first, ref_.clone());
            continue;
        }
        walk.first.insert(*first, ref_.clone());
        walk.inner.extend(rest);
    }
    walk.walk(p, &UnitCtx::default(), 0).then_some(walk.out)
}

/// runUnits appends the units of run r (base gives its link, field and
/// paragraph child) to out; false when r holds what the comparison does
/// not follow.
pub(crate) fn run_units(
    r: Node,
    base: &UnitCtx,
    in_run: &std::collections::HashMap<Node, String>,
    out: &mut Vec<Unit>,
) -> bool {
    let ctx = Rc::new(UnitCtx {
        run: Some(r),
        ..base.clone()
    });
    for ch in r.elements_seq() {
        let is = |local: &str| docx_model::is_w(ch, local);
        let mut u = Unit {
            kind: Some(AtomKind::AtomChar),
            br: BrKind::default(),
            r: '\0',
            off: 0,
            leaf: Some(ch),
            ctx: ctx.clone(),
        };
        if let Some(ref_) = in_run.get(&ch) {
            u.kind = Some(AtomKind::AtomOpaque);
            u.leaf = None;
            u.ctx = Rc::new(UnitCtx {
                ref_: ref_.clone(),
                run: None,
                at: Some(ch),
                ..base.clone()
            });
        } else if is("t") {
            // A tab character in w:t is a tab: read shows it as one, and
            // the HTML sends it back as one (html: a literal tab is
            // AtomTab), so it compares as a w:tab does and stays in place
            // at its offset.
            for (i, c) in docx_model::text_content(ch).chars().enumerate() {
                let (kind, r) = if c == '\t' {
                    (AtomKind::AtomTab, '\0')
                } else {
                    (AtomKind::AtomChar, c)
                };
                out.push(Unit {
                    kind: Some(kind),
                    r,
                    off: i as i32,
                    ..u.clone()
                });
            }
            continue;
        } else if is("noBreakHyphen") {
            u.r = '\u{2011}';
        } else if is("softHyphen") {
            // read shows a soft hyphen as U+00AD (wt/docx-ruby-shy).
            u.r = '\u{ad}';
        } else if is("tab") || is("ptab") {
            u.kind = Some(AtomKind::AtomTab);
        } else if is("br") || is("cr") {
            // read shows a carriage return as a plain line break (B76).
            u.kind = Some(AtomKind::AtomBr);
            if let Some(t) = docx_model::attr(ch, "type") {
                u.br = docx_html::br_kind_from_docx(&Opt {
                    v: t.into_owned(),
                    ok: true,
                });
            }
        } else if is("delText")
            || is("fldChar")
            || is("instrText")
            || matches!(
                docx_model::classify(ch),
                LeafKind::KindObject | LeafKind::KindUnknown | LeafKind::KindWrapper
            )
        {
            return false;
        } else {
            continue;
        }
        out.push(u);
    }
    true
}

impl Env {
    /// linkHrefs maps the relationship ids of part (the one holding the
    /// paragraph: the main document, a header or a footer) to their targets,
    /// as read takes a hyperlink's href from them.
    pub(crate) fn link_hrefs(
        &self,
        part: &str,
    ) -> std::result::Result<std::collections::BTreeMap<String, String>, gostd::Error> {
        let rels = self.work().package().rels(part)?;
        Ok(rels
            .all()
            .into_iter()
            .map(|rel| (rel.id, rel.target))
            .collect())
    }
}

/// splitLinked splits seg, new content beside a piece kept in a hyperlink
/// to href, into the part outside the hyperlink and the part that goes
/// into it, unlinked (the hyperlink holds it): the atoms linking to href
/// at the end of seg when the piece follows it (atEnd), at its start when
/// the piece precedes it. A piece's own link is never a second hyperlink
/// beside it.
pub(crate) fn split_linked(
    seg: &[docx_html::Atom],
    href: &str,
    at_end: bool,
) -> (Vec<docx_html::Atom>, Vec<docx_html::Atom>) {
    if at_end {
        let i = seg
            .iter()
            .rposition(|a| !links_to(a, href))
            .map_or(0, |i| i + 1);
        return (seg[..i].to_vec(), unlinked(&seg[i..], href));
    }
    let i = seg
        .iter()
        .position(|a| !links_to(a, href))
        .unwrap_or(seg.len());
    (unlinked(&seg[..i], href), seg[i..].to_vec())
}

/// unlinked returns seg with the link to href taken off the atoms that
/// have it, for content placed inside a hyperlink to href.
pub(crate) fn unlinked(seg: &[docx_html::Atom], href: &str) -> Vec<docx_html::Atom> {
    let mut out = seg.to_vec();
    for a in &mut out {
        if a.link.ok && a.link.v == href {
            a.link = Opt::default();
        }
    }
    out
}

/// resolvedFmt is a run's resolved formatting (view.Styles.ResolvedRun)
/// in the HTML input's terms, a property switched off a reset.
pub(crate) fn resolved_fmt(r: &docx_view::RunFormat) -> docx_html::Fmt {
    let mut f = docx_html::Fmt {
        bold: r.bold,
        italic: r.italic,
        underline: r.underline,
        strike: r.strike,
        ..Default::default()
    };
    if !r.character_style.is_empty() {
        f.character_style = Opt {
            v: r.character_style.to_string(),
            ok: true,
        };
    }
    for (bit, off) in [
        (1, r.bold_off),
        (2, r.italic_off),
        (4, r.underline_off),
        (8, r.strike_off),
        (16, r.vert == "baseline"),
    ] {
        if off {
            f.resets |= bit;
        }
    }
    match r.vert {
        "superscript" => {
            f.vert_align = Opt {
                v: docx_html::SUPERSCRIPT,
                ok: true,
            }
        }
        "subscript" => {
            f.vert_align = Opt {
                v: docx_html::SUBSCRIPT,
                ok: true,
            }
        }
        _ => {}
    }
    if !r.highlight.is_empty()
        && r.highlight != "none"
        && let Ok(v) = docx_html::parse_highlight_color(&r.highlight)
    {
        f.highlight = Opt { v, ok: true };
    }
    if r.has_color {
        f.color = Opt {
            v: r.color,
            ok: true,
        };
    }
    if r.has_size {
        f.font_size = Opt {
            v: r.size,
            ok: true,
        };
    }
    if r.has_font
        && let Ok(v) = docx_html::parse_font_family(&r.font)
    {
        f.font_family = Opt { v, ok: true };
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use docx_html::Atom;

    /// units are the units of plain text s.
    fn units(s: &str) -> Vec<Unit> {
        let ctx = Rc::new(UnitCtx::default());
        s.char_indices()
            .map(|(off, r)| Unit {
                kind: Some(AtomKind::AtomChar),
                br: BrKind::default(),
                r,
                off: off as i32,
                leaf: None,
                ctx: ctx.clone(),
            })
            .collect()
    }

    /// An end inside a word of either side moves back to the word's edge.
    #[test]
    fn test_word_ends() {
        assert_eq!(
            word_ends(&units("a cat sat"), &units("a cow sat"), 3, 4),
            (2, 4)
        );
        assert_eq!(
            word_ends(&units("one two"), &units("one twofold"), 7, 0),
            (4, 0)
        );
        assert_eq!(word_ends(&units("one."), &units("one, two."), 3, 1), (3, 1));
    }

    #[test]
    fn test_aligned_unit() {
        // Three kept before, two after, four old and one new between.
        let at: Vec<i64> = (0..6).map(|j| aligned_unit(j, 3, 2, 9, 6)).collect();
        assert_eq!(at, [0, 1, 2, 3, 7, 8]);
        assert_eq!(aligned_unit(4, 2, 0, 2, 6), 1);
        assert_eq!(aligned_unit(0, 0, 3, 3, 6), 0);
        assert_eq!(aligned_unit(0, 0, 0, 0, 2), -1);
    }

    /// The atoms linking to the href beside the kept piece go in, unlinked.
    #[test]
    fn test_split_linked() {
        let atom = |text: &str, href: &str| Atom {
            text: text.into(),
            link: Opt {
                v: href.into(),
                ok: !href.is_empty(),
            },
            ..Default::default()
        };
        let show = |seg: &[Atom]| {
            seg.iter()
                .map(|a| format!("{}:{}", a.text, a.link.v))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let seg = [
            atom("a", "x"),
            atom("b", ""),
            atom("c", "x"),
            atom("d", "x"),
        ];
        let (first, second) = split_linked(&seg, "x", true);
        assert_eq!(
            (show(&first), show(&second)),
            ("a:x b:".into(), "c: d:".into())
        );
        let (first, second) = split_linked(&seg, "x", false);
        assert_eq!(
            (show(&first), show(&second)),
            ("a:".into(), "b: c:x d:x".into())
        );
    }
}
