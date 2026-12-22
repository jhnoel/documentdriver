use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// View is which projection of tracked changes to render.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum View {
    #[default]
    Markup = 0,
    Final = 1,
    Original = 2,
}

/// Named returns the view a --view value names ("" is Markup).
pub fn named(name: &str) -> std::result::Result<View, gostd::Error> {
    todo!()
}

impl View {
    /// model returns the read model's view for list counting.
    pub(crate) fn model(self) -> docx_model::View {
        todo!()
    }
}

/// Options are what the view takes from outside the package.
#[derive(Clone, Default)]
pub struct Options {
    /// SectionInventory indicates that the caller already reports layout separately.
    pub section_inventory: bool,
    /// Equation converts an Office Math element (m:oMath or m:oMathPara) to
    /// LaTeX, the projection's one equation format. Rendering a document with
    /// equations without it fails with ErrNoEquation.
    pub equation: Option<EquationFunc>,
}

/// EquationFunc converts an Office Math element (m:oMath or m:oMathPara) to
/// LaTeX without delimiters, says whether it is display math, and lists
/// what the LaTeX does not carry. math.OMMLToLaTeX is the converter; tests
/// pass stubs.
pub type EquationFunc = Rc<dyn Fn(Node) -> (String, bool, Vec<docx_math::Loss>)>;

/// ContentLosses returns the element names of the content losses (never
/// the formatting ones) in losses, sorted and without repeats: what an
/// equation shows or means that its LaTeX leaves out. The projection lists
/// them in data-loss and paragraph entries in equations[].loss, so the
/// LaTeX never drops content silently. Formatting losses (fonts, sizes,
/// layout hints) are not listed: nearly every Word equation has them, and
/// an equation an edit leaves unchanged keeps its OMML, formatting and all.
pub fn content_losses(losses: &[docx_math::Loss]) -> Vec<String> {
    todo!()
}

gostd::sentinel! {
    /// ErrNoEquation is returned when a rendered part has equations and Options
    /// has no equation converter.
    pub fn err_no_equation = "view: the document has equations and no OMML to LaTeX converter is configured"
}

/// RegionKind is what a region of the rendered document holds.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum RegionKind {
    #[default]
    RegionBody = 0,
    RegionHeader = 1,
    RegionFooter = 2,
    RegionSection = 3,
    RegionNote = 4,
}

/// Region is a span of the rendered HTML (byte offsets) and the paragraphs
/// it renders: main-document paragraphs of the source for a body block,
/// paragraphs of the header or footer part for chrome, paragraphs of the
/// notes part for a block of a note.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Region {
    pub kind: RegionKind,
    pub start: i64,
    pub end: i64,
    /// "" for a section marker
    pub part: String,
    pub section: i64,
    pub paragraphs: Vec<Node>,
}

/// Block is one top-level body block (a paragraph, a joined paragraph
/// group, a table or a list) in the body-only HTML.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Block {
    pub start: i64,
    pub end: i64,
    pub paragraphs: Vec<Node>,
    /// Inner are, for a table, the blocks of its cells (a paragraph, a
    /// list or a nested table) and theirs in turn, outer before inner,
    /// their spans relative to the block's start.
    pub inner: Vec<Block>,
}

/// Rendered is the projection of a whole document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rendered {
    /// HTML is the full surface: sections, headers and footers, body blocks
    /// and note bodies.
    pub html: String,
    pub regions: RefCell<Vec<Region>>,
    /// Body is the body blocks alone, joined by newlines, and Blocks their
    /// spans in it.
    pub body: String,
    pub blocks: RefCell<Vec<Block>>,
    /// StyleIDs are the style ids the markup's paragraphs name, and
    /// Sources the src values of its images as written, for a render in
    /// agent mode (RenderAgent); nil otherwise.
    pub style_ids: std::collections::BTreeMap<String, bool>,
    pub sources: std::collections::BTreeMap<String, bool>,
    /// Notes are the note bodies HTML shows in its asides, in the order
    /// it shows them (footnotes, then endnotes, each in id order): what
    /// AffectedMarkup appends to markup that references them. A filtered
    /// render has none.
    pub notes: Vec<NoteSpan>,
    /// numbers are the numbers the markup shows revisions under whose
    /// id repeats (ShownNotes.Number).
    pub(crate) numbers: RevisionNumbers,
}

