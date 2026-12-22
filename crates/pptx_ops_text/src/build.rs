use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrInexpressible is returned when HTML asks for something the builder
    /// cannot write from HTML alone (a picture bullet or a gradient text fill
    /// that the replaced paragraph or run does not already have).
    pub fn err_inexpressible = "not expressible from HTML"
}

gostd::sentinel! {
    /// ErrUnsupported is returned when a paragraph that must be rewritten
    /// holds content HTML does not show (an equation in mc:AlternateContent,
    /// or an element the paragraph schema does not list), which a rewrite
    /// would lose.
    pub fn err_unsupported = "paragraph holds content text.set cannot rewrite"
}

/// Build returns the a:p elements that make body show want, as XML bytes
/// for the range from body's first a:p to its last, and whether they differ
/// from the paragraphs there now.
///
/// Paragraphs whose HTML is unchanged keep their bytes. A changed
/// paragraph is paired with the one it replaces (see pairGap: by order
/// between unchanged ones when the counts agree, else by text similarity)
/// and keeps that paragraph's start tag, a:endParaRPr and
/// whatever its a:pPr says that HTML does not show; within it, runs whose
/// HTML is unchanged keep their bytes, and a new or changed run takes the
/// a:rPr of the old run covering where it starts (by the text before and
/// after the change) with the shown properties set as the HTML says. A
/// paragraph with no counterpart takes the a:pPr of the paragraph before
/// it (the one after it, when first), as pressing Enter does, and only
/// the HTML's run formatting. Nothing the HTML does not state is invented.
///
/// New elements use the DrawingML prefix in scope at body, or declare
/// prefix a on each new paragraph when none is.
pub fn build(body: impl Into<Option<Node>>, want: &Body) -> std::result::Result<Option<Vec<u8>>, gostd::Error> {
    todo!()
}

/// BuildWith is Build with the relationships of the body's part, through
/// which hyperlinks are read, reused or added (nil: links show as
/// unresolved and none can be created).
///
/// want's equations are numbered as the body's (Run.Eq; see SetAt for
/// placeholders as sent): each is written with its own bytes where want
/// places it, and every equation of the body must be in want.
pub fn build_with(body: impl Into<Option<Node>>, want: &Body, rels: Option<Rc<dyn Rels>>) -> std::result::Result<Option<Vec<u8>>, gostd::Error> {
    todo!()
}

/// buildMode selects how much build keeps, for the laws.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub(crate) enum BuildMode {
    #[default]
    CarryAll = 0,
    CarryNone = 1,
    Rewrite = 2,
}

/// build is Build in the given mode; the equations gone lists (by
/// number) are left out of the result, and must not be in want.
pub(crate) fn build_(body: impl Into<Option<Node>>, want: &Body, mode: BuildMode, rels: Option<Rc<dyn Rels>>, gone: &std::collections::BTreeMap<i64, bool>) -> std::result::Result<(Vec<u8>, bool), gostd::Error> {
    todo!()
}

/// hiddenContent returns the first child of paragraph p that HTML does not
/// show and a rewrite would lose (an equation in mc:AlternateContent, or
/// an element the schema does not list), nil if none. An equation in the
/// paragraph itself is shown, as a placeholder: where it goes is the
/// html's to say.
pub(crate) fn hidden_content(p: Node) -> Option<Node> {
    todo!()
}

/// plainText is a paragraph's text, line breaks as newlines, equations
/// as U+FFFC.
pub(crate) fn plain_text(p: &Para) -> String {
    todo!()
}

/// similarity is the share of the longer text that two texts have in
/// common at their start and end, in [0, 1]; two empty texts are alike.
pub(crate) fn similarity(a: &str, b: &str) -> f64 {
    todo!()
}

/// minSimilarity is the least similarity at which a changed paragraph in a
/// gap whose old and new counts differ is taken to replace an old one.
pub(crate) const MIN_SIMILARITY: f64 = 0.3;

/// pairGap pairs the changed paragraphs of one gap between unchanged
/// ones (old texts olds, new texts news) with the old paragraphs they
/// replace, in order. With as many new paragraphs as old, they pair by
/// order: nothing says one was inserted. Otherwise the pairing is the
/// order-keeping alignment of greatest total text similarity, using only
/// pairs at least minSimilarity alike, and the stretches between its pairs
/// with equal counts pair by order.
pub(crate) fn pair_gap(olds: &[String], news: &[String]) -> Vec<[i64; 2]> {
    todo!()
}

