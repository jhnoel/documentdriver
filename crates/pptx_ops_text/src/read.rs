use crate::*;
use gostd::strconv;
use ooxml_tree::Node;
use pptx_derive::{
    A14, DML, EMU_PER_POINT, MC, REL, attr_ns, child, color_elem, fill_elem, format_num, in_, is,
    parse_color, select_branch,
};
use std::collections::HashMap;

/// Ctx resolves what a text body refers to outside itself: displayed
/// colours and hyperlink relationships. The read model implements it over
/// the slide's theme and relationships; a nil Ctx shows only plain sRGB
/// colours' hex and no hyperlink targets.
pub trait Ctx {
    /// Color returns the displayed hex (RRGGBB, "" when unknown) of the
    /// colour element el, read for property prop, or false when the
    /// colour is not shown at all.
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String>;
    /// Link returns the target of relationship rid of the body's part and
    /// whether it is external, or false when there is no such
    /// relationship.
    fn link(&self, rid: &str) -> Option<(String, bool)>;
}

impl Ctx for pptx_ops_edit::PartRels {
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String> {
        pptx_ops_edit::PartRels::color(self, prop, el)
    }
    fn link(&self, rid: &str) -> Option<(String, bool)> {
        pptx_ops_edit::PartRels::link(self, rid)
    }
}

/// ReadBody projects a p:txBody (or any element holding a:p children) as
/// the read model does, without displayed colours or hyperlink targets.
pub fn read_body(body: Node) -> Body {
    read_body_with(body, None)
}

/// ReadBodyWith projects a p:txBody with ctx resolving colours and links.
/// The read model shows text bodies through it, so the views and the text
/// operations read text the same way.
pub fn read_body_with(body: Node, ctx: Option<&dyn Ctx>) -> Body {
    let eqs = placeholders(body);
    let paras = body.elements_seq().filter(|&p| is(p, DML, "p"));
    Body {
        paras: paras.map(|p| read_para(p, ctx, &eqs)).collect(),
    }
}

/// placeholders numbers the equations of a text body (or any element
/// holding a:p children) in document order, from 1, and its fields, from 1
/// too: each a14:m and a:fld that is a child of one of its a:p. It is nil
/// when there are none.
pub(crate) fn placeholders(body: Node) -> HashMap<Node, i64> {
    let mut out = HashMap::new();
    let (mut eqs, mut flds) = (0, 0);
    for p in body.elements_seq().filter(|&p| is(p, DML, "p")) {
        for c in p.elements_seq() {
            let n = if is_equation(c) {
                &mut eqs
            } else if is_field(c) {
                &mut flds
            } else {
                continue;
            };
            *n += 1;
            out.insert(c, *n);
        }
    }
    out
}

/// isField reports whether n is a field, a:fld.
pub(crate) fn is_field(n: Node) -> bool {
    is(n, DML, "fld")
}

/// isEquation reports whether n is an equation, a14:m.
pub(crate) fn is_equation(n: Node) -> bool {
    is(n, A14, "m")
}

/// readPara projects one a:p element as a paragraph, numbering its
/// equations and fields by eqs (placeholders of its body).
pub(crate) fn read_para(p: Node, ctx: Option<&dyn Ctx>, eqs: &HashMap<Node, i64>) -> Para {
    let mut out = Para {
        lvl: 1,
        ..Para::default()
    };
    if let Some(ppr) = child(p, DML, "pPr") {
        (out.algn, out.lvl, out.bullet) = ppr_shown(ppr);
        out.pf = pfmt_shown(ppr, ctx);
    }
    let runs: Vec<Run> = items(p, ctx, eqs).into_iter().map(|it| it.run).collect();
    out.runs = canonical(&runs);
    out
}

/// pprShown reads the paragraph properties the HTML shows as alignment,
/// level and bullet choice.
pub(crate) fn ppr_shown(ppr: Node) -> (String, i64, String) {
    let mut lvl = 1;
    if let Some(n) = ppr.attr("lvl").and_then(|v| strconv::atoi(&v).ok())
        && n.wrapping_add(1) > 1
    {
        lvl = n + 1;
    }
    (attr_or_empty(ppr, "algn"), lvl, bullet_of(ppr))
}

