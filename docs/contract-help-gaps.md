# Help gaps against the first contract

`docs/contract.md` makes help the reference for an operation's fields,
ranges, defaults and refusals, and for a command's flags and result keys.
These lists name what `docs/contract-v1.md` states and the help pages of
the program at the base of this branch do not, so that each can be added
to the tables help is generated from, or dropped on purpose. Line numbers
are `docs/contract-v1.md`'s. The lists were made by comparing the two
texts; an item marked [ran] was also tried on the program. Forms the
signed target changes (`docs/contract-target.md`) are named here as the
first contract named them.

## docx

### Gaps that span pages
- all op pages: rules carry no error code. Only paragraph.replace (operation_failed at at) and create (invalid_operation) name one; `ambiguous`, `not_found`, `unreadable_target`, `invalid_plan`, `invalid_output`, `internal` appear on no docx help page.
- select ops (text.replace, text.revise, text.insert, text.format, comment.add, bookmark.add/move): several matches with neither occurrence nor all is `ambiguous`; no match, or occurrence one past the last, is `not_found` (2698-2700, 680-681)
- select ops: matching is case-sensitive, on Unicode scalars, no normalisation; an equation is one U+FFFC, a break `\n`, a tab `\t` (2687-2691). Help says only "exact text"; U+FFFC is on text.replace only.
- text.replace, text.revise, text.insert, text.format, comment.add, bookmark.add: a span overlapping a ruby's text, or an insertion point inside one, is `operation_failed` at `select`, naming the ruby's opaque address (2711-2716)
- text.replace, text.insert, paragraph.replace: new text that would replace text inside and outside a `w:bdo`/`w:dir` run in one piece is `operation_failed` at `html` or `select` (3048-3050)
- table.insert, list.set, section.set_boundary, comment.add, equation.replace, equation.delete: a header, footer or note paragraph address is `operation_failed` at `at`, naming the part; an address no story holds is `not_found` (2651-2655). table.insert, comment.add and the equation pages do not even say main document only.
- every length field: a multiple of 0.05 with no tolerance (657-658); only `help schema` has it (Points multipleOf 0.05)
- every integer field: no fraction (`1.0` is 1), at most 2^53-1 (678-679)
- paragraph.format, table.format, row.format, cell.format: kept values — an out-of-range value the target already holds is kept when sent back, so range refusal for the three indents, line_spacing and table/row/cell lengths comes when the op runs, not with the plan (666-670)
- colour fields (text.format color, borders.*.color, cell fill, marker_color): six hex digits in either case, with or without `#`, are taken; results show the standard form (695-698)
- format.width.unit (table.format, cell.format): `pt` and `percentage` are taken as `points` and `percent` (690-691)
- all address fields: `0A1B2C3D~2` for the second paragraph sharing an id and `section:0A1B2C3D~2` (2585, 2638, 2666); only the schema patterns show them. A stored id out of ECMA range (`00000000`, `80000000`+) is still an address (2639-2641).
- table/row/column/cell ops: a table in a text box, or inside content read leaves out, is refused with `operation_failed` (2588)
- any op using a style (paragraph.format, text.format, paragraph.insert, paragraph.replace): an undeclared style is `not_found`, except the style the replaced paragraph already holds (3057-3060); track plans may use only existing styles (633-634)