/// neighbour returns the old paragraph whose a:pPr an unpaired new
/// paragraph i takes: the one matched or paired with the nearest new
/// paragraph before it, else after it; nil if none.
pub(crate) fn neighbour(olds: &[Node], match_: &[i64], pair: &[i64], i: i64) -> Option<Node> {
    todo!()
}

/// paraKey returns the HTML key for a paragraph without displayed colour values.
pub(crate) fn para_key(p: &Para) -> String {
    todo!()
}

/// runKey returns the HTML key for a run without displayed colour values.
pub(crate) fn run_key(r: &Run) -> String {
    todo!()
}

/// fmtKey returns the HTML key for a run carrying only formatting f.
pub(crate) fn fmt_key(f: &Fmt) -> String {
    todo!()
}

/// lcs returns the index pairs (old, new) of a longest common subsequence
/// of a and b, in order.
pub(crate) fn lcs(a: &[String], b: &[String]) -> Vec<[i64; 2]> {
    todo!()
}

/// builder writes elements with the DrawingML prefix in scope at a body.
#[derive(Clone)]
pub(crate) struct Builder {
    /// "" for the default namespace
    pub(crate) prefix: String,
    pub(crate) uri: String,
    /// no prefix in scope: declare it on new paragraphs
    pub(crate) declare: bool,
    pub(crate) strict: bool,
    /// rels are the part's relationships (nil when not available) and ctx
    /// reads through them.
    pub(crate) rels: Option<Rc<dyn Rels>>,
    pub(crate) ctx: Option<Rc<dyn Ctx>>,
    pub(crate) body: Node,
    /// eqs numbers the body's equations; eqNodes lists them by number
    /// (eqNodes[k-1] is equation k).
    pub(crate) eqs: std::collections::HashMap<Node, i64>,
    pub(crate) eq_nodes: Vec<Node>,
}

/// newBuilder returns a builder for writing elements under a body.
pub(crate) fn new_builder(body: impl Into<Option<Node>>, rels: Option<Rc<dyn Rels>>) -> Builder {
    todo!()
}

/// numbered returns paras with each placeholder Parse read and SetAt
/// has not resolved (Run.Ref, a data-ref as Render writes it,
/// equation:n) numbered as the equation it names among the body's n;
/// one that names none is left unresolved, for checkEquations to
/// refuse. paras itself is not changed.
pub(crate) fn numbered(paras: &[Para], n: i64) -> Vec<Para> {
    todo!()
}