/// attr_or_empty returns an attribute's value, "" when it is absent.
fn attr_or_empty(n: Node, name: &str) -> String {
    n.attr(name).unwrap_or_default().into_owned()
}

/// hundredths_pt shows an attribute in 100ths of a point in points, ""
/// when it is absent or not an integer.
fn hundredths_pt(n: Node, attr: &str) -> String {
    let x = n
        .attr(attr)
        .and_then(|v| strconv::parse_int(&v, 10, 64).ok());
    x.map(|x| decimal(x, 2) + "pt").unwrap_or_default()
}

/// emuPt shows an EMU length attribute in points, "" when absent or not
/// an integer.
pub(crate) fn emu_pt(n: Node, attr: &str) -> String {
    match n
        .attr(attr)
        .and_then(|v| strconv::parse_int(&v, 10, 64).ok())
    {
        Some(x) => format_num(x as f64 / EMU_PER_POINT as f64) + "pt",
        None => String::new(),
    }
}

/// spacingShown reads a CT_TextSpacing element (a:lnSpc, a:spcBef,
/// a:spcAft): "150%" for a:spcPct (val in 1000ths of a percent, or a
/// percentage string), "12pt" for a:spcPts (val in 100ths of a point).
pub(crate) fn spacing_shown(el: Option<Node>) -> String {
    let Some(el) = el else {
        return String::new();
    };
    if let Some(c) = child(el, DML, "spcPct") {
        return pct_shown(c, "val");
    }
    child(el, DML, "spcPts")
        .map(|c| hundredths_pt(c, "val"))
        .unwrap_or_default()
}

/// pctShown reads a percentage attribute in 1000ths of a percent (or a
/// percentage string) as "N%", "" when absent or unreadable.
pub(crate) fn pct_shown(n: Node, attr: &str) -> String {
    let Some(v) = n.attr(attr) else {
        return String::new();
    };
    let x = match v.strip_suffix('%') {
        Some(s) => undecimal(s, 3),
        None => strconv::parse_int(&v, 10, 64).ok(),
    };
    x.map(|x| decimal(x, 3) + "%").unwrap_or_default()
}

/// pfmtShown reads the rest of the paragraph formatting the HTML shows.
pub(crate) fn pfmt_shown(ppr: Node, ctx: Option<&dyn Ctx>) -> PFmt {
    let mut f = PFmt {
        ln_spc: spacing_shown(child(ppr, DML, "lnSpc")),
        spc_bef: spacing_shown(child(ppr, DML, "spcBef")),
        spc_aft: spacing_shown(child(ppr, DML, "spcAft")),
        mar_l: emu_pt(ppr, "marL"),
        mar_r: emu_pt(ppr, "marR"),
        indent: emu_pt(ppr, "indent"),
        def_tab: emu_pt(ppr, "defTabSz"),
        ..PFmt::default()
    };
    match ppr.attr("rtl").as_deref() {
        Some("1" | "true") => f.dir = "rtl".into(),
        Some("0" | "false") => f.dir = "ltr".into(),
        _ => {}
    }
    if let Some(tl) = child(ppr, DML, "tabLst") {
        let mut stops = Vec::new();
        for t in tl.elements_seq().filter(|&t| is(t, DML, "tab")) {
            let mut s = emu_pt(t, "pos");
            if s.is_empty() {
                stops.clear(); // a stop HTML cannot show: show none
                break;
            }
            if let Some(a) = t.attr("algn") {
                s.push(':');
                s.push_str(&a);
            }
            stops.push(s);
        }
        f.tabs = stops.join(" ");
    }
    for c in ppr.elements_seq().filter(|&c| in_(c, DML)) {
        match c.local() {
            "buAutoNum" => f.start_at = attr_or_empty(c, "startAt"),
            "buFontTx" => f.bu_font = "text".into(),
            "buFont" => {
                if let Some(tf) = c.attr("typeface") {
                    f.bu_font = font_css(&tf);
                }
            }
            "buSzTx" => f.bu_size = "text".into(),
            "buSzPct" => f.bu_size = pct_shown(c, "val"),
            "buSzPts" => {
                let size = hundredths_pt(c, "val");
                if !size.is_empty() {
                    f.bu_size = size;
                }
            }
            "buClrTx" => {
                f.bu_clr = Fill {
                    kind: "text".into(),
                    ..Fill::default()
                }
            }
            "buClr" => {
                if let Some(color) = color_shown("text.buColor", color_elem(c), ctx) {
                    f.bu_clr = Fill {
                        kind: "solid".into(),
                        color,
                    };
                }
            }
            _ => {}
        }
    }
    f
}

