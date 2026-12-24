use crate::*;
use gostd::fmt::{U, q};
use gostd::unicode::utf8;
use gostd::{errorf, errors, strconv, strings};
use pptx_ops_edit::check_attr;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrGrammar is wrapped by every error Parse returns: the HTML uses
    /// something outside the text grammar. Nothing is ever dropped silently.
    pub fn err_grammar = "html outside the text grammar"
}

/// Normalise parses h and renders it back: the form the read view shows
/// after text.set writes h (given displayed colours that match the theme).
pub fn normalise(h: &str) -> std::result::Result<String, gostd::Error> {
    Ok(render(&parse(h)?))
}

/// hnode is a parsed HTML element or text node.
#[derive(Clone, Default)]
pub(crate) struct Hnode {
    /// "" for text
    pub(crate) tag: String,
    pub(crate) attrs: Vec<Hattr>,
    pub(crate) kids: Vec<Hnode>,
    pub(crate) text: String,
    /// byte offset in the source, for errors
    pub(crate) off: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Hattr {
    pub(crate) name: String,
    pub(crate) val: String,
}

impl Hnode {
    /// attr returns the value of the node's named attribute and whether it is present.
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.val.as_str())
    }
}

/// bad!(off, "...", ..) returns the grammar error at byte offset off.
macro_rules! bad {
    ($off:expr, $($arg:tt)+) => { return Err(gerr($off, format!($($arg)+))) };
}

/// gerr returns a grammar error at byte offset off.
pub(crate) fn gerr(off: i64, msg: impl Into<String>) -> gostd::Error {
    let e = err_grammar();
    errorf!(wrap e; "{e}: at byte {off}: {}", msg.into())
}

/// Parse reads an HTML fragment in the grammar the read view emits:
///
///   - blocks: <p> or <ul>/<ol> holding <li>; or, instead of blocks, bare
///     inline content, which is one paragraph. Whitespace between blocks
///     is ignored.
///   - paragraph attributes: style="text-align:left|center|right|justify",
///     data-algn (other a:pPr@algn values), data-level (1-9),
///     data-bullet="none|picture" on <p>, data-char on <li> in <ul>,
///     data-type on <li> in <ol>.
///   - inline: text, <br/>, <b>, <i>, <u> (data-u for underline types other
///     than sng), <span> with style (font-weight:normal|bold,
///     font-style:normal|italic, text-decoration:none|underline|line-through,
///     font-size:Npt, color:var(--scheme) | a cli::COLOR_FORMS form
///     | transparent, font-family:var(--theme-font) | 'name'), data-color
///     (a colour with modifiers, as the view writes it) and data-fill.
///
/// Formatting elements may nest in any order; they must not contradict
/// each other. Anything else is an error naming the element or attribute.
///
/// A value in the grammar's form that its schema type's range does not
/// allow (a font size under 1pt) is an error; ParseEdit reads it.
pub fn parse(h: &str) -> std::result::Result<Body, gostd::Error> {
    Parser { edit: false }.parse(h)
}

/// ParseEdit is Parse for html that replaces existing text (text.set,
/// slide.set_speaker_notes, object.set): a value its schema type's range does not
/// allow is read, since the text may already hold it (a defect read shows
/// as stored), and the build refuses it with a *RangeError wherever it
/// would write it. Every other error is Parse's.
pub fn parse_edit(h: &str) -> std::result::Result<Body, gostd::Error> {
    Parser { edit: true }.parse(h)
}

/// parser reads the text grammar; edit is set for ParseEdit.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Parser {
    pub(crate) edit: bool,
}

impl Parser {
    /// fault returns the parse error for a value check's err at off: nil when
    /// err is a RangeError and ps reads for an edit (the build checks the
    /// value where it writes it), else err as a grammar error.
    pub(crate) fn fault(
        self,
        off: i64,
        err: Option<gostd::Error>,
    ) -> std::result::Result<(), gostd::Error> {
        match err {
            Some(err) if !(self.edit && is_range(&err)) => Err(gerr(off, err.to_string())),
            _ => Ok(()),
        }
    }

    /// kept returns v, a value's canonical form, or the parse error for its
    /// check's err: always when the value has no form (""), else as fault.
    fn kept(
        self,
        off: i64,
        v: String,
        err: Option<gostd::Error>,
    ) -> std::result::Result<String, gostd::Error> {
        match err {
            Some(err) if v.is_empty() => Err(gerr(off, err.to_string())),
            err => self.fault(off, err).map(|()| v),
        }
    }

    /// parse is Parse, with ps's handling of values out of range.
    pub(crate) fn parse(self, h: &str) -> std::result::Result<Body, gostd::Error> {
        let root = parse_dom(h)?;
        let mut block = false;
        for k in &root.kids {
            match k.tag.as_str() {
                "p" | "ul" | "ol" => block = true,
                "li" => bad!(k.off, "<li> outside <ul> or <ol>"),
                _ => {}
            }
        }
        let mut b = Body::default();
        if !block {
            let runs = self.inline(&root.kids, &Fmt::default())?;
            b.paras.push(Para {
                lvl: 1,
                runs,
                ..Default::default()
            });
            return Ok(b);
        }
        let blank = |s: &str| strings::trim(s, " \t\r\n").is_empty();
        for k in &root.kids {
            match k.tag.as_str() {
                "" => {
                    if !blank(&k.text) {
                        bad!(
                            k.off,
                            "text {} beside block elements; put it in a <p>",
                            short(&k.text)
                        );
                    }
                }
                "p" => b.paras.push(self.para(k, "")?),
                "ul" | "ol" => {
                    if let Some(a) = k.attrs.first() {
                        bad!(k.off, "<{}> takes no attributes ({})", k.tag, a.name);
                    }
                    let mut n = 0;
                    for li in &k.kids {
                        match li.tag.as_str() {
                            "" => {
                                if !blank(&li.text) {
                                    bad!(
                                        li.off,
                                        "text {} directly in <{}>; put it in an <li>",
                                        short(&li.text),
                                        k.tag
                                    );
                                }
                                continue;
                            }
                            "li" => {}
                            _ => bad!(
                                li.off,
                                "<{}> in <{}>: only <li> is allowed (levels are data-level, not nested lists)",
                                li.tag,
                                k.tag
                            ),
                        }
                        b.paras.push(self.para(li, &k.tag)?);
                        n += 1;
                    }
                    if n == 0 {
                        bad!(k.off, "empty <{}>", k.tag);
                    }
                }
                _ => bad!(
                    k.off,
                    "inline <{}> beside block elements; put it in a <p>",
                    k.tag
                ),
            }
        }
        Ok(b)
    }
}

