use crate::*;
use ooxml_tree::Document;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// node is one element of a math list.
pub(crate) trait Node {
    /// key writes a canonical description of the node, used to compare
    /// models.
    fn key(&self, b: &mut String);
}

/// list is a math list: an OMML argument (m:e, m:num, ...) or a LaTeX
/// group.
#[derive(Clone, Default)]
pub(crate) struct List(pub Vec<Rc<dyn Node>>);

impl Node for List {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// equation is one equation: inline, or display with one or more lines
/// (the m:oMath elements of an m:oMathPara).
#[derive(Clone, Default)]
pub(crate) struct Equation {
    pub(crate) display: bool,
    pub(crate) lines: Vec<List>,
}

impl Node for Equation {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// run is text of one style: a merged sequence of characters whose
/// effective style is the same.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Run {
    pub(crate) text: String,
    /// effective m:sty: p, i, b or bi
    pub(crate) sty: String,
    /// m:scr other than roman, or ""
    pub(crate) scr: String,
    /// m:nor: normal (non-math) text, \text{}
    pub(crate) plain: bool,
    /// m:lit: literal text Word does not reformat, \docxlit{}
    pub(crate) lit: bool,
}

impl Node for Run {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// fraction kinds (ST_FType).
pub(crate) const FRAC_BAR: &str = "bar";

pub(crate) const FRAC_NO_BAR: &str = "noBar";

pub(crate) const FRAC_LIN: &str = "lin";

pub(crate) const FRAC_SKW: &str = "skw";

#[derive(Clone, Default)]
pub(crate) struct Frac {
    pub(crate) kind: String,
    pub(crate) num: List,
    pub(crate) den: List,
}

impl Node for Frac {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// script is m:sSub, m:sSup or m:sSubSup.
#[derive(Clone, Default)]
pub(crate) struct Script {
    pub(crate) base: List,
    pub(crate) sub: List,
    pub(crate) sup: List,
    pub(crate) has_sub: bool,
    pub(crate) has_sup: bool,
}

impl Node for Script {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// prescript is m:sPre.
#[derive(Clone, Default)]
pub(crate) struct Prescript {
    pub(crate) sub: List,
    pub(crate) sup: List,
    pub(crate) base: List,
}

impl Node for Prescript {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// nary is m:nary. A hidden or empty limit is absent.
#[derive(Clone, Default)]
pub(crate) struct Nary {
    pub(crate) chr: String,
    /// "undOvr", "subSup" or "" for the document default
    pub(crate) lim_loc: String,
    pub(crate) sub: List,
    pub(crate) sup: List,
    pub(crate) body: List,
    pub(crate) has_sub: bool,
    pub(crate) has_sup: bool,
}

impl Node for Nary {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// radical is m:rad. A hidden or empty degree is absent.
#[derive(Clone, Default)]
pub(crate) struct Radical {
    pub(crate) deg: List,
    pub(crate) body: List,
    pub(crate) has_deg: bool,
}

impl Node for Radical {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// delim is m:d with its characters resolved; "" is no character.
#[derive(Clone, Default)]
pub(crate) struct Delim {
    pub(crate) beg: String,
    pub(crate) end: String,
    pub(crate) sep: String,
    pub(crate) entries: Vec<List>,
}

impl Node for Delim {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

#[derive(Clone, Default)]
pub(crate) struct Matrix {
    pub(crate) rows: Vec<Vec<List>>,
}

impl Node for Matrix {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

#[derive(Clone, Default)]
pub(crate) struct EqArr {
    pub(crate) rows: Vec<List>,
}

impl Node for EqArr {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

#[derive(Clone, Default)]
pub(crate) struct Accent {
    pub(crate) chr: String,
    pub(crate) base: List,
}

impl Node for Accent {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

#[derive(Clone, Default)]
pub(crate) struct Bar {
    pub(crate) top: bool,
    pub(crate) base: List,
}

impl Node for Bar {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// group is m:groupChr.
#[derive(Clone, Default)]
pub(crate) struct Group {
    pub(crate) chr: String,
    pub(crate) top: bool,
    pub(crate) base: List,
}

impl Node for Group {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// limit is m:limLow (upper false) or m:limUpp.
#[derive(Clone, Default)]
pub(crate) struct Limit {
    pub(crate) upper: bool,
    pub(crate) base: List,
    pub(crate) lim: List,
}

impl Node for Limit {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// function is m:func.
#[derive(Clone, Default)]
pub(crate) struct Function {
    pub(crate) name: List,
    pub(crate) arg: List,
}

impl Node for Function {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// phantom is m:phant with its on/off properties resolved.
#[derive(Clone, Default)]
pub(crate) struct Phantom {
    pub(crate) show: bool,
    pub(crate) zero_wid: bool,
    pub(crate) zero_asc: bool,
    pub(crate) zero_desc: bool,
    pub(crate) transp: bool,
    pub(crate) base: List,
}

impl Node for Phantom {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// borderBox is m:borderBox: hidden sides top, bottom, left, right and
/// strikes horizontal, vertical, bottom-left to top-right, top-left to
/// bottom-right.
#[derive(Clone, Default)]
pub(crate) struct BorderBox {
    pub(crate) hide: [bool; 4],
    pub(crate) strike: [bool; 4],
    pub(crate) base: List,
}

impl Node for BorderBox {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// box is m:box with its on/off properties.
///
/// (Go: `box`)
#[derive(Clone, Default)]
pub(crate) struct MathBox {
    pub(crate) op_emu: bool,
    pub(crate) no_break: bool,
    pub(crate) diff: bool,
    pub(crate) base: List,
}

impl Node for MathBox {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

impl List {
    /// key writes the canonical description of list l, bracketing each node's key.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Equation {
    /// key writes the canonical description of equation e, marking display and each line.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

/// keyOf returns the canonical key string of the value k.
pub(crate) fn key_of(k: &dyn std::any::Any) -> String {
    todo!()
}

/// flags returns a string of '1' or '0' for each bool in fs.
pub(crate) fn flags(fs: &[bool]) -> String {
    todo!()
}

impl Run {
    /// key writes the canonical description of run n, quoting its text and style flags.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Frac {
    /// key writes the canonical description of frac n with its kind, numerator and denominator.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Script {
    /// key writes the canonical description of script n with script-presence flags and base, sub and sup.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Prescript {
    /// key writes the canonical description of prescript n with its sub, sup and base.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Nary {
    /// key writes the canonical description of nary n with character, limit location and parts.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Radical {
    /// key writes the canonical description of radical n with degree-presence flag, degree and body.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Delim {
    /// key writes the canonical description of delim n with quoted characters and entries.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Matrix {
    /// key writes the canonical description of matrix n as angle-bracketed rows.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl EqArr {
    /// key writes the canonical description of eqArr n with each row.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Accent {
    /// key writes the canonical description of accent n with quoted character and base.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Bar {
    /// key writes the canonical description of bar n with top flag and base.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Group {
    /// key writes the canonical description of group n with quoted character, top flag and base.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Limit {
    /// key writes the canonical description of limit n with upper flag, base and limit.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Function {
    /// key writes the canonical description of function n with its name and argument.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl Phantom {
    /// key writes the canonical description of phantom n with property flags and base.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl BorderBox {
    /// key writes the canonical description of borderBox n with hide and strike flags and base.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

impl MathBox {
    /// key writes the canonical description of box n with property flags and base.
    pub(crate) fn key(&self, b: &mut String) {
        todo!()
    }
}

/// defaultSty is the style OMML gives a character without m:sty: italic
/// for letters, upright for everything else.
pub(crate) fn default_sty(r: char) -> String {
    todo!()
}

/// appendRun adds text of one effective style to l, merging it into a
/// preceding run of the same style.
pub(crate) fn append_run(l: &mut List, r: &Run) -> List {
    todo!()
}

/// alignRow normalizes an equation-array row: an & among its runs is an
/// alignment mark (Microsoft's omml2mathml.xsl reads it so), kept as an
/// upright & of its own whatever the run's style. It reports whether a
/// style was dropped.
pub(crate) fn align_row(l: &List) -> Option<List> {
    todo!()
}

/// appendText adds text whose characters take their style from sty (""
/// for each character's default), splitting it where the effective style
/// changes.
pub(crate) fn append_styled(l: &mut List, text: &str, sty: &str, scr: &str, plain: bool, lit: bool) -> List {
    todo!()
}

/// lineBreak is a manual line break inside one m:oMath (m:brk on the next
/// run, or w:br inside a run); alnAt is m:brk's m:alnAt, 0 for none.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LineBreak {
    pub(crate) aln_at: i64,
}

impl Node for LineBreak {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

/// alignPoint is m:aln: the next run is the alignment point of its line.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AlignPoint {
}

impl Node for AlignPoint {
    fn key(&self, b: &mut String) {
        todo!() // PORT: call the method of the same name
    }
}

impl LineBreak {
    /// key writes the canonical description of lineBreak n with its alignment position.
    pub(crate) fn key(self, b: &mut String) {
        todo!()
    }
}

impl AlignPoint {
    /// key writes the canonical description of alignPoint n as an alignment point.
    pub(crate) fn key(self, b: &mut String) {
        todo!()
    }
}
