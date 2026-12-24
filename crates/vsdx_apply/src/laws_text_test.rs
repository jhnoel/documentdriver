//! The law suites of an object's text, text block, shape data and
//! hyperlinks.
use crate::laws_test::*;
use crate::testdrawing::{fixture, patched};
use geom::{GeomBox, format_num, norm_deg};
use gostd::json::Value;
use laws::Target;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_model::Object;
use vsdx_ops::{ClearColorSpec, HyperlinkSpec, PropSetSpec, TextBlockSpec, TextSetSpec};

/// text_suite: text.set with the html read shows.
pub(crate) fn text_suite() -> LawSuite<String> {
    suite(
        "text",
        |lp| {
            lp.objects()
                .iter()
                .filter(|o| o.has_text.get() && writable(o))
                .map(|o| (lp.target(o), o.html.borrow().clone()))
                .collect()
        },
        String::clone,
        |t, v| {
            Rc::new(TextSetSpec {
                at: t.addr.clone(),
                html: v.clone(),
                ..Default::default()
            })
        },
        |rng, _, _| format!("<p>Law {}</p>", rng.int_n(10000)),
    )
}

/// BlockValue is a text block as a plan gives it, and the object's own
/// box, from which a block is placed on an object that has none.
#[derive(Clone)]
pub(crate) struct BlockValue {
    block: TextBlockSpec,
    shape: Option<GeomBox>,
}

/// block_of is the text block of o as a plan gives it.
fn block_of(o: &Object) -> Option<BlockValue> {
    let tb = o.text_block.borrow().clone().filter(|_| writable(o))?;
    let mut block = TextBlockSpec::default();
    if tb.has_v_align {
        block.v_align = tb.v_align.clone();
    }
    if tb.has_margins {
        let [left, top, right, bottom] = tb.margins.map(Some);
        block.insets = Some(cli::Sides {
            left,
            top,
            right,
            bottom,
        });
    }
    if tb.has_box.get() {
        let b = tb.box_.get();
        (block.box_, block.angle) = (vec![b.x, b.y, b.w, b.h], Some(b.rot));
    }
    if tb.has_bg {
        block.background = Some(Rc::new(ClearColorSpec {
            none: tb.bg_none,
            hex: tb.bg_hex.clone(),
            transparency: Some(tb.bg_trans),
        }));
    }
    Some(BlockValue {
        block,
        shape: o.box_.borrow().as_deref().copied(),
    })
}

/// text_block_suite: object.set text_block, one target per object with
/// text, its effective (inherited included) values.
pub(crate) fn text_block_suite() -> LawSuite<BlockValue> {
    let show = |v: &BlockValue| {
        let b = &v.block;
        let mut s = format!("{} {:?}", b.v_align, b.insets);
        if let Some(angle) = b.angle {
            s += &format!(
                " box {} at {}",
                b.box_
                    .iter()
                    .map(|x| format_num(*x))
                    .collect::<Vec<_>>()
                    .join(" "),
                format_num(norm_deg(angle))
            );
        }
        match b.background.as_deref() {
            None => s,
            Some(bg) if bg.none => s + " bg none",
            Some(bg) => format!("{s} bg {} {:?}%", bg.hex, bg.transparency),
        }
    };
    let vary = |rng: &mut gostd::rand::Rand, _: &Target, cur: &BlockValue| {
        let now = &cur.block;
        let next = match &*now.v_align {
            "top" => "middle",
            "middle" => "bottom",
            _ => "top",
        };
        let m = rng.int_n(20) as f64;
        let mut block = TextBlockSpec {
            v_align: next.into(),
            insets: Some(cli::Sides {
                left: Some(m),
                top: Some(m + 1.0),
                right: Some(m + 2.0),
                bottom: Some(m + 3.0),
            }),
            ..Default::default()
        };
        if let Some(angle) = now.angle {
            // Move the block 6 pt right and turn it 15 degrees.
            block.box_ = now.box_.clone();
            block.box_[0] += 6.0;
            block.angle = Some(norm_deg(angle + 15.0));
        } else if let Some(b) = cur.shape.filter(|b| b.w > 1.0 && b.h > 1.0) {
            // Over the shape's top edge, half its height, as a title.
            block.box_ = vec![b.x, b.y - b.h / 4.0, b.w, b.h / 2.0];
            block.angle = Some(b.rot);
        }
        let filled = now.background.as_ref().is_some_and(|bg| !bg.none);
        block.background = Some(Rc::new(match filled {
            true => ClearColorSpec {
                none: true,
                transparency: Some(0.0),
                ..Default::default()
            },
            false => ClearColorSpec {
                hex: "#FFFF00".into(),
                transparency: Some(25.0),
                none: false,
            },
        }));
        BlockValue {
            block,
            shape: cur.shape,
        }
    };
    suite(
        "text_block",
        |lp| {
            lp.objects()
                .iter()
                .filter_map(|o| Some((lp.target(o), block_of(o)?)))
                .collect()
        },
        show,
        |t, v| set_op(&t.addr, |s| s.text_block = Some(v.block.clone())),
        vary,
    )
}

