//! The law suites of an object's geometry, paint, name and glue.
use crate::laws_test::*;
use crate::testdrawing::patched;
use geom::{format_num, norm_deg};
use laws::Target;
use std::rc::Rc;
use vsdx_model::Object;
use vsdx_ops::{LineEndSpec, LineSpec, ObjectMoveSpec, PaintSpec};

/// BoxValue is an object's view box with the origin read shows it from.
#[derive(Clone)]
pub(crate) struct BoxValue {
    pub rect: [f64; 4],
    pub origin: String,
}

/// show_box is a box as the laws compare it.
pub(crate) fn show_box(v: &[f64; 4]) -> String {
    format!("[{}]", v.map(format_num).join(" "))
}

/// rect_of is o's box without its rotation.
pub(crate) fn rect_of(o: &Object) -> Option<[f64; 4]> {
    o.box_.borrow().as_ref().map(|b| [b.x, b.y, b.w, b.h])
}

/// move_pair is a random move of the shape of t and its inverse.
pub(crate) fn move_pair(rng: &mut gostd::rand::Rand, t: &Target) -> (LawOp, LawOp) {
    let [dx, dy] = [(); 2].map(|()| (rng.int_n(2000) - 1000) as f64 / 100.0);
    let by = |dx, dy| -> LawOp {
        Rc::new(ObjectMoveSpec {
            at: shape_addr(&t.addr),
            dx,
            dy,
        })
    };
    (by(dx, dy), by(-dx, -dy))
}

/// nudge moves v 1 pt left or right.
pub(crate) fn nudge(rng: &mut gostd::rand::Rand, v: &mut [f64; 4]) {
    v[0] += if rng.int_n(2) == 0 { -1.0 } else { 1.0 };
}

/// box_suite: object.set box, undone by object.move.
pub(crate) fn box_suite() -> LawSuite<BoxValue> {
    let read = |lp: &LawPage| {
        let of = |o: Rc<Object>| {
            let origin = o
                .origins
                .borrow()
                .get("box")
                .map(|v| v.to_string())
                .unwrap_or_default();
            Some((
                lp.target(&o),
                BoxValue {
                    rect: rect_of(&o).filter(|_| boxed(&o))?,
                    origin,
                },
            ))
        };
        lp.placeable().into_iter().filter_map(of).collect()
    };
    let mut s = suite(
        "box",
        read,
        |v: &BoxValue| show_box(&v.rect),
        |t, v| set_op(&t.addr, |s| s.box_ = Some(v.rect.to_vec())),
        |rng, _, cur| {
            let mut v = cur.clone();
            nudge(rng, &mut v.rect);
            v
        },
    );
    s.undo = Some(Box::new(move_pair));
    s.sticky = Some(Box::new(|_, v| {
        v.origin != vsdx_inherit::LOCAL && !v.origin.is_empty()
    }));
    s
}