/// short returns s quoted (%q), truncated to twenty bytes with an ellipsis
/// when longer.
pub(crate) fn short(s: &str) -> String {
    if s.len() > 20 {
        return strconv::quote_bytes(&[&s.as_bytes()[..20], b"..."].concat());
    }
    q(s)
}

/// cssAlign returns the a:pPr@algn value of a text-align value.
pub(crate) fn css_align(v: &str) -> Option<&'static str> {
    match v {
        "left" => Some("l"),
        "center" => Some("ctr"),
        "right" => Some("r"),
        "justify" => Some("just"),
        _ => None,
    }
}

/// The schema's values (alignments, autonumber schemes, underlines,
/// scheme, system and preset colour names, modifiers, sizes, levels)
/// are checked against the tables generated from the pinned schemas
/// (edit.CheckAttr, edit.CheckColor), not kept here; these are the fills
/// data-fill takes.
pub(crate) const OTHER_FILLS: [&str; 4] = ["gradFill", "blipFill", "pattFill", "grpFill"];

/// set returns a set containing each given string.
pub(crate) fn set_(s: &[&str]) -> BTreeMap<String, bool> {
    s.iter().map(|x| (x.to_string(), true)).collect()
}

impl Parser {
    /// para reads a <p> (list "") or an <li> in a <ul> or <ol>.
    pub(crate) fn para(self, n: &Hnode, list: &str) -> std::result::Result<Para, gostd::Error> {
        let mut p = Para {
            lvl: 1,
            ..Default::default()
        };
        for a in &n.attrs {
            let allowed = match a.name.as_str() {
                "style" | "data-algn" | "data-level" | "data-bu-font" | "data-bu-size"
                | "data-bu-color" | "data-tabs" | "dir" | "lang" => true,
                "data-bullet" => list.is_empty(),
                "data-char" => list == "ul",
                "data-type" | "data-start" => list == "ol",
                _ => false,
            };
            if !allowed {
                bad!(
                    n.off,
                    "attribute {} on <{}> not allowed here",
                    a.name,
                    n.tag
                );
            }
        }
        if let Some(v) = n.attr("style") {
            let decls =
                css_decls(v).map_err(|err| gerr(n.off, format!("<{}> style: {err}", n.tag)))?;
            let mut seen = BTreeSet::new();
            for d in &decls {
                if !seen.insert(&d.prop) {
                    bad!(n.off, "<{}> style sets {} twice", n.tag, d.prop);
                }
                if let Err(err) = para_decl(&mut p, d) {
                    self.fault(n.off, wrap(&format!("<{}> ", n.tag), Some(err)))?;
                }
            }
        }
        if let Some(v) = n.attr("data-algn") {
            self.fault(
                n.off,
                schema_value("data-algn: ", "a:CT_TextParagraphProperties", "algn", v).err(),
            )?;
            if !p.algn.is_empty() && p.algn != v {
                bad!(n.off, "text-align and data-algn={} disagree", q(v));
            }
            p.algn = v.to_string();
        }
        if let Some(v) = n.attr("data-level") {
            // data-level is lvl+1 (a:ST_TextIndentLevelType, 0 to 8).
            // A level past 9 is read's for a file that stores one.
            let l = match strconv::atoi(v) {
                Ok(l) if strconv::itoa(l) == v && l >= 1 => l,
                _ => bad!(n.off, "data-level={}: want 1 to 9", q(v)),
            };
            self.fault(n.off, level(l).err())?;
            p.lvl = l;
        }
        match list {
            "" => {
                if let Some(v) = n.attr("data-bullet") {
                    if v != "none" && v != "picture" {
                        bad!(
                            n.off,
                            "data-bullet={}: want none or picture (bullets are <ul>/<ol>)",
                            q(v)
                        );
                    }
                    p.bullet = v.to_string();
                }
            }
            "ul" => {
                let Some(v) = n.attr("data-char") else {
                    bad!(
                        n.off,
                        "<li> in <ul> needs data-char (the bullet character); for an inherited bullet use <p>"
                    );
                };
                if v.is_empty() {
                    self.fault(n.off, Some(out_of_range("empty data-char")))?;
                }
                p.bullet = format!("char:{v}");
            }
            "ol" => {
                let Some(v) = n.attr("data-type") else {
                    bad!(
                        n.off,
                        "<li> in <ol> needs data-type (the autonumber scheme); for an inherited bullet use <p>"
                    );
                };
                self.fault(
                    n.off,
                    schema_value("data-type: ", "a:CT_TextAutonumberBullet", "type", v).err(),
                )?;
                p.bullet = format!("autonum:{v}");
                if let Some(s) = n.attr("data-start") {
                    self.fault(n.off, wrap("data-start: ", start_at(s).err()))?;
                    p.pf.start_at = s.to_string();
                }
            }
            _ => {}
        }
        self.bullet_attrs(n, &mut p.pf)?;
        if let Some(v) = n.attr("dir") {
            if v != "rtl" && v != "ltr" {
                bad!(n.off, "dir={}: want rtl or ltr", q(v));
            }
            p.pf.dir = v.to_string();
        }
        let mut ctx = Fmt::default();
        if let Some(v) = n.attr("lang") {
            self.fault(n.off, wrap("lang: ", check_lang(v).err()))?;
            ctx.lang = v.to_string();
        }
        p.runs = self.inline(&n.kids, &ctx)?;
        Ok(p)
    }
}

