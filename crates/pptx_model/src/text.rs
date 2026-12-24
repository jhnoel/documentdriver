use crate::*;
use gostd::strconv;
use ooxml_tree::Node;
use pptx_derive::{A14, DML, Link, MC, PML, child};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl Reader<'_> {
    /// text projects the object's text body and defaults.
    pub(crate) fn text(
        &self,
        o: &Object,
        e: Node,
        chain: &[Link],
        style: Option<Node>,
        ph_type: &str,
    ) {
        let Some(body) = child(e, PML, "txBody") else {
            return;
        };
        let mut t = Text::default();
        let (html, shown) = self.html(o, body, &format!("{}/{}", self.s.name, o.id));
        t.html = html;
        t.plain = pptx_ops_text::plain(body);
        let levels: BTreeSet<i64> = shown.paras.iter().map(|p| p.lvl).collect();
        t.levels = levels.into_iter().collect();

        // Body properties through the placeholder chain: the read half the
        // body codec shares.
        for (i, n) in ["lIns", "tIns", "rIns", "bIns"].into_iter().enumerate() {
            if let Some((v, org)) = pptx_derive::read_body_attr(chain, n) {
                let prop = format!("text_block.insets.{}", cli::SIDES[i]);
                // ST_Coordinate32Unqualified
                if let Ok(k) = strconv::parse_int(&v, 10, 64) {
                    t.insets[i] = Some(k as f64);
                    o.set_origin(&prop, &org);
                } else {
                    o.omit(
                        &prop,
                        format!("a:bodyPr@{n}={} is not an integer", strconv::quote(&v)),
                    );
                }
            }
        }
        if let Some((v, org)) = pptx_derive::read_body_attr(chain, "anchor") {
            t.anchor = v;
            o.set_origin("text_block.valign", &org);
        }
        if let Some((v, org)) = pptx_derive::read_body_attr(chain, "wrap") {
            t.wrap = v;
            o.set_origin("text_block.wrap", &org);
        }
        // The other body properties (the same read half: derive.ReadBodyAttr
        // and derive.ReadAutofit) and the autofit choice.
        t.attrs = BTreeMap::from([
            ("anchor".to_string(), t.anchor.clone()),
            ("wrap".to_string(), t.wrap.clone()),
        ]);
        for n in &pptx_derive::BODY_ATTRS[2..] {
            if let Some((v, org)) = pptx_derive::read_body_attr(chain, n) {
                t.attrs.insert(n.to_string(), v);
                if !n.ends_with("Ins") {
                    o.set_origin(&format!("text_block.{n}"), &org);
                }
            }
        }
        t.autofit = pptx_derive::read_autofit(chain);
        o.set_origin("text_block.autofit", &t.autofit.origin);

        // Resolved text defaults per level used.
        let srcs = self.text_sources(o, chain, style, ph_type);
        for lvl in &t.levels {
            self.level_props(o, *lvl, &srcs);
        }
        t.min_size = min_size(o, &shown);
        *o.text.borrow_mut() = Some(Rc::new(t));
    }
}

/// min_size returns the smallest font size of the runs of b, the text of o,
/// whose level defaults are read: None when it has no characters, or when
/// the size of one of its runs is not known.
fn min_size(o: &Object, b: &pptx_ops_text::Body) -> Option<f64> {
    let props = o.props.borrow();
    let mut min: Option<f64> = None;
    for p in &b.paras {
        let key = format!("text.lvl{}.size", p.lvl);
        let default = props.iter().find(|d| d.key == key).map(|d| &*d.value);
        for r in p.runs.iter().filter(|r| !r.br) {
            if r.text.is_empty() || r.eq != 0 || !r.fmt.baseline.is_empty() {
                return None;
            }
            let size = match &*r.fmt.size {
                "" => default?,
                size => size,
            };
            let size = strconv::parse_float(size, 64).ok().filter(|v| *v > 0.0)?;
            min = Some(min.map_or(size, |m| m.min(size)));
        }
    }
    min
}

