use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl TextReplaceSpec {
    /// Run implements text.replace: it replaces exact text in a shape's
    /// plain text (at a shape) or in every shape of a page in paint order
    /// (at a page), keeping the formatting of the run where a match starts.
    /// With occurrence it replaces that one match (1-based, across the
    /// scope in order), with all it replaces every match, and with neither
    /// a scope with more than one match is ambiguous and a scope with none
    /// is not_found at select. Only the shape's Text changes, and in it
    /// only the matched spans (replaceInStored). A shape showing its
    /// master's text gains a local Text only, the master's stored Text
    /// with the spans replaced, and no local Character or Paragraph rows;
    /// a replace that gives back the text the input showed puts the
    /// input's own Text back (none, for a shape that showed its
    /// master's). A match crossing a paragraph or line break or touching
    /// a field is operation_failed at select. Changed: the shapes written.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// replaceAddress resolves s.At through aliases to a shape or page
/// address (with what may follow them, $p/s5): an unknown alias is
/// not_found at at, a master address is operation_failed at at, and
/// anything else is not a shape or page address at at.
pub(crate) fn replace_address(at: &str, aliases: &std::collections::BTreeMap<String, String>) -> std::result::Result<(String, vsdx_vsd::Address), gostd::Error> {
    todo!()
}

/// replacePage is the loaded page a text.replace scans: the document
/// and resolver opened once for the whole scan, and the working tree
/// of the page part, so a scan costs one open and one page walk per
/// pass instead of one per shape.
#[derive(Clone)]
pub(crate) struct ReplacePage {
    pub(crate) res: Rc<vsdx_inherit::Resolver>,
    pub(crate) root: Node,
    pub(crate) addr: String,
}

/// loadReplacePage returns, through the workspace's document (ws.Doc,
/// which has the pages earlier ops added), the page
/// of address a (a shape's container, or the page itself) from the
/// working tree: a stencil is operation_failed at at, a missing page
/// is not_found at at, and a page with no part or a part that is not
/// PageContents is unreadable_target.
pub(crate) fn load_replace_page(ws: &vsdx_edit::Workspace, a: &vsdx_vsd::Address, resolved: &str) -> std::result::Result<ReplacePage, gostd::Error> {
    todo!()
}

/// replaceShape is one shape a text.replace may write: its address,
/// its node in the working tree, its resolver shape and the page's
/// resolver, the shown body and formats, and where the shown Text came
/// from.
#[derive(Clone)]
pub(crate) struct ReplaceShape {
    pub(crate) addr: String,
    pub(crate) node: Node,
    pub(crate) shape: Rc<vsdx_inherit::Shape>,
    pub(crate) res: Rc<vsdx_inherit::Resolver>,
    pub(crate) body: vsdx_text::Body,
    pub(crate) form: vsdx_text::Formats,
    pub(crate) origin: vsdx_inherit::Origin,
    pub(crate) matches: Vec<ReplaceMatch>,
    /// stored is the shown Text element as stored (replaceInStored):
    /// the shape's own, or its master's when it can be copied into
    /// the page (portableText); else nil.
    pub(crate) stored: Option<Node>,
}

/// storedText returns the shown Text eff of page shape node, of origin
/// origin, as replaceInStored edits it: the shape's own Text, or its
/// master's when portableText allows the copy; otherwise nil.
pub(crate) fn stored_text(eff: impl Into<Option<Node>>, origin: &str, node: Node) -> Option<Node> {
    todo!()
}

/// buildReplaceShape builds the replaceShape of node at address addr
/// from the page's resolver r: the shown body parsed once, the shown
/// formats of the shape (textSetFormats, as read shows them), and the
/// shown Text as stored (storedText).
pub(crate) fn build_replace_shape(node: impl Into<Option<Node>>, addr: &str, r: Option<&Rc<vsdx_inherit::Resolver>>) -> Rc<ReplaceShape> {
    todo!()
}

impl TextReplaceSpec {
    /// replaceShape runs text.replace at one shape: count the matches in
    /// its plain text, choose them, and write the one shape when a match
    /// is chosen.
    pub(crate) fn replace_shape(&self, ws: &vsdx_edit::Workspace, page: &ReplacePage, a: &vsdx_vsd::Address, resolved: &str) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }

    /// replacePage runs text.replace at a page: a first walk counts the
    /// matches of every shape in paint order without writing anything, a
    /// second walk collects the shapes the choice picks, and only then
    /// are they written, so an ambiguous or missing match writes nothing.
    /// A container, list or callout is skipped in both walks (chunk CC6),
    /// like a Foreign or guide shape, and never counted.
    pub(crate) fn replace_page(&self, ws: &vsdx_edit::Workspace, page: &ReplacePage, _arg2: &str) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// replaceIsShape reports whether n is a Shape element in a Visio
/// main namespace.
pub(crate) fn replace_is_shape(n: Node) -> bool {
    todo!()
}

/// replaceMatch is one occurrence of the selection in a body, as
/// (para, ks, os, ke, oe): the paragraph, the run where it starts and
/// the byte offset in that run, and the run where it ends and the byte
/// offset past it in that run.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ReplaceMatch {
    pub(crate) para: i64,
    pub(crate) ks: i64,
    pub(crate) os: i64,
    pub(crate) ke: i64,
    pub(crate) oe: i64,
}