/// PropValue is one shape data value with its type.
#[derive(Clone)]
pub(crate) struct PropValue {
    kind: String,
    value: Value,
}

/// prop_suite: prop.set, one target per row, varied by type. A data-linked
/// row is not a target: setting it back is refused.
pub(crate) fn prop_suite() -> LawSuite<PropValue> {
    let read = |lp: &LawPage| {
        let mut out = Vec::new();
        for o in lp.objects().iter().filter(|o| writable(o)) {
            for p in o
                .props
                .borrow()
                .iter()
                .filter(|p| !p.linked && p.value != Value::Null)
            {
                let ok = match &*p.type_ {
                    "number" | "currency" => matches!(p.value, Value::Float(_)),
                    "boolean" => matches!(p.value, Value::Bool(_)),
                    "date" => matches!(p.value, Value::Object(_)),
                    _ => true,
                };
                if ok {
                    out.push((
                        lp.at(&p.id),
                        PropValue {
                            kind: p.type_.clone(),
                            value: p.value.clone(),
                        },
                    ));
                }
            }
        }
        out
    };
    let vary = |_: &mut _, _: &Target, cur: &PropValue| {
        let value = match &cur.value {
            Value::Float(f) => Value::Float(f + 1.5),
            Value::Bool(b) => Value::Bool(!b),
            Value::Object(m) => {
                let date = match m.get("date") {
                    Some(Value::String(s)) if s.len() >= 4 => format!(
                        "{}{}",
                        if s.starts_with("2025") { 2026 } else { 2025 },
                        &s[4..]
                    ),
                    _ => "2025-01-01T00:00:00".into(),
                };
                Value::Object(BTreeMap::from([("date".into(), Value::String(date))]))
            }
            Value::String(s) if !s.is_empty() => Value::String(format!("{s} law")),
            _ => Value::String("law".into()),
        };
        PropValue {
            kind: cur.kind.clone(),
            value,
        }
    };
    suite(
        "prop",
        read,
        |v: &PropValue| format!("{}={:?}", v.kind, v.value),
        |t, v| {
            Rc::new(PropSetSpec {
                at: t.addr.clone(),
                value: v.value.clone(),
            })
        },
        vary,
    )
}

/// links_of are the hyperlinks of o in the plan's form, None when read
/// leaves a cell of one out: that has no identity write.
fn links_of(o: &Object) -> Option<Vec<HyperlinkSpec>> {
    let links = o.hyperlinks.borrow().clone().unwrap_or_default();
    let spec = |h: vsdx_inherit::Hyperlink| {
        h.bad.is_empty().then_some(HyperlinkSpec {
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
        })
    };
    links.into_iter().map(spec).collect()
}

