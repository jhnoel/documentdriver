# The agent contract (version 1)

`documentdriver` is one program for four formats, `docx`, `pptx`, `xlsx`
and `vsdx`, with one contract.
This page is the whole of what an agent may rely on; anything not
written here (whitespace, message wording, key order) may change.
Format-specific parts are marked **pptx**, **docx**, **xlsx** or
**vsdx**; "the tools" below are the program's four formats.

Where the code differs, this page is the target; `docs/plan.md` says what
is implemented.

## 1. Commands

There is one executable, `documentdriver`. A command is `documentdriver
<format> <command> …`, where `<format>` is `docx`, `pptx`, `xlsx` or
`vsdx`. For a command that takes a document, the format may be left out,
with the document as the first argument: `documentdriver read in.docx`.
The tool then takes the format from what the package states: the content
type of its one main part, found through the package relationship. It
never uses the file's extension and never guesses: a package whose main
part it cannot identify is `invalid_document`, and one whose main content
type it does not know is a `usage` error that says to name the format. A
named format is never overridden: `documentdriver docx read book.xlsx` is
`invalid_document`. `create` has no input document and always names the
format. As a format's name, on a command line and in the SDKs, `word`,
`excel`, `powerpoint` and `visio` are taken for `docx`, `xlsx`, `pptx` and
`vsdx`; results and help show the standard names only.

The formats also come as separate executables, named `docx`, `pptx`,
`xlsx` and `vsdx`. Each is `documentdriver` for one format, with the same
commands, plans, results and exit codes: `docx read in.docx` prints what
`documentdriver docx read in.docx` prints, and its help and hints show the
short command lines. The format's name may lead there too (`docx docx read
in.docx`), so a caller can use either executable with one command line.

Apart from errors found before a format is established (§2), both
forms print the same result.

```
documentdriver [<format>] read  <file> [flags]              facts about the document; never writes
documentdriver [<format>] find  <file> <query> [flags]      docx: paragraphs; pptx: shapes, table cells and speaker notes; xlsx: cells; vsdx: shapes and shape data containing text
documentdriver [<format>] apply <file> <plan.json|-> [--dry-run] [-o <out>] [--changed ids|full]
documentdriver [<format>] diff  <file> <other> [--changed ids|full]   docx: what turns one document into the other
documentdriver [<format>] validate <file> [--against <original>]  docx: every fault in the file
documentdriver <format> create (<plan.json|-> | --empty) [--dry-run] -o <out>  a new document with a plan applied, or a blank one
documentdriver docx create --html <doc.html|-> [--dry-run] -o <out>  a new document from HTML
documentdriver [<format>] xml   <file> <address>            pptx, vsdx: source bytes of one object; docx: also of a part, or the list of parts
documentdriver [<format>] render <file> ... -o <out.png>    pptx, vsdx: picture of a slide or page
documentdriver <format> help [<command>|ops|<op>|html|schema|values|fonts]...   same text as --help
documentdriver help [<format> [<topic>...]]   the formats and their commands; the same text as `<format> help`
documentdriver --version
```

`read` and `render` take the part of the document after the file as well as
by flag: `xlsx read in.xlsx Budget` is `--sheet Budget`, `Budget!A1:D10`
(and any other address with `:` or `!` but `sheet:`) is `--range`;
`pptx read in.pptx slide3` and `pptx render` are `--slide`; `vsdx read
in.vsdx page0` is `--page`, `master2` is `--master`, and `vsdx render`
takes a page. A mistake in it is reported at the flag, and giving both
it and that flag is `usage`.

Every further document a command takes (`diff`'s second file,
`validate --against`) is opened as the first one's format. Help and
hints always show the form that names the format. `help <topic>` without
a format is `usage`, naming the formats that have the topic.
`help` takes several topics and prints them in order, each as it is
alone, with an empty line between two. A topic there is none of does not
keep the others from being printed: stdout has the pages found, stderr
one errors object with a `usage` error for each topic that was not, and
the exit code is 2.
The hint for a topic that is a field of a plan names the operations that
have it, the first three and how many more. The hint for a command there is
none of names the near ones: `read` and `render` for `view`.

**xlsx** has `read`, `find`, `apply`, `create`, `help` and `--version`;
there is no `xml` or `render`. Its help topics are `ops`, `<op>` and
`values` (the cell value forms of §7a); it has no `html` topic.
**vsdx** also has `help fonts`: the fonts it embeds for
`render --renderer svg` (Carlito, Liberation Sans and Serif under the
SIL Open Font License 1.1, DejaVu Sans under the Bitstream Vera and
Arev licences) with their notices and licence texts, so they travel
with the binary; the wheel carries the same files under
`.dist-info/licenses` (`License-Expression: Apache-2.0 AND OFL-1.1 AND
Bitstream-Vera AND LicenseRef-Arev AND BSD-3-Clause`).

```
documentdriver xlsx read  <file> [<sheet|range>] [--range A] [--sheet Name] [--view cells|values|formulas] [--group] [--detail styles] [--kind workbook|comments] [--limit n]
documentdriver xlsx find  <file> <query> [--ignore-case] [--sheet Name] [--view values|formulas] [--limit n]
documentdriver xlsx apply <file> <plan.json|-> [--dry-run] [-o <out>] [--changed ids|full] [--recalc]
documentdriver xlsx create (<plan.json|-> | --empty) [--dry-run] [--recalc] -o <out>
```

**vsdx** has `read`, `find`, `xml`, `media`, `apply`, `create`, `render`,
`help` and `--version`. Its help topics are `ops`, `<op>` and `html`;
there is no `schema` or `values` topic.

```
documentdriver vsdx read   <file> [<pageN|masterN>] [--page pageN | --master masterN] [--format json|svg] [--detail sites|full] [--ids ids] [--region x,y,w,h] [--units pt|in]
documentdriver vsdx find   <file> <query> [--ignore-case] [--page pageN] [--limit n]
documentdriver vsdx xml    <file> <address>
documentdriver vsdx media  <file> <address> -o <out>
documentdriver vsdx apply  <file> <plan.json|-> [--dry-run] [-o <out>] [--changed ids|full]
documentdriver vsdx create (<plan.json|-> | --empty) [--dry-run] -o <out>
documentdriver vsdx render <file> (pageN | --page pageN) -o <out.png> [--overlay ids,sites,glue] [--ids ids] [--scale n] [--renderer auto|libreoffice|svg]
```

- Files: `.vsdx`, `.vsdm` (VBA copied through), `.vstx` and `.vstm`
  are read and edited; `.vssx` and `.vssm` (stencils) are read only:
  their masters, and `pages` is `[]`.
- `read --format svg` (with `--page` or `--master`) writes the page as a self-contained SVG document in points
  instead of JSON: the drawing view. It is drawn from the read model's
  effective values (master, style and theme inheritance; the values
  Visio last cached), the page's background pages first: every
  Geometry section of every visible object (rows MoveTo, LineTo, the
  Rel forms, ArcTo, EllipticalArcTo, Ellipse and RelCubBezTo; a
  PolylineTo, NURBSTo or spline row as a straight line to its end),
  solid and pattern fills, lines with their LinePattern and
  arrowheads, shadows, text wrapped in its text block with its
  margins, alignment and character styles, and pictures as data-URI
  images. Each object is a `<g id="page0/s5" data-kind="shape">`;
  its marks carry `data-role` (`fill`, `pattern-bg`, `pattern`,
  `line`, `arrowhead`, `text`, `picture`, `shadow`), and the root
  carries `data-base`, `data-page`, `data-units` (`pt`) and
  `data-notes` (`[{"at", "reason"}]`, read's notes and what the
  drawing left out or approximated). It uses only paths, solid
  strokes, text and images: dashes are drawn as segments, arrowheads
  as filled paths (`data-arrow` the arrow `read` shows; only
  `triangle`, `stealth` and `dot` have their own outline, every other
  built-in arrow is drawn as the triangle, with a note) and patterns as hatch lines or dots clipped to the
  shape, because common rasterisers (MuPDF, behind PyMuPDF) ignore
  `stroke-dasharray`, markers, clip paths and SVG patterns (measured
  with MuPDF 1.27.2: a `<pattern>` fill draws solid black). Text
  wrapping uses width tables of Carlito, Liberation Sans and
  Liberation Serif (metric-compatible with Calibri, Arial and Times
  New Roman), so it is approximate in a viewer with other fonts.
  `--ids` and `--region` keep objects as for JSON; `--detail` and
  `--units` with `--format svg` are `usage`. What it never draws is
  listed in `help read`.
- `render` rasterises one page with one of two renderers:
  `libreoffice`, headless LibreOffice, with pptx render's flags, and
  `svg`, the `read --format svg` drawing rasterised by the program with no
  other program (text drawn with embedded open fonts metric-compatible
  with Calibri, Arial and Times New Roman, DejaVu Sans for characters
  they lack). `--renderer auto`, the default, is `libreoffice` when it
  is installed (`DD_SOFFICE` names a file that exists, or `soffice`
  is on `PATH` or in its usual place, with a PDF rasteriser:
  `pdftoppm`, `mutool` or `gs`) and `svg` otherwise. Its result is
  `{"saved", "px", "size", "scale", "hidden", "key", "renderer",
  "notes"}`: the PNG written, its `[w, h]` in pixels, the page's
  `[w, h]` in points, the pixels per point, whether the page is
  hidden, the numbered marks of `--overlay` (`[{"n", "id"}]`), the
  renderer that drew it, and (for `svg`) what it left out
  (`[{"at", "reason"}]`; always `[]` for `libreoffice`). Either
  picture draws the values the file caches and is for checking, not
  proof of what Visio draws. `--renderer libreoffice` without
  LibreOffice is `operation_failed`, path `-o`, and nothing is
  written, as xlsx `--recalc` is at `--recalc`.
- `--page` and `--master` take an address as `read` lists it; any
  other value is `usage` at the flag, exit 2; a page address the
  drawing lacks is `not_found` at the flag. A number is never taken for
  a place in the list, here or in pptx `--slide`: the `hint` lists the
  pages, masters or slides the file has, the first 20 and how many.
  So it does, with the sheets of a workbook, for a flag that needs one of
  them where none is named, and for a sheet or range that is no address.
- `media` writes the bytes of one image to the file named by `-o`
  (required) and prints `{"base","saved","image","type","bytes","sha256","px"}`.
  `<address>` is a picture (`page0/s5`) or a media part as `read`
  shows it in `image` (`/visio/media/image1.png`); anything else is
  `not_found`. It is the only way the tool gives out image bytes:
  `read` never inlines them. It writes only `-o` (§5).

- Flags are `--name value` or `--name=value`, anywhere after the command;
  `--` ends flags. Boolean flags take no value. There are no short flags
  except `-o` (`--out`) and `-h` (`--help`).
- Shared flags: `--pretty` (indent JSON, and the XML that `xml` prints:
  each element that holds no text on a line of its own), `--help`.
- A flag or command the tool does not know is a `usage` error; nothing is
  guessed. A `-` after a command's file is one too, which says that the file
  is the input already. No command, an unknown command, a command the format does not
  have (the `hint` says what to use instead of one that other formats have), `create` without a format, a flag where the document must be, or
  a format that cannot be recognised: exit 2, code `usage`.

## 2. Output and exit codes

| Exit | Meaning | stdout | stderr |
| --- | --- | --- | --- |
| 0 | done | the result | empty |
| 1 | refused or failed; nothing was written | empty | one errors object |
| 2 | the command line is wrong | empty, but for `help` with several topics (§1) | one errors object, code `usage` |

- stdout holds exactly one JSON document, UTF-8, ending in a newline.
  Default layout is compact; `--pretty` indents. Whitespace is not part
  of the contract.
- stderr holds the errors object and nothing else: no warnings, progress
  or logs, on success or failure. Things worth knowing that are not
  errors are in the result (`hazards`).
- The exceptions are outputs that are not JSON by request: `documentdriver pptx read
  --format svg`, `documentdriver vsdx read --format svg`, `documentdriver pptx xml`, `documentdriver vsdx xml`,
  `documentdriver docx xml` of a part or a paragraph (its list of parts is JSON), and
  `--help` text.
- The result object is the top-level value; there is no `outcome` wrapper.
  Success and failure are told apart by the exit code and the stream.

### Errors

```json
{"errors":[{"code":"invalid_operation","path":"ops[2].format.width","message":"width must be positive","hint":"…"}]}
```

`errors` always has at least one entry. The errors object has `format`
beside `errors` when the format was named or recognised before the
failure: `{"format":"docx","errors":[…]}`.

| Field | Meaning |
| --- | --- |
| `code` | one of the codes below; stable; switch on this |
| `path` | what is wrong: a plan path (`ops[2].at`, `author`), or a flag (`--view`). Omitted when nothing narrower than the whole input applies |
| `message` | one sentence for a reader; wording may change |
| `hint` | optional: the next step that usually fixes it; for a name that is no operation, field of a plan or topic of `help`, up to six near ones, and of those equally near all |
| `span` | optional, plan text errors: `{"line","column","end_line","end_column"}`, 1-based, columns in characters |
| `matches` | `ambiguous` only: how many matches there were |
| `detail` | where the code says so: what would be introduced (`invalid_output`), what is wrong with the target (`unreadable_target`), what was left out (`operation_failed` for omitted content) |

Plan paths use `.` for fields and `[n]` for 0-based list indexes, rooted
at the plan object. Inside an HTML field, `@name` names an attribute and
`<name>` an element: `ops[1].html@data-foo`.

**How many errors.** Everything that can be checked without the document
(JSON, shape, every op's rules, HTML) is checked for the whole plan, and
all those errors come back together, in plan order. Once the document is
open the tool fails fast: the first op that does not apply is the only
error. docx goes on after a `not_found` or an `ambiguous`: every later op
that names something the document does not have, or has more than once, is
reported too, in plan order, so that one answer is enough to correct the
plan. The ops are tried as if the refused one were not there; one that uses
an alias a refused op would have made is passed over without an error of its
own. Any other refusal of a later op is left for the next run.

| Code | When | Needs the document | Exit |
| --- | --- | --- | --- |
| `usage` | unknown command or flag, missing argument, bad flag value, or a format left out that the file does not state in a way the tool knows | no | 2 |
| `io` | a file the caller named (the document, the plan, an image, the output) cannot be read or written. A damaged zip member inside the document is not `io` (§10) | – | 1 |
| `invalid_json` | the plan is not JSON, has a duplicate key, or nests more than 128 levels deep | no | 1 |
| `invalid_plan` | the plan's shape is wrong: unknown or missing field, wrong type, unknown op, empty `ops` (path `ops`), unsupported `contract` | no | 1 |
| `invalid_operation` | an op's values break a rule (`path` names the field), including HTML the format cannot store | no | 1 |
| `invalid_document` | the container is unreadable (not a zip, no main part) or a safety limit trips (§10). Never for a defect in a part the command did not need | yes | 1 |
| `stale_base` | the plan's `base` is not this document's hash | yes | 1 |
| `not_found` | an address, alias or `select` text is not in the document | yes | 1 |
| `ambiguous` | `select` matches more than once and the op has neither `occurrence` nor `all`; `matches` gives the count. docx: when the op was to find `select` in the whole document (§6), `detail` lists the places, one a line: the number `occurrence` takes, the address of the paragraph and the text around the match, up to 30 characters on each side; the first 50, then how many more | yes | 1 |
| `refused_in_mode` | docx: the op cannot be recorded as a tracked change; use `change_mode: direct` | yes | 1 |
| `unreadable_target` | the op's own target is too broken to edit safely (§10). The only refusal a pre-existing defect can cause | yes | 1 |
| `operation_failed` | any other reason an op does not apply to this document, including an op this version does not implement yet (`path` names the op) | yes | 1 |
| `invalid_output` | this plan would introduce a nonconformity; `path` names the op, `detail` what it would introduce (§10) | yes | 1 |
| `internal` | a bug in the tool | – | 1 |

docx: `invalid_plan` is the plan's shape; a number of the right kind with
a wrong sign, range or step is `invalid_operation` at its field.

For document errors `path` is `ops[n]`, or the field when one field is
at fault (`ops[n].at`, `ops[n].select`). pptx places every operation
refusal at the field it is about (`ops[n].at`, `ops[n].at[1]` of
`group.create`, `ops[n].to` of `object.reorder`, `ops[n].from_glue` of
`object.set`; a `text.replace` miss at `select`, an occurrence past the
last match at `occurrence`) and words it in the plan's terms: objects
as a plan writes them (`slide3/s17`), kinds as `read` shows them
(shape, connector, picture, group), with no internal form of the tool.
An object `group.create` names twice is `invalid_operation` at the
second entry, checked with the plan; an alias and an address naming one
object are `operation_failed` there.

## 3. Plans

A plan is one JSON object: plan-wide settings, then ordered operations.

```json
{"ops":[{"op":"object.move","at":"slide3/s17","dx":10,"dy":0}]}
{"author":"Ada","change_mode":"track","ops":[{"op":"text.replace","at":"0A1B2C3D","select":"teh","with":"the"}]}
```

| Field | Tool | Required | Meaning |
| --- | --- | --- | --- |
| `ops` | both | yes | the operations, applied in order; at least one |
| `base` | both | no | hash of the document the plan was written for (§5) |
| `contract` | both | no | contract version the plan is written to (§11) |
| `units` | pptx | no | `pt` (default) or `emu` for lengths |
| `units` | vsdx | no | `pt` (default) or `in` for lengths |
| `change_mode` | docx | yes | `track` (record revisions) or `direct` |
| `author` | docx | when `change_mode` is `track` or the plan has a `comment.*` op | name on tracked changes and comments; not empty |
| `redline` | docx | no | how a tracked replacement is marked: `auto` (default) or `exact` (below) |
| (none) | xlsx | – | xlsx plans have only `ops`, `base` and `contract` |

Rules for both tools:

- Plan-wide settings are top-level keys; everything about one operation
  is inside it. Format-specific settings sit at the top level beside the
  shared ones, never in a nested block. There is no plan-level target:
  every op names what it acts on in `at` (pptx has no plan-level `slide`).
- Unknown keys are errors at every level. `null` is not a value: leave a
  field out (one exception: a cell of xlsx `range.set` `values`, §7a).
  Duplicate keys are errors. Numbers are plain JSON numbers. A plan
  nested more than 128 levels deep is `invalid_json`.
- All or nothing: if any op fails, no file changes.
- A plan that changes nothing writes nothing.
- Values take the form `read` shows them in.
- Ops apply in order, each to the document as the ops before it left it.
- **`redline`** (docx) is how `text.replace`, `text.revise`,
  `paragraph.replace`, `header.set` and `footer.set` mark a replacement
  in track mode; each of them takes the field too, which overrides the
  plan's. `auto` compares old and new and marks only the words that
  differ: `4.5` replaced by `5` strikes `4.` and leaves `5`. `exact`
  strikes the whole old text and inserts the whole new text: `4.5`
  struck, `5` inserted. The old text is the selection, or the content of
  each paragraph whose content the html changes; an edit that changes
  nothing writes nothing in both. Accepted, `exact` gives what `auto`
  gives, formatting and links included; rejected, the input. What
  striking and inserting again would lose stays where it is, unmarked,
  and the text on each side of it is struck and inserted by itself: an
  equation or placeholder sent back (a field, a drawing, a note), a
  bookmark or other range marker, the edge of a link or of another
  wrapper around text, and the author's own pending insertion, which is
  edited as in `auto`. Text in another author's insertion is struck
  inside it and inserted again as the plan author's, and another author's
  pending format change stands on the inserted text too. `exact` refuses
  what `auto` refuses and nothing else. In direct mode the two write the
  same.
- **Characters XML cannot store.** XML 1.0 has no control characters
  other than tab, line feed and carriage return (U+0000 to U+0008,
  U+000B, U+000C, U+000E to U+001F), and no U+FFFE or U+FFFF. A field
  whose text goes into the document's XML as written refuses them
  before the document is opened: `invalid_operation` at the string's
  own path (`ops[0].name`, `ops[0].cells[0][1]`,
  `ops[0].rules[0].formulas[0]`), with the character and its byte
  offset in the message (`name holds the character U+0001 at byte 1,
  …`). These fields are: docx `html` (`paragraph.replace`,
  `paragraph.insert`, `header.set`, `footer.set`), `table.insert`,
  `row.insert` and `column.insert` `cells`, `comment.add` and `comment.reply` `text`, and the plan's
  `author`; pptx `name`, `descr` and `title` (`object.add`,
  `object.set`), `group.create` `name` and `text.replace` `with`; xlsx
  `number_format`, formulas (a value starting with `=`, `formula1`,
  `formula2`, a rule's `formulas`, `refers_to`); vsdx `name`
  (`object.add`, `object.set`, `page.add`, `page.rename`,
  `group.create`), a data row's `label`, `value` and `format`
  (`prop.add`, `prop.set`), a hyperlink's text members (`address`,
  `sub_address`, `description`, `extra_info`, `frame`, `sort_key`,
  `ops[0].hyperlinks[0].address`), a layer's `name` (`page.set`,
  `ops[0].layers[0].name`), `line.dash` and `text.replace` `with`
  (which refuses a line break when the op runs, as before). docx `create` refuses them in its HTML the
  same way, at `html`. docx `with` (`text.replace`, `text.insert`,
  `text.revise`'s `edits[i].with`) refuses them when the op runs, at
  its own path, in the same words, and a carriage return besides (plain
  text gives it no meaning; a line break is `\n`). Other text fields
  refuse them on their own terms, with their own messages (pptx and
  vsdx `text.set` `html`, core properties); xlsx text values and comments
  store them escaped (`_x0001_`), as Excel does. U+000B, the vertical
  tab Word puts in pasted text for a line break, is no line break in
  any field: write `<br>` in HTML.

### Operation names

`<noun>.<verb>`, lower case; a part with several words is snake_case.
The noun is the kind of thing `at` addresses. The same name means the
same thing in both tools.

Verbs, same meaning everywhere:

| Verb | Meaning |
| --- | --- |
| `add` | create a thing that has no position in a sequence (object, comment, bookmark) |
| `insert` | create a thing at a position in a sequence (`at` + `position`) |
| `delete` | remove the thing |
| `replace` | swap the addressed content for new content |
| `set` | replace the whole value of the thing; `set_<property>` sets that one property |
| `format` | change formatting properties, leaving content alone |
| `move`, `rename`, `duplicate`, `reorder`, `merge`, `split` | as named |
| `accept`, `reject` | docx: settle revisions |
| `clear` | empty the addressed content, keeping its formatting (xlsx `range.clear`) |

**pptx**: `object.add`, `object.set`, `object.move`, `object.delete`,
`object.duplicate`, `object.reorder`, `text.set`, `text.replace`,
`group.create`, `group.ungroup`, `group.fit`, `slide.add`,
`slide.delete`, `slide.reorder`, `slide.duplicate`, `slide.set_speaker_notes`,
`row.insert`, `row.delete`, `column.insert`, `column.delete` (pptx
tables, below),
`document.set_properties` (Core properties, below).

| Op | Fields |
| --- | --- |
| `slide.add` | `layout` (a layout, `slideLayout2`, as `read` lists the deck's layouts); `as`; `to` (a slide) and `position` (`before`, `after`), together or not at all |
| `slide.delete` | `at` (a slide, `slide3`) |
| `slide.reorder` | `at` (a slide), `to` (another slide), `position` (`before`, `after`; required) |
| `slide.duplicate` | `at` (a slide); `as`; `to` (a slide) and `position` (`before`, `after`), together or not at all |
| `slide.set_speaker_notes` | `at` (a slide), `html` (the speaker notes, in `text.set`'s grammar; `""` is one empty paragraph) |
| `text.set` (pptx) | `at` (an object or a table cell), `html`, `delete` (equation and field addresses, §7) |
| `document.set_properties` | `title`, `subject`, `creator`, `keywords`, `description`, `category`, `content_status` (at least one; no `at`; Core properties, below) |
| `row.insert`, `column.insert` | `at` (a table row `slide3/s17/row:2` or grid column `slide3/s17/column:2`), `position` (`before`, `after`; required), `count` (1 to 1000, default 1) |
| `row.delete`, `column.delete` | `at` (the first row or column deleted), `count` (1 to 1000, default 1) |

pptx values checked with the plan, before the deck is read
(`invalid_operation` at the field, every fault of the plan together; for `object.set`, a value
outside its schema type is checked once the target is read, since the
object may already hold it, §10):

- `rot` (object.set, object.add) is degrees clockwise, any number,
  stored modulo 360 as `read` shows it: `-90` is `270`, `450` is `90`.
- `dx`, `dy` (object.move, object.duplicate) are at most what a
  coordinate holds (`a:ST_Coordinate`); with `units: "emu"` they are
  whole numbers. Lengths of `box`, `from`, `to`, `path` points and
  `custom` are bounded the same way.
- `as` is letters, digits, `_` and `-`, and names one object per plan:
  an `as` an earlier op of the plan defined is refused at `ops[n].as`.
- `with` (text.replace), `name`, `descr` and `title` hold only
  characters XML can store (no U+0000 and no control character other
  than tab, line feed and carriage return). A line feed in `with` is a
  line break with the formatting of the text it stands in, which `read`
  shows as `<br/>`.
- A line feed in the text of `html` is white space, as in HTML, and is
  stored as a space (write `<br>` for a line break). A text body that
  holds line feeds already shows them and keeps those sent back.
- `data-bu-size` takes a percentage from 25% to 400% to 1000ths of a
  percent (`46.985%`), the form `read` shows.

pptx slide operations:

- **Addresses.** A slide's address is its part name (§6), so it never
  changes when slides move or go: after `slide.reorder`, `slide3` is
  still the same slide, wherever it now stands; only the `index` that
  `read` lists changes. After `slide.delete`, a later operation in the
  same plan that names the deleted slide, an object on it, or an alias
  made on it is `not_found`, and the plan applies nothing.
- **`slide.delete {at}`** removes the slide from the slide list, the
  custom shows that list it (a show left empty stays), its section
  (a section left empty stays) and the list of slides folded in outline
  view (how the editor last showed it), and deletes the slide part and every
  part only it holds: its notes slide, comments, tags, charts, embedded
  objects and media that no other part refers to. Layouts, masters,
  the notes master, the comment authors and media another slide uses
  stay byte for byte. `deleted` lists the slide's address (after any
  objects earlier operations deleted); an earlier operation's change
  or alias on the deleted slide leaves `changed`, `hazards` and
  `aliases`. Refused with `operation_failed` at `at`:
  - the only slide (a presentation keeps one);
  - a slide another part links to: a hyperlink, action button or zoom
    on another slide that jumps to it, named in `detail` (slide and
    relationship id). The tool does not guess what such a link should
    become (§9): delete or relink the object first. A relationship to
    the slide that nothing uses any more, as `object.delete` of the
    link leaves, is removed with the slide;
  - a slide the presentation names from anything but its slide list
    and custom shows;
  - a deck one of whose relationships parts cannot be read, since what
    refers to the slide cannot be known.

  `unreadable_target` at `at`: the slide's own relationships cannot be
  read.
- **`slide.reorder {at, to, position}`** moves `at` immediately before
  or after `to`. In a deck with sections the slide joins `to`'s
  section, beside it; a section left empty stays. Custom shows keep
  their own order. A move that leaves the slide order as it was is a
  no-op: nothing is written, sections included. `changed` lists every
  slide whose index changed, as `read` lists it (`{"index", "slide",
  "part", "title", "objects", "speaker_notes"}`, §8, or the slide's address with
  `--changed ids`). Refused with `operation_failed`: `to` equal to
  `at` (at `to`), a slide the sections do not list exactly once or the
  slide list names more than once (at `at`).
- **`slide.duplicate {at, to?, position?}`** copies `at` to a new
  slide whose address is `slideN`, N one more than any slide part
  name the deck uses or the plan deleted (so a deleted slide's address
  never comes back). The copy goes right after `at`, in `at`'s
  section; with `to` and `position` it goes immediately before or
  after `to`, in `to`'s section (`to` may be `at`). Custom shows do
  not list it. What the copy holds:
  - shared with `at`, not copied: the layout (and through it the
    master), the notes master, the comment authors, and media
    (pictures, audio, video), as `object.duplicate` shares pictures;
  - its own copy, under a new part name with the next free number, of
    every other part only `at` holds: its notes slide (pointing at the
    copy), comments, tags, charts with their embedded workbooks and
    styles, embedded objects, diagrams and controls. Copied comments
    get the next indexes after their author's `lastIdx`, which is
    raised in the comment authors (replies follow their parent);
  - object ids are kept (they are per slide); every `a16:creationId`
    and the slide's `p14:creationId` get new values;
  - links and actions on the copy keep their targets: one that jumps
    to `at` itself still jumps to `at`, not to the copy.
  - an XML part only `at` holds that is not well formed (its notes
    slide, …) cannot be copied: `unreadable_target` at `at`, naming
    the part.

  `changed` lists the copy as `read` lists it (`{"index", "slide",
  "part", "title", "objects", "speaker_notes"}`, §8, or `slideN` with `--changed ids`); a
  later operation in the plan reaches it as `slideN` (`slideN/s2` for
  its objects), and changes made to it there are reported only through
  that entry; its hazards are reported as new (`hazards`), since the
  input has no such slide. A copy a later operation deletes leaves `changed` and
  `deleted`. With `as`, a later operation reaches the copy as
  `$name` (`$name/s2` for its objects), and `aliases` gives its
  address (§6). Refused with
  `operation_failed` at `at`: a slide with modern comments
  (`ppt/comments/modernComment_*.xml`), comments whose author the
  comment authors do not list (or a deck without comment authors), no
  slide id left below 2147483648, and a deck with a relationships part
  that cannot be read; at `to`: a `to` the sections do not list exactly
  once. `unreadable_target` at `at`: the slide or its relationships
  cannot be read. `position` without `to`, or `to` without `position`,
  is `invalid_operation`.
- **`slide.add {layout, as?, to?, position?}`** makes a new, empty slide
  from the layout `layout`, one of the layouts the deck summary of
  `read` lists (`slideLayout2`; the layout's part name is accepted
  too). Its address is `slideN`, numbered as `slide.duplicate`
  numbers a copy. It goes at the end of the deck and in the last
  section; with `to` and `position` it goes immediately before or
  after `to`, in `to`'s section. Custom shows do not list it. The
  slide is what PowerPoint makes for a new slide: the layout's
  placeholders, in the layout's order, with ids `s2`, `s3`, ... (the
  layout's `placeholders` in `read`, in that order), each named as the
  layout's with its number replaced by its id less one ("Title 1"),
  empty (one empty paragraph; a picture, media, table, chart, SmartArt
  or clip art placeholder has no text body) and with no position of
  its own, so it takes its box and formatting from the layout. The
  layout's date, footer and slide number placeholders are not added,
  nor its shapes that are not placeholders (they show from the layout).
  Each object gets a new `a16:creationId` and the slide a new
  `p14:creationId`. `changed` lists the slide as `read` lists it, as
  for a copy; a later operation reaches it as `slideN`, or `$name`
  with `as` (`$name/s2` for its first placeholder, so `text.set` can
  fill the title in the same plan). `not_found` at `layout`: a layout the summary does not
  list. A presentation with no slide list (`p:sldIdLst`: a template
  or an empty deck) gets one, holding the new slide. Refused with
  `operation_failed`: no slide id left below 2147483648
  (at `layout`), a layout name two listed layouts share (at `layout`),
  and a `to` the sections do not list exactly once (at `to`).
  `unreadable_target` at `layout`: the layout cannot be read.
  `position` without `to`, or `to` without `position`, is
  `invalid_operation`.
- **`slide.set_speaker_notes {at, html}`** makes the slide's speaker notes show
  `html`, in `text.set`'s grammar (§7; `help html`). The notes are the
  text of the body placeholder (`p:ph type="body"`) of the slide's notes
  slide; its slide image, header, footer, date and number placeholders
  are not touched. `read` lists them as the slide's `speaker_notes` (§8), and
  writing that value back writes nothing; `""` (one empty paragraph)
  empties them, keeping the notes slide. The body is written as
  `text.set` writes an object's: paragraphs and runs the HTML leaves
  unchanged keep their bytes, links get relationships of the notes
  slide. A slide without a notes slide gets one, as PowerPoint makes
  one: a slide image placeholder and a body placeholder, with no
  position or formatting of their own (both come from the deck's notes
  master), related to the notes master and to the slide, the slide to
  it; it is named `/ppt/notesSlides/notesSlideN.xml`, N the next free
  number. `""` on a slide without a notes slide writes nothing.
  `changed` lists the slide as `read` lists it (with its `speaker_notes`), or
  its address with `--changed ids`. A later `slide.duplicate` copies
  the notes with the slide; `slide.delete` deletes them with it.
  Refused with `operation_failed` at `at`: a deck without a notes
  master when the slide has no notes slide (the tool does not invent a
  notes master), several notes masters, a notes master that cannot be
  read or has no body placeholder, a strict deck when a notes slide
  must be made; a notes slide with no body placeholder or several; a
  slide with several notes slide relationships, or one whose notes
  slide is missing. `unreadable_target` at `at`: the slide's
  relationships or its notes slide cannot be read.
- Not adjusted (left as they were): the slide count and titles in
  `docProps/app.xml`, and a slide show range (`p:showPr` `p:sldRg`) in
  presentation properties, which counts slides by position.

pptx tables: a table is an
object of kind `other`, type `table` (a `p:graphicFrame` holding an
`a:tbl`), read-only except for its cells' text and its rows and
columns.

- **`text.set` and `text.replace` at a cell**
  (`slide3/s17/row:2/cell:1`, §6) write that cell's text body exactly as
  they write a shape's: the same grammar (§7), paragraphs and runs the
  html leaves unchanged keep their bytes, links get relationships of the
  slide, and the cell's `a:bodyPr`, `a:lstStyle` and cell properties
  (`a:tcPr`: borders, fill, margins) are kept; `""` leaves one empty
  paragraph. Sending back the `html` `read` shows for a cell writes
  nothing. No other cell, and nothing else of the table, changes.
  `changed` lists the table as `read` shows it.
- Refused with `operation_failed`: a cell another cell's span covers
  (`merged: true` in `read`; write the cell that spans it), and a cell
  without a text body (`read` shows `{}`: the tool does not yet add
  one). `not_found`: a row or cell outside the grid, or a cell address
  on an object that is not a table. `unreadable_target` at `at`: a
  table whose grid `read` leaves out (its `cells`). A malformed cell
  suffix (`row:0`, `row:1` without `cell:`) is `invalid_operation`.
- **Rows and columns**:
  `row.insert` and `column.insert` add `count` empty rows (grid
  columns) before or after the row (column) `at`
  (`slide3/s17/row:2`, `slide3/s17/column:2`, 1-based; §6). A new row
  copies row `at`'s height and attributes; a new column copies column
  `at`'s width and, in every row, the cell in that column. Every new
  cell keeps the copied cell's properties (`a:tcPr`: borders, fill,
  margins), its `a:bodyPr` and `a:lstStyle` and its first paragraph's
  paragraph and end-of-paragraph formatting, and holds no text (`read`
  shows an empty paragraph; a copied cell without a text body gets
  one). Spans and merges are not copied, with one exception: lines
  inserted strictly inside a merged cell's span (between two of the
  rows, or columns, it covers) join it: its `row_span`
  (`column_span`) grows by `count` and the new cells it covers are
  `merged` (in the file the first of each new row, or column, repeats
  the merge's other span, as PowerPoint writes it). Inserting at a
  merge's edge leaves it as it is. The other rows (columns) keep their
  heights (widths), and the frame grows by the new lines' size. A copied
  `a16:rowId` or `a16:colId` gets a new value, unique in the table.
- `row.delete` and `column.delete` remove `count` rows (columns) from
  `at`, with their cells and text; a merged cell that spans deleted and
  kept lines loses the deleted ones from its span, one whose lines are
  all deleted goes with them, and the frame shrinks by the deleted
  lines' size; a frame smaller than the deleted lines (smaller than
  its grid, as Google Slides writes) takes the remaining lines' size
  instead. Relationships only the deleted cells used (a hyperlink)
  are left in place. Refused with `operation_failed`: deleting every
  row or every column (delete the table instead); deleting the row
  (column) of a merged cell while its span reaches past the deleted
  lines, since its text would have no cell (delete all its lines, or
  the others first). `not_found`: a line outside the table (or `at`
  plus `count` past the last), or an object that is not a table.
  `unreadable_target` at `at`: a table whose `cols`, `rows` or `cells`
  `read` leaves out, or whose frame size cannot be read; also, for
  the axis edited, a stored column width or row height outside what
  the schema allows (`a:ST_Coordinate`) or a frame width or height
  outside `a:ST_PositiveCoordinate` (`read` still shows them; `detail`
  names the value, in the plan's units). `operation_failed` at `at`:
  an insert that would make the frame wider or taller than
  `a:ST_PositiveCoordinate` allows.
  A malformed
  address (`row:0`, a cell address, `column:` on a row operation) or a
  `count` outside 1 to 1000 is `invalid_operation`. Every refusal is at
  `ops[n].at` (`count`, `position` at theirs), worded with the plan's
  address and units. An insert and the
  delete of what it inserted, in one plan, write nothing. `changed`
  lists the table as `read` shows it.
- The table frame itself stays read-only: `object.set`, `object.move`,
  `object.delete`, `object.duplicate`, `object.reorder`, and `text.set`
  or `text.replace` at the frame's own address are refused
  (`operation_failed`). Resizing a table (`box`), its column widths and
  row heights, merging and splitting cells and cell formatting are not
  in the contract yet.

pptx text body insets (`text.insets` on `object.set` and `object.add`,
and in `read --detail full`) are in the plan's units and in the order
**[left, top, right, bottom] — not CSS order** (DrawingML `lIns`,
`tIns`, `rIns`, `bIns`). `read` always shows the array. A plan gives
either that array (all four) or the named form
`{"left", "top", "right", "bottom"}` with any non-empty subset; sides
left out keep the values shown, so `{"bottom": 4}` changes only the
bottom inset. Any other key, an empty object or another JSON kind is
`invalid_plan`. Writing back the array `read` shows is a no-op.

**docx**:

A direct plan may define new Word styles before its operations.
For example, `"styles":[{"id":"Callout","css":"font-weight:bold;margin-bottom:6pt;"}]`
adds a persistent style named Callout. Reuse it with
`{"op":"paragraph.format","at":"0A1B2C3D","style":"Callout"}` or
`<p data-style="Callout">…</p>` in this plan or later plans. Existing
direct formatting takes precedence. The id follows the alias grammar,
up to 253 characters. Names and ids must be new (case insensitive).
Existing style references also reserve their ids. A styles part outside
the standard location beside the main document, an orphaned styles part,
or ambiguous styles relationships give `unreadable_target`.
The optional `type` is `paragraph` (default) or `character`. Use `based_on`
to inherit from an existing style id of the same type or an earlier
definition. Paragraph styles take paragraph and run declarations,
excluding white-space. Character styles take only inline declarations.
For example, `{"id":"Key","type":"character","css":"color:#224488;"}`
can be applied with `text.format` using `"style":"Key"` or in HTML with
`<span data-style="Key">…</span>`. Use `"clear":["style"]` to remove the
reference. `read --kind styles` gives resolved `css` for paragraph and
character styles. Inline markup preserves the style reference and direct
overrides separately so inherited properties stay inherited.
Definitions are atomic with the operations. Word does not track style
creation, so track plans may only use existing styles.

`paragraph.format` accepts a single `at` address or a nonempty list of
addresses, including aliases: body paragraphs, and paragraphs of
headers, footers, footnotes and endnotes by the `id` `read` shows them
with. `paragraph.replace`,
`paragraph.insert` (a paragraph `at`) and `paragraph.delete` take body,
header and footer paragraphs the same way; a paragraph they insert into
a header or footer gets a stored id unique across the document's
stories, and its alias reaches it. A paragraph of a story the operation
does not take (a comment's, or a note's for these three) is refused
with `operation_failed` naming the story, at the address; an id found
nowhere is `not_found`. `paragraph.delete` of a header's or footer's
last paragraph behaves as for the body's: the previous paragraph's mark
goes instead, and the only paragraph of the story is left empty. A
group alias in the list expands in place.
`paragraph.split` and `paragraph.join` take the paragraphs
`paragraph.delete` takes, and change the paragraph break alone: no text,
formatting or object of either paragraph is rewritten.
`paragraph.split` divides `at` just before or after `select`, or at its
start or end without it (one half is then empty). Both halves have the
paragraph's properties, a pending change of them included; the section
break and an insertion or deletion of the old mark stay with the second. The first half
keeps the id and the second gets a new one, unless the first is empty, or
holds only pending insertions in a paragraph that is not itself inserted:
then the second keeps it. `as` names the
second half either way, and an earlier alias of the paragraph its first
half, or the whole text when that half is empty. `paragraph.join` joins `at` with the paragraph
right after it: the result has the second's properties, and its id unless
the second is empty. It is refused (`operation_failed`) when no paragraph
comes right after, or `at` ends a section. Range markers
between the two stay where the texts meet. In track mode a split is one
inserted paragraph mark and a join one deleted mark; a join of the author's
own tracked split, and a split where the author's own tracked join of two paragraphs with
content is,
takes the pending mark back instead of adding a revision. Rejecting an
inserted mark gives the paragraph it divided its id back, whoever divided
it. A split inside a field, a ruby or another object, in a paragraph of a
tracked move, or in a text box or a content control, is refused; one inside a link or a tracked change divides it.
`paragraph.format` applies the same properties once per distinct paragraph.
A tracked `paragraph.format` or `list.set` of a paragraph whose format the
same author already changed, in this plan or an earlier one, is part of that
one change: accepting it gives the paragraph all of them, and rejecting it
what it had before the first. Over another author's pending format change it
is refused, as it is in direct mode over any (`operation_failed`).
A bad list target identifies its original array index and rejects the plan.

docx values. These are the
ranges, units and shapes a docx plan's values take; `help <op>` renders
them per operation.

- **Lengths** are points. A length is the JSON number of a multiple of
  0.05 (a twip), with no tolerance (12.000000000001 is not 12), from 0 to
  1584 points (Word's largest page). `indent_left`, `indent_right` and
  `first_line_indent` are signed: -1584 to 1584. Page and column widths
  and heights are more than 0. `font_size` is whole half-points from 1 to
  1638 points, so what is written is what `read` shows (a size between
  half-points would be stored rounded). A border's `width` is 0.25 to 12
  points in quarter points. A negative top or bottom margin, which `read`
  can show, is not taken.
- **Kept values.** `read` shows a stored value whatever its size. For the
  three indents, `line_spacing` and the lengths of `table.format`,
  `row.format` and `cell.format`, the one the target holds is kept when
  sent back, so a value out of range is refused when the operation runs;
  every other fault of these values is found with the plan.
- **`line_spacing`** is `{mode, value}`. `exact` and `at_least` take a
  length; `multiple` takes a number of lines greater than 0 and at most
  132 (the same stored limit), stored to the nearest 240th of a line; a
  value equal to the one `read` shows is unchanged.
- **`width`** of a table or cell is `{unit, value}`: `points` takes a
  length, `percent` a number greater than 0 and at most 100, and `auto`
  no `value`.
- **Whole numbers** are JSON numbers without a fraction (`1.0` is 1), up
  to 9007199254740991 (2^53 - 1), past which a JSON number is not exact.
  `occurrence` is 1 or more, with no upper bound of its own: one past the
  last match is `not_found`. `level` and `restart_after` are 0 to 8, the
  nine levels a list has (`restart_after` names a level above its own).
  `start` is 0 to 2147483647, the tool's limit (Word's is unconfirmed).
  `count` of rows or columns (default 1), and `rows` and `columns` of
  `table.insert`, are 1 to 100, the tool's limit. `columns` of `section.set_layout` is 1
  to 45; `num_id` and `page_number_start` are 1 to 2147483647.
- **Values that are not OOXML tokens**, matched exactly as spelled, as
  every enumerated value is: paragraph `alignment` `left`, `center`,
  `right`, `justify`; `line_spacing` `mode` `multiple`, `exact`,
  `at_least`; `width` `unit` `auto`, `points`, `percent` (`pt` and
  `percentage` are taken as `points` and `percent`); `height_rule`
  `auto`, `at_least`, `exact`; `page_size` `letter`, `legal`, `a4`, `a3`,
  `a5`; a header's or footer's `kind` `default` (the one meant when left
  out), `first`, `even`; a comment's `status` `open`, `resolved`.
- **Colours** are `#RRGGBB` in upper case; `marker_color` of a `list.set`
  level is six hex digits without the `#`. Six hex digits in either case,
  with or without the `#`, are taken as that, also in `html`; results
  show the standard form.
