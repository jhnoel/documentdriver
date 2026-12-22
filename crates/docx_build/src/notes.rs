use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NoteKind is the kind of a note: a footnote or an endnote.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum NoteKind {
    #[default]
    FootnoteKind = 0,
    EndnoteKind = 1,
}

/// KindOf returns the kind of an html note (html.AtomObject's Endnote).
pub fn kind_of(endnote: bool) -> NoteKind {
    todo!()
}

impl NoteKind {
    /// Name returns the kind's element name, which is also its HTML tag:
    /// "footnote" or "endnote".
    pub fn name(self) -> String {
        todo!()
    }

    /// Article returns the kind's name with its indefinite article: "a
    /// footnote" or "an endnote".
    pub fn article(self) -> String {
        todo!()
    }

    /// part returns the only notes part name of the kind read shows notes
    /// from (the view renders word/footnotes.xml and word/endnotes.xml).
    pub(crate) fn part(self) -> String {
        todo!()
    }

    /// rel returns the relationship type of the kind's part.
    pub(crate) fn rel(self) -> String {
        todo!()
    }

    /// contentType returns the content type of the kind's part.
    pub(crate) fn content_type(self) -> String {
        todo!()
    }

    /// emptyPart returns a new notes part of the kind: the separator and
    /// continuation separator notes Word writes, ids -1 and 0 (in the
    /// corpus's Word-written endnotes parts, 422 of 454 have this shape),
    /// their spacing in the form of the document's conformance class
    /// (strict: universal measures in points, w:after="0pt" w:line="12pt", as
    /// Word's Strict notes parts hold it; model.FormatTwips).
    pub(crate) fn empty_part(self, strict: bool) -> String {
        todo!()
    }

    /// separatorProps returns the settings' note properties of the kind
    /// naming the new part's separators, as Word writes them (391 of the
    /// corpus's 454 Word-written documents with endnotes have exactly
    /// <w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>).
    pub(crate) fn separator_props(self) -> String {
        todo!()
    }

    /// StyleNames returns the names and Word's English ids of the kind's
    /// "text" paragraph style and "reference" character style.
    pub fn style_names(self) -> (String, String, String, String) {
        todo!()
    }
}

/// Note is a new note's reference.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Note {
    /// Kind is the note's kind.
    pub kind: NoteKind,
    /// ID is the note's w:id.
    pub id: String,
    /// RunProperties is the w:rPr (w prefix) of the reference run.
    pub run_properties: String,
}

impl Note {
    /// Reference returns the reference element of the note (w prefix):
    /// w:footnoteReference or w:endnoteReference with its id.
    pub fn reference(&self) -> String {
        todo!()
    }
}

/// NoteOptions are a note writer's settings.
#[derive(Clone, Default)]
pub struct NoteOptions {
    /// Track records each group of a new note's content (sibling runs,
    /// hyperlinks and equations of its paragraph) as an insertion (the
    /// operation's Reviser); nil records nothing.
    pub track: Option<Rc<dyn Fn(&ooxml_edit::Handle, &[Node]) -> std::result::Result<(), gostd::Error>>>,
    /// ComplexFields is Options.ComplexFields for the notes' content.
    pub complex_fields: bool,
    /// Styles, when set, is called once per kind, before the first note
    /// of that kind is written, to add the styles a new document's notes
    /// of the kind use.
    pub styles: Option<Rc<dyn Fn(NoteKind) -> std::result::Result<(), gostd::Error>>>,
}

/// Notes writes new footnotes and endnotes into the main document's
/// notes parts. It reads a kind's part, its ids and the styles once, on
/// the first note of that kind, so a lowering's notes cost the same
/// however many came before; both kinds share one paragraph id
/// allocator, free across the package.
#[derive(Clone)]
pub struct Notes {
    pub(crate) ws: Rc<docx_edit::Workspace>,
    pub(crate) opt: NoteOptions,
    pub(crate) para_id: RefCell<Option<Rc<dyn Fn() -> std::result::Result<String, gostd::Error>>>>,
    pub(crate) kinds: [RefCell<Option<Rc<NoteStory>>>; 2],
}

/// noteStory is one notes part being written: set up by its kind's first
/// note.
#[derive(Clone, Default)]
pub(crate) struct NoteStory {
    pub(crate) kind: NoteKind,
    pub(crate) h: Option<Rc<ooxml_edit::Handle>>,
    pub(crate) root: Option<Node>,
    pub(crate) next: Cell<i64>,
    pub(crate) text_style: String,
    pub(crate) ref_r_pr: String,
    pub(crate) link: Option<Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>>>,
    pub(crate) declared_rel_prefix: bool,
    pub(crate) declared_para_prefix: Cell<bool>,
}

/// NewNotes returns a note writer over the workspace's main document.
/// Its Add is Options.Note.
pub fn new_notes(ws: &Rc<docx_edit::Workspace>, opt: &NoteOptions) -> Rc<Notes> {
    todo!()
}