/// textSrc is one source of level defaults: a list style (a:lstStyle,
/// p:titleStyle, p:defaultTextStyle...) or a style fontRef.
pub(crate) struct TextSrc {
    pub(crate) list: Option<Node>,
    pub(crate) font_ref: Option<Node>,
    pub(crate) origin: Origin,
}

/// def_attr returns an attribute of a paragraph properties element's
/// a:defRPr.
fn def_attr(ppr: Node, name: &str) -> Option<Cow<'static, str>> {
    child(ppr, DML, "defRPr")?.attr(name)
}

impl Reader<'_> {
    /// textSources collects level-default sources for the object.
    pub(crate) fn text_sources(
        &self,
        o: &Object,
        chain: &[Link],
        style: Option<Node>,
        ph_type: &str,
    ) -> Vec<TextSrc> {
        let list = |list: Option<Node>, origin: &str| TextSrc {
            list,
            font_ref: None,
            origin: origin.to_string(),
        };
        let lst = |sp: Option<Node>| child(child(sp, PML, "txBody"), DML, "lstStyle");
        let mut srcs = vec![list(chain.first().and_then(|l| lst(l.elem)), FROM_SLIDE)];
        if let Some(fr) = child(style, DML, "fontRef") {
            srcs.push(TextSrc {
                list: None,
                font_ref: Some(fr),
                origin: FROM_STYLE.to_string(),
            });
        }
        let tx = child(self.mroot, PML, "txStyles");
        let pres = child(root_of(self.d.pres), PML, "defaultTextStyle");
        if o.ph.is_some() {
            for l in chain.iter().skip(1) {
                srcs.push(list(lst(l.elem), &l.origin));
            }
            let name = pptx_derive::master_text_style(ph_type);
            srcs.push(list(child(tx, PML, &name), FROM_MASTER));
            if name == "otherStyle" {
                srcs.push(list(pres, FROM_PRES));
            }
        } else {
            srcs.push(list(child(tx, PML, "otherStyle"), FROM_MASTER));
            srcs.push(list(pres, FROM_PRES));
        }
        srcs
    }

    /// levelProps resolves the default paragraph and run properties of level
    /// lvl (1-based) through srcs, recording them as Props.
    pub(crate) fn level_props(&self, o: &Object, lvl: i64, srcs: &[TextSrc]) {
        type Getter<'a> = &'a dyn Fn(Node) -> Option<Cow<'static, str>>;
        let pfx = format!("text.lvl{lvl}.");
        let lvl_ppr = format!("lvl{lvl}pPr");
        let resolve = |key: &str, from_ppr: Getter, from_font_ref: Option<Getter>| {
            let found = srcs.iter().find_map(|s| {
                let v = if let Some(fr) = s.font_ref {
                    from_font_ref.and_then(|f| f(fr))
                } else {
                    [lvl_ppr.as_str(), "defPPr"]
                        .into_iter()
                        .find_map(|name| child(s.list, DML, name).and_then(from_ppr))
                };
                v.map(|v| (v, s))
            });
            if let Some((v, s)) = found {
                o.prop(&format!("{pfx}{key}"), v, &s.origin);
            }
        };
        let color_prop = format!("{pfx}color");
        let color = |ce: Option<Node>| {
            self.color(o, &color_prop, ce)
                .map(|c| Cow::from(color_string(Some(&c))))
        };
        resolve("align", &|ppr| ppr.attr("algn"), None);
        resolve(
            "size",
            &|ppr| {
                let f = strconv::parse_float(&def_attr(ppr, "sz")?, 64).ok()?;
                f.is_finite()
                    .then(|| pptx_derive::format_num(f / 100.0).into())
            },
            None,
        );
        resolve("b", &|ppr| def_attr(ppr, "b"), None);
        resolve("i", &|ppr| def_attr(ppr, "i"), None);
        resolve("u", &|ppr| def_attr(ppr, "u"), None);
        resolve(
            "color",
            &|ppr| {
                let f = pptx_derive::fill_elem(child(ppr, DML, "defRPr"))
                    .filter(|f| f.local() == "solidFill")?;
                color(pptx_derive::color_elem(f))
            },
            Some(&|fr| {
                let ce = pptx_derive::color_elem(fr)?;
                color(Some(ce))
            }),
        );
        resolve(
            "font",
            &|ppr| child(child(ppr, DML, "defRPr"), DML, "latin")?.attr("typeface"),
            Some(&|fr| match fr.attr("idx").as_deref() {
                Some("major") => Some("+mj-lt".into()),
                Some("minor") => Some("+mn-lt".into()),
                _ => None,
            }),
        );
        resolve("bullet", &|ppr| bullet_of(ppr).map(Into::into), None);
    }
}

