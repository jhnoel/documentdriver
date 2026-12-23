# The agent contract

## 0. Status and how to read

- **Status.** Not signed. This page was rewritten to
  `docs/contract-target.md`, which the owner signed on 2026-12-23; until
  the owner signs this page, `docs/contract-v1.md` is kept beside it as
  the record of the text before. When signed, this paragraph becomes
  "signed by the owner through `<commit>` on `<date>`", followed by the
  list of anything added since and not yet signed.
- **What the contract is.** This page, and the help the program prints
  (P8): `documentdriver <format> help <op>` for an operation's fields,
  types, ranges, defaults and refusals; `help <command>` for a command's
  flags and result keys; `help html` and `help values` for the forms of
  content. Anything written in neither (whitespace, the wording of
  messages and of `detail` and `reason` texts, key order) may change.
- **Where the program differs, this page is the target.**
- `documentdriver` is one program for four formats, `docx`, `pptx`,
  `xlsx` and `vsdx`. Chapters 1 to 7 hold for all of them; chapters 8 to
  11 are one per format, with the same headings.

Words used throughout:

| Word | Meaning |
| --- | --- |
| part | a file inside the document's package, named by its part name with the leading slash: `/word/document.xml` |
| unit | a thing `read` lists with an `id` and an edit reports in `changed`: a paragraph, a table, an object, a slide, a range of cells, a sheet, a page |
| address | a string that names one thing in one document (chapter 4) |
| alias | `$name`, the address of something an earlier operation of the same plan made |
| placeholder | an empty element in `html` that stands for content HTML cannot express and carries its address |
| story | docx: one flow of paragraphs: the body, a header, a footer, a footnote, an endnote, a comment, a text box |
| final view | docx: the text with every tracked change accepted; `original`: with every one rejected |
| note | `{"at","reason"}` in a result: something the tool left out or could not read |
| hazard | a place where the document contradicts itself, reported and never fixed (5.6) |
| integrity check | the check on a save's output that refuses a plan which would add a nonconformity |
| Strict | a document in the ISO/IEC 29500 Strict namespaces; the others are Transitional |

## 1. Principles

A rule elsewhere on this page that departs from a principle is listed
here as its exception.

- **P1 Four outcomes.** Office opens the output without a repair
  prompt; content no operation targeted is byte for byte unchanged; a
  plan applies wholly or not at all; a plan that changes nothing writes
  nothing, `-o` included. A file that already needed repair is not made
  worse, and is not repaired.
  Exceptions to "unchanged": a save that changes the document sets the
  core property `modified` (5.7); a part stored in UTF-16 that a save changes
  is written in UTF-8, with the same characters; a docx save stores a
  paragraph id on every paragraph that lacks one (8.3); an xlsx or vsdx
  save that leaves cached values stale sets the application's
  recalculate-on-open request (10.7, 11.7).
- **P2 Derive, never decide.** A fact that cannot be derived is left out
  with a note, never shown as a default, zero or `null`. The tool does
  not repair, normalise or tidy what no operation touched.
  Exceptions: what `create` puts in a new document, listed in `help
  create`; a default the file format defines; the name of a pptx object
  added without one, the colour of a pptx line given none (9.5), a built-in
  Word style a docx plan uses that the document lacks (8.5), the notes
  master of a deck that has none when notes are first written (9.5),
  and the name of a table copied with its sheet (10.5).
- **P3 Defects never block unrelated work.** A defect the input already
  had stops only an operation whose own target is unreadable, at that
  operation (`unreadable_target`). Checks stop the tool from adding a
  nonconformity (`invalid_output`) and nothing else (chapter 7).
- **P4 One meaning.** An input form is accepted when it can mean one
  thing and refused when it can mean two; nothing is guessed. Every
  value has one shown form, and that form is the only one this page,
  help and results use. Another spelling of it that an agent is likely
  to write is an alias (3.6). A name or selection that matches several
  things is `ambiguous`, never "the first".
- **P5 `read`'s forms are `apply`'s forms.** Whatever `read` shows, a
  plan takes in that form, and sending it back unchanged writes
  nothing, also when the value is one the tool would refuse as new (out
  of its range, a link of a kind the tool does not write). Every address
  a plan can use appears in `read` in the form the plan takes.
- **P6 Counted from 1; the file's own numbers as stored.** What the tool
  counts (rows, cells, occurrences, list levels, equations, tables)
  starts at 1. A number that is the file's own id or index is shown as
  the file holds it: the number in `slide3` and `slideLayout2`, a Visio
  page, master or shape id (`page0`, `s5`), a pptx object id (`s17`), a
  connection site's index (pptx from 0, vsdx from 1), a comment or
  revision id.
- **P7 One vocabulary.** A key, a flag or an enumerated value means the
  same in every format that has it. Everything the tool names is
  snake_case; a name stored in the document (a style id, a sheet name, a
  geometry guide) is data and stays as stored.
- **P8 Help is the reference for fields, and is generated** from the
  tables the program decodes and validates with, so it cannot differ
  from what the program accepts. It is part of this contract (chapter
  0).
- **P9 Output is quiet and whole.** stdout holds the one result, stderr
  the one errors object, the exit code says which. A command that fails
  prints no result.
- **P10** is the rule for changing this page: chapter 12.

## 2. Commands

### 2.1 The command line

```
documentdriver [<format>] read   <file> [<scope>] [flags]    facts about the document; never writes
documentdriver [<format>] find   <file> <query> [flags]      where text is
documentdriver [<format>] apply  <file> <plan.json|-> [--dry-run] [-o <out>] [--changed ids|full]
documentdriver <format>   create [<plan.json|->] [--dry-run] -o <out>   a new document, with a plan applied
documentdriver <format>   help   [<command>|<topic>|<op>]...
documentdriver help [<format> [<topic>...]]
documentdriver --version
```

Every format has these. A format's own commands (docx `diff`,
`validate`, `xml`; pptx `xml`, `render`; vsdx `xml`, `media`, `render`)
and flags are in its chapter and in `help <command>`.

- **The format.** `<format>` is `docx`, `pptx`, `xlsx` or `vsdx`;
  `word`, `powerpoint`, `excel` and `visio` are taken for them, and
  results and help show the standard names. For a command that takes a
  document the format may be left out, with the document first. The tool
  then takes it from what the package states, the content type of its
  one main part, found through the package relationship; never from the
  file's name, and never by guessing: a package whose main part cannot
  be identified is `invalid_document`, one whose main content type the
  tool does not know is `usage`. A named format is never overridden:
  `documentdriver docx read book.xlsx` is `invalid_document`, and
  `detail` says what the package states it is. `create` always names the
  format. Every further document a command takes is opened as the first
  one's format.
