use crate::*;
use gostd::strconv;
use ooxml_tree::Node;
use std::rc::Rc;
use std::sync::LazyLock;

/// Notes collects what a read derived about one object besides its
/// values: the origin of each property and the properties it had to omit,
/// in the order found. The read model copies them onto its object; the
/// property codecs read the values and ignore the notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    pub omitted: Vec<Omit>,
    pub origin: std::collections::BTreeMap<String, Origin>,
}

/// Omit is one omitted property and the reason.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Omit {
    pub prop: String,
    pub reason: String,
}

impl Notes {
    /// omit records an omitted property with its reason.
    pub(crate) fn omit(&mut self, prop: &str, reason: &str) {
        self.omitted.push(Omit {
            prop: prop.to_string(),
            reason: reason.to_string(),
        });
    }

    /// set records the origin of a property.
    pub(crate) fn set(&mut self, prop: &str, o: &str) {
        self.origin.insert(prop.to_string(), o.to_string());
    }

    /// unset removes the origin of a property.
    pub(crate) fn unset(&mut self, prop: &str) {
        self.origin.remove(prop);
    }
}

/// ShownColor is a colour as written plus its approximate displayed value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShownColor {
    pub color: Color,
    /// Hex is the displayed RRGGBB ("" if it cannot be resolved), Alpha the
    /// opacity (1 opaque).
    pub hex: String,
    pub alpha: f64,
}

/// Fill is a shape fill as the views show it.
#[derive(Clone, Default)]
pub struct Fill {
    /// Type is none, solid, or the element name of a fill shown as raw XML
    /// (gradFill, blipFill, pattFill).
    pub type_: String,
    pub color: Option<Rc<ShownColor>>,
    /// XML is the raw fill element for gradFill, blipFill and pattFill.
    pub xml: String,
}

/// Line is a shape outline as the views show it. Nil fields were not
/// derived.
#[derive(Clone, Default)]
pub struct Line {
    /// EMU
    pub w: Option<f64>,
    /// a:noFill
    pub none: bool,
    pub color: Option<Rc<ShownColor>>,
    /// FillXML is a non-solid line fill (gradFill, pattFill) as raw XML.
    pub fill_xml: String,
    /// preset dash, or "custom"
    pub dash: String,
    /// rnd, sq, flat
    pub cap: String,
    pub head: Option<Rc<Arrow>>,
    pub tail: Option<Rc<Arrow>>,
}

/// Arrow is a line end.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Arrow {
    /// none, triangle, stealth, diamond, oval, arrow
    pub type_: String,
    /// sm, med, lg ("" if not written)
    pub w: String,
    pub len: String,
}

/// ColorCtx resolves colours on one slide: the theme's colour scheme (nil
/// when no theme is reachable), the colour map in force after the slide's
/// and layout's overrides, and the theme's format scheme for style
/// references.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColorCtx {
    pub scheme: Option<Scheme>,
    pub map: ClrMap,
    pub fmt: Option<Node>,
}

/// SlideColorCtx builds the colour context of a slide from its root, its
/// layout's root, its master's root and its theme's root (any may be nil):
/// the master's p:clrMap, replaced by the slide's p:clrMapOvr
/// overrideClrMapping, or when the slide has none (and does not say
/// masterClrMapping), by the layout's.
pub fn slide_color_ctx(
    slide: impl Into<Option<Node>>,
    layout: impl Into<Option<Node>>,
    master: impl Into<Option<Node>>,
    theme: impl Into<Option<Node>>,
) -> ColorCtx {
    let mut c = ColorCtx {
        map: parse_clr_map(child(master, PML, "clrMap")),
        ..Default::default()
    };
    let slide = slide.into();
    for root in [slide, layout.into()].into_iter().flatten() {
        let Some(o) = path(root, PML, &["clrMapOvr"]) else {
            continue;
        };
        if let Some(ov) = child(o, DML, "overrideClrMapping") {
            c.map = parse_clr_map(ov);
            break;
        }
        if Some(root) == slide && child(o, DML, "masterClrMapping").is_some() {
            break;
        }
    }
    if let Some(theme) = theme.into() {
        let te = child(theme, DML, "themeElements");
        c.scheme = Some(parse_scheme(child(te, DML, "clrScheme")));
        c.fmt = child(te, DML, "fmtScheme");
    }
    c
}

