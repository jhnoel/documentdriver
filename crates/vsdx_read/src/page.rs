use crate::*;
use gostd::Result;
use gostd::json::{Encoder, Number, ToJson, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// OrNone is a value read shows as itself or, when the property is
/// cleared, as the word "none".
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum OrNone<T> {
    Cleared,
    Shown(T),
}

impl<T: ToJson> ToJson for OrNone<T> {
    fn to_json(&self, e: &mut Encoder) {
        match self {
            OrNone::Cleared => e.string("none"),
            OrNone::Shown(v) => v.to_json(e),
        }
    }
}

/// layerJSON is one page layer as read shows it.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct LayerJSON {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "index")]
    pub index: i64,
    #[tag(json = "visible")]
    pub visible: bool,
    #[tag(json = "print")]
    pub print: bool,
    #[tag(json = "lock,omitempty")]
    pub lock: bool,
    /// Color is the layer's colour, absent when it has none.
    #[tag(json = "color,omitempty")]
    pub color: Option<LayerColorJSON>,
}

/// layerColorJSON is a layer's colour as read shows it: the colour and
/// its transparency in percent, absent when 0.
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub(crate) struct LayerColorJSON {
    #[tag(json = "hex")]
    pub hex: String,
    #[tag(json = "transparency,omitempty")]
    pub transparency: Number,
}

/// connectionJSON is one connector's glue as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct ConnectionJSON {
    /// The connector.
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "from,omitempty")]
    pub from: String,
    #[tag(json = "to,omitempty")]
    pub to: String,
    #[tag(json = "from_glue,omitempty")]
    pub from_glue: String,
    #[tag(json = "to_glue,omitempty")]
    pub to_glue: String,
}

/// hazardJSON is one page hazard as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct HazardJSON {
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "reason,omitempty")]
    pub reason: String,
    #[tag(json = "detail")]
    pub detail: String,
}

/// pageHeadJSON is a page result up to and including its layers:
/// the head of the streamed page output, marshalled on its own so
/// the objects can be written one by one into the same buffer.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct PageHeadJSON {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "page")]
    pub page: String,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "units")]
    pub units: String,
    #[tag(json = "size,omitempty")]
    pub size: Vec<Number>,
    #[tag(json = "orientation,omitempty")]
    pub orientation: String,
    #[tag(json = "print_orientation,omitempty")]
    pub print_orientation: String,
    #[tag(json = "background,omitempty")]
    pub background: bool,
    #[tag(json = "background_page,omitempty")]
    pub background_page: String,
    #[tag(json = "layers")]
    pub layers: Vec<LayerJSON>,
}

/// pageTailJSON is a page result's connections, hazards and notes:
/// the tail of the streamed page output, marshalled on its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct PageTailJSON {
    #[tag(json = "connections")]
    pub connections: Vec<ConnectionJSON>,
    #[tag(json = "hazards")]
    pub hazards: Vec<HazardJSON>,
    #[tag(json = "notes")]
    pub notes: Vec<Note>,
}

/// hexJSON is a colour as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct HexJSON {
    #[tag(json = "hex")]
    pub hex: String,
}

/// fillJSON is a fill as read shows it (docs/contract.md §3): its
/// colour alone, or for a pattern fill the foreground colour, the
/// pattern's name or stored number, and the background, a colour or
/// "none" (left out when not derived).
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub(crate) struct FillJSON {
    #[tag(json = "hex")]
    pub hex: String,
    #[tag(json = "pattern,omitempty")]
    pub pattern: String,
    #[tag(json = "bg,omitempty")]
    pub bg: Option<OrNone<HexJSON>>,
}

/// lineJSON is a line as read shows it.
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub(crate) struct LineJSON {
    #[tag(json = "w,omitempty")]
    pub w: Number,
    #[tag(json = "color,omitempty")]
    pub color: Option<HexJSON>,
    #[tag(json = "dash,omitempty")]
    pub dash: String,
    #[tag(json = "begin,omitempty")]
    pub begin: Option<LineEndJSON>,
    #[tag(json = "end,omitempty")]
    pub end: Option<LineEndJSON>,
}

/// lineEndJSON is one arrowhead as read shows it (docs/contract.md §3).
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub(crate) struct LineEndJSON {
    #[tag(json = "arrow")]
    pub arrow: String,
    #[tag(json = "size,omitempty")]
    pub size: Number,
}