- **Scope.** The part of a document `read`, `find` and `render` look at
  is given after the file or by the format's flag, never both: `pptx
  read in.pptx slide3` is `--slide slide3`; `xlsx read in.xlsx Budget`
  is `--sheet Budget` and `Budget!A1:D10` is `--range`; `vsdx read
  in.vsdx page0` is `--page page0`.
- **Flags** are `--name value` or `--name=value`, anywhere after the
  command; `--` ends them. Boolean flags take no value. The only short
  flags are `-o` (`--out`) and `-h` (`--help`). A flag, command or topic
  the tool does not know is `usage`; a command the format lacks says in
  its `hint` what to use instead.

Flags with one meaning wherever they appear:

| Flag | Meaning |
| --- | --- |
| `--format json\|text\|svg` | the output's form. `text`: docx `read` (the markup alone) and every `find` (one match per line: its `at`, a tab, its `text` with `\\`, `\t`, `\n`, `\r` escaped; a cut search ends with one line that has no tab, saying after which `at`). `svg`: pptx and vsdx `read` of one slide or page |
| `--kind` | which list of things to print in place of the default |
| `--view` | which reading of the same content (docx `markup`, `final`, `original`; xlsx `cells`, `values`, `formulas`) |
| `--detail` | more keys per thing, never fewer |
| `--limit n` | the most entries printed (5.2); default 10,000 wherever it is taken; `0` is no limit |
| `--units` | the unit of lengths in the result (3.5) |
| `--pretty` | indent JSON, and the XML `xml` prints; not with `--format text` |
| `--dry-run` | do everything but write (5.7) |
| `--changed ids\|full` | `changed` as addresses only, or as `read` shows each (default) |
| `-o <out>` | the file to write |

### 2.2 Help

`documentdriver --help` lists the formats; `<format> --help` is the
format's page: how to work, which operation does what, examples.
`help ops` lists every operation with its fields; `help <op>` gives an
example, then fields, types, defaults, rules and refusals; `help
<command>` a command's flags and result. Topics shared by all formats,
the same text in each: `plans`, `addresses`, `values`, `results`,
`errors`, `aliases`.
`schema` prints the format's plan as a JSON Schema, generated from the
same tables. Format topics: `html` (docx, pptx, vsdx), `fonts` (vsdx: the embedded fonts and their licences).

`help` takes several topics and prints their pages in order, or, when
any is unknown, nothing: one `usage` error for each unknown topic. A
command line shown anywhere names the format.

### 2.3 Output and exit codes

| Exit | Meaning | stdout | stderr |
| --- | --- | --- | --- |
| 0 | done | the result | empty |
| 1 | refused or failed; nothing was written | empty | one errors object |
| 2 | the command line is wrong | empty | one errors object, code `usage` |

- stdout holds one JSON document, UTF-8, on one line, ending in a
  newline; `--pretty` indents it. The result object is the top-level
  value and starts with `format`.
- Output that is not JSON, by request: `--format text` and `svg`, `xml`
  of a part or object, help text.
- stderr holds the errors object and nothing else: no warnings, progress
  or logs. What is worth knowing and is not an error is in the result
  (`notes`, `hazards`).

### 2.4 Errors

```json
{"format":"docx","errors":[{"code":"invalid_operation","path":"ops[2].width","message":"width must be positive","hint":"…"}]}
```

`errors` has at least one entry; `format` is present when the format was
named or recognised before the failure.

| Field | Meaning |
| --- | --- |
| `code` | one of the codes below; stable; switch on this |
| `path` | what is wrong: a plan path (`ops[2].at`, `author`) or a flag (`--view`). Left out when nothing narrower than the whole input applies |
| `message` | one sentence for a reader, in the plan's terms: addresses as a plan writes them, kinds as `read` shows them, no internal name or schema type |
| `hint` | optional: the next step that usually fixes it |
| `suggestions` | for a name that is no operation, field, flag, command or topic: at most five near ones, nearest first, ties all shown, each `{"name","usage","caption"}` from the tables |
| `span` | plan text errors: `{"line","column","end_line","end_column"}`, from 1, columns in characters |
| `matches` | `ambiguous`: how many |
| `detail` | where the code says so: what would be introduced, what is wrong with the target, what was left out |

Plan paths use `.` for fields and `[n]` for list indexes from 0 (JSON's
own, not a count of the tool's), rooted at the plan. Inside an HTML
field `@name` is an attribute and `<name>` an element:
`ops[1].html@data-foo`.

**How many errors.** Everything that can be checked without the document
(JSON, shape, every operation's rules, HTML, the files a plan names) is
checked for the whole plan, and all those errors come back together, in
plan order. Once the document is open the tool fails fast: the first
operation that does not apply is the only error. A fault of the plan
that only its target explains (markup `read` wrote for a paragraph the
operation cannot replace) is reported there, by the operation, in the
target's terms.

| Code | When | Exit |
| --- | --- | --- |
| `usage` | unknown command, flag or topic; a missing argument; a flag value that is not of its form; a format left out that the file does not state | 2 |
| `io` | a file the caller named (document, plan, image, output) cannot be read or written | 1 |
| `invalid_json` | the plan is not JSON, has a duplicate key, or nests deeper than 128 | 1 |
| `invalid_plan` | the plan's shape is wrong: an unknown or missing field, a wrong type, an unknown operation, `null`, empty `ops` | 1 |
| `invalid_operation` | a value of the right type breaks a rule (`path` names the field), including an enumerated value outside its list, an address that is malformed and HTML the format cannot store | 1 |
| `invalid_document` | the container is unreadable or a safety limit trips (chapter 7) | 1 |
| `stale_base` | the plan's `base` is not this document's hash | 1 |
| `not_found` | an address of the right form, an alias or a `select` text names nothing in the document | 1 |
| `ambiguous` | a name or a `select` matches more than one thing; `matches` gives the count | 1 |
| `refused_in_mode` | docx: the operation cannot be recorded as a tracked change | 1 |
| `unreadable_target` | the operation's own target is too broken to edit safely; the only refusal a defect of the input can cause | 1 |
| `operation_failed` | any other reason an operation does not apply to this document | 1 |
| `invalid_output` | the plan would introduce a nonconformity; `detail` says which | 1 |
| `internal` | a bug in the tool | 1 |

The same mistake gets the same answer in every format:

- A flag value that is not of its form (`--slide 1`, `--page 0`) is
  `usage` at the flag, with the forms and, when the file is open, the
  first 20 it has and how many.
- An address of the right form that names nothing, at a flag or in a
  plan, is `not_found` at that flag or field, with a hint listing what
  is there (slides, pages, sheets, a shape's sites): the first 20 and
  how many. A number is never taken for a place in a list.
- For document errors `path` is the field at fault (`ops[n].at`,
  `ops[n].select`, `ops[n].at[1]`), or `ops[n]` when none is.

## 3. Plans

A plan is one JSON object: plan-wide settings, then ordered operations.

```json
{"ops":[{"op":"object.move","at":"slide3/s17","dx":10,"dy":0}]}
{"author":"Ada","change_mode":"track","ops":[{"op":"text.replace","at":"0A1B2C3D","select":"teh","with":"the"}]}
```

### 3.1 The envelope

| Field | Formats | Meaning |
| --- | --- | --- |
| `ops` | all, required | the operations, applied in order; at least one |
| `base` | all | the hash of the document the plan was written for (5.7); not in `create` |
| `units` | pptx, vsdx | the unit of the plan's lengths (3.5) |
| `author` | docx, xlsx | the name on tracked changes and comments; required, and not empty, when the plan tracks or has a `comment.*` operation that writes one |
| `change_mode` | docx, required | `track` (record revisions) or `direct`. It has no default, except in `create` (8.2) |
| `redline` | docx | how a tracked change is marked (8.5) |

### 3.2 Rules for every plan

- Plan-wide settings are top-level keys; everything about one operation
  is inside it. One exception: a plan setting that an operation field of
  the same name may override, used only by `redline`. There is no
  plan-level target: every operation names what it acts on.
- Unknown keys are errors at every level; a top-level `contract`, which
  released plans carry, is accepted and ignored. `null` is not a value: leave
  the field out (one exception: a cell of xlsx `range.set`, 10.4).
  Duplicate keys are errors. Numbers are plain JSON numbers; a whole
  number is one without a fraction (`1.0` is 1), exact up to 2^53 - 1.
- All or nothing: if any operation fails, no file changes.
- Operations apply in order, each to the document as the ones before
  left it.
- Values take the form `read` shows them in (P5).
- **Characters XML cannot store** (control characters other than tab,
  line feed and carriage return; U+FFFE, U+FFFF) are refused in any text
  a plan gives, `invalid_operation` at the string's own path, before the
  document opens. xlsx cell text stores them escaped, as Excel does.
- Output is deterministic: the same document and plan give the same
  bytes, except the fresh ids and timestamps a format requires.

### 3.3 Operation names

`<noun>.<verb>`, lower case, a part of several words in snake_case. The
noun is the kind of thing `at` addresses. The same name means the same
in every format.

| Verb | Meaning |
| --- | --- |
| `add` | make a thing: an object in its container (`at`), or a slide, page or sheet in the order (`to` + `position`), or a thing with no place (a comment, a bookmark, a name) |
| `insert` | make a thing beside an existing one of its sequence (`at` + `position`) |
| `delete` | remove the thing |
| `replace` | swap the addressed content for new content |
| `set` | replace the whole value of the thing; `set_<property>` sets that one property |
| `format` | change formatting properties, leaving content alone |
| `clear` | empty the addressed content, keeping its formatting |
| `move`, `rename`, `duplicate`, `reorder`, `merge`, `split`, `group`, `ungroup`, `fit`, `accept`, `reject`, `revise`, `reply` | as named |

An operation's properties are its fields. A nested object is used only
for a value that is itself compound (`line`, `borders`, `text_block`).

### 3.4 Shared fields

| Field | Meaning |
| --- | --- |
| `op` | the operation's name |
| `at` | the existing thing the operation acts on, inserts beside, or adds an object into; a list where the operation takes several |
| `to` | a destination: with `position`, where a moved, copied or added slide, page or sheet goes; the new anchor of a moved bookmark; `front` or `back` in `object.reorder` |
| `position` | `before` or `after` |
| `as` | a name for what the operation makes; later operations write `$name` (4.3) |
| `select` | exact text to find inside `at` (4.4) |
| `occurrence` | which match of `select`, from 1 |
| `all` | `true`: every match (every revision in revision operations); not with `occurrence` |
| `with` | replacement text, plain |
| `html` | content as HTML in the format's dialect (chapter 6) |
| `text` | plain text, always: of a comment a plan writes, of an object `read` shows |
| `name` | the name being given. Optional where a thing may go unnamed |
| `count` | how many rows or columns; optional, 1 when left out |
| `delete` | addresses of placeholders the new `html` leaves out on purpose (6.2) |
| `value`, `values` | xlsx: a cell value, rows of cell values |
| `image` | pptx, vsdx: a local file path, or a media part as `read` shows it |
| `text_block` | pptx, vsdx: the properties of an object's text area (`valign`, `insets`, …) |
| `line` | pptx, vsdx: `"none"` or `{"width","color","dash","begin","end"}` |

### 3.5 Value forms

- **Lengths** are JSON numbers in points, in plans and in results. A
  plan may also write a length as a string with its unit: `"2cm"`,
  `"20mm"`, `"0.5in"`, `"12pt"`. A length that the format cannot store
  exactly is stored at the nearest value it can, and `changed` shows
  what was stored. A
  plan's `units` and `read --units` choose another unit for the whole
  plan or result where the format has an exact one of its own: pptx
  `emu`, vsdx `in`; the default is `pt`. A value that is not a length
  says so in its form: `"50%"`, `"auto"`. In CSS inside `html` a length
  is in `pt`; `px` (0.75 pt) and a bare `0` are taken. xlsx column
  widths are Excel's character widths, as `read` shows them.
- **Colours.** A colour is the string `"#RRGGBB"`, shown in upper case
  in every format, in JSON and in HTML attributes. Six hex digits in
  either case with or without `#`, `#RGB` (three digits only with
  the `#`), and `{"hex": …}` are taken as that. Where a format can say more than RGB the value is an object:
  pptx `{"scheme":"accent1"}`, `{"hex":"#FF0000","mods":[…]}`; vsdx
  `{"hex":"#FF0000","transparency":40}`.
