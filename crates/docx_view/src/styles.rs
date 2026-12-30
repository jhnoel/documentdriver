use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// CSS is the preview stylesheet docxdriver 0.5.2 ships with the HTML
/// projection (html/styles.rs CSS), scoped to a .docxdriver container.
pub const CSS: &str = ".docxdriver { font-family: Calibri, Arial, sans-serif; line-height: 1.2; color: #111; }\n.docxdriver p, .docxdriver h1, .docxdriver h2, .docxdriver h3, .docxdriver h4, .docxdriver h5, .docxdriver h6 { white-space: pre-wrap; tab-size: 4; min-height: 1em; }\n.docxdriver p { margin: 0 0 .6em; }\n.docxdriver table { border-collapse: collapse; max-width: 100%; }\n.docxdriver td, .docxdriver th { border: 1px solid #aaa; padding: .3em .5em; vertical-align: top; }\n.docxdriver img { max-width: 100%; }\n.docxdriver ins { color: #067a35; text-decoration: underline; }\n.docxdriver del { color: #b32323; text-decoration: line-through; }\n.docxdriver [data-format-change] { background: #fff1b8; }\n.docxdriver [data-field] { background: #f2f4f7; }\n.docxdriver ol, .docxdriver ul { padding-left: 2em; }\n.docxdriver li > p { margin-bottom: .25em; }\n.docxdriver [data-marker]::marker { content: attr(data-marker) \" \"; }\n.docxdriver aside { border-top: 1px solid #ddd; margin-top: 1em; font-size: .9em; }\n.docxdriver [data-break=\"page\"] { break-after: page; }\n.docxdriver [data-break=\"column\"] { break-after: column; }\n.docxdriver header, .docxdriver footer { color: #555; }\n";

/// vertAlign is a run's w:vertAlign as the projection shows it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum VertAlign {
    #[default]
    Baseline = 0,
    Superscript = 1,
    Subscript = 2,
}

impl VertAlign {
    /// tag returns the HTML tag for a vertical alignment, sup or sub.
    pub(crate) fn tag(self) -> &'static str {
        match self {
            VertAlign::Superscript => "sup",
            _ => "sub",
        }
    }
}

/// The reset bits of fmtState.resets: an explicitly disabled property.
pub(crate) const RESET_BOLD: u8 = 1;

pub(crate) const RESET_ITALIC: u8 = 2;

pub(crate) const RESET_UNDERLINE: u8 = 4;

pub(crate) const RESET_STRIKE: u8 = 8;

pub(crate) const RESET_BASELINE: u8 = 16;

/// fmtState is a character's formatting as the projection renders it
/// (docxdriver's html::Fmt). It is comparable.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FmtState {
    pub(crate) character_style: String,
    pub(crate) resets: u8,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) strike: bool,
    pub(crate) vert: VertAlign,
    /// palette name, "" for none
    pub(crate) highlight: String,
    pub(crate) color: u32,
    pub(crate) has_color: bool,
    /// twips (model.HpsMeasure)
    pub(crate) size: u32,
    pub(crate) has_size: bool,
    pub(crate) font: String,
    pub(crate) has_font: bool,
}

/// highlights is the ST_HighlightColor palette and the CSS color reads write
/// for each entry, in docxdriver's order.
pub(crate) static HIGHLIGHTS: &[(&str, &str)] = &[
    ("black", "#000000"),
    ("blue", "#0000FF"),
    ("cyan", "#00FFFF"),
    ("green", "#00FF00"),
    ("magenta", "#FF00FF"),
    ("red", "#FF0000"),
    ("yellow", "#FFFF00"),
    ("white", "#FFFFFF"),
    ("darkBlue", "#000080"),
    ("darkCyan", "#008080"),
    ("darkGreen", "#008000"),
    ("darkMagenta", "#800080"),
    ("darkRed", "#800000"),
    ("darkYellow", "#808000"),
    ("darkGray", "#808080"),
    ("lightGray", "#C0C0C0"),
    ("none", "transparent"),
];

/// highlightCSS returns the CSS color for highlight palette name, or empty when unknown.
pub(crate) fn highlight_css(name: &str) -> &'static str {
    HIGHLIGHTS
        .iter()
        .find(|(n, _)| *n == name)
        .map_or("", |(_, css)| css)
}

