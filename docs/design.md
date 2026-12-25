# PPTX CLI — Revised Design

> **The paths are those of the Go program** this one was ported from, which
> is in the history (`docs/switch.md`). `internal/a/b` is crate `a_b` in
> `crates/`, `x.go` its `src/x.rs` (`docs/rust-port.md`, Layout), and `go`
> commands, `Test` names and `internal/archtest` are records of what was
> checked then: `AGENTS.md` says what is checked now. The decisions hold.

Nov 12, 2026

> **The agent surface moved (2026-11-13).** What an agent sees (commands,
> plans, results, errors, addresses, HTML input) is now defined by
> `docs/contract.md`, for `pptx` and `docx` alike. This document remains the
> record of the engine and of every pptx design decision, written before
> that move; where its examples show the old surface, read them with this
> table. The engine, the laws and what the operations write did not change:
> the bench plans give byte-identical decks before and after.
>
> | In this document | Now |
> | --- | --- |
> | `{"slide": "slide3", "operations": [...]}` | `{"ops": [...]}`; each op names its slide in `at` |
> | `"target": "s17"`, `"targets": [...]` | `"at": "slide3/s17"`, `"at": [...]` |
> | `"parent": "s40"` on `object.add` | `"at": "slide3/s40"` (or `"at": "slide3"` for the slide) |
> | `"alias": "x"` | `"as": "x"` |
> | `"find"` in `text.replace` | `"select"`, with `occurrence` or `all` |
> | glue `"start"`, `"end"` | `"from_glue"`, `"to_glue"` |
> | `object.reorder` `"to": "before", "ref": "s5"` | `"to": "slide3/s5", "position": "before"` |
> | `flipH`, `flipV`, `fillRect`, `txBox`, `numCol`, … | `flip_h`, `flip_v`, `fill_rect`, `tx_box`, `num_col`, … (`cli.Snake`) |
> | ids `s17`; `slide3#17` for `pptx xml` | addresses `slide3/s17` everywhere |
> | `pptx read --json`, `--svg` | `pptx read --slide slideN [--format svg]`; the slide list is JSON |
> | errors as text on stderr | one errors object on stderr: `code`, `path`, `message` |
> | `pptx apply --help` lists the operations | `pptx help ops`, `pptx help <op>`, generated from the op table |
> | strict XML-like text grammar (`htmlx.ParseStrict`) | HTML5 syntax, strict meaning (`htmlx.ParseHTML` with `Strict`) |
> | `data-lvl` | `data-level` |
> | slide-level `omitted` | `notes`: `{at, reason}` |
>
> **One program (2026-12-15).** `pptx read`, `docx apply` and the like, in
> this document, in `docs/plan.md` and in `docs/vsdx-design.md`, are now
> `documentdriver pptx read` and `documentdriver docx apply`; `cmd/pptx` is
> `internal/pptx/cli`, and so for each format. See "One program" at the end.

## Purpose and premise

The tool lets an agent read and edit the diagrams and graphics in real
PowerPoint decks as native, editable objects, and leaves everything it did
not target untouched.

It is a thin, faithful layer over DrawingML primitives. The agent does the
diagram reasoning: where things go, how connectors run, how big a box is. The
tool reports what the file says, in a form the agent can read and write back
unchanged.

Priorities, in order:

1. Diagrams and graphics: shapes, connectors, groups, freeform paths,
   pictures.
2. Text inside those objects.
3. Slide structure, only as far as diagram tasks need it.

The success test is empirical. On a corpus of real diagram edits, an agent
using this tool must succeed more often, and damage less, than the same agent
using python-pptx or raw XML.

## Core rule: derive facts, never decide

The tool computes what the file already implies. It never chooses a
position, route, size or style.

A derivation is arithmetic or a table lookup that turns stored values into
what they mean. A decision is anything with more than one reasonable answer.

| In the tool (derives) | Left to the agent (decides) |
| --- | --- |
| Slide-space bounds through nested groups | Where a new object goes |
| Connector endpoints from transform and flips | Which sites a connector joins |
| Connection-site coordinates for common presets | How a connector bends |
| Theme and style colours resolved to hex | Which colour to use |
| Inherited placeholder values and their origin | Whether text fits |
| Detection of stale connectors and group frames | Whether and how to fix them |

Excluded outright: layout, routing, obstacle avoidance, text measurement,
auto-sizing, diagram lint and a graph DSL.

When the tool cannot derive a fact faithfully, it omits it and says so. It
never substitutes a default.

## Contract

Four outcomes hold on every save and are tested on every operation:

1. If PowerPoint opened the input without a repair prompt, it opens the
   output without one.
2. Objects the plan did not target are unchanged: same XML, same
   relationships, same media.
3. A plan applies completely or not at all. A failed plan leaves the file
   untouched.
4. A no-op save leaves the original file unchanged.

Byte-level preservation is how outcomes 2 and 4 are met, not a goal in
itself. The tool does not repair, normalise or validate content it did not
touch, and it edits decks that contain unrelated defects.

## Primitive model

The model covers the DrawingML objects diagrams are built from. Everything
else is visible but read-only.

### Objects

| Kind | OOXML | Access |
| --- | --- | --- |
| shape | `p:sp` with `prstGeom` or `custGeom` | Read and write, including text |
| connector | `p:cxnSp` | Read and write, including glue |
| group | `p:grpSp` | Read and write; children in group space |
| picture | `p:pic` | Read, add, move, resize, delete, duplicate; image, crop, fit and locks (see Pictures) |
| other | graphic frames, SmartArt, charts, OLE, ink | Read-only: id, kind, bounds, raw XML; a table also shows its grid and its cells' text, which `text.set` and `text.replace` write (see Tables) |

### Properties

Every property below can be read and written:

- Transform: x, y, width, height, rotation, flipH, flipV, z-order.
- Geometry: preset name with adjust values, or a path.
- Fill: none or solid. Gradient, pattern and picture fills appear as raw XML
  and are preserved.
- Line: width, colour, dash, cap, and head and tail arrow type and size.
- Text: paragraphs (alignment, level, bullet) containing runs (bold, italic,
  underline, size, colour, font), plus body insets, anchor and wrap.
  Since 2026-11-13 also paragraph spacing, margins, indents, tabs and
  bullet font, size, colour and start; run strike, baseline, caps,
  letter spacing, highlight, language and hyperlinks; and the body's
  autofit, direction, columns and flags ("Text writes (M3)").
- Non-visual: name, alternative text (`descr`) and title, hidden, and a
  shape's text-box flag (`txBox`).
- Glue (connectors): start and end shape plus site index.

Colours are `{"scheme": "accent1", "hex": "#4472C4"}` or `{"hex": ...}`.
Modifiers such as `lumMod` are shown and preserved.

Paths are written as an SVG path subset (M L H V C Q Z), translated
one-to-one into `custGeom` commands. Arcs (A) are excluded because DrawingML
`arcTo` has different semantics; agents approximate them with cubic curves.

### Identity

- Address: `<slide part>#<shape id>`, for example `slide3#17`. Part names do
  not shift when slides are added or deleted; slide ordinals are never used
  as addresses.
- Short form: within one slide's view, objects appear as `s17`.
- Duplicate shape ids on one slide get an order suffix (`slide3#17~2`). The
  tool never renumbers existing ids.
- New objects get the next free id on the slide. Plan aliases such as
  `$cache` resolve to them.
- An object whose `cNvPr` id is empty (or absent) or holds a character
  the grammar uses (`/`, `#`, `:`, `~`) has no address (hunt3 #7,
  2026-12-15). The read model leaves it out, a group with its members,
  with a slide note (`model.Addressable`), as degraded read leaves out
  what it cannot model (contract §10): showing `slide1/s`, which every
  operation refuses, was the alternative, and inventing an address (by
  position) would add a grammar form. The edits copy it through
  untouched. No corpus deck has one (1291 decks). An object with no
  `cNvPr` at all (a `p:contentPart` may have none) is still shown, as
  `s` with `id` omitted and its raw XML kept (the coverage claim for
  `p:contentPart`); that address is refused too, an open question.

### Units

The interface uses points, with decimals allowed. One point is 12,700 EMU,
and font sizes and line widths are already in points. Values are rounded to
the nearest EMU only when written, and only for properties the agent sets.
`--units emu` shows exact values. Relative moves apply to the exact stored
EMU, so repeated nudges never drift.

### Round-trip rule

Any property shown on read can be written back in the same form. Writing an
unchanged value is a no-op and touches no XML.

## Required derivations

Five derivations are unavoidable. Without them the primitives give the agent
wrong answers. Each is pure arithmetic or lookup, and each is inverted on
write where it applies.

### 1. Group transforms

A child's transform is stored in its group's coordinate space, which is
mapped to the slide through `chOff`/`chExt` → `off`/`ext`, plus the group's
rotation and flips, recursively.

- Read: slide-space box and rotation.
- Write: the agent gives slide-space values and the tool inverts the
  mapping. A write that would need a transform DrawingML cannot express,
  such as skew under a non-uniformly scaled rotated group, fails.
- Group frame: never adjusted implicitly. A child moved outside its group's
  frame produces a group-frame hazard, and the explicit `group.fit`
  operation recomputes the frame.

### 2. Connector endpoints

A connector is stored as a box plus rotation and flips. The tool exposes it
as `from: [x1, y1]` and `to: [x2, y2]` in slide space.

- Straight connectors: endpoints alone are enough. On write, the tool keeps
  rotation at 0 and sets the box and flips.
- Elbow connectors (`bentConnector2`–`5`): also expose `first: "h" | "v"`
  (direction of the first segment, which is what rotation encodes) and the
  elbow positions as slide coordinates, translated from the adjust values.
- Curved connectors: endpoints plus raw adjust values.

When the existing encoding can still express the new endpoints, the tool
keeps it. Otherwise it uses rotation 0, or rotation 90° for `first: "v"`.

### 3. Connection sites

A fixed table covers about 15 presets common in diagrams, including rect,
roundRect, ellipse, diamond, triangle, parallelogram, hexagon, can and the
basic flowchart shapes. Site indices follow the order in the specification's
preset definitions; for rect, 0 is top, 1 left, 2 bottom and 3 right.

- Site coordinates come from the shape's slide-space box and rotation.
- `custGeom` sites are shown when their guides are literal values.
- Other shapes show no sites. Glue to them can still be written by index,
  but staleness cannot be detected.

### 4. Colours

- `schemeClr` resolves through the master's colour map, and any layout or
  slide override, to the theme's colour scheme.
- Shape style references (`p:style` with `fillRef`, `lnRef`, `fontRef`),
  common on connectors, resolve through the theme's format scheme.
- Modifiers are applied for the displayed hex, which is approximate. Writes
  keep the scheme reference.

### 5. Inheritance

- Placeholders: position and size come from the matching layout or master
  placeholder, and text defaults from the master's text styles.
- Other shapes: text defaults come from the master's other-text style and
  the presentation's default text style.
- Origin: each inherited value is labelled with where it came from: slide,
  layout, master, theme or style.
- Writes always go to the object itself as local overrides. Moving a
  placeholder that has no transform inserts one.

## Operations and plans

About a dozen operations cover the primitive surface. None of them makes a
decision for the agent.

| Operation | Effect |
| --- | --- |
| `object.add` | Create a shape, connector or picture with the given properties |
| `object.set` | Write any listed property |
| `object.move` | Translate by dx, dy, applied to exact EMU |
| `object.delete` | Remove an object. Connectors glued to it are reported, not changed |
| `object.duplicate` | Copy on the same slide with new ids. Pictures share the media part |
| `object.reorder` | Change z-order: front, back, or before or after an object |
| `group.create` / `group.ungroup` | Group with a frame enclosing the children, or ungroup with transforms baked into the children |
| `group.fit` | Recompute a group's frame from its children |
| `text.set` | Replace a text body with an HTML fragment (p, b, i, u, span style, ul/ol/li for levels) |
| `text.replace` | Replace a substring within one object, keeping the formatting of the run where it starts |
| `slide.add` | A new slide from a layout: the layout's placeholders, empty, as PowerPoint writes them (see "Slide operations") |
| `slide.duplicate` | Copy a slide with the parts only it holds; share layout and media (see "Slide operations") |
| `slide.delete` / `slide.reorder` | Remove a slide with what only it holds; move a slide before or after another (see "Slide operations") |
| `xml.set` | Replace one object's raw XML. Explicitly unsafe, but still atomic and checked for well-formedness |

### Plans

A plan is an ordered list of operations, written in JSON in every
condition. Each operation sees the results of the ones before it, and
targets resolve against the current working state, not a snapshot. Aliases
name objects created earlier in the plan. `--dry-run` returns the edit
result without saving.

```json
{"slide": "slide3", "operations": [
  {"op": "object.add", "alias": "cache", "kind": "shape", "geom": "rect",
   "box": [300, 200, 90, 60], "fill": {"scheme": "accent2"}, "html": "Cache"},
  {"op": "object.add", "kind": "connector", "geom": "straightConnector1",
   "start": "s12:3", "end": "$cache:1", "from": [252, 147], "to": [300, 230],
   "line": {"w": 1, "tail": "triangle"}}
]}
```

The agent supplies both the glue and the endpoints. The tool checks that
they agree, reports any mismatch as a hazard, and never moves either one.

### Edit result

Every plan returns:

- Changed objects, re-projected in the format the agent reads, with the ids
  assigned to aliases.
- Hazards: places where the file now contradicts itself. There are only
  three kinds:
  - `stale-connector`: a glued endpoint is no longer on its site.
  - `dangling-glue`: a connector is glued to an object that no longer
    exists.
  - `group-frame`: a child lies outside its group's frame.
- Parts touched, for audit.

Hazards are reported and never fixed automatically. Overlaps, off-slide
objects and text overflow are not hazards, because they are not
contradictions; the agent sees them in the render.

## Projections

The JSON and SVG views are two serialisations of one in-memory model. They
use the same ids and values, and neither parses OOXML itself.

### JSON

```json
{"slide": "slide3", "units": "pt", "size": [960, 540],
 "colors": {"accent1": "#4472C4", "accent2": "#ED7D31"},
 "objects": [
  {"id": "s12", "kind": "shape", "geom": "rect", "box": [72, 120, 180, 54],
   "fill": {"scheme": "accent1"}, "html": "<b>API</b> Gateway"},
  {"id": "s13", "kind": "connector", "geom": "straightConnector1",
   "from": [252, 147], "to": [360, 147], "start": "s12:3", "end": "s14:1",
   "line": {"w": 1, "tail": "triangle"}}
]}
```

### SVG

```svg
<svg data-slide="slide3" data-units="pt" viewBox="0 0 960 540">
  <style>:root { --accent1: #4472C4; --accent2: #ED7D31 }</style>
  <g id="s12" data-geom="rect">
    <rect x="72" y="120" width="180" height="54" fill="var(--accent1)"/>
    <foreignObject x="72" y="120" width="180" height="54"><b>API</b> Gateway</foreignObject>
  </g>
  <line id="s13" data-geom="straightConnector1" x1="252" y1="147" x2="360" y2="147"
        stroke-width="1" marker-end="url(#triangle)" data-start="s12:3" data-end="s14:1"/>
</svg>
```

Scheme colours become CSS variables, so `{"scheme": "accent1"}` and
`var(--accent1)` carry the same fact. Preset shapes other than rectangles
and ellipses are drawn approximately; `data-geom` is authoritative.

### Detail and selection

- Default: id, kind, geometry name, box, rotation, fill, line, text and
  glue.
- `--detail sites`: adds connection-site coordinates.
- `--detail full`: adds every modelled property with its origin.
- `--ids` and `--region`: limit output to some objects.
- `pptx xml`: prints an object's exact source.

Unsupported properties are omitted, never defaulted, and every omission is
visible in `--detail full`.

An equivalence test parses both views back into a normalised property set
and requires them to match.

## Engine

Edits change a lossless XML tree of the original parts. The tree preserves
every original byte it does not need to change, and the read model is never
serialised back.

### Package

- Use Go's `archive/zip`. Read entries lazily.
- Copy untouched members with `zip.Writer.Copy`, which keeps their
  compressed bytes. Recompress only modified members.
- Save to a temporary file, then rename it over the original atomically.
- A no-op save writes nothing.

### UTF-16

- `opc` decodes, for all formats: a part whose bytes start with a UTF-16
  byte order mark has a text in UTF-8 beside its stored bytes
  (`Part.Text`, `OriginalString`, `Tree`, `SetPatch`), and its XML
  declaration then names UTF-8. `Bytes`, `Original`, hashes and copies of
  an unchanged part are the stored bytes. Only an edited part is written in
  UTF-8 (`docs/contract.md`, section 9).
- XML asks for the mark on UTF-16, so UTF-16 without one is not
  recognised. Malformed UTF-16 (an odd length, a surrogate without its
  pair) is not decoded, and the part cannot be read.
- The decoded length is checked before anything is decoded, and counts
  against `MaxPartSize` and `MaxTotalSize` beside the stored bytes.

### Lossless XML tree

- Parsing: a custom tokenizer keeps each node's original byte span,
  attribute order, namespace prefixes, quote style and whitespace. Go's
  `encoding/xml` loses prefixes and spans, so it is not used. The package is
  named `ooxml/tree`, not `xml`, to avoid shadowing the standard library.
- Writing: untouched nodes are emitted by copying their original bytes. A
  modified node re-emits only what changed, and its unchanged attributes
  keep their order and quoting.
- Scope: only parts a plan touches, plus parts needed for derivations
  (theme, layout, master, relationships), are parsed.
- Namespaces: new elements reuse prefixes already declared in the part. A
  missing declaration is added on the new element, never on the root.

The tree replaces byte-offset patching. Operations see each other's
effects, aliases resolve naturally, and no offsets go stale mid-plan.

### Relationships and content types

These are edited through the same tree. New relationship ids take the next
free `rIdN`. Media parts are shared, never copied, when a picture is
duplicated.

### Core properties (all formats)

`internal/ooxml/coreprops` reads and writes the OPC core properties
part (`docProps/core.xml`) for every format; it imports no format. The
docx, xlsx, vsdx and pptx `read` summaries show it as `properties`, and
each has a `document.set_properties` op: in its own
`run_document_set_properties.go` for docx, xlsx and vsdx, and in
`internal/pptx/ops/document_properties.go` for pptx (pptx keeps its
specs and table in `plan.go`; see the pptx paragraph below). Decisions:

- **Locating the part.** The package relationship of the OPC type
  (`ctypes.RelMetadataCoreProperties`) wins; the other spellings the
  corpora use (`officeDocument/2006/relationships/metadata/core-properties`,
  its lower-case `officedocument` form, the misspelt `meatadata`) are
  used only when there is none of the exact type. Two candidates of the
  chosen kind are unreadable: the tool does not pick one. LibreOffice
  writes a second, lower-case relationship to `docProps/core1.xml`
  beside the OPC one in some docx files (`ooxmlexport/zoom.docx`); the
  preference reads those.
- **Order.** `CT_CoreProperties` is an `xs:all` (`opc-coreProperties.xsd`
  in the pinned schemas), so no child order exists to follow and the
  schema tables (`internal/ooxml/schema`) need no core-properties
  vocabulary: a new property is appended at the end of the root
  through the edit core (`Workspace.Insert` with `Into(root)`); an
  existing one changes only its text (`Handle.SetText`).
- **The part Office writes.** A new part is
  `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>`, CR LF, and
  `cp:coreProperties` with the five declarations `cp`, `dc`, `dcterms`,
  `dcmitype`, `xsi` in that order: the form of every Office-written part
  surveyed (999 pptx in `PPTX_CORPUS`, such as
  `repos/shapecrawler/ShapeCrawler.Tests/Assets/018.pptx`; 914 xlsx, such
  as `smtClean.xlsx`; 1229 docx, such as `tdf124398.docx`; 48 vsdx, such
  as `vsdx-js/tests/DiagramWithStyles.vsdx`). The part, its Override
  (`ctypes.CTPackageCoreProperties`) and the package relationship are
  added through the format's own part writer (the `coreprops.AddPart`
  callback), since only the formats' edit layers may add parts.
- **Values.** Only title, subject, creator, keywords, description,
  category and content_status are written by a plan; `created`,
  `modified`, `last_modified_by` and `revision` are read only. A save
  that changes the document sets `modified` to the time of the save
  (owner decision; `docs/contract.md`, 5.7), in every format through
  `ooxml_coreprops::stamp_modified`, called once the operations have run
  and only when they changed a part; the other three are never updated. `""` writes an empty element (Office's form for an unset
  property); there is no removal. An unchanged value declares nothing,
  so identity writes no part.
- **Defects.** A part that is not well formed, has another root, or a
  property stored twice or holding elements is left out of read with a
  note; a write refuses with `unreadable_target` (at the field for a
  broken property, so a write of another property still applies). An
  existing `/docProps/core.xml` with no relationship is never adopted
  or overwritten: `operation_failed`.
- **pptx.** The read model gives `model.Deck.Properties` (the map and
  the omissions, each note's part with the leading slash pptx shows
  parts with), and `view.SlideList` takes it and writes `properties`
  between `layouts` and `notes`, keys sorted. The op is
  `ops.DocumentSetProperties`, compiled without a slide (it adds none
  to the slides the result reads), with `coreprops.Check` run at
  compile time so its faults are reported with the plan's other ones.
  The pptx edit layer cannot add parts (only `internal/pptx/ops` calls
  `opc.Package.AddPart`, `internal/archtest`), so the `AddPart`
  callback lives in the op: it declares the content types and the new
  part and relates it with `coreprops.Relate`; the edit core comes from
  `edit.Workspace.Core`. `changed` stays empty: the result lists slides
  and objects only. Laws: `internal/pptx/apply/properties_test.go`
  (`internal/laws` suite on the part added to the minimal fixture;
  defects; corpus identity, set title and read back), and a LibreOffice
  import check (`properties_soffice_test.go`: the ODP LibreOffice
  converts the output to carries the properties set; an import check,
  not proof that PowerPoint opens it without repair); scaling row
  `pptx apply document.set_properties` (n slides); coverage row
  `document.set_properties`, column `document`.

### Transactions

- A plan runs against an in-memory working copy.
- Before writing, each modified part is re-tokenised as a well-formedness
  check. This is local and cheap, and it is the only validation the tool
  performs.
- Any failure discards the working copy, and nothing is written.

## Hard cases

Each case gets one decision so that implementation does not have to
improvise.

| Case | Decision |
| --- | --- |
| `mc:AlternateContent` | Project the branch PowerPoint would read (the Choice whose Requires it supports). An edit applies the same change to the object in every branch; if it cannot, the operation fails. |
| Duplicate shape ids | Address them with an order suffix. Never renumber them. |
| Deleting a shape with glued connectors | Leave the connectors untouched and report dangling-glue. The agent deletes or re-glues them. |
| Moving a glued shape | Leave connectors untouched and report stale-connector. |
| Rotated or flipped groups | Derive fully. Fail any write whose result DrawingML cannot express. |
| Placeholder without a transform | Show the inherited box with its origin. A move inserts a transform. |
| Duplicating an object | New shape ids. Generate a new `a16:creationId`. Copy other extensions as they are. Pictures share media. |
| `slide.delete` | Remove the slide from the slide list, presentation relationships, sections, custom shows and the outline view's folded slides (`p:outlineViewPr` in `viewProps.xml`: view state, not a link; before this a folded slide was refused as linked). Delete the slide part, its relationships and its notes slide. Delete media only when nothing else references it. Refuse a slide another slide links to (see "Slide operations"). |
| SmartArt, charts, OLE | Read-only. For identification, SmartArt's stored drawing appears as read-only children. |
| Gradients, effects, 3D | Preserved, shown as raw XML, editable only through `xml.set`. |

## Feedback loop

The agent checks its work through two channels: the edit result returned by
every plan, and a render it can request at any time.

```sh
pptx render deck.pptx --slide slide3 --overlay ids,sites -o slide3.png
```

- Renderer: headless LibreOffice, converting to PDF and then PNG.
- Overlays: drawn from the model in the same coordinate system as the
  render.
  - `ids`: object ids, or a numbered key for dense slides.
  - `sites`: connection-site dots with their indices, so the agent can pick
    glue visually.
  - `glue`: each connector's glued ends highlighted.
- Limits: LibreOffice differs from PowerPoint on some presets, text layout
  and effects. The render is for checking, not proof. Benchmark grading uses
  PowerPoint renders where they are available.

## Evaluation

The evaluation harness is built first, and every milestone is judged by
measured task success against baselines.

### Corpus

About 30 tasks over about 10 real decks covering architecture diagrams,
flowcharts, org charts, timelines, process graphics and icon grids.

| Task type | Example | Graded by |
| --- | --- | --- |
| Identify | "Which shape is the database?" | Answer against labelled ids |
| Restyle | "Make every service box accent 2" | Property diff in the model |
| Move and align | "Align the three boxes on their tops" | Geometry within tolerance |
| Connect | "Arrow from cache to DB, right side to left side" | Glue and endpoints in the model |
| Insert | "Add a queue between API and worker, keep both connectors glued" | Graph check in the model, no hazards left |
| Author | "Draw a five-step chevron process" | Rubric on the render, plus model checks |
| Freeform | "Add a custom callout arrow" | Rubric on the render |

Every task also checks that untargeted objects are unchanged (model and XML
diff) and that PowerPoint opens the file without repair.

### Conditions

- Baselines: the same model using python-pptx, and the same model editing
  raw XML after unzipping.
- A/B: JSON view against SVG view. Plans are JSON and text is HTML in both
  arms, so only the read format varies.
- Render access: each arm runs with and without the render tool, to measure
  how much the structured view carries on its own.

### Metrics

Task success, wrong-object rate, geometric error in points, unintended
changes, hazards left unresolved, tool calls, tokens and wall time. Each
task runs at least five trials per arm, in randomised order.

## Milestones

Each milestone is a vertical slice that ends with a measured result on the
corpus, not a finished layer.

1. **M0 — Harness and corpus.** Tasks, graders and both baselines running.
   - Exit: baseline success rates recorded for every task type.
2. **M1 — Lossless engine.** Package, XML tree, transactions and
   preservation tests.
   - Exit: setting one attribute changes nothing else; a failed plan writes
     nothing; PowerPoint opens the result without repair.
3. **M2 — Faithful read.** Primitives, groups, connectors, sites, colours
   and inheritance; JSON and SVG views; render with overlays.
   - Exit: projection equivalence tests pass, and a read-only A/B on
     Identify tasks is complete.
4. **M3 — Primitive writes.** Add, set, move, delete, duplicate, reorder,
   connectors with glue, hazards and text.
   - Exit: Restyle, Move and align, Connect and Insert tasks beat both
     baselines. Run the full A/B here.
5. **M4 — Groups and paths.** Group create, ungroup and fit, plus the SVG
   path subset.
   - Exit: Author and Freeform tasks beat both baselines.
6. **M5 — Slide structure.** Add, delete and duplicate slides.
   - Exit: a multi-slide diagram task succeeds without hazards or repair
     prompts.

## Non-goals

- Layout, routing, obstacle avoidance, auto-sizing, text measurement,
  diagram lint, graph DSL.
- Editing SmartArt, charts, OLE objects, animations or transitions.
- Structured editing of gradients, effects and 3D (preserved; raw XML only).
- Serialising the read model back into OOXML.
- Rendering that matches PowerPoint.
- Validating or repairing content no operation touched.

## Open questions

1. Does PowerPoint open files with dangling glue or a stale group frame
   without a repair prompt? Test this in M1; the hazard policy depends on
   it.
   **Answered 2026-11-12 (PowerPoint for Mac 16.115, `tools/pptoracle
   smoke`):** yes. Decks with a dangling `a:stCxn` or `a:endCxn`, duplicate
   shape ids, or a child well outside its group's `chOff`/`chExt` all
   opened without a prompt, against clean sources; a positive control
   (`a:off x="notanumber"`) was caught. Hazards stay report-only. The same
   run confirmed the M1 exit check: 26 of 26 single-attribute edits of
   clean corpus decks opened cleanly.
2. Are points with decimals easier for agents than EMU or pixels? Measure it
   in the M2 read-only A/B.
3. Which presets belong in the connection-site table? Derive the list from
   the corpus, and check each site order against the specification's preset
   definitions.
4. Does PowerPoint recompute `normAutofit` text scaling on open? The answer
   decides whether overflow seen in a LibreOffice render matches what users
   will see.
   **Partly answered 2026-11-12:** on open and PDF export PowerPoint 16.115
   applies the stored `fontScale` as written (an overflowing box at 100%
   spills off the slide; a stale 25% stays tiny). LibreOffice ignores the
   stored value and refits. So LibreOffice renders can show text fitting
   where PowerPoint shows overflow, and the reverse; judge text fit on
   PowerPoint renders (`tools/pptoracle render`). Whether PowerPoint
   recomputes the scale on edit or interactive save is untested: scripted
   .pptx saves from PowerPoint write empty files, so `pptoracle resave`
   fails by design for now.

5. Does PowerPoint open a picture added without `a:prstGeom` or a fill
   mode (`connectors--add-bare` in the picture smoke) as it shows its
   own? (Whether `object.delete` should collect a picture's media was
   settled 2026-11-13: it does, as an image replace does; see Pictures.)

## Engine decisions (M1)

Settled during M1 review, 2026-11-12:

- Untouched zip members are copied with `zip.Writer.Copy`: compressed
  bytes and central-directory headers are identical, but archive/zip
  rebuilds local headers, so PowerPoint's local-only padding extra field
  (0xA220) and redundant local CRC/size values are not kept. This meets
  contract outcomes 2 and 4. A raw local-header copier is deferred unless
  a PowerPoint repair prompt is traced to it.
- New relationship ids are max(rIdN)+1; ids are never reused.
- Modified members are recompressed with flate at the default level.
- New zip members take the header of `[Content_Types].xml`.
- `Save` refuses when the file changed on disk since it was opened.
- The debug selector resolves prefixes through the root's declarations;
  the operations in M3 address objects by id, not by selector.

## Read decisions (M2)

Settled while building the read model, 2026-11-12. None of these was
checked against PowerPoint, which was not available; each says what it
rests on.

- Preset data: guides, connection sites and connector paths come from an
  extract of ECMA-376 `presetShapeDefinitions.xml` (LibreOffice core at the
  commit pinned by `eval/corpus/fetch.sh`), generated by
  `internal/pptx/derive/gen_presets.go`. Guides are evaluated with the full
  formula language, so adjust values move sites. The site table holds 21
  presets: rect, roundRect, ellipse, diamond, triangle, rtTriangle,
  parallelogram, trapezoid, hexagon, octagon, can and ten flowchart
  shapes. `custGeom` sites are evaluated whenever their guides evaluate.
- Units: points rounded to 0.01 pt (127 EMU); `--units emu` shows EMU,
  rounded to 0.01 only where a derivation (group scaling) is fractional.
- Custom paths are given relative to the slide-space box's top-left,
  before rotation and flips, in the view's units: the stored path scaled
  by any enclosing groups. `arcTo` omits the path.
- Group transforms: slide-space flips are the parity of the flips on each
  axis; the rotation follows. A child whose image is not a rectangle is a
  skew. PowerPoint stores group extents in whole EMU, so nested rotated
  groups carry tiny non-uniform scales (4e-6 to 0.045 degrees of skew in
  the corpus); a skew moving a corner by at most 0.5 pt is accepted and
  reported as `box.skew` in `--detail full`. Larger skews (2.7 and 8.1
  degrees in the corpus) omit the box. The inverse (`derive.Unplace`)
  uses the same tolerance and fails otherwise.
- Hazard tolerances: a glued end more than 0.5 pt from its site is
  stale. In the corpus 140 of 142 checkable glued ends are within 0.5 pt
  (138 within 0.1 pt); the other two are 1.25 pt off, exactly half the
  target's outline width, in a deck converted from the binary format.
  A group-frame hazard needs a child more than 0.5 pt outside its
  group's `chOff`/`chExt`. The child is measured by its stored box, with
  width and height exchanged when its rotation is within 45 degrees of 90
  or 270: groups saved by PowerPoint in the corpus fit that rule (children
  at 270 degrees fill the frame by exchanged extents; children at 7
  degrees fit by their unrotated boxes), and no other rule fitted them.
- Placeholder matching follows LibreOffice's importer: same idx and first
  type, then first type, then same idx and second type, then second type,
  then same idx (first/second types ctrTitle/title, subTitle/body,
  obj/body). A `p:ph` without a type is `obj`, or takes the type of the
  same-idx placeholder on the layout.
- Text defaults: placeholders inherit through their own `lstStyle`, the
  style `fontRef`, the layout and master placeholders' `lstStyle`, then
  the master `titleStyle` (title, ctrTitle), `bodyStyle` (body, subTitle,
  obj and content types) or `otherStyle` followed by the presentation
  `defaultTextStyle` (dt, ftr, sldNum, hdr). Other shapes use their own
  `lstStyle`, `fontRef`, master `otherStyle`, then `defaultTextStyle`, as
  this document says; LibreOffice instead uses `defaultTextStyle` for
  shapes with text, which is an open question.
- Body properties (insets, anchor, wrap) not stated anywhere take the
  values ECMA-376 states are implied when omitted, labelled with origin
  `spec`. Lines and fills found nowhere are omitted, not defaulted.
- Origins are `slide`, `layout`, `master`, `theme`, `style`,
  `presentation`, `group` (a:grpFill) and `spec`.
- Colours: modifiers are applied with LibreOffice's method (luminance and
  saturation in HSL, tint and shade in linear RGB with gamma 2.3); the
  hex is approximate. `prstClr` values come from LibreOffice's table.
  `phClr` in a theme style shows as the reference colour with the
  style's modifiers appended.
- `mc:AlternateContent`: the first Choice whose Requires prefixes all
  resolve to these namespaces is projected, else the Fallback; the set is
  taken as what PowerPoint 2016 reads: a14, p14, a15, p15, a16
  (`http://schemas.microsoft.com/office/drawing/2010/main`,
  `.../powerpoint/2010/main`, `.../drawing/2012/main`,
  `.../powerpoint/2012/main`, `.../drawing/2014/main`), c14
  (`.../drawing/2007/8/2/chart`), cx and cx1 (chartex 2014 and
  2015/9/8) and VML (`urn:schemas-microsoft-com:vml`). Later namespaces
  (p159, am3d, cx2 and others) get the Fallback. `pptx xml` prints the
  whole AlternateContent element of an object inside one.
- HTML text carries only the object's own paragraph and run formatting
  (`<b>`, `<i>`, `<u>`, `<span style>`, `<br/>`, `<ul>`/`<ol>`/`<li>` for
  paragraphs that set their own bullet, `data-lvl` for levels above 1).
  Inherited formatting appears as `text.lvlN.*` properties with origins
  in `--detail full`. Scheme colours and theme fonts appear as CSS
  variables (`var(--accent1)`, `var(--mj-lt)`), so both views share them.
- SVG: facts that the drawing does not carry exactly ride on `data-*`
  attributes (`data-box` where the element is not a rect, `data-rot` on
  groups, `data-fill`/`data-stroke` for colours with modifiers, `data-dash`,
  `data-cap`, `data-head`, `data-tail`, and JSON-valued `data-origins`,
  `data-props`, `data-omitted`, `data-hazards`). Rotation is a
  `rotate()` about the box centre and flips a reflection `matrix()` on
  the geometry element; group elements carry no transform because their
  children are already in slide space.
- SmartArt's stored drawing is not yet projected as children; the frame
  records the omission.

## Write foundations (pre-M3)

Settled while hardening the engine before M3, 2026-11-12, so that the
contract holds by construction rather than by care. None of these was
checked against PowerPoint; each says what it rests on.

### Commit path

- `ops.Tx` owns the working copy and never hands out the package (since
  P2 it wraps a `plan.Tx`; see "Plan transactions (P2)").
  Operations (`ops.Op`, implementable only inside `internal/pptx/ops`) are the
  only way to change it; `ops.Apply(path, ops...)` and `ApplyTo(src, dst,
  ops...)` replace the whole-package callback. A failed operation poisons
  the transaction: `Commit` then fails with `ErrTxFailed`.
- `Tx.Commit` uses `opc.Package.SaveAndClose`, which never reopens: after
  the rename nothing that can fail runs, so a nil error means the file is
  saved and any error means it is untouched. `Package.Save` still reopens
  for its own callers; a reopen failure wraps `ErrReopen` ("saved, but").
- Save stages (create, write, chmod, sync, close, rename, dirsync) pass
  through a fault hook (`opc.SetFaultHook`, tests only). Failures before
  the rename leave the file and directory as they were; the directory sync
  after the rename is best effort and cannot fail a save.
- `pptx debug set-attr` runs as `ops.DebugSetAttr` through `Apply`/`ApplyTo`.
  It is explicitly unsafe like `xml.set`, but declares the nearest
  enclosing unit (object, container or slide root) of each matched
  element, so the verifier holds it to what it matched.

### Architecture test

`internal/archtest` type-checks every package of the module (export data
from `go list -export`) and runs in `make check`. It fails on:

- `encoding/xml` imported outside `eval/` (the survey tool there reads
  docProps only).
- `opc` `Save`, `SaveAs` and `SaveAndClose` called outside `internal/opc`
  and `internal/plan` (P2; before, `internal/pptx/ops`); `AddPart`,
  `DeletePart` and `Part.SetBytes` outside `internal/opc` and
  `internal/pptx/ops`;
  `opc.SetFaultHook` outside tests.
- `*tree.Node` mutators (`SetAttr`, `RemoveAttr`, `Insert*`, `Remove*`,
  `Replace*`, `SetText`, `AppendChild`, ...) called outside
  `internal/ooxml/tree`, `internal/opc` and `internal/pptx/ops/edit` (stricter
  than "ops": operations themselves mutate only through Handles); inside
  `edit`, element insertion only in `schema.go` (`Handle.Ensure`). Since
  P4 the edit core `internal/ooxml/edit` replaces `internal/pptx/ops/edit`
  here, which mutates only through it, and insertion is confined to the
  core's `place.go` and `unit.go` (see "Edit core and law harness (P4)").
- any dependency of `internal/pptx/ops/...` on `internal/pptx/model`.
- an import of `internal/pptx/...` from anywhere but inside `internal/pptx`,
  `cmd/documentdriver` (its `cli` package only), and the dev-only
  `eval/` and `tools/`; likewise for the other formats. The shared engine
  never depends on a format, and one format never depends on the other.
- any dependency, direct or through other packages, of the shared engine
  (`internal/opc`, `internal/ooxml/...`, `internal/plan`, `internal/ids`)
  on `internal/pptx` or `internal/docx` (P2).

Test exceptions, each for a stated reason: tree, opc and edit tests test
their own mutation; plan and ops tests make undeclared changes to prove
the verifier rejects them, and ops tests inject save faults; `internal/pptx/render/render_test.go` builds a
two-slide fixture with `SaveAs` and tree edits. `tools/` and `cmd/` get no
exception: the debug command goes through ops.

### Types and absence

- Stored values have their own types in `derive`: `EMU` (int64), `Angle`
  (int64 60000ths of a degree) and `Points` for display; `StoredXfrm` and
  `StoredGroupXfrm` are transforms exactly as stored. Derived values stay
  float64 EMU. `derive.FormatNum` is the one number format of both views
  and of the property codecs.
- `derive.Val[T]` is a value with its origin, or absent with a reason; the
  zero `Val` is absent. Readers (`AttrInt`, `AttrEMU`, `AttrAngle`,
  `AttrBool`, `ReadXfrm`, `ReadGroupXfrm`, `ReadTransform`) return errors
  instead of zero, and the model records an omission. The model's
  `attrF`, `attrOK` and lenient `boolAttr` and derive's `attrInt` are gone.
- Schema defaults are not decisions: `rot`, `flipH`, `flipV` and `hidden`
  take the default ECMA-376 states (0, false) when they are absent, and
  only then. A written but unreadable value (`rot="1.5"`, `flipH="yes"`)
  omits the box. A missing or non-integer `a:off`, `a:ext`, `a:chOff` or
  `a:chExt` attribute omits the box (and, for a group, its children's
  boxes); coordinates must be whole EMU, and universal measures ("2in")
  are reported as unreadable rather than converted. An `a:xfrm` that is
  present but incomplete is reported, not skipped in favour of the
  layout's. Non-integer line widths and body insets, invalid `hslClr` and
  `scrgbClr` components (no longer read as 0) and an unreadable
  `p:sldSz` (the views then drop `size` and `viewBox`) are omitted with
  reasons. No corpus deck changed its omissions.
- Addresses: `edit.Ref{part, id, ord}` has unexported fields and is built
  only by `Workspace.Resolve`/`ResolveIn`, after finding the object; the
  ordinal counts the projected `mc:AlternateContent` branch as the read
  model does. `edit.Alias` is a separate type, bound once per plan.
- `Workspace.NextID` takes one more than the largest id of any `cNvPr`
  in the part, every `mc` branch and group included, and of any
  `stCxn`/`endCxn` reference, so a dangling connector never becomes glued
  to a new object (the diagram fixture's next id is 1000, not 72). Ids are
  never reused within a plan.
- Plans decode with `DisallowUnknownFields` at every level, unknown
  operations and trailing data are errors, and optional fields are
  `ops.Opt[T]`, which tells absent from zero and rejects `null`. Spec types
  exist for every operation in the design; before M3 only the transform
  fields of `object.set` and `object.move` compile, the rest fail with
  `ErrNotImplemented` before the deck is opened.

### Handles and the commit-time verifier

- `edit.Workspace.Target(ref)` returns a `Handle` over every branch
  element of one address: outside `mc:AlternateContent` the element itself;
  inside one, the element in each Choice and the Fallback with the same id
  and ordinal within its branch. A branch without a counterpart fails the
  target (`ErrBranch`); nested `mc:AlternateContent` is refused for writes.
  Handle mutators (`SetAttr`, `RemoveAttr`, `ApplyEach`, `Ensure`) resolve
  their paths in every branch first and change nothing unless all have
  them; paths cannot step into another object.
- `Target` declares the object (every branch) as a target;
  `SlideContainer` and `Container` declare containers for add, delete and
  reorder; `DeclarePart` declares a whole part (relationships, content
  types, media).
- `Workspace.Verify`, run by `Tx.Commit`, compares the working copy with
  the part as stored in the file, so it needs no snapshot and sees changes
  made by any means. A changed part must be declared. In a changed part
  with a shape tree, units (the slide root, the shape tree, each object,
  each object-level `mc:AlternateContent` and its branches) are compared by
  their own bytes, nested units replaced by markers naming them by their
  original byte offset (`tree.Node.SpanIn`): an undeclared unit keeps its
  start tag, content and child list; a target may change only its own
  content, a container only its child list; a removed unit must be a
  target. Bytes are compared, so a value set and set back is not a change
  (the tree's `Modified` stays set after A→B→A; `StartTagModified`
  compares bytes).
- Glue to an id several objects share is ambiguous: the read model
  resolves it to none of them (`Glue.Candidates`, an omission, no stale or
  dangling hazard) and `Workspace.ResolveGlue` fails with `ErrAmbiguous`
  naming every candidate. It never picks the first.

### Property codecs

- `internal/pptx/ops/prop` holds `Codec[T]{Name, Read, Write, Show}` (since
  P4 an alias of the edit core's `Codec`) and
  `Set`: when the current value shows as the wanted value, `Set` returns
  without touching XML (the round-trip rule decided in the displayed form:
  a box written back from the view differs from the stored EMU by up to 63
  EMU and is still a no-op); otherwise it writes, re-reads every branch and
  fails with `ErrInexpressible` unless each shows the wanted value.
- The transform codec is the first. Its read half is
  `derive.ReadTransform` over `derive.PlaceholderChain`, the same calls the
  read model makes; a law test checks, object by object, that its `Show`
  equals what the JSON view shows. `Show` uses the views' units (0.01 pt,
  or EMU) and shows a whole turn as 0.
- Writes go through `derive.Unplace` with each branch's own parent map,
  then round to whole EMU (halves away from zero) and to whole 60000ths,
  normalised to [0, 360°). Only attributes whose value changes are
  written; `flipH="true"` stays when true is wanted, and absent `rot` or
  flips stay absent for their defaults. New flips are written `1`.
- `object.move` maps the slide-space delta into each branch's child space
  and rounds it there, adding it to the stored offset: a move and its
  opposite cancel exactly, repeated nudges never drift, and a group moves
  with its children. The move fails unless every branch then shows the
  box moved by exactly the delta.
- A placeholder without a transform gets one (schema-ordered, through
  `Ensure`) on its first set or move, holding the moved inherited values;
  setting it to the inherited box is a no-op. A later move back keeps the
  inserted transform (it now stores the inherited values; the box origin
  becomes the slide), so that `[d, -d]` equals `[d]` then `[-d]`; for such
  objects move-and-back is identical in what is shown, not in bytes. A
  group without a transform is not given one: its child space is unknown.
- `derive.Unplace` now validates its result through `Place`. `FuzzUnplace`
  found that it measured skew in the group's child space, so under a
  strongly non-uniformly scaled rotated group it accepted a transform
  skewed 13° in slide space.
- `derive.ConnectorXfrm` inverts the connector endpoints: every tabulated
  connector path runs from the local top-left to the bottom-right (a test
  checks every preset), so box, rotation and flips place the endpoints. It
  keeps the stored rotation and flips when they still express the
  endpoints and the first segment, else uses rotation 0, or 90° for
  `first: "v"`, choosing between 0 and 90 in slide space under rotated
  groups. There is no connector codec yet.

### Schema-ordered insertion

- `internal/ooxml/schema/gen_schema.go` reads `pml.xsd`, `dml-main.xsd`,
  `wml.xsd` and `shared-commonSimpleTypes.xsd` from
  `OfficeOpenXML-XMLSchema-Transitional.zip` in Apache POI at commit
  1243387d (the commit pinned by `eval/corpus/fetch.sh`; SHA-256
  d3418752...04fc, `schema.ZipSHA256`, checked by the generator) and
  writes one table per vocabulary (see "Schema tables per vocabulary
  (P2)" below). The pml and dml tables cover the complex types M3 inserts into:
  `p:sp`, `p:cxnSp`, `p:pic`, `p:grpSp`, their non-visual properties,
  `cNvSpPr`, `cNvCxnSpPr` (stCxn, endCxn), `spPr`, `grpSpPr`, shape and
  group `xfrm`, `prstGeom`, `custGeom`, `ln`, `solidFill`, `txBody`,
  `bodyPr`, `a:p`, `pPr`, `r`, `rPr` and `endParaRPr`. Each is a list of
  slots in schema order; a choice (fills, geometries, dashes, joins,
  autofit, bullets, colours) is one slot; repeating slots are marked.
- `Handle.Ensure(parent, child)` is the only insertion path. It keeps an
  existing child; replaces a sibling from the same choice slot with a new,
  empty child; otherwise inserts before the first existing child the
  schema orders after it, else after the last it orders before it. It
  fails for parents whose type is not tabulated, children the schema does
  not allow there, repeating slots (runs, paragraphs, group children:
  M3 adds a placed insert for those), and parents whose only elements are
  unknown to the table. New elements reuse the namespace URI (transitional
  or strict) and prefix in scope.
- The same generator also tabulates attributes and simple types, from
  which plans are validated ("Schema values" under M3).
- The edit layer reads the tables through `internal/ooxml/schema`
  (`Slots`, `Find`, `ChildType`); it keeps no copy. An object element's
  complex type is the type the schema gives it as a child of
  `p:CT_GroupShape`.

### Laws

(Since P4 these laws run through the format-neutral harness
`internal/laws`; see "Edit core and law harness (P4)".)

Tests run over the hand fixtures in `make check` and, with
`PPTX_CORPUS` set, over every PowerPoint-native deck in
`$PPTX_CORPUS/manifest.jsonl` (`internal/pptx/laws`, `internal/pptx/ops`):

- Identity write: every shown transform written back as the view shows it,
  all in one transaction per deck, leaves the file's bytes and mtime
  unchanged; the codec shows exactly what the view shows.
- Inverse: a random nearby transform (moved, resized, rotated, flipped)
  set on every object reads back as set, under rotated and flipped
  groups, or fails with `ErrInexpressible`; the verifier accepts the
  result. `FuzzUnplace` checks the group-transform inverse.
- Untargeted bytes: random single-object plans leave every other object's
  bytes and every other part identical, and the model reads back the set
  value; a deliberately sneaky operation that touches an undeclared object
  is rejected and writes nothing.
- Atomicity: a failure at operation k of n, and at each save stage before
  the rename (first and second occurrence), leaves the file identical with
  no temporary file; a failure after the rename is not reported.
- Sequencing: move by d then -d in one plan writes nothing (shown-identical
  for inheriting placeholders, above); `[a, b]` equals `[a]` then `[b]`
  part for part.

Corpus run, 2026-11-12: 1024 native decks read (2 unreadable, 7 listed but
missing on disk), 2189 slides, 9820 objects (25 without a box, none
unwritable). Identity: 1024 one-transaction plans, all byte- and
mtime-identical, codec and view agreeing on every object. Inverse: 7820
random sets read back as set; 1975 failed with `ErrInexpressible`, 445 as
skew (rotated boxes under non-uniformly scaled groups) and 1530 because
rounding to whole EMU in a group's child space moved what is shown by
0.01 to 0.2 pt (child spaces coarser than slide EMU); none was written
wrongly. Untargeted: 1901 single-object plans (16 more inexpressible),
no untargeted byte changed. Sequencing: 2169 plans, 409 of them
move-and-back of inheriting placeholders. The run found one class of
bug, fixed: ink `contentPart`s whose `mc:Fallback` picture stores no
transform (POI's stress013), now given one per branch.

## Write operations (M3)

Settled while building the primitive writes, 2026-11-12. None of these was
checked against PowerPoint; the task outputs are ready for `pptoracle
smoke`. Text (`html`, `text.set`, `text.replace`) is in "Text writes
(M3)" below; group operations and paths in M4; slides in M5.

### Plans and the edit result

- `pptx apply deck.pptx plan.json|- [--dry-run] [-o out.pptx]`. A plan
  names one slide; operations run in order against the working state and
  every target (`s17`, `s17~2`, `$alias`) resolves when its operation
  runs. A plan for several slides is several plans; no task needed more.
- Fields take the form `pptx read --json` shows them in, so any shown
  value can be pasted back: `fill` is `"none"`, a colour or `{"type":
  "gradFill"}`; `line` is `"none"` or `{w, color, dash, cap, head, tail}`
  with arrows as `"triangle w=sm len=lg"`; `geom` and `adj` as shown;
  connectors take `from`, `to`, `first`, `start` and `end`; glue is
  `"s12:3"`, `"$alias:1"`, `"#17:3"` (a raw id, as shown for dangling
  glue) or `"none"`. The pre-M3 spec shapes (`{"none": true}`,
  `{"color": {...}}`) are gone.
- Text takes the `html` the view shows: `text.set {target, html}`,
  `text.replace {target, find, with, all}` (`all` optional; `find` must
  not be empty; `with: ""` deletes), and `html` on `object.add` (shapes
  only, written after every other field) and `object.set` (after the
  other fields). `html` and `with` are required where they appear; `""`
  is a value (one empty paragraph, or a deletion), not an absence.
- `internal/pptx/apply` runs the plan in an `ops.Tx`, takes a snapshot
  (`Tx.Snapshot`, now through `plan.Tx.Finish`: the commit checks, then `SaveAs` to a temporary file,
  without finishing the transaction) and reads input and snapshot through
  the read model. It is outside `internal/pptx/ops`, which never sees the
  model. The result, printed as JSON:
  - `aliases`: alias to short id;
  - `changed`: each new or changed object exactly as the JSON view shows
    it. An object is changed when its own bytes differ (a group without
    its children's bytes) or when its paint order moved relative to the
    others (outside a longest increasing run);
  - `deleted`: input ids that are gone;
  - `hazards`: every hazard the read model finds on the slide after the
    plan, `new` when the input had none of that kind on that object.
    Operations never compute or fix hazards; glue and endpoints the agent
    gives are written as given, and a mismatch is a `stale-connector`;
  - `parts`: the parts the plan changed.
  `--dry-run` prints the same result and writes nothing; any failure
  prints the error and writes nothing.

### Codecs

Each codec reads with the same derive call the read model makes and
shows through `internal/pptx/show`, which the JSON view also uses, so the
value shown and the value a write compares cannot diverge. To make that
true, the model's fill, line and geometry reading moved into `derive`
(`ColorCtx` with `SlideColorCtx`, `ReadFill`, `ReadLine`, `ReadGeom`) and
the view's colour, fill, line, arrow and adjust formatting into
`internal/pptx/show`; `--detail full` JSON and SVG stayed byte-identical on all
2260 slides of 1031 native corpus decks.

- Geometry: a preset name and its adjust values, written to the object's
  own `a:prstGeom` (inserted through `Ensure` for a placeholder that
  inherits its geometry). `adj` updates values by name and keeps the
  rest; a new preset starts from the values given (the old preset's mean
  nothing to it); new guides are appended in name order. `avLst` is
  written only when there are values. `custGeom` is read-only until M4;
  `"geom": "custom"` written back is a no-op.
- Fill (shapes and groups): `none` or solid, written locally; `p:style`
  stays. Scheme colours are written as references with their modifiers
  in the order given; an `rgb`/`hex` colour as `srgbClr` in upper case.
  The six colour types (`scheme`, `rgb`, `sys`, `preset`, `hsl`, `scrgb`)
  are written alike, each with modifiers (fills and line colours share
  one writer); an element of the kind given is kept, so the file's
  reference type stays unless the plan names another. A system colour's
  `lastClr` (the displayed value PowerPoint caches) is kept when the plan
  names the same system colour, else is the `hex` given without
  modifiers (as `text.set` writes it), else is removed.
  A `hex` next to a reference is the derived value and must match the
  slide's resolution, else the write fails naming both. Gradient,
  pattern and picture fills are shown by type, writable back unchanged,
  and replaced only by an explicit `none` or solid fill.
- Line (shapes, connectors, pictures): per property. A write compares
  each property with what is shown and writes only those that differ,
  into the object's own `a:ln`, so a line from `lnRef` keeps its style
  and gains a local override (`<a:ln w="38100"/>` before `p:style`).
  Inherited values cannot be unset (there is no way to say "inherit"
  without deleting someone else's choice); custom dashes and non-solid
  line fills are writable back unchanged only; setting `w`, `dash`,
  `cap` or arrows on a line that is `none` fails until a colour is given.
- Glue: `a:stCxn`/`a:endCxn` id and site, inserted or removed. Glue to an
  id several objects share fails (`edit.ErrAmbiguous`); the endpoints are
  never moved.
- Endpoints: `derive.ConnectorXfrm` under each branch's parent map, then
  whole EMU. A field not given keeps the value shown; an elbow
  connector keeps its first-segment direction unless `first` is given.
  Adjust values are kept, so elbows stay at the same fractions of the
  box. `elbows` are writable back as shown; moving them is done through
  `adj` (an inverse from elbow points to adjust values is not built).
- Name: `cNvPr@name` in every branch.
- Text body properties (2026-11-13; read since M2 but not writable,
  although Properties lists them): `"text": {"anchor", "wrap",
  "insets": [l, t, r, b]}` (left, top, right, bottom; not CSS order;
  since 2026-11-18 also the named form `{"left","top","right","bottom"}`
  with any subset, after an agent wrote CSS order and put 230 pt into
  bIns of a 46 pt box; the `inset-overflow` hazard reports insets that
  leave no room, on changed shapes only, as a report, not a refusal:
  such insets are schema-valid and the tool derives facts, never
  decides), the form `--detail full` shows, on
  `object.set` and on `object.add` with `html`. The read half,
  `derive.ReadBodyAttr` over the placeholder chain (values found nowhere
  are those the specification implies, origin `spec`), moved out of the
  read model, which now calls it too. A write compares property by
  property and sets only those that differ from what is shown, as
  attributes of the shape's own `a:bodyPr` (through the Handle in every
  branch); the rest of `a:bodyPr` keeps its bytes, and an inherited
  value cannot be unset. Values are checked against
  `ST_TextAnchoringType`, `ST_TextWrappingType` and `ST_Coordinate32`
  (insets in whole EMU) at compile. Only `html` creates a text body, so
  the properties are written after `html`, and a shape without a text
  body and no `html` fails (`prop.ErrNoTextBody`). Extended 2026-11-13
  to autofit, vert, rot, columns and the flags ("Text writes (M3)").
- Non-visual properties (2026-11-13): `descr` (alternative text) and
  `title` on `cNvPr` of every writable object kind, shown when not empty,
  `""` removing the attribute; `hidden` (shown since M2, now writable)
  and a shape's `txBox` (`cNvSpPr@txBox`), shown as `true` and written
  `1`, `false` removing the attribute (the schema default; graphic
  frames show `descr` and `title` but stay read-only). The read halves
  are the read model's (`derive.AttrBool` with the schema default false).
  `txBox` on a connector fails at compile.
- Connector fill (2026-11-13): connectors were refused fills by design
  ("connectors have no fill": every tabulated connector path is
  unfilled, so a fill is never drawn). PowerPoint nevertheless
  writes `a:noFill` in a connector's `spPr`. The read model and the fill
  codec now read a connector's own fill (its `spPr` only: a style's
  fill reference shows nothing, and no fill is no value, not an
  omission), and a plan can set `"fill": "none"`; any other fill on a
  connector is refused at compile and by the codec, so the design
  decision stands for everything a connector does not already hold.

Laws (`internal/pptx/laws/m3_test.go`, fixtures in `make check`, corpus with
`PPTX_CORPUS`): codec and view agree object by object; every writable
property written back in the view's form, all in one transaction per
deck, leaves bytes and mtime unchanged; new fills, lines, presets and
endpoints read back in the view as set or fail with `ErrInexpressible`;
single-operation plans leave every other part and every other object's
own bytes identical.

Corpus run, 2026-11-12: 1024 native decks, 9820 objects, all targetable.
Codec and view agreed on every shown property (geom 8624, name 9054,
fill 5762, line 5745, endpoints 316, start 73, end 72). Identity: 30454
fields written back in one transaction per deck, all byte- and
mtime-identical. Inverse: 20791 sets read back as set (fill 5762, geom
6129, line 8638, endpoints 262), none inexpressible; 3 refused with
`ErrBranch` (an `mc:Choice` shape whose `mc:Fallback` has no `spPr` to
take the same line). Single-operation plans on 1308 sampled objects
(add shape, add connector, delete, duplicate, reorder, set fill 1140,
set line 1286; 3 refused as inexpressible): no other part or object
changed. Duplicate-then-delete was a pure id rename 1308 times;
add-then-delete wrote nothing 1308 times.

### Operations

- `object.add` (shape or connector) starts from templates trimmed from a
  PowerPoint 16 deck (`internal/pptx/ops/fragments`, provenance in
  `internal/pptx/ops/set.go`): the non-visual properties and an empty `spPr`.
  Everything else comes from the plan through the codecs. Required, else
  the plan fails at compile naming the field: `name` (DrawingML requires
  `cNvPr@name`; `""` is allowed), `geom`, and `box` for shapes or `from`
  and `to` for connectors, plus `first` for elbow connectors. Nothing
  else is written: no `p:style`, no fill or line unless given, no text
  body unless `html` is given, no `a16:creationId`. A new object goes to
  the front of the slide's shape tree (PowerPoint's insertion order);
  `object.reorder` moves it. Pictures are added too (2026-11-13; see
  "Pictures" below). A shape with `html` gets `p:txBody` with an empty `a:bodyPr`
  (no `a:lstStyle`, which is optional) through `Ensure`, then its
  paragraphs through `text.Set`; `html` on a connector fails at compile.
- `object.set`: fields in a fixed order (name, geometry, transform or
  endpoints, glue, fill, line, then `html` through `text.Set`, then the
  body properties `text`); a connector takes `from`/`to` or `box`, not
  both.
- `text.set` and `text.replace`: `text.Set` and `text.ReplaceText` on the
  target's Handle (below). Like every operation they report the target in
  `changed` when its bytes differ, so the result shows the new `html`.
- `object.move`: unchanged from the foundations.
- `object.delete`: removes the object, a group with its children, or the
  `mc:AlternateContent` around an object that is alone in each branch.
  Connectors glued to it are untouched (`dangling-glue` in the result).
  Media its pictures (a group's included) used is released as an image
  replace releases it ("Pictures" below).
- `object.duplicate`: copies the object (or its own
  `mc:AlternateContent`) immediately after the original in the same
  container, before any whitespace, so that deleting the original leaves
  the copy in its place. Each distinct object id in the copy gets a new
  id from `NextID` (branches stay paired), glue between objects inside
  the copy follows the new ids, glue to outside objects is kept, each
  `a16:creationId` gets a new random GUID, and every other extension,
  name and relationship id is copied, so pictures share media. Names are
  not changed: PowerPoint renames copies, but a new name is a choice.
- `object.reorder`: front or back of the object's own container, or
  before or after another object in the same container; never into
  another group. A move to where the object is changes nothing.
- Read-only objects (2026-11-13; the coverage tracker found graphic
  frames accepting name, transform, move, delete, duplicate and
  reorder): every operation that writes an object (`object.set`,
  `object.move`, `object.delete`, `object.duplicate`, `object.reorder`,
  `text.set`, `text.replace`) refuses a graphic frame (chart, table,
  SmartArt, OLE) or content part (ink) with `ops.ErrReadOnlyObject`,
  as the Objects table says. The check runs when the operation resolves
  its target, before it changes anything, and the plan is all or
  nothing; it cannot run in `Compile`, which does not open the deck and
  cannot know what an alias will name. Such objects can still be named
  as a glue end or as the `ref` of a reorder, which writes the other
  object only. Pictures keep move, resize, delete and duplicate, and
  also name and reorder: z-order is part of the transform the
  Properties list gives ("move" in depth), and since `object.duplicate`
  copies names unchanged, renaming the copy is what tells it apart, so
  both follow from what the Objects table grants. (Geometry and line on
  pictures, which the M3 codecs already allowed, are unchanged.)
- Add then delete in one plan writes nothing. The id counter question:
  within a plan ids are never reused, but `NextID` is recomputed from the
  file, so a later plan can give a new object the id a deleted one had.
  Nothing in the slide refers to a deleted id except dangling glue, and
  `NextID` already counts glue ids, so such glue never attaches to the
  new object.

### Placed inserts

`edit.Handle.Ensure` cannot fill repeated slots. The placed inserts,
also in `schema.go` (the one file of the edit layer allowed to insert, so
the architecture test is unchanged), say which occurrence:
`Handle.AppendEach` appends at the end of a repeated slot inside an
object (guides, colour modifiers), after the last child of the same or an
earlier slot and before any later one; `Workspace.InsertObject`,
`MoveObject` and `DuplicateObject` place objects at an `edit.Anchor`
(`Front`, `Back`, `Before(ref)`, `After(ref)`), with the ends of a shape
tree or group taken from the `CT_GroupShape` table (after `grpSpPr`,
before `extLst`; object-level `mc:AlternateContent` counts as an object).
They declare the container, so the verifier holds them to its child
list. The schema table now also covers `CT_GeomGuideList`,
`CT_NonVisualDrawingProps` and all six colour types (`CT_SRgbColor`,
`CT_SchemeColor`, `CT_SystemColor`, `CT_PresetColor`, `CT_HslColor`,
`CT_ScRgbColor`; the last four added 2026-11-13, when modifiers on
system and preset colours failed as untabulated), regenerated from the
same pinned schemas. `Handle.ReplaceParagraphs`
(text, below) is the last placed insert, also in `schema.go`; the
architecture test's rule did not change, only its wording, which now
names `schema.go` rather than `Handle.Ensure` alone.

### Schema values

Added 2026-11-13, after the coverage tracker found that the geometry,
line and colour codecs wrote any value as given (`"geom": "notAShape"`,
dash `"foo"`, arrows `"foo"`/`"huge"`, unknown colour names).

- `gen_schema.go` (same pinned zip, same SHA-256 check) also writes
  each vocabulary's attribute table, the attributes of every tabulated
  complex type and of its children's types with their simple types, and
  its simple-type table, each
  of those simple types resolved through its restriction chain (the
  built-in it ends in, union members, enumeration, inclusive integer
  bounds, patterns, lengths), reading `shared-commonSimpleTypes.xsd` for
  the `s:` types. No value list is written by hand: the text grammar's
  alignment, autonumber, underline, scheme-colour and modifier lists are
  gone too.
- `schema.CheckAttr(type, attr, v)` (`edit.CheckAttr` forwards to it)
  checks a value against an attribute's type; `edit.CheckColor` checks a colour's name or components, a system
  colour's `lastClr` and each modifier (a child the colour type allows,
  with a `val` exactly when its type has one, in that type's range).
  Errors wrap `schema.ErrSchema` (also `edit.ErrSchema`) and name the type and some valid values or
  the bounds, for example `geom: value outside the schema: "notAShape" is
  not a:ST_ShapeType (want one of line, lineInv, triangle, ... (187
  values))`.
- `Plan.Compile` checks every value `object.add` and `object.set` would
  write, and parses every `html` (`text.set`, `object.add`,
  `object.set`), before the deck is opened, so a bad value fails the plan
  and nothing is read or written. Validated: `ST_ShapeType` (geom),
  `ST_PresetLineDashVal`, `ST_LineCap`, `ST_LineEndType`,
  `ST_LineEndWidth`, `ST_LineEndLength`, `ST_LineWidth` (0 to 20116800
  EMU, after rounding the plan's units), `ST_SchemeColorVal`,
  `ST_SystemColorVal`, `ST_PresetColorVal`, `s:ST_HexColorRGB` (rgb, hex,
  `lastClr`), `ST_PositiveFixedAngle` and `ST_Percentage` (hsl and scRGB
  components), each modifier's type (`ST_PositiveFixedPercentage`,
  `ST_FixedPercentage`, `ST_PositivePercentage`, `ST_Percentage`,
  `ST_PositiveFixedAngle`, `ST_Angle`), `ST_Coordinate` and
  `ST_PositiveCoordinate` (box and endpoints, slide-space EMU),
  `xsd:unsignedInt` (glue site) and `ST_DrawingElementId` (raw glue ids);
  in the text grammar `ST_TextAlignType`, `ST_TextAutonumberScheme`,
  `ST_TextUnderlineType`, `ST_TextFontSize`, `ST_TextIndentLevelType`
  and the colour types as above; for body properties
  `ST_TextAnchoringType`, `ST_TextWrappingType` and `ST_Coordinate32`.
  The move fields `dx` and `dy` (object.move, object.duplicate) are
  bounded by `ST_Coordinate` and, with `units: "emu"`, whole; `path`
  points and `custom` lengths by `ST_Coordinate`; `name`, `descr`,
  `title` and text.replace's `with` hold only XML characters; an `as`
  is a valid alias defined once per plan. `rot` is not bounded: it is
  stored modulo 360 (`geom.NormDeg`), the form read shows, so `-90` and
  `270` write the same bytes. The transform codec also refuses, as
  `ErrInexpressible`, a child-space value too large to round to an
  int64, so no arithmetic wraps (hunt finding 10).
  The exception is a text value in the grammar's form whose schema
  range rejects it (`text.RangeError`: spacing, margins, indent, tab
  size, bullet size, start number, font size, baseline, letter
  spacing): a file may already store one, and read shows it as stored,
  so `text.ParseEdit` (text.set, slide.set_speaker_notes, object.set) reads it
  and the builder checks each value only where it writes it, that is
  where the paragraph or run it lands on (or carries its properties
  from) holds another; there it is refused, `invalid_operation` at
  `ops[n].html` (contract section 10; hunt-docx-pptx finding 9).
  object.add parses with `text.Parse`, which refuses it with the plan.
  The same split covers every value read can show that a new write may
  not hold (hunt-docx-pptx follow-up, pptx-sendback-2): an
  enumeration value the schema does not list (algn, u, strike, the
  autonumber scheme, a tab stop's algn), a level past 9, a non-numeric
  startAt, an empty bullet character, a negative font size or tab
  position, a language tag with a space, and a colour `colorCheck`
  refuses (schema names, modifiers, phClr, an sRGB value of other than
  six hex digits). Each check returns the shown form with a
  `RangeError`; `ParseEdit` keeps it and the builder runs the same
  check (`schemaValue`, `level`, `checkLang`, `colorCheck`,
  `tabStops`) only where it writes. object.set fields follow it too:
  `checkFields` records a field's schema fault (`edit.ErrSchema`,
  `ErrPlaceholderColor`) in `Set.Kept` instead of failing the plan, and
  `fields.keptField` runs that field's write and refuses it, a
  `RangeError` with `Field` set (invalid_operation at
  `ops[n].<field>`), if it changed the object's XML: identity writes
  are no-ops through the codecs, so a value the object holds passes.
  The corpus sweep `TestSendBackCorpus` (internal/pptx/apply) sends
  read's html, notes and --detail full fields of every object back.
  Not typed by the schema, so not limited: adjust-value formulas
  (`ST_GeomGuideFormula` is a string), names, typefaces, bullet
  characters. The tool's own words (`"custom"` geometry and dashes,
  fills shown by type, `first`) keep their own checks.
- The codecs check again before each attribute they write, so a caller
  that bypasses plans cannot write outside the schema either; a
  transform whose stored values (in the object's own child space) fall
  outside `ST_Coordinate`, `ST_PositiveCoordinate` or `ST_Angle` fails
  with `ErrInexpressible`.
- A value outside the schema that a non-conforming deck already holds is
  shown, but cannot be written back through a plan: leave the field out.
- `phClr` is in `ST_SchemeColorVal` but is the placeholder colour of a
  theme's style matrices (the colour a style reference supplies), so a
  plan colour of `phClr` (fill, line colour, `color:var(--phClr)` or
  `data-color` in HTML) is refused at compile (`edit.CheckSlideColor`,
  also checked by the colour writer). The views never show it on a
  slide: a style's `phClr` is shown resolved. No slide of the 1312 corpus
  decks holds a literal `phClr`.
- Corpus run, 2026-11-13, after these fixes (1024 native decks): the
  stricter values broke no identity law; codec and view agreed on 7492
  text bodies' properties; identity wrote back 37946 fields (body
  properties included) byte- and mtime-identically; 7491 body-property
  sets read back as set; 1111 single-object body-property plans left
  every other object and part unchanged. The transform laws now skip
  the 766 graphic frames, which plans refuse.

### Pictures

Settled 2026-11-13 while building picture writes (`internal/pptx/ops/picture.go`,
`internal/pptx/ops/prop/picture.go`, `internal/pptx/derive/picture.go`). None of
these was checked against PowerPoint; the smoke pairs are ready for
`pptoracle smoke --all`.

- What the views show of a `p:pic`, each only where the file says it:
  `image` (the `a:blip` `r:embed` target part, as before), `svg` (the
  target of the SVG extension's `asvg:svgBlip`), `media` and `svgMedia`
  (`{"type", "sha256", "px"}`: the part's content type from the
  package, the SHA-256 of its bytes and, for PNG, JPEG and GIF, the pixel
  size from the header through the standard library's decoders; `px` is
  otherwise omitted with the reason as `media.px`, as for EMF and WMF),
  `crop` (`a:srcRect`), `fit` (`stretch` or `tile`), `fillRect` (the
  stretch's `a:fillRect`) and `locks` (`a:picLocks` flags that are set,
  `{"noChangeAspect": true}`). The SVG view carries them as `data-svg`,
  `data-media`, `data-svg-media`, `data-crop`, `data-fit`,
  `data-fillrect` and `data-locks`, and draws the image as a nested `svg`
  whose viewport is the box (inset by the fill rectangle) and whose
  `viewBox` is the cropped part of the image in fractions, holding an
  `image` stretched over the unit square (`preserveAspectRatio="none"`),
  so the crop clips it; rotation and flips go on an enclosing `g`, and a
  tile is drawn stretched (`data-fit` is authoritative).
- Crop and fill rectangle are `[l, t, r, b]` in percent of the image (of
  the box for `fillRect`), exact to 0.001%: `a:ST_Percentage` stores
  1000ths of a percent, and `show.Percent` prints them exactly rather
  than through the views' 0.01 rounding (33333 is 33.333; PowerPoint's
  own crop of a third). PowerPoint's Crop pane shows lengths derived
  from these and the frame instead; lengths would change with the box
  and need rounding both ways, so the view shows the stored fractions.
  Negative values (padding) are shown and written. Strict decks' `"33.333%"`
  form reads the same.
- `crop` and `fillRect` are shown exactly when their element is present
  (absent attributes are 0, the schema default), so `<a:srcRect/>` shows
  `[0,0,0,0]` and no `a:srcRect` shows nothing. Absent and empty mean
  the same, but showing presence keeps write-back a no-op on both forms;
  `crop: [0,0,0,0]` on a picture without one inserts an empty
  `a:srcRect`, and sides written 0 are removed. `a:stretch` without
  `a:fillRect` fills the box (the specification's text for `stretch`);
  PowerPoint 16 writes `<a:stretch><a:fillRect/></a:stretch>` for an
  uncropped picture and `<a:stretch/>` for a cropped one (059 deck
  below), and the view shows each as it is. A fill mode that becomes
  `stretch` is written in the uncropped form, with an empty `a:fillRect`,
  unless the plan gives `fillRect`. `tile` is read-only: its offset,
  scale, alignment and flip are not modelled, so it is writable back
  unchanged only; the fill mode cannot be unset.
- `locks` on a plan sets the flags given (`true` writes `"1"`, adding
  `a:picLocks` through `Ensure` when there is none; `false` removes the
  attribute, false being the schema default) and keeps the others; the
  flag names are checked against `a:CT_PictureLocking` at compile.
- `object.add` with `kind: "picture"`: required `name`, `box` and
  `image`, else the plan fails at compile naming the field. Optional:
  `geom` and `adj`, `rot` and flips, `line`, `svg`, `crop`, `fit`,
  `fillRect`, `locks`. Nothing else is written: no `a:prstGeom` unless
  `geom` is given (the schema does not require one), no fill mode unless
  `fit` is given, no `a:picLocks` unless `locks` is, no
  `a16:creationId`. `fill`, `html`, `text` and connector fields fail at
  compile. Plans that want what PowerPoint writes give `geom: "rect"`,
  `fit: "stretch"` and `locks: {"noChangeAspect": true}`; whether
  PowerPoint renders a picture without geometry or fill mode as it
  renders PowerPoint's own is for the smoke (`connectors--add-bare`).
  The template (`internal/pptx/ops/fragments/pic.xml`) is trimmed from
  ShapeCrawler's `ShapeCrawler.Tests/Assets/059_crop-images.pptx`
  (PowerPoint 16.0000, powerpoint_native in the manifest), slide1's
  `p:pic` "None": `p:nvPicPr` (`p:cNvPr`, an empty `p:cNvPicPr`,
  `p:nvPr`), `p:blipFill` with an empty `a:blip`, an empty `p:spPr`.
- `image` and `svg` take a part of the deck as the views show it (writing
  the part shown is a no-op; another image part of the deck is
  embedded as it is) or a local file (relative paths against the working
  directory); a value naming both a part and an existing file is refused.
  The format comes from the bytes, never the file name: PNG, JPEG and
  GIF by signature, and their header must decode (the pixel size above);
  SVG as a well-formed XML document whose root is `svg` in the SVG
  namespace. `image` must be PNG, JPEG or GIF; an SVG given as `image`
  fails naming `svg`. `svg: "none"` removes the extension.
- Media parts: bytes whose SHA-256 equals a part under `/ppt/media/` with
  the format's content type reuse that part (listed once per
  transaction); otherwise a new part `/ppt/media/imageN.<ext>`, N one
  more than the largest `imageN` there or targeted by any relationship of
  the package, a dangling one included (PowerPoint's naming, numbered
  across extensions), with the content-type `Default` for the extension
  added when the deck has none (an `Override` only if a `Default` gives
  another type). Extensions and types are those of the PowerPoint-native
  corpus decks: `png` `image/png` (180 decks), `jpeg` `image/jpeg` (948;
  PowerPoint names JPEG media `.jpeg`), `gif` `image/gif` (16), `svg`
  `image/svg+xml` (12). The slide reuses its existing image relationship
  to the part (PowerPoint shares one between pictures of one image), else
  gets the next free `rIdN` with the image relationship type of the
  slide's own namespace (from an image relationship it has, else its
  layout relationship's type with `image` for `slideLayout`; PowerPoint
  uses the image type for SVG parts too) and a relative target
  (`../media/image3.png`). New parts, the slide's relationships and the
  content types are declared to the verifier as whole parts.
- SVG: written exactly as PowerPoint 16 writes it in the 059 deck, the
  only form in the corpus (11 slides with `svgBlip`): the main `a:blip`
  embeds the raster fallback, and its `a:extLst` holds `<a:ext
  uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}"><asvg:svgBlip
  xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main"
  r:embed="rIdN"/></a:ext>`, appended after any other extension
  (`Handle.AppendExt`, a placed insert in `edit/schema.go`; `a:extLst`
  through `Ensure`). The fallback is the
  agent's: `image` is required with `svg`, and the tool never rasterises
  (the standard library has no SVG renderer, and a fallback of its own
  making would be a decision). Replacing `image` on a picture that shows
  an `svg` without giving `svg` fails: PowerPoint would go on showing the
  old SVG over a new fallback, so the plan gives the new SVG, the shown
  part to keep it, or `none`.
- Replace: `object.set` `image` or `svg` sets the `r:embed` through the
  `prop.Image` and `prop.SVG` codecs (in every `mc` branch; a picture
  whose other branch is not a `p:pic`, such as a 3D model's graphic frame
  with a picture fallback, fails with `ErrBranch`), keeping the frame,
  crop, effects, extensions and everything else. Then, for each id the
  picture embedded before, the slide's relationship is removed when no
  attribute anywhere in the slide part holds the id any more, and its
  target part is deleted when no relationship of any part in the package
  targets it (the rule `slide.delete` states for media). A duplicate
  shares the relationship, so replacing either picture leaves the other
  and the shared media as they were.
- Delete (added 2026-11-13, after review): `object.delete` releases the
  media of every picture it removes, the object itself or any picture
  inside a deleted group, in every `mc` branch, by the same rule: each
  image and SVG relationship id those pictures embedded loses its slide
  relationship when no attribute left in the slide holds it, and the
  target part goes when no relationship in the package targets it. A
  duplicate or any other picture, slide or layout still using the part
  keeps it. Only picture blips are released; other relationship ids
  inside a deleted shape (hyperlinks, say) are left as they were.
- A content-type `Default` that a plan added for new media is removed
  again when the plan deletes the last part with that extension, so that
  adding and deleting pictures in one plan leaves the package
  byte-identical (the relationships part and the content types return to
  their original bytes; added parts that are deleted are never written).
  A `Default` the deck had before the plan is never removed, even when
  the plan deletes the last part using it: it belongs to the deck, and a
  `Default` without parts is harmless. `Override`s go with their part
  (`opc.DeletePart`), as before.
- Picture fills of shapes (`a:blipFill` in `p:spPr`) stay out of scope:
  shown by type with raw XML, replaced only by `none` or a solid fill.
- The edit schema table now also covers `CT_BlipFillProperties`,
  `CT_Blip`, `CT_StretchInfoProperties`, `CT_OfficeArtExtensionList` and
  `CT_NonVisualPictureProperties` (and with them the attribute types of
  `CT_RelativeRect`, `CT_PictureLocking`, `CT_TileInfoProperties`),
  regenerated from the same pinned schemas. New edit mutators:
  `SetRelAttr` (a relationship-id attribute in the namespace in scope),
  `SetExtRelAttr`, `RemoveExt` (with the `a:extLst` when it empties) and
  the placed insert `AppendExt`.
- Laws (`internal/pptx/laws/pictures_test.go`, fixtures in `make check`,
  corpus with `PPTX_CORPUS`): the picture codecs show what the view
  shows; every picture field written back as shown, in one transaction
  per deck, leaves bytes and mtime unchanged; a new crop, fill rectangle,
  fit and locks read back as set and leave every other part and object
  unchanged; duplicate then replace the copy leaves the original's image
  and the shared media; replace in place removes the old media part
  exactly when nothing else refers to it, adds at most the new media
  parts and changes no other part or object; replace followed by a
  failing operation leaves the file's bytes and mtime unchanged; adding
  a PNG twice, a JPEG, a GIF and an SVG with its fallback shares one part
  for the twice-added PNG, adds no second relationship to a part, and
  leaves the four content-type `Default`s. Corpus run, 2026-11-13, 1024
  native decks (2 unreadable): 555 pictures; 2461 fields paired and
  written back identically; 243 inverse sets read back, and 12 inverse
  or replace plans refused (graphic-frame branches, a `p:pic` without
  `p:blipFill`, values inexpressible under groups); 233 replaces, the
  shared media kept after duplicate-and-replace all 233 times, the old
  media collected 174 times and kept 59 times because something else
  referred to it, never wrongly; 233 failing plans wrote nothing;
  picture adds on 1018 decks.
- Delete laws (added with the delete rule): deleting a picture removes
  its media exactly when nothing else refers to it, and otherwise the
  slide's relationships only lose entries and only media no relationship
  targets may go (the M3 untargeted check now allows exactly that, for
  every delete, groups included); adding a PNG twice, a JPEG, a GIF and
  an SVG with its fallback, duplicating one, then deleting all six in one
  plan leaves the file's bytes and mtime unchanged. Corpus run,
  2026-11-13: 237 picture deletes, media collected 177 times and kept 60
  times because still referenced, never wrongly; add-then-delete
  byte-identical on all 1018 decks where pictures can be added; the M3
  laws (1308 sampled deletes) pass under the widened check. The run found
  one bug, fixed: a new media part took the name `image5.png` that a
  relationship elsewhere in the deck already targeted although the part
  was missing (LibreOffice's `tdf169781.pptx`), so the new part became
  that dangling relationship's target and could not be collected. New
  media names now skip every `imageN` any relationship targets.
- Coverage: the registry claims crop, fit, fill rectangle, locks and the
  SVG extension (`a:extLst`, `a:ext`, `@uri`) as read-modelled and
  image, crop, fit, fill rectangle and locks as round-trip-law, checked by
  the probes (the probe picture now carries an SVG blip; the extension
  URI is probed with the SVG and useLocalDpi URIs). The wildcard content
  of the extension (`(a:CT_Blip)/a:extLst/a:ext/*`, where
  `asvg:svgBlip` sits) cannot be probed, since only a non-goal claim
  decides an `xsd:any`. The operation matrix gains `object.set` rows
  for `image, svg`,
  `crop, fit, fillRect` and `locks`, and `object.add` of a picture is
  implemented.

### Task self-check

`eval/plans/<task>.json` solves each Restyle, Move and align, Connect and
Insert task, written from `pptx read` output. Graded with `pptxbench
grade`, 2026-11-12, with text wired: all 19 pass (5 Restyle, 5 Move and
align, 5 Connect, 4 Insert) with no unintended change, no hazard and no
wrong object. The four Insert plans' `html` was written from the read
view before the text grammar existed and needed no change. The outputs
and their sources, named `<deck>--source.pptx` and `<deck>--<task>.pptx`,
are ready for `pptoracle smoke --all`; not yet opened in PowerPoint.
Re-run 2026-11-13 after the coverage fixes (schema validation, colour
types, body properties, read-only graphic frames, `phClr`): all 19 plans
apply unchanged and pass, with no unintended change, no new hazard and
no wrong object; a fresh set of source/output pairs was written for a
later smoke.

## Text writes (M3)

Settled while building `text.set` and `text.replace`
(`internal/pptx/ops/text`), 2026-11-12. None of these was checked against
PowerPoint; each says what it rests on.

### Grammar

- `text.set` takes exactly the HTML the read view emits (Read decisions
  (M2)), parsed strictly; anything else is an error naming the element,
  attribute or value, never dropped. Blocks are `<p>`, or `<ul>`/`<ol>`
  holding `<li>`; bare inline content is one paragraph (so `"Cache"`
  works), and whitespace between blocks is ignored. A line feed in the
  text is written as a space, as docx does, unless the body it replaces
  holds line feeds itself (`spaced`): pandoc's code blocks do, and an
  edit there must not join their lines. Paragraphs take
  `style="text-align:left|center|right|justify"`, `data-algn` (other
  `algn` values), `data-lvl` (1 to 9; levels are never nested lists),
  `data-bullet="none|picture"` on `<p>`, `data-char` on `<li>` in `<ul>`
  and `data-type` (an autonumber scheme) on `<li>` in `<ol>`. An `<li>`
  without them is an error, not a chosen bullet: the read view uses
  `<ul>`/`<ol>` only for paragraphs that set their own bullet, and `<p>`
  for inherited ones.
- Inline: text, `<br/>` (or `<br>`), `<b>`, `<i>`, `<u>` (`data-u` for
  underline types other than `sng`) and `<span>` with `style`
  (`font-weight:normal`, `font-style:normal`, `text-decoration:none`,
  `font-size:Npt`, `color:var(--scheme)|#RRGGBB|transparent`,
  `font-family:var(--theme-font)|'name'`), `data-color` and `data-fill`.
  Extended 2026-11-13 with paragraph spacing, margins, indents, tabs,
  direction, bullet font, size, colour and start, `<s>`, `<a>`, `lang`
  and more span properties ("Formatting, body settings and links",
  below). Formatting elements nest in any order and must not contradict each
  other (`<b>` inside `font-weight:normal`, two sizes). Only the five XML
  entities and numeric references are accepted; a bare `&` is an error.
- Font sizes round to hundredths of a point (`sz`), 1 to 4000 pt.
  `data-color` is the read view's written colour (`accent2 lumMod=75000`,
  `srgb:...`, `sys:...`, `prst:...`, `hsl:...`, `scrgb:...`, modifiers
  checked against CT_Color's transforms) optionally followed by the
  displayed hex. The displayed hex is derived: it is never written or
  compared, but `color:#X` beside a `data-color` must equal its hex, so a
  colour edited in one place and not the other is an error rather than
  a guess. A system colour is written with its displayed hex as
  `lastClr`, the value PowerPoint caches there and the views show.
- `text.Normalise(h)` is the parse rendered back: it canonicalises tag
  nesting (`b`, `i`, `u`, `span`), style order, list grouping and
  defaults (`data-lvl="1"` dropped), and merges adjacent unformatted text,
  whose run boundary HTML cannot show. Formatted runs keep their
  boundaries (`<b>A</b><b>B</b>` stays two runs). The law is
  `html(read(set(h))) == Normalise(h)` for display hexes that match the
  deck.

### What text.set keeps and carries

- `a:bodyPr` and `a:lstStyle` are never touched; only the range from the
  first `a:p` to the last is replaced. A shape without a text body gets
  `p:txBody` with an empty `a:bodyPr` (the schema requires it), through
  `Handle.Ensure`; connectors and pictures cannot hold text and fail
  there.
- Writing what the body shows is a no-op that touches no XML (colours
  compared as written). Otherwise paragraphs whose HTML is unchanged keep
  their bytes (a longest common subsequence of paragraph HTML).
- A changed paragraph is paired with the one it replaces: by order
  within each stretch between unchanged paragraphs when the counts agree
  (nothing says one was inserted), else by the order-keeping alignment of
  greatest text similarity (common prefix and suffix over the longer
  text, at least 0.3). Pairing by order alone shifted every paragraph's
  hidden formatting by one when an agent inserted a paragraph and edited
  the others, as the corpus law showed. A paired paragraph keeps its
  start tag and `a:endParaRPr`, and its `a:pPr` with only the shown
  properties (algn, lvl, bullet choice) set to what the HTML says: `marL`,
  `indent`, spacing, bullet font, colour and size, tabs and `defRPr` are
  carried. (Since 2026-11-13 margins, indents, spacing, tabs, direction
  and the bullet's font, size, colour and start are shown, so set; what
  is carried is `defRPr`, `fontAlgn`, the line-break flags and the parts
  of the bullet font HTML does not show.)
- Within it, runs whose HTML is unchanged keep their bytes (a common
  subsequence of run HTML), fields included. A new or changed run takes
  the `a:rPr` of the old run covering the position where it starts,
  positions mapped through the common prefix and suffix of the old and
  new paragraph text (inside the change, the run where the change
  starts, as typing does), with `b`, `i`, `u`, `sz`, the fill choice and
  `a:latin` set to what the HTML says and nothing else changed: `lang`,
  `altLang`, `dirty`, `kern`, `baseline`, `cap`, `spc`, `ea`/`cs`/`sym`
  fonts, effects, highlight and hyperlinks are carried (since 2026-11-13
  `lang`, `strike`, `baseline`, `cap`, `spc`, highlight and click
  hyperlinks are shown, so set). This is what
  PowerPoint does when formatting a selection; a carried value is the
  run's own, never a default. A run whose shown formatting is unchanged
  keeps its `a:rPr` bytes.
- A paragraph with no counterpart takes the `a:pPr` of the paragraph
  before it (after it, when first), shown properties set as the HTML
  says, as pressing Enter does, so an added bullet keeps the list's
  `marL`/`indent`/`buFont`. Its runs and its end get only what the HTML
  says (no `lang`, no `endParaRPr`): run properties belong to text, not
  to position.
- A changed or removed paragraph that holds content HTML does not show
  (an equation in `mc:AlternateContent`, or any element outside `pPr`,
  `r`, `br`, `fld`, `endParaRPr`) is refused (`ErrUnsupported`): keep its
  HTML unchanged, or remove it with `xml.set`. A picture bullet or a
  gradient, picture, pattern or group text fill can be kept where it is
  but not created from HTML (`ErrInexpressible`).
- Lost on rewrite, by construction: in a changed paragraph, empty
  unformatted runs and the boundary between adjacent unformatted runs
  (the merged run takes the first run's `a:rPr`), whitespace and comments
  between runs, and whitespace between paragraphs of a changed body. A
  new line break is a bare `a:br`.
- A field (`a:fld`) is a placeholder, `field:n`, as in vsdx: its text is
  PowerPoint's to write, and text that looks the same (`Page 3`) would
  make it plain without a word. `Run.Fld` numbers it beside `Run.Eq`;
  unlike an equation it has formatting, so it stands inside `<b>` or a
  span and only its `a:rPr` is written when that changes. `data-text` is
  left out of every comparison. In another branch with as many fields
  each keeps its own; one with none shows the text.
- New elements reuse the DrawingML prefix (transitional or strict) in
  scope at the `p:txBody`; with none, each new `a:p` declares `a`.
  Children go in schema order (the CT_TextParagraphProperties and
  CT_TextCharacterProperties tables, read through `edit.ChildOrder` from
  the generated `internal/ooxml/schema/dml_table.go` that `Ensure` uses,
  so there is one table), attributes in schema attribute order (kept in
  `internal/pptx/ops/text/schema.go`; the generated table holds children
  only). After writing, every branch is
  read back and must show the HTML, else `ErrInexpressible`.
- `mc:AlternateContent`: each branch is built from its own body and
  carries its own properties; a branch without a text body fails the
  operation. HTML the projected branch already shows (what `read`
  shows) touches no branch, even one that shows something else: an
  equation's choice and its picture fallback with one transparent space
  (POI's stress013, LibreOffice's import-mce and tdf129372), or a choice
  and fallback with different text (pandoc's equations.pptx). Sending
  `read`'s html back is a no-op; any other html makes every branch show
  it.
- Equations (`a14:m` children of an `a:p`; contract §7, accepted by the owner
  2026-12-16): a `Run` with `Eq`, its number among the body's equations in
  document order, shown as `<opaque data-ref="<at>/equation:n"
  data-kind="equation">`. `SetAt` resolves each placeholder's
  `data-ref` against the projected branch's equations (`RefError` for
  one naming nothing or named twice) and requires every equation sent
  back or in `delete` (`MissingError`); the builder writes a placed
  equation as the body's own `a14:m` bytes, so a move (within or across
  paragraphs) keeps it exactly, and leaves out the ones deleted. A
  paragraph holding one is no longer "hidden content". Another branch
  with byte-identical equations follows every edit. PowerPoint's
  fallback is a picture of the whole text (a picture fill, and one
  transparent space as text; all five in the corpus): it is left alone
  (`PictureFallback`), since text written there showed on top of the
  picture, and the plan reports `stale-picture`. A branch without the
  equations and no picture is written with the html's text alone. A
  delete or reorder is `ErrUnsupported` with either. The read-back check renumbers the wanted body's
  equations where they stand. The content is not shown: LaTeX needs
  `internal/docx/math`, which pptx may not import (a move to a shared
  package is proposed).

### text.replace

- Matches are found in the text the body shows, runs of a paragraph
  joined; `find` must be non-empty. No match is `ErrNoMatch`; more than
  one without `all` is `ErrManyMatches` (with the count); `all` replaces
  every non-overlapping match, left to right. Matches crossing a
  paragraph break, a line break, a field (`a:fld`, regenerated by
  PowerPoint) or content in `mc:AlternateContent` are `ErrCrossing`.
- The replacement goes in the run where the match starts, keeping its
  `a:rPr`; runs the match spans into are merged into it (removed, with
  what follows the match in the last kept). A line feed in the
  replacement (`\r\n` counts as one) splits that run around an `a:br`
  that carries the same `a:rPr`, so the line keeps its height; a line
  feed the run already held stays as it is. Every other run, paragraph
  and byte keeps its bytes. Replacing a text with itself checks the
  matches and touches nothing. Every branch must hold the same number of
  matches, but a picture fallback, which holds no text to match, is left
  alone and reported (`stale-picture`), as `text.set` does.
- `at: "document"` takes the texts `pptx find` searches as one text, in
  find's order: slide by slide, the shapes and table cells in paint order,
  then the speaker notes. `occurrence`, `all` and the refusal of several
  matches count through all of them, before anything is written. A text
  find leaves out because it cannot be read is left as it is; a chosen
  match that cannot be replaced in place refuses the plan, at `select`,
  naming where it is.

### Wiring

- `text.Object` is what the operations need from `edit.Handle`:
  `Branches`, `Elem`, `Ensure` and `ReplaceParagraphs(frags [][]byte)
  error`. `*edit.Handle` satisfies it; the text package's tests use a
  byte-splicing fake.
- `Handle.ReplaceParagraphs` (in `edit/schema.go`, the edit layer's one
  inserting file): in each branch with a non-nil fragment, the children
  of `p:txBody` from the first `a:p` to the last inclusive, whatever lies
  between them included, become the fragment's nodes; with no `a:p`
  they go after `a:lstStyle`, else after `a:bodyPr`. `a:bodyPr`,
  `a:lstStyle` and anything after the last `a:p` keep their bytes. A
  fragment must parse, with the prefixes in scope at the `p:txBody` (or
  declared on its own elements), as one or more `a:p` (the schema needs
  one) with only whitespace, comments or processing instructions
  between. Everything is checked in every branch before anything
  changes: a branch without `p:txBody` or `a:bodyPr` fails with
  `ErrBranch`, a bad fragment names the branch, and no branch changes.
  Like the other Handle mutators it changes only the object `Target`
  declared, so the verifier holds it to that object's own content.
- Plan specs are `ops.TextSetSpec {op, target, html}` and
  `ops.TextReplaceSpec {op, target, find, with, all}`, compiled to
  `ops.TextSet` and `ops.TextReplace`; the mirror spec types the text
  package carried while it stood alone are gone.

### Laws

Over the hand fixtures in `make check` and, with `PPTX_CORPUS` set, every
PowerPoint-native corpus deck (`internal/pptx/ops/text`, `internal/pptx/laws`).
Corpus run, 2026-11-12, 1024 decks (7 listed but missing, 1 unreadable):

- Agreement: the read model's HTML of all 7492 text bodies parses, is a
  fixed point of `Normalise`, and shows what `text.ReadBody` shows of the
  same `p:txBody`.
- Set round trip: an agent-like edit of every body (text appended, bold
  toggled, a scheme colour, alignment, a paragraph inserted), written
  into the deck and read back by the read model, shows `Normalise(h)` for
  7486 of 7492; the other 6 hold equations and are refused.
- Identity: building from the shown HTML is a no-op for all 7501 bodies
  (every branch). Forced rewrite of every paragraph from its own HTML
  keeps 11011 of 11496 paragraphs byte-identical; the others merge
  adjacent unformatted runs (369), drop whitespace between runs (86) or
  empty unformatted runs (30); 6 bodies with equations are refused. From
  HTML alone, with nothing carried, 1 of 11407 paragraphs comes out
  identical: almost every paragraph holds something HTML does not show
  (`endParaRPr` in 6615, then `lang`, `dirty`, spacing, bullet fonts,
  `cs` fonts), which is why carrying matters; 37 bodies cannot be built
  from HTML alone at all (8 picture bullets, 23 gradient or picture text
  fills, 6 equations).
- Through plans (`internal/pptx/laws/textops_test.go`, on the objects the M3
  laws sample, with `Handle.ReplaceParagraphs`), corpus run 2026-11-12:
  1121 `text.set` plans of the agent edit and 16 `object.set` `html`
  plans on shapes without text read back as `Normalise(h)`; 776
  `text.replace` plans (`all`); each left every other part and every
  other object's own bytes identical. Refused, not written: 30 replaces
  that cross a field or break, 3 sets on paragraphs holding equations.
  Atomicity: 1124 plans of a text.set followed by a failing operation
  left the file's bytes and mtime unchanged.
- Replace: 4228 single-run and 647 two-run replacements leave every other
  paragraph and run byte-identical, keep the starting run's `a:rPr`, and
  read back as the text replaced.

### Formatting, body settings and links (2026-11-13)

Added for text boxes and labels and for the
paragraph and run properties with corpus weight. None of it was checked
against PowerPoint; the smoke pairs are ready for `pptoracle smoke`.

- One reader and one renderer: the read model now projects a text body
  through `text.ReadBodyWith` (with a `text.Ctx` that resolves displayed
  colours through the slide's theme, recording failures as before, and
  hyperlink targets through the slide's relationships) and
  `text.Render`, instead of its own copy of the grammar. The agreement
  law still runs; it now checks the context-free reader against the
  model's. `internal/pptx/model` imports `internal/pptx/ops/text` (the reverse is
  still forbidden).
- Encoding: CSS in `style` where the property maps onto a CSS property,
  read with the DrawingML meaning; `data-*` attributes otherwise, as
  before. Lengths in HTML are always points, whatever `--units` says
  (font sizes already were). Values are exact: percentages and points
  are decimal renderings of the stored integers (`150000` is `150%`,
  `1250` hundredths of a point `12.5pt`), lengths in EMU are shown to
  0.01 pt and compared as shown, like the views' other lengths.

  | HTML | DrawingML (`a:pPr`) |
  | --- | --- |
  | `style="line-height:150%"`, `line-height:18pt` | `a:lnSpc/a:spcPct@val` (1000ths of a percent of single spacing), `a:spcPts@val` (100ths of a point) |
  | `margin-top`, `margin-bottom` (same two forms; the percentage is of a line, not CSS's width) | `a:spcBef`, `a:spcAft` |
  | `margin-left`, `margin-right`, `text-indent` (may be negative), `tab-size` (pt) | `@marL`, `@marR`, `@indent`, `@defTabSz` |
  | `data-tabs="36pt 72pt:ctr"` | `a:tabLst/a:tab@pos[@algn]`; a stop without a position shows no stops |
  | `dir="rtl"` / `dir="ltr"` | `@rtl` 1 / 0 |
  | `data-bu-font="'Wingdings'"`, `var(--mn-lt)`, `text` | `a:buFont@typeface`, `a:buFontTx` |
  | `data-bu-size="75%"`, `46.985%`, `12pt`, `text` | `a:buSzPct` (1000ths, as PowerPoint stores and read shows them, from 25% to 400%: the whole percentages either side are `a:ST_TextBulletSizePercent` values), `a:buSzPts`, `a:buSzTx` |
  | `data-bu-color` (the `data-color` syntax), `text` | `a:buClr`, `a:buClrTx` |
  | `data-start="3"` on `<li>` in `<ol>` | `a:buAutoNum@startAt` |
  | `lang` on `<p>`/`<li>` | the language of every run of the paragraph, when they all have the same one |

  | HTML | DrawingML (`a:rPr`) |
  | --- | --- |
  | `<s>`, `<s data-strike="dblStrike">`, `<span data-strike="noStrike">` | `@strike` |
  | `style="vertical-align:30%"` (negative for subscript) | `@baseline` (1000ths of a percent); no `<sup>`/`<sub>`, which would choose an offset |
  | `text-transform:uppercase`, `font-variant:small-caps`, `text-transform:none` | `@cap` all, small, none |
  | `letter-spacing:1.5pt` | `@spc` (100ths of a point) |
  | `background-color` with `data-highlight`, as `color` with `data-color` | `a:highlight` |
  | `lang` on `<span>` (`lang=""` for none inside a paragraph that has one) | `@lang` |
  | `<a href="..." title="...">`, outermost; `<a data-link="...">` | `a:hlinkClick`; see links below |

- Language: 12982 of 13207 corpus runs carry `lang`, so it is shown on
  the paragraph tag when every run of the paragraph has the same one,
  and on a run only where it differs; adjacent runs that differ in
  nothing but an equal language are merged (HTML cannot show the
  boundary). A run written without a language gets none: the tool does
  not guess one. Not shown, still carried: `altLang`, `dirty`, `err`,
  `kern`, `noProof`, `smtClean`, the `ea`, `cs` and `sym` fonts,
  `fontAlgn` and the East Asian line-break flags.
- What is shown is set: every property above moved from "carried" to
  "shown", so a paired or new paragraph or run has it set exactly as the
  HTML says (the round-trip law requires it). An agent that adds a
  bullet next to others restates the list's `margin-left`,
  `text-indent` and `data-bu-font`, as the read view shows them; the
  new paragraph still starts from its neighbour's `a:pPr`, so what HTML
  does not show (`fontAlgn`, `defRPr`, the bullet font's charset) is
  carried as before. Text written before these were shown loses them
  where its HTML is rewritten without them; the 19 task plans were not
  affected.
- Links: `href` is shown for an `a:hlinkClick` without `action` whose
  relationship is external; anything else shows as `data-link` (the
  action, `internal`, or `unresolved`) and can be kept but not created
  (`ErrInexpressible`). A new or changed link reuses an external
  hyperlink relationship of the slide with the same target (PowerPoint
  shares one among the runs of a link: 3 to 7 runs per relationship on
  slide 5 of `web/spade-standards-roadmap`) or adds one with the next
  free id and `TargetMode="External"`, its type the transitional
  `.../relationships/hyperlink` PowerPoint writes in the web decks (the
  base taken from the part's own relationship types, so a strict part
  gets the strict one). `r:id` uses the relationships prefix in scope, or
  declares `xmlns:r` on the element. A changed tooltip edits the
  element in place. After a `text.set`, each relationship a removed link
  referred to is deleted when no attribute in the relationships
  namespace anywhere in the part still names it (`edit.PartRels.Prune`),
  and the relationships part is declared to the verifier. `text.set`
  takes the part's relationships through `text.SetWith` and
  `edit.Handle.Rels()`; without them (`text.Set`) a link shows as
  unresolved and none can be created.
- Schema values: the new values are checked at compile against the
  generated tables (`ST_TextSpacingPercentOrPercentString`,
  `ST_TextMargin`, `ST_TextIndent`, `ST_Coordinate32`,
  `ST_TextBulletSizePercent`, `ST_TextFontSize`, `ST_TextTypeface`,
  `ST_TextBulletStartAtNum`, `ST_TextStrikeType`, `ST_Percentage`,
  `ST_TextCapsType`, `ST_TextPoint`, `s:ST_Lang`, the colour types).
  The types one level below the tabulated ones (`CT_TextSpacingPercent`,
  `CT_TextSpacingPoint`, `CT_TextTabStop` with `ST_TextSpacingPoint` and
  `ST_TextTabAlignType`) come from the generated tables: `gen_schema.go`
  lists `CT_TextSpacing` and `CT_TextTabStopList` among its wanted types
  (folded in at the parity integration; they were briefly hand-entered
  and checked against `universe.json`, and the generated entries match).

### Text body settings

- `"text"` on `object.set` and `object.add` (with `html`) takes, besides
  `anchor`, `wrap` and `insets`: `autofit` (`"none"`, `"shape"` for
  `a:spAutoFit`, `"shrink"` for `a:normAutofit`) with `fontScale` and
  `lnSpcReduction` in percent, `vert`, `rot` (degrees), `numCol`,
  `spcCol` (the plan's units), `rtlCol`, `anchorCtr`, `upright`,
  `vertOverflow`, `horzOverflow`, `compatLnSpc`, `spcFirstLastPara`,
  `fromWordArt` and `forceAA` (booleans): every `a:bodyPr` attribute
  with corpus weight (`prstTxWarp`, 265 bodies, stays carried). The views
  show all of them in `--detail full` (`text` in JSON, `data-body` beside
  `data-anchor` in SVG) through `show.BodyJSON`, which the body codec's
  `Show` also uses, so view and codec cannot disagree. A value found
  nowhere in the placeholder chain is the one ECMA-376 states is implied
  (origin `spec`): `noAutofit`, `horz`, 0, 1 column, false, `overflow`.
- Autofit: the choice is read from the first link of the chain whose
  `a:bodyPr` holds one of the three elements and written to the shape's
  own `a:bodyPr` through `Ensure`, which replaces the choice's other
  element. Writing `a:normAutofit` never invents `fontScale` or
  `lnSpcReduction`: PowerPoint applies the stored scale on open and
  does not recompute it (Open question 4), so a scale the tool wrote
  would be a guess at text measurement, which is excluded. A new
  `a:normAutofit` holds only the scales the plan gives (none: 100%, which
  PowerPoint shows until the text is next edited there); an existing one
  is shown (`fontScale` 62.5) and kept while the mode stays `shrink`, and
  other body properties leave it alone; a change of mode drops it with
  its element. Scales are refused at compile with any other mode.

### Laws and checks for these properties

Corpus run 2026-11-13 (1024 native decks, `PPTX_CORPUS`; 7 listed but
missing, 2 unreadable), after these changes:

- Text through the read model: all 7492 bodies parse, are fixed points
  of `Normalise` and agree with `text.ReadBodyWith` (the law now reads
  links through the slide's relationships: without them 35 bodies with
  links differ, as they should). The agent edit, which now also sets
  line spacing, space before, letter spacing, a strike, and a new
  paragraph with margin, indent, language, small caps, baseline and
  highlight, reads back as `Normalise(h)` for 7489 bodies; 6 holding
  equations are refused.
- `internal/pptx/ops/text`: building from the shown HTML is a no-op for all
  7501 bodies; a forced rewrite keeps 11200 of 11496 paragraphs
  byte-identical (11011 before: language and the other shown properties
  now keep run boundaries that were merged). From HTML alone, links that
  HTML cannot create are refused (57: actions, internal targets,
  unresolved relationships) besides the picture bullets, text fills and
  equations as before.
- M3 laws: codec and view agree on every object for `descr`, `title`,
  `hidden` (9054 each), `txBox` (7824), `text` (7492) and `fill` (5790,
  connectors' own fills included). Identity: 39789 fields written back
  as shown, byte- and mtime-identical. Inverse: 43901 sets read back
  (descr 9050, txBox 6310, connector fill none in fill 6023, text 7491
  with autofit and vert toggled); 1 inexpressible, 3 `ErrBranch` (as
  before, `mc:Choice` without a `spPr` counterpart). Plans: 807 link and
  807 unlink plans: each link added exactly one relationship and changed
  no other part, read back as set, and the unlink restored the
  relationships part byte for byte; 1110 `text.set`, 789
  `text.replace` and 1111 body-property plans left every other object
  and part unchanged; 1113 failed text plans left the file untouched.
- Earlier laws (transform identity, inverse, untargeted, sequencing) and
  the projection equivalence over the corpus pass unchanged in kind.
- The 19 task plans apply unchanged and pass `pptxbench grade` with no
  unintended change, hazard or wrong object; `pptxbench selftest` is as
  expected. A smoke set (`<deck>--source.pptx` and one output per
  property: autofit modes and scale, vertical text, columns, body
  flags, spacing, indents and tabs, bullets, strike, baseline, caps,
  letter spacing, highlight, hyperlinks shared and new, language, alt
  text, hidden, txBox, connector noFill, a plain text box) was
  written from the PowerPoint-authored `connectors.pptx` and
  `spade-standards-roadmap.pptx` for `pptoracle smoke --all`; not yet
  opened in PowerPoint.

## Paths and groups (M4)

Settled while building freeform paths and the group operations,
2026-11-13 (M4 pulled forward). None of these was checked against
PowerPoint; the outputs are ready for `pptoracle smoke --all`. This
supersedes "custGeom is read-only until M4" under Codecs.

### Paths: grammar and mapping

- `path` takes the SVG subset of Primitive model: M L H V C Q Z, absolute
  (upper case) and relative (lower case), numbers separated by spaces or
  commas, SVG's implicit repeats (extra pairs after M are lines).
  `derive.ParsePath` parses it; each command becomes one DrawingML
  command: M `a:moveTo`, L `a:lnTo` (H and V are lines from the current
  point), C `a:cubicBezTo`, Q `a:quadBezTo`, Z `a:close`. A (arcs) is
  refused with a message to approximate arcs with cubic curves, S and T
  (smooth curves, no DrawingML counterpart) with one to give the control
  points with C or Q. A path must start with M.
- Coordinates are what the read view shows: the plan's units, relative
  to the slide-space box's top-left before rotation and flips, scaled by
  enclosing groups. The read now scales each axis by the placed map's
  axis scale (`derive.AxisScales`), which is the box/extent ratio and
  stays defined when an extent is zero (horizontal or vertical
  polylines).
- `path` is a string for one a:path with the default modes (fill norm,
  stroke on), else an array of `{"d", "fill", "stroke"}` objects, one per
  a:path, with only the modes that differ (`fill` is ST_PathFillMode,
  `stroke: false`). This replaces the `geom.path.modes` omission: fill
  and stroke modes are now read-modelled and writable; `extrusionOk` is
  not shown (it has no 2D meaning) and is carried. The SVG view carries
  the array as `data-paths` beside the combined `d`. A custom geometry
  whose paths have no commands shows no path (omission
  `geom.path`); one with `arcTo` still omits the path.
- Writing: paths follow the transform (fields order: geometry, transform,
  endpoints, glue, then path and custom, then fill and line), so a box and
  a path in one operation give exactly that path. Setting `box` alone
  stretches the path with the box, as in PowerPoint. Each written a:path
  keeps its own coordinate space (w, h) when the new points, rounded to
  whole units there, read back as shown; otherwise it takes the shape's
  stored extent, where points are whole EMU of the shape's coordinates.
  A rewritten path keeps its start tag (attributes in order; w, h, fill,
  stroke set only when they change; `fill="norm"` is never written, it
  is the default), and every command whose literal points are unchanged
  keeps its bytes. Writing back what is shown is a no-op (the round-trip
  rule decided in the shown form).
- Formula guides stay read-only. A path whose points refer to guides is
  shown evaluated; writing a different path stores literal points and
  keeps the guides (now unused by the path, still used by sites or the
  text rectangle if they were). `custom` (below) shows the guides.
- New elements go through two edit-layer additions: `Handle.ReplaceChildren`
  (a placed insert in `schema.go`: replaces the children of a list
  element, `a:pathLst`, `a:cxnLst`, `a:ahLst`, `a:avLst` or `a:gdLst`,
  checked against the generated table) and `Ensure` for the lists
  themselves. The generated schema table gained `CT_Path2DList`,
  `CT_Path2D`, `CT_AdjustHandleList`, `CT_ConnectionSiteList`,
  `CT_ConnectionSite`, `CT_XYAdjustHandle`, `CT_PolarAdjustHandle` (same
  pinned zip and SHA-256).

### custGeom defaults and the custom field

- A preset becomes a custom geometry when a path is written (object.set
  `path` on a prstGeom shape, or `geom: "custom"` with `path`): Ensure
  replaces `a:prstGeom` by `a:custGeom` in the same choice slot. The new
  custGeom is `<a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l"
  t="t" r="r" b="b"/><a:pathLst>`. PowerPoint writes all four lists, empty
  for freeforms without handles. For
  the rectangle the corpus has two forms: `l="0" t="0" r="r" b="b"` (1339
  occurrences, 1244 of them in one PowerPoint 12 deck) and `l t r b` (117);
  every PowerPoint freeform with connsite guides (66) uses `l t r b`, and
  both mean the whole box, so new geometries use it. A literal
  `0 0 cx cy` means the same box at its size but does not follow a
  resize. Writing a preset (`geom`) over a custom geometry is the
  explicit switch back; adjust values of a preset are not carried into a
  custom geometry or back.
- An existing custGeom keeps its avLst, gdLst, ahLst, cxnLst and rect
  when only the path changes.
- `custom` (shown in `--detail full`, writable on object.set and
  object.add) holds the other lists: `av` and `gd` as `[name, formula]`
  pairs and `ah` as handles (`{"ahXY": {attributes}, "pos": [x, y]}`), all
  as written; `cxn` as `[angle, x, y]` sites and `rect` as `[l, t, r, b]`,
  where a literal coordinate is a number in the view's units relative to
  the box (scaled like the path; sites and the rectangle are in the
  shape's own coordinates, not a path's) and a literal angle is degrees,
  while guide references stay strings. A list's key is present exactly
  when the list is written, even empty.
- Writable: `cxn` (connection sites can be set from the plan; names are
  written as given and checked as ST_AdjCoordinate/ST_AdjAngle, numbers
  become whole EMU and whole 60000ths) and `rect`. Read-only: `av`, `gd`
  and `ah` (formulas and handles the tool does not evaluate for writing):
  they are written back as shown, and only empty lists may be added or
  removed. A key left out keeps the list shown (as other fields do).
- Paths go on shapes and pictures (a picture is clipped to it). A
  connector is drawn by its preset, so a path on one is refused; an open
  polyline is a shape with `fill: "none"`, arrows through the existing
  line head and tail.

### Groups

- `group.create {targets, name, alias}`: the targets must share one
  container (the slide or one group) and are units as for reorder (an
  object alone in its mc:AlternateContent moves with it). The new
  `p:grpSp` (template trimmed from PowerPoint 16's
  `sd/qa/unit/data/pptx/group.pptx`, provenance in `internal/pptx/ops/group.go`)
  goes where the frontmost target was; the targets move into it in their
  paint order with their bytes unchanged. Its frame is the union of the
  targets' `derive.BoundsBox` (the group-frame hazard's rule) widened to
  whole EMU, with chOff and chExt equal to off and ext, as PowerPoint
  writes a new group, so every child keeps its stored transform and its
  slide-space box exactly, and ids (hence glue) are unchanged. `name` is
  required, as on object.add. Refused: targets in different containers,
  a target without a transform (ErrNotDerived), and a target that takes
  its group's fill (`a:grpFill`, ErrInexpressible: a new group would
  change it).
- `group.ungroup {target}`: the children move to the group's container
  at the group's place in the paint order, and the group is removed. Each
  child's transform is baked through `derive.Place` (under the group) and
  `derive.Unplace` (under the container), rounded to whole EMU; a child
  whose stored values do not change is not written (no transform is
  inserted for an inheriting placeholder under an identity group).
  `prop.Bake` checks every corner of the result against the child's
  current image: more than `prop.BakeTolerance` (0.005 pt, half of what
  the views show) fails with ErrInexpressible. That refuses children whose
  image under the group is a slight skew (accepted on read within
  `derive.SkewTolerance`; ungrouping would square them) as well as true
  skews. Also refused with ErrInexpressible, because removing the group
  would change what is drawn: a hidden group, group effects or 3D
  (`a:effectLst` with content, `a:effectDag`, `a:scene3d`), a child that
  takes the group's fill (`a:grpFill`), and a child without a transform
  under a group that moves it. Read-only children (graphic frames, ink)
  may move with the group only when their transform does not change
  (ErrReadOnlyObject otherwise). Groups inside mc:AlternateContent are
  refused (ErrBranch).
- `group.fit {target}`: the child space becomes the children's bounds
  (the same rule, in the group's child space, whole EMU) and off/ext the
  image of those bounds under the group's current map (rotation and flips
  kept), so the map from child space to slide space is unchanged up to
  rounding the frame to whole EMU; the operation fails with
  ErrInexpressible if any child would move by more than
  `prop.FitTolerance` (2 EMU). A frame that already fits writes nothing.
- `object.add` takes `parent` (a group, its front); the box stays in slide
  space and the transform codec inverts the group map. `object.move` and
  `object.set` on group children were already slide space.
- Group-frame hazard behaviour is the design's: a child moved or added
  outside its group's frame produces `group-frame` in the edit result;
  nothing refits implicitly; `group.fit` is the explicit fix.
- Edit layer: `Workspace.GroupObjects` and `Workspace.Ungroup` are placed
  inserts in `schema.go`; anchors `InFront(g)`/`InBack(g)` place new
  objects inside a group; `Workspace.Peek` gives a handle that declares
  nothing (reading objects an operation does not write), and
  `Workspace.Children` lists a group's direct children.

### Coverage and laws

- The custGeom lists, path, w, h, moveTo and lnTo with their points,
  ahLst, rect and its attributes are now shown and settable. The
  headline: settable by plans 7.0% → 8.1% of items, 18.1% →
  38.6% of corpus weight, 21.6% → 70.0% of object weight (custom path
  points are most of the corpus's object weight).
- Operation matrix: object.set `path` and `custom (cxn, rect)`
  implemented for shapes and pictures, refused for connectors and groups;
  object.add `path` and `parent`; group.create on every kind (a read-only
  object moves without being written), group.ungroup and group.fit on
  groups.
- Laws (`internal/pptx/laws/m4_test.go`; M3 identity and codec/view pairing now
  include `path` and `custom`). Corpus run, 2026-11-13, 1024 native decks:
  - M3 laws with paths: codec and view agree on 1547 paths and 1619
    `custom` values; identity (41112 fields written back as shown, paths
    and custom included) left every deck's bytes and mtime unchanged.
  - Path rebuild: of 1619 custom geometries, 1447 own paths with literal
    points were built again from what the EMU view shows, through the
    write path: 1446 byte-identical; 1 differs only in the whitespace a
    pretty-printed deck had between commands (LibreOffice
    tdf156649.pptx). Built fresh, without the original to lend start tag
    and command bytes, 51 are identical (PowerPoint's own form; the rest
    differ in w and h, which the corpus often writes in another space).
    Skipped: 72 with arcTo, 110 whose points use formula guides, 3
    inherited.
  - Inverse: 50 jittered paths read back as set (3 ErrInexpressible,
    under skewed or rounding group spaces); 1449 preset → custom → preset
    switches read back (6 ErrInexpressible). Untargeted: 168 path, ungroup
    and fit plans changed no other object or part. Atomicity: 29 plans of
    a path set followed by a failing operation left the file untouched.
  - create then ungroup on 940 adjacent sibling pairs: every object shown
    identically, 920 slides byte-identical, 18 differ only in whitespace
    between objects (pretty-printed decks: the pair is regrouped without
    the whitespace between them) and 2 in object order (pairs whose
    elements are not adjacent in the document); refused 6
    (ErrInexpressible: a target takes its group's fill, or the container
    group is degenerate) and 2 (ErrNotDerived: no transform).
  - ungroup of all 413 groups: 344 done (287 shown identically, the rest
    within 0.01 pt, the views' rounding); refused 65 ErrInexpressible
    (squared skew, grpFill children, effects, children without
    transforms) and 4 ErrReadOnlyObject (a graphic frame that would
    move). fit of every group: 412 done (63 changed the frame; no child
    moved by more than 0.01 pt as shown), 1 ErrInexpressible.
- Author and Freeform self-check: `eval/plans/au-*.json` and `ff-*.json`
  were written from `pptx read` alone and apply with `pptx apply`; the
  model checks of all five graders pass with no unintended change and no
  hazard (rubrics, judged on renders, stay manual). The 19 editing plans
  still pass.

## Slide operations (2026-12-14)

`slide.delete` and `slide.reorder` (contract §3, "pptx slide
operations"). Both change `presentation.xml`, which has no units: the
operations take it through the core's whole-part region
(`Workspace.PresentationRegion`, `core.Workspace.Part`) and edit it with
the region's `RemoveNode`, `PutBefore`, `PutAfter` and `ReplaceWith`, so the write set
is the part and Verify checks nothing else changed.

- **Addresses.** A slide's address is its part name, so neither
  operation renumbers anything. The workspace forgets its slide list
  after each (`SlidesChanged`); a later op resolves `slideN` against
  the list as it stands, so a deleted slide is `not_found` and a moved
  one is found where it now is. An alias on an object of a deleted
  slide fails at the slide lookup (not_found, "no slide"), and the
  result leaves the deleted slide's changes, hazards and aliases out.
- **What a delete removes.** `opc.Package.Reach` walks internal
  relationships breadth first. `Tx.heldBy` takes the parts the slide
  reaches and keeps, as the slide's own, only those no relationship
  from a part outside the set targets, iterated to a fixed point over
  every relationships part of the package (reached from the root or
  not, so an orphan that still refers to a medium keeps it, as picture
  release does). Layouts, masters, themes, the notes master, comment
  authors and shared media therefore stay. A relationships part that
  cannot be read refuses the delete: the referrers are unknown, and a
  guess would either delete something used or leave an orphan. Each
  owned part goes with its relationships part and content-type
  override (`Tx.dropPart`, shared with picture release).
- **Links to the slide.** A hyperlink, action or zoom on another part
  that targets the slide refuses the delete (operation_failed, the
  source slides and relationship ids in `detail`). The alternatives
  were to delete the link (an untargeted change to another slide,
  against §9) or to leave a dangling relationship, which PowerPoint
  repairs. A relationship to the slide that no attribute of its part
  uses (what `object.delete` of the link leaves) is removed with the
  slide, so the delete-the-link-then-the-slide plan works. Presentation
  references other than `p:sldId` and `p:custShow/p:sldLst/p:sld` are
  refused, not guessed at.
- **Sections.** `p14:sectionLst` in the presentation's extension list
  lists each slide by `p14:sldId@id`. A delete removes the entry; a
  reorder moves it beside `to`'s entry, so the slide joins `to`'s
  section (PowerPoint's behaviour when a slide is dragged across a
  section boundary). Sections left empty stay: removing one would drop
  a name the user gave. A reorder refuses when the sections do not list
  both slides exactly once, since the move could not be placed.
- **No-op.** A reorder whose resulting order equals the current one
  writes nothing, so sections are not touched either (a slide already
  before `to` but in another section stays in its section). A move
  inside one list (the slide list, or one section's list) keeps the
  list's whitespace where it was (`ops.reslot`, hunt3 #6): each entry
  whose place changes is replaced in its place by a copy of the entry
  that goes there, through the region's `ReplaceWith`, so moves that
  end where they started leave an indented list's bytes as they were
  and the plan writes nothing. The core can move only elements, never
  the text beside them, so a slide that leaves one section's list for
  another's still moves without its indentation, and a plan that moves
  a slide to another section and back rewrites that whitespace in an
  indented deck (no corpus deck sampled has both); fixing it needs a
  core verb that moves an element with its leading whitespace.
- **Results.** `deleted` gets the slide address after the object
  deletions; `changed` gets, for a reorder, every slide whose index
  differs between the input and the output, as `read` lists it.
- **Not adjusted.** `docProps/app.xml` slide counts and titles and
  `p:showPr/p:sldRg` (a positional range) are left as they were; both
  are open questions for the owner.
- **Laws.** `internal/pptx/laws/slides_test.go`: slide order is a
  harness suite (value "after slideN"/"before slideN", set by
  `slide.reorder`); `slide.delete` removes parts, which the harness
  does not model, so its laws (read after write, untargeted parts,
  over- and under-deletion, no new dangling relationship, atomicity
  under a failing op and save-stage faults, sequencing) are checked
  beside it, on the fixtures and on `PPTX_CORPUS` (first and last
  slide of every deck). Refusals and results are in
  `internal/pptx/apply/slides_test.go` on the four-slide fixture
  `testdeck.Slides` (sections, a custom show, notes, comments, tags, a
  slide-jump hyperlink, shared and unshared media) and
  `testdeck.SlidesFolded` (slides folded in outline view).

### slide.duplicate (2026-12-14)

`slide.duplicate {at, to?, position?}` (contract §3). There is no `as`:
aliases name objects, and a slide
alias (`$copy` as a slide, `$copy/s3`) is new address grammar, left for
the owner (open question); the copy's address is predictable instead
(`slideN`, below) and listed in `changed`.

- **What is copied.** `Tx.heldBy` (shared with `slide.delete`) gives
  the parts only the slide holds. `Tx.copySet` walks the slide's
  internal relationships breadth first within that set, not through a
  relationship of a shared type (`sharedRels`: image, media, audio,
  video, hdphoto, model3d, hyperlink, slide, customXml), so media stay
  shared as `object.duplicate` shares pictures, and layouts, masters,
  the notes master, comment authors and anything another part refers
  to are shared because they are not held only by the slide. Every
  part in the set is copied under a new name; parts it reaches only
  through a shared one stay shared with it. A chart takes its embedded
  workbook, style and colours with it; a diagram its five parts; an
  OLE object its embedding; a control its binary.
- **Names.** `Tx.newNames` keeps the folder and the stem and gives the
  next number: one more than the largest among the package's parts,
  relationship targets (a dangling one must not come to point at a new
  part) and the parts the plan deleted (`Tx.retired`, filled by
  `dropPart`), so that a later operation naming a deleted slide stays
  `not_found` and the verifier never sees a deleted part come back.
  `Microsoft_Excel_Worksheet.xlsx` becomes
  `Microsoft_Excel_Worksheet1.xlsx`. Each copy keeps its original's
  folder, so a relative target to a shared part is unchanged.
- **Bytes.** A copied part is its current bytes (an earlier operation's
  change included) added with `opc.AddPart` and its content type. XML
  is rewritten by a `tree.ScanString` visitor with `AttrSpan` and
  `xmlscan.Apply`, values only: each `a16:creationId` gets a GUID and
  each `p14:creationId` a number from a GUID (one per distinct
  original), both from the transaction's `ids.Source`. A copied part
  that is not well formed is copied as it is (the input's defect),
  except the slide (unreadable_target) and comments (refused).
  Relationships parts are copied with their ids, so every `r:id` in the
  copy stays valid; a relationship to a copied part is retargeted to
  the copy in the same style (relative or absolute, fragment kept). A
  relationship to the source slide from a copied part other than the
  slide, whose id no attribute of the part uses (the notes slide's
  back-reference), goes to the copy; one an attribute uses (a link) and
  every link on the slide itself, a self-link included, keep their
  target.
- **Comments.** Legacy comments (`p:cmLst`, by content type) are
  renumbered: each comment's `idx` is its author's `lastIdx` plus one,
  in document order, and `lastIdx` is raised in the comment authors
  (a whole-part region, `Workspace.PartRegion`); `p15:parentCm` of a
  reply follows its parent. Indexes are unique per author across the
  presentation (ECMA-376 `p:cm@idx`), which copying them unchanged
  would break. A plan that duplicates and then deletes the copy leaves
  `lastIdx` raised: it is a high-water mark, and lowering it is not
  this operation's to decide. Modern comments (`modernComment_*.xml`)
  are refused: they name the slide by its creation id and carry thread
  GUIDs, which the tool would have to renumber across parts.
- **Placement.** The new `p:sldId` is a copy of the source entry (its
  extension list included) with id one more than the largest in the
  list (refused at 2147483647, ST_SlideId's top) and a new
  presentation relationship of the source's type, inserted with the
  core's `Insert` just after (or before) the anchor entry; with
  sections the anchor's `p14:sldId` gets a copy beside it, so the copy
  joins the anchor's section, as `slide.reorder` places a slide.
  Custom shows are not changed.
- **Result.** `Tx.CreatedSlides`; the edit result lists each copy that
  is still in the output as a slide entry (the same form a moved slide
  takes), skips its objects (the input has none to compare), reports
  its hazards as new, and drops it from `deleted` and the moved slides
  when a later operation deletes or moves it.
- **Laws.** `internal/pptx/laws/slide_duplicate_test.go`, beside the
  harness (identity does not apply; the copy adds parts): read after
  write (the slide list, every slide reads, the copy's objects read as
  the source's at full detail, creation ids aside), untargeted parts
  byte for byte, the part graph (every new part reached from the copy
  and from the root, not from the root without the copy; the copy
  reaches only new parts and what the source reached), no new dangling
  relationship, well-formed new parts with a content type, new
  creation ids, atomicity, and sequencing with `object.set` on the
  copy, on the fixtures (including `testdeck.SlidesChart`) and on
  `PPTX_CORPUS` (first and last slide of every deck). Scaling:
  `pptx apply slide.duplicate` in `internal/pptx/apply` (1000 against
  4000 slides: 4.0x bytes, 3.9x allocations).

### slide.add and the layouts in read (2026-12-14)

`slide.add {layout, to?, position?}` (contract §3) and the `layouts`
list of the deck summary (contract §8), which is where `layout` comes
from.

- **Layouts in read.** `model.Deck.Layouts` lists, for each master of
  `p:sldMasterIdLst` in order, the layouts of its `p:sldLayoutIdLst`
  in order, each once: address (the part's file name without `.xml`,
  as a slide's), part, `p:cSld@name` and `p:sldLayout@type` when
  stored (no default is shown), the master's part, and the
  placeholders `slide.add` gives a slide made from it, each as `read`
  shows an object's `ph`. A master or layout that cannot be read is
  left out with a note at its part. A layout no master lists is not a
  layout `slide.add` takes: PowerPoint offers only the listed ones.
- **What PowerPoint writes**, derived from the corpus, not from
  memory (`derive.NewSlidePlaceholders` cites the files). The
  PowerPoint-authored slides still as made (every object a
  placeholder with an empty `p:spPr` and no run of text: 72 slides of
  52 decks, for example apache-poi `60042.pptx` slide2 from "Title and
  Content" and tika `testPPT_oleWorkbook.pptx` slide1, PowerPoint 16)
  all have the same form: the empty group shape tree; the layout's
  placeholders in its order, ids 2, 3, ..., each named as the layout's
  with its trailing number replaced by id - 1; `p:cNvSpPr` with
  `a:spLocks noGrp="1"`; `p:ph` with the layout's `type`, `orient`,
  `sz` and `idx` (`orient="vert"` in libreoffice-core's
`tdf169825_vertical_layouts.pptx`) but never `hasCustomPrompt`;
`<p:spPr/>`; a text body
  `<a:bodyPr/><a:lstStyle/>` and one empty paragraph, except on
  picture, media, table, chart, SmartArt and clip art placeholders,
  which have none; the slide's `p14:creationId`, each shape's
  `a16:creationId` (PowerPoint 16), and `<a:masterClrMapping/>`. The
  tool writes that form with namespaces in the layout's vocabulary
  (transitional or strict), creation ids from the transaction's
  `ids.Source`, and the relationship type of the master's relationship
  to the layout (so a strict deck gets strict types). Two choices are
  the tool's: the empty paragraph is `<a:p/>`, since PowerPoint's
  `a:endParaRPr lang` is its editing language, which the deck does not
  give; and a layout's placeholder inside a group, or one wrapped in
  `mc:AlternateContent`, is not copied (no example in the corpus).
- **Header and footer placeholders.** None: no date, footer or slide
  number placeholder. Of the 1,850 slides of the 1,029 PowerPoint decks
  whose masters have no `p:hf` (header and footer never applied to all
  slides), 22 have one. When a master's `p:hf` leaves them on,
  PowerPoint shows them on some slides but not all (slide numbers on
  180 of 273 slides of the 67 decks that leave them on; the title
  slide is often left out), so the rule could not be derived; copying
  them would also mean new field ids and the slide's own number in the
  field text. Open question for the owner.
- **Name and placement.** `slideN.xml` in the folder of the deck's
  first slide (`/ppt/slides/` for none), N from `Tx.newNames` as for a
  copy. The new `p:sldId` (id one more than the largest, refused past
  ST_SlideId) and `p14:sldId` are parsed from a fragment in the
  prefixes in scope (`Workspace.Parse`), not copied from another entry,
  so no other slide's extension list comes along. Without `to` they go
  at the end of `p:sldIdLst` and of the last section's slide list (a
  new slide at the end of the deck is in its last section in
  PowerPoint); with `to`, beside `to`'s entries as `slide.duplicate`
  places a copy.
- **No slide list.** A presentation without `p:sldIdLst` (15 corpus
  decks, all templates or empty decks such as python-pptx's
  `default.pptx`) gets one: `Handle.EnsureIn` on the presentation
  element places it in `p:CT_Presentation`'s order (after the master
  lists, before `p:sldSz`), which the generated PresentationML table
  holds (`wantedPD` in `internal/ooxml/schema/gen_schema.go`; the
  pptx format's `Type` maps `p:presentation` to it). The new slide's
  id is 256, as for an empty list. Earlier the tool refused such a
  deck, since it never writes a child order of its own.
- **Result.** As a copy: `Tx.CreatedSlides`, listed in `changed` as
  `read` lists the slide, its hazards as new, gone from the result if a
  later operation deletes it.
- **Laws.** `internal/pptx/laws/slide_add_test.go`, beside the harness
  (identity does not apply; the add makes parts): read after write (the
  slide list gains the slide at the end, every slide that read still
  reads, the slide's objects are the placeholders the summary lists
  for the layout, in order, ids s2..., empty, and the layouts read the
  same), untargeted parts byte for byte, the part graph (only the slide
  and its relationships are new; its one relationship is to the layout;
  it reaches nothing the layout did not), no new dangling relationship,
  integrity (well-formed, the slide content type, creation ids no input
  part holds), atomicity, and sequencing with `text.set` on the first
  text placeholder and `object.add` on the new slide; on the fixtures
  (every layout, `testdeck.SlidesLayouts` among them) and on
  `PPTX_CORPUS` (each deck's first layout and its first layout of type
  `title`). Scaling: `pptx apply slide.add` (1000 against 4000 slides,
  placed after the middle one: 4.0x bytes, 3.9x allocations).

### Speaker notes (2026-12-14)

`read`'s slide list shows a slide's speaker notes as `speaker_notes`, and
`slide.set_speaker_notes {at, html}` writes them (contract §3 and §8).

- **Where.** In the slide list entry, not in `read --slide`: the notes
  belong to the slide, not to an object on it, and the slide entry is
  what `changed` already returns for slide-level changes (a moved or
  copied slide), so a `slide.set_speaker_notes` result shows the value in the
  form read shows it. `--slide` output is unchanged. The key is
  `speaker_notes`, the property `set_speaker_notes` names, and not
  `notes`, which is the result-level list of §4 (owner decision on
  ruling E3).
- **Name.** `slide.set_speaker_notes`: `at` addresses a slide, so the noun is
  `slide`, and `set_<property>` sets one property of it. The value is
  `html`, the shared field for HTML content.
- **What the notes are.** The text of the notes slide's body
  placeholder: the one `p:sp` directly in its `p:cSld/p:spTree` whose
  `p:ph@type` is `body` (`derive.PlaceholdersOf`, shared by the read
  model and `edit.Workspace.NotesBody`). The slide image, header,
  footer, date and number placeholders are not notes. A notes slide
  with none or several shows no `speaker_notes` and a result-level note, and
  `set_speaker_notes` refuses it: the tool does not choose where notes go. The
  HTML is `text.ReadBodyWith` and `text.Render`, the object text path:
  colours through the notes master's colour map and theme
  (`derive.SlideColorCtx` with the notes slide and the notes master),
  links through the notes slide's relationships. Decks without notes
  slides read byte for byte as before.
- **Write.** `slide.set_speaker_notes` targets the body placeholder through
  `Workspace.Target` and writes it with `text.SetWith`, text.set's
  writer: the write set is that one unit (plus the notes slide's
  relationships when a link is added), read's value back changes
  nothing, `""` leaves one empty paragraph. No second HTML-to-DrawingML
  path.
- **A new notes slide.** A slide without one gets
  `fragments/notesSlide.xml`, derived from PowerPoint 16's
  `notesSlide1.xml` of the corpus deck
  `shapecrawler/ShapeCrawler.Tests/Assets/018.pptx`: its slide image
  placeholder (`p:ph type="sldImg"`) and notes placeholder (`p:ph
  type="body" idx="1"`) byte for byte, without the slide number
  placeholder, the empty paragraph's language and colour, and the
  optional `p14:creationId`. The placeholder references are fixed, not
  copied from the notes master: in the corpus, 688 of 700 PowerPoint
  notes body placeholders say `type="body" idx="1"` while their notes
  master's says `idx="3"`, and 691 slide images say `type="sldImg"`
  against the master's `idx="2"`; PowerPoint matches notes placeholders
  by type. The part is `/ppt/notesSlides/notesSlideN.xml` (`Tx.newNames`,
  so a deleted part's name is not reused) with the notesSlide content
  type; its relationships are rId1 to the notes master and rId2 to the
  slide, as PowerPoint writes them, and the slide gets a notesSlide
  relationship. `""` (any HTML that is one empty paragraph,
  `text.Empty`) on a slide without one writes nothing. Refused: no
  notes master (the tool does not invent one; 716 of the 832 native
  corpus decks with a slide without notes have none), several, one
  that cannot be read or has no body placeholder to give the new
  placeholder its position (13 decks), a strict deck (the fragment is
  transitional).
- **Result.** `Tx.NotedSlides`; `changed` lists each such slide still in
  the output whose notes read differently in the output, as a slide
  entry, once even when it also moved.
- **Laws.** `internal/pptx/laws/notes_test.go`: the notes are a harness
  suite (target the slide, part its notes slide, owned unit the body
  placeholder; identity, inverse with untargeted units, atomicity,
  sequencing). Making a notes slide adds parts, so its laws are checked
  beside the harness: read after write (the notes set, every other
  slide's as before), only the content types and the slide's
  relationships change and only the notes slide and its relationships
  are new, the new relationships, no new dangling relationship, `""`
  writes nothing, atomicity, and sequencing with `slide.duplicate` (the
  copy takes the notes) and `slide.delete` (they go with the slide).
  On `PPTX_CORPUS` (1025 native decks): 206 decks' notes (687 slides)
  written back as read with no byte changed, 301 varied notes read
  back, 50 sequence pairs; a notes slide made on 103 slides, 147
  sequencing pairs. End to end, `TestNotesLibreOffice` exports the
  notes pages with LibreOffice and finds the text (a render check, not
  proof PowerPoint opens it). Scaling: `pptx read slide list with
  notes` and `pptx apply slide.set_speaker_notes` in `internal/pptx/apply`
  (1000 against 4000 slides: 4.0x bytes and allocations for both).
- **Not done.** A slide number placeholder on a new notes slide;
  notes shared by two slides (the tool writes the one part both name);
  `docProps/app.xml`'s `Notes` count is left as it was.

### Tables (2026-12-14)

`read` shows a table frame's grid and its cells' text; `text.set` and
`text.replace` write one cell (contract §3 "pptx tables", §6, §8;
contract change, accepted by the owner 2026-12-16).

- **Before.** A table frame was kind `other`, type `table`, with its
  box and, under `--detail full`, its XML: no text. 148 decks of
  `PPTX_CORPUS` (274 tables, 3159 cells with a text body) hold tables.
- **One grid reader.** `derive.ReadTable` (`internal/pptx/derive/table.go`)
  reads `a:tblGrid` widths, `a:tr@h` heights and every `a:tc` with its
  `gridSpan`, `rowSpan`, `hMerge` and `vMerge`, in one walk; the read
  model (`model/table.go`) and the cell resolver
  (`edit.Workspace.TableCell`) both use it, so read and write agree on
  which cell an address names and on what is unreadable. Each part
  fails on its own: widths or heights that are not whole EMU leave out
  `cols` or `rows`; a row whose cell count is not the grid's, a span
  that is not a positive integer or reaches past the grid, a merge flag
  that is not a boolean, another element among a row's cells, or no
  `a:tblGrid` leave out `cells`. Nothing is repaired or guessed. On the
  corpus one table is left out this way (a LibreOffice 2010 deck in
  apache-poi with a 10-cell row in a 12-column grid).
- **Cells.** A cell's HTML is `text.ReadBodyWith` and `text.Render` on
  its `a:txBody`, the shape path (`reader.html`), so sending it back is
  a no-op. Cell-level formatting (`a:tcPr`), the table style and
  `a:tblPr` are not shown; they are carried untouched.
- **Addresses.** `slide3/s17/row:R/cell:C`, 1-based, following docx's
  `table:t/row:r/cell:c`. In DrawingML every row stores one `a:tc` per
  grid column (covered cells included, as `hMerge`/`vMerge`), so the
  cell position and the grid column coincide; docx's `cell:c` counts
  `<td>`s instead because merged cells are absent there. Span keys are
  docx's `column_span` and `row_span` (open question for the owner:
  `col_span`, as first proposed).
- **Write.** `Workspace.TableCell` declares the whole frame (every
  mc:AlternateContent branch) as the target, the verifier's unit, and
  returns a Handle whose elements are the cells' `a:txBody`
  (`Handle.cell`). The text package reaches the body through
  `Object.TextBody` (a shape's `p:txBody`, a cell's `a:txBody`), and
  `ReplaceParagraphs` replaces the run of `a:p` in that body; the edit
  core's `Format.Type` gives `a:CT_TextBody` for a cell body, so the
  same schema-placed `ReplaceRun` places the paragraphs after
  `a:bodyPr` and `a:lstStyle`. No second HTML-to-DrawingML path.
- **Refusals.** A merged-away cell (`edit.ErrMergedCell`) and a cell
  without `a:txBody` (`edit.ErrNoCellBody`) are `operation_failed`.
  Adding a text body would need `a:CT_TableCell` in the generated
  schema tables (`internal/ooxml/schema`), outside the pptx packages;
  until then the tool does not hand-place it (3 corpus decks have such
  cells, mostly merged ones). An unreadable grid is
  `prop.ErrNotDerived`, so `unreadable_target` at the operation. The
  frame stays read-only for every object operation.
- **Laws.** `internal/pptx/apply/laws_tables_test.go` is an
  `internal/laws` suite (identity of every cell, read after write with
  untargeted units, atomicity, sequencing; the varied value adds a
  paragraph so a cell's links and their relationships stay) on the
  merged fixture (`pptxtest.MergedTableSlide`) and a plain table;
  `TestTableCellText` checks that the other cells' bytes do not change
  (the law's unit is the whole frame). On `PPTX_CORPUS`: 148 decks,
  3159 cells written back as read with no byte changed, 287 varied
  cells read back, 139 sequence pairs, 435 failing plans and 1776
  save-stage faults leaving the deck as it was; a new text on the first
  cell of each of the 274 tables reads back, none refused.
  `TestTableCellsLibreOffice` (the fixture) and
  `TestTableCellsLibreOfficeCorpus` write a marker into the first cell
  of every table and find it in LibreOffice's PDF text, spaces and line
  breaks removed, since a narrow cell wraps the marker (a render check,
  not proof PowerPoint opens the file; no PowerPoint run). The first
  corpus run, matching with line breaks kept, missed 22 markers; the
  one inspected (apache-poi `shapes.pptx`, a 90 pt column) was the
  marker wrapped onto two lines, and one deck crashed LibreOffice. The
  rerun with the wrap-insensitive match has not completed yet
  (LibreOffice was saturated by other runs). Defects:
  `TestTableDefects`. Fuzz: `FuzzRead` seeds with tables and a
  malformed one. Scaling: `pptx read table` and `pptx apply text.set
  table cell` (1000 against 4000 cells: 3.8x and 3.7x bytes).
- **Coverage.** The coverage universe does not follow `a:graphicData`
  (xsd:any), so table paths are outside it and `eval/coverage` is
  unchanged.
- **Not done.** `object.set` `box` on a table frame (whether to scale
  the grid is a choice, so it stays refused), column widths and row
  heights, merge and split, cell formatting.

### Table rows and columns (2026-12-15)

`row.insert`, `row.delete`, `column.insert` and `column.delete` change
a table's shape (contract §3 "pptx tables", §6; contract change, accepted
by the owner 2026-12-16). Names and fields follow docx (`at`, `position`,
`count`; no `as`, since pptx aliases name objects).

- **Addresses.** `slide3/s17/row:R` and `slide3/s17/column:C`,
  1-based, beside the cell form; `ops.lineSuffix` splits them.
- **Edit layer.** `edit.Workspace.InsertLines` and `DeleteLines`
  (`internal/pptx/ops/edit/table_shape.go`) read every branch's grid
  through `derive.ReadTable` (cells, widths, heights and the frame's
  `a:ext` must all be readable, else `ErrTableUnreadable`, so
  `unreadable_target`), declare the frame as the target (the
  verifier's unit) and change it only through the core: `Copy` and
  `Insert` next to an existing sibling (`Before`, `JustAfter`), and
  the handle's `SetNodeAttr`, `RemoveNodeAttr` and `RemoveNode`. No
  schema-placed insert is needed: the generated dml table lacks
  `CT_Table`, `CT_TableRow` and `CT_TableCell`, and every new row,
  grid column and cell goes beside the one it copies; a copied cell
  without a text body gets one first in the cell (`txBody` is
  `CT_TableCell`'s first child).
- **New lines.** A row copies the `a:tr` at `at`, a column the
  `a:gridCol` and each row's cell in that column; each new cell loses
  its spans, merge flags and `a:extLst`, and its text body keeps
  `a:bodyPr`, `a:lstStyle` and its first paragraph's `a:pPr` and
  `a:endParaRPr` only. Copying, not building, keeps the cell
  properties and the row's extensions the agent cannot see.
- **Merges.** An anchor (a cell with `rowSpan` or `gridSpan` above 1)
  whose span the insertion falls strictly inside grows by `count`, and
  the new cells it covers get `vMerge` (or `hMerge`) on its first line
  and both on the others, as PowerPoint marks a block. Inserting at a
  merge's edge does not extend it. A delete shrinks a span by the
  deleted lines it covers (removing the attribute at 1); deleting an
  anchor whose span reaches past the deleted lines is refused
  (`ErrMergeCut`), as is deleting every line (`ErrLastLine`). Deletes
  are checked in every branch before anything changes.
- **Frame size.** The frame's `a:ext` `cy` (`cx`) grows or shrinks by
  the inserted or deleted lines' size; other lines keep their size.
  What PowerPoint does when its UI inserts a column (grow the frame or
  narrow the others) cannot be derived from static corpus files (it
  needs a before and after pair), so this is the brief's default and
  an open question for the owner. A frame smaller than its grid
  (Google Slides exports: 5 of 181 corpus tables, in
  `GS_Tables_Merged.pptx` and `tdf90403.pptx`) cannot shrink by more
  than its own size (hunt3 #3, 2026-12-15): when the deleted lines are
  larger than the frame, the frame takes the remaining lines' size
  (`edit.shrunk`). The rule follows how PowerPoint lays a table out,
  at least as large as its grid, so the size shown afterwards is the
  grid that remains; it was not checked in PowerPoint. A delete the
  frame can absorb still shrinks it by the deleted lines' size, so an
  insert followed by the delete of what it inserted stays a no-op on
  such frames too. The alternatives were clamping at 0 (a frame of no
  size) and always writing the remaining grid (which breaks that
  undo pair).
- **Size range** (hunt3 #4, 2026-12-15). Read shows a column width or
  row height as stored, even past `a:ST_Coordinate` (a defect never
  blocks read, §10), but the frame arithmetic needs them in range: an
  insert or delete along an axis whose widths (heights) or frame size
  leave their schema range is `unreadable_target` at `at`
  (`edit.checkSizes`, an `edit.SizeError` with `Stored`), and the other
  axis stays editable. Frame sizes are summed as float64 (exact far
  past the range, never overflowing), and a result outside
  `a:ST_PositiveCoordinate` is `operation_failed` at `at`. Both
  messages give the sizes in the plan's units (`SizeError.Describe`).
  Before, a crafted `w="9223372036854775807"` made `column.insert`
  wrap int64 and, at count 2, save a frame 2 EMU smaller.
- **Ids.** A copied `a16:rowId` or `a16:colId` gets FNV-1a of a salt
  and a key (table, axis, place among the new lines, attempt), probing
  past every id the table holds. The salt is one GUID from the
  transaction's `ids.Source`, drawn at the first new id, so ids are
  reproducible under `--seed` and random-looking otherwise, and an
  operation's ids do not depend on GUIDs other operations drew before
  it, which keeps the sequencing law byte-exact. The key does not
  name the operation, so every operation of a plan probes the same
  candidates; the probe therefore runs past every id the table holds
  (`len(used)+64` attempts, then the first unused value after the last
  candidate). Until hunt3 #2 it stopped at 64 attempts, and the 65th
  single-line insert on one table was refused.
- **Laws.** `internal/pptx/apply/laws_table_shape_test.go`: a target is
  a table; its value is its shape (frame size, widths, heights, cells
  with empty text as E) with the operations that make it. Identity is
  an insert and the delete of what it inserted (bytes unchanged); Vary
  picks a random insert or delete and an oracle written from the
  contract gives the expected shape; untargeted, atomicity, undo pairs
  and sequencing (on a two-table slide) run as usual, on the merged,
  block-merge, two-table and plain fixtures with 10 seeds each.
  `TestTableShape`, `TestTableShapeBlockMerge`, `TestTableShapeUndo`,
  `TestTableShapeRefusals` and `TestTableShapeIDs` pin hand-derived
  values. `TestTableShapeLibreOffice` renders new and kept cells (a
  render check, not proof that PowerPoint opens the file; no PowerPoint
  run).
- **Corpus** (`TestTableShapeCorpus`, 2026-12-15): 148 decks, 274
  tables. row.insert after row 1 and column.insert after column 1
  applied on all 274, each read back as the oracle expects, with
  untargeted units unchanged; each undo pair (insert then delete) wrote
  nothing on all 274. row.delete of row 1: 188 applied, 71 refused (a
  one-row table), 15 refused (a merge anchored in row 1 spans further);
  column.delete of column 1: 194 applied, 36 refused (one column), 44
  refused (merge cut); every refusal is the one the oracle predicts.
  Laws: 148 identity plans, 187 read-backs, 335 failing plans and 1776
  save-stage faults, 187 undo pairs, 39 sequence pairs.
- **Scaling** (`laws.Scales`, 1000 vs 4000 cells): row.insert 18.6MB /
  89154 allocs vs 68.4MB / 346017; row.delete 18.3MB vs 68.2MB;
  column.insert 19.2MB / 95249 vs 71.0MB / 372853; column.delete 16.5MB
  vs 60.6MB (3.7x bytes throughout).
- **Coverage.** Four operation-matrix rows on kind `other`, run on the
  merged table fixture (the probe deck's frame has no `a:tbl`).

### New tables (2026-12-23)

`table.add` writes a graphic frame trimmed from a file PowerPoint 16
wrote: a header row, banded rows and the id of the default style, Medium
Style 2 - Accent 1, whose definition is in the program and not in the
deck. `column_widths` are shared out over the width of `box` in
proportion.

**Unconfirmed in PowerPoint.** LibreOffice and `render` draw the header
row in the style's colours but not in bold. PowerPoint's own style makes
it bold; that a table of ours shows so there has not been seen.

A table counts as one object for `object.move`, `object.duplicate`,
`object.reorder`, `object.delete` and the `box` of `object.set`, which
scales the lines of each side whose size changes. Two hazards say what a
new size did: `off_page` (`outside`, or `crosses_edge` by more than half
a point, on objects the plan changed), and `text_overflow` with reason
`box`: less height between the insets than the smallest font size of the
text, or, where it wraps, less width than a quarter of that size. Both
are lower bounds, so no line is laid out to find them. Text that
PowerPoint shrinks to fit, turned text and table cells are not checked.

## Coverage tracker

Added 2026-11-13 so that coverage is measured, not claimed
(`internal/pptx/coverage`, `tools/coverage`, output in `eval/coverage`).

- Universe: every element and attribute path below the object kinds
  (`p:sp`, `p:cxnSp`, `p:grpSp`, `p:pic`, `p:graphicFrame`,
  `p:contentPart`) and the slide-level context the read model reads
  (slide, layout and master colour maps, master text styles, slide size,
  default text style, theme colour, font and format schemes), generated
  from `pml.xsd` and `dml-main.xsd` in the schema zip `gen_schema.go`
  reads (same pin, same SHA-256) by `go run ./tools/coverage --xsd zip`.
  Each item records its XSD type, choice, occurrence bounds and
  enumeration. Caps: a type is not expanded below itself; objects inside
  groups are their own roots; transitions, timing and the slide
  background are not expanded; and value types (the six colour types,
  gradient and pattern fill bodies, effect containers, 3D, list-style
  levels, blips) are enumerated once under a pseudo-root `(type)`, since
  one function reads each wherever it is read. Without the last rule the
  universe has three million paths.
- Registry (`registry.go`): claims per reader and codec, by path pattern,
  with a read status (read-modelled, preserved-raw as raw XML,
  omitted-with-reason, non-goal) and a write status (round-trip-law,
  write-codec, preserved-raw when carried by the codec that rewrites the
  element, non-goal). Facets mark per-value capabilities read from the
  code's own tables (connection sites, connector endpoints) and which
  settable enumerations refuse values outside the schema.
- Verification, in `make check`: every probeable path is set to two
  values (or absent and present) in a probe deck, in up to three
  contexts, and the full JSON view compared; a read claim must match the
  outcome exactly in both directions, value by value for enumerations.
  Write claims run a plan per value and check the XML, then write the
  shown value back and require no change. Carry claims run each codec's
  rewrite with the path set. The operation matrix runs every cell's plan.
  A further test fails when the committed `coverage.json` or
  `coverage.md` is stale; corpus counts live in `corpus.json`, refreshed
  only with `--corpus`.
- First findings: the geometry, line and colour codecs write any value as
  given, including values outside the schema enumerations (preset names,
  dashes, caps, arrows, scheme, preset and system colour names); the text
  grammar refuses them. Modifiers on system and preset colours fail (the
  edit schema table holds only `CT_SchemeColor` and `CT_SRgbColor`).
  Body insets, anchor and wrap are read but not writable, although
  "Properties" lists them as writable. Graphic frames, read-only in the
  design, accept name, transform, move, delete, duplicate and reorder.
- Fixed 2026-11-13 (each described where it now lives under M3): values
  are validated at compile against tables generated from the same
  schemas ("Schema values"); all six colour types take modifiers
  (CT_SystemColor, CT_PresetColor, CT_HslColor and CT_ScRgbColor
  tabulated); `phClr` is refused as a slide colour; body insets, anchor
  and wrap are writable ("Codecs"); graphic frames and ink refuse every
  write ("Operations"). After the fixes the headline moved: settable by
  plans 3.8% → 7.0% of items (17.7% → 18.1% of corpus weight, 21.0% →
  21.6% of object weight); settable or carried 28.4% → 31.9% (45.3% →
  45.9%, 86.2% → 87.3%); the gap 51.0% → 50.6% (30.5% → 30.3%, 3.9% →
  3.4%). Every settable enumerated attribute is now validated (no
  "**no**" rows: `prstGeom/@prst`, `prstDash/@val`, `ln/@cap`,
  `headEnd`/`tailEnd` `@type`/`@w`/`@len`, the scheme, system and preset
  colour names, `bodyPr/@anchor`, `bodyPr/@wrap`), and `bodyPr` anchor
  and wrap went from 0 to all values settable. `phClr` is the one scheme
  value not settable (24281 occurrences, all in theme style matrices).
  In the operation matrix the six "other" cells that were implemented
  (name, transform, move, delete, duplicate, reorder) are
  refused-by-design, and a row for `object.set` `text` (anchor, wrap,
  insets) is implemented for shapes.
- Text formatting, body settings, non-visual properties and connector
  fill (2026-11-13, "Text writes (M3)"): the items that were
  missing are now shown and settable
  (`bodyPr/a:spAutoFit`, `rPr/@lang`, `cNvPr/@descr` on shapes and
  connectors, `cNvSpPr` and `@txBox`, `p:cxnSp/p:spPr/a:noFill`). The overall
  headline: read-modelled 16.4% → 17.9% of items (57.2% → 58.9% of
  corpus weight, 78.5% → 82.6% of object weight); settable 7.0% → 8.2%
  (18.1% → 19.5%, 21.6% → 25.1%); settable or carried 31.9% → 31.9%
  (45.9% → 45.9%, 87.3% → 87.4%); the gap 50.6% → 50.1% (30.3% → 29.9%,
  3.4% → 2.7%). The operation matrix gained rows for connector `fill
  none`, the further body properties, `descr`/`title`/`hidden` and
  `txBox`. The probe fixture's slide relationships are now read back
  with the slide, so a hyperlink's new relationship survives the
  identity check; bullet sizes are probed in their percentage-string
  form. A tab's alignment and a field's language are not claimed
  read-modelled: a tab shows only with its position, which the probe
  does not set beside it, and an empty field shows no language.

## Shared engine (P2)

Settled 2026-11-13 while lifting the format-neutral parts of the write
path out of `internal/pptx` so that the docx side builds on the same
engine. pptx outputs are byte-for-byte unchanged (see each part).

### Schema tables per vocabulary

- `internal/ooxml/schema` holds the generated tables, one file per
  vocabulary: `pml_table.go` (prefix `p`), `dml_table.go` (`a`),
  `wml_table.go` (`w`) and `shared_table.go` (`s`, the shared common
  simple types). Each has the vocabulary's child orders (`Slot`s of
  `Child`ren), the attributes of its tabulated types and their
  children's types, and the simple types those attributes use, each in
  the table of its own prefix. Lookups dispatch on the prefix: `Slots`,
  `Find`, `ChildType`, `ChildOrder`, `AttrType`, `SimpleType`, `Enum`,
  and the value checks `CheckAttr`/`CheckValue` (`ErrSchema`), moved
  from the edit layer. The package imports nothing format-specific.
- `gen_schema.go` (`//go:build ignore`, run from the package directory
  with the zip; it writes the four files) keeps the pinned zip and its
  SHA-256 check; `schema.ZipSHA256` and `schema.ZipURL` are the pin the
  coverage universe uses too, and a test keeps the generator's constant
  equal to them.
- pml and dml tabulate the same fixed list of types as before
  (`wantedPD`). The regenerated tables were compared with the deleted
  `internal/pptx/ops/edit/schema_table.go` by a one-off test that loaded
  both: the 46 complex types, the attributes of 78 types and the 72
  `a:` simple types are identical, the 11 `s:` types the old table held
  are identical in `shared_table.go` (which has 24 now, the rest used by
  wml), and the four object roots the old table listed (`p:sp` is
  `p:CT_Shape`, ...) equal what the schema gives them as children of
  `p:CT_GroupShape`, which is where the edit layer now reads them.
  `go run ./tools/coverage --xsd zip` regenerates the coverage files
  unchanged (7,213 universe items).
- wml tabulates every complex type of `wml.xsd` (282 of 285), so the
  docx side starts from the whole vocabulary. The generator learned
  what wml needs: complex-content extensions (the base type's content,
  then the extension's), element references into schemas that are not
  tabulated (`m:oMath`, `wp:inline`: the child keeps its prefix and has
  no type), a choice of one element (that element, repeated if either
  repeats), sequences and repetitions inside a repeating choice
  (flattened into its alternatives, whose order is free anyway), and
  repeated sequences of `xsd:any` (foreign VML content: nothing to
  place). Content the slot model cannot express exactly is not
  tabulated; the reason is in `wmlUntabulated` (`schema.Untabulated`):
  `w:CT_DocPartPr` (`xsd:all`), `w:CT_RunTrackChange` (a group from the
  math schema) and `w:CT_Tbl` (`w:bookmarkStart` and the other range
  markup appear both before `w:tblPr` and among the rows, so a name does
  not fix a position). The same checks run over the pml and dml types
  and none trips. wml attributes are qualified in documents (`w:val`)
  and tabulated by local name.
- The pinned transitional schema makes run properties (`EG_RPrBase`) a
  repeated choice, so the table fixes no order among them (paragraph
  properties are a sequence); Word writes them in the ECMA-376
  first-edition sequence. The strict schema (5th edition) has the same
  repeated choice, so no schema fixes the order; see "Engine additions
  (P4a)" for how new run properties are placed.

### Plan transactions

- `internal/plan` holds the transaction machinery both formats apply
  plans through, lifted from `internal/pptx/ops` and `internal/pptx/apply`
  unchanged in behaviour:
  - `Tx`: `Begin(path, open, opts...)` opens the package and builds the
    format's workspace over it with `open`, the only other holder of
    the package; `Run(name, fn)` runs one operation, and a failure
    poisons the transaction (`ErrTxFailed`); `Snapshot`, `Commit`
    (through `opc.Package.SaveAndClose`: atomic, nothing written for a
    no-op), `CommitTo`, `Rollback`; `WithIDs` and `IDs` carry the
    `ids.Source`.
  - `WriteSet`: the parts, targets and containers a plan declared, and
    `Verify(pkg, ws, units)`, the commit-time verifier, over a format's
    `Units` (`HasUnits`, `IsUnit`, `Describe`). The pptx edit layer's
    `Workspace` records into a `WriteSet` and its `Verify` passes the
    slide units (shape tree, objects, object-level
    `mc:AlternateContent` and branches) as before.
  - `Finish(opt, build)`: snapshot to a temporary file, let the format
    build the edit result from it through its read model, then commit
    to `opt.Out` (or in place) unless `opt.DryRun`. `Options` is the
    dry run, the id source and the output file.
  - `Result`, the envelope (`dry_run`, `saved`, `aliases`, `changed`,
    `deleted`, `hazards`, `parts`) with `JSON(head...)` for the format's
    leading keys, and `Hazard` with `MarkNew`. `JSON` now returns the
    encoder's error instead of dropping it.
- pptx keeps on top: its operations (`ops.Op`, still implementable only
  inside `internal/pptx/ops`; `ops.Tx` wraps a `plan.Tx` and adds the
  media bookkeeping), the plan JSON and its schema, the slide units, and
  the hazard kinds (`stale-connector`, `dangling-glue`, `group-frame`)
  from the read model; `apply.Result` is the slide and units followed
  by `plan.Result`. `ops.ErrTxDone`, `ops.ErrTxFailed` and
  `edit.ErrUndeclared` are the plan errors; their messages now start
  with `plan:`, as do the commit and snapshot wrappers.
- `internal/archtest` names `internal/plan` as the one package besides
  `internal/opc` that saves a package, and fails when the shared engine
  depends on a format.
- Byte identity, 2026-11-13: `pptx` built from main (6f00f49) and from
  the P2 branch, run over the same plans with `--seed 0 --clock
  2000-01-01T00:00:00Z -o`, on the 3 fixtures and the 1026
  PowerPoint-native corpus decks on disk: the 24 `eval/plans` on their
  task decks, the 3 `FuzzPlan` seeds on each fixture, and generated
  plans on each deck's first slide with objects (add a shape and a
  glued connector, the same as a dry run, move, move and back, set name
  and rotation, set fill and line, delete, duplicate, reorder, group,
  `text.set`, `text.replace`). 10835 runs, 8377 succeeding (7357
  writing a deck) and 2458 failing: exit code, stdout (the edit
  result), stderr, the output deck's SHA-256 and `pptx read --json` of
  the output (slide list, and the slide with `--detail full`) were
  identical in all 10835.

## docx integrity (P4, pulled forward)

`internal/docx/integrity` began as a port of docxdriver 0.5.2's integrity
checks (docs/docx-integrity.md). What it decides differently, since
2026-11-13:

- No round-trip check. docxdriver refused an edit when a part it rewrote
  did not survive its reader and writer unchanged, because it
  re-serialised whole parts. The Go engine edits a lossless tree, copies
  untouched spans and members byte for byte, and verifies the declared
  write set at commit (`plan.WriteSet`), so untouched content cannot
  change; the check and its hook are dropped.
- The commit gate is scoped: `integrity.Gate` checks the changed parts and
  their cross-referenced partners in both packages, and gives the same
  answer as comparing full checks (`TestGateMatchesFullCheck`). Full
  checks stay for `docx validate` and `create` (`integrity.Check`).
- Expected content types come from `internal/ooxml/ctypes`, not a hand-kept
  list; the entries docxdriver had and the table lacks are listed in
  docs/docx-integrity.md. ctypesgen keeps types two Office-authored files
  use (three dropped commentsExtensible; one would admit a rewritten test
  file's application/xml settings and notes parts).
- One schema source: the content model integrity checks (ranks, counts,
  required children and attributes, wildcards) is generated into
  `internal/ooxml/schema` from the pinned zip, beside the slot tables;
  docxdriver's wml-model.json is not kept.
- Integrity reads parts with the engine's tokenizer, so it is not
  independent of the engine's parser; `make conformance` (lxml, Open XML
  SDK) is the independent check.
- Where docxdriver's checks are wrong (non-well-formed XML it accepted,
  attribute errors it named "position ", Rust character classes for
  NCNames, lax xsd:double and xsd:dateTime, unreachable zip checks), the
  Go checks are right; docs/docx-integrity.md gives the evidence.

## Edit core and law harness (P4)

Settled 2026-11-13 so that the docx operations (P5) reuse the pptx edit
layer and law tests instead of re-implementing them. pptx output is
byte-for-byte unchanged (below).

### Package layout

- `internal/ooxml/edit` is the format-neutral edit core. It sits in the
  shared engine beside `tree` and `schema` because what it does is defined
  by the OOXML vocabulary tables, not by a format: it imports `tree`,
  `schema`, `opc` and `plan` and nothing format-specific (the archtest
  shared-engine rule covers it through `internal/ooxml/...`). A separate
  top-level `internal/edit` was considered and rejected: it would be a
  sixth engine root for the same rule, and the core is the one consumer
  of the schema tables' child orders.
- What the core holds, each parameterised by the caller:
  - `NS` (a namespace family: transitional and strict URIs, the prefix a
    new element takes, the schema table prefix), `Name`, `Path`, `Vocab`
    (the families a format writes; `Remap` maps a fragment's transitional
    URIs to the member in scope). `REL` (relationships) is the one family
    the core spells, shared by every vocabulary.
  - `Format`: the vocabulary, the verifier's `plan.Units`, `Type` (the
    complex type of a handle's element: `p:sp` is `p:CT_Shape`, the docx
    side will give `w:p` as `w:CT_P`) and `Bound` (elements a path may
    not step onto: another object).
  - `Workspace`: the write set keyed by part (`DeclarePart`,
    `DeclareContainer`, `Target`/`Peek` returning Handles over the branch
    elements a format resolved), `Verify` through `plan.Verify`, and
    `RawSetAttr` (declaring the nearest enclosing unit).
  - `Handle`: `Find`, `FindIn`, `Elem`, `Branches`; attribute edits
    (`SetAttr`, `RemoveAttr`, `ApplyEach` with `AttrEdit`, `SetAttrAt`
    and `RemoveAttrAt` with a `Locator` for elements a fixed path cannot
    name, `SetChildAttr`, `SetRelAttr`, `SetChecked` which checks the value
    with `schema.CheckAttr` on the type the path reaches); removals
    (`Remove`, `RemoveChildren`, `RemoveExt`); and the schema-placed
    inserts: `Ensure`/`EnsureEach`, `AppendEach`, `AppendExt` (an
    extension list named by the caller: `a:extLst`, `p:extLst`),
    `ReplaceChildren` (a list's content) and `ReplaceRun` (the run of one
    repeated child under a parent, placed by the schema when the run is
    empty: the generalisation of `ReplaceParagraphs`). Every method applies
    to every branch or to none.
  - Unit placement: `Position` (made only by `SlotEnd`, which reads the
    schema's child order of a container type, and by `Before`, `After` and
    `JustAfter`, next to an existing element), `Parse` and `Copy` (detached
    units), `Insert` (with `NodeAttr` assignments on the detached unit's
    own elements, such as a new id), `Move` and `Delete`; each declares
    the containers it changes (and, for `Delete`, the unit).
  - The codec machinery: `Codec[H, T, R]` (a format's handle type, the
    value type and its reading type with `Get` and `Reason`), `Set` (the
    round-trip rule) and `Check`, each taking the format's
    "inexpressible" error so that messages and `errors.Is` stay the
    format's.
- `internal/pptx/ops/edit` is now the pptx layer: slide addresses (`Ref`,
  `Alias`, `Resolve`, `ResolveIn`, `ResolveGlue`, `NextID`), the slide
  units and object kinds, mc:AlternateContent counterparts (which branch
  elements a handle covers), `Anchor` and the object-level wrappers
  (`InsertObject`, `MoveObject`, `RemoveObject`, `DuplicateObject`,
  `GroupObjects`, `Ungroup`, `ReplaceParagraphs`), the slide reads
  (`ParentMap`, `Chain`, `Groups`, `ColorCtx`), relationships (`PartRels`)
  and the pptx names (`P`, `A`, `Q` over the core's `Name`; `Path`,
  `Name`, `AttrEdit` are aliases). Its `Handle` embeds the core's.
  All of that knows slides, shapes or `p:`/`a:` specifics; none of it
  mutates a tree itself any more.
- `internal/pptx/ops/prop` keeps the pptx codec table; `prop.Codec[T]` is a
  generic alias of `core.Codec[*edit.Handle, T, derive.Val[T]]` and
  `prop.Set` passes `derive.ErrInexpressible`.

### Architecture test

- Tree mutators are allowed only in `internal/ooxml/tree`,
  `internal/opc`, `internal/ooxml/edit` and the eval oracle (and in the
  tests named before, plus pptx edit tests, which make undeclared
  changes on purpose). `internal/pptx/ops/edit` no longer has the
  exception: the rule is tightened to the core.
- Element insertion in the core only in `place.go` and `unit.go`.
- `internal/laws` is shared engine (it may not depend on a format), may
  install save faults (`opc.SetFaultHook`), may use seeded randomness and
  the clock for its private copies (determinism exception), and is
  imported only by `_test.go` files.

### Law harness

- `laws.Suite[V]` is one law suite as a table entry: `Read` (every target
  of a document, `Target{Part, Addr}`, with its value as shown), `Show`,
  `Set` (the operation that sets a value; operations are opaque
  `laws.Op`), `Vary`, `Apply` (a plan, in place or to another file),
  `Refused` (the format's documented refusals), `Units` and `Owns` (which
  units of the target's part may change), `Fail` (an operation that
  fails), optional `Undo` (an operation and its exact inverse) and
  `Sticky` (targets whose undo pair restores only what is shown), and a
  per-document `Budget`.
- `Check` runs the five laws on a private copy (`laws.Private`, its own
  directory, mtime two days old): identity (all targets written back as
  read in one plan: bytes and mtime unchanged); inverse (a varied value on
  one target reads back, or is refused); untargeted (`laws.Untargeted`:
  every other part byte for byte, and in the target's part the own bytes
  of every unit not owned, nested units masked, plus the document outside
  its units); atomicity (a failing operation at every position of a plan
  of accepted changes, and a fault at each save stage before the rename,
  first and second occurrence, leave the file and its directory as they
  were; a fault after the rename is not reported); sequencing (undo pairs
  write nothing, `[a, b]` equals `[a]` then `[b]` part for part).
- pptx entries (`internal/pptx/laws/laws_test.go`): `transform` (box,
  rotation, flips through `object.set`; undo through `object.move`;
  inheriting placeholders sticky), `name` and `hidden`. The transform
  suite keeps two pptx-only checks beside the harness: the codec shows
  exactly what the view shows, and the in-memory inverse over every
  object (children before groups) passes the verifier. The atomicity
  tests of `internal/pptx/ops` moved into the harness; the verifier's
  rejection of an operation that changes what it did not declare stays
  there (it needs a test operation only that package can define). The
  M3, M4, picture and text suites still check operations the harness
  does not model (add, delete, duplicate, group, media, text), through
  its `Private` and `Parts`.
- An object id several objects share (`s40~2`) owns every unit with that
  id in the untargeted law: units are not numbered as the views number
  objects (the old per-object comparison keyed objects by view id and
  had no such gap; the harness trades it for comparing every unit and the
  part outside them).

### How the docx operations sit on the core

- `internal/docx/ops/edit` (or a file of `internal/docx/ops`) builds one
  `core.Format`: `Vocab{W, R, ...}` with `w` tabulated, `Units` for the
  body (the body, block-level `w:p`, `w:tbl`, `w:sdt`; header, footer,
  comment and footnote parts likewise), `Type` (`w:p` is `w:CT_P`,
  `w:tbl` would be `w:CT_Tbl`, untabulated today: see the P2 notes) and
  `Bound` (another block). Its resolver turns the plan's addresses
  (paragraph indices, bookmark names, comment ids) into elements and
  calls `Workspace.Target`; a docx handle embeds `*core.Handle` as the
  pptx one does, with one branch (mc:AlternateContent in WML is rare and
  can be refused, as nested pptx branches are).
- Paragraph and run properties go through `Ensure` and `SetChecked`;
  run-property order is not in the transitional table (`EG_RPrBase` is a
  repeated choice), so the docx side supplies that order from
  Word-authored files rather than through `Ensure`.
- Inserting and deleting paragraphs and tables is unit placement:
  `SlotEnd(body, "w:CT_Body", W("p"), ...)` is the end before
  `w:sectPr`; `Before`/`After`/`JustAfter` place next to an existing
  block; `Delete` removes one. Replacing a paragraph's runs is
  `ReplaceRun(nil, W("r"), ...)`.
- Each docx property or operation lands as a `laws.Suite` entry whose
  `Read` goes through the docx read model, as the pptx ones go through
  the views.
- **Strict writes (2026-12-15).** The edit core already maps a new
  element's namespace to the family the part uses; names and values do
  not map, so a write into a Strict part asks `model.Side` (left, right,
  leftChars, rightChars become start, end, startChars, endChars) and
  read and the no-op checks fold them back with `model.SideOf`. The
  table is every pair the pinned Transitional `wml.xsd` declares in one
  type (CT_Ind's attributes; CT_TblBorders, CT_TcBorders, CT_TblCellMar
  and CT_TcMar's children; ST_Jc, ST_JcTable and ST_TabJc's values),
  found by script, and the corpus's Word-saved Strict files use only the
  second names; `w:pgMar` keeps `w:left`/`w:right`. A row's off is `0`
  in a Strict part (ST_OnOff's `on`/`off` are its Transitional union
  member ST_OnOff1). A part or relationship an operation adds goes
  through `edit.Workspace.AddPart`/`AddPartFrom`/`RelType`/`PartXML`,
  which write the Strict namespaces and rebase officeDocument
  relationship types on the package's own officeDocument relationship.
  No Strict schema is pinned (the 5th-edition Strict zip was checked
  once for run-property order and not kept), so other differences
  between the classes (percentage and measure forms, other unions) are
  not derived yet: pinning the Strict schema by checksum in an ignored
  cache, as the MS-VSDX one is, would let a script list them and the
  conformance gate validate Strict outputs.
- **Measures (2026-12-15).** Every length and percentage read shows,
  and every one an operation compares or writes, goes through
  `internal/docx/model/measure.go`: `TwipsMeasure` (s:ST_TwipsMeasure,
  w:ST_SignedTwipsMeasure), `HpsMeasure` (w:ST_HpsMeasure, a whole
  number of half points), `TableWidth` (CT_TblWidth's
  w:ST_MeasurementOrPercent by its `w:type`: dxa a twips measure, pct
  fiftieths or `N%`) and the writers `FormatTwips`, `FormatHalfPoints`,
  `FormatPercent` (keep a stored value that reads as the one asked;
  else the held form, a universal measure written in points; else the
  class's form, Strict points and percentages). The attributes typed
  with a measure union were listed by script from the pinned
  Transitional `wml.xsd` (CT_TblWidth, CT_Height, CT_TblGridCol,
  CT_Spacing, CT_Ind, CT_HpsMeasure, CT_PageSz, CT_PageMar,
  CT_Columns, CT_Column among others); read shows those of
  `view.shownAttrs`, and `view.MeasureFaults` notes each of them whose
  value is in no form read can show. A universal measure rounds to the
  twip as before (sections, indents); a count written with a zero
  fraction (`108.0`, LibreOffice) is the count, any other fraction or an
  exponent form is not a value (tables accepted Rust float syntax
  before). Word's own Strict files (corpus `strict.docx`,
  `tdf79272_strictDxa.docx`) hold widths, margins, spacing and page
  lengths as measures but `w:sz` and `w:trHeight` as counts; both forms
  are valid in the pinned schema, and a new value in a Strict part is
  written as a measure. Corpus count of attributes so held
  (DOCX_CORPUS): 9 files, 200 attributes (one pct `9%`); read now shows 53 declarations of them where it showed 21.
  Every other length write goes through the same writers
  (2026-12-15, docx-strict-lengths): the section operations
  (`ops.setTwips`, the new `w:pgMar` defaults, `w:pgSz`, `w:cols` and
  `w:col`), list levels and html list templates (`build.listNodes`), a
  new table's grid (`build.NewTable`, `build.PlaceTable`) and a table's
  css (`build.tableCSS`), a paragraph's css (`build.ClassLengths`, from
  `build.Properties` and `paragraph.replace`) and a new notes part's
  separators; `model.NewTwips` is the class form of a new length.
  Lengths not in a measure union stay counts: border `w:sz` (eighths of
  a point) and `w:space` (whole points), `w:gridSpan`, `w:gridAfter`,
  and DrawingML extents (EMU). No operation writes a tab stop.
  An `auto` width's `w:w` (2026-12-15, docx-strict-auto, found by the
  Strict schema check of `make conformance`) is a zero length in the
  class's form, `model.NewTwips(e, 0)`: `0` in a Transitional part,
  `0pt` in a Strict one, whose `ST_MeasurementOrPercent` is a
  percentage or a universal measure only (no count, `0` included), as
  Word's Strict files hold it: `table.insert` and html tables
  (`build.NewTable`, `build.PlaceTable`, `build.tableCSS`),
  `table.format` and `cell.format` width `auto`, and `cell.merge`'s
  `w:tcW`.

### Engine additions (P4a, 2026-11-13)

- **Created-node record.** The core records every element it creates
  (Ensure, the placed inserts, Insert, the structural verbs) per part:
  `Workspace.Created`, `CreatedIn`, `Handle.Created`. It is for write-set
  verification and id assignment only, never for choosing which
  revisions to accept: isolating a span splits runs and revision
  wrappers, so a created element can carry another author's existing
  revision.
- **Structural verbs** (`structure.go`, an archtest place file), each on
  an element strictly inside a handle's branch and outside any bound
  unit (`ErrOutside`): `SplitAt` (copying chosen property children such
  as `w:rPr` to the new half), `SplitText`, `Wrap`, `Unwrap`, `Rename`
  (same namespace; `tree.Node.Rename`), `SetText`, `SetNodeAttr`,
  `RemoveNode`. `Into` places at the end of a list in a vocabulary the
  schema does not tabulate (next to its last element).
- **Write-set kinds.** `plan.WriteSet.DeclareRootNamespace` (a part root
  may gain `xmlns:p` and append declared prefixes to `mc:Ignorable`) and
  `DeclareRepair` (an element anywhere may gain or rewrite one identity
  attribute: a repaired `w14:paraId`, even in a part no operation
  targeted). Verify compares those start tags without the declared
  attributes (`tree.Node.StartTagWithout`) and checks the values instead.
  The core writes them with `EnsureRootNamespace` (docxdriver's
  `ensure_prefix_declared`, which refuses a prefix bound to another
  namespace instead of writing into it), `Repair`, and `SetCreatedAttr`
  (ids on created elements only).
- **docx units** (`internal/docx/edit`): the body; every `w:p`, `w:tbl`,
  `w:tr`, `w:tc`; `w:sectPr` outside `w:sectPrChange`; a `w:sdt` (with
  its `w:sdtContent`) or `w:customXml` not inside a paragraph; in the
  main document, header and footer parts (other parts are declared
  whole). `Type` gives the schema type by walking up to a paragraph,
  row, cell, body or part root (`w:CT_Tbl` is untabulated; its own
  children are fixed by name); `Bound` is any unit.
- **Paragraph identity** is resolved once when the docx workspace opens
  (`edit.New(pkg, Options{Source})`), as the read model resolves it, and
  bound to the nodes; `Finish` (below) persists missing ids and gives a
  created paragraph without a unique valid id (a copy) a fresh one, so an
  original keeps its id wherever its copy lands.
- **One allocator** on the docx workspace, deterministic: revision ids
  unique across the package (`RevisionID`, seeded once by the largest id
  of every story part and by the ids each held as stored, and used by
  the reviser's `Finish` through `SetIDs`; `RenumberRevisions` for
  cloned revisions; hunt 4 finding 1: docxdriver numbers per part),
  inserted paragraph ids from `sha256(source) | op index | slot` (slot 0
  for `paragraph.insert`, 1..n for table cells; the plan's bytes are not
  mixed in), comment ids, comment paragraph ids unique across
  every part, durable ids, bookmark ids across stories, `numId` and
  `abstractNumId` from the numbering part's working tree (no cache),
  relationship ids and part names.
- **Registry** (`Workspace.Registry`): tables, rows and cells bound at
  open by position and later by alias, refreshed after structural
  operations; paragraphs by bound id; aliases and groups; section
  handles; each paragraph's visible text at open for the "changed by an
  earlier operation" diagnostic.
- **Comment parts** are kept consistent as one unit: the four parts are
  found through the main document's relationships (docxdriver always
  used `word/comments*.xml`), missing ones are created with their content
  type and relationship, and removal touches only existing parts
  (docxdriver's delete wrote empty, unregistered parts).
- Content and relationship types for the comment, header and footer
  parts were already in `internal/ooxml/ctypes` from at least two
  Office-authored files each (commentsExtensible from two).
- **Run-property order.** The premise that the strict schema fixes the
  run-property order is wrong: in ECMA-376 Part 1 5th edition
  (`OfficeOpenXML-XMLSchema-Strict.zip`, SHA-256 73fab4b0...16a816f7,
  inside the edition's zip 9d0bcad9...fd464d4129, checked 2026-11-13 and
  not kept) `EG_RPrBase` is the same repeated choice as in the
  transitional schema, so neither fixes an order and any order is valid.
  No override table is generated. `Format.PropertyChoices` names the
  types whose repeated choice holds once-only properties (`w:CT_RPr`,
  `w:CT_ParaRPr` and their originals); Ensure places a new one by the
  alternatives' declaration order in the table (the order Word writes),
  keeps an existing one, and never reorders or flags existing children.
- **Pre-existing defects never block an edit.** Placement and the order
  tables only position new children. Elements the table does not know
  stay attached to the element before them and never stop a placement;
  with no known sibling the new child goes first. Placement refuses only
  a child the schema does not allow under that parent. Existing children
  out of order stay as they are.
- **Opening despite defects.** `opc.Open` refuses only a file that is not
  a zip or trips a safety limit (a missing main part is the format's
  refusal). A duplicate part name keeps the first entry and copies the
  rest through on save; a content types stream whose root is not Types
  reads as declaring nothing and is copied through byte for byte when the
  plan adds no part. An operation that must register a part checks
  `Package.RegistersTypes` and refuses up front, before any work; nothing
  fails at write time. Both defects are listed in `Package.Notes`.
- **Regions.** `Workspace.Range` (a run of one container's units),
  `Story` (a story container's content) and `Part` open a Handle whose
  verbs work across units; the write set is declared when the region is
  opened, from the operation's scope, never at mutation time. Moves
  (`PutBefore`, `PutAfter`, `Append`, `Prepend`) take only elements
  already in the region; new elements go through `Ensure`, `EnsureIn`,
  `PlaceNew` (schema-placed) or `ReplaceWith` (same name, same place).
  `Private(format, root)` is a region over a never-saved copy.
- **Paragraph joins.** `Workspace.JoinParagraphs(region, survivor,
  absorbed)` decides by `IdentityMoves` (absorbed has live content and
  survivor has none), the one rule the settled views use too; it moves
  the id binding and stored attributes, records the absorbed id so the
  registry refuses it (`Registry.Joined` names the survivor), and lists
  the join (`Joins`).
- **Persisting ids.** On a save that is not a no-op, `Finish` writes every
  paragraph id missing from the main document (untargeted paragraphs
  included: left unstored they would be re-derived from the changed
  bytes and agents' addresses would break; the one stated exception to
  leaving untargeted content alone). Stored malformed or duplicate ids
  are never rewritten; duplicates are addressed by position.

## docx read side (P3)

Settled 2026-11-13 with the port of docxdriver 0.5.2's read and find.

- `internal/docx/model` is the one read model: `Package` (a part is read
  when it is first used, so a corrupt member nothing needs does not fail
  the open; exact, case-sensitive part names over `opc.OpenBytes`), `XML` with docxdriver's
  name rules (elements by local name, a `w` check also accepting no
  namespace, attributes by local name whatever the prefix), paragraphs and
  their views, revision markers, `w14:paraId` resolution, segments,
  numbering (list labels and membership; a label that shows a Roman
  numeral above 32,767 is not built: read shows the item without
  `data-marker`, find without `number`). `Document`
  bundles the package, the main document and the input hash and computes
  the shared derived facts once (paragraph ids, list markers and lists per
  view) for every view over it: read, find, and next the HTML
  projection.
- `internal/docx/read` is the read and find surface; its results have the
  shape of `docs/contract.md`, written by its own encoder (keys in sorted
  order, only quotes, backslashes and control characters escaped). Equations are LaTeX, the CLI's one
  equation format: `read.Options.Equation` (from `internal/docx/math`)
  converts them for paragraph entries (`equations[].latex`) and the HTML
  projection alike; there is no MathML on the docx side.
- `cmd/docx` (now `internal/docx/cli`) is built on `internal/cli`, like the other tools; it takes a
  file at any path.
- `internal/docx/view` is the HTML projection (docxdriver's `html/render.rs`,
  `surface.rs`, `ctx.rs`, `styles.rs`, `chrome.rs`, `compact.rs`,
  `assets.rs`), a third view over `model.Document`: sections, explicit
  headers and footers, body blocks with nested lists and tables, notes, the
  style cascade, agent markup (`AgentHTML`) and asset aliases. `read --kind
  document` (the default) and `document_ui` assemble its JSON in
  `internal/docx/read`. `AffectedMarkup` gives the per-paragraph block
  markup edit reports will carry.
- Equations: LaTeX is the docx CLI's one equation format. The projection
  renders `<equation display="inline|block" data-docx-equation="N">` with
  the LaTeX text-escaped (N: 1-based position among the paragraph's current
  equations, the address equation operations take), through an injected
  `view.EquationFunc` (`math.OMMLToLaTeX` in the CLI); no `<math>`. A
  document with equations and no converter is an error, never a silent
  omission. The converter needs no n-ary limit defaults from the settings
  part: an n-ary without `m:limLoc` is LaTeX without `\limits` or
  `\nolimits` and converts back without `m:limLoc`, so it keeps meaning
  "the document's default" both ways (docxdriver's MathML needed the
  defaults; `model.MathLimits` is gone).
- Equation losses (settled 2026-11-13). `math.OMMLToLaTeX` lists what the
  LaTeX cannot carry. Read never drops content silently: each equation
  whose LaTeX leaves out content (`math.LossContent`: tracked revisions
  inside the equation, hidden limits or degrees with content, anchors and
  other WordprocessingML inside it, unknown elements, ...) names it, sorted
  and without repeats (`view.ContentLosses`), in `data-docx-loss` on its
  `<equation>` (separated by `; `) and in `equations[].loss` (a list) in
  paragraph entries; both are absent when nothing is lost. Formatting
  losses (`w:rPr` fonts, size, kerning, colour, language, and `m:ctrlPr`)
  are not listed (planner decision 2026-11-13; corpus `w:rPr` inside
  `m:r`: rFonts 414, Word's Cambria Math, sz/szCs 33, kern 22, color 14,
  lang 8, b/i 3): run formatting is not part of the LaTeX surface, which
  carries the semantic styles only (`\mathrm`, `\mathbf`, `\boldsymbol`,
  italic letters by default, `\mathbb`/`\mathcal`/... alphabets). HTML
  input ignores `data-docx-loss`.
- Write side (P5): an equation an edit leaves unchanged keeps its OMML
  bytes. A replaced equation's new runs inherit the replaced equation's
  run formatting, its most common `w:rPr` (`math.RunProperties`), through
  `math.LaTeXToOMMLWith(latex, display, math.Options{RunProperties: ...})`,
  so a replacement does not visibly change font, size or colour. The
  option declares `xmlns:w` on the output root; the HTML input's block
  merge copies only `m:oMath` children under a root declaring `m`, so
  formatted output must not go through that merge until it carries the
  `w` declaration too.
- `replace_equation`'s `latex` is checked and canonicalised with
  `math.CanonicalLaTeX` in display math unless `display` is false: with
  `display` unset the target keeps its form, known only at apply, so the
  plan accepts the display superset (top-level `\\` lines) and apply
  refuses lines on an inline target. Malformed LaTeX is an
  invalid_operation at `ops[i].latex`.
- The final and original views render what accept-all and reject-all
  leave, as docxdriver does: `revise.Settle` (the revision core, below)
  settles a private copy of the main document and its headers and footers
  through `edit.Private`, and the copy renders under the source's
  paragraph addresses (a join moves the identity, as Word does). The copy
  is parsed for the purpose and never saved. Move range markers and
  gridAfter padding are settled too (the projection shows neither); list
  definitions a rejection orphans are dropped only by revision_settle.
- Recursion: the renderer recurses only over trees the tokenizer built;
  nested HTML lists stop nesting at 256 levels (Word has nine).
- Text and offsets (B8, B8b): `model.Classify` is the one taxonomy of
  paragraph content and `model.LeafText` derives from it (table in "docx
  span engine (P4e)" below): text leaves their text, tabs, breaks and
  hyphens one fixed character, objects one U+FFFC (nothing inside them).
  Read text, find, segments (the edit side's selection space), selections
  and comment anchors all count this way, so no selection spans a break,
  tab, symbol, equation or drawing unseen; docxdriver counts only `w:t` and
  `w:delText` (an intended difference).

### What read, find and the writes decided (moved from the parity baseline, 2026-12-16)

The docx tool was compared with docxdriver 0.5.2 until 2026-12-15. Each
difference was decided on its merits and recorded beside the comparison;
the ones that are design decisions, and not recorded elsewhere in this
file or in `docs/contract.md`, are these.

Reading:

- A text leaf outside any run (`w:t` directly in a paragraph,
  `testdata/docx/rich-bare-text.docx`) belongs to no run; it is listed
  and counted like any other text.
- Comment anchors are in the paragraph's text space (`model.LeafText`):
  the branch of an `mc:AlternateContent` read does not show and the
  paragraphs of a nested text box do not count (`tdf154478.docx`). A
  comment range stops at an end marker between paragraphs; it does not
  add an empty range to the next one.
- Headers, footers, notes and the comment parts are found through the
  main part's relationships, the target resolved like every other, with no
  fallback to a conventional name
  (`TestCommentPartsByRelationship`).
- A text box's paragraphs are shown, found and listed as a story of
  their own (`view/boxes.go`), in an aside, because an edit reaches them:
  `text.revise` with `all` changed words read never showed. A box stored
  twice (`mc:AlternateContent`) is shown once, the first branch holding
  one (`model.FindTextBoxes`); the other branches are stored copies:
  counted for `~n`, never addressed. A box list is numbered with the other
  boxes of its part, apart from the body's lists. The tables of a box have
  no address, as before.
- An `mc:AlternateContent` outside a run holds content of the story: its
  effective branch (`mc:Fallback`) is shown, and the others
  (`model.TextBoxes.Left`) are kept from every operation, the settling of
  all revisions included, with a note, rather than shown: no document of
  the corpus has one with text, and showing two forms of one paragraph
  would show words no program displays together. The same holds for a
  stored copy of a text box that reads differently (`Unedited`).
- A comment's text box is noted, not addressed: a comment is a `text` in
  `comments`, not markup, so there is no place to show a paragraph's id.
- A part in UTF-16 is read as its text in UTF-8 (UTF-16, under Engine).
- A stored `w14:paraId` is the paragraph's address even when it repeats
  (`id~2`) or is 80000000 or above: rewriting it would change addresses
  between saves and break the `w15` references to it. Only a value that is
  not eight hex digits gets a provisional address, with a note.
- Grid columns count `w:gridBefore`, as `table:N/column:N` does.
- A hyperlink's `w:anchor` is shown as the fragment of its href and
  written back from there, so two links to different places in one page
  stay apart.
- Table, row and cell `properties` hold element children only, each with
  its attributes and its own child elements (borders, cell margins).
- Indents are resolved attribute by attribute through the document
  defaults, the style chain and the paragraph; a nonzero character-unit
  indent overrides the twips beside it or inherited and is not shown as a
  length, a zero one leaves the twips (`cjklist30.docx`).
- Lengths and percentages go through one parser
  (`internal/docx/model/measure.go`) that takes every form the schema's
  measure unions allow; a value in none of them is left out with a note.
- Find lists the paragraphs read shows and no others, in each view: not a
  vertically merged continuation cell, a row or paragraph the view
  removes, or the stories of a section whose break it removes
  (`view.Visibility`, `view.ForDocument`). Apply refuses an address read
  does not show as `not_found`.
- A run's direct properties, its character style and its paragraph's
  style are kept apart in the markup; a direct override of a character
  style sits on the style's span.
- Content after the last body-level `w:sectPr` belongs to the last
  section, and an empty last section is shown.
- A `w:rFonts` whose font name is empty names no font; the run keeps its
  other formatting (`font-name-is-empty.docx`).

Writing:

- An operation that must add a part to a package whose content types
  cannot register one refuses up front (`unreadable_target`); one whose
  own target part is malformed refuses with the same code. A defect an
  operation does not need never blocks it.
- After the operations of a plan, `apply` writes what changed in a shown
  text box into its stored copies (`apply/boxcopies.go`), whatever the
  operation: paragraph by paragraph where the box kept its paragraphs,
  the whole content otherwise, so a copy keeps its own bytes elsewhere. A
  copy that read differently before the plan is left, with the hazard
  `text-box-copy`. Of 446 boxes stored twice in the corpus, 444 read the
  same. A part whose bytes name no `txbxContent` and `AlternateContent`
  is not parsed for this.
- A copied or merged cell paragraph gets a new id, never the original's.
- Direct replacement of text keeps the replaced run's properties, as the
  tracked form does.
- A reply is anchored where its thread is, and `comment.set_status`
  registers the parts it writes. A comment on a selection inside an
  insertion covers the selection, not the whole insertion.
- A direct deletion inside the author's own pending insertion removes the
  text and does not leave an empty pending revision. Direct mode never
  settles another author's revision, also where it empties it.
- A note goes with its last reference. Settling all settles the notes'
  revisions too.
- Deleting a story's last paragraph keeps the previous paragraph's
  properties, its mark's run properties included; the last paragraph's own
  are recorded as tracked changes (ruling B37).
- Each authored revision has its own id, and ids are unique across the
  package; `revision:n` is refused as `unreadable_target` when the input
  gives one id to several revisions.
- A plan that asks for what the document already has writes nothing, so
  provisional paragraph ids stay unstored.

## docx span engine (P4e)

Settled 2026-11-13. `internal/docx/span` is the one span engine of
replace_text, revise_text, replace_paragraph, format_text, comment_add and
the bookmark operations; comment and bookmark anchors use the same Select
and Isolate, with no anchor code of their own. It authors no revisions:
the revision core (P4c) consumes isolated spans.

### Taxonomy (`model.Classify`)

| Kind | Elements (w namespace, transitional or Strict, unless noted) | Text | Span ops |
| --- | --- | --- | --- |
| text | `t`, `delText` | their characters | split at any character |
| char | `tab`, `ptab` "\t"; `br`, `cr` "\n"; `noBreakHyphen` U+2011; `softHyphen` U+00AD | one character | whole |
| object | `m:oMath`, `m:oMathPara` (any namespace), `sym`, `drawing`, `pict`, `object`, `contentPart`, `footnoteReference`, `endnoteReference`, `footnoteRef`, `endnoteRef`, `annotationRef`, `separator`, `continuationSeparator`, `pgNum`, `dayShort`, `dayLong`, `monthShort`, `monthLong`, `yearShort`, `yearLong` | one U+FFFC | whole, never split or dropped |
| marker | `bookmarkStart/End`, `commentRangeStart/End`, `commentReference`, `permStart/End`, `proofErr`, move and custom-XML range markers, `lastRenderedPageBreak`, `fldChar`, `instrText`, `delInstrText` | none | inside a span only between its first and last character; at an end it stays outside |
| wrapper | `r`, `hyperlink`, `smartTag`, `customXml`, `dir`, `bdo`, `fldSimple`, `sdt`, `sdtContent`, `ins`, `del`, `moveFrom`, `moveTo`, `ruby`, `rt`, `rubyBase`, `mc:AlternateContent` (effective branch) | its content's | runs split; other wrappers kept whole or descended |
| properties | `pPr`, `rPr`, `sdtPr`, `sdtEndPr`, `smartTagPr`, `customXmlPr`, `rubyPr` | none | `rPr` copied to both halves of a split run |
| story | a nested `p` (text box) | none (its own story) | untouched |
| unknown | anything else | its content's, as read | preserved byte-identical; a span end below it is refused (`ErrUnknown`) |

Blockers are docxdriver's labels (`span.Blocker`): comment markers and
references "comment", `fldSimple`/`fldChar` "field", `drawing`/`object`/
`pict` "drawing", note references "note", `sdt` "structured document tag".
Unknown content is not a blocker: `Isolated.Unknown` lists it, and an
operation that would drop or rewrite it keeps it whole or refuses; one that
only marks the span leaves it.

### API

- `span.Read(p)`: a paragraph of the working tree (or the read model) with
  its all-view segments and per-view visibility; `Text(view)` equals
  `model.ParagraphText`.
- `Para.Select(view, start, end)` and `Para.Find(view, needle)`: a view's
  character range (non-overlapping matches, as docxdriver counts them) to
  a `Span` in all-view offsets; a non-empty selection runs from its first
  visible character to its last, hidden content between included; an
  empty one is a point.
- `span.Isolate(handle, span)`: splits the text leaf and the run at each
  end through the edit core's `SplitText` and `SplitAt` (w:rPr copied),
  sets `xml:space` on halves that need it, and returns `Units`, the
  maximal elements wholly inside. Every refusal (`ErrBareText`,
  `ErrAlternateContent`, `ErrNestedLeaf`, `ErrUnknown`, `ErrRunOrder`,
  `ErrRange`) is found before anything changes; it is an operation-level
  error and the document is unchanged.

### One tree, normalised at the accessor

- `model.Package` wraps the opc package and reads parts lazily; parsed
  parts are the opc package's own trees (`Package.XML`, `Part`), from the
  original bytes, so read and edit share one tree per part and
  `model.OpenPackage`/`NewDocument` read an edit workspace's working copy.
  Line ends are normalised only by `model.TextContent` (text and CDATA);
  untouched parts keep CRLF and are copied through. Parse errors are
  positioned in the normalised bytes, as docxdriver counts. Every read and
  find output on the fixtures, authored files and corpus/lo is
  byte-identical to the eager, pre-normalising model (14,405 corpus XML
  parts contain CR).
- UTF-16 rule: read and edit work on the opc package's text of the part in
  UTF-8 (UTF-16, under Engine).
- Strict: `model.WordML` is the transitional and Strict family; Strict
  documents read like transitional ones (docxdriver refuses them). An
  operation that cannot write Strict refuses with `model.ErrStrict`
  (`Document.IsStrict`), never read.
- Damaged parts: a part that cannot be read or is not well formed disables
  only its own facet (styles, numbering, comments, a story part, an image)
  with a `model.Note` {at, reason}, carried on read and find results as
  `notes`; only a read targeting that part (the styles listing) fails. An
  unread damaged member never fails an open or an edit.

## Revision core and apply pipeline (P4c)

Settled 2026-11-13.

- `internal/docx/revise.Settle(editor, scope, Options{Accept, Select,
  Moved})` is the one settle engine: all revisions, a set, or one, under a
  scope (a body, a header or footer root, a paragraph). Order is
  docxdriver's: rows, content wrappers first first, paragraph marks last
  first (a join moves the joined paragraph's identity onto an empty next
  paragraph), cells (rows that lose one are padded with w:gridAfter),
  property records, then the range markers of settled moves. It replaces
  docxdriver's three implementations (accept_reject_all,
  accept_reject_one, accept_new_revisions), which disagree: the last one
  skipped row marks and picked "new" revisions by author and node age, so
  it also accepted split copies of existing revisions.
  `Options.DropEmptiedLinks` (revision.accept and revision.reject, and
  the final and original views) then removes a w:hyperlink that
  settling a wrapper inside it left holding only range markers, which
  stay in its place; docxdriver leaves `<w:hyperlink/>`, which read
  showed as an empty `<a>`. A hyperlink empty before settling stays. The
  Reviser's own settling (direct mode) does not ask for it, so direct
  writes keep docxdriver's shape (wt/docx-link-split). A `w:fldSimple`
  whose whole result an accepted deletion takes goes the same way, in
  direct mode too: left empty, Word would compute it again. One that was
  empty before stays.
- The `Reviser` authors content wrappers (`Insert`, `Delete`), marks
  (`MarkParagraph`, `MarkRow`) and property records (`Property`:
  snapshot, mutate, record only if the base properties changed; an
  existing record keeps its snapshot). It edits the author's own pending
  insertion instead of revising it (Word's rule). It keeps a ledger of
  the elements it authored; `Finish` numbers them in document order from
  the part's highest revision id (track) or accepts exactly the ledger
  (direct). Nothing else decides what direct mode accepts.
- Direct mode per operation is table data: `OpDef.Direct` is
  AcceptAuthored, OwnPath, Same or OnlyDirect, with `TrackGuards` and
  `DirectGuards` for refusals in one mode only.
- Mutation goes through region handles of the edit core (`Story` per
  settled scope, `Part` for numbering, `Private` for the projection's
  copies), whose write set is declared when they open; an edit that
  widens past its region is refused (`ErrOutside`) and would fail
  verification (`TestRegionScoping`). A join calls the workspace's
  `JoinParagraphs` before content moves (identity and the gone id); a
  table emptied by a cell deletion becomes an empty paragraph in place
  (`ReplaceWithNew`); a property record is parsed whole and placed by the
  schema; a short row's `w:trPr` is rebuilt in place with `w:gridAfter`
  first (`CT_TrPrBase` is a repeated choice the schema cannot place in).
- Oracle bug fixed: rejecting a paragraph mark's `rPrChange` whose
  snapshot holds the mark's own revision brought that revision back
  (n830205.docx keeps a `w:del` after reject-all, so a second reject-all
  changes the file); the restored snapshot leaves mark revisions out.
- `internal/docx/apply.Run(path, plan, options)` returns a Result value
  (outcome, diagnostic, report with each operation's affected markup from
  the snapshot's HTML projection, changed parts); the CLI contract
  renders it. A plan that changes nothing writes nothing, not even the
  paragraph-id repair (reading the file gives the same ids); docxdriver
  writes the repair.
- The integrity gate compares before and after only, per instance:
  `integrity.Introduced` refuses a kind of which the output has more
  instances than the input in that part (messages carry no positions, so
  instances are equal), so a new instance of an existing fault is
  caught and existing faults never block a save. A refusal is
  invalid_output at the operation that first changed the part. Attributing
  findings to created and changed nodes needs located findings from
  `internal/docx/integrity` (open).
### Settling by author and by paragraph (D6, 2026-11-14)

- revision.accept and revision.reject take the selection
  revision.convert_to_formatting already took: `at` one revision,
  `all`, or `at` a list of body paragraphs, with `author` narrowing
  `all` or the paragraphs. It is one `revise.Settle` run per part with
  `Options.Select` from `revise.Selection`; nothing else changed in the
  engine's order.
- A revision belongs to every w:p it sits in (`revise.Owners`): its own
  and, in a text box, the story paragraph anchoring it, where Settle and
  the listing place it. Row and cell markers and table, row and cell
  property records belong to no paragraph: settling one changes a row
  or cell, so a paragraph list never selects them. With paragraphs,
  only the body is settled; with `all`, the headers and footers the
  sections use too, each opened as a region only when it has a revision
  the selection picks.
- Both the listing and `revision:n` go by one list (`revise.Revisions`):
  the revisions of the story's paragraphs, the row marks, then, in
  document order, the changes of tables, rows, cells and sections
  (`revise.StructureRevisions`), which docxdriver leaves out. So it leaves
  out the `w:ins` of a `w:numPr`, which follows its paragraph's records. `at` gives
  what one changed, from `view.TablePositions`, as the markup shows it.
- A row with both `w:ins` and `w:del` is two revisions, each settled by
  its own author and id; the row goes with either's removing side.
- `w:cellMerge` (ECMA-376 17.13.5.3) is settled after the property
  records: accept writes its `w:vMerge` state as the cell's own, reject
  its `w:vMergeOrig` state, an absent one meaning no merge; a record that
  gives neither only goes, for what the cell was cannot be told.
- `w:tblGridChange` has no author (CT_Markup). By author it goes with
  that author's table, row or cell changes in its table: rejecting
  restored cell spans against the new grid otherwise breaks the grid
  (testTrackChangesInsertedTableCell.docx was refused with
  invalid_output).
- Fixed in the engine while porting: rejecting a paragraph mark's
  rPrChange also removed the mark's current insertion, deletion or move
  (the restored snapshot leaves its own mark revision out, P4c, but the
  current one went with the replaced properties). Under a narrowed
  selection that dropped another author's pending revision
  (tdf123460.docx); it now stays first in the mark's w:rPr.
- Laws (`internal/docx/apply/laws_settle_by_test.go`, on the law inputs
  and the corpus): the change-mode law of each plan; settling author by
  author equals settling all; settling paragraphs leaves every other
  paragraph's own bytes, in order (`laws.Kept`, the untargeted law for
  operations that may merge or remove their targets), and every part
  but the document and numbering; accept-by-author then reject-all
  equals the direct form (the AcceptAuthored mode law with the
  pipeline's accept by author); atomicity at an operation and at each
  save stage.

### paragraph.delete and comment.add (P4, 2026-11-13)

- `Reviser.DeleteParagraphs` is delete_paragraphs in the revision core:
  the author's own pending paragraph goes outright; otherwise
  `DeleteContent` wraps each run (and paragraph-level equation) in its own
  w:del, inside hyperlinks, fields, smart tags, custom XML, bidi wrappers
  and foreign insertions (nested w:del), and removes the author's own
  insertion (Word's rule; docxdriver nests a w:del in it and leaves it
  empty in direct mode, W11). The mark is deleted when the next block is
  a joinable paragraph and the paragraph ends no section; otherwise the
  previous joinable paragraph's mark is deleted and the target adopts its
  properties (`AdoptProperties`, a w:pPrChange with its own), so
  accepting leaves no empty paragraph and keeps the section break. A
  content control in the live content is refused before any change.
  docxdriver leaves paragraph-level equations, fields and custom XML
  live; Go deletes their runs too.
- `Reviser.SetJoin` gives the reviser the workspace's `JoinParagraphs`,
  so joins it makes (deleting the author's own inserted mark, and direct
  mode accepting a deleted mark) record the join and move the identity
  as revision_settle's do.
- comment.add anchors through the span engine: `Para.Find` in the final
  view (or the whole paragraph in all-view offsets, deleted text
  included, as docxdriver), `span.Isolate`, and `Isolated.Blocker` for a
  selection. The range markers sit exactly at the span's edges, inside
  hyperlinks and revision wrappers too (docxdriver widens the range to
  the paragraph child holding each edge, W13). The reference run follows
  the range end at paragraph level.
- `w:CT_RunTrackChange` (the content of w:ins, w:del, w:moveFrom,
  w:moveTo) is tabulated: gen_schema.go loads shared-math.xsd for its
  groups only (`foreignGroups`), so m:EG_OMathMathElements enters the
  slot as untyped m: names, as element references into other schemas
  do. PlaceAt and the other schema-placed verbs now work inside revision
  wrappers; only that one wml type changed, pptx tables are unchanged. Comment
  parts that cannot be read, or registered when missing, refuse the
  operation with unreadable_target before any change.

## HTML lowering and paragraph.insert (P4, 2026-11-13)

- `internal/docx/build` is the one lowering from `html.Item`s to
  WordprocessingML for every op that takes `html` and for `create`.
  `Inline(handle, p, before, atoms, Options)` places one paragraph's
  content: runs (consecutive characters of one formatting share a run and
  a `w:t`; a break or tab rides in the run before it), one `w:hyperlink`
  per link (relationship from `Options.Link`), `w:fldSimple` for PAGE and
  NUMPAGES, equations. Elements are parsed detached and placed with
  `PlaceAt`/`PlaceNew`; run properties go in through `EnsureIn`, so they
  stand in declaration order whatever order the HTML nested them in.
  `Properties` writes a paragraph's style (h1-h6, class) and CSS where
  the schema puts them (docxdriver wrote `w:jc` before `w:spacing`).
  `InlineAtoms` is the safe inline gate of one paragraph's content
  (docxdriver's parse_with). It authors no revisions: `Content.Groups`
  are the sibling runs one `w:ins` may hold (a link's runs are their own
  group, inside the hyperlink), which the op hands to its Reviser.
- Identity: an equation carrying `data-ref` resolves through
  `Options.Identity` to the original element and is copied byte for
  byte; its LaTeX must be the original's (a changed text under a ref is
  refused, never silently dropped); an unknown ref is `not_found`. New
  equations go through `math.LaTeXToOMMLWith` with
  `Options.EquationRunProperties`. The docx vocabulary now tabulates
  Office Math (`edit.M`), so equations are placed like runs.
- `paragraph.insert` places the new paragraphs empty beside the anchor,
  opens one region over them, gives each its allocator id (slot n for
  item n), the explicit style or the anchor's inherited base properties
  (or a heading's next style), and its content; content and mark are
  authored through the Reviser in both modes. Inserts after one anchor
  keep plan order (`Registry.InsertAfter`). `table:N` counts the body's
  effective tables as they stand, as docxdriver does.
- Aliases (`internal/docx/apply/aliases.go`): before each op, aliases in
  its paragraph address fields are replaced by ids on a copy of the op (a
  group stands for its first member before, its last after, and expands
  in a list field; a group in a one-paragraph field is
  invalid_operation); a reused `as` is refused before the op runs; after
  it, `Env.Created` binds `as` (a list binds the group and `name_N`). The
  result's `aliases` maps each alias to its address (groups by their
  members).

## Scaling and memory budget (P4 close-out, 2026-11-13)

Every command's cost is linear in the document: bytes allocated and
allocations made on an input of four times the units may be at most 5.5
times as much (linear gives about 4, quadratic 16); time is reported,
not checked. `make scaling` checks it
(`internal/laws.Scales`, run by `TestScaling` in `internal/docx/apply`
and `internal/pptx/apply` at 1,000 and 4,000 paragraphs or shapes, about
seven seconds); it is a `make ci` step and part of `make test`. On the
P4 base it fails: create allocated 10.2 times as much and took 14 times
as long at 4,000 paragraphs as at 1,000.

Memory budget (P5 memory work): `TestMemoryBudget` in
`internal/docx/apply`, run by `make scaling`, measures each docx command
once on a created document of 4,000 paragraphs (`laws.WithinMemory`) and
fails over its budget in `memoryBudgets`: the peak live heap over the
command's checkpoints (an Options field, `Checkpoint`, of apply and
read, and `create.BuildAt`, called where the command holds the most;
each runs a full collection and reads the live heap, less what was live
before), and the bytes allocated. Both are deterministic, so the gate
holds on a loaded machine. A budget is the measured number with about
twenty percent of margin; a change that shrinks a command lowers its
budget in the same commit.

The scaling gate likewise fails on deterministic costs only: the ratio
of bytes allocated and of allocations made. Time is logged, never
checked: under go test ./... a linear read measured 10.9 times.

Budget for a one-paragraph edit: `docx apply` at most three times
`docx read` of the same document, in time and peak memory, at 20,000
paragraphs. Peak memory is the parsed tree's order: one working tree,
plus at most one of the integrity check's view or the output's read
model at a time.

Measured (Apple M3 Pro, `docx` CLI, wall time, peak RSS and the largest
live heap after a GC; documents of n paragraphs with bold, italic and a
link each, a heading every fifty; document.xml is 8.6 MB at 20,000):

| n | command | before (992cd3e) | after |
| --- | --- | --- | --- |
| 10,000 | create | 64.9 s, 1,912 MB (live 1,014) | 0.97 s, 239 MB (live 105) |
| 20,000 | create | 309.5 s, 3,230 MB | 1.95 s, 419 MB (live 201) |
| 10,000 | read | 0.64 s, 247 MB | 0.46 s, 178 MB |
| 20,000 | read | 1.30 s, 495 MB (live 221) | 0.94 s, 341 MB (live 162) |
| 20,000 | find | 0.64 s, 323 MB | 0.34 s, 185 MB |
| 10,000 | apply (paragraph.format, direct) | 6.34 s, 443 MB | 1.39 s, 329 MB |
| 20,000 | apply (paragraph.format, direct) | 12.84 s, 863 MB (live 455) | 2.80 s, 580 MB (live 304) |

At 20,000 paragraphs apply is 3.0 times read in time and 1.7 times in
peak memory; a parsed document.xml (the tree alone) is 74 MB, the
integrity check's view of it 90 MB. `BenchmarkApplyLarge`
(`internal/docx/apply`, 4,000 paragraphs with tables and revisions,
in process) went from 498 ms and 565 MB allocated per insert to 254 ms
and 281 MB. The tree's own `BenchmarkParse` went from 540 KB and 9,127
allocations per op to 363 KB and 5,751; `BenchmarkFindAll` from 29 µs
to 18 µs; the OPC benches are unchanged. pptx is linear as it was
(`TestScaling`: read and an object.set at 1,000 and 4,000 shapes, ratios
4.0 and 4.0) and its tests pass unchanged.

What changed, path by path:

- **The CLI ran the pipeline twice** (a review, then the commit with
  the preview key). It runs once; a refusal at an operation or at the
  gate still writes nothing.
- **apply re-read the document five times** (the input model at open,
  for the repaired ids and for the changed paragraphs; the output for
  the report and for the changed paragraphs) and the CLI twice more
  (`read.Read` of input and output for the changed units). The input is
  read once, and what the run needs of it (repaired ids, paragraphs by
  address, the CLI's units through `Options.Input`) is taken before the
  operations run; the output is read once, after the working copy is
  released, for the report's markup, the changed paragraphs and the
  CLI's units (`Result.Output`, `Result.Markup`, `read.Units`).
- **Hazards ran a full `integrity.Check` of the output.** They are the
  gate's own findings on the changed parts (`GateEditReport`), complete
  there by construction (asserted on the rule packages and the corpus in
  `TestGateMatchesFullCheck`, and on every apply test run by
  `sameHazards`).
- **The gate unzipped each package three times and held both packages'
  parsed parts at once,** and re-parsed the input part to index its
  elements. Each package is unzipped once; the input side is checked
  first and only its findings and element offsets kept; the offsets come
  from the check's own parse.
- **The commit verified the write set twice** (snapshot and commit);
  `plan.Tx.Finish` now verifies once, and releases the working copy when
  done.
- **Saving re-parsed every changed part into a full tree** to check it is
  well formed. `tree.Check` now tokenises without building a tree
  (memory in the depth, not the size), fuzzed against `Parse`.
- **tree nodes were 224 bytes** (a 24-byte source slice, the start tag's
  trailing space and the end tag as slices, two maps per node). They are
  112: one shared source pointer, int32 offsets, the rare fields behind
  one pointer. Names are interned per parse. Namespace lookups decoded
  the declaration on every call; the decoded URI is cached on the
  declaring element.
- **create was quadratic**: each hyperlink scanned and decoded every
  relationship (`Rels.All`, `NextID`), each placement listed all the
  body's children (`PlaceAt`, `fits`, `insertAfterLast`, `indexOf`), and
  each closed paragraph copied its items (`mergeBlockEquations`).
  Hyperlinks are looked up in a map, `NextID` is cached between adds,
  placements scan from the end without building lists, and paragraphs
  without a block equation are not copied.
- **HTML input held one 664-byte item per character.** A run of
  characters with the same formatting is one atom (`AtomChar` with
  `Text`), and the fields of milestones, notes, equations and images are
  behind a pointer: items are 296 bytes, per run.

Known and left: create still allocates about 130 KB per paragraph
(linear; the lowering parses one fragment per run through the edit
core), and the integrity check's view of a part is larger than the
part's tree. Neither is super-linear.

### Tree storage (tree-flat, 2026-11-13)

The parsed tree was about nine times its part (document.xml of 8.0 MB
at 20,000 paragraphs: 70.5 MB, 542,410 nodes, 136 bytes per node, every
node a 112-byte `*tree.Node` and every attribute its own object). Its
storage is rebuilt behind the unchanged `*tree.Node` API, pointer
identity included, one mergeable step at a time with byte-identical
output. The safety net, from the first step:

- `internal/ooxml/tree/internal/treeoracle` is the implementation as it
  stood (2b3911a), frozen and imported only by tests. `FuzzDifferential`
  (`internal/ooxml/tree`, beside `FuzzRoundTrip`) parses one input with
  both, runs one random edit sequence on both (attributes set and
  removed, text set, nodes removed, moved and replaced, fragments
  inserted, elements, text and raw nodes built) and requires the same
  bytes, the same errors and the same answer to every query on every
  node after each edit. The oracle had one panic (`NewText("")` gave a
  text node without bytes); it is fixed in both.
- `TestBytesPerNode` (`maxBytesPerNode`) gates the heap a parsed Word
  body holds per node on 64-bit platforms (not on wasip1, whose pointers
  are 32-bit); `BenchmarkBytesPerNode` reports it. The budget is lowered
  with each step.

The steps:

1. **Iterators.** `ChildrenSeq`, `ElementsSeq`, `AttrsSeq` and
   `AttrNamesSeq` (`iter.Seq`, no allocation), with `HasElements`,
   `FirstElement` and `HasAttrs`. A child iterator survives the loop
   body removing, moving or replacing the child it was given: it goes on
   with the child that followed it while that one is still a child, and
   stops otherwise. The read-only callers (pptx derive, model, view,
   coverage and render; docx read, span, model, view and integrity;
   eval/grade) and the edit core use them. The operations' loops stay on
   `Elements`: they are cold, and several edit what they walk.
2. **Lazy attributes.** An element keeps no attribute storage: its
   attributes are read from its start tag's bytes when asked for, their
   names looked up in the parse's name table (a fragment's nodes drop
   theirs: a create parses one fragment per run, and the tables kept
   live doubled its peak). The first change makes them the element's own
   (`ownAttrs`); a rebuilt start tag of an element whose attributes did
   not change copies them as parsed. A bit per element (`decls`) says
   whether it may declare a namespace, so namespace lookups skip the
   elements that do not; the declaration cache is keyed by attribute
   index and cleared on any change to the element's attributes.
3. **Source held as a string.** A tree keeps the text it was parsed
   from as a string (`ParseString` takes one without a copy; `Parse`,
   `Check`, `Scan` and `ParseFragment` copy their bytes once). Names,
   attribute values and text without references or CRs are substrings
   of it, so `Name`, `Attr`, `Data` and a single-child `Text` copy
   nothing; `Raw`, `AttrRaw`, `Original` and `StartTag` return copies,
   and `RawString` and `OriginalString` are the copy-free forms. opc
   keeps a part's original bytes as that string and parses its tree from
   it, so the two share one copy. Each declaring element keeps its
   namespace declarations, decoded, from the parse (remade when its
   attributes change); lookups read that list, the per-element cache is
   gone, and reading a tree no longer writes to it. `SpanIn` now means
   "parsed by the same call as d": a second parse of the same bytes is
   another document (no caller compared across parses). The integrity
   view clones the strings it keeps, since its scan's text is a copy
   made for the scan.
4. **Slab allocation.** A parse takes its nodes from fixed chunks
   (`slab.go`), each one allocation, never grown, moved or reused: a
   removed node stays where it is, since the edit core's registry,
   created-node record and `SourceOf` keep removed nodes. Each parse has
   its own slab (each fragment, so each copy and each
   mc:AlternateContent branch; each re-parse). A chunk lives while any
   of its nodes does, so the first chunk of a small source holds exactly
   as many nodes as it can parse into (`nodeBound`): create parses one
   fragment per run, and 4-node chunks for 3-node runs raised its peak
   by a third. Later chunks hold 1,024 nodes. `Check` and `Scan` give
   the visitor nodes allocated one by one; nodes built in code have no
   slab.
5. **Sibling links.** A node links its children (`first`) and its
   siblings (`next`, `prev`; the first child's `prev` is the last
   child), so it holds no slice of them and appending, the last child
   and the sibling before any child are O(1). `FirstChild`,
   `LastChild`, `NextSibling` and `PrevSibling` are new; `Children` and
   `Elements` now build a slice on each call, and the hot read-only
   callers range over `ChildrenSeq` instead. `InsertAt(i)` and
   `InsertFragment(i)` walk to the i-th child, O(i); their callers pass
   0 or an index they just counted, once per change. Three placement
   helpers that searched a parent's child slice from its end (`fits`,
   `prevElement` in the edit core, opc's `insertAfterLast`) walk
   siblings instead: with slices built per call, create had become
   quadratic. opc's `NextID` cache now holds while the relationship
   `Add` added is still the root's last element (it is the highest id),
   instead of comparing the child count, which is no longer O(1).
6. **Smaller nodes.** (a) An element records where the local part of
   its name starts (`setName`), so `Prefix`, `Local` and the checks
   built on them (`Is`, docx `IsW`) slice instead of searching the name:
   the CPU profile of docx read at 20,000 paragraphs had 1.2 s in name
   splitting.
   (b) A node is 64 bytes on 64-bit platforms (`TestNodeSize`; it was
   112 before step 2 and 96 before this): four links, the source, the
   rare part (`x`), the span, and packed element fields. The name is
   the `nameLen` bytes after the start tag's "<" (or `x.name`: renamed,
   built, or over 65,534 bytes), the local part's offset a `uint16` (or
   `x.local`), the start tag's end a `uint16` length from the node's
   start (or `x.tagEnd`), and the six booleans one `flags` byte. The
   whitespace before the start tag's > and the start of the end tag are
   no longer stored: they are read back from the source when a tag is
   rebuilt (`trailAt`, `endTagAt`; a renamed element sets `fEndLost`).
   `Local` and `Prefix` stay inlinable. A parsed Word body holds 65.5
   bytes per node (98.2 before).

## Placeholders and the block operations (P5 block, 2026-11-13)

### Placeholders

- `model.Placeholders(p)` is the one definition of a paragraph's
  placeholders (contract section 7), over its current content (not inside
  `w:del` or `w:moveFrom`), in document order: an object of a run
  (`w:drawing`, `w:pict`, `w:object`, `w:contentPart`, `w:sym`, note
  references and marks, `w:pgNum` and the date parts, separators, an
  `mc:AlternateContent`, a `w:ruby` (where Word stores one) or an
  unknown element inside `w:r`); a wrapper
  at paragraph level, or inside a hyperlink, smart tag, custom XML, bidi
  wrapper or insertion (`w:fldSimple`, `w:sdt`, `w:ruby`,
  `mc:AlternateContent`, an unknown element); and a complex field, the
  sibling runs from its begin `w:fldChar` to its end. Equations are not
  placeholders (`CurrentEquations`). A complex field that does not begin
  and end among one container's children, or shares its first or last
  run with other content, is no placeholder and `blocked` says "field":
  an operation that would have to keep it whole refuses the paragraph.
- A span op's select over a ruby's text (`ops.rubyGuard`, 2026-12-15):
  `text.replace`, `text.revise`, `text.insert`, `text.format`,
  `comment.add` and `bookmark.add` refuse a span that overlaps a ruby's
  annotation or base, or a point strictly inside one, with
  `operation_failed` at the select naming `<id>/opaque:N`. Before, a
  base-text replacement kept the ruby and only inserted (tdf49073
  "鬼門" to "X" gave "鬼門X"), an annotation edit or a comment or
  bookmark there failed with an internal schema error, and a partial
  selection rewrote the base.
- Read never loses text for this: the projection keeps the rendering it
  had and adds `data-ref` (`<img>`, the unavailable-image span, `<sup
  data-note>`, `<span data-field>`); a wrapper whose text it shows is a
  `<span data-ref data-kind>` around that text; only content the
  projection showed as nothing (a chart, a shape, an OLE object without a
  picture, a symbol) becomes an empty `<opaque data-ref data-kind>`.
  Paragraphs without an address (headers, footers, notes) number
  equations and placeholders across their part: `equation:N`,
  `opaque:N` (before, header equations were numbered per paragraph,
  which was ambiguous for a header-wide replacement).
- HTML input: any element whose `data-ref` is a placeholder address is
  that placeholder (an `AtomOpaque`), whatever its tag; its other
  attributes and its content are derived. Its text content must equal
  the content's (`model.PlaceholderText`: the `w:t` and tab text read
  shows; not compared for kinds read shows without text), so an edit to
  a field result or a content control's text is refused, never dropped.
  `<opaque>` without `data-ref` is refused: new content cannot be
  written as a placeholder.
- build: a placeholder atom moves the original nodes where the HTML puts
  it (never a copy; twice is refused); an object of a run goes into a
  new run carrying a copy of its run's `w:rPr`. Moved content is left
  out of `Content.Groups`, so no revision wraps it.

### The delete field

- `ops.accountFor` is the omission rule of every op that replaces
  content with html: each equation and placeholder of the replaced
  content is sent back (its `data-ref`) or listed in `delete`; a delete
  entry naming nothing there is `not_found` at `delete[i]`, one also sent
  back `invalid_operation`, and content neither sent nor listed is
  `operation_failed` at `html`, the addresses in the message. The
  addresses are a paragraph's (`P/equation:N`, `P/opaque:N`) for
  paragraph.replace and story-wide (`equation:N`, `opaque:N`) for
  header.set and footer.set. `Env.Deleted` carries what an op deleted
  for the result's `deleted` (the apply side's merge is the integration
  owner's).

### paragraph.replace

- The html is parsed with the paragraph rules (one `<p>`/`<hN>` or bare
  inline content) but without docxdriver's one-link rule, so a
  paragraph's markup as read shows it, links and all, is accepted
  (`build.ParagraphAtoms`). The target's refusals come first: others'
  tracked changes (content, `w:rPrChange`), comment ranges, a field that
  is no one placeholder (docxdriver's blockers, less what placeholders
  now keep).
- Kept equations and placeholders stay where they are; an object inside
  a run is first isolated into a run of its own (`SplitAt`, `w:rPr`
  copied). The rest of the live content goes as the author's `w:del`
  (a simple field deleted in track mode is first rewritten as complex
  field runs); each new segment of html goes in a `w:ins` just before the
  kept piece that follows it, the last after the old content, so
  reject-all gives the input back and direct mode (accepting the ledger)
  gives the html. Moving kept pieces out of document order is direct
  only (track refuses: a move cannot be tracked here); a kept piece
  inside a hyperlink cannot be moved.
- W4 fixed: bare text takes the direct formatting every text run of the
  paragraph shares (`build.SharedFormat`, docxdriver's
  with_shared_run_format, from the runs' own `w:rPr`), in both modes. A
  `<p>`'s CSS merges into `w:pPr` attribute by attribute, so an echo of
  read's CSS changes nothing (an exact line height read shows in points
  equals an at-least one).
- Track mode keeps the common start and end of the content as direct
  mode does, shrunk to word boundaries (`wordEnds`: a change inside a
  word records the whole word), and splits the run each end cuts
  (`span.Isolate` at the all-view offsets `reuse.cuts`, then the
  comparison again keeps the halves): only the middle is the author's
  w:del and w:ins. Seeds come from the unit-level alignment in both
  modes, so accepting gives direct mode's read. Kept ends are
  paragraph children, except that a change lying wholly inside a
  hyperlink, smart tag or custom XML (every wrapper on the way too;
  `innerContainer` in `ops/replace_inner.go`) keeps the ends inside the
  innermost such wrapper: its kept children stay, its changed runs are
  the author's w:del, and the new text goes into it before its kept end
  (unlinked inside a link). The new text must be plain text, tabs or
  breaks, outside a field and linked where the wrapper is; otherwise
  the wrapper is rewritten whole as before. A simple field is never
  descended into. Unchanged words between changes are not kept
  (docxdriver's word diff kept them).
- What read shows unchanged stays (`ops/replace_keep.go`): the
  paragraph's content and the html are compared as units (a character,
  tab or break with its link and field; a placeholder or equation by
  address). A unit's formatting is unchanged when each property the
  HTML carries equals the run's direct value or the value it resolves
  to through the styles (`view.Styles.ResolvedRun`), so read's
  projection, which shows inherited values where no style is named, is
  not turned into direct formatting. A break's formatting counts only
  in a paragraph of breaks alone: read writes a `<br>` inside the
  formatting of the content around it, never its own run's, so a break
  run of another size beside text (FDO73546.docx) reads the same either
  way and is kept. Directly, the paragraph children
  wholly inside the common start and end are kept byte for byte (all of
  them when nothing differs: no write), and only the middle is
  rewritten. In both modes each new character, tab or break carries a
  seed (`html.RunSeed`): the run at its place by the same alignment;
  the new run copies its `w:rPr` (`RecordCopy`) and changes only the
  properties whose value differs from what the run shows
  (`build.seededProperties`), so complex-script fonts and sizes,
  language, proofing and theme attributes it does not override stay.
  That whole copy is for units that stay the same at their place (the
  common start and end). Changed content gets a changed seed
  (`RunSeed.Changed`): the copy keeps, beyond the properties the HTML
  carries, only `build.keptForNewText` (rFonts, bCs, iCs, szCs, rtl,
  lang, noProof) and a character style only where the html names it, so
  w:vanish, w:webHidden, caps, spacing and an unshown w:rStyle never
  spread from an old run to text that lines up with it (review batch 2,
  findings 1 and 2). Changed seeds are shared by what they write, so new
  text over several old runs that seed it alike is one run.
  Content the comparison does not follow (a pending insertion, deleted
  text, a complex field that is no placeholder, an object read does not
  show as a placeholder) keeps nothing and seeds only `w:rtl`'s runs
  (`seedDirection`): the paragraph is rewritten from the html as before.
- **Text direction**, which read does not show, stays with its text
  (`internal/docx/ops/replace_direction.go`): `w:rtl` goes to the run
  that takes a run's place, `w:bdo` and `w:dir` are wrappers a change
  goes into, as a hyperlink is, and a rewrite that would lose one
  (`losesDirection`, `crossesDirection`) is refused.
  `text.insert` writes into the wrapper of the text it is placed beside
  (`anchorDirection`).
  `header.set` and `footer.set` report the direction of a story they
  write anew as a `lost-direction` hazard (`lostDirection`).

### Equations

- equation.replace and equation.delete resolve `P/equation:N` among the
  paragraph's current equations (the paragraph alone for its only one,
  several `ambiguous`), editable only standing directly in the
  paragraph. replace converts with `math.LaTeXToOMMLWith` and the
  replaced equation's `math.RunProperties`, keeps the target's form
  unless `display` is set, refuses display lines on an inline target,
  and records old-out (`w:del`) new-in (`w:ins`).

- Revisions inside an equation (2026-12-21). Settle treats a w:ins or
  w:del in a structure's `m:ctrlPr` (CT_MathCtrlIns, CT_MathCtrlDel) as
  the structure's own revision: when it goes (accepted deletion,
  rejected insertion) the structure goes and the content of its
  arguments stays in its place, to be settled by its own marks
  (`removeControl`); before, only the mark went and the emptied
  structure stayed. An `m:oMath` that held a removed revision and is
  left without an element goes, with an `m:oMathPara` left without an
  equation (`emptiedMath`), so accepting the deletion of a whole
  equation leaves no empty equation box; an empty equation the input
  had stays. Expected values follow the schema's meaning of the marks:
  neither corpus holds a Word-authored tracked equation, and the result
  is not yet checked in Word.

- equation.delete of a paragraph's only content (2026-12-21).
  An equation that is every element of its paragraph besides `w:pPr`,
  in a top-level paragraph of the body, a header or a footer, is
  deleted by `DeleteParagraphs` on that paragraph (`soleContent`), so
  the output is paragraph.delete's byte for byte in both modes. Seen
  in Word: the equation's `w:del` alone (a display equation) left a
  blank line after Accept All; paragraph.delete's form (deleted mark,
  `w:del` around the `m:oMathPara`) left none. A cell's, text box's or
  note's paragraph stays, as paragraph.delete does not take it.

- Tracked operations on what the author already changed (2026-12-22).
  R9 holds for sequences, in one plan or several
  (`TestTrackSequences`): (1) paragraph.replace removes the content of
  the author's own pending insertions (`deleteLive` descends into
  them); (2) a record is the plan's own by `Workspace.Made`, which a
  private copy answers too; it has no part to ask; (3) a row already
  marked deleted keeps its mark; (4) `soleContent` does not count the
  author's deletions in track mode; (5) a tail deletion's adoption
  follows later operations: `Reviser.AdoptedBy` names the deleted tail
  that took a live paragraph's mark. When that paragraph is deleted too,
  the tail takes the mark before it (`PreviousJoinable` passes what the
  author deleted earlier); when its properties change, the tail adopts
  them again (`syncAdoption`); and paragraph.insert after it goes after
  the tail, since between the two the new paragraph would take its text.
  The author's own `w:pPrChange` on the tail keeps its snapshot. Not
  covered: a tail deleted after a paragraph the author inserted stays
  as an empty paragraph, because joining the inserted paragraph into it
  would move its identity onto the input's paragraph.

### Lists, headers and footers, sections

- Lists in build: an HTML list is a numbering definition of its own
  (`build.NewList`: docxdriver's create template, placed where
  CT_Numbering puts it), the numbering part found or added
  (`build.Numbering`, `edit.Workspace.AddPart`); a list item of several
  paragraphs is refused (docxdriver wrote numId 0 and a bookmark marker,
  a hack not carried over).
- list.set appends definitions only; a start, or a tracked change joining
  an instance nothing refers to yet, clones the instance. Membership is
  a tracked paragraph property change.
- Story handles (`ops/chrome.go`): `section` resolves `section:N`,
  `section:final` and `section:<paraId>`; a new story is a new part
  (`PartName`), its relationship and its reference after the section's
  references. header.set and footer.set use one layout in both modes
  (docxdriver's tracked_story: old paragraphs' content and marks deleted
  but the last, new paragraphs inserted before it, the last new
  content joined into it with `AdoptProperties`); direct accepts it, so
  others' pending revisions in the story are never settled. A story with
  a table or content control, or html keeping a placeholder, is
  replaced outright in direct mode and refused in track mode. In track
  mode new fields are complex field runs (`build.Options.ComplexFields`)
  and old simple fields are rewritten as such before their deletion, so
  neither mode leaves an empty `w:fldSimple` for Word to recompute.
  header.delete and footer.delete remove the reference directly; tracked,
  they delete the story's content and keep the story (EmptiesStory), in
  the first section only (headers.rs:557-575: a later section would
  inherit the previous one's story, which Word cannot track; the OpDef
  track guards say so).
  A reference this plan made is removed directly in either mode (its
  making was not tracked either), and so is the w:titlePg or
  w:evenAndOddHeaders that header.set or footer.set made for it
  (marked implied, `edit.Workspace.MarkImplied`; an explicit
  section.set_first_page or document.set_even_odd_headers clears the
  mark) once no story of that kind needs it.
  A part several references name (section.set_boundary copies the
  references with the section) is not inherited: before header.set,
  footer.set or a tracked delete changes it, the named section gets a
  copy (`edit.Workspace.CopyStory`, with its relationships; the parts
  those name stay shared), so the other sections keep what they show. A
  no-op copies nothing. The copy's paragraph and revision ids are fresh
  and it holds none of the original's bookmarks (`Renew`). An operation
  addressed to a paragraph id changes the part that holds it, in every
  section that names it.
- Made and deleted (docs/contract.md §4, a net-nothing plan is a
  no-op): after the last operation `edit.Workspace.DropUnused` removes
  the relationships the plan added that are unused (header, footer,
  hyperlink and image relationships no attribute of their source names;
  comment and settings parts the plan made whose root is left empty),
  the parts the plan added that no relationship targets then, and a
  relationships part the plan added that is left empty. A namespace
  declaration an operation added to a part's root (w14 for an inserted
  paragraph in a document without it, r for a header's reference) stays
  when what needed it is deleted again: the edit core has no way yet to
  take a root declaration back, so such a plan still writes the part.
  Nothing the input had is removed. section.set_boundary removes a
  w:pPr it made that removing the boundary leaves empty;
  section.set_first_page off removes a w:titlePg the plan made instead
  of writing w:val 0; a property-change record the plan made whose
  snapshot the properties are brought back to goes
  (`revise.dropReverted`).
  Before DropUnused, `edit.Workspace.DropUnreferencedNotes` removes
  each footnote and endnote no reference names any more that a
  reference of the input's main document named (read from its
  original bytes with `tree.ScanString`, only when such a note exists)
  or that the plan made; references are counted in the main document,
  and, before a note goes, in the headers, footers, comments and notes
  parts too. A tracked-deleted reference still names its note: Word
  marks the note's content deleted with it, which the tool does not
  (yet), so a tracked delete leaves the note as it was until the
  deletion is accepted. The input's own unreferenced notes and the
  separator notes stay. A notes part the plan made is unused once only
  its separators are left; the settings' w:footnotePr (w:endnotePr)
  the note writer added with it is marked implied and goes with it.
  `revise.OwnParagraph` counts note references among the plain
  content of the author's own inserted paragraph, so deleting it
  withdraws it whole as it does a paragraph of text.
- section.set_boundary is direct only. Adding a boundary at X copies the
  properties of the section it splits into `section:X`, and
  `break_type` is how the section after the boundary starts, the rest of
  the one that was split; removing one merges into the next section, which takes the removed section's story
  references of kinds it lacks; the removed address goes in
  `Env.Deleted`.

### P5 memory work (2026-11-13)

The owner's target: peak memory in the low hundreds of MB at 20,000
paragraphs. Same documents as above (document.xml 8.6 MB). Peak live
heap is the largest of the commands' checkpoints (deterministic: a full
collection at each, `laws.MeasureMemory`); RSS and time are the `docx`
CLI's (`/usr/bin/time -l`, Apple M3 Pro, the machine shared with other
agents, so times are within about 10%).

| command | peak live, before | after | RSS, before | after | time, before | after |
| --- | --- | --- | --- | --- | --- | --- |
| create | 150 MB | 105 MB | 424 MB | 292 MB | 2.00 s | 2.01 s |
| read | 100 MB | 94 MB | 363 MB | 276 MB | 0.96 s | 1.22 s |
| find | 109 MB | 103 MB | 189 MB | 167 MB | 0.33 s | 0.39 s |
| apply paragraph.format | 240 MB | 152 MB | 545 MB | 279 MB | 2.85 s | 3.00 s |
| apply paragraph.insert | 240 MB | 152 MB | 552 MB | 285 MB | 3.21 s | 3.08 s |
| apply paragraph.delete | 240 MB | 154 MB | 614 MB | 288 MB | 3.13 s | 2.99 s |

Allocated per apply: 2.55 GB -> 2.06 GB; per create: 2.57 GB -> 2.07 GB.

What changed:

- **The integrity view is built as a part is read** (`tree.Scan`, a
  visitor over the tokenizer that keeps no tree), so a part's tree and
  its view are never held together; a part the scan refuses goes through
  `tree.Parse` to name the fault exactly as before (`FuzzScanView`).
- **The view is columnar**: elements in blocks in document order,
  parent, first child and next sibling by index, attributes in one array
  and character data in one array of runs per part (a subtree's text is
  a slice of it), names interned, no comment or PI children. 56 bytes an
  element, from 104 plus three slices; at the gate the output view went
  from 110 MB to about 40 MB.
- **The gate holds no copies**: UTF-8 parts are not cloned before
  parsing, a kept zip entry drops its growth slack, and apply compares
  paragraphs before and after by SHA-256, not by a copy of their bytes.
- **Tree attributes keep their spacing as offsets** into the source (64
  bytes, from 96; built ones allocate no spacing slices), and a detached
  element's namespace hints, with the extra part that held them, are
  freed on insertion.
- **create drops each lowered paragraph once placed**, so the lowered
  input and the tree are not held whole at once.
- **Allocation**: the edit core's namespace scope reads declarations
  only (`tree.Node.Declarations`, cached), `LookupNamespace` keeps no
  map, `ParseFragment` shares its caller's hint map, and the checks'
  `visible` yields instead of building a list.
- **GC**: the docx CLI runs at GOGC 50 unless `GOGC` is set
  (now `cmd/documentdriver/main.go`, for every format). Measured at 20,000 paragraphs, three runs each
  of the same build: apply RSS 346 -> 289 MB for 2.84 -> 2.97 s, read 328
  -> 279 MB for 1.04 -> 1.08 s; create gained nothing (its RSS is set by
  the HTML front end's short peak) and lost about 8%. A memory limit
  (GOMEMLIMIT 150 MiB) cut RSS further but cost apply 75% more time, and
  GOGC 25 cost about 10%; neither is used.
- **GC (pptx)**: the pptx CLI also runs at GOGC 50 unless `GOGC` is set, because memory outranks a few percent of time
  for tools that run on servers and beside many parallel agents.
  Measured on a Sprite (8 vCPU x86) at tree-flat a195016, pptx read of
  a 5,000-shape slide, median of 5: GOGC 100 0.25 s, 63 MB RSS, 10
  collections; GOGC 50 0.26 s, 53 MB, 21 collections. A memory limit
  without a GC percent (GOGC off, GOMEMLIMIT 384 MiB) doubled RSS to
  126 MB.

Left: the parsed tree is about 9 times its part (78 MB for 8.6 MB: 112
bytes a node, text nodes included), and apply holds it beside the gate's
output view; create's tree is larger still (its fragments each keep a
source, and every hyperlink adds a relationship element), and the HTML
front end peaks at about 147 MB live while it lowers 2.7 MB of input (the
HTML tree, its events and the items at once). create allocates about
100 KB a paragraph, a third of it in the HTML front end.

## xlsx (P0, 2026-11-14)

The third CLI, `xlsx`, edits Excel workbooks on the same engine. This
section condenses the xlsx design; the agent surface it implies was
drafted in `docs/xlsx-contract-draft.md` and is merged into
`docs/contract.md` (2026-11-14). P0 was groundwork; P1 Track A1
(below, "Read") made `read` and `find` work, and P2 ("Write (P2)")
`apply` and `create`.

> **Unverified.** Every Excel behaviour below is from knowledge, not a
> test. Each one the design depends on is an experiment, E1 to E13
> (fixtures in `testdata/xlsx/experiments`, the maintainer runs them in
> Excel), and the code that relies on one merges only after its result
> is recorded in the table at the end of this section.

### Engine rule

- A worksheet's `sheetData` and `sharedStrings.xml` are never parsed
  into a tree. A parsed worksheet is about 5 to 6 times its XML (a cell
  is about 3 nodes, 65 B a node, for about 35 B of XML), so they are
  read with the streaming tokenizer (`tree.Scan`, memory in proportion
  to depth) and written as splices. Small parts (workbook.xml and its
  rels, styles.xml, tables, comments, drawings, charts) use `Part.Tree()`
  and the edit core as they are. archtest enforces it, with an allow
  list.
- Parts still load whole (opc has no streaming part reader): peak memory
  is the part size, the budget gates it and `opc.DefaultLimits` bounds
  it.

### Splice

A new shared package, `internal/ooxml/splice`, is a patch over a part's
original string: ordered, non-overlapping whole-element span
replacements, with `WriteTo(io.Writer)`, `Len` and `Empty`. A
replacement equal to its source span is dropped, so an identity write is
a no-op. It is well formed by construction (spans come from `Scan`, new
bytes from one escaped writer) and fuzzed against `tree.Check`. It is
the only mutator besides the edit core, with its own archtest entry.

Shared-package changes it needs, one commit each, docx and pptx
byte-identical:

1. `opc.Part.SetPatch(*splice.Patch)`: the part is changed when the
   patch is not empty, and the writer streams `WriteTo` into flate with
   its CRC and sizes. Peak is the original plus the edits.
2. `opc.Part.Forget()` drops an unmodified part's cached string.
3. `plan.WriteSet.DeclareSpliced(part, spans)`: Verify checks a spliced
   part by comparing the bytes outside the spans, with no tree, before
   `verifyPart`'s `ParseString` (which would otherwise parse the
   original worksheet).
4. archtest: `xlsx` joins the formats (done in P0), `internal/xlsx/edit`
   joins the part writers, and a rule keeps `Part.Tree()` off worksheet
   and shared-strings parts under `internal/xlsx`.

A worksheet is indexed by one `Scan`: an int32 offset and row number per
`<row>`, shared-formula masters, array and data-table refs, merges, and
the spans around `sheetData`, in memory O(rows plus special formulas).
Cell edits go to a per-sheet overlay that one pass at seal turns into
the patch; a structural op flushes the overlay and runs its own pass.
Head and tail elements an op edits (`dimension`, `cols`, `mergeCells`)
are spliced whole, placed by `schema.ChildOrder("x:CT_Worksheet")`.

Shared strings are read by one `Scan` with an int32 offset per `<si>`,
decoded on demand. New strings are written inline
(`t="inlineStr"`), so the shared-strings part is never touched and stays
a compressed copy; its `count` goes stale (E3, E4).

Styles are a tree: `range.format` interns an xf (finds an identical
`cellXfs` entry or appends one, and likewise fonts, fills and numFmts,
custom ids from 164, and borders); it never reorders or collects.
A `border` starts from the cell's current border entry (its other
attributes, its diagonal and any vertical or horizontal child stay),
replaces the four edges in CT_Border order, writes the automatic colour
as `indexed="64"` the way Excel does, and keeps the `start`/`end` edge
names when the base border uses them (Strict and some generators).

A style list's entries are what its indexes count (`sml.Entries`, used
by read, `cellfmt.ReadLists`, the edit layer and the integrity check
alike): each main-namespace member, and in place of an
`mc:AlternateContent` the members of its Fallback (ECMA-376 Part 3
§10.2.1: a consumer that understands no Choice takes the Fallback, as
Excel does for the Haansoft `hs:` Choice Hancell writes around xfs,
fonts and borders in apache-poi `style-alternate-content.xlsx`). When
the branches hold different numbers of members, or nest another
AlternateContent, no index after it is derived: read notes the styles
part as unreadable and a write that needs a style refuses with
`unreadable_target` (contract §10). An append sets the list's `count`
to its number of entries, correcting a count the input had wrong: the
op rewrites that attribute anyway, and the true number is the one
value that leaves no mismatch; a list no op appends to keeps its count,
right or wrong, and the gate compares a count finding with the
input's for the same list, so a wrong count the input had never
blocks a write. Before this, the AlternateContent entries were skipped:
read showed each cell after one with the format of a later entry, a
date `cell.set` on that file gave the cell the index of the wrong entry
(a centred General xf) or, appending, wrote `cellXfs count` as the
plain xfs only, which the gate refused (`invalid_output`, "cellXfs
count 23, 30 children"). The dxfs list keeps its own rule (below:
dxfIds are not derived when it holds anything but dxf).
Relationships to styles, tables and the calcChain are matched with
`ctypes.Is`, so Strict (`purl.oclc.org`) workbooks resolve; before this
an exact type match made `range.format` refuse 25 Strict corpus files
with "no styles part" and left a Strict calcChain in place after a
formula move. Builtin numFmt ids
come from ECMA-376 Part 1 §18.8.30 with provenance and a corpus check.

A workbook without a styles part (11 of the 1,484 corpus workbooks:
POI, Tika, calamine, ClosedXML's `NoStylesPart.xlsx`, a LibreOffice
test file) is read as the defaults: every cell General with no format,
`--detail styles` `[]`, no note; the integrity check skips the style
index checks (no `cellXfs` count to hold them to). For a write,
`Workspace.Styles` plans against `edit.DefaultStyles` (the part `xlsx
create` writes, one string shared by both) and adds it, with its
override and a `RelStyles` relationship beside the workbook, only when
`Styles.apply` first appends an entry; a format already at the default,
and every write that needs no style, adds nothing. Entry 0 of the new
part is font 0, fill 0, border 0, General, so untouched cells keep s 0
(or no s) and the same meaning in our read. Before this, `range.format`
and a date write refused with `unreadable_target` ("the workbook has no
styles part"); now all 11 corpus files take `range.format` bold on A1
and read it back, every other cell reading as before. A Strict workbook
without one still refuses: the part would be written in the transitional
relationship type (with it the gate refuses the plan as
`invalid_output`). The default font is named (Calibri 11), as Excel's
own blank workbook names it; LibreOffice opens a workbook with no
styles part in its own default (Arial 10), so there untouched cells
change font once the part is added (seen in a headless conversion of
`56278.xlsx`; Excel's rendering of the missing part is not verified).

### Formulas

`internal/xlsx/formula` is a pure package with no engine dependency:

- a lossless lexer (tokens concatenate back to the input), fuzzed:
  strings, errors, numbers (so `1E5` is not a ref), refs with optional
  workbook, sheet or 3-D prefix and `$` flags, functions (an identifier
  followed by `(`, so `LOG10(` is not a ref), names, structured refs,
  operators and the rest;
- a depth-limited precedence validator, gated on zero false refusals
  over every corpus formula;
- a rewriter, `Shift` and `Rename`, that changes only ref tokens that
  resolve to the affected sheet and leaves every other byte verbatim. An
  insert moves coordinates at or after the point (a spanning range
  grows); a delete turns a ref wholly inside into `#REF!` and clips a
  partial overlap; a shift past row 1,048,576 or column XFD refuses.
  Formatting is not a reference: an insert clips a `cols` run at XFD
  (a run to 16384 keeps its end, one pushed wholly past goes) and drops
  an empty row pushed past row 1,048,576, as Excel drops formatting
  pushed off the sheet; a cell pushed past still refuses (hunt4
  finding 5: 94 corpus workbooks have a run to 16384).
  Shared formulas whose master mentions the sheet are unshared first.
  `Rename` changes only the sheet name of a prefix that names the
  renamed sheet: quotes no name of the prefix needs ('Sheet1'!) are
  kept, a 3-D span written with its ends quoted apart stays so (an end
  not renamed keeps its bytes), and quotes only the old name needed go.
  Renaming there and back restores the text whenever the intermediate
  name can keep the original's quoting (hunt4 finding 9); 'Sheet1' to
  'Hunt Tmp' and back is Sheet1, since Sheet1 to 'Hunt Tmp' and back
  must be, and a reference spelled in another case than the sheet takes
  the sheet's.

References are rewritten in three closed tiers, one test per entry:
rewritten (cell formulas, defined names, dimension, merges, cols,
hyperlinks, conditional formatting and data validation, autoFilter,
selection and panes, breaks, comment refs, table refs on row shifts,
drawing anchors, chart `c:f`, pivot cache sources and locations);
refused when affected (a cut pivot, array formula or data table, a
column shift across a table, x14 extension refs at or after the shift,
external-workbook refs to the sheet); never touched (everything else).
The `_xlfn.` table comes from corpus extraction plus Microsoft's
published list, with provenance.

### Recalculation policy

The tool cannot recalculate. Leaving stale `<v>` with no flag is
silently wrong, and removing dependents' `<v>` needs a dependency graph
(INDIRECT, OFFSET, names, volatile functions); both are rejected. So a
save that changes a value, a formula or the structure:

1. sets `fullCalcOnLoad="1"` (Ensure `calcPr` in `x:CT_Workbook` order);
2. writes new formula cells as `<f>` with no `<v>` and no `t` (E1);
3. deletes `calcChain.xml`, its relationship and its override whenever
   a formula cell is added, removed or moved (E2: a chain entry naming a
   non-formula cell is believed to prompt a repair);
4. reports the `stale-values` hazard, and `read` shows `values_stale`.

A no-op plan writes nothing. This is the second stated exception to the
contract's byte-for-byte rule (draft §9).

With `--recalc` (Rust, 2026-12-23), when LibreOffice gave every formula
of the workbook a value, `fullCalcOnLoad` is not set, one the input had
goes, and `stale_values` is not reported. Not every formula counts as
given: a `#NAME?` (LibreOffice's answer to a function it does not have),
a formula it left out, a sheet that cannot be read, and an array formula
or data table of more than one cell, of which only the first is written.
Then the flag and the hazard stay.

### Integrity

- **Schema.** `internal/ooxml/schema` tabulates sml (`sml.xsd`, prefix
  `x`) like wml, with an untabulated list and a content model; done in
  P0.
- **ctypes.** Excel is an Office application of `ctypesgen`; the
  workbook, worksheet, shared strings, styles, theme, calcChain, table,
  comments, drawing and chartsheet types are extracted from the corpus.
- **Gate** (`internal/xlsx/integrity`), on docx's rule: only introduced
  findings refuse, as `invalid_output` naming the op. Package (content
  types and rels of added or removed parts, workbook r:ids, calcChain
  removal), workbook (sheet names unique ignoring case, valid, at most
  31 characters; sheetId and r:id unique; a visible sheet; defined
  names valid and lexing), worksheet scoped to the spliced rows and
  their neighbours (rows and cells ascending and matching `r`, style and
  shared-string indexes in range, no orphaned shared child, array refs
  intact, merges not overlapping, head and tail order), styles (counts
  and ids in range), and `schema.CheckAttr` on every attribute written.
  `TestGateMatchesFullCheck` holds the scoped gate to a full streaming
  check.
- **Laws** in `laws.Suite` (units `x:row` and `x:c`): identity, inverse,
  untargeted, atomicity and sequencing, for cell value, formula, range,
  number format, merge, row height, column width, defined name and sheet
  name; undo pairs row.insert/row.delete and a rename there and back.
  Defects (a malformed other sheet, styles, shared strings or calcChain)
  never block; only an op's own target is `unreadable_target`.

### Budgets

N is the touched sheet's XML, T the shared strings:

- read of a range: live heap at most N + T + S + 8 B a row + 4 B a
  `<si>` plus twice the output (S the shared strings' text; the cell
  buffer and the encoded result are both live at the end);
- apply of one `cell.set`: at most 1.3 N + T with `SetPatch`;
- `TestMemoryBudget` (200,000 rows by 10 columns) and `laws.Scales`
  (25,000 and 100,000 rows) in `internal/xlsx/apply`, both in
  `make scaling`; measured first, then fixed with about 20% margin.

### Read (P1 Track A1, 2026-11-14)

`internal/xlsx/sheet` streams a worksheet in one `tree.ScanString` pass
(an 8 B a row index, array membership resolved during the pass, shared
masters resolved at each cell's end); the shared strings keep a 4 B
offset per item and decode on demand. `internal/xlsx/read` builds the
summary, `read` and `find` on it; `internal/xlsx/model` holds the agent
shapes. Measured:

- 1M cells: read 0.75 s, peak live 63.7 MB against an 87.3 MB budget
  (`TestMemoryBudget`), 679 MB allocated; `TestScaling` ratios 3.9
  bytes and 4.0 allocations (read), 3.6 and 3.9 (find), in
  `make scaling`. `BenchmarkScan` is 0.47 s and 223 MB a 1M cells, of
  which the tokenizer alone is 0.25 s and 215 MB (its garbage, not live
  heap: a follow-up for `internal/ooxml/tree`).
- Opening a 1,024-sheet workbook (openpyxl `bigfoot.xlsx`) fell from
  72 ms to 6 ms once the sheets' relationships were mapped once
  (`TestScalingOpenManySheets`); shared-string lookups are bounded to
  their item (they were quadratic).
- Output bounds: a text over 32,767 characters or a formula over 8,192
  is left out with a note, and one read's or find's output is capped at
  64 MiB (apache-poi `poc-shared-strings.xlsx` would print about 10 GB);
  it reads in 0.18 s at 12 MB.
- Corpus: 1,488 workbooks, 585,547 cells in 4.5 s, no panic or hang;
  one limit trip; the summary's invalid_document cases (42) and cells'
  unreadable_target cases (19) are all broken files. A cross-check of
  1.82M cells against an independent reader found only explained
  classes: shared-formula children written out, cells without `r`,
  prefix normalisation, empty `inlineStr`, oracle bugs, `_xHHHH_`
  escapes, Strict `t="d"`, and a zip with a duplicate member name (opc
  keeps the first entry with a note, as for docx and pptx).

### Write (P2, 2026-11-14)

The write core is 43 chunks on frozen signatures (pure kernels, thin
op glue, one owner file each; every chunk diff touched only its file),
then a verification pass that owns the design. What it settled:

- **Gate.** Per sheet, not per spliced row: the parts a plan changed
  (a changed table brings its sheet) plus the package, workbook, styles
  and shared-strings count (`integrity.CheckScoped`). The output is
  checked first and the input only when the output has a finding in
  scope, so a clean output costs one check; narrowing the input check to
  the parts with findings would be unsound (a table's duplicate-id and
  -name findings depend on which tables the scope reads).
  `TestGateMatchesFullCheckCorpus` holds the scoped check to `Check` on
  all 1,484 corpus workbooks.
- **Recalculation.** As above; the policy runs only when a part
  changed, so a value set and set back writes nothing. `--recalc`
  splices LibreOffice's values and gates again with the scope widened to
  every sheet the values landed on (a formula reading a changed cell on
  a sheet no op touched).
- **Memory** (`TestMemoryBudget`, one `cell.set` on 200,000 x 10, N =
  68.7 MB): 2,246 MB allocated in five whole-sheet tokenizer passes fell
  to 1,011 MB (14.7 N; budget 17.7 N): the gate's input check is skipped
  for a clean output, `splice.NewWellFormed` lets `Patch.Check` stop
  after the last span over an original the edit layer has already
  scanned, and the changed range is read back only to its last row
  (`read.CellsRequest.CellsOnly`). Peak live is 82.8 MB (1.21 N, at the
  seal) within 1.3 N + T. About 740 MB of what is left is
  `tree.ScanString`'s per-node garbage over the two passes that remain
  (the edit index of the input, the gate on the output): a tokenizer
  that reuses scan nodes is the follow-up. `shift.SheetData` (a row
  insert near the top of 1M cells, N = 35 MB) holds 37.2 MB (1.06 N) and
  allocates 72 MB (2.06 N); budgets 1.3 N + 1 and 2.5 N.
- **Scaling** (`make scaling`, 1,000 and 4,000 units, ratios bytes and
  allocations): `cell.set` 3.92 and 4.00, `row.insert` 3.98 and 4.00,
  `cell.set` among 250 and 1,000 sheets 3.09 and 3.64 (the workbook's
  relationships are mapped once in the edit layer and the integrity
  check, as read already did).
- **`range.format` cap** (100,000 cells, a 10-column grid): 1,846 MB
  allocated (3,400 MB before the style escaper was built once and
  `WithFormat` asked once per base style), peak live 54.8 MB, 4.9 s
  on a loaded machine. What is left is linear: about 17 KB a cell of
  `edit.Sheet.parseCell` (a `sheet.Scan` of the one cell, done three
  times a cell; once since 2026-12-15, below). The cap stands.
- **Memory of range writes** (2026-12-15, bug hunt 2 finding 7).
  `range.set` and `range.format` write every cell of their range, and
  the edit layer's overlay held each written cell's parsed `RawCell`
  beside its bytes (about 450 bytes a cell, its decoded strings pointing
  into the minimal worksheet `parseCell` builds), `patchRows` copied the
  whole overlay by row at flush, the patch held one span a cell, and
  `range.format` parsed each cell three times. Now an overlay entry is
  the cell's bytes only (`pendingCell`; `Cell` and `Each` parse a pending
  cell when an op reads it), `SetCellStyle` rewrites the old cell's
  bytes without parsing them (`Sheet.lookup`: the base was scanned whole
  when indexed, a pending cell when set) and parses only the new ones,
  `patchRows` walks the overlay's sorted keys, a row with several edits
  is one span (the bytes between edits copied as they are: same output,
  one integrity check of the span a row), and `Finish` takes the cell
  edits out of the overlay as each row is patched. Output is byte for
  byte the same (the 1.6 M-cell create and range.format, and 19 corpus workbooks
  with `range.set`, `range.format` on an area, on whole columns, and
  `range.set` then `border`: 73 outputs and 3 refusals alike).
  Measured with `/usr/bin/time -l` on the CLI, one run at a time on a
  loaded machine (load 13 to 98, so times are
  loose), hunt2's `gen.py` plans (8 columns,
  strings and numbers, 50,000-row `range.set` ops):

  | command | before | after |
  | --- | --- | --- |
  | `create`, 400,000 cells | 492 MB, 2.8 s | 179 MB, 3.4 s |
  | `apply range.format A:H`, 400,000 cells | 539 MB, 6.4 s | 207 MB, 5.3 s |
  | `create`, 1.6 M cells (20 MB xlsx, 80 MB sheet XML) | 1,860 MB, 43 s (hunt); 1,624 MB, 77 s (load 98) | 528 to 669 MB, 20 to 43 s |
  | `apply range.format A:H`, 1.6 M cells | 2,070 MB, 49 to 61 s (hunt); 2,055 MB, 83 s (load 98) | 611 to 665 MB, 16 to 36 s |
  | `read` (summary / `--sheet` / `--sheet --limit 0`), 1.6 M cells | | 113 / 169 / 281 MB |

  Outputs before and after are identical (`cmp`). So range.format is
  3.6 to 3.9 times `read --sheet` (its default 10,000-cell limit) and
  2.2 to 2.4 times a full read of the same workbook; create 3.1 to 4.0
  and 1.9 to 2.4: within three times a full read, not yet within three
  times the limited one. In process (`TestMemoryBudgetRangeCells`, 20,000
  rows of 8 cells): `range.set` peak live 80.4 to 11.7 MB (503 to 73
  bytes a cell), allocated 962 to 867 MB; `range.format` (N = 5.3 MB of
  sheet XML) peak live 17.1 N to 4.4 N, allocated 461 N to 172 N. What
  is left: create's peak is now the plan decoder, not the edit
  (`cli.Value` is 112 bytes a JSON value: a 22 MB plan of 1.6 M values
  holds about 330 MB live while it decodes, against about 280 MB at the
  end of the ops), which is shared engine (`internal/cli`); range.format
  holds the sheet's original (N) and an overlay of about 130 bytes a
  cell (map entry and the cell's bytes) until Finish; allocation is
  about 3.6 KB a written cell of `parseCell`'s `sheet.Scan` of a
  minimal worksheet (a cheaper one-cell parse in `internal/xlsx/sheet`
  is the follow-up). `TestScalingRangeCells` checks both ops are
  linear (bytes and allocations, 1,000 and 4,000 rows).
- **Corpus** (`TestApplyCorpus`, 1,484 workbooks, the first sheet of
  each): `cell.set` 1,430 ok, 15 refused (`unreadable_target`: a
  chartsheet first, rows out of order, styles without cellXfs);
  `range.format` (and with `border`) 1,422 ok, 23 refused (1,411 and
  34 before the 11 workbooks with no styles part got one, see Styles
  above); `row.insert` at row 1, 962 ok, 469
  `operation_failed`, nearly all v1's closed list (drawings, VML and
  comments, which move since 2026-12-23, pivots, external links, x14 and protected ranges);
  `column.delete` with `sheet.rename`, 887 ok. Nothing internal or
  `invalid_output`. Before V's fixes it found new rows of an empty
  sheetData written in map order (166 files, all refused by the gate),
  renames that lost the root's namespace scope (51), cells stored
  without `r` refused (7), whole-row sqrefs and corpus defects as
  internal errors, and a deleted selection refusing a delete (105).
- **Formulas.** A moved reference is written in Excel's form, an
  unmoved one keeps its spelling. `Display` shows a formula a rewrite
  would change but that does not validate as stored (fuzzing joined
  tokens of malformed ones), and is not injective on `SINGLE`:
  `SINGLE(-F5:F7)` and `SINGLE((-F5:F7))` both show `@(-F5:F7)`, and
  `Store` writes the second, Excel's form.
- **Identity writes are decided in read's domain** (2026-12-15).
  `cell.set` and `range.set` of what read shows for a cell leave its
  bytes alone (`ops.Env.unchanged`): the value `read.Value` decodes
  from the stored cell (the converter read itself uses, over the
  working copy's shared strings and styles) of the same kind and
  value, or for a formula cell the same `formula.Display` text (a
  shared child's written out from its master). Comparing rendered
  bytes, as before, rewrote shared strings as inline strings,
  numbers stored as `10.0`, and formulas with cached values (losing
  the value and the calcChain), and dropped an in-cell picture's
  `vm`; a time read to whole seconds now sends back as itself too.
- **Verified end to end** (`internal/xlsx/apply/e2e_chunk_test.go`):
  every op through `apply.Run` with the real gate, untouched parts byte
  for byte, the recalculation policy, the read round trip of changed
  units, dry run equal to the run, determinism, atomicity at every save
  stage, identity writes, sequencing and aliases, and `--recalc` with
  LibreOffice 26.2.4.2. Excel itself is unconfirmed (E1 to E13).

### sheet.set: sheet state and frozen panes (2026-12-13, accepted by the owner 2026-12-16)

- **What it adds.** `sheet.set` (`state`, `freeze`) and the summary's
  `freeze`. Agents asked to "freeze the header row" or "hide the
  working sheet" had no op for either.
- **State** is sheet@state in the workbook tree (edit core);
  `visible` removes the attribute, as Excel writes a visible sheet.
  Hiding the only visible sheet is refused (it is the integrity
  check's `workbook.no-visible-sheet`; Excel refuses it in its UI).
  Hiding a sheet a workbookView's activeTab names moves that view to
  the nearest visible sheet to the right, else to the left, and for
  the first view moves tabSelected from the hidden worksheet's views
  to the new active worksheet's: a hidden sheet left selected is
  grouped with the visible one in Excel, so edits would reach it.
  firstSheet is left alone.
- **Freeze** is derived, not stored: the frozen pane's topLeftCell is
  where the lower pane is scrolled (apache-poi
  NumberFormatApproxTests.xlsx: ySplit 1, topLeftCell A173), so the
  freeze cell is the view's topLeftCell (A1 when absent) plus
  xSplit columns and ySplit rows, on each axis that has a split; an
  axis without one starts at A or 1 (libreoffice tdf152037.xlsx is
  scrolled to column B with rows only frozen: A11, not B11). On the 48
  corpus workbooks with freezes this agrees with openpyxl on 93 of 98
  sheets; the 5 others are panes scrolled down, where openpyxl reports
  the pane's topLeftCell. Writing gives the pane in the form
  every Excel-written corpus file has (xSplit, ySplit, topLeftCell,
  activePane, state frozen), removes sheetView@topLeftCell so the
  derivation reads back the cell given, and drops selections whose
  pane no longer exists. The worksheet's sheetViews is a small
  element before sheetData, edited as text by a pure kernel
  (`ops.FreezeViews`, xmlscan edits) and saved through
  `Sheet.SetElement`, so the streaming rule holds. A view the
  unfreeze leaves empty is written as an empty tag, so freezing and
  unfreezing in one plan is a no-op.
- **Shifts and freeze (hunt 6 #4).** Row and column inserts and
  deletes leave a frozen (or frozenSplit) pane's topLeftCell, as they
  leave sheetView@topLeftCell: both are scroll positions, not
  references, and the splits are counts. Shifting it as a cell moved
  the lower pane into the frozen area (freeze B2, `row.delete 1:1`
  gave topLeftCell B1 with ySplit 1) or past rows nobody scrolled
  (insert three rows before row 1 gave B5), while `freeze` still read
  B2. Kept, the freeze `read` shows is the one the sheet keeps, and
  the lower pane starts where it did. A pane that is only split (not
  frozen) still moves with its cells. Excel's own behaviour is
  unverified.
- **Unverified in Excel.** Only Excel proves a file opens without
  repair; `make excel-smoke` needs the maintainer. LibreOffice opened
  the outputs (render check only).

### sheet.reorder (2026-12-13, accepted by the owner 2026-12-16)

- `at`, `to`, `position`, as vsdx `page.reorder`. The `<sheet>` entry
  moves in the workbook tree (`Handle.PutBefore`/`PutAfter`); what
  names a sheet by tab index is renumbered: definedName@localSheetId
  and workbookView@activeTab (absent is 0, so moving the first sheet
  writes it; 0 is removed, as Excel leaves it unwritten, so a move
  there and back is a no-op). workbookView@firstSheet is the tab bar's
  scroll position, not a sheet, and stays. Everything else names a
  sheet by name or sheetId (customWorkbookView@activeSheetId, pivot
  sources, charts) and is untouched; docProps/app.xml's
  TitlesOfParts is not rewritten (Excel rewrites it on save).
- 3-D spans are not refused: moving a sheet between bookend sheets is
  how Excel users change what a span sums. The formula text stays;
  when a span's set of sheets changes (`ops.SpanMoved`, by the lexer's
  prefixes, spans into other workbooks ignored) the save asks for
  recalculation. Every worksheet's formulas are scanned, so the op is
  linear in the workbook, like sheet.rename; a worksheet that cannot
  be read counts as changed rather than blocking the move (§10).

### sheet.duplicate (2026-12-15, accepted by the owner 2026-12-16)

- Fields: `at`, `name`, `as` as sheet.add; `to` and `position` as
  sheet.reorder, both or neither. Without them the copy goes right
  after `at` (Excel's Move or Copy dialog has no default that fits;
  after the source is where Google Sheets' Duplicate puts it, from
  memory, not checked). The copy is added as sheet.add adds a sheet
  (`Workspace.CopySheet` over the shared `addWorksheet`), then moved
  with `MoveSheet`, so localSheetId and activeTab are renumbered by the
  one code that does it.
- The part: the source's text as the plan leaves it (`Sheet.Text`),
  through `ops.DuplicateSheetXML`. It finds sheetData's span (xmlscan,
  each top-level element skipped whole by `ElementEnd`) and scans the
  rest of the sheet without it (`tree.ScanString` with `tree.NSStack`
  over the text minus sheetData, a copy of the small remainder) to
  drop `sheetView@tabSelected` and `sheetPr@codeName` before sheetData
  and renew per-object GUIDs everywhere outside it; sheetData's bytes
  are copied, never scanned. Cost: one copy of the text plus the part
  `AddPart` holds (`TestScalingSheetDuplicate`, bytes ratio about 4
  for 4 times the rows).
- GUIDs (lead ruling, 2026-12-15): a copy carries none of its source's
  per-object GUIDs. Renewed: every `uid` attribute in Excel's revision
  namespaces (`sml.IsRevision`: xr, xr2, xr3; in the corpus on the
  worksheet root, autoFilter, dataValidation, x14:dataValidation,
  hyperlink and x14:sparklineGroup), an `x14:cfRule`'s `id`, and an
  `x14:id`'s text (the main rule's pointer to that x14 rule). One
  fresh GUID per source GUID, case ignored, braces kept as written, so
  the pairs still match. The fresh GUIDs come from the transaction's
  `ids.Source` (`Env.IDs`, `plan.Tx.IDs`), so `xlsx apply --seed`
  (hidden, as pptx's) writes the same bytes twice. Kept: an ext's
  `uri` (it names the extension type) and `customSheetView@guid` (it
  names the workbook's custom view, shared by every sheet in it). A
  uid that is not GUID-shaped stays.
- Relationships (`edit.CopyableRel`): external hyperlinks are kept with
  their ids; a printer settings part is copied beside the source's
  (`printerSettingsN`, first free N) and the copied relationship
  retargeted; tables are below; anything else refuses by name. Drawings and charts their own parts and ids,
  comments a VML drawing, pivot tables their caches: each is a copy of
  its own with renaming rules, left for later.
- Names: each sheet-scoped name of the source is appended with all its
  attributes, scoped to the copy (`CopyDefinedName`), its formula
  through `ops.DuplicateNameText`: references qualified by the source
  alone name the copy (so the print area and filter database follow
  the copy, as Excel does), 3-D spans, other workbooks and strings
  stay; the rewrite must re-lex to the same token kinds and validate.
- Cell formulas are not rewritten (the brief: Excel's copy keeps a
  reference to the source by name pointing at the source; unverified
  in Excel). Values are not stale: the copy's formulas read what the
  source's read, except a copy inside a 3-D span, which asks for
  recalculation (`spansMoved`, as sheet.reorder). A copy holding
  formulas drops the calcChain (`DropCalcChain`), whose entries list
  cells by sheetId.
- Defects: the gate counts findings per part, so a copy of a sheet
  the check finds a defect in has a finding the input lacks and is
  refused (`invalid_output`), as vsdx `object.duplicate` refuses to
  carry its source's defects. Corpus (`TestSheetDuplicateCorpus`,
  first sheet of every workbook): 751 copied, each reading as its
  source (cells, merges, hyperlinks, validations, CF, filter, hidden
  rows and columns, notes) with the same sheet-scoped names and no
  other part changed; 163 refused by the gate for the source's own
  defects (154 ClosedXML empty `tableParts`, 6 shared string and 2
  style indexes out of range, 1 dimension); 527 refused by name
  (drawings 160, tables 125, pivot tables 95, comments 42, VBA 36,
  VML 19, other parts 42, non-worksheets 8); 4 unreadable. 15 sampled
  outputs recalculated by LibreOffice (`--recalc`) give the copy the
  source's values. Not opened in Excel.
- Tables (Rust, 2026-12-23; `copytables.rs`): each table of the sheet is
  copied to a part of its own (`tables/tableN.xml`, first free N) under
  the relationship id the source uses, so `tableParts` stays as copied.
  Its id is one past the largest table id of the package, and its name
  the source's followed by the number after that id. That rule is read
  off workbooks Excel 16 wrote, each with tables that are copies:
  closedxml TableStyle-input.xlsx (Table2 to Table24, id 3, and Table25,
  id 4), apache-poi ConditionalFormattingSamples.xlsx (Table6 to Table69,
  id 8, and Table610, id 9) and dataValidationTableRange.xlsx (`_1` to
  `_17`, id 6, and `_17` to `_179`, id 8). Unconfirmed, as no file shows
  them: the next number when the name is taken, a `_` before the number
  when the name would be a cell (Tax and 5), and a name cut to stay
  within 255 characters. Structured references and bare table names in
  the copy's cells, conditional formats, validations (extension lists
  too), its scoped names and the copied tables' own column formulas name
  the copied table; text in quotes (`INDIRECT("Sales[Qty]")`) stays, as
  do references to tables of other sheets. A table linked to a query or
  an XML map is refused.

### sheet.rename: tables, extension lists, drawings and controls (2026-12-14, accepted by the owner 2026-12-16)

- Rewritten as well as cell formulas, names, CF/DV and hyperlinks: each
  table part's calculatedColumnFormula and totalsRowFormula
  (`ops.RenameTable` over `sheet.FormulaTexts`' "table" kind, written
  whole with `Workspace.SetPartText`), and the text of every `f`
  element (xm:f) in each worksheet's extLst (`ops.RenameExtLst`: x14
  conditional formats, data validations, sparklines; one
  `Sheet.Element`/`SetElement` of extLst, so sheetData is never
  parsed). Tables are computed before anything is written and keyed by
  sheet index, so the renamed sheet's own tables are found after its
  name changes.
- Refused, as it cannot be rewritten by the op: a chartEx `cx:f`
  naming the sheet (as for `c:f`), a drawing shape's `textlink`, a
  drawing hyperlink relationship whose target is `#<location>` naming
  the sheet (opc has no relationship-target edit), a form control's
  formulas (ctrlProp fmlaLink, fmlaRange, fmlaGroup, fmlaTxbx; VML
  `x:Fmla*`, walked as xmlscan tokens since Excel's VML is not
  well-formed), a guard part that cannot be read or scanned, and a
  relationships part that cannot be read (ctrlProps are found by
  relationship: ctypes has no content type for them).
- A formula that names the sheet and does not lex cleanly
  (`formula.Validate`) refuses, as help promised: in cells, defined
  names, CF/DV, table columns and extLst (`ops.RenameChecked`; "names"
  is a token the rewrite changes, or the name anywhere in its bytes,
  since a reference inside an invalid stretch would keep it). The
  detail names the cell, name, table or sheet. Corpus: no file refuses
  for it. Hyperlink locations are references, not formulas, and are
  not checked.
- Not rewritten and not refused: docProps/app.xml TitlesOfParts (Excel
  rewrites it on save) and revision logs (history).
- Corpus (`TestRenameCorpus`, first sheet of every workbook, with a
  test-side token oracle over every part's formula texts): 1,274
  renamed with no reference to the old name left; files rewritten by
  kind: defined names 160, cell formulas 23, extLst formulas 6,
  hyperlink locations 4, table formulas 0 (none in the corpus). Before
  this change the same pass left extLst formulas stale in 6 files and
  drawing hyperlinks in 2; those 2 now refuse, as does one with a
  corrupt drawing (which also has a corrupt worksheet). Not opened in
  Excel.

### sheet.delete (2026-12-13, accepted by the owner 2026-12-16)

- What goes: the `<sheet>` entry, its workbook relationship, the part,
  and the parts it owns (`edit.OwnedParts`: reachable from the sheet
  through internal relationships and from nothing else, by a walk from
  the package root that skips the sheet), each with its `.rels`. A
  relationships part that does not parse makes the walk keep everything
  but the sheet's own part (an orphan part is harmless; a deleted part
  something still uses is not). The owned parts must be of a kind the
  op models (`ops.ownedKinds`, from the ctypes table: drawings, charts
  and their styles, SmartArt, VML, comments, tables, query tables,
  printer settings, OLE objects, images); anything else refuses, which
  covers pivot tables, slicers, timelines, threaded comments and
  control properties until each has a constant and a reason.
- References: the corpus's Excel-written files store a whole reference
  to a missing sheet as a bare `#REF!` (36 defined names, and
  `OFFSET(#REF!,,,#REF!)`), never `#REF!A1`; `formula.DropSheet` writes
  that. A 3-D span loses an end the way Microsoft documents Excel does
  (the next sheet inward becomes the end); a span left with one sheet
  is written as that sheet. A rewrite that would turn a valid formula
  invalid (a bare `#REF!` cannot be an operand of the intersection
  space for `formula.Validate`; found by `FuzzDropSheet`) refuses. Both
  rules are unverified in Excel. A rewritten token must lex back as
  itself: after the range operator a span end can join the token before
  it, since a sheet prefix may name two sheets joined by ":" (ECMA-376
  Part 1 §18.17.2) and `formula.Lex` reads the longest prefix. A span
  that stays 3-D is then written with its ends quoted apart
  (`A:Gone:Jan!A1` without `Gone` is `A:'Mar':'Jan'!A1`, not
  `A:Mar:Jan!A1`, the columns `A:MAR`), and `formula.Rename` does the
  same (`A:Gone:A!A` renamed to `Jan` is `A:'Jan':'A'!A`); a span left
  with one sheet has no such form (`Jan:Gone:Feb!A1` would be
  `Jan:Feb!A1`, the span `Jan:Feb`), so the delete refuses as for an
  invalid rewrite (found by `FuzzDropSheet`).
- Names: the sheet's own (localSheetId equal to its index) are deleted
  with it, a higher localSheetId drops by one; the rest are rewritten.
  activeTab and firstSheet drop by one after the sheet, and stay below
  the new count. A view that was on the deleted sheet, or lands on a
  hidden one, moves to the nearest visible sheet and selects its tab.
- Recalculation: values are stale only when some remaining formula read
  the sheet; a sheet that held formulas takes the calcChain with it
  (`Workspace.DropCalcChain`: the chain's entries would name a sheetId
  that is gone) without asking for recalculation.
- Guards, all before anything is written: a VBA project (its document
  modules name sheets); a chart the sheet does not own, or a pivot
  cache, that names it (sheet.rename's guard); a pivot cache over one of
  its tables; slicer or timeline caches when it has tables; another
  worksheet's extLst that names it (x14 formats, validations and
  sparklines are not rewritten). Corpus (`TestApplyCorpus`, 1,445
  workbooks): deleting the first sheet succeeds on 477 and deleting the
  last on 511, each checked for order, no formula or name left naming
  the sheet, and no new dangling relationship; the rest are refusals,
  mostly single-sheet workbooks. Over the 640-odd workbooks with two or
  more sheets that read, a first-sheet delete refuses for pivot tables
  or caches (128), a VBA project (15), a chart elsewhere (14) and
  unmodelled part kinds (about 17). LibreOffice opens the outputs and
  keeps the `#REF!` formulas. Not opened in Excel.

### read --detail styles (2026-12-13, accepted by the owner 2026-12-16)

`internal/xlsx/cellfmt` derives a cell's format, in `range.format`'s
fields, from the stored bytes of the styles part's lists (`Lists`, read
by `ReadLists` for both read and edit, so the edit kernel's
`StyleTable` is the same type). `Of` is the inverse of what
`range.format` writes, and leaves out, with a reason, what the fields
cannot hold: a colour is shown only as an opaque `rgb`; a font's colour,
name and size are measured against font 0 (Excel's default font has
`<color theme="1"/>`, which would otherwise note every styled cell); a
border is shown only when the four edges share a style and a colour,
since `range.format`'s `border` without `border_color` writes the
automatic colour; alignments and border styles are checked against the
schema, as `range.format` checks them. `read` groups the stored cells of
each row into runs of one format and extends a run into the rectangle
above when the columns and format match (memory: one row's open
rectangles plus the regions found); a row's own format (`customFormat`)
or a column's (`col@style`) is noted, not shown, since it belongs to
cells the file does not store.

The round trip is the gate: `TestFormatReadsBack` (`internal/xlsx/edit`)
plans every combination of 11 fields' values on Excel's default styles
and reads it back; `TestFormatsMerge` lays one over another;
`TestE2EStylesReadBack` sends `read`'s regions back through `apply`.
Running that send-back over the corpus (the first sheet of every
readable workbook, 300 cells) found three ways `range.format` rewrote a
format a cell already had: a font whose colour follows its size was
reordered (the kernel put changed children first), an equivalent xf
without `applyAlignment` or with a fill or border spelled differently
was re-planned, and a cell's spelled-out `s="0"` was dropped. Fixed by
replacing a font child in place, by `dropHeld` (fields the cell already
shows are not planned) and by leaving a cell whose index does not
change. After the fixes: 607 workbooks with regions are each a no-op,
none changed; 6 refuse (styles parts `checkBase` finds broken, one
unreadable sheet). Notes over the corpus: theme or indexed colour 173,
row or column format 173, font face 152, edges that differ 147.

### Cell hyperlinks (2026-12-14, accepted by the owner 2026-12-16)

Read and write share one reader of `<hyperlink>` (`sheet.hyperlinkOf`):
`sheet.Scan` indexes a sheet's hyperlinks beside its merges (O(links)),
and `sheet.ReadHyperlinks` reads the element `edit.Sheet.Element`
gives, in the scope of the root's declarations, with each link's byte
span. `r:id` is found by namespace (either flavour), never by the
prefix `r`.

- **Read form.** `read`'s `hyperlinks` list sits beside `merges`: a
  link is a range-level thing like a merge, not a cell value, so §7a's
  value grammar stays as it is. Each entry is `{at, url, location,
  display, tooltip}`, and an entry with `op` added is the operation
  that writes it, as `read --detail styles`' regions are `range.format`
  ops. This matches vsdx, where `read`'s `hyperlinks` list is what
  `object.set` takes back, and docx, where `<a href>` is read and
  written in one form; the field names are CT_Hyperlink's attributes,
  and `url`, which is the relationship's Target (no attribute name).
- **Ops.** `range.set_hyperlink` (the contract's `set_<property>` form,
  as docx's `section.set_margins`) and `range.delete_hyperlink`. Values
  and links stay apart: the cell's value is never touched. A link
  whose range crosses `at` is refused rather than cut (Excel keeps one
  link per cell; cutting would need splitting a range into
  rectangles); links inside `at` are replaced, the new one taking the
  first replaced one's place in the element (else it is appended), so
  the element's other bytes are kept (`ops.SpliceLinks`, an
  `xmlscan.Apply` of whole-child spans). The element itself is placed
  by `Sheet.SetElement`, which reads the generated CT_Worksheet order;
  it is outside sheetData, so the streaming rule holds.
- **Relationships.** A URL is an external `ctypes.RelHyperlink`
  relationship of the sheet, created with the part when there is none
  (the content types are declared then). A link whose URL is unchanged
  keeps its relationship id, so changing a display or tooltip touches
  the sheet only. A relationship a removed link named is removed when
  no link left names it and no attribute value of any other top-level
  element equals its id (`Sheet.AttrValuesOutside`, a superset of the
  ids they name: it errs towards keeping). Row and column deletes
  still leave a deleted link's relationship (shift's rule).
- **URL safety** is xlsx's own `ops.SafeLinkURL` (http and https with a
  host, mailto; no space or control character), a plan rule checked
  before the workbook opens. docx (`internal/docx/html.SafeURL`) and
  vsdx (`internal/vsdx/ops`) have checks of their own that xlsx may not
  import, and they differ: vsdx also allows `tel:` and file paths. A
  shared helper in the engine is the owner's call.
- **Location.** A new location without a URL must parse as a
  sheet-qualified range (`$` stripped) of a sheet the workbook has, or
  equal a defined name; the location an exact-range link already
  stores is kept unchecked, so a dangling link the input had can still
  get a new display or tooltip (§10).
- **Verified.** `TestHyperlinksWrite` (14 plans through the real gate,
  each with read-back, relationships, untouched parts, atomicity and
  determinism), `TestHyperlinksIdentity`, `TestHyperlinksRefused`, the
  `laws.Suite` in `laws_hyperlinks_test.go` (identity, inverse,
  untargeted, atomicity, sequencing), `TestScalingHyperlinks` (apply
  and read), and LibreOffice's conversion of a written workbook, which
  keeps the links (it drops a link on an empty cell: it attaches links
  to cell text). Corpus (1,488 workbooks, 43 without a readable
  summary): 216 links read; 29 workbooks send back their 180 sendable
  links as one no-op plan each; the 36 not sendable are 26 refused URLs (11 `file:`, 9 relative paths, 4
  malformed `mailto:`, 1 `javascript:`, 1 drive path) and 10 links with
  neither a URL nor a location. A URL link added to A1 of the first
  sheet: 1,408 ok, 25 refused on Strict workbooks, 12 on sheets that are
  not worksheets or cannot be read. Not verified in Excel.

### Data validation (2026-12-14, accepted by the owner 2026-12-16)

Read and write share one reader of `<dataValidations>`
(`sheet.ReadValidations`, on xmlscan: each validation's attributes,
its formula1 and formula2 texts and its byte span). `sheet.Scan`
records the byte spans of the top-level `dataValidations` and `extLst`
elements (no per-validation index), so read parses only that element
of the text it scanned; the ops read it from `edit.Sheet.Element`,
which reflects earlier ops of the plan. Row and column shifts,
`sheet.rename` and `sheet.delete` already rewrote validation ranges
and formulas (`shift.ShiftDataValidations`, `RenameElement`,
`deletekernel`); nothing there changed.

- **Read form.** `validations` sits beside `hyperlinks`; an entry with
  `op` added is `range.set_validation`. `at` is the sqref as one
  address: the first area sheet-qualified, the others after a space,
  which is how Excel stores a validation over several areas and keeps
  one entry per stored validation (an array of addresses would be the
  other form; the string keeps `at` an address like every other op's).
  Enumerations come from the generated SpreadsheetML tables
  (`schema.Enum` of ST_DataValidationType, ST_DataValidationOperator,
  ST_DataValidationErrorStyle) through `cli.Snake` both ways
  (`sheet.ShownEnum`, `sheet.StoredEnum`): `textLength` is
  `text_length`. `type` absent is shown `none` (the schema default);
  `operator` and `errorStyle` are shown only when stored, and compared
  as stored, so no other default is assumed. Booleans are shown when
  true and default to false (the schema's), not to Excel's dialog
  defaults: what `read` shows and what a plan omits mean the same.
  Keys follow `cli.Snake` of the attribute names, so `showDropDown` is
  `show_drop_down`, whose `true` hides the arrow (open question: a
  name that says what it does). Formulas are `"=" + formula.Display`.
- **Typed lists.** Excel stores a list typed into the source box as
  one string constant, `"Male,Female"` (apache-poi's
  `63934.xlsx`, written by Excel 16, in the corpus). `items` is that
  list as JSON strings; `read` shows `items` exactly when
  `sheet.ListFormula` would write the stored text back (no empty item,
  comma, quote or control character, at most 255 characters stored:
  the box's limit, with apache-poi's `DataValidationListTooLong.xlsx`
  at 259 as the over-long case), else `formula1`. Items holding a comma
  need Excel's `x12ac:list` extension, which the tool does not write.
- **Ops.** `range.set_validation` and `range.delete_validation`, the
  hyperlink ops' shape. A validation is inside `at` when each of its
  areas lies inside one area of `at` (an area covered only by the
  union of several of `at`'s is treated as crossing: conservative, and
  linear in areas times areas); one crossing `at` is refused, not cut.
  Writing what is stored (`ops.SameValidation`: areas in order and
  every modeled value) is a no-op. A formula whose display equals the
  stored one's keeps its stored text, so a formula Store would write
  differently (a future function stored without `_xlfn.`) survives a
  change to another field. The new element takes the first replaced
  one's place (`ops.SpliceValidations`, an `xmlscan.Apply` of
  whole-child spans; count rewritten when present; the element removed
  when empty, the E11 question avoided), and when it replaces the
  validation at the same areas it copies that one's attributes the op
  does not model (`imeMode`, `xr:uid`, a namespace declaration).
  `Sheet.SetElement` places a new element in CT_Worksheet order.
- **Read-only.** Extension-list (x14) validations
  (`sheet.X14ValidationSqrefs`) and main ones holding markup other than
  formula1/formula2 (`mc:AlternateContent` with `x12ac:list`, written by
  LibreOffice's tests and Excel for items with commas) are left out of
  `read` with a note; a write over an x14 one's cells is refused, a
  replace of an unmodeled one is refused, and a delete of an unmodeled
  one is allowed (the whole element goes; nothing is lost that read
  showed). A send-back that writes nothing is not refused, x14 or not.
- **Verified.** `TestValidationsWrite` (14 plans through the real gate,
  each with read-back, sheet bytes, untouched parts, atomicity and
  determinism, including row and column inserts and deletes before and
  after a validation write), `TestValidationsIdentity` (the read list
  sent back as JSON), `TestValidationsRefused` (20 refusals),
  `TestValidationsKeepStoredFormula`, the `laws.Suite` in
  `laws_validations_test.go`, `TestScalingValidations` (apply and
  read), and LibreOffice's conversion of a written workbook, which
  keeps every validation written and kept (it adds `operator`,
  `formula2` and `errorStyle` attributes of its own). Corpus (1,488
  workbooks, 43 without a readable summary): 615 validations read
  (259 none, 142 list, 74 decimal, 51 whole, 40 text_length, 23 date,
  19 time, 7 custom); 50 workbooks send back their 612 sendable ones as
  one no-op plan each; the 3 not sendable are ClosedXML's `=YesNo`
  formulas with a leading `=`. Notes: 24 x14 validations, 3 with
  `x12ac:list`. A list validation added to A1:A10 of the first sheet:
  1,424 ok; 9 refused because a validation crosses A1:A10 or the cells
  hold an x14 or unmodeled one, 12 on sheets that are not worksheets or
  cannot be read. Not verified in Excel.

### Conditional formatting (2026-12-14, accepted by the owner 2026-12-16)

The data validation design is the model: one reader shared by read
and write (`sheet.ReadConditionalFormats`, on xmlscan: each block's
sqref, `pivot` and span, each rule's attributes, formulas, span and
whether it holds markup the tool does not model), spans of the
top-level `conditionalFormatting` elements recorded by `sheet.Scan`
(`Index.ConditionalFormatSpans`; several elements, unlike
`dataValidations`), and the ops reading `edit.Sheet.Element`, which
reflects earlier ops of the plan. Shifts, `sheet.rename` and
`sheet.delete` already rewrote CF ranges and formulas; nothing there
changed.

- **Read form.** `conditional_formats` sits after `validations`, one
  entry per stored block (`at` its sqref, as validations show theirs),
  rules in stored order. `type` and `operator` are ST_CfType and
  ST_ConditionalFormattingOperator through `cli.Snake`
  (`sheet.CFTypeEnum`, `CFOperatorEnum`). Attributes are shown when
  set and default as the schema has them (`aboveAverage` true, the
  others false). `sheet.ShowRule` is the one view both sides compare
  (`sheet.SameRuleView`).
- **Grounded forms.** From Excel-authored corpus files (app.xml
  Microsoft Excel): text rules `NOT(ISERROR(SEARCH("Grain",B3)))`
  (apache-poi `ConditionalFormattingSamples.xlsx`), `ISERROR(SEARCH(..))`,
  `LEFT(A3,LEN(".."))=".."`, `RIGHT(..)` with text quotes doubled
  (libreoffice-core `tdf166413.xlsx`), `LEN(TRIM(D8))>0` for
  notContainsBlanks with sqref `G17:K17 D8:K8`, the formula relative
  to the top-left of the areas' bounds, not the first area
  (`tdf134769.xlsx`); containsBlanks `LEN(TRIM(A1))=0` only from
  ClosedXML `CFIsBlank.xlsx` (no Excel-written one in the corpus).
  `sheet.RuleFormula` writes these; a text or blank rule whose stored
  formula or operator is not this form is shown with its formulas and
  is read-only. cfRule attribute order type, dxfId, priority,
  stopIfTrue, aboveAverage, percent, bottom, operator, text, timePeriod,
  rank, stdDev, equalAverage (open-xml-sdk `basicspreadsheet.xlsx`,
  `FilterByCF.xlsx`, the schema's order).
- **dxf.** `cellfmt.OfDxf` shows a dxfs entry in range.format's
  fields; it reads `bgColor` of an untyped or solid patternFill as the
  fill (Excel's form: `<fill><patternFill><bgColor rgb="FFFFC7CE"/>`,
  apache-poi `NewStyleConditionalFormattings.xlsx`), `<b/>`, `<i
  val="0"/>` (`56274.xlsx`), `<u val="none"/>`
  (`missingcalcchainpart.xlsx`), borders with `<color auto="1"/>`
  (`StructuredRefs-lots-with-lookups.xlsx`) or rgb (openpyxl
  `conditional-formatting.xlsx`). Anything else (number format, font
  size or name, theme or indexed colour, patterns, unequal edges,
  alignment) is left out with a reason, the cellfmt reasons where they
  apply. `edit.DxfXML` writes the same forms (`TestDxfRoundTrip`: OfDxf
  of DxfXML is the format, over 2,000 random ones) and
  `Styles.WithDxf` reuses an entry with identical bytes or appends one
  through the styles code range.format uses (`appendMember`). A dxfs
  list holding anything but dxf (Hancell's mc:AlternateContent,
  apache-poi `style-alternate-content.xlsx`) makes dxfIds underived:
  no format is shown, and none is added.
- **Ops.** `range.set_conditional_format` and
  `range.delete_conditional_format`, validation's shape: blocks wholly
  inside `at` are replaced, crossing is refused. A rule equal (as
  shown, with the priority when given and the dxf as shown) to the
  rule at the same index of the block at the same areas keeps its
  bytes, so sending read's list back writes nothing even where read
  could not show everything; a changed rule whose dxf shows as the
  replaced rule's keeps its dxfId, so changing `stop_if_true` leaves
  styles alone. Priorities: given, else the replaced rule's at the same
  index, else after the largest of every main and x14 priority on the
  sheet; unique against the rules left on the sheet, except a priority
  the replaced rule already held (LibreOffice writes blocks sharing
  priorities: `formats.xlsx`). `edit.Sheet.SetElement` replaces runs
  of touching elements as one span: one empty replacement per element
  made the splice's junction check quadratic (4,000 blocks took 24 s,
  ratio 13; now 1.9 s, ratio 4).
- **Blocks sharing a range (2026-12-15, accepted by the owner 2026-12-16).**
  LibreOffice writes one block per rule at the same sqref
  (libreoffice-core `tdf148820.xlsx`: five at `Summary!D20`), and
  blocks overlap (`tdf170298.xlsx`: `A7` and `A7:AP7`). Replacing
  every block inside `at` made sending one entry back delete its
  siblings, and an overlapping one was refused as crossing. Read
  already shows every rule's priority (`sheet.ShowRule` requires one),
  so the priorities are the block's identity; no field was added.
  `ops.NamedCondBlocks` finds the blocks at exactly `at`'s areas that
  hold a priority the entry gives: one is replaced alone, in place, and
  nothing else is looked at (no crossing check: the others stay);
  several is a refusal unless the entry is one of them unchanged; none
  keeps the range semantics above. ClosedXML stores cell_is and
  expression rules with extra or empty formulas
  (`Extra_formulas_*.xlsx`) and rules of one block sharing a priority
  (`TemplateWithTableSourcePivotTables.xlsx`); read shows them, so the
  plan rules now check without the document only what read cannot show
  (more than the schema's three formulas, a formula without `=`,
  formulas on a type that takes none, a priority out of range), and
  `Run` checks the rest (`unkeptBounds`, `unkeptPriorities`) on the
  rules it writes, not on rules kept as stored. `AssignPriorities`
  lets rules share a priority when each keeps its own. Messages, codes
  and paths are those of the plan rules. `range.delete_conditional_format`
  is unchanged: it takes no rules, so it cannot name one of several
  blocks at a range.
- **Read-only.** colorScale, dataBar, iconSet, timePeriod,
  containsErrors and notContainsErrors show type and priority with a
  note and are refused on write (their settings, cfvo lists and
  colours, are not modeled: not trivial); x14 blocks and pivot blocks
  are left out with a note and refuse a set or delete over their
  cells; a block over one is deleted whole by
  `range.delete_conditional_format` but not replaced.
- **Verified.** `TestCondFormatsRead`, `TestCondFormatsWrite` (11
  plans through the real gate with read-back, bytes, untouched parts,
  atomicity, determinism, shifts before and after), `Identity`,
  `Refused` (36), `KeepStoredFormula`, `KeepDxf`,
  `InheritedDuplicatePriority`, `DxfsOther`, `NoStylesPart`,
  `SharedIdentity`, `SharedSetOne` (other blocks byte-identical),
  `SharedRefused`, the
  `laws.Suite` in `laws_condformats_test.go` (targets told apart by
  their priorities; `TestLawsCondFormatsShared` with no budget), `TestScalingCondFormats`
  (apply set and delete, read), `FuzzReadConditionalFormats`, and
  LibreOffice's conversion of a written workbook, which keeps every
  rule and dxf (it renumbers priorities). Corpus (1,488 workbooks, 43
  without a readable summary): 927 blocks read (751 expression, 246
  cell_is, 160 color_scale, 146 data_bar, 120 icon_set, 90
  above_average, 42 top10 rules, and fewer of the rest); 506 sendable
  blocks sent back as one no-op plan per workbook (98 plans; 424 and
  87 before blocks sharing a range were sendable); not sendable: 421
  with a read-only type (74 sharing cells with another block and 8
  with stored values outside the op's bounds were not sendable
  before); 73 x14 notes. Each block sent back alone through the CLI
  (`--dry-run`, every sheet of every workbook): 470 no-ops, 374
  refused as read-only types; before, 413 no-ops, 29 written (each
  deleting sibling blocks), 20 refused as crossing, 8 refused for
  stored formulas or a shared priority.
  A cell_is rule with a dxf on A1:A10 of the first sheet: 1,377 ok, 52
  refused by the op's rules (23 crossing, 15 x14, 14 read-only rules
  inside), 15 unreadable targets (11 sheets that are not worksheets or
  cannot be edited, 3 styles parts without cellXfs, 1 Hancell dxfs). The laws
  ran on every workbook with blocks (232 inverses read back, 6
  documented refusals; 227 before). Not
  verified in Excel.

### Cell comments (2026-12-14, accepted by the owner 2026-12-16)

`read --kind comments` and `comment.add`, `comment.set`,
`comment.delete` (Excel's notes; threaded comments read-only). The
storage follows Excel-authored corpus files: apache-poi 45544.xlsx
(comments with a bold author run, VML id blocks 13 and 16 across two
sheets), apache-poi 64759.xlsx (a threaded comment with its `tc={id}`
placeholder note and a persons part), closedxml CommentAndButton.xlsx
(a note and a form button in one VML drawing).

- **Readers.** `sheet.ReadComments` (authors, commentList, each
  comment's span and plain text), `sheet.ReadThreaded`,
  `sheet.ReadPersons` and `sheet.ReadVML` (prefixes of the VML, Office
  and Excel namespaces, `o:idmap` blocks, each top-level shape's span,
  type, and for a note its `x:Row`/`x:Column`) are `tree.Scan`
  visitors over small parts. A VML drawing that does not scan (Excel's
  unclosed `<br>`: apache-poi BrNotClosed.xlsx) is not edited:
  `comment.add` and `comment.delete` are `unreadable_target`;
  `sheet.rename`'s token scan of VML is unchanged.
- **Kernels** (`ops/commentkernel.go`) are byte edits by span
  (`xmlscan.Apply`): a comment goes into the list in row-major order, a
  new author is appended (an author already listed is reused), a
  deleted comment's author goes only when it is the last of the list
  and no other comment names it (no `authorId` shifts). `comment.set`
  replaces the first `text` child only, keeping `commentPr`.
- **Note shape.** Excel's: the `_x0000_t202` shape type (added once per
  drawing), a hidden shape with `x:Anchor` two columns right and four
  rows down from one column right and a row up of the cell (the corpus
  anchors on A1 are `1, 15, 0, 2, 3, 15, 4, 5`), moved left or up at
  the grid's edge; Excel 2007's size (96pt by 55.5pt). The shape's
  margins are left out (Excel recomputes them from the anchor: not
  verified, no Excel run). Shape ids: the drawing's next id inside
  its `o:idmap` blocks (refused past them); a new drawing takes the
  block after the largest any VML drawing of the package claims
  (`VMLIDBlocks`, a token scan that tolerates `<br>`). A drawing with
  no blocks (LibreOffice, ClosedXML write none) takes at least the
  first id of that free block. Namespaces a drawing does not declare
  on its root are declared on the new elements (ClosedXML declares
  them per shape).
- **Parts.** A new comments part is `xl/commentsN.xml`, a new drawing
  `xl/drawings/vmlDrawingN.vml` (first free N), each with a sheet
  relationship (`edit.Sheet.AddCommentsPart`, `AddVMLPart`) and a
  content-type Override (Excel writes a `Default` for `vml`; an
  Override is equivalent and touches no other part). The sheet's
  `legacyDrawing` is placed by `Sheet.SetElement` (CT_Worksheet order).
  Deleting the last comment removes the part and its relationship
  (`Sheet.DropRelPart`); deleting the last shape of a drawing removes
  the drawing and `legacyDrawing`, and the note type with the last
  note shape, so an add and a delete in one plan write nothing. An
  emptied relationships part stays (the package keeps it cached).
- **Rows and columns** (Rust, 2026-12-23; `commentmove.rs`): on an insert
  or delete a comment, its box and its thread move with their cell, and
  go with a cell that is deleted. The box moves as far as its cell, keeps
  its size and stays on the grid. Unconfirmed: what Excel does with a box
  that only spans the point of the edit; here it stays.
- **Shifts.** Row and column inserts and deletes refuse comments and
  VML anchors at or after the point (`shift/guard.go`, existing); they
  are not moved.
- **Verified.** `TestCommentsWrite` (8 plans through the real gate with
  read-back, untouched parts, units, determinism, atomicity),
  `TestCommentsDeleteLast`, `TestCommentsIdentity`,
  `TestCommentsRefused` (14 refusals), `TestLawsComments` (the
  `laws.Suite`, with undo pairs), `TestScalingComments` (the three ops
  and read), kernel tests, the reader fuzzers `FuzzReadComments` and
  `FuzzReadVML`, and LibreOffice's conversion of a written workbook,
  which keeps every text written and drops the deleted one. Corpus
  (1,488 workbooks, 43 without a readable summary): 327 comments read
  (5 threaded); 65 workbooks send back their 322 legacy comments as
  one no-op plan each; the laws suite runs on each (116 inverses read
  back, 116 undo pairs). A comment added to the first free cell of
  column A of the first sheet: 1,408 ok, 24 refused on Strict
  workbooks, 12 on sheets that are not worksheets or cannot be read,
  1 on BrNotClosed.xlsx's `<br>`. Not verified in Excel.

### Sheet filters (2026-12-14, accepted by the owner 2026-12-16)

`read`'s `auto_filter` and `range.set_auto_filter`,
`range.delete_auto_filter`: a worksheet's `<autoFilter>` (one per
sheet) and its hidden, sheet-scoped `_xlnm._FilterDatabase` name. A
table's own autoFilter (in the table part) is the table's: read-only,
not shown in `auto_filter`, and a sheet filter over a table is refused.

- **Corpus forms** (the 1,389 `.xlsx` files under `XLSX_CORPUS`,
  counted by script, each sheet mapped to its localSheetId through the
  workbook relationships). 52 worksheets in 48 files have an
  autoFilter, 40 of them Excel-authored (app.xml `Microsoft Excel`);
  all 52 have a `_xlnm._FilterDatabase` scoped to the sheet, and on 50
  its text is the filter's ref, absolute and sheet-qualified
  (`Teams!$A$1:$H$558`, apache-poi Excel_file_with_trash_item.xlsx;
  `'Sheet2 Test'!$K$10:$K$14`, libreoffice built-in_ranges.xlsx). The
  two others: a one-cell ref `B2` written `consumos!$B$2:$B$2`
  (libreoffice sortconditionref.xlsx: Excel writes an area even for one
  cell, which the tool follows) and a stale `zzz!#REF!` (closedxml
  LoadFileWithCustomSheetViews.xlsx). Excel writes `name`,
  `localSheetId`, `hidden="1"` in that order; LibreOffice adds
  `function="false"` and `vbProcedure="false"` and writes
  `hidden="true"`. 12 sheets in 10 files have the name and no
  autoFilter, 11 of them in 9 Excel-authored files (one holding
  `#REF!`; apache-poi
  57523.xlsx, bug66827.xlsx, calamine EMSI_JobChange_UK.xlsx,
  strict_iso_paths.xlsx, open-xml-sdk FilterByColor.xlsx and others):
  Excel keeps the name when a filter is removed, so
  `range.delete_auto_filter` keeps it too, and a set where such a name
  already holds the range leaves the workbook part as it is.
  Children seen: `filterColumn` with `filters` (values,
  `blank="1"`, `dateGroupItem`), `customFilters` (`and`, one or two
  `customFilter`), `top10`, `colorFilter`, `dynamicFilter`, a
  button-only `filterColumn showButton="0"`, and `sortState`; Excel
  2016 and later writes `xr:uid` on the element.
- **Reader.** `sheet.ReadAutoFilter` (xmlscan) over the span
  `sheet.Scan` records (`Index.AutoFilterSpans`); `sheet.ShowAutoFilter`
  is the one view read shows and the op compares
  (`ops.SameFilterColumns`): a values list or one or two custom
  conditions with schema operators (`x:ST_FilterOperator`, snake_case).
  Everything else is a `auto_filter` note: other criteria, button
  settings, a column outside the ref, the sort state, an extension
  list. Fuzzed by `FuzzReadAutoFilter`. The summary does not show
  filters: it does not scan past `sheetData`.
- **Op shape** (accepted by the owner 2026-12-16). The read form is an entry like
  `hyperlinks` and `conditional_formats` (`at` plus fields), so the
  write is a `range.` pair taking that entry back,
  `range.set_auto_filter` and `range.delete_auto_filter` (named after
  the read key, as `range.set_conditional_format` is), not a
  `sheet.set` field: `sheet.set` would need a nested `at` and a way to
  say "none" that the plan decoder does not have (null is refused).
  `range.delete_auto_filter` takes a sheet or a range holding the
  filter, as `text.replace` takes a sheet or a range.
- **Criteria are read-only.** Excel stores the rows a filter hides as
  `row@hidden`; it does not re-filter on open. Writing criteria would
  mean hiding the rows that do not match, which is computing a value
  from cell contents the tool does not evaluate; writing criteria
  without hiding rows would show a filter that does not filter. So a
  new or moved filter has no criteria, `columns` is accepted only as
  what read shows for the filter already at `at`, and moving or
  removing a filter with criteria is refused: its hidden rows would
  stay hidden, indistinguishable from rows hidden by hand. A moved
  filter keeps its root attributes (`xr:uid`) and drops button
  settings and its sort state (their colIds and refs are the old
  range's).
- **Name.** `edit.Workspace.SetFilterDatabase` sets the text of every
  `_xlnm._FilterDatabase` scoped to the sheet (attributes kept;
  LibreOffice's duplicate names in pivot_table_first_header_row.xlsx
  are both set), or appends one as Excel writes it (after the last
  name, as `name.add` appends: `addDefinedName` with `hidden`).
  `stale-values` is not reported (no value changes).
- **Shifts (bugs fixed).** `shift.Element` moved only `autoFilter@ref`:
  a column insert or delete inside a filter left `filterColumn@colId`
  (an offset from the ref's first column) on the wrong column, a
  deleted column's criteria stayed, and the sortState inside the
  filter and a worksheet-level `sortState` (19 corpus sheets) kept
  their old refs. `shift.ShiftAutoFilter` and `ShiftSortState`
  (`shift/autofilter.go`) now move colIds with their columns, drop a
  deleted column's `filterColumn`, and shift `sortState` and
  `sortCondition` refs (one a delete removes whole goes; a filter with
  an extension list is refused on a column edit reaching its columns).
  The name is a defined name: shifts, `sheet.rename`, `sheet.reorder`
  and `sheet.delete` already rewrote, renumbered or removed it
  (TestAutoFilterWrite's structural rows).
- **Verified.** `TestAutoFilterRead`, `TestAutoFilterReadLeftOut`,
  `TestAutoFilterWrite` (14 plans through the real gate: sheet part
  and names, untouched parts, units, determinism, atomicity),
  `TestAutoFilterReadAfterWrite`, `TestAutoFilterIdentity`,
  `TestAutoFilterRefused` (9 refusals; the rules' examples are
  `TestRuleExamples`'), `TestLawsAutoFilters` (the `laws.Suite` on
  sheet-only writes: a delete, a set at a stale name's area; the
  untargeted law compares one part, so writes that change the name
  are checked by TestAutoFilterWrite), `TestScalingAutoFilter` (read,
  both ops and a column insert through a filter: bytes and
  allocations linear), the shift rows (`TestElementAutoFilter`), and
  LibreOffice's conversion of a written workbook, which keeps the new
  filter with its own `_xlnm._FilterDatabase`, the stored criteria,
  and no filter where one was removed. Corpus (1,488 workbooks, 43
  without a readable summary): 69 filters read (25 with criteria
  shown), all 69 sent back as no-op plans; a filter on A1:C10 of the
  first sheet: 1,298 ok, 108 refused over a table, 27 refused for a
  filter with criteria there, 12 unreadable targets; removing every
  filter: 33 removed and read back as none, 36 refused for criteria;
  the laws suite on 83 targets (43 inverses read back, 40 refused).
  Not verified in Excel.

### Tables (2026-12-15, accepted by the owner 2026-12-16)

`table.add` and `table.delete`: an Excel table (ListObject) is a table
part, the sheet's relationship to it, its content-type override and a
`tablePart` in the sheet's `tableParts`; `read` already lists tables
(`sml.ParseTable`), and a written one reads exactly as an
Excel-authored one.

- **Markup.** Excel's for a new table (calamine temperature-table.xlsx,
  apache-poi WithTable.xlsx; headerless: SingleCellTable.xlsx,
  56170.xlsx): `id`, `name` = `displayName`, `ref`,
  `headerRowCount="0"` only without a header row, `totalsRowShown="0"`,
  a table-wide `autoFilter` only with a header row, `tableColumns`
  (ids 1..n), `tableStyleInfo` with Excel's stripes. No `xr:uid` (the
  older Excel files have none), so the output needs no ids source. The
  id is one past the largest `table@id` of the package's table parts.
  Column names are the header texts escaped as Excel stores them
  (`ops.ColumnName`: `sml.EscapeX`, then a line feed and a tab as
  `_x000a_` and `_x0009_`, the corpus form "Handle_x000a_Bars");
  headerless columns are `Column1..n`.
- **Header cells** are read with one `Sheet.Each` over the header row
  (no tree of sheetData): text from shared strings or inline strings;
  an empty cell, a number, boolean, error, date or formula, or a name
  repeated ignoring case, is refused at the cell. Excel would turn a
  number header into text; the tool does not change cells.
- **Style.** The repository has no list of Excel's built-in table
  styles (they are in ECMA-376's presetTableStyles.xml, not among the
  pinned schemas), so `style` accepts only what the workbook names:
  `tableStyles@defaultTableStyle`, its `tableStyle` names, and the
  styles of its table parts. Left out: the workbook's default, or no
  name when it has none. Gap: a built-in style the workbook does not
  name is refused, and deleting the only table with a style and adding
  it back loses the style (the laws count it).
- **Delete** refuses rather than rewrite: any structured reference or
  bare table name (`ops.ReadsTable`, on `formula.Lex` tokens) in
  defined names, cell formulas (one `sheet.Scan` per worksheet behind
  a case-folded byte prefilter), conditional formats, data
  validations, extension-list `f` elements and other tables' column
  formulas; a pivot cache on the table; slicer or timeline caches; a
  filter with criteria; a table part with relationships (a query
  table). Excel's Convert to Range rewrites such references to A1
  ranges; that is left for later.
- **Relationships.** A plan that creates a sheet's relationships part
  and leaves it empty (an add and a delete) now drops it at Finish
  (`Workspace.dropEmptyNewRels`), so such a plan writes nothing; this
  also applies to comments added and deleted on a sheet without
  relationships.
- **Empty tableParts.** closedxml writes `<x:tableParts count="0" />`
  on sheets without tables; a delete of the sheet's last table puts
  back the element as it was before the plan (`Sheet.BaseElement`), so
  an add and a delete there write nothing.
- **Verified.** TestTableAdd (exact part, tableParts, override,
  changed), TestTableAddOptions, TestTableAddRefusals,
  TestTableAddRules, TestTableAddSendBack, TestTableDelete,
  TestTableDeleteRefusals, TestTableAddDeleteNoOp, TestLawsTables (the
  five laws with the table's own untargeted rule: laws.Suite allows one
  changed part), TestScalingTables (add over every row, delete whose
  reference scan reads every formula and name: bytes and allocations
  linear), kernel tests, FuzzParsePlan seeds, TestTableLibreOffice
  (LibreOffice keeps a new table's range). Corpus (1,488 workbooks, 43
  without a readable summary): 318 tables, 149 workbooks send all
  theirs back as one no-op plan; of up to two deleted per workbook 86
  read back absent and, added back, as they were (15 without their
  style: the style gap; 1 headerless table back with `Column1..n`
  instead of LibreOffice's localized `Spalte1..n`), 104 refused for a
  reference. A table with a header row over the used range of the
  first worksheet whose first row has a cell: 251 added (each read
  back, untargeted parts unchanged, add+delete writing nothing), 340
  refused on header cells (165 numbers, 118 empty, 34 formulas, 17
  repeats, 6 other), 128 over a table, 88 a pivot table, 86 merged
  cells, 44 the sheet's filter, 12 array formulas, 6 data tables, 13
  Strict; 227 one-row and 250 empty ranges not tried. LibreOffice
  converted 6 sampled outputs and kept each table's range. Not
  verified in Excel.

### Verification

The corpus is `XLSX_CORPUS` (gitignored), fetched at pinned commits by
`eval/corpus/fetch-xlsx.sh` with its manifest of source and licence
(`eval/corpus/xlsx-sources.tsv`); EPPlus samples are excluded
(non-commercial licence). Excel is the only check for "opens without
repair": `make excel-smoke` (`tools/excel-smoke`) opens a source and its
outputs, judged relative to the source; it force-quits Excel and the
maintainer approves every run. `make conformance` gains xlsx outputs
(the Open XML SDK validator already opens .xlsx). An independent naive
reader under `eval/` is compared with `xlsx read` over the corpus.
LibreOffice headless is at most a second opinion on recalculation,
never a gate.

### Phases

- **P0 groundwork, no behaviour:** the contract draft, this section,
  archtest and Makefile, the `cmd/xlsx` skeleton, sml schema tables,
  ctypes, the corpus script, excel-smoke and the E1 to E8 fixtures.
- **P1, four parallel tracks:** read (`internal/xlsx/{a1,model,sheet,read}`),
  formula, engine (splice and the opc, plan and archtest changes) and
  integrity (the full streaming check).
- **P2 write core:** workspace, overlay, op table with every v1 op
  pending, apply on `plan.Begin`/`FinishSealed`, the recalculation
  policy and the scoped gate; `cell.set`, `range.set`, `range.clear`,
  `text.replace` and `create`.
- **P3 op families in parallel:** structure, sheets, format, names.
- **P4 hardening:** memory, the full corpus sweep, an excel-smoke
  campaign, the Pi extension and bench tasks.
- **v1.1:** sheet delete, move and duplicate; tables; comments;
  hyperlinks; dynamic arrays; display text.

From P2 on every phase is also green on `make conformance` and
excel-smoke.

### Excel experiments (E1 to E13)

Fixtures: `testdata/xlsx/experiments`, written by its Go generator; its
README says what to look for in each. Results are recorded here, with
the Excel version, before the code that relies on them merges.

**First run, 2026-11-14: LibreOffice 26.2.4.2 headless (CSV): Excel
unconfirmed.** Excel is not installed on the maintainer's machine, so
the owner chose LibreOffice for now: each fixture was converted headless
to CSV. A headless conversion shows no dialogs, so every repair-prompt
question (E1 to E5, E8) stays open until Excel is available. The
E1 fixtures hold no cached results, and LibreOffice computes formulas
only then: its xlsx import (`recalcFormulaCells` in
sc/source/filter/oox/workbookfragment.cxx) hard-recalculates when the
file has no calculated formula results or the user's setting says
always, and otherwise keeps the cached values, ignoring
`fullCalcOnLoad` (LibreOffice bug 144819). E9 shows it: an edited input
with stale cached dependents loads with the stale values, flag or not.
So LibreOffice at default settings, like pandas and calamine, shows a
stale value until Excel saves the file. The design does not change: E6
confirms writing `_xlfn.`, and E7 supports refusing spill functions in
v1.

**Second run, 2026-11-14 (E9 to E13): LibreOffice 26.2.4.2 headless
(CSV, and a round trip to xlsx): Excel unconfirmed.**

| # | Question | Fixture | Result |
| --- | --- | --- | --- |
| E1 | Does a formula cell with no `<v>` open cleanly, and is it computed, with and without `fullCalcOnLoad`? | `e1-*` | LibreOffice 26.2.4.2 headless (CSV): Excel unconfirmed. Both variants load; A3 shows 5. Repair prompt and Excel's recalculation open |
| E2 | Does a calcChain entry naming a non-formula cell prompt a repair, and does a workbook with the calcChain removed open cleanly? | `e2-*` | LibreOffice 26.2.4.2 headless (CSV): Excel unconfirmed. Stale and removed both load; A3 shows 5. Repair prompt open |
| E3 | Do `inlineStr` cells open cleanly and survive a save? | `e3-*` | LibreOffice 26.2.4.2 headless (CSV): Excel unconfirmed. Shared, Inline, `  padded  ` (spaces kept), the tab, and `_x0041_` shown literally. Repair prompt and save open |
| E4 | Does a shared-strings `count` lower than the real count prompt a repair? | `e4-*` | LibreOffice 26.2.4.2 headless (CSV): Excel unconfirmed. one, two, three all shown. Repair prompt open |
| E5 | What does Excel do with a shared-formula child whose master is missing? | `e5-*` | LibreOffice 26.2.4.2 headless (CSV): Excel unconfirmed. Loads; the orphaned child B2 is empty (its stored 6 is dropped); A1 2, B1 4, A2 3. Repair prompt open |
| E6 | Is a newer function written without `_xlfn.` computed or shown as `#NAME?`? | `e6-*` | LibreOffice 26.2.4.2 headless (CSV): Excel unconfirmed. A3 `CONCAT` and A4 `TEXTJOIN` without `_xlfn.` give `#NAME?`; A5 `_xlfn.CONCAT` gives `abcd`: write the prefix |
| E7 | What does a spill function written as a plain formula (no array, no metadata) show? | `e7-*` | LibreOffice 26.2.4.2 headless (CSV): Excel unconfirmed. A1 `_xlfn.SEQUENCE(3)` shows 1, no spill; C1 `SEQUENCE(3)` gives `#NAME?`: supports refusing spill functions in v1 |
| E8 | Does the blank template `create` will use open cleanly? | `e8-*` | LibreOffice 26.2.4.2 headless (CSV): Excel unconfirmed. Loads cleanly. Repair prompt open |
| E9 | After an input changes, does the reader show the stale cached dependents or recompute them, with and without `fullCalcOnLoad`? | `e9-*` | LibreOffice 26.2.4.2 headless: Excel unconfirmed. Both variants show A1 7 but A3 5 and A4 50, the stale cached values: `fullCalcOnLoad` is ignored |
| E10 | Does a table whose `tableColumn` name differs from its header cell prompt a repair? | `e10-*` | LibreOffice 26.2.4.2 headless: Excel unconfirmed. Both load with the cells as written; the round trip drops the table part in both, so LibreOffice says nothing here. Repair prompt open |
| E11 | Do empty containers (`mergeCells`, `hyperlinks`, `conditionalFormatting` with an empty `sqref`, `dataValidations`, `definedNames`, `tableParts`) prompt a repair? | `e11-*` | LibreOffice 26.2.4.2 headless: Excel unconfirmed. All six load; the round trip writes none of them. Repair prompt open |
| E12 | Does a row whose `spans` understates its cells lose cells? | `e12-*` | LibreOffice 26.2.4.2 headless: Excel unconfirmed. All five cells shown |
| E13 | What happens to a `Print_Area` name holding `Sheet1!#REF!`? | `e13-*` | LibreOffice 26.2.4.2 headless: Excel unconfirmed. Loads; the round trip keeps the name, lowercased to `sheet1!#ref!`. Repair prompt open |


## create: tables, lists, images and read's markup (2026-11-14)

- `build.Blocks` is document HTML as paragraphs and tables (cells hold
  paragraphs, lists and nested tables); `build.Paragraphs`, which the
  operations use, still refuses table structure and images.
- Tables (`build.PlaceTable`): HTML's table grid (each cell at the first
  free column of its row, a rowspan covering the columns below) written as
  table.insert writes a table (NewTable's grid of 2400-twip columns and
  automatic width; a plain grid is byte-identical): colspan as
  `w:gridSpan`, rowspan as a `w:vMerge` restart over continuation cells
  (which carry the cell's style and an empty paragraph), a short row as
  `w:gridAfter`, at most 63 grid columns (Word's). The skeleton is parsed
  whole: CT_Tbl and CT_Row content is not tabulated for one-at-a-time
  placement. The style read writes (view's tableCSS) is stored by its
  inverse (`build/table_css.go`); row properties are ordered by
  `build.RowPropertyOrder` (CT_TrPrBase is a choice; the table ops keep
  the same list in `ops/table_props.go`, to be shared). A cell, the body
  or a section that would end in a table ends with an empty paragraph.
- Lists: `build.NewListIn` reads the numbering part once per lowering;
  before, each list rescanned every definition (create was quadratic in
  lists: 38.7 s at 2,000 lists, now 1.26 s).
- Images: `<img src="data:image/png|jpeg|gif;base64,...">`, size in CSS
  pixels (9525 EMU, read's unit), the image's own (`image/*`
  DecodeConfig, 96 dpi) when not given, aspect kept from one side. One
  media part per distinct image (`Workspace.AddPartFrom`, related from
  the part that shows it; `RelateFrom` for another part), drawing ids
  counted across the document. read's `src="assets/iN.png"` is refused at
  `html<img>` pointing at `read --kind assets`; there is no `--assets`
  flag (decided 2026-11-14).
- read's markup: `<section>` attributes are accepted on `<section>` and
  ignored, so `create(read(doc))` keeps the new document's page, not the
  source's (the plan's decision: derived). A PAGE or NUMPAGES placeholder
  is a new field, an equation's data-ref is dropped, any other
  placeholder is refused at `html`.
- Laws (`internal/docx/create/laws_test.go`): read(create(html)) shows
  each family as written, and read's markup sent back to create reads the
  same, paragraph addresses aside. Scaling: `TestScaling` in
  internal/docx/create (tables, lists, images), in `make scaling`.

## Footnotes: `<footnote>` in create and the operations (2026-12-14)

- One writer, `build.Footnotes` (`internal/docx/build/notes.go`), for
  create and the operations: `build.Options.Footnote` is its `Add`; nil
  (headers, footers, table.insert cells, a note's own content) refuses
  at `<field><footnote>`. The html parser already produced
  `html.AtomNote`; it now carries `Body`, the note's inline atoms (a
  block element inside a `<footnote>` is a parse refusal).
- A note is one paragraph: Word's note mark run (`w:footnoteRef`, in the
  reference style), a space run, then the content built by `Inline` into
  the note paragraph with the notes part's own link relationships
  (`build.Linker`). Several-paragraph notes are out of scope.
- Styles are found by `w:name` ("footnote text", "footnote reference"),
  then by the English ids: Word localizes style ids (German corpus files
  have `Funotentext`, `Funotenzeichen`). Without a reference style the
  reference is superscript (`w:vertAlign`). create adds the template's
  two styles with the first note; operations never add styles.
- The part: `/word/footnotes.xml` beside the main document, added with
  its relationship and content type (`ctypes.RelFootnotes`,
  `CTWordprocessingmlFootnotes`) and Word's separator (-1) and
  continuation separator (0), which settings' `w:footnotePr` names when
  the settings part has no footnotePr (101 of the 113 Word-written
  corpus files with footnotes have exactly this shape). A footnotes part
  at another name is refused: the view shows only `/word/footnotes.xml`
  (pre-existing).
- Ids: the next note id is one more than the highest in the part (at
  least 1); paragraph ids come from `Workspace.PackageParaIDs`, free
  across every part, as the view needs (`checkParagraphIDsAcrossParts`).
- Track mode: the reference run is one of the operation's inserted
  groups (`Rev.Insert`/`InsertPlaced`, so it shares the w:ins of the text
  around it), and the note's mark and content are the author's insertion
  in the notes part (one w:ins). Direct mode accepts both, as for every
  other insertion. Revision ids in the notes part come from the
  package's one sequence (hunt 4 finding 1; before, per part).
- text.insert gains `html` (one of `with` and `html`): text, `<br>`, tabs
  and `<footnote>` only, the text taking `with`'s run properties
  (`typingRPr`). Formatting and links stay out of text.insert (refused at
  the field and `<field><a>`): open question for the owner.
- Schema: `gen_schema.go` now marks the only element of a repeated
  sequence as repeated (CT_Footnotes/footnote, CT_Endnotes/endnote,
  CT_Headers/header, CT_Divs/div, sml CT_FunctionGroups/functionGroup);
  before, placing a second w:footnote was refused.
- Laws (`internal/docx/apply/footnote_test.go`): read after write shows
  the note and its paragraph is addressable; untargeted parts and units
  are byte-identical (`laws.Kept` on the document and notes parts);
  refusals write nothing; a failing later op leaves the file unchanged;
  [a, b] equals [a] then [b]; the change-mode law per operation (the
  law's acceptAuthored settles the notes part too).

## Footnotes: read's notes markup back into create (2026-12-14)

- read shows a footnote as `<sup data-note="footnote" data-note-id="N"
  data-ref>` where it stands and its content in `<aside
  data-notes="footnote">`, one `<div data-note-body data-note-id>` per
  note (`view/emit.go noteRef`, `view/surface.go`). create now takes
  that markup: the HTML front end parses `<aside>` only when its caller
  asks (`htmlx.Options.Aside`, shared engine; docx document HTML sets it,
  so pptx, vsdx and the docx operations still refuse `<aside>` with
  `unsupported HTML element <aside>`, unchanged). In document HTML the
  docx lowering turns the `<sup>` into an `html.AtomNote` with `NoteID`
  and the aside into notes events, which `html.ParseDocumentNotes`
  takes out of the sections (`html.Note`: kind, id, blocks).
- One writer: `build.Notes.AddParagraphs` (now `AddBlocks`) is `Add` with the note's
  paragraphs as read shows them, one or more: each paragraph's
  `build.Properties` of its attributes (style or none, paragraph CSS)
  instead of the note text style, the mark opening the first, and no
  space after the mark (read shows the note's own text after it). A
  single-paragraph `Add` (the `<footnote>` element) writes what it
  wrote before.
  `build.Options.ReadNote` writes the note a reference names; create's
  `readNotes` (`create/notes.go`) checks the notes first (paragraphs
  only, no table; the first opening with its `note-mark` placeholder,
  the others holding none; each a style of the template or the note
  text style) and refuses a reference with no note, a
  second reference, and a note with no reference.
- New notes take the next free id, so notes are renumbered in reference
  order. Round trip (`TestCreateReadNotesRoundTrip`,
  `TestCreateReadNotesCorpus`): read, create, read reads the same but for
  addresses, note ids (and the aside's order, which follows them) and the
  section's page. Corpus (DOCX_CORPUS, 1531 files): 48 with notes, 5
  equal, 1 with equal notes and a pre-existing body difference
  (`knownBodyDifferences`), 42 refused at a path into the HTML (the
  largest groups: localized note styles 9, other localized styles 7,
  endnotes 8, several-paragraph notes 6).
  Notes of several paragraphs since: 8 equal; of the 8 documents refused
  only for that before, 1 is equal, 3 are refused for a table in a note
  and 4 for a paragraph style a new document does not have.
- Tables in notes (2026-12-15): `build.Notes.AddBlocks` (was
  `AddParagraphs`) takes `NoteBlock`s, a paragraph or a table; a table
  is built by `PlaceTable`, the body's table writer, in the note element
  before the next paragraph's skeleton (or at its end), its cell
  paragraphs by `Notes.cellParagraph`: a paragraph id from the shared
  allocator, `Properties`, and `Inline` with the notes part's links,
  the content checked as a note paragraph's (`checkNoteBody`; a list is
  refused). The first block must be a paragraph (it holds the mark), so
  create refuses a note opening with a table by name (`html<aside>`,
  "has a table before its first paragraph"); `AddBlocks` refuses it too,
  and refuses a table when the writer tracks (no operation writes one).
  create's `noteTable` checks cell paragraphs as the note's own (style,
  placeholders). Notes without a table are written byte for byte as
  before (the 8 corpus documents created before: identical output).
  Text operations and `paragraph.format` take a note cell paragraph's
  id; `paragraph.replace`/`insert`/`delete` take no note paragraph at
  all (pre-existing). Corpus: 9 equal (was 8): tdf141172 (an endnote
  table after the mark paragraph) round-trips; tdf146346 and tdf66496
  hold the mark in a table cell and are refused by name.

## Endnotes: `<endnote>` beside `<footnote>` (2026-12-14)

- One writer for both kinds: `build.Notes` (`internal/docx/build/notes.go`)
  with `build.NoteKind` (`FootnoteKind`, `EndnoteKind`), which names
  everything that differs: the element (`w:footnote`/`w:endnote`, its
  `Ref` mark and `Reference`), the part (`/word/footnotes.xml`,
  `/word/endnotes.xml`), its relationship and content type from ctypes
  (`RelEndnotes`, `CTWordprocessingmlEndnotes`, already extracted from
  Office files), the settings' `w:footnotePr`/`w:endnotePr`, and the
  styles' names and English ids ("endnote text"/`EndnoteText`, "endnote
  reference"/`EndnoteReference`, found by name first, so localized ids
  work). `build.Options.Note(kind, body)` replaces `Footnote(body)`;
  `ReadNote` takes the reference's kind. Each kind's part is set up on
  its first note; both share one paragraph id allocator
  (`Workspace.PackageParaIDs` scans the package once), so a document
  with both kinds gets unique paragraph ids. `Workspace.NotesPart(rel)`
  replaces `FootnotesPart`.
- Word's shape, from the corpus's Word-written documents with an
  endnotes part (454): 422 parts open with the separator (id -1) and
  continuation separator (id 0) exactly as the footnotes part does, and
  391 settings parts have exactly `<w:endnotePr><w:endnote w:id="-1"/>
  <w:endnote w:id="0"/></w:endnotePr>`; the new part's separator
  paragraphs use the same spacing as the footnotes' (240 of the
  separator paragraphs). The template's two endnote styles have the
  footnote styles' properties (the commonest Word-written EndnoteText
  and EndnoteReference); create adds them with the first endnote.
- Refusals are the footnote ones for either kind, at the note's element
  (`<field><endnote>`): a header, footer, note, comment or text box
  paragraph, header.set/footer.set and table.insert cells; a note inside
  a note of either kind is refused at the inner note's element (a
  footnote in an endnote at `<field><footnote>`, an endnote in a
  footnote at `<field><endnote>`). `html<endnote>` is no longer a
  refusal of endnotes themselves.
- create round-trips read's `<aside data-notes="endnote">` like the
  footnotes one (notes keyed by kind and id; `EndnoteText` is an allowed
  note paragraph style). Corpus (`TestCreateReadNotesCorpus`): of the 8
  files refused at `html<endnote>` before, 1 round-trips with a listed
  note difference (`knownNoteDifferences`: the source's EndnoteText has
  a colour the template's has not, and read shows note formatting
  against the style definition; the same markup as footnotes reads back
  the same way, so it is pre-existing), 7 refuse for other listed
  reasons (a note or body class naming no style of a new document 3,
  several-paragraph notes 2, comment markers 1, a placeholder in a note
  1). Totals: 48 with notes, 5 equal, 1 known body difference, 1 known
  note difference, 41 refused.
- Laws (`internal/docx/apply/notes_test.go`, every footnote law now runs
  for both kinds): new part (content type, relationship, separators,
  settings), existing part (next id, localized styles, other parts
  byte-identical, `laws.Kept`), refusals write nothing, atomicity,
  sequencing (two of a kind and one of each), the change-mode law per
  operation and kind on the fixtures and law inputs, and
  `TestNoteSettings` (settings gain each kind's properties once, after
  the other's). `TestNoteCorpus` (DOCX_CORPUS) inserts each kind with
  text.insert in track mode into every corpus document: 1505 of 1505
  with a body paragraph commit through the gate and read back (483 into
  an existing endnotes part, 488 footnotes). LibreOffice (headless PDF)
  shows a created document's endnotes after the last body paragraph and
  its footnote at the page foot; Word was not run.

## Note paragraphs: paragraph.format, settling all, changed (2026-12-15)

- paragraph.format resolves its `at` as the text ops do after the body
  (`Env.textParagraph`), but takes only a paragraph inside a w:footnote
  or w:endnote (`formatParagraphTarget`); a header, footer or comment
  paragraph keeps the body lookup's `not_found` (open question: headers
  and footers could take it the same way). The format change and its
  w:pPrChange are written in the notes part through the same Reviser,
  so direct mode is track mode accepted, as in the body. Before, every
  note paragraph was `not_found`.
- revision.accept and revision.reject with `all` (and `all` with
  `author`) settle the notes parts after the body, headers and footers:
  the parts `Workspace.NotesPart` names for the footnotes and endnotes
  relationships, one `revise.Settle` run each, without the join hook
  (as headers and footers). Word's Accept All and Reject All cover
  notes; before, a tracked edit in a note (text.insert, text.replace,
  a new `<footnote>`'s content) could not be settled at all. Joins stay
  inside a note: `ParagraphJoinTarget` takes only the next sibling.
  A paragraph list stays body
  only; `revision.convert_to_formatting` all still leaves the notes; a
  note revision is addressed by `revision:n` like any other (hunt 4
  finding 1: `read --kind revisions` lists the notes parts' revisions
  with their `part`, ids are unique across the package, and an id an
  input repeats is refused as `unreadable_target`).
  Rejecting a tracked `<footnote>` leaves its note with an empty
  paragraph and no reference (Word removes the note): open question.
- changed: the markup records each block of a note body as a
  `RegionNote` region (`view/surface.go`), so `AffectedMarkup` reports a
  note paragraph as the block holding it in its note (the paragraph,
  or its list or table), as a body paragraph, not the whole
  `<aside data-notes>`.
- Laws (`internal/docx/apply/notes_ops_test.go`): paragraph.format's
  value laws on all five paragraphs of the two-note fixture and its
  change-mode law on each; settling all on a document whose only
  revisions are in one footnote paragraph: change-mode law, idempotence,
  only that paragraph of the footnotes part changes, atomicity,
  sequencing. Corpus (`TestNoteOpsCorpus`, DOCX_CORPUS=corpus/lo): 500
  documents with a notes part, 108 with addressed note paragraphs (482
  paragraphs; a note paragraph without a stored w14:paraId has no
  address): paragraph.format centred every one in both modes on all
  108; a tracked text.insert in every note paragraph committed on all
  108, then accept all and reject all (216 runs) left no revision in
  the notes and read back as settling the input (accept: plus the
  insertions, a deleted mark joining paragraphs carrying them along).

## Header and footer paragraphs in the paragraph operations (2026-12-15)

- One resolver, `Env.storyParagraph` (`ops/span_story.go`), serves
  every paragraph address: the body first (`Env.paragraph`), then the
  stored `w14:paraId` across the other stories (`~n` counting, an alias
  resolving to its id). Each operation names the stories it takes:
  the text and bookmark operations all (`textParagraph`),
  paragraph.format headers, footers and notes, paragraph.replace,
  paragraph.insert and paragraph.delete headers and footers. A
  paragraph of a story the operation does not take is
  `operation_failed` naming it (it was `not_found`, as if read had
  not shown the id). The note-only `formatParagraphTarget` is gone.
- paragraph.replace and paragraph.insert write a link as a
  relationship of the paragraph's own part (`storyLink`); a
  `<footnote>` there is refused as before (`noteWriter`).
- paragraph.insert into a header or footer stores the new paragraph's
  id: `Workspace.ParaIDs` on a part other than the main document
  reserves the ids of every story and the main document's resolved ids,
  so the new id shadows nothing and nothing shadows it. It is not bound
  in the body registry; a later operation (its alias included) finds it
  by the stored id.
- paragraph.delete groups its targets by part, the body first, then
  the others by name; each part is one `Reviser.DeleteParagraphs` over
  its story root (`topLevel` against that root). The join hook moves an
  address only in the body (`Workspace.JoinParagraphs` tracks the body's
  resolved ids); in a header or footer the settled join carries the
  stored ids, as `revision.accept` settles a header, so direct mode is
  track mode with its revisions accepted. Deleting a story's last
  paragraph takes the previous mark, and the only paragraph is left
  empty, as in the body.

## paragraph.replace identity in track mode (2026-12-15)

- Direct mode deletes and rebuilds the paragraph's content and the save
  finds the bytes unchanged; track mode wrapped the same content in the
  author's w:del and w:ins, so read's own markup sent back became a full
  delete and reinsert. Now a track-mode replace first makes the
  replacement directly on a private copy of the paragraph
  (`ReplaceParagraph.unchanged`: the paragraph's bytes inside a copy of
  its part's root start tag, `core.Private`, a direct `revise.Reviser`,
  links only to relationships the part already has, notes refused) and
  writes nothing when that gives the paragraph's own bytes back. Track
  mode is thus a no-op exactly where direct mode is; any refusal or
  failure on the copy falls through to the real run, which refuses or
  writes as before. Direct mode's own round-trip writes (paragraph CSS a
  style gave written as direct properties, some placeholders) are
  unchanged and still turn into full revisions in track mode.

## changed: a cell paragraph's own block, stored ids left out (2026-12-15)

- A rendered table block carries the blocks of its cells, and of nested
  tables in turn (`view.Block.Inner`, spans relative to the table,
  recorded by `renderTable`, kept through `groupLists` and the body
  render). `AffectedMarkup` reports a body paragraph as the smallest
  block that lists it (`blockIndex`): the paragraph itself, or the list
  it is an item of, in a cell too; never the whole table, which a
  table-heavy document repeated once per changed cell paragraph (1.15
  MB of changed on fdo78420 against 95 KB of read markup). A note's
  table cells are regions of their own the same way (`RegionNote`), and
  `storyRegions` finds the smallest region holding the paragraph; a
  header's or footer's blocks are regions too (`RegionStory`,
  2026-12-23), so its paragraph is its own block and no longer the whole
  header or footer, which a plan that changed n paragraphs of one header
  wrote n times.
- `paragraphChanges` hashes a paragraph without its stored paraId
  (`paragraphSum`, `StartTagWithout`): the id repair every save writes
  (contract section 6) no longer lists every repaired paragraph in
  changed. The address keys the comparison, so a paragraph whose id
  changed is still another paragraph.

## Body-only operations and story addresses (2026-12-15)

- read shows header, footer and note paragraphs by their stored
  w14:paraId, and the text and bookmark operations take them
  (`Env.textParagraph`). table.insert, list.set, section.set_boundary,
  comment.add, equation.replace and equation.delete resolve through
  `Env.bodyParagraph`: the body first, then the other stories, and a
  paragraph found there is `operation_failed` at `at` naming its part
  (`word/footer1.xml`), no longer `not_found`; an id no story holds stays
  `not_found`. Found by a corpus sweep (LibreOffice corpus, 1531 files):
  table.insert at the first address read shows was `not_found` on 62
  documents (A019_min.docx, Cool15788_symbolContentControl.docx: a
  footer's or header's paragraph). text.insert at every one of the
  19,471 addresses read shows was already accepted
  (`TestReadAddressesTaken`, DOCX_CORPUS).
- paragraph.insert, paragraph.replace, paragraph.delete and
  paragraph.format take header and footer paragraphs through
  `Env.storyParagraph` (above), which words its refusal by story kind
  ("a footer"). `bodyParagraph` sits on the same resolver
  (`textParagraph`, every story) and keeps its own refusal, which
  names the part (`word/footer1.xml`), as its tests assert.

## One program (2026-12-15)

Owner decisions: one executable, `documentdriver <format> <command>`, with
no links or copies named after the formats and nothing read from
`argv[0]`; the format may be left out and is then recognised; `create`
names its format, never taken from `-o`; a usable package whose format
cannot be stated is `usage`, "name the format"; recognition uses only
content types in the generated table; `"format"` in every result and
errors object. There is no startup gate.

- **Layout.** `cmd/documentdriver` is the one main. Each format's commands
  are `internal/<format>/cli`, whose `App(version)` returns a `cli.App`;
  `cli.Program` dispatches. A format's name as the first argument names
  it; a command's name leaves it out, and the document must follow
  (the flag grammar belongs to the format, so nothing later can be found
  without knowing it).
- **Recognition** (`opc.Recognise`) is a table lookup on a fact the
  package states: the content type of its one main part, through
  `ctypes.FormatOf`, whose table `ctypesgen` derives from the
  Office-authored samples. It never looks at the file's name, part names
  or a root element, and has no fallback. `opc.MainPart` is the one
  resolver of the main part: recognition and the four openers call it.
  `TestEveryRowOpens` holds the table and the openers together. Variants
  with no sample yet (`.docm`, `.dotx`, `.pptm`, `.ppsx`, `.vstx` and
  others) are refused with the format left out, until `ctypesgen -extract`
  has a sample.
- **Stricter than a named format**, by design: with the format left out,
  a file with no usable main part is refused in every command, also by
  `docx validate` and `docx xml`, which read what they can of it when it
  is named; and an Office and a Visio main relationship in one package
  are two, where a named format counts only its own.
- **Where the format shows.** `cli.Parsed.WriteResult` puts `"format"`
  first in every JSON result and `cli.WriteErrors` in the errors object
  once a format is established. Help, XML and SVG output have none.
- **Equivalence** (`tools/singlebinary`, with the old binaries built at
  9f573f26): 21,850 command lines over the fixtures, 660 corpus
  documents, the docx write baseline's 3,809 plans in both modes,
  `eval/plans`, and every help topic and usage error the tables give.
  Exit codes and all 4,599 output files are identical. stdout and stderr
  differ in nine listed kinds and nothing else: the `format` key (compact
  19,913, `--pretty` 984), command spellings (1,079 in 758 cases), usage
  messages that name the command (505) or say the format has no such
  command (46), the detail naming what another format's package states it
  is (30), `--version` (4), and three lines of field help that lost a
  format's name. With the format left out, every command whose document
  states a known format gave the named form's bytes; the rest were
  refused before a format was established, each counted by reason.
  Run again on 2026-12-16 after the docx cleanup (old binaries at
  bbc292a7, the conformance gate's docx plans in place of the write
  baseline): 12,538 command lines, all exit codes and 1,250 output files
  identical, the same nine kinds of difference and no other.
  The tool stays for one release and is then removed.
- **Cost.** Plain build 30.96 MB, against 13.05, 18.00, 11.63 and
  18.93 MB (61.6 MB) for docx, pptx, xlsx and vsdx. Bytes allocated in
  package inits (`GODEBUG=inittrace=1`, deterministic): 1.49 MB, against
  0.88, 0.53, 1.10 and 0.45 MB. Peak RSS of the memgate cases, old vsdx
  against the new program, 20 interleaved runs each on a 20,000-shape
  page, median: read 159.1 and 159.2 MB, `--detail full` 225.4 and
  235.6 MB, find 46.4 and 50.9 MB. memgate's ceilings are unchanged and
  hold; its largest `--detail full` peak was 266.2 MB in one run, under
  the ceiling of 275.9 MB by 3.5%, where the old binary's was 233.5 MB.
  Startup wall time is not recorded: it needs an idle machine.

## pptx create (2026-12-22; Rust only, the contract section is proposed)

The owner asked for new decks. `crates/pptx_create` builds a template in
code and applies the plan to it through `pptx_apply`, as vsdx create does;
the Go program does not have the command.

- **No slides in the template.** A plan's `slide.add` operations make
  exactly the slides wanted, with addresses from `slide1`. A first slide
  made for the agent would have to be found, filled or deleted. Without a
  plan there is one title slide, because a deck is opened to be seen.
- **The template is our own**: about twenty small parts, boxes computed
  from the slide's width, reviewed as files in
  `testdata/pptx/create/blank` (PROVENANCE.md there). Text boxes of the
  master have no insets, so text, the bar at the top and shapes placed at
  the margin line up. Titles sit at the bottom of a box for two lines, so
  the distance to the content is the same for one line and for two.
- **Options, not plan fields.** The size and the theme can be chosen only
  when the deck is made, and a plan is the same thing for create and
  apply; so `--size`, `--accents` and `--fonts` are flags, which the SDKs
  get as typed options. The dark and light colours of text and background
  are not options: contrast stays ours to keep. No text of a layout has an
  accent colour or stands on one, so any accent is safe.
- **`help create` is the guide**: the layouts with their placeholders, the
  boxes to place shapes in, and a whole plan. Tests hold all three to what
  `read` shows of a created deck.
- **Checked** by `tools/conformance/ooxml-conformance.py --pptx-create`
  (schemas, package rules, Open XML SDK: no error allowed) and by looking
  at LibreOffice's pictures. PowerPoint has not opened a created deck yet.
- **Known gaps**, each an operation and not part of create: no operation
  makes a table or a chart, none fills a picture placeholder, and
  `slide.add` makes no slide number.

## pptx find (2026-12-23)

Agents kept calling `pptx find`; the contract section is in section 8.

- **What replace searches.** `text.Find` searches the same text as
  `text.replace` (`searched` builds it for both), and `not_replaceable`
  comes from the test that refuses a match there (`seg.refused`), so the
  two cannot disagree. The law in `internal/pptx/laws/find_test.go` holds
  it: a match without `not_replaceable` can be replaced at its address and
  is then found with the new text; one with it is refused.
- **One entry a text**, as vsdx has one a shape, not one an occurrence: an
  entry shows the whole text, so entries for each occurrence would make the
  output quadratic. `text.replace` refuses a `select` when any of its
  matches touches a field, so one mark for the text says exactly that.
- **Speaker notes** are found at the slide's address and marked
  `speaker_notes`: only `slide.set_speaker_notes` writes them.
- **Not searched**: names, alternative text, charts, SmartArt, layouts and
  masters. `read` shows none of them as text a plan can change in place.

## Aliases of spelling (all formats)

A name that agents write for something there is, with one certain meaning,
is taken without a word: `cli::Alias` rows in `crates/<format>_ops/src/aliases.rs`
(`ALIASES`), one per operation, field, value, flag or command. The shared
plan decoder and command grammar replace each by the standard name before
anything else reads it, so results, errors and paths know the standard name
only. A field row has a scope, the operation or the object it is in
(`line`); a flag row its command, and it may give the flag's value
(`--plain` is `format=text`). Without rows, any name may be written in other
case or with `-` for `_`. Two spellings of one field together are
invalid_plan. `help aliases` lists the rows from the tables; no other page
shows one. `crates/documentdriver/tests/aliases.rs` compares every row and
every spelling with its standard form, so a row needs no test of its own.
A form that needs code, another shape or another address grammar is no
alias.

An operation that people look for and a format does not have (`text.delete`)
is a row of the format's `NO_OPS` (`cli::NoOp`): `help` and the plan decoder
answer it with the operations that do the work. It is no alias, because each
of them means something else as well. A plan that is a list alone is the plan
with those `ops`.

The topics `plans`, `addresses`, `values`, `results`, `errors` and `aliases`
are written once, in `crates/cli/src/topics.rs`; a format's own topic of the
same name (xlsx `values`) follows the shared text. The codes in `help errors`
are `cli::ERROR_CODES`, which the SDKs' types are generated from too.

## Names near a wrong one (all formats)

An unknown operation, field, flag, command or help topic gets up to five
`suggestions`, by default three (`crates/cli/src/near.rs`, `suggest.rs`).
Names are compared word by word: a word ends at a dot, a line, a blank or
before a capital, and loses the s of a plural. A word is the same as another
(1000), its synonym or spelt almost the same (750), or one that may stand for
it (500, such as add and set); a longer word that holds a word of a name
counts for the part it holds. Words weigh more the fewer names have them, so
`comment` says little about which comment operation was meant and `reply` says
nearly all. A name's score is the weight that both names share over the
weight of both; what it covers is the share of the name asked for. For a name
of one word, every name that covers at least 85% of the best is given, when
the best covers half. For longer names the best must score 300, and those
within 85% of it are given, or within 70% when they cover as much. A name
that is all of what follows the first noun comes first (`table.insert_row` is
`row.insert`). The numbers and the synonyms were set by hand on the names
agents wrote in the trials (`eval/surfaces/usage-errors.md`); the test
`names_agents_wrote` holds the first suggestion for each. A synonym only
chooses what is suggested: no name is taken for another. The hidden option
`--suggestions N`, before the format, sets how many there are (0 to 5) for
the trials.

## Separate programs beside the one (2026-12-24)

A release has `docx`, `pptx`, `xlsx` and `vsdx` as programs of their own,
beside `documentdriver`, as plain downloads. The Python and npm packages
carry `documentdriver` alone: most of the short names are taken there, and
through an SDK the programs do the same.

- **One source.** A program of one format is the crate `documentdriver`
  built with `--no-default-features --features single,docx`. A format's
  feature puts it in the program; `single` names the program after it, in
  one place (`cli::spell`, `Program::run` and `--version`). Without
  `single`, `--features docx` is a `documentdriver` that holds Word only,
  with its usual command lines. Nothing is read from `argv[0]`.
- **The leading format name is taken** (`docx docx read f`), so a caller
  can swap one program for the other. Another format's name is an unknown
  command, and another format's document is what it is when the format is
  named: `invalid_document`.
- **Check.** `tools/rust-check.sh single` replays each format's recorded
  cases on its program (`parity --single`): exit codes and files are the
  same bytes, and streams differ in the spelling of command lines only.
- **Size** (macOS arm64, MB, gzip in brackets): docx 11.6 (4.3), pptx 8.0
  (3.0), xlsx 8.7 (3.2), vsdx 15.3 (6.6), all four in one 32.5 (13.2).