- **Four-sided values** (`insets`, `crop`, `padding`, `margins`) are
  objects, `{"left","top","right","bottom"}`: results show all four, a
  plan gives any non-empty subset and the sides left out keep their
  value. One number means all four sides. `box` is `[x, y, width,
  height]` and a point `[x, y]`, from the top left corner, y down.
- **Line ends.** `line.begin` is the end at `from`, `line.end` the end
  at `to`; each is `"none"` or `{"arrow","size"}`, and a bare arrow name
  is taken for `{"arrow": name}`. `read` leaves out an end that has no
  arrowhead.
- **Enumerated values** are snake_case. One that is an OOXML token is
  that token converted as keys are (below), and the token as OOXML
  spells it is taken too: `round_rect` is shown, `roundRect` accepted.
  Every enumerated value is otherwise matched exactly as spelled.
- **Keys** are snake_case. A key that mirrors an OOXML name is that name
  converted mechanically, so it can be guessed back when reading `xml`:
  `_` before each upper-case letter that follows a lower-case letter or
  digit, and before the last letter of an upper-case run followed by a
  lower-case letter; then lower case. `flipH` is `flip_h`, `lnSpcReduction`
  `ln_spc_reduction`.
- **Links.** A link a plan writes is `http`, `https`, `mailto` or `tel`
  (an absolute URL, no space or control character), or a place in the
  document. A stored link of another kind is shown as stored in a JSON
  field and kept when sent back unchanged where it is; as a new value it
  is `invalid_operation`. In HTML: 6.4.

### 3.6 Aliases of spelling

The contract is one model. An alias is another spelling of something it
has: the name of an operation, field, flag, command or value, or a value
written with other case, `-` for `_`, or without its `#` or leading
slash.

- An alias is taken silently where its meaning is certain, and replaced
  by the standard form before anything else runs: the result is byte for
  byte that of the standard form, and results, errors and help show only
  the standard form.
- What would need logic, a shape or a default of its own is not an alias
  and is refused: another way to count, another shape for a value, a
  form that could mean two things (a bare number for a slide, which
  could be its address or its place).
- Aliases are not taught: no help page or example uses one. `help
  aliases` lists them, from the tables the program maps with. One that
  is listed stays; adding one is a loosening (chapter 12).

## 4. Addresses

An address names one thing in one document. Each format's forms are in
its chapter; these rules hold for all.

### 4.1 Grammar

- Composite addresses nest with `/`; a kind and its number or name join
  with `:` (`table:1/row:2/cell:1`, `page0/s5/prop:Cost`).
- Numbers have no sign and no leading zero: `row:01` is malformed.
- An address outside its format's forms is `invalid_operation` at the
  field that holds it, found with the plan. A well-formed address that
  names nothing is `not_found` at that field, its message naming the
  address as the plan wrote it.
- `~n` (from 2) names the nth thing sharing one stored id: `slide3/s17~2`,
  `0A1B2C3D~2`. Duplicate ids in a file are never rewritten.

### 4.2 Stable, positional, the file's own

- **Stable** addresses are ids or names stored in the file. Editing
  other things does not change them.
- **Positional** addresses are counted (from 1), so they are resolved
  against the document as it stands when the operation runs: after
  `row.insert` before row 2, the old row 2 is `row:3` for every later
  operation. To refer to something an earlier operation made, give it
  `as`; do not count. `read` after `apply` gives the new numbers.
- A number inside a stable address is the file's (P6): `slide3` stays
  `slide3` wherever the slide moves, and is not the third slide.

### 4.3 Aliases

`as` names what an operation makes. `$name` is its address, and `$name`
followed by any suffix that address takes is an address too:
`$t/row:1/cell:2`, `$s/s2`, `$r/prop:Cost`, `$a:right`. A name is
letters, digits, `_` and `-`; one defined twice in a plan is refused.
Aliases live for one plan: the result's `aliases` gives each one's real
address, when that still exists at the end of the plan.

### 4.4 Text selection

Text is addressed by content, never by offsets.

- `select` matches the plain text of `at`: exact, case-sensitive, on
  Unicode scalar values, with no normalisation. A line break is `\n`, a
  tab `\t`, an equation or other placeholder one U+FFFC. It is the
  `text` `find` shows (docx: the final view).
- **A span** is `at` + `select`, with `occurrence` or `all` where the
  operation allows. One match needs neither; several with neither is
  `ambiguous`; none is `not_found`; an occurrence past the last match is
  `not_found` at `occurrence`.
- **The whole thing** is `at` with no `select`.
- **The whole document** is `at: "document"`, in `text.replace` of every
  format: every text `find` searches, in `find`'s order. It is never
  meant by a missing `at`.
- **An insertion point** is `position` with a span (just before or after
  the selected text) or with `at` alone (its start or end).
- A selection may contain a placeholder or a break; the operation then
  replaces or keeps it as its help says, and never drops it silently.
- **Anchors** (where a comment or bookmark sits) have one shape:
  `{"at","select","occurrence","start","end"}`; `start` and `end` are
  output only. No plan field takes an offset.

## 5. Results

### 5.1 Every result

A result starts with `format`. `read` and `find` then have `base`, the
hash of the file read, and always `notes`: `[{"at","reason"}]`, one for
each thing left out or not read; `at` is the nearest address, the
part, or `"document"` for the file as a whole. An empty list means the output is complete.

- Lists are always present (`[]`); a fact the tool cannot derive is
  omitted (P2).