/// isHighlight reports whether name is a known highlight palette name.
pub(crate) fn is_highlight(name: &str) -> bool {
    !highlight_css(name).is_empty()
}

/// formatFloat writes f as Rust's f64 Display does: the shortest digits
/// that read back as f, never in exponent form.
pub(crate) fn format_float(f: f64) -> String {
    gostd::strconv::format_float(f, 'f', -1, 64)
}

/// rustTrim trims Unicode white space, as Rust's str::trim.
pub(crate) fn rust_trim(s: &str) -> &str {
    gostd::strings::trim_space(s)
}

/// isControl is Rust's char::is_control (general category Cc).
pub(crate) fn is_control(r: char) -> bool {
    r.is_control()
}

/// parseRustF64 parses s as Rust's str::parse::<f64> does: decimal or
/// exponent notation with an optional sign, or inf, infinity and nan in any
/// case. Go's hexadecimal and underscore forms are refused.
pub(crate) fn parse_rust_f64(s: &str) -> Option<f64> {
    if gostd::strings::contains_any(s, "_xXpP") {
        return None;
    }
    match gostd::strconv::parse_float_value(s, 64) {
        // Out of range, Rust saturates to an infinity or rounds to 0.
        (_, Some(err)) if !err.is(&gostd::strconv::err_range()) => None,
        (f, _) => Some(f),
    }
}

/// parseFontFamily validates a font family name: quotes trimmed, at most
/// 127 bytes, no control characters or CSS/markup delimiters.
pub(crate) fn parse_font_family(v: &str) -> Option<&str> {
    let v = rust_trim(v).trim_matches(['\'', '"']);
    (v.len() <= 127 && !v.contains(|r: char| is_control(r) || ";<>{}\\".contains(r))).then_some(v)
}

/// inlineCSS is the inline style a run with f carries beyond its tags.
pub(crate) fn inline_css(f: &FmtState) -> String {
    let mut b = String::new();
    if f.resets & RESET_BOLD != 0 && !f.bold {
        b.push_str("font-weight:normal;");
    }
    if f.resets & RESET_ITALIC != 0 && !f.italic {
        b.push_str("font-style:normal;");
    }
    if f.resets & (RESET_UNDERLINE | RESET_STRIKE) != 0 && !f.underline && !f.strike {
        b.push_str("text-decoration:none;");
    }
    if f.resets & RESET_BASELINE != 0 && f.vert == VertAlign::Baseline {
        b.push_str("vertical-align:baseline;");
    }
    if !f.highlight.is_empty() {
        b.push_str(&format!(
            "background-color:{};",
            highlight_css(&f.highlight)
        ));
    }
    if f.has_color {
        b.push_str(&format!("color:#{};", hex6(f.color)));
    }
    if f.has_size {
        b.push_str(&format!("font-size:{};", size_css(f.size)));
    }
    if f.has_font {
        b.push_str(&format!("font-family:{};", f.font));
    }
    b
}

/// hex6 formats v as at least six uppercase hex digits.
pub(crate) fn hex6(v: u32) -> String {
    format!("{v:06X}")
}

/// withoutInheritedCSS drops the run properties the paragraph already gives
/// its content; a font size stays on super- and subscript text.
pub(crate) fn without_inherited_css(mut f: FmtState, in_: &InheritFmt) -> FmtState {
    if f.has_color && in_.has_color && in_.color == f.color {
        (f.color, f.has_color) = (0, false);
    }
    if f.has_size && in_.has_size && f.vert == VertAlign::Baseline && in_.size == f.size {
        (f.size, f.has_size) = (0, false);
    }
    if f.has_font && in_.has_font && in_.font == f.font {
        f.font.clear();
        f.has_font = false;
    }
    if f.resets & RESET_BOLD != 0 && !f.bold && in_.weight_normal {
        f.resets &= !RESET_BOLD;
    }
    if f.resets & RESET_ITALIC != 0 && !f.italic && in_.style_normal {
        f.resets &= !RESET_ITALIC;
    }
    f
}

/// cssString writes a declaration map in key order.
pub(crate) fn css_string(m: &BTreeMap<String, String>) -> String {
    let mut b = String::with_capacity(m.iter().map(|(k, v)| k.len() + v.len() + 2).sum());
    for (k, v) in m {
        put(&mut b, &[k, ":", v, ";"]);
    }
    b
}

