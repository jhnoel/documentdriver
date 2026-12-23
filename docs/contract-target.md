# The contract's target: decisions for sign-off

This follows `docs/contract-review.md` under the owner's direction of
2026-12-23: greenfield, no weight on today's forms, the best contract
going forward. It decides; it does not list options. Where I was unsure
between two forms the second is named in one line. Nothing here is
built, and the contract is unchanged: after sign-off the programs are
changed from part 5 and one author rewrites `docs/contract.md` to the
outline of part 4.

"R n" is row n of the review's table, "F n" its finding n. "Accepted"
means on input; "shown" is what `read`, results and help print.
Evidence from `eval/surfaces/usage-errors.md` is cited as "usage".

## 1. Principles

Each is one sentence a detail can cite. Exceptions are closed lists.

- **P1 Four outcomes.** Office opens the output without a repair
  prompt; content no operation targeted is byte for byte unchanged; a
  plan applies wholly or not at all; a plan that changes nothing writes
  nothing, `-o` included.
  Exceptions to "unchanged": a part stored in UTF-16 that the save
  changes is written in UTF-8; docx stores a paragraph id on every
  paragraph that lacks one; xlsx and vsdx set the application's
  recalculate-on-open request when a save leaves cached values stale.
- **P2 Derive, never decide.** A fact that cannot be derived is left
  out with a note, never defaulted. The tool does not repair,
  normalise or tidy.
  Exceptions: what `create` puts in a new document (page size, theme,
  `created` and `modified`), each listed in `help create`; a default
  the file format itself defines; the name of a new pptx object given
  none (D10).
- **P3 Defects never block unrelated work.** A defect the input had
  stops only an operation whose own target is unreadable, at that
  operation (`unreadable_target`). Checks stop the tool from adding a
  nonconformity (`invalid_output`), nothing else.
- **P4 One meaning.** An input form is accepted when it can mean one
  thing and refused when it can mean two; nothing is guessed. Every
  value has one shown form. A name that matches several things is
  `ambiguous`, never "the first".
- **P5 `read`'s forms are `apply`'s forms.** Whatever `read` shows, a
  plan takes back in that form, and sending it back unchanged writes
  nothing, also when the value is one the tool would refuse as new
  (out of range, an unsafe link). Every address a plan can use appears
  in `read` in the form the plan takes.
- **P6 Counted from 1; the file's own numbers as stored.** Anything
  the tool counts (rows, cells, occurrences, list levels, equations)
  starts at 1. A number that is the file's own id or index (a slide's
  part number, a Visio page id, a connection site index) is shown as
  the file holds it, and the contract says which numbers are of that
  kind.
- **P7 One vocabulary.** A key, a flag or an enumerated value means
  the same in every format that has it. Everything the tool names is
  snake_case; a name stored in the document is data and stays as
  stored.
- **P8 Help is the reference for fields, and is generated.** The
  fields, types, ranges, defaults and refusals of an operation, and the
  flags of a command, are what `help` prints, generated from the tables
  the program decodes with. The contract holds principles, shared
  rules and each format's model, and names help as part of itself.
- **P9 Output is quiet and whole.** stdout holds the one result, stderr
  the one errors object, the exit code says which. A command that
  fails prints no result.
- **P10 Changing the contract.** Four classes:
  1. *additive*: a new operation, optional field, output key, flag,
     error code, hazard kind, or a new value of an output enumeration
     (an agent ignores keys and values it does not know);
  2. *loosening*: an input that was refused is accepted, allowed under
     P4;
  3. *fix*: the old behaviour broke a principle or contradicted the
     contract; allowed at the same version;
  4. *breaking*: anything else that removes, renames or changes what a
     valid plan does; raises the version.

  Every change is one line of the change log (date, class, what, the
  commit) at the end of the contract. The contract's head says
  "signed off by the owner through `<commit>` on `<date>`"; text after
  that commit is unsigned and listed there, never marked in the body.
  The rewritten contract is version 1: nothing is released on the new
  program, so the decisions below are its first form, not changes.

## 2. Decisions