- `id` is the address of the entry itself; `at` is an address the entry
  points to (a note, a match, a hazard, a hyperlink's cells).
- An agent ignores keys it does not know, and values of an enumeration
  it does not know.
- The same thing has the same shape in every command, kind and view
  that shows it.

### 5.2 read

`read <file>` gives the format's summary, with `properties` (the
package's core properties, each key only when stored) and `hazards`,
those known without reading the units (the hazards of a slide or page
come with the read of it);
with a scope, `--kind`, `--view` or `--detail` it gives that part, as
the format's chapter says. `read` is cheap to narrow: ask for less
instead of filtering afterwards. A read cut by `--limit` or by a bound
of the format has `truncated` and a note: `{"next": <the scope to read
next>}` where a scope can name the rest (xlsx), else `{"after": <the
last id printed>}` (docx). `read` never holds image bytes.

### 5.3 find

`find <file> <query> [--ignore-case] [--limit n] [--format json|text]`,
with the format's scope flag, gives `{"base","matches":[…],"notes"}`.

- A match is `{"at","text"}`: where, and the whole plain text there,
  which is the text `select` matches. `text.replace` at `at` takes the
  query as `select`.
- A match `text.replace` would refuse has `not_replaceable`, saying why.
  The values are one list for all formats, each format using those it
  can have (`help find`); the same cause has the same value everywhere.
- The empty query matches every text that is not empty.
  `--ignore-case` is simple Unicode case folding, one character to one.
- More matches than `--limit` (default 10,000) gives
  `"truncated":{"after": <the last at>}` and a note.

### 5.4 The edit result

`apply` prints:

```json
{"format":"pptx","base":"sha256:…","units":"pt","new_base":"sha256:…","dry_run":false,"saved":"out.pptx",
 "aliases":{"box":"slide3/s1001"},"changed":[…],"deleted":["slide3/s12"],
 "hazards":[{"kind":"dangling_glue","at":"slide3/s9","detail":"…","new":true}],
 "parts":["/ppt/slides/slide3.xml"],"unchanged":{"parts":41}}
```

| Field | Meaning |
| --- | --- |
| `base` | the hash of the input |
| the plan's settings | echoed after `base` (`change_mode`, `author`, `redline`); `units` always, where the format has lengths in results, in `read` too |
| `new_base` | the hash of the file written; the `base` of the next plan. Absent on a dry run; equal to `base` for a no-op |
| `dry_run` | true when nothing was written |
| `saved` | the file written; absent on a dry run or a no-op |
| `aliases` | each `as` name and the address it got (4.3) |
| `changed` | everything the plan made or changed, read back from the document as the plan leaves it (below); with `--changed ids`, addresses only |
| `deleted` | the address of each thing the plan removed, once, as the input addressed it (below) |
| `hazards` | 5.6 |
| `parts` | the parts whose bytes differ from the input's, added and removed ones included. A plan whose operations leave every part as it was is a no-op: `parts` is `[]`, there is no `saved`, and nothing is written |
| `unchanged` | `{"parts": n}`, the parts of the output whose bytes are the input's, and the format's counts of unchanged units where it has them (docx) |

**What `changed` and `deleted` hold.** An agent can confirm every
effect of its plan from the result alone:

- Every thing with an address whose `read` entry differs after the plan,
  or that is new, is one entry of `changed`: once, however many
  operations touched it, under its final `id`, in its final state, as
  `read` shows it. That covers units and what else has an address: a
  docx comment, a bookmark, a name, a table, a layer, a sheet's own
  settings. Ranges of one result that partly overlap may each show the
  cells they share.
- An effect on something without an address of its own (a hyperlink, a
  validation, a merge, a column width, a conditional format, an xlsx
  comment, which has only its cell's address) is shown by
  the entry of the smallest addressed thing that holds it (the range,
  the sheet), with the keys of `read` that show the effect, also when
  the effect is a removal.
- A document-level setting is the entry `{"id":"document", …}` with the
  keys changed (`properties`).
- A renamed thing is one entry under its new `id`, with `was`, its old
  address. A rename is not a deletion.
- A new slide, page or sheet is one entry; an object on it is an entry
  of its own when an operation of the plan made or changed that object,
  not when it only came with the slide, page or sheet.
- A container is not an entry only because what it holds changed (a
  page whose object count changed, a shape whose data rows did), and a
  removed container stands for what it held. A thing moved in its order
  is an entry.
- Both lists are in document order, a container before what it holds
  (a slide, then its objects).
- `deleted` holds removals of things with an address, of any kind. A
  removed row or column stands for its cells.
  Something the plan made and removed again is in neither list.

Before printing, the tool compares the output with the input and refuses
with `internal` a plan whose output differs in a part `parts` does not
list.

### 5.5 create

`create [<plan.json|->] [--dry-run] -o <out>` makes the format's blank
document and applies the plan to it. The result is the edit result
without `base` and `unchanged`, with a plan or without. The plan must not have `base`
(`invalid_plan`). An existing `<out>` is replaced. With
`--dry-run`, `-o` may be left out. What the blank
document holds is in the format's chapter and `help create`.

### 5.6 Hazards

A hazard is `{"kind","at","new"}`, with `reason` where the kind has
several causes and `detail` for a reader. `at` is the address, or
`"document"`. `read` reports the hazards it can derive, without `new`
(nothing is before or after); `apply` reports those of what it touched,
`new` marking the ones the plan introduced. Every `help apply` prints
its format's kinds and reasons.
The tool reports hazards and never fixes them.

| Kind | Formats | On `read` | Meaning |
| --- | --- | --- | --- |
| `stale_values` | xlsx, vsdx | yes | cached values may differ from what formulas would compute; the application is asked to recalculate on open |
| `stale_connector` | pptx, vsdx | yes | a connector end is glued but not on its site. `reason`: `off_site`, `whole_shape_glue`, `route_geometry`, `formula_not_evaluated`, `target_moved`, `site_not_derived` |
| `dangling_glue` | pptx, vsdx | yes | glue to a missing object |
| `group_frame` | pptx | yes | a child outside its group's frame |
| `off_page` | pptx, vsdx | yes | an object outside its slide or page. `reason`: `outside` (wholly), `crosses_edge` (partly; only where the plan changed the object or the size of its slide or page, never on `read`) |
| `text_overflow` | pptx, vsdx | no | a changed shape cannot hold its text. `reason`: `insets` (they leave no room), `box` (inside its insets, lower than its smallest font size, or, where text wraps, narrower than a quarter of it). Not reported for text that shrinks to fit or is turned, or for connectors |
| `stale_picture` | pptx | no | a text was changed whose stored picture, for programs that cannot show its equations, still shows the old text |
| `dead_reference` | xlsx, vsdx | no | a formula or link still names a shape, page or sheet the plan deleted |
| `ref_error` | xlsx | no | a delete turned a reference into `#REF!` |
| `lost_direction` | docx | no | a header or footer written anew lost text direction `read` does not show |
| `text_box_copy` | docx | no | a text box was changed whose second stored copy read differently before |
| `defect` | all | no | a finding of the integrity check that the input already had, on a part the plan touched; `new` is false. `reason`: `schema`, `xml`, `integrity`, `package`; `detail` starts with the check's own name for the finding |

### 5.7 Dry run, staleness, files

- `--dry-run` does everything except write: the same checks, the same
  result apart from `dry_run: true` and no `saved` or `new_base`. A plan
  that passes a dry run and is applied to the same bytes succeeds with
  the same `changed`, `deleted`, `aliases` and `hazards`.
- **`modified`.** A save that changes the document sets the core
  property `modified` to the time of the save, in every format, when
  the core properties part exists and can be read. A no-op writes
  nothing, so changes nothing. Only the tool writes it: no operation
  sets `modified` or `created`. A missing part is not created, and one
  that cannot be read is left alone (`read` has the note).
  `last_modified_by` is not touched: the tool does not know who.
  `parts` lists the part; `changed` has no entry for it.
- `base` is `sha256:` and the hex SHA-256 of the file's bytes. A plan
  with a `base` that is not the file's is `stale_base`. It is a guard
  only: left out, the plan is for the file as it is now.
- Paths are the caller's, relative to the working directory or absolute.
  The plan is a file or `-` for stdin. The tool writes only the file
  named by `-o`, or the input in place, atomically, without it. It reads
  only the document, the plan and the files a plan's `image` (pptx
  `svg`) names. It never follows a path taken from inside a document.
  Confining the tool to a directory is the caller's job.

## 6. Text as HTML

Text content is read and written as HTML: docx `markup`, pptx and vsdx
text bodies, all written in plans as `html`. xlsx has none (10.4). Each
dialect's elements, attributes and style properties are `help html`.

### 6.1 Input: HTML5 syntax, strict meaning

- One HTML5 tokenizer and tree builder parses it. A parse error refuses
  the plan, with the WHATWG error name and a `span`.
- Repairs that cannot change meaning are applied: optional end tags,
  void elements, named character references, `<x/>` for the empty
  elements `read` writes.
- **Unknown things are refused**, never dropped or guessed
  (`invalid_operation`, `path` naming the element or attribute): an
  element, attribute or style property not in `help html`, misnested
  tags, scripts, event handlers, stylesheets, external resources.
- **Derived attributes are ignored on input.** Those `read` writes to
  describe the document (marked read-only in `help html`) may be sent
  back changed, unchanged or not at all.
- **`read` never writes markup that `apply` refuses** (P5).
- The HTML shows a text's own formatting, never what it inherits; what
  the HTML does not show is kept from the run or paragraph replaced.

### 6.2 Placeholders

Existing content the HTML cannot express (an equation where the format
does not show it, a field, a drawing, a chart, a content control) is an
empty placeholder carrying its address: `<opaque
data-ref="0A1B2C3D/opaque:2" data-kind="drawing"></opaque>`.

- Sent back, a placeholder keeps its bytes exactly; it may be moved
  within the same `html`. A `data-ref` that names nothing in the content
  being replaced is `not_found`.
- **Leaving something out is refused, not a deletion.** The `html` of a
  `replace` or `set` operation must account for every placeholder and
  paragraph of what it replaces: each is sent back or listed in the
  operation's `delete`. One left out and not listed is
  `operation_failed` at `ops[n].html`, `detail` listing the addresses.
  What `delete` lists is deleted and appears in `deleted`.
- In plain text a placeholder is one U+FFFC; a `text.replace` match that
  crosses one is refused.

### 6.3 Attributes

- `id` is the element's address.
- Standard HTML is used where HTML has the concept (`<b> <i> <u> <s>
  <sup> <sub> <a href> <br> <ol start type> <ins> <del>`, `style`);
  each dialect takes those its format can store.
- Everything else is `data-<name>`, lower case, words joined by `-`, no
  format prefix. The key `foo_bar` and the attribute `data-foo-bar` name
  the same fact, and the same name means the same in every dialect:
  `data-level` (a list or outline level, from 1), `data-color`,
  `data-kind`.

### 6.4 Links

`<a href>` takes the links of 3.5. A stored link of another kind is
shown as `<a href="#" data-href="<target>">`, so that markup handed to a
browser holds no live link of that kind; sent back so, where it is, it
keeps its target. Anywhere else `data-href` adds nothing.

## 7. Documents with defects

Real files have defects the tool did not make (P3).

- **Checks only stop the tool from introducing nonconformities.** A
  defect the input had never blocks `read`, an edit elsewhere or the
  save, and an existing invalid value can be overwritten.
  `invalid_output` means this plan would add one; `path` names the
  operation and `detail` what it would add. A copy an operation makes of
  something that holds a defect would add that defect again, and is
  refused so.
- **A value out of its range is kept when sent back** (P5). `read` shows
  it as stored; unchanged where it is, it is accepted and writes
  nothing. As a new value it is `invalid_operation` at the field, found
  once the target is read, since only the target tells a kept value from
  a new one.
- **An operation refuses only when its own target is too broken to edit
  safely**: `unreadable_target` at that operation, `detail` saying what
  is wrong. An operation never goes ahead and then fails at save time.
- **Degraded read.** Parts are parsed only when needed. A malformed
  part, or a thing the reader cannot model, is left out with a note;
  everything else is read. Building an edit's result follows the same
  rule. A read that asks for the damaged thing itself is
  `unreadable_target` at its flag.
- **`invalid_document`** is only for a file that is not a zip package
  (a legacy binary or encrypted file included), a package whose main
  part is missing, not well formed or named more than once, a safety
  limit (size, ratio, entry count, nesting depth), and a save that must
  copy a zip member too damaged to copy. The message says which in
  words, the same in every format, never the tool's internal error chain
  or a path other than the caller's. A main part whose own relationships cannot be read
  is the same where they are what lists the format's units (xlsx
  sheets, pptx slides, vsdx pages), since nothing can then be found;
  docx reads its body, with a note. A member that cannot be
  decompressed but can be copied is copied through; only an operation
  that targets it refuses. A content types stream that cannot be read is
  a note; only an operation that must register or remove a part
  refuses (`unreadable_target`); it never leaves the part silently.
