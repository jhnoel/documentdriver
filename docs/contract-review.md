# Review of the agent contract, read as a whole

Reviewed: `docs/contract.md` at `6114a395` (3,878 lines, 262 KB), the 57
commits to it since `76c79ff`, the help the Rust program prints, the
skills, the SDK surfaces, and `eval/surfaces/usage-errors.md`. Line
numbers are the contract's at that commit. Commands were run on documents
made with `create`; `documentdriver` is `target/release/documentdriver`.
Nothing in the contract was changed.

## Verdict

The rules of the contract are sound and the program follows most of them.
The document is not: it is no longer one contract but four layers of
amendments, and it does not do what its first paragraph says. It claims to
be "the whole of what an agent may rely on" (line 5), yet it never
defines the pptx object operations or what `pptx read` of a slide prints,
while it specifies vsdx down to ShapeSheet cell names. Half of it (§3,
1,918 lines) is per-operation detail that `help <op>` also holds. The
four formats differ in small ways that are accidents of the order they
were built in (colours, connection site numbers, the key an address is
under, whether `count` has a default), and the usage evidence shows agents
tripping on exactly those. The versioning rule has no place for the kind
of change most of the pending commits are.

My recommendation: sign off the pending additions only after findings 4,
5, 6 and 12 are settled, because each of them is cheap to fix now and
breaking to fix later; and restructure the document (outline below)
before the next round of additions, as a wording-only change.

## Findings, ranked

Each finding ends with its class: **wording** (no agent sees a
difference), **additive** (§11 keeps the version), **breaking**.

### 1. The contract does not contain the pptx object surface, or docx's fields, though it says it is the whole

- Where: line 5; §3 lines 339–357; §8 lines 3194–3239 and 3466.
- What: `object.add`, `object.set`, `object.move`, `object.delete`,
  `object.duplicate`, `object.reorder`, `text.replace`, `group.create`,
  `group.ungroup` and `group.fit` are named at line 339 and never given
  fields. `group.fit` appears once in the whole file. The forms of
  `fill`, `line`, a colour (`{"scheme"}`, `{"hex"}`, `mods`), `geom`,
  `adj`, `path`, `custom`, `text`, `locks`, `first`, `elbows` are not in
  the contract. Neither is the result of `pptx read --slide` (`slide`,
  `units`, `size`, `colors`, `fonts`, `objects`, `hazards`), the object
  keys, the pptx HTML grammar, `--detail`, `--ids`, `--region`, or
  `render`'s result. vsdx then says "Object keys are pptx's where pptx
  has them" (line 3466), pointing at a list that does not exist. docx
  has 43 operations and no field table; `docx read` prints
  `projection_version`, `default_style`, `other_styles` and
  `content_type`, none of them in the contract.
- Evidence: `grep -c 'group.fit' docs/contract.md` is 1;
  `documentdriver pptx help ops` lists 29 fields of `object.set`;
  `documentdriver pptx read a.pptx --slide slide1` prints the keys above.
  §3 gives pptx 17 KB, docx 9 KB, xlsx 28 KB and vsdx 57 KB.
