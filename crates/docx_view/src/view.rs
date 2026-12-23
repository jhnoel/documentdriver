use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// View is which projection of tracked changes to render.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum View {
    /// Markup interleaves both projections as revision markup: the editing
    /// surface.
    #[default]
    Markup = 0,
    /// Final shows every change accepted, without revision tags.
    Final = 1,
    /// Original shows every change rejected, without revision tags.
    Original = 2,
}

/// Named returns the view a --view value names ("" is Markup).
pub fn named(name: &str) -> std::result::Result<View, gostd::Error> {
    match name {
        "" | "markup" => Ok(View::Markup),
        "final" => Ok(View::Final),
        "original" => Ok(View::Original),
        _ => Err(gostd::errors::new(format!(
            "unknown view: {name} (expected markup, final, or original)"
        ))),
    }
}

impl View {
    /// model returns the read model's view for list counting.
    pub(crate) fn model(self) -> docx_model::View {
        match self {
            View::Final => docx_model::View::Current,
            View::Original => docx_model::View::Baseline,
            View::Markup => docx_model::View::All,
        }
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
    /// StoriesOnce renders each header and footer part in full where a
    /// section first shows it, and as an empty element naming that place
    /// (SameStory) in every other section, so the markup does not grow with
    /// the sections that share a part. It is for a caller that reads the
    /// markup itself: read shows every section's stories.
    pub stories_once: bool,
}

/// SameStory is the attribute of a header or footer element that stands for
/// one already in the markup (Options.StoriesOnce). Its value is the number
/// of that element among the header and footer elements without the
/// attribute, from 1 in markup order.
pub const SAME_STORY: &str = "data-same-story";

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
    let mut out: Vec<String> = losses
        .iter()
        .filter(|l| l.kind == docx_math::LOSS_CONTENT)
        .map(|l| l.what.clone())
        .collect();
    out.sort();
    out.dedup();
    out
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
    /// RegionNote is one block of a footnote's or endnote's content, or
    /// one of a table's cells there (Block.Inner).
    RegionNote = 4,
    /// RegionBox is one block of a text box's content, or one of a
    /// table's cells there.
    RegionBox = 5,
    /// RegionStory is one block of a header's or footer's content, or one
    /// of a table's cells there, inside its RegionHeader or RegionFooter.
    RegionStory = 6,
}

/// Region is a span of the rendered HTML (byte offsets) and the paragraphs
/// it renders: main-document paragraphs of the source for a body block,
/// paragraphs of the header or footer part for chrome, paragraphs of the
/// notes part for a block of a note, paragraphs of the part holding it for
/// a block of a text box.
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
    pub regions: Vec<Region>,
    /// Body is the body blocks alone, joined by newlines, and Blocks their
    /// spans in it.
    pub body: String,
    pub blocks: Vec<Block>,
    /// StyleIDs are the style ids the markup's paragraphs name, and
    /// Sources the src values of its images as written, for a render in
    /// agent mode (RenderAgent); nil otherwise.
    pub style_ids: BTreeMap<String, bool>,
    pub sources: BTreeMap<String, bool>,
    /// Notes are the note bodies HTML shows in its asides, in the order
    /// it shows them (footnotes, then endnotes, each in id order): what
    /// AffectedMarkup appends to markup that references them. A filtered
    /// render has none.
    pub notes: Vec<NoteSpan>,
    /// numbers are the numbers the markup shows revisions under whose
    /// id repeats (ShownNotes.Number).
    pub(crate) numbers: Rc<RevisionNumbers>,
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
pub fn render(
    d: &Rc<docx_model::Document>,
    v: View,
    opt: &Options,
) -> std::result::Result<Rc<Rendered>, gostd::Error> {
    render_view(d, v, opt, false)
}

/// renderView renders the document in view v, in agent mode when agent is set
/// (RenderAgent).
pub(crate) fn render_view(
    d: &Rc<docx_model::Document>,
    v: View,
    opt: &Options,
    agent: bool,
) -> std::result::Result<Rc<Rendered>, gostd::Error> {
    if v != View::Markup
        && let Some(out) = render_settled(d, v, opt, agent)?
    {
        return Ok(Rc::new(out));
    }
    let r = new_renderer(d, &d.xml, v, opt, Overlay::default(), agent);
    let out = r.render_parts(&d.para_ids().ids, None);
    if let Some(err) = r.err.take() {
        return Err(err);
    }
    Ok(Rc::new(out))
}

/// Overlay holds the settled copies of a render's parts by part name,
/// shared with the render revisionNumbers makes.
pub(crate) type Overlay = Rc<BTreeMap<String, Rc<docx_model::XML>>>;

/// ParaIDs are paragraph addresses, shared by the contexts of the parts
/// they cover.
pub(crate) type ParaIDs = Rc<HashMap<Node, docx_model::ParaID>>;