/// bulletOf reads a paragraph's bullet choice: "none", "char:•" or
/// "autonum:arabicPeriod".
pub(crate) fn bullet_of(ppr: Node) -> Option<String> {
    ppr.elements_seq().find_map(|c| match c.local() {
        "buNone" => Some("none".to_string()),
        "buChar" => Some(format!("char:{}", c.attr("char").unwrap_or_default())),
        "buAutoNum" => Some(format!("autonum:{}", c.attr("type").unwrap_or_default())),
        "buBlip" => Some("picture".to_string()),
        _ => None,
    })
}

impl Reader<'_> {
    /// html projects a text body as an XHTML fragment of local formatting, in
    /// the text grammar (internal/pptx/ops/text): text.ReadBodyWith reads it, with
    /// the slide's theme for displayed colours and its relationships for
    /// hyperlink targets, and text.RenderAt writes it, so that the views
    /// show exactly what text.set reads back. Inherited formatting is not
    /// repeated in the HTML; it appears in the resolved level defaults.
    /// Equations show as placeholders under the address at of the text (the
    /// object, or a table cell). It also returns the text read.
    pub(crate) fn html(&self, o: &Object, body: Node, at: &str) -> (String, pptx_ops_text::Body) {
        let b = pptx_ops_text::read_body_with(body, Some(&TextCtx { r: self, o }));
        for p in body.elements_seq() {
            if pptx_derive::is(p, DML, "p") {
                math_omissions(o, p);
            }
        }
        (pptx_ops_text::render_at(&b, at), b)
    }
}

/// mathOmissions records what the HTML does not show of equations
/// (a14:m): the content of one in the paragraph, which shows as a
/// placeholder, and the whole of one in a paragraph's
/// mc:AlternateContent, which does not show at all.
pub(crate) fn math_omissions(o: &Object, n: Node) {
    math_in(o, n, false);
}

/// mathIn is mathOmissions over the children of n, inMC when n is inside
/// a paragraph's mc:AlternateContent.
fn math_in(o: &Object, n: Node, in_mc: bool) {
    for c in n.elements_seq() {
        if pptx_derive::is(c, MC, "AlternateContent") {
            if let Some(br) = pptx_derive::select_branch(c).node {
                math_in(o, br, true);
            }
        } else if pptx_derive::is(c, A14, "m") && !in_mc {
            o.omit("text.math", "equation (a14:m) shown as a placeholder; its content (Office Math) is not projected");
        } else if c.local() == "m" {
            o.omit(
                "text.math",
                "equation (a14:m) in mc:AlternateContent not projected",
            );
        }
    }
}

/// textCtx resolves a text body's colours through the slide's theme (the
/// read half the colour codecs share, recording failures on the object)
/// and its hyperlinks through the slide's relationships.
pub(crate) struct TextCtx<'a> {
    pub(crate) r: &'a Reader<'a>,
    pub(crate) o: &'a Object,
}

impl pptx_ops_text::Ctx for TextCtx<'_> {
    /// Color returns the hex of a colour element, or false.
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String> {
        let col = self.r.color(self.o, prop, el)?;
        Some(col.hex.strip_prefix('#').unwrap_or(&col.hex).to_string())
    }

    /// Link returns the target and external flag of a relationship.
    fn link(&self, rid: &str) -> Option<(String, bool)> {
        let rel = self.r.rels.get(rid)?;
        let external = rel.external();
        Some((rel.target, external))
    }
}
