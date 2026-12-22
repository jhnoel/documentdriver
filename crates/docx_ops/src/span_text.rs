use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
    pub(crate) h: Option<Rc<ooxml_edit::Handle>>,
    /// ids allocates the part's revision ids, for split format records.
    pub(crate) ids: Rc<dyn Fn() -> std::result::Result<String, gostd::Error>>,
}

impl Env {
    /// textTargetOf resolves at and opens a region over the paragraph.
    pub(crate) fn text_target_of(&self, at: &ParagraphAddress) -> std::result::Result<TextTarget, gostd::Error> {
        todo!()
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
    todo!()
}

/// selectOne is the one match of sel in paragraph p's final view
/// (occurrence picks one of several), in final-view characters, and how
/// many matches there are.
pub(crate) fn select_one(p: Node, id: &str, sel: &str, occurrence: Option<&Whole>) -> std::result::Result<(i64, i64, i64), gostd::Error> {
    todo!()
}

/// checkWith refuses replacement text the document cannot hold, at
/// field, naming the first character it cannot: one XML cannot store
/// (xmlscan.InvalidCharAt, in cli.CharFault's words), or a carriage
/// return, which XML can store but plain text gives no meaning (a line
/// break is \n).
pub(crate) fn check_with(field: &str, with: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// commentSpans returns the all-view ranges of paragraph p the comment
/// ranges in it cover (typed.rs comment_spans, at any depth).
pub(crate) fn comment_spans(p: Node) -> Vec<[i64; 2]> {
    todo!()
}

/// directGuard is the direct-mode refusal of a selection that overlaps a
/// tracked change or a comment range (docxdriver's untracked replacement
/// guards; OpDef.DirectGuards).
pub(crate) fn direct_guard(p: Node, id: &str, s: docx_span::Span, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl TextTarget {
    /// isolate isolates s through t's handle, as an operation's refusal; a
    /// span with content outside a run between its characters
    /// (span.HoldsStray) is unreadable_target (ruling B89).
    pub(crate) fn isolate(&self, s: docx_span::Span, field: &str) -> std::result::Result<docx_span::Isolated, gostd::Error> {
        todo!()
    }
}

impl Env {
    /// checkSelection refuses a selection a replacement may not touch: a
    /// ruby's text, or an insertion point inside a ruby (rubyGuard), a
    /// blocking structure (a comment, field, drawing, note or content
    /// control) in it, and in direct mode a tracked change or comment range
    /// it overlaps.
    pub(crate) fn check_selection(&self, t: &TextTarget, s: docx_span::Span, field: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// editText applies edits (non-overlapping, in final-view offsets of t's
    /// paragraph as it stands). Edits
    /// that would leave the text as it is are dropped first, so a plan that
    /// changes nothing writes nothing; every other one's selection is checked
    /// (checkSelection) before any is applied, right to left so the offsets
    /// of those to the left stay valid.
    pub(crate) fn edit_text(&self, t: &TextTarget, edits: &[TextEditInner]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// replaceRange applies one edit: the word diff between the selected text
    /// and with, each change a tracked deletion and insertion (right to left).
    pub(crate) fn replace_range(&self, t: &TextTarget, e: &TextEditInner) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// change replaces final-view characters [a, b) of t's paragraph with
    /// text: a tracked deletion of the range (if any), then a tracked
    /// insertion of text wearing the run properties of the text it replaces
    /// or follows (typed.rs typing_rpr: "<b>bold text</b>", text -> words,
    /// gives "<b>words</b>"). Replacing, the text goes where the first
    /// replaced character was: after the replaced characters that share its
    /// hyperlink, inside that hyperlink when it has one (firstCharacterRange,
    /// rulings B8).
    pub(crate) fn change(&self, t: &TextTarget, a: i64, b: i64, text: &str, field: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// textUnder reports whether some segment of para lies under one of nodes.
pub(crate) fn text_under(para: &docx_span::Para, nodes: &[Node]) -> bool {
    todo!()
}

/// ownChars counts the all-view characters of s inside the author's own
/// pending insertion: deleting them removes them.
pub(crate) fn own_chars(env: &Env, para: &docx_span::Para, s: docx_span::Span) -> i64 {
    todo!()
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
    todo!()
}

/// besideText is the final-view character of para whose run properties
/// text inserted at a takes: the nearest before a that is not a break,
/// else the nearest after it, else the one just before (or after) a;
/// -1 for an empty paragraph.
pub(crate) fn beside_text(para: &docx_span::Para, a: i64) -> i64 {
    todo!()
}

/// enclosingW is the w:<local> element that holds n inside paragraph p,
/// or nil.
pub(crate) fn enclosing_w(n: Node, p: Node, local: &str) -> Option<Node> {
    todo!()
}

/// rubyBaseRPr returns the run properties of the first text of the base
/// (w:rubyBase) of the ruby whose annotation is rt, else those of the run
/// that holds the ruby; nil for none.
pub(crate) fn ruby_base_r_pr(para: &docx_span::Para, rt: Node) -> Option<Node> {
    todo!()
}

/// textless reports whether n occupies no text: properties and markers.
pub(crate) fn textless(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// edgeIn reports whether n is the last content of its parent (after: only
/// properties and markers follow it), or the first (only they precede it).
pub(crate) fn edge_in(n: Node, after: bool) -> bool {
    todo!()
}

/// isAlternate reports whether n is AlternateContent content or a branch.
pub(crate) fn is_alternate(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

impl Env {
    /// placement returns where new runs go for all-view point off of t's
    /// paragraph (isolated there): beside the text just before it (after), or
    /// else just after it, climbing out of every wrapper the point is at the
    /// edge of, but never out of stay (a hyperlink the text must go into; nil
    /// for none). The author's own pending insertion is entered (its text is
    /// edited in place); another author's revision wrapper the point falls
    /// inside is split there, the second half taking a fresh id, so the new
    /// insertion never nests in it; mc:AlternateContent and unknown elements
    /// are kept whole.
    pub(crate) fn placement(&self, t: &TextTarget, off: i64, stay: Node) -> std::result::Result<(Option<Node>, Option<Node>), gostd::Error> {
        todo!()
    }

    /// splitRevision splits revision wrapper w beside its child n (after it,
    /// or before it) and gives the second half a fresh revision id.
    pub(crate) fn split_revision(&self, t: &TextTarget, w: impl Into<Option<Node>>, n: Node, after: bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// insertText inserts text at all-view point off of t's paragraph as one
    /// new run (tabs and breaks as w:tab and w:br) with a copy of like (run
    /// properties, nil for none; a pending format change is not copied), and
    /// records it (Reviser.InsertPlaced; join lets it extend the author's own
    /// insertion beside it). stay is placement's: a hyperlink the run goes
    /// into, or nil.
    pub(crate) fn insert_text(&self, t: &TextTarget, off: i64, stay: impl Into<Option<Node>>, text: &str, like: impl Into<Option<Node>>, join: bool, field: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// runPiece is one new run of an insertion: text, or (note set) the
/// reference of a new footnote or endnote.
#[derive(Clone, Default)]
pub(crate) struct RunPiece {
    pub(crate) text: String,
    pub(crate) note: Option<Rc<docx_build::Note>>,
}

impl Env {
    /// insertRuns inserts pieces at all-view point off of t's paragraph, one
    /// new run each, in order: a text run wears a copy of like, a note
    /// reference run its note's run properties. They are recorded as one
    /// insertion (Reviser.InsertPlaced; join lets it extend the author's own
    /// insertion beside it). An insertion point that cannot be isolated is
    /// refused at field, the field that placed it. stay is placement's.
    pub(crate) fn insert_runs(&self, t: &TextTarget, off: i64, stay: impl Into<Option<Node>>, pieces: &[RunPiece], like: impl Into<Option<Node>>, join: bool, field: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// writeRunText writes text as a run's content: w:t for characters, w:tab
/// for "\t", w:br for "\n", and for U+00AD and U+2011 the hyphen element
/// Word stores (build.HyphenElement), as read shows one.
pub(crate) fn write_run_text(b: &mut Vec<u8>, text: &str) {
    todo!()
}

/// spanFind is every non-overlapping match of sel in p's final view.
pub(crate) fn span_find(p: Node, sel: &str) -> Vec<docx_span::Match> {
    todo!()
}

/// selectionOf is the all-view span of edit e (a point for an insertion).
pub(crate) fn selection_of(p: Node, e: &TextEditInner) -> docx_span::Span {
    todo!()
}
