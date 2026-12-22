use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ReplaceParagraph is paragraph.replace (docxdriver's replace_paragraph).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ReplaceParagraph {
    #[tag(json = "at")]
    pub at: ParagraphAddress,
    #[tag(json = "html", chars = "xml")]
    pub html: String,
    #[tag(json = "delete", doc = "Addresses of the equations and placeholders of the paragraph that `html` leaves out on purpose.", default_ = "[]")]
    pub delete: Vec<String>,
}

impl Spec for ReplaceParagraph {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opParagraphReplace is paragraph.replace's entry in the operation table.
// PORT: the Go variable opParagraphReplace (run_paragraph_replace.go:29); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_paragraph_replace() -> OpDef {
    todo!()
}

/// The refusals of a paragraph whose content paragraph.replace cannot
/// keep whole, in both modes (replaceBlocker, model.Placeholders): their
/// Gist is the words of the message.
// PORT: the Go variable refuseSplitField (run_paragraph_replace.go:41); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn refuse_split_field() -> Refusal {
    todo!()
}

// PORT: the Go variable refuseRevision (run_paragraph_replace.go:43); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn refuse_revision() -> Refusal {
    todo!()
}

// PORT: the Go variable refuseComment (run_paragraph_replace.go:45); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn refuse_comment() -> Refusal {
    todo!()
}

/// kept is one existing piece of the paragraph the html sends back: an
/// equation or a placeholder, by address, with the nodes that are it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Kept {
    pub(crate) ref_: String,
    pub(crate) nodes: Vec<Node>,
    /// inRun: nodes[0] is an object inside a run, isolated into a run of
    /// its own before anything else changes.
    pub(crate) in_run: bool,
}

impl ReplaceParagraph {
    /// Run replaces the current content of a paragraph of the main document
    /// or of a header or footer (storyParagraph), keeping its properties, its paragraph mark and its id (typed.rs
    /// replace_paragraph_typed). The html is the paragraph's content as read
    /// shows it: equations and placeholders it sends back by their data-ref
    /// stay (byte for byte), what delete lists is deleted, and anything else
    /// it leaves out is refused (docs/contract.md, section 7). Bare inline
    /// content takes the direct run formatting every run of the paragraph
    /// shares, in both modes (docxdriver gives it in track mode only, W4);
    /// a <p> or heading sets the paragraph's style and CSS. A <footnote> or
    /// <endnote> is a new note (noteWriter); an existing note's reference is a
    /// placeholder, kept like the others.
    ///
    /// Old content goes as the author's deletions and new content in as the
    /// author's insertions, each new segment beside the kept piece after it,
    /// so rejecting gives the input back; direct mode accepts exactly those.
    /// The unchanged start and end of the content stay in both modes (track
    /// mode to whole words, splitting the runs they cut).
    /// Kept pieces moved out of their order can only be made directly.
    /// Paragraphs holding others' tracked changes or comment ranges are
    /// refused, as docxdriver refuses them.
    ///
    /// In track mode a replacement that changes nothing (read's own markup
    /// sent back) writes nothing, as in direct mode: unchanged makes it
    /// directly on a private copy first.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// replaceTarget is where replace works: paragraph p (address id) of
/// part, through h, or a new region over p when h is nil. link and note
/// stand for the part's link and note writers when set (a private copy
/// writes neither).
#[derive(Clone, Default)]
pub(crate) struct ReplaceTarget {
    pub(crate) part: String,
    pub(crate) id: String,
    pub(crate) p: Option<Node>,
    pub(crate) h: Option<Rc<ooxml_edit::Handle>>,
    pub(crate) link: Option<Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>>>,
    pub(crate) note: Option<Rc<dyn Fn(docx_build::NoteKind, &[docx_html::Atom]) -> std::result::Result<docx_build::Note, gostd::Error>>>,
    pub(crate) read_note: Option<Rc<dyn Fn(docx_build::NoteKind, &str) -> std::result::Result<docx_build::Note, gostd::Error>>>,
    /// read are the notes of the html's <aside data-notes> its references
    /// write (planNotes), nil for none.
    pub(crate) read: Option<Rc<docx_build::ReadNotes>>,
    /// reads are the reads of part shared by the operation's paragraphs;
    /// nil: the paragraph's own.
    pub(crate) reads: Option<Rc<PartReads>>,
}

impl ReplaceParagraph {
    /// unchanged reports whether paragraph.replace leaves paragraph p of part
    /// as it is: made directly on a private copy of p (inside a copy of its
    /// part's root start tag, never saved), with links only to relationships
    /// the part has and no new note, it gives p's own bytes back. Any refusal
    /// or failure there is "changed": the real run then refuses or writes as
    /// before.
    pub(crate) fn unchanged(&self, env: &Env, part: &str, p: Node, id: &str) -> bool {
        todo!()
    }