- **`html`** of `paragraph.insert` is a string, or a list of strings: a
  list gives one paragraph per string.

A length or percentage in a document is shown by `read` (a table's,
cell's or margin's width, cell spacing, a row's height, the grid's
`grid_twips`, a paragraph's spacing, line height and indents, a font
size, a section's lengths) in whichever form the pinned schema's
measure unions let it be stored: a count of the attribute's unit
(twips, half points for a font size, fiftieths of a percent for a `pct`
width), a universal measure (`5.40pt`, `1in`, `2.5cm`, `12mm`, `10pc`,
`8pi`) read to the twip, or a percentage (`50%`) for a `pct` width. A
font size is shown only when it is a whole number of half points. A
value in no such form, or in a form its width's `w:type` does not take
(a measure in a `pct` width), is left out with a note at its part
(`w:tcW w:w="abc" is not a length read can show; it is left out`),
never shown as zero. The value `read` shows, sent back (`table.format`,
`cell.format`, `row.format`, `paragraph.format`, `text.format`, or
`paragraph.replace` with read's markup, `section.set_margins` or
`section.set_layout`), writes nothing: the stored form is kept. A
changed value is written in the form the attribute holds (a universal
measure as one in points, `6pt` or `5.40pt`; a count as a count; a
percentage as a percentage), and a new attribute in the form of the
document's conformance class: a count in a Transitional document, a
universal measure in points or a percentage in a Strict one. That holds
for every length an operation writes: the format operations above, a
section's page size, margins (with the header and footer distances,
and the defaults a new `w:pgMar` starts from) and columns, `list.set`
levels' indents and the template levels of a list in html, a new
table's grid (`table.insert`) and the widths, spacing, margins and
heights of a table from html, the spacing and indents of a paragraph
from html (`paragraph.insert`, `paragraph.replace`, `table.insert`,
`row.insert` and `column.insert` cells, `header.set`, `footer.set`), and the separators of a new notes
part (`0pt` and `12pt` in a Strict one, as Word writes them).

| Noun | Operations |
| --- | --- |
| `text` | `text.replace`, `text.revise`, `text.insert`, `text.format` |
| `paragraph` | `paragraph.insert`, `paragraph.replace`, `paragraph.delete`, `paragraph.split`, `paragraph.join`, `paragraph.format` |
| `list` | `list.set` |
| `equation` | `equation.replace`, `equation.delete` |
| `table` | `table.insert`, `table.delete`, `table.format` |
| `row`, `column`, `cell` | `row.insert`, `row.delete`, `row.format`, `column.insert`, `column.delete`, `cell.merge`, `cell.split`, `cell.format` |
| `section` | `section.set_margins`, `section.set_layout`, `section.set_boundary`, `section.set_first_page` |
| `document` | `document.set_even_odd_headers`, `document.set_properties` (Core properties, below) |
| `header`, `footer` | `header.set`, `header.delete`, `footer.set`, `footer.delete` |
| `comment` | `comment.add`, `comment.reply`, `comment.set_status`, `comment.delete` |
| `bookmark` | `bookmark.add`, `bookmark.rename`, `bookmark.move`, `bookmark.delete` |
| `revision` | `revision.accept`, `revision.reject`, `revision.convert_to_formatting` |

docx `row.insert` takes `cells`: one html for each cell of the new row,
from the left, as `table.insert` takes a cell's; cells left out are
empty. It needs `count` 1 (`invalid_operation` at `count`), and more
entries than the row has cells are `operation_failed` at `cells`. With
`as` `r`, `$r_r1c2` is the paragraph in cell 2 of new row 1, with or
without `cells`. A tracked row is inserted with its text.
`column.insert` (direct only) takes `cells` the same way, one html for
each cell of the new column from the top; `$c_r2c1` is the paragraph in
the new cell of row 2.

**xlsx**:

| Noun | Operations |
| --- | --- |
| `cell` | `cell.set`, `cell.merge`, `cell.split` |
| `range` | `range.set`, `range.clear`, `range.format`, `range.set_hyperlink`, `range.delete_hyperlink`, `range.set_validation`, `range.delete_validation`, `range.set_conditional_format`, `range.delete_conditional_format`, `range.set_auto_filter`, `range.delete_auto_filter` |
| `text` | `text.replace` |
| `row`, `column` | `row.insert`, `row.delete`, `row.format`, `column.insert`, `column.delete`, `column.format` |
| `sheet` | `sheet.add`, `sheet.duplicate`, `sheet.rename`, `sheet.set`, `sheet.reorder`, `sheet.delete` |
| `name` | `name.add`, `name.set`, `name.delete` |
| `comment` | `comment.add`, `comment.set`, `comment.delete` |
| `table` | `table.add`, `table.delete` (Tables, below) |
| `document` | `document.set_properties` (Core properties, below) |

| Op | Fields |
| --- | --- |
| `cell.set` | `at` (a cell), `value` |
| `range.set` | `at` (a range, or its top-left cell), `values` (rows of values, all the same length; `null` leaves the cell empty, `""` writes an empty string) |
| `range.clear` | `at` (a range): empties content, keeps formatting |
| `text.replace` | `at` (a range or a sheet), `select`, `with`, `occurrence` or `all` |
| `row.insert`, `column.insert` | `at` (one row `Budget!5:5`, one column `Budget!C:C`), `position` (`before`, `after`), `count` (default 1) |
| `row.delete`, `column.delete` | `at` (rows or columns) |
| `row.format`, `column.format` | `at`, `height` (rows) or `width` (columns), `hidden` |
| `range.format` | `at`, `number_format` (an Excel format code, 1 to 255 characters, that lexes: quoted literals and `[ ]` groups closed, a character after each `\`, `_` and `*`, at most four sections separated by `;`; anything else is `invalid_operation` at `number_format`; `General` in any case is the built-in General, format 0), `bold`, `italic`, `underline` (single, a boolean), `color` and `fill` (`RRGGBB`), `align` (`general`, `left`, `center`, `right`, `fill`, `justify`, `centerContinuous`, `distributed`), `valign` (`top`, `center`, `bottom`, `justify`, `distributed`), `wrap`, `border` (a border style on every edge of every cell: `none`, `thin`, `medium`, `dashed`, `dotted`, `thick`, `double`, `hair`, `mediumDashed`, `dashDot`, `mediumDashDot`, `dashDotDot`, `mediumDashDotDot`, `slantDashDot`), `border_color` (`RRGGBB`, with a `border` other than `none`; without it the edges take the automatic colour); at least one |
| `cell.merge`, `cell.split` | `at` (the range; for `cell.split`, the merged range) |
| `range.set_hyperlink` | `at` (a cell or an area), `url` (an `http`, `https` or `mailto` URL), `location` (without `url`, a place in the workbook: `Budget!A1` or a defined name; with it, a place in the target), `display`, `tooltip`; `url`, `location` or both |
| `range.delete_hyperlink` | `at` (a cell or an area) |
| `range.set_validation` | `at` (one or more areas: `Budget!A2:A10`, `Budget!A2:A10 C2`), `type` (`none`, `whole`, `decimal`, `list`, `date`, `time`, `text_length`, `custom`), `operator` (`between`, `not_between`, `equal`, `not_equal`, `less_than`, `less_than_or_equal`, `greater_than`, `greater_than_or_equal`), `formula1`, `formula2` (`=` and a formula), `items` (a list's choices, instead of `formula1`), `allow_blank`, `show_drop_down`, `show_input_message`, `show_error_message`, `prompt` (`{title, text}`), `error` (`{style, title, text}`, `style` `stop`, `warning` or `information`) |
| `range.delete_validation` | `at` (one or more areas) |
| `range.set_conditional_format` | `at` (one or more areas), `rules` (in order of the block, each `{type, priority, operator, formulas, text, rank, percent, bottom, above_average, equal_average, std_dev, dxf, stop_if_true}`; `type` `cell_is`, `expression`, `contains_text`, `not_contains_text`, `begins_with`, `ends_with`, `contains_blanks`, `not_contains_blanks`, `top10`, `above_average`, `duplicate_values`, `unique_values`; `operator` (`cell_is`) `less_than`, `less_than_or_equal`, `equal`, `not_equal`, `greater_than_or_equal`, `greater_than`, `between`, `not_between`; `dxf` `{bold, italic, underline, color, fill, border, border_color}` as `range.format` takes them) |
| `range.delete_conditional_format` | `at` (one or more areas) |
| `range.set_auto_filter` | `at` (a cell or an area: the filter's range, its header row first), `columns` (the criteria as `read` shows them, each `{column, values, blank}` or `{column, custom, and}`; read-only) |
| `range.delete_auto_filter` | `at` (a sheet, or a range holding the filter) |
| `sheet.add` | `name`, `as`; the sheet is appended |
| `sheet.duplicate` | `at` (a worksheet), `name`, `as`, `to` (another sheet) and `position` (`before`, `after`), together or neither; without them the copy goes right after `at` |
| `sheet.rename` | `at` (a sheet), `name` |
| `sheet.reorder` | `at` (a sheet), `to` (another sheet), `position` (`before`, `after`) |
| `sheet.delete` | `at` (a sheet) |
| `sheet.set` | `at` (a sheet), `state` (`visible`, `hidden`, `very_hidden`), `freeze` (a cell such as `B2`: the first cell that scrolls, so the rows above it and the columns left of it stay in view; `A1` unfreezes); at least one |
| `name.add` | `name`, `refers_to` (`=` and a formula), `scope` (`workbook`, default, or `sheet:Budget`) |
| `name.set` | `at` (a name), `refers_to` |
| `name.delete` | `at` (a name) |
| `comment.add` | `at` (a cell), `text`, `author` (not empty) |
| `comment.set` | `at` (a cell), `text` |
| `comment.delete` | `at` (a cell) |
| `table.add` | `at` (an area, its header row first), `name`, `header` (default `true`), `style` |
| `table.delete` | `at` (a table: `table:Sales`) |

`sheet.set` takes back what `read` shows: writing a sheet's `state` or
`freeze` as the summary lists it (a sheet with no `freeze` is `A1`) is
a no-op. Hiding the only visible sheet is `operation_failed` (path
`state`). Hiding the active sheet makes the nearest visible sheet to
its right active, else the nearest to its left, and moves the tab
selection with it, as Excel does; a hidden sheet's tab is never left
selected. `freeze` sets every view of the sheet (a no-op when every
view already has it; `A1` over a frozen pane `read` could not parse
leaves it) and scrolls it to the top left; a selection in a pane the
freeze removes is dropped; it is `operation_failed` (path `freeze`)
on a chartsheet or other non-worksheet.

Cell hyperlinks:
`range.set_hyperlink` links every cell of `at` to `url` or `location`
with one hyperlink whose range is `at`; it replaces the hyperlinks
whose range lies inside `at`, and is `operation_failed` (path `at`,
`detail` the link's range) when a hyperlink covers cells both inside
and outside `at` (Excel keeps one per cell; the tool does not cut
one). `range.delete_hyperlink` removes the hyperlinks inside `at`
(the same refusal; none inside is a no-op). Neither changes a cell's
value or format: `display` is the hyperlink's own attribute, and a
`HYPERLINK()` formula is a value like any other. Each entry of
`read`'s `hyperlinks` (§8) with `"op":"range.set_hyperlink"` added
writes nothing. `url` must be an absolute `http` or `https` URL with a
host, or a `mailto` URL, with no space or control character (any case
of the scheme); `javascript:`, `file:`, `data:`, a relative path and
every other form are `invalid_operation` at `url` before the workbook
opens, even when it is what `read` shows (leave the link alone to keep
it). A `url` is stored as an external relationship of the sheet; a
relationship a replaced or removed link named that nothing else in
the sheet names is removed. A new `location` without `url` must name
a sheet the workbook has (`$` is accepted, as Excel stores it) or a
defined name (`not_found` at `location` otherwise); the location a
link already stores is kept whatever it names. A `url` on a Strict
workbook is `operation_failed` at `url`. Row and column inserts and
deletes move hyperlink ranges (a link whose cells are all deleted
goes); `location` texts are rewritten only by `sheet.rename`.

Data validation:
`range.set_validation` gives the cells of `at` one data validation
whose range is `at`; `at` is one range or several separated by spaces
with the sheet given once (`Budget!A2:A10 C2`, the form Excel stores
and `read` shows; whole rows and columns are stored as their cells,
`Budget!A:A` as `Budget!A1:A1048576`), and its areas must not overlap.
It replaces the validations each of whose areas lies inside one area
of `at`, and is `operation_failed` (path `at`, `detail` the
validation's range) when a validation has cells both inside and
outside `at` (the tool does not cut one).
`range.delete_validation` removes the validations inside `at` (the
same refusal; none inside is a no-op). Neither changes or checks a
cell's value. The fields are those of `read`'s `validations` (§8), and
each entry with `"op":"range.set_validation"` added writes nothing
(unless a rule below refuses what the file stores, such as a formula
written with a leading `=`, or areas that overlap). `type` `none` takes no formula; every other type takes `formula1`, or
for a `list` `items`; `whole`, `decimal`, `date`, `time` and
`text_length` with `between` or `not_between` (the default when
`operator` is left out) take `formula2` too. `formula1` and `formula2`
are `=` and a formula, stored as cell formulas are (references are
relative to the first cell of `at`); a formula equal to what `read`
shows for the validation at the same areas keeps its stored text.
`items` are stored as Excel stores a typed list, one string of the
items joined by commas (`["Male","Female"]` is `"Male,Female"`); an
item may not be empty or hold a comma, a double quote or a control
character, and the stored text is at most 255 characters. The booleans
are `false` when left out, as the schema has it: without
`show_error_message` Excel accepts any entry, and `show_drop_down`
`true` hides a list's in-cell arrow (OOXML's own, inverted, name).
`prompt` and `error` texts are non-empty, with no control character
but tab and line breaks. Replacing the one validation at `at`'s areas
keeps the attributes it has that a plan does not set (`imeMode`,
`xr:uid`). Validations an Excel 2010 extension list (x14) holds (a list
from another sheet in older files) are read-only: `read` leaves them
out with a note, and a set or delete over any of their cells is
`operation_failed` at `at`. A validation holding markup the tool does
not model (such as an `x12ac:list`) is left out of `read` with a note;
`range.delete_validation` removes it and `range.set_validation` over it
is `operation_failed`. Row and column inserts and deletes move
validation ranges and formulas (a validation whose cells are all
deleted goes); `sheet.rename` and `sheet.delete` rewrite their formulas.

Conditional formatting:
`range.set_conditional_format` gives the cells of `at` one block of
conditional formatting rules whose range is `at` (one or more areas,
as for `range.set_validation`). A sheet may hold several blocks at
the same range, or at ranges that overlap; `read` lists each, and its
rules' priorities tell them apart.
When `rules` give a priority one of whose rules holds in
exactly one block at the same areas as `at`, the set replaces that
block alone, where it is stored: every other block, at the same areas,
inside `at` or crossing it, stays as it is. When they name more than
one such block it is `operation_failed` at `rules` (`detail` the
range), unless the entry is one of them as `read` shows it, which
writes nothing. Otherwise it replaces the blocks each of whose
areas lies inside one area of `at`, and is `operation_failed` (path
`at`, `detail` the block's range) when a block has cells both inside
and outside `at`. `range.delete_conditional_format` removes the
blocks inside `at` (the same refusal; none inside is a no-op), the
read-only ones included. The fields are those of `read`'s
`conditional_formats` (§8), and each entry with
`"op":"range.set_conditional_format"` added writes nothing (unless a
rule below refuses what the file stores). A rule equal to what `read`
shows for the rule at the same index of the block at the same areas
(with the same priority, when one is given, and the same `dxf`) keeps
its stored bytes, attributes and formatting `read` does not show
included; a changed rule whose `dxf` shows as the replaced rule's
keeps that rule's format entry.
`cell_is` takes `operator` and one formula (two for `between` and
`not_between`); `expression` takes one formula and no operator; the
other types take no formula. Formulas are `=` and a formula, stored as
cell formulas are, relative to the top-left cell of `at`'s areas.
`contains_text`, `not_contains_text`, `begins_with` and `ends_with`
take `text` (1 to 255 characters, no control character), stored with
the formula Excel writes for it (`NOT(ISERROR(SEARCH("x",A1)))` and
its kin); `contains_blanks` and `not_contains_blanks` are stored with
Excel's `LEN(TRIM(A1))=0` and `>0`. `top10` takes `rank` (1 to 1000,
1 to 100 with `percent`) and `bottom`; `above_average` takes
`above_average` (default `true`), `equal_average` and `std_dev` (1 to
3); `duplicate_values` and `unique_values` take nothing more.
`priority` is 1 to 2,147,483,647 and unique on the sheet: a rule
that leaves it out keeps the priority of the rule it replaces (at the
same index of the block at the same areas), and a new rule takes the
next after the sheet's largest; a priority another rule on the sheet
holds is `operation_failed` at `rules[i].priority` (a duplicate the
file already had is kept, not refused; so are rules of one block that
share a priority, each keeping its own). A rule kept as stored (equal
to what `read` shows for it, as above) is not held to the formula
count, formula and priority rules: `read` shows a stored rule's
formulas as stored (more than its operator takes, or an empty one,
`=`), and sending it back writes nothing; a rule the set writes is
held to them, `invalid_operation` at `rules`.
`dxf` is stored as a new
entry of the styles part's differential formats, or an existing one
with the same bytes, in the form Excel writes; a workbook without a
styles part gains one. `color_scale`, `data_bar`, `icon_set`,
`time_period`, `contains_errors` and `not_contains_errors` rules are
read-only: `read` shows their type and priority with a note, writing
one is `invalid_operation` at `rules`, and a set over a block holding
one, or a rule holding markup the tool does not model, is
`operation_failed` at `at` (`range.delete_conditional_format` removes
it). Conditional formats an Excel 2010 extension list (x14) holds
(such as Excel's own data bars) are read-only: `read` leaves them out
with a note, and a set or delete over any of their cells is
`operation_failed` at `at`; so is a pivot table's conditional format
(`pivot`). Row and column inserts and deletes move block ranges and
formulas, and `sheet.rename` and `sheet.delete` rewrite their
formulas, as before.

Sheet filters: a sheet has
at most one filter (Excel's AutoFilter, the header-row buttons; a
table's own filter is the table's and is not written).
`range.set_auto_filter` turns the sheet's filter on over `at`, or moves
it there, and sets the sheet's hidden `_xlnm._FilterDatabase` name to
the same range (`Budget!$A$1:$C$10`, as Excel writes it: updated when
the sheet has one, else added after the last name). Criteria are
read-only: a new or moved filter is written without any, so it shows
every row; `columns`, when given, must be what `read` shows for the
filter already at `at` (`operation_failed` at `columns` otherwise, and
when given for a new or moved filter), and left out keeps the stored
criteria. `read`'s `auto_filter` (§8) with
`"op":"range.set_auto_filter"` added writes nothing, the name included,
whatever the name holds. Moving or removing a filter that has criteria
(any filtered column, or Excel 2010 criteria in an extension list) is
`operation_failed` at `at` (`detail` `auto_filter Budget!A1:C10`): the
rows they hide would stay hidden, and the tool cannot tell them from
rows hidden by hand. A moved filter keeps its own attributes and drops
its button settings and sort state, which belong to the old range. A
range that meets a table is `operation_failed` at `at` (`detail` the
table). `range.delete_auto_filter` removes the filter when `at` is its
sheet or a range that holds it; a range that holds some of its cells
but not all is `operation_failed` at `at` (`detail` the filter's
range), and none, or one outside `at`, is a no-op. The
`_xlnm._FilterDatabase` name stays, as Excel leaves it. Neither op
changes values, formats or hidden rows, and neither reports
`stale-values`. Row and column inserts and deletes move the filter's
range and name, keep each filtered column with its criteria (a
deleted column's criteria go) and move its sort state, and a sheet
sort state with them; `sheet.rename` and `sheet.delete` rewrite or
remove the name.

Cell comments: the
comments are Excel's notes (legacy comments). A cell has at most one:
`comment.add` where one exists is `operation_failed` at `at` (`detail`
`comment Budget!A1`; use `comment.set`), and `comment.set` or
`comment.delete` where none is `not_found` at `at`. `text` is plain
text (a line break is `\n`), at most 32,767 UTF-16 units
(`invalid_operation` at `text`); `comment.set` replaces the text and
its formatting, keeps the author, and writing the text `read --kind
comments` shows is a no-op. `author` is the note's author as Excel
shows it; an author the comments part already lists is reused.
A note is stored as Excel stores one: the sheet's comments part
(`xl/commentsN.xml`, created on the first note) and a shape in the
sheet's legacy VML drawing (`xl/drawings/vmlDrawingN.vml`, created
when the sheet has none), hidden, placed beside its cell; the other
shapes of a drawing (form controls) are kept. `comment.delete` removes
the comment and its note shape, the comments part with its
relationship when it was the last, and the drawing and the sheet's
`legacyDrawing` when nothing else is left in it. A threaded comment
(Excel 365's comments, `threaded` in `read`) is read-only: any comment
op on its cell is `operation_failed` at `at` (`detail` `threaded
comment Budget!B2`). A VML drawing that is not well-formed XML (Excel
writes some with an unclosed `<br>`) is `unreadable_target` at `at`
for `comment.add` and `comment.delete`; `comment.set` does not touch
the drawing. On a Strict workbook, an add that needs a new comments
part or drawing is `operation_failed` at `at`. Row and column inserts
and deletes do not move comments: they refuse with comments at or
after the point (Structural lists, below).

Tables: a table is Excel's
ListObject, as `read` lists it in `tables`. `table.add` makes the area
`at` a table named `name`, as Excel's Format as Table does: a table
part (`xl/tables/tableN.xml`) beside the sheet with the sheet's
relationship to it and a `tablePart` in its `tableParts`, its id one
past the workbook's largest, a filter over the whole range (the header
row's buttons, the table's own: the sheet's filter is not touched), no
totals row, and the stripes Excel gives a new table. No cell's value or
format changes. `name` follows the defined-name rules (`help
table.add`) and is unique among the workbook's tables and defined
names, ignoring case (`operation_failed` at `name`, `detail` `table
Sales` or `name Sales`). With `header` (the default) the first row is
the header row and `at` has at least two rows: each header cell holds
text, not empty, and no two the same ignoring case; a header cell that
is empty, holds a number, a boolean, an error, a date or a formula, or
repeats an earlier one is `operation_failed` at `at` (`detail` `header
Budget!B1`). The column names are the header texts, stored as Excel
stores them (a line break as `_x000a_`). `header` `false` makes a table
without a header row (no filter), its columns named `Column1`,
`Column2`, and so on. `style` is a table style the workbook already
names: its default table style (`tableStyles@defaultTableStyle`), its
own table styles, or one its tables use; any other is
`operation_failed` at `style` with the list (the tool holds no list of
Excel's built-in styles yet). Left out, the table takes the workbook's
default table style, or none when the workbook names none. A range that
meets another table (`detail` `table Sales`), merged cells (`detail`
`merged cells Budget!A1:B2`), the sheet's filter (`detail` `auto_filter
Budget!A1:C10`; `range.delete_auto_filter` removes it), a multi-cell
array formula, a data table or a pivot table is `operation_failed` at
`at`, and so is a sheet that is not a worksheet and a Strict workbook.
A table of that name already at `at`, with the same header setting (and
the same style, when `style` is given), is a no-op, so a table `read`
lists, sent back as `table.add`, writes nothing. `changed` lists the
new table as `read` lists it, with its `id` (`table:Sales`).
`table.delete` turns a table back into a plain range, as Excel's
Convert to Range does: the table part, its relationship, its override
and its `tablePart` go (the `tableParts` element with the last); the
cells keep their values, formulas and formats, and `deleted` lists the
table (`table:Sales`). Structured references are not rewritten, so a
table something refers to is `operation_failed` at `at`, `detail` the
first found: a defined name (`name Total`), a cell formula (`formula
Budget!B2`, row by row, sheets in tab order; inside the table a
reference without a table name, `[@Qty]`, counts), a conditional
format or data validation formula (`conditional format sheet:Budget`),
a formula in a sheet's extension list, another table's column formula
(`table Other`), a pivot cache whose source is the table, and any table
of a workbook with slicer or timeline caches. A table whose filter has
criteria (`detail` `auto_filter table:Sales`: the rows they hide would
stay hidden) and one linked to a query (`detail` `query table`) are
`operation_failed` too; an unknown table is `not_found`. A table added
and deleted in one plan writes nothing. Row and column inserts and
deletes treat a new table as any other (`help row.insert`); `help
table.add` and `help table.delete` list the refusals.

`sheet.reorder` moves a tab; sheet-scoped names and the active sheet
stay with their sheets, and a move that leaves the order as it was is
a no-op. Formulas are not rewritten: a 3-D reference (`Jan:Mar!B2`)
covers the sheets between its ends in the new order, as in Excel, so a
move into, out of or across a span reports `stale-values` (as does a
move in a workbook with a worksheet that cannot be read).

`sheet.duplicate` copies a worksheet.
The copy is the sheet as the plan's earlier operations
left it: its cells (values, formulas, styles by index), rows and
columns, merges, views (no view of the copy is selected:
`tabSelected` is dropped, and the source keeps its own), conditional
formats, validations, filter, hyperlinks (a URL's relationship keeps
its id), page and print settings (a printer settings part is copied
to a new part beside it) and extension lists, all as stored. Its code
name (`sheetPr@codeName`) is dropped, as a code name is unique in a
workbook, and every per-object GUID of the sheet (`xr:uid`,
`xr2:uid` and `xr3:uid` on any element, an `x14:cfRule`'s id and the
`x14:id` that names it) is fresh, one fresh GUID per source GUID so
that objects naming each other still match; an extension's `uri` and a
custom view's `guid` stay. Formulas are copied as they are: a reference to the source
by name (`=Budget!A1` on the copy) still reads the source, as in
Excel, and an unqualified one reads the copy. Each sheet-scoped name
of the source is copied with every attribute, scoped to the copy, and
its references to the source alone name the copy
(`_xlnm.Print_Area`, `_xlnm._FilterDatabase` and the sheet's own
names point at the copy; a 3-D span, another workbook and text in
strings are kept). The copy is visible, goes right after `at`, or
before or after `to` with `position`, and is added at the first free
`xl/worksheets/sheetN.xml`; names by tab index follow as for
`sheet.reorder`. A copy that lands inside a 3-D span (`Jan:Mar!B2`)
reports `stale-values`; a copy holding formulas drops the calculation
chain (its cells are not in it) without asking for recalculation.
`changed` lists the copy (`sheet:Copy`, `formulas_adjusted` 0) and
each copied name; `as` names the copy. A name in use (ignoring case)
is `operation_failed` at `name`, an unknown `at` or `to` `not_found`.
It is `operation_failed` at `at`, `detail` the construct, for a sheet
that is not a worksheet, a workbook with a VBA project, a sheet
holding any part but printer settings (a table, a drawing or chart,
comments or a VML drawing, a pivot table, a form or ActiveX control,
a background picture, an OLE object, anything unknown: names must be
unique or a part is shared, which the tool does not model yet), a
hyperlink stored as a relationship to a part of the package, and a
sheet-scoped name whose formula names the sheet and does not lex; a
relationships part that cannot be read is `unreadable_target`.
A copy does not carry its source's defects: a sheet in which the
integrity check finds a defect (an empty `tableParts`, a shared
string or style index out of range) copies into an output the gate
refuses with `invalid_output`, `detail` the finding in the copy's
part.

`sheet.delete` deletes a sheet with what only it holds (its drawings,
charts, images, comments, VML and tables; a part another sheet or the
workbook also uses stays) and is listed in `deleted` with its own
sheet-scoped names. A
reference to it elsewhere becomes `#REF!` as a whole (`=Gone!A1+1` is
`=#REF!+1`, as Excel stores it), in cell formulas on every other
sheet, conditional formatting and data validation formulas, and
defined names, and so does a reference to one of its tables; each such
cell or name is a `ref-error` hazard and the save reports
`stale-values`. A 3-D span with the sheet at an end narrows to the
sheets that remain (`Jan:Mar!A1` without `Jan` is `Feb:Mar!A1`), and
one with it inside keeps its text but reports `stale-values`; text in
strings (`INDIRECT("Gone!A1")`), hyperlink locations, macro sheet
cells, form controls' cell links and a drawing's text links are left. An
active tab on the deleted sheet moves to the sheet that takes its
place, or the nearest visible one, and selects it. It is
`operation_failed` (path `at`, `detail` the construct) for the only
sheet, the last visible one, a workbook with a VBA project, a sheet
that holds a pivot table, slicer, timeline or another part the tool
does not model, a relationships part that cannot be read, a chart or
chartEx on another sheet or a pivot cache that reads the sheet (or one
of its tables), another table's calculated-column or totals-row
formula that does, slicer or timeline caches when the sheet has
tables, another sheet's extension list that names it, and a reference
it cannot rewrite into a valid formula; it is `unreadable_target` when
a table of the sheet cannot be read (references to it could not be
found); `help sheet.delete` lists them. An earlier op's units on the
sheet leave `changed`, its `ref-error` hazards there leave `hazards`,
and an alias to it leaves `aliases`.

