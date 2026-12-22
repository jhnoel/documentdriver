use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Body is a text body as the views show it: only the object's own
/// paragraph and run formatting, never inherited values.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Body {
    pub paras: Vec<Para>,
}

/// Para is one paragraph (a:p).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Para {
    /// Algn is a:pPr@algn as written ("l", "ctr", "r", "just", "dist",
    /// ...), "" when the paragraph does not set it.
    pub algn: String,
    /// Lvl is the 1-based level shown; 1 when the paragraph shows none.
    pub lvl: i64,
    /// Bullet is the paragraph's own bullet choice: "" (none set),
    /// "none" (a:buNone), "char:X" (a:buChar), "autonum:T" (a:buAutoNum) or
    /// "picture" (a:buBlip, which HTML cannot create).
    pub bullet: String,
    /// PF is the rest of the paragraph formatting the HTML shows.
    pub pf: PFmt,
    pub runs: Vec<Run>,
}

/// PFmt is the paragraph formatting the HTML shows beyond alignment,
/// level and bullet choice, each in its canonical HTML form and "" when
/// the paragraph does not set it (see "Text writes (M3)" in
/// docs/design.md for the encoding).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PFmt {
    /// LnSpc, SpcBef and SpcAft are a:lnSpc, a:spcBef and a:spcAft:
    /// "150%" (a:spcPct, percent of a line) or "12pt" (a:spcPts).
    pub ln_spc: String,
    pub spc_bef: String,
    pub spc_aft: String,
    /// MarL, MarR and Indent are @marL, @marR and @indent in points
    /// ("18pt"; indent may be negative).
    pub mar_l: String,
    pub mar_r: String,
    pub indent: String,
    /// DefTab is @defTabSz in points.
    pub def_tab: String,
    /// Tabs is a:tabLst: each stop's position in points, with ":algn"
    /// when the stop states one, space separated ("36pt 72pt:ctr").
    pub tabs: String,
    /// Dir is @rtl: "rtl" (true) or "ltr" (false).
    pub dir: String,
    /// StartAt is a:buAutoNum@startAt.
    pub start_at: String,
    /// BuFont is the bullet font: "text" (a:buFontTx), or the a:buFont
    /// typeface as a CSS font-family value ("'Wingdings'", or
    /// "var(--mn-lt)" for a theme font).
    pub bu_font: String,
    /// BuSize is the bullet size: "text" (a:buSzTx), "75%" (a:buSzPct) or
    /// "12pt" (a:buSzPts).
    pub bu_size: String,
    /// BuClr is the bullet colour: Kind "" (not set), "text" (a:buClrTx)
    /// or "solid" (a:buClr with Color).
    pub bu_clr: Fill,
}

/// Run is one text run (a:r or a:fld), or, when Br is set, a line break
/// (a:br), or, when Eq is not 0, an equation (a14:m). Runs are kept
/// canonical: adjacent runs that differ in nothing HTML shows but their
/// language are merged when their language agrees, and empty ones that
/// show nothing are dropped, because HTML cannot show their boundaries.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Run {
    pub br: bool,
    pub text: String,
    pub fmt: Fmt,
    /// Eq is, for an equation, its 1-based number among the equations of
    /// the text body in document order (-1 when read without its body);
    /// 0 for any other run. An equation shows as a placeholder,
    /// <opaque data-ref="<at>/equation:<Eq>" data-kind="equation">; its
    /// Text and Fmt are empty.
    pub eq: i64,
    /// Ref is the placeholder's data-ref as Parse read it, for an
    /// equation sent back; SetAt resolves it to Eq against the body
    /// written. "" otherwise.
    pub ref_: String,
}

impl Run {
    /// eq reports whether the run is an equation placeholder.
    pub(crate) fn eq(&self) -> bool {
        todo!()
    }
}

/// Fmt is a run's own formatting. The zero Fmt sets nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fmt {
    /// B and I are "" (not set), "on" or "off".
    pub b: String,
    pub i: String,
    /// U is a:rPr@u: "" (not set), "sng", "none" or another underline type.
    pub u: String,
    /// Strike is a:rPr@strike: "", "noStrike", "sngStrike" or "dblStrike".
    pub strike: String,
    /// Size is the font size in points as shown ("18", "10.5"), "" if not
    /// set.
    pub size: String,
    pub fill: Fill,
    /// Font is the latin typeface as written ("+mj-lt" for a theme font),
    /// meaningful when HasFont is set.
    pub font: String,
    pub has_font: bool,
    /// Baseline is a:rPr@baseline as a percentage ("30%", "-25%").
    pub baseline: String,
    /// Cap is a:rPr@cap: "", "none", "small" or "all".
    pub cap: String,
    /// Spc is a:rPr@spc (letter spacing) in points ("1.5pt").
    pub spc: String,
    /// Highlight is a:highlight: Kind "" or "solid" with its colour.
    pub highlight: Fill,
    /// Lang is a:rPr@lang ("" when not set).
    pub lang: String,
    /// Link is a:hlinkClick.
    pub link: Link,
}

/// Link is a run's click hyperlink (a:hlinkClick).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Link {
    /// Href is the target of an external hyperlink relationship (a URL),
    /// the link HTML can create.
    pub href: String,
    /// Other is a link HTML shows but cannot create: the action
    /// (ppaction://...) or "internal" for a link to a part of the package,
    /// "unresolved" when the relationship cannot be read.
    pub other: String,
    /// Title is @tooltip.
    pub title: String,
}

impl Link {
    /// zero reports whether the link is the zero value.
    pub(crate) fn zero(&self) -> bool {
        todo!()
    }
}

