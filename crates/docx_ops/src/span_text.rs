use crate::*;
use gostd::fmt::q;
use gostd::strings;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// textEdit is one replacement: characters [cs, ce) of the paragraph's
/// final view become with. cs == ce is an insertion at that point.
///
/// (Go: `textEdit`)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextEditInner {
    pub(crate) cs: i64,
    pub(crate) ce: i64,
    pub(crate) with: String,
    /// sel and field name the plan fields of the selection and of with,
    /// for refusals ("select", "with"; "edits[1].select", ...).
    pub(crate) sel: String,
    pub(crate) field: String,
}

/// textTarget is the paragraph a text operation edits, in any story.
#[derive(Clone)]
pub(crate) struct TextTarget {
    pub(crate) part: String,
    pub(crate) p: Node,
    pub(crate) id: String,
    pub(crate) h: Rc<ooxml_edit::Handle>,
    /// ids allocates the part's revision ids, for split format records.
    pub(crate) ids: docx_build::ParaIdFn,
    /// beside: what is added next to a complex field's result goes beside
    /// the field, not into the result (text.insert).
    pub(crate) beside: bool,
    /// anchorAfter: text.insert's text goes after the text it is placed
    /// beside, not before it (anchorDirection).
    pub(crate) anchor_after: bool,
    /// edge: where text.insert's text goes among the markers at its point.
    pub(crate) edge: Edge,
}

impl Env {
    /// revision_ids allocates part's revision ids, for the split format
    /// records of an isolated span (docx_span::isolate's ids).
    pub(crate) fn revision_ids(&self, part: &str) -> docx_build::ParaIdFn {
        let (ws, part) = (self.work().clone(), part.to_string());
        Rc::new(move || ws.revision_id(&part))
    }

    /// textTargetOf resolves at and opens a region over the paragraph.
    pub(crate) fn text_target_of(
        &self,
        at: &ParagraphAddress,
    ) -> std::result::Result<TextTarget, gostd::Error> {
        let (part, p, id) = self.text_paragraph(at)?;
        self.text_target(part, p, id)
    }

    /// text_target opens a region over paragraph p of part, id its address.
    pub(crate) fn text_target(
        &self,
        part: String,
        p: Node,
        id: String,
    ) -> std::result::Result<TextTarget, gostd::Error> {
        let h = self
            .work()
            .core()
            .range(&part, &format!("paragraph {id}"), p, p)?;
        let ids = self.revision_ids(&part);
        Ok(TextTarget {
            part,
            p,
            id,
            h,
            ids,
            beside: false,
            anchor_after: false,
            edge: Edge::Joined,
        })
    }
}

/// hiddenClause is the not_found clause naming hidden deleted text, with
/// its leading " — ", when sel matches in paragraph para's all view
/// (model.All shows deleted text as well as current) but not in its
/// current view: only then does a deletion explain the miss. It is ""
/// otherwise, so a miss the deletion cannot explain is not misled. When
/// advise is set the clause also carries the advice to accept or reject
/// the deletion before editing that content.
pub(crate) fn hidden_clause(para: &docx_span::Para, sel: &str, advise: bool) -> String {
    if para.find(docx_model::View::All, sel).is_empty() {
        return String::new();
    }
    let mut clause = String::from(" — hidden deleted text is not selectable");
    if advise {
        clause.push_str("; accept or reject the deletion before editing that content");
    }
    clause
}

/// selectOne is the one match of sel in paragraph p's final view
/// (occurrence picks one of several), in final-view characters, and how
/// many matches there are.
pub(crate) fn select_one(
    p: Node,
    id: &str,
    sel: &str,
    occurrence: Option<&Whole>,
) -> std::result::Result<(i64, i64, i64), gostd::Error> {
    let para = docx_span::read(p);
    let ms = para.find(docx_model::View::Current, sel);
    let current = para.text(docx_model::View::Current);
    let n = ms.len() as i64;
    match (occurrence, ms.first()) {
        (_, None) => {
            let clause = hidden_clause(&para, sel, true);
            Err(reject("not_found", "select", format!("blocked in paragraph {id}: select matched nothing (current visible text: {}){clause}", q(&current))))
        }
        (Some(o), _) if o.0 > n as u64 => {
            Err(reject("not_found", "occurrence", format!("blocked in paragraph {id}: occurrence {} is out of range: select matched {n} times in this paragraph", o.0)))
        }
        (Some(o), _) => {
            // An occurrence is at least 1 (the operation's rule).
            let m = &ms[(o.0 - 1) as usize];
            Ok((m.start, m.end, n))
        }
        (None, Some(_)) if n > 1 => Err(Rejection {
            code: "ambiguous".into(),
            field: "select".into(),
            matches: n,
            msg: format!(
                "blocked in paragraph {id}: select matched {n} times in this paragraph — pass occurrence (1-based) or extend select with more context (current visible text: {})",
                q(&current)
            ),
            ..Default::default()
        }
        .into()),
        (None, Some(m)) => Ok((m.start, m.end, 1)),
    }
}

