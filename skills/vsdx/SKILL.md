---
name: vsdx
description: "Read, edit and create Visio drawings (.vsdx): shapes, text, connectors, shape data, pages, groups and layers. Use it whenever a Visio file is to be read or changed. Uses the documentdriver program."
---

vsdx reads, edits and creates Visio drawings: pages, shapes, connectors, groups, shape data and their text; its command line, results and errors follow docs/contract.md.

usage: documentdriver vsdx <command> [arguments]

commands:
  read     list the pages and masters, or show one page's objects
  find     list the shapes and shape data whose text contains the query
  xml      print the source XML of one shape, a page or a master
  media    write the bytes of one image to a file
  apply    apply a plan of operations, all or nothing
  create   write a new drawing, optionally with a plan applied
  render   rasterise a page to a PNG, with optional overlays
  help     help [<command>|fonts|html|ops|<op>]...

How to work:
  1. documentdriver vsdx read in.vsdx
     shows the document and the address of everything in it.
  2. Write plan.json: {"ops": [...]}, the operations in order. One plan can
     hold every change; an operation that makes something names it with
     "as", and later ones write $name for it.
  3. documentdriver vsdx apply in.vsdx plan.json --dry-run
     checks the plan and shows what it would change. An error names the
     field at fault (ops[2].at) and what it takes.
  4. documentdriver vsdx apply in.vsdx plan.json -o out.vsdx
     writes the result. Without -o the document is replaced.
  5. The result's changed shows each thing as it is now, and hazards what is
     wrong with the document. Compare them with what was asked.

Addresses are the ids read shows: page0 (a page), page0/s5 (a shape on it),
page0/s5/prop:Cost (a shape's data). read alone lists the pages and the
masters; read --page page0 shows the shapes and connections of one.

What was asked, and what does it:
  change words                       text.replace
  new text in a shape                text.set
  fill, line, size, rotation         object.set
  move something                     object.move
  a new shape, connector or picture  object.add
  connect or reconnect two shapes    object.add, object.set
  copy, remove                       object.duplicate, object.delete
  shape data                         prop.add, prop.set, prop.delete
  bring to front, send to back       object.reorder
  group, ungroup                     object.group, object.ungroup
  add, rename, remove a page         page.add, page.rename, page.delete
  page size, landscape, layers       page.set
  look at the page                   render
  a new drawing                      create

Example: a new drawing: two boxes, and an arrow that stays with them
  documentdriver vsdx create plan.json -o out.vsdx
  documentdriver vsdx render out.vsdx --page page0 -o page0.png
with this plan.json:
  {"ops": [
    {"op": "object.add", "at": "page0", "as": "a", "geom": "rect",
     "box": [72, 72, 120, 48], "html": "<p>Order</p>", "fill": "#DDEBF7"},
    {"op": "object.add", "at": "page0", "as": "b", "geom": "rect",
     "box": [288, 72, 120, 48], "html": "<p>Ship</p>"},
    {"op": "object.add", "at": "page0", "kind": "connector",
     "from": [192, 96], "to": [288, 96], "from_glue": "$a:2", "to_glue": "$b:4",
     "line": {"end": "triangle"}}
  ]}

Example: change a shape's text and fill, and move another
  documentdriver vsdx read in.vsdx --page page0
  documentdriver vsdx apply in.vsdx plan.json -o out.vsdx
with this plan.json:
  {"ops": [
    {"op": "text.replace", "at": "page0/s1", "select": "Order", "with": "New order"},
    {"op": "object.set", "at": "page0/s1", "fill": "#E2EFDA"},
    {"op": "object.move", "at": "page0/s2", "dx": 36}
  ]}

Easily got wrong:
  - Lengths are points from the page's top left corner, y down; box is
    [x, y, width, height].
  - kind is for a connector or a picture; a shape has geom (rect, ellipse,
    polyline, curve) or master instead.
  - Glue counts connection points from 1: a new rect has 1 top, 2 right,
    3 bottom, 4 left. A new connector takes from_glue and to_glue, or from
    and to, the points themselves, or one of each.
  - The arrowhead at a connector's end is line.end, the one at its start
    line.begin.
  - A new drawing holds no masters; to use some, start from a file that has
    them.

Where to go next:
  documentdriver vsdx help ops        every operation with its fields, one line each
  documentdriver vsdx help <op>       one operation: its fields and what it refuses
  documentdriver vsdx help <command>  one command and its flags

documentdriver vsdx --version prints the tool, release and contract version.
The contract is docs/contract.md: one JSON result on stdout; on failure
one errors object on stderr and exit 1 (2 for a wrong command line).