/// mediaJSON is a picture's media facts as read shows them (§8).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct MediaJSON {
    #[tag(json = "type")]
    pub type_: String,
    #[tag(json = "bytes")]
    pub bytes: i64,
    #[tag(json = "sha256")]
    pub sha256: String,
    #[tag(json = "px,omitempty")]
    pub px: Vec<i64>,
}

/// shadowJSON is a shadow as read shows it (docs/contract.md §8).
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct ShadowJSON {
    #[tag(json = "color,omitempty")]
    pub color: Option<HexJSON>,
    #[tag(json = "transparency,omitempty")]
    pub transparency: Number,
    #[tag(json = "offset,omitempty")]
    pub offset: Vec<Number>,
}

/// gluedJSON is one non-end Connect row as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct GluedJSON {
    #[tag(json = "cell")]
    pub cell: String,
    #[tag(json = "to")]
    pub to: String,
}

/// propJSON is one shape data row as read shows it.
#[derive(Clone, godrive::ToJson)]
pub(crate) struct PropJSON {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "label")]
    pub label: String,
    #[tag(json = "type")]
    pub type_: String,
    /// absent, never null, when there is none (§4)
    #[tag(json = "value,omitzero")]
    pub value: Value,
    #[tag(json = "format,omitempty")]
    pub format: String,
    #[tag(json = "unit,omitempty")]
    pub unit: String,
    #[tag(json = "hidden,omitempty")]
    pub hidden: bool,
    #[tag(json = "linked,omitempty")]
    pub linked: bool,
}

/// hyperlinkJSON is one hyperlink as read shows it in hyperlinks: the
/// row name, then each text cell that is not empty and each boolean
/// cell that is true (docs/contract.md §8).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct HyperlinkJSON {
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "address,omitempty")]
    pub address: String,
    #[tag(json = "sub_address,omitempty")]
    pub sub_address: String,
    #[tag(json = "description,omitempty")]
    pub description: String,
    #[tag(json = "extra_info,omitempty")]
    pub extra_info: String,
    #[tag(json = "frame,omitempty")]
    pub frame: String,
    #[tag(json = "sort_key,omitempty")]
    pub sort_key: String,
    #[tag(json = "new_window,omitempty")]
    pub new_window: bool,
    #[tag(json = "default,omitempty")]
    pub default: bool,
    #[tag(json = "invisible,omitempty")]
    pub invisible: bool,
}

/// cellJSON is one stored cell as --detail full shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct CellJSON {
    #[tag(json = "n")]
    pub n: String,
    #[tag(json = "v")]
    pub v: String,
    #[tag(json = "u,omitempty")]
    pub u: String,
    #[tag(json = "f,omitempty")]
    pub f: String,
}

/// siteJSON is one connection site as --detail sites shows it: its number,
/// the file's own, which glue names ("s12:3"), where it is, and the side of
/// the shape's box it is on, "" on none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct SiteJSON {
    #[tag(json = "n")]
    pub n: i64,
    #[tag(json = "at")]
    pub at: Vec<Number>,
    #[tag(json = "side,omitempty")]
    pub side: &'static str,
}

/// omissionJSON is one omitted property as --detail full shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct OmissionJSON {
    #[tag(json = "prop")]
    pub prop: String,
    #[tag(json = "reason")]
    pub reason: String,
}