/// hyperlinks_suite: object.set hyperlinks, varied by changing the first
/// row's address or, on a shape with none, adding a row. An instance whose
/// master has hyperlinks refuses a varied list.
pub(crate) fn hyperlinks_suite() -> LawSuite<Vec<HyperlinkSpec>> {
    let vary = |rng: &mut gostd::rand::Rand, _: &Target, cur: &Vec<HyperlinkSpec>| {
        let mut address = format!("https://example.com/law/{}", rng.int_n(10000));
        let mut out = cur.clone();
        match out.first_mut() {
            None => out.push(HyperlinkSpec {
                name: "Row_1".into(),
                address,
                description: "law".into(),
                ..Default::default()
            }),
            Some(link) => {
                if link.address == address {
                    address += "/2";
                }
                link.address = address;
            }
        }
        out
    };
    suite(
        "hyperlinks",
        |lp| {
            let linkable = |o: &&Rc<Object>| writable(o) || o.kind == vsdx_model::PICTURE;
            lp.objects()
                .iter()
                .filter(linkable)
                .filter_map(|o| Some((lp.target(o), links_of(o)?)))
                .collect()
        },
        |v: &Vec<HyperlinkSpec>| format!("{v:?}"),
        |t, v| set_op(&t.addr, |s| s.hyperlinks = Some(v.clone())),
        vary,
    )
}

#[test]
fn hyperlinks_that_are_stored() {
    let section = |address: &str, before: &str| {
        let cells = [
            ("Description", "Docs"),
            ("Address", address),
            ("SubAddress", "Page-2"),
            ("ExtraInfo", ""),
            ("Frame", ""),
            ("SortKey", ""),
            ("NewWindow", "1"),
            ("Default", "0"),
            ("Invisible", "0"),
        ];
        let cells: String = cells
            .iter()
            .map(|(n, v)| format!("<Cell N='{n}' V='{v}'/>"))
            .collect();
        format!("<Section N='Hyperlink'><Row N='Row_1'>{cells}</Row></Section>{before}")
    };
    let (chars, props) = ("<Section N='Character'>", "<Section N='Property'>");
    let local = patched(
        "v1-minimal",
        &[(
            "visio/pages/page1.xml",
            chars,
            &section("https://example.com/v1", chars),
        )],
    );
    exercised(hyperlinks_suite().check(&local.path, 27));
    // The instances inherit the master's list, and refuse another.
    let inherited = patched(
        "v2-master",
        &[(
            "visio/masters/master1.xml",
            props,
            &section("https://example.com/v2", props),
        )],
    );
    let r = hyperlinks_suite().check(&inherited.path, 28);
    assert!(r.inverse_refused > 0, "{r:?}");
    // So for a master's link without a name, which an instance's own does
    // not override.
    let unnamed = |id: &str| section(id, props).replace("<Row N='Row_1'>", "<Row>");
    let master = unnamed("https://example.com/m");
    let own = section("https://example.com/i", "</Shape>").replace("<Row N='Row_1'>", "<Row>");
    let both = patched(
        "v2-master",
        &[
            ("visio/masters/master1.xml", props, &master),
            ("visio/pages/page1.xml", "</Shape>", &own),
        ],
    );
    let r = hyperlinks_suite().check(&both.path, 29);
    assert!(r.inverse_refused > 0, "{r:?}");
    let page = crate::numbers_test::read_page(&std::fs::read(&both.path).unwrap());
    for want in [
        r#"{"name":"Row_1","address":"https://example.com/m""#,
        r#"{"name":"Row_2","address":"https://example.com/i""#,
    ] {
        assert!(page.contains(want), "{want}: {page}");
    }
}

/// A shape's input is parsed once, however often it is asked for.
#[test]
fn an_input_shape_is_parsed_once() {
    let d = fixture("v1-minimal");
    let (tx, ws) = crate::begin(&d.path, &crate::Options::default()).unwrap();
    let input = || ws.input_shape("page0/s1").unwrap().unwrap();
    assert!(input() == input());
    tx.rollback();
}