/// checkWith refuses replacement text the document cannot hold, at
/// field, naming the first character it cannot: one XML cannot store
/// (xmlscan.InvalidCharAt, in cli.CharFault's words), or a carriage
/// return, which XML can store but plain text gives no meaning (a line
/// break is \n).
pub(crate) fn check_with(field: &str, with: &str) -> std::result::Result<(), gostd::Error> {
    let bad = ooxml_xmlscan::invalid_char_at(with);
    if let Some(cr) = with.find('\r')
        && (bad < 0 || (cr as i64) < bad)
    {
        return Err(reject(
            "invalid_operation",
            field,
            format!(
                "{field} holds the character U+000D, which a document cannot store as text (a tab is \\t and a line break \\n)"
            ),
        ));
    }
    if bad >= 0 {
        return Err(reject(
            "invalid_operation",
            field,
            cli::char_fault(field, with),
        ));
    }
    Ok(())
}

/// comment_spans returns the all-view range of each comment that starts and
/// ends in paragraph para (at any depth), with the comment's number.
pub(crate) fn comment_spans(para: &docx_span::Para) -> HashMap<String, [i64; 2]> {
    let mut rest = para.segs.iter().peekable();
    let mut out = HashMap::new();
    let mut open: HashMap<String, i64> = HashMap::new();
    let mut off = 0;
    para.node.walk(&mut |n| {
        while let Some(s) = rest.next_if(|s| s.leaf == n) {
            off = s.end;
        }
        let id = || docx_model::attr_or(n, "id").into_owned();
        if docx_model::is_w(n, "commentRangeStart") {
            open.insert(id(), off);
        } else if docx_model::is_w(n, "commentRangeEnd")
            && let Some(s) = open.remove(&id())
        {
            out.insert(id(), [s, off]);
        }
        true
    });
    out
}

/// comment_part is the number of the comment n, a unit of an isolated span,
/// is a part of: an end of its range, or the run that holds its mark.
fn comment_part(n: Node) -> Option<String> {
    let part = if is_comment_mark(n) {
        docx_model::child_w(n, "commentReference")?
    } else {
        n
    };
    ["commentRangeStart", "commentRangeEnd", "commentReference"]
        .iter()
        .any(|l| docx_model::is_w(part, l))
        .then(|| docx_model::attr_or(part, "id").into_owned())
}

/// keep_comments moves the parts of comments among units, the content a
/// change takes away, to its ends: the comments stay, on what replaces it.
/// The result is the other units; none moved is None.
fn keep_comments(
    h: &ooxml_edit::Handle,
    units: &[Node],
) -> std::result::Result<Option<Vec<Node>>, gostd::Error> {
    let (parts, rest): (Vec<Node>, Vec<Node>) =
        units.iter().partition(|n| comment_part(**n).is_some());
    let (Some(&first), Some(&last)) = (rest.first(), rest.last()) else {
        return Ok(None);
    };
    if parts.is_empty() {
        return Ok(None);
    }
    let (starts, ends): (Vec<Node>, Vec<Node>) = parts
        .into_iter()
        .partition(|n| docx_model::is_w(*n, "commentRangeStart"));
    for n in starts {
        h.put_before(n, first)?;
    }
    for n in ends.into_iter().rev() {
        h.put_after(n, last)?;
    }
    Ok(Some(rest))
}

/// What stops an operation, named by action, whose selection crosses a
/// structure with the label, and what gets past it. A resolved comment is
/// still one: only deleting it helps.
pub(crate) fn crossing(label: &str, action: &str) -> String {
    if label == "comment" {
        return format!(
            "the selection crosses the edge of a comment — before {action}, delete the comment (comment.delete), or select text wholly inside or wholly outside it"
        );
    }
    format!(
        "the selection crosses a {label} that cannot be safely preserved — select text that leaves it out, or remove it before {action}"
    )
}

