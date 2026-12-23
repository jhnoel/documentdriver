use crate::*;

// The equation model both directions convert through. It holds exactly
// what the LaTeX grammar can say, so OMML read into it and written back,
// or LaTeX parsed into it and written back, keeps everything it holds.

/// Node is one element of a math list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Run(Run),
    Frac(Frac),
    Script(Script),
    Prescript(Prescript),
    Nary(Nary),
    Radical(Radical),
    Delim(Delim),
    Matrix(Matrix),
    EqArr(EqArr),
    Accent(Accent),
    Bar(Bar),
    Group(Group),
    Limit(Limit),
    Function(Function),
    Phantom(Phantom),
    BorderBox(BorderBox),
    Box(MathBox),
    LineBreak(LineBreak),
    /// alignPoint is m:aln: the next run is the alignment point of its line.
    AlignPoint,
}

/// List is a math list: an OMML argument (m:e, m:num, ...) or a LaTeX
/// group.
pub(crate) type List = Vec<Node>;

/// equation is one equation: inline, or display with one or more lines
/// (the m:oMath elements of an m:oMathPara).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Equation {
    pub(crate) display: bool,
    pub(crate) lines: Vec<List>,
}

/// run is text of one style: a merged sequence of characters whose
/// effective style is the same.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) text: String,
    /// effective m:sty: p, i, b or bi
    pub(crate) sty: &'static str,
    /// m:scr other than roman, or ""
    pub(crate) scr: String,
    /// m:nor: normal (non-math) text, \text{}
    pub(crate) plain: bool,
    /// m:lit: literal text Word does not reformat, \docxlit{}
    pub(crate) lit: bool,
}

impl Run {
    /// upright returns an upright run of text.
    pub(crate) fn upright(text: impl Into<String>) -> Run {
        Run {
            text: text.into(),
            sty: "p",
            ..Run::default()
        }
    }

    /// same_style reports whether r and o differ at most in their text.
    pub(crate) fn same_style(&self, o: &Run) -> bool {
        self.sty == o.sty && self.scr == o.scr && self.plain == o.plain && self.lit == o.lit
    }
}

// The fraction kinds (ST_FType).
pub(crate) const FRAC_BAR: &str = "bar";
pub(crate) const FRAC_NO_BAR: &str = "noBar";
pub(crate) const FRAC_LIN: &str = "lin";
pub(crate) const FRAC_SKW: &str = "skw";

/// frac is m:f.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Frac {
    pub(crate) kind: &'static str,
    pub(crate) num: List,
    pub(crate) den: List,
}

/// script is m:sSub, m:sSup or m:sSubSup.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Script {
    pub(crate) base: List,
    pub(crate) sub: List,
    pub(crate) sup: List,
    pub(crate) has_sub: bool,
    pub(crate) has_sup: bool,
}

/// prescript is m:sPre.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Prescript {
    pub(crate) sub: List,
    pub(crate) sup: List,
    pub(crate) base: List,
}

/// nary is m:nary. A hidden or empty limit is absent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Nary {
    pub(crate) chr: String,
    /// "undOvr", "subSup" or "" for the document default
    pub(crate) lim_loc: &'static str,
    pub(crate) sub: List,
    pub(crate) sup: List,
    pub(crate) body: List,
    pub(crate) has_sub: bool,
    pub(crate) has_sup: bool,
}

/// radical is m:rad. A hidden or empty degree is absent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Radical {
    pub(crate) deg: List,
    pub(crate) body: List,
    pub(crate) has_deg: bool,
}

/// delim is m:d with its characters resolved; "" is no character.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Delim {
    pub(crate) beg: String,
    pub(crate) end: String,
    pub(crate) sep: String,
    pub(crate) entries: Vec<List>,
}

impl Delim {
    /// around returns the delimiters beg and end around the single node n.
    pub(crate) fn around(beg: impl Into<String>, end: impl Into<String>, n: Node) -> Node {
        Node::Delim(Delim {
            beg: beg.into(),
            end: end.into(),
            sep: "|".into(),
            entries: vec![vec![n]],
        })
    }
}

/// matrix is m:m.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Matrix {
    pub(crate) rows: Vec<Vec<List>>,
}

/// eqArr is m:eqArr.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EqArr {
    pub(crate) rows: Vec<List>,
}

/// accent is m:acc.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Accent {
    pub(crate) chr: String,
    pub(crate) base: List,
}

/// bar is m:bar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bar {
    pub(crate) top: bool,
    pub(crate) base: List,
}

/// group is m:groupChr.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Group {
    pub(crate) chr: String,
    pub(crate) top: bool,
    pub(crate) base: List,
}

/// limit is m:limLow (upper false) or m:limUpp.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Limit {
    pub(crate) upper: bool,
    pub(crate) base: List,
    pub(crate) lim: List,
}