Per decision: the contract text, what is accepted and shown, an
example, and what a builder changes.

### D1 Colour (R1, F4)

- **Text.** A colour is the string `"#RRGGBB"`. Where a format can say
  more than RGB, the value is an object instead, with the string under
  `hex` or a reference in its place.
- **Shown:** `"#RRGGBB"`, upper case, in every format, in JSON and in
  HTML attributes. Objects only when there is more to say: pptx
  `{"scheme":"accent1"}`, `{"hex":"#FF0000","mods":[…]}`; vsdx
  `{"hex":"#FF0000","transparency":40}`.
- **Accepted:** six hex digits in either case, with or without `#`;
  `#RGB`; `{"hex": …}` alone. Dropped: nothing an agent types today
  (usage: pptx `line.color: "#000000"` now works).
- **Example.** `{"op":"object.set","at":"slide1/s4","fill":"#FF0000"}`;
  `{"op":"range.format","at":"Budget!A1","fill":"#DDEBF7"}`.
- **Changes.** docx: `marker_color` shown with `#`. pptx: take the
  string wherever a colour is taken; show it for a plain RGB colour.
  xlsx: take `#`; show `#` in `styles`, `dxf` and results. vsdx: show
  the string for a plain colour.

### D2 Lengths and units (R8)

- **Text.** A length is a JSON number in points, in plans and in
  results. A plan's `units` and `read --units` choose another unit for
  the whole plan or result where the format has an exact native one:
  pptx `emu`, vsdx `in`. A value that is not a length says so in its
  form: `"50%"`, `"auto"`.
- **Accepted:** numbers only; in CSS inside `html`, `pt`, and `px`
  (0.75 pt) and a bare `0` since each means one thing.
- **Example.** docx `"width": 120`, `"width": "50%"`, `"width": "auto"`.
- **Changes.** docx: a table or cell `width` is a number, a percent
  string or `"auto"`; `{unit, value}` is dropped (and with it `pt`,
  `percentage`). xlsx: unchanged; column widths in character widths
  stay, stated as the format's unit. pptx, vsdx: unchanged.

### D3 Four-sided values (R14)

- **Text.** A value with four sides is an object,
  `{"left","top","right","bottom"}`, in plans (any non-empty subset;
  sides left out keep their value) and in results (all four). One
  number means all four sides.
- **Dropped:** the arrays `[l, t, r, b]`: their order differs from CSS
  and the contract had to warn about it twice.
- **Example.** `"insets": {"bottom": 4}`; `"crop": {"left": 10,
  "right": 10}`.
- **Changes.** pptx: `insets`, `crop`, `fill_rect`. vsdx: `margins`
  becomes `insets`; `crop`. docx: cell `padding` and section `margins`
  already objects. `box` stays `[x, y, width, height]` and points stay
  `[x, y]`: no competing convention.

### D4 Text and the text block (R13, F12)

- **Text.** `text` is plain text, always. `html` is content. The
  properties of an object's text area are `text_block`.
- **Shown:** an object with text has `html` and `text` (pptx gains
  `text`, which `find` and `select` match).
- **Changes.** pptx: `object.set`/`object.add` `text` (anchor, wrap,
  insets, autofit, …) is renamed `text_block`; `anchor` is `valign`
  with `top`, `middle`, `bottom`. vsdx: as today with `insets` (D3).

### D5 Line and line ends (R15)

- **Text.** `line` is `"none"` or `{"width", "color", "dash", "begin",
  "end"}`. `begin` is the end at `from`, `end` the end at `to`; each is
  `"none"` or `{"arrow", "size"}`.
- **Accepted:** a bare arrow name for `{"arrow": name}`. Dropped: `w`
  (usage: agents wrote `width`), pptx `head` and `tail` (the pptx help
  lists them under "easily got wrong").
- **Example.** `"line": {"width": 1.5, "end": "triangle"}`.
- **Changes.** pptx: rename the three keys; `size` takes pptx's small,
  medium, large. vsdx: `w` to `width`. The arrow and dash names remain
  each format's (D20).