impl Notes {
    /// Add writes a note of the kind whose body is the inline content body
    /// and returns its reference. A note inside the body (a footnote or an
    /// endnote), an image and a placeholder are refused (ErrContent); a
    /// document whose notes part of the kind read cannot show (not
    /// word/footnotes.xml, word/endnotes.xml) is refused as well.
    pub fn add(&self, kind: NoteKind, body: &[docx_html::Atom]) -> std::result::Result<Note, gostd::Error> {
        todo!()
    }
}

/// NoteBlock is one block of a note read showed: a paragraph, its
/// properties as read shows them (build.Properties: its style, or none,
/// and its paragraph CSS) and its content (in the first paragraph, the
/// content after its note mark), or, when Table is set, a table.
#[derive(Clone, Default)]
pub struct NoteBlock {
    /// Attrs are the paragraph's properties.
    pub attrs: docx_html::ParaAttrs,
    /// Body is the paragraph's inline content.
    pub body: Vec<docx_html::Atom>,
    /// Table, when set, makes the block a table, built as create builds
    /// a table of the body (PlaceTable); Attrs and Body are then unused.
    pub table: Option<Rc<Table>>,
}

impl Notes {
    /// AddBlocks is Add for a note read showed (create given read's <aside
    /// data-notes>): the note has one block per entry of blocks, at least
    /// one, each paragraph with the properties its Attrs give instead of the
    /// note text style and each table built as the body's tables are; the
    /// first block is a paragraph, which opens with the note mark, its Body
    /// following the mark with no space added. A list paragraph (in a table
    /// cell too) is refused, and so is a table when the writer records
    /// insertions (Track).
    pub fn add_blocks(&self, kind: NoteKind, blocks: &[NoteBlock]) -> std::result::Result<Note, gostd::Error> {
        todo!()
    }
}

/// checkNoteBody returns a copy of a new note's body with copied
/// equations' addresses dropped, refusing a note inside it (at the inner
/// note's element), an image and a placeholder.
pub(crate) fn check_note_body(kind: NoteKind, body: &mut [docx_html::Atom]) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error> {
    todo!()
}

impl Notes {
    /// add writes a note of the kind, one block per entry of paras (a
    /// paragraph, or a table after the first). Its first paragraph is in the
    /// note text style and holds the mark, a space and its body; with attrs
    /// (a note read showed), every paragraph is in its own entry's properties
    /// and the first holds the mark and its body.
    pub(crate) fn add_(&self, kind: NoteKind, attrs: Option<&docx_html::ParaAttrs>, paras: &[NoteBlock]) -> std::result::Result<Note, gostd::Error> {
        todo!()
    }
}

/// cutSpace returns the content after a note's mark, in read's form,
/// without the plain space it opens with, and whether it had one: that
/// space is Word's (and <footnote>'s) space run after the mark, written
/// as such, so a note read showed is written as Word writes one and the
/// one-paragraph form gives <footnote>'s bytes (ruling B11). A formatted
/// leading space stays in its text.
pub(crate) fn cut_space(body: &[docx_html::Atom]) -> (Vec<docx_html::Atom>, bool) {
    todo!()
}

impl Notes {
    /// setParaID gives p, a new paragraph of the note story s, the next
    /// paragraph id.
    pub(crate) fn set_para_id(&self, s: &NoteStory, p: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// cellParagraph returns the PlaceParagraph that builds a paragraph of a
    /// table in a note of story s: a new paragraph with its id, its
    /// properties and its content, checked as a note paragraph's body is (no
    /// note, image or placeholder in it, no list).
    pub(crate) fn cell_paragraph(&self, s: &NoteStory) -> PlaceParagraph {
        todo!()
    }

    /// setup finds or adds the notes part of the kind and reads what every
    /// note of it needs: the next id, the styles and the part's link
    /// allocator (and, with the first note of either kind, the paragraph id
    /// allocator).
    pub(crate) fn setup(&self, kind: NoteKind) -> std::result::Result<Rc<NoteStory>, gostd::Error> {
        todo!()
    }

    /// separatorSettings adds the settings' w:footnotePr (w:endnotePr) naming
    /// the new part's separators, as Word writes it, when the document has a
    /// settings part without one.
    pub(crate) fn separator_settings(&self, kind: NoteKind) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// styles returns the style ids of the document's note text paragraph
    /// style and note reference character style of the kind ("footnote text"
    /// and "footnote reference", or the endnote ones), "" for one it does not
    /// declare. A style is found by its name (Word's built-in names are
    /// English in every language's documents) or else by Word's English
    /// style id.
    pub(crate) fn styles(&self, kind: NoteKind) -> std::result::Result<(String, String), gostd::Error> {
        todo!()
    }
}

impl Builder {
    /// note returns the reference run of a new note for atom a, to be placed
    /// under container: the note is written through Options.Note, or, for a
    /// reference to a note read showed (NoteID), Options.ReadNote.
    pub(crate) fn note(&self, container: Node, a: &docx_html::Atom) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}