/// Fill is a run's text fill.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fill {
    /// Kind is "" (not set, or a:solidFill without a colour), "solid",
    /// "none" (a:noFill) or the element name of a fill HTML shows but
    /// cannot create: gradFill, blipFill, pattFill, grpFill. For a
    /// bullet colour it is "", "solid" or "text" (a:buClrTx).
    pub kind: String,
    pub color: Color,
}

/// Color is a solid fill's colour as written, plus its displayed hex.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Color {
    pub color: pptx_derive::Color,
    /// Hex is the displayed RRGGBB without '#', "" if unknown. It is a
    /// derived value: it is shown, never compared or written.
    pub hex: String,
}

impl Fmt {
    /// zero reports whether f sets nothing the HTML would show.
    pub(crate) fn zero(&self) -> bool {
        todo!()
    }

    /// bare reports whether f shows nothing but (possibly) a language: such
    /// runs show no boundary between them when their languages agree.
    pub(crate) fn bare(&self) -> bool {
        todo!()
    }
}

impl Color {
    /// spec is the colour as written in the form of the read model's
    /// data-color attribute, without the displayed hex.
    pub(crate) fn spec(&self) -> String {
        todo!()
    }

    /// plain reports whether the colour shows as a CSS variable.
    pub(crate) fn plain(&self) -> bool {
        todo!()
    }

    /// dataColor is the colour in data-color form: the spec, followed by the
    /// displayed hex (or #? when unknown) unless it is a plain sRGB colour.
    pub(crate) fn data_color(&self, hex: bool) -> String {
        todo!()
    }
}

/// Render writes b as HTML in the grammar the read view emits, with
/// displayed colours; an equation's data-ref is equation:n alone (see
/// RenderAt).
pub fn render(b: &Body) -> String {
    todo!()
}

/// RenderAt is Render for the text of the address at (slide3/s17, a
/// table cell slide3/s17/row:2/cell:1, or the slide whose notes these
/// are): an equation's data-ref is at/equation:n, the address SetAt and
/// the delete list take.
pub fn render_at(b: &Body, at: &str) -> String {
    todo!()
}

/// Equal reports whether a and b show the same text body, colours compared
/// as written rather than as displayed.
pub fn equal(a: &Body, b: &Body) -> bool {
    todo!()
}

/// key renders b without displayed colour values: two bodies with the
/// same key show the same thing whatever the theme.
pub(crate) fn key(b: &Body) -> String {
    todo!()
}

/// render writes a text body as HTML, with displayed colours when hex is
/// set and equations' data-ref under the address at.
pub(crate) fn render_(b: &Body, hex: bool, at: &str) -> String {
    todo!()
}

pub(crate) static ALGN_CSS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([("ctr", "center"), ("just", "justify"), ("l", "left"), ("r", "right")]));

/// paraLang is the language a paragraph's tag shows: the language of
/// every run (line breaks aside) when they all have the same one, else "".
pub(crate) fn para_lang(runs: &[Run]) -> String {
    todo!()
}

/// paraStyles are the paragraph's CSS declarations, in canonical order.
pub(crate) fn para_styles(p: &Para) -> Vec<String> {
    todo!()
}

/// renderPara writes one paragraph as HTML in the given tag, equations'
/// data-ref under the address at.
pub(crate) fn render_para(w: &mut String, p: &Para, tag: &str, hex: bool, at: &str) {
    todo!()
}

/// colorCSS writes a colour property: var(--scheme) for a plain scheme
/// colour, else the displayed #hex (when known and hex is set) with the
/// colour as written in the data attribute.
pub(crate) fn color_css(prop: &str, data: &str, c: &Color, hex: bool, styles: &mut Vec<String>, attrs: &mut Vec<String>) {
    todo!()
}

/// renderRun writes a run; plang is the language its paragraph's tag
/// shows, which the run does not repeat.
pub(crate) fn render_run(w: &mut String, r: &Run, hex: bool, plang: &str) {
    todo!()
}

/// eqRef is the data-ref of equation run r under the address at:
/// at/equation:n, or equation:n when at is "". A run Parse read and SetAt
/// has not resolved keeps the data-ref it was given.
pub(crate) fn eq_ref(at: &str, r: &Run) -> String {
    todo!()
}

/// fontCSS writes a typeface as a CSS font-family value: var(--mj-lt) for
/// a theme font reference, else the quoted name. A typeface starting
/// with + that no CSS variable can name ("+mj lt", a defect a file may
/// store) is quoted too, so the value reads back as stored.
pub(crate) fn font_css(tf: &str) -> String {
    todo!()
}

/// canonical merges adjacent runs that show nothing but the same language
/// and drops empty ones: HTML cannot show either boundary.
pub(crate) fn canonical(runs: &[Run]) -> Vec<Run> {
    todo!()
}

/// decimal writes v / 10^scale exactly, without trailing zeros.
pub(crate) fn decimal(v: i64, scale: i64) -> String {
    todo!()
}

/// undecimal reads a decimal with at most scale fraction digits as an
/// integer count of 10^-scale.
pub(crate) fn undecimal(s: &str, scale: i64) -> Option<i64> {
    todo!()
}

/// xmlText escapes s for XHTML text exactly as the read model does,
/// replacing characters XML cannot carry with U+FFFD.
pub(crate) fn xml_text(s: &str) -> String {
    todo!()
}

/// shownText is the text as the read model shows it, before escaping.
pub(crate) fn shown_text(s: &str) -> String {
    todo!()
}

/// attrEsc escapes s for a double-quoted HTML attribute value.
pub(crate) fn attr_esc(s: &str) -> String {
    todo!()
}

/// cssStr escapes s for use inside a quoted CSS string.
pub(crate) fn css_str(s: &str) -> String {
    todo!()
}
