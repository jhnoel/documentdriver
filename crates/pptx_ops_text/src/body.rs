use crate::*;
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

/// Run is one text run (a:r), or, when Br is set, a line break (a:br), or,
/// when Eq is not 0, an equation (a14:m), or, when Fld is not 0, a field
/// (a:fld). Runs are kept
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
    /// Fld is, for a field (a slide number, a date), its 1-based number
    /// among the fields of the text body, as Eq is for an equation. A field
    /// shows as a placeholder, <opaque data-ref="<at>/field:<Fld>"
    /// data-kind="field" data-text="<Text>">, inside its formatting: Text
    /// is what the file stores for it, derived, and Fmt its own.
    pub fld: i64,
    /// Ref is the placeholder's data-ref as Parse read it, for an equation
    /// or a field sent back; SetAt resolves it to Eq or Fld against the
    /// body written. "" otherwise.
    pub ref_: String,
}

impl Run {
    /// eq reports whether the run is an equation placeholder.
    pub(crate) fn eq(&self) -> bool {
        self.eq != 0 || !self.ref_.is_empty() && !is_field_ref(&self.ref_)
    }

    /// fld reports whether the run is a field placeholder.
    pub(crate) fn fld(&self) -> bool {
        self.fld != 0 || is_field_ref(&self.ref_)
    }

    /// held reports whether the run is a placeholder, of either kind.
    pub(crate) fn held(&self) -> bool {
        self.eq != 0 || self.fld != 0 || !self.ref_.is_empty()
    }

    /// mark returns which placeholder the run is; its n is 0 for one Parse
    /// read and SetAt has not resolved.
    pub(crate) fn mark(&self) -> Mark {
        let field = self.fld();
        Mark {
            field,
            n: if field { self.fld } else { self.eq },
        }
    }

    /// resolve makes the placeholder run the one m names.
    pub(crate) fn resolve(&mut self, m: Mark) {
        (self.eq, self.fld) = if m.field { (0, m.n) } else { (m.n, 0) };
        self.ref_.clear();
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
        *self == Link::default()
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
        fmt_key(self).is_empty()
    }

    /// bare reports whether f shows nothing but (possibly) a language: such
    /// runs show no boundary between them when their languages agree.
    pub(crate) fn bare(&self) -> bool {
        // A run shows no language its paragraph already does.
        let mut w = String::new();
        render_fmt(&mut w, "", self, false, &self.lang);
        w.is_empty()
    }
}

impl Color {
    /// spec is the colour as written in the form of the read model's
    /// data-color attribute, without the displayed hex.
    pub(crate) fn spec(&self) -> String {
        let c = &self.color;
        let mut parts: Vec<String> = Vec::new();
        match c.kind.as_str() {
            "srgb" => {
                if c.mods.is_empty() {
                    return format!("#{}", c.val);
                }
                parts.push(format!("srgb:{}", c.val));
            }
            "scheme" => parts.push(c.val.clone()),
            "hsl" | "scrgb" => parts.push(format!(
                "{}:{},{},{}",
                c.kind, c.comp[0], c.comp[1], c.comp[2]
            )),
            _ => parts.push(format!("{}:{}", c.kind, c.val)),
        }
        for m in &c.mods {
            if m.val.is_empty() {
                parts.push(m.name.clone());
            } else {
                parts.push(format!("{}={}", m.name, m.val));
            }
        }
        parts.join(" ")
    }

    /// plain_ref is the reference to the CSS variable the colour shows as:
    /// a plain scheme colour with a name a variable can have.
    pub(crate) fn plain_ref(&self) -> Option<String> {
        (self.color.kind == "scheme" && self.color.mods.is_empty())
            .then(|| htmlx::var_ref(&self.color.val))
            .flatten()
    }

    /// dataColor is the colour in data-color form: the spec, followed by the
    /// displayed hex (or #? when unknown) unless it is a plain sRGB colour.
    pub(crate) fn data_color(&self, hex: bool) -> String {
        let mut s = self.spec();
        if hex && !(self.color.kind == "srgb" && self.color.mods.is_empty()) {
            if self.hex.is_empty() {
                s.push_str(" #?");
            } else {
                s.push_str(" #");
                s.push_str(&self.hex);
            }
        }
        s
    }
}

/// Render writes b as HTML in the grammar the read view emits, with
/// displayed colours; an equation's data-ref is equation:n alone (see
/// RenderAt).
pub fn render(b: &Body) -> String {
    render_(b, true, "")
}

/// RenderAt is Render for the text of the address at (slide3/s17, a
/// table cell slide3/s17/row:2/cell:1, or the slide whose notes these
/// are): an equation's data-ref is at/equation:n, the address SetAt and
/// the delete list take.
pub fn render_at(b: &Body, at: &str) -> String {
    render_(b, true, at)
}