/// Styles is the styles part's cascade: document defaults, style chains by
/// w:basedOn, and the CSS each yields (docxdriver's styles::Styles).
#[derive(Default)]
pub struct Styles {
    pub(crate) x: Option<Rc<docx_model::XML>>,
    pub(crate) nodes: BTreeMap<Cow<'static, str>, Node>,
    /// def is the default paragraph style, if any.
    pub(crate) def: Cow<'static, str>,
    pub(crate) has_def: bool,
    /// Document defaults: the w:pPrDefault/w:pPr and w:rPrDefault/w:rPr.
    pub(crate) p_default: Option<Node>,
    pub(crate) r_default: Option<Node>,
    pub(crate) chains: RefCell<HashMap<String, Rc<[Node]>>>,
    pub(crate) run_fmt: RefCell<HashMap<RunKey, FmtState>>,
    /// fmtMemo is runFormat by value: the formatting of a run is fixed by
    /// its paragraph's style, its character style and the bytes of its
    /// property bag (fmtKey), and most runs of a document share a few.
    pub(crate) fmt_memo: RefCell<HashMap<FmtKey, HashMap<Vec<u8>, FmtState>>>,
    /// catalog are the resolved style declarations (catalogDecls).
    pub(crate) catalog: RefCell<HashMap<String, Rc<CatalogEntry>>>,
    /// charProps are the run properties of each character style's chain
    /// (characterProps).
    pub(crate) char_props: RefCell<HashMap<String, Rc<RunProps>>>,
    /// bases and table_bases are what each paragraph and table style gives
    /// a run (paragraph_base, table_base).
    pub(crate) bases: RefCell<HashMap<Option<String>, Rc<Base>>>,
    pub(crate) table_bases: RefCell<HashMap<Option<String>, Rc<Base>>>,
    /// pkg takes the notes on run property values read cannot show
    /// (noteBad), noted the values already noted.
    pub(crate) pkg: Option<Rc<docx_model::Package>>,
    pub(crate) noted: RefCell<HashSet<Node>>,
    /// bare is the last paragraph found to have no w:pPr, with its first
    /// w: child element: paragraph_style is asked for every run of a
    /// paragraph, and finding none takes a look at every child. A new w:pPr
    /// goes before every other w: element (not always before a text, a
    /// comment or an element of another vocabulary), so the answer holds
    /// while that element is the same.
    pub(crate) bare: Cell<Option<(Node, Option<Node>)>>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RunKey {
    pub(crate) run: Node,
    pub(crate) original: bool,
}

/// fmtKey is what runFormat reads besides the bytes of the run's w:rPr:
/// the view, the paragraph style (and whether the run is in a paragraph
/// with one) and the character style. Everything else runFormat reads
/// from the w:rPr goes by local names and attribute values, which its
/// bytes fix; only the w:rStyle lookup is namespace-aware, so the
/// character style is in the key itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FmtKey {
    pub(crate) original: bool,
    pub(crate) in_para: bool,
    pub(crate) has_p_style: bool,
    pub(crate) has_r_pr: bool,
    pub(crate) has_r_style: bool,
    pub(crate) p_style: Cow<'static, str>,
    pub(crate) r_style: Cow<'static, str>,
}

/// LoadStyles reads the styles part beside the main document part. A part
/// that is absent or not well formed gives an empty cascade.
pub fn load_styles(pkg: &Rc<docx_model::Package>) -> Rc<Styles> {
    let mut s = Styles {
        pkg: Some(pkg.clone()),
        ..Default::default()
    };
    let Some(x) = pkg.part(&pkg.styles_part_name()) else {
        return Rc::new(s);
    };
    x.doc.node().walk(&mut |n| {
        if docx_model::is_w(n, "style") {
            if let Some(id) = docx_model::attr(n, "styleId") {
                if !s.has_def
                    && docx_model::attr_or(n, "type") == "paragraph"
                    && matches!(&*docx_model::attr_or(n, "default"), "1" | "true")
                {
                    (s.def, s.has_def) = (id.clone(), true);
                }
                s.nodes.insert(id, n);
            }
        } else if docx_model::is_w(n, "pPrDefault") {
            s.p_default.get_or_insert(n);
        } else if docx_model::is_w(n, "rPrDefault") {
            s.r_default.get_or_insert(n);
        }
        true
    });
    s.x = Some(x);
    Rc::new(s)
}

