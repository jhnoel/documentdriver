use std::rc::Rc;
use std::sync::LazyLock;

use gostd::Result;
use ooxml_tree::Node;
use pptx_derive::{Color, Fill, Line, Link, Val};
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;
use pptx_show as show;

use crate::*;

gostd::sentinel! {
    /// ErrNoProperty is returned when an object kind has no such property.
    pub fn err_no_property = "the object has no such property"
}

/// lastOmission returns the reason of the last omission of prop in n.
pub(crate) fn last_omission(n: &pptx_derive::Notes, prop: &str, def: &str) -> String {
    n.omitted
        .iter()
        .rev()
        .find(|v| v.prop == prop)
        .map_or_else(|| def.to_string(), |v| v.reason.clone())
}

/// propsPath returns the path of branch i's shape properties: p:spPr, or
/// p:grpSpPr for a group.
pub(crate) fn props_path(h: &Handle, i: i64) -> edit::Path {
    ooxml_edit::Path(vec![edit::p(if h.elem(i).local() == "grpSp" {
        "grpSpPr"
    } else {
        "spPr"
    })])
}

/// Fill returns the fill codec of shapes and groups. Its read half is
/// derive.ColorCtx.ReadFill over the inheritance chain, the style and the
/// enclosing groups' fills, as in the read model. A write stores the fill
/// on the object itself (a local override; p:style is kept): a:noFill, or
/// a:solidFill with the colour as given (scheme references stay
/// references). Gradient, pattern and picture fills are shown but not
/// writable: replacing one takes an explicit "none" or solid fill.
pub fn fill() -> Codec<Fill> {
    Codec {
        name: "fill".into(),
        read: Rc::new(read_fill),
        write: Rc::new(write_fill),
        show: Rc::new(|f: &Fill| show::fill(f, false).as_str().to_string()),
    }
}

/// own_props returns the chain that holds only the shape properties named
/// local of the slide's element e.
fn own_props(e: Node, local: &str) -> [Link; 1] {
    [Link {
        elem: pptx_derive::child(e, pptx_derive::PML, local),
        origin: pptx_derive::FROM_SLIDE.into(),
    }]
}

/// origin_of returns the origin noted for key, "" when there is none.
fn origin_of<'a>(n: &'a pptx_derive::Notes, key: &str) -> &'a str {
    n.origin.get(key).map_or("", |o| o)
}

/// readFill reads branch i's fill through its inheritance chain and enclosing groups.
pub(crate) fn read_fill(h: &Handle, i: i64) -> Val<Fill> {
    let elem = h.elem(i);
    let kind = elem.local();
    if kind != "sp" && kind != "grpSp" && kind != "cxnSp" {
        return pptx_derive::missing(&format!("a {kind} has no fill"));
    }
    let cc = match h.color_ctx() {
        Ok(cc) => cc,
        Err(err) => return pptx_derive::missing(&err.to_string()),
    };
    let mut n = pptx_derive::Notes::default();
    let f = if kind == "cxnSp" {
        // A connector's own fill only, as in the read model: connector
        // paths are never filled, so a style's fill reference shows
        // nothing and no fill is no value.
        let own = own_props(elem, "spPr");
        if pptx_derive::fill_elem(own[0].elem).is_none() {
            return pptx_derive::missing("the connector has no fill of its own");
        }
        cc.read_fill(&own, None::<Node>, None, false, Some(&mut n))
    } else {
        // The enclosing groups' fills, outermost first, for a:grpFill.
        let mut gfill: Option<Rc<Fill>> = None;
        for group in h.groups(i).into_iter().rev() {
            gfill = cc.read_fill(
                &own_props(group, "grpSpPr"),
                None::<Node>,
                gfill.as_ref(),
                true,
                None,
            );
        }
        if kind == "grpSp" {
            cc.read_fill(
                &own_props(elem, "grpSpPr"),
                None::<Node>,
                gfill.as_ref(),
                true,
                Some(&mut n),
            )
        } else {
            let chain = match h.chain(i) {
                Ok(chain) => chain,
                Err(err) => return pptx_derive::missing(&err.to_string()),
            };
            cc.read_fill(
                &pptx_derive::sp_pr_chain(&chain),
                pptx_derive::object_style(&chain),
                gfill.as_ref(),
                false,
                Some(&mut n),
            )
        }
    };
    match f {
        Some(f) => pptx_derive::got(&*f, origin_of(&n, "fill")),
        None => pptx_derive::missing(&last_omission(&n, "fill", "no fill")),
    }
}