### D6 Connection sites (R2, F5)

- **Decision.** The number stays the file's own index (P6), and side
  names are the portable input form. A renumbered, agent-facing index
  is not introduced: `xml`, `render --overlay sites` and other tools
  show the file's index, and a second numbering would disagree with
  them. A side name cannot be the shown form because a side can hold
  several points and some points are on no side.
- **Text.** Glue is `"s12:3"`: object, then the site's index as the
  file holds it (pptx from 0, vsdx from 1). A plan may name a side
  instead, `"s12:top"`, `right`, `bottom`, `left`: the site nearest
  the middle of that side. `"s12"` is the whole shape where the format
  has it (vsdx). `"none"` frees the end.
- **Shown:** `from_glue`/`to_glue` in the number form, with
  `from_side`/`to_side` when the site is on a side. `--detail sites`
  shows `sites: [{"n":3,"at":[172,97],"side":"right"}]`; `site_names`
  is dropped.
- **Accepted:** the object's full address on the connector's own
  slide or page (`"slide1/s4:right"`; usage: 6 trials), an alias
  (`"$a:right"`). A connector with glue at both ends needs no `from`
  and `to` (usage: pptx "connector without `from`, though glued").
- **Changes.** pptx: side names, full address, `from_side`/`to_side`,
  the `sites` shape, glue without points, `not_found` listing the
  shape's sites. vsdx: the `sites` shape only.

### D7 The key of an address (R3, F6)

- **Text.** In every listing `id` is the address of the entry itself
  and `at` is an address the entry points to.
- **Changes.** pptx: slide entries `{"id":"slide1","index":1,…}`
  (`slide` dropped), layout entries `id`. xlsx: find matches `at`
  (`cell` dropped). docx: find matches `at`. vsdx: `connections`
  entries `{"id": <connector>, …}`. All: hazards carry `at` (D15).

### D8 find (R4, R5, F7)

- **Text.** `find <file> <query> [--ignore-case] [--limit n]
  [--format json|text]`, with the format's scope flag (`--slide`,
  `--page`, `--sheet`). The result is `{"base","matches":[…],"notes"}`;
  a match is `{"at","text"}`: where, and the whole text there, which is
  the text `select` matches. A match `text.replace` would refuse has
  `not_replaceable` with the reason. More matches than `--limit`
  (default 10,000; 0 is none) gives `"truncated":{"after": <last at>}`.
- **Format extras:** docx `index`, `story`; xlsx `value` (the cell as
  `read` shows it) and `--view values|formulas`.
- **Dropped:** docx `selectable_text` (`text` is always the selectable
  text; the shown text is in `read`); docx `find --view`.
- **Example.** `{"at":"Budget!A1","text":"Item","value":"Item"}`.
- **Changes.** docx: `at`, `--limit`, `not_replaceable` (`ruby`,
  `field`, `other_author`), drop the two. xlsx: `at`, `text`,
  `not_replaceable` (`rich_text`, `formula`). pptx, vsdx: vsdx gains
  `not_replaceable` (`field`, `line_break`, `container`).

### D9 Flags (R25, R26, R27)

One meaning each, in every command that has the flag:

| Flag | Meaning |
| --- | --- |
| `--format json\|text\|svg` | the output's form. `text` in docx `read` and every `find` (one match per line: `at`, a tab, the text escaped). `svg` in pptx and vsdx `read`. `--plain` is dropped |
| `--kind` | which list of things to print instead of the default (docx `comments`, `revisions`, …; xlsx `names`, `tables`, …) |
| `--view` | which reading of the same content (docx `markup`, `final`, `original`; xlsx `cells`, `values`, `formulas`) |
| `--detail` | more keys per thing, never fewer (`sites`, `full`, `styles`) |
| `--limit n` | the most entries printed; a cut result has `truncated` and a note; 0 is no limit. Every `find`; xlsx `read`; docx `read` counts paragraphs (new) |
| `--units` | D2 |
| `--pretty` | indent; the default is one compact line in every format (R35: pptx changes) |
| `--changed ids\|full`, `--dry-run`, `-o` | as today |