/// colorShown reads a colour element as written, with the hex ctx
/// displays (only a plain sRGB colour's own value without ctx); false
/// when it is not shown.
pub(crate) fn color_shown(prop: &str, el: Option<Node>, ctx: Option<&dyn Ctx>) -> Option<Color> {
    let shown = match ctx {
        Some(ctx) => Some(ctx.color(prop, el)?),
        None => None,
    };
    let color = parse_color(el)?;
    let hex = match shown {
        Some(hex) => hex,
        // Shown without a theme.
        None if color.kind == "srgb"
            && color.mods.is_empty()
            && re_hex(&format!("#{}", color.val)) =>
        {
            color.val.clone()
        }
        None => String::new(),
    };
    Some(Color { color, hex })
}

/// bulletOf reads a paragraph's bullet choice as the read model does.
pub(crate) fn bullet_of(ppr: Node) -> String {
    for c in ppr.elements_seq() {
        match c.local() {
            "buNone" => return "none".into(),
            "buChar" => return format!("char:{}", attr_or_empty(c, "char")),
            "buAutoNum" => return format!("autonum:{}", attr_or_empty(c, "type")),
            "buBlip" => return "picture".into(),
            _ => {}
        }
    }
    String::new()
}

/// item is one child of an a:p that the HTML shows: a run (a:r), a field
/// (a:fld), a line break (a:br) or an equation (a14:m, a child of the a:p), with
/// the element and, for runs inside mc:AlternateContent, the enclosing
/// mc:AlternateContent child of the paragraph.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Item {
    pub(crate) run: Run,
    pub(crate) el: Node,
    /// non-nil when el sits in mc:AlternateContent
    pub(crate) mc: Option<Node>,
    /// a:t, nil if absent
    pub(crate) text: Option<Node>,
}

/// items lists what the read model shows of paragraph p, in order,
/// numbering equations and fields by eqs (-1 for one eqs does not hold).
/// Inside a paragraph's mc:AlternateContent an a14:m is not shown, and an
/// a:fld shows as plain text: the paragraph is only ever kept whole.
pub(crate) fn items(p: Node, ctx: Option<&dyn Ctx>, eqs: &HashMap<Node, i64>) -> Vec<Item> {
    let mut out = Vec::new();
    walk_items(p, None, ctx, eqs, &mut out);
    out
}

/// walk_items adds the items of n to out; mc is the enclosing
/// mc:AlternateContent child of the paragraph.
fn walk_items(
    n: Node,
    mc: Option<Node>,
    ctx: Option<&dyn Ctx>,
    eqs: &HashMap<Node, i64>,
    out: &mut Vec<Item>,
) {
    let number = |c| eqs.get(&c).copied().unwrap_or(-1);
    for c in n.elements_seq() {
        if is(c, MC, "AlternateContent") {
            if let Some(b) = select_branch(c).node {
                walk_items(b, mc.or(Some(c)), ctx, eqs, out);
            }
        } else if is(c, DML, "r") || is_field(c) {
            let t = child(c, DML, "t");
            let text = t.map(|t| shown_text(&t.text())).unwrap_or_default();
            let fmt = rpr_shown(child(c, DML, "rPr"), ctx);
            out.push(Item {
                run: Run {
                    text,
                    fmt,
                    fld: if mc.is_none() && is_field(c) {
                        number(c)
                    } else {
                        0
                    },
                    ..Run::default()
                },
                el: c,
                mc,
                text: t,
            });
        } else if is(c, DML, "br") {
            out.push(Item {
                run: Run {
                    br: true,
                    ..Run::default()
                },
                el: c,
                mc,
                text: None,
            });
        } else if mc.is_none() && is_equation(c) {
            out.push(Item {
                run: Run {
                    eq: number(c),
                    ..Run::default()
                },
                el: c,
                mc: None,
                text: None,
            });
        }
    }
}