/// writeFill writes the wanted none or solid fill onto the object.
pub(crate) fn write_fill(h: &Handle, f: &Fill) -> Result<()> {
    let kind = h.kind();
    if kind == "cxnSp" && f.type_ != "none" {
        // Connectors draw no fill (design: connectors have no fill); the
        // a:noFill PowerPoint writes on them is settable.
        let e = err_no_property();
        gostd::bail!(wrap e; "{e}: a connector's fill is never drawn; only \"none\" can be set");
    }
    if kind != "sp" && kind != "grpSp" && kind != "cxnSp" {
        let e = err_no_property();
        gostd::bail!(wrap e; "{e}: a {} has no fill", edit::kind_name(&kind));
    }
    for i in 0..h.branches() {
        if h.elem(i).local() != kind {
            let e = edit::err_branch();
            gostd::bail!(wrap e; "{e}: its mc:AlternateContent versions are objects of different kinds");
        }
    }
    let pp = props_path(h, 0);
    match f.type_.as_str() {
        "none" => h.ensure(&pp, &edit::a("noFill")),
        "solid" => {
            let Some(color) = &f.color else {
                gostd::bail!("a solid fill needs a colour");
            };
            h.ensure(&pp, &edit::a("solidFill"))?;
            write_color(h, &sub(&pp, edit::a("solidFill")), &color.color)
        }
        typ => {
            let e = err_read_only();
            gostd::bail!(wrap e; "{e}: {typ} fills are shown as raw XML and not editable; write \"none\" or a solid colour to replace one")
        }
    }
}

/// colorElems maps colour kinds to their elements: all six DrawingML
/// colour types.
pub(crate) fn color_elem(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "scheme" => "schemeClr",
        "srgb" => "srgbClr",
        "sys" => "sysClr",
        "prst" => "prstClr",
        "hsl" => "hslClr",
        "scrgb" => "scrgbClr",
        _ => return None,
    })
}