A scope is given after the file or by its flag, never both (as today).

### D10 `count`, `name`, where a new thing goes (R9, R11, R12, F12)

- **Text.** `count` is optional and 1 when left out, in every
  operation that has it. `name` is optional: left out, a thing has
  no name where the format allows that, and otherwise the name its
  application would give it (owner decision; a stated exception to
  P2). `at` is the existing thing an
  operation acts on, inserts beside (`insert`, with `position`) or adds
  into (`add` of an object: its slide, page or group). `to` with
  `position` is a destination in an order: where a moved, copied or
  added slide, page or sheet goes.
- **Example.** `{"op":"page.add","name":"Detail","to":"page0",
  "position":"after"}`; `{"op":"row.insert","at":"table:1/row:2",
  "position":"after"}`.
- **Changes.** docx: `count` optional in the four row and column
  operations. pptx: `name` optional in `object.add` and the grouping
  operation; left out, it is PowerPoint's own ("Rectangle 5": the
  preset's name and the object's id less one, as `slide.add` already
  names placeholders; the table of names comes from PowerPoint-authored
  files). vsdx: `page.add` takes `to`, not `at`.
  xlsx: `sheet.add` takes `to` and `position` too.

### D11 Aliases (F13)

- **Text.** `as` names what an operation makes. `$name` is its address,
  and `$name` followed by any suffix that address takes is an address
  too: `$t/row:1/cell:2`, `$s/s2`, `$r/prop:Cost`, `$a:right`. A name
  is letters, digits, `_` and `-`, so a suffix (`/`, `:`) never reads
  as part of one; a name defined twice in a plan is refused.
- **docx.** A cell address is accepted where a paragraph is taken when
  the cell holds exactly one paragraph, and is `ambiguous` otherwise
  (usage: `$n/row:1/cell:1`, `table:1/row:4/cell:1`, "one if the cell
  has one paragraph"). The members of a list `paragraph.insert` makes
  are `$p/paragraph:2`.
- **Dropped:** `$r_r1c2`, `$p_2` and the other underscore forms, which
  a plan's own alias can collide with.
- **Changes.** docx only, in the resolver and in `aliases` of the
  result.

### D12 Operation names and their shape (R18, F12)

- **Text.** An operation's properties are its fields. A nested object
  is used only for a value that is itself compound (`line`, `borders`,
  `text_block`).
- **Changes.** docx: `table.format`, `row.format` and `cell.format`
  take their properties directly, as `paragraph.format` does; `format`
  is dropped. pptx, vsdx: `group.create`, `group.ungroup` and
  `group.fit` become `object.group`, `object.ungroup` and
  `object.fit` (the noun is what `at` addresses, and the verb list
  needs no `create`). xlsx: `comment.add` takes the plan's `author`,
  as docx does; its own `author` field is dropped (R16).
- **Stays, by format:** row deletion (R10: xlsx `at` is a run of rows,
  docx and pptx `at` and `count`); `cell.merge` (R17); the table
  address (R19); `change_mode` (R20).

### D13 create (R21, R22)

- **Text.** `documentdriver <format> create [<plan.json|->] -o <out>
  [--dry-run]` makes the format's blank document and applies the plan
  to it. docx also takes `--html <doc.html|->`, the body of the new
  document, before the plan. The result is the edit result without
  `base`, in every format, with a plan or without (`changed`,
  `deleted`, `hazards` and `parts` present, lists empty when there is
  nothing).
- **docx.** In `create`, and only there, `change_mode` may be left
  out and is then `direct` (owner decision: there is nothing to track
  against). `contents` is counts
  only: `{"paragraphs":12,"tables":2,"pictures":1}`.
- **Changes.** docx: the positional HTML argument becomes `--html`; a
  plan is taken; `contents` reshaped. xlsx: `parts`. pptx: signed with
  this (it is built). vsdx: none.

### D14 `changed` and `unchanged` (R23, R24)

- **Text.** `changed` lists each new or changed thing as `read` shows
  it, under its `id`. `unchanged` is in every format: `{"parts": n}`,
  the parts of the output whose bytes are the input's, and the
  format's counts where the tool has them without reading more (docx:
  paragraphs, tables, sections, comments).