/// maxStyleChain is the most styles of a w:basedOn chain that are read:
/// the style itself and its nearest bases. A longer one gets a note.
const MAX_STYLE_CHAIN: usize = 64;

impl Styles {
    /// DefaultParagraphStyle is the paragraph style marked w:default, which
    /// unstyled paragraphs use.
    pub fn default_paragraph_style(&self) -> Option<&str> {
        self.has_def.then_some(&*self.def)
    }

    /// paragraphStyle is the paragraph's style id, or the default style.
    pub(crate) fn paragraph_style(&self, p: Node, original: bool) -> Option<Cow<'static, str>> {
        let bare = Some((
            p,
            p.elements_seq()
                .find(|e| matches!(e.space(), "" | docx_model::NSW | docx_model::NS_STRICT_W)),
        ));
        let mut ppr = None;
        if self.bare.get() != bare {
            ppr = docx_model::property_bag(p, "pPr", original);
            if ppr.is_none() && docx_model::child_w(p, "pPr").is_none() {
                self.bare.set(bare);
            }
        }
        ppr.and_then(|ppr| docx_model::child_w(ppr, "pStyle"))
            .and_then(|ps| docx_model::attr(ps, "val"))
            .or_else(|| self.has_def.then(|| self.def.clone()))
    }

    /// chain returns the style elements of id's w:basedOn chain, base first,
    /// at most the maxStyleChain nearest.
    pub(crate) fn chain(&self, id: &str) -> Rc<[Node]> {
        let known = self.chains.borrow().get(id).cloned();
        if let Some(c) = known {
            return c;
        }
        let mut nodes = Vec::new();
        let mut seen = HashSet::new();
        let mut cur = Some(Cow::Owned(id.to_string()));
        while let Some(style) = cur {
            let Some(&n) = self.nodes.get(&style) else {
                break;
            };
            if !seen.insert(n) {
                break;
            }
            if nodes.len() == MAX_STYLE_CHAIN {
                if let Some(pkg) = &self.pkg {
                    pkg.note(&pkg.styles_part_name(), &format!("a style has more than {MAX_STYLE_CHAIN} styles in its w:basedOn chain: read shows what the nearest {MAX_STYLE_CHAIN} give"));
                }
                break;
            }
            nodes.push(n);
            cur = docx_model::child_w(n, "basedOn").and_then(|b| docx_model::attr(b, "val"));
        }
        nodes.reverse();
        let nodes: Rc<[Node]> = nodes.into();
        self.chains
            .borrow_mut()
            .insert(id.to_string(), nodes.clone());
        nodes
    }

    /// applyChain adds style id's chain CSS to m, paragraph or run as run
    /// selects. A paragraph's resolved CSS goes through paragraphCascade,
    /// which also resolves the indents.
    pub(crate) fn apply_chain(
        &self,
        id: &str,
        has: bool,
        run: bool,
        m: &mut BTreeMap<String, String>,
    ) {
        if self.x.is_none() || !has {
            return;
        }
        let name = if run { "rPr" } else { "pPr" };
        for &n in self.chain(id).iter() {
            if let Some(p) = docx_model::child_w(n, name) {
                if run {
                    self.note_bad(p);
                }
                collect_css(p, run, m);
            }
        }
    }

    /// defaults adds document default paragraph or run CSS to m: the stored
    /// w:docDefaults of the styles part, and nothing when the document has no
    /// styles part or no defaults there (no value is substituted for one the
    /// document does not store; ruling B24). A paragraph's resolved CSS goes
    /// through paragraphCascade, which also resolves the indents.
    pub(crate) fn defaults(&self, run: bool, m: &mut BTreeMap<String, String>) {
        let (d, name) = if run {
            (self.r_default, "rPr")
        } else {
            (self.p_default, "pPr")
        };
        if let Some(p) = d.and_then(|d| docx_model::child_w(d, name)) {
            if run {
                self.note_bad(p);
            }
            collect_css(p, run, m);
        }
    }

    /// paragraphDecls is the paragraph's resolved paragraph declarations,
    /// and the data-indent-chars read shows for it ("" for none).
    pub(crate) fn paragraph_decls(
        &self,
        p: Node,
        original: bool,
    ) -> (BTreeMap<String, String>, String) {
        let mut m = BTreeMap::new();
        let id = self.paragraph_style(p, original);
        let ppr = docx_model::property_bag(p, "pPr", original);
        let st = self.paragraph_cascade(id.as_deref().unwrap_or(""), id.is_some(), ppr, &mut m);
        (m, st.chars_attr())
    }

    /// Catalog is the resolved CSS of every style, keyed by style id. It resolves
    /// them in id order: resolving a style records the read notes on its values
    /// (noteBad), and a read lists its notes in the order they were recorded.
    pub fn catalog(&self) -> BTreeMap<String, String> {
        let css = |id: &str| {
            self.catalog_decls(id)
                .map(|e| e.css.clone())
                .unwrap_or_default()
        };
        self.nodes
            .keys()
            .map(|id| (id.to_string(), css(id)))
            .collect()
    }

    /// runFormat is the run's resolved formatting: document defaults, its
    /// paragraph's style, its character style and its direct properties. CSS
    /// the projection cannot carry gives no formatting at all, as in docxdriver.
    pub(crate) fn run_format(&self, run: Node, original: bool) -> FmtState {
        let k = RunKey { run, original };
        let known = self.run_fmt.borrow().get(&k).cloned();
        if let Some(f) = known {
            return f;
        }
        let mut key = self.paragraph_key(run, original);
        let rpr = docx_model::property_bag(run, "rPr", original);
        let mut raw = Vec::new();
        if let Some(rpr) = rpr {
            key.has_r_pr = true;
            raw = rpr.bytes();
            if let Some(id) =
                docx_model::child_w(rpr, "rStyle").and_then(|rs| docx_model::attr(rs, "val"))
            {
                (key.r_style, key.has_r_style) = (id, true);
            }
        }
        let same = self
            .fmt_memo
            .borrow()
            .get(&key)
            .and_then(|by_raw| by_raw.get(&raw))
            .cloned();
        let f = same.unwrap_or_else(|| {
            let f = self.resolve_run_format(&key, rpr);
            self.fmt_memo
                .borrow_mut()
                .entry(key)
                .or_default()
                .insert(raw, f.clone());
            f
        });
        self.run_fmt.borrow_mut().insert(k, f.clone());
        f
    }

    /// paragraphKey is the part of a run's fmtKey its paragraph fixes: the
    /// view, whether the run is in a paragraph and that paragraph's style.
    pub(crate) fn paragraph_key(&self, run: Node, original: bool) -> FmtKey {
        let mut key = FmtKey {
            original,
            ..Default::default()
        };
        let p =
            std::iter::successors(run.parent(), |p| p.parent()).find(|&p| docx_model::is_w(p, "p"));
        if let Some(p) = p {
            key.in_para = true;
            if let Some(id) = self.paragraph_style(p, original) {
                (key.p_style, key.has_p_style) = (id, true);
            }
        }
        key
    }

    /// paragraphRunProps adds to r the run properties a run gets before its
    /// own: the document defaults, then its paragraph's style chain (key).
    pub(crate) fn paragraph_run_props(&self, key: &FmtKey, r: &mut RunProps) {
        if let Some(p) = self.r_default.and_then(|d| docx_model::child_w(d, "rPr")) {
            self.collect_run(p, r);
        }
        if key.in_para {
            self.run_chain(&key.p_style, key.has_p_style, r);
        }
    }

    /// resolveRunFormat computes runFormat for a run with key and property
    /// bag rpr (nil when it has none): document defaults, the paragraph's
    /// style, the character style and the direct properties, in that order.
    pub(crate) fn resolve_run_format(&self, key: &FmtKey, rpr: Option<Node>) -> FmtState {
        let mut r = RunProps::default();
        self.paragraph_run_props(key, &mut r);
        if let Some(rpr) = rpr {
            if key.has_r_style {
                self.run_chain(&key.r_style, true, &mut r);
            }
            self.collect_run(rpr, &mut r);
        }
        r.format()
    }

    /// characterProps is the run properties style id's chain sets, base
    /// first, memoised: what the style's catalog CSS gives a span.
    pub(crate) fn character_props(&self, id: &str) -> Rc<RunProps> {
        let known = self.char_props.borrow().get(id).cloned();
        known.unwrap_or_else(|| {
            let mut r = RunProps::default();
            self.run_chain(id, true, &mut r);
            let r = Rc::new(r);
            self.char_props
                .borrow_mut()
                .insert(id.to_string(), r.clone());
            r
        })
    }

    /// collectRun adds the run properties of the w:rPr p to r
    /// (collectRunProps), noting the values it leaves out (noteBad).
    pub(crate) fn collect_run(&self, p: Node, r: &mut RunProps) {
        self.note_bad(p);
        collect_run_props(p, r);
    }

    /// noteBad records one read note for each run property of the w:rPr p
    /// whose value read cannot show (model.BadRunValue), at the part that
    /// holds it (the main document part for a private copy): the value is
    /// left out and the text shows what it inherits.
    pub(crate) fn note_bad(&self, p: Node) {
        let Some(pkg) = &self.pkg else { return };
        for n in p.children_seq() {
            let why = docx_model::bad_run_value(n);
            if why.is_empty() || !self.noted.borrow_mut().insert(n) {
                continue;
            }
            let at = pkg.part_of(n).unwrap_or_else(|| pkg.document_part_name());
            let shown = docx_model::bad_run_value_shown(n);
            pkg.note(
                &at,
                &format!(
                    "{shown} is {why}: read leaves it out, and the text shows what it inherits"
                ),
            );
        }
    }

    /// runChain adds the run properties of style id's chain to r, base first.
    pub(crate) fn run_chain(&self, id: &str, has: bool, r: &mut RunProps) {
        if self.x.is_none() || !has {
            return;
        }
        for &n in self.chain(id).iter() {
            if let Some(p) = docx_model::child_w(n, "rPr") {
                self.collect_run(p, r);
            }
        }
    }
}