/// Equal reports whether a and b show the same text body, colours compared
/// as written rather than as displayed.
pub fn equal(a: &Body, b: &Body) -> bool {
    key(a) == key(b)
}

/// key renders b without displayed colour values: two bodies with the
/// same key show the same thing whatever the theme.
pub(crate) fn key(b: &Body) -> String {
    render_(b, false, "")
}

/// render writes a text body as HTML, with displayed colours when hex is
/// set and equations' data-ref under the address at.
pub(crate) fn render_(b: &Body, hex: bool, at: &str) -> String {
    let mut w = String::new();
    let mut list = "";
    for p in &b.paras {
        let (want, tag) = if p.bullet.starts_with("char:") {
            ("ul", "li")
        } else if p.bullet.starts_with("autonum:") {
            ("ol", "li")
        } else {
            ("", "p")
        };
        if want != list {
            if !list.is_empty() {
                w.push_str(&format!("</{list}>"));
            }
            if !want.is_empty() {
                w.push_str(&format!("<{want}>"));
            }
            list = want;
        }
        render_para(&mut w, p, tag, hex, at);
    }
    if !list.is_empty() {
        w.push_str(&format!("</{list}>"));
    }
    w
}

pub(crate) static ALGN_CSS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("ctr", "center"),
            ("just", "justify"),
            ("l", "left"),
            ("r", "right"),
        ])
    });

/// paraLang is the language a paragraph's tag shows: the language of
/// every run (line breaks aside) when they all have the same one, else "".
pub(crate) fn para_lang(runs: &[Run]) -> &str {
    let mut lang: Option<&str> = None;
    for r in runs {
        if r.br || r.eq() {
            continue;
        }
        match lang {
            None => lang = Some(&r.fmt.lang),
            Some(l) if r.fmt.lang != l => return "",
            Some(_) => {}
        }
    }
    lang.unwrap_or("")
}

/// paraStyles are the paragraph's CSS declarations, in canonical order.
pub(crate) fn para_styles(p: &Para) -> Vec<String> {
    let mut styles = Vec::new();
    if let Some(css) = ALGN_CSS.get(p.algn.as_str()) {
        styles.push(format!("text-align:{css}"));
    }
    let f = &p.pf;
    for (prop, v) in [
        ("line-height", &f.ln_spc),
        ("margin-top", &f.spc_bef),
        ("margin-bottom", &f.spc_aft),
        ("margin-left", &f.mar_l),
        ("margin-right", &f.mar_r),
        ("text-indent", &f.indent),
        ("tab-size", &f.def_tab),
    ] {
        if !v.is_empty() {
            styles.push(format!("{prop}:{v}"));
        }
    }
    styles
}

/// renderPara writes one paragraph as HTML in the given tag, equations'
/// data-ref under the address at.
pub(crate) fn render_para(w: &mut String, p: &Para, tag: &str, hex: bool, at: &str) {
    let runs = canonical(&p.runs);
    let lang = para_lang(&runs);
    w.push('<');
    w.push_str(tag);
    let styles = para_styles(p);
    if !styles.is_empty() {
        w.push_str(&format!(" style=\"{}\"", attr_esc(&styles.join(";"))));
    }
    let mut attr = |name: &str, v: &str| w.push_str(&format!(" {name}=\"{}\"", attr_esc(v)));
    if !p.algn.is_empty() && !ALGN_CSS.contains_key(p.algn.as_str()) {
        attr("data-algn", &p.algn);
    }
    if p.lvl > 1 {
        attr("data-level", &p.lvl.to_string());
    }
    if let Some(ch) = p.bullet.strip_prefix("char:") {
        attr("data-char", ch);
    } else if let Some(typ) = p.bullet.strip_prefix("autonum:") {
        attr("data-type", typ);
    } else if !p.bullet.is_empty() {
        attr("data-bullet", &p.bullet);
    }
    let f = &p.pf;
    if !f.start_at.is_empty() {
        attr("data-start", &f.start_at);
    }
    if !f.bu_font.is_empty() {
        attr("data-bu-font", &f.bu_font);
    }
    if !f.bu_size.is_empty() {
        attr("data-bu-size", &f.bu_size);
    }
    match f.bu_clr.kind.as_str() {
        "text" => attr("data-bu-color", "text"),
        "solid" => attr("data-bu-color", &f.bu_clr.color.data_color(hex)),
        _ => {}
    }
    if !f.tabs.is_empty() {
        attr("data-tabs", &f.tabs);
    }
    if !f.dir.is_empty() {
        attr("dir", &f.dir);
    }
    if !lang.is_empty() {
        attr("lang", lang);
    }
    w.push('>');
    for r in &runs {
        if r.eq() {
            w.push_str(&format!(
                "<opaque data-ref=\"{}\" data-kind=\"equation\"></opaque>",
                attr_esc(&eq_ref(at, r))
            ));
            continue;
        }
        render_run(w, r, hex, lang, at);
    }
    w.push_str(&format!("</{tag}>"));
}

