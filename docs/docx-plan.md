# docx plan reference

<!-- Repeats the operation table of crates/docx_ops: change both together. -->

A docx plan is a JSON object in the grammar of the agent contract (`docs/contract.md`): `base` (the
`sha256:` hash of the document it was written against), `author`, `change_mode` (`track` or `direct`),
optional `redline` (how a tracked replacement is marked: `auto`, the default, or `exact`),
optional `styles` (direct only, an array of new styles with `id`, `css`, optional `type` and `based_on`),
and `ops`, the operations in order. `docs/docx-plan.schema.json` is its JSON Schema. Plans are JSON
only. The operation names and fields are the contract's.

A rejected plan gets every fault found without the document, each with a `path`: `invalid_json`
(syntax, with the position), `invalid_plan` (an unknown, missing or mistyped field or a malformed
value) or `invalid_operation` (an operation that breaks a rule below, or a malformed address).

Lengths are points in multiples of 0.05 (stored as twentieths of a point), 0 to 1584; indents
are -1584 to 1584. Paragraph addresses are eight uppercase
hexadecimal digits or `$alias`; the other addresses are as `docs/contract.md`, section 6, gives them.

## Operations

| Operation | Change mode | Rules |
| --- | --- | --- |
| [`text.replace`](#textreplace) | Exact | 3 |
| [`text.revise`](#textrevise) | Exact | 7 |
| [`text.insert`](#textinsert) | Exact | 5 |
| [`text.format`](#textformat) | Exact | 7 |
| [`paragraph.insert`](#paragraphinsert) | Exact | 2 |
| [`paragraph.replace`](#paragraphreplace) | Exact | 1 |
| [`paragraph.delete`](#paragraphdelete) | Exact | 1 |
| [`paragraph.format`](#paragraphformat) | Exact | 8 |
| [`list.set`](#listset) | Exact | 6 |
| [`equation.replace`](#equationreplace) | Exact | 2 |
| [`equation.delete`](#equationdelete) | Exact | 1 |
| [`table.insert`](#tableinsert) | Exact | 4 |
| [`table.delete`](#tabledelete) | Exact | 1 |
| [`table.format`](#tableformat) | Exact | 33 |
| [`row.insert`](#rowinsert) | Exact | 4 |
| [`row.delete`](#rowdelete) | Exact | 2 |
| [`row.format`](#rowformat) | Exact | 5 |
| [`column.insert`](#columninsert) | DirectOnly | 4 |
| [`column.delete`](#columndelete) | DirectOnly | 2 |
| [`cell.merge`](#cellmerge) | DirectOnly | 2 |
| [`cell.split`](#cellsplit) | DirectOnly | 1 |
| [`cell.format`](#cellformat) | Exact | 29 |
| [`section.set_margins`](#sectionset_margins) | Exact | 3 |
| [`section.set_layout`](#sectionset_layout) | Exact | 16 |
| [`section.set_boundary`](#sectionset_boundary) | DirectOnly | 2 |
| [`section.set_first_page`](#sectionset_first_page) | Exact | 1 |
| [`document.set_even_odd_headers`](#documentset_even_odd_headers) | DirectOnly | 0 |
| [`document.set_properties`](#documentset_properties) | Untracked | 1 |
| [`header.set`](#headerset) | KeepsAdditions | 2 |
| [`header.delete`](#headerdelete) | EmptiesStory | 1 |
| [`footer.set`](#footerset) | ComplexField | 2 |
| [`footer.delete`](#footerdelete) | EmptiesStory | 1 |
| [`comment.add`](#commentadd) | Untracked | 3 |
| [`comment.reply`](#commentreply) | Untracked | 2 |
| [`comment.set_status`](#commentset_status) | Untracked | 1 |
| [`comment.delete`](#commentdelete) | Untracked | 1 |
| [`bookmark.add`](#bookmarkadd) | Untracked | 4 |
| [`bookmark.rename`](#bookmarkrename) | Untracked | 2 |
| [`bookmark.move`](#bookmarkmove) | Untracked | 4 |
| [`bookmark.delete`](#bookmarkdelete) | Untracked | 1 |
| [`revision.accept`](#revisionaccept) | Untracked | 4 |
| [`revision.reject`](#revisionreject) | Untracked | 4 |
| [`revision.convert_to_formatting`](#revisionconvert_to_formatting) | Untracked | 4 |

Change-mode classes: Exact records revisions only (accept-all
gives the direct result, reject-all the input); KeepsAdditions keeps an empty new header on
reject-all; EmptiesStory leaves an empty story on accept-all; ComplexField writes simple fields as
complex field runs; DirectOnly is refused in track mode; Untracked applies directly in both modes.

### text.replace

Tracked: w:del / w:ins (the author's own pending insertion is edited in place). Direct: replaced, no revision. The new text takes the formatting of the first selected character and, when that character is in a link, goes into the link; a link left without content is removed, in both modes (its relationship stays).

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphAddress | yes |  |  |
| `select` | string | yes |  |  |
| `with` | string Plain text: a tab is \t, a line break \n. An equation or other object in the selection (U+FFFC in select) must stay U+FFFC in `with`; one cannot be made or removed here. | yes |  |  |
| `occurrence` | Whole | no |  |  |
| `all` | boolean Replace every match of `select` in the paragraph. Not with `occurrence`. | no (default `false`) |  |  |
| `redline` | Redline How a tracked replacement is marked: auto marks the words that differ, exact strikes the whole old text and inserts the whole new text. Default: the plan's redline, auto without one. | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | select must be non-empty | `select` |
| 2 | occurrence must be positive | `occurrence` |
| 3 | occurrence and all exclude each other | `all` |

### text.revise

Several exact replacements inside one bounded scope: the paragraph `at`, the unique `within` span (in `at`, or anywhere in the body with `all`), or the whole body (`all: true`). Every edit resolves against the scope as it stands when this operation starts. Tracked: w:del / w:ins per edit. Direct: replaced, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphAddress | no |  |  |
| `all` | boolean The whole body, in place of at. | no (default `false`) |  |  |
| `within` | string | no |  |  |
| `occurrence` | Whole | no |  |  |
| `edits` | list of TextEdit | yes |  |  |
| `redline` | Redline How a tracked replacement is marked: auto marks the words that differ, exact strikes the whole old text and inserts the whole new text. Default: the plan's redline, auto without one. | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | give at (a paragraph) or all: true (the whole body) | (the operation) |
| 2 | at and all exclude each other | `all` |
| 3 | within must be non-empty when given | `within` |
| 4 | occurrence must be positive | `occurrence` |
| 5 | occurrence picks a within match; it requires within | `occurrence` |
| 6 | edits must list at least one replacement | `edits` |
| 7 | each edits[N] has a non-empty select, an occurrence of at least 1 when given, and not both all and occurrence | by value, e.g. `edits[1]` |

### text.insert

Insert `with` (or `html`: text and new footnotes and endnotes) at an insertion point: just before or after the selected text, or at the start (`before`) or end (`after`) of the paragraph when `select` is omitted. Tracked: w:ins. Direct: inserted, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphAddress | yes |  |  |
| `select` | string Insert just before or after this text; omitted, at the start (`before`) or end (`after`) of the paragraph. | no |  |  |
| `occurrence` | Whole | no |  |  |
| `position` | InsertPosition | yes |  |  |
| `with` | string Plain text: a tab is \t, a line break \n; no U+FFFC. One of with and html. | no |  |  |
| `html` | string Instead of with: inline HTML of text, &lt;footnote> and &lt;endnote> elements (a &lt;br> is a line break). Each &lt;footnote> or &lt;endnote>, whose content is the note's inline content, is a new note with its reference there. Text takes the run properties with's would. | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | text.insert takes with (plain text) or html (text, &lt;footnote> and &lt;endnote>) | `with` |
| 2 | with and html exclude each other; choose one | `html` |
| 3 | select must be non-empty; omit it to insert at the start or end of the paragraph | `select` |
| 4 | occurrence must be positive | `occurrence` |
| 5 | occurrence requires select | `occurrence` |

### text.format

Tracked: w:rPrChange. Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphAddress | yes |  |  |
| `select` | string | yes |  |  |
| `occurrence` | Whole | no |  |  |
| `style` | string Declared character style id. | no |  |  |
| `bold` | boolean | no |  |  |
| `italic` | boolean | no |  |  |
| `underline` | boolean | no |  |  |
| `strike` | boolean | no |  |  |
| `superscript` | boolean | no |  |  |
| `subscript` | boolean | no |  |  |
| `color` | string | no |  |  |
| `highlight` | HighlightColor | no |  |  |
| `font_size` | Points | no |  |  |
| `clear` | list of string | no (default `[]`) | `bold`, `italic`, `underline`, `strike`, `superscript`, `subscript`, `highlight`, `color`, `font_size`, `style` |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | font_size must be a multiple of 0.5 between 1 and 1638 points | `font_size` |
| 2 | select must be non-empty | `select` |
| 3 | occurrence must be positive | `occurrence` |
| 4 | superscript and subscript cannot both be enabled | `superscript` |
| 5 | color must be #RRGGBB | `color` |
| 6 | text.format requires a property | (the operation) |
| 7 | text.format clear contains an unknown property | by value, e.g. `clear[1]` |

### paragraph.insert

One paragraph, or with a list `html`, one per item in list order. Each `html` value is one paragraph: either one block element, `<p>` or `<h1>`..`<h6>` as read shows it, whose style (the heading's tag, `data-style` or `class`) and paragraph CSS become the new paragraph's properties (its `id`, list marker and revision attributes, and an equation's `data-ref`, are ignored), or bare inline content, which is the content alone. Two block elements in one value, or a block element inside inline content, are refused: one paragraph per html value; use the list form for several. With `as`, a single paragraph is `$<as>`; for a list, `$<as>` is the group (expanded in paragraph lists, its first or last paragraph as an insert anchor) and item N is `$<as>_N`. Without `style`, a new paragraph takes the paragraph properties of a paragraph anchor (style, numbering, indents, spacing; not its mark's run properties, section properties or pending changes), as Word's Enter does: inserted into a list it is a list item. After a paragraph whose style names a different next style (a heading), it takes that style instead. Tracked: inserted content and paragraph mark; reject-all removes the paragraph. Direct: inserted, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | InsertAnchor | yes |  |  |
| `position` | InsertPosition | yes |  |  |
| `html` | ParagraphContent | no (default `""`) |  |  |
| `style` | string | no |  |  |
| `as` | string | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | as must match [A-Za-z_][A-Za-z0-9_]* | `as` |
| 2 | an html list must not be empty | `html` |

### paragraph.replace

Tracked: old content deleted, new inserted. Direct: replaced, no revision. A <p> or heading replaces the paragraph's CSS: a property read shows on the paragraph that the html leaves out is removed, and the paragraph then inherits it; bare inline content keeps the paragraph's properties. An html that leaves the paragraph as it is (read's markup sent back) writes nothing in either mode.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphAddress | yes |  |  |
| `html` | string | yes |  |  |
| `delete` | list of string Addresses of the equations and placeholders of the paragraph that `html` leaves out on purpose. | no (default `[]`) |  |  |
| `redline` | Redline How a tracked replacement is marked: auto marks the words that differ, exact strikes the whole old text and inserts the whole new text. Default: the plan's redline, auto without one. | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | delete lists addresses of equations and placeholders (0A1B2C3D/equation:N or 0A1B2C3D/opaque:N), each once | by value, e.g. `delete[0]` |

### paragraph.delete

Tracked: content and paragraph mark deleted; accept-all joins the emptied paragraph into the following one, which keeps its properties and its id (at a join the id follows the content, and the deleted paragraph keeps none). A paragraph whose mark cannot join forward (the last of the body, a header or a footer, one before a table, one ending a section) takes the previous paragraph's mark instead, as Word does: it gets that paragraph's properties, its mark's run properties included (its own in a pPrChange and an rPrChange), and keeps its section properties. Deleting a story's last paragraph removes the previous paragraph's mark, since a story ends with a paragraph: what remains has the previous paragraph's content and properties. Its id is the previous paragraph's when that paragraph has content; when it is empty, the last paragraph's id remains and the previous one's is listed in `deleted`. Where no previous paragraph can join (a table or another author's mark revision before it) it is left empty. Direct: the same edit accepted, no revision. A footnote or endnote whose last reference the paragraph held goes with it in direct mode (and when a tracked deletion of it is accepted); tracked, the deleted reference keeps it.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | list of ParagraphAddress | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must not be empty | `at` |

### paragraph.format

Tracked: w:pPrChange. Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphTargets One address or a nonempty list. Group aliases expand in a list. | yes |  |  |
| `style` | string | no |  |  |
| `alignment` | string | no | `left`, `center`, `right`, `justify=both` | w:ST_Jc |
| `indent_left` | SignedPoints | no |  |  |
| `indent_right` | SignedPoints | no |  |  |
| `first_line_indent` | SignedPoints Signed first-line offset: negative means hanging; zero explicitly disables it. | no |  |  |
| `space_before` | Points | no |  |  |
| `space_after` | Points | no |  |  |
| `line_spacing` | LineSpacing | no |  |  |
| `clear` | list of string | no (default `[]`) |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | space_before and space_after must be between 0 and 1584 points | by value, e.g. `space_before` |
| 2 | indent_left, indent_right and first_line_indent must be between -1584 and 1584 points | by value |
| 3 | an exact or at_least line_spacing must be between 0 and 1584 points | by value |
| 4 | a multiple line_spacing must be greater than 0 (at least 1/240, what a document stores) and at most 132 lines | by value |
| 5 | style must be non-empty | `style` |
| 6 | alignment must be justify, not both | `alignment` |
| 7 | invalid alignment | `alignment` |
| 8 | paragraph.format requires a property | (the operation) |

### list.set

Assign selected paragraphs to a new or existing list. `remove` explicitly suppresses inherited numbering. Tracked: w:pPrChange; rejecting it also removes the list definitions it added once nothing refers to them (definitions the input already left unreferenced stay). Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `levels` | list of ListLevel | no |  |  |
| `at` | list of ParagraphAddress | yes |  |  |
| `num_id` | Whole | no |  |  |
| `format` | string | no | `bullet`, `decimal`, `lowerLetter`, `upperLetter`, `lowerRoman`, `upperRoman` | w:ST_NumberFormat |
| `level` | Whole | no (default `0`) |  |  |
| `start` | Whole | no |  |  |
| `remove` | boolean | no (default `false`) |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | levels requires a new list with 1..9 definitions covering the selected level | `levels` |
| 2 | each levels[N] has a valid format, label, start and restart ancestor, indentation in range, a label (the level's text as read shows it in data-level-text) with no % other than %1 up to the level's own number, and a valid marker font and six-digit RGB marker color | by value, e.g. `levels[0].marker_color` |
| 3 | list.set requires paragraphs, level 0..8, start 0..2147483647 and num_id 1..2147483647 | by value, e.g. `num_id` |
| 4 | list.set remove cannot be combined with list settings | `remove` |
| 5 | unsupported list.set format | `format` |
| 6 | format cannot restyle an existing list; create a new list | `format` |

### equation.replace

Replace one current equation with the LaTeX `latex`, without matching its reconstructed LaTeX. Tracked: the old equation deleted, the new one inserted. Direct: replaced.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | EquationAddress | yes |  |  |
| `latex` | string The new equation, in LaTeX. | yes |  |  |
| `display` | boolean | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | latex is LaTeX the equation converter reads (display math unless display is false) | by value, e.g. `latex` |
| 2 | equation must be positive (1-based) | `at` |

### equation.delete

Delete one current equation. A paragraph with other content keeps it; an equation that is all its paragraph holds (a display equation on its own line) takes the paragraph with it, as paragraph.delete does, where paragraph.delete takes that paragraph (not in a table cell, text box or note, which keep an empty paragraph). Tracked: a tracked deletion. Direct: removed.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | EquationAddress | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | equation must be positive (1-based) | `at` |

### table.insert

A `rows` × `columns` grid of new cells. `cells` fills them row by row with the inline content `paragraph.insert`'s `html` accepts; missing trailing rows and cells stay empty. With `as`, cell row N column M is the paragraph alias `$<as>_rNcM` for later operations. Tracked: an inserted table (every row w:trPr/w:ins, cell content w:ins); refused as the last block of a table cell. Direct: inserted, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphAddress | yes |  |  |
| `position` | InsertPosition | yes |  |  |
| `rows` | Whole | yes |  |  |
| `columns` | Whole | yes |  |  |
| `cells` | list of list of string | no |  |  |
| `as` | string | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | table.insert dimensions must be 1..100 | by value, e.g. `rows` |
| 2 | as must match [A-Za-z_][A-Za-z0-9_]* | `as` |
| 3 | cells has at most rows rows | by value, e.g. `cells` |
| 4 | each row of cells has at most columns cells | by value, e.g. `cells[1]` |

### table.delete

Delete the table. Tracked: every row a tracked deletion. Direct: removed, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N address (N from 1), or $name with an alias an earlier as defined | by value, e.g. `at` |

### table.format

Tracked: w:tblPrChange. Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |
| `format` | TableFormat | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N address (N from 1), or $name with an alias an earlier as defined | by value, e.g. `at` |
| 2 | table, row and cell lengths must be between 0 and 1584 points | `format.padding.top` |
| 3 | table, row and cell lengths must be between 0 and 1584 points | `format.padding.right` |
| 4 | table, row and cell lengths must be between 0 and 1584 points | `format.padding.bottom` |
| 5 | table, row and cell lengths must be between 0 and 1584 points | `format.padding.left` |
| 6 | table, row and cell lengths must be between 0 and 1584 points | `format.cell_spacing` |
| 7 | table, row and cell lengths must be between 0 and 1584 points | by value |
| 8 | column_widths cannot be cleared: the grid must retain its dimensions | by value, e.g. `format.clear[0]` |
| 9 | table, row and cell lengths must be between 0 and 1584 points | `format.width.value` |
| 10 | table percentage width must be > 0 and &lt;= 100 | `format.width.value` |
| 11 | unsupported table border style | `format.borders.top.style` |
| 12 | border color must be #RRGGBB | `format.borders.top.color` |
| 13 | border width must be 0.25..12 points in quarter-point increments | `format.borders.top.width` |
| 14 | unsupported table border style | `format.borders.left.style` |
| 15 | border color must be #RRGGBB | `format.borders.left.color` |
| 16 | border width must be 0.25..12 points in quarter-point increments | `format.borders.left.width` |
| 17 | unsupported table border style | `format.borders.bottom.style` |
| 18 | border color must be #RRGGBB | `format.borders.bottom.color` |
| 19 | border width must be 0.25..12 points in quarter-point increments | `format.borders.bottom.width` |
| 20 | unsupported table border style | `format.borders.right.style` |
| 21 | border color must be #RRGGBB | `format.borders.right.color` |
| 22 | border width must be 0.25..12 points in quarter-point increments | `format.borders.right.width` |
| 23 | unsupported table border style | `format.borders.inside_horizontal.style` |
| 24 | border color must be #RRGGBB | `format.borders.inside_horizontal.color` |
| 25 | border width must be 0.25..12 points in quarter-point increments | `format.borders.inside_horizontal.width` |
| 26 | unsupported table border style | `format.borders.inside_vertical.style` |
| 27 | border color must be #RRGGBB | `format.borders.inside_vertical.color` |
| 28 | border width must be 0.25..12 points in quarter-point increments | `format.borders.inside_vertical.width` |
| 29 | format.clear lists only width, column_widths, layout, alignment, borders, cell_spacing, padding, style | by value, e.g. `format.clear[0]` |
| 30 | layout must be autofit or fixed | `format.layout` |
| 31 | table alignment must be left, center or right | `format.alignment` |
| 32 | column_widths must contain positive point widths | `format.column_widths` |
| 33 | table.format requires a property | `format` |

### row.insert

Insert `count` rows before or after the row `at`. `cells` fills the new row from the left with the html a `table.insert` cell takes, for `count` 1. With `as`, the rows are the group `$<as>`, and cell M of new row N is the paragraph alias `$<as>_rNcM`. Tracked: a row insertion or deletion (w:trPr/w:ins|w:del, deleted cell content; the author's own inserted rows go outright). Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |
| `position` | InsertPosition | yes |  |  |
| `count` | Whole | yes |  |  |
| `cells` | list of string | no |  |  |
| `as` | string | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N/row:N address (N from 1), or $name/row:N with an alias an earlier as defined | by value, e.g. `at` |
| 2 | as must match [A-Za-z_][A-Za-z0-9_]* | `as` |
| 3 | count must be 1..100 | `count` |
| 4 | cells needs count 1 | `count` |

### row.delete

Delete `count` rows from the row `at`. Tracked: a row insertion or deletion (w:trPr/w:ins|w:del, deleted cell content; the author's own inserted rows go outright). Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |
| `count` | Whole | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N/row:N address (N from 1), or $name/row:N with an alias an earlier as defined | by value, e.g. `at` |
| 2 | count must be 1..100 | `count` |

### row.format

Tracked: w:trPrChange. Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |
| `format` | RowFormat | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N/row:N address (N from 1), or $name/row:N with an alias an earlier as defined | by value, e.g. `at` |
| 2 | table, row and cell lengths must be between 0 and 1584 points | `format.height` |
| 3 | format.clear lists only height, height_rule, repeating_header, allow_split | by value, e.g. `format.clear[0]` |
| 4 | height_rule must be auto, at_least or exact | `format.height_rule` |
| 5 | row.format requires a property | `format` |

### column.insert

Insert `count` columns before or after the column `at` (`table:1/column:2`). `cells` fills the new column from the top, for `count` 1, as `row.insert`'s fills a row. With `as`, new cell M of row N is the paragraph alias `$<as>_rNcM`. Refused in track mode: Word does not track it. Direct only.

Change mode: DirectOnly.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |
| `position` | InsertPosition | yes |  |  |
| `count` | Whole | yes |  |  |
| `cells` | list of string | no |  |  |
| `as` | string | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N/column:N address (N from 1), or $name/column:N with an alias an earlier as defined | by value, e.g. `at` |
| 2 | as must match [A-Za-z_][A-Za-z0-9_]* | `as` |
| 3 | count must be 1..100 | `count` |
| 4 | cells needs count 1 | `count` |

### column.delete

Delete `count` columns from the column `at`. Refused in track mode: Word does not track it. Direct only.

Change mode: DirectOnly.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |
| `count` | Whole | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N/column:N address (N from 1), or $name/column:N with an alias an earlier as defined | by value, e.g. `at` |
| 2 | count must be 1..100 | `count` |

### cell.merge

Merge a `row_span` × `column_span` block, counted in grid rows and columns, whose top left cell is `at` (the cell's position in its row, as read shows it). Refused in track mode: Word does not track it. Direct only.

Change mode: DirectOnly.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |
| `row_span` | Whole | yes |  |  |
| `column_span` | Whole | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N/row:N/cell:N address (N from 1), or $name/row:N/cell:N with an alias an earlier as defined | by value, e.g. `at` |
| 2 | row_span and column_span must be positive and cover more than one cell | by value, e.g. `column_span` |

### cell.split

Split the merged cell `at`. Refused in track mode: Word does not track it. Direct only.

Change mode: DirectOnly.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N/row:N/cell:N address (N from 1), or $name/row:N/cell:N with an alias an earlier as defined | by value, e.g. `at` |

### cell.format

Tracked: w:tcPrChange. Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | string | yes |  |  |
| `format` | CellFormat | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at is a table:N/row:N/cell:N address (N from 1), or $name/row:N/cell:N with an alias an earlier as defined | by value, e.g. `at` |
| 2 | table, row and cell lengths must be between 0 and 1584 points | `format.padding.top` |
| 3 | table, row and cell lengths must be between 0 and 1584 points | `format.padding.right` |
| 4 | table, row and cell lengths must be between 0 and 1584 points | `format.padding.bottom` |
| 5 | table, row and cell lengths must be between 0 and 1584 points | `format.padding.left` |
| 6 | table, row and cell lengths must be between 0 and 1584 points | `format.width.value` |
| 7 | table percentage width must be > 0 and &lt;= 100 | `format.width.value` |
| 8 | unsupported table border style | `format.borders.top.style` |
| 9 | border color must be #RRGGBB | `format.borders.top.color` |
| 10 | border width must be 0.25..12 points in quarter-point increments | `format.borders.top.width` |
| 11 | unsupported table border style | `format.borders.left.style` |
| 12 | border color must be #RRGGBB | `format.borders.left.color` |
| 13 | border width must be 0.25..12 points in quarter-point increments | `format.borders.left.width` |
| 14 | unsupported table border style | `format.borders.bottom.style` |
| 15 | border color must be #RRGGBB | `format.borders.bottom.color` |
| 16 | border width must be 0.25..12 points in quarter-point increments | `format.borders.bottom.width` |
| 17 | unsupported table border style | `format.borders.right.style` |
| 18 | border color must be #RRGGBB | `format.borders.right.color` |
| 19 | border width must be 0.25..12 points in quarter-point increments | `format.borders.right.width` |
| 20 | unsupported table border style | `format.borders.inside_horizontal.style` |
| 21 | border color must be #RRGGBB | `format.borders.inside_horizontal.color` |
| 22 | border width must be 0.25..12 points in quarter-point increments | `format.borders.inside_horizontal.width` |
| 23 | unsupported table border style | `format.borders.inside_vertical.style` |
| 24 | border color must be #RRGGBB | `format.borders.inside_vertical.color` |
| 25 | border width must be 0.25..12 points in quarter-point increments | `format.borders.inside_vertical.width` |
| 26 | format.clear lists only width, borders, fill, padding, vertical_alignment | by value, e.g. `format.clear[0]` |
| 27 | cell fill must be #RRGGBB | `format.fill` |
| 28 | vertical_alignment must be top, center or bottom | `format.vertical_alignment` |
| 29 | cell.format requires a property | `format` |

### section.set_margins

Tracked: w:sectPrChange. Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | SectionAddress The section: section:&lt;paraId> as read shows it, section:final, section:N (positional) or section:$name; section 1 when omitted. | no |  |  |
| `top` | Points | no |  |  |
| `right` | Points | no |  |  |
| `bottom` | Points | no |  |  |
| `left` | Points | no |  |  |
| `header` | Points | no |  |  |
| `footer` | Points | no |  |  |
| `gutter` | Points | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a section address: section:&lt;paraId> (as read shows it), section:final, section:N (N from 1) or section:$name | `at` |
| 2 | page margins must be between 0 and 1584 points | by value, e.g. `top` |
| 3 | section.set_margins requires a margin | (the operation) |

### section.set_layout

Tracked: w:sectPrChange. Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | SectionAddress The section: section:&lt;paraId> as read shows it, section:final, section:N (positional) or section:$name; section 1 when omitted. | no |  |  |
| `page_size` | string | no | `letter`, `legal`, `a4`, `a3`, `a5` |  |
| `width` | Points | no |  |  |
| `height` | Points | no |  |  |
| `orientation` | string | no | `portrait`, `landscape` | w:ST_PageOrientation |
| `columns` | Whole | no |  |  |
| `column_spacing` | Points | no |  |  |
| `column_widths` | list of Points | no |  |  |
| `column_separator` | boolean | no |  |  |
| `break_type` | string | no | `nextPage`, `continuous`, `oddPage`, `evenPage`, `nextColumn` | w:ST_SectionMark |
| `page_number_format` | string | no | `decimal`, `upperRoman`, `lowerRoman`, `upperLetter`, `lowerLetter` | w:ST_NumberFormat |
| `page_number_start` | Whole | no |  |  |
| `page_number_continue` | boolean | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a section address: section:&lt;paraId> (as read shows it), section:final, section:N (N from 1) or section:$name | `at` |
| 2 | page_size must be letter/legal/a4/a3/a5 | `page_size` |
| 3 | page_size conflicts with width/height | `page_size` |
| 4 | width and height must be supplied together | by value, e.g. `height` |
| 5 | page dimensions must be >0 and &lt;=1584 points | by value, e.g. `height` |
| 6 | orientation must be portrait/landscape | `orientation` |
| 7 | columns must be between 1 and 45 | `columns` |
| 8 | column_spacing must be between 0 and 1584 points | `column_spacing` |
| 9 | column_widths requires 1..45 positive widths of at most 1584 points | by value, e.g. `column_widths[1]` |
| 10 | columns must match column_widths length | `columns` |
| 11 | unsupported section break_type | `break_type` |
| 12 | unsupported page_number_format | `page_number_format` |
| 13 | page_number_continue only accepts true; use page_number_start to restart | `page_number_continue` |
| 14 | page_number_start must be between 1 and 2147483647 | `page_number_start` |
| 15 | page_number_start conflicts with page_number_continue | `page_number_start` |
| 16 | section.set_layout requires a property | (the operation) |

### section.set_boundary

Selective section-property edits. Dimensions are points; omitted fields preserve source. Refused in track mode: Word records no revision for adding or removing a section break. Direct only.

Change mode: DirectOnly.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphAddress | yes |  |  |
| `remove` | boolean | no (default `false`) |  |  |
| `break_type` | string | no | `nextPage`, `continuous`, `oddPage`, `evenPage`, `nextColumn` | w:ST_SectionMark |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | removing a boundary cannot set break_type | `break_type` |
| 2 | unsupported section break_type | `break_type` |

### section.set_first_page

Tracked: w:sectPrChange. Direct: applied, no revision.

Change mode: Exact.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | SectionAddress The section: section:&lt;paraId> as read shows it, section:final, section:N (positional) or section:$name; section 1 when omitted. | no |  |  |
| `enabled` | boolean Whether the section's first page has its own header and footer (w:titlePg). | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a section address: section:&lt;paraId> (as read shows it), section:final, section:N (N from 1) or section:$name | `at` |

### document.set_even_odd_headers

Refused in track mode: a document setting (settings.xml) Word records no revision for. Direct only.

Change mode: DirectOnly.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `even_and_odd` | boolean Whether even and odd pages have their own headers and footers (w:evenAndOddHeaders in the document settings). | yes |  |  |

### document.set_properties

Set the document's core properties (docProps/core.xml): title, subject, creator, keywords, description, category, content_status, as read's `properties` show them. Each field given is set ("" writes an empty value); a field left out keeps its value; a value the document already has writes nothing. last_modified_by, revision and created are never changed; modified becomes the time of the save, as with every plan that changes the document. A document with no core properties part gets one. Applied directly in both change modes: Word records no revision for a document property. Contract-only: docxdriver has no counterpart.

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `title` | string The title (dc:title in docProps/core.xml), as read's properties show it; "" writes an empty one. | no |  |  |
| `subject` | string The subject (dc:subject). | no |  |  |
| `creator` | string The author (dc:creator). | no |  |  |
| `keywords` | string The keywords (cp:keywords), one string as read shows it. | no |  |  |
| `description` | string The description, Word's Comments (dc:description). | no |  |  |
| `category` | string The category (cp:category). | no |  |  |
| `content_status` | string The content status (cp:contentStatus). | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | a property value XML can store; at least one property | by value |

### header.set

Tracked: the old content a tracked deletion and the new a tracked insertion (simple fields written as complex field runs); a new header's part and reference cannot be tracked, so reject-all leaves it empty. `kind: first` records titlePg in a w:sectPrChange; `kind: even` is refused while even/odd headers are off. Direct: replaced, no revision.

Change mode: KeepsAdditions.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | SectionAddress | yes |  |  |
| `kind` | ChromeKind | no |  |  |
| `html` | string | yes |  |  |
| `delete` | list of string Addresses of the equations and placeholders of the header that `html` leaves out on purpose, each as read shows it. | no (default `[]`) |  |  |
| `redline` | Redline How a tracked replacement is marked: auto marks the words that differ, exact strikes the whole old text and inserts the whole new text. Default: the plan's redline, auto without one. | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a section address: section:&lt;paraId> (as read shows it), section:final, section:N (N from 1) or section:$name | `at` |
| 2 | delete lists addresses of equations and placeholders (as read shows them: 0A1B2C3D/equation:N or 0A1B2C3D/opaque:N, or equation:N or opaque:N where read counts across the story), each once | by value, e.g. `delete[0]` |

### header.delete

Tracked: the content becomes a tracked deletion and the (then empty) header stays referenced; refused after section 1, where removing a reference changes inheritance. Direct: the reference is removed. A header an earlier op of the plan made goes in either mode, with the w:titlePg (kind first) or even-and-odd setting (kind even, once no section has an even header) its making turned on: making it and deleting it writes nothing.

Change mode: EmptiesStory.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | SectionAddress | yes |  |  |
| `kind` | ChromeKind | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a section address: section:&lt;paraId> (as read shows it), section:final, section:N (N from 1) or section:$name | `at` |

### footer.set

Tracked and direct as `header.set`.

Change mode: ComplexField.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | SectionAddress | yes |  |  |
| `kind` | ChromeKind | no |  |  |
| `html` | string | yes |  |  |
| `delete` | list of string Addresses of the equations and placeholders of the footer that `html` leaves out on purpose, each as read shows it. | no (default `[]`) |  |  |
| `redline` | Redline How a tracked replacement is marked: auto marks the words that differ, exact strikes the whole old text and inserts the whole new text. Default: the plan's redline, auto without one. | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a section address: section:&lt;paraId> (as read shows it), section:final, section:N (N from 1) or section:$name | `at` |
| 2 | delete lists addresses of equations and placeholders (as read shows them: 0A1B2C3D/equation:N or 0A1B2C3D/opaque:N, or equation:N or opaque:N where read counts across the story), each once | by value, e.g. `delete[0]` |

### footer.delete

Tracked and direct as `header.delete`.

Change mode: EmptiesStory.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | SectionAddress | yes |  |  |
| `kind` | ChromeKind | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a section address: section:&lt;paraId> (as read shows it), section:final, section:N (N from 1) or section:$name | `at` |

### comment.add

Applied directly in both change modes: Word does not track comments.

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphAddress | yes |  |  |
| `select` | string | no |  |  |
| `occurrence` | Whole | no |  |  |
| `text` | string | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | comment text must be non-empty | `text` |
| 2 | occurrence must be positive | `occurrence` |
| 3 | occurrence requires select | `occurrence` |

### comment.reply

Applied directly in both change modes: Word does not track comments.

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | CommentAddress The comment replied to (comment:N). | yes |  |  |
| `text` | string | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a comment address: comment:N, N the comment's decimal id | `at` |
| 2 | comment text must be non-empty | `text` |

### comment.set_status

Applied directly in both change modes: Word does not track comments.

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | CommentAddress The comment (comment:N). | yes |  |  |
| `status` | CommentStatus | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a comment address: comment:N, N the comment's decimal id | `at` |

### comment.delete

Applied directly in both change modes: Word does not track comments.

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | CommentAddress The comment (comment:N): it goes with every reply in its thread. | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must be a comment address: comment:N, N the comment's decimal id | `at` |

### bookmark.add

Bookmark the paragraph `at`: its whole content, or the `select` span. Applied directly in both change modes (Word does not track bookmarks). Body paragraphs only.

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | ParagraphAddress | yes |  |  |
| `name` | string | yes |  |  |
| `select` | string | no |  |  |
| `occurrence` | Whole | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | name: a bookmark name starts with a letter, continues with letters, digits or underscores, and has at most 40 characters (for example "Clause_4_2") | by value, e.g. `name` |
| 2 | select must be non-empty; omit it to bookmark the whole paragraph | `select` |
| 3 | occurrence must be positive | `occurrence` |
| 4 | occurrence requires select | `occurrence` |

### bookmark.rename

Rename a body bookmark; `name` (the new name) follows the add rules. Applied directly in both change modes (Word does not track bookmarks).

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | BookmarkAddress | yes |  |  |
| `name` | string The new name. | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must name an existing bookmark as bookmark:Name; read --kind bookmarks lists them | `at` |
| 2 | name: a bookmark name starts with a letter, continues with letters, digits or underscores, and has at most 40 characters (for example "Clause_4_2") | by value, e.g. `name` |

### bookmark.move

Re-anchor a body bookmark, keeping its name and `w:id`. Applied directly in both change modes (Word does not track bookmarks).

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | BookmarkAddress | yes |  |  |
| `to` | ParagraphAddress The paragraph the bookmark moves to. | yes |  |  |
| `select` | string | no |  |  |
| `occurrence` | Whole | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must name an existing bookmark as bookmark:Name; read --kind bookmarks lists them | `at` |
| 2 | select must be non-empty; omit it to bookmark the whole paragraph | `select` |
| 3 | occurrence must be positive | `occurrence` |
| 4 | occurrence requires select | `occurrence` |

### bookmark.delete

Remove a body bookmark's start and end markers; the text stays. Applied directly in both change modes (Word does not track bookmarks).

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | BookmarkAddress | yes |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | at must name an existing bookmark as bookmark:Name; read --kind bookmarks lists them | `at` |

### revision.accept

Accept revisions: one (`at: "revision:7"`), all of them (`all`), or those of the listed body paragraphs (`at` a paragraph list: their content, paragraph mark and property changes, their text boxes' included; not row, cell or table changes); `author` narrows `all` or the paragraphs to that author's revisions. Accepting a paragraph mark's revision can join the paragraph with the next one. When the file holds an id on more than one revision, `read --kind revisions` lists the first as `revision:N`, the next as `revision:N~2`, and so on; the `~k` is counted when the op runs. Settles revisions in both change modes; it writes none.

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | RevisionScope One revision (`revision:7`), or the body paragraphs whose revisions are settled. Not with `all`. | no |  |  |
| `all` | boolean Every revision of the document. | no (default `false`) |  |  |
| `author` | RevisionAuthor Only this author's revisions (with all or paragraphs). | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | give at (a revision or paragraphs) or all: true; author narrows either | `at` |
| 2 | at and all exclude each other | `all` |
| 3 | at must name at least one paragraph when given | `at` |
| 4 | author narrows all or a list of paragraphs, not one revision | `author` |

### revision.reject

Reject revisions: one (`at: "revision:7"`), all of them (`all`), or those of the listed body paragraphs (`at` a paragraph list: their content, paragraph mark and property changes, their text boxes' included; not row, cell or table changes); `author` narrows `all` or the paragraphs to that author's revisions. Rejecting a paragraph mark's revision can join the paragraph with the next one. When the file holds an id on more than one revision, `read --kind revisions` lists the first as `revision:N`, the next as `revision:N~2`, and so on; the `~k` is counted when the op runs. Settles revisions in both change modes; it writes none.

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | RevisionScope One revision (`revision:7`), or the body paragraphs whose revisions are settled. Not with `all`. | no |  |  |
| `all` | boolean Every revision of the document. | no (default `false`) |  |  |
| `author` | RevisionAuthor Only this author's revisions (with all or paragraphs). | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | give at (a revision or paragraphs) or all: true; author narrows either | `at` |
| 2 | at and all exclude each other | `all` |
| 3 | at must name at least one paragraph when given | `at` |
| 4 | author narrows all or a list of paragraphs, not one revision | `author` |

### revision.convert_to_formatting

Turn tracked changes into amendment formatting (37 CFR 1.121): an insertion's text stays, underlined; a deletion's text comes back, struck through; no revision is left. A deleted paragraph mark stays (the paragraph's struck text keeps its own line); an inserted paragraph stays with its text underlined; inserted and deleted table rows stay, their text underlined or struck. Formatting, table and section property changes have no amendment form and are accepted. Moves convert as deletion (source) and insertion (destination). Where struck and underlined text meet with a word character on both sides (a replaced word, whose redline shares one surrounding space), one plain space goes between them: "~~attached~~ <u>secured</u>", as in MPEP 714 examples; none is added next to whitespace or untouched punctuation, or for a pure insertion or deletion. Existing underline and strike are kept. `all` converts every revision, `at` one revision (`revision:7`) or those in the listed body paragraphs, `author` those of one author. When the file holds an id on more than one revision, `read --kind revisions` lists the first as `revision:N`, the next as `revision:N~2`, and so on; the `~k` is counted when the op runs. Settles revisions, so it writes none of its own in either change mode.

Change mode: Untracked.

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `at` | RevisionScope One revision (`revision:7`), or the paragraphs whose revisions are converted. Not with `all`. | no |  |  |
| `all` | boolean Every revision of the document. | no (default `false`) |  |  |
| `author` | RevisionAuthor Only this author's revisions (with all or paragraphs). | no |  |  |

| # | Rule message | Path |
| --- | --- | --- |
| 1 | give at (a revision or paragraphs) or all: true; author narrows either | (the operation) |
| 2 | at and all exclude each other | `all` |
| 3 | at must name at least one paragraph when given | `at` |
| 4 | author narrows all or a list of paragraphs, not one revision | `author` |

## Nested types

### TableFormat

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `width` | TableWidth | no |  |  |
| `column_widths` | list of Points | no |  |  |
| `layout` | string | no | `autofit`, `fixed` | w:ST_TblLayoutType |
| `alignment` | string | no | `left`, `center`, `right` | w:ST_JcTable |
| `borders` | TableBorders | no |  |  |
| `cell_spacing` | Points | no |  |  |
| `padding` | CellPadding | no |  |  |
| `style` | string | no |  |  |
| `clear` | list of string | no (default `[]`) | `width`, `column_widths`, `layout`, `alignment`, `borders`, `cell_spacing`, `padding`, `style` |  |

### RowFormat

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `height` | Points | no |  |  |
| `height_rule` | string | no | `auto`, `at_least=atLeast`, `exact` | w:ST_HeightRule |
| `repeating_header` | boolean | no |  |  |
| `allow_split` | boolean | no |  |  |
| `clear` | list of string | no (default `[]`) | `height`, `height_rule`, `repeating_header`, `allow_split` |  |

### CellFormat

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `width` | TableWidth | no |  |  |
| `borders` | TableBorders | no |  |  |
| `fill` | string | no |  |  |
| `padding` | CellPadding | no |  |  |
| `vertical_alignment` | string | no | `top`, `center`, `bottom` | w:ST_VerticalJc |
| `clear` | list of string | no (default `[]`) | `width`, `borders`, `fill`, `padding`, `vertical_alignment` |  |

### TableBorders

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `top` | TableBorder | no |  |  |
| `left` | TableBorder | no |  |  |
| `bottom` | TableBorder | no |  |  |
| `right` | TableBorder | no |  |  |
| `inside_horizontal` | TableBorder | no |  |  |
| `inside_vertical` | TableBorder | no |  |  |

### TableBorder

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `style` | string | yes | `nil`, `none`, `single`, `double`, `dotted`, `dashed`, `dotDash`, `dotDotDash`, `triple`, `wave`, `doubleWave` | w:ST_Border |
| `color` | string | no |  |  |
| `width` | Points | no |  |  |

### CellPadding

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `top` | Points | no |  |  |
| `right` | Points | no |  |  |
| `bottom` | Points | no |  |  |
| `left` | Points | no |  |  |

### ListLevel

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `format` | string | yes | `bullet`, `decimal`, `lowerLetter`, `upperLetter`, `lowerRoman`, `upperRoman` | w:ST_NumberFormat |
| `label` | string | yes |  |  |
| `start` | Whole | no |  |  |
| `restart_after` | Whole Restart after this zero-based ancestor level; omitted uses Word's default. | no |  |  |
| `indent_left` | SignedPoints | no |  |  |
| `indent_right` | SignedPoints | no |  |  |
| `first_line_indent` | SignedPoints | no |  |  |
| `marker_bold` | boolean | no |  |  |
| `marker_italic` | boolean | no |  |  |
| `marker_font` | string | no |  |  |
| `marker_color` | string | no |  |  |

### TextEdit

| Field | Type | Required | Values | Stored as |
| --- | --- | --- | --- | --- |
| `select` | string | yes |  |  |
| `with` | string | yes |  |  |
| `occurrence` | Whole 1-based match within the scope; omit when `select` is unique there. | no |  |  |
| `all` | boolean Replace every match within the scope. | no (default `false`) |  |  |

TableWidth: `{"unit": "auto"}`, `{"unit": "points", "value": <points>}` or
`{"unit": "percent", "value": <0 < n <= 100>}`. LineSpacing: `{"mode": "multiple", "value": <number>}`,
`{"mode": "exact" | "at_least", "value": <points>}`.