/// NoteSpan is one note body of a render's asides: the note's kind
/// ("footnote" or "endnote"), its id, and the span in HTML of its
/// <div data-note-body> element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteSpan {
    pub kind: String,
    pub id: String,
    pub start: i64,
    pub end: i64,
}

/// Render renders the document in view v.
pub fn render(d: &Rc<docx_model::Document>, v: View, opt: &Options) -> std::result::Result<Option<Rc<Rendered>>, gostd::Error> {
    todo!()
}

/// renderView renders the document in view v, in agent mode when agent is set
/// (RenderAgent).
pub(crate) fn render_view(d: &Rc<docx_model::Document>, v: View, opt: &Options, agent: bool) -> std::result::Result<Option<Rc<Rendered>>, gostd::Error> {
    todo!()
}

/// renderer holds what every part of one render shares.
#[derive(Clone)]
pub(crate) struct Renderer {
    pub(crate) doc: Rc<docx_model::Document>,
    pub(crate) pkg: Rc<docx_model::Package>,
    pub(crate) main: Option<Rc<docx_model::XML>>,
    pub(crate) view: View,
    pub(crate) opt: Options,
    pub(crate) styles: Option<Rc<Styles>>,
    pub(crate) numbering: Option<Rc<docx_model::Numbering>>,
    pub(crate) note_scope: String,
    /// overlay replaces parts of the package by settled copies.
    pub(crate) overlay: std::collections::BTreeMap<String, Rc<docx_model::XML>>,
    pub(crate) parsed: RefCell<std::collections::BTreeMap<String, Rc<docx_model::XML>>>,
    /// story are the addresses of the other stories' paragraphs
    /// (storyParaIDs), set when the parts render.
    pub(crate) story: RefCell<std::collections::HashMap<Node, docx_model::ParaID>>,
    pub(crate) err: RefCell<Option<gostd::Error>>,
    /// agent is set for a render of the agent form (RenderAgent).
    pub(crate) agent: bool,
    pub(crate) decoded_attrs: RefCell<std::collections::BTreeMap<String, DecodedAttr>>,
    /// docSink collects what the document's agent markup holds: the main
    /// part's, and the headers, footers and notes it includes.
    pub(crate) doc_sink: RefCell<Option<Rc<Sink>>>,
    /// numbers are the numbers the markup shows revisions under whose id
    /// repeats (revisionNumbers), and numbersDecided is set once they are
    /// known, or for the render revisionNumbers makes to learn them.
    pub(crate) numbers: RefCell<RevisionNumbers>,
    pub(crate) numbers_decided: Cell<bool>,
    /// shown, when set (ReadStory), collects the address the markup gives
    /// each equation and placeholder it shows, by its story-wide one
    /// (partCtx.storyRef).
    pub(crate) shown: RefCell<std::collections::BTreeMap<String, String>>,
}

/// newRenderer returns a renderer for d with main as its main document part.
pub(crate) fn new_renderer(d: &Rc<docx_model::Document>, main: &Rc<docx_model::XML>, v: View, opt: &Options, overlay: &std::collections::BTreeMap<String, Rc<docx_model::XML>>, agent: bool) -> Rc<Renderer> {
    todo!()
}

impl Renderer {
    /// part returns the parsed XML of a package part (a settled copy when the
    /// render has one), or false when it is absent or not well formed.
    pub(crate) fn part(&self, name: &str) -> Option<Option<Rc<docx_model::XML>>> {
        todo!()
    }

    /// latex converts an equation to LaTeX and names its content losses
    /// (ContentLosses), recording ErrNoEquation when there is no converter.
    pub(crate) fn latex(&self, eq: Node) -> (String, Vec<String>) {
        todo!()
    }
}
