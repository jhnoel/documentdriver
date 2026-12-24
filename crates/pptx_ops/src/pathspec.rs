use crate::*;
use gostd::json::{self, RawMessage};
use gostd::{Result, bail, errorf};
use pptx_derive::{Adjust, ShownRef};
use pptx_ops_prop as prop;
use pptx_ops_prop::Units;

/// PathSpec is a custom geometry's paths in the views' form: a string in
/// the SVG path subset (M L H V C Q Z, absolute or relative) for one path
/// with the default fill and stroke, or an array of {"d", "fill",
/// "stroke"} objects, one per a:path. Coordinates are in the plan's units,
/// relative to the shape's slide-space box (its top-left before rotation
/// and flips), as the read view shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct PathSpec {
    #[tag(go = "Items")]
    pub items: Vec<PathItemSpec>,
    /// text says the plan gives the string form, for the path of a fault.
    #[tag(go = "Text")]
    pub text: bool,
}

/// PathItemSpec is one path of a PathSpec.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct PathItemSpec {
    #[tag(json = "d", doc = "The path as SVG path text.")]
    pub d: String,
    #[tag(
        json = "fill",
        doc = "How the shape's fill shows in this path: not at all, as it is (norm, the default), or lighter or darker.",
        enum_ = "none,norm,lighten,lighten_less,darken,darken_less",
        schema = "a:ST_PathFillMode"
    )]
    pub fill: Opt<String>,
    #[tag(
        json = "stroke",
        doc = "Whether the outline is drawn; true when left out."
    )]
    pub stroke: Opt<bool>,
}

impl PathSpec {
    /// The fields of one path of a list, in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "Path",
            fields: cli::field_docs(&PathItemSpec::default(), None),
            forms: &[],
        }
    }

    /// DecodePlan implements cli.PlanDecoder: a path string, or a list of
    /// {d, fill, stroke}, with the path of any fault inside it.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        match v.kind {
            cli::Kind::String => {
                self.text = true;
                self.items = vec![PathItemSpec {
                    d: v.str.clone(),
                    ..Default::default()
                }]
            }
            cli::Kind::Array if v.items.is_empty() => {
                d.fail(
                    cli::CODE_INVALID_PLAN,
                    path,
                    v,
                    "empty list; a custom geometry needs at least one path",
                );
            }
            cli::Kind::Array => d.value(v, path, &mut self.items),
            _ => d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                "want a string or a list of {d, fill, stroke}",
            ),
        }
    }

    /// value parses the paths into the codec's value, lengths in EMU.
    pub(crate) fn value(&self, u: &Units) -> Result<prop::PathVal> {
        let mut out = prop::PathVal::with_capacity(self.items.len());
        for (k, it) in self.items.iter().enumerate() {
            let at = match self.text {
                true => "path".to_string(),
                false => format!("path[{k}].d"),
            };
            let mut cmds =
                pptx_derive::parse_path(&it.d).map_err(|e| errorf!(wrap e; "{at}: {e}"))?;
            for p in cmds.iter_mut().flat_map(|c| &mut c.pts) {
                let pt = geom::Pt {
                    x: u.to_emu(p.x),
                    y: u.to_emu(p.y),
                };
                for x in [pt.x, pt.y] {
                    check_emu("a:CT_Point2D", "x", x).map_err(|e| {
                        let [x, y] = [p.x, p.y].map(pptx_derive::format_num);
                        errorf!(wrap e; "{at}: the point {x} {y} is out of range")
                    })?;
                }
                *p = pt;
            }
            let mut item = prop::PathItem {
                cmds,
                ..Default::default()
            };
            if it.fill.set && it.fill.v != "norm" {
                check_token(pptx_show::PATH_FILL, &it.fill.v, &format!("path[{k}].fill"))?;
                item.fill = stored(pptx_show::PATH_FILL, &it.fill.v);
            }
            if it.stroke.set {
                item.no_stroke = !it.stroke.v;
            }
            out.push(item);
        }
        Ok(out)
    }
}