/// directGuard is the direct-mode refusal of a selection of para that
/// overlaps a tracked change (OpDef.DirectGuards).
pub(crate) fn direct_guard(
    para: &docx_span::Para,
    id: &str,
    s: docx_span::Span,
    field: &str,
) -> std::result::Result<(), gostd::Error> {
    for g in &para.segs {
        if g.start < s.end && g.end > s.start && g.wrap != docx_model::RevWrap::WrapNone {
            return Err(reject_pending(
                field,
                format!(
                    "blocked in paragraph {id}: the selection overlaps existing tracked changes — untracked replacement requires accepting or rejecting them first"
                ),
            ));
        }
    }
    Ok(())
}

impl TextTarget {
    /// isolate_from isolates s through t's handle, given para, the reading
    /// of the paragraph as it stands, and returns the reading after it. A
    /// failure is an operation's refusal; a span with content outside a run
    /// between its characters (span.HoldsStray) is unreadable_target (ruling
    /// B89).
    pub(crate) fn isolate_from(
        &self,
        para: docx_span::Para,
        s: docx_span::Span,
        field: &str,
    ) -> std::result::Result<(docx_span::Isolated, docx_span::Para), gostd::Error> {
        if docx_span::holds_stray(&para, s) {
            return Err(reject(
                "unreadable_target",
                field,
                format!(
                    "blocked in paragraph {}: the selection spans content outside a run, which read does not show and no operation edits; select the text on one side of it",
                    self.id
                ),
            ));
        }
        docx_span::isolate_from(&self.h, para, s, Some(&*self.ids)).map_err(|err| {
            if err.is(&docx_span::err_range()) {
                return err;
            }
            refuse_at(
                "operation_failed",
                field,
                format!(
                    "blocked in paragraph {}: the selection cannot be isolated",
                    self.id
                ),
                isolation_fault(&err),
            )
        })
    }
}

impl Env {
    /// checkSelection refuses a selection a replacement may not touch: a
    /// ruby's text, or an insertion point inside a ruby (rubyGuard), a
    /// blocking structure (a comment, field, drawing, note or content
    /// control) in it, and in direct mode a tracked change it overlaps.
    /// Direct mode takes a comment whose whole range the selection holds: it
    /// stays on the new text (keep_comments). para is the reading of t's
    /// paragraph as it stands; the result is the reading after the selection
    /// was isolated. comments are its comment_spans, for direct mode.
    pub(crate) fn check_selection(
        &self,
        t: &TextTarget,
        para: docx_span::Para,
        comments: &HashMap<String, [i64; 2]>,
        s: docx_span::Span,
        field: &str,
    ) -> std::result::Result<docx_span::Para, gostd::Error> {
        ruby_guard(&para, &t.id, s, field)?;
        if s.empty() {
            return Ok(para);
        }
        if self.mode.0 == MODE_DIRECT {
            direct_guard(&para, &t.id, s, field)?;
        }
        let (mut iso, para) = t.isolate_from(para, s, field)?;
        iso.units.retain(|n| {
            let range = comment_part(*n).and_then(|id| comments.get(&id));
            range.is_none_or(|c| c[0] < s.start || c[1] > s.end)
        });
        if let Some((label, _)) = iso.blocker().or_else(|| iso.crossed()) {
            return Err(reject(
                "operation_failed",
                field,
                format!(
                    "blocked in paragraph {}: {}",
                    t.id,
                    crossing(label, "editing this content")
                ),
            ));
        }
        Ok(para)
    }

    /// editText applies edits (non-overlapping, in final-view offsets of t's
    /// paragraph as it stands). Edits
    /// that would leave the text as it is are dropped first, so a plan that
    /// changes nothing writes nothing; every other one's selection is checked
    /// (checkSelection) before any is applied, both right to left so the offsets
    /// of those to the left stay valid. An exact redline is then made of all
    /// of them together (exactRedline).
    pub(crate) fn edit_text(
        &self,
        t: &TextTarget,
        edits: &[TextEditInner],
    ) -> std::result::Result<(), gostd::Error> {
        let para = docx_span::read(t.p);
        let current: Vec<char> = para.text(docx_model::View::Current).chars().collect();
        let mut live: Vec<&TextEditInner> = edits
            .iter()
            .filter(|e| {
                !current[e.cs as usize..e.ce as usize]
                    .iter()
                    .copied()
                    .eq(e.with.chars())
            })
            .collect();
        // Isolating a selection splits runs and moves no all-view offset, so
        // the comment ranges are read once.
        let comments = if self.mode.0 == MODE_DIRECT && !live.is_empty() {
            comment_spans(&para)
        } else {
            HashMap::new()
        };
        let mut reading = docx_span::Reading::new(para);
        // From the end: a run is split at each selection, and what follows the
        // selection moves to a run of its own, which is then short.
        gostd::sort::slice(&mut live, |a, b| a.cs > b.cs);
        for e in &live {
            let para = reading.window(docx_model::View::Current, e.cs, e.ce);
            let s = selection_of(&para, e);
            reading.put(self.check_selection(t, para, &comments, s, &e.sel)?);
        }
        for e in &live {
            self.replace_range(t, &mut reading, e)?;
        }
        if !self.exact() {
            return Ok(());
        }
        let ranges = written_ranges(&docx_span::read(t.p), &live);
        self.exact_redline(&t.h, &t.part, t.p, &ranges, &HashSet::new())
    }