/// number reports whether s is a decimal number: digits with an optional
/// fraction, or (when bare) a fraction alone.
fn number(s: &str, bare: bool) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    match s.split_once('.') {
        None => digits(s),
        Some((whole, frac)) => (digits(whole) || bare && whole.is_empty()) && digits(frac),
    }
}

/// reLen matches `^(-?([0-9]+(\.[0-9]+)?|\.[0-9]+))pt$` and returns the number.
pub(crate) fn re_len(v: &str) -> Option<&str> {
    v.strip_suffix("pt")
        .filter(|m| number(m.strip_prefix('-').unwrap_or(m), true))
}

/// rePct matches `^(-?([0-9]+(\.[0-9]+)?|\.[0-9]+))%$` and returns the number.
pub(crate) fn re_pct(v: &str) -> Option<&str> {
    v.strip_suffix('%')
        .filter(|m| number(m.strip_prefix('-').unwrap_or(m), true))
}

/// reTabStop matches `^(-?[0-9]+(?:\.[0-9]+)?pt)(:([^:\s]*))?$` and returns
/// the position, the alignment with its colon ("" for none) and without.
pub(crate) fn re_tab_stop(v: &str) -> Option<(&str, &str, &str)> {
    let (len, suffix) = v.split_at(v.find(':').unwrap_or(v.len()));
    let algn = suffix.strip_prefix(':').unwrap_or(suffix);
    let num = len.strip_suffix("pt")?;
    let ok = number(num.strip_prefix('-').unwrap_or(num), false)
        && !algn.contains([':', '\t', '\n', '\x0c', '\r', ' ']);
    ok.then_some((len, suffix, algn))
}