/// fill_suite: object.set fill. none and a pattern vary to a solid colour,
/// a solid one to a pattern.
pub(crate) fn fill_suite() -> LawSuite<PaintSpec> {
    let read = |lp: &LawPage| {
        let of = |o: Rc<Object>| {
            let f = o.fill.borrow().clone().filter(|_| writable(&o))?;
            let v = PaintSpec {
                none: f.none,
                hex: f.hex.clone(),
                pattern: f.pattern.borrow().clone(),
                bg_none: f.bg_none.get(),
                bg_hex: f.bg_hex.borrow().clone(),
            };
            // A background read does not derive cannot be sent back.
            (v.pattern.is_empty() || v.bg_none || !v.bg_hex.is_empty()).then(|| (lp.target(&o), v))
        };
        lp.objects().into_iter().filter_map(of).collect()
    };
    let show = |v: &PaintSpec| match (v.none, v.pattern.is_empty()) {
        (true, _) => "none".to_string(),
        (_, true) => v.hex.clone(),
        _ => format!(
            "{} {} on {}",
            v.hex,
            v.pattern,
            if v.bg_none { "none" } else { &v.bg_hex }
        ),
    };
    let set = |t: &Target, v: &PaintSpec| {
        let mut v = v.clone();
        if let Some(n) = vsdx_vsd::FILL_PATTERN_INDEX.get(&*v.pattern) {
            v.pattern = n.to_string();
        }
        set_op(&t.addr, |s| s.fill = Some(v))
    };
    suite("fill", read, show, set, |_, _, cur| {
        let solid = |hex: &str| PaintSpec {
            hex: hex.into(),
            ..Default::default()
        };
        let patterned = !cur.pattern.is_empty();
        if cur.none || patterned && cur.hex != "#00FF00" {
            solid("#00FF00")
        } else if patterned {
            solid("#FF0000")
        } else if cur.hex == "#000000" {
            PaintSpec {
                pattern: "cross_hatch".into(),
                bg_hex: "#FFFFFF".into(),
                ..solid("#FF0000")
            }
        } else {
            PaintSpec {
                pattern: "hatch_up".into(),
                bg_none: true,
                ..solid("#000000")
            }
        }
    })
}

/// line_suite: object.set line.
pub(crate) fn line_suite() -> LawSuite<LineSpec> {
    let read = |lp: &LawPage| {
        let of = |o: Rc<Object>| {
            let l = o.line.borrow().clone().filter(|_| writable(&o))?;
            let v = LineSpec {
                none: l.none,
                width: l.has_w.then_some(l.w),
                color: l.color.clone(),
                dash: l.dash.clone(),
                ..Default::default()
            };
            Some((lp.target(&o), v))
        };
        lp.objects().into_iter().filter_map(of).collect()
    };
    let show = |v: &LineSpec| match v.none {
        true => "none".to_string(),
        false => format!(
            "w={} color={} dash={}",
            v.width.map(format_num).unwrap_or_default(),
            v.color,
            v.dash
        ),
    };
    let set = |t: &Target, v: &LineSpec| {
        let v = if v.none {
            LineSpec {
                none: true,
                ..Default::default()
            }
        } else {
            v.clone()
        };
        set_op(&t.addr, |s| s.line = Some(v))
    };
    suite("line", read, show, set, |_, _, cur| {
        let w = cur.width.filter(|_| !cur.none).unwrap_or_default() + 1.5;
        LineSpec {
            width: Some(w),
            color: "#00FF00".into(),
            dash: "1".into(),
            ..Default::default()
        }
    })
}

/// name_suite: object.set name.
pub(crate) fn name_suite() -> LawSuite<String> {
    suite(
        "name",
        |lp| {
            lp.objects()
                .iter()
                .filter(|o| writable(o))
                .map(|o| (lp.target(o), o.name.clone()))
                .collect()
        },
        String::clone,
        |t, v| set_op(&t.addr, |s| s.name = Some(v.clone())),
        |rng, _, cur| match rng.int_n(10000) {
            n if cur.is_empty() => format!("Law {n}"),
            n => format!("{cur} law {n}"),
        },
    )
}

/// rot_suite: object.set rot.
pub(crate) fn rot_suite() -> LawSuite<f64> {
    suite(
        "rot",
        |lp| {
            let of = |o: Rc<Object>| {
                Some((
                    lp.target(&o),
                    o.box_.borrow().as_ref().filter(|_| boxed(&o))?.rot,
                ))
            };
            lp.placeable().into_iter().filter_map(of).collect()
        },
        |v| format_num(norm_deg(*v)),
        |t, v| set_op(&t.addr, |s| s.rot = Some(*v)),
        |_, _, cur| norm_deg(cur + 30.0),
    )
}

