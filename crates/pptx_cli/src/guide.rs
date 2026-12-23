//! How to work with a PowerPoint deck: the part of `pptx help` below the
//! commands.
use cli::{Example, Guide};

/// The guide of pptx.
pub(crate) const GUIDE: Guide = Guide {
    when: "Read, edit and create PowerPoint decks (.pptx): text, shapes, connectors, pictures, tables, speaker notes, and adding, copying, ordering or removing slides. Use it whenever a PowerPoint file is to be read or changed.",
    addresses: "Addresses are the ids read shows: slide3 (a slide), slide3/s17 (an object on
it), slide3/s17/row:2/cell:1 (a table's cell). read alone lists the slides;
read --slide slide3 shows the objects of one. slide3 is a slide's name, not
its place: it stays when slides are moved.",
    plan: "",
    tasks: &[
        ("change words", &["text.replace"]),
        ("new text in a shape or a cell", &["text.set"]),
        ("fill, outline, size, rotation", &["object.set"]),
        ("move something", &["object.move"]),
        ("a new shape, arrow or picture", &["object.add"]),
        ("join two shapes with a connector", &["object.add"]),
        ("copy, remove", &["object.duplicate", "object.delete"]),
        ("bring to front, send to back", &["object.reorder"]),
        ("group, ungroup", &["group.create", "group.ungroup"]),
        (
            "a table's rows and columns",
            &["row.insert", "row.delete", "column.insert", "column.delete"],
        ),
        (
            "add, copy, move, remove a slide",
            &[
                "slide.add",
                "slide.duplicate",
                "slide.reorder",
                "slide.delete",
            ],
        ),
        ("speaker notes", &["slide.set_speaker_notes"]),
        ("look at the slide", &["render"]),
        ("a new deck", &["create"]),
    ],
    examples: &[
        Example {
            title: "change a shape's text and colours, and move another",
            commands: &[
                "read in.pptx --slide slide1",
                "apply in.pptx plan.json -o out.pptx",
            ],
            plan: r##"
{"ops": [
  {"op": "text.replace", "at": "slide1/s4", "select": "Gateway", "with": "Entry"},
  {"op": "object.set", "at": "slide1/s4", "fill": {"scheme": "accent2"},
   "line": {"w": 2, "color": {"hex": "#1F3864"}}},
  {"op": "object.move", "at": "slide1/s7", "dx": 40, "dy": -20}
]}"##,
        },
        Example {
            title: "two boxes, and an arrow that stays with them",
            commands: &[
                "apply in.pptx plan.json -o out.pptx",
                "render out.pptx --slide slide1 -o slide1.png",
            ],
            plan: r#"
{"ops": [
  {"op": "object.add", "at": "slide1", "as": "a", "kind": "shape", "name": "Order",
   "geom": "rect", "box": [90, 420, 120, 48], "html": "<p>Order</p>",
   "fill": {"scheme": "accent1"}},
  {"op": "object.add", "at": "slide1", "as": "b", "kind": "shape", "name": "Ship",
   "geom": "rect", "box": [300, 420, 120, 48], "html": "<p>Ship</p>",
   "fill": {"scheme": "accent1"}},
  {"op": "object.add", "at": "slide1", "kind": "connector", "name": "Order to Ship",
   "geom": "straightConnector1", "from": [210, 444], "to": [300, 444],
   "from_glue": "$a:3", "to_glue": "$b:1", "line": {"w": 1.5, "tail": "triangle"}}
]}"#,
        },
        Example {
            title: "a new deck: a title slide, and a slide with bullets",
            commands: &[
                "create plan.json -o out.pptx",
                "render out.pptx --slide slide2 -o slide2.png",
            ],
            plan: r#"
{"ops": [
  {"op": "slide.add", "layout": "slideLayout1", "as": "t"},
  {"op": "text.set", "at": "$t/s2", "html": "<p>Quarterly report</p>"},
  {"op": "slide.add", "layout": "slideLayout2", "as": "b"},
  {"op": "text.set", "at": "$b/s2", "html": "<p>Results</p>"},
  {"op": "text.set", "at": "$b/s3", "html": "<p>Sales rose</p><p>Costs fell</p>"}
]}"#,
        },
    ],
    mistakes: &[
        "Lengths are points from the slide's top left corner, y down; box is\n[x, y, width, height]. The size read shows is the slide's: something\nplaced outside it is not reported.",
        "A colour is an object, {\"hex\": \"#FF0000\"} or {\"scheme\": \"accent1\"};\nthe scheme's colours follow the deck's theme.",
        "A rectangle's glue sites are 0 top, 1 left, 2 bottom, 3 right. A new\nconnector also takes from and to, the points of those sites; the\narrowhead at its end is tail.",
        "Every <li> names its bullet: <ul><li data-char=\"•\">. A deeper level is\ndata-level=\"2\" on the <li>, not a list in a list.",
        "text.set replaces the whole text and its formatting; text.replace keeps\nthe formatting.",
    ],
};