/// function is m:func.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Function {
    pub(crate) name: List,
    pub(crate) arg: List,
}

/// phantom is m:phant with its on/off properties resolved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Phantom {
    pub(crate) show: bool,
    pub(crate) zero_wid: bool,
    pub(crate) zero_asc: bool,
    pub(crate) zero_desc: bool,
    pub(crate) transp: bool,
    pub(crate) base: List,
}

/// borderBox is m:borderBox: hidden sides top, bottom, left, right and
/// strikes horizontal, vertical, bottom-left to top-right, top-left to
/// bottom-right.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BorderBox {
    pub(crate) hide: [bool; 4],
    pub(crate) strike: [bool; 4],
    pub(crate) base: List,
}

impl BorderBox {
    /// flags pairs each of BORDER_FLAGS with whether it is set.
    pub(crate) fn flags(&self) -> impl Iterator<Item = (&'static str, bool)> {
        BORDER_FLAGS
            .into_iter()
            .zip(self.hide.into_iter().chain(self.strike))
    }

    /// from_flags returns the border box with the flags of BORDER_FLAGS that f sets.
    pub(crate) fn from_flags(mut f: impl FnMut(usize) -> bool, base: List) -> BorderBox {
        BorderBox {
            hide: std::array::from_fn(&mut f),
            strike: std::array::from_fn(|i| f(i + 4)),
            base,
        }
    }
}

/// box is m:box with its on/off properties.
///
/// (Go: `box`)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MathBox {
    pub(crate) op_emu: bool,
    pub(crate) no_break: bool,
    pub(crate) diff: bool,
    pub(crate) base: List,
}

/// lineBreak is a manual line break inside one m:oMath (m:brk on the next
/// run, or w:br inside a run); alnAt is m:brk's m:alnAt, 0 for none.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LineBreak {
    pub(crate) aln_at: i64,
}

/// defaultSty is the style OMML gives a character without m:sty: italic
/// for letters, upright for everything else.
pub(crate) fn default_sty(r: char) -> &'static str {
    if is_alphabetic(r) { "i" } else { "p" }
}

/// appendRun adds text of one effective style to l, merging it into a
/// preceding run of the same style.
pub(crate) fn append_run(l: &mut List, r: Run) {
    if r.text.is_empty() {
        return;
    }
    match l.last_mut() {
        Some(Node::Run(prev)) if prev.same_style(&r) => prev.text.push_str(&r.text),
        _ => l.push(Node::Run(r)),
    }
}

/// appendAll appends nodes, merging runs.
pub(crate) fn append_all(l: &mut List, nodes: List) {
    for n in nodes {
        match n {
            Node::Run(r) => append_run(l, r),
            n => l.push(n),
        }
    }
}

/// alignRow normalizes an equation-array row: an & among its runs is an
/// alignment mark (Microsoft's omml2mathml.xsl reads it so), kept as an
/// upright & of its own whatever the run's style. It reports whether a
/// style was dropped.
pub(crate) fn align_row(l: List) -> (List, bool) {
    let mut out = List::new();
    let mut dropped = false;
    for n in l {
        let r = match n {
            Node::Run(r) => r,
            n => {
                out.push(n);
                continue;
            }
        };
        if !r.text.contains('&') {
            append_run(&mut out, r);
            continue;
        }
        for (i, piece) in r.text.split('&').enumerate() {
            if i > 0 {
                append_run(&mut out, Run::upright("&"));
                dropped = dropped || r.plain || r.lit || !r.scr.is_empty() || r.sty != "p";
            }
            append_run(
                &mut out,
                Run {
                    text: piece.to_string(),
                    sty: r.sty,
                    scr: r.scr.clone(),
                    plain: r.plain,
                    lit: r.lit,
                },
            );
        }
    }
    (out, dropped)
}

/// appendStyled adds text whose characters take their style from sty (""
/// for each character's default), splitting it where the effective style
/// changes.
pub(crate) fn append_styled(
    l: &mut List,
    text: &str,
    sty: &'static str,
    scr: &str,
    plain: bool,
    lit: bool,
) {
    let run = |text: &str, sty| Run {
        text: text.to_string(),
        sty,
        scr: scr.to_string(),
        plain: false,
        lit,
    };
    if plain {
        append_run(
            l,
            Run {
                text: text.to_string(),
                plain: true,
                lit,
                ..Run::upright("")
            },
        );
        return;
    }
    if !sty.is_empty() {
        append_run(l, run(text, sty));
        return;
    }
    let mut start = 0;
    let mut cur = "";
    for (i, c) in text.char_indices() {
        let s = default_sty(c);
        if s != cur {
            append_run(l, run(&text[start..i], cur));
            (start, cur) = (i, s);
        }
    }
    append_run(l, run(&text[start..], cur));
}