- **Changes.** pptx, xlsx, vsdx: add `unchanged.parts`.

### D15 Hazards (R28, R29, R30, F11)

- **Text.** A hazard is `{"kind","at","new"}` with `reason` where the
  kind has several causes and `detail` for a reader (prose; may
  change). `at` is the address, or `"document"`. `read` reports the
  hazards it can derive, in every format; `apply` reports those of the
  parts it touched, `new` marking the plan's own.

| Kind | Formats | On `read` | `reason` values |
| --- | --- | --- | --- |
| `stale_values` | xlsx, vsdx | yes (replaces `values_stale`) | – |
| `stale_connector` | pptx, vsdx | yes | `off_site`, `whole_shape_glue`, `route_geometry`, `formula_not_evaluated`, `target_moved`, `site_not_derived` |
| `dangling_glue` | pptx, vsdx | yes | – |
| `group_frame` | pptx | yes | – |
| `off_page` | vsdx | yes | – |
| `inset_overflow` | pptx | no | – |
| `stale_picture` | pptx | no | – |
| `dead_reference` | vsdx | no | – |
| `ref_error` | xlsx | no | – |
| `lost_direction`, `text_box_copy` | docx | no | – |
| `defect` | all | no | `schema`, `xml`, `integrity`, `package` (a finding of the integrity check the input already had) |

- **Changes.** All: snake_case kinds (P7), `at` for `id`. docx, xlsx:
  findings become `defect` with `reason`. xlsx: `at` `"document"`,
  `hazards` on `read`, `values_stale` dropped. vsdx: the nine
  `stale-connector` sentences become six `reason` values;
  `values_stale` dropped. pptx: `hazards` on a slide read documented.

### D16 Notes and part names (R31)

- **Text.** A part is named by its OPC part name, with the leading
  slash, wherever one is shown or taken: `parts`, notes, hazards,
  `xml`, messages. A note is `{"at","reason"}`; `reason` is prose.
- **Changes.** docx, xlsx, vsdx: notes gain the slash.

### D17 Links (R32, F10)

- **Text.** A link a plan writes is `http`, `https`, `mailto` or
  `tel`, or a place in the document; one list for every format. A
  stored link of another kind is shown as stored in a JSON field, and
  is kept when sent back unchanged where it is (P5); as a new value it
  is `invalid_operation`. In HTML such a link is shown as
  `href="#" data-href="<target>"`, so that markup handed to a browser
  holds no live unsafe link, and is kept the same way.
- **Changes.** xlsx, vsdx: an unchanged stored link is accepted; `tel`
  in xlsx. pptx: the `data-href` form in `html`. vsdx: file paths are
  no longer written (my pick; the other: keep them as vsdx's own, since
  Visio links to files).

### D18 Names that match twice (R33)

- **Text.** `ambiguous` is the code whenever a name or a selection
  matches more than one thing; `matches` gives the count and the hint
  the addresses.
- **Changes.** vsdx: a `master` name two masters share is `ambiguous`.
  pptx: a shared layout name changes from `operation_failed` to
  `ambiguous`. docx: D11's cell rule.

### D19 Levels and other counts (R34, R36)

- **Text.** P6. `data-level` and `level` count from 1 in every format.
- **Changes.** docx: `data-level`, `list.set` `level` and
  `restart_after` are 1 to 9. The contract's address table says of
  `slide3`, `page0` and site numbers that they are the file's.

### D20 Enumerated values (P7)

- **Text.** An enumerated value is snake_case. Where it is an OOXML
  token, its snake_case form is derived by the key rule, and the token
  as OOXML spells it is accepted too, since the two map one to one.
- **Example.** shown `"geom":"round_rect"`,
  `"align":"center_continuous"`; accepted `"roundRect"`, `"cellIs"`
  (usage: a rule type `cellIs` was refused).
- **Changes.** pptx: `geom`, dash, arrow and the body enumerations.
  xlsx: `align`, `valign`, `border`. docx, vsdx: little.