/// isOff reports whether v is a value that turns an on/off property off.
pub(crate) fn is_off(v: &str) -> bool {
    matches!(v, "0" | "false" | "off")
}

/// isHexByte reports whether c is a hexadecimal digit.
pub(crate) fn is_hex_byte(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

/// allHex reports whether every byte of v is a hexadecimal digit.
pub(crate) fn all_hex(v: &str) -> bool {
    v.bytes().all(is_hex_byte)
}

/// localName returns n's local name, or empty for a non-element.
pub(crate) fn local_name(n: impl Into<Option<Node>>) -> &'static str {
    n.into()
        .filter(|&n| docx_model::is_element(n))
        .map_or("", |n| n.local())
}

/// collectCSS adds the CSS of property container p (a w:rPr when run, else
/// a w:pPr) to m.
pub(crate) fn collect_css(p: Node, run: bool, m: &mut BTreeMap<String, String>) {
    for n in p.children_seq() {
        let name = local_name(n);
        let val = docx_model::attr_or(n, "val");
        if run {
            collect_run_css(n, name, &val, m);
        } else {
            collect_paragraph_css(n, name, &val, m);
        }
    }
}

/// collectRunCSS adds run property n's CSS for name and val to m. A
/// value read cannot show (model.BadRunValue) adds nothing.
pub(crate) fn collect_run_css(n: Node, name: &str, val: &str, m: &mut BTreeMap<String, String>) {
    if !docx_model::bad_run_value(n).is_empty() {
        return;
    }
    let mut set = |k: &str, v: String| {
        m.insert(k.to_string(), v);
    };
    match name {
        "highlight" if is_highlight(val) => set("--docx-highlight", val.to_string()),
        "b" => set(
            "font-weight",
            if is_off(val) { "normal" } else { "bold" }.to_string(),
        ),
        "i" => set(
            "font-style",
            if is_off(val) { "normal" } else { "italic" }.to_string(),
        ),
        "u" | "strike" => {
            let token = if name == "u" {
                "underline"
            } else {
                "line-through"
            };
            let before = m.remove("text-decoration").unwrap_or_default();
            let mut deco: Vec<&str> = gostd::strings::fields(&before);
            deco.retain(|v| *v != token && *v != "none");
            if !matches!(val, "0" | "none" | "false" | "off") {
                deco.push(token);
            }
            let deco = if deco.is_empty() {
                "none".to_string()
            } else {
                deco.join(" ")
            };
            m.insert("text-decoration".to_string(), deco);
        }
        "vertAlign" => {
            let v = match val {
                "superscript" => "super",
                "subscript" => "sub",
                _ => "baseline",
            };
            set("vertical-align", v.to_string());
        }
        "color" if val.len() == 6 && all_hex(val) => set("color", format!("#{val}")),
        "sz" => {
            if let Some(v) = size_twips(val) {
                set("font-size", size_css(v));
            }
        }
        "rFonts" => {
            if let Some(v) = docx_model::run_font(n) {
                set("font-family", v.into_owned());
            }
        }
        _ => {}
    }
}