/// objectJSON is one object as read shows it, with keys in the golden layout order.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct ObjectJSON {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "type,omitempty")]
    pub type_: String,
    #[tag(json = "name,omitempty")]
    pub name: String,
    #[tag(json = "name_u,omitempty")]
    pub name_u: String,
    #[tag(json = "master,omitempty")]
    pub master: String,
    #[tag(json = "parent,omitempty")]
    pub parent: String,
    #[tag(json = "hidden,omitempty")]
    pub hidden: bool,
    #[tag(json = "box,omitempty")]
    pub box_: Vec<Number>,
    #[tag(json = "rot,omitempty")]
    pub rot: Number,
    #[tag(json = "flip_h,omitempty")]
    pub flip_h: bool,
    #[tag(json = "flip_v,omitempty")]
    pub flip_v: bool,
    #[tag(json = "geom,omitempty")]
    pub geom: String,
    #[tag(json = "closed,omitempty")]
    pub closed: bool,
    #[tag(json = "points,omitempty")]
    pub points: Vec<Vec<Number>>,
    #[tag(json = "paths,omitempty")]
    pub paths: Vec<PathJSON>,
    #[tag(json = "from,omitempty")]
    pub from: Vec<Number>,
    #[tag(json = "to,omitempty")]
    pub to: Vec<Number>,
    #[tag(json = "from_glue,omitempty")]
    pub from_glue: String,
    #[tag(json = "to_glue,omitempty")]
    pub to_glue: String,
    #[tag(json = "from_side,omitempty")]
    pub from_side: String,
    #[tag(json = "to_side,omitempty")]
    pub to_side: String,
    #[tag(json = "glued,omitempty")]
    pub glued: Vec<GluedJSON>,
    #[tag(json = "fill,omitempty")]
    pub fill: Option<OrNone<FillJSON>>,
    #[tag(json = "line,omitempty")]
    pub line: Option<OrNone<LineJSON>>,
    #[tag(json = "shadow,omitempty")]
    pub shadow: Option<ShadowJSON>,
    #[tag(json = "text_block,omitempty")]
    pub text_block: Option<TextBlockJSON>,
    #[tag(json = "image,omitempty")]
    pub image: String,
    #[tag(json = "media,omitempty")]
    pub media: Option<MediaJSON>,
    #[tag(json = "crop,omitempty")]
    pub crop: Vec<Number>,
    #[tag(json = "html,omitempty")]
    pub html: String,
    #[tag(json = "text,omitempty")]
    pub text: String,
    #[tag(json = "props,omitempty")]
    pub props: Vec<PropJSON>,
    #[tag(json = "hyperlinks,omitempty")]
    pub hyperlinks: Vec<HyperlinkJSON>,
    #[tag(json = "layers,omitempty")]
    pub layers: Vec<String>,
    #[tag(json = "sites,omitempty")]
    pub sites: Vec<SiteJSON>,
    #[tag(json = "z,omitempty")]
    pub z: Option<i64>,
    #[tag(json = "origins,omitempty")]
    pub origins: Option<Rc<BTreeMap<String, vsdx_inherit::Origin>>>,
    #[tag(json = "cells,omitempty")]
    pub cells: Vec<CellJSON>,
    #[tag(json = "omitted,omitempty")]
    pub omitted: Vec<OmissionJSON>,
}

/// Page reads one page (or master, for an address master<N>) as JSON in
/// the layout pptx read --slide uses: base, page, name, units, size,
/// orientation, background, background_page, layers, objects,
/// connections, hazards, notes. Chunk R2. Page is the bytes.Buffer
/// wrapper over WritePage, for tests and goldens; the CLI streams
/// through WritePage itself (chunk RM3).
pub fn page<'a>(
    input: impl Into<Input<'a>>,
    base: &str,
    address: &str,
    o: &Options,
) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    write_page(&mut buf, input, base, address, o)?;
    Ok(buf)
}

/// lengthNum formats a length in view points in the selected units.
pub(crate) fn length_num(pts: f64, in_: bool) -> Number {
    vsdx_vsd::show_points(pts, in_).into()
}

/// boxJSON formats a view box in the selected units.
pub(crate) fn box_json(b: Option<&geom::GeomBox>, in_: bool) -> Vec<Number> {
    b.map(|b| [b.x, b.y, b.w, b.h].map(|v| length_num(v, in_)).into())
        .unwrap_or_default()
}

/// pointJSON formats a view point in the selected units.
pub(crate) fn point_json(p: Option<&geom::Pt>, in_: bool) -> Vec<Number> {
    p.map(|p| vec![length_num(p.x, in_), length_num(p.y, in_)])
        .unwrap_or_default()
}

/// fillJSON shows a fill as read shows it: nil for a fill not derived
/// or one read leaves out (Unshown, named in omitted).
pub(crate) fn fill_json(p: Option<&vsdx_model::Paint>) -> Option<OrNone<FillJSON>> {
    let p = p?;
    if p.none {
        return Some(OrNone::Cleared);
    }
    if p.hex.is_empty() || p.unshown.get() {
        return None;
    }
    let mut j = FillJSON {
        hex: p.hex.clone(),
        pattern: p.pattern.borrow().clone(),
        bg: None,
    };
    if !j.pattern.is_empty() {
        let bg_hex = p.bg_hex.borrow().clone();
        if p.bg_none.get() {
            j.bg = Some(OrNone::Cleared);
        } else if !bg_hex.is_empty() {
            j.bg = Some(OrNone::Shown(HexJSON { hex: bg_hex }));
        }
    }
    Some(OrNone::Shown(j))
}