### By op page
- text.insert: inserted text takes the formatting of the text before it, else after, passing over line/page/column breaks; only in a paragraph of breaks alone a break's (2704-2708); beside a ruby, the base text's, never the annotation's (2717-2719)
- text.insert: `<footnote>`/`<endnote>` in a header, footer, note, comment or text-box paragraph is `invalid_operation` at `ops[n].html<footnote>`; a placeholder in note content is refused at the field (2969-2975). help html gives the places, not the code, path or the comment case.
- paragraph.insert / paragraph.replace / paragraph.delete: take body, header and footer paragraphs; a comment's or note's paragraph is `operation_failed` naming the story, an unknown id `not_found` (639-646). Help's `at` does not say which stories.
- paragraph.insert: a paragraph inserted into a header or footer gets a stored id unique across stories, and its alias reaches it (641-643)
- paragraph.replace: html that omits a placeholder or equation not listed in `delete` is `operation_failed`, path `ops[n].html`, `detail` listing the addresses; what `delete` lists appears in the result's `deleted` and is a tracked deletion in track mode (2784-2791). help html says "refused" only.
- paragraph.replace: a `data-ref` naming nothing in the replaced content is `not_found` (2756); help html says "refused"
- paragraph.replace: track mode records only the changed whole words; unchanged start and end stay; a change inside a link, smart tag or bdo is recorded inside it (3022-3031)
- paragraph.replace: with no style named, a paragraph naming the default style keeps it (3010-3012); a CSS property equal to the inherited value is not written (3064-3073)
- paragraph.replace: `line-height` takes a multiple (stored to 1/240) or a `pt` length (to 1/20 pt), from 0 to the stored limit (3061-3063)
- paragraph.replace: `<a href="#" data-href="target">` sent back keeps that link's relationship; elsewhere `data-href` adds nothing (3137-3141)
- paragraph.delete: paragraphs of a note removed with its last reference are listed in `deleted` (2982-2986)
- paragraph.format: `at` also takes header, footer, footnote and endnote paragraphs (636-639); properties apply once per distinct paragraph; a bad list entry is reported by its original array index (650-651)
- paragraph.format: a `multiple` line_spacing is stored to the nearest 240th of a line; a value equal to the one read shows is unchanged (671-674)
- list.set: `levels[].restart_after` is 0 to 8 and names a level above its own; `levels[].start` is 0 to 2147483647 (681-683). Help says only "valid start and restart ancestor".
- equation.replace: MathML is refused (2108)
- equation.delete: tracked, content the author has already deleted does not count as "other content" (2113-2114)
- table.delete, row.delete: tracked, a row already marked deleted is left as it is (2115-2116)
- row.insert: more `cells` entries than the row has cells is `operation_failed` at `cells`; `cells` with count other than 1 is `invalid_operation` at `count` (750-751)
- column.insert: the same two refusals, counted against the column's cells (754-756)
- row.insert / column.insert / table.insert cells, header.set, footer.set: `<footnote>`/`<endnote>` is `invalid_operation` at `<field><footnote>` (2970-2974). help html names "table.insert cell" only.
- section.set_margins: margins that leave no text area (left+right ≥ page width, top+bottom ≥ page height, using the section's own values for sides left out) are `invalid_operation` at the first of the pair (3285-3289); read's margins sent back write nothing (3284-3285)
- section ops: a value of eight hex digits is always a paragraph id, any other a number; `section:N` counts the implicit final section and breaks in content controls (2667-2670, 3290-3291)
- document.set_properties: a control character other than tab/LF/CR is `invalid_operation` at the field (2016-2018). Help has "a value XML can store", no code.
- document.set_properties: `unreadable_target` at the op when the part cannot be read (not well formed, wrong root, two core-properties relationships, relationship to a missing part, unreadable content types); `unreadable_target` at the field when the property appears twice or holds elements; `operation_failed` when `/docProps/core.xml` exists without a relationship (2036-2043)
- header.set / footer.set: hazard `lost-direction` (id = the part, detail names the paragraphs, new = true) when the html does not pair with the paragraphs one by one (2339-2343). apply help describes it without the kind name or fields.
- comment.add: also takes text-box paragraphs (2771)
- revision.accept / revision.reject: `all` covers the body, the headers and footers the sections use, and footnotes and endnotes (2125-2128); help says "every revision of the document"
- revision.convert_to_formatting: `all` leaves the notes (2128); a note revision's id is `not_found` (2149-2151); a paragraph list also converts the insertion or deletion of a row holding a listed paragraph (2123-2125)
- revision.*: a `tblGridChange` has author `""` and an `author` selection takes it with that author's changes in the table (2140-2142); accepting a `cellMerge` gives the cell the recorded merge, rejecting the one before (2143-2144); a numbering `ins` (locator `numbering`) is kept on accept or convert, removed on reject (2144-2146)
- revision.*: a link left without content after settling goes; its bookmarks and range markers stay (2154-2156)
- revision.*: a paragraph list also settles section property changes (2121); help says "property changes"

### Plan envelope (help apply)
- styles[].id: alias grammar, up to 253 characters; names and ids must be new case-insensitively; existing style references reserve their ids (618-620)
- styles: `unreadable_target` for a styles part outside the standard location, an orphaned one, or ambiguous styles relationships (620-622)
- styles[].type: `paragraph` (default) or `character` — in `help schema` only; apply help names `character` alone (623)
- styles[].css: paragraph styles take paragraph and run declarations except `white-space`; character styles only inline ones (625-626)
- styles: definitions are atomic with the operations; a track plan defining a style is refused (633-634)
- `"clear":["style"]` removes a style reference (629): on the op pages, not tied to styles in apply help

### apply result (help apply)
- `unchanged` `{paragraphs, tables, sections, comments, parts}`, also on a dry run; a plan whose output differs in a part `parts` does not list is `internal` (2203)
- `saved`, and `author`/`change_mode` echoed after `base` (2202, 2205-2206)
- no-op plan: `parts` is `[]`, no `saved`, `new_base` equals `base`, nothing written (2202)
- `aliases`: an alias to something a later op deleted is left out; the forms `p_1`, `t`, `t_r1c1`, `r/row:1`, `c/row:1/cell:1` (2198)
- `changed`: a paragraph is `{id, html}` with the smallest block read shows (its list); a text-box paragraph is listed through the paragraph holding the placeholder; an id only stored is not a change (2199)
- `deleted`: each address once, as the input addressed it; things made and deleted within the plan are not listed (2200)
- `hazards`: entry fields `kind`, `id`, `detail`, `new`; kinds `schema`, `xml`, `integrity`, `package`, `lost-direction`, `text-box-copy`; a plan that would add a finding is `invalid_output` (2333-2346)

### help read
- result keys `id_repairs_needed` (2636) and `properties` (core properties, 2010) are not named
- `--kind revisions` entry fields: `author`, `kind` (element name: ins, del, rPrChange, cellMerge, …), `at` for table/row/cell/section changes, `paragraph` for text-box changes, `part`, `locator`; listed body first, then headers/footers, then notes (2129-2146)
- `--kind comments` anchor shape `{at, select, occurrence, start, end}`; start/end are output only (2720-2723)
- `--plain` works only with `--kind document`; `--pretty` with `--plain` is `usage` (3259-3264)
- section lengths are points (`page_size` w/h, seven `margins`, `columns` space, each column's width/spacing); a stored value that is no length is left out with a note (3278-3284, 702-714)
- table/row/cell `properties` shape: child elements by local name with their attributes, e.g. `"tblBorders":{"top":{"val":"single","sz":"4"}}` (3301-3305)
- a header/footer/note paragraph without a stored paraId has no id (2643-2646)
- a text box's second copy and a non-shown `mc:AlternateContent` form have no address (`not_found`); read notes when the two copies differ (2773-2783)
- `selections.paragraphs` lists only ambiguous paragraphs (2691-2695)

### help find
- comments are not searched (3276)
- body matches carry `index` (3267); help only implies it
- header/footer order: the parts the sections name, in section order, headers before footers, each once; notes in order first referenced, only those whose references the view shows (3268-3272)
- `id` is absent (empty in `--plain`) for a paragraph read shows without one; no match prints nothing; `--pretty` with `--plain` is `usage` (3261-3264, 3274-3276)

### help diff
- result key list `{base, other, changed, deleted, parts, unchanged}` only as prose; `parts` includes parts added or removed (2210-2215)
- tables and sections are matched by position (2218-2219)

### help validate
- key names are not given: `{base, valid, findings}`, finding `{part, message, count, at:[{element, offset}], new}` (2222-2232)
- `part` is `""` for the package as a whole; `at` is empty for a fault of a whole part or the package; `element` is empty for XML that does not parse (2224-2230)
- a file that is not a package still exits 0; only a file it cannot open fails, with `io` (2233-2235)

### help xml
- part list keys `{base, parts:[{name, content_type, size}]}`; `name` has a leading slash; `content_type` is empty when the content types give none (3597-3601)
- a part name is taken with or without the leading slash, case ignored; a part that is not XML is `usage`; an address no paragraph has is `not_found` (3602-3610)
- an address prints `<w:p>` without its ancestors' namespace declarations (3607)

### help create
- `contents.paragraphs` counts cell paragraphs and the empty one a last table needs; `tables` includes nested ones; `figures` is pictures (2241-2245)
- table/row/cell CSS value grammar: lengths `pt`, `px` (0.75 pt) and bare `0`; colours `#RRGGBB` or `#RGB`; `border-*` as `<width> <style> <colour>` with styles none/solid/double/dotted/dashed, `currentColor` automatic, parts in any order; `border` and `padding` shorthands, later wins; widths in quarter points or whole eighths; `text-align` on td/th applies to its paragraphs; `border-collapse:collapse` accepted (2931-2948)
- every refused style property and table attribute is reported together, each once per element name (2949-2951, 2254)
- note refusals: `html<sup>` for a reference naming no note, a second reference to one note, or a reference in a header/footer; `html<aside>` for a note no reference names, a second note with an id, a note whose first block is a table, or one whose first paragraph does not open with its mark (2276-2283)
- a note paragraph's style must be one of the new document's, `FootnoteText` or `EndnoteText` (2266-2268)
- a top-level inline equation is refused (3145-3146); help says "inline equation outside a paragraph" (covered), but create never says the image-in-note refusal path `html<img>` (2974-2975)

### help html
- elements known but not listed: `<thead>`, `<tbody>`, `<tfoot>`, `<img>` (help lists `<image>` only), `<field>`, `<format>`, `<ins>`, `<del>`, `<comment-start>`, `<comment-end>`, `<div>`, `<blockquote>`, `<html>`, `<head>`, `<body>`, `<main>`, `<article>` (2893-2901)
- attribute list absent: `class`, `lang`, `dir`, `hidden`, `title`, `name`, `type`, `start`, `colspan`, `rowspan`, `data-highlight`, `data-break`, `data-format`, `data-indent-chars`, `data-list`, … and the full read-only set (2902-2920). Help names five derived ones and "…".
- style properties absent: text `font-weight`, `font-style`, `text-decoration(-line)`, `vertical-align`, `color`, `font-size`, `font-family`, `background-color` (a highlight colour), `white-space`; paragraph adds `text-align`, `margin-*`, `text-indent`, `line-height`; `style` is taken on a paragraph/heading, `<span>`, `<b>`..`<sub>`, and in create on table/row/cell (2921-2930)
- refusals: unknown element/attribute/style property is `invalid_operation` with `path` naming it; a tokenizer error gives the WHATWG error name and a `span` (2732-2747)
- hyperlinks: `href` is split at its last `#` into target and anchor; `#name` links to a bookmark; schemes other than `http`, `https`, `mailto`, `tel` are refused and read as `href="#" data-href` (3125-3141)
- U+00AD (`&shy;`) and U+2011 in html or `with` are the optional and non-breaking hyphen (2762-2767)
- a ruby is a placeholder showing its text (`<span data-ref data-kind="ruby">`); an edit to its text is refused (2757-2762)
- text boxes: an edit is written to both stored copies; when they differ only the shown one changes, with hazard `text-box-copy`; a text box in a comment cannot be changed (2773-2778)
- a multi-paragraph note is shown in `<div data-note-body>` (2993-2996)
- a `<span data-style>`: direct formatting inside wins; removing the reference leaves direct formatting (3115-3117)

### Help contradicts the contract
- revision.* pages: duplicate revision ids are addressed `revision:N`, `revision:N~2`, counted when the op runs. Contract: `revision:n` then names none of them and is `unreadable_target` naming the parts (2147-2149).
- help html: paragraph.insert and paragraph.replace take `<sup data-note>` plus `<aside data-notes>` with several paragraphs for new notes. Contract: `<aside>` is accepted only by create (2283-2284) and an operation writes a new note of one paragraph only (2997-2999).
- help create: lists sharing a `data-list` are one numbering, continuing from list to list. Contract: each `<ol>`/`<ul>` is a numbering definition of its own (2251-2252).
- colour rules ("color must be #RRGGBB", "border color must be #RRGGBB", "cell fill must be #RRGGBB", marker_color "RRGGBB, without #"). Contract: either case, with or without `#`, is taken (695-698).
- paragraph.delete: `at` is "always a list". Contract gives a list form to paragraph.format only and says paragraph.delete takes paragraphs "the same way" as replace/insert (636-641); ambiguous wording, worth settling.
- section.set_margins/set_layout/set_first_page: `at` optional, "section 1 when omitted". Contract says section ops take `at` and states no default (2099-2100).
- format.width.value: help says points "0 to 1584"; contract gives the same length range but says page and column widths are more than 0 (660-661); help's table.format rule "column_widths must contain positive point widths" agrees, the cell/table width lower bound of 0 is help's alone.

## pptx

**pptx: what contract-v1 states and `pptx help` does not**

**help ops / every op (general)**
- ops: `as` is letters, digits, `_`, `-`; an `as` an earlier op defined is `invalid_operation` at `ops[n].as` (370-371)
- ops: malformed address is `invalid_operation` at the field holding it (`at`, `at[1]`, `to`, `from_glue`), found before the deck is read; well-formed but naming nothing is `not_found` at that field (2611-2623)
- ops: malformed forms: `slide3/zz`, `slide3/s`, `slide3/s2~0`, leading zero or sign (`row:01`), `slide3/s12:3` as a glue site (2609-2619)
- ops: positional addresses (row, column, cell, equation, field) are resolved as the deck stands when the op runs; after `row.insert` before row 2 the old row 2 is `row:3` (2626-2630)
- ops: every refusal is placed at the field it is about and worded in plan terms (242-248)
- ops: the table frame is read-only: `object.set`, `object.move`, `object.delete`, `object.duplicate`, `object.reorder`, and `text.set`/`text.replace` at the frame's own address are `operation_failed`; resizing, widths/heights, merge/split and cell formatting are not supported (594-599)
- ops: after `slide.delete`, a later op naming an object on that slide is `not_found` and nothing applies (help says it only for the slide and its alias) (388-390)

**object.add / object.set**
- lengths of `box`, `from`, `to`, `path` points and `custom` are bounded by `a:ST_Coordinate`, whole numbers with `units: "emu"` (help says it for `dx`/`dy` only) (366-369)
- `name`, `descr`, `title`: a control character other than tab, LF, CR (also U+FFFE/U+FFFF) is `invalid_operation` at the field, before the deck is opened (372-373, 287-299)
- object.add: out-of-range values in `html` are refused with the plan, since all its text is new (3703)
- object.set: a value outside its schema type is checked once the target is read; sent back unchanged where the object already holds it, it is accepted and writes nothing; a new one is `invalid_operation` at the field. Fields: `geom`, `adj`, `fill`, `line`, `text`, `box`, `from`, `to`, `from_glue`, `to_glue`, `crop`, `fill_rect`, `descr`, `title` (359-362, 3694-3716)
- object.set: a connector's `box` sent beside `from` and `to` is taken only when it is the box shown (3719-3720)
- `text.insets`: the named form needs a non-empty subset; an empty object, another key or another JSON kind is `invalid_plan`; writing back read's array is a no-op (605-609). Help says "any subset"; the program does refuse `{}` with `invalid_plan` (checked).
- `inset-overflow`: checked only on shapes the plan changes, not when the box or an inset is not derived; `new` is false if the shape had it before; `detail` names sides and sizes in pt (2320-2329)
- `image`/`svg`: the path is absolute or relative to the working directory, never to the plan file; symlinks are followed; the file is read when the op runs; no size limit (1667-1671, 1684-1686, 2564-2566)
- `image`: a value naming both a part of the deck and an existing file is `invalid_operation` (1672-1675)
- `crop`: each side from 0 to under 100, left+right and top+bottom under 100 (1699-1701, "as pptx")

**group.create**
- an object named twice in `at` is `invalid_operation` at the second entry (with the plan); an alias and an address naming one object are `operation_failed` there (249-251)
- `name`: control characters are `invalid_operation` (299)

**text.set**
- at a cell: `not_found` for a row or cell outside the grid, or a cell address on a non-table; `unreadable_target` at `at` when read leaves out the table's `cells`; a malformed suffix (`row:0`, `row:1` without `cell:`) is `invalid_operation` (543-546)
- at a cell: `changed` lists the table as read shows it (539)
- out-of-range values in `html` are `invalid_operation` at `ops[n].html`, found once the target is read; values read shows that the target already holds are accepted unchanged (3694-3711)
- refusal paths: `not_found` at `ops[n].html` or `ops[n].delete[i]`; in a kept-picture shape, equation deletion at `ops[n].delete`, reorder at `ops[n].html` (2811-2823)
- what `delete` lists appears in the result's `deleted` only when the input had it; equations of objects the plan made are not listed (2805-2809)
- equation and field addresses in a table cell (`slide3/s17/row:2/cell:1/equation:1`, `$name/row:2/cell:1/equation:1`) and in notes (`slide3/equation:1`); fields are numbered apart from equations (2583-2584)
- an equation or field inside a paragraph's own `mc:AlternateContent` is not shown (a field shows as plain text); an `html` that changes, moves or leaves out that paragraph is refused (2823-2825, 2835-2838)
- writing a new equation or field is not supported (2825-2826, 2838-2839)
- `stale-picture` is also reported on copies the plan later makes of the object, and only by apply, never read (2818-2819, 2329-2332)

**text.replace**
- a miss is at `ops[n].select`; an occurrence past the last match is at `ops[n].occurrence` (245-246)
- `operation_failed` for a match that crosses an equation (it counts as U+FFFC), touches a field's text, or touches a field in a paragraph's own `mc:AlternateContent` (2799-2801, 2834-2838). Only `help find` hints at this through `not_replaceable`.
- `with`: control characters other than tab, LF, CR are `invalid_operation` at `with`; a line break takes the formatting of the text it stands in (372-376, 299)
- at a cell: the same `not_found`, `unreadable_target` and `invalid_operation` cases as `text.set`; `changed` lists the table (531-546)
- in a kept-picture (`mc:AlternateContent`) object it is accepted with the `stale-picture` hazard (2814-2818)

**row.insert / row.delete / column.insert / column.delete**
- `count` outside 1 to 1000 is `invalid_operation` at `count`; a malformed address (`row:0`, a cell address, `column:` on a row op, `row:01`) is `invalid_operation` at `at` (587-590, 2581-2582)
- `unreadable_target` at `at`: for the axis edited, a stored width or height outside `a:ST_Coordinate`, or a frame size outside `a:ST_PositiveCoordinate`; `detail` names the value in plan units (579-584)
- insert: `operation_failed` at `at` when the frame would exceed `a:ST_PositiveCoordinate` (584-586)
- insert: inserting at a merge's edge leaves the merge as it is; a copied cell without a text body gets one; a new row copies the row's attributes (551-563)
- delete: a merged cell whose lines are all deleted goes with them; a frame smaller than the deleted lines takes the remaining lines' size; `not_found` also when `at` plus `count` runs past the last line (566-578)
- an insert and the delete of what it inserted, in one plan, write nothing (591-592)
- row.delete, column.delete: `changed` lists the table (592-593)

**slide.add**
- `layout` also accepts the layout's part name (469-470)
- `operation_failed` at `layout`: a layout name two listed layouts share; "no slide id left" is also at `layout` (490-491)
- `position` without `to`, or `to` without `position`, is `invalid_operation` (494-495)
- custom shows do not list the new slide; a presentation with no slide list gets one (473, 487-489)
- placeholders are named as the layout's with the number replaced by id less one ("Title 1"); picture, media, table, chart, SmartArt and clip-art placeholders get no text body; the layout's non-placeholder shapes are not added (476-482)
- N is one more than any slide part name the deck uses or the plan deleted, so a deleted address never comes back (427-429, 470-471)
- `unreadable_target` at the op when `[Content_Types].xml` cannot be read (3751-3756)

**slide.delete**
- `detail` names the linking slide and relationship id (403-405)
- `deleted` lists the slide after the objects earlier ops deleted; an earlier op's change or alias on the slide leaves `changed`, `hazards` and `aliases` (398-401)
- also deleted with the slide: embedded objects (395-396)
- not adjusted: slide count and titles in `docProps/app.xml`, the slide show range (522-524)

**slide.reorder**
- `changed` lists every slide whose index changed, as read lists it (`index`, `slide`, `part`, `title`, `objects`, `speaker_notes`) (420-423)
- custom shows keep their own order (418-419)
- refusal path for the sections and slide-list cases is `at` (423-425)
- an unreadable slide listed in `changed` shows only `index`, `slide`, `part` (3749-3750)

**slide.duplicate**
- `to` may be `at` (431)
- `position` without `to`, or `to` without `position`, is `invalid_operation` (465-466)
- N never reuses an address the plan deleted (427-429)
- the copy's hazards are reported as new; later changes to it are reported only through its `changed` entry; a copy a later op deletes leaves `changed` and `deleted` (452-456)
- also shared, not copied: the notes master and comment authors; also copied: controls, chart styles (433-439)
- `unreadable_target` at the op when `[Content_Types].xml` cannot be read (3751-3756)

**slide.set_speaker_notes**
- `operation_failed` at `at`: several notes masters (516)
- there is no `delete`: an equation or field in the notes must be sent back; leaving one out is refused; notes placeholders are `slide3/equation:1`, `slide3/field:1` (2801-2809, 2583)
- out-of-range `html` values are `invalid_operation` at `ops[n].html` once the target is read (3700-3703)
- the notes slide's image, header, footer, date and number placeholders are not touched; `""` keeps the notes slide (498-502)

**document.set_properties**
- there is no way to remove a property; `""` writes an empty one (2014-2016)
- `unreadable_target` when content types cannot be read and the part must be added (2039-2040, 3751-3756)
- U+FFFE and U+FFFF are refused like control characters (287-289)

**apply**
- plan fields: `contract` is missing from help; `ops` needs at least one; unknown keys, `null` and duplicate keys are errors; nesting over 128 levels is `invalid_json` (262-282)
- result keys missing from help: `format`, `units` (echoes the plan, after `base`), `dry_run`, `saved`; `new_base` is absent on a dry run; `aliases` leaves out an alias to something later deleted; `deleted` gives objects, then slides (2186-2206)
- a plan that changes nothing writes no file, `-o` included: no `saved`, `parts` is `[]`, `new_base` equals `base` (2556-2560, 2202)
- hazard kinds and their meaning: `stale-connector`, `dangling-glue`, `group-frame`; hazard entry keys `kind`, `id`, `detail`, `new` (2316-2320, 2188)
- `changed` holds objects, reordered slides, slides whose notes changed and new slides (2199)

**create**
- `base` in the plan is `invalid_plan` at path `base` (2503-2504)
- an existing `-o` file is replaced (2505)
- a flag value in another form is `usage` at the flag, exit 2, nothing written (2535-2536)
- `--accents`: values are `#RRGGBB`; accents not given keep their defaults; `accent1` also colours bullets and the layouts' bars (2526-2530)
- `--fonts`: the tool does not check that a font exists and does not embed it (2533-2534)
- the deck has one slide master and a notes master, so `slide.set_speaker_notes` works; a plan with no `slide.add` leaves a deck with no slides (2494-2500)

**read**
- summary keys and order `{"base","slides","layouts","properties","notes"}`; slide entry keys, including `index` (3194-3195, 3252-3254)
- `properties`: the core properties, each key only when stored (`title`, `subject`, `creator`, `keywords`, `description`, `last_modified_by`, `revision`, `created`, `modified`, `category`, `content_status`), `{}` when none; an unreadable one is left out with a note at `/docProps/core.xml` or `/_rels/.rels` (3240-3252)
- `speaker_notes`: an empty body is `"<p></p>"`; a notes slide that cannot be shown has no key and a note `{"at":"slide3","reason":"notes: …"}` (3199-3204)
- `layouts` entry keys: `layout`, `part`, `name`, `type`, `master`, `placeholders`; order is by master; an unreadable master or layout is left out with a note (3231-3239)
- tables: kind `other`, type `table`, with `cols`, `rows`, `cells` (`{"html"}`, `column_span`, `row_span`, `{"merged": true}`, `{}`); an unreadable grid is in `omitted`; the SVG form (`data-cols`, `data-rows`, row and cell ids, `data-column-span`, `data-row-span`, `data-merged`) (3207-3230)
- an object whose id is empty or holds `/`, `#`, `:` or `~` has no address and is left out, with its group's members, with a note (2579)
- an unreadable or missing slide is left out of `slides` with a note; the other slides keep their `index`; `--slide` on it is `unreadable_target` (3741-3750)
- out-of-range stored values are shown as stored (3694-3697)

**find**
- order: a slide's objects in paint order, then its notes (`at` is the slide) (3423-3425)
- `text` is the whole plain text: a paragraph or line break is `\n`, an equation is U+FFFC and not searched, a field is the text it shows (3426-3428)
- the empty query matches every non-empty text (3428)
- an unreadable slide, notes page or table is left out with a note; an unreadable `--slide` is `unreadable_target` (3436-3438)

**html**
- `data-bu-size`: 25% to 400%, to 1000ths of a percent (380-381)
- refused for new text (`invalid_operation`): `data-algn`, `data-u`, `data-strike` or `data-type` the type does not list, non-numeric `data-start`, empty `data-char`, negative `font-size` or tab stop, a tab alignment, `lang` with a space, an unknown colour or a hex not of six digits, `phClr`; kept when the target already holds them (3704-3711)
- derived attributes may be sent back changed or left out without effect (2738-2741)
- refusals are `invalid_operation`; also refused: misnested tags, scripts, event handlers, stylesheets, external resources; a tokenizer error gives the WHATWG error name and a `span` (2732-2747)
- a body that already holds line feeds shows them and keeps those sent back (377-379)
- a new equation or field cannot be written; `<x/>` is accepted for the empty elements read writes (2825, 2838, 2737)
- read quotes a theme font no CSS variable can name (`'+mj lt'`) (3716-3717)

**Help contradicts the contract (or itself)**
- object.add/object.set `text.insets` and `help ops`: "any subset", where the contract says a non-empty subset (606-608) and the program refuses `{}`.
- `help render`: the usage line shows `[-o <file>]` as optional while the text says `-o` is required. This is an inconsistency inside help, not with the contract.
- No other contradiction found. Two differences are wording only: `help create` names placeholders "bullets" where the contract says "content" (2509-2519), and the create usage line adds `--pretty` (2491).

## xlsx

**All op pages (stated once)**
- every `refuses:` list: help gives the condition only; the contract gives the code (`operation_failed`, some `not_found` / `unreadable_target` / `invalid_operation`), the path (`at` unless said) and what `detail` holds (e.g. `comment Budget!A1`, `table Sales`, `merged cells Budget!A1:B2`, `auto_filter Budget!A1:C10`, the cut object's range) (821-823, 851-853, 968, 1023-1042, 1103, 1134, 2422, 2441)
- addresses: `$` in an address is `invalid_operation` (2389, 2593)
- addresses: ops take A1 forms only, not `name:` / `table:` ranges; no R1C1 (2674-2677)
- addresses: a quote inside a sheet name is written `''` (2593, 2675)
- addresses: a row or column insert renumbers, so later ops in the plan see new positions (2677-2679)
- any write (`cell.set`, `range.set`, …): to a member or anchor of a multi-cell array or spill, or to a table's header row, is `operation_failed` at `at` (2422-2424)
- any write: over a shared-formula master whose `ref` does not parse is `operation_failed` (2419-2421)
- ops that must register a part (`sheet.add`, `comment.add`, …): `unreadable_target` at the op when the content types stream is missing or malformed (3779-3783)

**cell.set**
- cell.set: takes no `null` (use `range.clear`) (2385)
- cell.set / values: `invalid_operation` at `value` for a malformed formula, a date that is not a calendar date, an unknown error literal, text past 32,767 characters, a formula past 8,192, a new spill formula, the spill operator `A1#`, a formula with a character XML cannot store (2387-2393, 3181-3186)

**range.set**
- range.set: the same value refusals, at `values[i][j]` (2389-2393)
- range.set: an empty `values` is `invalid_operation` (help states only ragged and size mismatch) (2393)

**text.replace**
- text.replace: no match is `not_found` at `select` (2424-2425)
- text.replace: several matches without `occurrence` or `all` is `ambiguous`, with `matches` (2425-2426)
- text.replace: `occurrence` past the matches is `not_found` at `occurrence` (2426-2427)
- text.replace: a rich-text cell that would change is `operation_failed` (2427, 3187-3188)

**row.insert / row.delete / column.insert / column.delete**
- refuses: protected ranges at or after the point (2444)
- a hyperlink or validation whose cells are all deleted goes; a deleted column's filter criteria go (841-842, 882-884, 980-981)
- a delete that removes the top-left cell of a conditional format or validation re-anchors its formulas; only references into the deleted rows or columns become `#REF!`, a `ref-error` hazard (1157-1162)

**row.format / column.format**
- report no unit in `changed` (2467)

**range.format**
- an area over 100,000 cells is `operation_failed` (use whole rows or columns) (2403-2404)
- `border` keeps the cell's diagonal; `none` clears the four edges (2400-2402)
- workbook with no styles part: the op adds one and `parts` lists `[Content_Types].xml`, the workbook rels and `xl/styles.xml`; a Strict workbook without one is `unreadable_target` (2408-2418)

**range.set_hyperlink / range.delete_hyperlink**
- `url` must be absolute with a host (http/https), with no space; `javascript:`, `file:`, `data:` and relative paths are `invalid_operation` at `url`, before the workbook opens (829-833). Help's rule line says only "non-empty text without control characters"
- a new `location` naming no sheet or defined name is `not_found` at `location` (not `operation_failed`); `$` is accepted in it; a location the link already stores is kept whatever it names (836-839)
- cut link: `operation_failed` at `at`, `detail` the link's range; `url` on a Strict workbook: `operation_failed` at `url` (821-823, 839-840)
- a `read` `hyperlinks` entry sent back writes nothing (827-829)

**range.set_validation / range.delete_validation**
- `at` may be whole rows or columns, stored as their cells (`Budget!A:A` is `Budget!A1:A1048576`) (848-849)
- a `read` `validations` entry sent back writes nothing, unless a rule refuses what the file stores (856-859)
- delete removes a validation holding markup the tool does not model (set over it is refused; help states only the set side) (879-882)
- cut validation: `operation_failed` at `at`, `detail` the validation's range (851-853)

**range.set_conditional_format / range.delete_conditional_format**
- a rule kept as stored (equal to what `read` shows) is not held to the formula-count, formula and priority rules; a rule the set writes is, `invalid_operation` at `rules` (930-935)
- a duplicate priority the file already had is kept, not refused; so are rules of one block sharing a priority (928-930)
- codes and paths: priority taken is `operation_failed` at `rules[i].priority`; several blocks named is `operation_failed` at `rules`, `detail` the range; writing a read-only type is `invalid_operation` at `rules`; a set over a block holding one is `operation_failed` at `at` (896, 928, 942-944)
- delete removes read-only rules and blocks (color scale, data bar, …) (901-903, 944)
- a `read` `conditional_formats` entry sent back writes nothing (903-906)

**range.set_auto_filter / range.delete_auto_filter**
- set also writes or updates the sheet's hidden `_xlnm._FilterDatabase` name; delete leaves that name (956-959, 977)
- a moved filter drops its button settings and sort state (970-971)
- `columns` given for a new or moved filter is `operation_failed` at `columns` (961-963)
- neither op reports `stale-values` (978-979)

**cell.merge / cell.split**
- cell.merge: over an existing merge is `operation_failed`; a range the sheet already merges exactly is a no-op (2430-2431)
- cell.split: a range that is not a merge is `not_found` (2431-2432)

**sheet.add / sheet.duplicate / sheet.rename**
- a name already taken is `operation_failed` at `name`, ignoring case (1101-1102, 2428-2430)
- sheet.duplicate: unknown `at` or `to` is `not_found` (1102)
- sheet.duplicate: the copy is visible and no view of it is selected (1077-1078, 1094)
- sheet.duplicate: a copy landing inside a 3-D span reports `stale-values` (1097-1098)
- sheet.duplicate: `changed` lists the copy (`formulas_adjusted` 0) and each copied name (1100-1101)
- sheet.duplicate: a source sheet with an integrity defect gives `invalid_output`, `detail` the finding in the copy's part (1112-1116)
- sheet.duplicate: refuses also a background picture, an OLE object, any unknown part (1105-1108)
- sheet.rename: `changed` has the sheet unit `{"id","formulas_adjusted"}` (2465)

**sheet.set**
- hiding the only visible sheet is `operation_failed` at `state` (808-809)
- `freeze` on a chartsheet or other non-worksheet is `operation_failed` at `freeze` (815-816)
- `freeze` sets every view of the sheet, scrolls it to the top left, and drops a selection in a removed pane (812-815)
- a value equal to what `read` shows is a no-op; a sheet with no `freeze` reads as `A1` (806-808)

**sheet.reorder**
- a move that leaves the order as it was is a no-op (1068-1069)
- `stale-values` only for a move into, out of or across a 3-D span, or when a worksheet cannot be read (1069-1072)

**sheet.delete**
- `deleted` lists the sheet and its sheet-scoped names (1120-1121)
- each cell or name turned to `#REF!` is a `ref-error` hazard and the save reports `stale-values` (1125-1127)
- a 3-D span with the sheet inside keeps its text but reports `stale-values`; text in strings (`INDIRECT("Gone!A1")`) and macro sheet cells are left (1127-1131)
- an earlier op's units on the sheet leave `changed`, its `ref-error` hazards leave `hazards`, its alias leaves `aliases` (1144-1146)

**name.add**
- a name that already exists is `operation_failed` at `name` (2429-2430)

**comment.add / comment.set / comment.delete**
- `text` is at most 32,767 UTF-16 units, `invalid_operation` at `text` (990-991)
- comment.set and comment.delete on a cell with no comment are `not_found` at `at` (988-989)
- a VML drawing that is not well-formed is `unreadable_target` at `at` for add and delete; comment.set does not touch the drawing (1005-1008)
- Strict workbook: the refusal also covers an add that needs a new VML drawing (1008-1009)

**table.add**
- a table of that name already at `at`, with the same header setting (and style, when given), is a no-op (1043-1045)
- `changed` lists the new table as `read` lists it, with `id` `table:Sales` (1045-1046)
- `header: false` gives no filter; a new table has no totals row (1018-1020, 1030-1032)
- a bad `style` is `operation_failed` at `style`, with the list of styles the workbook names (1034-1036)

**table.delete**
- an unknown table is `not_found` (1062)
- `deleted` lists the table (1050-1051)
- `detail` is the first referrer found (`name Total`, `formula Budget!B2`, `conditional format sheet:Budget`, `table Other`, `auto_filter table:Sales`, `query table`); inside the table, a reference without the table name (`[@Qty]`) counts (1052-1061)
- a table added and deleted in one plan writes nothing (1062-1063)

**document.set_properties**
- `unreadable_target` when the core properties part cannot be read (2036 onward)
- `parts` lists the new part, its content type override and the package relationship (2025-2027)

**values**
- `null`: only in `range.set` (leaves the cell empty); not a value for `cell.set` (2385, 3163)
- limits: text up to 32,767 characters, a formula up to 8,192 (3158, 3162)
- in a plan a formula is a string starting with `=`; new spill formulas and `A1#` are refused (3162, 3180-3182)
- NaN and infinities are refused in plans (help says only that they "do not occur") (3157)
- an array formula whose dynamic or CSE kind cannot be derived shows `spill` only, with a note; a data-table anchor shows its stored formula if any, with a note naming its inputs (3628)
- `--view values` shows anchors and members with no marks; `--view formulas` shows a CSE or data-table anchor as `{"f","array"}` and members as `{"spill"}` plus `array` (3629)
- an empty-string cell reads as `""` (3635)

**read**
- summary keys missing from help: `properties`; per sheet `freeze` and `opaque`; `names` entries `{name, scope, refers_to, hidden}`; `tables` entries `{name, sheet, ref, columns}` (3307, 3626)
- cells-result keys missing from help: `sheet`, `view`, `used_range`, `hidden`, `groups`, `hyperlinks`, `validations`, `conditional_formats`, `auto_filter` (3311, 3630-3632)
- `hyperlinks`, `validations`, `conditional_formats`: those meeting the range read (with `--sheet`, all of the sheet), unclipped, in stored order, `[]` for none; what is left out with a note (3332-3380)
- `auto_filter`: shown when its range meets the range read, else left out; criteria left out with a note (dates, top ten, dynamic, colour, icon, x14), plus buttons and sort state; the summary shows no filter (3381-3395)
- `--kind comments`: result `{"comments":[{at, author, text, threaded, replies:[{author, text}]}], "notes"}`; `--range`, `--view`, `--group`, `--limit`, `--detail` with it are `usage`; an unreadable comments part is left out with a note (3396-3406)
- `--detail styles` alone is `usage`; regions are in order of their top-left cells, `[]` when none; also left out with a `style` note: indexed colour, gradient fill, underline other than single, non-default font name or size (3315-3331)
- `opaque` entries `{"id":"sheet:Budget/opaque:1","kind","range"}`; sheet kinds chart, image, shape, pivot_table, conditional_formatting, data_validation, sparkline, slicer, control; workbook kinds vba_project, external_link, connection, custom_xml (2597, 3413-3420). Line 3626 says the A1 track has no `opaque` key, so this needs a check against the program before it goes into help
- truncation: `next` keeps the requested range's form (`Budget!501:1000` for rows); a first row larger than the limit is read whole; a cut read also has a note (3407-3410, 3625)
- output bound: 64 MiB per read, cut at a row with `truncated.next`; a single row past it is `operation_failed`; a text past 32,767 or a formula past 8,192 is left out with one note (3638-3642)
- `notes` are `{"at","reason"}`; per-cell notes are aggregated per sheet and reason; at most 1,000 notes (3627)
- `range` and `used_range` are left out for a sheet with no non-empty cell; `--range sheet:Budget` equals `--sheet` (3630)
- `hidden` is clipped to the range; `merges` are unclipped, and with `--sheet` every merge of the sheet (3631)
- `--group`: the key is `groups`; only rectangles of two or more cells (3632)
- `--sheet`: a value with `:` or `!` that is no `sheet:` address is refused; sheet, name, table and column names match ignoring case (3633)
- chartsheets, dialog sheets and macro sheets: listed in the summary with a note; `read --sheet` of one gives `cells: {}` with a note (3634)
- `--range name:` / `table:` must resolve to one plain range (2676-2677)
- `invalid_document`: a limit trip on any part, a malformed workbook part, `.xlsb`, `.xls`, an encrypted workbook; `.xlsm` and `.xltx` are read and edited; a broken content types stream is a note, not an error (3636, 3776-3783)
- `freeze` in the summary: derived from the first view; left out when nothing is frozen; a note when the pane does not parse (3626)

**find**
- exactly `--limit` matches is not a cut; a cut search also has a note (3622)
- hidden sheets are searched (3623)
- the 64 MiB output bound, stopping with `truncated.after` (3640)

**apply**
- `changed` unit shapes: a range `{"id","cells"}` with at most 10,000 cells and `truncated`; a sheet `{"id","formulas_adjusted"}`; a name with `--kind names` fields; final addresses after later shifts and renames; a unit a delete removed is left out; a no-change plan gives `changed: []` (2461-2468)
- `aliases`: only `sheet.add` and `sheet.duplicate` take `as`; `$name` follows its sheet through renames; `aliases` gives the final address (2394-2396)
- codes: `invalid_plan` for a wrong JSON type or shape, `invalid_operation` for a well-typed bad address or value, at `ops[n].<field>` (2387-2393)
- hazards: `ref-error` `id` for a conditional format or validation is the first area of its range; a gate finding's `id` is the part without its leading slash; `stale-values` `new` is true only on the plan that first set the request (2348-2352, 2469-2472)
- a VBA project is copied through unchanged; a broken content types stream is copied through (3777-3782)

**create**
- result keys `{"dry_run","saved","new_base"}`, plus the plan's `changed`, `deleted`, `aliases`, `hazards` (2286-2289); the help page names no result key
- the plan must not have `base` (2289-2290)

**Help contradicts the contract**
- range.set_hyperlink `url`: help and the program accept `tel:` (a `tel:+123` plan passes); the contract allows only http, https, mailto (783, 829-830)
- range.set_hyperlink `url`: help says the url a link already stores is kept as `read` shows it, whatever its scheme; the contract says such a url is `invalid_operation` "even when it is what `read` shows" (832-834)
- range.set_validation `items`: help and the program cap at 253 characters with the commas; the contract says the stored text is at most 255 (869)
- sheet.rename: help lists a drawing hyperlink's location under `adjusts`; the contract lists "a drawing hyperlink to it" under refusals (2456-2457)
- row/column insert and delete, a formula that does not lex: help says `unreadable_target`; the contract lists it under the `operation_failed` refusals (2441-2447)
- sheet.delete: help says left-behind links are "reported as dangling-link hazards"; the contract names only `stale-values`, `ref-error` and gate findings for xlsx and says those links are left (1130-1131, 2347-2353). `help hazards` does not list `dangling-link` either
- create: help's usage shows `[-o <file>]` as optional, but the program answers `usage` at `-o` without it, even with `--dry-run`; the contract says `--dry-run` "checks the plan and writes nothing" (2290)
- values, date into a cell with no date format: `help cell.set` says format 14, 22 or 21; the contract says format 14 (3167-3168)

Run to confirm: `tel:` accepted, 253 cap, `$` refused, `cell.set` null (`invalid_plan`), the 100,000-cell cap, `create` needing `-o`. Everything else is from reading the two texts.

## vsdx

**All op pages**
- all ops: `refuses:` lines give the condition but almost never the code or path; contract: `operation_failed`, path the op or field, unless given (1971-2002). The exceptions the contract names are listed per page below.
- all ops: a value equal to what `read` shows writes nothing (stored or inherited), and this comparison comes before the write refusals (1920-1935). Help says it only for hyperlinks, layers and box.
- all ops: a placement number beyond 1e300 in magnitude (`box`, `pin`, `from`, `to`, `dx`, `dy`) is `invalid_operation` at the field; so is a move or box whose stored result exceeds it (1241-1246) [ran].
- all ops: an alias takes any suffix its address takes: `$r/prop:Cost`, `$r/field:1`, `$p/s5`, `$r:2` (1950-1952, 2606). Help shows only `$name:3` and the layer suffix.
- all ops: Formulas refusal has `detail` listing each refused cell as `Width F=User.DefaultWidth`; path is the field written, `ops[n].at` for object.move (1913-1916).

**object.add**
- object.add: `geom` rect/ellipse get four connection points, 1 top, 2 right, 3 bottom, 4 left; polyline/curve and pictures get none (1181, 1694).
- object.add: `master` by name matches `name` or `name_u`; a value is tried as an address first; with a shared name the first in stored order wins; unknown master is `not_found` (1181, 2307) [ran].
- object.add: `kind: "picture"` with `pin` is sized at its pixel size at 96 px/in (0.75 pt per pixel); `box` is taken as given, aspect not kept (1687-1690).
- object.add: `text_block` is accepted with `kind: "connector"`; `shadow` only with `master` or `geom` (1181).
- object.add: a `kind: "connector"` has no arrowheads unless the plan gives them (1443).
- object.add: `points` faults are `invalid_operation` at `ops[n].points` / `points[i]` / `paths[i].points`; `fill` on an open path is `invalid_operation` at `fill` (1534, 1543, 1566).
- object.add: `hyperlinks` refused at `at` on a container, list or callout, master or stencil (1773).

**object.add and object.set (shared fields)**
- from_glue/to_glue: sides are `top`, `right`, `bottom`, `left` (nearest point to the middle of that side of the box as rotated and flipped); help shows only `top` (1200-1203).
- from_glue/to_glue: the full address on the connector's page (`page0/s12:3`) is accepted; another page is `not_found` (1206-1208) [ran, accepted].
- from_glue/to_glue: a side with no point, or a number the shape lacks, is `not_found`; `:0` is `invalid_operation`; the error lists the shape's points (1209-1213) [ran].
- from_glue/to_glue: whole-shape glue on a master-less connector is `operation_failed` at the glue field (1216) [ran].
- from/to with glue: the end is written at `from` and glued; an end off its site reports `stale-connector` and `stale-values` (1223-1226).
- from/to without glue: moves the end and frees it (glue removed), unless the point equals the end `read` shows (1227-1231).
- glue without from/to: places the end on the site (1276).
- fill: the bare string `"#RRGGBB"` is accepted; help types fill as object|"none" (1476) [ran].
- fill.pattern: the number may be a string (`"9"`); help says integer (1480) [ran].
- fill.pattern: name-to-number map: hatch_up 2, grid 3, cross_hatch 4, hatch_down 5, horizontal 6, vertical 7, dots 8, horizontal_fine 19, vertical_fine 20, hatch_down_fine 21, hatch_up_fine 22, grid_fine 23, cross_hatch_fine 24 (1485-1499).
- fill: `bg` without `pattern` is `invalid_plan`; a bad pattern is `invalid_operation` at `fill.pattern` (1511-1513) [ran].
- fill: a solid `{hex}` on a pattern fill makes it solid; when `read` puts `fill.bg` in `omitted`, the plan must give `bg` to send the fill back unchanged (1516, 1523-1525).
- line.begin/end: the index must be plain decimal (`"13"`, not `"013"` or `"13.0"`); `"0"` is accepted (help says "1" to "45"); `"4"` = triangle, `"5"` = stealth, `"10"` = dot (1409-1415) [ran].
- line.begin/end: any other value is `invalid_operation` at the field, unless it equals a stored out-of-range index `read` shows (1417-1421).
- line.begin/end: `size` left out keeps the effective size (1424).
- line.begin/end: on a shape that is not a connector or open path, `operation_failed` at the field (1436) [ran]. Help has no refuses line for it.
- line.begin/end: an arrow cell bound to a formula is refused; arrows may be written while line is `"none"`, and `read` then shows no begin/end (1430-1442).
- shadow: transparency 0 is opaque; `[2, 2]` is below and right (1447-1450).
- shadow: a missing member on an object with no shadow is `operation_failed` at `shadow` [ran]; on a connector `operation_failed` at `shadow`; on a picture or kind `other` at `at` (1457-1467).
- shadow: on an object that already shows one, members left out keep their value (1461).
- text_block: not on pictures; a value out of range is `invalid_operation` at the member; an unknown member, `{}` or another JSON kind is `invalid_plan` [ran for `{}`]; a formula-bound cell is `operation_failed` at `text_block` only when the plan changes it (1588-1632).
- text_block: `box` centre is where the block's centre lands; `angle` 0 is level text whatever the shape's rotation; `background.transparency` defaults to 0 (1593-1598, 1625).
- image: the path is never relative to the plan file; symlinks are followed; a value naming both a media part and an existing file is `invalid_operation` (1667-1675).
- image: checked before the document opens, also under `--dry-run`, at `ops[n].image`: missing, unreadable or not a regular file is `io`; over 16 MiB, not PNG/JPEG by signature, undecodable header, or a pixel side over 16,384 is `invalid_operation`; all files of a plan total at most 64 MiB (1676-1684).
- crop: `[0, 0, 0, 0]` is no crop (1707).
- hyperlinks: two entries with the same `name` are `invalid_operation` at the second (1748) [ran, path `hyperlinks[1]`].
- hyperlinks: the scheme is matched in any case (1751) [ran]; a bad scheme is `invalid_operation` at `hyperlinks[i].address` before the document opens (1753-1755).
- layers: the address form is `page0/layer:Connector` or `$name/layer:Connector`; `page0/layer:` for a layer with an empty name (1834, 2603). Help gives no example.
- layers: an item that is not a layer address, or one given twice, is `invalid_operation` at the item (1852) [ran]; a container, list or callout is refused at `at` (1863).

**object.set**
- object.set: `image` or `crop` on a non-picture, or on a picture a master instance inherits, is refused (1731, 1993). Not in help's refuses.
- object.set: `image` keeps box, rot, flips and crop; an `image` equal to the part shown, or with the same bytes, writes nothing (1695-1698).
- object.set: a picture whose media part is missing or malformed takes a new `image`, move and delete; `crop` on it is `unreadable_target` (3797-3800).
- object.set: a picture takes box, rot, flips, name, `image`, `crop` (and move, reorder, delete) only (1979-1981).
- object.set: resizing a group scales children bound by `Sheet.<group>!Width*k`/`Height*k`; other children keep local positions. A resize whose child dependents cannot be recomputed is `operation_failed` at `ops[n].box`, naming the child and cells (1282-1297).
- object.set / object.move: moving a glue target moves point-glued ends with it in the same plan; ends not followed report `stale-connector` and `stale-values` with a reason (1250-1275).
- object.set: `hyperlinks` on a container, list or callout, master or stencil is refused at `at` (1773).

**object.move**
- object.move: moves a 2-D object, or a connector's free ends; a glued end keeps its glue and place (1238).

**object.delete**
- object.delete: connectors glued to the shape lose that glue, keep their end and appear in `changed`; comments, data links and validation issues of the shape go; a formula or hyperlink elsewhere naming it is kept and reported `dead-reference` (1184).
- object.delete: a deleted picture or embedded document releases media parts nothing else uses; `parts` lists them (1724-1730).

**object.duplicate**
- object.duplicate: a copy of a shape with a defect the integrity check reports is `invalid_output` (1392-1395).
- object.duplicate: the copy keeps the original's name; its address is the page's next free ID (top-level copy first, then descendants) (1357-1364).
- object.duplicate: glue between copied shapes is copied; a copied connector's glue to a shape outside is dropped (end left free); glue from outside to the original is not copied (1372-1377).
- object.duplicate: with dx/dy, object.move's refusals are reported at `at` with the copy's address in the message (1378-1380).

**group.create / group.ungroup**
- group.create: members may be 2-D shapes, connectors, pictures, groups; refusals are `operation_failed` at `at` or `at[i]` (1316-1340).
- group.create: the group takes the frontmost member's paint place; members keep IDs and addresses; box is the members' bounds, at least 0.01 in a side; `changed` is the group then the members (1320-1335).
- group.ungroup: children keep the box `read` showed; `changed` is the children, `deleted` the group (1341-1347).

**text.set / text.replace**
- text.set: every shown field must be sent back in the HTML or listed in `delete` (2855-2856); `deleted` then includes those field addresses (2296).
- text.replace: at a page, when the only matches are in skipped containers, lists or callouts, `not_found` at `select` (1967-1969).

**prop.add / prop.set**
- prop.add: a bad `name` is `invalid_operation` at `name` before the document opens; rows a file has under other names are still set and deleted by address (1189).
- prop.add / prop.set: a bad date is `invalid_operation` at `value`; `currency` is a number; `duration` is the stored text, unit not converted (1944-1949).

**page.add**
- page.add: a new page is 8.5 x 11 in portrait unless `size` or `orientation` says otherwise (1192).
- page.add: a `size` that contradicts `orientation` is `invalid_operation` at `orientation`; a square size takes no `orientation` (1963-1966) [ran on page.set].
- page.add: `at` that would put a foreground page after a background page, or the reverse, is refused (1888-1891).
- page.add: `background_page` refusals as page.set below (1894-1901).

**page.set**
- page.set: `operation_failed` at the field for: `background_page` naming a foreground page, `at` itself [ran], or a cycle; `background: false` on a page another page uses; `background: true` on the last foreground page [ran]. A master or a missing page is `not_found` (1894-1901). None is in help's refuses.
- page.set: changing `background` moves the page in stored order (made background: to the end; made foreground: after the last foreground page); `background` and `background_page` on one op apply kind first (1885-1888, 1903).
- page.set: `orientation` different from the page's swaps width and height; stored positions stay, so shown `y` moves; `changed` lists the page and its top-level objects; an object now off the page is an `off-page` hazard (1953-1962).
- page.set: `size` contradicting `orientation` is `invalid_operation` at `orientation`; a square size takes no `orientation` (1963-1966) [ran].
- page.set layers: `[]` deletes every layer; a new layer's index is one past every kept layer and every index an object names (1790-1793).
- page.set layers: `color` transparency defaults to 0; a bad hex, string or transparency is `invalid_operation` at the member; an object without `hex`, an unknown member or another JSON kind is `invalid_plan` (1820-1828).
- page.set layers: `invalid_operation` at the member before the document opens: a name with a control character, an empty or missing name on a new layer, a negative index, an index given twice (1845-1853).
- page.set layers: giving a named layer an empty name is `operation_failed` at `layers[i].name`; a missing index is `not_found` at `layers[i].index` (1849-1855).
- page.set layers: the duplicate-name check also covers the layer's universal name (1856).
- page.set layers: `changed` also lists every object whose `layers` now reads differently; `deleted` lists deleted layers and the old address of each renamed layer (1865-1871).

**page.rename / page.delete / page.reorder**
- page.rename: references by name follow the rename (`Pages[Name]!`, GOTOPAGE/HYPERLINK pages, hyperlink `sub_address`); rewritten shapes and pages are in `changed` (1193).
- page.delete: comments, data links, validation issues and unused pictures and embedded documents go with the page (1194).
- page.reorder: refused when it would put a foreground page after a background page, or the reverse (1888-1891).

**apply**
- apply: hazard kinds are not listed: `stale-connector`, `dangling-glue`, `off-page`, `stale-values` (`id` "document"), `dead-reference` (apply only), with their `id` and `detail` forms (2354-2367).
- apply: `units` follows `base` in the result when the plan sets it; `changed` shows a page as its summary entry and a shape data row as its `props` entry; `parts` includes media parts added or removed and `/[content_types].xml` (2292-2301).
- apply: file types: `.vsdx`, `.vsdm`, `.vstx`, `.vstm` are edited; `.vssx`, `.vssm` are read only (96-98).

**create**
- create: `base` in the plan is `invalid_plan`, path `base` (2308) [ran].
- create: the page is `page0`; with no masters, `object.add` `master` is `not_found` (2306) [ran]; no background page exists until `page.add` `background: true` (2312).

**read**
- read: the JSON result keys are not listed. Summary: `pages[]` {id, name, size, orientation, print_orientation, background, background_page, objects}, `masters[]` {id, name, name_u, objects}, `properties`, `values_stale` (3442-3446, 3587).
- read: page keys `layers` {id, name, index, visible, print, lock, color}, `connections` {connector, from, to, from_glue, to_glue}, `hazards`, `notes` (3453-3459).
- read: object keys id, kind (shape|connector|group|picture|other), type, name, name_u, parent, hidden, master, box, rot, flip_h, flip_v, from, to, from_glue, to_glue, from_side, to_side, fill, line, shadow, html, text, props, hyperlinks, layers, glued, z, origins, omitted, geom/closed/points/paths, text_block, image, media {type, bytes, sha256, px}, crop (3466-3534).
- read: `--detail sites` adds `sites` and `site_names` (`["1 top", "2 right", "3"]`); `--detail full` adds `cells` {n, v, u, f} and `xml` for kind `other` (3471-3477).
- read: `props` entry is {id, label, type, value} plus format, unit, hidden, linked (3487-3490).
- read: `origins` values are local, inherited, master, style, theme (3535).
- read: `orientation` is absent when square; `print_orientation` may disagree; `background_page` to a missing page shows `#7`; a page's objects never include its background's (3460-3465, 3581).
- read: read-only glue forms `s12@Geometry1.X2` and `#12` (2601).
- read: addresses `page0~2` and `page0/s5~2` for a second page or shape sharing an ID; a `Del` shape has no address (2598-2600).
- read: `--page`/`--master` given anything but an address is `usage` at the flag, exit 2 (a number is never a list position) [ran]; a missing page is `not_found`; the hint lists the first 20 (147-151).
- read: `--detail` or `--units` with `--format svg` is `usage` [ran]; help says only "do not apply" (126).
- read --format svg: `data-role` values (fill, pattern-bg, pattern, line, arrowhead, text, picture, shadow), `data-arrow`, root `data-base`, `data-page`, `data-units`; `data-notes` is `[{at, reason}]` (109-118).
- read: a hidden layer's objects are not drawn; layer colours are not applied (1831, 1873).
- read: a `.vssx`/`.vssm` stencil shows masters and `pages: []` (97); legacy `.vsd`, `.vdx`, `.vsx` are refused; a malformed page or master part is a note in the summary and `unreadable_target` (path `--page`) when read (3792-3796).
- read: a drawing-scale page carries a note and its lengths are shown as stored (3583-3586).

**render**
- render: the result keys are not listed: {saved, px [w,h], size [w,h] pt, scale, hidden, key [{n, id}], renderer, notes [{at, reason}]}; `notes` is always `[]` for libreoffice (137-142) [ran].
- render: `--renderer libreoffice` without LibreOffice is `operation_failed` with path `-o` (144-146). Help omits the path.
- render: `--page` errors as for read (147-151).

**media**
- media: on a picture whose media part is missing or malformed, `unreadable_target` (3799).

**html**
- html: `font-size` must be at least 1pt (2846) [ran, `invalid_operation`].
- html: `font-family` takes one name; a list is refused (2847).
- html: `data-color` beside `color` on `<span>` is accepted and shown by read; it must agree with `color` (2848-2850) [ran]. Help's attribute list omits it and says unlisted attributes are refused.
- html: error path forms `ops[0].html<a>`, `ops[1].html@bogus`; HTML is checked before the document opens, all faults together (2869-2871).
- html: an "off" form (`font-weight:normal`) appears only where it clears what the next sheet sets; language is also kept from the replaced run (2859, 2866).

**Not supported, stated only in the contract (3846-3866)**
- comments are not read; `data:` URLs for images are not taken; there is no cell or formula write; no custom line ends; pinning an inherited value is deferred.

**Help contradicts the contract**
- hyperlinks[].address: contract accepts file paths (no scheme, relative, rooted, UNC, drive letter) (1750-1752). Help refuses them as a new address, and the program agrees with help [ran: `invalid_operation`].
- hyperlinks[].address: contract refuses another scheme "even when it is what `read` shows" (1754-1756). Help says an address the shape already stores is kept as read shows it; the program's hint agrees with help.
- object.add from_glue/to_glue: the contract's glue grammar includes `"none"` for both ops (1206). Help's object.add rule omits it, and the program refuses `"none"` on object.add [ran: `invalid_operation`].
- object.set text_block: the contract's op table lists `{valign, margins, background}` only (1182); help, and the contract's own Text blocks rule (1590), also take `box` and `angle`.
- object.add/object.set image: contract says GIF is read but not written (1733); help read's SVG limits treat GIF as drawn. No conflict on writing (PNG/JPEG in both).
- read `layers`: contract shows `lock` only when set and `color` only when present (3454); help page.set describes them as plain members read shows. Minor.
- text.replace: with neither `occurrence` nor `all` and several matches, the program returns code `ambiguous` at `select` [ran]. Neither help text.replace nor the vsdx contract lines state this.