/// collectParagraphCSS adds paragraph property n's CSS for name and val
/// to m. An alignment of start or end, Strict's names of left and right
/// (model.SideOf), shows as left or right, as w:start shows as a left
/// margin. A page break before the paragraph shows as break-before: page, or
/// auto where it is stored as off. The indents (w:ind) resolve across the cascade's layers, not one
/// layer at a time: paragraphCascade declares them.
pub(crate) fn collect_paragraph_css(
    n: Node,
    name: &str,
    val: &str,
    m: &mut BTreeMap<String, String>,
) {
    match name {
        "jc" => {
            let align = match docx_model::side_of(val) {
                v @ ("left" | "right" | "center") => v,
                "both" => "justify",
                _ => return,
            };
            m.insert("text-align".to_string(), align.to_string());
        }
        "spacing" => {
            for (a, css) in [("before", "margin-top"), ("after", "margin-bottom")] {
                if let Some(v) = docx_model::twips_measure(&docx_model::attr_or(n, a)) {
                    m.insert(css.to_string(), format_float(v as f64 / 20.0) + "pt");
                }
            }
            if let Some(v) = line_twips(&docx_model::attr_or(n, "line")) {
                let height = if docx_model::attr(n, "lineRule").is_none_or(|rule| rule == "auto") {
                    format_float(f64::from(v) / 240.0)
                } else {
                    format_float(f64::from(v) / 20.0) + "pt"
                };
                m.insert("line-height".to_string(), height);
            }
        }
        "pageBreakBefore" => {
            let value = if is_off(val) { "auto" } else { "page" };
            m.insert("break-before".to_string(), value.to_string());
        }
        _ => {}
    }
}