- Proposal: decide which document is the reference for fields, and say
  so in line 5. I recommend: the contract holds the shared rules and
  each format's concepts; the fields, ranges and refusals of an operation
  are `help <op>`, generated from the op table, and are part of the
  contract by reference ("what `help` of contract version 1 prints is
  contract"). Then delete the per-op field tables from §3 rather than
  add the missing ones. Cost: about two days of cutting and moving.
  **Wording.**

### 2. One place per rule: §3 has become the place for everything

- Where: §3 is lines 253–2170, 49% of the file.
- What: rules sit under headings that have nothing to do with them.
  docx revision semantics (what `all` covers, `cellMerge`, numbering,
  duplicate ids) are one 60-line bullet under "Field names" (lines
  2097–2156). A status note on `text.insert` and the description of
  `help ops` sit under "Core properties" (lines 2045–2058). xlsx apply
  rules are in §4 Results (line 2377), xlsx read rules are in §8 twice
  (bullets at 3306–3420, then "xlsx read and find details" at 3615, in a
  different style with "Rationale:" and "**new**" marks and "A1 has no
  `opaque` key (A2)"). The margins rule of `section.set_margins` is in
  §8 Reading (line 3285). The characters-XML-cannot-store rule is stated
  three times (lines 287–317, 372–374, 2016–2018).
- Evidence: the lines cited. "both tools" still stands in 9 lines, and
  the plan table's column is "Tool" with value "both" (line 262) in a
  document of four formats.
- Proposal: the outline at the end. **Wording.** Cost: with finding 1,
  three to four days; it should be done by one author in one pass, with
  a script that checks every sentence of the old file landed somewhere
  or was deliberately cut.

### 3. Status in the document is out of date in both directions

- Where: lines 10, 37–38, 2045, 2488, 3845.
- What and evidence:
  - "`docs/plan.md` says what is implemented" (line 10). `docs/plan.md`
    now opens "This plan records how the Go program was made".
  - `pptx create` is "(proposed, to be accepted by the owner)" (line
    2488) and is missing from the command list (lines 37–38), but it is
    built, `documentdriver --help` lists it, `pptx --help` teaches it
    with an example, and the pptx skill ships it.
  - "`text.insert` is new … it needs its own laws and a Word check
    before it ships" (line 2045); it is in `docx help ops`.
  - §12 says "MCP, WASM and language bindings. Agents run the program"
    are not in the contract, while §1 line 26 makes a promise about "the
    SDKs" and line 72 about the wheel.
  - "(new)" and "**new**" mark eleven items in lines 3620–3635; new
    since when is not said.
- Proposal: one status line at the top ("signed off by the owner
  through commit X on date Y"), one list of unsigned sections kept
  there, and no status words in the body. Say in §12 that the SDKs are
  separate surfaces with their own design documents and that the
  contract binds what they pass through (plans, results, errors).
  **Wording**, except that `pptx create` needs the owner's decision
  before it can be called signed.

### 4. A colour has four forms

- Where: lines 695–698 (docx), 781 (xlsx), 1182 and 1475 (vsdx);
  pptx's form is only in help.
- What: docx `"#RRGGBB"` (and, pending, six digits in either case with
  or without `#`); xlsx `"RRGGBB"`, `#` refused; pptx an object,
  `{"hex":"#FF0000"}` or `{"scheme":"accent1"}`, a bare string refused;
  vsdx the object or (pending) the bare string. docx `marker_color` is
  shown without `#` inside a format that shows `#` elsewhere.
- Evidence:
  `{"op":"range.format","at":"Sheet1!A1","fill":"#ff0000"}` gives
  `invalid_operation`, "fill must be six hex digits, RRGGBB";
  `{"op":"object.set","at":"slide1/s4","fill":"#FF0000"}` on pptx gives
  `invalid_plan`, `want "none" or a colour`; the same on vsdx is
  accepted. `usage-errors.md` records agents sending pptx
  `line.color: "#000000"`.
- Justified by the format? Only pptx's object, because a pptx colour
  can be a theme reference with modifiers. The rest is history.
- Proposal: one rule in the shared part: wherever a plain RGB colour is
  taken, `"#RRGGBB"`, in either case, with or without `#`, is accepted
  (it can mean one thing), also where an object is the full form;
  `read` keeps showing what it shows today. **Additive** for pptx and
  xlsx input. Making xlsx `read` show `#` would be **breaking**; leave
  it and record it as a known difference.

### 5. A connection site number means a different side in pptx and vsdx

- Where: lines 2580 and 2601 (addresses), 1200–1213 (vsdx glue), and
  pptx help ("A rectangle's glue sites are 0 top, 1 left, 2 bottom, 3
  right").
- What: pptx sites count from 0 and run anticlockwise; vsdx points
  count from 1 and run clockwise. `s4:3` is the right side in pptx and
  the bottom in vsdx. The pending vsdx additions give vsdx side names
  (`s12:top`), `from_side`, `site_names` and take the page-qualified
  form; pptx has none of them, so the pending work widened the gap.
- Evidence: `"from_glue":"s4:right"` on pptx: `invalid_operation`,
  `"right" is not xsd:unsignedInt (want an integer from 0 to
  4294967295): a value outside what its type allows is kept only where
  the object already holds it`. `"from_glue":"slide1/s4:2"` on pptx is
  refused; `"from_glue":"page0/s1:3"` on vsdx is accepted, although
  line 2617 still says of pptx that the slide-qualified form is
  malformed. `usage-errors.md`: "pptx, vsdx glue as a full address" in
  6 trials, for both formats.
- Justified? The numbers are, since each is the file's own index. The
  rest is not.
- Proposal: give pptx the same four input forms and the same read keys
  (`from_side`, `to_side`, `site_names`) before signing the vsdx ones,
  and state in §6 that a site number is the file's and that a side name
  is the portable form. **Additive.** Cost: a pptx change of the size of
  the vsdx one, in both programs.

### 6. The address of a thing is under five different keys in results

- Where: §4 line 2199 ("under `read`'s key for its address, `id`"),
  §8 lines 3194, 3307, 3422, 3443, 3620.
- What: `id` (objects, vsdx pages, xlsx sheets, docx find matches,
  hazards), `at` (notes, pptx and vsdx find matches, xlsx styles,
  hyperlinks, validations), `cell` (xlsx find matches), `slide` and
  `layout` (pptx summary), `connector` (vsdx connections).
- Evidence: `docx find` prints `{"id":"1DDDC7D0","index":2,"text":…}`;
  `pptx find` `{"at":"slide1/s4","text":…}`; `xlsx find`
  `{"cell":"Sheet1!A1","value":…}`; `pptx read` slide entries have
  `slide`, vsdx page entries `id`.
- Proposal: state the rule the output mostly follows already: `id` is
  the address of the entry itself, `at` is the address an entry points
  to. Then add the missing keys beside the old ones: `at` on docx and
  xlsx find matches, `id` on pptx slide and layout entries.
  **Additive.** Removing `cell` and `slide` would be breaking; do not.

### 7. `find` is four commands with one name

- Where: §1 line 33; §8 lines 3258–3276, 3421–3441, 3589–3594, 3620–3624.
- What: flags differ (`--limit` in pptx, xlsx and vsdx but not docx;
  `--view` with unrelated values in docx and xlsx; `--plain`, pending,
  in docx only), results differ (finding 6; `truncated` in three;
  `not_replaceable` in pptx only; `selectable_text` in docx only), and
  what a match is differs (a paragraph, a shape, a cell). There is no
  shared description of `find` at all; each format's is a bullet in §8.
- Evidence: `documentdriver docx find a.docx e --limit 1` is `usage`,
  "unknown flag --limit"; `documentdriver xlsx find a.xlsx x --plain` is
  `usage`.
- Proposal: one `find` section: the query, `--ignore-case`, `--limit`
  and `truncated` shared by all four; a match is `{at, text}` plus the
  format's extras; "can `text.replace` take this match as it is" said
  the same way in each (pptx's `not_replaceable` is the best form; docx
  could say it for a ruby or a field). **Additive**: `--limit` in docx,
  the keys of finding 6.

### 8. The same mistake gets different codes and exit codes

- Where: §2 table (line 226), lines 147–150, 241–251.
- What and evidence:
  - A missing required field is `invalid_plan` by the table. docx and
    xlsx follow it (`missing field "count"`, `missing field "author"`,
    each with a `span`). pptx answers `invalid_operation` without a
    span: `group.create` without `name` gives `"code":
    "invalid_operation","path":"ops[0].name","message":"missing field:
    name …"`.
  - `documentdriver pptx read a.pptx --slide 1` is `not_found`, exit 1;
    `documentdriver vsdx read a.vsdx --page 0` is `usage`, exit 2. The
    contract gives the rule for vsdx only (line 147).
  - `xlsx read a.xlsx --sheet Nope` is `not_found` with no hint; pptx
    and vsdx list what the file has (pending addition).
  - The pptx glue message above shows `xsd:unsignedInt`, against line
    246 ("with no internal form of the tool").
- Proposal: fix the three pptx behaviours to match the table (a
  malformed `--slide` is `usage`); list sheets in the xlsx hint. These
  are corrections toward the signed text, but they change a code an
  agent may switch on, so record them as fixes under the rule of
  finding 9. **Behaviour fix.**

### 9. The versioning rule does not cover most of what was changed, and nothing records sign-off

- Where: §11, lines 3832–3841 (three bullets).
- What: the rule knows "additive" and "removing or renaming … or
  changing what a valid plan does". The pending set holds at least five
  changes of what a valid plan does, all sensible fixes: a pptx text
  edit now leaves the fallback picture and reports `stale-picture`
  where the signed text said the fallback was rewritten; a line feed in
  pptx `html` is now a space; vsdx `object.delete` and `page.delete`
  now remove comments, data links and parts; `page.rename` now rewrites
  references; `group.ungroup` refuses a group with a comment. By the
  letter of §11 each raises the version. The rule is also silent on new
  refusals, loosened input (colours, `pt` for `points`), new values of
  an output enumeration (`story: "text_box"`, a new `kind` of revision),
  changed defaults and raised limits (line 2404 decides one case ad hoc:
  "raising the cap later is not breaking"). §9's list of exceptions to
  "unchanged byte for byte" grew from three to four (UTF-16) in the
  pending set, which is a change to a promise, not to an operation.
- Evidence: `git diff 76c79ff..HEAD -- docs/contract.md`, removed lines.
- Proposal: extend §11 with four classes and their rule: additive;
  loosening (an input that was refused is accepted: allowed when it can
  mean one thing); fix (the old behaviour broke a promise of §9 or
  contradicted this page: allowed at the same version, listed in a
  change log with the date); breaking. Add that an agent must accept
  unknown values of an output enumeration, as it must unknown keys
  (line 2373). Keep a short change log (in the contract or beside it)
  with the class and the sign-off of each entry. **Wording.**

### 10. The principles are scattered, one is unwritten, and a few details break them

- Where: lines 21, 164, 279–286, 2371–2375, 2735–2749, 3644–3683, 3689.
- What: the four outcomes are split between §3's rule list and §9;
  "derive, never decide" is the last bullet of §9; "accepted only when
  it can mean one thing" is applied everywhere (`usage-errors.md` has a
  "meanings" column for it) and written nowhere.
- Details that break a principle:
  - Nothing is guessed, but vsdx `object.add` `master` by name takes
    "the first in stored order" when several share the name (line 1181).
    pptx refuses the same case for a layout (line 491).
  - "matched exactly as spelled, as every enumerated value is … (`pt`
    and `percentage` are taken as `points` and `percent`)", in one
    sentence (lines 687–691).
  - "`read` never writes markup that `apply` refuses" and §10's "a value
    … is kept when sent back", but an xlsx hyperlink `url` or a vsdx
    `address` with a refused scheme is shown by `read` and refused on
    the way back, "even when it is what `read` shows" (lines 829–834,
    1753–1756). docx solved the same case differently and keeps the
    round trip (`href="#" data-href`, line 3137). Three formats, three
    treatments of an unsafe link, and no shared rule.
  - "The same name means the same thing in both tools: `data-level` …
    docx counts from 0 … and pptx from 1" (line 2882).
  - Core properties: "the tool never writes them, not even on save"
    (line 2028), but `vsdx create` and `pptx create` write `created` and
    `modified` (`documentdriver read a.vsdx` shows both). Probably right
    for a new file; it should be said.
  - xlsx: "A copy does not carry its source's defects" (line 1112) reads
    as a promise and describes a refusal.
- Proposal: a short opening section of numbered principles, each with
  its stated exceptions, so that a detail can cite one and a reviewer
  can test one. Refuse an ambiguous master name (a new refusal for a
  plan that was a guess: a fix by finding 9). State the unsafe-link
  rule once. **Wording**, one small **behaviour fix**.

### 11. Hazards and notes have no one definition

- Where: lines 2201, 2316–2367, 2469–2472, 3459.
- What: hazard kinds are kebab-case names in pptx, xlsx and vsdx, but
  for docx (and for gate findings in xlsx) `kind` is the class of a
  check: `schema`, `xml`, `integrity`, `package`. `stale-values` has
  `id` `"workbook"` in xlsx and `"document"` in vsdx. The contract says
  hazards are in the edit result, yet a pptx slide read and a vsdx page
  read print `hazards` too (pptx's is undocumented), docx and xlsx reads
  do not, and xlsx and vsdx reads have `values_stale` for the one hazard
  that matters there. vsdx puts parseable sentences in free text
  (`"<address> begin|end left stale (stale-connector: <reason>)"`, line
  1262) and lists nine reasons an agent would have to match as strings.
  Part names in notes have a leading slash in pptx and none elsewhere
  (admitted at line 3250); `parts` has one everywhere in the program,
  but line 2413 lists xlsx parts without it and line 2301 writes
  `/[content_types].xml`.
- Proposal: one table of hazard kinds: kind, formats, reported by
  (`read`, `apply`), what `id` is, whether `detail` is for a reader
  only. Say that `detail` and note reasons are prose and may change, and
  move anything an agent should act on into a key. **Wording**; a
  `reason` key for `stale-connector` would be **additive**.

### 12. Shared field names that are not shared

- Where: "Shared field vocabulary, same meaning in every op of both
  tools" (line 2075), against the op tables.
- What: listed in the table below (rows 9 to 17). The ones that cost
  agents calls: `count` is required in docx and defaults to 1 in pptx
  and xlsx; `name` is required by pptx `object.add` and `group.create`
  and optional in vsdx, though line 1172 says vsdx groups have "pptx's
  names and fields"; where a new thing goes is `to` + `position` in
  pptx `slide.add` and xlsx `sheet.duplicate` but `at` + `position` in
  vsdx `page.add`; `text` is "plain text of a new thing" in the
  vocabulary, an object of body properties in pptx `object.set`, and
  plain text of a shape in vsdx `read`, where the body properties are
  `text_block`.
- Evidence: `documentdriver docx help ops` ("row.insert at, position,
  count"), `pptx help ops` ("group.create at, name [as]"), `vsdx help
  ops` ("group.create at [as, name]", "page.add name [as, at,
  position, …]").
- Proposal: `count` defaults to 1 in docx; vsdx `page.add` also takes
  `to`; pptx `name` defaults to `""` as its own message allows ("give
  one, \"\" allowed"). All **additive**. The `text` clash cannot be
  mended without a rename; record it in the vocabulary table.

### 13. The pending additions, read as a set

Fit as they are: fields as placeholders in pptx (the equation rule,
reused); docx text boxes in `read` and `find`; the new hazard kinds;
near names in hints; several help topics; an example at the top of each
help page; app names as formats; the list of slides or pages in a
`not_found` hint; `--pretty` for `xml`; `find` for pptx.

Reshape before sign-off:

- `--plain` (docx only). pptx and vsdx already choose a non-JSON output
  with `--format json|svg`. `--format text` would be the same switch,
  and could later mean something in xlsx (tab-separated cells).
  **Wording of a flag not yet signed.**
- `site_names: ["1 top", "2 right", "3"]` (line 3472) is a string an
  agent must split, and not a form a plan takes, against line 2374.
  Prefer the glue forms themselves or `{"n":1,"side":"top"}`.
- vsdx side names and the page-qualified glue: sign together with the
  pptx equivalents (finding 5).
- docx colours without `#`: sign together with the shared colour rule
  (finding 4).
- docx `row.insert` `cells`: `count` is required and must then be 1
  (line 750). With finding 12 it simply defaults.
- Aliases of inserted cells are `$r_r1c2` (line 752) while the same
  result also lists `r/row:1` (line 2198), and line 2620 says `$t/row:1`
  is malformed in docx. `$r_r1c2` is spelled with characters the alias
  grammar allows, so a plan's own alias `r_r1c2` can collide with it.
  pptx and vsdx use the path form (`$name/row:2/cell:1`). Choose the
  path form for docx too, before the underscore form is signed.
- docx `create` `contents`: `paragraphs` and `figures` are counts,
  `tables` a list; "figures" is "pictures" in the sentence that defines
  it and `assets` in `read --kind`. One word, one shape.
- `help` with several topics, one unknown: stdout has pages and the
  exit is 2 (line 59). It is the only case where a failed command
  prints a result; the §2 table needed a footnote for it. Consider
  printing nothing when any topic is unknown, as a plan applies wholly
  or not at all.
- `docs/vsdx-design.md` §26.1 (not yet in the contract): "the program
  picks the side" for whole-shape glue. That is a decision, not a
  derivation; if it is built, `read` must show the point chosen and the
  result should say it was chosen.

Contradict older text: the sentence "there is no second detector" for
docx hazards was removed to admit `lost-direction` and `text-box-copy`;
§9's "three exceptions" became four; `data-level` (finding 10); line
2617 on pptx glue now disagrees with vsdx.

### 14. Things an agent must guess, and terms used before they are defined

- "unit" (line 2199) is the central word of `changed` and is never
  defined. "story" (line 643), "the gate" (line 1114, never defined;
  §10 calls it "the integrity check"), "Strict" (line 517, explained
  at 3816) and "projection version 6" (line 3277) are used cold.
- Internal references an agent cannot follow: "(A2)" (line 3626),
  "decision f of `docs/vsdx-design.md`" (line 1942), VE1 to VE26, "the
  doc comments of the types in `internal/xlsx/ops` … are the precise
  rules" (lines 2379, 3617), which makes Go comments normative.
- Rules that need OOXML to read: `a:ST_Coordinate` (line 367),
  `p:sldIdLst` (488), `cNvPr` (2579), `w:gridBefore` (2661),
  `LayerMember` (1777). Most can say the effect and leave the name to
  the design notes.
- Two readings: whether a no-op with `-o` writes the file. §5 line 2556
  says no for "**pptx, vsdx**"; docx and xlsx behave the same
  (`documentdriver xlsx apply a.xlsx -o noop.xlsx -` with an identity
  `cell.set` writes no file), so the marker is wrong, and a reader
  concludes docx copies. Whether default output is compact: line 178
  says so, pptx prints one key per line. Whether `xlsx` sheet entries
  have `opaque`: line 3307 says yes, line 3626 no, the program no.
- Proposal: a glossary of about fifteen terms; cut or translate the
  internal references. **Wording.**

### 15. Size and the path from overview to detail

- What works: `documentdriver --help` → `<format> --help` (the skill is
  the same text, checked for docx) → `help ops` → `help <op>`, `help
  html`, `help values`, all generated. The SDKs' `help()` gives the same
  pages. This hierarchy is good and should be the model.
- What does not: the contract is outside it. Every help page ends "The
  contract is docs/contract.md", a path an agent holding only the
  program cannot open, and the shared rules (error codes, exit codes,
  result fields, hazards, address forms, the plan envelope) exist only
  there. There is no `help errors`, `help results` or `help addresses`.
  And the contract is 65,000 tokens, of which an agent author needs
  perhaps a fifth: 26 lines say "Visio unconfirmed", 17 report what
  LibreOffice draws, 12 give a "Rationale", and long passages give the
  stored form (cell names, part names, formulas) of what an operation
  writes. Those are evidence and design, valuable, and in the wrong
  file. Refusal lists exist twice: in the contract and as the
  "`refuses:` list of `help <op>`", which line 2002 calls "the closed
  list".
- Proposal: three layers. The contract: principles, shared rules,
  each format's model, under 800 lines. Help: every field, range and
  refusal, generated; plus generated shared topics (`help contract` or
  `errors`, `results`, `addresses`) so the program carries its own
  contract. Design notes: stored forms, confirmations, rationale.
  **Additive** (new help topics); the rest **wording**.

## Inconsistencies across the formats

"History" means I found no reason in the format; "format" means the
difference follows from the file format and should stay, documented.

| # | Idea | docx | pptx | xlsx | vsdx | Cause |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | RGB colour in a plan | `"#RRGGBB"`, loose | `{"hex":"#…"}` only | `"RRGGBB"`, `#` refused | `{"hex"}` or `"#…"` | history (pptx object: format) |
| 2 | Connection site | – | `s12:3`, from 0 | – | `s12:3` from 1, `s12:top`, `page0/s12:3` | numbers: format; forms: history |
| 3 | Key of an address in a listing | `id` | `slide`, `layout`, `id` | `id`, `cell`, `at` | `id` | history |
| 4 | Find match | `{id, index, text}` | `{at, text}` | `{cell, value}` | `{at, text}` | history |
| 5 | Find `--limit`, `truncated` | no | yes | yes | yes | history |
| 6 | Bad `--slide`/`--page`/`--sheet` value | – | `not_found`, exit 1, hint | `not_found`, no hint | `usage`, exit 2, hint | history |
| 7 | Missing required field | `invalid_plan` | `invalid_operation` | `invalid_plan` | not tested | history |
| 8 | Lengths | points, multiples of 0.05; `{unit, value}` widths | points or `units: emu` | points (rows), character widths (columns) | points or `units: in` | format |
| 9 | `count` of rows or columns | required, 1–100 | default 1, 1–1000 | default 1, to 1,048,576 | – | default: history; limits: tool's |
| 10 | Rows to delete | `at` + `count` | `at` + `count` | `at` is the run `5:7` | – | format (A1 has ranges) |
| 11 | Where a new thing goes | `at` + `position` | `to` + `position` | `to` + `position` | `at` + `position` | history |
| 12 | `name` of a new object or group | – | required | – | optional | history |
| 13 | `text` | comment text | body properties object | comment text | plain text in `read`; `text_block` for properties | history |
| 14 | Text insets | – | `text.insets` | – | `text_block.margins` | history (same order, said at 1617) |
| 15 | Line ends | – | `line.head`, `line.tail`, a name | – | `line.begin`, `line.end`, `{arrow, size}` | format names (said at 2163); shape: history |
| 16 | Comment author | plan `author` | – | op `author` | – | format (tracked changes share it) |
| 17 | `cell.merge` | `at` + `row_span`, `column_span` | – | `at` a range | – | format |
| 18 | Format operations | `table/row/cell.format` take `format: {…}`; `paragraph/text.format` flat | in `object.set` | flat | in `object.set` | history |
| 19 | Table address | `table:1`, positional | the object `slide3/s17` | `table:Sales`, by name | – | format (said at 2672) |
| 20 | Change tracking | `change_mode` required | – | – | – | format |
| 21 | `create` input | HTML | plan, flags | plan | plan | format; pptx unsigned |
| 22 | `create` result | `contents`, no `parts` | `parts`, `units` | no `parts` | `parts` | history |
| 23 | `changed` entry | `{id, html}` | object or slide as read | `{id, cells}`, `{id, formulas_adjusted}` | object as read | format |
| 24 | `unchanged` counts | yes | no | no | no | history |
| 25 | `read` detail | `--kind` (6), `--view` (3) | `--detail sites\|full` | `--kind` (5), `--view` (3, other meaning), `--detail styles` | `--detail sites\|full` | mostly format; `--view` clash: history |
| 26 | Non-JSON read | `--plain` | `--format svg` | – | `--format svg` | history |
| 27 | Output bound | none | none | `--limit`, 64 MiB | none on `read` | history (said at 3642) |
| 28 | Hazards on `read` | no | `hazards` | `values_stale` | `hazards`, `values_stale` | history |
| 29 | Hazard `kind` | check class | name | name and check class | name | history |
| 30 | `stale-values` `id` | – | – | `"workbook"` | `"document"` | history |
| 31 | Part names in notes | no slash | leading slash | no slash | no slash | history (said at 3250) |
| 32 | Unsafe link on round trip | kept through `data-href` | not stated | refused | refused | history |
| 33 | Same-name ambiguity | – | layout: refused | names unique | master: first wins | history |
| 34 | `data-level` | from 0 | from 1 | – | refused | format, but called "the same" |
| 35 | Default JSON layout | compact | one key per line | compact | compact | history |
| 36 | Positional address numbers | 1-based | 1-based rows; `slide3` is a name | A1 | `page0` is an id, from 0 | format; say so beside the table |

## A restructured contract (outline only)

0. **Status and how to read.** Version; signed through which commit;
   unsigned sections; what "the contract" includes (this page and the
   generated help it names); glossary.
1. **Principles.** Numbered, each with its exceptions: the four
   outcomes; derive, never decide; defects never block unrelated work;
   an input form is accepted only when it can mean one thing; `read`'s
   forms are `apply`'s forms; help is generated from the tables.
2. **The command line.** Formats and recognition; the command grammar;
   flags shared by all; stdout, stderr, exit codes; the errors object,
   the code table, paths, how many errors.
3. **Plans.** The envelope; rules for every plan; the operation naming
   rule and verbs; the shared field vocabulary; shared value forms
   (colour, length and units, boolean, enumerations, text and the
   characters XML cannot store, links and their allowed schemes).
4. **Addresses.** Grammar; stable and positional; aliases (one form for
   all formats); text selection and anchors.
5. **Results.** `read` (the envelope, `notes`, narrowing, bounds);
   `find` (one shape); the edit result field by field; `create`;
   hazards (one table); `dry-run`, `base`, files and paths.
6. **Text as HTML.** Input policy; placeholders and `delete`; attribute
   conventions. Each dialect's elements are `help html`.
7. **Documents with defects.** As §10 today, with the per-format
   paragraphs moved to the format chapters.
8. **Format chapters**, one each, same headings in the same order:
   what the format's units of work are; its commands and flags; its
   addresses; its `read` shapes; its operations by noun, one line each
   with what is special (fields are `help <op>`); its hazards; its
   exceptions to a principle; what is not supported.
9. **Versioning and change log.** The four classes of change; the log.
10. **Not in the contract.** SDKs, MCP, rendering fidelity.

Moved out: stored forms and "unconfirmed" labels to the design notes
(the contract keeps one sentence per format on what has and has not
been confirmed in Office); rationale to the drafts; §13 to
`docs/rust-port.md`.

## Summary by class

- **Wording only:** findings 1, 2, 3, 9, 10 (but one item), 11, 14, the
  restructure; the corrections of lines 10, 41, 262, 273, 322, 1172, 2167 ("unless the plan sets `units` (pptx)":
  vsdx too), 2301, 2413, 2556, 2617, 3307.
- **Additive:** a bare colour string in pptx and `#` in xlsx (4); side
  names, page-qualified glue and `from_side` in pptx (5); `at` on find
  matches and `id` on slide entries (6); `--limit` for docx find (7);
  default `count` in docx, `to` in vsdx `page.add`, default `name` in
  pptx (12); shared help topics (15).
- **Behaviour fixes toward the signed text** (need the rule of finding
  9): pptx missing field as `invalid_plan`; a malformed `--slide` as
  `usage`; the pptx glue message; an ambiguous vsdx master name
  refused.
- **Breaking, not recommended now:** xlsx colours shown with `#`;
  removing `cell`, `slide`, `layout` as address keys; renaming pptx
  `text`; one base for site numbers.
- **Unsigned, reshape first:** `--plain`; `site_names`; docx cell
  aliases; `create` `contents`; several help topics with one unknown.

## What I did not review

- The Go reference program: every command above ran on the Rust
  program only, and `make parity` was not run.
- Whether tests hold each promise. I did not map contract sentences to
  tests; where I say the program differs, I ran it, and where I do not,
  I did not check.
- Office behaviour: no Office application was opened, and no rendering
  through LibreOffice was run.
- docx in depth: tracked-change semantics, notes, sections, the HTML
  dialect against `help html`, `diff` and `validate` were read, not
  exercised. Only a document made by `docx create` was used.
- xlsx structural operations, validations, conditional formats, tables
  and `--recalc` were read, not exercised.
- vsdx beyond a created drawing: masters, themes, layers, pictures.
- The SDKs beyond their public method lists and the JavaScript README;
  the generated type files and both SDK design documents were skimmed.
- `docs/design.md` (5,960 lines) and `docs/vsdx-design.md` were
  consulted for specific points (§26, the decision list), not read
  through; `docs/xlsx-contract-draft.md` and
  `docs/vsdx-contract-draft.md` only for their status.
- The `help <op>` pages: the four `help ops` lists and each format's
  command pages were read, but only a few of some 130 operation pages,
  so finding 1's proposal (help as the reference for fields) rests on
  their being complete, which I did not check.
- Corpus files and files with defects: §10 was read, not tested.