- **Strict** documents are opened, read and edited like Transitional
  ones; new content is written in the namespaces and forms the part
  already uses, and the file is never converted.
- Unknown extensions, vendor markup and alternate content are kept as
  they are and edited only when an operation targets them.
- Input is untrusted: only the five predefined XML entities are
  expanded, and nothing a document names is fetched.

## 8. docx

### 8.1 Units

Paragraphs, tables, sections and comment threads. Text is edited inside
paragraphs, by selection.

### 8.2 Commands

```
documentdriver docx read     <file> [--kind document|sections|tables|comments|revisions|bookmarks|styles|assets] [--view markup|final|original] [--format json|text] [--limit n]
documentdriver docx find     <file> <query> [--ignore-case] [--limit n] [--format json|text]
documentdriver docx create   [<plan.json|->] [--html <doc.html|->] [--dry-run] -o <out>
documentdriver docx diff     <file> <other> [--changed ids|full]
documentdriver docx validate <file> [--against <original>]
documentdriver docx xml      <file> [<part>|<address>]
```

- `create --html` gives the body of the new document, in the dialect,
  before the plan is applied; what it cannot build is refused with a
  path into the HTML (`html<footnote>`, `html@style`), every such fault
  together. In `create`, and only there, `change_mode` may be left out
  and is then `direct`. The result adds `contents`:
  `{"paragraphs":12,"tables":2,"pictures":1}`. `create` accepts the
  markup `read` writes for a whole document.