/// paraDecl applies one paragraph style declaration.
pub(crate) fn para_decl(p: &mut Para, d: &Decl) -> std::result::Result<(), gostd::Error> {
    const PPR: &str = "a:CT_TextParagraphProperties";
    let length = |neg: bool, attr: &str| {
        let (canon, _, err) = length_pt(&d.val, neg, PPR, attr);
        (canon, err)
    };
    #[allow(
        clippy::needless_late_init,
        reason = "most arms assign a field and err together"
    )]
    let err;
    match d.prop.as_str() {
        "text-align" => {
            let Some(a) = css_align(&d.val) else {
                gostd::bail!(
                    "text-align:{}: want left, center, right or justify (data-algn for others)",
                    d.val
                );
            };
            p.algn = a.to_string();
            err = None;
        }
        "line-height" => (p.pf.ln_spc, err) = spacing(&d.val),
        "margin-top" => (p.pf.spc_bef, err) = spacing(&d.val),
        "margin-bottom" => (p.pf.spc_aft, err) = spacing(&d.val),
        "margin-left" => (p.pf.mar_l, err) = length(false, "marL"),
        "margin-right" => (p.pf.mar_r, err) = length(false, "marR"),
        "text-indent" => (p.pf.indent, err) = length(true, "indent"),
        "tab-size" => (p.pf.def_tab, err) = length(false, "defTabSz"),
        _ => gostd::bail!(
            "style property {}: paragraphs take text-align, line-height, margin-top, margin-bottom, margin-left, margin-right, text-indent and tab-size",
            d.prop
        ),
    }
    match wrap(&format!("{}:", d.prop), err) {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

impl Parser {
    /// bulletAttrs reads the bullet font, size and colour and the tab stops.
    pub(crate) fn bullet_attrs(
        self,
        n: &Hnode,
        f: &mut PFmt,
    ) -> std::result::Result<(), gostd::Error> {
        if let Some(v) = n.attr("data-bu-font") {
            if v == "text" {
                f.bu_font = v.to_string();
            } else {
                let tf = font_family(v).map_err(|err| {
                    gerr(
                        n.off,
                        format!("data-bu-font: {err} (or text, to follow the text)"),
                    )
                })?;
                check_attr("a:CT_TextFont", "typeface", &tf)
                    .map_err(|err| gerr(n.off, format!("data-bu-font: {err}")))?;
                f.bu_font = font_css(&tf);
            }
        }
        if let Some(v) = n.attr("data-bu-size") {
            if v == "text" {
                f.bu_size = v.to_string();
            } else {
                let (sz, err) = bullet_size(v);
                let err = wrap(&format!("data-bu-size={}: ", q(v)), err);
                f.bu_size = self.kept(n.off, sz, err)?;
            }
        }
        if let Some(v) = n.attr("data-bu-color") {
            if v == "text" {
                f.bu_clr = Fill {
                    kind: "text".into(),
                    ..Default::default()
                };
            } else {
                let (c, disp, err) = parse_data_color(v);
                self.fault(n.off, wrap(&format!("data-bu-color={}: ", q(v)), err))?;
                f.bu_clr = solid(c, if disp == "?" { String::new() } else { disp });
            }
        }
        if let Some(v) = n.attr("data-tabs") {
            let (tabs, err) = tab_stops(v);
            f.tabs = self.kept(n.off, tabs, err)?;
        }
        Ok(())
    }

    /// inline reads paragraph content under the formatting ctx.
    pub(crate) fn inline(
        self,
        kids: &[Hnode],
        ctx: &Fmt,
    ) -> std::result::Result<Vec<Run>, gostd::Error> {
        let mut out = Vec::new();
        self.walk(kids, ctx, true, &mut out)?;
        Ok(canonical(&out))
    }

    /// walk adds the runs of kids under the formatting ctx to out; top says
    /// that they stand directly in their paragraph.
    fn walk(
        self,
        kids: &[Hnode],
        ctx: &Fmt,
        top: bool,
        out: &mut Vec<Run>,
    ) -> std::result::Result<(), gostd::Error> {
        for k in kids {
            match k.tag.as_str() {
                "" => out.push(Run {
                    text: k.text.clone(),
                    fmt: ctx.clone(),
                    ..Default::default()
                }),
                "br" => out.push(Run {
                    br: true,
                    ..Default::default()
                }),
                "opaque" => out.push(placeholder(k, ctx, top)?),
                _ => {
                    let f = self.apply(k, ctx)?;
                    if k.kids.is_empty() && !f.zero() {
                        out.push(Run {
                            fmt: f,
                            ..Default::default()
                        }); // an empty formatted run
                        continue;
                    }
                    self.walk(&k.kids, &f, false, out)?;
                }
            }
        }
        Ok(())
    }
}

/// rePlaceholder matches a placeholder's data-ref,
/// `^(?:.+/)?(?:equation|field):[1-9][0-9]{0,8}$`: an address ending in
/// equation:n or field:n (n from 1, no leading zero).
pub(crate) fn re_placeholder(v: &str) -> bool {
    let head = v.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &v[head.len()..];
    if digits.is_empty() || digits.len() > 9 || digits.starts_with('0') {
        return false;
    }
    match head
        .strip_suffix("equation:")
        .or_else(|| head.strip_suffix("field:"))
    {
        None => false,
        Some("") => true,
        Some(at) => at.len() > 1 && at.ends_with('/') && !at.contains('\n'),
    }
}

/// placeholder reads an <opaque> element, the placeholder read shows for
/// an equation or a field, as a run carrying its data-ref. data-kind and a
/// field's data-text are derived and ignored. The placeholder is empty. An
/// equation stands directly in its paragraph (top): formatting around it
/// would say nothing about the equation, and is refused rather than
/// dropped. A field has formatting of its own, ctx.
pub(crate) fn placeholder(
    n: &Hnode,
    ctx: &Fmt,
    top: bool,
) -> std::result::Result<Run, gostd::Error> {
    let field = n.attr("data-ref").is_some_and(is_field_ref);
    if let Some(a) = n.attrs.iter().find(|a| {
        a.name != "data-ref" && a.name != "data-kind" && (a.name != "data-text" || !field)
    }) {
        bad!(n.off, "attribute {} on <opaque> not allowed", a.name);
    }
    let Some(ref_) = n.attr("data-ref") else {
        bad!(n.off, "<opaque> needs data-ref, the address read shows");
    };
    if !re_placeholder(ref_) {
        bad!(
            n.off,
            "data-ref={} on <opaque>: want an equation or field address as read shows it (slide3/s17/equation:1, slide3/s17/field:1)",
            short(ref_)
        );
    }
    if !n.kids.is_empty() {
        bad!(n.off, "<opaque> is an empty placeholder; it holds nothing");
    }
    if field {
        return Ok(Run {
            text: n.attr("data-text").unwrap_or_default().to_string(),
            fmt: ctx.clone(),
            ref_: ref_.to_string(),
            ..Default::default()
        });
    }
    if !top {
        bad!(
            n.off,
            "<opaque> of an equation inside formatting; it stands directly in its paragraph"
        );
    }
    Ok(Run {
        ref_: ref_.to_string(),
        ..Default::default()
    })
}

impl Parser {
    /// apply returns ctx with the formatting of element n added.
    pub(crate) fn apply(self, n: &Hnode, ctx: &Fmt) -> std::result::Result<Fmt, gostd::Error> {
        const RPR: &str = "a:CT_TextCharacterProperties";
        let only = |names: &[&str]| match n.attrs.iter().find(|a| !names.contains(&a.name.as_str()))
        {
            Some(a) => Err(gerr(
                n.off,
                format!("attribute {} on <{}> not allowed", a.name, n.tag),
            )),
            None => Ok(()),
        };
        let mut f = ctx.clone();
        match n.tag.as_str() {
            "b" | "i" => {
                only(&[])?;
                let cur = if n.tag == "i" { &mut f.i } else { &mut f.b };
                if cur == "off" {
                    bad!(n.off, "<{}> inside a span that sets it normal", n.tag);
                }
                *cur = "on".to_string();
            }
            "u" => {
                only(&["data-u"])?;
                let mut u = "sng";
                if let Some(v) = n.attr("data-u") {
                    if v == "none" {
                        bad!(n.off, "data-u=\"none\": use text-decoration:none");
                    }
                    self.fault(n.off, schema_value("data-u: ", RPR, "u", v).err())?;
                    u = v;
                }
                if !f.u.is_empty() && f.u != u {
                    bad!(n.off, "<u> contradicts an enclosing underline ({})", f.u);
                }
                f.u = u.to_string();
            }
            "s" => {
                only(&["data-strike"])?;
                let mut st = "sngStrike";
                if let Some(v) = n.attr("data-strike") {
                    if v == "noStrike" {
                        bad!(
                            n.off,
                            "<s data-strike=\"noStrike\">: use <span data-strike=\"noStrike\">"
                        );
                    }
                    self.fault(n.off, schema_value("data-strike: ", RPR, "strike", v).err())?;
                    st = v;
                }
                if !f.strike.is_empty() && f.strike != st {
                    bad!(n.off, "<s> contradicts an enclosing strike ({})", f.strike);
                }
                f.strike = st.to_string();
            }
            "a" => {
                only(&["href", "title", "data-href"])?;
                let mut l = Link::default();
                let Some(href) = n.attr("href") else {
                    bad!(n.off, "<a> needs href, the link's target");
                };
                if strings::trim_space(href).is_empty() {
                    bad!(n.off, "<a> with an empty href");
                }
                l.href = linkurl::target_of(href, n.attr("data-href")).to_string();
                l.title = n.attr("title").unwrap_or_default().to_string();
                if !f.link.zero() && f.link != l {
                    bad!(n.off, "<a> inside another link");
                }
                f.link = l;
            }
            "span" => {
                only(&[
                    "style",
                    "data-color",
                    "data-fill",
                    "data-highlight",
                    "data-strike",
                    "lang",
                ])?;
                if let Some(v) = n.attr("data-strike") {
                    if v != "noStrike" {
                        bad!(
                            n.off,
                            "data-strike={} on <span>: only noStrike (use <s> for strikes)",
                            q(v)
                        );
                    }
                    if !f.strike.is_empty() && f.strike != v {
                        bad!(n.off, "data-strike=\"noStrike\" inside <s>");
                    }
                    f.strike = v.to_string();
                }
                if let Some(v) = n.attr("lang") {
                    self.fault(n.off, wrap("lang: ", check_lang(v).err()))?;
                    f.lang = v.to_string();
                }
                return self.span(n, f);
            }
            "p" | "ul" | "ol" | "li" => bad!(n.off, "block <{}> inside a paragraph", n.tag),
            _ => bad!(n.off, "element <{}> is not in the text grammar", n.tag),
        }
        Ok(f)
    }
}

/// reHex matches `^#[0-9A-Fa-f]{6}$`.
pub(crate) fn re_hex(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v.bytes().skip(1).all(|c| c.is_ascii_hexdigit())
}

/// reVar matches `^var\(--([A-Za-z0-9-]+)\)$` and returns the name.
pub(crate) fn re_var(v: &str) -> Option<&str> {
    let name = v.strip_prefix("var(--")?.strip_suffix(')')?;
    (!name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'))
        .then_some(name)
}

/// solid returns the solid fill of colour c, displayed as hex.
fn solid(c: pptx_derive::Color, hex: String) -> Fill {
    Fill {
        kind: "solid".into(),
        color: Color { color: c, hex },
    }
}

/// written returns the colour of the given kind and value.
fn written(kind: &str, val: &str) -> pptx_derive::Color {
    pptx_derive::Color {
        kind: kind.into(),
        val: val.into(),
        ..Default::default()
    }
}

/// join sets cur, a property an enclosing element may have set, to v, or
/// fails when that set another value: message says so.
fn join(
    off: i64,
    cur: &mut String,
    v: String,
    message: impl FnOnce(&str) -> String,
) -> std::result::Result<(), gostd::Error> {
    if !cur.is_empty() && *cur != v {
        return Err(gerr(off, message(cur)));
    }
    *cur = v;
    Ok(())
}

impl Parser {
    /// span adds a <span>'s formatting to f.
    pub(crate) fn span(self, n: &Hnode, mut f: Fmt) -> std::result::Result<Fmt, gostd::Error> {
        let off = n.off;
        // The style's color and background-color values.
        let (mut color, mut bg) = (None, None);
        let set_cap = |f: &mut Fmt, c: &str| {
            join(off, &mut f.cap, c.to_string(), |cur| {
                format!("capitals {c} contradict an enclosing {cur}")
            })
        };
        let decls = match n.attr("style") {
            Some(v) => css_decls(v).map_err(|err| gerr(off, format!("<span> style: {err}")))?,
            None => Vec::new(),
        };
        let mut seen = BTreeSet::new();
        for Decl { prop, val } in &decls {
            if !seen.insert(prop) {
                bad!(off, "<span> style sets {prop} twice");
            }
            match prop.as_str() {
                "font-weight" | "font-style" => {
                    let (tag, cur) = if prop == "font-style" {
                        ("i", &mut f.i)
                    } else {
                        ("b", &mut f.b)
                    };
                    let set = if tag == "i" { "italic" } else { "bold" };
                    let v = match val.as_str() {
                        "normal" => "off",
                        v if v == set => "on",
                        _ => bad!(off, "{prop}:{val}: want {set} or normal"),
                    };
                    if v == "off" && cur == "on" {
                        bad!(off, "{prop}:normal inside <{tag}>");
                    }
                    if v == "on" && cur == "off" {
                        bad!(off, "{prop}:{set} inside a span that sets it normal");
                    }
                    *cur = v.to_string();
                }
                "text-decoration" => {
                    if val == "none" {
                        join(off, &mut f.u, "none".to_string(), |_| {
                            "text-decoration:none inside <u>".to_string()
                        })?;
                        continue;
                    }
                    for line in val.split_ascii_whitespace() {
                        // The <u> and <s> these stand for; one of another
                        // kind around the span keeps its kind.
                        let (cur, off_value, v) = match line {
                            "underline" => (&mut f.u, "none", "sng"),
                            "line-through" => (&mut f.strike, "noStrike", "sngStrike"),
                            _ => bad!(
                                off,
                                "text-decoration:{val}: want underline, line-through or none"
                            ),
                        };
                        if cur == off_value {
                            bad!(off, "text-decoration:{line} inside a span that clears it");
                        }
                        if cur.is_empty() {
                            *cur = v.to_string();
                        }
                    }
                }
                "font-size" => {
                    let (s, err) = font_size(val);
                    let s = self.kept(off, s, wrap("font-size:", err))?;
                    join(off, &mut f.size, s, |cur| {
                        format!("font-size:{val} contradicts an enclosing {cur}pt")
                    })?;
                }
                "color" => color = Some(val.as_str()),
                "background-color" => bg = Some(val.as_str()),
                "font-family" => {
                    let font = font_family(val).map_err(|err| gerr(off, err.to_string()))?;
                    if f.has_font && f.font != font {
                        bad!(off, "font-family contradicts an enclosing one");
                    }
                    (f.font, f.has_font) = (font, true);
                }
                "vertical-align" => {
                    let (b, err) = baseline(val);
                    let b = self.kept(off, b, wrap("vertical-align:", err))?;
                    join(off, &mut f.baseline, b, |cur| {
                        format!("vertical-align:{val} contradicts an enclosing {cur}")
                    })?;
                }
                "text-transform" => match val.as_str() {
                    "uppercase" => set_cap(&mut f, "all")?,
                    "none" => set_cap(&mut f, "none")?,
                    _ => bad!(off, "text-transform:{val}: want uppercase or none"),
                },
                "font-variant" => {
                    if val != "small-caps" {
                        bad!(off, "font-variant:{val}: only small-caps");
                    }
                    set_cap(&mut f, "small")?;
                }
                "letter-spacing" => {
                    let (sp, err) = letter_spacing(val);
                    let sp = self.kept(off, sp, wrap("letter-spacing:", err))?;
                    join(off, &mut f.spc, sp, |cur| {
                        format!("letter-spacing:{val} contradicts an enclosing {cur}")
                    })?;
                }
                _ => bad!(
                    off,
                    "<span> style property {prop} is not in the text grammar"
                ),
            }
        }
        let fill = match (n.attr("data-color"), n.attr("data-fill")) {
            (Some(_), Some(_)) => bad!(off, "<span> has both data-color and data-fill"),
            (None, Some(df)) => {
                if !OTHER_FILLS.contains(&df) {
                    bad!(
                        off,
                        "data-fill={}: want gradFill, blipFill, pattFill or grpFill",
                        q(df)
                    );
                }
                if color.is_some() {
                    bad!(off, "<span> has both color and data-fill");
                }
                Fill {
                    kind: df.to_string(),
                    ..Default::default()
                }
            }
            (dc, None) => self.color_value(n, "color", color, "data-color", dc, true)?,
        };
        if !fill.kind.is_empty() {
            if !f.fill.kind.is_empty() && !same_fill(&f.fill, &fill) {
                bad!(off, "<span> colour contradicts an enclosing one");
            }
            f.fill = fill;
        }
        let hl = self.color_value(
            n,
            "background-color",
            bg,
            "data-highlight",
            n.attr("data-highlight"),
            false,
        )?;
        if !hl.kind.is_empty() {
            if !f.highlight.kind.is_empty() && !same_fill(&f.highlight, &hl) {
                bad!(off, "<span> highlight contradicts an enclosing one");
            }
            f.highlight = hl;
        }
        Ok(f)
    }

    /// colorValue reads a colour given as a CSS property (css) and its data
    /// attribute (data), either of which may be absent: var(--scheme), #RRGGBB, the
    /// data attribute's colour as written with the #RRGGBB it displays beside
    /// it, or (a text colour only) transparent.
    pub(crate) fn color_value(
        self,
        n: &Hnode,
        prop: &str,
        css: Option<&str>,
        attr: &str,
        data: Option<&str>,
        transparent: bool,
    ) -> std::result::Result<Fill, gostd::Error> {
        if let Some(data) = data {
            let (c, mut disp, err) = parse_data_color(data);
            self.fault(n.off, wrap(&format!("{attr}={}: ", q(data)), err))?;
            match css.map(|css| (css, cli::hex_color(css))) {
                None => {}
                Some((css, Some(got))) => {
                    let got = got[1..].to_string();
                    if disp == "?" {
                        bad!(
                            n.off,
                            "{prop}:{css} with {attr} {}, which has no displayed colour; drop {attr} to set a plain colour",
                            q(data)
                        );
                    }
                    if !disp.is_empty() && disp != got {
                        bad!(
                            n.off,
                            "{prop}:{css} and {attr}={} disagree; drop {attr} to set a plain colour",
                            q(data)
                        );
                    }
                    disp = got;
                }
                Some((css, None)) => bad!(
                    n.off,
                    "{prop}:{css} with {attr}: {attr} goes with a #RRGGBB colour only"
                ),
            }
            if disp == "?" {
                disp.clear();
            }
            return Ok(solid(c, disp));
        }
        let Some(css) = css else {
            return Ok(Fill::default());
        };
        if css == "transparent" && transparent {
            return Ok(Fill {
                kind: "none".into(),
                ..Default::default()
            });
        }
        if let Some(hex) = cli::hex_color(css) {
            let v = hex[1..].to_string();
            return Ok(solid(written("srgb", &v), v));
        }
        let Some(name) = re_var(css) else {
            if transparent {
                bad!(
                    n.off,
                    "{prop}:{css}: want var(--scheme), #RRGGBB or transparent"
                );
            }
            bad!(n.off, "{prop}:{css}: want var(--scheme) or #RRGGBB");
        };
        let c = written("scheme", name);
        self.fault(
            n.off,
            wrap(&format!("{prop}:{css}: "), color_check(&c).err()),
        )?;
        Ok(solid(c, String::new()))
    }
}

/// sameFill reports whether two fills show the same colour as written.
pub(crate) fn same_fill(a: &Fill, b: &Fill) -> bool {
    a.kind == b.kind && (a.kind != "solid" || a.color.spec() == b.color.spec())
}

/// parseDataColor reads a data-color value: a colour as the read model
/// writes it ("#RRGGBB", "srgb:RRGGBB mods", "accent1 mods", "sys:name",
/// "prst:name", "hsl:h,s,l", "scrgb:r,g,b", then modifiers "name=val" or
/// "name"), optionally followed by the displayed colour ("#RRGGBB", or "#?"
/// when unknown). It returns the colour and the displayed hex ("" if not
/// given, "?" if unknown). A colour in that form that the schema does
/// not allow (an unknown name, a modifier out of range, a hex value of
/// other than six digits) comes back with a RangeError.
pub(crate) fn parse_data_color(s: &str) -> (pptx_derive::Color, String, Option<gostd::Error>) {
    let bad = |err: gostd::Error| (pptx_derive::Color::default(), String::new(), Some(err));
    let mut toks = strings::fields(s);
    if toks.is_empty() {
        return bad(errors::new("empty"));
    }
    let base = toks.remove(0);
    let mut disp = String::new();
    if let Some(d) = toks.pop_if(|t| t.starts_with('#')) {
        if d == "#?" {
            disp = "?".to_string();
        } else if re_hex(d) {
            disp = d[1..].to_ascii_uppercase();
        } else {
            return bad(errorf!("displayed colour {}: want #RRGGBB or #?", q(d)));
        }
    }
    let mut c = match base.split_once(':') {
        None if base.starts_with('#') => {
            if !toks.is_empty() || !disp.is_empty() {
                return bad(errors::new(
                    "a #RRGGBB colour takes no modifiers; use srgb:RRGGBB",
                ));
            }
            let v = strings::to_upper(&base[1..]);
            let c = written("srgb", &v);
            if color_check(&c).is_err() {
                return (
                    c,
                    String::new(),
                    Some(out_of_range(format!("{}: want #RRGGBB", q(base)))),
                );
            }
            return (c, v, None);
        }
        None => written("scheme", base),
        Some(("srgb", val)) => written("srgb", &strings::to_upper(val)),
        Some((kind @ ("sys" | "prst"), val)) => written(kind, val),
        Some((kind @ ("hsl" | "scrgb"), val)) => {
            let mut c = written(kind, "");
            let parts: Vec<&str> = val.split(',').collect();
            if parts.len() != 3 {
                return bad(errorf!("{kind}:{val}: want three integers"));
            }
            for (comp, p) in c.comp.iter_mut().zip(parts) {
                let Ok(v) = strconv::parse_int(p, 10, 64) else {
                    return bad(errorf!("{kind}:{val}: want three integers"));
                };
                *comp = v;
            }
            c
        }
        Some((kind, _)) => {
            return bad(errorf!(
                "colour kind {}: want srgb, sys, prst, hsl, scrgb or a scheme name",
                q(kind)
            ));
        }
    };
    for t in toks {
        let (name, v, has_val) = strings::cut(t, "=");
        if has_val && v.is_empty() {
            return bad(errorf!("modifier {name}: empty value"));
        }
        c.mods.push(pptx_derive::Mod {
            name: name.to_string(),
            val: v.to_string(),
        });
    }
    // Names, components and modifiers against the generated schema
    // tables: a colour they do not allow is a RangeError, which an edit
    // keeps where the text already holds it.
    let err = color_check(&c).err();
    (c, disp, err)
}

/// fontFamily reads a font-family value: var(--theme-font) or one quoted
/// name.
pub(crate) fn font_family(v: &str) -> std::result::Result<String, gostd::Error> {
    if let Some(m) = re_var(v) {
        return Ok(format!("+{m}"));
    }
    if v.len() >= 2 && v.starts_with(['\'', '"']) {
        return htmlx::quoted_name(v).map_err(|_| errorf!("font-family:{v}: one quoted name only"));
    }
    Err(errorf!(
        "font-family:{v}: want var(--theme-font) or one quoted name"
    ))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Decl {
    pub(crate) prop: String,
    pub(crate) val: String,
}

/// cssDecls splits a style attribute into declarations, respecting quotes
/// and parentheses.
pub(crate) fn css_decls(s: &str) -> std::result::Result<Vec<Decl>, gostd::Error> {
    let b = s.as_bytes();
    let mut parts = Vec::new();
    let (mut depth, mut start, mut quote, mut i) = (0i64, 0, 0u8, 0);
    // Every cut is at an ASCII byte, so on a character boundary.
    while i < b.len() {
        let c = b[i];
        if quote != 0 {
            if c == b'\\' {
                i += 1;
            } else if c == quote {
                quote = 0;
            }
        } else {
            match c {
                b'\'' | b'"' => quote = c,
                b'(' => depth += 1,
                b')' => depth -= 1,
                b';' if depth == 0 => {
                    parts.push(&s[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
    }
    if quote != 0 || depth != 0 {
        return Err(errorf!("unbalanced quotes or parentheses in {}", q(s)));
    }
    parts.push(&s[start..]);
    let mut out = Vec::new();
    for p in parts {
        let p = strings::trim_space(p);
        if p.is_empty() {
            continue;
        }
        let Some((prop, val)) = p.split_once(':') else {
            return Err(errorf!("declaration {} has no value", q(p)));
        };
        out.push(Decl {
            prop: strings::trim_space(prop).to_string(),
            val: strings::trim_space(val).to_string(),
        });
    }
    Ok(out)
}

/// parseDOM parses the fragment with the shared HTML front end
/// (htmlx.ParseHTML in strict mode: HTML5 syntax, with only the repairs
/// that cannot change meaning) and checks it against the text grammar: every element
/// is one of the grammar's, <br> is empty and takes no attributes, and
/// every character is one XML can store. Nothing is dropped: what the
/// grammar does not have is an error naming it (docs/contract.md,
/// section 7).
pub(crate) fn parse_dom(h: &str) -> std::result::Result<Hnode, gostd::Error> {
    let opts = htmlx::Options {
        self_closing: GRAMMAR_TAGS.clone(),
        strict: true,
        ..Default::default()
    };
    let root = htmlx::parse_html(h, &opts).map_err(|err| {
        err.with_as(|se: &htmlx::SyntaxError| {
            gerr(se.offset, format!("HTML syntax error: {}", se.code))
        })
        .or_else(|| err.with_as(|ue: &htmlx::UnsupportedError| gerr(ue.off, ue.msg.as_str())))
        .unwrap_or(err)
    })?;
    check_dom(&root)?;
    Ok(Hnode {
        tag: "#root".into(),
        ..from_htmlx(&root)
    })
}

/// checkDOM checks a parsed tree against the grammar's vocabulary. The
/// tree is at most htmlx.MaxDepth deep, which bounds the walk.
pub(crate) fn check_dom(n: &htmlx::Node) -> std::result::Result<(), gostd::Error> {
    for k in n.kids.iter() {
        let tag = &k.tag;
        if tag.is_empty() {
            let text = &k.text;
            let i = ooxml_xmlscan::invalid_char_at(text);
            if i >= 0 {
                bad!(
                    k.off.wrapping_add(i),
                    "character {} cannot be stored in XML",
                    U(rune_at(text, i))
                );
            }
            continue;
        }
        if !GRAMMAR_TAGS.contains_key(tag.as_ref()) {
            bad!(k.off, "element <{tag}> is not in the text grammar");
        }
        let attrs = &k.attrs;
        for a in attrs.iter() {
            let i = ooxml_xmlscan::invalid_char_at(&a.value);
            if i >= 0 {
                bad!(
                    k.off,
                    "character {} in {} cannot be stored in XML",
                    U(rune_at(&a.value, i)),
                    a.name
                );
            }
        }
        if tag == "br" && !attrs.is_empty() {
            bad!(k.off, "<br> takes no attributes ({})", attrs[0].name);
        }
        check_dom(k)?;
    }
    Ok(())
}

/// fromHTMLX converts a parsed tree, less than htmlx.MaxDepth deep.
pub(crate) fn from_htmlx(n: &htmlx::Node) -> Hnode {
    let attr = |a: &htmlx::Attr| Hattr {
        name: a.name.to_string(),
        val: a.value.clone(),
    };
    Hnode {
        tag: n.tag.to_string(),
        attrs: n.attrs.iter().map(attr).collect(),
        kids: n.kids.iter().map(|k| from_htmlx(k)).collect(),
        text: n.text.clone(),
        off: n.off,
    }
}

/// grammarTags are the elements of the text grammar.
pub(crate) static GRAMMAR_TAGS: LazyLock<BTreeMap<String, bool>> = LazyLock::new(|| {
    set_(&[
        "p", "ul", "ol", "li", "b", "i", "u", "s", "a", "span", "br", "opaque",
    ])
});

/// runeAt returns the character at byte offset i of s, the one
/// xmlscan.InvalidCharAt names (U+FFFD for a byte that is not UTF-8).
pub(crate) fn rune_at(s: &str, i: i64) -> char {
    utf8::decode_rune(&s.as_bytes()[i as usize..]).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_names() {
        for (v, want) in [
            ("18pt", Some("18")),
            ("-.5pt", Some("-.5")),
            ("10.25pt", Some("10.25")),
            ("5.pt", None),
            (".pt", None),
            ("-pt", None),
            ("1.2.3pt", None),
            ("+1pt", None),
            ("1 pt", None),
            ("12px", None),
        ] {
            assert_eq!(re_len(v), want, "{v}");
        }
        assert_eq!(
            (re_pct("-25%"), re_pct("%"), re_pct("1%%")),
            (Some("-25"), None, None)
        );
        assert_eq!(re_tab_stop("36pt"), Some(("36pt", "", "")));
        assert_eq!(re_tab_stop("-3.5pt:ctr"), Some(("-3.5pt", ":ctr", "ctr")));
        assert_eq!(re_tab_stop("36pt:"), Some(("36pt", ":", "")));
        for v in [".5pt", "1pt:a:b", "36", "1pt:a b"] {
            assert_eq!(re_tab_stop(v), None, "{v}");
        }
        assert_eq!(
            (
                re_var("var(--mj-lt)"),
                re_var("var(--)"),
                re_var("var(--a b)")
            ),
            (Some("mj-lt"), None, None)
        );
        assert!(re_hex("#00aAfF") && !re_hex("#00aAf") && !re_hex("#00aAfg") && !re_hex("#00é00"));
        for v in [
            "equation:1",
            "slide3/s17/equation:123456789",
            "//equation:2",
            "field:1",
            "slide3/s17/field:12",
        ] {
            assert!(re_placeholder(v), "{v}");
        }
        for v in [
            "equation:",
            "equation:0",
            "equation:01",
            "equation:1234567890",
            "/equation:1",
            "xequation:1",
            "field:0",
            "xfield:1",
            "a\nb/equation:1",
            "equation:1 ",
        ] {
            assert!(!re_placeholder(v), "{v}");
        }
    }

    #[test]
    fn declarations() {
        let d = |s: &str| -> Vec<(String, String)> {
            css_decls(s)
                .unwrap()
                .into_iter()
                .map(|d| (d.prop, d.val))
                .collect()
        };
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(d(" a : b ;; c:d:e; "), [pair("a", "b"), pair("c", "d:e")]);
        assert_eq!(
            d(r"f:'x;\'é;y';g:(;)"),
            [pair("f", r"'x;\'é;y'"), pair("g", "(;)")]
        );
        for (s, want) in [
            ("a:'x", "unbalanced quotes or parentheses in \"a:'x\""),
            ("a:'x\\", "unbalanced quotes or parentheses in \"a:'x\\\\\""),
            ("a:)", "unbalanced quotes or parentheses in \"a:)\""),
            ("x", "declaration \"x\" has no value"),
        ] {
            assert_eq!(css_decls(s).unwrap_err().to_string(), want);
        }
    }

    /// The cut is by bytes: a character it splits shows as its bytes.
    #[test]
    fn short_cuts_bytes() {
        assert_eq!(short("abc"), "\"abc\"");
        assert_eq!(
            short(&format!("{}é", "a".repeat(19))),
            format!("\"{}\\xc3...\"", "a".repeat(19))
        );
    }

    /// HTML text and attribute values holding a character XML cannot store
    /// are refused.
    #[test]
    fn characters_xml_cannot_store() {
        for (r, ok) in [
            ('\t', true),
            ('\u{1}', false),
            ('\u{fffe}', false),
            ('\u{85}', true),
            ('\u{10ffff}', true),
        ] {
            let s = format!("a{r}b");
            let node = |n: htmlx::Node| htmlx::Node {
                kids: vec![std::rc::Rc::new(n)],
                ..Default::default()
            };
            let text = node(htmlx::Node {
                text: s.clone(),
                ..Default::default()
            });
            let attrs = vec![htmlx::Attr {
                name: "style".into(),
                value: s,
            }];
            let span = node(htmlx::Node {
                tag: "span".to_string().into(),
                attrs,
                ..Default::default()
            });
            assert_eq!(
                (check_dom(&text).is_ok(), check_dom(&span).is_ok()),
                (ok, ok),
                "{r:?}"
            );
        }
    }
}
