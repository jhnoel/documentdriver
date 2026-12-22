//! The codecs on the diagram fixture deck, and the byte builders alone.
use std::collections::BTreeMap;
use std::path::{Path as FsPath, PathBuf};
use std::rc::Rc;

use pptx_derive::{PicFill, StoredXfrm, Xfrm};
use pptx_ops_edit::{self as edit, Handle, Workspace};

use crate::*;

const SLIDE1: &str = "/ppt/slides/slide1.xml";
const P: f64 = 12700.0;

const DIAGRAM_IDS: [&str; 22] = [
    "10", "11", "12", "13", "14", "20", "21", "22", "23", "24", "25", "26", "30", "31", "40",
    "40~2", "50", "51", "60", "61", "70", "71",
];

/// walk collects the files under dir by their name relative to root.
fn walk(dir: &FsPath, root: &FsPath, out: &mut BTreeMap<String, PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            walk(&path, root, out);
        } else {
            out.insert(
                path.strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
                path,
            );
        }
    }
}

/// diagram opens the diagram fixture deck over the minimal one.
fn diagram() -> (Rc<opc::Package>, Rc<Workspace>) {
    let decks = FsPath::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/decks");
    let mut files = BTreeMap::new();
    for name in ["minimal", "diagram"] {
        walk(&decks.join(name), &decks.join(name), &mut files);
    }
    let mut zip = gostd::zip::Writer::new(Vec::new());
    let mut add = |name: &str, data: &[u8]| {
        zip.create(name).unwrap();
        std::io::Write::write_all(&mut zip, data).unwrap();
    };
    for (name, path) in &files {
        add(name, &std::fs::read(path).unwrap());
    }
    add("ppt/media/image1.png", b"png");
    zip.close().unwrap();
    let p = opc::open_bytes(&zip.into_inner(), Default::default()).unwrap();
    let w = edit::new(&p);
    (p, w)
}

fn handle(w: &Rc<Workspace>, id: &str) -> Rc<Handle> {
    w.target(&w.resolve(&format!("slide1#{id}")).unwrap())
        .unwrap()
}

fn pt() -> Units {
    Units(PT.into())
}

/// at_pt is a box given in points.
fn at_pt(x: f64, y: f64, w: f64, h: f64) -> Xfrm {
    Xfrm {
        x: x * P,
        y: y * P,
        w: w * P,
        h: h * P,
        ..Default::default()
    }
}

#[test]
fn identity_write_touches_nothing() {
    let (p, w) = diagram();
    let c = transform(&pt());
    for id in DIAGRAM_IDS.into_iter().chain(["2", "3"]) {
        let h = handle(&w, id);
        let Some(mut shown) = (c.read)(&h, 0).get() else {
            continue;
        };
        // The value shown, written back in the shown units (rounded to
        // 0.01 pt, so up to 63 EMU away), is a no-op.
        for v in [&mut shown.x, &mut shown.y, &mut shown.w, &mut shown.h] {
            *v = (*v / P * 100.0 + 0.5).trunc() / 100.0 * P;
        }
        set(&h, &c, &shown).unwrap_or_else(|err| panic!("s{id}: {err}"));
    }
    assert_eq!(p.changed_parts().unwrap(), Vec::<String>::new());
}

#[test]
fn set_reads_back() {
    for (id, want) in [
        ("10", at_pt(72.0, 36.0, 100.0, 50.0)),
        (
            "10",
            Xfrm {
                rot: 33.33,
                flip_h: true,
                ..at_pt(72.0, 36.0, 100.0, 50.0)
            },
        ),
        (
            "21",
            Xfrm {
                rot: 12.5,
                ..at_pt(500.0, 300.0, 40.0, 20.0)
            },
        ), // under a flipped, scaled group
        (
            "26",
            Xfrm {
                flip_v: true,
                ..at_pt(100.0, 300.0, 40.0, 20.0)
            },
        ), // under a rotated group
        ("30", at_pt(700.0, 50.0, 30.0, 30.0)), // both mc branches
        (
            "20",
            Xfrm {
                flip_h: true,
                ..at_pt(400.0, 250.0, 300.0, 100.0)
            },
        ),
    ] {
        let (p, w) = diagram();
        let c = transform(&pt());
        let h = handle(&w, id);
        set(&h, &c, &want).unwrap_or_else(|err| panic!("s{id}: {err}"));
        for i in 0..h.branches() {
            assert_eq!(
                (c.show)(&(c.read)(&h, i).get().unwrap()),
                (c.show)(&want),
                "s{id} branch {i}"
            );
        }
        w.verify().unwrap();
        assert_eq!(p.changed_parts().unwrap(), [SLIDE1], "s{id}");
    }
}