    /// replaceRange applies one edit: the word diff between the selected text
    /// and with, each change a tracked deletion and insertion (right to left).
    /// reading is kept as the paragraph stands.
    pub(crate) fn replace_range(
        &self,
        t: &TextTarget,
        reading: &mut docx_span::Reading,
        e: &TextEditInner,
    ) -> std::result::Result<(), gostd::Error> {
        let (id, field) = (&t.id, &e.field);
        let para = reading.window(docx_model::View::Current, e.cs, e.ce);
        let old = para.chars(docx_model::View::Current, e.cs, e.ce);
        reading.put(para);
        let repl: Vec<char> = e.with.chars().collect();
        let changes = match docx_span::word_diff(&old, &repl) {
            Err(err) if err.is(&docx_span::err_diff_too_large()) => vec![docx_span::Change {
                a: 0,
                b: old.len() as i64,
                c: 0,
                d: repl.len() as i64,
            }],
            changes => changes?,
        };
        for c in &changes {
            if old[c.a as usize..c.b as usize].contains(&docx_span::OBJECT) {
                return Err(reject(
                    "operation_failed",
                    field,
                    format!(
                        "blocked in paragraph {id}: the replacement would remove an equation or other object (U+FFFC in the selected text) — keep it as U+FFFC in {field} at its place, or remove it with its own operation (equation.delete)"
                    ),
                ));
            }
            if repl[c.c as usize..c.d as usize].contains(&docx_span::OBJECT) {
                return Err(reject(
                    "operation_failed",
                    field,
                    format!(
                        "blocked in paragraph {id}: {field} holds U+FFFC where the selection has no object — {field} is plain text and cannot create an equation or other object"
                    ),
                ));
            }
        }
        for c in changes.iter().rev() {
            let text: String = repl[c.c as usize..c.d as usize].iter().collect();
            self.change(t, reading, e, e.cs + c.a, e.cs + c.b, &text)?;
        }
        Ok(())
    }

    /// change replaces final-view characters [a, b) of t's paragraph with
    /// text: a tracked deletion of the range (if any), then a tracked
    /// insertion of text wearing the run properties of the text it replaces
    /// or follows (typed.rs typing_rpr: "<b>bold text</b>", text -> words,
    /// gives "<b>words</b>"). Replacing, the text goes where the first
    /// replaced character was: after the replaced characters that share its
    /// hyperlink or direction wrapper, inside it when it has one
    /// (firstCharacterRange, rulings B8); text a replacement only adds goes
    /// into the direction wrapper of the replaced text beside it
    /// (besideDirection). [a, b) is a part of edit e. reading is kept as
    /// the paragraph stands.
    pub(crate) fn change(
        &self,
        t: &TextTarget,
        reading: &mut docx_span::Reading,
        e: &TextEditInner,
        a: i64,
        b: i64,
        text: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let field = &e.sel;
        let para = reading.window(docx_model::View::Current, a, b);
        let mut like = typing_r_pr(&para, a, a < b);
        let (point, link, join) = if a < b {
            let s = para.select(docx_model::View::Current, a, b)?;
            let (mut iso, mut cut) = t.isolate_from(para, s, field)?;
            if let Some(rest) = keep_comments(&t.h, &iso.units)? {
                iso.units = rest;
                *reading = docx_span::Reading::new(docx_span::read(t.p));
                cut = reading.window(docx_model::View::Current, a, b);
            }
            let unknown = iso.unknown();
            if let Some(u) = unknown.first()
                && text_under(&cut, &unknown)
            {
                return Err(reject(
                    "operation_failed",
                    field,
                    format!(
                        "blocked in paragraph {}: the replaced text is inside content the engine does not know ({}); it is left as it is",
                        t.id,
                        u.name()
                    ),
                ));
            }
            if alternate_text(&cut, s) {
                return Err(reject(
                    "operation_failed",
                    field,
                    format!(
                        "blocked in paragraph {}: the replaced text is inside content stored in several forms for different programs (mc:AlternateContent), which a text operation leaves as it is — select text outside it",
                        t.id
                    ),
                ));
            }
            if !text.is_empty() && crosses_direction(&cut, s) {
                return Err(refuse_direction(field, &t.id));
            }
            let (end, link) = first_character_range(&cut, s);
            let own = own_chars(self, &cut, s);
            let own_before = own_chars(
                self,
                &cut,
                docx_span::Span {
                    para: s.para,
                    start: s.start,
                    end,
                },
            );
            self.reviser().delete_units(&t.h, &iso.units)?;
            reading.renew(cut, s);
            (end - own_before, link, own == s.end - s.start)
        } else {
            let point = para.point(docx_model::View::Current, a)?;
            let mut link = beside_direction(&para, a, e.cs, e.ce);
            if e.cs == e.ce && t.anchor_after {
                link = self.anchor_direction(t, &para, a);
            }
            reading.put(para);
            if e.cs == e.ce && !t.anchor_after {
                let next = reading.window(docx_model::View::Current, a, a + 1);
                link = self.anchor_direction(t, &next, a);
                reading.put(next);
            }
            if a == e.cs && a < e.ce {
                // Added before the replaced text, text has the direction of
                // that text, not of the text before it.
                let first = reading.window(docx_model::View::Current, a, a + 1);
                link = beside_direction(&first, a, e.cs, e.ce);
                let own = typing_r_pr(&first, a, true);
                if sets_rtl(own) != sets_rtl(like) {
                    like = own;
                }
                reading.put(first);
            }
            (point, link, true)
        };
        if text.is_empty() {
            return Ok(());
        }
        // Text added before what stays of the replaced text goes right
        // before it, in the ranges that start there.
        let edge = if a == b && a == e.cs && a < e.ce {
            Edge::Leading
        } else {
            t.edge
        };
        let t = &TextTarget { edge, ..t.clone() };
        self.insert_text(t, reading, point, link, text, like, join, field)
    }
}