- `diff` prints what turns the first document into the second, in the
  edit result's fields: `{"base","other","changed","deleted","parts",
  "unchanged"}`. Paragraphs are matched by address, tables and sections
  by position. It never writes.
- `validate` runs the integrity check on the whole file and prints
  `{"base","valid","findings"}`, each finding `{"part","message",
  "count","at"}`; with `--against`, `new` marks what the file has more
  of than the original, the rule by which `apply` refuses. It exits 0
  whether or not the file is valid.
- `xml` lists the parts (`{"base","parts":[{"name","content_type",
  "size"}]}`), or prints one part's bytes, or the `<w:p>` of the paragraph with that address.

### 8.3 Addresses

| Kind | Form | Stable |
| --- | --- | --- |
| paragraph | `0A1B2C3D` (eight upper-case hex digits, its stored id) | yes |
| equation, other placeholder | `0A1B2C3D/equation:2`, `0A1B2C3D/opaque:2` | positional |
| table, row, column, cell | `table:1`, `table:1/row:2`, `table:1/column:3`, `table:1/row:2/cell:1` | positional |
| section | `section:0A1B2C3D` (the paragraph that ends it), `section:final`; `section:2` as a shorthand | yes; `section:N` positional |
| comment, revision | `comment:3`, `revision:7` (the file's id) | yes |
| bookmark | `bookmark:Name` | yes |

- **Paragraph ids.** For a paragraph without a stored id, in any story,
  the tool
  assigns one that is a function of the file's bytes, so every read of
  the same file shows the same ids, and any `apply` that writes the file
  stores them (P1's exception). `read` reports how many are not yet
  stored (`id_repairs_needed`). Storing an id is not a change.
- The separator notes Word keeps in the footnotes and endnotes parts
  are not content: their paragraphs get no id, are not counted and are
  never changed.
- Paragraphs that share a stored id are counted for `~n` (4.1) with the
  body first, then the headers and footers the sections name, the
  notes, the headers and footers no section names, and comments; inside
  one part, in the order they stand.
- A cell address is taken where a paragraph is taken when the cell holds
  exactly one paragraph, and is `ambiguous` otherwise. The members of a
  list `paragraph.insert` makes are `$p/paragraph:2`.
- `cell:c` counts the row's cells; `column:n` counts grid columns;
  `read` shows each cell's `grid_column` and spans. Tables are counted
  in document order, nested ones included.
- Paragraphs of headers, footers, notes and text boxes are addressed by
  their ids as `read` shows them; an operation that edits body
  paragraphs only refuses one, naming its story.

### 8.4 What read shows

`read` gives `{"base","kind","view","markup","tables","sections",
"styles","default_style","other_styles","equations","comments",
"assets","properties","selections","id_repairs_needed","notes"}` (the
full list is `help read`):
`markup` is the document as HTML, each paragraph's address in its `id`;
`tables` and `sections` carry the properties and layout the markup
refers to (lengths in points). `--kind` lists comments, revisions,
bookmarks, styles (resolved CSS) or assets instead. A drawing's text
boxes follow their section in `<aside data-box>`; notes in `<aside
data-notes>`. A length or other value that cannot be shown faithfully
is left out with a note. `find` matches have `index` (body paragraphs)
or `story`. Paragraphs a tracked change would join are listed one by
one; text only in a tracked deletion is not found; a match in a
paragraph without an address is left out with a note at its part.

### 8.5 Operations

| Noun | Operations |
| --- | --- |
| `text` | `text.replace`, `text.revise` (several edits of one target), `text.insert` (at an insertion point; `with` or `html`), `text.format` |
| `paragraph` | `paragraph.insert` (`html` a string or a list of strings, one paragraph each), `paragraph.replace`, `paragraph.delete`, `paragraph.format` (`at` may be a list) |
| `list` | `list.set` |
| `equation` | `equation.replace` (`latex`), `equation.delete` |
| `table` | `table.insert`, `table.delete`, `table.format` |
| `row`, `column`, `cell` | `row.insert`, `row.delete`, `row.format`, `column.insert`, `column.delete`, `cell.merge` (`row_span`, `column_span` in grid units), `cell.split`, `cell.format`. `row.insert` and `column.insert` take `cells`, one html each |
| `section` | `section.set_margins`, `section.set_layout`, `section.set_boundary`, `section.set_first_page` |
| `header`, `footer` | `header.set`, `header.delete`, `footer.set`, `footer.delete` (`kind` `default`, `first`, `even`) |
| `comment` | `comment.add`, `comment.reply`, `comment.set_status`, `comment.delete` |
| `bookmark` | `bookmark.add`, `bookmark.rename`, `bookmark.move`, `bookmark.delete` |
| `revision` | `revision.accept`, `revision.reject`, `revision.convert_to_formatting` (`at` one revision or a list of paragraphs, or `all`; `author` narrows) |
| `document` | `document.set_even_odd_headers`, `document.set_properties` |

- **Tracking.** With `change_mode: track` every operation is recorded as
  the `author`'s revision, or refused with `refused_in_mode` when Word
  has no revision for it. `redline` says how the marks of a change are
  made: `diff` (the default): the old and the new text are compared by
  word and only what differs is marked; `exact`: the whole old text is
  marked deleted and the whole new text inserted, and what a deletion
  would lose (an equation, field, drawing, note or bookmark) stays in
  place unmarked. The document with every change accepted, and with
  every change rejected, is the same under either. The plan sets it, an
  operation that replaces content may override it, and with
  `change_mode: direct` it is `invalid_plan`.
- **Insertion points and ranges.** Text inserted after a selection goes
  after the comment and bookmark ranges that end there, and text
  inserted before one goes before those that start there; the end of a
  paragraph is after every marker. A direct replacement of text wholly
  inside a comment's range stays inside it, and one that holds the whole
  range keeps the comment on the new text; a selection that crosses one
  edge of a range is `operation_failed`.
- **Direct edits and pending revisions.** A direct operation that
  replaces the whole of some content (a header, a paragraph) removes it
  with the revisions it held and leaves no empty mark; one that would
  change part of a tracked change is `operation_failed`, the hint naming
  `revision.accept` and `revision.reject`.
- **Styles.** A direct plan may define new styles before its operations
  (`styles: [{id, css, type, based_on}]`); a paragraph or run names one
  with `style` or `data-style`. A plan that uses one of Word's built-in
  styles the document does not define (`<h1>` to `<h9>`, a list or note
  style) gets Word's own definition of it added, in either mode; the
  result's `changed` lists the style.
- **Whole paragraphs.** One block element per `html` value is the
  paragraph. Content the html shows as `read` does is the content
  already there and keeps its bytes, so `read`'s markup sent back writes
  nothing. Bare inline content is the content alone: the paragraph keeps
  (or, inserted, takes its neighbour's) properties.
- **Notes.** `<footnote>` and `<endnote>` in `html` write a new note; a
  note goes with its last reference.
- **Text boxes** are stored twice by Word; `read` shows the first copy
  and an edit is written to both.
- **Lengths** are multiples of 0.05 pt, in the ranges `help <op>` gives;
  a changed value is written in the form its attribute holds. A table or
  cell `width` is a number, `"50%"` or `"auto"`.

### 8.6 Hazards

`lost_direction`, `text_box_copy`, `defect`. `read` reports none.

### 8.7 Exceptions, confirmation, not supported

- Exceptions: stored paragraph ids (P1); `change_mode` in `create`.
- Confirmed in Word: what `docs/design.md` records of the Word smoke
  runs. A change to what an operation writes passes the conformance
  gate before it is released.
- Not supported: writing content controls, drawings, charts or fields
  (they are placeholders); MathML input; comments' text boxes.

## 9. pptx

### 9.1 Units

Slides, and the objects on them: shapes, connectors, pictures, groups,
and `other` (tables, charts and what the tool does not model).

### 9.2 Commands

```
documentdriver pptx read   <file> [<slide>] [--slide slideN] [--format json|svg] [--detail sites|full] [--ids ids] [--region x,y,w,h] [--units pt|emu]
documentdriver pptx find   <file> <query> [--ignore-case] [--slide slideN] [--limit n] [--format json|text]
documentdriver pptx create [<plan.json|->] [--dry-run] -o <out> [--size 16:9|4:3] [--accents <colours>] [--fonts <names>]
documentdriver pptx xml    <file> <address>
documentdriver pptx render <file> (<slide> | --slide slideN) -o <out.png> [--overlay ids,sites,glue] [--ids ids] [--scale n]
```

- `create` makes a deck with one slide master, nine layouts and a notes
  master. With a plan, its `slide.add` operations make exactly the
  deck's slides, the first `slide1`; without one the deck has one empty
  slide of `slideLayout1`. The layouts' addresses, names and
  placeholders are fixed, so a plan can name them before the deck
  exists; their boxes, colours and sizes may change with a release.

| `layout` | Name | Placeholders (`s2`, `s3`, … of a new slide) |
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

- `render` rasterises one slide through headless LibreOffice; it is for
  checking, not proof of what PowerPoint draws.

### 9.3 Addresses

| Kind | Form | Stable |
| --- | --- | --- |
| slide | `slide3` (its part's number, not its place, which `read` lists as `index`) | yes, across reorder, add, duplicate and the delete of other slides |
| layout | `slideLayout2`, taken by `slide.add` | yes |
| object | `slide3/s17` (`s` and the object's stored id) | yes |
| connection site | `s12:3` (the object on the connector's slide, the site's index as the file holds it, from 0); `s12:top`, `right`, `bottom`, `left`; `none` | yes |
| table row, column, cell | `slide3/s17/row:2`, `slide3/s17/column:3`, `slide3/s17/row:2/cell:1` | positional |
| equation, field | `slide3/s17/equation:1`, `slide3/s17/field:1`; in a cell or in a slide's notes (`slide3/equation:1`) likewise | positional |

A side name is the site nearest the middle of that side; `read` shows
glue in the number form, with `from_side` and `to_side` when the site
is on a side. The object's full address on the connector's own slide
(`slide1/s4:right`) is taken too. A site the shape lacks is `not_found`,
listing the sites it has. An object whose stored id is empty or holds
`/`, `#`, `:` or `~` has no address and is left out with a note.

### 9.4 What read shows

- The summary: `{"base","slides":[{"id","index","part","title",
  "objects","speaker_notes"}],"layouts":[{"id","part","name","type",
  "master","placeholders"}],"properties","hazards","notes"}`; `hazards`
  is `[]` here (5.2).
- A slide: `{"base","slide","units","size","colors","fonts","objects",
  "hazards","notes"}`: the theme's colours and fonts, and the objects in
  paint order, each with `id`, `kind`, `name` and what applies of
  `parent`, `ph`, `box`, `rot`, `flip_h`, `flip_v`, `geom`, `fill`,
  `line`, `html`, `text`, `from`, `to`, `from_glue`, `to_glue`,
  `from_side`, `to_side`, `image`, `crop`, `hidden`. `--detail sites`
  adds `sites: [{"n","at","side"}]`; `--detail full` adds `text_block`,
  `origins`, `omitted` and, for kind `other`, `xml`.
- A table (kind `other`, type `table`) shows `cols`, `rows` and `cells`,
  row by row: `{"html"}` with `column_span` and `row_span`,
  `{"merged": true}` for a covered cell, `{}` for a cell without a text
  body.
- `find` lists shapes, table cells and speaker notes (`at` the slide).

### 9.5 Operations

| Noun | Operations |
| --- | --- |
| `object` | `object.add` (`at` a slide or group; `kind` `shape`, `connector`, `picture`), `object.set`, `object.move` (`dx`, `dy`), `object.delete`, `object.duplicate`, `object.reorder` (`to` `front`, `back`, or an object with `position`), `object.group` (`at` a list), `object.ungroup`, `object.fit` (a group's frame to its members) |
| `text` | `text.set` (`at` an object or a table cell; `html`, `delete`), `text.replace` |
| `slide` | `slide.add` (`layout`; `to` + `position`), `slide.duplicate`, `slide.reorder`, `slide.delete`, `slide.set_speaker_notes` |
| `table` | `table.add` (`at` a slide; `box`, `cells`, `column_widths`, `header`) |
| `row`, `column` | `row.insert`, `row.delete`, `column.insert`, `column.delete` (of a table) |
| `document` | `document.set_properties` |

- An object added without a `name` gets the name PowerPoint would give
  it ("Rectangle 5"); this is the tool's choice (P2's exception).
- A line given a width, a dash or an end but no colour, and a new
  connector given no line, is drawn in the theme's text colour, as
  PowerPoint draws one; `"line":"none"` leaves it undrawn.
- A glued end needs no point of its own (`from`, `to`).
- `slide.set_speaker_notes` on a deck without a notes master adds
  PowerPoint's own, as PowerPoint does; `parts` lists it. A glued
  end given a point off its site is written there and reported
  (`stale_connector`).
- `column.insert` gives the new column its neighbour's width, as
  PowerPoint does, so the table grows; `changed` shows its new box, and
  a table that then crosses the slide's edge is reported (`off_page`).
- `rot` is degrees clockwise, stored modulo 360. A new `crop` may be
  negative on a side; left plus right, or top plus bottom, of 100 or
  more is `invalid_operation`.
