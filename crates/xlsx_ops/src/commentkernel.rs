use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentElement returns a <comment> in prefix p ("" or "x:") on cell
/// ref by author authorID, its text one <t> (xml:space preserve; the
/// _xHHHH_ escape for characters XML cannot carry, sml.EscapeX).
pub fn comment_element(p: &str, ref_: &str, author_id: i64, text: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// textElement writes a comment's <text> holding text.
pub(crate) fn text_element(w: &mut ooxml_splice::Writer, p: &str, text: &str) {
    todo!()
}

/// NewComments returns a comments part in namespace ns with one author
/// and one comment (CommentElement), as Excel lays one out.
pub fn new_comments(ns: &str, author: &str, ref_: &str, text: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// AuthorElement returns an <author> in prefix p holding name.
pub fn author_element(p: &str, name: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// CommentsAdd returns the comments part xml (read as part) with comment
/// (a CommentElement) put into the commentList in row-major order:
/// before the first comment on a later cell (row, col), or last. When
/// author is not "", that <author> is appended to the authors list.
/// Self-closing lists are replaced by lists with content.
pub fn comments_add(xml: &str, part: &xlsx_sheet::CommentsPart, row: i64, col: i64, comment: &str, author: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// CommentsSetText returns the comments part xml with comment i's <text>
/// element (its first text child) replaced by one holding text, in that
/// element's prefix; the comment's attributes and its other children
/// (commentPr) are kept. A comment without a text child gets one, in the
/// comment's prefix, as its first child.
pub fn comments_set_text(xml: &str, part: &xlsx_sheet::CommentsPart, i: i64, text: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// tagPair returns the start and end tags of an element named name
/// with no attributes, written by splice.Writer, for wrapping content
/// that is already XML.
pub(crate) fn tag_pair(name: &str) -> std::result::Result<(String, String), gostd::Error> {
    todo!()
}

/// textString returns textElement's <text> in prefix p as a string.
pub(crate) fn text_string(p: &str, text: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// CommentsDelete returns the comments part xml with comment i taken
/// out; with dropAuthor, the last <author> too (the deleted comment's,
/// which no other comment names: no authorId shifts).
pub fn comments_delete(xml: &str, part: &xlsx_sheet::CommentsPart, i: i64, drop_author: bool) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// AuthorUnused reports whether comment i's author is the last of the
/// authors list and no other comment names it, so that deleting the
/// comment may drop it.
pub fn author_unused(part: &xlsx_sheet::CommentsPart, i: i64) -> bool {
    todo!()
}

/// The note shape's geometry. Excel anchors a new note one column to the
/// right of its cell and one row up (x:Anchor: left column, offset, top
/// row, offset, right column, offset, bottom row, offset; 0-based
/// columns and rows, offsets in pixels), two columns wide and four rows
/// high: apache-poi 45544.xlsx and 64759.xlsx, and closedxml
/// CommentAndButton.xlsx ("1, 15, 0, 2, 3, 15, 4, 5" for a note on A1).
/// Its size is Excel 2007's (45544.xlsx: width:96pt;height:55.5pt).
pub(crate) const NOTE_WIDTH: &str = "96pt";

/// The note shape's geometry. Excel anchors a new note one column to the
/// right of its cell and one row up (x:Anchor: left column, offset, top
/// row, offset, right column, offset, bottom row, offset; 0-based
/// columns and rows, offsets in pixels), two columns wide and four rows
/// high: apache-poi 45544.xlsx and 64759.xlsx, and closedxml
/// CommentAndButton.xlsx ("1, 15, 0, 2, 3, 15, 4, 5" for a note on A1).
/// Its size is Excel 2007's (45544.xlsx: width:96pt;height:55.5pt).
pub(crate) const NOTE_HEIGHT: &str = "55.5pt";

pub(crate) const MAX_ROW0: i64 = 1048575;

pub(crate) const MAX_COL0: i64 = 16383;

/// NoteAnchor returns the x:Anchor text of a new note on cell (row, col)
/// (1-based): Excel's placement, moved left or up where the grid ends.
pub fn note_anchor(row: i64, col: i64) -> String {
    todo!()
}

/// vmlPrefixes are the prefixes a note is written in: of the VML, Office
/// and Excel namespaces, and whether the new elements declare them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct VmlPrefixes {
    pub(crate) v: String,
    pub(crate) o: String,
    pub(crate) x: String,
    pub(crate) declare: bool,
}

impl VmlPrefixes {
    /// decls adds the three namespace declarations to the element w just
    /// opened, when p.declare.
    pub(crate) fn decls(&self, w: &mut ooxml_splice::Writer) {
        todo!()
    }
}

/// leaf writes the empty element name with attrs (name, value pairs).
pub(crate) fn leaf(w: &mut ooxml_splice::Writer, name: &str, attrs: &[&str]) {
    todo!()
}

/// textLeaf writes element name holding text.
pub(crate) fn text_leaf(w: &mut ooxml_splice::Writer, name: &str, text: &str) {
    todo!()
}

/// noteShapeType writes the v:shapetype Excel's notes use (_x0000_t202,
/// a text box), laid out as Excel writes it (45544.xlsx).
pub(crate) fn note_shape_type(w: &mut ooxml_splice::Writer, p: &VmlPrefixes) {
    todo!()
}

/// noteShape writes the v:shape of a hidden note on cell (row, col)
/// (1-based) with shape id _x0000_s<id> and z-index z, as Excel 2007
/// writes one (45544.xlsx) without the margins of its style, which Excel
/// derives from column widths the tool does not compute (x:Anchor
/// places the note). The empty text box div is written self-closed (as
/// openpyxl's vba-comments-saved.xlsm has it).
pub(crate) fn note_shape(w: &mut ooxml_splice::Writer, p: &VmlPrefixes, id: i64, z: i64, row: i64, col: i64) {
    todo!()
}

/// NewVML returns a VML drawing with id block idmap holding the note
/// shape of cell (row, col), as Excel lays one out (45544.xlsx).
pub fn new_vml(idmap: i64, row: i64, col: i64) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// VMLAddNote returns the VML drawing xml (read as m) with a note shape
/// for cell (row, col) appended (and the note shape type before it when
/// the drawing has none). The shape id is one past the largest the
/// drawing uses, or the first of its first id block (1025 without one);
/// an id outside the drawing's id blocks is an error (the caller
/// refuses). A drawing whose root does not declare the VML, Office and
/// Excel namespaces (ClosedXML declares them on each shape: corpus
/// closedxml AddingComments.xlsx) gets them declared on the new
/// elements, as that drawing does.
pub fn vml_add_note(xml: &str, m: &xlsx_sheet::VML, row: i64, col: i64, fresh: i64) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// VMLDeleteNotes returns the VML drawing xml (read as m) with every
/// note shape on cell (row, col) taken out, and how many went. When no
/// shape left is of the note type (#_x0000_t202), its v:shapetype goes
/// too, so that a note added and deleted leaves the drawing as it was.
pub fn vml_delete_notes(xml: &str, m: &xlsx_sheet::VML, row: i64, col: i64) -> std::result::Result<(String, i64), gostd::Error> {
    todo!()
}

/// VMLIDBlocks returns the o:idmap data blocks of a VML drawing, read as
/// tokens (xmlscan) so that a drawing that is not well-formed XML (an
/// unclosed <br>) still gives its blocks. A data value that is not a
/// list of numbers, or a token that does not lex, is an error.
pub fn vmlid_blocks(xml: &str) -> std::result::Result<Vec<i64>, gostd::Error> {
    todo!()
}

/// CommentRef is the ref a comment on cell (row, col) stores ("B2").
pub fn comment_ref(row: i64, col: i64) -> String {
    todo!()
}