/// textUnder reports whether some segment of para lies under one of nodes.
pub(crate) fn text_under(para: &docx_span::Para, nodes: &[Node]) -> bool {
    para.segs
        .iter()
        .any(|s| s.start != s.end && nodes.iter().any(|n| docx_model::within(s.leaf, *n)))
}

/// alternate_text reports whether current text of para in all-view span s,
/// isolated there, lies in an mc:AlternateContent, whose text a deletion
/// leaves as it is.
fn alternate_text(para: &docx_span::Para, s: docx_span::Span) -> bool {
    para.segs.iter().any(|g| {
        g.start != g.end
            && g.start >= s.start
            && g.end <= s.end
            && g.wrap != docx_model::RevWrap::WrapDel
            && docx_span::in_alternate(g.leaf, para.node)
    })
}

/// ownChars counts the all-view characters of s inside the author's own
/// pending insertion: deleting them removes them.
pub(crate) fn own_chars(env: &Env, para: &docx_span::Para, s: docx_span::Span) -> i64 {
    para.segs
        .iter()
        .filter(|g| {
            g.start >= s.start
                && g.end <= s.end
                && g.start < g.end
                && g.wrap != docx_model::RevWrap::WrapDel
                && env.reviser().own_insertion(g.leaf).is_some()
        })
        .map(|g| g.end - g.start)
        .sum()
}

/// typingRPr returns the run properties new text at final-view character
/// a takes: the replaced text's (replacing), else those of the text just
/// before a, else just after; nil for none. Inserted, it passes over
/// breaks to the nearest text before a, else after it (read shows a
/// break beside text in that text's formatting, never its own run's);
/// only a paragraph of breaks alone gives a break's. Text of a ruby's
/// annotation (w:rt) never gives them: its ruby's base text does
/// (rubyBaseRPr).
pub(crate) fn typing_r_pr(para: &docx_span::Para, a: i64, replacing: bool) -> Option<Node> {
    let i = if replacing { a } else { beside_text(para, a) };
    let at = para.offset(docx_model::View::Current, i)?;
    let s = para.segs.iter().find(|s| s.start <= at && at < s.end)?;
    let run = s.run?;
    if let Some(rt) = enclosing_w(run, para.node, "rt") {
        return ruby_base_r_pr(para, rt);
    }
    docx_model::child_w(run, "rPr")
}

/// besideText is the final-view character of para whose run properties
/// text inserted at a takes: the nearest before a that is not a break,
/// else the nearest after it, else the one just before (or after) a;
/// -1 for an empty paragraph.
pub(crate) fn beside_text(para: &docx_span::Para, a: i64) -> i64 {
    let current = docx_model::View::Current;
    if let Some(i) = para.beside(current, a, &|c| c != '\n') {
        return i;
    }
    if a > 0 {
        a - 1
    } else if para.offset(current, a).is_some() {
        a
    } else {
        -1
    }
}