/// colorAttrs returns the attributes colour c is written with and those
/// its element must not keep: val (with a system colour's lastClr, the
/// displayed value PowerPoint caches there, removed when c has none), or
/// the hsl and scRGB components.
pub(crate) fn color_attrs(c: &Color) -> (Vec<(&'static str, String)>, &'static [&'static str]) {
    let comps = |names: [&'static str; 3]| {
        names
            .into_iter()
            .zip(c.comp.map(|v| v.to_string()))
            .collect()
    };
    match c.kind.as_str() {
        "hsl" => (comps(["hue", "sat", "lum"]), &[]),
        "scrgb" => (comps(["r", "g", "b"]), &[]),
        "sys" if !c.last_clr.is_empty() => (
            vec![("val", c.val.clone()), ("lastClr", c.last_clr.clone())],
            &[],
        ),
        "sys" => (vec![("val", c.val.clone())], &["lastClr"]),
        _ => (vec![("val", c.val.clone())], &[]),
    }
}

/// writeColor makes the element at parent hold colour c: the colour
/// element of c's kind (replacing another kind; one of the same kind is
/// kept, so the file's reference type stays unless c changes it) with its
/// value, and its modifiers exactly as given, in order. Modifiers already
/// as given are left alone. The six colour types are handled alike; their
/// modifiers are placed by each type's generated child order.
pub(crate) fn write_color(h: &Handle, parent: &edit::Path, c: &Color) -> Result<()> {
    let Some(name) = color_elem(&c.kind) else {
        let e = err_read_only();
        gostd::bail!(wrap e; "{e}: {} colours", c.kind);
    };
    edit::check_slide_color(c)?;
    h.ensure(parent, &edit::a(name))?;
    let el = sub(parent, edit::a(name));
    let (set, unset) = color_attrs(c);
    for (a, v) in &set {
        h.set_attr(&el, a, v)?;
    }
    for a in unset {
        h.remove_attr(&el, a)?;
    }
    for i in 0..h.branches() {
        let cur = pptx_derive::parse_color(h.find_in(i, &el)).unwrap_or_default();
        if cur.mods == c.mods {
            continue;
        }
        h.remove_children(&el, &mut |_| true)?;
        for m in &c.mods {
            let attrs = if m.val.is_empty() {
                vec![]
            } else {
                vec![["val".to_string(), m.val.clone()]]
            };
            h.append_each(&el, &edit::a(m.name.to_string()), &attrs)?;
        }
        break;
    }
    Ok(())
}

/// ShowColor completes a colour given in a plan with the displayed hex the
/// views would show for it on the handle's slide ("" when the slide has no
/// theme or the colour does not resolve, as on read).
pub fn show_color(h: &Handle, c: &Color) -> Result<pptx_derive::ShownColor> {
    let mut out = pptx_derive::ShownColor {
        color: c.clone(),
        hex: String::new(),
        alpha: 1.0,
    };
    let cc = h.color_ctx()?;
    let Some(scheme) = &cc.scheme else {
        return Ok(out);
    };
    if let Ok(res) = scheme.resolve(c, &cc.map, None) {
        (out.hex, out.alpha) = (format!("#{}", res.hex), res.alpha);
    }
    Ok(out)
}

/// Line returns the outline codec of shapes, connectors and pictures,
/// shown in units u. Its read half is derive.ColorCtx.ReadLine (each
/// property through the object's a:ln, its placeholders' and the style's
/// lnRef), as in the read model. A write compares property by property
/// and writes only those that differ from what is shown, as local
/// overrides in the object's own a:ln; p:style is kept, so properties not
/// written still come from the style.
pub fn line(u: &Units) -> Codec<Line> {
    let (wu, su) = (u.clone(), u.clone());
    Codec {
        name: "line".into(),
        read: Rc::new(read_line),
        write: Rc::new(move |h: &Handle, l: &Line| write_line(h, l, &mut |emu| wu.length(emu))),
        show: Rc::new(move |l: &Line| {
            show::line(l, &mut |emu| su.length(emu), false)
                .as_str()
                .to_string()
        }),
    }
}

/// readLine reads branch i's outline through its inheritance chain and style.
pub(crate) fn read_line(h: &Handle, i: i64) -> Val<Line> {
    let kind = h.elem(i).local();
    if !matches!(kind, "sp" | "cxnSp" | "pic") {
        return pptx_derive::missing(&format!("a {kind} has no outline"));
    }
    let cc = match h.color_ctx() {
        Ok(cc) => cc,
        Err(err) => return pptx_derive::missing(&err.to_string()),
    };
    let chain = match h.chain(i) {
        Ok(chain) => chain,
        Err(err) => return pptx_derive::missing(&err.to_string()),
    };
    let mut n = pptx_derive::Notes::default();
    match cc.read_line(
        &pptx_derive::sp_pr_chain(&chain),
        pptx_derive::object_style(&chain),
        &mut n,
    ) {
        Some(l) => pptx_derive::got(&*l, origin_of(&n, "line.color")),
        None => pptx_derive::missing(&last_omission(&n, "line", "no outline")),
    }
}

pub(crate) static PATH_LN: LazyLock<edit::Path> =
    LazyLock::new(|| ooxml_edit::Path(vec![edit::p("spPr"), edit::a("ln")]));

/// lnChild returns the path to the named child of a:ln.
pub(crate) fn ln_child(local: &str) -> edit::Path {
    sub(&PATH_LN, edit::a(local.to_string()))
}

/// colorShow shows a line's colour choice in one string.
pub(crate) fn color_show(l: &Line) -> String {
    if l.none {
        "none".to_string()
    } else if l.color.is_some() {
        show::color(l.color.as_deref()).as_str().to_string()
    } else if !l.fill_xml.is_empty() {
        format!("type={}", show::fill_type(&l.fill_xml))
    } else {
        String::new()
    }
}

/// writeLine writes the wanted outline properties onto the object.
pub(crate) fn write_line(
    h: &Handle,
    want: &Line,
    num: &mut dyn FnMut(f64) -> String,
) -> Result<()> {
    if !matches!(h.kind().as_str(), "sp" | "cxnSp" | "pic") {
        let e = err_no_property();
        gostd::bail!(wrap e; "{e}: a {} has no outline", edit::kind_name(&h.kind()));
    }
    let cur = read_line(h, 0).get().unwrap_or_default();
    h.ensure(&PATH_SP_PR, &edit::a("ln"))?;
    if color_show(want) != color_show(&cur) {
        if want.none {
            h.ensure(&PATH_LN, &edit::a("noFill"))?;
        } else if let Some(color) = &want.color {
            h.ensure(&PATH_LN, &edit::a("solidFill"))?;
            write_color(h, &ln_child("solidFill"), &color.color)?;
        } else if !want.fill_xml.is_empty() {
            let e = err_read_only();
            gostd::bail!(wrap e; "{e}: {} line fills are shown as raw XML and not editable", show::fill_type(&want.fill_xml));
        } else {
            gostd::bail!("line.color: nothing to write");
        }
    }
    if want.none {
        return Ok(()); // nothing else of a line without a fill is shown
    }
    if let Some(ww) = want.w
        && !cur.w.is_some_and(|cw| num(cw) == num(ww))
    {
        let w = pptx_derive::round_emu(ww).0.to_string();
        edit::check_attr("a:CT_LineProperties", "w", &w)
            .map_err(|err| gostd::errorf!(wrap err; "line.width: {}: {err}", num(ww)))?;
        h.set_attr(&PATH_LN, "w", &w)?;
    }
    if want.cap != cur.cap {
        if want.cap.is_empty() {
            gostd::bail!("line.cap: cannot unset an inherited value");
        }
        edit::check_attr("a:CT_LineProperties", "cap", &want.cap)
            .map_err(|err| gostd::errorf!(wrap err; "line.cap: {err}"))?;
        h.set_attr(&PATH_LN, "cap", &want.cap)?;
    }
    if want.dash != cur.dash {
        if want.dash.is_empty() {
            gostd::bail!("line.dash: cannot unset an inherited value");
        }
        if want.dash == "custom" {
            let e = err_read_only();
            gostd::bail!(wrap e; "{e}: custom dashes");
        }
        edit::check_attr("a:CT_PresetLineDashProperties", "val", &want.dash)
            .map_err(|err| gostd::errorf!(wrap err; "line.dash: {err}"))?;
        h.ensure(&PATH_LN, &edit::a("prstDash"))?;
        h.set_attr(&ln_child("prstDash"), "val", &want.dash)?;
    }
    for (key, el, want, cur) in [
        ("begin", "headEnd", &want.head, &cur.head),
        ("end", "tailEnd", &want.tail, &cur.tail),
    ] {
        let Some(want) = want else {
            if cur.is_some() {
                gostd::bail!("line.{key}: cannot unset an inherited value");
            }
            continue;
        };
        if cur
            .as_ref()
            .is_some_and(|cur| show::arrow(want) == show::arrow(cur))
        {
            continue;
        }
        for (name, v) in [("type", &want.type_), ("w", &want.w), ("len", &want.len)] {
            if v.is_empty() && name != "type" {
                continue;
            }
            edit::check_attr("a:CT_LineEndProperties", name, v)
                .map_err(|err| gostd::errorf!(wrap err; "line.{key}: {err}"))?;
        }
        h.ensure(&PATH_LN, &edit::a(el))?;
        let p = ln_child(el);
        h.set_attr(&p, "type", &want.type_)?;
        for (name, v) in [("w", &want.w), ("len", &want.len)] {
            if v.is_empty() {
                h.remove_attr(&p, name)?;
            } else {
                h.set_attr(&p, name, v)?;
            }
        }
    }
    Ok(())
}