/// CustomSpec is a custom geometry's lists in the views' form ("custom"
/// in --detail full): av and gd as [name, formula] pairs, ah as handles
/// ({"ahXY": {attributes}, "pos": [x, y]}), cxn as [angle, x, y] sites and
/// rect as an object of four sides. Coordinates and angles are numbers (the plan's
/// units relative to the box; degrees) or guide names (strings). Adjust
/// values, guides and handles are read-only: they are written back as
/// shown. A key left out keeps the list shown (as other fields do); an
/// empty array empties a list.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct CustomSpec {
    #[tag(
        json = "av",
        doc = "Adjust values, [name, formula]. Taken only as read shows it."
    )]
    pub av: Opt<Vec<[String; 2]>>,
    #[tag(
        json = "gd",
        doc = "Guides, [name, formula]. Taken only as read shows it."
    )]
    pub gd: Opt<Vec<[String; 2]>>,
    #[tag(
        json = "ah",
        type_ = "list of value",
        doc = "Adjust handles. Taken only as read shows it."
    )]
    pub ah: Opt<RawMessage>,
    #[tag(
        json = "cxn",
        type_ = "list of list of 3 values",
        doc = "Connection sites, [angle, x, y]: degrees and places from the top left of box, or guides' names."
    )]
    pub cxn: Opt<Vec<[RawMessage; 3]>>,
    #[tag(
        json = "rect",
        doc = "The text rectangle: its sides, each a place from the top left of box or a guide's name."
    )]
    pub rect: Opt<RectSpec>,
}

/// RectSpec is a custom geometry's text rectangle: every side, a number or
/// a guide's name.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct RectSpec {
    #[tag(
        json = "left",
        type_ = "number or string",
        doc = "The left side's place, or a guide's name."
    )]
    pub left: RawMessage,
    #[tag(
        json = "top",
        type_ = "number or string",
        doc = "The same for the top side."
    )]
    pub top: RawMessage,
    #[tag(
        json = "right",
        type_ = "number or string",
        doc = "The same for the right side, from the left of box too."
    )]
    pub right: RawMessage,
    #[tag(
        json = "bottom",
        type_ = "number or string",
        doc = "The same for the bottom side, from the top of box too."
    )]
    pub bottom: RawMessage,
}

impl RectSpec {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "TextRect",
            fields: cli::field_docs(&RectSpec::default(), None),
            forms: &[],
        }
    }
}

impl CustomSpec {
    /// value converts the lists into the codec's value, lengths in EMU.
    pub(crate) fn value(&self, u: &Units, base: &prop::CustomVal) -> Result<prop::CustomVal> {
        let mut v = base.clone();
        let pairs = |ps: &[[String; 2]]| -> Vec<Adjust> {
            ps.iter()
                .map(|[name, fmla]| Adjust {
                    name: name.clone(),
                    fmla: fmla.clone(),
                })
                .collect()
        };
        if self.av.set {
            (v.has_av, v.av) = (true, pairs(&self.av.v));
        }
        if self.gd.set {
            (v.has_gd, v.gd) = (true, pairs(&self.gd.v));
        }
        if self.ah.set {
            v.has_ah = true;
            v.ah = handles(&self.ah.v)?;
        }
        if self.cxn.set {
            v.has_cxn = true;
            v.cxn = Vec::new();
            for (k, [ang, x, y]) in self.cxn.v.iter().enumerate() {
                let ang =
                    shown_ref(ang, None).map_err(|e| errorf!(wrap e; "custom.cxn[{k}][0]: {e}"))?;
                let site = |raw, i| {
                    shown_ref(raw, Some(u))
                        .map_err(|e| errorf!(wrap e; "custom.cxn[{k}][{i}]: {e}"))
                };
                v.cxn.push([ang, site(x, 1)?, site(y, 2)?]);
            }
        }
        if self.rect.set {
            let side = |raw, name| {
                shown_ref(raw, Some(u)).map_err(|e| errorf!(wrap e; "custom.rect.{name}: {e}"))
            };
            let r = &self.rect.v;
            v.rect = Some([
                side(&r.left, "left")?,
                side(&r.top, "top")?,
                side(&r.right, "right")?,
                side(&r.bottom, "bottom")?,
            ]);
        }
        Ok(v)
    }
}

/// shown_ref reads a number or a guide name: a length in units, bounded by
/// a:ST_Coordinate, or without units a number of degrees.
fn shown_ref(raw: &RawMessage, units: Option<&Units>) -> Result<ShownRef> {
    if let Ok(name) = json::parse_string(raw) {
        if name.is_empty() {
            bail!("\"\" is no guide's name");
        }
        return Ok(ShownRef {
            name,
            ..Default::default()
        });
    }
    let Ok(f) = json::parse_f64(raw) else {
        bail!("{} is not a number or a guide's name", raw.as_str());
    };
    let Some(u) = units else {
        return Ok(ShownRef {
            v: f,
            ..Default::default()
        });
    };
    let v = u.to_emu(f);
    check_emu("a:CT_Point2D", "x", v)
        .map_err(|e| errorf!(wrap e; "{} is out of range", raw.as_str()))?;
    Ok(ShownRef {
        v,
        ..Default::default()
    })
}