/// flips_suite: object.set flip_h and flip_v.
pub(crate) fn flips_suite() -> LawSuite<(bool, bool)> {
    suite(
        "flips",
        |lp| {
            let of = |o: Rc<Object>| {
                let b = o.box_.borrow().clone().filter(|_| boxed(&o))?;
                Some((lp.target(&o), (b.flip_h, b.flip_v)))
            };
            lp.placeable().into_iter().filter_map(of).collect()
        },
        |v| format!("{v:?}"),
        |t, v| set_op(&t.addr, |s| (s.flip_h, s.flip_v) = (Some(v.0), Some(v.1))),
        |_, _, cur| (!cur.0, cur.1),
    )
}

/// end_of splits a target's address into the shape, its end ("from" or
/// "to") and the glue it may vary to.
fn end_of(addr: &str) -> (&str, &str, &str) {
    let (shape, rest) = addr.split_once('#').expect("an end's address");
    let (end, alt) = rest.split_once('|').unwrap_or((rest, ""));
    (shape, end, alt)
}

/// ends_suite: object.set from or to, one target per connector end, free
/// or glued. A glued end sent back as read shows it keeps its glue; a
/// varied one is freed, so its Connect row goes: the connector owns the
/// Connects container.
pub(crate) fn ends_suite() -> LawSuite<[f64; 2]> {
    let read = |lp: &LawPage| {
        let mut out = Vec::new();
        for o in lp
            .placeable()
            .iter()
            .filter(|o| o.kind == vsdx_model::CONNECTOR)
        {
            for (name, end) in [("from", &o.from), ("to", &o.to)] {
                out.extend(
                    end.borrow()
                        .as_ref()
                        .map(|p| (lp.at(&format!("{}#{name}", o.id)), [p.x, p.y])),
                );
            }
        }
        out
    };
    let set = |t: &Target, v: &[f64; 2]| {
        let (shape, end, _) = end_of(&t.addr);
        set_op(shape, |s| {
            *(if end == "from" {
                &mut s.from
            } else {
                &mut s.to
            }) = Some(v.to_vec())
        })
    };
    let mut s = suite(
        "ends",
        read,
        |v: &[f64; 2]| v.map(format_num).join(" "),
        set,
        |_, _, cur| [cur[0] + 10.0, cur[1]],
    );
    s.units = Rc::new(GlueUnits);
    s.owns = Box::new(owns_glue);
    s
}

/// glue_suite: object.set from_glue or to_glue, varied to "none" for a
/// glued end and to a connection point on the page (in the target's
/// address) for a free one. A glued end is a target only when its end cell
/// stores the glue formula, so that writing the glue back is an identity;
/// a dangling glue has no shape to set back to.
pub(crate) fn glue_suite() -> LawSuite<String> {
    let read = |lp: &LawPage| {
        let mut out = Vec::new();
        if lp.scaled {
            return out;
        }
        let site = |o: &Rc<Object>| {
            Some(format!(
                "s{}:{}",
                shape_id_of(&o.id),
                o.sites.borrow().first().filter(|_| boxed(o))?.n
            ))
        };
        let alt = lp.objects().iter().find_map(site).unwrap_or_default();
        for o in lp
            .objects()
            .iter()
            .filter(|o| o.kind == vsdx_model::CONNECTOR)
        {
            for (name, glue, cell) in [("from", &o.from_glue, "BeginX"), ("to", &o.to_glue, "EndX")]
            {
                let glue = glue.borrow().clone();
                let formula = o.cells.iter().any(|c| c.key == cell && !c.f.is_empty());
                let ok = if glue.is_empty() {
                    !alt.is_empty()
                } else {
                    !glue.starts_with('#') && formula
                };
                if ok {
                    out.push((lp.at(&format!("{}#{name}|{alt}", o.id)), glue));
                }
            }
        }
        out
    };
    let shown = |v: &String| {
        if v.is_empty() {
            "none".to_string()
        } else {
            v.clone()
        }
    };
    let set = move |t: &Target, v: &String| {
        let (shape, end, _) = end_of(&t.addr);
        set_op(shape, |s| {
            *(if end == "from" {
                &mut s.from_glue
            } else {
                &mut s.to_glue
            }) = Some(shown(v))
        })
    };
    let vary = |_: &mut _, t: &Target, cur: &String| {
        if cur.is_empty() {
            end_of(&t.addr).2.to_string()
        } else {
            "none".into()
        }
    };
    let mut s = suite("glue", read, shown, set, vary);
    s.units = Rc::new(GlueUnits);
    s.owns = Box::new(owns_glue);
    s
}