- A new slide's address is `slideN`, N one more than any slide part the
  deck uses or the plan deleted, so a deleted slide's address never
  comes back. `slide.delete` removes the slide and every part only it
  holds, and is refused for the only slide and for a slide another slide
  links to.
- `table.add` and docx `table.insert` share their fields: `cells`, rows
  of html, from which the counts come; `rows` and `columns` only for an
  empty table, and they must agree with `cells`; `column_widths`;
  `header`. In pptx `box` is required, and `column_widths` that do not
  add up to its width are scaled to it. A table is moved, sized,
  copied, reordered and deleted like any object; its cells' text and its rows and columns are
  written.
- Equations (shown as placeholders; their content is not read) and
  fields follow 6.2. Writing a new equation or field is not supported.
- A line feed in the text of `html` is white space; in `text.replace`'s
  `with` it is a line break.

### 9.6 Hazards

`stale_connector`, `dangling_glue`, `group_frame`, `off_page` (on
`read` too);
`text_overflow`, `stale_picture`, `defect`.

### 9.7 Exceptions, confirmation, not supported

- Exceptions: the default object name (P2).
- Confirmed in PowerPoint: what `docs/design.md` records of the
  PowerPoint oracle runs.
- Not supported: sizing a table's own rows and columns, merging and
  formatting cells; new equations and fields; charts and SmartArt
  (kind `other`, read with their `xml`).

## 10. xlsx

### 10.1 Units

Sheets, ranges of cells, defined names, tables. The tool never computes
a value.

### 10.2 Commands

```
documentdriver xlsx read   <file> [<sheet|range>] [--sheet Name] [--range A] [--view cells|values|formulas] [--group] [--detail styles] [--kind workbook|names|tables|styles|comments] [--limit n]
documentdriver xlsx find   <file> <query> [--ignore-case] [--sheet Name] [--view values|formulas] [--limit n] [--format json|text]
documentdriver xlsx apply  … [--recalc]
documentdriver xlsx create [<plan.json|->] [--dry-run] [--recalc] -o <out>
```

- `create` makes a workbook with one sheet, `Sheet1`.
- `--recalc` asks headless LibreOffice for the formula values after the
  integrity check and writes only those values, and when every formula got one the workbook
  no longer asks Excel to recalculate; without LibreOffice it
  is `operation_failed` at `--recalc` and nothing is written.
- `--sheet` takes `sheet:Name` or the bare name; sheet, name, table and
  column names match ignoring case.

### 10.3 Addresses

| Kind | Form | Stable |
| --- | --- | --- |
| sheet | `sheet:Budget` | until renamed |
| cell, range | `Budget!B2`, `Budget!A1:D10`; a name that needs it quoted as Excel does, `'Q1 Budget'!A1`. Always sheet-qualified; `$` is refused; A1 only. Unquoted, a name without blanks that is exactly a sheet's is taken | positional |
| rows, columns | `Budget!5:7`, `Budget!C:E` | positional |
| several areas | `Budget!A2:A10 C2` (the sheet once), where an operation takes them | positional |
| name | `name:Tax_Rate`, `name:Budget!Local` (sheet scope) | yes |
| table | `table:Sales`, `table:Sales/column:Amount` | yes |

Only `sheet.add` and `sheet.duplicate` take `as`; `$name` is a sheet
address and follows its sheet through renames. A row or column insert
renumbers what follows it for later operations.

### 10.4 What read shows, and cell values

- The summary: `{"base","sheets":[{"id","name","state","dimension",
  "freeze","tables"}],"names","tables","properties","hazards","notes"}`.
- A sheet or range: `{"base","sheet","range","used_range","view",
  "cells":{"A1":"Item","D2":{"f":"=B2+C2","v":2400}},"merges",
  "hyperlinks","validations","conditional_formats","auto_filter",
  "hidden","hazards","notes"}`. `--detail styles` adds `styles`, regions
  of one format in `range.format`'s fields; with `columns` and `rows`
  (widths and heights); `--kind comments` lists comments. What the tool
  does not model is left out with a note.
- `read` returns at most `--limit` cells (default 10,000), cut at a row
  boundary, and at most 64 MiB; `truncated.next` is the range to read
  next.
- A cell's content is a JSON value, the same in `read` and in plans
  (`help values`):

| Value | Form |
| --- | --- |
| number | a JSON number, in the shortest form that reads back the same |
| string | a JSON string; one that starts with `=` is `{"text":"=literal"}` |
| boolean | `true`, `false` |
| error | `{"error":"#N/A"}` |
| date, time | `{"date":"2024-03-01"}`, `{"date":"2024-03-01T13:30:00"}`, `{"time":"13:30:00"}` |
| formula | in a plan a string starting with `=`; in `read`, `{"f":"=B2+C2","v":2400}`, `v` the stored value |
| empty | in `range.set`, `null` leaves the cell empty and `""` writes an empty string |

- `find` matches have `value`, the cell as `read` shows it in the
  searched view; numbers, dates and booleans are matched against their
  text as `read` prints them.

### 10.5 Operations

| Noun | Operations |
| --- | --- |
| `cell` | `cell.set`, `cell.merge`, `cell.split` (`at` the range) |
| `range` | `range.set`, `range.clear`, `range.format`, `range.set_hyperlink`, `range.delete_hyperlink`, `range.set_validation`, `range.delete_validation`, `range.set_conditional_format`, `range.delete_conditional_format`, `range.set_auto_filter`, `range.delete_auto_filter` |
| `text` | `text.replace` (`at` a range, a sheet or `"document"`; text values only) |
| `row`, `column` | `row.insert`, `row.delete`, `row.format`, `column.insert`, `column.delete`, `column.format` (`at` one row or column for an insert, a run for a delete) |
| `sheet` | `sheet.add` (`to` + `position`; without them, last), `sheet.duplicate`, `sheet.rename`, `sheet.set` (`state`, `freeze`), `sheet.reorder`, `sheet.delete` |
| `name` | `name.add`, `name.set`, `name.delete` |
| `comment` | `comment.add`, `comment.set`, `comment.delete` (Excel's notes; the plan's `author`) |
| `table` | `table.add`, `table.delete` |
| `document` | `document.set_properties` |

- Each entry of `read`'s `hyperlinks`, `validations`,
  `conditional_formats`, `auto_filter`, `styles` and `tables` (a table's
  entry has `id`, `at`, `name`, `header`, `style`, `columns`), with its
  `op` added, is a valid operation that writes nothing (P5).
- **Structural operations** (row and column inserts and deletes,
  `sheet.rename`, `sheet.delete`) adjust the references that point at
  what they moved, from a closed list in `help <op>`, and refuse
  (`operation_failed`, `detail` the construct) a shift that would cut a
  construct the tool cannot adjust. Anything on neither list is never
  touched.