/// enclosingW is the w:<local> element that holds n inside paragraph p,
/// or nil.
pub(crate) fn enclosing_w(n: Node, p: Node, local: &str) -> Option<Node> {
    let mut a = n.parent();
    while let Some(w) = a.filter(|w| *w != p) {
        if docx_model::is_w(w, local) {
            return Some(w);
        }
        a = w.parent();
    }
    None
}

/// rubyBaseRPr returns the run properties of the first text of the base
/// (w:rubyBase) of the ruby whose annotation is rt, else those of the run
/// that holds the ruby; nil for none.
pub(crate) fn ruby_base_r_pr(para: &docx_span::Para, rt: Node) -> Option<Node> {
    let ruby = rt.parent()?;
    if let Some(base) = docx_model::child_w(ruby, "rubyBase") {
        for s in &para.segs {
            if let Some(run) = s.run
                && s.start < s.end
                && docx_model::within(s.leaf, base)
            {
                return docx_model::child_w(run, "rPr");
            }
        }
    }
    let run = ruby.parent().filter(|run| docx_model::is_w(*run, "r"))?;
    docx_model::child_w(run, "rPr")
}

/// textless reports whether n occupies no text: properties and markers.
pub(crate) fn textless(n: Node) -> bool {
    !docx_model::is_element(n)
        || matches!(
            docx_model::classify(n),
            docx_model::LeafKind::KindProps | docx_model::LeafKind::KindMarker
        )
}

/// edgeIn reports whether n is the last content of its parent (after: only
/// properties and markers follow it), or the first (only they precede it).
pub(crate) fn edge_in(n: Node, after: bool) -> bool {
    let step = |n: Node| {
        if after {
            n.next_sibling()
        } else {
            n.prev_sibling()
        }
    };
    let mut s = step(n);
    while let Some(sibling) = s {
        if !textless(sibling) {
            return false;
        }
        s = step(sibling);
    }
    true
}

/// isAlternate reports whether n is AlternateContent content or a branch.
pub(crate) fn is_alternate(n: Node) -> bool {
    ["AlternateContent", "Choice", "Fallback"]
        .iter()
        .any(|local| docx_model::is_local(n, local))
}

impl Env {
    /// placement returns where new runs go for all-view point off of t's
    /// paragraph (isolated there): beside the text just before it (after), or
    /// else just after it, climbing out of every wrapper the point is at the
    /// edge of, but never out of stay (a hyperlink or direction wrapper the
    /// text must go into; nil for none). The author's own pending insertion
    /// is entered (its text is edited in place); another author's revision wrapper the point falls
    /// inside is split there, the second half taking a fresh id, so the new
    /// insertion never nests in it; mc:AlternateContent and unknown elements
    /// are kept whole. For t.beside the point at the edge of a complex
    /// field's result is climbed out of the field too (besideField). para is
    /// the reading of the paragraph as it stands.
    pub(crate) fn placement(
        &self,
        t: &TextTarget,
        para: &docx_span::Para,
        off: i64,
        stay: Option<Node>,
    ) -> std::result::Result<(Node, Option<Node>), gostd::Error> {
        let shown = || para.segs.iter().filter(|s| s.start != s.end);
        let left = shown().rfind(|s| s.end <= off).map(|s| (s, true));
        let right = || shown().find(|s| s.start >= off).map(|s| (s, false));
        let (seg, after) = match stay.filter(|w| sets_direction(*w)) {
            Some(w) => {
                // Text before the point that is not the wrapper's: beside
                // its text after the point, or alone in it emptied.
                let held = |s: &(&docx_model::Segment, bool)| within(s.0.leaf, w);
                match left.filter(held).or_else(|| right().filter(held)) {
                    Some(at) => at,
                    None => return Ok((w, None)),
                }
            }
            None => match left.or_else(right) {
                Some(at) => at,
                None => return Ok((t.p, None)),
            },
        };
        let mut n = seg.run.unwrap_or(seg.leaf);
        let parent = loop {
            if t.beside {
                n = beside_field(t.p, n, after);
            }
            let Some(w) = n.parent() else {
                return Err(gostd::errors::new("text: the anchor is detached"));
            };
            if w == t.p
                || Some(w) == stay
                || docx_model::is_w(w, "ins") && docx_model::attr_or(w, "author") == self.author
            {
                break w;
            }
            if is_alternate(w)
                || docx_model::classify(w) == docx_model::LeafKind::KindUnknown
                || docx_model::is_w(w, "r")
            {
                n = w;
                continue;
            }
            if docx_model::is_rev_ins(w) || docx_model::is_rev_del(w) {
                if !edge_in(n, after) {
                    self.split_revision(t, w, n, after)?;
                }
                n = w;
                continue;
            }
            if !edge_in(n, after) {
                break w;
            }
            n = w;
        };
        Ok((
            parent,
            if after {
                docx_model::next_element(n)
            } else {
                Some(n)
            },
        ))
    }