/// line_end is a line end as a plan gives it, "none" when there is none.
fn line_end(e: Option<&vsdx_model::LineEnd>) -> Rc<LineEndSpec> {
    Rc::new(match e {
        None => LineEndSpec {
            arrow: "none".into(),
            size: None,
        },
        Some(e) => LineEndSpec {
            arrow: e.arrow.clone(),
            size: e.has_size.then_some(e.size),
        },
    })
}

/// other_arrow is end with a built-in arrow it does not have, as read
/// names it.
fn other_arrow(rng: &mut gostd::rand::Rand, end: &LineEndSpec) -> Rc<LineEndSpec> {
    let stored = vsdx_vsd::arrow_stored(&end.arrow);
    loop {
        let ix = (1 + rng.int_n(vsdx_vsd::ARROW_MAX)).to_string();
        if Some(&ix) != stored.as_ref() {
            let arrow = vsdx_vsd::ARROW_NAMES
                .get(&*ix)
                .map_or(ix.clone(), |n| n.to_string());
            return Rc::new(LineEndSpec {
                arrow,
                size: end.size,
            });
        }
    }
}

/// line_ends_suite: object.set line.begin and line.end of every connector
/// whose line is not "none" and whose ends read derives.
pub(crate) fn line_ends_suite() -> LawSuite<[Rc<LineEndSpec>; 2]> {
    let read = |lp: &LawPage| {
        let of = |o: Rc<Object>| {
            let line = o.line.borrow().clone();
            let omitted = o
                .omitted
                .borrow()
                .iter()
                .any(|om| om.prop.starts_with("line.begin") || om.prop.starts_with("line.end"));
            if o.kind != vsdx_model::CONNECTOR || omitted || line.as_ref().is_some_and(|l| l.none) {
                return None;
            }
            let ends = match line {
                None => [line_end(None), line_end(None)],
                Some(l) => [
                    line_end(l.begin.borrow().as_deref()),
                    line_end(l.end.borrow().as_deref()),
                ],
            };
            Some((lp.target(&o), ends))
        };
        lp.objects().into_iter().filter_map(of).collect()
    };
    let show = |v: &[Rc<LineEndSpec>; 2]| {
        v.each_ref()
            .map(|e| format!("{}/{}", e.arrow, e.size.map(format_num).unwrap_or_default()))
            .join(" ")
    };
    let set = |t: &Target, v: &[Rc<LineEndSpec>; 2]| {
        let [begin, end] = v.clone().map(Some);
        set_op(&t.addr, |s| {
            s.line = Some(LineSpec {
                begin,
                end,
                ..Default::default()
            })
        })
    };
    suite("line-ends", read, show, set, |rng, _, cur| {
        cur.each_ref().map(|e| other_arrow(rng, e))
    })
}

#[test]
fn line_ends_that_are_stored() {
    let geometry = "<Cell N='EndY' V='9'/><Cell N='ObjType' V='2'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2' F='Width'/>";
    let arrows = "<Cell N='ObjType' V='2'/><Cell N='BeginArrow' V='13'/><Cell N='EndArrow' V='5'/><Cell N='EndArrowSize' V='3'/>";
    let d = patched(
        "v5-glue",
        &[(
            "visio/pages/page1.xml",
            geometry,
            &geometry.replace("<Cell N='ObjType' V='2'/>", arrows),
        )],
    );
    exercised(line_ends_suite().check(&d.path, 32));
}