- **Comments move with their cells.** A row or column insert or delete
  moves each comment, its box (by its cell's shift, size kept) and its
  thread with the cell; a comment in a deleted row or column is removed
  and shown by the result. Still refused: a form control in the same
  drawing, and a comments part two sheets share.
- `sheet.duplicate` copies the sheet's tables, each under a new name
  made as Excel makes one, with the copy's own references pointing to
  the copied table; `changed` lists them.
- A set over a range replaces what lies wholly inside it and refuses
  what crosses its edge; the tool does not cut a hyperlink, validation
  or block of rules.
- Threaded comments, extension-list validations and conditional
  formats, colour scales, data bars and icon sets are read-only.

### 10.6 Hazards

`stale_values` (on `read` too, `at` `"document"`), `ref_error`,
`dead_reference`, `defect`.

### 10.7 Exceptions, confirmation, not supported

- Exceptions: a save that changes a value, a formula or a sheet's
  structure asks Excel to recalculate on open and removes the
  calculation chain when a formula cell is added, removed or moved
  (P1); `null` in `range.set` (3.2).
- Confirmed in Excel: what `docs/design.md` records of experiments E1
  to E13.
- Not supported: `.xlsb` and `.xls` (`invalid_document`); writing charts,
  pivot tables, images, new dynamic-array formulas, rich text.

## 11. vsdx

### 11.1 Units

Pages, and the objects on them: shapes, connectors (any 1-D shape),
groups, pictures and `other`; shape data rows; layers. Masters are read
only. Values shown are effective: after master and style inheritance.

### 11.2 Commands

```
documentdriver vsdx read   <file> [<page|master>] [--page pageN | --master masterN] [--format json|svg] [--detail sites|full] [--ids ids] [--region x,y,w,h] [--units pt|in]
documentdriver vsdx find   <file> <query> [--ignore-case] [--page pageN] [--limit n] [--format json|text]
documentdriver vsdx create [<plan.json|->] [--dry-run] -o <out>
documentdriver vsdx xml    <file> <address>
documentdriver vsdx media  <file> <address> -o <out>
documentdriver vsdx render <file> (<page> | --page pageN) -o <out.png> [--overlay ids,sites,glue] [--ids ids] [--scale n] [--renderer auto|libreoffice|svg]
```

- `.vsdx`, `.vsdm`, `.vstx` and `.vstm` are read and edited; stencils
  (`.vssx`, `.vssm`) are read only.
- `create` makes a drawing with one page, `page0` "Page-1", 8.5 x 11 in
  portrait, and no masters.
- `read --format svg` and `render` draw the values the file caches and
  are for checking, not proof of what Visio draws; `help read` and `help
  render` say what they draw and leave out. `media` writes one image's
  bytes to `-o`.

### 11.3 Addresses

| Kind | Form | Stable |
| --- | --- | --- |
| page | `page0` (its stored id) | yes |
| master | `master2`, read only | yes |
| object | `page0/s5`, `master2/s5`; group members by their own id | yes |
| connection site | `s12:3` (the object on the connector's page, the point's index as the file holds it, from 1); `s12:top`, `right`, `bottom`, `left`; `s12` (the whole shape); `none` | yes |
| shape data row | `page0/s5/prop:Cost` | yes |
| layer | `page0/layer:Connector` | until renamed |
| field | `page0/s5/field:1` | positional |
| media part | `/visio/media/image1.png` | until the image is replaced |

Sides and full addresses as in 9.3. Whole-shape glue needs a connector
from a master that has Visio's dynamic glue; on another connector it is
`operation_failed`, the hint naming a side. Two layers of one name have
one address: a `layers` list equal to what `read` shows is no change,
and any other use of that address is `ambiguous`, the hint saying to
rename one by its index with `page.set`.

### 11.4 What read shows

- The summary: `{"base","pages":[{"id","name","size","orientation",
  "print_orientation","background","background_page","objects"}],
  "masters":[{"id","name","name_u","hidden","objects"}],"properties","hazards",
  "notes"}`.
- A page: its objects in paint order, with pptx's keys where pptx has
  them (9.4) and `master`, `props`, `hyperlinks`, `layers`, `shadow`,
  `text_block`, `image`, `media`, `crop`; the page's `layers` and
  `connections` (`{"id","from","to","from_glue","to_glue"}`).
  `origins` says where each shown value comes from (`local`,
  `inherited`, `master`, `style`, `theme`); a value that cannot be
  derived (most theme values) is left out and named in `omitted`.
- A page with a drawing scale shows lengths as stored, with a note.

### 11.5 Operations

| Noun | Operations |
| --- | --- |
| `object` | `object.add` (`at` a page or group; a `master`, a `geom`, `kind: "connector"` or `kind: "picture"`), `object.set`, `object.move`, `object.delete`, `object.duplicate`, `object.reorder`, `object.group`, `object.ungroup` |
| `text` | `text.set`, `text.replace` (`at` a shape or a page) |
| `prop` | `prop.add`, `prop.set`, `prop.delete` (shape data) |
| `page` | `page.add` (`to` + `position`), `page.rename`, `page.delete`, `page.reorder`, `page.set` (`size`, `orientation`, `background`, `background_page`, `layers`) |
| `document` | `document.set_properties` |

- A write to a cell bound to a formula the tool does not evaluate is
  refused (`operation_failed`, `detail` the cells); containers, lists
  and callouts, masters and stencils are not written.
- A `master` named by a name two masters share is `ambiguous`, with
  `matches` and a hint naming their addresses.
- Moving a shape moves the point-glued ends of straight connectors with
  it; ends it cannot move are left and reported (`stale_connector`).
- Deleting a shape or page removes what belongs to it (glue to it, its
  comments, the media nothing else uses); what still names it elsewhere
  is kept and reported (`dead_reference`). `page.rename` rewrites what
  names the page.
- Links to files are not written (3.5).

### 11.6 Hazards

`stale_values`, `stale_connector`, `dangling_glue`, `off_page` (on
`read` too); `dead_reference`, `text_overflow`, `defect`.

### 11.7 Exceptions, confirmation, not supported

- Exceptions: a save that leaves cached values stale asks Visio to
  recalculate on open (P1).
- Confirmed in Visio: nothing yet. Every vsdx output is checked by the
  integrity check, read back and imported by LibreOffice; that Visio
  opens it without a repair prompt, and reads each written form as
  intended, is unconfirmed until the experiments of
  `docs/vsdx-design.md` are recorded there.
- Not supported: comments; editing masters; formula and ShapeSheet cell
  writes; images other than PNG and JPEG; theme values beyond those
  `docs/vsdx-design.md` lists.

## 12. Changing the contract

- This page is a developers' document. The program never names it: no
  result, help page, hint or message refers to a contract or to a
  contract version, a plan has no field for one, and nothing in
  operation depends on one. What an agent can ask is `documentdriver
  --version` (`{"tool":"documentdriver","version":"<release>",
  "formats":["docx","pptx","vsdx","xlsx"]}`) and help.
- This page is versioned with the program's releases: a release's
  contract is this file at its tag.
- **P10.** A change to this page or to the help it names is one of:
  1. *additive*: a new operation, optional field, output key, flag,
     error code, hazard kind, or a new value of an output enumeration;
  2. *loosening*: an input that was refused is accepted, allowed under
     P4; an alias (3.6); raising one of the tool's own limits;
  3. *fix*: the old behaviour broke a principle or contradicted this
     page;
  4. *breaking*: anything else that removes, renames or changes what a
     valid plan does.

  A breaking change needs the owner's decision, is named as breaking in
  the release's notes, and keeps the released spelling as an alias
  wherever 3.6 allows one.
- Every change is one line of the log below. Text added after the
  signed commit is unsigned until the owner signs it, and is listed in
  chapter 0, never marked in the body.

### Change log

**2026-12-23, the rewrite to the signed target.** Releases up to
0.4.2 carry the contract of `docs/contract-v1.md`, so the entries are
classed against it.

- *Breaking (renamed or reshaped):* `group.create`, `group.ungroup`,
  `group.fit` are `object.group`, `object.ungroup`, `object.fit`; pptx
  `text` (body properties) is `text_block` and `anchor` `valign`; `line`
  keys `w`, `head`, `tail` are `width`, `end`, `begin`; four-sided
  arrays are objects and vsdx `margins` is `insets`; docx
  `table.format`, `row.format`, `cell.format` lose `format`; docx
  `width` loses `{unit, value}`; docx levels count from 1; docx aliases
  of made things take the path form; xlsx `comment.add` takes the plan's
  `author`; vsdx `page.add` takes `to`; `--plain` is `--format text`;
  docx `create` takes its HTML by `--html`; address keys `slide`,
  `layout`, `cell` are `id` or `at`; hazards have `at` for `id` and
  snake_case kinds, integrity findings are `defect`; `values_stale` and
  vsdx `site_names` are gone; docx `selectable_text` and `find --view`
  are gone; enumerated values are shown in snake_case; colours are
  shown as `"#RRGGBB"` strings; part names in notes have the leading
  slash; pptx output is one line; vsdx links to files are not written;
  a shared layout or master name is `ambiguous`; `help` with an unknown
  topic prints nothing; `--version` has no `contract` and a plan's
  `contract` is ignored.
- *Additive:* pptx `table.add`; `modified` set on save; xlsx comments
  move with their cells; lengths with a unit; `was` in `changed`; `suggestions`; the shared help topics; `--limit` for docx;
  `not_replaceable` and `text` in every `find`; `unchanged` in every
  format; `hazards` on every `read`; `reason` on hazards; `from_side`,
  `to_side` and `sites` objects in pptx; `text` on pptx objects; `to`
  for `sheet.add`; `redline`; a plan for docx `create`; `parts` in xlsx
  `create`.
- *Loosening:* colour spellings; OOXML tokens for enumerated values;
  side names and full addresses in pptx glue; `count` and `name`
  optional; a glued connector without `from` and `to`; a one-paragraph
  cell as a paragraph address; `change_mode` left out in docx `create`;
  a stored link of an unwritten kind kept when unchanged.
- *Fix:* a missing field is `invalid_plan` in pptx; a malformed scope
  flag is `usage` in pptx; messages name no schema type; `not_found`
  lists what is there in every format.

## 13. Not in the contract

- The Python and JavaScript SDKs' own surfaces (method names, types,
  how a document is held) are in `docs/python-sdk-design.md` and
  `docs/js-sdk-design.md`. What they pass through is this contract's,
  unchanged: plans, results, errors, help, and every flag as an option
  of the same name.
- MCP, and how the program is built and packaged.
- How closely `render` and `read --format svg` match what Office draws.
- The stored form of what an operation writes: `docs/design.md` and
  `docs/vsdx-design.md`.