    /// splitRevision splits revision wrapper w beside its child n (after it,
    /// or before it) and gives the second half a fresh revision id.
    pub(crate) fn split_revision(
        &self,
        t: &TextTarget,
        w: Node,
        n: Node,
        after: bool,
    ) -> std::result::Result<(), gostd::Error> {
        self.split_revision_in(&t.h, &t.part, w, n, after)
    }

    /// split_revision_in is split_revision in part, through h.
    pub(crate) fn split_revision_in(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        part: &str,
        w: Node,
        n: Node,
        after: bool,
    ) -> std::result::Result<(), gostd::Error> {
        let mut i = w
            .children()
            .iter()
            .position(|c| *c == n)
            .map_or(-1, |i| i as i64);
        if after {
            i += 1;
        }
        let right = h.split_at(w, i, None)?;
        if docx_model::attr(right, "id").is_none() {
            return Ok(());
        }
        let id = self.work().revision_id(part)?;
        for a in right.attrs() {
            if a.name == "id" || a.name.ends_with(":id") && !a.name.starts_with("xmlns:") {
                return h.set_node_attr(right, a.name, &id);
            }
        }
        Ok(())
    }

    /// insertText inserts text at all-view point off of t's paragraph as one
    /// new run (tabs and breaks as w:tab and w:br) with a copy of like (run
    /// properties, nil for none; a pending format change is not copied), and
    /// records it (Reviser.InsertPlaced; join lets it extend the author's own
    /// insertion beside it). stay is placement's: a hyperlink the run goes
    /// into, or nil. reading is kept as the paragraph stands.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_text(
        &self,
        t: &TextTarget,
        reading: &mut docx_span::Reading,
        off: i64,
        stay: impl Into<Option<Node>>,
        text: &str,
        like: impl Into<Option<Node>>,
        join: bool,
        field: &str,
    ) -> std::result::Result<(), gostd::Error> {
        self.insert_runs(
            t,
            reading,
            off,
            stay,
            &[RunPiece {
                text: text.into(),
                note: None,
            }],
            like,
            join,
            field,
        )
    }
}

/// runPiece is one new run of an insertion: text, or (note set) the
/// reference of a new footnote or endnote.
#[derive(Clone, Default)]
pub(crate) struct RunPiece {
    pub(crate) text: String,
    pub(crate) note: Option<docx_build::Note>,
}

impl Env {
    /// insertRuns inserts pieces at all-view point off of t's paragraph, one
    /// new run each, in order: a text run wears a copy of like, a note
    /// reference run its note's run properties. They are recorded as one
    /// insertion (Reviser.InsertPlaced; join lets it extend the author's own
    /// insertion beside it). An insertion point that cannot be isolated is
    /// refused at field, the field that placed it. stay is placement's.
    /// reading is kept as the paragraph stands.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_runs(
        &self,
        t: &TextTarget,
        reading: &mut docx_span::Reading,
        off: i64,
        stay: impl Into<Option<Node>>,
        pieces: &[RunPiece],
        like: impl Into<Option<Node>>,
        join: bool,
        field: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let like = like.into();
        let point = docx_span::Span {
            para: t.p,
            start: off,
            end: off,
        };
        let (_, para) = docx_span::isolate_from(
            &t.h,
            reading.window(docx_model::View::All, off, off),
            point,
            Some(&*t.ids),
        )
        .map_err(|err| {
            refuse_at(
                "operation_failed",
                field,
                format!(
                    "blocked in paragraph {}: the insertion point cannot be isolated",
                    t.id
                ),
                isolation_fault(&err),
            )
        })?;
        let stay = stay.into();
        let place = self.placement(t, &para, off, stay)?;
        let (parent, before) = beside_markers(t.p, place, stay, t.edge);
        let mut runs = Vec::with_capacity(pieces.len());
        for pc in pieces {
            let mut frag = b"<w:r>".to_vec();
            let mut kept = Vec::new();
            if let Some(note) = &pc.note {
                frag.extend(note.run_properties.as_bytes());
                frag.extend(note.reference().as_bytes());
            } else {
                if let Some(like) = like {
                    frag.extend(format!("<{}>", like.name()).as_bytes());
                    for c in like
                        .elements_seq()
                        .filter(|c| !docx_model::is_w(*c, "rPrChange"))
                    {
                        frag.extend(c.bytes());
                        kept.push(c);
                    }
                    frag.extend(format!("</{}>", like.name()).as_bytes());
                }
                write_run_text(&mut frag, &pc.text);
            }
            frag.extend(b"</w:r>");
            let run = parse_element(&t.h, parent, &frag, "text: the new run does not parse")?;
            if like.is_some()
                && pc.note.is_none()
                && let Some(rpr) = docx_model::child_w(run, "rPr")
            {
                t.h.workspace().record_copies(rpr, &kept);
            }
            t.h.place_at(parent, run, before)?;
            runs.push(run);
        }
        self.reviser().insert_placed(&t.h, &runs, join)?;
        reading.renew(para, point);
        Ok(())
    }
}