/// colorCSS writes a colour property: var(--scheme) for a plain scheme
/// colour, else the displayed #hex (when known and hex is set) with the
/// colour as written in the data attribute.
pub(crate) fn color_css(
    prop: &str,
    data: &str,
    c: &Color,
    hex: bool,
    styles: &mut Vec<String>,
    attrs: &mut Vec<String>,
) {
    if let Some(v) = c.plain_ref() {
        styles.push(format!("{prop}:{v}"));
        return;
    }
    if hex && !c.hex.is_empty() {
        styles.push(format!("{prop}:#{}", c.hex));
    }
    attrs.push(format!("{data}=\"{}\"", attr_esc(&c.data_color(hex))));
}

/// renderRun writes a run; plang is the language its paragraph's tag
/// shows, which the run does not repeat. A field's data-ref is under the
/// address at; its data-text, a displayed value, is written with hex.
pub(crate) fn render_run(w: &mut String, r: &Run, hex: bool, plang: &str, at: &str) {
    if r.br {
        w.push_str("<br/>");
        return;
    }
    if !r.fld() {
        render_fmt(w, &xml_text(&r.text), &r.fmt, hex, plang);
        return;
    }
    let mut placeholder = format!(
        "<opaque data-ref=\"{}\" data-kind=\"field\"",
        attr_esc(&eq_ref(at, r))
    );
    if hex {
        placeholder += &format!(" data-text=\"{}\"", attr_esc(&r.text));
    }
    placeholder += "></opaque>";
    render_fmt(w, &placeholder, &r.fmt, hex, plang);
}

/// render_fmt writes txt, a run's content as HTML, inside the formatting f.
pub(crate) fn render_fmt(w: &mut String, text: &str, f: &Fmt, hex: bool, plang: &str) {
    let mut closes: Vec<&str> = Vec::new();
    let mut open = |tag: &str, end: &'static str| {
        w.push_str(tag);
        closes.push(end);
    };
    let link = &f.link;
    let a = if !link.href.is_empty() {
        format!("<a href=\"{}\"", attr_esc(&link.href))
    } else if !link.other.is_empty() {
        format!("<a data-link=\"{}\"", attr_esc(&link.other))
    } else {
        String::new()
    };
    if !a.is_empty() {
        let title = if link.title.is_empty() {
            String::new()
        } else {
            format!(" title=\"{}\"", attr_esc(&link.title))
        };
        open(&format!("{a}{title}>"), "</a>");
    }
    if f.b == "on" {
        open("<b>", "</b>");
    }
    if f.i == "on" {
        open("<i>", "</i>");
    }
    match f.u.as_str() {
        "" | "none" => {}
        "sng" => open("<u>", "</u>"),
        u => open(&format!("<u data-u=\"{}\">", attr_esc(u)), "</u>"),
    }
    match f.strike.as_str() {
        "" | "noStrike" => {}
        "sngStrike" => open("<s>", "</s>"),
        s => open(&format!("<s data-strike=\"{}\">", attr_esc(s)), "</s>"),
    }
    let (mut styles, mut attrs): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    if f.b == "off" {
        styles.push("font-weight:normal".into());
    }
    if f.i == "off" {
        styles.push("font-style:normal".into());
    }
    if f.u == "none" {
        styles.push("text-decoration:none".into());
    }
    if !f.size.is_empty() {
        styles.push(format!("font-size:{}pt", f.size));
    }
    match f.fill.kind.as_str() {
        "solid" => color_css(
            "color",
            "data-color",
            &f.fill.color,
            hex,
            &mut styles,
            &mut attrs,
        ),
        "none" => styles.push("color:transparent".into()),
        "" => {}
        kind => attrs.push(format!("data-fill=\"{kind}\"")),
    }
    if f.has_font {
        styles.push(format!("font-family:{}", font_css(&f.font)));
    }
    if !f.baseline.is_empty() {
        styles.push(format!("vertical-align:{}", f.baseline));
    }
    match f.cap.as_str() {
        "all" => styles.push("text-transform:uppercase".into()),
        "small" => styles.push("font-variant:small-caps".into()),
        "none" => styles.push("text-transform:none".into()),
        _ => {}
    }
    if !f.spc.is_empty() {
        styles.push(format!("letter-spacing:{}", f.spc));
    }
    if f.highlight.kind == "solid" {
        color_css(
            "background-color",
            "data-highlight",
            &f.highlight.color,
            hex,
            &mut styles,
            &mut attrs,
        );
    }
    if f.strike == "noStrike" {
        attrs.push("data-strike=\"noStrike\"".into());
    }
    if f.lang != plang {
        attrs.push(format!("lang=\"{}\"", attr_esc(&f.lang)));
    }
    if !styles.is_empty() || !attrs.is_empty() {
        w.push_str("<span");
        if !styles.is_empty() {
            w.push_str(&format!(" style=\"{}\"", attr_esc(&styles.join(";"))));
        }
        for a in &attrs {
            w.push(' ');
            w.push_str(a);
        }
        w.push('>');
        w.push_str(text);
        w.push_str("</span>");
    } else {
        w.push_str(text);
    }
    for c in closes.iter().rev() {
        w.push_str(c);
    }
}