#[test]
fn set_inexpressible_fails() {
    let (_, w) = diagram();
    // Make group s20 scale its children non-uniformly (1 x 0.5).
    w.raw_set_attr(SLIDE1, "//p:cNvPr[@id='20']", "name", "x")
        .unwrap();
    w.raw_set_attr(
        SLIDE1,
        "/p:sld/p:cSld/p:spTree/p:grpSp[1]/p:grpSpPr/a:xfrm/a:chExt",
        "cx",
        "2540000",
    )
    .unwrap();
    let c = transform(&pt());
    let h = handle(&w, "21");
    let mut cur = (c.read)(&h, 0).get().unwrap();
    let before = h.elem(0).bytes();
    cur.rot = 30.0; // a rotated box under a non-uniform scale is a skew
    assert!(set(&h, &c, &cur).unwrap_err().is(&err_inexpressible()));
    assert_eq!(before, h.elem(0).bytes());
}

#[test]
fn move_and_back_is_byte_identical() {
    let (p, w) = diagram();
    let c = transform(&pt());
    for id in ["10", "21", "26", "30", "20", "13"] {
        let h = handle(&w, id);
        move_(&h, &c, 12.5 * P, -3.0 * P).unwrap_or_else(|err| panic!("s{id}: {err}"));
        move_(&h, &c, -12.5 * P, 3.0 * P).unwrap_or_else(|err| panic!("s{id} back: {err}"));
    }
    let part = p.part(SLIDE1).unwrap();
    assert!(part.bytes().unwrap() == part.original().unwrap());
}

#[test]
fn placeholder_without_transform() {
    let (_, w) = diagram();
    let c = transform(&pt());
    let h = handle(&w, "2");
    let mut cur = (c.read)(&h, 0).get().unwrap();
    cur.x += P;
    set(&h, &c, &cur).unwrap();
    let got = (c.read)(&h, 0);
    assert_eq!((c.show)(&got.get().unwrap()), (c.show)(&cur));
    assert_eq!(got.origin(), pptx_derive::FROM_SLIDE);
    w.verify().unwrap();
    // The transform is inserted first in p:spPr, as the schema orders it.
    let first = h.find_in(0, &PATH_SP_PR).unwrap().elements()[0];
    assert_eq!(
        (first.name().to_string().as_str(), first.elements().len()),
        ("a:xfrm", 2)
    );
    // Moving the other placeholder inserts its transform too, moved.
    let h3 = handle(&w, "3");
    let before = (c.read)(&h3, 0).get().unwrap();
    move_(&h3, &c, 0.0, -6.0 * P).unwrap();
    let after = (c.read)(&h3, 0).get().unwrap();
    assert_eq!((after.x, after.y), (before.x, before.y - 6.0 * P));
}

/// build_path_case checks the rows of testdata/build_path.txt whose
/// previous path is prev: the bytes the Go BuildPath writes, one row per
/// previous path, commands and frame.
fn build_path_case(prev: usize, node: Option<ooxml_tree::Node>) {
    let ds = [
        "M 0 0 L 12700 6350 Z",
        "M 0 0 L 12700.5 6350 Z",
        "",
        "M 1 2 C 3 4 5 6 7 8 Q 9 10 11 12",
        "M 0 0 L 1e300 0",
    ];
    let frames = [
        (12700.0, 6350.0, 1.0, 1.0),
        (0.0, 6350.0, 1.0, 1.0),
        (25400.0, 6350.0, 0.5, 2.0),
    ];
    let units = Units([PT, EMU][prev % 2].into());
    let mut n = 0;
    for row in include_str!("../testdata/build_path.txt").lines() {
        let (key, want) = row.split_once('|').unwrap();
        let key: Vec<usize> = key.split(' ').map(|k| k.parse().unwrap()).collect();
        if key[0] != prev {
            continue;
        }
        n += 1;
        let cmds = if ds[key[1]].is_empty() {
            vec![]
        } else {
            pptx_derive::parse_path(ds[key[1]]).unwrap()
        };
        let (w, h, kx, ky) = frames[key[2]];
        let odd = (key[1] + key[2]) % 2 == 1;
        let item = PathItem {
            cmds,
            fill: if odd { "none".into() } else { String::new() },
            no_stroke: odd,
        };
        let got = match build_path(node, ["a", ""][prev / 3], &item, w, h, kx, ky, &units) {
            Ok(b) => String::from_utf8(b).unwrap(),
            Err(err) => format!("ERR {err}"),
        };
        assert_eq!(got, want, "{key:?}");
    }
    assert_eq!(n, 15);
}