/// handles reads the ah list keeping each handle's attribute order, so it
/// can be compared with the list as written.
pub(crate) fn handles(raw: &RawMessage) -> Result<Vec<pptx_derive::Handle>> {
    let items = json::raw_array(raw).map_err(
        |e| errorf!(wrap e; "custom.ah: want a list of handles, not {}", json_kind(raw)),
    )?;
    let mut out = Vec::with_capacity(items.len());
    for (k, it) in items.iter().enumerate() {
        if it.first() != Some(&b'{') {
            bail!("custom.ah[{k}]: want {{\"ahXY\": {{...}}, \"pos\": [x, y]}}");
        }
        let mut h = pptx_derive::Handle::default();
        for (key, v) in json::raw_members(it)? {
            if key == "pos" {
                h.pos = handle_pos(&v).map_err(|e| errorf!(wrap e; "custom.ah[{k}].pos: {e}"))?;
                continue;
            }
            if v.first() != Some(&b'{') {
                bail!("custom.ah[{k}].{key}: want an object of strings");
            }
            for (at, val) in json::raw_members(&v)? {
                let val = json::parse_string(&val).map_err(|e| {
                    let kind = json_kind(&val);
                    errorf!(wrap e; "custom.ah[{k}].{key}.{at}: want a string, not {kind}")
                })?;
                h.attrs.push([at, val]);
            }
            h.kind = key;
        }
        out.push(h);
    }
    Ok(out)
}

/// handle_pos reads a handle's pos, a list of two strings: a missing or
/// null one is "" and what follows the second is not read.
fn handle_pos(raw: &RawMessage) -> Result<[String; 2]> {
    let mut pos = <[String; 2]>::default();
    match json_kind(raw) {
        "array" => {}
        "null" => return Ok(pos),
        kind => bail!("want a list of two strings, not {kind}"),
    }
    for (p, v) in pos.iter_mut().zip(json::raw_array(raw)?) {
        match json_kind(&v) {
            "string" => *p = json::parse_string(&v)?,
            "null" => {}
            kind => bail!("want two strings, not {kind}"),
        }
    }
    Ok(pos)
}

/// json_kind names the kind of a JSON value, from its first byte.
fn json_kind(raw: &RawMessage) -> &'static str {
    match raw.first() {
        Some(b'{') => "object",
        Some(b'[') => "array",
        Some(b'"') => "string",
        Some(b't' | b'f') => "boolean",
        Some(b'n') | None => "null",
        Some(_) => "number",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_keep_the_attribute_order() {
        let raw = RawMessage::from(r#" [{"ahXY": {"minX": "0", "gdRefX": "adj"}, "pos": ["x1", null, 3]}, {"pos": ["t"]}] "#.trim());
        let h = handles(&raw).expect("handles");
        assert_eq!(h[0].kind, "ahXY");
        assert_eq!(
            h[0].attrs,
            [["minX", "0"], ["gdRefX", "adj"]].map(|p| p.map(String::from))
        );
        assert_eq!(h[0].pos, ["x1", ""]);
        assert_eq!(
            (h[1].kind.as_str(), &h[1].pos),
            ("", &["t".to_string(), String::new()])
        );
    }

    #[test]
    fn custom_converts_lengths_and_keeps_guides() {
        let raw = |s: &str| RawMessage::from(s);
        let c = CustomSpec {
            cxn: some(vec![[raw("90"), raw("2"), raw("\"hc\"")]]),
            rect: some(RectSpec {
                left: raw("0"),
                top: raw("\"t\""),
                right: raw("1"),
                bottom: raw("\"b\""),
            }),
            ..Default::default()
        };
        let base = prop::CustomVal {
            has_gd: true,
            ..Default::default()
        };
        let v = c.value(&Units("pt".into()), &base).expect("a value");
        assert!(v.has_gd && v.has_cxn && !v.has_av);
        assert_eq!(
            (v.cxn[0][0].v, v.cxn[0][1].v, v.cxn[0][2].name.as_str()),
            (90.0, 25400.0, "hc")
        );
        assert_eq!(v.rect.expect("rect")[2].v, 12700.0);
    }
}