/// eqRef is the data-ref of placeholder run r under the address at:
/// at/equation:n or at/field:n, without at/ when at is "". A run Parse read
/// and SetAt has not resolved keeps the data-ref it was given.
pub(crate) fn eq_ref(at: &str, r: &Run) -> String {
    match r.mark() {
        Mark { n: 0, .. } => r.ref_.clone(),
        m => m.address(at),
    }
}

/// fontCSS writes a typeface as a CSS font-family value: var(--mj-lt) for
/// a theme font reference, else the quoted name. A typeface starting
/// with + that no CSS variable can name ("+mj lt", a defect a file may
/// store) is quoted too, so the value reads back as stored.
pub(crate) fn font_css(tf: &str) -> String {
    tf.strip_prefix('+')
        .and_then(htmlx::var_ref)
        .unwrap_or_else(|| htmlx::quote_name(tf))
}

/// canonical merges adjacent runs that show nothing but the same language
/// and drops empty ones: HTML cannot show either boundary.
pub(crate) fn canonical(runs: &[Run]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::with_capacity(runs.len());
    for r in runs {
        if !r.br && !r.held() && r.fmt.bare() {
            if r.text.is_empty() {
                continue;
            }
            if let Some(l) = out.last_mut()
                && !l.br
                && !l.held()
                && l.fmt.bare()
                && l.fmt.lang == r.fmt.lang
            {
                l.text.push_str(&r.text);
                continue;
            }
        }
        out.push(r.clone());
    }
    out
}

/// decimal writes v / 10^scale exactly, without trailing zeros.
pub(crate) fn decimal(v: i64, scale: i64) -> String {
    let neg = v < 0;
    let mut s = if neg { v.wrapping_neg() } else { v }.to_string();
    let scale = scale as usize;
    while s.len() <= scale {
        s.insert(0, '0');
    }
    let (ip, fp) = s.split_at(s.len() - scale);
    let fp = fp.trim_end_matches('0');
    let mut out = ip.to_string();
    if !fp.is_empty() {
        out.push('.');
        out.push_str(fp);
    }
    if neg && out != "0" {
        out.insert(0, '-');
    }
    out
}

/// undecimal reads a decimal with at most scale fraction digits as an
/// integer count of 10^-scale.
pub(crate) fn undecimal(s: &str, scale: i64) -> Option<i64> {
    let scale = scale as usize;
    let (neg, s) = match s.strip_prefix('-') {
        Some(s) => (true, s),
        None => (false, s),
    };
    let (ip, fp) = s.split_once('.').unwrap_or((s, ""));
    if ip.is_empty() && fp.is_empty() || fp.len() > scale || fp.contains('.') {
        return None;
    }
    if !ip.bytes().chain(fp.bytes()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    if ip.len() + scale > 17 {
        return None;
    }
    let digits = format!("{ip}{fp:0<scale$}");
    let v = gostd::strconv::parse_int(&digits, 10, 64).ok()?;
    Some(if neg { -v } else { v })
}

/// xmlText escapes s for XHTML text exactly as the read model does,
/// replacing characters XML cannot carry with U+FFFD.
pub(crate) fn xml_text(s: &str) -> String {
    let mut b = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => b.push_str("&amp;"),
            '<' => b.push_str("&lt;"),
            '>' => b.push_str("&gt;"),
            c if !ooxml_xmlscan::is_xml_char(c) => b.push('\u{fffd}'),
            c => b.push(c),
        }
    }
    b
}

/// shownText is the text as the read model shows it, before escaping.
pub(crate) fn shown_text(s: &str) -> String {
    if ooxml_xmlscan::invalid_char_at(s) < 0 {
        return s.to_string();
    }
    s.chars()
        .map(|c| {
            if ooxml_xmlscan::is_xml_char(c) {
                c
            } else {
                '\u{fffd}'
            }
        })
        .collect()
}

/// attrEsc escapes s for a double-quoted HTML attribute value.
pub(crate) fn attr_esc(s: &str) -> String {
    xml_text(s).replace('"', "&quot;")
}