/// renderer holds what every part of one render shares.
pub(crate) struct Renderer {
    pub(crate) doc: Rc<docx_model::Document>,
    pub(crate) pkg: Rc<docx_model::Package>,
    pub(crate) main: Rc<docx_model::XML>,
    pub(crate) view: View,
    pub(crate) opt: Options,
    pub(crate) styles: Rc<Styles>,
    pub(crate) numbering: Rc<docx_model::Numbering>,
    pub(crate) note_scope: String,
    /// overlay replaces parts of the package by settled copies.
    pub(crate) overlay: Overlay,
    pub(crate) parsed: RefCell<HashMap<String, Option<Rc<docx_model::XML>>>>,
    /// story are the addresses of the other stories' paragraphs
    /// (storyParaIDs), set when the parts render.
    pub(crate) story: RefCell<Option<ParaIDs>>,
    pub(crate) err: RefCell<Option<gostd::Error>>,
    /// agent is set for a render of the agent form (RenderAgent).
    pub(crate) agent: bool,
    pub(crate) decoded_attrs: RefCell<HashMap<String, DecodedAttr>>,
    /// docSink collects what the document's agent markup holds: the main
    /// part's, and the headers, footers and notes it includes.
    pub(crate) doc_sink: RefCell<Option<Rc<Sink>>>,
    /// numbers are the numbers the markup shows revisions under whose id
    /// repeats (revisionNumbers), and numbersDecided is set once they are
    /// known, or for the render revisionNumbers makes to learn them.
    pub(crate) numbers: RefCell<Rc<RevisionNumbers>>,
    pub(crate) numbers_decided: Cell<bool>,
    /// stories are the header and footer parts the markup shows already, and
    /// story_count the header and footer elements it holds in full
    /// (Options.StoriesOnce).
    pub(crate) stories: RefCell<HashMap<String, ShownStory>>,
    pub(crate) story_count: Cell<usize>,
    /// shown, when set (ReadStory), collects the address the markup gives
    /// each equation and placeholder it shows, by its story-wide one
    /// (partCtx.storyRef).
    pub(crate) shown: RefCell<Option<BTreeMap<String, String>>>,
}

/// newRenderer returns a renderer for d with main as its main document part.
pub(crate) fn new_renderer(
    d: &Rc<docx_model::Document>,
    main: &Rc<docx_model::XML>,
    v: View,
    opt: &Options,
    overlay: Overlay,
    agent: bool,
) -> Rc<Renderer> {
    Rc::new(Renderer {
        doc: d.clone(),
        pkg: d.pkg.clone(),
        main: main.clone(),
        view: v,
        opt: opt.clone(),
        styles: load_styles(&d.pkg),
        numbering: d.numbering(),
        note_scope: note_scope(d.source),
        overlay,
        parsed: RefCell::default(),
        story: RefCell::default(),
        err: RefCell::default(),
        agent,
        decoded_attrs: RefCell::default(),
        doc_sink: RefCell::default(),
        numbers: RefCell::default(),
        numbers_decided: Cell::new(false),
        stories: RefCell::default(),
        story_count: Cell::new(0),
        shown: RefCell::default(),
    })
}

impl Renderer {
    /// part returns the parsed XML of a package part (a settled copy when the
    /// render has one), or false when it is absent or not well formed.
    pub(crate) fn part(&self, name: &str) -> Option<Rc<docx_model::XML>> {
        if let Some(x) = self.overlay.get(name) {
            return Some(x.clone());
        }
        if let Some(x) = self.parsed.borrow().get(name) {
            return x.clone();
        }
        let x = self.pkg.part(name);
        self.parsed.borrow_mut().insert(name.to_string(), x.clone());
        x
    }

    /// latex converts an equation to LaTeX and names its content losses
    /// (ContentLosses), recording ErrNoEquation when there is no converter.
    pub(crate) fn latex(&self, eq: Node) -> (String, Vec<String>) {
        let Some(equation) = &self.opt.equation else {
            let none = self.err.borrow().is_none();
            if none {
                *self.err.borrow_mut() = Some(err_no_equation());
            }
            return Default::default();
        };
        let (s, _, losses) = equation(eq);
        (s, content_losses(&losses))
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn content_losses_are_distinct_and_sorted() {
        let loss = |kind: &str, what: &str, count| docx_math::Loss {
            kind: kind.into(),
            what: what.into(),
            count,
        };
        let got = content_losses(&[
            loss(docx_math::LOSS_FORMATTING, "w:rPr", 3),
            loss(docx_math::LOSS_CONTENT, "w:ins", 1),
            loss(docx_math::LOSS_CONTENT, "m:delText", 2),
            loss(docx_math::LOSS_CONTENT, "m:delText", 1),
        ]);
        assert_eq!(got, ["m:delText", "w:ins"]);
        assert!(content_losses(&[]).is_empty());
    }

    #[test]
    fn named_views() {
        assert_eq!(named("").unwrap(), View::Markup);
        assert_eq!(named("original").unwrap(), View::Original);
        assert_eq!(
            named("x").unwrap_err().to_string(),
            "unknown view: x (expected markup, final, or original)"
        );
    }
}