/// rprShown reads the run formatting the HTML shows from an a:rPr (nil
/// for none).
pub(crate) fn rpr_shown(rpr: Option<Node>, ctx: Option<&dyn Ctx>) -> Fmt {
    let mut f = Fmt::default();
    let Some(rpr) = rpr else {
        return f;
    };
    let tri = |name: &str| match rpr.attr(name).as_deref() {
        None => String::new(),
        Some("1" | "true") => "on".to_string(),
        Some(_) => "off".to_string(),
    };
    f.b = tri("b");
    f.i = tri("i");
    f.u = attr_or_empty(rpr, "u");
    f.strike = attr_or_empty(rpr, "strike");
    if let Some(x) = rpr
        .attr("sz")
        .and_then(|v| strconv::parse_float(&v, 64).ok())
        .filter(|x| x.is_finite())
    {
        f.size = format_num(x / 100.0);
    }
    f.fill = fill_shown(fill_elem(rpr), ctx);
    if let Some(tf) = child(rpr, DML, "latin").and_then(|l| l.attr("typeface")) {
        f.font = tf.into_owned();
        f.has_font = true;
    }
    f.baseline = pct_shown(rpr, "baseline");
    f.cap = attr_or_empty(rpr, "cap");
    f.spc = hundredths_pt(rpr, "spc");
    if let Some(h) = child(rpr, DML, "highlight")
        && let Some(color) = color_shown("text.highlight", color_elem(h), ctx)
    {
        f.highlight = Fill {
            kind: "solid".into(),
            color,
        };
    }
    f.lang = attr_or_empty(rpr, "lang");
    if let Some(h) = child(rpr, DML, "hlinkClick") {
        f.link = link_shown(h, ctx);
    }
    f
}

/// linkShown reads an a:hlinkClick: an external relationship's target
/// when it has no action, else the action ("internal" for a relationship
/// to a part, "unresolved" when there is none to read).
pub(crate) fn link_shown(h: Node, ctx: Option<&dyn Ctx>) -> Link {
    let mut l = Link {
        title: attr_or_empty(h, "tooltip"),
        ..Link::default()
    };
    let action = attr_or_empty(h, "action");
    if !action.is_empty() {
        l.other = action;
        return l;
    }
    let rid = attr_ns(h, REL, "id").unwrap_or_default();
    match ctx
        .filter(|_| !rid.is_empty())
        .and_then(|ctx| ctx.link(&rid))
    {
        None => l.other = "unresolved".into(),
        Some((_, false)) => l.other = "internal".into(),
        Some((target, true)) if target.is_empty() => l.other = "unresolved".into(),
        Some((target, true)) => l.href = target,
    }
    l
}

/// fillShown projects a fill element as a run or bullet fill.
pub(crate) fn fill_shown(f: Option<Node>, ctx: Option<&dyn Ctx>) -> Fill {
    let Some(f) = f else {
        return Fill::default();
    };
    match f.local() {
        "solidFill" => match color_shown("text.color", color_elem(f), ctx) {
            Some(color) => Fill {
                kind: "solid".into(),
                color,
            },
            None => Fill::default(), // shown as nothing
        },
        "noFill" => Fill {
            kind: "none".into(),
            ..Fill::default()
        },
        kind => Fill {
            kind: kind.into(),
            ..Fill::default()
        },
    }
}
