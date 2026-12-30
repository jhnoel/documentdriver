//! How to work with a Visio drawing: the part of `vsdx help` below the
//! commands.
use cli::{Example, Guide};

/// The guide of vsdx.
pub(crate) const GUIDE: Guide = Guide {
    when: "Read, edit and create Visio drawings (.vsdx): shapes, text, connectors, shape data, pages, groups and layers. Use it whenever a Visio file is to be read or changed.",
    reading: "",
    addresses: "Addresses are the ids read shows: page0 (a page), page0/s5 (a shape on it),
page0/s5/prop:Cost (a shape's data). read alone lists the pages and the
masters; read --page page0 shows the shapes and connections of one.",
    plan: "",
    tasks: &[
        ("change words", &["text.replace"]),
        ("new text in a shape", &["text.set"]),
        ("fill, line, size, rotation", &["object.set"]),
        ("move something", &["object.move"]),
        ("a new shape, connector or picture", &["object.add"]),
        (
            "connect or reconnect two shapes",
            &["object.add", "object.set"],
        ),
        ("copy, remove", &["object.duplicate", "object.delete"]),
        ("shape data", &["prop.add", "prop.set", "prop.delete"]),
        ("bring to front, send to back", &["object.reorder"]),
        ("group, ungroup", &["object.group", "object.ungroup"]),
        (
            "add, rename, remove a page",
            &["page.add", "page.rename", "page.delete"],
        ),
        ("page size, landscape, layers", &["page.set"]),
        ("look at the page", &["render"]),
        ("a new drawing", &["create"]),
    ],
    common: &[],
    calls: &[],
    examples: &[
        Example {
            title: "a new drawing: two boxes, and an arrow that stays with them",
            commands: &[
                "create plan.json -o out.vsdx",
                "render out.vsdx --page page0 -o page0.png",
            ],
            plan: r##"
{"ops": [
  {"op": "object.add", "at": "page0", "as": "a", "geom": "rect",
   "box": [72, 72, 120, 48], "html": "<p>Order</p>", "fill": "#DDEBF7"},
  {"op": "object.add", "at": "page0", "as": "b", "geom": "rect",
   "box": [288, 72, 120, 48], "html": "<p>Ship</p>"},
  {"op": "object.add", "at": "page0", "kind": "connector",
   "from": [192, 96], "to": [288, 96], "from_glue": "$a:2", "to_glue": "$b:4",
   "line": {"end": "triangle"}}
]}"##,
            html: false,
        },
        Example {
            title: "change a shape's text and fill, and move another",
            commands: &[
                "read in.vsdx --page page0",
                "apply in.vsdx plan.json -o out.vsdx",
            ],
            plan: r##"
{"ops": [
  {"op": "text.replace", "at": "page0/s1", "select": "Order", "with": "New order"},
  {"op": "object.set", "at": "page0/s1", "fill": "#E2EFDA"},
  {"op": "object.move", "at": "page0/s2", "dx": 36}
]}"##,
            html: false,
        },
    ],
    mistakes: &[
        "Lengths are points from the page's top left corner, y down; box is\n[x, y, width, height].",
        "kind is for a connector or a picture; a shape has geom (rect, ellipse,\npolyline, curve) or master instead.",
        "Glue counts connection points from 1: a new rect has 1 top, 2 right,\n3 bottom, 4 left. A new connector takes from_glue and to_glue, or from\nand to, the points themselves, or one of each.",
        "The arrowhead at a connector's end is line.end, the one at its start\nline.begin.",
        "A new drawing holds no masters; to use some, start from a file that has\nthem.",
    ],
};