impl Builder {
    /// checkEquations checks that paras (want's paragraphs) place each
    /// equation of the body once and every one that gone does not list: an
    /// equation left out would be lost silently, and one placed twice would
    /// be duplicated.
    pub(crate) fn check_equations(&self, paras: &[Para], gone: &std::collections::BTreeMap<i64, bool>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// name returns local with the builder's prefix when one is set.
    pub(crate) fn name(&self, local: &str) -> String {
        todo!()
    }

    /// para rewrites old paragraph o to show p (the i'th new paragraph).
    pub(crate) fn para(&self, out: &mut Vec<u8>, o: impl Into<Option<Node>>, p: &Para, i: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// newPara writes paragraph p with no counterpart, taking the a:pPr of
    /// from (if carry).
    pub(crate) fn new_para(&self, out: &mut Vec<u8>, p: &Para, carry: bool, from: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// runs writes the runs of a rewritten paragraph: old runs whose HTML is
    /// unchanged keep their bytes; the others take the a:rPr of the old run
    /// covering where they start.
    pub(crate) fn runs(&self, out: &mut Vec<u8>, o: Node, want: &[Run]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// coverer returns, for each new run, the index of the old text item
/// covering the position where it starts, mapping positions through the
/// common prefix and suffix of the old and new texts; -1 if the old
/// paragraph has no text runs.
pub(crate) fn coverer(its: &[Item], want: &[Run]) -> Rc<dyn Fn(i64) -> i64> {
    todo!()
}

impl Builder {
    /// run writes one run, line break or equation; src is the old a:r or
    /// a:fld whose a:rPr it takes, or nil. An equation is the body's own
    /// a14:m, byte for byte (checkEquations has checked its number).
    pub(crate) fn run(&self, src: impl Into<Option<Node>>, r: &Run) -> std::result::Result<Vec<u8>, gostd::Error> {
        todo!()
    }

    /// pPr writes the paragraph properties for p, starting from src (nil for
    /// none): src's bytes when it already shows p, else src with the shown
    /// properties set as p says. It writes nothing when there is nothing to
    /// say.
    pub(crate) fn p_pr(&self, src: impl Into<Option<Node>>, p: &Para) -> std::result::Result<Vec<u8>, gostd::Error> {
        todo!()
    }
}

/// samePF reports whether two paragraph formats show the same, colours
/// compared as written.
pub(crate) fn same_pf(a: &PFmt, b: &PFmt) -> bool {
    todo!()
}

/// ptEMU turns a length shown in points ("18pt", "" for none) into its
/// EMU attribute value.
pub(crate) fn pt_emu(s: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

impl Builder {
    /// spacing writes the child of a CT_TextSpacing element for "150%"
    /// (a:spcPct in 1000ths of a percent) or "12pt" (a:spcPts in 100ths of a
    /// point).
    pub(crate) fn spacing(&self, s: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// rPr writes the run properties for f, starting from src as pPr does.
    pub(crate) fn r_pr(&self, src: impl Into<Option<Node>>, f: &Fmt) -> std::result::Result<Vec<u8>, gostd::Error> {
        todo!()
    }

    /// color writes a colour element with its modifiers. A system colour gets
    /// its displayed hex, when known, as lastClr: the value PowerPoint caches
    /// there and the views show.
    pub(crate) fn color(&self, c: &Color) -> String {
        todo!()
    }
}

/// hlinkAttrs is the attribute order of CT_Hyperlink (ECMA-376
/// dml-main.xsd), used to place a tooltip.
pub(crate) static HLINK_ATTRS: &'static [&'static str] = &[
    "r:id",
    "invalidUrl",
    "action",
    "tgtFrame",
    "tooltip",
    "history",
    "highlightClick",
    "endSnd",
];

impl Builder {
    /// link makes the run properties e (read from rpr) hold the click
    /// hyperlink want instead of old: removed, its tooltip changed in place
    /// when the target stays, or a new a:hlinkClick to an external hyperlink
    /// relationship of the part (reused when one with the same target exists,
    /// else added with the next free id).
    pub(crate) fn link(&self, e: &mut ElemEdit, rpr: impl Into<Option<Node>>, old: &Link, want: &Link) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// empty returns an empty element named local with the given attributes.
    pub(crate) fn empty(&self, local: &str, attrs: &[ooxml_tree::Attribute]) -> String {
        todo!()
    }
}

/// elemEdit is an element being rewritten: its name, attributes and
/// children (as bytes, with their schema slots).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ElemEdit {
    pub(crate) name: String,
    pub(crate) attrs: Vec<ooxml_tree::Attribute>,
    pub(crate) attr_order: Vec<String>,
    pub(crate) kids: Vec<Kid>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Kid {
    pub(crate) b: Vec<u8>,
    /// schema slot; -1 unknown element
    pub(crate) slot: i64,
    /// false for text, comments and other non-elements
    pub(crate) elem: bool,
}

impl Builder {
    /// edit starts rewriting src (or a new element named local when src is
    /// nil).
    pub(crate) fn edit(&self, src: impl Into<Option<Node>>, local: &str, slots: &[Vec<String>], attr_order: &[String]) -> ElemEdit {
        todo!()
    }
}

impl ElemEdit {
    /// setAttr sets an attribute, or removes it when v is "". A new attribute
    /// goes before the first existing one the schema orders after it.
    pub(crate) fn set_attr(&mut self, name: &str, v: &str) {
        todo!()
    }

    /// replaceSlot removes every child element in slot k and, unless el is
    /// "", inserts el there.
    pub(crate) fn replace_slot(&mut self, k: i64, el: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// removeSlot removes every child element in slot k.
    pub(crate) fn remove_slot(&mut self, k: i64) {
        todo!()
    }

    /// insert places element bytes el of slot k as Handle.Ensure would: before
    /// the first child the schema orders after it, else after the last it
    /// orders before it; it fails when only unknown elements could fix the
    /// place.
    pub(crate) fn insert(&mut self, k: i64, el: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// bytes serialises the element, or nothing when it has no attributes and
    /// no children.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        todo!()
    }
}

/// attrsOf returns the attributes written on a node.
pub(crate) fn attrs_of(n: Node) -> Vec<ooxml_tree::Attribute> {
    todo!()
}

/// writeElem writes an element with double-quoted attributes, in the
/// empty form when it has no content.
pub(crate) fn write_elem(out: &mut Vec<u8>, name: &str, attrs: &[ooxml_tree::Attribute], content: &[u8]) {
    todo!()
}

/// escAttr escapes an attribute value for double quotes, writing
/// whitespace other than space as references so it survives
/// normalisation.
pub(crate) fn esc_attr(s: &str) -> Vec<u8> {
    todo!()
}