/// replaceChoice is which matches of a scope are replaced: all of
/// them, or the one at index (0-based) in scope order.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ReplaceChoice {
    pub(crate) all: bool,
    pub(crate) index: i64,
}

/// replaceChoiceFor returns the choice for a scope of total matches: no
/// match is not_found at select, an occurrence past the matches is
/// not_found at select, more than one match without occurrence or all
/// is ambiguous at select with Matches set to total, and otherwise
/// the scope's one or all matches are chosen.
pub(crate) fn replace_choice_for(total: i64, occurrence: i64, all: bool, sel: &str) -> std::result::Result<ReplaceChoice, gostd::Error> {
    todo!()
}

/// replaceSelected returns the matches of one shape, whose matches
/// start at cumulative in scope order, that choice picks.
pub(crate) fn replace_selected(matches: &[ReplaceMatch], cumulative: i64, choice: ReplaceChoice) -> Vec<ReplaceMatch> {
    todo!()
}

/// replaceSegment maps a byte range of the plain text to its source:
/// a run, a line break or a paragraph separator.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ReplaceSegment {
    pub(crate) kind: i64,
    pub(crate) start: i64,
    pub(crate) para: i64,
    pub(crate) item: i64,
    pub(crate) n: i64,
}

/// segment kinds of replaceSegment.
pub(crate) const SEGMENT_RUN: i64 = 0;

pub(crate) const SEGMENT_BREAK: i64 = 1;

pub(crate) const SEGMENT_PARA: i64 = 2;

gostd::sentinel! {
    /// errReplaceCrossing is reported when a match crosses a paragraph or
    /// line break or touches a field, which replacing text in the run
    /// where it starts cannot keep.
    pub(crate) fn err_replace_crossing = "text.replace: match crosses a paragraph or line break or touches a field"
}

/// replaceMatches returns every non-overlapping occurrence of sel in
/// body's plain text (text.Plain) in order, as run ranges, or
/// errReplaceCrossing when one crosses a break or a field.
pub(crate) fn replace_matches(body: &vsdx_text::Body, sel: &str) -> std::result::Result<Vec<ReplaceMatch>, gostd::Error> {
    todo!()
}

/// replaceLocate maps the plain-text byte range [a, z) to a
/// replaceMatch, failing with errReplaceCrossing when it covers a
/// paragraph or line break or a field run.
pub(crate) fn replace_locate(body: &vsdx_text::Body, segs: &[ReplaceSegment], a: i64, z: i64) -> std::result::Result<ReplaceMatch, gostd::Error> {
    todo!()
}

/// applyReplace returns a copy of body with matches replaced by with:
/// each match's replacement goes in the run where it starts, keeping
/// that run's formatting, and the runs it spans into are merged into
/// it, keeping what follows the match in the last one.
pub(crate) fn apply_replace(body: &vsdx_text::Body, matches: &[ReplaceMatch], with: &str) -> vsdx_text::Body {
    todo!()
}

impl ReplaceShape {
    /// write replaces the shown text of st with matches replaced by with,
    /// changing only the shape's Text (edit.ReplaceText: its Character and
    /// Paragraph sections stay where and as stored). When the new text is
    /// the input's (replaceRestore), the input's own Text is put back
    /// instead (R2(b)), which for a shape that showed its master's text
    /// takes the local Text away. Otherwise the stored Text (its own or its
    /// master's) changes only in the matched spans (replaceInStored);
    /// failing that, the Text element is emitted from the new body under
    /// the shown formats (so cp and pp markers are kept).
    pub(crate) fn write(&self, ws: &vsdx_edit::Workspace, matches: &[ReplaceMatch], with: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// restore puts back the input's own Text and Character and Paragraph
    /// sections of st (edit.RestoreText) and reports true when body, the
    /// text after the replace, is the body the input showed (the same
    /// paragraphs, runs, cp, pp and field markers) and the shape's
    /// Character and Paragraph sections are still the input's: then the
    /// input's bytes read exactly as the text would. A shape the plan made,
    /// or whose input text the edit layer did not record, reports false.
    pub(crate) fn restore(&self, ws: &vsdx_edit::Workspace, body: &vsdx_text::Body) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}

/// sameBody reports whether a and b hold the same paragraphs with the
/// same pp markers and the same runs (text, cp, breaks and fields).
pub(crate) fn same_body(a: &vsdx_text::Body, b: &vsdx_text::Body) -> bool {
    todo!()
}

/// textSections returns the bytes of node's own Character and Paragraph
/// Sections in document order.
pub(crate) fn text_sections(node: Node) -> Vec<u8> {
    todo!()
}

/// replaceWriteErr returns err of an edit-layer call of text.replace
/// in the contract's terms: a missing shape is not_found at at, an
/// unreadable part stays unreadable_target, anything else is
/// operation_failed at at; nil stays nil.
pub(crate) fn replace_write_err(err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