impl ColorCtx {
    /// ShowColor resolves a colour element for display. phClr is the style
    /// reference colour for schemeClr phClr. Failures are noted against prop.
    pub fn show_color(
        &self,
        prop: &str,
        el: impl Into<Option<Node>>,
        ph_clr: Option<&Color>,
        n: &mut Notes,
    ) -> Option<Rc<ShownColor>> {
        let Some(col) = parse_color(el) else {
            n.omit(prop, "no colour element");
            return None;
        };
        let mut out = ShownColor {
            color: col,
            hex: String::new(),
            alpha: 1.0,
        };
        let hex_prop = format!("{prop}.hex");
        let Some(scheme) = &self.scheme else {
            n.omit(&hex_prop, "no theme");
            return Some(Rc::new(out));
        };
        match scheme.resolve(&out.color, &self.map, ph_clr) {
            Err(err) => n.omit(&hex_prop, &err.to_string()),
            Ok(res) => {
                (out.hex, out.alpha) = (format!("#{}", res.hex), res.alpha);
                if out.color.kind == "scheme"
                    && out.color.val == "phClr"
                    && let Some(ph) = ph_clr
                {
                    // Show the reference colour with the style's modifiers appended,
                    // which is the colour as written once phClr is substituted.
                    let mut sub = ph.clone();
                    sub.mods.append(&mut out.color.mods);
                    out.color = sub;
                }
            }
        }
        Some(Rc::new(out))
    }
}

/// FillNames are the local names of the fill choice.
pub static FILL_NAMES: LazyLock<std::collections::BTreeMap<&'static str, bool>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("blipFill", true),
            ("gradFill", true),
            ("grpFill", true),
            ("noFill", true),
            ("pattFill", true),
            ("solidFill", true),
        ])
    });

/// raw_xml returns an element as raw XML.
fn raw_xml(n: Node) -> String {
    String::from_utf8_lossy(&n.bytes()).into_owned()
}

/// FillElem returns the fill choice element among n's children.
pub fn fill_elem(n: impl Into<Option<Node>>) -> Option<Node> {
    n.into()?
        .elements_seq()
        .find(|&c| FILL_NAMES.contains_key(c.local()) && in_(c, DML))
}

impl ColorCtx {
    /// FillFrom builds a fill from a fill choice element.
    pub fn fill_from(
        &self,
        prop: &str,
        f: Node,
        ph_clr: Option<&Color>,
        n: &mut Notes,
    ) -> Rc<Fill> {
        Rc::new(match f.local() {
            "noFill" => Fill {
                type_: "none".into(),
                ..Default::default()
            },
            "solidFill" => Fill {
                type_: "solid".into(),
                color: self.show_color(&format!("{prop}.color"), color_elem(f), ph_clr, n),
                ..Default::default()
            },
            local => Fill {
                type_: local.to_string(),
                xml: raw_xml(f),
                ..Default::default()
            },
        })
    }

    /// StyleEntry returns the theme format-scheme entry a style reference
    /// points to: list is fillStyleLst, lnStyleLst or effectStyleLst, and idx
    /// 1001+ selects bgFillStyleLst for fills.
    pub fn style_entry(&self, list: &str, idx: i64) -> Option<Node> {
        let fmt = self.fmt?;
        if idx <= 0 {
            return None;
        }
        let (list, idx) = if list == "fillStyleLst" && idx >= 1001 {
            ("bgFillStyleLst", idx - 1000)
        } else {
            (list, idx)
        };
        child(fmt, DML, list)?
            .elements_seq()
            .nth(usize::try_from(idx - 1).ok()?)
    }
}

/// RefIdx reads a style reference's idx.
pub fn ref_idx(ref_: impl Into<Option<Node>>) -> Option<i64> {
    strconv::atoi(&ref_.into()?.attr("idx")?).ok()
}

/// ObjectStyle returns the p:style that applies to an object: its own, else
/// the first in its placeholder chain.
pub fn object_style(chain: &[Link]) -> Option<Node> {
    chain.iter().find_map(|l| child(l.elem, PML, "style"))
}