/// lineJSONOf shows a line as read shows it.
pub(crate) fn line_json_of(l: Option<&vsdx_model::Line>, in_: bool) -> Option<OrNone<LineJSON>> {
    let l = l?;
    if l.none {
        return Some(OrNone::Cleared);
    }
    let (begin, end) = (l.begin.borrow().clone(), l.end.borrow().clone());
    let j = LineJSON {
        w: if l.has_w {
            length_num(l.w, in_)
        } else {
            Number::default()
        },
        color: hex_of(!l.color.is_empty(), &l.color),
        dash: l.dash.clone(),
        begin: line_end_json_of(begin.as_deref()),
        end: line_end_json_of(end.as_deref()),
    };
    (j != LineJSON::default()).then_some(OrNone::Shown(j))
}

/// hexOf shows a colour, nothing when it is not known.
fn hex_of(known: bool, hex: &str) -> Option<HexJSON> {
    known.then(|| HexJSON { hex: hex.into() })
}

/// lineEndJSONOf shows one arrowhead, nil when there is none.
pub(crate) fn line_end_json_of(e: Option<&vsdx_model::LineEnd>) -> Option<LineEndJSON> {
    let e = e?;
    let size = if e.has_size {
        geom::format_num(e.size).into()
    } else {
        Number::default()
    };
    Some(LineEndJSON {
        arrow: e.arrow.clone(),
        size,
    })
}

/// shadowJSONOf shows a shadow, nil when there is none.
pub(crate) fn shadow_json_of(s: Option<&vsdx_model::Shadow>, in_: bool) -> Option<ShadowJSON> {
    let s = s?;
    let mut j = ShadowJSON {
        color: hex_of(s.has_color, &s.color),
        ..ShadowJSON::default()
    };
    if s.has_trans {
        j.transparency = geom::format_num(s.transparency).into();
    }
    if s.has_offset {
        j.offset = s.offset.map(|v| length_num(v, in_)).into();
    }
    Some(j)
}

/// pathJSON is one path of a polyline or curve of several paths, as
/// read shows it in paths: its points, and closed when it is closed.
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub(crate) struct PathJSON {
    #[tag(json = "points")]
    pub points: Option<Vec<Vec<Number>>>,
    #[tag(json = "closed,omitempty")]
    pub closed: bool,
}

/// textBlockJSON is an object's text block as read shows it.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct TextBlockJSON {
    #[tag(json = "box,omitempty")]
    pub box_: Vec<Number>,
    #[tag(json = "angle,omitempty")]
    pub angle: Number,
    #[tag(json = "valign,omitempty")]
    pub v_align: String,
    #[tag(json = "margins,omitempty")]
    pub margins: Vec<Number>,
    #[tag(json = "background,omitempty")]
    pub background: Option<OrNone<TextBgJSON>>,
}

/// textBgJSON is a text background colour: hex, and its transparency
/// in percent when not 0.
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub(crate) struct TextBgJSON {
    #[tag(json = "hex")]
    pub hex: String,
    #[tag(json = "transparency,omitempty")]
    pub transparency: Number,
}

/// textBlockJSONOf shows a text block: box (the block's place on the
/// page) and angle (when not 0) in the selected units, valign, margins
/// and background "none" or {hex, transparency}, each when derived.
pub(crate) fn text_block_json_of(tb: &vsdx_model::TextBlockInfo, in_: bool) -> TextBlockJSON {
    let mut j = TextBlockJSON::default();
    if tb.has_box.get() {
        let b = tb.box_.get();
        j.box_ = box_json(Some(&b), in_);
        if b.rot != 0.0 {
            j.angle = geom::format_num(b.rot).into();
        }
    }
    if tb.has_v_align {
        j.v_align = tb.v_align.clone();
    }
    if tb.has_margins {
        j.margins = tb
            .margins
            .map(|m| {
                if m == 0.0 {
                    "0".into()
                } else {
                    length_num(m, in_)
                }
            })
            .into();
    }
    if tb.has_bg {
        j.background = Some(if tb.bg_none {
            OrNone::Cleared
        } else {
            let mut bg = TextBgJSON {
                hex: tb.bg_hex.clone(),
                ..TextBgJSON::default()
            };
            if tb.bg_trans != 0.0 {
                bg.transparency = geom::format_num(tb.bg_trans).into();
            }
            OrNone::Shown(bg)
        });
    }
    j
}

