---
name: pptx
description: "Read, edit and create PowerPoint decks (.pptx): text, shapes, connectors, pictures, tables, speaker notes, and adding, copying, ordering or removing slides. Use it whenever a PowerPoint file is to be read or changed. Uses the documentdriver program."
---

pptx reads and edits the objects on PowerPoint slides: shapes, connectors,
groups, pictures and their text, and creates new decks. It leaves everything it
did not target untouched.

usage: documentdriver pptx <command> [arguments]

commands:
  read     list the slides, or show one slide's objects
  find     list the shapes, table cells and speaker notes whose text contains the query
  apply    apply a plan of operations, all or nothing
  create   write a new deck, optionally with a plan applied
  xml      print the source XML of one object
  render   rasterise a slide to a PNG, with optional overlays
  help     help [<command>|addresses|aliases|errors|html|ops|plans|results|schema|values|<op>]...

How to work:
  1. documentdriver pptx read in.pptx
     shows the document and the address of everything in it.
  2. Write plan.json, the operations in order:
     {"ops": [...]}
     One plan can hold every change; an operation that makes something
     names it with "as", and later ones write $name for it.
  3. documentdriver pptx apply in.pptx plan.json --dry-run
     checks the plan and shows what it would change. An error names the
     field at fault (ops[2].at) and what it takes.
  4. documentdriver pptx apply in.pptx plan.json -o out.pptx
     writes the result. Without -o the document is replaced.
  5. The result's changed shows each thing as it is now, and hazards what is
     wrong with the document. Compare them with what was asked.

Addresses are the ids read shows: slide3 (a slide), slide3/s17 (an object on
it), slide3/s17/row:2/cell:1 (a table's cell). read alone lists the slides;
read --slide slide3 shows the objects of one. slide3 is a slide's name, not
its place: it stays when slides are moved.

What was asked, and what does it:
  change words                      text.replace
  new text in a shape or a cell     text.set
  fill, outline, size, rotation     object.set
  move something                    object.move
  a new shape, arrow or picture     object.add
  join two shapes with a connector  object.add
  copy, remove                      object.duplicate, object.delete
  bring to front, send to back      object.reorder
  group, ungroup                    group.create, group.ungroup
  a table's rows and columns        row.insert, row.delete, column.insert, column.delete
  add, copy, move, remove a slide   slide.add, slide.duplicate, slide.reorder, slide.delete
  speaker notes                     slide.set_speaker_notes
  look at the slide                 render
  a new deck                        create

Example: change a shape's text and colours, and move another
  documentdriver pptx read in.pptx --slide slide1
  documentdriver pptx apply in.pptx plan.json -o out.pptx
with this plan.json:
  {"ops": [
    {"op": "text.replace", "at": "slide1/s4", "select": "Gateway", "with": "Entry"},
    {"op": "object.set", "at": "slide1/s4", "fill": {"scheme": "accent2"},
     "line": {"w": 2, "color": {"hex": "#1F3864"}}},
    {"op": "object.move", "at": "slide1/s7", "dx": 40, "dy": -20}
  ]}

Example: two boxes, and an arrow that stays with them
  documentdriver pptx apply in.pptx plan.json -o out.pptx
  documentdriver pptx render out.pptx --slide slide1 -o slide1.png
with this plan.json:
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
  ]}

Example: a new deck: a title slide, and a slide with bullets
  documentdriver pptx create plan.json -o out.pptx
  documentdriver pptx render out.pptx --slide slide2 -o slide2.png
with this plan.json:
  {"ops": [
    {"op": "slide.add", "layout": "slideLayout1", "as": "t"},
    {"op": "text.set", "at": "$t/s2", "html": "<p>Quarterly report</p>"},
    {"op": "slide.add", "layout": "slideLayout2", "as": "b"},
    {"op": "text.set", "at": "$b/s2", "html": "<p>Results</p>"},
    {"op": "text.set", "at": "$b/s3", "html": "<p>Sales rose</p><p>Costs fell</p>"}
  ]}

Easily got wrong:
  - Lengths are points from the slide's top left corner, y down; box is
    [x, y, width, height]. The size read shows is the slide's: something
    placed outside it is not reported.
  - A colour is an object, {"hex": "#FF0000"} or {"scheme": "accent1"};
    the scheme's colours follow the deck's theme.
  - A rectangle's glue sites are 0 top, 1 left, 2 bottom, 3 right. A new
    connector also takes from and to, the points of those sites; the
    arrowhead at its end is tail.
  - Every <li> names its bullet: <ul><li data-char="•">. A deeper level is
    data-level="2" on the <li>, not a list in a list.
  - text.set replaces the whole text and its formatting; text.replace keeps
    the formatting.

Where to go next:
  documentdriver pptx help ops        every operation with its fields, one line each
  documentdriver pptx help <op>       one operation: its fields and what it refuses
  documentdriver pptx help <command>  one command and its flags

documentdriver pptx --version prints the tool, its release and the formats.
A command prints one JSON result on stdout; on failure one errors object
on stderr and exit 1 (2 for a wrong command line).