- The other pick is to keep OOXML tokens as shown; see question 1.

### D21 The same mistake, the same answer (R6, R7, F8)

| Mistake | Code | Exit | With |
| --- | --- | --- | --- |
| a required field is missing; an unknown field or operation | `invalid_plan` | 1 | `span`; `suggestions` (D23) |
| a value breaks its rule | `invalid_operation` | 1 | the field's `path` |
| a flag's value is not of its form (`--slide 1`, `--page 0`) | `usage` | 2 | the forms, and the first 20 the file has when it is open |
| an address of the right form names nothing (flag or plan) | `not_found` | 1 | a hint listing what is there: slides, pages, sheets, the shape's sites, the first 20 and the count |
| a name or selection matches several | `ambiguous` | 1 | `matches` |

Messages use the plan's terms only: no schema type name, no internal
form.

- **Changes.** pptx: the three rows it breaks today. xlsx: the sheet
  list in `--sheet` and plan `not_found`. All: the plan-side hint.

### D22 help with several topics (F13)

- **Text.** `help` prints the pages of every topic named, or, when any
  is unknown, nothing: one `usage` error per unknown topic, exit 2
  (P9). The exception in the exit code table goes.

### D23 Near names

- **Text.** An error for an unknown operation, field, flag, command or
  help topic has `suggestions`: at most five entries, nearest first,
  ties all shown, each `{"name","usage","caption"}` taken from the
  tables (`{"name":"row.insert","usage":"at, position [count, cells,
  as]","caption":"Inserts rows before or after a row"}`). `hint` is
  one sentence and names the first. In `--help` text and in the SDKs'
  messages they print one per line.
- A list is right, not a guess: usage shows half the wrong names had
  two candidates (`replace`, `insert`, `cells.set`).

### D24 The unsigned additions, final shape

| Addition | Decision |
| --- | --- |
| Fields in pptx text as placeholders | sign |
| docx text boxes in `read` and `find` (`story: "text_box"`) | sign |
| New hazard kinds | sign, renamed by D15 |
| App names as formats (`word`, `excel`, `powerpoint`, `visio`) | sign |
| Positional scope after the file | sign |
| Hint listing slides or pages | sign, widened by D21 |
| `--pretty` for `xml` | sign |
| Examples at the head of help pages | sign |
| pptx `find` | sign, in D8's shape |
| pptx `create` | sign, in D13's shape |
| `--plain` | replaced by `--format text` (D9) |
| vsdx side names, page-qualified glue, `from_side` | sign for pptx and vsdx together (D6) |
| vsdx `site_names` | replaced by the `sites` objects (D6) |
| vsdx bare colour string | superseded by D1 |
| docx colours without `#` | superseded by D1 |
| docx width units `pt`, `percentage` | dropped with `{unit, value}` (D2) |
| docx `row.insert`/`column.insert` `cells` | sign; `count` optional (D10), aliases by D11 |
| docx table CSS in `create` | sign |
| docx `create` `contents` | sign as counts (D13) |
| `help` with several topics | sign with D22 |
| Near names | D23 |

### D25 docx `redline`

The owner's account: `exact` records the revisions the plan itself
states; `auto` chooses nothing, it is the mechanism that compares the
old content with the new and records the difference.

- **Text.** In a tracked plan, `revisions` says how a replacement is
  recorded: `"diff"` (the default): the tool compares the content
  replaced with its replacement and records only what differs, to
  whole words; `"exact"`: the whole of what the operation replaces is
  recorded as deleted and the whole replacement as inserted, as the
  plan wrote it. An operation that replaces content may carry the same
  field, which wins for that operation.
- **Name.** `auto` becomes `diff`: the value should name what is done,
  and "auto" reads as a choice the tool makes, which it is not. The
  field is `revisions`, the contract's word; "redline" appears nowhere
  else in it. The other pick is to keep `redline` as the field, since
  it is the word of the people who ask for this; then still `diff`,
  not `auto`.