/// SpPrChain maps an object chain to the chain of its shape properties
/// (p:spPr; nil where a link has none).
pub fn sp_pr_chain(chain: &[Link]) -> Vec<Link> {
    chain
        .iter()
        .map(|l| Link {
            elem: child(l.elem, PML, "spPr"),
            origin: l.origin.clone(),
        })
        .collect()
}

impl ColorCtx {
    /// ReadFill resolves a fill through the shape-property chain (the
    /// object's own spPr, then its placeholders'), then the style's fillRef.
    /// gfill is the enclosing group's fill for a:grpFill (nil if not derived);
    /// group is set for a group's own fill, which has no style. Origins and
    /// omissions are noted against "fill".
    pub fn read_fill(
        &self,
        chain: &[Link],
        style: impl Into<Option<Node>>,
        gfill: Option<&Rc<Fill>>,
        group: bool,
        n: Option<&mut Notes>,
    ) -> Option<Rc<Fill>> {
        let mut unread = Notes::default();
        let n = n.unwrap_or(&mut unread);
        for l in chain {
            let Some(f) = fill_elem(l.elem) else { continue };
            if f.local() == "grpFill" {
                let Some(gfill) = gfill else {
                    n.omit(
                        "fill",
                        "a:grpFill but the enclosing group's fill is not derived",
                    );
                    return None;
                };
                n.set("fill", FROM_GROUP);
                return Some(gfill.clone()); // shared: its XML can be large
            }
            n.set("fill", &l.origin);
            return Some(self.fill_from("fill", f, None, n));
        }
        if group {
            return None; // a group without a fill has none to give its children
        }
        if let Some(ref_) = child(style, DML, "fillRef")
            && let Some(idx) = ref_idx(ref_)
        {
            n.set("fill", FROM_STYLE);
            if idx == 0 {
                return Some(Rc::new(Fill {
                    type_: "none".into(),
                    ..Default::default()
                }));
            }
            let ph = parse_color(color_elem(ref_)).unwrap_or_default();
            let Some(e) = self.style_entry("fillStyleLst", idx) else {
                n.omit(
                    "fill",
                    &format!("style fillRef idx {idx} not in the theme's format scheme"),
                );
                n.unset("fill");
                return None;
            };
            return Some(self.fill_from("fill", e, Some(&ph), n));
        }
        n.omit(
            "fill",
            "not specified on the object, its placeholders or a style",
        );
        None
    }
}

/// lineSrc is one source of outline properties.
#[derive(Clone, Default)]
pub(crate) struct LineSrc {
    pub(crate) ln: Option<Node>,
    pub(crate) origin: Origin,
    pub(crate) ph: Option<Color>,
    /// lnRef idx 0
    pub(crate) none: bool,
}

