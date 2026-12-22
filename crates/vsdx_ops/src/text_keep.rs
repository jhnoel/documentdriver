use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// replaceInStored returns the Text element text.replace writes for a
/// shape whose shown Text is stored (its own, or its master's when the
/// shape shows the master's text and the element can be copied into
/// the page, portableText), of which body is the parse: the stored
/// element with only the matched spans replaced by with, so its
/// markers, its other text nodes and, inside a text or CDATA node that
/// changes, the stored bytes around each span (keepRawText, keepCDATA)
/// stay as stored: a CR LF, a character reference or an unescaped >
/// elsewhere is not rewritten (hunt7 #8). A match that crosses from one
/// text node to another drops what lies between them: the cp markers of
/// the runs the replace merges into the first (as applyReplace does), tp
/// markers, comments and processing instructions; when what follows the
/// merged run (a break, a field, the next paragraph) was under the
/// dropped cp, that marker goes back where the run ends. It reports
/// false, for the caller to emit the whole element, when stored is
/// nil, the stored text nodes do not spell body's text, a match crosses
/// an element other than a cp or tp marker (a pp marker the next
/// paragraph takes, or an unknown element), a put-back marker would cut
/// a reference or a CDATA section, or the edited element does not read
/// back as applyReplace's body (the final check).
pub(crate) fn replace_in_stored(stored: impl Into<Option<Node>>, body: &vsdx_text::Body, matches: &[ReplaceMatch], with: &str) -> Option<Vec<u8>> {
    todo!()
}

/// needsMark reports whether the run after the run match m ends in,
/// in body order (in its paragraph or the next one), is under that
/// run's cp while the run m starts in is under another: dropping the
/// marker of the end run would move that run's format too.
pub(crate) fn needs_mark(body: &vsdx_text::Body, m: ReplaceMatch) -> bool {
    todo!()
}

/// keepMark returns b, the stored bytes of a text node (a CDATA
/// section when cdata) decoding to want, with mark inserted where tail
/// bytes of want remain after it; a cut that falls inside a reference,
/// or inside a CDATA section, reports false.
pub(crate) fn keep_mark(b: &str, want: &str, mark: &[u8], tail: i64, cdata: bool) -> Option<String> {
    todo!()
}

/// storedForm returns body as a Text element holding it reads back:
/// without empty text runs (they store nothing), and with a last
/// paragraph left with no runs dropped and the body marked terminated
/// (its line feed is what stays of it).
pub(crate) fn stored_form(body: &vsdx_text::Body) -> vsdx_text::Body {
    todo!()
}

/// droppable reports whether n, lying inside a match that crosses text
/// nodes, can go with the replaced text: a text or CDATA node, a
/// comment, a processing instruction, or a cp or tp marker of the Visio
/// main namespace.
pub(crate) fn droppable(n: Node) -> bool {
    todo!()
}

/// portableText reports whether eff, a master shape's Text, can be
/// copied as stored into page shape node: it is in node's namespace,
/// and neither it nor any element in it has a prefixed name or an
/// attribute in a namespace other than xml's (which the page part
/// might not declare), nor declares a namespace.
pub(crate) fn portable_text(eff: Node, node: Node) -> bool {
    todo!()
}

/// keepCDATA returns the bytes of a CDATA node, stored as raw, whose
/// text have becomes want: the common start and end of have and want
/// stay in CDATA sections as stored, and only the text between them is
/// written as escaped text. The section's own delimiters are cut from
/// raw (whose content is have) and reused around each kept part.
pub(crate) fn keep_cdata(raw: &str, have: &str, want: &str) -> String {
    todo!()
}

/// keepRawText returns the bytes of a text node whose stored bytes raw
/// decode to have and whose new decoded text is want: the stored bytes
/// of the longest common start and end of have and want are kept, and
/// only the text between them is escaped anew (xmlscan.EscapeText).
/// When a cut cannot be placed on a boundary of raw (inside a
/// reference), it returns fallback, the node as emitted.
pub(crate) fn keep_raw_text(raw: &str, have: &str, want: &str, fallback: &str) -> String {
    todo!()
}

/// commonEnds returns the lengths p and s of the longest common start
/// and end of have and want, not overlapping in either and each ending
/// on a rune boundary of both.
pub(crate) fn common_ends(have: &str, want: &str) -> (i64, i64) {
    todo!()
}

/// rawCut returns the offset in raw (stored text bytes decoding to
/// have) at which the decoded text splits as have[:at] and have[at:]:
/// raw[:cut] decodes to the first and raw[cut:] to the second. It
/// searches for the shortest prefix decoding to at least at bytes and
/// checks the few offsets after it (a reference or CR LF is at most a
/// dozen bytes), and reports false when none splits exactly.
pub(crate) fn raw_cut(raw: &str, have: &str, at: i64) -> Option<i64> {
    todo!()
}