/// propValue shows a shape data value as read shows it.
pub(crate) fn prop_value(v: &Value) -> Value {
    match v {
        Value::Float(f) => Value::Number(vsdx_vsd::format_inches(*f).into()),
        _ => v.clone(),
    }
}

/// objectJSONOf converts one model object into its read form.
pub(crate) fn object_json_of(obj: &vsdx_model::Object, in_: bool, full: bool) -> ObjectJSON {
    let (from, to) = (obj.from.borrow().clone(), obj.to.borrow().clone());
    let (fill, line, shadow) = (
        obj.fill.borrow().clone(),
        obj.line.borrow().clone(),
        obj.shadow.borrow().clone(),
    );
    let mut j = ObjectJSON {
        id: obj.id.clone(),
        kind: obj.kind.clone(),
        name: obj.name.clone(),
        // The master the shape element itself stores: it needs no node.
        master: obj.stored_master.clone(),
        parent: obj.parent.clone(),
        geom: obj.geom.borrow().clone(),
        closed: obj.closed.get(),
        from: point_json(from.as_deref(), in_),
        to: point_json(to.as_deref(), in_),
        from_glue: obj.from_glue.borrow().clone(),
        to_glue: obj.to_glue.borrow().clone(),
        from_side: obj.from_side.get().into(),
        to_side: obj.to_side.get().into(),
        fill: fill_json(fill.as_deref()),
        line: line_json_of(line.as_deref(), in_),
        shadow: shadow_json_of(shadow.as_deref(), in_),
        layers: obj.layers.clone(),
        ..ObjectJSON::default()
    };
    if obj.kind == vsdx_model::OTHER {
        j.type_ = obj.type_.clone();
    }
    if obj.name_u != obj.name {
        j.name_u = obj.name_u.clone();
    }
    let b = obj.box_.borrow().clone();
    if let Some(b) = b {
        j.box_ = box_json(Some(&b), in_);
        if b.rot != 0.0 {
            j.rot = geom::format_num(b.rot).into();
        }
        (j.flip_h, j.flip_v) = (b.flip_h, b.flip_v);
    }
    let points = |pts: &[geom::Pt]| -> Vec<Vec<Number>> {
        pts.iter().map(|p| point_json(Some(p), in_)).collect()
    };
    let path = obj.points.borrow().clone();
    j.points = points(&path);
    let multi = obj.paths.borrow().clone().unwrap_or_default();
    for sp in multi {
        let points = Some(points(&sp.points)).filter(|p| !p.is_empty());
        j.paths.push(PathJSON {
            points,
            closed: sp.closed,
        });
    }
    j.glued = obj
        .glued
        .borrow()
        .iter()
        .map(|g| GluedJSON {
            cell: g.cell.clone(),
            to: g.to.clone(),
        })
        .collect();
    let tb = obj.text_block.borrow().clone();
    if let Some(tb) = tb.filter(|tb| tb.local) {
        j.text_block = Some(text_block_json_of(&tb, in_));
    }
    let pic = obj.picture.borrow().clone();
    if let Some(pic) = pic {
        j.image = pic.image.clone();
        j.media = Some(MediaJSON {
            type_: pic.type_.clone(),
            bytes: pic.bytes,
            sha256: pic.sha256.clone(),
            px: if pic.has_px {
                pic.px.into()
            } else {
                Vec::new()
            },
        });
        if pic.has_crop.get() {
            j.crop = pic.crop.get().map(|v| geom::format_num(v).into()).into();
        }
    }
    if obj.has_text.get() {
        j.html = obj.html.borrow().clone();
        j.text = obj.text.borrow().clone();
    }
    let props = obj.props.borrow().clone();
    for pr in props {
        j.props.push(PropJSON {
            value: prop_value(&pr.value),
            id: pr.id,
            label: pr.label,
            type_: pr.type_,
            format: pr.format,
            unit: pr.unit,
            hidden: pr.hidden,
            linked: pr.linked,
        });
    }
    let links = obj.hyperlinks.borrow().clone().unwrap_or_default();
    for h in links {
        j.hyperlinks.push(HyperlinkJSON {
            name: h.name,
            address: h.address,
            sub_address: h.sub_address,
            description: h.description,
            extra_info: h.extra_info,
            frame: h.frame,
            sort_key: h.sort_key,
            new_window: h.new_window,
            default: h.default,
            invisible: h.invisible,
        });
    }
    let sites = obj.sites.borrow().clone();
    j.sites = sites
        .iter()
        .map(|s| SiteJSON {
            n: s.n,
            at: point_json(Some(&s.pt), in_),
            side: vsdx_model::side_of(obj, s.pt),
        })
        .collect();
    if full {
        j.z = Some(obj.z);
        j.origins = Some(obj.origins.borrow().clone()).filter(|m| !(**m).is_empty());
        for c in &obj.cells {
            j.cells.push(CellJSON {
                n: c.key.clone(),
                v: c.v.clone(),
                u: c.u.clone(),
                f: c.f.clone(),
            });
        }
        let omitted = obj.omitted.borrow().clone();
        j.omitted = omitted
            .into_iter()
            .map(|om| OmissionJSON {
                prop: om.prop,
                reason: om.reason,
            })
            .collect();
    }
    j
}