    /// replace replaces the content of the target paragraph (Run).
    pub(crate) fn replace(&self, env: &Rc<Env>, t: &mut ReplaceTarget) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// replaceContent replaces the content of the target paragraph (through
    /// h) but what ru keeps with atoms: the pieces sent
    /// (equations and placeholders, by address) stay or move, the rest goes
    /// (as the author's deletion when tracking), and the new content goes in
    /// beside the kept pieces (ordered) or after the old content in the
    /// html's order.
    pub(crate) fn replace_content(&self, env: &Env, h: &Rc<ooxml_edit::Handle>, t: &ReplaceTarget, atoms: &[docx_html::Atom], sent: &[String], pieces: &mut std::collections::BTreeMap<String, Kept>, ordered: bool, eq_template: &str, ru: &Reuse) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// cutRuns splits the runs of paragraph p (through h) at the all-view
/// offsets cuts (reuse.cuts), each into two runs with its properties: the
/// text, views and formatting stay. A cut span.Isolate refuses (inside an
/// alternate content, an unknown element, nested text) is left out, and
/// that run is rewritten whole.
pub(crate) fn cut_runs(h: &ooxml_edit::Handle, p: Node, cuts: &[i64]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// isKept reports whether atom a sends back existing content.
pub(crate) fn is_kept(a: &docx_html::Atom) -> bool {
    todo!()
}

/// trackDeletable reports whether a placeholder can be deleted as a
/// tracked change: its runs go into w:del (an object of a run, a complex
/// field) or are deleted inside it (a simple field).
pub(crate) fn track_deletable(ph: &docx_model::Placeholder) -> bool {
    todo!()
}

/// replaceBlocker is docxdriver's paragraph_blocker, less what the
/// placeholders now keep and the author's own pending insertions: a
/// comment range or reference, or another author's tracked change in the
/// content (paragraph-mark revisions concern the break and
/// stay): the refusal it makes, nil for none.
pub(crate) fn replace_blocker(p: Node, author: &str) -> Option<Refusal> {
    todo!()
}

/// inDocumentOrder reports whether sent lists its addresses in the order
/// their content has in the paragraph. Equations and placeholders are
/// numbered separately, so the order is the nodes'.
pub(crate) fn in_document_order(p: Node, sent: &[String], pieces: &std::collections::BTreeMap<String, Kept>) -> bool {
    todo!()
}

/// splitAtKept splits atoms at the kept pieces: n kept pieces give n+1
/// segments of new content.
pub(crate) fn split_at_kept(atoms: &[docx_html::Atom]) -> Vec<Vec<docx_html::Atom>> {
    todo!()
}

/// keptWithin reports whether n, inside paragraph p, is kept or lies in
/// a kept element (keep: what reuseContent keeps).
pub(crate) fn kept_within(p: Node, n: impl Into<Option<Node>>, keep: &std::collections::HashMap<Node, bool>) -> bool {
    todo!()
}

/// topChild is the child of p that holds n.
pub(crate) fn top_child(p: Node, n: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}

/// contentEnd is where content added after a paragraph's old content goes:
/// the element after its last content child (a run, a wrapper, an
/// equation: not properties or a marker), nil for its end; for a
/// paragraph without content, its first child after w:pPr (typed.rs
/// content_insert_point).
pub(crate) fn content_end(p: Node) -> Option<Node> {
    todo!()
}

/// isolateObject splits the run around obj, an object inside it, so that
/// obj stands in a run of its own (the run's properties copied to each
/// half), and returns that run.
pub(crate) fn isolate_object(h: &ooxml_edit::Handle, obj: Node) -> std::result::Result<Option<Node>, gostd::Error> {
    todo!()
}

/// deleteLive records the deletion of the live content of container c
/// (the paragraph, or a wrapper in it) but the kept nodes: runs and
/// equations go into the author's w:del, a complex field's character
/// and code runs with its result (a field not kept goes whole, and
/// model.Placeholders refuses a paragraph holding part of one);
/// hyperlinks, fields, smart tags, custom XML and bidi wrappers are
/// descended into; a content control,
/// ruby, alternate content or unknown element (a placeholder delete
/// lists) is removed outright, which track mode refused beforehand.
/// Markers and properties stay. Directly, a wrapper holding no kept node
/// goes with its content, unless it is or holds into, the wrapper the new
/// content goes into (reuse.in; nil for none).
pub(crate) fn delete_live(env: &Env, h: &Rc<ooxml_edit::Handle>, c: Node, keep: &std::collections::HashMap<Node, bool>, into: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// holdsAny reports whether n holds one of the kept nodes.
pub(crate) fn holds_any(n: Node, keep: &std::collections::HashMap<Node, bool>) -> bool {
    todo!()
}

/// fieldCode reports whether run r holds a complex field's character
/// (w:fldChar) or code (w:instrText): it is part of a field, and goes
/// when the field does.
pub(crate) fn field_code(r: Node) -> bool {
    todo!()
}

/// onlyProps reports whether run r holds nothing but properties and
/// markers (a bookmark's run, a field's code): it is not content.
pub(crate) fn only_props(r: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// replaceParagraphProperties gives p the style and paragraph CSS of the
/// html's block element where they differ from what it has, as one
/// tracked property change. A property p does not set directly whose
/// value is the one it inherits under that style is not written
/// (withoutInherited); one read shows on p that the block element leaves
/// out is removed, so p inherits it (omittedProperties, rulings B10). styles
/// are the document's, loaded once for the operation.
pub(crate) fn replace_paragraph_properties(env: &Env, h: &Rc<ooxml_edit::Handle>, p: impl Into<Option<Node>>, a: &docx_html::ParaAttrs, style: &str, styles: &docx_view::Styles) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// heldStyle returns the style id paragraph p's own w:pStyle names, or
/// "" when it names none.
pub(crate) fn held_style(p: Node) -> String {
    todo!()
}

/// mergeAttrs gives the existing property element old the attribute
/// values of n that differ from its own, keeping its other attributes: an
/// echo of read's CSS changes nothing. An exact line height read shows
/// in points is the same as an at-least one of the same height (read
/// writes both as points). An indent n holds is one whose shown value
/// changes (withoutShownIndent), so it is written even where old's twips
/// attribute already holds it (a character unit overrode them); it
/// replaces the attributes that state it another way and cancels a
/// character unit the paragraph inherits (writtenIndentForm, chars from
/// view.InheritedIndentChars). A length (build.ParagraphLength) is compared
/// by value, not text: one held as "18pt" is the 360 twips the html
/// gives, and stays as stored; a changed one is written in the form old
/// holds it in (model.FormatTwips). An alignment of start is left's other
/// name, as read shows it, and end right's (model.SideOf), so either
/// stays. A multiple (a w:line with no rule) drops
/// a rule other than auto, so the element never says two things about
/// one property.
pub(crate) fn merge_attrs(h: &ooxml_edit::Handle, old: impl Into<Option<Node>>, n: impl Into<Option<Node>>, chars: &[String]) -> std::result::Result<(), gostd::Error> {
    todo!()
}