impl ColorCtx {
    /// ReadLine resolves each outline property separately through the
    /// shape-property chain's a:ln elements, then the style's lnRef. Origins
    /// and omissions are noted against "line" and "line.*".
    pub fn read_line(
        &self,
        chain: &[Link],
        style: impl Into<Option<Node>>,
        n: &mut Notes,
    ) -> Option<Rc<Line>> {
        let mut srcs: Vec<LineSrc> = Vec::new();
        for l in chain {
            if let Some(ln) = child(l.elem, DML, "ln") {
                srcs.push(LineSrc {
                    ln: Some(ln),
                    origin: l.origin.clone(),
                    ..Default::default()
                });
            }
        }
        if let Some(ref_) = child(style, DML, "lnRef")
            && let Some(idx) = ref_idx(ref_)
        {
            let ph = parse_color(color_elem(ref_)).unwrap_or_default();
            if idx == 0 {
                srcs.push(LineSrc {
                    origin: FROM_STYLE.into(),
                    none: true,
                    ..Default::default()
                });
            } else if let Some(e) = self.style_entry("lnStyleLst", idx) {
                srcs.push(LineSrc {
                    ln: Some(e),
                    origin: FROM_STYLE.into(),
                    ph: Some(ph),
                    none: false,
                });
            } else {
                n.omit(
                    "line",
                    &format!("style lnRef idx {idx} not in the theme's format scheme"),
                );
            }
        }
        if srcs.is_empty() {
            n.omit(
                "line",
                "not specified on the object, its placeholders or a style",
            );
            return None;
        }
        let mut ln = Line::default();
        let mut found = false;
        // Fill (colour).
        for s in &srcs {
            if s.none {
                ln.none = true;
                n.set("line.color", &s.origin);
                found = true;
                break;
            }
            let Some(f) = fill_elem(s.ln) else { continue };
            n.set("line.color", &s.origin);
            found = true;
            match f.local() {
                "noFill" => ln.none = true,
                "solidFill" => {
                    ln.color = self.show_color("line.color", color_elem(f), s.ph.as_ref(), n)
                }
                _ => ln.fill_xml = raw_xml(f),
            }
            break;
        }
        if !found {
            n.omit(
                "line.color",
                "not specified on the object, its placeholders or a style",
            );
        }
        // The first source that writes an attribute, or one of some children.
        let attr = |name: &str| {
            srcs.iter()
                .find_map(|s| Some((s.ln?.attr(name)?.into_owned(), s.origin.as_str())))
        };
        let first = |names: &[&str]| {
            srcs.iter().find_map(|s| {
                Some((
                    names.iter().find_map(|nm| child(s.ln?, DML, nm))?,
                    s.origin.as_str(),
                ))
            })
        };
        if let Some((v, origin)) = attr("w") {
            // ST_LineWidth is an integer
            match strconv::parse_int(&v, 10, 64) {
                Ok(i) => ln.w = Some(i as f64),
                Err(_) => n.omit(
                    "line.width",
                    &format!("a:ln@w={} is not an integer", strconv::quote(&v)),
                ),
            }
            n.set("line.width", origin);
        } else if !ln.none {
            n.omit("line.width", "not specified");
        }
        if let Some((v, origin)) = attr("cap") {
            ln.cap = v;
            n.set("line.cap", origin);
        } else if !ln.none {
            n.omit("line.cap", "not specified");
        }
        if let Some((ch, origin)) = first(&["prstDash", "custDash"]) {
            ln.dash = if ch.local() == "custDash" {
                "custom".into()
            } else {
                attr_or_empty(ch, "val")
            };
            n.set("line.dash", origin);
        }
        for (prop, el, dst) in [
            ("line.begin", "headEnd", &mut ln.head),
            ("line.end", "tailEnd", &mut ln.tail),
        ] {
            if let Some((ch, origin)) = first(&[el]) {
                let mut a = Arrow {
                    type_: attr_or_empty(ch, "type"),
                    w: attr_or_empty(ch, "w"),
                    len: attr_or_empty(ch, "len"),
                };
                if a.type_.is_empty() {
                    a.type_ = "none".into(); // ST_LineEndType default
                }
                *dst = Some(Rc::new(a));
                n.set(prop, origin);
            }
        }
        Some(Rc::new(ln))
    }
}

/// Geom is a preset geometry with its adjust values as stored, or a custom
/// geometry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Geom {
    /// "" for custGeom
    pub preset: String,
    pub adj: Vec<Adjust>,
    /// Custom is set for custGeom; Elem is then the a:custGeom element.
    pub custom: bool,
    pub elem: Option<Node>,
}

/// ReadGeom finds an object's geometry through its chain (the object, then
/// its placeholders): the first a:prstGeom or a:custGeom in a p:spPr.
pub fn read_geom(chain: &[Link]) -> Option<(Geom, Origin)> {
    for l in chain {
        let sp_pr = child(l.elem, PML, "spPr");
        if let Some(pg) = child(sp_pr, DML, "prstGeom") {
            let g = Geom {
                preset: attr_or_empty(pg, "prst"),
                adj: read_adj(child(pg, DML, "avLst")),
                custom: false,
                elem: Some(pg),
            };
            return Some((g, l.origin.clone()));
        }
        if let Some(cg) = child(sp_pr, DML, "custGeom") {
            return Some((
                Geom {
                    custom: true,
                    elem: Some(cg),
                    ..Default::default()
                },
                l.origin.clone(),
            ));
        }
    }
    None
}

/// ReadAdj reads a guide list (avLst, gdLst) as written.
pub fn read_adj(av: impl Into<Option<Node>>) -> Vec<Adjust> {
    let Some(av) = av.into() else {
        return Vec::new();
    };
    av.elements_seq()
        .map(|gd| Adjust {
            name: attr_or_empty(gd, "name"),
            fmla: attr_or_empty(gd, "fmla"),
        })
        .collect()
}