#[test]
fn build_new_path() {
    build_path_case(0, None);
}

#[test]
fn build_path_over_previous() {
    for (k, prev) in [
        r#"<a:path w="100" h="50" fill="none" extrusionOk="0"><a:moveTo ><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y=" 50"/></a:lnTo><a:close></a:close></a:path >"#,
        r#"<a:path w="7" h="7" stroke="false" foo="a&amp;&quot;b"/>"#,
        r#"<a:path/>"#,
        r#"<a:path w="gd" h="50"><a:moveTo><a:pt x="0" y="0"/></a:moveTo></a:path>"#,
        r#"<a:path w="0" h="0" stroke="1" fill="norm"><a:moveTo><a:pt x="0" y="0"/></a:moveTo></a:path>"#,
    ]
    .into_iter()
    .enumerate()
    {
        let xml = format!(r#"<a:pathLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{prev}</a:pathLst>"#);
        let doc = ooxml_tree::parse(xml.as_bytes()).unwrap();
        build_path_case(k + 1, Some(doc.root().unwrap().elements()[0]));
    }
}

#[test]
fn shown_forms() {
    assert_eq!(show_glue(None), "none");
    let mut g = GlueEnd {
        raw_id: "17".into(),
        site: 3,
        short: String::new(),
    };
    assert_eq!(show_glue(Some(&g)), "#17:3");
    g.short = "s12".into();
    assert_eq!(show_glue(Some(&g)), "s12:3");
    assert_eq!(
        (pt().length(6350.0), Units(EMU.into()).length(6350.0)),
        ("0.5".into(), "6350".into())
    );
    assert_eq!(
        (pt().to_emu(2.0), Units(EMU.into()).to_emu(2.0)),
        (25400.0, 2.0)
    );
    assert_eq!(
        (show_rot(359.9999), show_rot(12.5)),
        ("0".into(), "12.5".into())
    );
    assert_eq!(
        show_pic_fill(&PicFill {
            fit: "stretch".into(),
            ..Default::default()
        }),
        "crop=none fit=stretch fillRect=none"
    );
    assert_eq!(esc_attr(r#"a&<>"'"#), "a&amp;&lt;>&quot;'");
}

#[test]
fn round_wraps_the_rotation() {
    let s = round(Xfrm {
        x: -0.5,
        rot: -90.0,
        ..Default::default()
    });
    assert_eq!((s.x.0, s.rot.0), (-1, 270 * 60000));
    assert_eq!(
        round(Xfrm {
            rot: 360.0,
            ..Default::default()
        }),
        StoredXfrm::default()
    );
}

#[test]
fn bounds_widen_to_whole_emu_and_turn_with_the_box() {
    assert!(bounds_of(&[]).is_err());
    let a = Xfrm {
        x: 0.5,
        y: 0.0,
        w: 10.2,
        h: 4.0,
        ..Default::default()
    };
    let b = Xfrm {
        x: 0.0,
        y: 0.0,
        w: 20.0,
        h: 10.0,
        rot: 90.0,
        ..Default::default()
    };
    assert_eq!(
        bounds_of(&[a]).unwrap(),
        Bounds {
            x0: 0,
            y0: 0,
            x1: 11,
            y1: 4
        }
    );
    assert_eq!(
        bounds_of(&[a, b]).unwrap(),
        Bounds {
            x0: 0,
            y0: -5,
            x1: 15,
            y1: 15
        }
    );
}