impl Styles {
    /// shownCharacterStyle is the character style read shows for a run's
    /// properties rpr (nil for none): its w:rStyle when that names a declared
    /// character style, else "".
    pub(crate) fn shown_character_style(&self, rpr: Option<Node>) -> Cow<'static, str> {
        let Some(rs) = rpr.and_then(|rpr| docx_model::child_w(rpr, "rStyle")) else {
            return Cow::Borrowed("");
        };
        let id = docx_model::attr_or(rs, "val");
        match self.nodes.get(&id) {
            Some(&n) if docx_model::attr_or(n, "type") == "character" => id,
            _ => Cow::Borrowed(""),
        }
    }

    /// projectRun renders direct properties separately from named styles,
    /// without those that repeat what the text has anyway (drop_redundant).
    /// Where the markup has no style reference, retain the resolved values.
    /// In a paragraph whose markup does not carry its style's run formatting
    /// (not direct), a run with a character style also keeps what the
    /// document defaults and the paragraph's style give it, less what its
    /// character style sets: the style's span gives those.
    pub(crate) fn project_run(&self, run: Node, original: bool, direct: bool) -> FmtState {
        let rpr = docx_model::property_bag(run, "rPr", original);
        let style = self.shown_character_style(rpr);
        if !direct && style.is_empty() {
            return self.run_format(run, original);
        }
        let Some(rpr) = rpr else {
            return FmtState::default();
        };
        let mut props = RunProps::default();
        if !direct {
            self.paragraph_run_props(&self.paragraph_key(run, original), &mut props);
            props.clear_set_by(&self.character_props(&style));
        }
        self.collect_run(rpr, &mut props);
        if direct {
            self.drop_redundant(run, rpr, original, &style, &mut props);
        }
        let mut f = props.format();
        f.character_style = style.into_owned();
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page break before a paragraph shows as break-before, and one a
    /// paragraph turns off, against its style, as auto.
    #[test]
    fn page_break_before() {
        let w = docx_model::NSW;
        for (attr, want) in [
            ("", "page"),
            (r#" w:val="true""#, "page"),
            (r#" w:val="1""#, "page"),
            (r#" w:val="0""#, "auto"),
            (r#" w:val="false""#, "auto"),
            (r#" w:val="off""#, "auto"),
        ] {
            let xml = format!(r#"<w:pPr xmlns:w="{w}"><w:pageBreakBefore{attr}/></w:pPr>"#);
            let x = docx_model::parse_xml(xml.as_bytes()).expect("parse");
            let mut m = BTreeMap::from([("break-before".to_string(), "page".to_string())]);
            collect_css(x.root().expect("root"), false, &mut m);
            assert_eq!(css_string(&m), format!("break-before:{want};"), "{attr}");
        }
    }

    /// A chain gives its nearest MAX_STYLE_CHAIN styles, base first.
    #[test]
    fn long_style_chain() {
        let w = docx_model::NSW;
        let mut xml = format!(r#"<w:styles xmlns:w="{w}"><w:style w:styleId="S0"/>"#);
        for i in 1..=MAX_STYLE_CHAIN {
            let base = i - 1;
            xml += &format!(r#"<w:style w:styleId="S{i}"><w:basedOn w:val="S{base}"/></w:style>"#);
        }
        let doc = ooxml_tree::parse((xml + "</w:styles>").as_bytes()).unwrap();
        let mut s = Styles::default();
        for n in doc.root().unwrap().elements_seq() {
            s.nodes.insert(docx_model::attr(n, "styleId").unwrap(), n);
        }
        for (last, first) in [(MAX_STYLE_CHAIN - 1, "S0"), (MAX_STYLE_CHAIN, "S1")] {
            let chain = s.chain(&format!("S{last}"));
            assert_eq!(chain.len(), MAX_STYLE_CHAIN);
            assert_eq!(docx_model::attr_or(chain[0], "styleId"), first);
        }
    }

    /// A w:pPr that is added or removed is seen, wherever it goes, though
    /// the paragraph had none when it was asked before.
    #[test]
    fn a_new_paragraph_style_is_seen() {
        let w = docx_model::NSW;
        let ns = [("w".to_string(), w.to_string())].into();
        for lead in ["", "\n  ", "<!-- c -->", "<x:y/>", " <x:y/> <x:y/>"] {
            for rest in ["", "<w:r/>", "<w:r/><w:r/>"] {
                let doc = ooxml_tree::parse(
                    format!("<w:p xmlns:w=\"{w}\" xmlns:x=\"x\">{lead}{rest}</w:p>").as_bytes(),
                )
                .unwrap();
                let p = doc.root().unwrap();
                let s = Styles {
                    has_def: true,
                    def: "Normal".into(),
                    ..Default::default()
                };
                let style = || {
                    [false, true]
                        .map(|original| s.paragraph_style(p, original).unwrap().into_owned())
                };
                assert_eq!(style(), ["Normal"; 2]);
                let first = p.elements_seq().find(|e| docx_model::is_w(*e, "r"));
                let ppr =
                    ooxml_tree::parse_fragment(br#"<w:pPr><w:pStyle w:val="A"/></w:pPr>"#, &ns)
                        .unwrap()[0];
                match first {
                    Some(r) => p.insert_before(ppr, r).unwrap(),
                    None => p.append_child(ppr).unwrap(),
                }
                assert_eq!(style()[0], "A", "{lead:?} {rest:?}");
                ppr.remove().unwrap();
                assert_eq!(style(), ["Normal"; 2], "{lead:?} {rest:?}");
            }
        }
    }

    #[test]
    fn numbers() {
        assert_eq!(hex6(0xabc), "000ABC");
        assert_eq!(format_float(1e21), "1000000000000000000000");
        assert_eq!(format_float(-0.0), "-0");
        for (s, want) in [
            ("1e400", Some(f64::INFINITY)),
            ("+.5", Some(0.5)),
            ("Inf", Some(f64::INFINITY)),
        ] {
            assert_eq!(parse_rust_f64(s), want, "{s}");
        }
        for s in ["0x1p4", "1_0", "", "1pt"] {
            assert_eq!(parse_rust_f64(s), None, "{s:?}");
        }
    }

    #[test]
    fn font_families() {
        assert_eq!(parse_font_family(" 'Arial' "), Some("Arial"));
        assert_eq!(parse_font_family("a;b"), None);
        assert_eq!(parse_font_family(&"a".repeat(128)), None);
    }
}