/// selectObjects returns the objects of p kept by o.IDs and o.Region, in paint order.
pub(crate) fn select_objects(p: &vsdx_model::Page, o: &Options) -> Vec<Rc<vsdx_model::Object>> {
    let objects = p.objects.borrow().clone();
    if o.ids.is_empty() && o.region.is_none() {
        return objects;
    }
    let by_id = objects
        .iter()
        .map(|obj| (obj.id.as_str(), &**obj))
        .collect();
    let ids = o.ids.iter().map(String::as_str).collect();
    let kept = |obj: &&Rc<vsdx_model::Object>| {
        (o.ids.is_empty() || in_ids(obj, &ids, &by_id))
            && (o.region.is_none() || intersects(obj, o))
    };
    objects.iter().filter(kept).cloned().collect()
}

/// shortID returns the part of address after the last slash, the short id.
pub(crate) fn short_id(id: &str) -> &str {
    id.rsplit_once('/').map_or(id, |(_, short)| short)
}

/// inIDs reports whether obj or any of its ancestors is in ids.
pub(crate) fn in_ids(
    obj: &vsdx_model::Object,
    ids: &HashSet<&str>,
    by_id: &HashMap<&str, &vsdx_model::Object>,
) -> bool {
    let mut seen = HashSet::new();
    let mut cur = Some(obj);
    while let Some(o) = cur {
        if ids.contains(o.id.as_str()) || ids.contains(short_id(&o.id)) {
            return true;
        }
        if o.parent.is_empty() || seen.contains(o.parent.as_str()) {
            return false;
        }
        seen.insert(o.id.as_str());
        cur = by_id.get(o.parent.as_str()).copied();
    }
    false
}