- **Place.** A plan setting an operation may override is new: today
  "everything about one operation is inside it". State the rule once
  (a plan setting is the default of the operation field of the same
  name) and use it only here.
- `invalid_plan` with `change_mode: direct`, at the plan and at an
  operation.

### D26 The findings not covered above

- **F1, F2, F15** are parts 3 and 4.
- **F3** `pptx create` is signed with D13; `text.insert` is plain
  contract text; the pointer to `docs/plan.md` goes; the SDKs are
  named as separate surfaces that pass plans, results and errors
  through unchanged and take every flag as an option of the same name.
- **F9** is P10. **F10** is part 1, with D17, D18, D19.
- **F14** the glossary of part 4, section 0; no reference to a Go
  package, a decision letter or an experiment number in the contract.

## 3. What moves out, and the help that takes it

Out of the contract, into `help <op>` (generated, P8): every field
table, range, default and refusal list of §3; the HTML dialects'
element and attribute lists (`help html`); cell value forms (`help
values`); each command's flags and result keys (`help <command>`).

Out of the contract, into the design notes: stored forms (cell names,
part names, formulas, the bytes an operation writes); every "Visio
unconfirmed" and experiment number (the contract keeps one sentence
per format on what has been confirmed in Office); what LibreOffice
draws; rationale; §13.

New shared help topics, the same text in every format, generated from
the shared tables in `cli` so that the program carries its contract:

| Topic | Holds |
| --- | --- |
| `help plans` | the envelope, the rules for every plan, the vocabulary of fields, the verbs |
| `help addresses` | the grammar, the format's address table, aliases, text selection |
| `help values` | colour, lengths, four-sided values, links, enumerations; xlsx adds cell values |
| `help results` | the edit result, `read`'s and `find`'s envelopes, hazards (D15's table), notes |
| `help errors` | codes, exit codes, the errors object, D21's table |
| `help contract` | the principles and the version, and the list of the topics above |

Help pages end with `documentdriver <format> help contract`, not a
file path.

## 4. The contract's outline

0. Status (version, signed through, unsigned list), how to read, a
   glossary: unit, story, part, integrity check, final view, Strict,
   placeholder, alias, hazard, note.
1. Principles: P1 to P10 with their exceptions.
2. Commands: formats and recognition; the grammar; D9's flags; stdout,
   stderr, exit codes; errors (D21, D23).
3. Plans: envelope; rules; verbs; the vocabulary (D4, D10, D12); value
   forms (D1, D2, D3, D5, D17, D20).
4. Addresses: grammar; stable, positional, the file's own numbers
   (P6); aliases (D11); text selection; `ambiguous` (D18).
5. Results: `read`; `find` (D8); the edit result (D7, D14); `create`
   (D13); hazards (D15); notes and parts (D16); dry run, `base`, files.
6. Text as HTML: input policy; placeholders and `delete`; attribute
   rules; links (D17).
7. Documents with defects.
8. docx, 9. pptx, 10. xlsx, 11. vsdx: the same headings in each: what
   the units are; commands and scopes; addresses; what `read` shows;
   operations by noun, one line each; hazards; exceptions to a
   principle; confirmed in Office; not supported.
12. Versioning (P10) and the change log.
13. Not in the contract: the SDKs' own surfaces, MCP, rendering
    fidelity.

Target size: under 900 lines.

## 5. Work list

The Go program is retired as the reference (owner decision), so each
item is built once, in the crates; item 0 is to say so in AGENTS.md and
`docs/switch.md` and to take `make parity` and the Go gates out of the
workflow. Shared decisions first, so a format builds on them once. S, M, L are
rough sizes; "cases" marks items that change the recorded cases widely.

**Shared engine (`cli` and what every format uses)**

1. D21 the error table, D23 `suggestions`, D22 help. M.
2. D9 `--format`, `--limit`/`truncated`, compact output. M, cases
   (pptx output layout).
3. Value decoders: colour (D1), four-sided (D3), `line` (D5), links
   (D17), enumerations (D20). M.
4. D7 and D15: the result builders' keys, hazard shape and kinds, D16
   part names, D14 `unchanged.parts`. M, cases (every edit result).
5. D11 alias suffixes in the shared resolver. S.
6. Part 3's shared help topics, generated. M.
7. D13 one `create` path. S.
8. `sdkgen` after each of the above. S each.

**pptx**

9. D1, D3, D4, D5, D20 in `object.add`/`object.set` and `read`. L,
   cases.
10. D6 sides, addresses, `sites`. M.
11. D7 slide and layout entries; D12 renames; D10 `name`; D18. S,
    cases.
12. D8 `text` on objects; D17 `data-href`. S.

**docx**

13. D12 flat format operations; D2 widths. M, cases.
14. D11 aliases and the cell rule; D10 `count`. M.
15. D8 find; D9 `--format text`, `--limit` on `read`. M.
16. D19 levels from 1. S, cases (every list in `read`).
17. D13 `--html` and plan in `create`; `contents`. M.
18. D15 `defect`; D25. S.

**xlsx**

19. D1 `#`; D20; D17. S, cases (`styles`).
20. D8 find; D15 hazards on `read`; D12 `author`; D10 `sheet.add`
    `to`. M, cases.

**vsdx**

21. D3, D5 (`width`, `insets`); D6 `sites`; D10 `page.add` `to`; D12
    renames. M, cases.
22. D15 `reason` values; D17; D18. M.

**Then**

23. One author rewrites `docs/contract.md` to part 4. L.
24. Skills and both SDKs regenerated; the SDK design notes updated. S.

Order: 1 to 8, then the formats in any order, then 23 and 24. The
recorded cases are recorded again once per format, after its items,
not after each.

## 6. Questions for the owner

Decided by the owner on 2026-12-23 and folded in above: the Go
reference is retired; a pptx object given no name takes the name
PowerPoint would give; `change_mode` defaults to `direct` in docx
`create` only; `redline`'s `auto` is the diff mechanism (D25).

Still open:

1. **Enumerated values (D20).** Shown as snake_case with the OOXML
   token accepted, or shown as OOXML tokens as today? I picked
   snake_case for one vocabulary; the cost is that `read` no longer
   shows the spelling `xml` shows, and item 9 grows.
2. **vsdx links to files (D17).** Drop writing them (my pick), or keep
   them as vsdx's own exception?
3. **D25's names.** `revisions: diff | exact` (my pick), or `redline:
   diff | exact`?

Not decidable without Office, and unchanged by this document: every
"Visio unconfirmed" item; the table of PowerPoint's default object
names (D10) should be taken from PowerPoint-authored files; and that
PowerPoint and Word open the output of the reshaped operations as they
open today's (the written bytes do not change with a field's name, so
the risk is in items 10, 14 and 17 only).

## 7. Signed by the owner (2026-12-23)

The owner approved this target on 2026-12-23 with the answers below.
Where an answer differs from the text above, the answer holds.

- **Direction.** Earlier behaviour is not a constraint; the best form
  going forward is chosen. The Go program is deprecated: changes are made
  in the Rust program only.
- **Q1, enumerated values (D20).** Shown in snake_case; the OOXML token
  is accepted as input.
- **Q2.** The Go reference is retired before this work.
- **Q3, vsdx links to files (D17).** Dropped.
- **Q4, a pptx object added without a name (D10).** It gets the name
  PowerPoint would give it ("Rectangle 5"); this is a stated exception
  to "derive, never decide". It is not stored as "".
- **Q5 and D25, tracked replacements.** The field keeps the name
  `redline`. Its values are `minimal` (the default: old and new text are
  compared by word and only what differs is marked) and `as_authored`
  (the whole old text is marked deleted and the whole new text inserted;
  what a deletion would lose, such as an equation, a field, a drawing, a
  note or a bookmark, stays in place unmarked and splits the text). A
  plan sets it and an operation may override it. With `change_mode`
  `direct` it is refused as `invalid_plan`. `revision_grain`, `word` and
  `exact` are not used.
- **Q6, docx `create` (D13).** `change_mode` may be left out and is then
  `direct`; it is the one place it has a default.