/// parse_element parses frag, one element with the w prefix, as a new
/// detached element for placement under at; msg says what does not parse.
pub(crate) fn parse_element(
    h: &ooxml_edit::Handle,
    at: Node,
    frag: &[u8],
    msg: &str,
) -> std::result::Result<Node, gostd::Error> {
    let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
    match h.workspace().parse(at, frag, &ns) {
        Ok(nodes) if nodes.len() == 1 => Ok(nodes[0]),
        Ok(_) => Err(gostd::errors::new(msg)),
        Err(err) => Err(gostd::errors::wrapping(
            format!("{msg}\n{err}"),
            vec![gostd::errors::new(msg), err],
        )),
    }
}

/// writeRunText writes text as a run's content: w:t for characters, w:tab
/// for "\t", w:br for "\n", and for U+00AD and U+2011 the hyphen element
/// Word stores (build.HyphenElement), as read shows one.
pub(crate) fn write_run_text(b: &mut Vec<u8>, mut text: &str) {
    while !text.is_empty() {
        let i = text
            .find(|c| c == '\t' || c == '\n' || docx_build::HYPHEN_CHARS.contains(c))
            .unwrap_or(text.len());
        let (s, rest) = text.split_at(i);
        if !s.is_empty() {
            let space = strings::trim_space(s) != s;
            b.extend_from_slice(if space {
                b"<w:t xml:space=\"preserve\">"
            } else {
                b"<w:t>"
            });
            b.extend(ooxml_tree::escape_text(s));
            b.extend(b"</w:t>");
        }
        let mut chars = rest.chars();
        match chars.next() {
            None => break,
            Some('\t') => b.extend(b"<w:tab/>"),
            Some('\n') => b.extend(b"<w:br/>"),
            Some(r) => b.extend(docx_build::hyphen_element(r).unwrap_or_default().as_bytes()),
        }
        text = chars.as_str();
    }
}

/// spanFind is every non-overlapping match of sel in p's final view.
pub(crate) fn span_find(p: Node, sel: &str) -> Vec<docx_span::Match> {
    docx_span::read(p).find(docx_model::View::Current, sel)
}

/// writtenRanges returns the all-view ranges, first to last, of the new
/// text of edits, which are applied and in order from the last to the
/// first: a selection replaced by nothing has none, nor has an insertion.
/// para is the reading of the paragraph as it stands.
fn written_ranges(para: &docx_span::Para, edits: &[&TextEditInner]) -> Vec<[i64; 2]> {
    let to = para.offsets(docx_model::View::Current);
    let mut out = Vec::new();
    let mut moved = 0;
    for e in edits.iter().rev() {
        let n = e.with.chars().count() as i64;
        let at = e.cs + moved;
        moved += n - (e.ce - e.cs);
        if n > 0 && e.cs < e.ce {
            out.push([to[at as usize], to[(at + n - 1) as usize] + 1]);
        }
    }
    out
}

/// selectionOf is the all-view span in para of edit e (a point for an
/// insertion).
pub(crate) fn selection_of(para: &docx_span::Para, e: &TextEditInner) -> docx_span::Span {
    let p = para.node;
    let nowhere = docx_span::Span {
        para: p,
        start: 0,
        end: 0,
    };
    if e.cs == e.ce {
        return para
            .point(docx_model::View::Current, e.cs)
            .map_or(nowhere, |off| docx_span::Span {
                para: p,
                start: off,
                end: off,
            });
    }
    para.select(docx_model::View::Current, e.cs, e.ce)
        .unwrap_or(nowhere)
}