A structural op (`row.*`, `column.*` insert and delete, `sheet.rename`)
adjusts the references that point at what it moved, from a closed list
(`help <op>` gives it): cell formulas on every sheet, defined names,
merges, and the other references the help lists. A shift that would
cut a construct the tool cannot adjust (a pivot table, a multi-cell
array formula, a data table, a table crossed by a column shift, an
extension list reference at or after the shift, or a reference to the
sheet from another workbook) is refused with `operation_failed`, and
`detail` names the construct. Anything not on either list is never
touched. Conditional-format and data-validation formulas are relative
to the top-left cell of their range, as Excel keeps them: when a delete
removes that cell, they are re-anchored at the range's new top-left
cell, so each remaining cell keeps referring to what it referred to,
and only a reference into the deleted rows or columns becomes `#REF!`
(a `ref-error` hazard).

**vsdx**:

| Noun | Operations |
| --- | --- |
| `object` | `object.add`, `object.set`, `object.move`, `object.delete`, `object.duplicate`, `object.reorder` |
| `text` | `text.set`, `text.replace` |
| `prop` | `prop.add`, `prop.set`, `prop.delete` |
| `page` | `page.add`, `page.rename`, `page.delete`, `page.reorder`, `page.set` |
| `group` | `group.create`, `group.ungroup` (pptx's names and fields) |
| `document` | `document.set_properties` (Core properties, below) |

Layers are written by `page.set` `layers` (the page's list) and by
`object.set` and `object.add` `layers` (an object's membership); below,
Layers.

| Op | Fields |
| --- | --- |
| `object.add` (vsdx) | `at` (a page or group), `as`, `name`, `fill`, `line`, `html`, `hyperlinks` (below, Hyperlinks; also on a picture), `layers` (below, Layers; any kind), and one of: `master` (an address, `master2`, or the master's name as `read` shows it) with `box` or `pin` (`[x, y]`, the centre) for a 2-D master, or `from`/`to`/`from_glue`/`to_glue` for a 1-D master such as Dynamic connector; `geom` (`rect`, `ellipse`) with `box` or `pin`: a master-less shape with four connection points, 1 top, 2 right, 3 bottom, 4 left; `geom` (`polyline`, `curve`) with `points` and optionally `closed` (below, Paths): a master-less path with no connection points, placed by its points, not `box` or `pin`; `kind: "connector"` with `from`, `to`, `from_glue`, `to_glue`: a master-less straight connector, point glue only (whole-shape glue needs the Dynamic connector master); `kind: "picture"` with `image` (a file path, below) and `box` or `pin`, and optionally `crop` and `name`: a picture, with no `fill`, `line`, `html`, `shadow`, `text_block` or connector fields (`invalid_operation` at the field). `shadow` and `text_block` (below, Text blocks) are accepted with `master` and `geom`, and `text_block` also with `kind: "connector"`. No `rot`, `flip_h`, `flip_v` (set them with object.set). `pin` is input only (`read` shows `box`): with `pin` and no `box`, a `geom` shape is 72 x 72 pt, and a master instance takes the master's size: it stores only its pin and inherits the rest, which Visio accepting is **Visio unconfirmed (VE1)**. `master` by name matches `name` or `name_u` as `read` shows them; an address (`master2`) is taken as an address first, and when several masters share a name the first in stored order is used |
| `object.set` (vsdx) | `at`, and at least one of `box`, `rot`, `flip_h`, `flip_v`, `name`, `fill` (`"none"`, `{"hex":"#RRGGBB"}` or a pattern fill, below), `line` (`"none"` or `{w, color, dash}`; `color` is `{"hex":"#RRGGBB"}` as `read` shows it, or the bare string `"#RRGGBB"`; `dash` the LinePattern number, as a number or the string `read` shows; and on a connector `begin` and `end`, below), `shadow` (`"none"` or `{color, transparency, offset}`, below), `text_block` (`{valign, margins, background}`, below), and for a connector `from`, `to`, `from_glue`, `to_glue`; for a picture `image` and `crop`. `hyperlinks` (below, Hyperlinks) on any object but a guide. `layers` (below, Layers). No `html` (use text.set) |
| `object.move` (vsdx) | `at`, `dx`, `dy` (each defaults to 0) |
| `object.delete` (vsdx) | `at`. Connectors glued to the deleted shape lose that glue (their Connect rows and glue formulas are removed) and keep their end where it was; they appear in `changed`. The comments, data links and validation issues of the deleted shapes are removed with them. A new shape never takes an ID that something in the drawing still names. A formula or hyperlink elsewhere that names a deleted shape or page is kept as written and reported (`dead-reference`, §4) |
| `object.duplicate` (vsdx) | `at` (a shape, group, connector or picture), `as` (names the copy), `dx`, `dy` (each defaults to 0: the copy is moved by them as object.move moves it). Rules below, Duplicating objects |
| `object.reorder` (vsdx) | `at`, `to` (`front`, `back`, or an object of the same parent with `position`) |
| `text.set` (vsdx) | `at` (a shape), `html`, `delete` (field addresses, §7) |
| `text.replace` (vsdx) | `at` (a shape or a page), `select`, `with`, `occurrence` or `all` |
| `prop.add` | `at` (a shape), `name` (the row name: ASCII letters, digits and `_`, not starting with a digit; anything else is `invalid_operation` at `name` before the document opens; rows a file already has with other names are read, set and deleted by their address), `type` (`string`, `number`, `boolean`, `date`, `duration`, `currency`, `fixed_list`, `variable_list`), `label`, `value`, `format`. The stored type codes and value forms for `boolean`, `date`, `duration` and `currency` are **Visio unconfirmed (VE9)** |
| `prop.set` | `at` (`page0/s5/prop:Cost`), `value` |
| `prop.delete` | `at` (a row) |
| `page.add` | `name`, `as`, `size`, `orientation`, `background` (`true`: the new page is a background page), `background_page` (a background page's address: the new page uses it), and `at` (another page) with `position` (`before`, `after`): the two go together; with neither, a foreground page is added after the last foreground page and a background page at the end. A new page is 8.5 x 11 in portrait unless `size` or `orientation` says otherwise |
| `page.rename` | `at`, `name`. What names the page by its name follows it: `Pages[Name]!` and the pages of `GOTOPAGE` and `HYPERLINK` in formulas, and the `sub_address` of hyperlinks into the drawing, on pages, in masters and in the document. The shapes and pages rewritten are in `changed` |
| `page.delete` | `at`. Refused for a page another page names as its background or associated page. The comments, data links and validation issues on the page go with it, and so do the pictures and embedded documents nothing else uses (below, Pictures) |
| `page.reorder` | `at`, `to` (another page), `position` |
| `page.set` | `at`, and at least one of `orientation` (`portrait`, `landscape`), `size` (`[w, h]`), `background` (`true`, `false`), `background_page` (a background page's address, or `"none"`), `layers` (the page's layers, below, Layers) |

**vsdx** rules:

- **Glue.** `from_glue`/`to_glue` is `"s12:3"` (connection point 3 of
  object 12; points count from 1), `"s12:top"` (or `right`, `bottom`,
  `left`: the point nearest the middle of that side of the shape's box as
  it stands, rotated and flipped; stored and shown as its number),
  `"s12"` (the whole shape: Visio's dynamic glue, which
  needs only the target's pin, so any shape can be glued to), an
  alias with or without a point or side (`"$box:2"`), or `"none"`. The
  shape's address on the connector's page (`"page0/s12:3"`) is taken as
  well; glue stays on one page, so one on another page is `not_found`. A
  point nearer the shape's centre than a side, or on a corner, is on no
  side; a side no point is on and a number the shape lacks are
  `not_found`, and `:0` is `invalid_operation`; the error lists the
  points the shape has, each with its number and side ("it has 1 top, 2
  right"). Point glue works
  on every connector. Whole-shape glue works on a connector
  from a master that stores Visio's dynamic glue cells (Dynamic
  connector); on a master-less connector it is refused
  (`operation_failed` at the glue field; the hint gives a side instead,
  and the Dynamic connector master when the drawing has it), because no Visio-authored file
  shows those cells on a master-less shape. Whole-shape glue is
  written in the form Visio stores; that Visio re-walks it when a
  glued shape moves, and reroutes a dynamic connector whose ends
  changed, is **Visio unconfirmed (VE4, VE13)**.
  `from` with `from_glue` is accepted, as pptx: the end is written at
  `from` and glued; an end off its site is reported as
  `stale-connector` and `stale-values` (Visio moves it to the site
  when it recalculates).
  `from` (or `to`) without its glue field moves the end to the point
  and frees it (its glue formulas and Connect row go), unless the
  point is the end as `read` shows it (in `read`'s rounding): then the
  end keeps its glue and nothing is written, so `read`'s ends sent
  back are a no-op.
- **Connectors** Visio drew are edited when their transform cells are
  constants, inherited, or Visio's standard 1-D forms (`GUARD(...)`,
  `SQRT`, `ATAN2` of the ends), and their ends are constants or glue. A
  free end is placed where asked and the connector's width, pin and
  stored geometry (a straight line) follow it; a dynamic connector's
  route is left for Visio to redraw (Visio unconfirmed, VE4).
- **object.move** moves a 2-D object, or a connector's free ends; a
  glued end keeps its glue and position. A connector glued at both
  ends is refused (set one end's glue to `none` first).
- **Placement range.** A placement number beyond 1e300 in magnitude
  (`box`, `pin`, `from`, `to`, `dx`, `dy`, in the plan's units) is
  `invalid_operation` at its field before the document opens, and a
  move or `box` that would store a position beyond 1e300 in is
  `invalid_operation` at `dx`, `dy` or `box`: past it a shape's place
  cannot be shown in points. A stored shape whose place overflows
  (a hand-edited `PinX` of `1E+307`) is left out of `read` with a
  note at its address (§10), and a page size that overflows is left
  out with a note at the page.
- **Moving a glue target** (object.move, or box, rot, flip_h or
  flip_v on a shape a connector is glued to, or on a group holding
  it) moves the point-glued ends (`"s12:3"`) onto the connection
  point's new position in the same plan: the ends' values, the
  connector's transform and its straight line change, their glue
  formulas and Connect rows are kept, and the connector is in
  `changed`; so does the glued end of a connector inside a moved
  group whose target is outside it. An end so moved is not
  `stale-connector`, and adds no
  `stale-values` unless the connector is dynamic (`"<address>
  route"`: Visio redraws the route) or holds other cells that read
  its ends. Ends left where they were, reported as `stale-connector`
  and in `stale-values` as `"<address> begin|end left stale
  (stale-connector: <reason>)"`, for Visio to move when it
  recalculates. The reasons: `whole-shape glue` (Visio re-walks
  it), `glue to a cell other than a connection point`, `route
  geometry` (the connector's geometry is anything but one straight
  segment, as Visio's routed dynamic connectors are), `transform
  cannot be derived`, `formula vsdx does not evaluate` (the
  connector's transform), `end formula is not the glue its Connect
  row names`, `site cannot be derived`, `site left stale` (the same
  op left the target's Connections cells stale) and `target is a
  moved connector`. Ends glued to a connector the op moved this way
  are not followed in turn (`"<address> moved: ends glued to it
  left stale (stale-connector)"`). That Visio keeps the moved ends without recalculating them
  is **Visio unconfirmed**.
  Glue given without `from`/`to` places the
  end on the site. Glue equal to what `read` shows writes nothing when
  the end already stores Visio's glue formulas; an end glued only by a
  Connect row gets the formulas written and is placed on the site. To
  put a stale end back on its site, send `to` (or `from`) with the
  glue, or set the glue to `none` and then to the site again.
- **Groups.** box or object.move on a group carries its children. A
  resize changes the group's frame and, for a child cell bound to the
  group's size by Visio's formula `Sheet.<group>!Width*k` or
  `Sheet.<group>!Height*k` (what Visio's Group command and
  `group.create` write), sets it to the group's new Width or Height
  times k, so the children scale with the group as in Visio, and
  recomputes the child's dependents; other children keep their stored
  local positions and sizes, which are measured from the group's
  lower-left corner, so their shown `y` changes. `changed` lists the
  group and then every descendant whose shown values changed.
  An axis the resize leaves as it was (a width-only resize leaves the
  height) writes no child cell of that axis, and a resize whose child
  dependents the tool cannot recompute (a formula outside the ones it
  evaluates) is refused, `operation_failed` at `ops[n].box`, naming the
  child and its cells, and writes nothing; it is never applied with
  those cells left stale.
  A member bound that way can itself be moved (object.move, and
  object.duplicate with `dx`/`dy`), given a `box`, or given `from`/`to`
  (a 1-D member): each cell written gets its new value in the group's
  coordinates and its `Sheet.<group>!Width*k`/`Height*k` formula is
  replaced by that value, as a drag in Visio resets those cells'
  formulas; cells not written keep theirs. The member then keeps its
  local place when the group is resized (the rule above for other
  children). `read` shows the member moved by `dx`, `dy` on the page
  whatever the group's rotation and flips. A member cell bound to any
  other formula is refused under the Formulas rule; when it is the
  group-size form but inherited from the member's master (a master
  instance's sub-shape) or naming a shape other than the member's own
  group, the message says which ("bound to a group's size by a
  formula that is inherited from its master ..." or "... that names
  Sheet.<N>, not the member's own group"), `detail` as the Formulas
  rule's.
  That Visio keeps the written value as a drag leaves it is **Visio
  unconfirmed**.
- **Creating and removing groups.** `group.create {at, as, name}`
  groups two or more shapes (2-D shapes, connectors, pictures,
  groups) of one container, the page or one group, as Visio's Group
  command does (corpus survey):
  - The group is a `Type="Group"` shape with no geometry, styles 3,
    its box the bounds of its members (each 2-D member's box corners,
    each 1-D member's ends; at least 0.01 in a side), its pin at the
    centre (`LocPinX` `Width*0.5`, `LocPinY` `Height*0.5`), no rotation
    or flip, `ResizeMode` 0. It takes the frontmost member's place in
    paint order; the members move into it in their paint order and
    keep their IDs, addresses, text, data, glue and own formatting (a
    hatch line keeps its weight).
  - Each member's place is stored in the group's space: a 2-D
    member's `PinX`, `PinY`, `Width` and `Height` and a 1-D member's
    `BeginX`, `BeginY`, `EndX` and `EndY` with
    `Sheet.<group>!Width*k`/`Height*k` (k to 12 significant digits),
    except a cell whose formula vsdx does not evaluate (a glued end, a
    connector's `(BeginX+EndX)/2` pin), whose value moves and formula
    stays. `read` shows every member where it was. `changed`: the
    group, then the members; `as` names the group.
  - Refused (`operation_failed` at `at` or `at[i]`): members of
    different containers, the refusals of object.delete (masters,
    stencils, containers and lists and their members, a sub-shape a
    master instance inherits), a scaled page, a member whose
    transform is not derived.
  - `group.ungroup {at}` moves a group's children into its container
    where the group stood and removes it; each child keeps the box (or
    ends) `read` showed, its cells rewritten in the container's space
    and its formulas on the group dropped. It refuses a shape that is
    not a group, a master instance, a group with text, shape data or a
    comment (which would be deleted) and a group a Connect row names.
    `changed`: the children; `deleted`: the group.
  - LibreOffice draws created, resized and ungrouped groups as our
    renderer does (the group page of the render comparison matches to
    0.00%). That Visio reads the written groups as its own, and that
    double-clicking a member edits its text (the default
    `IsTextEditTarget` with no `GroupProperties` section), is
    **Visio unconfirmed (VE22)**.
- **Duplicating objects.** `object.duplicate {at, as, dx, dy}` copies
  a shape, connector, picture or group (with everything inside it) on
  its page:
  - The copy stands just in front of the original in paint order, in
    the same container. Every copied shape gets a new ID, the page's
    largest plus one onward in document order, so the copy's address
    is the page's next free one (the top-level copy first, then its
    descendants). A copied `UniqueID` gets a new GUID. Everything
    else is copied as stored: `Master`/`MasterShape`, `Name`/`NameU`
    (the copy keeps the original's names; Visio's own Duplicate
    renames, which is **Visio unconfirmed (VE23)**), cells and
    formulas, sections (shape data, geometry, connection points),
    text and styles. A picture's copy uses the same image part.
  - Formulas follow the copy: a `Sheet.<N>!` reference to a shape
    inside the copy is rewritten to that shape's copy (a child's
    `Sheet.<group>!Width*k`, a connector's glue formulas to a copied
    shape); references to shapes outside the copy, `ThePage!` and
    `TheDoc!` are kept.
  - Glue: a Connect row between two copied shapes is copied with the
    new IDs, so a copied group keeps its inner connections. Glue from
    a copied connector to a shape outside the copy is not copied:
    that end is left free where it is, as object.delete frees ends
    (the glue formulas go, the values stay). Glue from outside to the
    original is not copied to the copy.
  - With `dx` or `dy` the copy is then moved as object.move moves it,
    with object.move's refusals and hazards, reported at `at` with
    the copy's address in the message.
  - `changed`: the copy, then every copied descendant; `as` names the
    copy, so later operations in the plan can write `$name`.
  - Refused (`operation_failed` at `at`): masters and stencils;
    containers, lists and callouts and their members, the copied shape
    or any shape inside it; a sub-shape a master instance inherits
    (duplicate the instance); an OLE object or ink (a Foreign shape
    that is not a picture), anywhere in the copy; a copied shape whose
    ID another shape on the page shares (references to it would be
    ambiguous); a formula in the copy that names a shape other than by
    `Sheet.<N>!` (it could not follow the copy); glue from a copied
    shape to a shape outside the copy by a cell other than a
    connector's begin or end (a control handle). A copy of a shape
    with a defect the integrity check reports (such as a style that
    does not exist) would add that defect again, and is refused as
    `invalid_output`.
- **Line ends.** `line.begin` and `line.end` are the arrowheads at a
  connector's `from` and `to` ends (Visio's Begin and End). Each is
  `"none"` or `{"arrow", "size"}`:
  - `arrow` is a name from the closed table, or the stored index as a
    string for an index the table does not name:

    | Name | Stored index | Grounding |
    | --- | --- | --- |
    | `none` | 0 | Visio-authored files |
    | `triangle` | 4 | drawn as a filled triangle by LibreOffice; stored by non-Visio writers only: **Visio unconfirmed (VE15)** |
    | `stealth` | 5 | stored by Visio; drawn as a notched filled arrow by LibreOffice: appearance **Visio unconfirmed (VE15)** |
    | `dot` | 10 | drawn as a filled circle centred on the line's end by LibreOffice (libvisio's marker 10); not stored by a corpus file: **Visio unconfirmed (VE15)** |

    Visio's built-in arrowheads are the indexes 0 to 45 (Microsoft's
    BeginArrow cell reference: 0 is no arrowhead, 1 to 45 the Line
    dialog's arrowheads, which it does not name). A plan may write the
    four names and any index `"0"` to `"45"` as a string in plain
    decimal (`"13"`, not `"013"` or `"13.0"`); `"4"` is the same write
    as `triangle` and `"10"` as `dot`, and `read` shows the index for
    every other arrow.
    No other index is given a name: none can be derived from a source
    (a name is added to the table, additive §11, when one is). Any
    other value is `invalid_operation` at the field, hint: the names
    and the index range, unless it equals what `read` shows for that
    end (a stored index outside 0 to 45, which `read` shows as
    stored), when it writes nothing.
  - `size` is the stored size number, 0 to 6 (Microsoft's
    BeginArrowSize reference lists 0, very small, to 6, colossal; the
    corpus shows 0 to 3). Left out, the effective size is kept and
    nothing is written.
  - On input a bare name (`"end": "triangle"`) is shorthand for
    `{"arrow": "triangle"}`; `read` always shows the object.
  - A value equal to what `read` shows writes nothing; a different
    one is stored on the shape (`BeginArrow`, `EndArrow`,
    `BeginArrowSize`, `EndArrowSize`). The Formulas rule applies: an
    end whose arrow cell is bound to a formula vsdx does not evaluate
    (a master's `GUARD(0)`) is refused. A themed arrow may be
    overridden.
  - They apply to connectors (any 1-D shape, with or without a
    master, the Dynamic connector included) and to open paths (Paths,
    below). On any other shape `begin` or `end` is `operation_failed`
    at the field: Visio draws line ends on open paths, and vsdx
    derives that a 2-D shape's path is open only for the path form it
    writes.
  - Arrow cells may be written while `line` is `"none"`; nothing is
    drawn until the line has a pattern, and `read` shows no `begin` or
    `end` on a line that is `"none"`.
  - A connector added with `kind: "connector"` has no arrowheads
    unless the plan gives them.
- **Shadows.** `shadow` on object.add and object.set is `"none"` or
  `{"color", "transparency", "offset"}`: `color` as `line.color`
  (`{"hex":"#RRGGBB"}` or the bare string); `transparency` a number
  from 0 (opaque) to 100, in percent; `offset` `[dx, dy]` in points
  (or the plan's units), y down, so `[2, 2]` is a shadow below and to
  the right.
  - `"none"` stores `ShdwPattern` 0 on the object. An object value
    stores `ShdwPattern` 1, `ShdwForegnd`, `ShdwForegndTrans` (the
    percent as a fraction), `ShapeShdwType` 1 and
    `ShapeShdwOffsetX`/`ShapeShdwOffsetY` (inches, y up), the cells
    and values of the corpus's shadowed shapes. Only cells whose
    shown value differs are written.
  - On an object that shows no shadow, all three members are
    required: vsdx supplies no default colour or offset. A missing
    one is `operation_failed` at `shadow`, naming it (it depends on
    the document, so it is not a plan-shape error). On an object
    that shows one, members left out keep their value.
  - Blur, the oblique and scaled shadow types and the page's default
    shadow (`ShdwOffsetX`, `ShdwOffsetY`, `ShdwType` on the page
    sheet) are not written; `ShapeShdwShow` is never touched.
  - Applies to kinds `shape` and `group`. On a connector it is
    `operation_failed` at `shadow`; on a picture or kind `other` it is
    `operation_failed` at `at`, as fill and line are.
  - The Formulas rule applies (a master's `GUARD(0)` or
    `THEMEGUARD(…)` on `ShdwPattern` refuses); a themed value may be
    overridden.
  - That Visio shows a shadow for these cells alone, that
    `ShapeShdwType` 1 makes it use the shape's own offsets, and that
    `ShapeShdwShow` does not hide it, are **Visio unconfirmed
    (VE17)**.
- **Pattern fills.** `fill` is `"none"`, `{"hex"}` (a solid fill,
  FillPattern 1; the bare string `"#RRGGBB"` is taken as well, as for
  `line.color`), or `{"pattern", "hex", "bg"}`, a pattern drawn in
  `hex` over the background `bg`, for black-and-white line art:
  - `pattern` is a name from the closed table, or the FillPattern
    number 2 to 24 (a number or its string) for a pattern the table
    does not name. The numbers are the Visio Fill dialog's pattern
    list in order (0 transparent, 1 solid, 2 to 24 patterns, 25 to 40
    gradients; MS-VSDX `FillPattern`); the names follow the dialog's:

    | Name | FillPattern | Fill dialog name | LibreOffice draws |
    | --- | --- | --- | --- |
    | `hatch_up` | 2 | Dark upward diagonal | lines rising to the right, 0.1 in apart |
    | `grid` | 3 | Large grid | horizontal and vertical lines, 0.1 in |
    | `cross_hatch` | 4 | Large outlined diamond | both diagonals, 0.1 in |
    | `hatch_down` | 5 | Dark downward diagonal | lines falling to the right, 0.1 in |
    | `horizontal` | 6 | Dark horizontal | horizontal lines, 0.1 in |
    | `vertical` | 7 | Dark vertical | vertical lines, 0.1 in |
    | `dots` | 8 | Light 20% | a dense triple hatch, 0.05 in (LibreOffice has no dot fill) |
    | `horizontal_fine` | 19 | Dark narrow horizontal | horizontal lines, 0.05 in |
    | `vertical_fine` | 20 | Dark narrow vertical | vertical lines, 0.05 in |
    | `hatch_down_fine` | 21 | Dark narrow downward diagonal | falling lines, 0.05 in |
    | `hatch_up_fine` | 22 | Dark narrow upward diagonal | rising lines, 0.05 in |
    | `grid_fine` | 23 | Small grid | grid, 0.05 in |
    | `cross_hatch_fine` | 24 | Small outlined diamond | a dense triple hatch, 0.05 in |

    Spacing is the pattern's own: no cell scales a pattern, so density
    is chosen by name (`_fine`). That Visio draws each pattern as its
    dialog name says, at what spacing and line weight, and whether it
    prints as vector hatching or a bitmap, is **Visio unconfirmed
    (VE19)**. Names are added (additive, §11) as patterns are
    confirmed.
  - `hex` is the pattern's colour (`FillForegnd`), default `#000000`;
    `bg` the background: a colour (`"#RRGGBB"` or `{"hex"}`, stored as
    `FillBkgnd` with `FillBkgndTrans` 0) or `"none"`, a clear
    background (`FillBkgndTrans` 1), the default, so what is beneath
    shows between the strokes. `bg` without `pattern` is
    `invalid_plan`; a pattern that is neither a name nor 2 to 24 is
    `invalid_operation` at `fill.pattern`, hint: the names.
  - A fill is written whole: a value different from what `read`
    shows stores `FillForegnd`, the background cells (for a pattern)
    and `FillPattern`; an equal value writes nothing. A solid `{"hex"}`
    on a pattern fill makes it solid (FillPattern 1). The Formulas
    rule applies to each cell written.
  - `read` shows a FillPattern from 2 to 24 as
    `{"hex", "pattern", "bg"}`: the name, or the number as a string;
    `bg` `"none"` when the effective `FillBkgndTrans` is 1 or more,
    otherwise the effective `FillBkgnd` (a partial transparency is
    named in `omitted` as `fill.bg`; a background not derived is left
    out, with `fill.bg` in `omitted`, and then a plan must give `bg`
    to send the fill back unchanged). FillPattern 25 to 40 (gradients)
    reads as before, `{"hex"}` of the foreground.
- **Paths.** `geom: "polyline"` or `"curve"` adds a master-less 2-D
  shape drawn through `points`, `[[x, y], ...]` in view points (or the
  plan's units), y down, the frame `box` uses:
  - Its box is the points' bounds; `box` and `pin` are refused with
    it. At least 2 points (3 when `closed`), each two finite numbers,
    spanning a positive width and height (a straight line is
    `kind: "connector"`); when `closed`, a last point equal to the
    first is dropped. Faults are `invalid_operation` at
    `ops[n].points` (a bad point at `points[i]`).
  - `polyline` joins the points with straight segments. `curve` is the
    smooth curve through every point: the uniform Catmull-Rom spline
    (at each point the tangent is a sixth of the chord between its
    neighbours, an end point standing in for its missing neighbour,
    wrapping round when closed), stored as cubic Béziers.
  - `closed: true` returns to the first point and may be filled
    (`fill`, including patterns); an open path (the default) takes no
    `fill` other than `"none"` (`invalid_operation` at `fill`) and
    takes `line.begin` and `line.end` arrowheads, at its first and last
    point, as a connector does (on object.add and object.set; on a
    closed path or any other 2-D shape they are refused as before).
    `line` w, color and dash apply as to any shape.
  - Stored as one Geometry section of relative rows (fractions of
    `Width` and `Height`), so a later `box` scales the path: NoFill 1
    when open and 0 when closed, `RelMoveTo` at the first point, then
    `RelLineTo` per point (polyline) or `RelCubBezTo` per segment
    (curve: `X`, `Y` the end, `A`, `B` and `C`, `D` the control
    points), and for a closed path a last row back at the first point;
    the shape refers to style 3 (Normal) as rect and ellipse do, has
    no Connection section and no text unless `html` is given. These
    rows are MS-VSDX's (`RelMoveTo_Type`, `RelLineTo_Type`,
    `RelCubBezTo_Type`); no Visio-authored sample with
    `RelCubBezTo` is in the corpus, so Visio's drawing of them is
    **Visio unconfirmed (VE20)**. LibreOffice draws them.
  - **Several paths.** `paths: [{"points", "closed"}, ...]` in place
    of `points` and `closed` draws one polyline or curve of several
    paths with one line style, as Visio-authored shapes do (a hatch of
    disjoint lines clipped to a box, with no join along the outline):
    one Geometry section per path, `IX` 0, 1, 2... in order, each in
    the form above with its own NoFill (1 open, 0 closed). Each path
    follows the rules of `points` and `closed` (faults at
    `ops[n].paths[i].points`); the box is the bounds of every path;
    `fill` needs at least one closed path (Visio fills only the closed
    sections); `line.begin` and `line.end` are refused (which path's
    ends they would mark is not defined); `paths` with `points` or
    `closed` is `invalid_operation`. The text block is the box, so a
    shape of several paths carries text and `text_block` as any other.
    `read` shows `paths` (each `{"points"}`, with `closed: true` when
    closed) on a shape of two or more sections in this form, and no
    `points` or `closed`; a single path is shown as `points`, as
    before. LibreOffice and our renderer draw every path (the
    hatch page of the render comparison: 0.13% unmatched).
  - `read` shows, on a master-less shape whose own geometry is exactly
    this form, `geom` (`polyline` or `curve`), `closed: true` for a
    closed path (absent when open) and `points` in the plan's form,
    each relative point placed through the shape's transform as a
    connection site is (so after a resize or rotation the points shown
    move with it). A curve is shown as `curve` only when its control
    points are the spline's through its row ends, so the shown points
    write back the same curve. Any other geometry (Visio's own, rect,
    ellipse, a master instance) shows no `geom`, as before. An open
    path also shows `line.begin` and `line.end` as connectors do.
- **Text blocks.** `text_block` on object.add and object.set (shapes,
  groups and connectors; not pictures, refused like `fill`) is an
  object with any non-empty subset of `box`, `angle`, `valign`,
  `margins` and `background`; members left out keep their value, and
  writing back what `read` shows changes nothing:
  - `box` `[x, y, width, height]` is the block's place on the page in
    view points (or the plan's units), y down, as an object's `box`:
    the rectangle before rotation, its centre where the block's centre
    lands; `angle` is the text's angle on the page in degrees, as
    `rot` is measured (0 is level text, whatever the shape's own
    rotation). They place a label anywhere relative to its shape: a
    region title on its border, an arrow label beside its line (a
    connector's or open path's block is in the same page coordinates),
    a reference numeral at a leader's end. Stored as the text
    transform cells in the shape's local inches: `TxtPinX`, `TxtPinY`
    (the centre), `TxtWidth`, `TxtHeight`, `TxtLocPinX` and
    `TxtLocPinY` (half the size, with Visio's `TxtWidth*0.5` and
    `TxtHeight*0.5`) and `TxtAngle`, every one of them the first time
    a block is placed, as Visio stores moved text. On a shape whose
    `TxtPinX` and `TxtPinY` follow its `Controls.TextPosition` handle
    (Visio's Dynamic connector), the handle's `X` and `Y` are written
    and the pins and the handle's `XDyn` and `YDyn` hold the value as
    inherited caches (`F="Inh"`), as the corpus's Dynamic connectors
    with moved text store it. A part of the box equal to what `read`
    shows (the centre, the size, the angle) keeps its cells, so a cell
    bound to a formula vsdx does not evaluate (a master's
    `TEXTHEIGHT(TheText,TxtWidth)`) refuses only when the plan changes
    it (the Formulas rule, `operation_failed` at `text_block`).
  - `valign` `"top"`, `"middle"` or `"bottom"`: `VerticalAlign` 0, 1, 2.
  - `margins` one number for all four sides or `[left, top, right,
    bottom]` (pptx `text.insets` order, not CSS order) in points (or
    the plan's units), each finite and 0 or more: `LeftMargin`,
    `TopMargin`, `RightMargin`, `BottomMargin`, stored in inches with
    `U="PT"` as Visio stores them. Visio's default (the Normal style)
    is 4 pt.
  - `background` `"none"` (`TextBkgnd` 0), `"#RRGGBB"`, or `{"hex",
    "transparency"}` with transparency 0 to 100 percent: `TextBkgnd`
    `#RRGGBB` and `TextBkgndTrans` the fraction (0 when not given).
    Visio stores a colour index plus one in `TextBkgnd`, so 0 is no
    background; vsdx writes the colour itself. The background covers
    the text and its margins, not the whole block; that Visio draws it
    so, and draws the `#RRGGBB` form, is **Visio unconfirmed (VE21)**.
  - A value outside these is `invalid_operation` at the member; an
    unknown member, `{}` or another JSON kind is `invalid_plan`. The
    Formulas rule applies to each cell written.
  - `read` shows `text_block` `{"box", "angle", "valign", "margins",
    "background"}` (`box` when the shape or its master stores a text
    transform cell, `angle` when it is not 0),
    each member from the effective cell (shape, master, style), when
    the shape or its master stores one of the cells (values from the
    style sheets alone are not shown, as `html` shows only the text's
    own formatting); the origin is `origins.text_block`, and a themed
    or unparsable member is left out with `text_block.<member>` in
    `omitted`. A `TextBkgnd` no sheet stores is left out.
  - The text block itself is the shape's box unless the shape stores
    `TxtWidth`, `TxtHeight`, `TxtPinX`, `TxtPinY`, `TxtLocPinX`,
    `TxtLocPinY` or `TxtAngle` (Visio's default formulas), including
    for a closed `polyline` or `curve` given `html` (a diamond holds its
    own label).
  - LibreOffice (`render --renderer libreoffice`) draws `valign`,
    `margins`, and a placed and turned `box` on rectangles, connectors
    (master-less and Dynamic connector) and paths; it draws a
    background only behind the letters, opaque (it ignores
    `TextBkgndTrans`), which is enough to clear a border under a
    region title but not the margins around it. `--renderer svg` draws
    all of them as above, the background over the text and its
    margins. Measured on LibreOffice 26.2.
- **Text runs.** Text a plan writes (object.add `html`, text.set) is
  stored as Visio stores it: Character and Paragraph rows numbered in
  text order from 0, one row for each stretch of one format, each
  `cp`/`pp` marker used once, and every row holding the same cells
  (Character: `Font`, `Color`, `Style`, `Size`, `Strikethru`;
  Paragraph: `IndFirst`, `IndLeft`, `IndRight`, `SpLine`, `SpBefore`,
  `SpAfter`, `HorzAlign`, `Bullet`, `BulletStr`), a value the HTML
  does not set holding the inherited value with `F="Inh"`, Visio's
  form for an inherited cell, which `read` does not show as
  formatting. `html` reads back unchanged. LibreOffice 26.2 still
  draws a shape's whole text in its last row's formatting, Visio's
  own files included (`documentdriver vsdx help render`).
- **Pictures.** `image` names a local image file: a path, absolute
  or relative to the working directory (never to the plan file, also
  when the plan is `-`), read as the operating system resolves it
  (symbolic links are followed), exactly as pptx `image`. It is the
  caller's path: confining it is the caller's job (§5). A value that
  starts with `/` and names a media part of the drawing as `read`
  shows it (`/visio/media/image1.png`) is that part; a value naming
  both a part and an existing file is refused (`invalid_operation`),
  as pptx.
  - The files a plan names are read and checked with the rest of the plan,
    before the document opens, and every fault comes back together with
    the plan's other faults, at `ops[n].image`: a file that is missing, unreadable or
    not a regular file is `io`; a file over 16 MiB (checked from its
    size, before it is read), a format other than PNG or JPEG (from
    the bytes' signature, never the name), a header that does not
    decode, or a pixel width or height over 16,384 is
    `invalid_operation`. A plan's files together may hold at most
    64 MiB. `--dry-run` reads and checks them too. (pptx reads its
    file when the op runs and has no size limit; the limits are new
    here.)
  - `object.add` `kind: "picture"` needs `image` and `box` or `pin`.
    With `pin` the picture is its pixel size at 96 pixels per inch
    (0.75 pt per pixel). `box` is taken as given: the aspect ratio is
    the plan's. An added picture
    stores LinePattern 0 and FillPattern 0 itself and refers to no style
    sheet (the schema's LineStyle, FillStyle and TextStyle are optional),
    so it reads `fill` and `line` "none" in any drawing. It has no
    connection points.
  - `object.set` `image` replaces the picture's image and keeps its
    box, rotation, flips, crop and every other cell. An `image` equal
    to the part shown, or a file whose bytes equal that part's, writes
    nothing.
  - `crop` is `[l, t, r, b]`, the part of the image cut off at each
    side in percent of the image, as pptx: each from 0 to under 100,
    `l + r` and `t + b` under 100. It is stored in the picture's
    `ImgOffsetX`, `ImgOffsetY`, `ImgWidth` and `ImgHeight` cells as
    formulas of the corpus's form (`Width*k`, `ImgWidth*k`), so a
    later resize keeps the crop: `ImgWidth = Width*100/(100-l-r)`,
    `ImgOffsetX = ImgWidth*(-l/100)`, `ImgHeight =
    Height*100/(100-t-b)`, `ImgOffsetY = ImgHeight*(-b/100)`.
    `[0, 0, 0, 0]` is no crop (`Width*1`, `ImgWidth*0`). That Visio
    crops by these cells in this sense is **Visio unconfirmed
    (VE18)**. There is no separate scale: the box is the scale.
  - Media: bytes whose SHA-256 equals a part under `/visio/media/`
    with the same content type reuse that part; otherwise a new part
    `/visio/media/imageN.<ext>`, N one more than the largest `imageN`
    there or targeted by any relationship of the package (numbered
    across extensions). The page part gets one relationship of the
    image type to the part, reused by every picture of that image on
    the page, with a relative target (`../media/image3.png`). The
    content-type `Default` for the extension is added when the
    drawing has none (an `Override` only when a `Default` gives
    another type). The written form is the Visio-authored JPEG
    picture's (`ForeignData ForeignType='Bitmap' CompressionType='JPEG'`,
    media `imageN.jpeg`, `<Default Extension="jpeg"
    ContentType="image/jpeg"/>`); PNG takes the same form with
    `CompressionType='PNG'`, `imageN.png` and `image/png`.
  - A replaced or deleted picture (the object, or any picture in a
    deleted group) releases its media: the page's relationship is
    removed when no shape of the page uses it, and the part when no
    relationship in the package targets it. A deleted embedded document
    and a deleted page release their parts in the same way, with the
    parts only those refer to. When a relationships part cannot be read,
    the parts stay. `parts` lists what is removed.
  - A picture that a master instance inherits (a picture with
    `MasterShape` inside an instance) is refused for `image` and
    `crop`. EMF, SVG, GIF
    and other formats are read (kind `picture`) and not written.
  - That Visio opens a drawing with a picture vsdx added is covered by
  §9's label; that Visio accepts the stored form is **Visio unconfirmed
  (VE18)**. Every picture write is checked against the MS-VSDX schema
  and imported and drawn by LibreOffice in the tests.
- **Hyperlinks.** `hyperlinks` on object.set and object.add is the
  list `read` shows in `hyperlinks` (§8): `[{name, address,
  sub_address, description, extra_info, frame, sort_key, new_window,
  default, invisible}, ...]`, every member optional, text members
  strings and the last three booleans. It replaces the shape's own
  Hyperlink section; `[]` removes it.
  - `name` is the row name (ASCII letters, digits and `_`, not
    starting with a digit); left out, a hyperlink is named `Row_<n>`
    by its 1-based place in the list, as Visio names the rows it
    adds. Two hyperlinks of one list with the same name are
    `invalid_operation` at the second.
  - `address` is a URL whose scheme is `http`, `https`, `mailto` or
    `tel` (any case), or a file path: no scheme (relative, rooted, or
    UNC `\\server\share`), or a drive letter path (`C:\`, `C:/`).
    Any other scheme (`javascript:`, `vbscript:`, `data:`, `file:`,
    ...) is `invalid_operation` at `hyperlinks[i].address`, before
    the document opens, even when it is what `read` shows (leave
    `hyperlinks` out to keep such a link). `sub_address` is a place
    in the target, a page name or `page/shape`, as Visio stores it;
    no member may hold a control character.
  - Each hyperlink is stored as a full row of the nine cells in the
    order Description, Address, SubAddress, ExtraInfo, Frame,
    SortKey, NewWindow, Default, Invisible (booleans `0` or `1`).
    That Visio reads the rows as vsdx writes them and follows the
    links is **Visio unconfirmed (VE24)**; no corpus file stores a
    Hyperlink section.
  - The list `read` shows, sent back (same names, members and order),
    writes nothing, whether its rows are the shape's own or its
    master's, and on any object a page holds, containers included.
  - Refused, `operation_failed`: a different list on a shape whose
    master shape stores Hyperlink rows (at `hyperlinks`: replacing or
    hiding a master's rows on an instance is pinning an inherited
    value, §12); a shape whose own Hyperlink cells are bound to
    formulas (the Formulas rule, at `hyperlinks`, `detail`
    `Hyperlink.Row_1.Address F=...`); a guide, a container, list or
    callout, a master or stencil shape (at `at`).
  - `changed` lists the object.
- **Layers.** A page's layers are its Layer rows; an object belongs to
  the layers its LayerMember cell names by index. Both are written in
  `read`'s forms (§8).
  - `page.set` `layers` is the page's list as `read` shows it,
    `[{id, name, index, visible, print, lock, color}, ...]`. An entry with
    `index` is that layer: a different `name` renames it (its index,
    so its members, stay; the stored universal name follows, as
    page.rename sets `NameU`), and `visible`, `print`, `lock` and
    `color` set it; a member left out keeps its value; `id` is taken as `read`
    shows it and not used. An entry without `index` is a new layer,
    added after the others: `name` is needed, `visible` and `print`
    default to true and `lock` to false, and the row is stored as
    Visio writes one (Name, Color 255, Status 0, Visible, Print,
    Active 0, Lock, Snap 1, Glue 1, NameUniv the name, ColorTrans 0).
    Its index is one past every kept layer and every index an object
    of the page names: a stored index with no layer row, which `read`
    leaves out with a note, never comes to mean the new layer. A
    layer the list leaves out is deleted; `[]` deletes them all. The
    objects on a deleted layer leave it: the layer's index is taken
    out of each object's own LayerMember (`"0;1"` becomes `"0"` when
    layer 1 goes; `""` when it was the object's only layer).
  - The list's order is the layers' order. While the kept layers stay
    in `read`'s order, new layers come last and only the last layers
    are deleted, every kept layer keeps its index. A list in another
    order (a kept layer before one `read` shows before it, or a new
    layer before a kept one), or one that deletes a layer below one
    that stays, renumbers the page's layers: the layer at place `i` of the list
    gets index `i`, the Layer rows are stored in that order, and every
    object of the page whose LayerMember names a renumbered layer has
    it rewritten, so that every object stays on the same layers by
    name (`"0;1"` becomes `"1;0"` when the two layers swap). `read`
    then shows the new indices; addresses, which name layers, do not
    change. Refused at `layers` (`operation_failed`), and found before
    anything is written: an object whose membership the renumbering
    or a deletion changes but which takes it from its master (naming up to ten:
    rewriting it would pin it on each object; set their layers with
    `object.set` first), whose own LayerMember is bound to a formula
    (the Formulas rule), or which is a container, list or callout; an
    object that names an index with no layer row below the new number
    of layers (renumbering would make it name another layer).
  - `color` is the layer's colour, which Visio draws the layer's
    shapes in instead of their own (the Layers section's Color and
    Transparency cells): `"none"` (no layer colour, the shapes keep
    their own; stored as Color 255, the value Visio stores for it),
    `"#RRGGBB"`, or `{"hex": "#RRGGBB", "transparency": t}` with `t`
    from 0 (opaque, the default) to 100 percent, as `read` shows it.
    A colour is stored as Color `#RRGGBB` and ColorTrans the percent
    as a fraction; only cells whose shown value differs are written
    (the same colour stored as an index writes nothing). A new layer
    has no colour unless given one. A hex that is not `#RRGGBB`,
    another string, or a transparency outside 0 to 100 is
    `invalid_operation` at the member; an object without `hex`, an
    unknown member or another JSON kind is `invalid_plan`. That
    Visio draws a layer's shapes in a colour vsdx writes, including
    the transparency fraction, is **Visio unconfirmed (VE26)**;
    `read --format svg` and `render` do not apply layer colours.
  - `object.set` and `object.add` `layers` is the object's
    membership as `read` shows it: layer addresses of the object's
    page (`page0/layer:Connector`, or `$name/layer:Connector` for a
    page an earlier op added), stored in the object's own
    LayerMember as the layers' indices in the list's order, joined by
    `;` (`"1;0"`), Visio's form; `[]` stores `""` (on no layer). A
    membership the object inherits from its master is overridden on
    the object, as any other cell (§3, values equal to `read`'s write
    nothing). `page.set` before `object.set` in one plan can add a
    layer and put objects on it.
  - `read`'s list sent back writes nothing: the page's layers (same
    indices in order, members equal), and an object's layers in any
    order, stored or inherited, on any object a page holds.
  - Faults before the document opens (`invalid_operation` at the
    member): a name with a control character, or an empty name on a
    new layer (an existing layer stored with an empty name keeps it:
    `read` shows `"name": ""` and the address `page0/layer:`, both
    taken back; giving a layer that has a name an empty one is
    refused, `operation_failed` at `layers[i].name`); a
    negative index or one given twice; a new layer with no name; an
    item of an object's `layers` that is not a layer address, or one
    given twice.
  - Refused (`operation_failed` unless given): an index the page has
    no layer with (`not_found` at `layers[i].index`); a new or changed
    name another layer of the page has, as `Name` or universal name,
    ignoring case (`layers[i].name`); a membership the renumbering or
    a deletion cannot rewrite (above); a page whose Layer section has rows
    `read` does not show (deleted, or with no Name; `layers`); a layer
    cell to write, or the object's own LayerMember, bound to a formula
    (the Formulas rule); a layer of another page or a layer the page
    lacks in an object's `layers` (`layers[i]`; the latter
    `not_found`); a container, list or callout (`at`), as for every
    write.
  - `changed` lists the page (page.set) or the object; page.set also
    lists every object whose `layers` read shows differently (an
    object on a deleted layer, which leaves it, or on a renamed one,
    which shows the new name; a reorder changes no object's `layers`).
    `deleted` lists the address of each layer deleted and the old
    address of each layer renamed (`page0/layer:Flowchart`), when the
    input had it and the output has no layer of that name (§4). A
    hidden
    layer's objects are not drawn by `read --format svg` and `render`
    (both renderers), as Visio hides them. That Visio reads the layers
    and memberships as vsdx writes them, including a new layer's index
    past a dangling one, is **Visio unconfirmed (VE25)**.
- **Background pages.** A page is a foreground page or a background
  page (`background`); a page of either kind may use one background
  page (`background_page`).
  - `page.set` `background_page` with a page address makes `at` use
    that page; `"none"` removes the use. `page.set` `background`
    `true` makes `at` a background page, `false` a foreground page.
    `page.add` takes both for the new page. A value equal to what
    `read` shows writes nothing.
  - When `background` changes the page's kind, the page moves in the
    stored order so that foreground pages stay before background
    pages: a page made a background goes to the end, a page made
    foreground goes after the last foreground page. `page.add` with
    `at` and `page.reorder` are refused when they would put a
    foreground page after a background page or a background page
    before a foreground page. A drawing that already mixes them is
    read and edited as it is. That Visio requires this order is
    **Visio unconfirmed (VE16)**; the rule is the cautious side.
  - Refused, `operation_failed` at the field: `background_page`
    naming a page that is not a background page (a foreground page);
    naming `at` itself; a chain of background pages that would come
    back to `at` (a cycle); `background: false` on a page another
    page uses as its background (set those to `"none"` first);
    `background: true` on the last foreground page;
    `background_page` naming a master or a page the drawing lacks
    (`not_found`). A plan may make a page a background and use it in
    one plan: ops apply in order.
  - In a plan, `page.set` with `background: true` and
    `background_page` on the same op is applied kind first.
  - `changed` lists each page whose summary entry changed; the pages
    that use a page are not changed when it is edited.
  - The stored form is the `Page` element's `Background` and
    `BackPage` attributes (the schema's; `BackPage` holds the
    background page's ID). That Visio reads them as vsdx writes them,
    and draws a background behind a page of a different size or
    orientation as it is, is **Visio unconfirmed (VE16)**: no
    Visio-authored sample is in the corpus.
- **Formulas.** A write to a cell whose formula vsdx does not
  evaluate is refused, `operation_failed`, `path` the field written
  (`ops[n].at` for object.move), `detail` each refused cell as
  `Width F=User.DefaultWidth`. Cells that inherit an evaluable
  formula from the master and depend on a written cell are
  stored with the master's formula reference (`F="Inh"`) and the new
  value, so a resized instance reads back the box asked for.
- **A value equal to what `read` shows writes nothing**, for object
  values, shape data, page values and text formats alike, whether the
  shown value is stored on the object or inherited (master, then style
  sheets): `read`'s output sent back is a no-op (one exception: glue on
  an end that has only a Connect row, see "Moving a glue target").
  The comparison is in `read`'s form (its rounding; a solid `{"hex"}`
  equal to a fill `read` shows as `{"hex"}`, whose `FillPattern` is 1,
  stored on no sheet, or a gradient, keeps its cells), and it comes before the
  refusals of a write: a `box` equal to the one `read` shows writes
  nothing on a scaled page, on a 1-D shape, or when its width or
  height is not positive (a connector drawn right to left, a shape of
  zero height), where a different box is refused; a `box` or
  `text_block` `box` that differs from it with a width or height that
  is not positive is `invalid_operation` at the box. Refusals of the
  object itself (a container, a member of a container or list, a
  Foreign shape, a master or stencil shape) still apply.
  A different value is
  stored on the object, and its origin becomes `local`; that a local
  value with no formula overrides a formula the object inherits is
  **Visio unconfirmed (VE8)**. A text format
  equal to the inherited one is never stored, and a stored one equal to
  it is removed when the text is set (decision f of
  `docs/vsdx-design.md`). Pinning an inherited value locally (storing it
  unchanged so the object stops following its master) is deferred.
- **Value forms** are `read`'s: string, number and currency numbers,
  boolean, date `{"date":"YYYY-MM-DDThh:mm:ss"}` (anything else in it
  is `invalid_operation` at `value`), duration the stored text
  (Visio's elapsed-time number as written, unit not converted),
  `fixed_list` and `variable_list` the chosen item's text, with the
  choices in `format`, `;`-separated.
- **Aliases** extend: `$r/prop:Cost`, `$r/field:1`, `$p/s5` name what
  the address `$r` or `$p` got followed by that suffix, so a plan can
  add a shape and set its data atomically.
- **page.set orientation** is the page's shape (from its size): a
  different one swaps PageWidth and PageHeight, the same one leaves
  the size; the page sheet then stores `PrintPageOrientation` equal
  to it when the effective print orientation is absent or differs
  (never in a style sheet). Read's own orientation (or size) sent back
  changes neither, even where `print_orientation` differs: it writes
  nothing. Stored positions do not change, so every
  shown `y` moves by the change in height; `changed` lists the page
  and its top-level objects; an object now wholly off the page is an
  `off-page` hazard. That Visio keeps the stored positions when the
  orientation flips is **Visio unconfirmed (VE10)**. In page.add and
  page.set, a `size` that contradicts `orientation` is
  `invalid_operation` at `orientation`; a square size takes no
  `orientation`.
- **text.replace at a page** skips containers, lists and callouts (use
  `find` to see their matches); when its only matches are in skipped
  shapes it is `not_found` at `select`. A match that crosses a
  paragraph or line break, or touches a field, is refused.
- **Refused** (`operation_failed`, `path` the op or field, unless
  given): a formula-bound cell (above); a container, list or callout
  (`User.msvStructureType` `Container`, `List`, `Callout`) for every
  write, and a member of one (a `Relationships` cell with
  `DEPENDSON`) for box, rotation, flips, move and delete;
  geometry on a page with a drawing scale (box, rot, flips, ends,
  move, object.add, page.set size); a data-linked shape data
  row for prop.set and prop.delete; any write to a master, a master
  shape or a stencil; text, fill and shadow on a picture or other
    read-only kind (a picture takes box, rot, flips, name, move,
    reorder, delete, `image` and `crop`); glue to a cell other than a shape's pin or a
  connection point (`invalid_operation` at the glue field); deleting
  the last foreground page; deleting a page another page uses as its
  background; a duplicate page name (page.add, page.rename); a
  duplicate shape data row (prop.add); reorder relative to an object
  of another parent; a connector whose ends coincide; `from`/`to` or
  glue on a 2-D shape; move of a connector glued at both ends;
  whole-shape glue on a master-less connector; deleting a
  sub-shape a master instance inherits (a shape with `MasterShape`
  inside an instance), `ops[n].at`; `page.set` when PageWidth
    or PageHeight is bound to a formula; `begin` or `end` on an object
    that is not a connector or an open path; `shadow` on a connector; the background refusals above;
    `image` or `crop` on an object that is not a picture, and on a
    picture a master instance inherits; box, rot or flips on a
  connector; box or pin on a 1-D master, and from, to or glue on a
  2-D master (object.add); reorder relative to itself; line on a
  picture; a text.replace match that crosses a paragraph or line
  break or touches a field; `hyperlinks` other than what `read` shows
  on an instance whose master stores Hyperlink rows, or on a shape
  whose own Hyperlink cells are bound to formulas, and on a guide;
  the `layers` refusals above (Layers).
  The `refuses:` list of `help <op>` is the closed list for that op.

### Core properties (docx, xlsx, vsdx, pptx)

`document.set_properties {title?, subject?, creator?, keywords?,
description?, category?, content_status?}` sets the package's core
properties (OPC `docProps/core.xml`: `dc:title`, `dc:subject`,
`dc:creator`, `cp:keywords`, `dc:description`, `cp:category`,
`cp:contentStatus`), the values `read` shows under `properties` (§8).
It takes no `at`: a package has one set of core properties.

- At least one field; a value is a string (`null` is `invalid_plan`,
  as everywhere: leave the field out). `""` writes an empty element,
  as Office writes an unset property; there is no way to remove an
  element. A value with a character XML cannot store (a control
  character other than tab, line feed and carriage return) is
  `invalid_operation` at the field.
- A value equal to what `read` shows writes nothing: sending `read`'s
  values back changes no part, and a plan of only such values saves
  nothing (§5).
- A property the part lacks is added at the end of
  `cp:coreProperties` (the schema's children are an `xs:all`, in any
  order); one it has keeps its place and its attributes.
- A package with no core properties gets the part `/docProps/core.xml`
  (with the five namespace declarations Office writes), its content
  type Override and a package relationship; `parts` lists all three.
- `created`, `modified`, `last_modified_by` and `revision` are shown by
  `read` but are not fields: the tool never writes them, not even on
  save (it does not decide facts, §9).
- **docx**: applied directly in both change modes (Word records no
  revision for core properties).
- **pptx**: `changed` is empty (no slide or object changes); `parts`
  lists what was written. It goes in a plan with slide and object
  operations like any other, each writing its own parts.
- Refusals: `unreadable_target` (path the op) when the part cannot be
  read (not well formed, a root other than `cp:coreProperties`, two
  package relationships to core properties, a relationship to a part
  the package does not hold, or content types that cannot be read
  when the part must be added); `unreadable_target` at the field when
  that property appears twice or holds elements; `operation_failed`
  when the part must be added but `/docProps/core.xml` already exists
  without a relationship.

`text.insert` is new (an insertion point, §6); it needs its own laws and
a Word check before it ships. Its text is `with` (plain) or `html` (text,
`<br>`, `<footnote>` and `<endnote>` only, §7): exactly one of the two.

`documentdriver <format> help ops` lists every op with its fields; `documentdriver <format> help <op>`
gives an example of the op as a plan holds it, then its fields, types, defaults and rules. A field that holds an
object, or a list of objects, is followed by that object's fields, named
by their path in the plan (`edits[].select`, `format.borders.top.style`);
a field whose value has its own form (an address, points) is not. An object
with the fields of one before it on the page names that one instead (`Its
fields are those of format.borders.top.`). Both are generated from
the op table the tool decodes and validates with, so they cannot drift.
**docx** `help schema` prints the plan JSON Schema (draft-07), generated
from the same table.

### Field names

- Keys are snake_case, in plans and in output. A key that mirrors an
  OOXML name is that name converted mechanically, so the OOXML name can
  be guessed back when reading `documentdriver pptx xml`: put `_` before each upper-case
  letter that follows a lower-case letter or digit, and before the last
  letter of an upper-case run that is followed by a lower-case letter;
  then lower-case everything. `flipH` → `flip_h`, `txBox` → `tx_box`,
  `paraId` → `para_id`, `lnSpcReduction` → `ln_spc_reduction`,
  `forceAA` → `force_aa`.
- Enumerated *values* that are OOXML tokens are spelled as in OOXML
  (`roundRect`, `darkBlue`).
- A key that is the name of something stored in the document is data and
  stays as stored: a geometry guide (`adj1`), a colour modifier in a
  `mods` list (`lumMod`), a theme colour slot, a style id.
- Shared field vocabulary, same meaning in every op of both tools:

| Field | Meaning |
| --- | --- |
| `op` | the operation name |
| `at` | the address the op acts on (§6); a list where the op takes several |
| `as` | a name for what the op creates; later ops refer to it as `$name` |
| `position` | `before` or `after` `at`, for `insert` ops |
| `select` | exact text to find inside `at` (§6) |
| `occurrence` | 1-based: which match of `select` |
| `all` | `true`: every match (of `select`; every revision in revision ops). Not with `occurrence` |
| `with` | replacement text, plain (no markup) |
| `html` | content as HTML in the view's dialect (§7); `text.insert`'s is text, `<br>`, `<footnote>` and `<endnote>` only |
| `text` | plain text of a new thing (a comment) |
| `to` | destination address, for `move` and `reorder`; docx `comment.add`: the later paragraph the comment ends in |
| `value` | xlsx: one cell value, in the form of §7a |
| `values` | xlsx: rows of cell values (a list of lists, top row first) |
| `image` | pptx, vsdx: the image of a picture: a local file path, or a media part as `read` shows it |
| `name` | the name being given (a new sheet, a renamed sheet, a defined name, a renamed bookmark) |
| `count` | how many things an `insert` op creates (rows, columns) |

- `text.replace` is `{at, select, with, occurrence | all}` in both tools.
- **docx** fields follow the vocabulary: the HTML of `paragraph.insert`,
  `paragraph.replace`, `header.set`, `footer.set` and table cells is
  `html`; section, header and footer ops take
  `at: "section:0A1B2C3D"` or `"section:2"`;
  header and footer ops name their section in `at`; `text.revise` takes
  `at` or `all: true` (the whole body), not both, and `within` narrows
  either (a plan that leaves the target out is `invalid_plan`); comment
  ops take `at: "comment:3"`, and `comment.add` a paragraph: with `to`,
  a later paragraph, the comment covers everything from `select` in `at`
  (or the start of `at`) to `to_select` in `to` (or the end of `to`),
  `to_occurrence` saying which match; `to` that is `at`, comes before it,
  or is in another text box is `operation_failed` at `to`; bookmark ops
  take `at: "bookmark:Name"`, with `name` only for the name being given
  and `to` for the new anchor of `bookmark.move`; equation ops take
  `at: "0A1B2C3D/equation:2"`, and
  `equation.replace` takes `latex`; MathML is refused;
  `equation.delete` of an equation that is all its paragraph holds (a
  display equation on its own line) deletes the paragraph too, as
  `paragraph.delete` does, where `paragraph.delete` takes that
  paragraph; elsewhere (a table cell, a text box, a note) and in a
  paragraph with other content the paragraph stays (tracked, content
  the author has already deleted does not count);
  tracked, `row.delete` and `table.delete` leave a row that is already
  marked deleted as it is;
  row, column and
  cell ops take the row, column or cell address; revision ops take `at` or
  `all: true`, not both: `at` is one revision (`revision:7`) or a list
  of body paragraphs, meaning the revisions in them (their content,
  paragraph marks and paragraph, run and section property changes, a
  text box's included; `revision.accept` and `revision.reject` leave
  table, row and cell changes alone, `revision.convert_to_formatting`
  also converts the insertion or deletion of a row holding a listed
  paragraph); `all` is every revision of the body and of the headers
  and footers the sections use, and for `revision.accept` and
  `revision.reject` of the footnotes and endnotes too, as Word's Accept
  All and Reject All (`revision.convert_to_formatting` leaves the notes).
  `revision:n` names the one revision with that id among those `read
  --kind revisions` lists: the body's, then the headers' and footers',
  then the footnotes' and endnotes' (each listed with its `part`), so
  the `data-revision` a note's markup shows is its address too. The list
  holds every tracked change of text, paragraphs, rows, cells, tables and
  sections, each with its `author` and its `kind`, the name of its
  element (`ins`, `del`, `rPrChange`, `tblPrChange`, `tcPrChange`,
  `cellIns`, `cellDel`, `cellMerge`, `sectPrChange`, …). A change of a
  body table, row, cell or section has the address of what it changes in
  `at` (`table:1/row:2/cell:1`, `section:final`). A row one author
  inserted and another deleted is two revisions, each settled as its own
  author's. A change of a table's grid (`tblGridChange`) stores no author
  and shows `""`; an `author` selection takes it with that author's
  changes in the table. A change inside a text box (§7) has the address
  of its paragraph there in `paragraph`. Accepting a `cellMerge` gives the cell the merge
  it records, rejecting it the one before. Numbering a paragraph was given
  is an `ins` with the `locator` `numbering`: accepting it, or converting
  it, keeps the numbering, rejecting it removes it. The tool
  writes revision ids unique across the package, as Word does; when an
  input gives one id to several revisions, `revision:n` names none of
  them and is refused with `unreadable_target` naming the parts. `revision.convert_to_formatting`
  takes the id of a body, header or footer revision only (a note's is
  `not_found`) and converts every revision holding it. An optional `author` narrows `all` or
  a paragraph list to that author's revisions (not one revision).
  Settling a paragraph mark's revision can join its paragraph with the
  next one. A link that accepting or rejecting leaves without content goes
  (its bookmarks and other range markers stay in its place), and the
  `final` and `original` views show it so.
- **pptx** fields follow it too: `at` (was `target`, `targets`, and
  `parent` on `object.add`, whose `at` is the slide or group to add
  into), `as` (was `alias`), `select` (was `find`), `to` on
  `object.reorder` (`front`, `back`, or another object's address with
  `position`). Connector glue is `from_glue` and `to_glue` (was
  `start`, `end`), beside the end points `from` and `to`; `start` and
  `end` mean text offsets only, in both tools. (**vsdx** `line.begin`
  and `line.end` are keys of `line`, not op fields: Visio's names for
  a line's two ends, at `from` and `to`. pptx's `line.head` and
  `line.tail` are DrawingML's names for the same two ends.)
- Lengths are numbers in points unless the plan sets `units` (pptx).
  **xlsx** row heights are points; column widths are Excel's character
  widths, as `read` shows them.

### Other forms a plan may take

A value written another way is taken where it can mean one thing only, and
does then exactly what the standard form does. Help and results show the
standard form. Taken are:

| Where | Taken for | Standard form |
|---|---|---|
| xlsx: a field that takes whole rows or columns | `Budget!5`, `Budget!C` | `Budget!5:5`, `Budget!C:C` |
| xlsx: `at` and the other fields that take a sheet and nothing else | `Budget` | `sheet:Budget` |
| xlsx: a colour | `#FFCC00` | `FFCC00` |
| xlsx: `prompt` and `error` of `range.set_validation` | `"Pick one"` | `{"text": "Pick one"}` |
| pptx: `line.color` | `"#4472C4"` | `{"hex": "#4472C4"}` |
| pptx: `from_glue` and `to_glue` | `slide1/s4:2`, on slide1 | `s4:2` |

What could mean more is refused, and the hint gives the form to write: a
cell where whole rows or columns are wanted (`Budget!A5`: `Budget!5:5`),
and pptx's `fill` and `line` as a string other than `"none"`.

## 4. Results

Every result starts with `format`, the format the command ran as, named
or recognised; the field lists
below leave it out.

`read` and `find` print an object with `base`, the hash of
the file read, first after `format`, and it always has `notes`: a list of `{"at","reason"}`, one
for each thing the tool left out or could not read (a malformed part, an
object the reader could not model). `at` is the nearest address or the
part name. An empty list means the output is complete.

`apply` prints the edit result:

```json
{"format":"pptx","base":"sha256:…","new_base":"sha256:…","dry_run":false,"saved":"out.pptx",
 "aliases":{"box":"slide3/s1001"},"changed":[…],"deleted":["slide3/s12"],
 "hazards":[{"kind":"dangling-glue","id":"slide3/s9","detail":"…","new":true}],
 "parts":["/ppt/slides/slide3.xml"]}
```

| Field | Meaning |
| --- | --- |
| `base` | hash of the input document |
| `new_base` | hash of the file written; use it as `base` of the next plan. Absent on a dry run; equal to `base` for a no-op |
| `dry_run` | true when nothing was written |
| `saved` | the file written; absent on a dry run or a no-op |
| `aliases` | each `as` name → the address it got, when that still exists at the end of the plan: an alias to something a later operation deleted is left out. docx: a list `paragraph.insert` gives its members (`p_1`, `p_2`), `table.insert` its table (`t`) and cell paragraphs (`t_r1c1`), `row.insert` each inserted row (`r/row:1` → `table:1/row:3`) and cell paragraph (`r_r1c1`), and `column.insert` each inserted cell (`c/row:1/cell:1`) and cell paragraph (`c_r1c1`), the alias forms a plan uses for them |
| `changed` | every new or changed unit, read back from the document as the plan leaves it, one entry per unit under `read`'s key for its address, `id`. pptx: objects, each slide whose place `slide.reorder` changed, each slide whose notes `slide.set_speaker_notes` changed and each slide `slide.duplicate` or `slide.add` made, as `read` lists it. docx: a paragraph as `{id, html}`, `html` the smallest block `read` shows that holds it: the paragraph, or the list it is an item of, for a paragraph in a table cell too (never the whole table); a paragraph `read` does not show (one in a text box, inside a placeholder) is no entry of its own, in either `--changed` form: the paragraph that holds the placeholder changed with it and is listed; storing a paragraph's id (§6) is not a change, so a paragraph whose id was only stored is not listed; a table (`table:n`) whose structure or format changed (cell properties expanded inline), a section whose properties changed and a comment thread, each as `read` lists it. xlsx: each targeted range read back as `{id, cells}` (`id` the range, `Budget!A1:D3`; `cells` as `read --range` shows them); each sheet whose structure changed or whose references were adjusted, and each sheet `sheet.add` or `sheet.duplicate` made, as `{id, formulas_adjusted}` (`id` the sheet, `formulas_adjusted` the number of formulas rewritten); each defined name as `read` lists it in `names`; each table `table.add` made as `{id}` (`table:Sales`) and `read`'s `tables` entry. With `--changed full` (default) each is exactly as `read` shows it; with `--changed ids` each is its address only. vsdx: a changed unit `read` leaves out with a note (§10: a shape a coordinate of which is not a finite number in points) is still listed, as `{"id"}` alone |
| `deleted` | addresses the input had that no longer exist, each once, as the input addressed them: something an earlier operation of the plan made and a later one deleted is not listed. pptx: deleted objects, then deleted slides (`slide3`). xlsx: deleted rows and columns (`Budget!5:7`, `Budget!C:E`), numbered as in the input (rows the plan inserted are left out, and a delete across rows an earlier delete took is listed as the runs it removed; a row or column that held nothing, no cell and no row or column formatting, is not listed), sheets (`sheet:Draft`) and names, under the sheet's input name |
| `hazards` | places where the document now contradicts itself, or lost what `read` does not show (docx `lost-direction`); `new` marks those this plan introduced. The tool reports them and never fixes them |
| `parts` | package parts whose bytes differ from the input's. A plan whose operations leave every part as it was (an object made and deleted again) is a no-op: `parts` is `[]`, there is no `saved`, `new_base` equals `base` and nothing is written. docx: parts, relationships and settings an operation added only for what a later one deleted (a comment's parts, a header's part and reference, its first-page or even-and-odd setting, a note's notes part and the settings' note properties) go with it |
| `unchanged` | docx: what the plan left as it was, counted: `{"paragraphs", "tables", "sections", "comments", "parts"}`. A paragraph counts when its XML is the same apart from its address (`w14:paraId`, `w14:textId`), which the tool writes on every paragraph that has none the first time it saves a document, so a paragraph that only gained its address is not in `changed`; a table, section or comment thread counts when `read` shows it the same; a part when its bytes are the same. Every unit and part of the output that is not in `changed` or `parts` is counted here, on a dry run too: before printing, the tool compares every part of the output with the input and refuses with `internal` a plan whose output differs in a part `parts` does not list |

Format fields (pptx `units`; docx `author`, `change_mode`) follow `base`
and echo the plan.

**docx** `diff <file> <other>` compares two documents and prints what
turns the first into the second, in the edit result's fields and by its
rules: `{"base", "other", "changed", "deleted", "parts", "unchanged"}`.
`base` and `other` are the two files' hashes; `changed` the units new or
changed in `other`, as `read` shows them there (`--changed ids` gives
their addresses); `deleted` the paragraphs and comment threads of `base`
that `other` lacks; `parts` the parts that differ, were added or were
removed; `unchanged` the rest, counted. Paragraphs are matched by
address (§6): the copy `apply` writes keeps them, and so does Word, so
`documentdriver docx diff report.docx edited.docx` lists exactly what a plan, or a
person, changed. Tables and sections are matched by position, as in
`changed`. `diff` never writes.
**docx** `validate <file>` runs on the whole file the check `apply`
runs on its output (§9) and prints every fault it finds, whoever made
it: `{"base", "valid", "findings"}`. `valid` is true when `findings` is
empty. Each finding is a kind of fault in one part: `{"part", "message",
"count", "at"}`, `part` the zip entry (`""` for the package as a whole),
`message` as the gate words it, `count` how often it occurs, and `at`
up to five places, each `{"element", "offset"}`: the element's name as
the part writes it (`w:ins`) and the byte offset in the part where its
start tag begins. For XML that does not parse, `at` is the offset where
parsing stopped and `element` is empty; for a fault of a part as a
whole or of the package, `at` is empty. With `--against <original>`
each finding also has `new`: true when the file has more of that fault
than the original, which is the rule by which `apply` refuses an edit.
`validate` never writes, and it exits 0 whether or not the file is
valid, a file that is not a package at all included (a fault of the
package); only a file it cannot open fails, with `io`. It is the check for a document edited by other
means, such as its XML by hand: a fault it reports, old or new, can
then be fixed there.

**Input of `create`**, in every format: exactly one, and its arguments name
it. A plan is a file or `-` for stdin; docx also takes the body as `--html`,
a file or `-`; `--empty` makes a blank document. None is `usage`, and so are
two (path `--html` or `--empty`, the one too many): nothing is read or
written. `create` never looks whether something is on stdin: only `-` reads
it, so a command does the same however it is started. A document from HTML
that a plan is to change is made first, and then given to `apply`.

**docx** `create` prints `{"dry_run", "saved", "new_base", "contents"}`:
the file written, its hash, to use as the `base` of a plan on the new
document, and what its body holds, `{"paragraphs": 12, "tables":
["table:1", "table:2"], "figures": 1}`: the number of paragraphs (those
in table cells, and the empty ones a last table needs after it and two
tables in a row between them, included),
the tables' addresses in document order (nested ones included) and the
number of pictures. Word shows two tables with nothing between them as one,
so `create` and `table.insert` keep a new table apart from another with an
empty paragraph. With `--dry-run` it checks the HTML and writes nothing. Its
HTML is the dialect of §7, and what it cannot build is refused with
`invalid_operation` and a path into the HTML (`html<footnote>`,
`html@class`; `html@data-style` when the style was written as read
writes it). It builds paragraphs, headings, inline content (formatted
runs, links, breaks, tabs), footnotes and endnotes (`<footnote>`,
`<endnote>`, §7) in body paragraphs and table cells, equations, page fields, lists (each `<ol>` or
`<ul>` a numbering definition of its own), tables (spans, nested tables,
and the style properties of §7 on a table, row or cell; any other is
refused at `html@style`, all of them in one answer), images (`<img>` whose `src` is a `data:` URL of
a PNG, JPEG or GIF), and sections with their headers and footers
(default, first page, even pages). A footnote or endnote in a header or
footer, or inside a note of either kind (`html<footnote>`,
`html<endnote>`, the refused note's element), and comment markers are
refused; so is an image whose `src` is `read`'s
asset address (put the asset's `data_url` from `read --kind assets` in
`src`) and a placeholder `read` wrote for content HTML cannot express.
`read`'s markup of a document with notes is accepted back: each
reference (`<sup data-note="footnote" data-note-id>`, or
`data-note="endnote"`) becomes a new note of its kind whose content is
its note in `<aside data-notes="footnote">` (`"endnote"`), the note's
paragraphs as `read` shows them, one or more (each one's style, which
must be one of the new document's, `FootnoteText` or `EndnoteText`, its
paragraph CSS, and its content; the first opens with its note mark, and
its content after the mark follows with no space added), and the tables
`read` shows between or after them, built as the body's tables are
(spans, nested tables, the style `read` writes; their cell paragraphs
take the note paragraphs' rules, and get ids that the text operations
and `paragraph.format` take). Notes take the
next free id of their kind, so each kind is numbered in reference order; the markup then reads
the same, but for addresses, note ids and the section's page. Refused
with `invalid_operation`: a reference naming no note, or a second
reference to one note (`html<sup>`); a note no reference names, a
second note with an id, a note whose first block is a table (its note
mark in a cell: the mark opens the note's first paragraph), or one whose first
paragraph does not open with its note mark (`html<aside>`); a
reference in a header or footer (`html<sup>`); and content of a note
create cannot build, at its
element's path, its message naming the note. `<aside>` is accepted only
by `create`.

**xlsx** `create` prints `{"dry_run", "saved", "new_base"}` as docx
does. With `--empty` it makes a blank workbook with one sheet, `Sheet1`. Given a plan,
it applies the plan to that workbook first and also prints the plan's
`changed`, `deleted`, `aliases` and `hazards`; the plan must not have
`base`. With `--dry-run` it checks the plan and writes nothing.

**vsdx** `apply` prints the edit result; `units` follows `base` when
the plan sets it. `changed`: objects as `read` shows them, a
page as its summary entry, a shape data row as its `props` entry
(`{id, label, type, value}` and `format`, `unit`, `hidden`, `linked`
when read shows them). `deleted` includes field addresses a
`text.set` `delete` listed.

A page whose `background` or `background_page` changed is in
`changed` as its summary entry. `parts` includes media parts added
or removed and `/[content_types].xml` when a `Default` was added.

**vsdx** `create` prints `{"new_base", "dry_run", "saved"}`; with a
plan also its `aliases`, `changed`, `deleted`, `hazards` and
`parts`, and `units` when the plan sets it. The new drawing has
one page, `page0` "Page-1", 8.5 x 11 in portrait, and no masters, so
`object.add` with `master` is `not_found` in it; shapes come from
`geom` and connectors from `kind: "connector"`. The plan must not
have `base` (`invalid_plan`, path `base`). With `--dry-run` the plan
is checked and applied in memory and nothing is written.

A created drawing has no background page; a plan adds one with
`page.add` `background: true`. Pictures, line ends and shadows work
in a created drawing (none needs a master).

Hazard kinds:

- **pptx**: `stale-connector` (an end is glued but not on its site),
  `dangling-glue` (glue to a missing object), `group-frame` (a child
  outside its group's frame), `inset-overflow` (a shape the plan
  changed whose text insets leave no room for text: left + right ≥ the
  box width or top + bottom ≥ the box height, box in slide space;
  `detail` names the sides and sizes in pt and repeats that insets are
  [left, top, right, bottom], not CSS order; `new` is false when the
  shape had it before the plan). `inset-overflow` is checked only on
  shapes the plan changes, so `read` never reports it, and a shape whose
  box or any inset is not derived is not checked. The plan is applied:
  insets that fill the box are valid DrawingML, and the tool reports,
  it does not refuse. `stale-picture` (the plan changed the text of an
  object that holds a picture of it for programs that cannot show its
  equations, §7; the picture still shows the old text; only an apply
  reports it, never `read`).
- **docx**: the findings of the integrity check, which is the same
  check that guards a save (§10). `kind` is
  the finding's class (`schema`, `xml`, `integrity` or `package`), `id` the part or the
  nearest address, `detail` the finding. Because a plan that would add a
  finding is refused (`invalid_output`), docx hazards are pre-existing
  ones on the parts the plan touched, and `new` is false. And
  `lost-direction`: `header.set` or `footer.set` wrote the story anew,
  because its html does not pair with its paragraphs one by one (it has
  another number of them, say), and text direction `read` does not show
  (`w:bidi`, `w:rtl`, `w:bdo`, `w:dir`) is not in the new text; `id` is
  the part, `detail` names the paragraphs, and `new` is true. Also
  `text-box-copy` (§7): the plan changed a text box whose second copy
  read differently before it; `id` is the paragraph holding the box.
  More kinds may be added later (§11).
- **xlsx**: `stale-values` (cached values may be out of date: the save
  asked Excel to recalculate, §9; `new` is true on the plan that first
  set the request), `ref-error` (a delete turned a reference into
  `#REF!`; `id` is the cell or name, or for a conditional format or a
  data validation the first area of its range after the delete), and the findings of the integrity
  check on the parts the plan touched, which are pre-existing (`new`
  false), as in docx.
- **vsdx**: `stale-connector` and `dangling-glue` as pptx (vsdx
  never writes glue to a missing shape, and object.delete removes the
  glue to the deleted shape, so `dangling-glue` is only ever
  pre-existing); `off-page`
  (an object whose box lies wholly outside its page); `stale-values`
  (`id` `"document"`: the save left cached values that formulas would
  compute differently and asked Visio to recalculate on open, §9;
  `detail` names the cells of the first op that left them, at most
  ten, then "left stale"; `new` is true on the plan that first set the
  request); `dead-reference` (only on `apply`: a formula or a hyperlink
  into the drawing names a shape or page the plan deleted; `id` is the
  shape, page or master that has it, or `"document"`, and `detail` names
  the cells, at most ten, and what they name; the cells are kept as
  written).

Conventions for all output:

- Lists are always present (`[]`); a fact the tool cannot derive is
  omitted, never `null` and never a default.
- An agent must ignore keys it does not know.
- Every address a plan can use appears in `read` output in the form the
  plan takes.

### xlsx apply and create details

The doc comments of the types in `xlsx_ops` and `xlsx_apply`
are the precise rules.

- **`""` and `null` in plans.** In
  `range.set`, `null` leaves a cell empty and `""` writes an empty
  string, so a value `read` shows (`""` for an empty-string cell) writes
  back as itself. `cell.set` takes no `null` (use `range.clear`). The
  code keeps this as one switch point (`ops.EmptyFromNull`).
- **Codes:** `invalid_plan` for a wrong JSON type or shape;
  `invalid_operation` for a well-typed bad address or value, at the field
  (`ops[n].at`, `ops[n].value`, `ops[n].values[i][j]`): `$` refused, not
  sheet-qualified, the wrong address kind for the field, a malformed
  formula, a date that is not a calendar date, an unknown error literal,
  text past 32,767 characters, a formula past 8,192, a new spill formula,
  the spill operator `A1#`, a ragged or empty `values`.
- **Aliases:** only `sheet.add` and `sheet.duplicate` take `as`; `$name` is a sheet address
  and follows its sheet through renames. `aliases` gives the final
  address (`sheet:Memo` after a rename).
- **Inserts** take `position` and `count` (default 1); `at` is one row or
  one column.
- **`range.format`:** `underline` is a boolean; the `align`/`valign`
  enums stand; `border` sets the left, right, top and bottom edges of
  each cell (`start` and `end` in a workbook that already names them so)
  and keeps the cell's diagonal; `none` clears the four edges;
  an area over 100,000 cells is `operation_failed` (use
  whole rows or columns; raising the cap later is not breaking). A
  field a cell already has, as `read --detail styles` shows it, is not
  written again: sending `read`'s `styles` back is a no-op, whatever
  bytes the file uses for them.
- **A workbook without a styles part** (some generators write none)
  reads as Excel's defaults: every cell has the default format, and
  `read --detail styles` shows `[]`. A write that needs a style
  (`range.format` with a field the cells do not already have, a date or
  time into a cell) adds the minimal styles part `documentdriver xlsx create` writes,
  with its content type and workbook relationship, so `parts` lists
  `[Content_Types].xml`, `xl/_rels/workbook.xml.rels` and
  `xl/styles.xml`; every other cell keeps the default format, which the
  new part names (Calibri 11, as in Excel's blank workbook). A plan
  that needs no style adds no part. A Strict workbook without one is
  still `unreadable_target`.
- **Shared formulas:** writing over a master unshares its group (every
  member keeps its formula); a master whose `ref` does not parse is
  refused with `operation_failed`.
- **Run-time refusals** (path `ops[n].at` unless said): a write to a
  member or the anchor of a multi-cell array or spill, or to a table's
  header row, is `operation_failed`. `text.replace`: no match `not_found`
  (path `select`), several without `occurrence` or `all` `ambiguous`
  (`matches`), an `occurrence` past the matches `not_found` (path
  `occurrence`), a rich-text cell that would change `operation_failed`;
  only text values are searched. `sheet.add`/`sheet.duplicate`/`sheet.rename` to a taken
  name and `name.add` of an existing name are `operation_failed` at
  `name`; `cell.merge` over a merge `operation_failed` (a range the sheet
  already merges, as `read` shows it, is a no-op); `cell.split` of a
  range that is not a merge `not_found`.
- **Structural lists** (`help <op>`): row and column insert and delete
  adjust cell formulas on every sheet, defined names, dimension, merges,
  cols, breaks, hyperlinks, conditional formatting and data validation,
  the sheet's filter (its range, filtered columns and sort state) and
  sort state, view selections and panes (a frozen pane keeps its split
  and the cell its lower pane is scrolled to, so `freeze` is unchanged
  and the lower pane never starts inside the frozen rows or columns),
  and table ranges on row shifts;
  they refuse with `operation_failed`, `detail` naming the construct, a
  cut multi-cell array, spill or data table, a data table losing an input
  cell, a pivot table or pivot cache source on the sheet, a table crossed
  by a column shift or losing its header, totals or last data row, x14 extension references, protected ranges,
  drawing anchors, chart ranges and comments at or after the point, an
  external link naming the sheet, a formula naming the sheet that does
  not lex, and a shift of a cell or a reference past the grid
  (formatting pushed past it, a column run or an empty row, is dropped,
  as Excel drops it; a range that ends at the last row or column keeps
  its end there). `sheet.rename` adjusts cell
  formulas, defined names, conditional formatting and data validation
  formulas, hyperlink locations, tables' calculated-column and
  totals-row formulas, and the formulas of every sheet's extension list
  (x14 conditional formatting, data validation and sparklines), and
  refuses a chart, chartEx or pivot cache that names the sheet, an
  external link naming it, a drawing shape's text link or a drawing
  hyperlink to it, a form control (ctrlProp or legacy VML) whose
  formulas name it, a relationships part that cannot be read, and a
  formula naming it that does not lex; a table that cannot be read is
  `unreadable_target`.
- **`changed` units** have final addresses (an earlier op's range is
  reported where later inserts, deletes and renames left it; one a
  delete removed whole is left out): a range is
  `{"id":"Budget!A1:D3","cells":{…}}`, at most 10,000 cells with read's
  `truncated` when cut; a sheet `{"id":"sheet:Budget","formulas_adjusted":n}`;
  a name `{"id":"name:Tax", …}` with the fields of `read`'s `names`.
  `row.format` and `column.format` report no unit. A plan that changes
  nothing reports `changed: []`.
- **Hazards:** `stale-values` with `id` `"workbook"`; `ref-error` with `id`
  the cell or the name (a conditional format's or data validation's
  first area, `"Budget!A1:A9"`), `new` true; gate findings with `kind` the check's
  kind and `id` the part without its leading slash.
- **`apply --recalc` and `create --recalc`:** after the gate, LibreOffice
  headless computes the formula values on a private copy (a private
  profile with `OOXMLRecalcMode` 0) and only their `<v>` and `t` are
  spliced into the output, which the gate checks again. `soffice` comes
  from `DD_SOFFICE` or `PATH`; without it `--recalc` is
  `operation_failed`, path `--recalc`, and nothing is written. With
  `--dry-run` LibreOffice runs and nothing is written. `fullCalcOnLoad`
  is still set and `stale-values` still reported.
- **Newer functions:** a plan's function gets the stored prefix the
  corpus table or Microsoft's future-function list gives it (`XLOOKUP`
  is written `_xlfn.XLOOKUP`); a name on neither is written as given.
- **The gate** is scoped per sheet: the parts a plan changed (a changed
  table brings its sheet) plus the package, workbook, styles and shared
  strings count.

### pptx create (proposed, to be accepted by the owner)

```
documentdriver pptx create (<plan.json|-> | --empty) [--dry-run] -o <out> [--size 16:9|4:3] [--accents <colours>] [--fonts <names>]
```

- **What it makes.** A new deck with one slide master, nine layouts and a
  notes master, and no slides. Given a plan, it applies the plan to that
  deck, so its `slide.add` operations make exactly the deck's slides, in
  order: the first is `slide1`. A plan that adds none leaves a deck with
  no slides. With `--empty` the deck has one empty slide of
  `slideLayout1`. Every pptx operation works in a created deck as in any
  other; `slide.set_speaker_notes` has the notes master it needs.
- **Result.** `{"new_base", "dry_run", "saved"}`; with a plan also its
  `units`, `aliases`, `changed`, `deleted`, `hazards` and `parts`, as
  `apply` prints them. There is no `base`, and the plan must not have one
  (`invalid_plan`, path `base`). With `--dry-run` the plan is checked and
  applied and nothing is written. An existing `<out>` is replaced (§5).
- **Layouts.** Their addresses are fixed, so a plan can name them before
  the deck exists. The placeholders of a new slide are `s2`, `s3`, ...:

| `layout` | Name | Placeholders |
| --- | --- | --- |
| `slideLayout1` | Title Slide | title, subtitle |
| `slideLayout2` | Title and Content | title, content |
| `slideLayout3` | Section Header | title, text |
| `slideLayout4` | Two Content | title, left content, right content |
| `slideLayout5` | Comparison | title, left heading, left content, right heading, right content |
| `slideLayout6` | Title Only | title |
| `slideLayout7` | Blank | none |
| `slideLayout8` | Content with Caption | title, content, caption |
| `slideLayout9` | Picture with Caption | title, picture, caption |

  In content, each `<p>` is a bullet of the layout; `data-level="2"` to
  `"5"` are the levels below it. Every layout also has date, footer and
  slide number placeholders, which `slide.add` does not copy (§3).
- **`--size`** is the slide size, 960 x 540 pt (`16:9`, the default) or
  720 x 540 pt (`4:3`).
- **`--accents`** is one to six colours `#RRGGBB`, separated by commas:
  the theme's `accent1` and those after it, in order; the others keep
  their defaults. `accent1` is also the colour of bullets and of the bars
  the layouts draw. No text of the layouts has an accent colour or stands
  on one.
- **`--fonts`** is the theme's font for all text, or the font of titles
  and that of the other text, separated by a comma. The default is
  Calibri. The tool does not check that a font exists, and does not embed
  it.
- A value of these flags in another form is `usage` at the flag, exit 2,
  and nothing is written.
- The layouts' boxes, colours, spacing and text sizes are for `read` and
  `help create` to say: they may change with a release (§11). The
  addresses, names and placeholders in the table do not.

## 5. Dry run, staleness, files

- `--dry-run` does everything except write: same validation, same result
  apart from `dry_run: true` and no `saved` or `new_base`. A plan that
  passes a dry run and is applied to the same bytes succeeds with the
  same `changed`, `deleted`, `aliases` and `hazards`.
- `base` is `sha256:` and the hex SHA-256 of the file's bytes. When a plan
  has `base` and the file differs, the plan is refused with `stale_base`.
  It is a guard only: leaving it out means "the file as it is now". It
  never changes the output and never feeds id derivation.
- There is no preview key or confirm step. Preview is `--dry-run`; the
  guard is `base`.
- Paths: any path the caller gives, relative to the working directory or
  absolute. The plan is a file or `-` for stdin. The tool writes only the
  file named by `-o`, or the input in place (atomically) without `-o`.
  **pptx, vsdx**: a plan that changes nothing writes no file, `-o`
  included: the
  result has no `saved`, empty `parts` and `new_base` equal to `base`,
  so the input is still the document (a caller that needs the file at
  `-o` copies it).
  It never writes anywhere else and never follows a path taken from
  inside a document. Confining the tool to a directory is the caller's
  job (sandbox, working directory).
- **pptx, vsdx**: an op's `image` (and pptx `svg`) may name a file to
  read, by the same path rule. The tool reads it and never writes it;
  it is the only file besides the document and the plan that a
  command reads. `documentdriver vsdx media` writes only its `-o`.
- Output is deterministic: the same document and the same ops give the
  same bytes, except fresh GUIDs and timestamps the format requires.

## 6. Addresses

An address is a string that names one thing in one document.

| Kind | Form | Tool | Stable across edits |
| --- | --- | --- | --- |
| slide | `slide3` (part name; not its place in the order, which `read` lists as `index`) | pptx | yes, across `slide.reorder`, `slide.duplicate`, `slide.add` and `slide.delete` of other slides |
| layout | `slideLayout2` (part name, as `read` lists it in `layouts`; taken only by `slide.add`) | pptx | yes |
| object | `slide3/s17`; `slide3/s17~2` for the second object sharing id 17. An object whose `cNvPr` id is empty or holds `/`, `#`, `:` or `~` has no address: `read` leaves it (and a group's members) out with a slide note (§10) | pptx | yes (`~n` is positional) |
| connection site | `s12:3`: object on the connector's own slide, site index; `none` | pptx | yes |
| table cell | `slide3/s17/row:2/cell:1` (1-based, no leading zero: `row:01` is `invalid_operation`) in the table `slide3/s17`; a row holds one cell per grid column, so `cell:c` is also the grid column. `$name/row:2/cell:1` with an alias | pptx | positional |
| table row, column | `slide3/s17/row:2`, `slide3/s17/column:3` (1-based, no leading zero; `column:c` is the grid column `cell:c` lies in), taken by `row.insert`, `row.delete`, `column.insert`, `column.delete`; `$name/row:2` with an alias | pptx | positional |
| equation | `slide3/s17/equation:1` (1-based, in document order in the text of the object, of the table cell `slide3/s17/row:2/cell:1/equation:1`, or of the slide's notes `slide3/equation:1`): a placeholder (§7), taken by `text.set`'s `delete`. `$name/equation:1` (`$name/row:2/cell:1/equation:1`) with an alias, in `delete` and in a placeholder's `data-ref` | pptx | positional |
| field | `slide3/s17/field:1`, in the same places and forms as an equation, numbered apart from them: a placeholder (§7) | pptx | positional |
| paragraph | `0A1B2C3D` (eight upper-case hex digits); `0A1B2C3D~2` for the second paragraph sharing that id | docx | yes (`~n` is positional) |
| equation | `0A1B2C3D/equation:2` (1-based, in the paragraph) | docx | positional |
| opaque content | `0A1B2C3D/opaque:2` (1-based, in the paragraph): a placeholder (§7) | docx | positional |
| table, row, column, cell | `table:1`, `table:1/row:2`, `table:1/column:3`, `table:1/row:2/cell:1` (1-based). `cell:c` counts the row's cells (the `<td>` position `read` shows); `column:n` counts grid columns. Tables are counted in document order, nested ones and those `read` does not show included; a table in a text box, which the markup shows without addresses, or inside content `read` leaves out, such as a run, is left out of `tables` with a note at its address, and the table operations refuse it with `operation_failed` | docx | positional |
| section | `section:0A1B2C3D` (the id of the paragraph that ends it, as `read` shows it), `section:final` (the last section, which no paragraph ends); `section:2` (1-based) as a shorthand | docx | yes (`section:N` is positional) |
| comment, revision | `comment:3`, `revision:7` (the file's id) | docx | yes |
| bookmark | `bookmark:Name` | docx | yes |
| sheet | `sheet:Budget` (the sheet's name) | xlsx | until renamed |
| cell, range | `Budget!B2`, `Budget!A1:D10`; a name that needs quoting is quoted as Excel does, `'Q1 Budget'!A1`, `'Bob''s'!A1`. Always sheet-qualified; `$` is refused | xlsx | positional |
| rows, columns | `Budget!5:7`, `Budget!C:E` | xlsx | positional |
| name | `name:Tax_Rate` (workbook scope), `name:Budget!Local` (sheet scope) | xlsx | yes |
| table | `table:Sales`, `table:Sales/column:Amount` | xlsx | yes |
| opaque content | `sheet:Budget/opaque:2` (1-based, in the sheet): a chart, image, pivot table or other object the tool does not edit | xlsx | positional |
| page | `page0` (the page's stored ID); `page0~2` for the second page sharing it | vsdx | yes |
| master | `master2` (stored ID), read only | vsdx | yes |
| object | `page0/s5`, `master2/s5`; `page0/s5~2` for the second shape sharing id 5. Group children are addressed by their own id; `parent` names the group. A shape stored with `Del` true (Visio's marker for a master sub-shape an instance deleted, ID 4294967295) is not an object: `read`, `find` and the SVG leave it out, no address names it (`not_found`), no op writes it, a copy of its instance keeps it byte for byte, and its ID is not one a new shape counts from (a new shape takes one more than the largest live ID, never a marker's). A page whose live shape already holds ID 4294967295 refuses a new shape as `operation_failed` at `at` | vsdx | yes (`~n` is positional) |
| connection site | `s12:3` (point 3 of object 12 on the connector's page), `s12` (the whole shape); `none`. A plan may name a point by its side, `s12:top` (§3, Glue). `read` also shows, read only, glue to another cell as `s12@Geometry1.X2` and glue to a shape the page lacks as `#12` | vsdx | yes |
| shape data row | `page0/s5/prop:Cost` (the row name) | vsdx | yes |
| layer | `page0/layer:Connector` (the layer's name; `page0/layer:` for a layer stored with an empty name); `page.set` `layers` writes them by `index` | vsdx | until renamed |
| field | `page0/s5/field:1` (1-based in the shape's text): a placeholder (§7) | vsdx | positional |
| media part | `/visio/media/image1.png` (the part name), as `read` shows it in a picture's `image`; taken by `image` and by `documentdriver vsdx media` | vsdx | until the image is replaced |
| alias | `$name`, defined by an earlier op's `as` in the same plan. **pptx**: an alias of `slide.add` or `slide.duplicate` is a slide address wherever one is taken, and the first segment of an object address (`$name/s2`). **vsdx**: followed by any suffix the named address takes (`$r/prop:Cost`, `$r:2`) | all | for the plan |

- Composite addresses nest with `/`; a kind and its number join with `:`.
- Numbers in addresses have no sign and no leading zero: `row:01`,
  `table:+1` and `comment:007` are malformed.
- **Malformed and missing addresses** (all four tools). An address
  outside the forms above is `invalid_operation` at the field that holds
  it (`ops[n].at`, `ops[n].at[1]`, `ops[n].to`, `ops[n].from_glue`),
  found with the plan and reported with its other faults, before the
  document is read. A pptx object id is `s` and the id as `read` shows
  it, with `~n` (n from 1) for the nth object sharing it: `slide3/zz`,
  `slide3/s` and `slide3/s2~0` are malformed, and a connection site
  names an object on the connector's own slide (`s12:3`, not
  `slide3/s12:3`). A docx paragraph address is eight upper-case hex
  digits (with `~n`) or an alias alone (`$t/row:1` is malformed). A
  well-formed address that names nothing in the document is
  `not_found` at that same field, its message naming the address as
  the plan wrote it.
- **Stable** addresses are ids stored in the file. Editing other things
  does not change them.
- **Positional** addresses are counted, so they are resolved against the
  document as it stands when that op runs: after `row.insert` before row
  2, the old row 2 is `row:3` for every later op. To refer to something
  an earlier op made, give it `as` and use `$name`; do not count.
  `read` after `apply` gives the new numbers.
- **Paragraph ids.** A paragraph's id is its `w14:paraId`. For a
  paragraph without one, the tool assigns an id that is a function of
  the file's bytes, so every read of the same file shows the same ids.
  Any `apply` that writes the file stores the assigned ids for the whole
  document (the one exception to §9), so ids stay the same across edits.
  `read` reports how many are not yet stored (`id_repairs_needed`).
  Duplicate ids already in the file are never rewritten: the first
  paragraph is `0A1B2C3D`, the second `0A1B2C3D~2`, as for pptx objects.
  A stored id outside the range ECMA-376 allows (`00000000`, or
  `80000000` and above) is not rewritten either: it is still the
  paragraph's address, and a plan takes it. Ids the tool assigns are
  always in range.
  A paragraph of a header, footer or note is addressed by its stored
  `w14:paraId` only (the read markup shows it as the paragraph's `id`;
  one without a stored id has none), counted with `~n` across those
  stories; a body paragraph with the same address wins. Such a
  paragraph is listed in `changed` once, however many sections show it,
  with the markup of the smallest block of its header, footer or note
  that holds it (the paragraph as `read` shows it there, or its list, in
  a table cell too), as a body paragraph is.
  An operation that edits main-document paragraphs
  only (`table.insert`, `list.set`, `section.set_boundary`,
  `comment.add`, `equation.replace`, `equation.delete`) refuses such an
  address with `operation_failed` at `at`, naming the part that holds
  the paragraph; `not_found` is for an address no story holds.
- **Cells and grid columns.** A table has a grid of columns; a cell
  that spans several (`colspan`) takes that many. `table:1/row:2/cell:3`
  is the third cell of the row, wherever it sits in the grid;
  `table:1/column:3` is the third grid column. `read` shows each cell's
  grid column (`grid_column`, counting the columns a row skips with
  `w:gridBefore`) and its spans, and `cell.merge` counts
  `row_span` and `column_span` in grid units.
- **Sections.** A section is named by its boundary paragraph, the one
  whose properties carry the section's `w:sectPr`: `section:0A1B2C3D`.
  The last section has none and is always `section:final`. A
  boundary paragraph sharing a duplicated id is `section:0A1B2C3D~2`,
  as for paragraphs. A value of eight hex digits (with its `~n`) is
  always a paragraph id; any other is a number
  (`section:2`, counted from 1 in body order, the body's implicit
  final section included). A boundary paragraph an earlier op joined
  into another is followed to the survivor.
- **Tables.** `table:` takes a number in docx (`table:1`, positional)
  and a name in xlsx (`table:Sales`, the table's stored name).
- **xlsx cells.** References are A1 only; there is no R1C1. A sheet
  name is quoted when Excel would quote it, with `''` for a quote
  inside it. `read --range` also takes a `name:` or `table:` address
  that resolves to one plain range; ops take A1 forms only. A row or
  column insert renumbers what follows it, so later ops in the plan see
  the new positions.
- Aliases live for one plan. The result's `aliases` gives the real
  address to use afterwards.

### Text selection

Text inside a paragraph is addressed by content, never by offsets.

- The text `select` matches is the paragraph's **final view**: the text
  as it reads with every tracked change accepted (insertions in,
  deletions out). An equation counts as one U+FFFC character and a line
  break as `\n`; a tab is `\t`. Matching is exact, case-sensitive, on
  Unicode scalar values, with no normalisation. `read` shows this text
  for ambiguous paragraphs in `selections.paragraphs` as `[at, selectable_text]`:
  the body's, then those read shows with an address in the headers,
  footers, footnotes and endnotes, in `find`'s order (a note's first
  paragraph, whose mark is a placeholder, included).
  `find` uses `text` for selection unless `selectable_text` is present.
  The override appears exactly when the strings differ, even when empty.
- **A span** is `at` + `select`, plus `occurrence` (1-based) or `all`
  where the op allows it. One match needs neither. Several matches with
  neither is `ambiguous`; no match is `not_found`.
- docx: `text.replace`, `text.insert`, `text.format` and `comment.add` may
  leave `at` out when they have a `select`. The text is then looked for in
  the whole document, as `find` searches it, and must be there once, or
  `occurrence` counts its matches through the document. Without `at` and
  without `select` such an op is `invalid_plan`. The other operations
  take an address, which `find` shows, and `read` with `--ids`.
- **A whole paragraph** is `at` with no `select`.
- **An insertion point** is `position: "before" | "after"` with a span
  (just before or after the selected text), or with `at` alone (the
  start or end of the paragraph). `text.insert` takes one. docx: text
  inserted at a point takes the formatting of the text before it, else
  after it, passing over line, page and column breaks (`read` shows a
  break beside text in that text's formatting); only in a paragraph of
  breaks alone does it take a break's.
- A selection may contain an equation or a break; the op then replaces
  or keeps it as the op's help says, and never drops it silently.
- docx: a span that overlaps a ruby's text (its annotation or base, in
  part or whole), or an insertion point inside a ruby, is refused with
  `operation_failed` at `select`, naming the ruby's placeholder address
  (`0A1B2C3D/opaque:1`), by `text.replace`, `text.revise`,
  `text.insert`, `text.format`, `comment.add` and `bookmark.add`;
  points at a ruby's start or end are outside it.
  Text inserted at such a point takes the
  formatting of the ruby's base text where that is the text beside
  it, never the annotation's.
- **Anchors** (where a comment or bookmark sits) have one shape wherever
  they appear: `{"at","select","occurrence","start","end"}`. `start` and
  `end` (offsets in the final-view text) are output only, for
  orientation; no plan field takes an offset.

## 7. HTML

Text content is read and written as HTML: pptx and vsdx text bodies
and docx `markup`, all written in plans as `html`.

Input policy, both tools: **HTML5 syntax, strict meaning.**

- Parsed by one HTML5 tokenizer and tree builder (`crates/htmlx`). A
  tokenizer parse error refuses the plan, with the WHATWG error name and
  a `span`.
- Repairs that cannot change meaning are applied: optional end tags
  (`p`, `li`, `td`, `tr`, …), void elements, named character references,
  and `<x/>` for the empty elements `read` writes.
- **Derived attributes are ignored on input.** Attributes that `read`
  writes to describe the document (list markers, authors, revision ids,
  loss notes: marked read-only in `help html`) may be sent back changed,
  unchanged or not at all; they never affect the edit.
- **Unknown things are refused**, never dropped or guessed
  (`invalid_operation`, `path` naming the attribute or element): an
  element or attribute that is not in `help html`, a style property the
  format cannot store, misnested tags, repairs that would move or
  duplicate content, scripts, event handlers, stylesheets, external
  resources.
- **`read` never writes markup that `apply` refuses.** What `read`
  writes, `apply` accepts unchanged (round trip).
- **Placeholders.** Existing content the HTML cannot express (a drawing,
  a chart, a content control, a field the tool does not model) is written
  as an empty placeholder that carries its address, as equations do:
  `<opaque data-ref="0A1B2C3D/opaque:2" data-kind="drawing"></opaque>`
  and `<equation data-ref="0A1B2C3D/equation:1" …>`. Sent back, a
  placeholder keeps its original bytes exactly; it may be moved within
  the same `html`. A `data-ref` that names nothing in the content being
  replaced is `not_found`. docx: a ruby (furigana, `w:ruby`, inside a
  run as Word stores it or at paragraph level) is a placeholder whose
  text read shows: `<span data-ref="0A1B2C3D/opaque:1"
  data-kind="ruby">` around its annotation and then its base text, the
  text `find` gives; sent back it keeps its bytes, and an edit to its
  text is refused. An
  optional hyphen (`w:softHyphen`) is the character U+00AD in read's
  markup and in `find`'s text, as a non-breaking hyphen is U+2011; U+00AD
  in `html` (`&shy;`) or in a text op's `with` is written as
  `w:softHyphen`, and U+2011 as `w:noBreakHyphen`, never as a character
  inside `w:t`.
- **Text boxes** (docx). The placeholder of a drawing holding text boxes
  is followed, after the section (a header's, footer's or note's after
  that story), by one `<aside data-box="0A1B2C3D/opaque:2">` per box with
  its paragraphs, each with its `id`: the text ops, `paragraph.replace`,
  `comment.add` and the revision ops take them as in a table cell.
  Word stores most boxes twice, the second copy for older programs.
  `read` shows the first; an edit is written to both, and the second has
  no address (`not_found`). When the two read differently, `read` notes it
  and an edit changes only the one shown and gives the hazard
  `text-box-copy`. The words of a text box in a comment are in the
  comment's `text`, with a note; no operation changes them.
- **Other stored forms** (docx). Paragraphs, or part of one, can be stored
  in several forms for different programs (`mc:AlternateContent`).
  `read` shows the one for older programs and notes each other form that
  holds text; no operation changes that one, and its paragraphs have no
  address (`not_found`).
- **Leaving something out is refused, not a deletion.** The `html` of a
  `replace` or `set` op must account for every placeholder, equation and
  paragraph of the content it replaces: each is either sent back or
  listed in the op's `delete` field (a list of their addresses). An op
  whose `html` omits one that `delete` does not list is refused
  with `operation_failed`, `path` `ops[n].html`, and `detail` listing the
  addresses left out. What `delete` lists is deleted (in track mode, as
  a tracked deletion) and appears in the result's `deleted`.

**pptx** equations: an
equation in a paragraph (`a14:m`, Office Math, as PowerPoint 2010 and
later write it, in the paragraph itself) is a placeholder,
`<opaque data-ref="slide3/s17/equation:1" data-kind="equation"></opaque>`
(`data-kind` is derived): `read` does not show its content (LaTeX, as
docx shows equations, needs the OMML converter in a package pptx may
import), and in plain text it counts as U+FFFC, so `text.replace`
matches no text across it and refuses (`operation_failed`) a match
that crosses it. It follows the placeholder rules above in `text.set`
and `slide.set_speaker_notes`: sent back, the equation keeps its bytes, in
place or moved anywhere in the same `html` (into another paragraph
included); left out, it is refused unless `text.set`'s `delete` lists
it, which deletes it and lists it in the result's `deleted` when the
input had it: the equations of an object the plan made (object.add,
object.duplicate's copy and what it holds, an object on a slide the
plan made) are not listed
(`slide.set_speaker_notes` has no `delete`). An object the plan made names its
equations through its alias, `$name/equation:1`, as read would show
them under its address. A `data-ref` or `delete` entry
that names no equation of the text being replaced (another object's,
a number past the last), or names one twice, is `not_found` at
`ops[n].html` or `ops[n].delete[i]`. An object PowerPoint writes in
`mc:AlternateContent`, an a14 choice with the equation and a fallback
whose picture shows the whole text, takes a `text.set` that keeps every
equation, in its order, and a `text.replace`: the choice is written and the fallback, picture
and all, stays as it was, reported as the hazard `stale-picture`, on copies the plan makes of it
afterwards too (a
fallback that holds text and no picture is written too, without the
equations). Deleting or reordering an equation is refused
(`operation_failed` at `ops[n].delete`, or `ops[n].html` for a
reorder). An `a14:m` inside a paragraph's own
`mc:AlternateContent` is not shown; such a paragraph is rewritten
only when the `html` leaves it unchanged. Writing a new equation is
not supported.

**pptx** fields (`a:fld`: a slide number, a date) are placeholders too,
`<opaque data-ref="slide3/s17/field:1" data-kind="field"
data-text="3"></opaque>` (`data-text`, the text the file last stored, is
derived), and follow the same rules as equations, with two differences:
a field has formatting, which stands around it (`<b><opaque …></b>`) and
may be changed, and one in an `mc:AlternateContent` object may be moved or
deleted. `text.replace` matches the text a field shows, and refuses
(`operation_failed`) a match that touches one. A field inside a
paragraph's own `mc:AlternateContent` shows as plain text, and is as safe:
an `html` that changes, moves or leaves out such a paragraph is refused, as
is a `text.replace` that touches the field. Writing a new field is not
supported.

**vsdx** text uses the pptx text grammar's subset that Visio stores
(`help html`): `<p>`, `<ul><li>` (`data-char`), `<b> <i> <u> <s>`,
`<br/>` (stored as U+2028, Visio's line break in a paragraph:
**Visio unconfirmed, VE7**); `<span style>` with `font-weight`, `font-style`,
`text-decoration` (with the `normal` and `none` forms), `font-size`
(at least 1pt, Visio's minimum; less is refused),
`color`, `font-family` (one name; a plain one, `Calibri`, is taken
without its quotes, a list is refused), and `data-color` beside `color`
in pptx's canonical form (always `#RRGGBB`: Visio text has no theme colour
references; on input `data-color` must agree with `color`);
paragraph `style` with `text-align`, `margin-left`, `margin-right`,
`text-indent`, `margin-top`, `margin-bottom`, `line-height`. Fields
are placeholders, `<opaque data-ref="page0/s5/field:1"
data-kind="field" data-text="3"></opaque>` (`data-text`, the cached
display text, is derived), and follow the placeholder rules above:
`text.set` must send each back or list it in `delete`. As in
pptx, the HTML shows only the text's own formatting, never what it
inherits from style sheets or, under a shape's own text, from its
master; an "off" form (`font-weight:normal`) appears only where it
clears what the next sheet sets. When `text.replace` gives a shape
that showed its master's text text of its own, the master's
formatting still applies in Visio but is inherited, so the HTML no
longer shows it. A trailing line feed of the stored text adds no
empty paragraph. What the HTML does not show (tab runs,
sub/superscript position, case, small caps, double underline, letter
spacing, language, Asian fonts, force-justify) is kept from the run
or paragraph replaced. `<a href>`, `<ol>`, `data-level` and every
other element or attribute outside the subset are refused by name.
HTML is checked with the rest of the plan, before the document opens,
and every fault comes back together with the path forms above
(`ops[0].html<a>`, `ops[1].html@bogus`).

Attribute conventions, both tools:

- `id` is the element's address (§6).
- Standard HTML is used where HTML has the concept: `<b> <i> <u> <s>
  <sup> <sub> <a href> <br> <ol start type> <ins> <del>`, `style` for
  the listed CSS properties, `lang`, `hidden`.
- Everything else is `data-<name>`: lower case, words joined by `-`, no
  tool or format prefix (`data-revision`, not `data-docx-revision`). The
  JSON key `foo_bar` and the attribute `data-foo-bar` name the same fact.
- The same name means the same thing in both tools: `data-level` (list or
  outline level; docx counts from 0, 0 to 8, and pptx from 1, 1 to 9),
  `data-color`, `data-highlight`, `data-kind`.
- Equations are `<equation display="inline|block">LaTeX</equation>`.

docx dialect: the elements,
attributes and style properties docx `html` knows. Any other is refused.
Knowing one does not mean every surface takes it: `create` and each plan
operation take those their own rules allow (`create` refuses `<ins>`,
`<del>` and comment markers, for example).

- Elements: `<p>`, `<h1>` to `<h6>`, `<ul>`, `<ol>`, `<li>`, `<table>`,
  `<thead>`, `<tbody>`, `<tfoot>`, `<tr>`, `<td>`, `<th>`, `<b>`,
  `<strong>`, `<i>`, `<em>`, `<u>`, `<s>`, `<strike>`, `<sup>`, `<sub>`,
  `<mark>`, `<span>`, `<a>`, `<br>`, `<img>` (also `<image>`),
  `<equation>`, `<footnote>`, `<endnote>`, `<field>`, `<format>`,
  `<page-number>`, `<page-count>`, `<opaque>`, `<ins>`, `<del>`,
  `<comment-start>`, `<comment-end>`, `<header>`, `<footer>`,
  `<section>`, `<aside>`, `<div>`, `<blockquote>`, and around a whole
  document `<html>`, `<head>`, `<body>`, `<main>`, `<article>`.
- Attributes: `id`, `style`, `class`, `href`, `src`, `alt`, `width`,
  `height`, `w`, `h`, `type`, `start`, `colspan`, `rowspan`, `lang`,
  `dir`, `hidden`, `display`, `pending`, `contenteditable`, `xmlns`,
  `instr`, `author`, `rid`, `kind`, `first-page`, `first`, `even`,
  `default`, `latex`, `name`, `title`; `data-style`, `data-highlight`,
  `data-break`, `data-format`, `data-format-change`, `data-kind`,
  `data-field`, `data-first-page`, `data-indent-chars`, `data-list`,
  `data-level`, `data-level-text`, `data-comment-start`,
  `data-comment-end`; and those `read` writes to describe the document:
  `data-ref`, `data-ord`, `data-revision`, `data-author`, `data-number`,
  `data-marker`, `data-tab`, `data-loss`, `data-table`, `data-section`,
  `data-paragraph`, `data-box`, `data-notes`, `data-note`, `data-note-id`,
  `data-note-body`, `data-break-ins`, `data-break-del`, `data-href`,
  `data-image-part`, `data-image-rid`, `data-image-width`,
  `data-image-height`, `data-image-alt`, `data-image-unavailable`, and on
  a `<section>` `data-page-width-twips`, `data-page-height-twips`,
  `data-orientation`, `data-columns`, `data-column-spacing-twips`,
  `data-column-separator`, `data-break-type`, `data-page-number-format`,
  `data-page-number-start`.
- Style properties: of text, `font-weight`, `font-style`,
  `text-decoration` (also `text-decoration-line`), `vertical-align`,
  `color`, `font-size`, `font-family`, `background-color` (one of Word's
  highlight colours) and `white-space`; of a paragraph, those but
  `text-decoration-line` and `background-color`, and
  `text-align`, `margin-top`, `margin-bottom`, `margin-left`,
  `margin-right`, `text-indent` and `line-height`. `style` is taken on
  a paragraph or heading, a `<span>` and the formatting elements `<b>` to
  `<sub>` above, and in `create` on a table, row or cell; on any other
  element it is refused.
- Style properties of a table, row or cell, in `create`: those `read`
  writes, and other CSS that can only mean the same. `read` always shows
  the first form.
  - Lengths are in `pt`; `px` (0.75 points) and a bare `0` are taken.
    Colours are `#RRGGBB`; `#RGB` is taken.
  - `<table>`, `<td>` and `<th>`: `border-top`, `border-right`,
    `border-bottom` and `border-left`, each `<width> <style> <colour>`
    (`0.5pt solid #000000`; styles `none`, `solid`, `double`, `dotted`,
    `dashed`; colour `currentColor` is automatic), and `padding-top` to
    `padding-left`, written as `table.format` and `cell.format` write
    `borders` and `padding`. `border` is all four sides and `padding`
    one to four lengths, the later property of a style winning; a
    border's parts may come in any order, its colour may be left out
    (automatic), and `none` or `0` alone is no border. A width is
    quarter points, or whole eighths, which is how a document holds it.
  - `text-align` on `<td>` or `<th>` is that of each paragraph in the
    cell that gives none; `read` shows it on the paragraphs.
  - `border-collapse:collapse` is what Word does, and changes nothing.
  - `create` reports every style property and table attribute it refuses
    in the HTML together, each once for an element name, with the
    property, attribute or operation that does it.

docx footnotes and endnotes: `<footnote>…</footnote>` is inline content
that writes a **new** footnote: its reference where the element stands
(a run in the document's footnote reference character style, found by
its name, or superscript when the document has none) and its content,
inline content, as the note's one paragraph (Word's note mark, a space,
then the content, in the footnote text style when the document has
it). The note takes the next free id and the footnotes part, its
relationship, content type and Word's separator notes (ids -1 and 0,
named in the settings' `footnotePr`) are added when the document has
none. `<endnote>…</endnote>` is the same for a new endnote: the
endnote reference and endnote text styles, `word/endnotes.xml` and the
settings' `endnotePr`. Tracked, the reference run and the note's content
are the author's insertion.

- Allowed in `create` (body paragraphs and table cells),
  `paragraph.insert`, `paragraph.replace` and `text.insert`'s `html`, in
  a paragraph of the document's body (a table cell included). Refused
  with `invalid_operation` at `<field><footnote>` (`ops[0].html<footnote>`;
  `<field><endnote>` for an endnote):
  in a paragraph of a header, footer, note, comment or text box; in
  `header.set`, `footer.set`, `table.insert`, `row.insert` and `column.insert` cells; inside a
  `<footnote>` or an `<endnote>` (at the inner note's element). An image in a note's content is refused at `html<img>`
  (create) or the field (operations), a placeholder at the field.
- `read` shows a note as it shows existing ones: the reference as the
  placeholder `<sup data-note="footnote" data-note-id data-ref>` and the
  content in `<aside data-notes="footnote">` (`"endnote"` for endnotes), its paragraph with its `id`
  (address it with the text ops and `paragraph.format`). Sent back, the `<sup>` keeps its note;
  a `<footnote>` or `<endnote>` always makes a new one. To `create`, the `<sup>` and its
  note in the `<aside>` make a new note with that content (§4).
- A note goes with its last reference:
  when a plan removes every reference
  to a note, with the paragraph, row, table or placeholder (a
  `delete` address) that held it, or by settling a revision, the note
  is removed too, and its paragraphs are listed in `deleted`. A
  tracked deletion keeps its reference (inside the deletion), so the
  note stays until the deletion is accepted; the note's content is not
  marked deleted. A note another reference still names stays, and a
  note the input already had with no reference is left as it is
  (§10). A plan that writes a note and deletes its reference again
  writes nothing.
- A note of several paragraphs:
  `read` shows each of them in the note's
  `<div data-note-body>`, with its `id`, and the text ops and
  `paragraph.format` edit each by that id; `create` writes one from `read`'s markup (§4). A
  `<footnote>` or `<endnote>` holds inline content, one paragraph:
  block content inside it is refused, so an operation writes a new
  note of one paragraph only.

docx, where HTML is a whole paragraph (`paragraph.insert`, and
`paragraph.replace`, each `html` value or list item):

- One block element, `<p>` or `<h1>`..`<h6>`, in the form `read` shows
  it, is the paragraph: its storable attributes set the paragraph's
  properties (the heading tag's style, `data-style` or `class` for a
  `<p>`, the paragraph CSS in `style`); its derived attributes (`id`,
  list markers, revision marks, an equation's `data-ref` on insert) are
  ignored. A paragraph's markup from `read`, sent back, makes a
  paragraph that reads the same. `read` names no style for the
  document's default paragraph style; replaced with no style named, a
  paragraph that names the default style keeps it.
- Replaced, content the html shows as `read` does is the content
  already there: a character, tab or break whose text, link, field and
  formatting are the run's (each property its direct value or the value
  it inherits; a break's formatting only in a paragraph of breaks
  alone, the one place `read` shows it, and only the font, colour, size
  and bold or italic switched off that it shows there, on the
  paragraph) is unchanged, and so is a placeholder or equation sent
  back by its address. In direct mode the content unchanged at the
  start and the end of the paragraph keeps its bytes, so `read`'s
  markup sent back writes nothing. In track mode the unchanged start
  and end stay too, to whole words: a run they cut is split there (its
  properties on both halves), and only the content between is the
  author's deletion and insertion, so a one-word change records that
  word alone and a change inside a word records the whole word. A
  change that lies inside a hyperlink, a smart tag, custom XML or a text
  direction (`w:bdo`, `w:dir`) is recorded inside it, and the element
  stays: only the changed words are revised (a simple field beside them
  stays as it is; a change inside a field's result, or one that links
  its text elsewhere, is recorded with the field or link whole).
  New text the html links where a link
  beside it links goes into that link, never into a second link beside
  it: directly, into the kept link it touches; tracked, into the link
  whose old text it deletes, after the deletion.
  Every new run starts from the run at
  its place: a property inherited from a style stays inherited, and
  only the properties whose value the html changes are written. Content
  that stays the same at its place keeps everything the HTML does not
  show; changed or new text keeps of that only fonts, complex-script
  bold, italic and size, right-to-left direction (`w:rtl`), language and
  proofing, never hidden text, a character style the html does not name,
  or another property `read` does not show.
- Text in a direction of its own (`w:bdo`, `w:dir`), which `read` does
  not show, keeps it when rewritten: the new text goes inside, and so
  does text `paragraph.replace` or `text.replace` adds right after it
  (or right before it, at the start), and text `text.insert` places
  beside it. New text that would replace text
  inside and outside one in a single piece is refused with
  `operation_failed` at `html` or `select`; change each side by itself.
  A header or footer written anew reports direction it lost
  (`lost-direction`, §4).
- A line break rides in the run of the text before it; one that starts
  a run takes the formatting around it, so a paragraph that is one
  formatted break (read shows its formatting on the `<p>`) keeps it,
  in `create` too.
- The paragraph style named (`data-style`, `class` or a heading tag)
  must be declared, or defined in the same plan, unless it is the style
  the replaced paragraph already holds: a reference the styles part
  lacks, shown by `read`, is kept as it is; a change to an undeclared
  style is `not_found`. `line-height` takes every value `read` shows: a
  multiple of single spacing (stored to 1/240) or a length in `pt`
  (stored to 1/20 pt), from 0 up to what a stored line height holds.
- Replaced, a paragraph property of the block element's CSS
  (`margin-top`, `margin-bottom`, `line-height`, `margin-left`,
  `margin-right`, `text-indent`, `text-align`) that the paragraph does
  not set directly and whose value is the one it inherits (the document
  defaults, then the chain of the style it will have) is unchanged and
  not written, as for a run's inherited formatting: `read` shows the
  document defaults on a paragraph that names no style where the
  document has no default paragraph style, and that markup sent back
  writes nothing. A property the paragraph sets directly is written
  where its value differs. Left out, an indent or alignment the paragraph
  sets goes, so that it has its style's; layout (§8) stays, as `read` does
  not show it: `paragraph.format` with `clear` takes it away.
- `header.set` and `footer.set` take a table of the story back as `read`
  shows it with or without `--ids` and `--layout`.
- Indents (`margin-left`, `margin-right`, `text-indent`; ECMA-376 Part
  1 §17.3.1.12) are resolved attribute by attribute through the
  document defaults, the style chain and the paragraph's own `w:ind`.
  `read` shows a margin stated as `w:left` or `w:right`, or as their
  strict names `w:start` or `w:end` (a universal measure such as
  `-14.15pt` read to the twip), and the first line's offset (`w:hanging`
  as a negative `text-indent`, winning over `w:firstLine`). An indent
  in character units (`w:leftChars`, `w:startChars`, `w:rightChars`,
  `w:endChars`, `w:firstLineChars`, `w:hangingChars`), nonzero,
  overrides the twips beside it or inherited; its length depends on
  the font's character width, which `read` does not derive, so that
  indent is not shown (a zero character unit, Word's way to let twips
  override a style's, leaves the twips shown). A margin whose `w:left`
  and `w:start` disagree is not shown either. Replaced, an indent whose
  value is the one `read` shows is unchanged whatever form holds it, so
  `read`'s markup sent back writes nothing; an indent that changes, by
  `paragraph.replace` or `paragraph.format` (`indent_left`,
  `indent_right`, `first_line_indent`), is written in twips (`w:left`,
  `w:right`, `w:firstLine` or `w:hanging`; in a Strict document
  `w:start` and `w:end` for the margins; as a universal measure in
  points where the attribute holds one, or in a Strict document where it
  is new: lengths in §3) in place of its other forms,
  with a zero character unit where the paragraph would inherit a
  nonzero one, so `read` then shows the value written; the other
  indents keep their form.
- An alignment held as `start` or `end` (Strict's names of `left` and
  `right`, which Transitional also has: a paragraph's `w:jc`, a
  table's or row's), and a table's or cell's margin or border held as
  `w:start` or `w:end`, show as `left` or `right`; an alignment set to
  the one `read` shows under either name is unchanged.
- `paragraph.replace` refuses, in both modes and before it reads the
  html, a paragraph whose content it cannot keep whole, with
  `operation_failed` at `at` (`help paragraph.replace` lists these):
  one holding a field that is not one placeholder (a complex field
  that begins or ends outside the paragraph's content, or shares a run
  with other content at its ends); one holding another author's
  tracked change in its content (an insertion, a deletion or a run
  formatting change; the author's own pending insertion is edited, and
  a paragraph mark's revision stays); and one holding a comment's
  range or reference. Accept or reject the change, or resolve or
  remove the comment, first.
- A `<span data-style="Key">` names an existing character style or one
  defined in the same plan. Direct formatting inside the span takes
  precedence. Removing the reference leaves any direct formatting.
- Bare inline content is shorthand for the content alone: inserted, the
  paragraph takes the anchor's properties as Word's Enter does; replaced,
  it keeps the paragraph's properties.
- Two or more block elements in one value, or a block element inside
  inline content, are refused (`invalid_operation`, `path` the field):
  one paragraph per html value; use the list form for several.

docx hyperlinks: `read` shows a link's `href` as Word stores it: the
target of its relationship, followed by `#` and its `w:anchor` when it
has one (a place in the target page: `http://a.example/x#sec1`), or
`#` and the anchor alone for a link to a bookmark of the document. In
html, an `href` is written back the same way: split at its last `#`
into the relationship target and `w:anchor`, unless the part already
has a hyperlink relationship to the whole `href` (then that one, no
anchor); `#name` is a link to bookmark `name` with no relationship.
Replaced, a paragraph's links keep the relationships its own links
named, in order, so read's markup sent back writes nothing; adjacent
links with different `href`s stay separate links. Links in a new
note's content keep the whole `href` as their target. A link to a
target html refuses (a scheme other than `http`, `https`, `mailto` and
`tel`, such as `file:`) reads as `<a href="#" data-href="target">`;
sent back so in a `paragraph.replace` of the paragraph that holds such
a link, it keeps that link's relationship. Anywhere else `data-href`
adds nothing: the link goes to `#`, as with no `data-href`.

docx `create`: the body is paragraphs, headings, lists and tables; a
top-level `<equation display="block">` is a paragraph of its own. An
inline equation, like any inline content, goes inside a `<p>` (a
top-level one is refused). `create` accepts the markup `read` writes for
a whole document, including `<section>` and read's derived attributes,
which are ignored.

## 7a. Cell values

**xlsx** has no HTML: a cell's content is a JSON value, in the same
form in `read` output and in plans (`help values`).

| Value | Form |
| --- | --- |
| number | a JSON number, in the shortest form that reads back to the same double. NaN and infinities are refused |
| string | a JSON string; up to 32,767 characters. A string that starts with `=` is written `{"text":"=literal"}` |
| boolean | `true`, `false` |
| error | `{"error":"#N/A"}` (one of Excel's error values) |
| date and time | `{"date":"2024-03-01"}`, `{"date":"2024-03-01T13:30:00"}`, `{"time":"13:30:00"}` |
| formula | in a plan, a string starting with `=` (`"=B2+C2"`), up to 8,192 characters. In `read`, see below |
| empty | in `range.set`, `null` leaves the cell empty; `""` is the empty string |

- **Dates** are derived from the cell's number format and the
  workbook's date system (1900 or 1904). A serial number outside the
  range a date can show stays a number. A date written into a cell with
  no date format gets the built-in date format 14.
- **Formulas in `read`.** The default view, `cells`, shows a formula
  cell as `{"f":"=B2+C2","v":2400}`, with `v` the value the file stored
  and left out when it stored none. `--view values` shows the stored
  value only, `--view formulas` the formula only. A cell that shares a
  formula with others shows its own formula, written out. Function
  prefixes the file stores (`_xlfn.`) are not shown, and are added
  when a plan writes the function.
- Existing dynamic-array spills are read. The anchor shows its formula
  normally; each non-anchor cell is `{"v":3,"spill":"Budget!A1"}`
  (the anchor address). Legacy CSE array-formula members are marked the
  same way; help distinguishes CSE arrays from dynamic spills. Which
  functions spill is determined by `formula.IsDynamicArray`. New spill
  formulas are refused by writes, and a shift that cuts a spill is
  refused.
- A malformed formula is refused with `invalid_operation`, path
  `ops[n].value` (or the `values` element); so is a formula holding a
  character XML cannot store (§3), which a string value stores
  escaped.
- Rich text in a cell is read as its plain text; `text.replace` on a
  rich-text cell is refused with `operation_failed`.

## 8. Reading

- `read` is cheap to narrow: ask for less (`--slide`, `--ids`, `--region`,
  `--kind`, `--view`) instead of filtering afterwards.
- **pptx** `read <file>` gives the deck summary (`{"base","slides":[…],"layouts":[…],"properties":{…},"notes"}`),
  each `{"index","slide","part","title","objects","speaker_notes"}`: `speaker_notes` is
  the slide's speaker notes, the text of its notes slide's body
  placeholder (`p:ph type="body"`, not the slide image, header,
  footer, date or number placeholders) as HTML in `text.set`'s grammar
  (§7), the value `slide.set_speaker_notes` takes; an empty body is `"<p></p>"`.
  A slide without a notes slide has no `speaker_notes` key. A notes slide whose
  text cannot be shown (it cannot be read, or has no body placeholder or
  several) has no `speaker_notes` key either, and the result's `notes` list
  says why (`{"at":"slide3","reason":"notes: …"}`): the slide entry's
  `speaker_notes` is its notes, the result's `notes` the list of §4;
  `--slide slideN` gives its objects; `--format json|svg`; `--detail
  sites|full`; `--units pt|emu`.
- **pptx** a table object (kind `other`, type `table`) shows its grid
  at every detail: `cols`, the grid column widths, and `rows`, the row
  heights, in the selected units; and `cells`, a list of rows, each a
  list of one entry per grid column, row by row as the cell addresses
  count them (§6): `{"html"}` (the cell's text body in `text.set`'s
  grammar, §7, the value `text.set` at the cell takes; an empty cell is
  `"<p></p>"`), with `column_span` and `row_span` when the cell spans
  more than one column or row; `{"merged": true}` for a cell another
  cell's span covers, which shows nothing else; `{}` for a cell without
  a text body. Example:
  `"cols":[160,160],"rows":[29.2,29.2],"cells":[[{"html":"<p>Wide</p>","column_span":2},{"merged":true}],[{"html":"<p>a</p>"},{"html":"<p></p>"}]]`.
  A grid that cannot be read is left out with the reason in `omitted`
  (`--detail full`): `cells` when a row's cell count is not the grid's,
  a span is not a positive integer or reaches past the grid, a merge
  flag is not a boolean, a row holds another element, or there is no
  `a:tblGrid`; `cols` or `rows` alone when a width or height is not a
  whole number of EMU. `--detail full` adds `xml`, as for every object
  of kind `other`.
  `--format svg` shows the same grid: `data-cols` and `data-rows` on the
  table's `<g>`, and in it one `<g id="slide3/s17/row:1">` per row with one
  `<foreignObject id="slide3/s17/row:1/cell:1">` per grid column, whose
  ids are the addresses of §6. A cell holds its `html`, with
  `data-column-span` and `data-row-span` as above, and `data-merged="1"`
  for a merged cell; one without a text body is empty.
- **pptx** `layouts` lists the slide layouts, for each slide master in
  the presentation's order, its layouts in the master's order:
  `{"layout":"slideLayout2","part":"/ppt/slideLayouts/slideLayout2.xml","name":"Title and Content","type":"obj","master":"/ppt/slideMasters/slideMaster1.xml","placeholders":[{"type":"title"},{"idx":"1"}]}`.
  `layout` is the address `slide.add` takes (the part's file name
  without `.xml`, as a slide's address is); `name` and `type` are shown
  when the layout stores them; `placeholders` are those `slide.add`
  gives a slide made from the layout, in order, each as `read` shows an
  object's `ph`. A master or layout that cannot be read is left out,
  with a note at its part.
- **docx**, **xlsx**, **vsdx** and **pptx** `read <file>` (the summary;
  for docx `--kind document`) has `properties`: the core properties
  (`docProps/core.xml`) the package stores, each key only when its
  element is present (an empty element is `""`), keys in sorted order,
  of `title`, `subject`, `creator`, `keywords`, `description`,
  `last_modified_by`, `revision`, `created`, `modified`, `category`,
  `content_status`; values are the element's text as stored (dates
  are not reformatted). `{}` when the package has none. A part that
  cannot be read, a property stored twice or holding elements, or
  more than one relationship to core properties is left out with a
  note at the part (`docProps/core.xml`) or at `_rels/.rels`; pptx
  names parts with a leading slash in its notes, as it does for layouts
  (`/docProps/core.xml`, `/_rels/.rels`). In the pptx summary
  `properties` comes after `layouts` and before `notes`:
  `{"base","slides","layouts","properties","notes"}`.
- **docx** `read <file>` gives the document (`markup` and the tables,
  sections, equations, comments it refers to; the styles are in `--kind
  styles`, and `default_style` names the one of a paragraph that names
  none); `--kind
  document|comments|revisions|bookmarks|styles|assets`; `--view
  markup|final|original`. `find <file> <query> [--ignore-case] [--view]`
  gives `{"base","matches":[…]}`. With `--plain` they print text instead
  of JSON: `read` its `markup` and a line feed (only with `--kind
  document`), `find` one line per match, its `id` (empty when it has
  none), a tab and its `text`, in which a backslash, tab, line feed and
  carriage return are `\\`, `\t`, `\n` and `\r`; no match prints
  nothing. `base` and `notes` are not printed; `--pretty` with it is
  `usage`; errors are as ever. For each match use `selectable_text`
  when present and `text` otherwise (§6). find searches every paragraph
  read shows: the body's matches come first (each with its `index`),
  then those of its text boxes, then those of the headers and footers (the parts the sections name, in
  section order, headers before footers, each part once), then those of
  the footnotes and then the endnotes whose references the view shows
  (in the order first referenced; a note table's paragraphs included),
  the text boxes of a header, footer or note after it.
  A match outside the body has `story` (`header`, `footer`, `footnote`,
  `endnote` or `text_box`) and no `index`; its `id` is the address read shows and
  the text operations take, absent when read shows the paragraph
  without one. Comments are not searched (`read --kind comments`).
- **docx, formatting.** The markup shows formatting set on the text itself
  only where it differs from what the text has without it, by the
  document's defaults and its paragraph's style: a run that sets 11 points
  under a style of 11 points reads as plain text. Left out are only a font,
  size, colour or switch (bold, italic, ...) that change nothing. Black
  under a style with no colour is left out too, unless the text stands on
  a shading, a highlight, a page background or in a text box, where
  automatic text may not be black. What cannot be told is shown: a
  property that a character or table style also sets, or a theme font. So
  is all formatting of a run with a tracked formatting change. Sent back,
  such markup writes nothing, and the text keeps the properties it stores;
  `xml <address>` shows them.
- **docx, layout.** The markup leaves layout out: the `margin-top`,
  `margin-bottom`, `margin-right` and `line-height` of paragraphs, and every
  style property of a table, row or cell but its colours. When that leaves
  something out the result has `"left_out":["layout"]`, and `--format text`
  ends with a comment that says so; `--layout` shows it. Left indents, first
  line indents and alignment are always shown: they can say which clause
  belongs to which, and what is a title. `changed` and `diff` always show
  layout.
- **docx, pages.** `--offset n` leaves out the first n paragraphs and
  `--limit n` ends after n of them; headers, footers, notes and table cells
  are counted, in the order of the markup. `--around <address>` gives the
  `--limit` paragraphs (default 21) with that one in the middle; with
  `--offset` or a `--kind` it is `usage`, and an address the markup does
  not show is `not_found` at `--around`. When not every paragraph is shown
  the result has `"page":{"offset","count","total"}`: `offset` plus `count`
  is the next page's `--offset`, up to `total`. When more follow, it also
  has `"truncated":{"after"}` and a note. `--format text` ends with the same
  in a comment, `<!-- paragraphs 201 to 300 of 950; --offset 300 reads on -->`.
- **docx, addresses.** The markup has the `id` of paragraphs, tables, rows
  and cells only with `--ids`, in JSON and in text. The other members of the
  JSON (`tables`, `comments`, ...), `find`, `changed` and errors always give
  addresses.
- **docx, details.**
  Document reads (projection version 6) keep section layout in `sections`.
  HTML keeps the section index and first-page flag. A section's lengths
  are points, as `section.set_margins` and `section.set_layout` take
  them: `page_size` `w` and `h`, the seven `margins`, `columns` `space`
  and each column definition's `width` and `spacing` (a whole number,
  or a decimal that is a multiple of 0.05; a universal measure such as
  `1cm` is shown rounded to the twip, as Word reads it, and a stored
  value that is no length is left out). Read's margins and page size
  sent back write nothing. `section.set_margins` refuses margins that
  leave no text area (`invalid_operation` at the first of the pair it
  sets): `left` plus `right` at least the page width, or `top` plus
  `bottom` (each by its size) at least the page height, with the
  section's own values for the sides it leaves out. A header or footer
  with `explicit:false` is inherited. Section numbering includes breaks
  in content controls. Comment ranges stop at their end markers even
  between paragraphs or inside table cells.
  A repeated row layout may be `{"same_as_row":2}`, pointing to an earlier
  full row in that table (one-based). Only inventory properties and cell
  geometry repeat. Text and addresses remain in the HTML for each row.
  Document reads represent
  `selections.paragraphs` in order as pairs
  `[at, selectable_text]`. Repeated cell `properties` objects may be
  integer indexes into the result's zero-based `cell_properties` array.
  Dereferencing them restores the same objects. Row and cell positions
  and grid columns are unchanged. A table's, row's and cell's
  `properties` list the child elements of `w:tblPr`, `w:trPr` and
  `w:tcPr` (tracked change records left out) by local name, each with
  its attributes by local name and its own child elements shown the same
  way, as `"tblBorders":{"top":{"val":"single","sz":"4"}}`.
- **xlsx** `read <file>` gives the workbook summary:
  `{"base","sheets":[{"id","name","state","dimension","tables","opaque"}],"names","tables","properties","notes"}`.
  `dimension` is the range the file stores; the used range is shown
  only when a sheet is read. `--sheet` or `--range` gives cells,
  keyed by address:
  `{"base","sheet","range","view","cells":{"A1":"Item","D2":{"f":"=B2+C2","v":2400}},"merges":[…],"hyperlinks":[…],"validations":[…],"conditional_formats":[…],"auto_filter":{…},"notes":[]}`.
  `--view cells|values|formulas` (§7a); `--detail styles` adds
  `styles`, a list of `{"at", <format fields>}` regions;
  `--kind workbook|comments`: the names and tables are in the workbook
  summary.
- **xlsx** `read --detail styles` (with `--sheet` or `--range`; alone it
  is `usage`) lists rectangles of the stored cells in the rows read that
  share one format, in the order of their top-left cells:
  `{"at":"Budget!A1:D1","bold":true,"fill":"DDEBF7"}`. The fields are
  `range.format`'s, each derived from the cell's `cellXfs` entry:
  `number_format` (the code, General left out), `bold`, `italic`,
  `underline` (single), `color` and `fill` (`RRGGBB` from an opaque
  `rgb`; a fill only when solid), `align`, `valign`, `wrap`, `border`
  (when the four edges share a style and colour) and `border_color`
  (left out for the automatic colour). A field at Excel's default is
  left out (`[]` when no cell has a format); one these fields cannot
  show faithfully (a theme or indexed colour, a pattern or gradient
  fill, edges that differ, an underline other than single, a font name
  or size other than the workbook's default font, a value the schema
  does not allow) is left out with a `style` note, and so is the
  format a row or column gives the cells the file does not store. A
  region sent back as `range.format` changes nothing.
- **xlsx** `read --sheet` and `--range` list in `hyperlinks` the cell
  hyperlinks whose range intersects the range read (with `--sheet`,
  every hyperlink of the sheet, as validations), unclipped, in the
  order the sheet stores them (`[]` for none):
  `{"at":"Budget!A1","url":"https://example.com/","display":"Docs","tooltip":"Open"}`,
  `{"at":"Budget!B2:C3","location":"Other!A1"}`. `url` is the target of
  the link's external relationship and `location`, `display` and
  `tooltip` its attributes, each as stored and left out when absent
  or empty. A link whose range does not parse, or whose relationship
  is missing, not a hyperlink or not external, is left out with a note.
- **xlsx** `read --sheet` and `--range` list in `validations` the data
  validations with a cell in the range read (`--sheet`: the whole
  sheet, used range or not), each at its whole range, in the order the
  sheet stores them (`[]` for none):
  `{"at":"Budget!A2:A10 C2","type":"list","items":["Male","Female"],"allow_blank":true,"show_input_message":true,"show_error_message":true,"prompt":{"title":"Who","text":"Pick one"},"error":{"style":"stop","title":"No","text":"Not on the list"}}`,
  `{"at":"Budget!B2:B5","type":"whole","operator":"between","formula1":"=0","formula2":"=100"}`.
  `at` is the stored range, the first area sheet-qualified and the
  others after a space. `type` is `none` when the file stores none;
  `operator` and `error.style` are shown as stored (snake_case) and
  left out when absent; `formula1` and `formula2` are `=` and the
  formula as Excel shows it; a `list` whose `formula1` is one string of
  comma-separated items shows `items` instead; texts are shown as
  stored and left out when empty; booleans are shown when `true`. A
  validation whose range does not parse, whose `type`, `operator` or
  `errorStyle` is not a schema value, or that holds markup the tool
  does not model, and every extension-list (x14) validation, is left
  out with a note.
- **xlsx** `read --sheet` and `--range` list in `conditional_formats`
  the conditional formatting blocks with a cell in the range read
  (`--sheet`: the whole sheet), each at its whole range, in the order
  the sheet stores them (`[]` for none):
  `{"at":"Budget!B2:B10","rules":[{"type":"cell_is","priority":2,"operator":"greater_than","formulas":["=100"],"dxf":{"color":"9C0006","fill":"FFC7CE"}},{"type":"contains_text","priority":3,"text":"Grain","stop_if_true":true}]}`.
  `type` and `operator` are the schema's names in snake_case;
  `formulas` (`=` and the formula as Excel shows it) are shown for
  `cell_is` and `expression` rules; a text rule shows `text` and a
  blank rule nothing more when its stored formula is the one Excel
  writes (otherwise it shows its formulas and is read-only, with a
  note); `rank`, `percent`, `bottom`, `above_average` (when `false`),
  `equal_average`, `std_dev` and `stop_if_true` are shown when set.
  `dxf` is the rule's differential format in `range.format`'s fields
  (`bold`, `italic`, `underline`, `color`, `fill`, `border`,
  `border_color`), left out when it has none of them; what those
  fields cannot show (a number format, a font size, a theme colour, a
  pattern, unequal border edges, alignment) is left out with a note.
  A color scale, data bar or icon set, and a time-period or error rule,
  shows its `type` and `priority` only, with a note that it is
  read-only. A block whose range does not parse, or a pivot table's,
  and every rule an extension list (x14) holds, is left out with a
  note (note kind `conditional_format`).
- **xlsx** `read --sheet` and `--range` show in `auto_filter` the
  sheet's filter when its range meets the range read (`--sheet`: any),
  left out otherwise: `{"at":"Budget!A1:C10","columns":[{"column":"A","values":["East","West"],"blank":true},{"column":"C","custom":[{"operator":"greater_than","value":"100"},{"operator":"less_than","value":"500"}],"and":true}]}`.
  `columns` lists, in stored order, the filtered columns whose criteria
  it shows faithfully: a list of values (`values` as stored, `blank`
  when blank cells are shown too) or one or two custom conditions
  (`operator` the schema's name in snake_case, an absent one `equal`;
  `value` as stored, `*` and `?` wildcards included; `and` when both
  must hold); left out when there are none. Other criteria (dates by
  year, month or day, top ten, dynamic, colour and icon filters,
  Excel 2010 criteria in an extension list), button settings, a column
  outside the range and the sort state are left out with a note; a
  sheet with two filters, a filter that cannot be read or whose range
  does not parse is left out with a note (note kind `auto_filter`). The summary does not show
  filters.
- **xlsx** `read --kind comments` (alone or with `--sheet`; `--range`,
  `--view`, `--group`, `--limit` and `--detail` are `usage`) lists
  every sheet's comments in sheet order, each sheet's in the order it
  stores them: `{"comments":[{"at":"Budget!A1","author":"Ada","text":"Check the total"},
  {"at":"Budget!B2","author":"Dee","text":"Thread start","threaded":true,"replies":[{"author":"Dee","text":"A reply"}]}],"notes":[]}`.
  `text` is the comment's plain text (its runs joined, `_xHHHH_`
  decoded); `author` is the name the comments part lists, left out
  when absent. A cell with a threaded comment shows the thread (its
  first comment, its author from the persons part, its replies in
  order), not the placeholder note Excel stores with it. A comments
  part or threaded part that cannot be read is left out with a note.
- **xlsx** `read` returns at most `--limit` cells (default 10,000; `0`
  is no limit), cut at a row boundary. A cut read has
  `"truncated":{"next":"Budget!A501:D1000"}`, the range to read next,
  and a note.
- **xlsx** `read` has `"values_stale": true` when the workbook asks to
  be recalculated on open (§9): stored values may be out of date.
- **xlsx** `read` lists what it does not model as `opaque`
  (`{"id":"sheet:Budget/opaque:1","kind":"chart","range":"Budget!F2:M20"}`).
  Sheet kinds: `chart`, `image`, `shape`, `pivot_table`,
  `conditional_formatting` (an extension-list or pivot one; the
  others are in `conditional_formats`), `data_validation` (an
  extension-list or unmodeled one; the others are in `validations`), `sparkline`, `slicer`,
  `control`. Workbook kinds: `vba_project`, `external_link`,
  `connection`, `custom_xml`.
- **pptx** `find <file> <query> [--ignore-case] [--slide slideN]
  [--limit n]` gives `{"base","matches":[{"at","text"}],"notes"}`: each
  shape, table cell (`slide3/s17/row:2/cell:1`) and slide's speaker notes
  whose text contains the query, slides in presentation order, a slide's
  objects in paint order and then its notes (`at` is the slide).
  `text` is the whole text, plain: a paragraph or line break is `\n`, an
  equation one U+FFFC (its content is not searched), a field the text it
  shows. The empty query matches every text that is not empty.
  `text.replace` at `at` takes the query as `select` (with
  `--ignore-case`, spelled as `text` shows it), and refuses it when the
  match has `not_replaceable`, which says why: `field` (a match touches a
  field's text), `equation`, `line_break`, `paragraph_break`,
  `alternate_content` (a match touches a paragraph's own
  `mc:AlternateContent`), or `speaker_notes`
  (`slide.set_speaker_notes` writes them, whole). `--ignore-case`,
  `--limit` and `truncated` are as in vsdx; a slide, notes page or table
  that cannot be read is left out with a note, and a `--slide` that
  cannot be read is `unreadable_target`.
- **xlsx** `find <file> <query>` gives `{"base","matches":[…]}`: the
  cells whose text (`--view values`, default) or formula
  (`--view formulas`) contains the query.
- **vsdx** `read <file>` lists pages and masters:
  `{"base","pages":[{"id","name","size","orientation","print_orientation","background","background_page","objects"}],"masters":[{"id","name","name_u","objects"}],"properties","notes"}`.
  `objects` is left out of a page or master whose part cannot be found
  or read, with a note saying why; a drawing whose document
  relationships are missing lists no pages, with a note at that part.
  `--page page0` (or `--master master2`, read only) gives the page's
  objects in paint order, groups before their children, with
  **effective** values (after master and style inheritance), lengths
  in points (`--units in`: inches) on a frame whose origin is the
  page's top-left corner, y down. A master is shown in the frame of
  its own page sheet; one with no stored PageHeight shows no `box`,
  `from` or `to`, with a note. The page also has `layers`
  (`{id, name, index, visible, print}`, `lock` when set, and `color`
  when the layer has one: `{"hex": "#RRGGBB"}`, with `transparency`
  in percent when not 0; a colour the drawing cannot resolve is left
  out with a note; written by `page.set`, §3 Layers),
  `connections` (`{connector, from, to, from_glue, to_glue}`),
  `hazards` and `notes`. In the summary and in the page result,
  `background` is true on a page that is a background page (left out
  on a foreground page), and `background_page` is the address of the
  page this page uses as its background (left out when it uses none;
  a stored reference to a page the drawing lacks is shown as `#7`,
  read only, with a note). A page's objects never include its
  background's: read the background page itself.
- Object keys are pptx's where pptx has them (`id`, `kind`, `type`,
  `name`, `parent`, `hidden`, `box`, `rot`, `flip_h`, `flip_v`,
  `from`, `to`, `from_glue`, `to_glue`, `fill`, `line`, `html`,
  `from_side`, `to_side` (read only: the side, `top`, `right`,
  `bottom` or `left`, the point of `from_glue` or `to_glue` is on; left
  out when it is on none, §3, Glue), `sites` with `--detail sites` (beside it
  `site_names`, one per site in the same order: the number a plan gives
  the point and the side it is on, `["1 top", "2 right", "3"]`), `z`, `origins`, `omitted`, `xml` for
  kind `other` with `--detail full`); vsdx adds `name_u` (when it
  differs), `master`, `text` (plain), `props`, `hyperlinks`, `layers`, `glued`
  (control-handle glue, read only) and, with `--detail full`, `cells`
  (the shape's own stored cells, `{"n","v","u","f"}`), `geom`,
  `closed` and `points` on a path vsdx writes (§3, Paths), and
  `text_block` when the shape or its master stores a text block cell
  (§3, Text blocks). `fill` is
  `"none"`, `{"hex"}` or a pattern fill `{"hex","pattern","bg"}`
  (§3, Pattern fills). Kinds: `shape`,
  `connector` (any 1-D shape), `group`, `picture`, `other`. `line`
  is `{w, color, dash}` with `dash` the LinePattern as stored, a
  string. A connector shows the `fill` it stores or inherits, as
  Visio stores it on 1-D shapes; Visio draws no fill on an open
  path. A `props` entry is `{id, label, type, value}` with
  `format`, `unit` (a number's length unit, value in inches),
  `hidden` and `linked` when they apply; a date that is not stored in
  date form shows no `value`, with an omission.
- `hyperlinks` is shown on an object that stores or inherits a
  Hyperlink row: its effective rows (the master's, then the shape's
  own, merged by row name as shape data rows are), each
  `{"name","address","sub_address","description","extra_info","frame","sort_key","new_window","default","invisible"}`
  in that order, `name` always, a text member when it is not empty
  and a boolean when it is true; `origins.hyperlinks` is `local` when
  the shape stores one of the rows, else `master`. A boolean cell
  whose value is not a boolean is left out, with
  `hyperlinks[i].<Cell>` in `omitted`. The cells are also in `cells`
  (`Hyperlink.Row_1.Address`) with `--detail full`.
- `line` on a connector also has `begin` and `end`,
  `{"arrow","size"}` as §3, each shown only when its effective arrow
  is not `none`: the cell the shape stores, else its master's, else
  the line style's, as every `line` value, with the origin in
  `origins.line`. An end whose arrow is stored as `Themed` is left
  out (theme line ends are not derived), with `line.begin` or
  `line.end` in `omitted`; a size that is themed leaves `size` out of
  the entry the same way. An open path
  (§3, Paths) shows them the same way; other shapes show no `begin`
  or `end`.
- `shadow` is shown on a shape or group whose effective
  `ShdwPattern` is not 0: `{"color","transparency","offset"}` in the
  plan's form, each member from the effective cell (shape, master,
  fill style), with the origin in `origins.shadow`. No `shadow` key
  means no shadow or one not derived: a themed `ShdwPattern` (most
  themed drawings; theme shadows are not derived) is left out with
  `shadow` in `omitted`, reason `themed value not derived: …`; a
  themed member is left out of the
  object with `shadow.color` (and so on) in `omitted`. `offset` is
  shown only when the effective `ShapeShdwType` is 1; otherwise it is
  omitted with the reason `page default shadow not derived` (the page
  sheet's `ShdwOffsetX`/`ShdwOffsetY` are not shown). A non-zero `ShapeShdwBlur`, oblique
  angle or scale is not shown and is named in `omitted`. `read` never
  shows `"shadow": "none"`.
- A picture (kind `picture`: a Foreign shape with an image
  relationship) has `image`, the media part (`/visio/media/image1.png`),
  `media` `{"type","bytes","sha256","px"}` (the content type from the
  package; the part's size in bytes; the SHA-256 of its bytes; `px`
  `[w, h]` from the header for PNG and JPEG, otherwise left out with
  `media.px` in `omitted`, as for EMF), and `crop` `[l, t, r, b]` in
  percent when the Img cells are in the forms §3 writes and not all
  zero (any other form is `crop` in `omitted`). `read` never contains
  image bytes; `documentdriver vsdx media` extracts them. A picture whose
  relationship or part is missing shows no `image`, with a note.
- `origins` values: `local`, `inherited` (stored value, inherited
  formula), `master`, `style`, `theme`. A property shown from several
  cells takes the most inherited of their origins, in that order.
  Palette-index colours are shown resolved (`#RRGGBB`).
- Theme values. A cell stored as `Themed`
  (Visio's value for a cell whose bare `THEMEVAL()` formula, or an
  `Inh` over one, takes its value from the drawing's theme) is
  evaluated from the theme part and the shape's theme and quick style
  cells, and shown with origin `theme`, for these cells only:
  `FillForegnd` (fill colour), `FillPattern` (0 or 1: a theme fill
  with no fill or a solid fill), `LineColor`, `LineWeight`,
  `LinePattern` (0 or 1: a theme line with no fill, or a solid fill
  with a solid dash), and in the drawing view the Character `Color`
  and `Font` (the theme's Latin face, when its major and minor faces
  are the same). A shape whose `ThemeIndex`, `ColorSchemeIndex` or
  `FontSchemeIndex` is 0 (a cell no sheet stores is 0) has Visio's "No
  Theme" values: fill `#96AFCF`, line `#1F477D`, text `#000000`, and
  the root style sheet's value for the others. A theme index of 65534
  (the page's) on a shape inside a group takes the value the nearest
  enclosing group stores, when one does, before the page sheet's.
  Every other themed
  value, and one whose rule does not apply (a gradient or patterned
  theme fill, a dash other than solid, a colour modifier other than
  shade, a quick style colour of 200 or more, a custom or another
  scheme than the theme part's, a fill background `FillBkgnd`, line
  ends, shadows, the `QuickStyleVariation` contrast colour against a
  light background), is left out with its property in `omitted` and
  the reason `themed value not derived: ` followed by why (for
  example `colour modifier tint not derived`). A cell a shape
  inherits from its master shape or a style sheet whose formula (or
  the formula its `Inh` chain reaches) is
  `THEMEVAL(["name"][,default])` is evaluated for the inheriting
  shape, not shown as the value the master or style stored for
  itself: for a shape with No Theme its default (`RGB(r,g,b)` or a
  number with an optional unit), with the cell's origin; otherwise
  the theme value as above, origin `theme`, when the formula names no
  property or the cell's own (`THEMEVAL("LineColor",…)` in
  `LineColor`). Another property name (`THEMEVAL("ConnectorWeight")`
  in `LineWeight`), a default of another form, or a cell outside the
  list above (line ends) is left out the same way, for example
  `themed value not derived: THEMEVAL("ConnectorPattern") in a
  LinePattern cell not derived`. Sending a theme value
  back as `read` shows it writes nothing; a different value is stored
  on the shape, replacing that cell's theme formula as any write
  does. The rules and their sources are in docs/vsdx-design.md (Theme
  resolution); Visio is not available to confirm them.
- `orientation` is the page's shape from its size (absent when
  square); `print_orientation` the printer setting, absent when not
  stored; they may disagree. A page with a drawing scale has the note
  "drawing scale 1 in = 120 ft: lengths are stored drawing units"
  (with the page's own numbers and units), and its lengths are shown
  as stored (drawing units are not applied).
- `values_stale: true` on the summary and the page when the document
  asks Visio to recalculate on open.
- **vsdx** `find` gives `{"base","matches":[{"at","text"}],"notes"}`:
  each shape whose effective text, or shape data row whose value as
  read prints it, contains the query, pages in stored order;
  `--ignore-case` is simple Unicode case folding; at most `--limit`
  matches (default 10,000; 0 is no limit); a cut search has
  `"truncated":{"after":"<last at>"}` and a note.
- **vsdx** `xml <file> page0/s5` prints the shape's source bytes, its
  nested shapes included.
- **docx** `xml <file>` lists the package's parts as
  `{"base","parts":[{"name","content_type","size"}]}`, `name` as `apply`'s
  `parts` writes it (`/word/document.xml`), `content_type` the type the
  content types stream gives the name (empty when it gives none, or the
  package has no stream), `size` in bytes. `xml <file>
  <part>` prints that part's bytes exactly as the file holds them (the
  name with or without its leading slash, case ignored); a part that is
  not XML is refused with `usage`. `xml <file> <address>` prints the
  source bytes of the paragraph `read` shows with that `id`, in the main
  document, a header, a footer or a note: the `<w:p>` element as the part
  writes it, without the namespace declarations of its ancestors. A
  paragraph whose address the file does not yet hold (`read` gives it
  one; the tool writes it the first time it saves the document) prints
  without `w14:paraId`. An address no paragraph has is `not_found`. The
  output is the XML itself, not JSON, except for the list of parts.
- The same thing has the same shape in every kind and view that shows it
  (a comment thread in `--kind document` and `--kind comments`).

### xlsx read and find details

The doc comments of the types in `xlsx_model` and `xlsx_read`
are the precise rules.

- **find matches**: `{"base","matches":[{"cell":"Budget!A1","value":…}],"notes"}`; `value` is the cell as read shows it in the searched view (`--view values`: the value form of §7a; `--view formulas`: the formula string `"=…"`). Rationale: the address and the value are directly actionable.
- **find numbers and other non-text values** are matched against their text as read prints them: numbers in the shortest round-trip JSON form (`1200`, `0.5`, `1e-7`), dates and times as their ISO text, booleans as `true`/`false`, errors as the literal (`#N/A`). Rationale: find never disagrees with read.
- **find limit (new)**: default 10,000 matches, `--limit 0` unlimited; a search with more matches than the limit has `"truncated":{"after":"Budget!C17"}` (the last match returned) and a note; exactly `--limit` matches is not a cut. Rationale: find has no `--range` to resume with, so it names where it stopped.
- **find scope**: every worksheet in tab order, hidden ones included; `--sheet` takes `sheet:Name` or the bare name. The empty query matches every cell with a value (or formula). Rationale: as docx's find.
- **`--ignore-case`** uses simple Unicode case folding (one rune to one rune, no locale tailoring: `ß` does not match `ss`). Rationale: predictable and allocation-free.
- **read limit and truncation**: `next` keeps the requested range's form: `Budget!A501:D1000` for an area, `Budget!501:1000` for whole rows; its last row is the smaller of the range's and the used range's. A first row larger than the limit is read whole. Rationale: a read always progresses and `next` can be passed back as `--range`.
- **summary entries**: `sheets:[{"id","name","state","dimension","freeze","tables"}]` with `state` one of `visible`, `hidden`, `very_hidden` (**new**: snake_case of the stored value), `dimension` sheet-qualified (`Budget!A1:D10`; **new**), `freeze` the first cell that scrolls when the sheet's first view has frozen panes (`B2`: row 1 and column A stay in view; derived on each frozen axis from the view's top-left cell plus the pane's split count, never from where the frozen pane is scrolled, so a view scrolled to row 5 before rows 5 to 7 were frozen shows `A8`; left out when nothing is frozen, and with a note when a frozen pane does not parse; added with `sheet.set`), `tables` the names of the sheet's tables; `names:[{"name","scope","refers_to","hidden"}]` (`hidden` true for definedName@hidden, left out otherwise) with `scope` `"workbook"` or `"sheet:Budget"` (left out, with a note, when localSheetId is invalid) and `refers_to` `"="` plus the display form; hidden and `_xlnm.` names are listed as stored (**new**); `tables:[{"name","sheet","ref","columns"}]` with `sheet` `"sheet:Budget"` and `ref` sheet-qualified, header and totals rows included. A1 has no `opaque` key (A2). Rationale: every value is an address or form the agent can type back.
- **notes** use contract §8's `{"at","reason"}`. **new**: per-cell notes (durations, serials, unreadable values) are aggregated per sheet and reason, `at` the first cell and the reason giving the count; at most 1,000 notes, then one note counting what was left out. Rationale: a sheet of a million duration cells must not print a million notes.
- **CSE arrays**: the anchor is a normal formula value plus `"array":"cse"`; members are `{"v":…,"spill":"…","array":"cse"}`; dynamic spill members omit `array`. A single-cell CSE formula is marked on its cell. **new**: data tables (`t="dataTable"`) mark anchor and members `"array":"data_table"`, the anchor shows its stored formula when the file has one (Excel stores none) and a note names its inputs; an array formula whose dynamic/CSE kind cannot be derived from `xl/metadata.xml` marks members with `spill` only, and a note says why (never guessed from the function name).
- **views of spills (new)**: `--view values` shows plain stored values for anchors and members (no marks); `--view formulas` shows a formula as the string `"=…"`, a CSE or data-table anchor as `{"f":"=…","array":"cse"}`, and members as `{"spill":"Budget!A1"}` (plus `array`). Rationale: values is the cached grid; formulas keeps the membership facts.
- **`range` and `used_range`**: `--sheet` without `--range` reads the sheet's used range, and `range` is that used range; `read --range sheet:Budget` is the same. The scanned used range (non-empty cells only) is `used_range`. Both are left out for a sheet with no non-empty cell. Rationale: the read range is always explicit.
- **hidden and merges (new detail)**: `hidden` lists hidden row runs then column runs that intersect the range, clipped to it; `merges` lists merged ranges that intersect the range (with `--sheet`, every merge of the sheet, a merge of empty cells outside the used range included), unclipped. A row of height zero is not hidden. Rationale: clipping keeps `hidden` about what was read; a merge is only meaningful whole.
- **`--group` (new)**: `--view formulas` only: each shared-formula group whose members inside the range fill a rectangle of two or more cells is listed once in `"groups":[{"at":"Budget!D2:D100","f":"=B2+C2"}]` (`f` written for the top-left cell) and its cells are left out of `cells`. Rationale: one entry per formula Excel filled.
- **`--sheet` input (new)**: `sheet:Name`, matching the address table, or the bare name (`--sheet Budget`; agents wrote it, and a sheet name has no `:`). A value with `:` or `!` that is no `sheet:` address is refused; sheet, name, table and column names match ignoring case.
- **chartsheets, dialogsheets and macrosheets**: listed in the summary with a note; `read --sheet` of one is an empty result (`cells` `{}`) with a note, not an error.
- **an empty-string cell (new)** (`t="str"` with an empty value) reads as `""`.
- **safety limits and broken main parts**: a limit trip on any part, including one read lazily (a worksheet, the shared strings), a malformed workbook part and a binary `.xlsb` are all `invalid_document`.

- **Output bounds.** `--limit` counts cells, but one corpus file (apache-poi `poc-shared-strings.xlsx`: 12,000 cells referencing one 1 MB shared string) made a default read print about 10 GB. Read now does two things:
  - It leaves out, with one aggregated note, a stored text longer than Excel's 32,767 characters or a formula longer than 8,192: no file Excel wrote holds one.
  - It bounds one read's or find's output at 64 MiB. A read past it stops at a row boundary with `truncated.next` and a note naming the output limit; find stops with `truncated.after`. A single row whose cells alone pass it is refused with `operation_failed` and a hint to read fewer columns.

  No new keys; the 64 MiB bound is a fixed constant with no flag. docx and pptx read have no such bound; this is an xlsx rule.

## 9. What the tool promises about a document

- The output gives Office no new repair prompt: a file Office opened
  cleanly still opens cleanly. (A file that already needed repair is not
  made worse, and is not repaired.) **vsdx**: that Visio opens any vsdx
  output, including a created drawing, without a repair prompt is
  **Visio unconfirmed** until visio-smoke results are recorded in
  `docs/vsdx-design.md`. Verified: the structural integrity gate, vsdx
  read-back, and LibreOffice import. A vsdx save that adds or releases a picture changes
  `[Content_Types].xml`, the page's relationships and the media parts
  as §3 says; these are the op's own targets, not exceptions.
- Content no op targeted is unchanged, byte for byte. There are four
  exceptions:
  - a part stored in UTF-16 (with its byte order mark) reads like any
    other, and a save that changes it writes that part in UTF-8, with
    the same characters and an XML declaration that says so. A UTF-16
    part the save does not change stays as it is;
  - a docx save writes the `w14:paraId` of every paragraph that lacked
    one (§6), so that addresses stay stable;
  - an xlsx save that changes a value, a formula or the structure of a
    sheet asks Excel to recalculate the workbook on open
    (`fullCalcOnLoad`), and removes the calculation chain
    (`calcChain.xml`) when a formula cell is added, removed or moved.
    The tool cannot recalculate: it never writes a value it computed,
    and the stored values of other cells are left as they were, so
    until Excel recalculates they may be out of date. The result
    reports the `stale-values` hazard and `read` shows `values_stale`.
  - a vsdx save that leaves cached values stale (a write that changes
    a cell other cells' formulas read, when vsdx does not evaluate
    them) sets the custom document property `RecalcDocument` true
    (creating `docProps/custom.xml` when absent) and marks each
    changed cell with `<?NewValue V?>`, so that Visio recalculates on
    open. That Visio does so, and opens a created
    `docProps/custom.xml` cleanly, is **Visio unconfirmed** until
    experiments VE2, VE3 and VE12 are recorded in
    `docs/vsdx-design.md`. vsdx writes computed values only for the
    formulas its closed evaluator handles (decision c of
    `docs/vsdx-design.md`). The result reports `stale-values`.
- The tool derives facts and never decides: it reports hazards, and does
  not fix, normalise or tidy anything it was not asked to change.

## 10. Documents with defects

Real files have defects the tool did not make. The rule:

- **Checks only stop the tool from introducing nonconformities.** A
  defect the input already had never blocks `read`, an edit elsewhere,
  or the save, and existing invalid values can be overwritten.
  `invalid_output` means this plan would add a nonconformity; `path`
  names the op and `detail` what it would add.
- **A value out of its range is kept when sent back.** `read` shows a
  value the file stores outside its schema type's range as it is stored
  (pptx: a bullet size of `10%`, a font size of `0.5pt`, a negative left
  margin). Sent back unchanged where it is, it is accepted: an identity
  write writes nothing, and an edit beside it keeps it. A value the
  target does not already hold there is checked as always: out of range,
  it is `invalid_operation` at the field (pptx `text.set`,
  `slide.set_speaker_notes` and `object.set`: `ops[n].html`, found once the
  target is read, since only the target tells a kept value from a new
  one; `object.add`, whose text is all new, refuses it with the plan).
  The same holds for every other value `read` shows that the plan's
  checks refuse: pptx text
  values outside their schema type's values or the grammar's form for
  new text (`data-algn`, `data-u`, `data-strike` or `data-type` the
  type does not list, `data-level` past 9, a `data-start` that is not
  a number, an empty `data-char`, a negative `font-size` or tab stop,
  a tab alignment, a `lang` with a space, a colour the schema does not
  know or a hex of other than six digits, `phClr`), and `object.set`
  fields (`geom`, `adj`, `fill`, `line`, `text`, `box`, `from`, `to`,
  `from_glue`, `to_glue`, `crop`, `fill_rect`, `descr`, `title`): sent
  back unchanged they are accepted and write nothing, and a new one is
  `invalid_operation` at the field (`ops[n].geom`, `ops[n].fill`),
  found once the target is read. `read` quotes a theme font reference
  no CSS variable can name (`'+mj lt'`), so it reads back as stored.
  A fill `read --detail full` shows with its `xml` is taken back with
  it when the object holds that fill; a connector's `box` sent back
  beside its `from` and `to` is taken when it is the box shown.
- **An op refuses only when its own target is too broken to edit
  safely**, and says so at that op with `unreadable_target` (`path`
  `ops[n].at`, `detail` saying what is wrong). This is the only refusal
  a pre-existing defect can cause. An op never goes ahead and then fails
  at save time.
- **Degraded read.** Parts are parsed only when needed. A malformed part,
  or an object the reader cannot model, is left out of the output with a
  `notes` entry; everything else is read. Only ops that target that part
  or object fail. Building the result of `apply` follows the same rule:
  a neighbour the reader cannot model is a note, not a failed edit.
- **`invalid_document`** is only for a file that is not a zip, has no
  main part (no document, presentation or workbook or Visio document
  part), or trips a safety limit (size, ratio, entry
  count, nesting depth), and for a save that must copy a zip member too
  damaged to copy (its local header is broken): the message names the
  part (`ppt/slideLayouts/_rels/slideLayout12.xml.rels cannot be read:
  its zip member is damaged`), in all four tools. A member that cannot
  be decompressed but can be copied (a wrong checksum) is copied
  through unchanged; read leaves it out with a note, and only an op
  that targets it refuses.
  **pptx**: a slide that cannot be read is left out of `read`'s
  `slides` with a note at its address (`{"at":"slide2","reason":"ppt/slides/slide2.xml
  cannot be read: its zip member is damaged"}`); a slide the
  presentation lists whose part is not in the package likewise
  (`"ppt/slides/slide2.xml is not in the package, though the
  presentation lists it"`), and a slide list entry whose relationship
  is missing has a note at the presentation part; the other slides keep
  their `index` in presentation order; `--slide` on it and an op on it
  are `unreadable_target`; an edit result that lists it in `changed`
  (it moved) shows only `index`, `slide` and `part`.
  **pptx**: a content types stream that is missing, not well
  formed or under another root is read with a note at
  `[Content_Types].xml`, as for xlsx: an edit that registers no part
  applies and copies the stream through, and an op that must register
  a part (`slide.duplicate`, `slide.add`, `document.set_properties`
  adding the core properties part, …) is `unreadable_target` at the op.
  A main part that is
  missing, not well formed or under another root, package relationships
  that cannot be read, and package relationships that name no main part
  or name more than one are `invalid_document` in every command, worded
  alike in the four tools: "the package has no presentation part", "the
  package has no workbook part: its relationship names xl/workbook.xml,
  which is not in the package", "ppt/presentation.xml has no
  presentation root", "the file is not a zip package but an OLE compound
  file: a legacy binary Office file, or an encrypted or
  password-protected one"; never the tool's internal error chain or the
  file's path. The main part is found only by relationship, never by a
  conventional name. With the
  format left out, the same faults are worded for any format: "the
  package names no main document", "the package has 2 main-document
  relationships; it may have one"; and `validate`, which lists the faults
  of such a file when its format is named, is refused like every other
  command. A file that is a document of another format than the one named
  has in `detail` what it states it is: "the package states its main part
  is a spreadsheet workbook (xlsx)".
  **xlsx**: also a binary workbook (`.xlsb`), a
  legacy `.xls` and an encrypted workbook. `.xlsm` and `.xltx` are read
  and edited; a VBA project is copied through unchanged. A content types
  stream that is missing, not well formed or under another root is not
  `invalid_document` either: `read` shows the workbook with a note at
  `[Content_Types].xml`, `apply` copies the stream through, and only an
  op that must register a part (`sheet.add`, `comment.add`, …) refuses,
  `unreadable_target` at the op.
  A styles part whose `styleSheet` has no `cellXfs` is a
  defect only for a cell whose style names an entry: a write that needs
  no style goes through, and one that needs a style (a date, a
  `range.format`) first adds the lists the part lacks with the entries
  of `documentdriver xlsx create`'s blank workbook (one font, the `none` and `gray125`
  fills, one border, one cell style xf, `cellXfs` entry 0 = General,
  the Normal cell style), so every unstyled cell keeps its look, then
  its own entry; `parts` lists the styles part.
  **vsdx**: also
  a legacy binary or XML Visio file (`.vsd`, `.vdx`, `.vsx`); a
  malformed page or master part is a note in the summary and
  `unreadable_target` (path `--page`) when read; a shape whose master is
  missing shows its own cells with a note. An `image` file that is not a readable PNG or JPEG is refused
  before the document opens (§3); an existing picture whose media part
  is missing or malformed is read with a note, can be moved, deleted
  and given a new `image`, and is `unreadable_target` only for `crop`
  and for `documentdriver vsdx media`.
  Its `message` and (xlsx, vsdx `apply`; xlsx `read`) `detail` say what
  is wrong in words: not a zip package; an OLE compound file (a legacy
  binary Office file, or an encrypted or password-protected one); which
  safety limit tripped. They never carry the tool's internal error
  chain or a path other than the one the caller gave.
  Notes and `unreadable_target` errors for a part that cannot be read
  say the same in words: a part that is not well-formed XML is named as
  read shows parts, with the line and what is wrong there
  (`docProps/core.xml is not well-formed XML (line 3: invalid or
  undefined reference)`), never the internal error chain or a byte
  offset.
- **A read that asks for the damaged part itself** (`documentdriver docx read --kind
  styles` on a file whose styles part is malformed) is refused with
  `unreadable_target`, path `--kind`: there is nothing else to show.
  `--kind document` on the same file succeeds, with a note.
- **Strict OOXML** (ISO/IEC 29500 Strict namespaces) is opened, read and
  edited like Transitional; new content is written in the namespaces the
  part already uses, and the file is never converted. **docx**: a
  Strict document's writes take Strict's names where Transitional has
  two: margins, sides and alignments are `start` and `end`, never `left`
  and `right` (`w:ind`, `w:jc`, table and cell margins and borders), an
  off is `0`, never `off`, a new length is a universal measure in
  points and a new percentage width a percentage (`50%`), and a part an operation adds (numbering,
  header, footer, notes, comments, settings, styles) and every
  relationship it adds (a hyperlink's included) are in the Strict
  namespaces and relationship types.
  **xlsx**: a Strict
  workbook's ISO 8601 date cells (`t="d"`) are read as dates.
- Unknown extensions, vendor markup and `mc:AlternateContent` are kept as
  they are and edited only when an op targets them.

## 11. Versioning

- The contract has one integer version, now `1`. `documentdriver
  --version` prints `{"tool":"documentdriver","version":"<release>",
  "contract":1,"formats":["docx","pptx","vsdx","xlsx"]}`. The executable
  of one format names itself and its format: `"tool":"docx"`,
  `"formats":["docx"]`.
- A plan may say `"contract": 1`. A tool refuses a plan with a higher
  number than it implements (`invalid_plan`, path `contract`).
- Additive changes keep the version: new ops, new optional fields, new
  output keys, new error codes, new hazard kinds, new flags. Removing or
  renaming anything here, or changing what a valid plan does, raises it.

## 12. What is not in the contract

- MCP, WASM and language bindings. Agents run the program.
- **vsdx** in v1 (deferred, not refused by name unless listed in §3):
  comments (not read either), a layer's snap, glue and active
  cells (not read either), drawing a layer's colour in
  `read --format svg` and `render`,
  master import and editing
  masters; formula and ShapeSheet cell writes
  (there is no `cell.set`); names for the built-in arrowheads other
  than `triangle`, `stealth` and `dot` (they are written and shown by index,
  §3), custom line ends (`USE("name")`), and line ends on 2-D
  shapes; shadow blur, oblique and scaled shadows, the page's default shadow, and shadows on
  connectors and pictures; writing EMF, SVG, GIF or any image other
  than PNG and JPEG, picture brightness, contrast and other
  adjustments, and `data:` URLs for images; theme resolution for
  line ends, shadows, fill backgrounds, gradient and patterned theme
  fills and dashes, colour modifiers other than shade, quick style
  colours 200 and up, custom (master) colour schemes and the
  `QuickStyleVariation` contrast colour against a light background (a
  themed value not derived is omitted with its reason, §8);
  pinning an inherited value locally; moving whole-shape-glued ends
  and rerouting connectors when their target moves (point-glued ends
  on straight connectors move, above, "Moving a glue target").

## 13. Implementation notes (not for agents)

- One decoder in `crates/cli` reads plans for both tools: it carries
  the path of every value, detects duplicate keys, collects every
  document-independent error, and has no serde wording or number
  emulation.
- The pptx strict text parser is deleted only after the pptx text
  round-trip law passes on the corpus through the HTML5 parser, with
  tokenizer tests added; HTML errors carry the WHATWG code and a span,
  not Rust debug text.
- vsdx: the `vsdx_*` crates, `docs/vsdx-design.md`.