/// intersects reports whether an object's box intersects the selected region.
pub(crate) fn intersects(obj: &vsdx_model::Object, o: &Options) -> bool {
    let (Some(b), Some(r)) = (obj.box_.borrow().clone(), o.region) else {
        return false;
    };
    let (mut x, mut y, mut w, mut h) = (b.x, b.y, b.w, b.h);
    if o.units == "in" {
        let ppi = vsdx_vsd::POINTS_PER_INCH as f64;
        (x, y, w, h) = (x / ppi, y / ppi, w / ppi, h / ppi);
    }
    x + w >= r[0] && x <= r[0] + r[2] && y + h >= r[1] && y <= r[1] + r[3]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// The JSON of v, as read writes it.
    fn json<T: ToJson>(v: &T) -> String {
        String::from_utf8(cli::marshal(v).unwrap()).unwrap()
    }

    /// A fill is its colour, a pattern with its background, or "none";
    /// one read leaves out shows nothing.
    #[test]
    fn fills() {
        let paint = |hex: &str, pattern: &str| vsdx_model::Paint {
            hex: hex.into(),
            pattern: RefCell::new(pattern.into()),
            ..Default::default()
        };
        let show = |p: &vsdx_model::Paint| json(&fill_json(Some(p)));
        assert_eq!(
            show(&vsdx_model::Paint {
                none: true,
                ..Default::default()
            }),
            r#""none""#
        );
        assert_eq!(show(&paint("#FF0000", "")), r##"{"hex":"#FF0000"}"##);
        let p = paint("#FF0000", "grid");
        assert_eq!(show(&p), r##"{"hex":"#FF0000","pattern":"grid"}"##);
        p.bg_hex.replace("#00FF00".into());
        assert_eq!(
            show(&p),
            r##"{"hex":"#FF0000","pattern":"grid","bg":{"hex":"#00FF00"}}"##
        );
        p.bg_none.set(true);
        assert_eq!(
            show(&p),
            r##"{"hex":"#FF0000","pattern":"grid","bg":"none"}"##
        );
        p.unshown.set(true);
        assert!(fill_json(Some(&p)).is_none());
        assert!(fill_json(Some(&paint("", "grid"))).is_none());
    }

    /// A line of which nothing is derived is left out; a weight of 0 is
    /// shown.
    #[test]
    fn lines() {
        assert!(line_json_of(Some(&vsdx_model::Line::default()), false).is_none());
        let end = vsdx_model::LineEnd {
            arrow: "dot".into(),
            ..Default::default()
        };
        let line = vsdx_model::Line {
            has_w: true,
            begin: RefCell::new(Some(Rc::new(end))),
            ..Default::default()
        };
        assert_eq!(
            json(&line_json_of(Some(&line), true)),
            r#"{"w":0,"begin":{"arrow":"dot"}}"#
        );
    }

    /// An object shows only what it has; a value that is absent is left
    /// out, never null, and an empty string value is shown.
    #[test]
    fn objects() {
        let prop = |value| vsdx_model::Prop {
            id: "page0/s1/prop:A".into(),
            value,
            ..Default::default()
        };
        let obj = vsdx_model::Object {
            id: "page0/s1".into(),
            kind: vsdx_model::SHAPE.into(),
            type_: "Shape".into(),
            name: "A".into(),
            name_u: "A".into(),
            box_: RefCell::new(Some(Rc::new(geom::GeomBox {
                w: 72.0,
                h: 36.0,
                ..Default::default()
            }))),
            props: RefCell::new(vec![
                prop(Value::Null),
                prop("".into()),
                prop(Value::Float(0.5)),
            ]),
            ..Default::default()
        };
        assert_eq!(
            json(&object_json_of(&obj, true, false)),
            concat!(
                r#"{"id":"page0/s1","kind":"shape","name":"A","box":[0,0,1,0.5],"props":["#,
                r#"{"id":"page0/s1/prop:A","label":"","type":""},"#,
                r#"{"id":"page0/s1/prop:A","label":"","type":"","value":""},"#,
                r#"{"id":"page0/s1/prop:A","label":"","type":"","value":0.5}]}"#
            )
        );
        let full = json(&object_json_of(&obj, true, true));
        assert!(full.ends_with(r#","z":0}"#), "{full}");
    }

    /// A text block shows zero margins as 0 and its background.
    #[test]
    fn text_blocks() {
        let tb = vsdx_model::TextBlockInfo {
            has_margins: true,
            margins: [0.0, 9.0, -0.0, 18.0],
            has_bg: true,
            bg_hex: "#FFFFFF".into(),
            ..Default::default()
        };
        assert_eq!(
            json(&text_block_json_of(&tb, true)),
            r##"{"margins":[0,0.125,0,0.25],"background":{"hex":"#FFFFFF"}}"##
        );
    }

    /// An id keeps the object it names, short or whole, and what is
    /// under it; a parent cycle ends.
    #[test]
    fn selection() {
        let obj = |id: &str, parent: &str| {
            Rc::new(vsdx_model::Object {
                id: id.into(),
                parent: parent.into(),
                ..Default::default()
            })
        };
        let p = vsdx_model::Page::default();
        p.objects.replace(vec![
            obj("page0/s1", ""),
            obj("page0/s2", "page0/s1"),
            obj("page0/s3", ""),
            obj("page0/s4", "page0/s5"),
            obj("page0/s5", "page0/s4"),
        ]);
        let ids = |ids: &[&str]| {
            let o = Options {
                ids: ids.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            };
            select_objects(&p, &o)
                .iter()
                .map(|o| short_id(&o.id).to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&[]), ["s1", "s2", "s3", "s4", "s5"]);
        assert_eq!(ids(&["s1"]), ["s1", "s2"]);
        assert_eq!(ids(&["page0/s2", "s3"]), ["s2", "s3"]);
        assert!(ids(&["s9"]).is_empty());
    }
}
